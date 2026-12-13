use crate::db::Database;
use crate::overlay::{
    close_overlay_window, is_overlay_window_visible, show_and_focus_main_window,
    toggle_overlay_click_through, toggle_overlay_window,
};
use crate::player::PlayerController;
use tauri::image::Image;
use tauri::menu::{MenuBuilder, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Listener, Manager};

const TRAY_ICON_PNG: &[u8] = include_bytes!("../icons/32x32.png");

pub fn setup_system_tray(
    app_handle: &AppHandle,
    player: PlayerController,
    db: Database,
) -> Result<(), String> {
    let header_item = MenuItem::with_id(
        app_handle,
        "now_playing",
        "ABSDesktop — Idle",
        false,
        None::<&str>,
    )
    .map_err(|e| e.to_string())?;

    let play_pause_item = MenuItem::with_id(
        app_handle,
        "play_pause",
        "Play / Pause",
        false,
        None::<&str>,
    )
    .map_err(|e| e.to_string())?;

    let overlay_item = MenuItem::with_id(
        app_handle,
        "toggle_overlay",
        "Show Overlay HUD",
        true,
        None::<&str>,
    )
    .map_err(|e| e.to_string())?;

    let initial_ghost = db
        .get_settings()
        .map(|s| s.overlay_click_through)
        .unwrap_or(false);
    let ghost_item = MenuItem::with_id(
        app_handle,
        "toggle_ghost",
        if initial_ghost {
            "Disable Overlay Click-Through"
        } else {
            "Enable Overlay Click-Through"
        },
        true,
        None::<&str>,
    )
    .map_err(|e| e.to_string())?;

    let show_main_item = MenuItem::with_id(
        app_handle,
        "show_main",
        "Show ABSDesktop",
        true,
        None::<&str>,
    )
    .map_err(|e| e.to_string())?;

    let sep1 = PredefinedMenuItem::separator(app_handle).map_err(|e| e.to_string())?;
    let sep2 = PredefinedMenuItem::separator(app_handle).map_err(|e| e.to_string())?;

    let quit_item = MenuItem::with_id(app_handle, "quit", "Quit ABSDesktop", true, None::<&str>)
        .map_err(|e| e.to_string())?;

    let menu = MenuBuilder::new(app_handle)
        .items(&[
            &header_item,
            &sep1,
            &play_pause_item,
            &overlay_item,
            &ghost_item,
            &show_main_item,
            &sep2,
            &quit_item,
        ])
        .build()
        .map_err(|e| e.to_string())?;

    let icon = Image::from_bytes(TRAY_ICON_PNG).map_err(|e| e.to_string())?;

    let menu_player = player.clone();
    let menu_db = db.clone();

    TrayIconBuilder::with_id("absdesktop-tray")
        .icon(icon)
        .tooltip("ABSDesktop")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_and_focus_main_window(tray.app_handle());
            }
        })
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "play_pause" => {
                menu_player.toggle_play_pause();
            }
            "toggle_overlay" => {
                let _ = toggle_overlay_window(app, &menu_db);
            }
            "toggle_ghost" => {
                let _ = toggle_overlay_click_through(app, &menu_db);
            }
            "show_main" => {
                show_and_focus_main_window(app);
            }
            "quit" => {
                close_overlay_window(app, &menu_db);
                if let Some(main_win) = app.get_webview_window("main") {
                    let _ = main_win.hide();
                }
                let quit_app = app.clone();
                let quit_player = menu_player.clone();
                tauri::async_runtime::spawn(async move {
                    quit_player.shutdown().await;
                    quit_app.exit(0);
                });
            }
            _ => {}
        })
        .build(app_handle)
        .map_err(|e| format!("Failed building system tray: {e}"))?;

    // Deduplicated tray menu label synchronization: only calls GTK/D-Bus `set_text`
    // when the displayed title or play/pause state actually changes.
    let mut rx = player.subscribe();
    let header_clone = header_item.clone();
    let play_clone = play_pause_item.clone();
    tauri::async_runtime::spawn(async move {
        let mut last_state: Option<(String, bool, &'static str)> = None;
        loop {
            let (next_header, next_enabled, next_play_label) = {
                let snap = rx.borrow_and_update();
                if snap.library_item_id.is_some() {
                    let is_playing = snap.status == "playing";
                    let status_prefix = if is_playing { "Playing" } else { "Paused" };
                    let header = truncate_label(&format!("{status_prefix}: {}", snap.title), 42);
                    let play_label = if is_playing {
                        "Pause"
                    } else {
                        "Resume Playback"
                    };
                    (header, true, play_label)
                } else {
                    ("ABSDesktop — Idle".to_string(), false, "Play / Pause")
                }
            };

            let should_update = match &last_state {
                Some((h, en, pl)) => {
                    h != &next_header || *en != next_enabled || *pl != next_play_label
                }
                None => true,
            };

            if should_update {
                let _ = header_clone.set_text(&next_header);
                let _ = play_clone.set_enabled(next_enabled);
                let _ = play_clone.set_text(next_play_label);
                last_state = Some((next_header, next_enabled, next_play_label));
            }

            if rx.changed().await.is_err() {
                break;
            }
        }
    });

    let overlay_item_clone = overlay_item.clone();
    let app_for_overlay = app_handle.clone();
    app_handle.listen("overlay-visibility-changed", move |_| {
        let vis = is_overlay_window_visible(&app_for_overlay);
        let _ = overlay_item_clone.set_text(if vis {
            "Hide Overlay HUD"
        } else {
            "Show Overlay HUD"
        });
    });

    let ghost_item_clone = ghost_item.clone();
    let db_for_ghost = db.clone();
    app_handle.listen("settings-changed", move |_| {
        let enabled = db_for_ghost
            .get_settings()
            .map(|s| s.overlay_click_through)
            .unwrap_or(false);
        let _ = ghost_item_clone.set_text(if enabled {
            "Disable Overlay Click-Through"
        } else {
            "Enable Overlay Click-Through"
        });
    });

    Ok(())
}

fn truncate_label(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        s.to_string()
    } else {
        let prefix: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        format!("{prefix}…")
    }
}
