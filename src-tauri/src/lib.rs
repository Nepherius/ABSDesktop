pub mod abs_client;
pub mod auth;
pub mod commands;
pub mod db;
pub mod downloads;
pub mod error;
pub mod mpris;
pub mod overlay;
pub mod player;
pub mod secret_store;
pub mod shortcuts;
pub mod stream_proxy;
pub mod sync;
pub mod tracks;
pub mod tray;

use abs_client::AbsClient;
use auth::AuthManager;
use db::Database;
use downloads::DownloadManager;
use overlay::{close_overlay_window, show_or_create_overlay};
use player::PlayerController;
use stream_proxy::StreamProxy;
use sync::SessionSyncer;
use tauri::Manager;

#[derive(Clone)]
pub struct AppContext {
    pub db: Database,
    pub auth: AuthManager,
    pub client: AbsClient,
    pub proxy: StreamProxy,
    pub syncer: SessionSyncer,
    pub downloads: DownloadManager,
    pub player: PlayerController,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(target_os = "linux")]
    overlay::prefer_x11_backend_for_positioned_windows();

    tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(tauri_plugin_process::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .level_for(
                            "tao::platform_impl::platform::event_loop::runner",
                            log::LevelFilter::Error,
                        )
                        .build(),
                )?;
            }

            let app_dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
            std::fs::create_dir_all(&app_dir).map_err(|e| e.to_string())?;

            let db_path = app_dir.join("absdesktop.db");
            let db = Database::open(&db_path)?;
            let auth = AuthManager::new(db.clone(), &app_dir);

            let http = reqwest::Client::builder()
                .user_agent(concat!("ABSDesktop/", env!("CARGO_PKG_VERSION")))
                .connect_timeout(std::time::Duration::from_secs(12))
                .pool_idle_timeout(std::time::Duration::from_secs(60))
                .pool_max_idle_per_host(6)
                .build()
                .map_err(|e| format!("Failed building HTTP client: {e}"))?;

            let client = AbsClient::new(http.clone(), auth.clone(), db.clone());

            let proxy =
                tauri::async_runtime::block_on(StreamProxy::start(http, auth.clone(), &app_dir))?;

            let syncer = SessionSyncer::start(client.clone(), db.clone());
            let downloads =
                DownloadManager::new(&app_dir, db.clone(), client.clone(), proxy.clone())?;
            let player = PlayerController::start(
                app.handle().clone(),
                client.clone(),
                proxy.clone(),
                syncer.clone(),
                downloads.clone(),
                db.clone(),
            );

            mpris::spawn_mpris_server(app.handle().clone(), player.clone());
            if let Err(err) = tray::setup_system_tray(app.handle(), player.clone(), db.clone()) {
                log::warn!("System tray unavailable: {err}");
            }

            if let Ok(saved_settings) = db.get_settings() {
                if saved_settings.overlay_visible {
                    let _ = show_or_create_overlay(
                        app.handle(),
                        &db,
                        saved_settings.overlay_x,
                        saved_settings.overlay_y,
                        Some(saved_settings.overlay_width),
                        Some(saved_settings.overlay_height),
                    );
                }

                // Register global shortcuts on an async worker task after GTK main loop begins
                let shortcut_app = app.handle().clone();
                let shortcut_db = db.clone();
                let shortcut_player = player.clone();
                tauri::async_runtime::spawn(async move {
                    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
                    shortcuts::sync_global_shortcuts(
                        &shortcut_app,
                        &saved_settings,
                        &shortcut_db,
                        &shortcut_player,
                    );
                });
            }

            let close_app = app.handle().clone();
            let close_db = db.clone();
            let close_player = player.clone();
            if let Some(main_window) = app.get_webview_window("main") {
                let win_ref = main_window.clone();
                main_window.on_window_event(move |event| {
                    if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        close_overlay_window(&close_app, &close_db);
                        let _ = win_ref.hide();

                        let should_tray = close_db
                            .get_settings()
                            .map(|s| s.close_to_tray)
                            .unwrap_or(true);
                        if !should_tray {
                            let exit_app = close_app.clone();
                            let exit_player = close_player.clone();
                            tauri::async_runtime::spawn(async move {
                                exit_player.shutdown().await;
                                exit_app.exit(0);
                            });
                        }
                    }
                });
            }

            app.manage(AppContext {
                db,
                auth,
                client,
                proxy,
                syncer,
                downloads,
                player,
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::auth_settings::bootstrap_app,
            commands::auth_settings::auth_login_password,
            commands::auth_settings::auth_login_api_key,
            commands::auth_settings::auth_logout,
            commands::auth_settings::get_settings,
            commands::auth_settings::update_settings,
            commands::auth_settings::save_overlay_geometry,
            commands::auth_settings::reset_overlay_geometry,
            commands::downloads::downloads_get_ids,
            commands::downloads::downloads_list,
            commands::downloads::downloads_start,
            commands::downloads::downloads_remove,
            commands::library::abs_get_libraries,
            commands::library::abs_get_home_shelves,
            commands::library::abs_get_library_items,
            commands::library::abs_get_library_filters,
            commands::library::abs_get_series,
            commands::library::abs_get_authors,
            commands::library::abs_get_author_detail,
            commands::library::abs_get_item_detail,
            commands::library::abs_create_bookmark,
            commands::library::abs_update_bookmark,
            commands::library::abs_delete_bookmark,
            commands::library::abs_set_item_finished,
            commands::player::player_get_snapshot,
            commands::player::player_play_item,
            commands::player::player_toggle_play_pause,
            commands::player::player_play,
            commands::player::player_pause,
            commands::player::player_prepare_for_relaunch,
            commands::player::player_seek,
            commands::player::player_skip,
            commands::player::player_skip_backward,
            commands::player::player_skip_forward,
            commands::player::player_next_chapter,
            commands::player::player_prev_chapter,
            commands::player::player_jump_to_chapter,
            commands::player::player_set_speed,
            commands::player::player_set_volume,
            commands::player::player_set_muted,
            commands::player::player_set_sleep_timer,
            commands::overlay::show_overlay,
            commands::overlay::hide_overlay,
            commands::overlay::toggle_overlay,
            commands::overlay::is_overlay_visible,
            commands::overlay::get_overlay_geometry,
            commands::overlay::refresh_overlay_topmost,
            commands::overlay::get_linux_display_server,
            commands::overlay::focus_main_window,
            commands::overlay::set_overlay_ghost_mode,
            commands::overlay::toggle_overlay_ghost_mode,
        ])
        .run(tauri::generate_context!())
        .expect("error while running ABSDesktop");
}
