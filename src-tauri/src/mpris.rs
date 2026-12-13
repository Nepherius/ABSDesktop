#[cfg(target_os = "linux")]
mod linux_mpris {
    use crate::overlay::show_and_focus_main_window;
    use crate::player::{PlaybackSnapshot, PlayerController};
    use mpris_server::{Metadata, PlaybackStatus, Player, Time, TrackId};
    use tauri::AppHandle;

    /// Memoization key preventing redundant Metadata map allocations and D-Bus property
    /// comparisons on every 250ms playback tick when track/chapter metadata hasn't changed.
    #[derive(PartialEq, Eq, Default)]
    struct MprisMetaFingerprint {
        item_id: Option<String>,
        title: String,
        chapter_title: Option<String>,
        author: String,
        series: Option<String>,
        art_url: Option<String>,
        duration_micros: i64,
    }

    pub fn spawn_mpris_server(app_handle: AppHandle, player_ctrl: PlayerController) {
        let mut rx = player_ctrl.subscribe();

        std::thread::Builder::new()
            .name("absdesktop-mpris".to_string())
            .spawn(move || {
                let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                else {
                    log::warn!("Failed creating Tokio current-thread runtime for MPRIS");
                    return;
                };

                let local = tokio::task::LocalSet::new();
                rt.block_on(local.run_until(async move {
                    let mpris = match Player::builder("absdesktop")
                        .identity("ABSDesktop")
                        .desktop_entry("absdesktop")
                        .can_raise(true)
                        .can_quit(false)
                        .can_play(true)
                        .can_pause(true)
                        .can_go_next(true)
                        .can_go_previous(true)
                        .can_seek(true)
                        .can_control(true)
                        .minimum_rate(0.5)
                        .maximum_rate(3.0)
                        .build()
                        .await
                    {
                        Ok(p) => p,
                        Err(err) => {
                            log::warn!("Could not register D-Bus MPRIS2 player: {err}");
                            return;
                        }
                    };

                    let raise_app = app_handle.clone();
                    mpris.connect_raise(move |_| {
                        show_and_focus_main_window(&raise_app);
                    });

                    let c_play = player_ctrl.clone();
                    mpris.connect_play(move |_| c_play.play());

                    let c_pause = player_ctrl.clone();
                    mpris.connect_pause(move |_| c_pause.pause());

                    let c_toggle = player_ctrl.clone();
                    mpris.connect_play_pause(move |_| c_toggle.toggle_play_pause());

                    let c_stop = player_ctrl.clone();
                    mpris.connect_stop(move |_| c_stop.stop());

                    let c_next = player_ctrl.clone();
                    mpris.connect_next(move |_| c_next.next_chapter());

                    let c_prev = player_ctrl.clone();
                    mpris.connect_previous(move |_| c_prev.prev_chapter());

                    let c_seek = player_ctrl.clone();
                    mpris.connect_seek(move |_, offset| {
                        let delta_sec = offset.as_micros() as f64 / 1_000_000.0;
                        c_seek.skip_relative(delta_sec);
                    });

                    let c_set_pos = player_ctrl.clone();
                    mpris.connect_set_position(move |_, _, pos| {
                        let target_sec = (pos.as_micros() as f64 / 1_000_000.0).max(0.0);
                        c_set_pos.seek_global(target_sec);
                    });

                    let c_rate = player_ctrl.clone();
                    mpris.connect_set_rate(move |_, rate| {
                        c_rate.set_speed(rate);
                    });

                    let c_vol = player_ctrl.clone();
                    mpris.connect_set_volume(move |_, vol| {
                        c_vol.set_volume(vol);
                    });

                    tokio::task::spawn_local(mpris.run());

                    let mut last_time_sec = 0.0_f64;
                    let mut last_meta_fp = MprisMetaFingerprint::default();

                    loop {
                        let snap = rx.borrow_and_update().clone();
                        apply_snapshot_to_mpris(
                            &mpris,
                            &snap,
                            &mut last_time_sec,
                            &mut last_meta_fp,
                        )
                        .await;
                        if rx.changed().await.is_err() {
                            break;
                        }
                    }
                }));
            })
            .ok();
    }

