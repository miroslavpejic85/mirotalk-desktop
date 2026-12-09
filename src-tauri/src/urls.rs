//! URL safety and meeting links.
//!
//! Everything that turns user input into a URL the OS will open goes through
//! this module. The rules are deliberately strict:
//!
//! * only `http`/`https` for servers and meetings (plus a small allowlist of
//!   well-known app schemes for quick links),
//! * no embedded credentials (`https://user:pass@host` is a phishing vector),
//! * meeting servers must use HTTPS, except on loopback, because browsers
//!   block camera/microphone access on plain HTTP anywhere else,
//! * room names are validated with the same rules the target server applies,
//!   so the app never produces a link that the server will reject.
//!
//! The link formats come from each project's direct-join route; see
//! docs/INTEGRATIONS.md for the source references.

use std::fmt;
use std::net::IpAddr;

use serde::Serialize;
use url::Url;

use crate::catalog::{self, Capability, ServiceKind};

pub const NAME_MAX: usize = 32;
const ROOM_MAX: usize = 64;

/// App schemes a quick link may use to launch a locally installed client.
const APP_SCHEMES: &[&str] = &[
    "zoommtg", "zoomus", "msteams", "slack", "discord", "tg", "skype", "webex", "facetime", "sip",
    "tel", "mailto",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UrlError(pub String);

impl fmt::Display for UrlError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for UrlError {}

fn err<T>(msg: impl Into<String>) -> Result<T, UrlError> {
    Err(UrlError(msg.into()))
}

fn is_loopback(url: &Url) -> bool {
    match url.host() {
        Some(url::Host::Domain(d)) => d.eq_ignore_ascii_case("localhost"),
        Some(url::Host::Ipv4(ip)) => IpAddr::V4(ip).is_loopback(),
        Some(url::Host::Ipv6(ip)) => IpAddr::V6(ip).is_loopback(),
        None => false,
    }
}

fn parse_web_url(input: &str) -> Result<Url, UrlError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return err("URL is empty");
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return err("URL must not contain spaces or control characters");
    }
    let with_scheme = if trimmed.contains("://") {
        trimmed.to_string()
    } else {
        format!("https://{trimmed}")
    };
    let url = Url::parse(&with_scheme).map_err(|e| UrlError(format!("Invalid URL: {e}")))?;
    if !matches!(url.scheme(), "http" | "https") {
        return err("Only http:// and https:// URLs are allowed");
    }
    if url.host_str().is_none_or(str::is_empty) {
        return err("URL has no host");
    }
    if !url.username().is_empty() || url.password().is_some() {
        return err("URLs with embedded credentials are not allowed");
    }
    Ok(url)
}

/// Validates and normalizes a server base URL (`https://host[:port][/path]`).
///
/// Missing schemes default to `https://`. Query strings and fragments are
/// rejected because they would be silently lost when building links.
pub fn normalize_base_url(kind: ServiceKind, input: &str) -> Result<String, UrlError> {
    let url = parse_web_url(input)?;
    if url.query().is_some() || url.fragment().is_some() {
        return err("Server URL must not contain ? or # parts");
    }
    let needs_media = catalog::get(kind).has(Capability::CreateMeeting);
    if needs_media && url.scheme() == "http" && !is_loopback(&url) {
        return err(
            "Use https:// - browsers block camera and microphone on plain http (except localhost)",
        );
    }
    Ok(url.as_str().trim_end_matches('/').to_string())
}

/// Validates a URL before it is handed to the OS to open.
///
/// `allow_app_schemes` enables the quick-link allowlist (e.g. `zoommtg:`).
pub fn validate_external(input: &str, allow_app_schemes: bool) -> Result<String, UrlError> {
    let trimmed = input.trim();
    if allow_app_schemes {
        if let Some((scheme, rest)) = trimmed.split_once(':') {
            let scheme = scheme.to_ascii_lowercase();
            if APP_SCHEMES.contains(&scheme.as_str()) {
                if rest.is_empty() || trimmed.chars().any(char::is_control) {
                    return err("Invalid app link");
                }
                let url =
                    Url::parse(trimmed).map_err(|e| UrlError(format!("Invalid link: {e}")))?;
                return Ok(url.to_string());
            }
        }
    }
    if trimmed.contains("://") || !trimmed.contains(':') || trimmed.contains('.') {
        return parse_web_url(trimmed).map(|u| u.to_string());
    }
    err("Only web links (https://) and known app links are allowed")
}

