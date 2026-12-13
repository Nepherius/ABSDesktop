use crate::abs_client::{AbsClient, Chapter, PlaybackSession};
use crate::db::Database;
use crate::downloads::DownloadManager;
use crate::stream_proxy::StreamProxy;
use crate::sync::SessionSyncer;
use crate::tracks::{
    compute_smart_rewind, find_current_chapter, map_global_to_track, map_track_to_global,
    resolve_next_chapter_target, resolve_prev_chapter_target,
};
use libmpv2::events::Event as MpvEvent;
use libmpv2::{mpv_end_file_reason, Mpv};
use serde::{Deserialize, Serialize};
use std::ffi::{CStr, CString};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender, TryRecvError};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tokio::sync::watch;

/// Full playback snapshot emitted on structural state changes (session load, play/pause,
/// speed, volume, chapter jump, error). Uses `Arc<Vec<Chapter>>` so Rust-side watch
/// broadcasts across MPRIS, tray, and worker threads are `O(1)` without cloning chapters.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackSnapshot {
    pub status: String,
    pub error: Option<String>,
    pub session_id: Option<String>,
    pub library_item_id: Option<String>,
    pub title: String,
    pub author_name: String,
    pub series_name: Option<String>,
    pub cover_url: Option<String>,
    pub local_art_url: Option<String>,
    pub current_time: f64,
    pub duration: f64,
    pub chapters: Arc<Vec<Chapter>>,
    pub current_chapter_index: Option<usize>,
    pub current_chapter_title: Option<String>,
    pub current_chapter_start: f64,
    pub current_chapter_end: f64,
    pub speed: f64,
    pub volume: f64,
    pub muted: bool,
    pub sleep_timer_mode: String,
    pub sleep_timer_remaining_sec: Option<u64>,
}

/// Compact ~160-byte payload emitted at ~4 Hz during active playback so WebKitGTK IPC
/// does not serialize hundreds of chapters on every position tick.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackTickPayload {
    pub current_time: f64,
    pub current_chapter_index: Option<usize>,
    pub current_chapter_title: Option<String>,
    pub current_chapter_start: f64,
    pub current_chapter_end: f64,
    pub sleep_timer_mode: String,
    pub sleep_timer_remaining_sec: Option<u64>,
}

