use crate::error::{AppError, AppResult};
use crate::overlay::{
    detect_linux_display_server, hide_overlay_window, is_overlay_window_visible,
    read_overlay_geometry, set_overlay_click_through, show_and_focus_main_window,
    show_or_create_overlay, toggle_overlay_click_through, toggle_overlay_window, OverlayGeometry,
};
use crate::AppContext;
use tauri::{AppHandle, Manager, State};

#[tauri::command]
pub async fn show_overlay(
    app_handle: AppHandle,
    x: Option<f64>,
    y: Option<f64>,
    width: Option<f64>,
    height: Option<f64>,
    ctx: State<'_, AppContext>,
) -> AppResult<()> {
    show_or_create_overlay(&app_handle, &ctx.db, x, y, width, height).map_err(AppError::Window)
}

#[tauri::command]
pub async fn hide_overlay(app_handle: AppHandle, ctx: State<'_, AppContext>) -> AppResult<()> {
    hide_overlay_window(&app_handle, &ctx.db).map_err(AppError::Window)
}

#[tauri::command]
pub async fn toggle_overlay(app_handle: AppHandle, ctx: State<'_, AppContext>) -> AppResult<bool> {
    toggle_overlay_window(&app_handle, &ctx.db).map_err(AppError::Window)
}

#[tauri::command]
pub async fn is_overlay_visible(app_handle: AppHandle) -> AppResult<bool> {
    Ok(is_overlay_window_visible(&app_handle))
}

#[tauri::command]
pub async fn get_overlay_geometry(app_handle: AppHandle) -> AppResult<Option<OverlayGeometry>> {
    Ok(read_overlay_geometry(&app_handle))
}

#[tauri::command]
pub async fn refresh_overlay_topmost(app_handle: AppHandle) -> AppResult<()> {
    if !cfg!(target_os = "linux") {
        return Ok(());
    }
    if let Some(window) = app_handle.get_webview_window("overlay") {
        if window.is_visible().unwrap_or(false) {
            let _ = window.set_visible_on_all_workspaces(true);
            window
                .set_always_on_top(true)
                .map_err(|e| AppError::Window(e.to_string()))?;
        }
    }
    Ok(())
}

#[tauri::command]
pub fn get_linux_display_server() -> Option<String> {
    detect_linux_display_server()
}

#[tauri::command]
pub fn focus_main_window(app_handle: AppHandle) {
    show_and_focus_main_window(&app_handle);
}

#[tauri::command]
pub async fn set_overlay_ghost_mode(
    enabled: bool,
    app_handle: AppHandle,
    ctx: State<'_, AppContext>,
) -> AppResult<bool> {
    set_overlay_click_through(&app_handle, &ctx.db, enabled).map_err(AppError::Window)
}

#[tauri::command]
pub async fn toggle_overlay_ghost_mode(
    app_handle: AppHandle,
    ctx: State<'_, AppContext>,
) -> AppResult<bool> {
    toggle_overlay_click_through(&app_handle, &ctx.db).map_err(AppError::Window)
}
