//! Network calls: liveness probes and the optional Call-me presence API.
//!
//! Requests only go to servers the user configured, never follow redirects
//! (a redirect to a login page already proves the server is up), have short
//! timeouts, and read at most `MAX_BODY` bytes.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use reqwest::{redirect, Client, StatusCode};
use serde::{Deserialize, Serialize};
use url::Url;

use crate::catalog;
use crate::model::Instance;
use crate::urls;

const MAX_BODY: usize = 512 * 1024;

pub fn client() -> Client {
    Client::builder()
        .connect_timeout(Duration::from_secs(4))
        .timeout(Duration::from_secs(8))
        .redirect(redirect::Policy::none())
        .user_agent(concat!("MiroTalk-Desktop/", env!("CARGO_PKG_VERSION")))
        .https_only(false)
        .build()
        .expect("static reqwest config is valid")
}

pub fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or_default()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Health {
    Online,
    Offline,
    Unknown,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusReport {
    pub id: String,
    pub status: Health,
    pub detail: Option<String>,
    pub latency_ms: Option<u64>,
    pub checked_at: u64,
}

fn endpoint(base_url: &str, path: &str) -> Result<Url, String> {
    let base = format!("{}/", base_url.trim_end_matches('/'));
    Url::parse(&base)
        .and_then(|b| b.join(path.trim_start_matches('/')))
        .map_err(|e| e.to_string())
}

fn describe(err: &reqwest::Error) -> String {
    if err.is_timeout() {
        "Timed out".into()
    } else if err.is_connect() {
        let text = format!("{err:?}").to_ascii_lowercase();
        if text.contains("certificate") || text.contains("tls") {
            "TLS certificate not trusted".into()
        } else {
            "Unreachable".into()
        }
    } else {
        "Request failed".into()
    }
}

pub async fn check(client: &Client, inst: &Instance) -> StatusReport {
    let mut report = StatusReport {
        id: inst.id.clone(),
        status: Health::Unknown,
        detail: None,
        latency_ms: None,
        checked_at: now_ms(),
    };
    let Some(path) = catalog::get(inst.kind).health_path else {
        report.detail = Some("No health check available".into());
        return report;
    };
    let url = match endpoint(&inst.base_url, path) {
        Ok(url) => url,
        Err(e) => {
            report.detail = Some(e);
            return report;
        }
    };
    let started = Instant::now();
    match client.get(url).send().await {
        Ok(resp) => {
            report.latency_ms = Some(started.elapsed().as_millis() as u64);
            let code = resp.status();
            if code.is_server_error() {
                report.status = Health::Offline;
                report.detail = Some(format!("Server error ({})", code.as_u16()));
            } else {
                report.status = Health::Online;
            }
        }
        Err(e) => {
            report.status = Health::Offline;
            report.detail = Some(describe(&e));
        }
    }
    report
}

async fn read_json<T: for<'de> Deserialize<'de>>(resp: reqwest::Response) -> Result<T, String> {
    if resp.content_length().unwrap_or(0) as usize > MAX_BODY {
        return Err("Response too large".into());
    }
    let bytes = resp.bytes().await.map_err(|e| describe(&e))?;
    if bytes.len() > MAX_BODY {
        return Err("Response too large".into());
    }
    serde_json::from_slice(&bytes).map_err(|_| "Unexpected response from server".into())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OnlineUser {
    pub user: String,
    /// Ready-made call link returned by the server (already validated).
    pub call_url: String,
}

#[derive(Deserialize)]
struct ConnectedResponse {
    connected: Vec<String>,
}

/// Call-me `GET /api/v1/connected?user=<me>` (needs the server's API key).
/// The server answers with one call link per online user, including the
/// room and host password when the server requires them.
pub async fn callme_online(
    client: &Client,
    inst: &Instance,
    api_key: &str,
    me: &str,
) -> Result<Vec<OnlineUser>, String> {
    let mut url = endpoint(&inst.base_url, "/api/v1/connected")?;
    url.query_pairs_mut().append_pair("user", me);
    let resp = client
        .get(url)
        .header("authorization", api_key)
        .send()
        .await
        .map_err(|e| describe(&e))?;
    match resp.status() {
        StatusCode::OK => {}
        StatusCode::FORBIDDEN | StatusCode::UNAUTHORIZED => {
            return Err("API key rejected by the server".into())
        }
        code => return Err(format!("Server answered {}", code.as_u16())),
    }
    let body: ConnectedResponse = read_json(resp).await?;
    Ok(parse_connected(&inst.base_url, body.connected))
}

fn parse_connected(base_url: &str, links: Vec<String>) -> Vec<OnlineUser> {
    let mut users: Vec<OnlineUser> = links
        .into_iter()
        .filter_map(|link| {
            let safe = urls::validate_external(&link, false).ok()?;
            // Never open a link pointing somewhere other than this server.
            if !urls::belongs_to(base_url, &safe) {
                return None;
            }
            let parsed = Url::parse(&safe).ok()?;
            let user = parsed
                .query_pairs()
                .find(|(k, _)| k == "call")?
                .1
                .into_owned();
            urls::validate_room(catalog::ServiceKind::Callme, &user).ok()?;
            Some(OnlineUser {
                user,
                call_url: safe,
            })
        })
        .collect();
    users.sort_by_key(|u| u.user.to_lowercase());
    users.dedup_by(|a, b| a.user == b.user);
    users
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endpoint_joins_paths() {
        assert_eq!(
            endpoint("https://x.io", "/stats").unwrap().as_str(),
            "https://x.io/stats"
        );
        assert_eq!(
            endpoint("https://x.io/sfu", "/stats").unwrap().as_str(),
            "https://x.io/sfu/stats"
        );
        assert_eq!(
            endpoint("https://x.io", "/").unwrap().as_str(),
            "https://x.io/"
        );
    }

    #[test]
    fn connected_links_are_filtered() {
        let base = "https://cme.x.io";
        let users = parse_connected(
            base,
            vec![
                "https://cme.x.io/join?user=me&call=bob&room=public".into(),
                "https://cme.x.io/join?user=me&call=alice&room=public&password=pw".into(),
                "https://evil.io/join?user=me&call=mallory".into(),
                "javascript:alert(1)".into(),
                "https://cme.x.io/join?user=me&call=x".into(),
                "https://cme.x.io/join?user=me".into(),
                "https://cme.x.io/join?user=me&call=bob&room=public".into(),
            ],
        );
        let names: Vec<&str> = users.iter().map(|u| u.user.as_str()).collect();
        assert_eq!(names, ["alice", "bob"]);
        assert!(users[0].call_url.contains("password=pw"));
    }
}
