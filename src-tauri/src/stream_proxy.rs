use crate::abs_client::{resolve_server_url, AudioTrack};
use crate::auth::AuthManager;
use axum::body::Body;
use axum::extract::{Path as AxumPath, Query, State};
use axum::http::{header, HeaderMap, HeaderValue, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::any;
use axum::Router;
use rand::Rng;
use serde::Deserialize;
use std::collections::hash_map::DefaultHasher;
use std::collections::{HashMap, VecDeque};
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::SystemTime;
use tokio::fs;
use tokio::sync::Mutex as AsyncMutex;
use uuid::Uuid;

const MAX_REGISTERED_SESSIONS: usize = 8;
const MAX_COVER_CACHE_BYTES: u64 = 150 * 1024 * 1024; // 150 MiB bounded disk cache
const MAX_COVER_IMAGE_BYTES: usize = 16 * 1024 * 1024; // refuse absurdly large cover responses
const PRUNE_EVERY_N_WRITES: u32 = 64;

/// Bounded LRU-style ring buffer of active session audio tracks so long-lived desktop
/// runs never accumulate unbounded session metadata or accidentally wipe active sessions.
#[derive(Default)]
struct BoundedSessionRegistry {
    entries: VecDeque<(String, Arc<Vec<String>>)>,
    capacity: usize,
}

impl BoundedSessionRegistry {
    fn new(capacity: usize) -> Self {
        Self {
            entries: VecDeque::with_capacity(capacity),
            capacity: capacity.max(1),
        }
    }

    fn insert(&mut self, session_id: String, track_urls: Vec<String>) {
        self.entries.retain(|(id, _)| id != &session_id);
        if self.entries.len() >= self.capacity {
            self.entries.pop_front();
        }
        self.entries.push_back((session_id, Arc::new(track_urls)));
    }

    fn get_track_url(&self, session_id: &str, track_idx: usize) -> Option<String> {
        self.entries
            .iter()
            .rev()
            .find(|(id, _)| id == session_id)
            .and_then(|(_, tracks)| tracks.get(track_idx).cloned())
    }
}

/// Per-key singleflight lock registry so concurrent image requests for the same cover
/// coalesce onto a single upstream download and automatically prune idle lock entries.
#[derive(Default)]
struct InflightImageLocks {
    locks: Mutex<HashMap<String, Arc<AsyncMutex<()>>>>,
    /// Counts cache writes so the on-disk cache is re-pruned periodically, not only at startup.
    writes_since_prune: AtomicU32,
}

impl InflightImageLocks {
    fn acquire_key_lock(&self, key: &str) -> Arc<AsyncMutex<()>> {
        let mut guard = self.locks.lock().unwrap_or_else(|e| e.into_inner());
        if guard.len() > 64 {
            guard.retain(|_, arc| Arc::strong_count(arc) > 1);
        }
        Arc::clone(
            guard
                .entry(key.to_string())
                .or_insert_with(|| Arc::new(AsyncMutex::new(()))),
        )
    }

    fn release_if_idle(&self, key: &str) {
        if let Ok(mut guard) = self.locks.lock() {
            if let Some(existing) = guard.get(key) {
                if Arc::strong_count(existing) <= 1 {
                    guard.remove(key);
                }
            }
        }
    }
}

#[derive(Clone)]
pub struct StreamProxy {
    port: u16,
    nonce: String,
    covers_dir: PathBuf,
    http: reqwest::Client,
    auth: AuthManager,
    sessions: Arc<RwLock<BoundedSessionRegistry>>,
    inflight_images: Arc<InflightImageLocks>,
}

#[derive(Clone)]
struct ProxyState {
    nonce: String,
    covers_dir: PathBuf,
    http: reqwest::Client,
    auth: AuthManager,
    sessions: Arc<RwLock<BoundedSessionRegistry>>,
    inflight_images: Arc<InflightImageLocks>,
}

#[derive(Debug, Deserialize)]
struct CoverQuery {
    width: Option<u32>,
}

impl StreamProxy {
    pub async fn start(
        http: reqwest::Client,
        auth: AuthManager,
        app_data_dir: &Path,
    ) -> Result<Self, String> {
        let covers_dir = app_data_dir.join("covers");
        std::fs::create_dir_all(&covers_dir)
            .map_err(|e| format!("Failed creating covers cache dir: {e}"))?;

        let prune_dir = covers_dir.clone();
        tauri::async_runtime::spawn(async move {
            prune_cover_cache_dir(&prune_dir, MAX_COVER_CACHE_BYTES).await;
        });

        let nonce = generate_hex_nonce();
        let sessions = Arc::new(RwLock::new(BoundedSessionRegistry::new(
            MAX_REGISTERED_SESSIONS,
        )));
        let inflight_images = Arc::new(InflightImageLocks::default());

        let state = ProxyState {
            nonce: nonce.clone(),
            covers_dir: covers_dir.clone(),
            http: http.clone(),
            auth: auth.clone(),
            sessions: sessions.clone(),
            inflight_images: inflight_images.clone(),
        };

        let app = Router::new()
            .route(
                "/{nonce}/stream/{session_id}/{track_idx}",
                any(handle_direct_stream),
            )
            .route("/{nonce}/hls/{*remote_path}", any(handle_hls_passthrough))
            .route("/{nonce}/cover/{item_id}", axum::routing::get(handle_cover))
            .route(
                "/{nonce}/author-image/{author_id}",
                axum::routing::get(handle_author_image),
            )
            .with_state(state);

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .map_err(|e| format!("Failed binding loopback stream proxy: {e}"))?;
        let port = listener
            .local_addr()
            .map_err(|e| format!("Failed reading loopback proxy port: {e}"))?
            .port();

        tauri::async_runtime::spawn(async move {
            if let Err(err) = axum::serve(listener, app).await {
                log::error!("Loopback stream proxy exited unexpectedly: {err}");
            }
        });

        Ok(Self {
            port,
            nonce,
            covers_dir,
            http,
            auth,
            sessions,
            inflight_images,
        })
    }

    pub fn base_url(&self) -> String {
        format!("http://127.0.0.1:{}/{}", self.port, self.nonce)
    }

    pub fn cover_base_url(&self) -> String {
        format!("{}/cover", self.base_url())
    }

    pub fn register_session(&self, session_id: &str, tracks: &[AudioTrack]) {
        if let Ok(mut guard) = self.sessions.write() {
            let urls = tracks.iter().map(|t| t.content_url.clone()).collect();
            guard.insert(session_id.to_string(), urls);
        }
    }

    pub fn stream_url_for_track(
        &self,
        session_id: &str,
        track_index: usize,
        track: &AudioTrack,
    ) -> String {
        if let Some(local_path) = track.content_url.strip_prefix("file://") {
            local_path.to_string()
        } else if track.content_url.contains(".m3u8") {
            // Absolute HLS URLs are reduced to their path; the proxy re-attaches the server origin.
            let path = reqwest::Url::parse(&track.content_url)
                .map(|u| match u.query() {
                    Some(q) => format!("{}?{q}", u.path()),
                    None => u.path().to_string(),
                })
                .unwrap_or_else(|_| track.content_url.clone());
            let clean = path.trim_start_matches('/');
            format!("{}/hls/{clean}", self.base_url())
        } else {
            let safe_session = percent_encoding::utf8_percent_encode(
                session_id,
                percent_encoding::NON_ALPHANUMERIC,
            );
            format!("{}/stream/{safe_session}/{track_index}", self.base_url())
        }
    }

    pub async fn ensure_cached_cover_url(&self, item_id: &str) -> Option<String> {
        let safe_id = sanitize_id(item_id);
        if safe_id.is_empty() {
            return None;
        }
        let filename = cache_filename(&self.auth.server_url(), &format!("{safe_id}_400"));
        let path = fetch_or_cache_image(
            &self.http,
            &self.auth,
            &self.covers_dir,
            &self.inflight_images,
            &filename,
            &format!("/api/items/{safe_id}/cover?width=400&format=jpeg"),
        )
        .await
        .ok()?;

        Some(format!("file://{}", path.to_string_lossy()))
    }
}

fn generate_hex_nonce() -> String {
    let mut bytes = [0u8; 16];
    rand::rng().fill(&mut bytes);
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Cache file name scoped to the current server so covers from one server are never shown
/// for an item with the same id on another.
fn cache_filename(server_url: &str, stem: &str) -> String {
    let mut hasher = DefaultHasher::new();
    server_url.trim_end_matches('/').hash(&mut hasher);
    format!("{:016x}_{stem}.jpg", hasher.finish())
}

/// HLS passthrough may only reach the server's `/hls/` tree (checked after URL normalization,
/// so `..` or `%2e%2e` segments cannot escape it).
fn resolve_hls_url(server_url: &str, remote_path: &str) -> Option<String> {
    let normalized = format!("/{}", remote_path.trim_start_matches('/'));
    let full = resolve_server_url(server_url, &normalized).ok()?;
    let parsed = reqwest::Url::parse(&full).ok()?;
    let base_path = reqwest::Url::parse(server_url)
        .ok()?
        .path()
        .trim_end_matches('/')
        .to_string();
    parsed
        .path()
        .starts_with(&format!("{base_path}/hls/"))
        .then(|| parsed.to_string())
}

fn sanitize_id(raw: &str) -> String {
    raw.chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
        .collect()
}

async fn handle_direct_stream(
    State(state): State<ProxyState>,
    method: Method,
    AxumPath((nonce, session_id, track_idx)): AxumPath<(String, String, usize)>,
    headers: HeaderMap,
) -> Response {
    if nonce != state.nonce {
        return StatusCode::FORBIDDEN.into_response();
    }
    if method != Method::GET && method != Method::HEAD {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }

    let content_url = {
        let Ok(guard) = state.sessions.read() else {
            return StatusCode::INTERNAL_SERVER_ERROR.into_response();
        };
        guard.get_track_url(&session_id, track_idx)
    };

    let Some(remote_path) = content_url else {
        return StatusCode::NOT_FOUND.into_response();
    };

    proxy_media_stream(&state, method, &remote_path, &headers).await
}

async fn handle_hls_passthrough(
    State(state): State<ProxyState>,
    method: Method,
    AxumPath((nonce, remote_path)): AxumPath<(String, String)>,
    headers: HeaderMap,
) -> Response {
    if nonce != state.nonce {
        return StatusCode::FORBIDDEN.into_response();
    }
    if method != Method::GET && method != Method::HEAD {
        return StatusCode::METHOD_NOT_ALLOWED.into_response();
    }
    let Some(full_url) = resolve_hls_url(&state.auth.server_url(), &remote_path) else {
        return StatusCode::FORBIDDEN.into_response();
    };
    proxy_media_stream(&state, method, &full_url, &headers).await
}

async fn proxy_media_stream(
    state: &ProxyState,
    method: Method,
    remote_path: &str,
    incoming_headers: &HeaderMap,
) -> Response {
    let server_url = state.auth.server_url();
    let Some(token) = state.auth.access_token() else {
        return StatusCode::UNAUTHORIZED.into_response();
    };
    if server_url.is_empty() {
        return StatusCode::SERVICE_UNAVAILABLE.into_response();
    }

    let Ok(full_url) = resolve_server_url(&server_url, remote_path) else {
        log::warn!("Stream proxy refused a track URL outside the configured server");
        return StatusCode::FORBIDDEN.into_response();
    };

    let req_method = if method == Method::HEAD {
        reqwest::Method::HEAD
    } else {
        reqwest::Method::GET
    };

    let send_upstream = |bearer: &str| {
        let mut req = state
            .http
            .request(req_method.clone(), &full_url)
            .bearer_auth(bearer);
        if let Some(range) = incoming_headers.get(header::RANGE) {
            if let Ok(r_str) = range.to_str() {
                req = req.header(reqwest::header::RANGE, r_str);
            }
        }
        if let Some(if_range) = incoming_headers.get(header::IF_RANGE) {
            if let Ok(ir_str) = if_range.to_str() {
                req = req.header(reqwest::header::IF_RANGE, ir_str);
            }
        }
        req
    };

    let mut upstream = match send_upstream(&token).send().await {
        Ok(r) => r,
        Err(err) => {
            log::warn!("Stream proxy upstream network error: {err}");
            return StatusCode::BAD_GATEWAY.into_response();
        }
    };

    if upstream.status() == reqwest::StatusCode::UNAUTHORIZED {
        if let Ok(fresh_token) = state
            .auth
            .refresh_access_token(&state.http, Some(&token))
            .await
        {
            if let Ok(retried) = send_upstream(&fresh_token).send().await {
                upstream = retried;
            }
        }
    }

    let status =
        StatusCode::from_u16(upstream.status().as_u16()).unwrap_or(StatusCode::BAD_GATEWAY);
    let mut builder = Response::builder().status(status);

    let forwarded_headers = [
        (reqwest::header::CONTENT_TYPE, header::CONTENT_TYPE),
        (reqwest::header::CONTENT_LENGTH, header::CONTENT_LENGTH),
        (reqwest::header::CONTENT_RANGE, header::CONTENT_RANGE),
        (reqwest::header::ACCEPT_RANGES, header::ACCEPT_RANGES),
        (reqwest::header::ETAG, header::ETAG),
        (reqwest::header::LAST_MODIFIED, header::LAST_MODIFIED),
    ];

    if let Some(out_headers) = builder.headers_mut() {
        for (src, dst) in forwarded_headers {
            if let Some(val) = upstream.headers().get(src) {
                if let Ok(hv) = HeaderValue::from_bytes(val.as_bytes()) {
                    out_headers.insert(dst, hv);
                }
            }
        }
    }

    let body = if method == Method::HEAD {
        Body::empty()
    } else {
        Body::from_stream(upstream.bytes_stream())
    };

    builder
        .body(body)
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

async fn handle_cover(
    State(state): State<ProxyState>,
    AxumPath((nonce, item_id)): AxumPath<(String, String)>,
    Query(query): Query<CoverQuery>,
    headers: HeaderMap,
) -> Response {
    if nonce != state.nonce {
        return StatusCode::FORBIDDEN.into_response();
    }
    let width = query.width.unwrap_or(400).clamp(64, 1200);
    let safe_id = sanitize_id(&item_id);
    if safe_id.is_empty() {
        return StatusCode::BAD_REQUEST.into_response();
    }

    let filename = cache_filename(&state.auth.server_url(), &format!("{safe_id}_{width}"));
    let remote = format!("/api/items/{safe_id}/cover?width={width}&format=jpeg");

    serve_cached_image(&state, &filename, &remote, &headers).await
}

async fn handle_author_image(
    State(state): State<ProxyState>,
    AxumPath((nonce, author_id)): AxumPath<(String, String)>,
    headers: HeaderMap,
) -> Response {
    if nonce != state.nonce {
        return StatusCode::FORBIDDEN.into_response();
    }
    let safe_id = sanitize_id(&author_id);
    if safe_id.is_empty() {
        return StatusCode::BAD_REQUEST.into_response();
    }

    let filename = cache_filename(&state.auth.server_url(), &format!("author_{safe_id}"));
    let remote = format!("/api/authors/{safe_id}/image?width=300&format=jpeg");

    serve_cached_image(&state, &filename, &remote, &headers).await
}

async fn serve_cached_image(
    state: &ProxyState,
    filename: &str,
    remote_api_path: &str,
    headers: &HeaderMap,
) -> Response {
    let file_path = match fetch_or_cache_image(
        &state.http,
        &state.auth,
        &state.covers_dir,
        &state.inflight_images,
        filename,
        remote_api_path,
    )
    .await
    {
        Ok(path) => path,
        Err(status) => return status.into_response(),
    };

    let Ok(meta) = fs::metadata(&file_path).await else {
        return StatusCode::NOT_FOUND.into_response();
    };

    let etag = format!("\"{filename}-{}\"", meta.len());
    if let Some(inm) = headers
        .get(header::IF_NONE_MATCH)
        .and_then(|v| v.to_str().ok())
    {
        if inm == etag {
            return Response::builder()
                .status(StatusCode::NOT_MODIFIED)
                .header(header::ETAG, &etag)
                .header(header::CACHE_CONTROL, "public, max-age=86400")
                .body(Body::empty())
                .unwrap_or_else(|_| StatusCode::NOT_MODIFIED.into_response());
        }
    }

    match fs::read(&file_path).await {
        Ok(bytes) => Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "image/jpeg")
            .header(header::ETAG, etag)
            .header(header::CACHE_CONTROL, "public, max-age=86400")
            .body(Body::from(bytes))
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response()),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn fetch_or_cache_image(
    http: &reqwest::Client,
    auth: &AuthManager,
    covers_dir: &Path,
    inflight: &InflightImageLocks,
    filename: &str,
    remote_api_path: &str,
) -> Result<PathBuf, StatusCode> {
    let target_path = covers_dir.join(filename);
    if let Ok(meta) = fs::metadata(&target_path).await {
        if meta.len() > 0 {
            return Ok(target_path);
        }
    }

    let key_mutex = inflight.acquire_key_lock(filename);
    let result = {
        let _guard = key_mutex.lock().await;

        // Re-check disk cache once lock is acquired (coalesced concurrent request)
        if let Ok(meta) = fs::metadata(&target_path).await {
            if meta.len() > 0 {
                return Ok(target_path);
            }
        }

        let server_url = auth.server_url();
        let token = auth.access_token().ok_or(StatusCode::UNAUTHORIZED)?;
        if server_url.is_empty() {
            return Err(StatusCode::SERVICE_UNAVAILABLE);
        }

        let url = format!("{server_url}{remote_api_path}");
        let mut resp = http
            .get(&url)
            .bearer_auth(&token)
            .send()
            .await
            .map_err(|_| StatusCode::BAD_GATEWAY)?;

        if resp.status() == reqwest::StatusCode::UNAUTHORIZED {
            if let Ok(fresh) = auth.refresh_access_token(http, Some(&token)).await {
                resp = http
                    .get(&url)
                    .bearer_auth(&fresh)
                    .send()
                    .await
                    .map_err(|_| StatusCode::BAD_GATEWAY)?;
            }
        }

        if !resp.status().is_success() {
            return Err(StatusCode::NOT_FOUND);
        }
        if resp
            .content_length()
            .is_some_and(|len| len > MAX_COVER_IMAGE_BYTES as u64)
        {
            return Err(StatusCode::BAD_GATEWAY);
        }

        let mut bytes: Vec<u8> = Vec::new();
        let mut stream = resp.bytes_stream();
        while let Some(chunk) = futures_util::StreamExt::next(&mut stream).await {
            let chunk = chunk.map_err(|_| StatusCode::BAD_GATEWAY)?;
            if bytes.len() + chunk.len() > MAX_COVER_IMAGE_BYTES {
                return Err(StatusCode::BAD_GATEWAY);
            }
            bytes.extend_from_slice(&chunk);
        }
        if bytes.is_empty() {
            return Err(StatusCode::NOT_FOUND);
        }

        let tmp_path = covers_dir.join(format!("{filename}.{}.tmp", Uuid::new_v4()));
        if fs::write(&tmp_path, &bytes).await.is_ok()
            && fs::rename(&tmp_path, &target_path).await.is_err()
        {
            let _ = fs::remove_file(&tmp_path).await;
        }

        if inflight.writes_since_prune.fetch_add(1, Ordering::Relaxed) + 1 >= PRUNE_EVERY_N_WRITES {
            inflight.writes_since_prune.store(0, Ordering::Relaxed);
            let prune_dir = covers_dir.to_path_buf();
            tauri::async_runtime::spawn(async move {
                prune_cover_cache_dir(&prune_dir, MAX_COVER_CACHE_BYTES).await;
            });
        }

        Ok(target_path)
    };
    drop(key_mutex);
    inflight.release_if_idle(filename);
    result
}

async fn prune_cover_cache_dir(covers_dir: &Path, max_bytes: u64) {
    let Ok(mut dir) = fs::read_dir(covers_dir).await else {
        return;
    };

    let mut files: Vec<(PathBuf, u64, SystemTime)> = Vec::new();
    let mut total_bytes = 0_u64;

    while let Ok(Some(entry)) = dir.next_entry().await {
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) == Some("tmp") {
            let _ = fs::remove_file(&path).await;
            continue;
        }
        if let Ok(meta) = entry.metadata().await {
            if meta.is_file() {
                let len = meta.len();
                let mtime = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                total_bytes += len;
                files.push((path, len, mtime));
            }
        }
    }

    if total_bytes <= max_bytes {
        return;
    }

    // Evict oldest cached covers until under 80% of max_bytes
    files.sort_by_key(|(_, _, mtime)| *mtime);
    let target_bytes = (max_bytes * 4) / 5;
    for (path, len, _) in files {
        if total_bytes <= target_bytes {
            break;
        }
        if fs::remove_file(&path).await.is_ok() {
            total_bytes = total_bytes.saturating_sub(len);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_session_registry_evicts_oldest_without_clearing_recent() {
        let mut reg = BoundedSessionRegistry::new(3);
        reg.insert("s1".to_string(), vec!["/1.mp3".to_string()]);
        reg.insert("s2".to_string(), vec!["/2.mp3".to_string()]);
        reg.insert("s3".to_string(), vec!["/3.mp3".to_string()]);
        reg.insert("s4".to_string(), vec!["/4.mp3".to_string()]);

        assert!(reg.get_track_url("s1", 0).is_none());
        assert_eq!(reg.get_track_url("s2", 0).as_deref(), Some("/2.mp3"));
        assert_eq!(reg.get_track_url("s4", 0).as_deref(), Some("/4.mp3"));
    }

    #[test]
    fn hls_passthrough_is_confined_to_hls_tree() {
        let server = "https://abs.example.com";
        assert_eq!(
            resolve_hls_url(server, "hls/sess1/output.m3u8").as_deref(),
            Some("https://abs.example.com/hls/sess1/output.m3u8")
        );
        assert!(resolve_hls_url(server, "api/me").is_none());
        assert!(resolve_hls_url(server, "hls/../api/me").is_none());
        assert!(resolve_hls_url(server, "hls/%2e%2e/api/me").is_none());
        assert!(resolve_hls_url(server, "https://evil.example.net/hls/x.m3u8").is_none());
        // Server installed under a sub-path
        assert!(resolve_hls_url("https://host/abs", "hls/s/o.m3u8").is_some());
    }

    #[test]
    fn cover_cache_names_are_scoped_per_server() {
        let a = cache_filename("https://a.example.com", "li1_400");
        let b = cache_filename("https://b.example.com", "li1_400");
        assert_ne!(a, b);
        assert_eq!(a, cache_filename("https://a.example.com/", "li1_400"));
    }

    #[test]
    fn inflight_image_locks_prune_idle_keys() {
        let locks = InflightImageLocks::default();
        let guard_arc = locks.acquire_key_lock("book1_400.jpg");
        assert_eq!(locks.locks.lock().unwrap().len(), 1);
        drop(guard_arc);
        locks.release_if_idle("book1_400.jpg");
        assert!(locks.locks.lock().unwrap().is_empty());
    }
}
