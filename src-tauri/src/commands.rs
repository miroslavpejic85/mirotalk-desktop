//! IPC commands exposed to the popup UI.
//!
//! The webview is treated as untrusted input: every command re-validates
//! what it receives, URLs are only ever opened through `urls` checks, and
//! secrets flow in (set/delete) but never back out.

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_opener::OpenerExt;

use crate::actions;
use crate::catalog::{self, AuthKind, Capability, ServiceKind, ServiceType, CATALOG};
use crate::model::{
    self, clean_label, validate_link_target, Config, Instance, LinkKind, QuickLink, Settings,
};
use crate::net::{self, OnlineUser, StatusReport};
use crate::secrets;
use crate::state::AppState;
use crate::urls::{self, JoinInput, MeetingLinks};
use crate::window;

type CmdResult<T> = Result<T, String>;

const API_KEY_MAX: usize = 512;
const COPY_MAX: usize = 8192;

fn state(app: &AppHandle) -> tauri::State<'_, AppState> {
    app.state::<AppState>()
}

fn find_instance(app: &AppHandle, id: &str) -> CmdResult<Instance> {
    state(app)
        .config()
        .instance(id)
        .cloned()
        .ok_or_else(|| "Server not found".into())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    version: &'static str,
    platform: &'static str,
    config: Config,
    catalog: &'static [ServiceType],
    statuses: Vec<StatusReport>,
    shortcut_error: Option<String>,
}

#[tauri::command]
pub fn get_state(app: AppHandle) -> Snapshot {
    let st = state(&app);
    let statuses: Vec<StatusReport> = st
        .statuses
        .lock()
        .expect("lock")
        .values()
        .cloned()
        .collect();
    let shortcut_error = st.shortcut_error.lock().expect("lock").clone();
    Snapshot {
        version: env!("CARGO_PKG_VERSION"),
        platform: std::env::consts::OS,
        config: st.config(),
        catalog: CATALOG,
        statuses,
        shortcut_error,
    }
}