/// Same rules the target server applies to room names.
pub fn validate_room(kind: ServiceKind, room: &str) -> Result<(), UrlError> {
    let ok = match kind {
        // mirotalk-lk shared/constants.ts: ROOM_NAME_RE = /^[A-Za-z0-9_-]{1,64}$/
        ServiceKind::Lk => {
            (1..=ROOM_MAX).contains(&room.len())
                && room
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        }
        // call-me isValidUsername: /^[a-zA-Z0-9_.@-]{3,36}$/
        ServiceKind::Callme => {
            (3..=36).contains(&room.len())
                && room
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "_.@-".contains(c))
        }
        // SFU/P2P/C2C/BRO accept free-form names but reject path traversal
        // and placeholder values; stay conservative and portable.
        _ => {
            !room.is_empty()
                && room.chars().count() <= ROOM_MAX
                && !room.contains("..")
                && !room
                    .chars()
                    .any(|c| c.is_control() || "/\\?#%<>\"'`".contains(c))
                && !["false", "undefined", "null", "favicon.ico"]
                    .contains(&room.trim().to_ascii_lowercase().as_str())
                && room.trim() == room
        }
    };
    if ok {
        Ok(())
    } else {
        err(match kind {
            ServiceKind::Lk => "Room may only contain letters, digits, - and _ (max 64)",
            ServiceKind::Callme => "Room must be 3-36 letters, digits or . _ @ -",
            _ => "Room name contains characters that are not allowed",
        })
    }
}

/// An unguessable room id, the same format the servers' own APIs generate.
/// Valid for every service (36 chars of `[0-9a-f-]`).
pub fn generate_room() -> String {
    uuid::Uuid::new_v4().to_string()
}

#[derive(Debug, Clone, Default)]
pub struct MeetingOptions {
    pub name: String,
    pub audio: bool,
    pub video: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeetingLinks {
    /// Link opened on this machine (may carry the user's name and media prefs).
    pub join_url: String,
    /// Clean link to share with others (no personal data).
    pub invite_url: String,
    pub room: String,
}

fn flag(on: bool) -> &'static str {
    if on {
        "1"
    } else {
        "0"
    }
}

fn with_path(base: &Url, segments: &[&str]) -> Url {
    let mut url = base.clone();
    {
        let mut path = url.path_segments_mut().expect("http(s) URLs have a path");
        path.pop_if_empty();
        for seg in segments {
            path.push(seg);
        }
    }
    url
}

fn with_query(mut url: Url, pairs: &[(&str, &str)]) -> String {
    url.query_pairs_mut().extend_pairs(pairs);
    url.to_string()
}

fn clean_name(name: &str) -> String {
    name.trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(NAME_MAX)
        .collect()
}

/// Builds the direct-join and invite links for `room` on a server.
pub fn build_meeting(
    kind: ServiceKind,
    base_url: &str,
    room: &str,
    opts: &MeetingOptions,
) -> Result<MeetingLinks, UrlError> {
    if !catalog::get(kind).has(Capability::JoinMeeting) {
        return err(format!(
            "{} does not support meetings",
            catalog::get(kind).label
        ));
    }
    validate_room(kind, room)?;
    let base = parse_web_url(base_url)?;
    let name = clean_name(&opts.name);
    let (a, v) = (flag(opts.audio), flag(opts.video));

    let (join_url, invite_url) = match kind {
        // GET /join?room=&name=&audio=&video=&screen=&notify=  (Server.js /join/)
        // GET /join/:roomId                                     (shareable)
        ServiceKind::Sfu | ServiceKind::P2p => {
            let mut pairs = vec![("room", room)];
            if !name.is_empty() {
                pairs.push(("name", name.as_str()));
            }
            pairs.extend([("audio", a), ("video", v), ("screen", "0"), ("notify", "0")]);
            (
                with_query(with_path(&base, &["join"]), &pairs),
                with_path(&base, &["join", room]).to_string(),
            )
        }
        // GET /join?room=&name=  (both mandatory) ; GET /?room= prefilled home
        ServiceKind::C2c => {
            let name = if name.is_empty() {
                "Guest".to_string()
            } else {
                name
            };
            (
                with_query(
                    with_path(&base, &["join"]),
                    &[("room", room), ("name", &name)],
                ),
                with_query(with_path(&base, &[""]), &[("room", room)]),
            )
        }
        // Host goes live via GET /broadcast?id=&name= ; viewers land on
        // GET /home?id= ("Join this broadcast").
        ServiceKind::Bro => {
            let name = if name.is_empty() {
                "Broadcaster".to_string()
            } else {
                name
            };
            (
                with_query(
                    with_path(&base, &["broadcast"]),
                    &[("id", room), ("name", &name)],
                ),
                with_query(with_path(&base, &["home"]), &[("id", room)]),
            )
        }
        // GET /join?room= opens the home page with the room prefilled; the
        // username (and host password, if enabled) is asked there.
        ServiceKind::Callme => {
            let link = with_query(with_path(&base, &["join"]), &[("room", room)]);
            (link.clone(), link)
        }
        // GET /?room=&name=&mic=&cam=  (public/js/features/lobby/launch.ts)
        ServiceKind::Lk => {
            let mut pairs = vec![("room", room)];
            if !name.is_empty() {
                pairs.push(("name", name.as_str()));
            }
            pairs.extend([("mic", a), ("cam", v)]);
            (
                with_query(with_path(&base, &[""]), &pairs),
                with_query(with_path(&base, &[""]), &[("room", room)]),
            )
        }
        ServiceKind::Web | ServiceKind::Custom => unreachable!("filtered by capability"),
    };
    Ok(MeetingLinks {
        join_url,
        invite_url,
        room: room.to_string(),
    })
}