    async fn apply_snapshot_to_mpris(
        mpris: &Player,
        snap: &PlaybackSnapshot,
        last_time_sec: &mut f64,
        last_meta_fp: &mut MprisMetaFingerprint,
    ) {
        let status = match snap.status.as_str() {
            "playing" => PlaybackStatus::Playing,
            "paused" | "loading" => {
                if snap.library_item_id.is_some() {
                    PlaybackStatus::Paused
                } else {
                    PlaybackStatus::Stopped
                }
            }
            _ => PlaybackStatus::Stopped,
        };
        let _ = mpris.set_playback_status(status).await;

        let has_item = snap.library_item_id.is_some();
        let _ = mpris.set_can_play(has_item).await;
        let _ = mpris.set_can_pause(has_item).await;
        let _ = mpris.set_can_seek(has_item).await;
        let _ = mpris
            .set_can_go_next(has_item && !snap.chapters.is_empty())
            .await;
        let _ = mpris.set_can_go_previous(has_item).await;

        let _ = mpris.set_rate(snap.speed).await;
        let effective_vol = if snap.muted { 0.0 } else { snap.volume };
        let _ = mpris.set_volume(effective_vol).await;

        let pos_micros = (snap.current_time.max(0.0) * 1_000_000.0).round() as i64;
        let pos_time = Time::from_micros(pos_micros);
        mpris.set_position(pos_time);

        if (snap.current_time - *last_time_sec).abs() > 2.5 {
            let _ = mpris.seeked(pos_time).await;
        }
        *last_time_sec = snap.current_time;

        let dur_micros = if snap.duration > 0.0 {
            (snap.duration * 1_000_000.0).round() as i64
        } else {
            0
        };

        let next_fp = MprisMetaFingerprint {
            item_id: snap.library_item_id.clone(),
            title: snap.title.clone(),
            chapter_title: snap.current_chapter_title.clone(),
            author: snap.author_name.clone(),
            series: snap.series_name.clone(),
            art_url: snap.local_art_url.clone(),
            duration_micros: dur_micros,
        };

        if next_fp == *last_meta_fp {
            return;
        }
        *last_meta_fp = next_fp;

        if let Some(ref item_id) = snap.library_item_id {
            let clean_id: String = item_id
                .chars()
                .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
                .collect();
            let track_path = format!("/com/absdesktop/item/{clean_id}");
            let mut builder = Metadata::builder();
            if let Ok(tid) = TrackId::try_from(track_path) {
                builder = builder.trackid(tid);
            }

            let display_title = match snap.current_chapter_title.as_deref() {
                Some(ch) if !ch.is_empty() && ch != snap.title => {
                    format!("{} — {}", snap.title, ch)
                }
                _ => snap.title.clone(),
            };
            builder = builder.title(display_title);

            if !snap.author_name.is_empty() {
                builder = builder.artist([snap.author_name.as_str()]);
            }
            if let Some(ref series) = snap.series_name {
                builder = builder.album(series.as_str());
            } else if !snap.title.is_empty() {
                builder = builder.album(snap.title.as_str());
            }
            if dur_micros > 0 {
                builder = builder.length(Time::from_micros(dur_micros));
            }
            if let Some(ref art) = snap.local_art_url {
                builder = builder.art_url(art.as_str());
            }

            let _ = mpris.set_metadata(builder.build()).await;
        } else {
            let _ = mpris.set_metadata(Metadata::new()).await;
        }
    }
}

#[cfg(target_os = "linux")]
pub use linux_mpris::spawn_mpris_server;

#[cfg(not(target_os = "linux"))]
pub fn spawn_mpris_server(
    _app_handle: tauri::AppHandle,
    _player_ctrl: crate::player::PlayerController,
) {
}
