//! MiroTalk Desktop - a lightweight tray companion for the MiroTalk ecosystem.
//!
//! Module map:
//! * `catalog`  - data-driven descriptors of each MiroTalk project type
//! * `urls`     - URL validation, room rules and meeting link builders
//! * `model`    - persistent config model; `store` reads/writes it
//! * `secrets`  - API keys in the OS credential store
//! * `net`      - status probes and the CME presence API
//! * `state`    - shared app state; `window`/`tray` - the desktop shell
//! * `actions`  - behavior shared by tray, shortcut and UI; `commands` - IPC

mod actions;
mod catalog;
mod commands;
mod model;
mod net;
mod secrets;
mod state;
mod store;
mod tray;
mod urls;
mod window;

use tauri::{Manager, WindowEvent};
use tauri_plugin_global_shortcut::ShortcutState;

use state::AppState;

/// Passed by the autostart entry so login launches stay in the tray.
const MINIMIZED_ARG: &str = "--minimized";

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Must be first: a second launch just re-opens the existing popup.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            window::show(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![MINIMIZED_ARG]),
        ))
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state() == ShortcutState::Pressed {
                        window::toggle(app);
                    }
                })
                .build(),
        )
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let dir = app.path().app_config_dir()?;
            app.manage(AppState::new(store::config_path(&dir)));

            let handle = app.handle().clone();
            tray::build(&handle)?;

            let settings = handle.state::<AppState>().config().settings;
            if let Err(e) = actions::apply_shortcut(&handle, &settings.shortcut) {
                log::warn!("{e}");
            }
            if let Err(e) = actions::apply_autostart(&handle, settings.autostart) {
                log::warn!("{e}");
            }
            actions::spawn_monitor(handle.clone());

            if !std::env::args().any(|a| a == MINIMIZED_ARG) {
                window::show(&handle);
            }
            Ok(())
        })
        .on_window_event(|win, event| {
            let app = win.app_handle();
            match event {
                // Closing the popup keeps the app running in the tray.
                WindowEvent::CloseRequested { api, .. } => {
                    api.prevent_close();
                    window::hide(app);
                    first_hide_hint(app);
                }
                WindowEvent::Focused(false)
                    if app.state::<AppState>().config().settings.hide_on_blur =>
                {
                    window::hide(app);
                }
                _ => {}
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_state,
            commands::save_settings,
            commands::save_instance,
            commands::delete_instance,
            commands::move_item,
            commands::open_instance,
            commands::save_quick_link,
            commands::delete_quick_link,
            commands::open_quick_link,
            commands::meeting_links,
            commands::invite_qr,
            commands::start_meeting,
            commands::join_meeting,
            commands::rejoin_recent,
            commands::remove_recent,
            commands::check_status,
            commands::callme_online,
            commands::callme_call,
            commands::copy_text,
            commands::open_link,
            commands::share_email,
            commands::hide_window,
            commands::quit_app,
        ])
        .run(tauri::generate_context!())
        .expect("error while running MiroTalk Desktop");
}

/// Tells the user once that closing the window does not quit the app.
pub(crate) fn first_hide_hint(app: &tauri::AppHandle) {
    let state = app.state::<AppState>();
    if state.config().tray_hint_shown {
        return;
    }
    let _ = state.update(app, |cfg| {
        cfg.tray_hint_shown = true;
        Ok(())
    });
    actions::notify(
        app,
        "MiroTalk Desktop is still running",
        "Find it in the system tray. Use Quit from the tray menu to exit.",
    );
}
