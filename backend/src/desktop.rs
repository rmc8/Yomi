use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::sync::{LazyLock, Mutex};

use serde::{Deserialize, Serialize};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{
    App, AppHandle, Emitter, Manager, PhysicalPosition, PhysicalSize, Window, WindowEvent,
};
use tauri_plugin_notification::NotificationExt;

use crate::error::AppError;

const MIN_WIDTH: u32 = 720;
const MIN_HEIGHT: u32 = 480;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
struct WindowGeometry {
    x: i32,
    y: i32,
    width: u32,
    height: u32,
}

impl WindowGeometry {
    fn intersection_area(self, other: Self) -> u128 {
        let left = i128::from(self.x).max(i128::from(other.x));
        let top = i128::from(self.y).max(i128::from(other.y));
        let right = (i128::from(self.x) + i128::from(self.width))
            .min(i128::from(other.x) + i128::from(other.width));
        let bottom = (i128::from(self.y) + i128::from(self.height))
            .min(i128::from(other.y) + i128::from(other.height));
        if right > left && bottom > top {
            u128::try_from(right - left).unwrap_or(0) * u128::try_from(bottom - top).unwrap_or(0)
        } else {
            0
        }
    }
}

/// Fits a saved window geometry into the monitor it overlaps most, keeping
/// the window fully on-screen and at least the configured minimum size.
fn fit_to_monitor(geometry: WindowGeometry, monitors: &[WindowGeometry]) -> Option<WindowGeometry> {
    let monitor = monitors
        .iter()
        .filter(|monitor| geometry.intersection_area(**monitor) > 0)
        .max_by_key(|monitor| geometry.intersection_area(**monitor))?;
    let width = geometry
        .width
        .clamp(MIN_WIDTH.min(monitor.width), monitor.width);
    let height = geometry
        .height
        .clamp(MIN_HEIGHT.min(monitor.height), monitor.height);
    let max_x = i64::from(monitor.x) + i64::from(monitor.width.saturating_sub(width));
    let max_y = i64::from(monitor.y) + i64::from(monitor.height.saturating_sub(height));
    let x = i64::from(geometry.x).clamp(i64::from(monitor.x), max_x);
    let y = i64::from(geometry.y).clamp(i64::from(monitor.y), max_y);
    Some(WindowGeometry {
        x: i32::try_from(x).ok()?,
        y: i32::try_from(y).ok()?,
        width,
        height,
    })
}

type NotificationTarget = (String, Option<String>);
static GEOMETRY: LazyLock<Mutex<Option<WindowGeometry>>> = LazyLock::new(|| Mutex::new(None));
static NOTIFICATION_TARGETS: LazyLock<Mutex<HashMap<i32, NotificationTarget>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

fn geometry_cell() -> &'static Mutex<Option<WindowGeometry>> {
    &GEOMETRY
}

fn notification_targets() -> &'static Mutex<HashMap<i32, NotificationTarget>> {
    &NOTIFICATION_TARGETS
}

#[derive(Clone, Serialize)]
struct NotificationOpenPayload {
    target: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    subject: Option<String>,
}

fn state_path(app: &AppHandle) -> Option<PathBuf> {
    app.path()
        .app_config_dir()
        .ok()
        .map(|dir| dir.join("window-state.json"))
}

fn read_geometry(window: &Window) -> Option<WindowGeometry> {
    let position = window.outer_position().ok()?;
    let size = window.inner_size().ok()?;
    Some(WindowGeometry {
        x: position.x,
        y: position.y,
        width: size.width,
        height: size.height,
    })
}

fn restore_window(app: &App, geometry: WindowGeometry) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let monitors: Vec<WindowGeometry> = window
        .available_monitors()
        .unwrap_or_default()
        .into_iter()
        .map(|monitor| {
            let origin = monitor.position();
            let size = monitor.size();
            WindowGeometry {
                x: origin.x,
                y: origin.y,
                width: size.width,
                height: size.height,
            }
        })
        .collect();
    let Some(fitted) = fit_to_monitor(geometry, &monitors) else {
        return;
    };
    let _ = window.set_size(PhysicalSize::new(fitted.width, fitted.height));
    let _ = window.set_position(PhysicalPosition::new(fitted.x, fitted.y));
}

fn capture_geometry(window: &Window) {
    if let Some(geometry) = read_geometry(window) {
        if let Ok(mut guard) = geometry_cell().lock() {
            *guard = Some(geometry);
        }
    }
}

