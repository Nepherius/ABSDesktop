use crate::auth::AuthStatus;
use crate::db::AppSettings;
use crate::error::AppResult;
use crate::overlay::{
    apply_overlay_click_through, close_overlay_window, is_overlay_window_visible,
    show_or_create_overlay,
};
use crate::player::PlaybackSnapshot;
use crate::shortcuts::sync_global_shortcuts;
use crate::AppContext;
use serde::Serialize;
use tauri::{AppHandle, Emitter, State};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapPayload {
    pub settings: AppSettings,
    pub auth: AuthStatus,
    pub playback: PlaybackSnapshot,
    pub cover_base_url: String,
    pub author_image_base_url: String,
    pub overlay_visible: bool,
    pub downloaded_ids: Vec<String>,
}

#[tauri::command]
pub async fn bootstrap_app(
    app_handle: AppHandle,
    ctx: State<'_, AppContext>,
) -> AppResult<BootstrapPayload> {
    let settings = ctx.db.get_settings()?;
    let auth = ctx.auth.restore_session(ctx.client.http()).await?;
    if auth.authenticated && auth.offline_warning.is_none() {
        ctx.syncer.retry_pending();
    }
    let playback = ctx.player.snapshot();
    let cover_base_url = ctx.proxy.cover_base_url();
    let author_image_base_url = format!("{}/author-image", ctx.proxy.base_url());
    let overlay_visible = is_overlay_window_visible(&app_handle);
    let downloaded_ids = ctx.downloads.list_downloaded_ids().unwrap_or_default();

    Ok(BootstrapPayload {
        settings,
        auth,
        playback,
        cover_base_url,
        author_image_base_url,
        overlay_visible,
        downloaded_ids,
    })
}

#[tauri::command]
pub async fn auth_login_password(
    server_url: String,
    username: String,
    password: String,
    ctx: State<'_, AppContext>,
) -> AppResult<AuthStatus> {
    ctx.client.invalidate_user_cache();
    let status = ctx
        .auth
        .login_with_password(ctx.client.http(), &server_url, &username, &password)
        .await?;
    ctx.syncer.retry_pending();
    Ok(status)
}

#[tauri::command]
pub async fn auth_login_api_key(
    server_url: String,
    api_key: String,
    ctx: State<'_, AppContext>,
) -> AppResult<AuthStatus> {
    ctx.client.invalidate_user_cache();
    let status = ctx
        .auth
        .login_with_api_key(ctx.client.http(), &server_url, &api_key)
        .await?;
    ctx.syncer.retry_pending();
    Ok(status)
}

#[tauri::command]
pub async fn auth_logout(app_handle: AppHandle, ctx: State<'_, AppContext>) -> AppResult<()> {
    close_overlay_window(&app_handle, &ctx.db);
    ctx.player.stop_and_close_session().await;
    ctx.client.invalidate_user_cache();
    ctx.auth.logout()
}

#[tauri::command]
pub fn get_settings(ctx: State<'_, AppContext>) -> AppResult<AppSettings> {
    Ok(ctx.db.get_settings()?)
}

#[tauri::command]
pub async fn update_settings(
    settings: AppSettings,
    app_handle: AppHandle,
    ctx: State<'_, AppContext>,
) -> AppResult<AppSettings> {
    let prev = ctx.db.get_settings().unwrap_or_default();
    let settings = merge_frontend_settings(&prev, settings);
    ctx.db.save_settings(&settings)?;

    if prev.overlay_click_through != settings.overlay_click_through {
        let _ = apply_overlay_click_through(&app_handle, settings.overlay_click_through);
    }

    let shortcuts_changed = prev.global_shortcuts_enabled != settings.global_shortcuts_enabled
        || prev.shortcut_toggle_overlay != settings.shortcut_toggle_overlay
        || prev.shortcut_play_pause != settings.shortcut_play_pause
        || prev.shortcut_skip_back != settings.shortcut_skip_back
        || prev.shortcut_skip_forward != settings.shortcut_skip_forward
        || prev.shortcut_toggle_ghost != settings.shortcut_toggle_ghost;

    if shortcuts_changed {
        sync_global_shortcuts(&app_handle, &settings, &ctx.db, &ctx.player);
    }

    let _ = app_handle.emit("settings-changed", &settings);
    Ok(settings)
}

