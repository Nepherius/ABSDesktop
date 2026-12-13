use crate::db::Database;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Emitter, Manager};

pub fn has_env_value(name: &str) -> bool {
    std::env::var(name)
        .map(|value| !value.trim().is_empty())
        .unwrap_or(false)
}

fn env_backend_choice(name: &str) -> Option<String> {
    let value = std::env::var(name).ok()?.trim().to_lowercase();
    if value.is_empty() {
        return None;
    }

    value
        .split(',')
        .map(str::trim)
        .find(|backend| *backend == "x11" || *backend == "wayland")
        .map(ToString::to_string)
}

/// On Linux Wayland + XWayland (such as KDE Plasma Wayland), prefer X11 backend
/// so the frameless overlay window supports exact `(x, y)` positioning,
/// `always_on_top`, and `visible_on_all_workspaces` reliably.
#[cfg(target_os = "linux")]
pub fn prefer_x11_backend_for_positioned_windows() {
    if !has_env_value("WAYLAND_DISPLAY") || !has_env_value("DISPLAY") {
        return;
    }

    if !has_env_value("WINIT_UNIX_BACKEND") {
        std::env::set_var("WINIT_UNIX_BACKEND", "x11");
    }

    if !has_env_value("GDK_BACKEND") {
        std::env::set_var("GDK_BACKEND", "x11");
    }
}

pub fn detect_linux_display_server() -> Option<String> {
    if !cfg!(target_os = "linux") {
        return None;
    }

    if let Some(backend) = env_backend_choice("WINIT_UNIX_BACKEND") {
        return Some(backend);
    }

    if let Some(backend) = env_backend_choice("GDK_BACKEND") {
        return Some(backend);
    }

    if has_env_value("WAYLAND_DISPLAY") {
        return Some("wayland".to_string());
    }

    if has_env_value("DISPLAY") {
        return Some("x11".to_string());
    }

    std::env::var("XDG_SESSION_TYPE")
        .ok()
        .map(|value| value.trim().to_lowercase())
        .filter(|value| !value.is_empty())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverlayGeometry {
    pub x: Option<f64>,
    pub y: Option<f64>,
    pub width: f64,
    pub height: f64,
}

pub fn show_or_create_overlay(
    app_handle: &AppHandle,
    db: &Database,
    x: Option<f64>,
    y: Option<f64>,
    width: Option<f64>,
    height: Option<f64>,
) -> Result<(), String> {
    let saved = db.get_settings().unwrap_or_default();

    if let Some(window) = app_handle.get_webview_window("overlay") {
        if let (Some(px), Some(py)) = (x, y) {
            let _ = window.set_position(tauri::LogicalPosition::new(px, py));
        }
        if let (Some(w), Some(h)) = (width, height) {
            if w > 0.0 && h > 0.0 {
                let _ = window.set_size(tauri::LogicalSize::new(w, h));
            }
        }
        if cfg!(target_os = "linux") {
            let _ = window.set_visible_on_all_workspaces(true);
            let _ = window.set_always_on_top(true);
        }
        let _ = window.set_ignore_cursor_events(saved.overlay_click_through);
        window.show().map_err(|e| e.to_string())?;
    } else {
        let pos_x = x.or(saved.overlay_x).unwrap_or(28.0);
        let pos_y = y.or(saved.overlay_y).unwrap_or(28.0);
        let mut win_width = width.unwrap_or(saved.overlay_width);
        let mut win_height = height.unwrap_or(saved.overlay_height);

        if win_width < 160.0 {
            win_width = 430.0;
        }
        if win_height < 52.0 {
            win_height = 70.0;
        }

        let overlay_window = tauri::WebviewWindowBuilder::new(
            app_handle,
            "overlay",
            tauri::WebviewUrl::App("index.html#/overlay".into()),
        )
        .title("ABSDesktop Overlay")
        .inner_size(win_width, win_height)
        .min_inner_size(170.0, 56.0)
        .position(pos_x, pos_y)
        .decorations(false)
        .resizable(true)
        .always_on_top(true)
        .transparent(true)
        .skip_taskbar(true)
        .visible_on_all_workspaces(true)
        .build()
        .map_err(|e| e.to_string())?;

        if cfg!(target_os = "linux") {
            let _ = overlay_window.set_visible_on_all_workspaces(true);
            let _ = overlay_window.set_always_on_top(true);
        }
        let _ = overlay_window.set_ignore_cursor_events(saved.overlay_click_through);
    }

    if let Ok(mut settings) = db.get_settings() {
        settings.overlay_visible = true;
        let _ = db.save_settings(&settings);
    }
    let _ = app_handle.emit("overlay-visibility-changed", true);
    Ok(())
}

pub fn hide_overlay_window(app_handle: &AppHandle, db: &Database) -> Result<(), String> {
    if let Some(window) = app_handle.get_webview_window("overlay") {
        window.hide().map_err(|e| e.to_string())?;
    }
    if let Ok(mut settings) = db.get_settings() {
        settings.overlay_visible = false;
        let _ = db.save_settings(&settings);
    }
    let _ = app_handle.emit("overlay-visibility-changed", false);
    Ok(())
}

pub fn close_overlay_window(app_handle: &AppHandle, db: &Database) {
    if let Some(window) = app_handle.get_webview_window("overlay") {
        let _ = window.hide();
        let _ = window.close();
    }
    if let Ok(mut settings) = db.get_settings() {
        if settings.overlay_visible {
            settings.overlay_visible = false;
            let _ = db.save_settings(&settings);
        }
    }
    let _ = app_handle.emit("overlay-visibility-changed", false);
}

pub fn is_overlay_window_visible(app_handle: &AppHandle) -> bool {
    app_handle
        .get_webview_window("overlay")
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false)
}