#[tauri::command]
pub fn save_settings(app: AppHandle, settings: Settings) -> CmdResult<()> {
    let st = state(&app);
    let old = st.config().settings;
    if settings.shortcut.trim() != old.shortcut.trim() {
        if let Err(e) = actions::apply_shortcut(&app, &settings.shortcut) {
            let _ = actions::apply_shortcut(&app, &old.shortcut);
            return Err(e);
        }
    }
    if settings.autostart != app.autolaunch().is_enabled().unwrap_or(false) {
        actions::apply_autostart(&app, settings.autostart)?;
    }
    st.update(&app, |cfg| {
        cfg.settings = Settings {
            shortcut: settings.shortcut.trim().to_string(),
            ..settings
        };
        *cfg = std::mem::take(cfg).sanitize();
        Ok(())
    })
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceInput {
    id: Option<String>,
    name: String,
    kind: ServiceKind,
    base_url: String,
    /// `None` keeps the stored key, `""` deletes it, anything else replaces it.
    api_key: Option<String>,
}

#[tauri::command]
pub fn save_instance(app: AppHandle, input: InstanceInput) -> CmdResult<Instance> {
    let name = clean_label(&input.name)?;
    let base_url =
        urls::normalize_base_url(input.kind, &input.base_url).map_err(|e| e.to_string())?;
    let st = state(&app);
    let existing = input
        .id
        .as_deref()
        .and_then(|id| st.config().instance(id).cloned());
    if input.id.is_some() && existing.is_none() {
        return Err("Server not found".into());
    }
    let id = existing
        .as_ref()
        .map_or_else(model::new_id, |i| i.id.clone());
    let supports_key = catalog::get(input.kind).auth == AuthKind::ApiKeyOptional;

    let mut has_api_key = existing.as_ref().is_some_and(|i| i.has_api_key) && supports_key;
    match input.api_key.as_deref().map(str::trim) {
        Some(key) if !key.is_empty() && supports_key => {
            if key.len() > API_KEY_MAX || key.chars().any(char::is_control) {
                return Err("Invalid API key".into());
            }
            secrets::set(&id, key)?;
            has_api_key = true;
        }
        Some(_) => {
            secrets::delete(&id)?;
            has_api_key = false;
        }
        None if !supports_key => {
            let _ = secrets::delete(&id);
        }
        None => {}
    }

    let inst = Instance {
        id: id.clone(),
        name,
        kind: input.kind,
        base_url,
        has_api_key,
    };
    let saved = inst.clone();
    st.update(&app, move |cfg| {
        match cfg.instances.iter().position(|i| i.id == id) {
            Some(pos) => cfg.instances[pos] = inst,
            None if cfg.instances.len() >= model::MAX_INSTANCES => {
                return Err("Too many servers".into())
            }
            None => cfg.instances.push(inst),
        }
        Ok(())
    })?;
    st.statuses.lock().expect("lock").remove(&saved.id);
    Ok(saved)
}

#[tauri::command]
pub fn delete_instance(app: AppHandle, id: String) -> CmdResult<()> {
    let st = state(&app);
    st.update(&app, |cfg| {
        cfg.instances.retain(|i| i.id != id);
        if cfg.settings.default_instance.as_deref() == Some(id.as_str()) {
            cfg.settings.default_instance = None;
        }
        Ok(())
    })?;
    st.statuses.lock().expect("lock").remove(&id);
    if let Err(e) = secrets::delete(&id) {
        log::warn!("{e}");
    }
    Ok(())
}

/// Reorders servers or quick links (`list` is "instances" or "links").
#[tauri::command]
pub fn move_item(app: AppHandle, list: String, id: String, offset: i32) -> CmdResult<()> {
    fn shift<T>(items: &mut [T], pos: usize, offset: i32) {
        let target = (pos as i64 + i64::from(offset)).clamp(0, items.len() as i64 - 1) as usize;
        if target != pos {
            items.swap(pos, target);
        }
    }
    state(&app).update(&app, |cfg| {
        match list.as_str() {
            "instances" => {
                let pos = cfg
                    .instances
                    .iter()
                    .position(|i| i.id == id)
                    .ok_or("Not found")?;
                shift(&mut cfg.instances, pos, offset);
            }
            "links" => {
                let pos = cfg
                    .quick_links
                    .iter()
                    .position(|l| l.id == id)
                    .ok_or("Not found")?;
                shift(&mut cfg.quick_links, pos, offset);
            }
            _ => return Err("Unknown list".into()),
        }
        Ok(())
    })
}

#[tauri::command]
pub fn open_instance(app: AppHandle, id: String) -> CmdResult<()> {
    let inst = find_instance(&app, &id)?;
    let url = urls::normalize_base_url(inst.kind, &inst.base_url).map_err(|e| e.to_string())?;
    actions::open_validated(&app, &format!("{url}/"))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LinkInput {
    id: Option<String>,
    name: String,
    kind: LinkKind,
    target: String,
}

#[tauri::command]
pub fn save_quick_link(app: AppHandle, input: LinkInput) -> CmdResult<QuickLink> {
    let link = QuickLink {
        id: input.id.clone().unwrap_or_else(model::new_id),
        name: clean_label(&input.name)?,
        kind: input.kind,
        target: validate_link_target(input.kind, &input.target)?,
    };
    let saved = link.clone();
    state(&app).update(&app, move |cfg| {
        match cfg.quick_links.iter().position(|l| l.id == link.id) {
            Some(pos) => cfg.quick_links[pos] = link,
            None if input.id.is_some() => return Err("Link not found".into()),
            None if cfg.quick_links.len() >= model::MAX_LINKS => {
                return Err("Too many links".into())
            }
            None => cfg.quick_links.push(link),
        }
        Ok(())
    })?;
    Ok(saved)
}

#[tauri::command]
pub fn delete_quick_link(app: AppHandle, id: String) -> CmdResult<()> {
    state(&app).update(&app, |cfg| {
        cfg.quick_links.retain(|l| l.id != id);
        Ok(())
    })
}

#[tauri::command]
pub fn open_quick_link(app: AppHandle, id: String) -> CmdResult<()> {
    let link = state(&app)
        .config()
        .quick_links
        .into_iter()
        .find(|l| l.id == id)
        .ok_or("Link not found")?;
    let target = validate_link_target(link.kind, &link.target)?;
    match link.kind {
        LinkKind::Url => actions::open_validated(&app, &target),
        LinkKind::App => app
            .opener()
            .open_path(&target, None::<&str>)
            .map_err(|e| format!("Cannot launch application: {e}")),
    }
}

fn meeting_instance(app: &AppHandle, id: &str) -> CmdResult<Instance> {
    let inst = find_instance(app, id)?;
    if !catalog::get(inst.kind).has(Capability::CreateMeeting) {
        return Err(format!("{} cannot host meetings", inst.name));
    }
    Ok(inst)
}

/// Links for a (new or given) room, without opening anything - used to copy
/// or share the invite before starting.
#[tauri::command]
pub fn meeting_links(
    app: AppHandle,
    instance_id: String,
    room: Option<String>,
) -> CmdResult<MeetingLinks> {
    let inst = meeting_instance(&app, &instance_id)?;
    let room = room
        .map(|r| r.trim().to_string())
        .filter(|r| !r.is_empty())
        .unwrap_or_else(urls::generate_room);
    let opts = actions::meeting_options(&app, None, None);
    urls::build_meeting(inst.kind, &inst.base_url, &room, &opts).map_err(|e| e.to_string())
}

fn invite_qr_code(url: &str) -> CmdResult<qrcode::QrCode> {
    if url.len() > COPY_MAX {
        return Err("Link too long".into());
    }
    let url = urls::validate_external(url, false).map_err(|e| e.to_string())?;
    qrcode::QrCode::new(url.as_bytes()).map_err(|e| format!("Cannot generate QR code: {e}"))
}

/// SVG QR code (dark on white, with quiet zone) for a web invite link.
#[tauri::command]
pub fn invite_qr(url: String) -> CmdResult<String> {
    Ok(invite_qr_code(&url)?
        .render::<qrcode::render::svg::Color>()
        .module_dimensions(1, 1)
        .build())
}

#[tauri::command]
pub fn start_meeting(
    app: AppHandle,
    instance_id: String,
    room: String,
    audio: Option<bool>,
    video: Option<bool>,
) -> CmdResult<MeetingLinks> {
    let inst = meeting_instance(&app, &instance_id)?;
    let opts = actions::meeting_options(&app, audio, video);
    actions::start_meeting(&app, &inst, room.trim(), &opts)
}

#[tauri::command]
pub fn join_meeting(
    app: AppHandle,
    input: String,
    instance_id: Option<String>,
    audio: Option<bool>,
    video: Option<bool>,
) -> CmdResult<()> {
    match urls::parse_join_input(&input).map_err(|e| e.to_string())? {
        JoinInput::Link(url) => {
            let cfg = state(&app).config();
            let inst = cfg
                .instances
                .iter()
                .find(|i| urls::belongs_to(&i.base_url, &url));
            let room = inst.and_then(|i| urls::extract_room(i.kind, &url));
            actions::open_validated(&app, &url)?;
            // Store the clean invite link when the room is known, so a pasted
            // link's personal parameters (name, passwords) are not kept.
            let recent_url = match (inst, &room) {
                (Some(i), Some(r)) => {
                    urls::build_meeting(i.kind, &i.base_url, r, &Default::default())
                        .map(|l| l.invite_url)
                        .unwrap_or(url)
                }
                _ => url,
            };
            actions::record_recent(&app, inst, room.as_deref(), &recent_url);
            Ok(())
        }
        JoinInput::Room(room) => {
            let id = instance_id.ok_or("Choose a server for this room")?;
            let inst = meeting_instance(&app, &id)?;
            let opts = actions::meeting_options(&app, audio, video);
            actions::start_meeting(&app, &inst, &room, &opts).map(|_| ())
        }
    }
}

#[tauri::command]
pub fn rejoin_recent(app: AppHandle, id: String) -> CmdResult<()> {
    let cfg = state(&app).config();
    let entry = cfg
        .recent
        .iter()
        .find(|r| r.id == id)
        .ok_or("Meeting not found")?;
    let inst = entry.instance_id.as_deref().and_then(|i| cfg.instance(i));
    if let (Some(inst), Some(room)) = (inst, entry.room.as_deref()) {
        if catalog::get(inst.kind).has(Capability::JoinMeeting) {
            let opts = actions::meeting_options(&app, None, None);
            return actions::start_meeting(&app, inst, room, &opts).map(|_| ());
        }
    }
    let url = urls::validate_external(&entry.url, false).map_err(|e| e.to_string())?;
    actions::open_validated(&app, &url)?;
    actions::record_recent(&app, inst, entry.room.as_deref(), &url);
    Ok(())
}

#[tauri::command]
pub fn remove_recent(app: AppHandle, id: Option<String>) -> CmdResult<()> {
    state(&app).update(&app, |cfg| {
        match id {
            Some(id) => cfg.recent.retain(|r| r.id != id),
            None => cfg.recent.clear(),
        }
        Ok(())
    })
}

#[tauri::command]
pub async fn check_status(
    app: AppHandle,
    ids: Option<Vec<String>>,
) -> CmdResult<Vec<StatusReport>> {
    Ok(actions::check_statuses(&app, ids, false).await)
}

#[tauri::command]
pub async fn callme_online(app: AppHandle, instance_id: String) -> CmdResult<Vec<OnlineUser>> {
    let inst = find_instance(&app, &instance_id)?;
    if !catalog::get(inst.kind).has(Capability::Presence) {
        return Err("This service has no presence API".into());
    }
    let key = secrets::get(&inst.id)?.ok_or("Add the server's API key to see who is online")?;
    let me = state(&app).config().settings.display_name;
    urls::validate_room(ServiceKind::Callme, &me).map_err(|_| {
        "Set a display name of 3-36 letters, digits or . _ @ - in Settings to call people"
    })?;
    let client = state(&app).http.clone();
    net::callme_online(&client, &inst, &key, &me).await
}

#[tauri::command]
pub fn callme_call(app: AppHandle, instance_id: String, url: String) -> CmdResult<()> {
    let inst = find_instance(&app, &instance_id)?;
    let url = urls::validate_external(&url, false).map_err(|e| e.to_string())?;
    if !urls::belongs_to(&inst.base_url, &url) {
        return Err("Call link does not belong to this server".into());
    }
    actions::open_validated(&app, &url)
}

#[tauri::command]
pub fn copy_text(app: AppHandle, text: String) -> CmdResult<()> {
    if text.len() > COPY_MAX {
        return Err("Text too long".into());
    }
    actions::copy(&app, &text)
}

/// Opens a web link (docs, invite links) after validation.
#[tauri::command]
pub fn open_link(app: AppHandle, url: String) -> CmdResult<()> {
    let url = urls::validate_external(&url, false).map_err(|e| e.to_string())?;
    actions::open_validated(&app, &url)
}

/// "Share by email": opens the default mail client with a ready invite.
#[tauri::command]
pub fn share_email(app: AppHandle, url: String, service: String) -> CmdResult<()> {
    let url = urls::validate_external(&url, false).map_err(|e| e.to_string())?;
    let service = clean_label(&service).unwrap_or_else(|_| "MiroTalk".into());
    let mut mailto = url::Url::parse("mailto:").expect("static url");
    mailto
        .query_pairs_mut()
        .append_pair("subject", &format!("Join my {service} meeting"))
        .append_pair("body", &format!("Join my meeting:\n{url}\n"));
    // mailto bodies conventionally use %20, not '+', for spaces.
    let link = mailto.as_str().replace('+', "%20");
    app.opener()
        .open_url(link, None::<&str>)
        .map_err(|e| format!("Cannot open mail client: {e}"))
}

#[tauri::command]
pub fn hide_window(app: AppHandle) {
    window::hide(&app);
    crate::first_hide_hint(&app);
}

#[tauri::command]
pub fn quit_app(app: AppHandle) {
    app.exit(0);
}

#[cfg(test)]
mod tests {
    use super::{invite_qr, invite_qr_code};

    #[test]
    fn invite_qr_encodes_the_exact_link() {
        for url in [
            "https://sfu.mirotalk.com/join/Daily%20Standup",
            "https://example.com/home?id=room-123",
            "https://example.com/?room=caf%C3%A9",
        ] {
            let code = invite_qr_code(url).unwrap();
            let width = code.width();
            let scale = 4;
            let size = (width + 8) * scale;
            let mut image = vec![255; size * size];
            for (i, color) in code.to_colors().iter().enumerate() {
                if *color == qrcode::Color::Dark {
                    let (x, y) = (i % width, i / width);
                    for dy in 0..scale {
                        for dx in 0..scale {
                            image[((y + 4) * scale + dy) * size + (x + 4) * scale + dx] = 0;
                        }
                    }
                }
            }
            let mut decoder = quircs::Quirc::default();
            let decoded = decoder
                .identify(size, size, &image)
                .next()
                .unwrap()
                .unwrap()
                .decode()
                .unwrap();
            assert_eq!(decoded.payload, url.as_bytes());
        }
    }

    #[test]
    fn invite_qr_renders_svg_and_rejects_bad_input() {
        let svg = invite_qr("https://example.com/join/r1".into()).unwrap();
        assert!(svg.contains("<svg") && svg.contains("viewBox"));
        assert!(invite_qr("javascript:alert(1)".into()).is_err());
        assert!(invite_qr(format!("https://example.com/{}", "x".repeat(10_000))).is_err());
        // Within the length cap, but beyond QR capacity.
        assert!(invite_qr(format!("https://example.com/{}", "x".repeat(5_000))).is_err());
    }
}
