use crate::abs_client::{
    resolve_server_url, AbsClient, AudioTrack, BookDetail, BookSummary, PlaybackSession,
};
use crate::db::{Database, DownloadedBookRecord};
use crate::error::{AppError, AppResult};
use crate::stream_proxy::StreamProxy;
use chrono::Utc;
use futures_util::StreamExt;
use reqwest::StatusCode;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter};
use tokio::fs;
use tokio::io::AsyncWriteExt;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadProgressPayload {
    pub item_id: String,
    pub status: String, // "downloading" | "completed" | "error"
    pub completed_tracks: usize,
    pub total_tracks: usize,
    pub downloaded_bytes: u64,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadedBookInfo {
    pub item_id: String,
    pub library_id: String,
    pub summary: BookSummary,
    pub total_bytes: u64,
    pub downloaded_at: i64,
}

#[derive(Clone)]
pub struct DownloadManager {
    downloads_root: PathBuf,
    db: Database,
    client: AbsClient,
    proxy: StreamProxy,
    active_ids: Arc<Mutex<HashSet<String>>>,
}

impl DownloadManager {
    pub fn new(
        app_data_dir: &Path,
        db: Database,
        client: AbsClient,
        proxy: StreamProxy,
    ) -> AppResult<Self> {
        let downloads_root = app_data_dir.join("downloads");
        std::fs::create_dir_all(&downloads_root)
            .map_err(|e| AppError::Database(format!("Failed creating downloads dir: {e}")))?;

        // Remove staging folders left behind if the app exited mid-download.
        if let Ok(entries) = std::fs::read_dir(&downloads_root) {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if name.starts_with('.') && name.contains(".staging-") {
                    let _ = std::fs::remove_dir_all(entry.path());
                }
            }
        }

        Ok(Self {
            downloads_root,
            db,
            client,
            proxy,
            active_ids: Arc::new(Mutex::new(HashSet::new())),
        })
    }

    pub fn list_downloaded_ids(&self) -> AppResult<Vec<String>> {
        let records = self.db.list_downloaded_books(None)?;
        Ok(records.into_iter().map(|r| r.item_id).collect())
    }

    pub fn list_downloads(&self, library_id: Option<&str>) -> AppResult<Vec<DownloadedBookInfo>> {
        let records = self.db.list_downloaded_books(library_id)?;
        let mut items = Vec::with_capacity(records.len());
        for rec in records {
            if let Ok(summary) = serde_json::from_str::<BookSummary>(&rec.summary_json) {
                items.push(DownloadedBookInfo {
                    item_id: rec.item_id,
                    library_id: rec.library_id,
                    summary,
                    total_bytes: rec.total_bytes,
                    downloaded_at: rec.downloaded_at,
                });
            }
        }
        Ok(items)
    }

    pub fn cached_detail(&self, item_id: &str) -> Option<BookDetail> {
        let rec = self.db.get_downloaded_book(item_id).ok()??;
        serde_json::from_str::<BookDetail>(&rec.detail_json).ok()
    }

    /// Returns verified local `file://` audio tracks if all downloaded files exist on disk.
    pub fn verified_local_tracks(&self, item_id: &str) -> Option<Vec<AudioTrack>> {
        let rec = self.db.get_downloaded_book(item_id).ok()??;
        let tracks: Vec<AudioTrack> = serde_json::from_str(&rec.tracks_json).ok()?;
        if tracks.is_empty() {
            return None;
        }
        let all_exist = tracks.iter().all(|t| {
            let path = t.content_url.trim_start_matches("file://");
            Path::new(path).is_file()
        });
        if all_exist {
            Some(tracks)
        } else {
            None
        }
    }

    /// Constructs a completely offline `PlaybackSession` from cached SQLite metadata & local files.
    pub fn build_offline_session(&self, item_id: &str) -> Option<PlaybackSession> {
        let detail = self.cached_detail(item_id)?;
        let local_tracks = self.verified_local_tracks(item_id)?;
        Some(PlaybackSession {
            id: format!("offline-{}", Uuid::new_v4()),
            library_item_id: detail.summary.id.clone(),
            title: detail.summary.title.clone(),
            author_name: detail.summary.author_name.clone(),
            series_name: detail.summary.series_name.clone(),
            play_method: 0,
            duration: detail.summary.duration,
            current_time: detail.summary.current_time,
            chapters: detail.chapters,
            audio_tracks: local_tracks,
            has_cover: detail.summary.has_cover,
        })
    }

    pub async fn remove_download(&self, item_id: &str) -> AppResult<()> {
        if self
            .active_ids
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .contains(item_id)
        {
            return Err(AppError::Validation(
                "This audiobook is still downloading; wait for it to finish first".to_string(),
            ));
        }
        let safe_id = sanitize_item_dir(item_id);
        if !safe_id.is_empty() {
            let book_dir = self.downloads_root.join(&safe_id);
            if book_dir.exists() {
                let _ = fs::remove_dir_all(&book_dir).await;
            }
        }
        self.db.remove_downloaded_book(item_id)?;
        Ok(())
    }

    pub async fn download_book(
        &self,
        app_handle: AppHandle,
        item_id: String,
    ) -> AppResult<DownloadedBookInfo> {
        let safe_id = sanitize_item_dir(&item_id);
        if safe_id.is_empty() {
            return Err(AppError::Validation(
                "Invalid audiobook item ID".to_string(),
            ));
        }

        {
            let mut active = self.active_ids.lock().unwrap_or_else(|e| e.into_inner());
            if !active.insert(item_id.clone()) {
                return Err(AppError::Validation(
                    "This audiobook is already downloading".to_string(),
                ));
            }
        }

        let outcome = self.perform_download(&app_handle, &item_id, &safe_id).await;

        {
            let mut active = self.active_ids.lock().unwrap_or_else(|e| e.into_inner());
            active.remove(&item_id);
        }

        if let Err(ref err) = outcome {
            let _ = app_handle.emit(
                "download-progress",
                &DownloadProgressPayload {
                    item_id,
                    status: "error".to_string(),
                    completed_tracks: 0,
                    total_tracks: 0,
                    downloaded_bytes: 0,
                    error: Some(err.to_string()),
                },
            );
        }

        outcome
    }

    async fn perform_download(
        &self,
        app_handle: &AppHandle,
        item_id: &str,
        safe_id: &str,
    ) -> AppResult<DownloadedBookInfo> {
        let detail = self
            .client
            .get_item_detail(item_id)
            .await
            .map_err(AppError::Network)?;

        let discovery_session = self
            .client
            .start_playback_session(item_id)
            .await
            .map_err(AppError::Network)?;

        // Immediately close the temporary discovery session on ABS
        let _ = self.client.close_session(&discovery_session.id, None).await;

        if discovery_session
            .audio_tracks
            .iter()
            .any(|t| t.content_url.contains(".m3u8"))
        {
            return Err(AppError::Validation(
                "Server returned an HLS transcode stream; direct file download is unavailable for this item."
                    .to_string(),
            ));
        }

        let total_tracks = discovery_session.audio_tracks.len();
        let book_dir = self.downloads_root.join(safe_id);
        // Download into a private staging dir and only swap it into place once every track
        // succeeded, so failures never leave partial files or clobber an existing download.
        let staging_dir = self
            .downloads_root
            .join(format!(".{safe_id}.staging-{}", Uuid::new_v4()));
        fs::create_dir_all(&staging_dir)
            .await
            .map_err(|e| AppError::Database(format!("Failed creating book download dir: {e}")))?;

        let result = self
            .download_tracks_into(
                app_handle,
                item_id,
                &discovery_session.audio_tracks,
                &staging_dir,
                &book_dir,
            )
            .await;
        let (local_tracks, total_bytes) = match result {
            Ok(done) => done,
            Err(err) => {
                let _ = fs::remove_dir_all(&staging_dir).await;
                return Err(err);
            }
        };

        if fs::metadata(&book_dir).await.is_ok() {
            let _ = fs::remove_dir_all(&book_dir).await;
        }
        if let Err(e) = fs::rename(&staging_dir, &book_dir).await {
            let _ = fs::remove_dir_all(&staging_dir).await;
            return Err(AppError::Database(format!(
                "Failed finalizing download folder: {e}"
            )));
        }

        if detail.summary.has_cover {
            let _ = self.proxy.ensure_cached_cover_url(item_id).await;
        }

        let downloaded_at = Utc::now().timestamp();
        let summary_json = serde_json::to_string(&detail.summary)?;
        let detail_json = serde_json::to_string(&detail)?;
        let tracks_json = serde_json::to_string(&local_tracks)?;

        let rec = DownloadedBookRecord {
            item_id: item_id.to_string(),
            library_id: detail.summary.library_id.clone(),
            summary_json,
            detail_json,
            tracks_json,
            total_bytes,
            downloaded_at,
        };
        self.db.upsert_downloaded_book(&rec)?;

        let _ = app_handle.emit(
            "download-progress",
            &DownloadProgressPayload {
                item_id: item_id.to_string(),
                status: "completed".to_string(),
                completed_tracks: total_tracks,
                total_tracks,
                downloaded_bytes: total_bytes,
                error: None,
            },
        );

        Ok(DownloadedBookInfo {
            item_id: item_id.to_string(),
            library_id: detail.summary.library_id.clone(),
            summary: detail.summary,
            total_bytes,
            downloaded_at,
        })
    }

    /// Downloads every track into `staging_dir`, returning track records whose `file://`
    /// URLs already point at `final_dir` (where the staging dir is moved on success).
    async fn download_tracks_into(
        &self,
        app_handle: &AppHandle,
        item_id: &str,
        tracks: &[AudioTrack],
        staging_dir: &Path,
        final_dir: &Path,
    ) -> AppResult<(Vec<AudioTrack>, u64)> {
        let total_tracks = tracks.len();
        let _ = app_handle.emit(
            "download-progress",
            &DownloadProgressPayload {
                item_id: item_id.to_string(),
                status: "downloading".to_string(),
                completed_tracks: 0,
                total_tracks,
                downloaded_bytes: 0,
                error: None,
            },
        );

        let mut total_bytes = 0_u64;
        let mut local_tracks = Vec::with_capacity(total_tracks);

        for (idx, track) in tracks.iter().enumerate() {
            let ext = infer_audio_extension(&track.content_url, &track.mime_type);
            let file_name = format!("track_{idx:04}.{ext}");
            let final_path = final_dir.join(&file_name);
            let staged_path = staging_dir.join(&file_name);
            let part_path = staging_dir.join(format!("{file_name}.part"));

            let bytes_written = self
                .download_single_track(
                    app_handle,
                    item_id,
                    &track.content_url,
                    &part_path,
                    idx,
                    total_tracks,
                    total_bytes,
                )
                .await?;

            fs::rename(&part_path, &staged_path)
                .await
                .map_err(|e| AppError::Database(format!("Failed finalizing track file: {e}")))?;

            total_bytes += bytes_written;

            let mut local_track = track.clone();
            local_track.index = idx;
            local_track.content_url = format!("file://{}", final_path.to_string_lossy());
            local_tracks.push(local_track);

            let _ = app_handle.emit(
                "download-progress",
                &DownloadProgressPayload {
                    item_id: item_id.to_string(),
                    status: "downloading".to_string(),
                    completed_tracks: idx + 1,
                    total_tracks,
                    downloaded_bytes: total_bytes,
                    error: None,
                },
            );
        }

        Ok((local_tracks, total_bytes))
    }

    #[allow(clippy::too_many_arguments)]
    async fn download_single_track(
        &self,
        app_handle: &AppHandle,
        item_id: &str,
        remote_path: &str,
        part_path: &Path,
        track_idx: usize,
        total_tracks: usize,
        prior_bytes: u64,
    ) -> AppResult<u64> {
        let auth = self.client.auth();
        let http = self.client.http();
        let server_url = auth.server_url();
        let token = auth
            .access_token()
            .ok_or_else(|| AppError::Auth("Not authenticated".to_string()))?;

        let full_url = resolve_server_url(&server_url, remote_path).map_err(AppError::Network)?;

        let mut resp = http
            .get(&full_url)
            .bearer_auth(&token)
            .send()
            .await
            .map_err(|e| AppError::Network(format!("Track download network error: {e}")))?;

        if resp.status() == StatusCode::UNAUTHORIZED {
            let fresh = auth.refresh_access_token(http, Some(&token)).await?;
            resp = http
                .get(&full_url)
                .bearer_auth(&fresh)
                .send()
                .await
                .map_err(|e| AppError::Network(format!("Track retry network error: {e}")))?;
        }

        if !resp.status().is_success() {
            return Err(AppError::Network(format!(
                "Track download failed with status {}",
                resp.status()
            )));
        }

        let mut file = fs::File::create(part_path)
            .await
            .map_err(|e| AppError::Database(format!("Failed creating track file: {e}")))?;

        let mut stream = resp.bytes_stream();
        let mut track_bytes = 0_u64;
        let mut last_progress_emit = std::time::Instant::now();

        while let Some(chunk_res) = stream.next().await {
            let chunk = chunk_res.map_err(|e| {
                AppError::Network(format!("Interrupted while streaming track: {e}"))
            })?;
            file.write_all(&chunk)
                .await
                .map_err(|e| AppError::Database(format!("Disk write error: {e}")))?;
            track_bytes += chunk.len() as u64;

            if last_progress_emit.elapsed() >= std::time::Duration::from_millis(350) {
                last_progress_emit = std::time::Instant::now();
                let _ = app_handle.emit(
                    "download-progress",
                    &DownloadProgressPayload {
                        item_id: item_id.to_string(),
                        status: "downloading".to_string(),
                        completed_tracks: track_idx,
                        total_tracks,
                        downloaded_bytes: prior_bytes + track_bytes,
                        error: None,
                    },
                );
            }
        }

        file.flush()
            .await
            .map_err(|e| AppError::Database(format!("Disk flush error: {e}")))?;

        Ok(track_bytes)
    }
}

fn sanitize_item_dir(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect()
}

fn infer_audio_extension(content_url: &str, mime_type: &str) -> &'static str {
    let clean_url = content_url.split('?').next().unwrap_or(content_url);
    if clean_url.ends_with(".m4b") {
        return "m4b";
    }
    if clean_url.ends_with(".m4a") {
        return "m4a";
    }
    if clean_url.ends_with(".mp3") {
        return "mp3";
    }
    if clean_url.ends_with(".opus") {
        return "opus";
    }
    if clean_url.ends_with(".ogg") {
        return "ogg";
    }
    if clean_url.ends_with(".flac") {
        return "flac";
    }
    match mime_type {
        "audio/mp4" | "audio/x-m4b" | "audio/x-m4a" => "m4b",
        "audio/flac" => "flac",
        "audio/ogg" => "ogg",
        "audio/opus" => "opus",
        _ => "mp3",
    }
}
