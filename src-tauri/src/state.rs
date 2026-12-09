//! Shared application state.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Instant;

use tauri::{AppHandle, Emitter};

use crate::model::Config;
use crate::net::StatusReport;
use crate::store;

#[derive(Default)]
pub struct PopupState {
    /// Last known tray icon rectangle, used to anchor the popup.
    pub tray_rect: Option<tauri::Rect>,
    /// When the popup was last hidden (to debounce tray clicks that blur it).
    pub hidden_at: Option<Instant>,
    pub positioned: bool,
}

pub struct AppState {
    config: Mutex<Config>,
    path: PathBuf,
    pub statuses: Mutex<HashMap<String, StatusReport>>,
    pub http: reqwest::Client,
    pub popup: Mutex<PopupState>,
    pub shortcut_error: Mutex<Option<String>>,
}

impl AppState {
    pub fn new(path: PathBuf) -> Self {
        Self {
            config: Mutex::new(store::load(&path)),
            path,
            statuses: Mutex::default(),
            http: crate::net::client(),
            popup: Mutex::default(),
            shortcut_error: Mutex::default(),
        }
    }

    pub fn config(&self) -> Config {
        self.config.lock().expect("config lock").clone()
    }

    /// Applies `f` to a copy of the config, persists it, then commits it.
    /// If validation or saving fails, the in-memory config is unchanged.
    pub fn update<R>(
        &self,
        app: &AppHandle,
        f: impl FnOnce(&mut Config) -> Result<R, String>,
    ) -> Result<R, String> {
        let mut guard = self.config.lock().expect("config lock");
        let mut next = guard.clone();
        let out = f(&mut next)?;
        store::save(&self.path, &next)?;
        *guard = next;
        drop(guard);
        let _ = app.emit("config-changed", ());
        Ok(out)
    }
}