/// Persists the main window geometry to the app config directory (called on exit).
pub fn save_window_state(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        if let Ok(geometry) = window
            .outer_position()
            .and_then(|position| window.inner_size().map(|size| (position, size)))
            .map(|(position, size)| WindowGeometry {
                x: position.x,
                y: position.y,
                width: size.width,
                height: size.height,
            })
        {
            if let Ok(mut guard) = geometry_cell().lock() {
                *guard = Some(geometry);
            }
        }
    }
    let Some(path) = state_path(app) else {
        return;
    };
    let geometry = geometry_cell().lock().ok().and_then(|guard| *guard);
    let Some(geometry) = geometry else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string(&geometry) {
        let _ = fs::write(path, json);
    }
}

/// Shows, unminimizes, and focuses the main window.
pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.show();
        let _ = window.unminimize();
        let _ = window.set_focus();
    }
}

fn setup_menu(app: &mut App) -> tauri::Result<()> {
    let refresh = MenuItem::with_id(app, "refresh", "Refresh", true, Some("CmdOrCtrl+R"))?;
    let settings = MenuItem::with_id(app, "settings", "Settings…", true, Some("CmdOrCtrl+,"))?;
    let shortcuts = MenuItem::with_id(app, "shortcuts", "Keyboard shortcuts", true, Some("?"))?;
    let write = MenuItem::with_id(app, "write", "Write", true, Some("CmdOrCtrl+N"))?;
    let show = MenuItem::with_id(app, "show-window", "Show Yomi", true, None::<&str>)?;

    let app_menu = Submenu::with_items(
        app,
        "Yomi",
        true,
        &[
            &PredefinedMenuItem::about(app, None, None)?,
            &PredefinedMenuItem::separator(app)?,
            &write,
            &refresh,
            &shortcuts,
            &settings,
            &PredefinedMenuItem::separator(app)?,
            &show,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::quit(app, None)?,
        ],
    )?;
    let edit_menu = Submenu::with_items(
        app,
        "Edit",
        true,
        &[
            &PredefinedMenuItem::undo(app, None)?,
            &PredefinedMenuItem::redo(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::cut(app, None)?,
            &PredefinedMenuItem::copy(app, None)?,
            &PredefinedMenuItem::paste(app, None)?,
            &PredefinedMenuItem::select_all(app, None)?,
        ],
    )?;
    let window_menu = Submenu::with_items(
        app,
        "Window",
        true,
        &[
            &PredefinedMenuItem::minimize(app, None)?,
            &PredefinedMenuItem::maximize(app, None)?,
            &PredefinedMenuItem::fullscreen(app, None)?,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::close_window(app, None)?,
        ],
    )?;
    let menu = Menu::with_items(app, &[&app_menu, &edit_menu, &window_menu])?;
    app.set_menu(menu)?;

    app.on_menu_event(|app, event| match event.id().as_ref() {
        "refresh" => {
            let _ = app.emit("menu://refresh", ());
        }
        "settings" => {
            let _ = app.emit("menu://settings", ());
        }
        "shortcuts" => {
            let _ = app.emit("menu://shortcuts", ());
        }
        "write" => {
            let _ = app.emit("menu://write", ());
        }
        "show-window" => show_main_window(app),
        _ => {}
    });
    Ok(())
}

fn setup_tray(app: &mut App) -> tauri::Result<()> {
    let show = MenuItem::with_id(app, "tray-show", "Show Yomi", true, None::<&str>)?;
    let refresh = MenuItem::with_id(app, "tray-refresh", "Refresh", true, None::<&str>)?;
    let write = MenuItem::with_id(app, "tray-write", "Write", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "tray-settings", "Settings…", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[
            &show,
            &PredefinedMenuItem::separator(app)?,
            &refresh,
            &write,
            &settings,
            &PredefinedMenuItem::separator(app)?,
            &PredefinedMenuItem::quit(app, None)?,
        ],
    )?;
    let tray = TrayIconBuilder::with_id("main-tray")
        .icon(app.default_window_icon().cloned().unwrap_or_else(|| {
            // Tauri always provides the bundle icon in packaged builds.
            tauri::image::Image::new_owned(Vec::new(), 0, 0)
        }))
        .tooltip("Yomi")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "tray-show" => show_main_window(app),
            "tray-refresh" => {
                show_main_window(app);
                let _ = app.emit("menu://refresh", ());
            }
            "tray-write" => {
                show_main_window(app);
                let _ = app.emit("menu://write", ());
            }
            "tray-settings" => {
                show_main_window(app);
                let _ = app.emit("menu://settings", ());
            }
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                let app = tray.app_handle();
                show_main_window(app);
            }
        })
        .build(app)?;
    let _ = tray;
    Ok(())
}

/// Updates the tray title with the unread article count (`None` clears it).
pub fn set_tray_unread(app: &AppHandle, count: u32) {
    let Some(tray) = app.tray_by_id("main-tray") else {
        return;
    };
    let title = if count > 0 {
        Some(if count > 99 {
            "99+".to_string()
        } else {
            count.to_string()
        })
    } else {
        None
    };
    let _ = tray.set_title(title);
}