pub fn toggle_overlay_window(app_handle: &AppHandle, db: &Database) -> Result<bool, String> {
    if is_overlay_window_visible(app_handle) {
        hide_overlay_window(app_handle, db)?;
        Ok(false)
    } else {
        show_or_create_overlay(app_handle, db, None, None, None, None)?;
        Ok(true)
    }
}

pub fn read_overlay_geometry(app_handle: &AppHandle) -> Option<OverlayGeometry> {
    let window = app_handle.get_webview_window("overlay")?;
    let is_wayland = detect_linux_display_server() == Some("wayland".to_string());
    let scale = window.scale_factor().unwrap_or(1.0);

    let position = if is_wayland {
        None
    } else {
        window.outer_position().ok()
    };

    let size = window
        .inner_size()
        .unwrap_or(tauri::PhysicalSize::new(0, 0));

    Some(OverlayGeometry {
        x: position.map(|p| (p.x as f64 / scale).round()),
        y: position.map(|p| (p.y as f64 / scale).round()),
        width: (size.width as f64 / scale).round(),
        height: (size.height as f64 / scale).round(),
    })
}

pub fn show_and_focus_main_window(app_handle: &AppHandle) {
    if let Some(win) = app_handle.get_webview_window("main") {
        let _ = win.show();
        let _ = win.unminimize();
        let _ = win.set_focus();
    }
}

pub fn apply_overlay_click_through(app_handle: &AppHandle, enabled: bool) -> Result<(), String> {
    if let Some(window) = app_handle.get_webview_window("overlay") {
        window
            .set_ignore_cursor_events(enabled)
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

pub fn set_overlay_click_through(
    app_handle: &AppHandle,
    db: &Database,
    enabled: bool,
) -> Result<bool, String> {
    apply_overlay_click_through(app_handle, enabled)?;
    let mut settings = db.get_settings()?;
    settings.overlay_click_through = enabled;
    db.save_settings(&settings)?;
    let _ = app_handle.emit("settings-changed", &settings);
    Ok(enabled)
}

pub fn toggle_overlay_click_through(app_handle: &AppHandle, db: &Database) -> Result<bool, String> {
    let current = db
        .get_settings()
        .map(|s| s.overlay_click_through)
        .unwrap_or(false);
    set_overlay_click_through(app_handle, db, !current)
}
