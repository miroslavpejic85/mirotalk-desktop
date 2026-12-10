//! Service catalog: one data-driven descriptor per supported service type.
//!
//! Every MiroTalk project stays an independent server. The desktop app only
//! needs to know *how to talk to* each project: its public URL structure,
//! which unauthenticated path answers a liveness probe, and which optional
//! authenticated APIs exist. Those facts live here, verified against each
//! project's source (see docs/INTEGRATIONS.md), so adding a new project is a
//! matter of adding one descriptor plus its URL builder in `urls.rs`.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ServiceKind {
    Sfu,
    P2p,
    C2c,
    Bro,
    Callme,
    Lk,
    Web,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Capability {
    /// The service can be opened in the browser (every service).
    Open,
    /// The desktop app can generate a new room and its direct-join link.
    CreateMeeting,
    /// A room id can be turned into a direct-join link.
    JoinMeeting,
    /// The direct-join link accepts initial microphone/camera state.
    MediaOptions,
    /// Lists users online on the server (needs the server's API key).
    Presence,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum AuthKind {
    /// Everything the app uses is public.
    None,
    /// Core features are public; extra features need the server API key.
    ApiKeyOptional,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceType {
    pub kind: ServiceKind,
    pub label: &'static str,
    pub short: &'static str,
    pub description: &'static str,
    pub color: &'static str,
    /// Public demo instance; offered as a suggestion, never assumed.
    pub demo_url: Option<&'static str>,
    /// Unauthenticated path used for the online/offline probe, if any.
    pub health_path: Option<&'static str>,
    pub capabilities: &'static [Capability],
    pub auth: AuthKind,
    /// Project documentation; `None` hides the link (e.g. custom services).
    pub docs_url: Option<&'static str>,
}

impl ServiceType {
    pub fn has(&self, cap: Capability) -> bool {
        self.capabilities.contains(&cap)
    }
}

use Capability::*;

const MEETING: &[Capability] = &[Open, CreateMeeting, JoinMeeting, MediaOptions];

pub const CATALOG: &[ServiceType] = &[
    ServiceType {
        kind: ServiceKind::Sfu,
        label: "MiroTalk SFU",
        short: "SFU",
        description: "Scalable video meetings for large groups",
        color: "#7c5cff",
        demo_url: Some("https://sfu.mirotalk.com"),
        health_path: Some("/stats"),
        capabilities: MEETING,
        auth: AuthKind::None,
        docs_url: Some("https://docs.mirotalk.com/mirotalk-sfu/"),
    },
    ServiceType {
        kind: ServiceKind::P2p,
        label: "MiroTalk P2P",
        short: "P2P",
        description: "Peer-to-peer video calls for small groups",
        color: "#ff8a1f",
        demo_url: Some("https://p2p.mirotalk.com"),
        health_path: Some("/stats"),
        capabilities: MEETING,
        auth: AuthKind::None,
        docs_url: Some("https://docs.mirotalk.com/mirotalk-p2p/"),
    },
    ServiceType {
        kind: ServiceKind::C2c,
        label: "MiroTalk C2C",
        short: "C2C",
        description: "Cam-to-cam one-to-one calls",
        color: "#22b35e",
        demo_url: Some("https://c2c.mirotalk.com"),
        health_path: Some("/"),
        capabilities: &[Open, CreateMeeting, JoinMeeting],
        auth: AuthKind::None,
        docs_url: Some("https://docs.mirotalk.com/mirotalk-c2c/"),
    },
    ServiceType {
        kind: ServiceKind::Bro,
        label: "MiroTalk BRO",
        short: "BRO",
        description: "Live broadcasting to many viewers",
        color: "#ef4444",
        demo_url: Some("https://bro.mirotalk.com"),
        health_path: Some("/api/v1/config"),
        capabilities: &[Open, CreateMeeting, JoinMeeting],
        auth: AuthKind::None,
        docs_url: Some("https://docs.mirotalk.com/mirotalk-bro/"),
    },
    ServiceType {
        kind: ServiceKind::Callme,
        label: "MiroTalk CME",
        short: "CME",
        description: "Call people who are online by username",
        color: "#0ea5a4",
        demo_url: Some("https://cme.mirotalk.com"),
        health_path: Some("/"),
        capabilities: &[Open, CreateMeeting, JoinMeeting, Presence],
        auth: AuthKind::ApiKeyOptional,
        docs_url: Some("https://docs.mirotalk.com/mirotalk-cme/"),
    },
    ServiceType {
        kind: ServiceKind::Lk,
        label: "MiroTalk LK",
        short: "LK",
        description: "LiveKit-powered meetings",
        color: "#2563eb",
        demo_url: None,
        health_path: Some("/healthz"),
        capabilities: MEETING,
        auth: AuthKind::None,
        docs_url: Some("https://docs.mirotalk.com/mirotalk-lk/"),
    },
    ServiceType {
        kind: ServiceKind::Web,
        label: "MiroTalk WEB",
        short: "WEB",
        description: "Rooms, scheduling and user dashboard",
        color: "#4f46e5",
        demo_url: Some("https://webrtc.mirotalk.com"),
        health_path: Some("/"),
        capabilities: &[Open],
        auth: AuthKind::None,
        docs_url: Some("https://docs.mirotalk.com/mirotalk-web/"),
    },
    ServiceType {
        kind: ServiceKind::Custom,
        label: "Custom service",
        short: "WWW",
        description: "Any other web-based service you host",
        color: "#64748b",
        demo_url: None,
        health_path: Some("/"),
        capabilities: &[Open],
        auth: AuthKind::None,
        docs_url: None,
    },
];

pub fn get(kind: ServiceKind) -> &'static ServiceType {
    CATALOG
        .iter()
        .find(|t| t.kind == kind)
        .expect("every ServiceKind has a catalog entry")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_exactly_one_descriptor() {
        let kinds = [
            ServiceKind::Sfu,
            ServiceKind::P2p,
            ServiceKind::C2c,
            ServiceKind::Bro,
            ServiceKind::Callme,
            ServiceKind::Lk,
            ServiceKind::Web,
            ServiceKind::Custom,
        ];
        for kind in kinds {
            assert_eq!(
                CATALOG.iter().filter(|t| t.kind == kind).count(),
                1,
                "{kind:?}"
            );
        }
        assert_eq!(CATALOG.len(), kinds.len());
    }

    #[test]
    fn demo_urls_are_https() {
        for t in CATALOG {
            if let Some(url) = t.demo_url {
                assert!(url.starts_with("https://"), "{url}");
            }
        }
    }
}