/// Extracts the room from a meeting link produced by any MiroTalk project.
pub fn extract_room(kind: ServiceKind, url: &str) -> Option<String> {
    let url = Url::parse(url).ok()?;
    let query = |key: &str| {
        url.query_pairs()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.into_owned())
    };
    let room = match kind {
        ServiceKind::Sfu | ServiceKind::P2p => query("room").or_else(|| {
            let segs: Vec<&str> = url.path_segments()?.filter(|s| !s.is_empty()).collect();
            match segs.as_slice() {
                [.., "join", room] => percent_decode(room),
                _ => None,
            }
        }),
        ServiceKind::Bro => query("id"),
        ServiceKind::C2c | ServiceKind::Callme | ServiceKind::Lk => query("room"),
        ServiceKind::Web | ServiceKind::Custom => None,
    }?;
    validate_room(kind, &room).ok().map(|_| room)
}

/// Percent-decodes a path segment (a literal '+' stays a '+').
fn percent_decode(segment: &str) -> Option<String> {
    url::form_urlencoded::parse(format!("r={}", segment.replace('+', "%2B")).as_bytes())
        .next()
        .map(|(_, v)| v.into_owned())
}

/// True when `url` lives on the server rooted at `base_url`.
pub fn belongs_to(base_url: &str, url: &str) -> bool {
    let (Ok(base), Ok(target)) = (Url::parse(base_url), Url::parse(url)) else {
        return false;
    };
    if base.origin() != target.origin() {
        return false;
    }
    let prefix = base.path().trim_end_matches('/');
    prefix.is_empty() || target.path() == prefix || target.path().starts_with(&format!("{prefix}/"))
}

/// What the user typed into "Join meeting".
#[derive(Debug, PartialEq, Eq)]
pub enum JoinInput {
    /// A full meeting link: opened exactly as given (it may carry passwords
    /// or end-to-end-encryption keys the app must not drop).
    Link(String),
    /// A bare room id to be combined with a selected server.
    Room(String),
}

