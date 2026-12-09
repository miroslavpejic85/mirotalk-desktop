//! System tray icon and its context menu.

use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::AppHandle;

use crate::{actions, window};

pub const TRAY_ID: &str = "main";

pub fn build(app: &AppHandle) -> tauri::Result<()> {
    let item = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
    let menu = Menu::with_items(
        app,
        &[
            &item("open", "Open MiroTalk Desktop")?,
            &PredefinedMenuItem::separator(app)?,
            &item("instant", "Start instant meeting")?,
            &item("join", "Join meeting…")?,
            &PredefinedMenuItem::separator(app)?,
            &item("settings", "Settings…")?,
            &item("quit", "Quit MiroTalk Desktop")?,
        ],
    )?;

    // macOS menu-bar icons are monochrome templates tinted by the system.
    let builder = if cfg!(target_os = "macos") {
        TrayIconBuilder::with_id(TRAY_ID).icon_templated(Image::from_bytes(include_bytes!(
            "../icons/tray-template.png"
        ))?)
    } else {
        TrayIconBuilder::with_id(TRAY_ID)
            .icon(Image::from_bytes(include_bytes!("../icons/tray.png"))?)
    };

    builder
        .tooltip("MiroTalk Desktop")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "open" => window::show(app),
            "instant" => actions::instant_meeting(app),
            "join" => window::show_view(app, "join"),
            "settings" => window::show_view(app, "settings"),
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                rect,
                ..
            } = event
            {
                window::toggle_from_tray(tray.app_handle(), rect);
            }
        })
        .build(app)?;
    Ok(())
}

pub fn set_tooltip(app: &AppHandle, text: &str) {
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        let _ = tray.set_tooltip(Some(text));
    }
}