/// Shows a desktop notification and remembers where a click should navigate.
///
/// # Errors
///
/// Returns [`AppError::Notification`] if the OS notification cannot be displayed.
pub fn show_desktop_notification(
    app: &AppHandle,
    id: i32,
    title: &str,
    body: &str,
    target: &str,
    subject: Option<&str>,
) -> Result<(), AppError> {
    if let Ok(mut targets) = notification_targets().lock() {
        if targets.len() >= 64 {
            targets.clear();
        }
        targets.insert(id, (target.to_string(), subject.map(str::to_string)));
    }
    app.notification()
        .builder()
        .id(id)
        .title(title)
        .body(body)
        .show()
        .map_err(|error| AppError::Notification(error.to_string()))
}

fn setup_notifications(app: &mut App) {
    let app_handle = app.app_handle().clone();
    let result = app_handle.clone().notification().on_action(move |action| {
        if action.action_id() != "tap" {
            return;
        }
        let Some(notification) = action.notification() else {
            return;
        };
        let (target, subject) = notification_targets()
            .lock()
            .ok()
            .and_then(|targets| targets.get(&notification.id()).cloned())
            .unwrap_or_else(|| ("home".to_string(), None));
        show_main_window(&app_handle);
        let _ = app_handle.emit(
            "notification://open",
            NotificationOpenPayload { target, subject },
        );
    });
    if let Err(error) = result {
        eprintln!("failed to register notification actions: {error}");
    }
}

/// Initializes window restore, the native menu, the tray icon, and notifications.
///
/// # Errors
///
/// Returns a Tauri error if menu or tray construction fails.
pub fn init(app: &mut App) -> tauri::Result<()> {
    let saved = state_path(app.app_handle()).and_then(|path| {
        fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str::<WindowGeometry>(&text).ok())
    });
    if let Some(geometry) = saved {
        if let Ok(mut guard) = geometry_cell().lock() {
            *guard = Some(geometry);
        }
        restore_window(app, geometry);
    }
    setup_menu(app)?;
    setup_tray(app)?;
    setup_notifications(app);
    Ok(())
}

/// Handles window geometry persistence and hiding the window to the tray on close.
pub fn handle_window_event(window: &Window, event: &WindowEvent) {
    match event {
        WindowEvent::Moved(_)
        | WindowEvent::Resized(_)
        | WindowEvent::ScaleFactorChanged { .. } => {
            capture_geometry(window);
        }
        WindowEvent::CloseRequested { api, .. } => {
            save_window_state(window.app_handle());
            api.prevent_close();
            let _ = window.hide();
        }
        WindowEvent::Destroyed => {
            save_window_state(window.app_handle());
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::{fit_to_monitor, WindowGeometry};

    fn rect(x: i32, y: i32, width: u32, height: u32) -> WindowGeometry {
        WindowGeometry {
            x,
            y,
            width,
            height,
        }
    }

    #[test]
    fn detects_overlapping_window_and_monitor() {
        assert!(rect(100, 100, 800, 600).intersection_area(rect(0, 0, 1920, 1080)) > 0);
        assert!(rect(-500, 100, 800, 600).intersection_area(rect(0, 0, 1920, 1080)) > 0);
    }

    #[test]
    fn rejects_offscreen_and_extreme_geometry_without_overflow() {
        assert_eq!(
            rect(1920, 0, 800, 600).intersection_area(rect(0, 0, 1920, 1080)),
            0
        );
        assert_eq!(
            rect(i32::MAX, 0, u32::MAX, u32::MAX).intersection_area(rect(0, 0, 1920, 1080)),
            0
        );
    }

    #[test]
    fn clamps_partially_offscreen_window_into_monitor() {
        let monitor = rect(0, 0, 1920, 1080);
        let fitted = fit_to_monitor(rect(141, 90, 1830, 1050), &[monitor]).unwrap();
        assert_eq!(fitted, rect(90, 30, 1830, 1050));
    }

    #[test]
    fn clamps_oversized_window_to_monitor_bounds() {
        let monitor = rect(0, 0, 1920, 1080);
        let fitted = fit_to_monitor(rect(-500, -400, 4000, 3000), &[monitor]).unwrap();
        assert_eq!(fitted, rect(0, 0, 1920, 1080));
    }

    #[test]
    fn enforces_minimum_window_size() {
        let monitor = rect(0, 0, 1920, 1080);
        let fitted = fit_to_monitor(rect(100, 100, 200, 100), &[monitor]).unwrap();
        assert_eq!(fitted, rect(100, 100, 720, 480));
    }

    #[test]
    fn rejects_geometry_with_no_overlapping_monitor() {
        let monitor = rect(0, 0, 1920, 1080);
        assert!(fit_to_monitor(rect(5000, 5000, 800, 600), &[monitor]).is_none());
    }
}