impl Default for PlaybackSnapshot {
    fn default() -> Self {
        Self {
            status: "idle".to_string(),
            error: None,
            session_id: None,
            library_item_id: None,
            title: String::new(),
            author_name: String::new(),
            series_name: None,
            cover_url: None,
            local_art_url: None,
            current_time: 0.0,
            duration: 0.0,
            chapters: Arc::new(Vec::new()),
            current_chapter_index: None,
            current_chapter_title: None,
            current_chapter_start: 0.0,
            current_chapter_end: 0.0,
            speed: 1.0,
            volume: 0.85,
            muted: false,
            sleep_timer_mode: "off".to_string(),
            sleep_timer_remaining_sec: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", tag = "mode")]
pub enum SleepTimerSpec {
    Off,
    Minutes { minutes: u32 },
    EndOfChapter,
}

enum WorkerCommand {
    LoadSession {
        session: Box<PlaybackSession>,
        start_time: f64,
        cover_url: Option<String>,
        local_art_url: Option<String>,
    },
    SetLoading {
        item_id: String,
    },
    SetError {
        message: String,
    },
    Play,
    Pause,
    TogglePlayPause,
    Stop,
    SeekGlobal(f64),
    SkipRelative(f64),
    NextChapter,
    PrevChapter,
    JumpToChapter(usize),
    SetSpeed(f64),
    SetVolume(f64),
    SetMuted(bool),
    SetSleepTimer(SleepTimerSpec),
    UpdateLocalArtUrl {
        item_id: String,
        local_art_url: String,
    },
    Terminate {
        ack: Sender<()>,
    },
}

#[derive(Clone)]
pub struct PlayerController {
    cmd_tx: Sender<WorkerCommand>,
    snapshot_rx: watch::Receiver<PlaybackSnapshot>,
    client: AbsClient,
    proxy: StreamProxy,
    syncer: SessionSyncer,
    downloads: DownloadManager,
    db: Database,
}

enum ActiveSleepTimer {
    Off,
    Deadline(Instant),
    EndOfChapter { chapter_end: f64 },
}

struct WorkerState {
    session: Option<PlaybackSession>,
    active_track_idx: usize,
    pending_seek_offset: Option<f64>,
    ignore_next_end_file: bool,
    paused_since: Option<Instant>,
    last_tick: Instant,
    last_emit: Instant,
    sleep_timer: ActiveSleepTimer,
    snapshot: PlaybackSnapshot,
}

impl PlayerController {
    pub fn start(
        app_handle: AppHandle,
        client: AbsClient,
        proxy: StreamProxy,
        syncer: SessionSyncer,
        downloads: DownloadManager,
        db: Database,
    ) -> Self {
        let initial_settings = db.get_settings().unwrap_or_default();
        let initial_snapshot = PlaybackSnapshot {
            speed: initial_settings.playback_speed.clamp(0.5, 3.0),
            volume: initial_settings.volume.clamp(0.0, 1.0),
            muted: initial_settings.muted,
            ..PlaybackSnapshot::default()
        };

        let (cmd_tx, cmd_rx) = mpsc::channel::<WorkerCommand>();
        let (snap_tx, snapshot_rx) = watch::channel(initial_snapshot.clone());

        let worker_proxy = proxy.clone();
        let worker_syncer = syncer.clone();
        let worker_db = db.clone();

        std::thread::Builder::new()
            .name("absdesktop-libmpv".to_string())
            .spawn(move || {
                run_mpv_worker(
                    app_handle,
                    cmd_rx,
                    snap_tx,
                    initial_snapshot,
                    worker_proxy,
                    worker_syncer,
                    worker_db,
                );
            })
            .expect("Failed spawning libmpv worker thread");

        Self {
            cmd_tx,
            snapshot_rx,
            client,
            proxy,
            syncer,
            downloads,
            db,
        }
    }

    pub fn snapshot(&self) -> PlaybackSnapshot {
        self.snapshot_rx.borrow().clone()
    }

    pub fn subscribe(&self) -> watch::Receiver<PlaybackSnapshot> {
        self.snapshot_rx.clone()
    }

    pub async fn play_item(
        &self,
        library_item_id: String,
        start_time_override: Option<f64>,
    ) -> Result<PlaybackSnapshot, String> {
        let _ = self.cmd_tx.send(WorkerCommand::SetLoading {
            item_id: library_item_id.clone(),
        });

        let mut session = match self.client.start_playback_session(&library_item_id).await {
            Ok(s) => s,
            Err(err) => {
                // Offline fallback: play from local downloaded tracks if available
                if let Some(offline_sess) = self.downloads.build_offline_session(&library_item_id) {
                    log::info!(
                        "Server unreachable ({err}); playing downloaded offline copy of {library_item_id}"
                    );
                    offline_sess
                } else {
                    let _ = self.cmd_tx.send(WorkerCommand::SetError {
                        message: err.clone(),
                    });
                    return Err(err);
                }
            }
        };

        // Even when online, prefer verified local audio files for instant zero-latency seeking
        if let Some(local_tracks) = self.downloads.verified_local_tracks(&library_item_id) {
            if local_tracks.len() == session.audio_tracks.len() {
                session.audio_tracks = local_tracks;
            }
        }

        self.proxy
            .register_session(&session.id, &session.audio_tracks);

        let start_time = start_time_override
            .unwrap_or(session.current_time)
            .clamp(0.0, session.duration.max(0.0));

        let effective_start = if start_time_override.is_none()
            && session.duration > 10.0
            && start_time >= session.duration - 3.0
        {
            0.0
        } else {
            start_time
        };

        let cover_url = if session.has_cover {
            Some(format!(
                "{}/{}?width=400",
                self.proxy.cover_base_url(),
                session.library_item_id
            ))
        } else {
            None
        };

        self.syncer.start_session(
            session.id.clone(),
            session.library_item_id.clone(),
            session.duration,
            effective_start,
        );

        let _ = self.cmd_tx.send(WorkerCommand::LoadSession {
            session: Box::new(session.clone()),
            start_time: effective_start,
            cover_url,
            local_art_url: None,
        });

        if session.has_cover {
            let proxy_clone = self.proxy.clone();
            let tx_clone = self.cmd_tx.clone();
            let item_id_clone = session.library_item_id.clone();
            tauri::async_runtime::spawn(async move {
                if let Some(local_art_url) =
                    proxy_clone.ensure_cached_cover_url(&item_id_clone).await
                {
                    let _ = tx_clone.send(WorkerCommand::UpdateLocalArtUrl {
                        item_id: item_id_clone,
                        local_art_url,
                    });
                }
            });
        }

        Ok(self.snapshot())
    }

    pub fn play(&self) {
        let _ = self.cmd_tx.send(WorkerCommand::Play);
    }

    pub fn pause(&self) {
        let _ = self.cmd_tx.send(WorkerCommand::Pause);
    }

    pub fn toggle_play_pause(&self) {
        let _ = self.cmd_tx.send(WorkerCommand::TogglePlayPause);
    }

    pub fn stop(&self) {
        let _ = self.cmd_tx.send(WorkerCommand::Stop);
    }

    pub fn seek_global(&self, seconds: f64) {
        let _ = self.cmd_tx.send(WorkerCommand::SeekGlobal(seconds));
    }

    pub fn skip_relative(&self, delta_seconds: f64) {
        let _ = self.cmd_tx.send(WorkerCommand::SkipRelative(delta_seconds));
    }

    pub fn skip_backward_configured(&self) {
        let secs = self
            .db
            .get_settings()
            .map(|s| s.skip_back_sec as f64)
            .unwrap_or(15.0);
        self.skip_relative(-secs);
    }

    pub fn skip_forward_configured(&self) {
        let secs = self
            .db
            .get_settings()
            .map(|s| s.skip_forward_sec as f64)
            .unwrap_or(30.0);
        self.skip_relative(secs);
    }

    pub fn next_chapter(&self) {
        let _ = self.cmd_tx.send(WorkerCommand::NextChapter);
    }

    pub fn prev_chapter(&self) {
        let _ = self.cmd_tx.send(WorkerCommand::PrevChapter);
    }

    pub fn jump_to_chapter(&self, chapter_index: usize) {
        let _ = self
            .cmd_tx
            .send(WorkerCommand::JumpToChapter(chapter_index));
    }

    pub fn set_speed(&self, rate: f64) {
        let clamped = (rate * 100.0).round() / 100.0;
        let clamped = clamped.clamp(0.5, 3.0);
        if let Ok(mut s) = self.db.get_settings() {
            if (s.playback_speed - clamped).abs() > 1e-4 {
                s.playback_speed = clamped;
                let _ = self.db.save_settings(&s);
            }
        }
        let _ = self.cmd_tx.send(WorkerCommand::SetSpeed(clamped));
    }

    pub fn set_volume(&self, volume: f64) {
        let clamped = volume.clamp(0.0, 1.0);
        if let Ok(mut s) = self.db.get_settings() {
            s.volume = clamped;
            if clamped > 0.0 && s.muted {
                s.muted = false;
            }
            let _ = self.db.save_settings(&s);
        }
        let _ = self.cmd_tx.send(WorkerCommand::SetVolume(clamped));
    }

    pub fn set_muted(&self, muted: bool) {
        if let Ok(mut s) = self.db.get_settings() {
            s.muted = muted;
            let _ = self.db.save_settings(&s);
        }
        let _ = self.cmd_tx.send(WorkerCommand::SetMuted(muted));
    }

    pub fn set_sleep_timer(&self, spec: SleepTimerSpec) {
        let _ = self.cmd_tx.send(WorkerCommand::SetSleepTimer(spec));
    }

    /// Stops active playback and flushes/closes the ABS session while keeping the
    /// `libmpv` worker thread alive (used on account sign-out).
    pub async fn stop_and_close_session(&self) {
        let snap = self.snapshot();
        self.stop();
        if snap.session_id.is_some() {
            self.syncer
                .close_active_and_wait(Some(snap.current_time))
                .await;
            self.client.invalidate_user_cache();
        }
    }

    /// Cleanly flushes active session progress and terminates the `libmpv` worker thread
    /// so `mpv_terminate_destroy` releases audio hardware before process exit.
    pub async fn shutdown(&self) {
        self.stop_and_close_session().await;
        let (ack_tx, ack_rx) = mpsc::channel();
        if self
            .cmd_tx
            .send(WorkerCommand::Terminate { ack: ack_tx })
            .is_ok()
        {
            let _ = tauri::async_runtime::spawn_blocking(move || {
                let _ = ack_rx.recv_timeout(Duration::from_secs(2));
            })
            .await;
        }
    }
}

fn ensure_c_numeric_locale() {
    unsafe {
        libc::setlocale(libc::LC_NUMERIC, c"C".as_ptr());
    }
}

fn init_mpv_instance(
    initial_speed: f64,
    initial_vol: f64,
    initial_muted: bool,
) -> Result<Mpv, String> {
    ensure_c_numeric_locale();
    let mpv = Mpv::with_initializer(|init| {
        init.set_option("vid", "no")?;
        init.set_option("vo", "null")?;
        init.set_option("audio-pitch-correction", "yes")?;
        init.set_option("audio-client-name", "ABSDesktop")?;
        init.set_option("cache", "yes")?;
        init.set_option("demuxer-max-bytes", "33554432")?;
        init.set_option("demuxer-readahead-secs", 30.0)?;
        init.set_option("keep-open", "no")?;
        init.set_option("idle", "yes")?;
        // Never hand URLs to youtube-dl/yt-dlp or load user/system Lua/JS scripts.
        init.set_option("ytdl", "no")?;
        init.set_option("load-scripts", "no")?;
        Ok(())
    })
    .map_err(|e| format!("Failed initializing libmpv: {e}"))?;

    let _ = mpv.set_property("speed", initial_speed);
    let _ = mpv.set_property("volume", (initial_vol * 100.0).round());
    let _ = mpv.set_property("mute", initial_muted);
    Ok(mpv)
}

fn run_mpv_worker(
    app_handle: AppHandle,
    cmd_rx: Receiver<WorkerCommand>,
    snap_tx: watch::Sender<PlaybackSnapshot>,
    initial_snapshot: PlaybackSnapshot,
    proxy: StreamProxy,
    syncer: SessionSyncer,
    db: Database,
) {
    let mut state = WorkerState {
        session: None,
        active_track_idx: 0,
        pending_seek_offset: None,
        ignore_next_end_file: false,
        paused_since: None,
        last_tick: Instant::now(),
        last_emit: Instant::now(),
        sleep_timer: ActiveSleepTimer::Off,
        snapshot: initial_snapshot,
    };

    let mut mpv = match init_mpv_instance(
        state.snapshot.speed,
        state.snapshot.volume,
        state.snapshot.muted,
    ) {
        Ok(instance) => instance,
        Err(err) => {
            log::error!("{err}");
            state.snapshot.status = "error".to_string();
            state.snapshot.error = Some(err);
            emit_full_snapshot(&app_handle, &snap_tx, &mut state);
            return;
        }
    };

    loop {
        // Zero-CPU idle sleep: when not playing/loading and no deadline timer is ticking,
        // park the worker thread on `cmd_rx` instead of polling libmpv 20x/sec.
        let needs_active_loop = state.snapshot.status == "playing"
            || state.snapshot.status == "loading"
            || matches!(state.sleep_timer, ActiveSleepTimer::Deadline(_));

        if !needs_active_loop {
            drain_mpv_events(
                &mut mpv,
                &mut state,
                &proxy,
                &syncer,
                &app_handle,
                &snap_tx,
                0.0,
            );

            match cmd_rx.recv_timeout(Duration::from_secs(2)) {
                Ok(WorkerCommand::Terminate { ack }) => {
                    drop(mpv);
                    let _ = ack.send(());
                    return;
                }
                Ok(cmd) => {
                    state.last_tick = Instant::now();
                    handle_worker_command(
                        cmd,
                        &mut mpv,
                        &mut state,
                        &proxy,
                        &syncer,
                        &db,
                        &app_handle,
                        &snap_tx,
                    );
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => {
                    drop(mpv);
                    return;
                }
            }
            continue;
        }

        // 1. Drain all queued commands without blocking
        loop {
            match cmd_rx.try_recv() {
                Ok(WorkerCommand::Terminate { ack }) => {
                    drop(mpv);
                    let _ = ack.send(());
                    return;
                }
                Ok(cmd) => {
                    handle_worker_command(
                        cmd,
                        &mut mpv,
                        &mut state,
                        &proxy,
                        &syncer,
                        &db,
                        &app_handle,
                        &snap_tx,
                    );
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    drop(mpv);
                    return;
                }
            }
        }

        // 2. Wait up to 50ms on libmpv's internal event wakeup pipe (no extra sleep needed)
        drain_mpv_events(
            &mut mpv,
            &mut state,
            &proxy,
            &syncer,
            &app_handle,
            &snap_tx,
            0.05,
        );

        // 3. Periodic playback position + sleep timer + compact tick emission (~4 Hz)
        let now = Instant::now();
        let dt = now.duration_since(state.last_tick).as_secs_f64();
        state.last_tick = now;

        if state.snapshot.status == "playing" {
            if let Some(ref session) = state.session {
                if let Ok(track_pos) = mpv.get_property::<f64>("time-pos") {
                    let global_pos = map_track_to_global(
                        &session.audio_tracks,
                        state.active_track_idx,
                        track_pos,
                    );
                    state.snapshot.current_time = global_pos.clamp(0.0, session.duration.max(0.0));
                    refresh_chapter_fields(&mut state.snapshot);
                }
                if dt > 0.0 && dt < 2.0 {
                    syncer.record_tick(state.snapshot.current_time, dt);
                }
            }
        }

        check_sleep_timer(&mpv, &mut state, &syncer, &app_handle, &snap_tx);

        let should_periodic_emit = (state.snapshot.status == "playing"
            && now.duration_since(state.last_emit) >= Duration::from_millis(250))
            || (matches!(state.sleep_timer, ActiveSleepTimer::Deadline(_))
                && now.duration_since(state.last_emit) >= Duration::from_secs(1));

        if should_periodic_emit {
            emit_tick(&app_handle, &snap_tx, &mut state);
        }
    }
}

fn drain_mpv_events(
    mpv: &mut Mpv,
    state: &mut WorkerState,
    proxy: &StreamProxy,
    syncer: &SessionSyncer,
    app_handle: &AppHandle,
    snap_tx: &watch::Sender<PlaybackSnapshot>,
    initial_timeout: f64,
) {
    let mut timeout = initial_timeout;
    while let Some(ev_res) = mpv.event_context_mut().wait_event(timeout) {
        timeout = 0.0;
        match ev_res {
            Ok(MpvEvent::FileLoaded) => {
                let _ = mpv.set_property("start", "none");
                if let Some(offset) = state.pending_seek_offset.take() {
                    if offset > 0.2 {
                        let _ = mpv.set_property("time-pos", offset);
                    }
                }
                let _ = mpv.set_property("speed", state.snapshot.speed);
                let _ = mpv.set_property("pause", false);
                state.snapshot.status = "playing".to_string();
                state.snapshot.error = None;
                state.last_tick = Instant::now();
                emit_full_snapshot(app_handle, snap_tx, state);
            }
            Ok(MpvEvent::EndFile(reason)) => {
                if state.ignore_next_end_file {
                    state.ignore_next_end_file = false;
                    continue;
                }
                if reason == mpv_end_file_reason::Eof {
                    advance_to_next_track_or_finish(mpv, state, proxy, syncer, app_handle, snap_tx);
                }
            }
            Err(err) => {
                log::warn!("libmpv stream event error: {err}");
            }
            _ => {}
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_worker_command(
    cmd: WorkerCommand,
    mpv: &mut Mpv,
    state: &mut WorkerState,
    proxy: &StreamProxy,
    syncer: &SessionSyncer,
    db: &Database,
    app_handle: &AppHandle,
    snap_tx: &watch::Sender<PlaybackSnapshot>,
) {
    match cmd {
        WorkerCommand::Terminate { ack } => {
            let _ = ack.send(());
        }
        WorkerCommand::SetLoading { item_id } => {
            state.snapshot.status = "loading".to_string();
            state.snapshot.error = None;
            state.snapshot.library_item_id = Some(item_id);
            emit_full_snapshot(app_handle, snap_tx, state);
        }
        WorkerCommand::SetError { message } => {
            state.snapshot.status = "error".to_string();
            state.snapshot.error = Some(message);
            emit_full_snapshot(app_handle, snap_tx, state);
        }
        WorkerCommand::UpdateLocalArtUrl {
            item_id,
            local_art_url,
        } => {
            if state.snapshot.library_item_id.as_deref() == Some(item_id.as_str()) {
                state.snapshot.local_art_url = Some(local_art_url);
                emit_full_snapshot(app_handle, snap_tx, state);
            }
        }
        WorkerCommand::LoadSession {
            session,
            start_time,
            cover_url,
            local_art_url,
        } => {
            let (track_idx, local_offset) = map_global_to_track(&session.audio_tracks, start_time);

            state.active_track_idx = track_idx;
            state.paused_since = None;
            state.snapshot.session_id = Some(session.id.clone());
            state.snapshot.library_item_id = Some(session.library_item_id.clone());
            state.snapshot.title = session.title.clone();
            state.snapshot.author_name = session.author_name.clone();
            state.snapshot.series_name = session.series_name.clone();
            state.snapshot.cover_url = cover_url;
            state.snapshot.local_art_url = local_art_url;
            state.snapshot.duration = session.duration;
            state.snapshot.current_time = start_time;
            state.snapshot.chapters = Arc::new(session.chapters.clone());
            state.snapshot.status = "loading".to_string();
            state.snapshot.error = None;
            refresh_chapter_fields(&mut state.snapshot);

            if let ActiveSleepTimer::EndOfChapter {
                ref mut chapter_end,
            } = state.sleep_timer
            {
                if state.snapshot.current_chapter_end > 0.0 {
                    *chapter_end = state.snapshot.current_chapter_end;
                }
            }

            state.session = Some(*session);
            load_track_at(mpv, state, proxy, track_idx, local_offset);
            emit_full_snapshot(app_handle, snap_tx, state);
        }
        WorkerCommand::Play => {
            if state.session.is_none() {
                return;
            }
            apply_smart_rewind_on_resume(mpv, state, proxy, db);
            let _ = mpv.set_property("pause", false);
            state.paused_since = None;
            state.last_tick = Instant::now();
            state.snapshot.status = "playing".to_string();
            emit_full_snapshot(app_handle, snap_tx, state);
        }
        WorkerCommand::Pause => {
            if state.session.is_none() || state.snapshot.status != "playing" {
                return;
            }
            let _ = mpv.set_property("pause", true);
            state.paused_since = Some(Instant::now());
            state.snapshot.status = "paused".to_string();
            syncer.flush_now(state.snapshot.current_time);
            emit_full_snapshot(app_handle, snap_tx, state);
        }
        WorkerCommand::TogglePlayPause => {
            if state.snapshot.status == "playing" {
                handle_worker_command(
                    WorkerCommand::Pause,
                    mpv,
                    state,
                    proxy,
                    syncer,
                    db,
                    app_handle,
                    snap_tx,
                );
            } else if state.session.is_some() {
                handle_worker_command(
                    WorkerCommand::Play,
                    mpv,
                    state,
                    proxy,
                    syncer,
                    db,
                    app_handle,
                    snap_tx,
                );
            }
        }
        WorkerCommand::Stop => {
            state.ignore_next_end_file = true;
            let _ = mpv.command("stop", &[]);
            state.session = None;
            state.paused_since = None;
            state.sleep_timer = ActiveSleepTimer::Off;
            state.snapshot.status = "idle".to_string();
            state.snapshot.session_id = None;
            state.snapshot.sleep_timer_mode = "off".to_string();
            state.snapshot.sleep_timer_remaining_sec = None;
            emit_full_snapshot(app_handle, snap_tx, state);
        }
        WorkerCommand::SeekGlobal(target) => {
            seek_to_global(mpv, state, proxy, syncer, target);
            emit_full_snapshot(app_handle, snap_tx, state);
        }
        WorkerCommand::SkipRelative(delta) => {
            let target = state.snapshot.current_time + delta;
            seek_to_global(mpv, state, proxy, syncer, target);
            emit_full_snapshot(app_handle, snap_tx, state);
        }
        WorkerCommand::NextChapter => {
            if let Some(target) = resolve_next_chapter_target(
                state.snapshot.chapters.as_slice(),
                state.snapshot.current_time,
            ) {
                seek_to_global(mpv, state, proxy, syncer, target + 0.05);
                emit_full_snapshot(app_handle, snap_tx, state);
            }
        }
        WorkerCommand::PrevChapter => {
            let target = resolve_prev_chapter_target(
                state.snapshot.chapters.as_slice(),
                state.snapshot.current_time,
            );
            seek_to_global(mpv, state, proxy, syncer, target);
            emit_full_snapshot(app_handle, snap_tx, state);
        }
        WorkerCommand::JumpToChapter(idx) => {
            if let Some(ch) = state.snapshot.chapters.get(idx) {
                let target = ch.start;
                seek_to_global(mpv, state, proxy, syncer, target + 0.05);
                emit_full_snapshot(app_handle, snap_tx, state);
            }
        }
        WorkerCommand::SetSpeed(rate) => {
            let _ = mpv.set_property("speed", rate);
            state.snapshot.speed = rate;
            emit_full_snapshot(app_handle, snap_tx, state);
        }
        WorkerCommand::SetVolume(vol) => {
            let _ = mpv.set_property("volume", (vol * 100.0).round());
            state.snapshot.volume = vol;
            if vol > 0.0 && state.snapshot.muted {
                let _ = mpv.set_property("mute", false);
                state.snapshot.muted = false;
            }
            emit_full_snapshot(app_handle, snap_tx, state);
        }
        WorkerCommand::SetMuted(muted) => {
            let _ = mpv.set_property("mute", muted);
            state.snapshot.muted = muted;
            emit_full_snapshot(app_handle, snap_tx, state);
        }
        WorkerCommand::SetSleepTimer(spec) => {
            match spec {
                SleepTimerSpec::Off => {
                    state.sleep_timer = ActiveSleepTimer::Off;
                    state.snapshot.sleep_timer_mode = "off".to_string();
                    state.snapshot.sleep_timer_remaining_sec = None;
                }
                SleepTimerSpec::Minutes { minutes } => {
                    if minutes == 0 {
                        state.sleep_timer = ActiveSleepTimer::Off;
                        state.snapshot.sleep_timer_mode = "off".to_string();
                        state.snapshot.sleep_timer_remaining_sec = None;
                    } else {
                        let dur = Duration::from_secs(minutes as u64 * 60);
                        state.sleep_timer = ActiveSleepTimer::Deadline(Instant::now() + dur);
                        state.snapshot.sleep_timer_mode = "minutes".to_string();
                        state.snapshot.sleep_timer_remaining_sec = Some(dur.as_secs());
                    }
                }
                SleepTimerSpec::EndOfChapter => {
                    let target_end = if state.snapshot.current_chapter_end > 0.0 {
                        state.snapshot.current_chapter_end
                    } else {
                        state.snapshot.duration
                    };
                    if target_end > state.snapshot.current_time {
                        state.sleep_timer = ActiveSleepTimer::EndOfChapter {
                            chapter_end: target_end,
                        };
                        state.snapshot.sleep_timer_mode = "end_of_chapter".to_string();
                        state.snapshot.sleep_timer_remaining_sec = Some(
                            (target_end - state.snapshot.current_time).max(0.0).round() as u64,
                        );
                    }
                }
            }
            emit_full_snapshot(app_handle, snap_tx, state);
        }
    }
}

fn load_track_at(
    mpv: &Mpv,
    state: &mut WorkerState,
    proxy: &StreamProxy,
    track_idx: usize,
    local_offset: f64,
) {
    let Some(ref session) = state.session else {
        return;
    };
    let Some(track) = session.audio_tracks.get(track_idx) else {
        return;
    };

    let url = proxy.stream_url_for_track(&session.id, track_idx, track);
    if state.snapshot.status == "playing" || state.snapshot.status == "paused" {
        state.ignore_next_end_file = true;
    }

    if local_offset > 0.2 {
        let _ = mpv.set_property("start", format!("+{local_offset:.3}"));
        state.pending_seek_offset = Some(local_offset);
    } else {
        let _ = mpv.set_property("start", "none");
        state.pending_seek_offset = None;
    }

    if let Err(err) = mpv_command_argv(mpv, &["loadfile", &url, "replace"]) {
        state.snapshot.status = "error".to_string();
        state.snapshot.error = Some(format!("Failed loading audio stream: {err}"));
    }
}

/// Runs an mpv command from a pre-split argument vector via `mpv_command`.
///
/// `Mpv::command` joins arguments into one string for `mpv_command_string`, which re-parses
/// quotes and `;` separators, so any server-influenced text (session ids, track URLs) could
/// inject extra commands such as `run`. The argv form performs no parsing at all.
fn mpv_command_argv(mpv: &Mpv, args: &[&str]) -> Result<(), String> {
    let owned: Vec<CString> = args
        .iter()
        .map(|a| CString::new(*a).map_err(|_| "mpv argument contains a NUL byte".to_string()))
        .collect::<Result<_, _>>()?;
    let mut argv: Vec<*const std::os::raw::c_char> = owned.iter().map(|c| c.as_ptr()).collect();
    argv.push(std::ptr::null());

    // SAFETY: `mpv.ctx` is a live handle owned by `mpv`; `argv` is a NULL-terminated array of
    // pointers into `owned`, which outlives the call. mpv copies the arguments before returning.
    let code = unsafe { libmpv2_sys::mpv_command(mpv.ctx.as_ptr(), argv.as_mut_ptr()) };
    if code >= 0 {
        Ok(())
    } else {
        // SAFETY: mpv_error_string returns a static, NUL-terminated string for any error code.
        let msg = unsafe { CStr::from_ptr(libmpv2_sys::mpv_error_string(code)) };
        Err(msg.to_string_lossy().into_owned())
    }
}

fn seek_to_global(
    mpv: &Mpv,
    state: &mut WorkerState,
    proxy: &StreamProxy,
    syncer: &SessionSyncer,
    raw_target: f64,
) {
    let Some(ref session) = state.session else {
        return;
    };
    let clamped = raw_target.clamp(0.0, (session.duration - 0.25).max(0.0));
    let (target_track, local_offset) = map_global_to_track(&session.audio_tracks, clamped);

    state.snapshot.current_time = clamped;
    refresh_chapter_fields(&mut state.snapshot);

    if let ActiveSleepTimer::EndOfChapter {
        ref mut chapter_end,
    } = state.sleep_timer
    {
        if state.snapshot.current_chapter_end > 0.0 {
            *chapter_end = state.snapshot.current_chapter_end;
        }
    }

    if target_track == state.active_track_idx && state.snapshot.status != "loading" {
        let _ = mpv.set_property("time-pos", local_offset);
    } else {
        let was_paused = state.snapshot.status == "paused";
        state.active_track_idx = target_track;
        load_track_at(mpv, state, proxy, target_track, local_offset);
        if was_paused {
            let _ = mpv.set_property("pause", true);
            state.snapshot.status = "paused".to_string();
        }
    }

    syncer.flush_now(clamped);
}

fn apply_smart_rewind_on_resume(
    mpv: &Mpv,
    state: &mut WorkerState,
    proxy: &StreamProxy,
    db: &Database,
) {
    let Some(paused_at) = state.paused_since.take() else {
        return;
    };
    let configured = db.get_settings().map(|s| s.smart_rewind_sec).unwrap_or(5);
    let paused_secs = paused_at.elapsed().as_secs();
    let rewind = compute_smart_rewind(paused_secs, configured);
    if rewind <= 0.0 {
        return;
    }

    let Some(ref session) = state.session else {
        return;
    };
    let new_global = (state.snapshot.current_time - rewind).max(0.0);
    let (target_track, local_offset) = map_global_to_track(&session.audio_tracks, new_global);
    state.snapshot.current_time = new_global;
    refresh_chapter_fields(&mut state.snapshot);

    if target_track == state.active_track_idx {
        let _ = mpv.set_property("time-pos", local_offset);
    } else {
        state.active_track_idx = target_track;
        load_track_at(mpv, state, proxy, target_track, local_offset);
    }
}

fn advance_to_next_track_or_finish(
    mpv: &Mpv,
    state: &mut WorkerState,
    proxy: &StreamProxy,
    syncer: &SessionSyncer,
    app_handle: &AppHandle,
    snap_tx: &watch::Sender<PlaybackSnapshot>,
) {
    let next_idx = state.active_track_idx + 1;
    let total_tracks = state
        .session
        .as_ref()
        .map(|s| s.audio_tracks.len())
        .unwrap_or(0);

    if next_idx < total_tracks {
        state.active_track_idx = next_idx;
        if let Some(ref session) = state.session {
            if let Some(next_track) = session.audio_tracks.get(next_idx) {
                state.snapshot.current_time = next_track.start_offset;
                refresh_chapter_fields(&mut state.snapshot);
            }
        }
        syncer.flush_now(state.snapshot.current_time);
        load_track_at(mpv, state, proxy, next_idx, 0.0);
        emit_full_snapshot(app_handle, snap_tx, state);
    } else {
        state.snapshot.current_time = state.snapshot.duration;
        state.snapshot.status = "paused".to_string();
        state.sleep_timer = ActiveSleepTimer::Off;
        state.snapshot.sleep_timer_mode = "off".to_string();
        state.snapshot.sleep_timer_remaining_sec = None;
        syncer.flush_now(state.snapshot.duration);
        emit_full_snapshot(app_handle, snap_tx, state);
    }
}

fn check_sleep_timer(
    mpv: &Mpv,
    state: &mut WorkerState,
    syncer: &SessionSyncer,
    app_handle: &AppHandle,
    snap_tx: &watch::Sender<PlaybackSnapshot>,
) {
    let mut should_pause = false;
    match state.sleep_timer {
        ActiveSleepTimer::Off => {}
        ActiveSleepTimer::Deadline(deadline) => {
            let now = Instant::now();
            if now >= deadline {
                should_pause = true;
            } else {
                state.snapshot.sleep_timer_remaining_sec =
                    Some(deadline.duration_since(now).as_secs());
            }
        }
        ActiveSleepTimer::EndOfChapter { chapter_end } => {
            if state.snapshot.current_time >= chapter_end - 0.3 {
                should_pause = true;
            } else {
                let raw_left = (chapter_end - state.snapshot.current_time).max(0.0);
                let speed = state.snapshot.speed.max(0.5);
                state.snapshot.sleep_timer_remaining_sec = Some((raw_left / speed).round() as u64);
            }
        }
    }

    if should_pause {
        state.sleep_timer = ActiveSleepTimer::Off;
        state.snapshot.sleep_timer_mode = "off".to_string();
        state.snapshot.sleep_timer_remaining_sec = None;
        if state.snapshot.status == "playing" {
            let _ = mpv.set_property("pause", true);
            state.paused_since = Some(Instant::now());
            state.snapshot.status = "paused".to_string();
            syncer.flush_now(state.snapshot.current_time);
        }
        emit_full_snapshot(app_handle, snap_tx, state);
    }
}

fn refresh_chapter_fields(snapshot: &mut PlaybackSnapshot) {
    if let Some((idx, ch)) =
        find_current_chapter(snapshot.chapters.as_slice(), snapshot.current_time)
    {
        snapshot.current_chapter_index = Some(idx);
        snapshot.current_chapter_title = Some(ch.title.clone());
        snapshot.current_chapter_start = ch.start;
        snapshot.current_chapter_end = if ch.end > ch.start {
            ch.end
        } else {
            snapshot.duration
        };
    } else {
        snapshot.current_chapter_index = None;
        snapshot.current_chapter_title = None;
        snapshot.current_chapter_start = 0.0;
        snapshot.current_chapter_end = snapshot.duration;
    }
}

fn emit_full_snapshot(
    app_handle: &AppHandle,
    snap_tx: &watch::Sender<PlaybackSnapshot>,
    state: &mut WorkerState,
) {
    state.last_emit = Instant::now();
    let _ = snap_tx.send(state.snapshot.clone());
    let _ = app_handle.emit("playback-state", &state.snapshot);
}

fn emit_tick(
    app_handle: &AppHandle,
    snap_tx: &watch::Sender<PlaybackSnapshot>,
    state: &mut WorkerState,
) {
    state.last_emit = Instant::now();
    let _ = snap_tx.send(state.snapshot.clone());
    let tick = PlaybackTickPayload {
        current_time: state.snapshot.current_time,
        current_chapter_index: state.snapshot.current_chapter_index,
        current_chapter_title: state.snapshot.current_chapter_title.clone(),
        current_chapter_start: state.snapshot.current_chapter_start,
        current_chapter_end: state.snapshot.current_chapter_end,
        sleep_timer_mode: state.snapshot.sleep_timer_mode.clone(),
        sleep_timer_remaining_sec: state.snapshot.sleep_timer_remaining_sec,
    };
    let _ = app_handle.emit("playback-tick", &tick);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headless_mpv() -> Mpv {
        Mpv::with_initializer(|init| {
            init.set_option("vo", "null")?;
            init.set_option("ao", "null")?;
            init.set_option("idle", "yes")?;
            init.set_option("volume", 100.0)?;
            Ok(())
        })
        .expect("init headless mpv")
    }

    /// A server-controlled session id containing quotes and `;` must stay one argument.
    #[test]
    fn loadfile_argv_cannot_inject_extra_mpv_commands() {
        ensure_c_numeric_locale();
        // `#` starts an mpv input comment, swallowing the rest of the original command string.
        let payload = "http://127.0.0.1:9/x/stream/a\" ; set volume 7 #/0";

        // Control: the string-based API really does execute the smuggled command.
        let vulnerable = headless_mpv();
        let _ = vulnerable.command("loadfile", &[&format!("\"{payload}\""), "replace"]);
        let vol: f64 = vulnerable.get_property("volume").unwrap();
        assert!(
            (vol - 7.0).abs() < 1e-6,
            "control case should be injectable"
        );

        let mpv = headless_mpv();
        mpv_command_argv(&mpv, &["loadfile", payload, "replace"]).expect("loadfile");
        let vol: f64 = mpv.get_property("volume").unwrap();
        assert!(
            (vol - 100.0).abs() < 1e-6,
            "argv form must not run injected commands"
        );
    }

    #[test]
    fn mpv_command_argv_rejects_nul_bytes() {
        ensure_c_numeric_locale();
        let mpv = headless_mpv();
        assert!(mpv_command_argv(&mpv, &["loadfile", "a\0b"]).is_err());
    }
}
