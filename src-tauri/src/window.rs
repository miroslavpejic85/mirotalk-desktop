//! The compact popup window: show/hide/toggle and tray-anchored placement.

use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager, PhysicalPosition, WebviewWindow};

use crate::state::AppState;

pub const MAIN: &str = "main";
const GAP: f64 = 8.0;

/// A tray click that itself blurred (and hid) the popup must not re-open it.
const BLUR_DEBOUNCE: Duration = Duration::from_millis(300);

fn main_window(app: &AppHandle) -> Option<WebviewWindow> {
    app.get_webview_window(MAIN)
}

/// Rectangle in physical pixels: (x, y, width, height).
type Px = (f64, f64, f64, f64);

/// Where the popup goes for a tray icon at `tray`, inside the work `area`:
/// centered on the icon horizontally, above it when the tray sits in the
/// lower half of the screen (Windows, most Linux panels), below it otherwise
/// (macOS menu bar), and always clamped on-screen. Never panics, even when
/// the window is larger than the area.
fn popup_position(tray: Px, win: (f64, f64), area: Px) -> (i32, i32) {
    let (tx, ty, tw, th) = tray;
    let (w, h) = win;
    let (ax, ay, aw, ah) = area;
    let clamp = |v: f64, lo: f64, hi: f64| v.min(hi.max(lo)).max(lo);
    let x = clamp(tx + tw / 2.0 - w / 2.0, ax + GAP, ax + aw - w - GAP);
    let y = if ty + th / 2.0 > ay + ah / 2.0 {
        ty - h - GAP
    } else {
        ty + th + GAP
    };
    let y = clamp(y, ay + GAP, ay + ah - h - GAP);
    (x.round() as i32, y.round() as i32)
}

fn contains(m: &tauri::Monitor, x: f64, y: f64) -> bool {
    let (p, s) = (m.position(), m.size());
    x >= p.x as f64
        && x < p.x as f64 + s.width as f64
        && y >= p.y as f64
        && y < p.y as f64 + s.height as f64
}

fn place_near(win: &WebviewWindow, rect: &tauri::Rect) -> tauri::Result<()> {
    let scale = win.scale_factor()?;
    let pos = rect.position.to_physical::<f64>(scale);
    let size = rect.size.to_physical::<f64>(scale);
    let (cx, cy) = (pos.x + size.width / 2.0, pos.y + size.height / 2.0);
    // Match the monitor by physical bounds: `monitor_from_point` uses logical
    // coordinates on some platforms, which picks the wrong screen on HiDPI.
    let monitor = win
        .available_monitors()?
        .into_iter()
        .find(|m| contains(m, cx, cy))
        .or(win.current_monitor()?)
        .or(win.primary_monitor()?);
    let Some(monitor) = monitor else {
        return win.center();
    };
    let area = monitor.work_area();
    let out = win.outer_size()?;
    let (x, y) = popup_position(
        (pos.x, pos.y, size.width, size.height),
        (out.width as f64, out.height as f64),
        (
            area.position.x as f64,
            area.position.y as f64,
            area.size.width as f64,
            area.size.height as f64,
        ),
    );
    win.set_position(PhysicalPosition::new(x, y))
}

pub fn show(app: &AppHandle) {
    let Some(win) = main_window(app) else { return };
    let state = app.state::<AppState>();
    {
        let mut popup = state.popup.lock().expect("popup lock");
        let placed = match &popup.tray_rect {
            Some(rect) => place_near(&win, rect).is_ok(),
            None if !popup.positioned => win.center().is_ok(),
            None => true,
        };
        popup.positioned |= placed;
    }
    let _ = win.unminimize();
    let _ = win.show();
    let _ = win.set_focus();
    let _ = app.emit("popup-shown", ());
}

/// Shows the popup and asks the UI to switch to a view (`create`, `join`, `settings`).
pub fn show_view(app: &AppHandle, view: &str) {
    show(app);
    let _ = app.emit("navigate", view);
}

pub fn hide(app: &AppHandle) {
    if let Some(win) = main_window(app) {
        if win.is_visible().unwrap_or(false) {
            let _ = win.hide();
            app.state::<AppState>()
                .popup
                .lock()
                .expect("popup lock")
                .hidden_at = Some(Instant::now());
        }
    }
}

pub fn toggle(app: &AppHandle) {
    let Some(win) = main_window(app) else { return };
    if win.is_visible().unwrap_or(false) && win.is_focused().unwrap_or(false) {
        hide(app);
    } else {
        show(app);
    }
}

pub fn toggle_from_tray(app: &AppHandle, rect: tauri::Rect) {
    let Some(win) = main_window(app) else { return };
    let recently_hidden = {
        let state = app.state::<AppState>();
        let mut popup = state.popup.lock().expect("popup lock");
        popup.tray_rect = Some(rect);
        popup.hidden_at.is_some_and(|t| t.elapsed() < BLUR_DEBOUNCE)
    };
    if win.is_visible().unwrap_or(false) {
        hide(app);
    } else if !recently_hidden {
        show(app);
    }
}

#[cfg(test)]
mod tests {
    use super::popup_position;

    const AREA: (f64, f64, f64, f64) = (0.0, 50.0, 3000.0, 1850.0);

    #[test]
    fn below_a_top_menu_bar_icon() {
        // macOS: icon in the menu bar at the top.
        let (x, y) = popup_position((2000.0, 0.0, 44.0, 48.0), (720.0, 1200.0), AREA);
        assert_eq!((x, y), (1662, 58));
    }

    #[test]
    fn above_a_bottom_taskbar_icon() {
        // Windows: icon in the taskbar at the bottom, area ends above it.
        let area = (0.0, 0.0, 1920.0, 1040.0);
        let (x, y) = popup_position((1700.0, 1045.0, 32.0, 32.0), (360.0, 600.0), area);
        assert_eq!((x, y), (1536, 432));
    }

    #[test]
    fn clamped_to_the_screen_edge() {
        let (x, _) = popup_position((2990.0, 0.0, 10.0, 20.0), (720.0, 1200.0), AREA);
        assert_eq!(x, 3000 - 720 - 8);
    }

    #[test]
    fn window_larger_than_area_does_not_panic() {
        // Regression: f64::clamp panicked when min > max.
        let (x, y) = popup_position(
            (100.0, 0.0, 20.0, 20.0),
            (720.0, 1200.0),
            (0.0, 25.0, 600.0, 1100.0),
        );
        assert_eq!((x, y), (8, 33));
    }
}
