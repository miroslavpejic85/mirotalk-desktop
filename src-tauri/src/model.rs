//! Persistent configuration model.
//!
//! The config file never contains secrets: API keys live in the OS keychain
//! (see `secrets.rs`) and instances only record *whether* one is stored.

use std::collections::HashSet;

use serde::{Deserialize, Serialize};

use crate::catalog::ServiceKind;
use crate::urls;

pub const CONFIG_VERSION: u32 = 1;
pub const MAX_INSTANCES: usize = 50;
pub const MAX_LINKS: usize = 50;
pub const MAX_RECENT: usize = 20;
pub const LABEL_MAX: usize = 40;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

/// When server status is probed. Defaults to "only while the popup is open"
/// so the app makes no network requests in the background unless asked to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum StatusChecks {
    Off,
    #[default]
    OnOpen,
    Background,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    pub theme: Theme,
    pub display_name: String,
    pub autostart: bool,
    /// Global shortcut accelerator, e.g. `CommandOrControl+Shift+M`. Empty disables it.
    pub shortcut: String,
    pub hide_on_blur: bool,
    pub notifications: bool,
    pub status_checks: StatusChecks,
    pub check_interval_min: u32,
    pub default_audio: bool,
    pub default_video: bool,
    pub default_instance: Option<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: Theme::System,
            display_name: String::new(),
            autostart: false,
            shortcut: "CommandOrControl+Shift+M".into(),
            hide_on_blur: true,
            notifications: true,
            status_checks: StatusChecks::OnOpen,
            check_interval_min: 5,
            default_audio: true,
            default_video: true,
            default_instance: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Instance {
    pub id: String,
    pub name: String,
    pub kind: ServiceKind,
    pub base_url: String,
    #[serde(default)]
    pub has_api_key: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LinkKind {
    /// A web page or a known app scheme (`zoommtg:`, `msteams:` ...).
    Url,
    /// A locally installed application (absolute path).
    App,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuickLink {
    pub id: String,
    pub name: String,
    pub kind: LinkKind,
    pub target: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RecentMeeting {
    pub id: String,
    pub instance_id: Option<String>,
    pub kind: Option<ServiceKind>,
    pub label: String,
    pub room: Option<String>,
    /// Shareable link (never contains the user's name or media prefs).
    pub url: String,
    /// Unix epoch, milliseconds.
    pub at: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Config {
    pub version: u32,
    pub settings: Settings,
    pub instances: Vec<Instance>,
    pub quick_links: Vec<QuickLink>,
    pub recent: Vec<RecentMeeting>,
    pub tray_hint_shown: bool,
}

pub fn new_id() -> String {
    uuid::Uuid::new_v4().simple().to_string()
}

fn instance(kind: ServiceKind, name: &str, url: &str) -> Instance {
    Instance {
        id: new_id(),
        name: name.into(),
        kind,
        base_url: url.into(),
        has_api_key: false,
    }
}

fn link(name: &str, target: &str) -> QuickLink {
    QuickLink {
        id: new_id(),
        name: name.into(),
        kind: LinkKind::Url,
        target: target.into(),
    }
}

impl Default for Config {
    /// First-run config: the public MiroTalk demo servers so the app works out
    /// of the box. They are ordinary, editable entries - self-hosted servers
    /// are added the same way and nothing assumes the official instances.
    fn default() -> Self {
        Self {
            version: CONFIG_VERSION,
            settings: Settings::default(),
            instances: vec![
                instance(ServiceKind::Sfu, "MiroTalk SFU", "https://sfu.mirotalk.com"),
                instance(ServiceKind::P2p, "MiroTalk P2P", "https://p2p.mirotalk.com"),
                instance(ServiceKind::C2c, "MiroTalk C2C", "https://c2c.mirotalk.com"),
            ],
            quick_links: vec![
                link("Google Meet", "https://meet.google.com/"),
                link("Zoom", "https://zoom.us/join"),
                link("Microsoft Teams", "https://teams.microsoft.com/"),
            ],
            recent: Vec::new(),
            tray_hint_shown: false,
        }
    }
}

pub fn clean_label(input: &str) -> Result<String, String> {
    let label: String = input
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(LABEL_MAX)
        .collect();
    if label.is_empty() {
        Err("Name is required".into())
    } else {
        Ok(label)
    }
}

pub fn validate_link_target(kind: LinkKind, target: &str) -> Result<String, String> {
    match kind {
        LinkKind::Url => urls::validate_external(target, true).map_err(|e| e.to_string()),
        LinkKind::App => {
            let path = std::path::Path::new(target.trim());
            if !path.is_absolute() {
                return Err("Application path must be absolute".into());
            }
            if !path.exists() {
                return Err("Application not found at this path".into());
            }
            Ok(path.to_string_lossy().into_owned())
        }
    }
}

impl Config {
    /// Repairs a config loaded from disk: drops entries that no longer pass
    /// validation (e.g. edited by hand), dedupes ids and enforces limits.
    pub fn sanitize(mut self) -> Self {
        self.version = CONFIG_VERSION;
        let mut seen = HashSet::new();
        self.instances.retain_mut(|i| {
            let Ok(url) = urls::normalize_base_url(i.kind, &i.base_url) else {
                return false;
            };
            i.base_url = url;
            i.name = clean_label(&i.name).unwrap_or_else(|_| "Server".into());
            seen.insert(i.id.clone())
        });
        self.instances.truncate(MAX_INSTANCES);

        let mut seen = HashSet::new();
        self.quick_links.retain_mut(|l| {
            let valid = match l.kind {
                // App paths may live on a drive that is not mounted right now.
                LinkKind::App => std::path::Path::new(&l.target).is_absolute(),
                LinkKind::Url => urls::validate_external(&l.target, true).is_ok(),
            };
            valid && seen.insert(l.id.clone())
        });
        self.quick_links.truncate(MAX_LINKS);

        self.recent
            .retain(|r| urls::validate_external(&r.url, false).is_ok());
        self.recent.sort_by_key(|r| std::cmp::Reverse(r.at));
        self.recent.truncate(MAX_RECENT);

        let s = &mut self.settings;
        s.check_interval_min = s.check_interval_min.clamp(1, 60);
        s.display_name = s
            .display_name
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(urls::NAME_MAX)
            .collect();
        if let Some(id) = &s.default_instance {
            if !self.instances.iter().any(|i| &i.id == id) {
                s.default_instance = None;
            }
        }
        self
    }

    pub fn instance(&self, id: &str) -> Option<&Instance> {
        self.instances.iter().find(|i| i.id == id)
    }

    /// The configured default meeting server, or the first one able to host meetings.
    pub fn default_meeting_instance(&self) -> Option<&Instance> {
        use crate::catalog::{get, Capability};
        let can_meet = |i: &&Instance| get(i.kind).has(Capability::CreateMeeting);
        self.settings
            .default_instance
            .as_deref()
            .and_then(|id| self.instance(id))
            .filter(can_meet)
            .or_else(|| self.instances.iter().find(can_meet))
    }

    pub fn push_recent(&mut self, mut entry: RecentMeeting) {
        // Re-joining the same meeting moves it to the top instead of duplicating it.
        if let Some(pos) = self.recent.iter().position(|r| r.url == entry.url) {
            entry.id = self.recent.remove(pos).id;
        }
        self.recent.insert(0, entry);
        self.recent.truncate(MAX_RECENT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_survive_sanitize() {
        let cfg = Config::default();
        assert_eq!(cfg.clone().sanitize(), cfg);
    }

    #[test]
    fn sanitize_drops_invalid_and_duplicate_entries() {
        let mut cfg = Config::default();
        let dup = cfg.instances[0].clone();
        cfg.instances.push(dup);
        cfg.instances
            .push(instance(ServiceKind::Sfu, "Bad", "javascript:alert(1)"));
        cfg.instances
            .push(instance(ServiceKind::Sfu, "Insecure", "http://example.com"));
        cfg.quick_links.push(link("Evil", "file:///etc/passwd"));
        cfg.settings.check_interval_min = 0;
        cfg.settings.default_instance = Some("missing".into());
        let cfg = cfg.sanitize();
        assert_eq!(cfg.instances.len(), 3);
        assert_eq!(cfg.quick_links.len(), 3);
        assert_eq!(cfg.settings.check_interval_min, 1);
        assert_eq!(cfg.settings.default_instance, None);
    }

    #[test]
    fn unknown_and_missing_fields_use_defaults() {
        let cfg: Config =
            serde_json::from_str(r#"{"settings":{"theme":"dark"},"extra":1}"#).unwrap();
        assert_eq!(cfg.settings.theme, Theme::Dark);
        assert!(cfg.settings.hide_on_blur);
        // Missing sections fall back to first-run defaults; explicit empty lists stay empty.
        assert_eq!(cfg.instances.len(), Config::default().instances.len());
        let cfg: Config = serde_json::from_str(r#"{"instances":[]}"#).unwrap();
        assert!(cfg.instances.is_empty());
    }

    #[test]
    fn recent_dedupes_and_caps() {
        let mut cfg = Config::default();
        let entry = |n: u64| RecentMeeting {
            id: new_id(),
            instance_id: None,
            kind: None,
            label: "x".into(),
            room: None,
            url: format!("https://x.io/join/{}", n % 25),
            at: n,
        };
        for n in 0..30 {
            cfg.push_recent(entry(n));
        }
        assert_eq!(cfg.recent.len(), MAX_RECENT);
        let first_id = cfg.recent[5].id.clone();
        let url = cfg.recent[5].url.clone();
        cfg.push_recent(RecentMeeting {
            url: url.clone(),
            ..entry(99)
        });
        assert_eq!(cfg.recent[0].url, url);
        assert_eq!(cfg.recent[0].id, first_id);
        assert_eq!(cfg.recent.iter().filter(|r| r.url == url).count(), 1);
    }

    #[test]
    fn default_meeting_instance_skips_open_only_services() {
        let mut cfg = Config::default();
        let web = instance(ServiceKind::Web, "Web", "https://w.io");
        cfg.settings.default_instance = Some(web.id.clone());
        cfg.instances.insert(0, web);
        assert_eq!(
            cfg.default_meeting_instance().unwrap().kind,
            ServiceKind::Sfu
        );
    }
}