pub fn parse_join_input(input: &str) -> Result<JoinInput, UrlError> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return err("Enter a meeting link or room id");
    }
    // Room ids can never contain '/', so anything with one is a link.
    if trimmed.contains("://") || trimmed.contains('/') {
        return Ok(JoinInput::Link(parse_web_url(trimmed)?.to_string()));
    }
    Ok(JoinInput::Room(trimmed.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opts() -> MeetingOptions {
        MeetingOptions {
            name: "Miro".into(),
            audio: true,
            video: false,
        }
    }

    #[test]
    fn base_url_normalization() {
        let n = |k, s| normalize_base_url(k, s);
        assert_eq!(
            n(ServiceKind::Sfu, "sfu.example.com").unwrap(),
            "https://sfu.example.com"
        );
        assert_eq!(
            n(ServiceKind::Sfu, " https://a.b/ ").unwrap(),
            "https://a.b"
        );
        assert_eq!(
            n(ServiceKind::Sfu, "https://a.b/sfu/").unwrap(),
            "https://a.b/sfu"
        );
        assert_eq!(
            n(ServiceKind::P2p, "http://localhost:3000").unwrap(),
            "http://localhost:3000"
        );
        assert_eq!(
            n(ServiceKind::P2p, "http://127.0.0.1:3000").unwrap(),
            "http://127.0.0.1:3000"
        );
        assert_eq!(
            n(ServiceKind::P2p, "http://[::1]:3000").unwrap(),
            "http://[::1]:3000"
        );
        // Plain http on a non-loopback host breaks getUserMedia.
        assert!(n(ServiceKind::Sfu, "http://192.168.1.5:3010").is_err());
        assert!(n(ServiceKind::Sfu, "http://example.com").is_err());
        // ...but is fine for services that do not need camera access.
        assert!(n(ServiceKind::Custom, "http://intranet.lan").is_ok());
        assert!(n(ServiceKind::Sfu, "https://user:pw@a.b").is_err());
        assert!(n(ServiceKind::Sfu, "javascript:alert(1)").is_err());
        assert!(n(ServiceKind::Sfu, "file:///etc/passwd").is_err());
        assert!(n(ServiceKind::Sfu, "ftp://a.b").is_err());
        assert!(n(ServiceKind::Sfu, "https://a.b/?x=1").is_err());
        assert!(n(ServiceKind::Sfu, "https://a.b/#x").is_err());
        assert!(n(ServiceKind::Sfu, "https://a b").is_err());
        assert!(n(ServiceKind::Sfu, "").is_err());
    }

    #[test]
    fn external_url_validation() {
        assert_eq!(
            validate_external("https://meet.google.com", false).unwrap(),
            "https://meet.google.com/"
        );
        assert!(validate_external("zoom.us", false).is_ok());
        assert!(validate_external("javascript:alert(1)", true).is_err());
        assert!(validate_external("data:text/html,hi", true).is_err());
        assert!(validate_external("file:///Applications", true).is_err());
        assert!(validate_external("https://a:b@evil.com", true).is_err());
        assert!(validate_external("zoommtg://zoom.us/join?confno=1", false).is_err());
        assert!(validate_external("zoommtg://zoom.us/join?confno=1", true).is_ok());
        assert!(validate_external("msteams:", true).is_err());
        assert!(validate_external("mailto:a@b.c", true).is_ok());
    }

    #[test]
    fn room_rules_match_servers() {
        assert!(validate_room(ServiceKind::Lk, "team-sync_1").is_ok());
        assert!(validate_room(ServiceKind::Lk, "team sync").is_err());
        assert!(validate_room(ServiceKind::Lk, &"a".repeat(65)).is_err());
        assert!(validate_room(ServiceKind::Callme, "ab").is_err());
        assert!(validate_room(ServiceKind::Callme, "support@acme.io").is_ok());
        assert!(validate_room(ServiceKind::Sfu, "Daily Standup").is_ok());
        assert!(validate_room(ServiceKind::Sfu, "../etc").is_err());
        assert!(validate_room(ServiceKind::Sfu, "a/b").is_err());
        assert!(validate_room(ServiceKind::P2p, "undefined").is_err());
        assert!(validate_room(ServiceKind::P2p, " padded").is_err());
        assert!(validate_room(ServiceKind::P2p, "").is_err());
    }

    #[test]
    fn generated_rooms_are_valid_everywhere() {
        let room = generate_room();
        for kind in [
            ServiceKind::Sfu,
            ServiceKind::P2p,
            ServiceKind::C2c,
            ServiceKind::Bro,
            ServiceKind::Callme,
            ServiceKind::Lk,
        ] {
            assert!(validate_room(kind, &room).is_ok(), "{kind:?}");
        }
        assert_ne!(room, generate_room());
    }

    #[test]
    fn sfu_and_p2p_links() {
        let l = build_meeting(
            ServiceKind::Sfu,
            "https://sfu.x.io",
            "Daily Standup",
            &opts(),
        )
        .unwrap();
        assert_eq!(
            l.join_url,
            "https://sfu.x.io/join?room=Daily+Standup&name=Miro&audio=1&video=0&screen=0&notify=0"
        );
        assert_eq!(l.invite_url, "https://sfu.x.io/join/Daily%20Standup");
        let l = build_meeting(
            ServiceKind::P2p,
            "http://localhost:3000",
            "r1",
            &MeetingOptions::default(),
        )
        .unwrap();
        assert_eq!(
            l.join_url,
            "http://localhost:3000/join?room=r1&audio=0&video=0&screen=0&notify=0"
        );
    }

    #[test]
    fn links_keep_base_subpath() {
        let l = build_meeting(ServiceKind::Sfu, "https://x.io/sfu", "r1", &opts()).unwrap();
        assert!(l.join_url.starts_with("https://x.io/sfu/join?room=r1"));
        assert_eq!(l.invite_url, "https://x.io/sfu/join/r1");
        let l = build_meeting(ServiceKind::Lk, "https://x.io/lk", "r1", &opts()).unwrap();
        assert_eq!(l.invite_url, "https://x.io/lk/?room=r1");
    }

    #[test]
    fn other_service_links() {
        let c = build_meeting(
            ServiceKind::C2c,
            "https://c2c.x.io",
            "r1",
            &MeetingOptions::default(),
        )
        .unwrap();
        assert_eq!(c.join_url, "https://c2c.x.io/join?room=r1&name=Guest");
        assert_eq!(c.invite_url, "https://c2c.x.io/?room=r1");

        let b = build_meeting(ServiceKind::Bro, "https://bro.x.io", "r1", &opts()).unwrap();
        assert_eq!(b.join_url, "https://bro.x.io/broadcast?id=r1&name=Miro");
        assert_eq!(b.invite_url, "https://bro.x.io/home?id=r1");

        let m = build_meeting(ServiceKind::Callme, "https://cme.x.io", "support", &opts()).unwrap();
        assert_eq!(m.join_url, "https://cme.x.io/join?room=support");
        assert_eq!(m.invite_url, m.join_url);

        let k = build_meeting(ServiceKind::Lk, "https://lk.x.io", "r1", &opts()).unwrap();
        assert_eq!(k.join_url, "https://lk.x.io/?room=r1&name=Miro&mic=1&cam=0");
        assert_eq!(k.invite_url, "https://lk.x.io/?room=r1");

        assert!(build_meeting(ServiceKind::Web, "https://w.x.io", "r1", &opts()).is_err());
        assert!(build_meeting(ServiceKind::Lk, "https://lk.x.io", "bad room", &opts()).is_err());
    }

    #[test]
    fn names_are_encoded_and_truncated() {
        let o = MeetingOptions {
            name: "  A&B=c#d \u{7}".repeat(10),
            ..Default::default()
        };
        let l = build_meeting(ServiceKind::Sfu, "https://x.io", "r", &o).unwrap();
        let url = Url::parse(&l.join_url).unwrap();
        let name = url.query_pairs().find(|(k, _)| k == "name").unwrap().1;
        assert!(name.chars().count() <= NAME_MAX);
        assert!(name.starts_with("A&B=c#d"));
        assert!(!name.chars().any(char::is_control));
    }

    #[test]
    fn rooms_round_trip_through_links() {
        let o = opts();
        for (kind, base) in [
            (ServiceKind::Sfu, "https://x.io"),
            (ServiceKind::P2p, "https://x.io/p2p"),
            (ServiceKind::C2c, "https://x.io"),
            (ServiceKind::Bro, "https://x.io"),
            (ServiceKind::Callme, "https://x.io"),
            (ServiceKind::Lk, "https://x.io"),
        ] {
            let room = if kind == ServiceKind::Lk {
                "my-room"
            } else {
                "my room"
            };
            let room = if kind == ServiceKind::Callme {
                "my.room"
            } else {
                room
            };
            let l = build_meeting(kind, base, room, &o).unwrap();
            assert_eq!(
                extract_room(kind, &l.invite_url).as_deref(),
                Some(room),
                "{kind:?}"
            );
            assert_eq!(
                extract_room(kind, &l.join_url).as_deref(),
                Some(room),
                "{kind:?}"
            );
        }
    }

    #[test]
    fn link_ownership() {
        assert!(belongs_to("https://x.io", "https://x.io/join/r"));
        assert!(belongs_to("https://x.io/sfu", "https://x.io/sfu/join/r"));
        assert!(!belongs_to("https://x.io/sfu", "https://x.io/sfu2/join/r"));
        assert!(!belongs_to("https://x.io", "https://evil.io/join/r"));
        assert!(!belongs_to("https://x.io", "http://x.io/join/r"));
    }

    #[test]
    fn join_input_parsing() {
        assert_eq!(
            parse_join_input(" standup ").unwrap(),
            JoinInput::Room("standup".into())
        );
        assert_eq!(
            parse_join_input("sfu.x.io/join/abc").unwrap(),
            JoinInput::Link("https://sfu.x.io/join/abc".into())
        );
        // E2EE keys live in the fragment and must be preserved.
        assert_eq!(
            parse_join_input("https://lk.x.io/?room=a#key=s3cret").unwrap(),
            JoinInput::Link("https://lk.x.io/?room=a#key=s3cret".into())
        );
        assert!(parse_join_input("javascript://alert(1)").is_err());
        assert!(parse_join_input("").is_err());
    }
}
