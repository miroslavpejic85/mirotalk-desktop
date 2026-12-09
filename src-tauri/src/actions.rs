//! Actions shared by the tray menu, global shortcut and UI commands.

use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_autostart::ManagerExt as _;
use tauri_plugin_clipboard_manager::ClipboardExt;
use tauri_plugin_global_shortcut::GlobalShortcutExt;
use tauri_plugin_notification::NotificationExt;
use tauri_plugin_opener::OpenerExt;

use crate::catalog;
use crate::model::{new_id, Instance, RecentMeeting, StatusChecks};
use crate::net::{self, Health, StatusReport};
use crate::state::AppState;
use crate::urls::{self, MeetingLinks, MeetingOptions};
use crate::{tray, window};

pub fn notify(app: &AppHandle, title: &str, body: &str) {
    if !app.state::<AppState>().config().settings.notifications {
        return;
    }
    if let Err(e) = app.notification().builder().title(title).body(body).show() {
        log::warn!("notification failed: {e}");
    }
}

/// Opens an already validated URL with the system default handler.
pub fn open_validated(app: &AppHandle, url: &str) -> Result<(), String> {
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| format!("Cannot open link: {e}"))
}

pub fn copy(app: &AppHandle, text: &str) -> Result<(), String> {
    app.clipboard()
        .write_text(text)
        .map_err(|e| format!("Cannot copy: {e}"))
}

pub fn meeting_options(
    app: &AppHandle,
    audio: Option<bool>,
    video: Option<bool>,
) -> MeetingOptions {
    let s = app.state::<AppState>().config().settings;
    MeetingOptions {
        name: s.display_name,
        audio: audio.unwrap_or(s.default_audio),
        video: video.unwrap_or(s.default_video),
    }
}

/// Opens a meeting in the browser and records it in "Recent".
pub fn start_meeting(
    app: &AppHandle,
    inst: &Instance,
    room: &str,
    opts: &MeetingOptions,
) -> Result<MeetingLinks, String> {
    let links =
        urls::build_meeting(inst.kind, &inst.base_url, room, opts).map_err(|e| e.to_string())?;
    open_validated(app, &links.join_url)?;
    record_recent(app, Some(inst), Some(room), &links.invite_url);
    Ok(links)
}

pub fn record_recent(app: &AppHandle, inst: Option<&Instance>, room: Option<&str>, url: &str) {
    let entry = RecentMeeting {
        id: new_id(),
        instance_id: inst.map(|i| i.id.clone()),
        kind: inst.map(|i| i.kind),
        label: inst.map_or_else(|| host_label(url), |i| i.name.clone()),
        room: room.map(str::to_string),
        url: url.to_string(),
        at: net::now_ms(),
    };
    let state = app.state::<AppState>();
    if let Err(e) = state.update(app, |cfg| {
        cfg.push_recent(entry);
        Ok(())
    }) {
        log::warn!("cannot save recent meeting: {e}");
    }
}

fn host_label(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(str::to_string))
        .unwrap_or_else(|| "Meeting".into())
}

/// Tray "Start instant meeting": default server, new room, open it and copy
/// the invite link - no window needed.
pub fn instant_meeting(app: &AppHandle) {
    let cfg = app.state::<AppState>().config();
    let Some(inst) = cfg.default_meeting_instance().cloned() else {
        window::show_view(app, "create");
        return;
    };
    let opts = meeting_options(app, None, None);
    match start_meeting(app, &inst, &urls::generate_room(), &opts) {
        Ok(links) => {
            let copied = copy(app, &links.invite_url).is_ok();
            let body = if copied {
                format!("{} - invite link copied to clipboard", inst.name)
            } else {
                inst.name.clone()
            };
            notify(app, "Meeting started", &body);
        }
        Err(e) => notify(app, "Could not start meeting", &e),
    }
}

pub fn apply_shortcut(app: &AppHandle, accelerator: &str) -> Result<(), String> {
    let gs = app.global_shortcut();
    gs.unregister_all().map_err(|e| e.to_string())?;
    let result = if accelerator.trim().is_empty() {
        Ok(())
    } else {
        gs.register(accelerator.trim())
            .map_err(|e| format!("Shortcut \"{accelerator}\" unavailable: {e}"))
    };
    *app.state::<AppState>().shortcut_error.lock().expect("lock") = result.clone().err();
    result
}

pub fn apply_autostart(app: &AppHandle, enabled: bool) -> Result<(), String> {
    let auto = app.autolaunch();
    if auto.is_enabled().unwrap_or(false) == enabled {
        return Ok(());
    }
    let result = if enabled {
        auto.enable()
    } else {
        auto.disable()
    };
    result.map_err(|e| format!("Cannot change launch at login: {e}"))
}

/// Probes the given instances (all when `ids` is None) concurrently.
/// In background mode, online/offline transitions raise a notification.
pub async fn check_statuses(
    app: &AppHandle,
    ids: Option<Vec<String>>,
    notify_changes: bool,
) -> Vec<StatusReport> {
    let state = app.state::<AppState>();
    let cfg = state.config();
    let targets: Vec<Instance> = cfg
        .instances
        .into_iter()
        .filter(|i| ids.as_ref().is_none_or(|ids| ids.contains(&i.id)))
        .collect();
    let client = state.http.clone();
    let handles: Vec<_> = targets
        .iter()
        .cloned()
        .map(|inst| {
            let client = client.clone();
            tauri::async_runtime::spawn(async move { net::check(&client, &inst).await })
        })
        .collect();
    let mut reports = Vec::with_capacity(handles.len());
    for handle in handles {
        if let Ok(report) = handle.await {
            reports.push(report);
        }
    }

    let mut changes = Vec::new();
    {
        let mut statuses = state.statuses.lock().expect("status lock");
        for report in &reports {
            let previous = statuses.insert(report.id.clone(), report.clone());
            if let Some(prev) = previous {
                if prev.status != report.status
                    && report.status != Health::Unknown
                    && prev.status != Health::Unknown
                {
                    changes.push(report.clone());
                }
            }
        }
        let online = statuses
            .values()
            .filter(|r| r.status == Health::Online)
            .count();
        tray::set_tooltip(
            app,
            &format!(
                "MiroTalk Desktop - {online}/{} servers online",
                statuses.len()
            ),
        );
    }
    if notify_changes {
        for change in changes {
            if let Some(inst) = targets.iter().find(|i| i.id == change.id) {
                let what = if change.status == Health::Online {
                    "is back online"
                } else {
                    "is offline"
                };
                notify(
                    app,
                    &inst.name,
                    &format!("{} {what}", catalog::get(inst.kind).label),
                );
            }
        }
    }
    let _ = app.emit("status", &reports);
    reports
}

/// Background monitoring, only active when the user enabled it.
pub fn spawn_monitor(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            let settings = app.state::<AppState>().config().settings;
            if settings.status_checks == StatusChecks::Background {
                check_statuses(&app, None, true).await;
                tokio::time::sleep(Duration::from_secs(
                    u64::from(settings.check_interval_min) * 60,
                ))
                .await;
            } else {
                tokio::time::sleep(Duration::from_secs(30)).await;
            }
        }
    });
}