/// Applies a settings object from the webview while keeping the fields only the backend may
/// change: the signed-in server/account (changed solely by login/logout) and the overlay
/// window state (changed by the overlay commands). A stale or malicious frontend snapshot
/// therefore can never redirect stored credentials to another server.
fn merge_frontend_settings(current: &AppSettings, mut incoming: AppSettings) -> AppSettings {
    incoming.server_url = current.server_url.clone();
    incoming.auth_mode = current.auth_mode.clone();
    incoming.username = current.username.clone();
    incoming.overlay_visible = current.overlay_visible;
    incoming.overlay_x = current.overlay_x;
    incoming.overlay_y = current.overlay_y;
    incoming.overlay_width = current.overlay_width;
    incoming.overlay_height = current.overlay_height;
    incoming
}

#[tauri::command]
pub fn save_overlay_geometry(
    x: Option<f64>,
    y: Option<f64>,
    width: f64,
    height: f64,
    app_handle: AppHandle,
    ctx: State<'_, AppContext>,
) -> AppResult<()> {
    if width < 120.0 || height < 48.0 {
        return Ok(());
    }
    let mut settings = ctx.db.get_settings()?;
    let changed = (x.is_some() && settings.overlay_x != x)
        || (y.is_some() && settings.overlay_y != y)
        || (settings.overlay_width - width).abs() > 0.5
        || (settings.overlay_height - height).abs() > 0.5;

    if !changed {
        return Ok(());
    }

    if x.is_some() {
        settings.overlay_x = x;
    }
    if y.is_some() {
        settings.overlay_y = y;
    }
    settings.overlay_width = width;
    settings.overlay_height = height;
    ctx.db.save_settings(&settings)?;
    let _ = app_handle.emit("settings-changed", &settings);
    Ok(())
}

#[tauri::command]
pub async fn reset_overlay_geometry(
    app_handle: AppHandle,
    ctx: State<'_, AppContext>,
) -> AppResult<AppSettings> {
    let mut settings = ctx.db.get_settings()?;
    settings.overlay_x = Some(28.0);
    settings.overlay_y = Some(28.0);
    settings.overlay_width = 420.0;
    settings.overlay_height = 68.0;
    ctx.db.save_settings(&settings)?;
    let _ = app_handle.emit("settings-changed", &settings);

    if is_overlay_window_visible(&app_handle) {
        let _ = show_or_create_overlay(
            &app_handle,
            &ctx.db,
            Some(28.0),
            Some(28.0),
            Some(420.0),
            Some(68.0),
        );
    }
    Ok(settings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frontend_cannot_overwrite_backend_owned_settings() {
        let current = AppSettings {
            server_url: "https://new.example.com".into(),
            auth_mode: "password".into(),
            username: Some("alice".into()),
            overlay_x: Some(500.0),
            ..AppSettings::default()
        };
        let stale = AppSettings {
            server_url: "https://old.example.com".into(),
            auth_mode: "none".into(),
            username: Some("mallory".into()),
            overlay_x: Some(1.0),
            theme: "light".into(),
            ..AppSettings::default()
        };
        let merged = merge_frontend_settings(&current, stale);
        assert_eq!(merged.server_url, "https://new.example.com");
        assert_eq!(merged.auth_mode, "password");
        assert_eq!(merged.username.as_deref(), Some("alice"));
        assert_eq!(merged.overlay_x, Some(500.0));
        assert_eq!(merged.theme, "light");
    }
}
