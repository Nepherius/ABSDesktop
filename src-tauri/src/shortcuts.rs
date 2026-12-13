use crate::db::{AppSettings, Database};
use crate::overlay::{toggle_overlay_click_through, toggle_overlay_window};
use crate::player::PlayerController;
use tauri::AppHandle;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

/// Synchronizes active OS global shortcuts with `AppSettings`.
///
/// Must be invoked from an async Tokio worker task (never synchronously on the GTK main thread
/// before the event loop runs), because `tauri-plugin-global-shortcut` dispatches X11 hotkey
/// grabs onto `app.run_on_main_thread(...)` and waits on a channel.
pub fn sync_global_shortcuts(
    app_handle: &AppHandle,
    settings: &AppSettings,
    db: &Database,
    player: &PlayerController,
) {
    let gs = app_handle.global_shortcut();
    if let Err(err) = gs.unregister_all() {
        log::debug!("Global shortcut unregister_all notice: {err}");
    }

    if !settings.global_shortcuts_enabled {
        return;
    }

    // 1. Toggle Overlay HUD
    let ov_accel = settings.shortcut_toggle_overlay.trim();
    if !ov_accel.is_empty() {
        let db_clone = db.clone();
        if let Err(err) = gs.on_shortcut(ov_accel, move |app, _, event| {
            if event.state == ShortcutState::Pressed {
                let _ = toggle_overlay_window(app, &db_clone);
            }
        }) {
            log::warn!("Could not register shortcut '{ov_accel}' (Toggle Overlay): {err}");
        }
    }

    // 2. Play / Pause
    let pp_accel = settings.shortcut_play_pause.trim();
    if !pp_accel.is_empty() {
        let player_clone = player.clone();
        if let Err(err) = gs.on_shortcut(pp_accel, move |_, _, event| {
            if event.state == ShortcutState::Pressed {
                player_clone.toggle_play_pause();
            }
        }) {
            log::warn!("Could not register shortcut '{pp_accel}' (Play/Pause): {err}");
        }
    }

    // 3. Skip Backward
    let sb_accel = settings.shortcut_skip_back.trim();
    if !sb_accel.is_empty() {
        let player_clone = player.clone();
        if let Err(err) = gs.on_shortcut(sb_accel, move |_, _, event| {
            if event.state == ShortcutState::Pressed {
                player_clone.skip_backward_configured();
            }
        }) {
            log::warn!("Could not register shortcut '{sb_accel}' (Skip Back): {err}");
        }
    }

    // 4. Skip Forward
    let sf_accel = settings.shortcut_skip_forward.trim();
    if !sf_accel.is_empty() {
        let player_clone = player.clone();
        if let Err(err) = gs.on_shortcut(sf_accel, move |_, _, event| {
            if event.state == ShortcutState::Pressed {
                player_clone.skip_forward_configured();
            }
        }) {
            log::warn!("Could not register shortcut '{sf_accel}' (Skip Forward): {err}");
        }
    }

    // 5. Toggle Overlay Click-Through (Ghost Mode)
    let gh_accel = settings.shortcut_toggle_ghost.trim();
    if !gh_accel.is_empty() {
        let db_clone = db.clone();
        if let Err(err) = gs.on_shortcut(gh_accel, move |app, _, event| {
            if event.state == ShortcutState::Pressed {
                let _ = toggle_overlay_click_through(app, &db_clone);
            }
        }) {
            log::warn!("Could not register shortcut '{gh_accel}' (Ghost Mode): {err}");
        }
    }
}
