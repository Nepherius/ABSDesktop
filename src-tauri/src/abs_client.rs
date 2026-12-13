use crate::auth::{
    is_same_origin, truncate_detail, AbsBookmark, AbsMediaProgress, AbsUser, AuthManager,
};
use crate::db::Database;
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine;
use reqwest::{Method, StatusCode};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};
use tokio::sync::Mutex as AsyncMutex;

const USER_CACHE_TTL: Duration = Duration::from_secs(20);

#[derive(Clone)]
struct CachedUserState {
    fetched_at: Instant,
    progress_by_item: Arc<HashMap<String, AbsMediaProgress>>,
    bookmarks: Arc<Vec<AbsBookmark>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibrarySummary {
    pub id: String,
    pub name: String,
    pub media_type: String,
    #[serde(default)]
    pub icon: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Chapter {
    pub id: u32,
    pub start: f64,
    pub end: f64,
    pub title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioTrack {
    #[serde(default)]
    pub index: usize,
    #[serde(default)]
    pub start_offset: f64,
    #[serde(default)]
    pub duration: f64,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub content_url: String,
    #[serde(default)]
    pub mime_type: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookSummary {
    pub id: String,
    pub library_id: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub author_name: String,
    pub author_id: Option<String>,
    pub narrator_name: Option<String>,
    pub series_name: Option<String>,
    pub series_id: Option<String>,
    pub series_sequence: Option<String>,
    pub genres: Vec<String>,
    pub duration: f64,
    pub current_time: f64,
    pub progress: f64,
    pub is_finished: bool,
    pub has_cover: bool,
    pub added_at: Option<i64>,
    pub num_chapters: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BookDetail {
    pub summary: BookSummary,
    pub description: Option<String>,
    pub published_year: Option<String>,
    pub publisher: Option<String>,
    pub chapters: Vec<Chapter>,
    pub bookmarks: Vec<AbsBookmark>,
    pub audio_tracks_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HomeShelvesResponse {
    pub continue_listening: Vec<BookSummary>,
    pub recently_added: Vec<BookSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryItemsResponse {
    pub results: Vec<BookSummary>,
    pub total: usize,
    pub page: u32,
    pub limit: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryItemsQuery {
    #[serde(default)]
    pub page: u32,
    #[serde(default = "default_limit")]
    pub limit: u32,
    #[serde(default)]
    pub search: Option<String>,
    #[serde(default)]
    pub sort: Option<String>,
    #[serde(default)]
    pub desc: bool,
    #[serde(default)]
    pub progress_filter: Option<String>,
    #[serde(default)]
    pub genre_filter: Option<String>,
}

fn default_limit() -> u32 {
    100
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthorFilterOption {
    pub id: String,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct LibraryFilterData {
    pub genres: Vec<String>,
    pub authors: Vec<AuthorFilterOption>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeriesSummary {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub added_at: Option<i64>,
    pub total_duration: f64,
    pub books: Vec<BookSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthorSummary {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub num_books: usize,
    pub has_image: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthorDetail {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub has_image: bool,
    pub books: Vec<BookSummary>,
    pub series: Vec<SeriesSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackSession {
    pub id: String,
    pub library_item_id: String,
    pub title: String,
    pub author_name: String,
    pub series_name: Option<String>,
    pub play_method: i32,
    pub duration: f64,
    pub current_time: f64,
    pub chapters: Vec<Chapter>,
    pub audio_tracks: Vec<AudioTrack>,
    pub has_cover: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSyncPayload {
    pub current_time: f64,
    pub time_listened: f64,
    pub duration: f64,
}

/// Resolves a server-relative path (or an absolute URL returned by the server) into a full
/// URL, refusing anything outside the configured server's origin so the bearer token is
/// never sent to another host.
pub fn resolve_server_url(server_url: &str, path_or_url: &str) -> Result<String, String> {
    let url = if path_or_url.starts_with("http://") || path_or_url.starts_with("https://") {
        path_or_url.to_string()
    } else if path_or_url.starts_with('/') {
        format!("{server_url}{path_or_url}")
    } else {
        format!("{server_url}/{path_or_url}")
    };
    if !is_same_origin(server_url, &url) {
        return Err(
            "Refusing to send credentials to a host other than the configured server".to_string(),
        );
    }
    Ok(url)
}

pub fn encode_abs_filter(prefix: &str, value: &str) -> String {
    let encoded = BASE64_STANDARD.encode(value.as_bytes());
    let url_safe: String =
        percent_encoding::utf8_percent_encode(&encoded, percent_encoding::NON_ALPHANUMERIC)
            .to_string();
    format!("{prefix}.{url_safe}")
}

#[derive(Clone)]
pub struct AbsClient {
    http: reqwest::Client,
    auth: AuthManager,
    db: Database,
    user_cache: Arc<RwLock<Option<CachedUserState>>>,
    user_cache_lock: Arc<AsyncMutex<()>>,
}

impl AbsClient {
    pub fn new(http: reqwest::Client, auth: AuthManager, db: Database) -> Self {
        Self {
            http,
            auth,
            db,
            user_cache: Arc::new(RwLock::new(None)),
            user_cache_lock: Arc::new(AsyncMutex::new(())),
        }
    }

    pub fn http(&self) -> &reqwest::Client {
        &self.http
    }

    pub fn auth(&self) -> &AuthManager {
        &self.auth
    }

    pub fn invalidate_user_cache(&self) {
        if let Ok(mut guard) = self.user_cache.write() {
            *guard = None;
        }
    }

    async fn send_authenticated(
        &self,
        method: Method,
        path_and_query: &str,
        body: Option<Value>,
    ) -> Result<reqwest::Response, String> {
        let server_url = self.auth.server_url();
        if server_url.is_empty() {
            return Err("Not connected to an Audiobookshelf server".to_string());
        }
        let token = self
            .auth
            .access_token()
            .ok_or_else(|| "Not authenticated".to_string())?;

        let url = resolve_server_url(&server_url, path_and_query)?;

        let build_req = |bearer: &str| {
            let mut req = self.http.request(method.clone(), &url).bearer_auth(bearer);
            if let Some(ref json_body) = body {
                req = req.json(json_body);
            }
            req
        };

        let resp = build_req(&token)
            .send()
            .await
            .map_err(|e| format!("Network request failed ({path_and_query}): {e}"))?;

        if resp.status() == StatusCode::UNAUTHORIZED {
            let refreshed = self
                .auth
                .refresh_access_token(&self.http, Some(&token))
                .await
                .map_err(|e| e.to_string())?;
            let retry = build_req(&refreshed)
                .send()
                .await
                .map_err(|e| format!("Retry request failed ({path_and_query}): {e}"))?;
            return Ok(retry);
        }

        Ok(resp)
    }

    async fn request_json<T: DeserializeOwned>(
        &self,
        method: Method,
        path_and_query: &str,
        body: Option<Value>,
    ) -> Result<T, String> {
        let resp = self
            .send_authenticated(method, path_and_query, body)
            .await?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = truncate_detail(&resp.text().await.unwrap_or_default());
            return Err(format!("ABS error {status} on {path_and_query}: {text}"));
        }
        resp.json::<T>()
            .await
            .map_err(|e| format!("Failed parsing ABS JSON from {path_and_query}: {e}"))
    }

    async fn request_value(
        &self,
        method: Method,
        path_and_query: &str,
        body: Option<Value>,
    ) -> Result<Value, String> {
        self.request_json::<Value>(method, path_and_query, body)
            .await
    }

    async fn request_empty(
        &self,
        method: Method,
        path_and_query: &str,
        body: Option<Value>,
    ) -> Result<(), String> {
        let resp = self
            .send_authenticated(method, path_and_query, body)
            .await?;
        if !resp.status().is_success() {
            let status = resp.status();
            let text = truncate_detail(&resp.text().await.unwrap_or_default());
            return Err(format!("ABS error {status} on {path_and_query}: {text}"));
        }
        Ok(())
    }

    pub async fn get_me(&self) -> Result<AbsUser, String> {
        self.request_json(Method::GET, "/api/me", None).await
    }

    /// Singleflight TTL-cached user progress & bookmark snapshot to avoid N+1 `/api/me`
    /// downloads across rapid tab navigation while staying coherent on mutations.
    async fn cached_user_state(
        &self,
    ) -> (
        Arc<HashMap<String, AbsMediaProgress>>,
        Arc<Vec<AbsBookmark>>,
    ) {
        if let Ok(guard) = self.user_cache.read() {
            if let Some(ref entry) = *guard {
                if entry.fetched_at.elapsed() < USER_CACHE_TTL {
                    return (
                        Arc::clone(&entry.progress_by_item),
                        Arc::clone(&entry.bookmarks),
                    );
                }
            }
        }

        let _fetch_guard = self.user_cache_lock.lock().await;

        if let Ok(guard) = self.user_cache.read() {
            if let Some(ref entry) = *guard {
                if entry.fetched_at.elapsed() < USER_CACHE_TTL {
                    return (
                        Arc::clone(&entry.progress_by_item),
                        Arc::clone(&entry.bookmarks),
                    );
                }
            }
        }

        match self.get_me().await {
            Ok(me) => {
                let pmap: HashMap<String, AbsMediaProgress> = me
                    .media_progress
                    .into_iter()
                    .filter(|p| p.episode_id.is_none())
                    .map(|p| (p.library_item_id.clone(), p))
                    .collect();
                let progress_arc = Arc::new(pmap);
                let bookmarks_arc = Arc::new(me.bookmarks);

                if let Ok(mut guard) = self.user_cache.write() {
                    *guard = Some(CachedUserState {
                        fetched_at: Instant::now(),
                        progress_by_item: Arc::clone(&progress_arc),
                        bookmarks: Arc::clone(&bookmarks_arc),
                    });
                }
                (progress_arc, bookmarks_arc)
            }
            Err(_) => (Arc::new(HashMap::new()), Arc::new(Vec::new())),
        }
    }

    async fn progress_map(&self) -> Arc<HashMap<String, AbsMediaProgress>> {
        self.cached_user_state().await.0
    }

    pub async fn get_libraries(&self) -> Result<Vec<LibrarySummary>, String> {
        let val = self
            .request_value(Method::GET, "/api/libraries", None)
            .await?;
        let arr = val
            .get("libraries")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();

        let mut libraries = Vec::new();
        for item in arr {
            let media_type = item
                .get("mediaType")
                .and_then(|v| v.as_str())
                .unwrap_or("book")
                .to_string();
            if media_type != "book" {
                continue;
            }
            if let (Some(id), Some(name)) = (
                item.get("id").and_then(|v| v.as_str()),
                item.get("name").and_then(|v| v.as_str()),
            ) {
                libraries.push(LibrarySummary {
                    id: id.to_string(),
                    name: name.to_string(),
                    media_type,
                    icon: item
                        .get("icon")
                        .and_then(|v| v.as_str())
                        .map(ToString::to_string),
                });
            }
        }
        Ok(libraries)
    }

    pub async fn get_home_shelves(&self, library_id: &str) -> Result<HomeShelvesResponse, String> {
        let pmap = self.progress_map().await;
        let path = format!("/api/libraries/{library_id}/personalized?limit=16&include=progress");
        let personalized = self.request_value(Method::GET, &path, None).await?;

        let mut continue_listening = Vec::new();
        let mut recently_added = Vec::new();

        if let Some(shelves) = personalized.as_array() {
            for shelf in shelves {
                let shelf_id = shelf.get("id").and_then(|v| v.as_str()).unwrap_or("");
                let shelf_type = shelf.get("type").and_then(|v| v.as_str()).unwrap_or("");
                if shelf_type != "book" {
                    continue;
                }
                let entities = shelf
                    .get("entities")
                    .and_then(|v| v.as_array())
                    .cloned()
                    .unwrap_or_default();

                let books: Vec<BookSummary> = entities
                    .iter()
                    .filter_map(|e| parse_book_summary(e, Some(pmap.as_ref())))
                    .collect();

                if shelf_id == "continue-listening" {
                    continue_listening = books;
                } else if shelf_id == "recently-added" {
                    recently_added = books;
                }
            }
        }

        // Fallback if personalized shelves didn't populate continue_listening
        if continue_listening.is_empty() {
            if let Ok(in_prog) = self
                .request_value(Method::GET, "/api/me/items-in-progress?limit=16", None)
                .await
            {
                if let Some(items) = in_prog.get("libraryItems").and_then(|v| v.as_array()) {
                    continue_listening = items
                        .iter()
                        .filter(|i| {
                            i.get("libraryId").and_then(|v| v.as_str()) == Some(library_id)
                                && i.get("mediaType")
                                    .and_then(|v| v.as_str())
                                    .unwrap_or("book")
                                    == "book"
                        })
                        .filter_map(|e| parse_book_summary(e, Some(pmap.as_ref())))
                        .collect();
                }
            }
        }

        if recently_added.is_empty() {
            let recent_query = LibraryItemsQuery {
                page: 0,
                limit: 16,
                search: None,
                sort: Some("addedAt".to_string()),
                desc: true,
                progress_filter: None,
                genre_filter: None,
            };
            if let Ok(res) = self.get_library_items(library_id, &recent_query).await {
                recently_added = res.results;
            }
        }

        Ok(HomeShelvesResponse {
            continue_listening,
            recently_added,
        })
    }

    pub async fn get_library_items(
        &self,
        library_id: &str,
        query: &LibraryItemsQuery,
    ) -> Result<LibraryItemsResponse, String> {
        let pmap = self.progress_map().await;

        // If user entered a search query, use ABS search endpoint and apply client filters/sort
        if let Some(ref q) = query.search {
            let trimmed = q.trim();
            if !trimmed.is_empty() {
                let encoded_q: String = percent_encoding::utf8_percent_encode(
                    trimmed,
                    percent_encoding::NON_ALPHANUMERIC,
                )
                .to_string();
                let path = format!("/api/libraries/{library_id}/search?q={encoded_q}&limit=50");
                let val = self.request_value(Method::GET, &path, None).await?;
                let raw_books = val
                    .get("book")
                    .and_then(|v| v.as_array())
                    .cloned()
                    .unwrap_or_default();

                let mut results: Vec<BookSummary> = raw_books
                    .iter()
                    .filter_map(|entry| {
                        let li = entry.get("libraryItem").unwrap_or(entry);
                        parse_book_summary(li, Some(pmap.as_ref()))
                    })
                    .filter(|b| matches_local_filters(b, query))
                    .collect();

                sort_books_locally(&mut results, query.sort.as_deref(), query.desc);
                let total = results.len();
                return Ok(LibraryItemsResponse {
                    results,
                    total,
                    page: 0,
                    limit: query.limit,
                });
            }
        }

        let sort_field = match query.sort.as_deref() {
            Some("author") => "media.metadata.authorName",
            Some("addedAt") => "addedAt",
            Some("duration") => "media.duration",
            _ => "media.metadata.title",
        };
        let desc_flag = if query.desc { 1 } else { 0 };

        let mut url = format!(
            "/api/libraries/{library_id}/items?minified=0&include=progress&limit={}&page={}&sort={sort_field}&desc={desc_flag}",
            query.limit.max(1),
            query.page
        );

        // ABS accepts one `filter=` query parameter; apply server filter for primary filter
        // and apply secondary filter locally if both progress and genre are selected.
        let mut apply_local_genre = false;
        if let Some(ref pf) = query.progress_filter {
            if pf != "all" && !pf.is_empty() {
                url.push_str(&format!("&filter={}", encode_abs_filter("progress", pf)));
                apply_local_genre = query
                    .genre_filter
                    .as_deref()
                    .map(|g| !g.is_empty())
                    .unwrap_or(false);
            }
        }
        if !apply_local_genre {
            if let Some(ref gf) = query.genre_filter {
                if !gf.is_empty() && gf != "all" {
                    url.push_str(&format!("&filter={}", encode_abs_filter("genres", gf)));
                }
            }
        }

        let val = self.request_value(Method::GET, &url, None).await?;
        let total = val.get("total").and_then(|v| v.as_u64()).unwrap_or(0) as usize;

        let arr = val
            .get("results")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();

        let mut results: Vec<BookSummary> = arr
            .iter()
            .filter_map(|e| parse_book_summary(e, Some(pmap.as_ref())))
            .collect();

        if apply_local_genre {
            if let Some(ref gf) = query.genre_filter {
                results.retain(|b| b.genres.iter().any(|g| g.eq_ignore_ascii_case(gf)));
            }
        }

        Ok(LibraryItemsResponse {
            results,
            total,
            page: query.page,
            limit: query.limit,
        })
    }

    pub async fn get_library_filters(&self, library_id: &str) -> Result<LibraryFilterData, String> {
        let path = format!("/api/libraries/{library_id}/filterdata");
        let val = self.request_value(Method::GET, &path, None).await?;

        let mut genres: Vec<String> = val
            .get("genres")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|g| g.as_str().map(ToString::to_string))
                    .filter(|g| !g.trim().is_empty())
                    .collect()
            })
            .unwrap_or_default();
        genres.sort_by_key(|a| a.to_lowercase());

        let mut authors: Vec<AuthorFilterOption> = val
            .get("authors")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|a| {
                        Some(AuthorFilterOption {
                            id: a.get("id")?.as_str()?.to_string(),
                            name: a.get("name")?.as_str()?.to_string(),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        authors.sort_by_key(|a| a.name.to_lowercase());

        Ok(LibraryFilterData { genres, authors })
    }

    pub async fn get_series_list(&self, library_id: &str) -> Result<Vec<SeriesSummary>, String> {
        let pmap = self.progress_map().await;
        let path = format!("/api/libraries/{library_id}/series?limit=200&page=0&sort=name&desc=0");
        let val = self.request_value(Method::GET, &path, None).await?;
        let arr = val
            .get("results")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();

        Ok(arr
            .iter()
            .filter_map(|s| parse_series_summary(s, Some(pmap.as_ref())))
            .collect())
    }

    pub async fn get_authors_list(&self, library_id: &str) -> Result<Vec<AuthorSummary>, String> {
        let path = format!("/api/libraries/{library_id}/authors");
        let val = self.request_value(Method::GET, &path, None).await?;
        let arr = val
            .get("authors")
            .and_then(|v| v.as_array())
            .or_else(|| val.as_array())
            .cloned()
            .unwrap_or_default();

        let mut authors: Vec<AuthorSummary> = arr
            .iter()
            .filter_map(|a| {
                Some(AuthorSummary {
                    id: a.get("id")?.as_str()?.to_string(),
                    name: a.get("name")?.as_str()?.to_string(),
                    description: a
                        .get("description")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.trim().is_empty())
                        .map(ToString::to_string),
                    num_books: a.get("numBooks").and_then(|v| v.as_u64()).unwrap_or(0) as usize,
                    has_image: a
                        .get("imagePath")
                        .and_then(|v| v.as_str())
                        .map(|s| !s.is_empty())
                        .unwrap_or(false),
                })
            })
            .collect();

        authors.sort_by_key(|a| a.name.to_lowercase());
        Ok(authors)
    }

    pub async fn get_author_detail(&self, author_id: &str) -> Result<AuthorDetail, String> {
        let pmap = self.progress_map().await;
        let path = format!("/api/authors/{author_id}?include=items,series");
        let val = self.request_value(Method::GET, &path, None).await?;

        let id = val
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or(author_id)
            .to_string();
        let name = val
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("Unknown Author")
            .to_string();
        let description = val
            .get("description")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .map(ToString::to_string);
        let has_image = val
            .get("imagePath")
            .and_then(|v| v.as_str())
            .map(|s| !s.is_empty())
            .unwrap_or(false);

        let books = val
            .get("libraryItems")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|b| parse_book_summary(b, Some(pmap.as_ref())))
                    .collect()
            })
            .unwrap_or_default();

        let series = val
            .get("series")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|s| parse_series_summary(s, Some(pmap.as_ref())))
                    .collect()
            })
            .unwrap_or_default();

        Ok(AuthorDetail {
            id,
            name,
            description,
            has_image,
            books,
            series,
        })
    }

    pub async fn get_item_detail(&self, item_id: &str) -> Result<BookDetail, String> {
        let (pmap, all_bookmarks) = self.cached_user_state().await;

        let mut bookmarks: Vec<AbsBookmark> = all_bookmarks
            .iter()
            .filter(|b| b.library_item_id.as_deref() == Some(item_id))
            .cloned()
            .collect();
        bookmarks.sort_by(|a, b| {
            a.time
                .partial_cmp(&b.time)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        let path = format!("/api/items/{item_id}?expanded=1&include=progress");
        let val = self.request_value(Method::GET, &path, None).await?;
        let summary = parse_book_summary(&val, Some(pmap.as_ref()))
            .ok_or_else(|| "Item is not an audiobook or could not be parsed".to_string())?;

        let media = val.get("media").unwrap_or(&Value::Null);
        let metadata = media.get("metadata").unwrap_or(&Value::Null);

        let description = metadata
            .get("description")
            .or_else(|| metadata.get("descriptionPlain"))
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .map(ToString::to_string);

        let published_year = metadata.get("publishedYear").and_then(|v| match v {
            Value::String(s) if !s.is_empty() => Some(s.clone()),
            Value::Number(n) => Some(n.to_string()),
            _ => None,
        });

        let publisher = metadata
            .get("publisher")
            .and_then(|v| v.as_str())
            .filter(|s| !s.trim().is_empty())
            .map(ToString::to_string);

        let chapters = parse_chapters(media.get("chapters"));
        let audio_tracks_count = media
            .get("tracks")
            .or_else(|| media.get("audioFiles"))
            .and_then(|v| v.as_array())
            .map(|a| a.len())
            .unwrap_or(1);

        Ok(BookDetail {
            summary,
            description,
            published_year,
            publisher,
            chapters,
            bookmarks,
            audio_tracks_count,
        })
    }

    pub async fn create_bookmark(
        &self,
        item_id: &str,
        time: f64,
        title: &str,
    ) -> Result<AbsBookmark, String> {
        let path = format!("/api/me/item/{item_id}/bookmark");
        let val = self
            .request_value(
                Method::POST,
                &path,
                Some(serde_json::json!({
                    "time": time.round() as i64,
                    "title": title.trim(),
                })),
            )
            .await?;
        self.invalidate_user_cache();

        Ok(AbsBookmark {
            library_item_id: Some(item_id.to_string()),
            title: val
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or(title.trim())
                .to_string(),
            time: val.get("time").and_then(|v| v.as_f64()).unwrap_or(time),
            created_at: val.get("createdAt").and_then(|v| v.as_i64()),
        })
    }

    pub async fn update_bookmark(
        &self,
        item_id: &str,
        time: f64,
        title: &str,
    ) -> Result<AbsBookmark, String> {
        let path = format!("/api/me/item/{item_id}/bookmark");
        let val = self
            .request_value(
                Method::PATCH,
                &path,
                Some(serde_json::json!({
                    "time": time.round() as i64,
                    "title": title.trim(),
                })),
            )
            .await?;
        self.invalidate_user_cache();

        Ok(AbsBookmark {
            library_item_id: Some(item_id.to_string()),
            title: val
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or(title.trim())
                .to_string(),
            time: val.get("time").and_then(|v| v.as_f64()).unwrap_or(time),
            created_at: val.get("createdAt").and_then(|v| v.as_i64()),
        })
    }

    pub async fn delete_bookmark(&self, item_id: &str, time: f64) -> Result<(), String> {
        let time_int = time.round() as i64;
        let path = format!("/api/me/item/{item_id}/bookmark/{time_int}");
        let res = self.request_empty(Method::DELETE, &path, None).await;
        if res.is_ok() {
            self.invalidate_user_cache();
        }
        res
    }

    pub async fn update_media_progress(
        &self,
        item_id: &str,
        is_finished: bool,
        current_time: f64,
        duration: f64,
    ) -> Result<(), String> {
        let progress = if is_finished {
            1.0
        } else if duration > 0.0 {
            (current_time / duration).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let path = format!("/api/me/progress/{item_id}");
        let res = self
            .request_empty(
                Method::PATCH,
                &path,
                Some(serde_json::json!({
                    "isFinished": is_finished,
                    "currentTime": if is_finished { duration } else { current_time },
                    "progress": progress,
                    "duration": duration,
                })),
            )
            .await;
        if res.is_ok() {
            self.invalidate_user_cache();
        }
        res
    }

    pub async fn start_playback_session(&self, item_id: &str) -> Result<PlaybackSession, String> {
        let device_id = self
            .db
            .get_or_create_device_id()
            .unwrap_or_else(|_| "absdesktop-linux".to_string());

        let path = format!("/api/items/{item_id}/play");
        let payload = serde_json::json!({
            "deviceInfo": {
                "id": device_id,
                "deviceId": device_id,
                "clientName": "ABSDesktop",
                "clientVersion": env!("CARGO_PKG_VERSION"),
                "manufacturer": "Linux",
                "model": "Desktop"
            },
            "forceDirectPlay": false,
            "forceTranscode": false,
            "supportedMimeTypes": [
                "audio/flac",
                "audio/mpeg",
                "audio/mp4",
                "audio/aac",
                "audio/ogg",
                "audio/opus",
                "audio/webm",
                "audio/wav",
                "audio/x-m4a",
                "audio/x-m4b",
                "audio/mp4a-latm",
                "audio/x-matroska"
            ],
            "mediaPlayer": "libmpv"
        });

        let val = self
            .request_value(Method::POST, &path, Some(payload))
            .await?;
        parse_playback_session(&val, item_id)
    }

    pub async fn sync_session(
        &self,
        session_id: &str,
        payload: &SessionSyncPayload,
    ) -> Result<(), String> {
        let path = format!("/api/session/{session_id}/sync");
        let res = self
            .request_empty(
                Method::POST,
                &path,
                Some(serde_json::json!({
                    "currentTime": payload.current_time,
                    "timeListened": payload.time_listened,
                    "duration": payload.duration,
                })),
            )
            .await;
        if res.is_ok() {
            self.invalidate_user_cache();
        }
        res
    }

    pub async fn close_session(
        &self,
        session_id: &str,
        payload: Option<&SessionSyncPayload>,
    ) -> Result<(), String> {
        let path = format!("/api/session/{session_id}/close");
        let body = payload.map(|p| {
            serde_json::json!({
                "currentTime": p.current_time,
                "timeListened": p.time_listened,
                "duration": p.duration,
            })
        });
        let res = self.request_empty(Method::POST, &path, body).await;
        if res.is_ok() {
            self.invalidate_user_cache();
        }
        res
    }
}

fn matches_local_filters(book: &BookSummary, query: &LibraryItemsQuery) -> bool {
    if let Some(ref pf) = query.progress_filter {
        let excluded = match pf.as_str() {
            "in-progress" => book.is_finished || book.current_time <= 1.0,
            "not-started" => book.is_finished || book.current_time > 1.0,
            "finished" => !book.is_finished,
            _ => false,
        };
        if excluded {
            return false;
        }
    }
    if let Some(ref gf) = query.genre_filter {
        if !gf.is_empty() && gf != "all" && !book.genres.iter().any(|g| g.eq_ignore_ascii_case(gf))
        {
            return false;
        }
    }
    true
}

fn sort_books_locally(books: &mut [BookSummary], sort: Option<&str>, desc: bool) {
    books.sort_by(|a, b| {
        let ord = match sort {
            Some("author") => a
                .author_name
                .to_lowercase()
                .cmp(&b.author_name.to_lowercase()),
            Some("addedAt") => a.added_at.unwrap_or(0).cmp(&b.added_at.unwrap_or(0)),
            Some("duration") => a
                .duration
                .partial_cmp(&b.duration)
                .unwrap_or(std::cmp::Ordering::Equal),
            _ => a.title.to_lowercase().cmp(&b.title.to_lowercase()),
        };
        if desc {
            ord.reverse()
        } else {
            ord
        }
    });
}

pub fn parse_chapters(val: Option<&Value>) -> Vec<Chapter> {
    let Some(arr) = val.and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    arr.iter()
        .enumerate()
        .map(|(idx, c)| Chapter {
            id: c
                .get("id")
                .and_then(|v| v.as_u64())
                .map(|v| v as u32)
                .unwrap_or(idx as u32),
            start: c.get("start").and_then(|v| v.as_f64()).unwrap_or(0.0),
            end: c.get("end").and_then(|v| v.as_f64()).unwrap_or(0.0),
            title: c
                .get("title")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .map(ToString::to_string)
                .unwrap_or_else(|| format!("Chapter {}", idx + 1)),
        })
        .collect()
}

pub fn parse_playback_session(
    val: &Value,
    fallback_item_id: &str,
) -> Result<PlaybackSession, String> {
    let id = val
        .get("id")
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Playback session missing 'id'".to_string())?
        .to_string();

    let library_item_id = val
        .get("libraryItemId")
        .and_then(|v| v.as_str())
        .unwrap_or(fallback_item_id)
        .to_string();

    let meta = val.get("mediaMetadata").unwrap_or(&Value::Null);
    let title = val
        .get("displayTitle")
        .and_then(|v| v.as_str())
        .or_else(|| meta.get("title").and_then(|v| v.as_str()))
        .unwrap_or("Untitled Audiobook")
        .to_string();

    let author_name = val
        .get("displayAuthor")
        .and_then(|v| v.as_str())
        .or_else(|| meta.get("authorName").and_then(|v| v.as_str()))
        .or_else(|| {
            meta.get("authors")
                .and_then(|v| v.as_array())
                .and_then(|arr| arr.first())
                .and_then(|a| a.get("name"))
                .and_then(|v| v.as_str())
        })
        .unwrap_or("Unknown Author")
        .to_string();

    let series_name = meta
        .get("series")
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|s| s.get("name"))
        .and_then(|v| v.as_str())
        .map(ToString::to_string);

    let play_method = val.get("playMethod").and_then(|v| v.as_i64()).unwrap_or(0) as i32;
    let duration = val.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let current_time = val
        .get("currentTime")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);

    let has_cover = val
        .get("coverPath")
        .and_then(|v| v.as_str())
        .map(|s| !s.is_empty())
        .unwrap_or(true);

    let chapters = parse_chapters(val.get("chapters"));

    let raw_tracks = val
        .get("audioTracks")
        .and_then(|v| v.as_array())
        .ok_or_else(|| "Playback session contained no audioTracks".to_string())?;

    let mut running_offset = 0.0_f64;
    let mut audio_tracks = Vec::with_capacity(raw_tracks.len());
    for (idx, t) in raw_tracks.iter().enumerate() {
        let track_dur = t.get("duration").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let start_offset = t
            .get("startOffset")
            .and_then(|v| v.as_f64())
            .unwrap_or(running_offset);
        let content_url = t
            .get("contentUrl")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        // Local `file://` tracks are only ever produced by the download manager; a server
        // must not be able to point the player at arbitrary local paths.
        if content_url.is_empty() || content_url.to_ascii_lowercase().starts_with("file:") {
            continue;
        }
        audio_tracks.push(AudioTrack {
            index: idx,
            start_offset,
            duration: track_dur,
            title: t
                .get("title")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string(),
            content_url,
            mime_type: t
                .get("mimeType")
                .and_then(|v| v.as_str())
                .unwrap_or("audio/mpeg")
                .to_string(),
        });
        running_offset = start_offset + track_dur;
    }

    if audio_tracks.is_empty() {
        return Err("Playback session returned zero playable audio tracks".to_string());
    }

    let resolved_duration = if duration > 0.0 {
        duration
    } else {
        running_offset
    };

    Ok(PlaybackSession {
        id,
        library_item_id,
        title,
        author_name,
        series_name,
        play_method,
        duration: resolved_duration,
        current_time,
        chapters,
        audio_tracks,
        has_cover,
    })
}

pub fn parse_series_summary(
    val: &Value,
    pmap: Option<&HashMap<String, AbsMediaProgress>>,
) -> Option<SeriesSummary> {
    let id = val.get("id")?.as_str()?.to_string();
    let name = val.get("name")?.as_str()?.to_string();
    let description = val
        .get("description")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .map(ToString::to_string);
    let added_at = val.get("addedAt").and_then(|v| v.as_i64());

    let mut books: Vec<BookSummary> = val
        .get("books")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|b| parse_book_summary(b, pmap))
                .collect()
        })
        .unwrap_or_default();

    books.sort_by(|a, b| {
        compare_sequence(a.series_sequence.as_deref(), b.series_sequence.as_deref())
    });

    let total_duration: f64 = val
        .get("totalDuration")
        .and_then(|v| v.as_f64())
        .unwrap_or_else(|| books.iter().map(|b| b.duration).sum());

    Some(SeriesSummary {
        id,
        name,
        description,
        added_at,
        total_duration,
        books,
    })
}

fn compare_sequence(a: Option<&str>, b: Option<&str>) -> std::cmp::Ordering {
    match (
        a.and_then(|s| s.parse::<f64>().ok()),
        b.and_then(|s| s.parse::<f64>().ok()),
    ) {
        (Some(na), Some(nb)) => na.partial_cmp(&nb).unwrap_or(std::cmp::Ordering::Equal),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => a.unwrap_or("").cmp(b.unwrap_or("")),
    }
}

pub fn parse_book_summary(
    val: &Value,
    pmap: Option<&HashMap<String, AbsMediaProgress>>,
) -> Option<BookSummary> {
    if let Some(mt) = val.get("mediaType").and_then(|v| v.as_str()) {
        if mt != "book" {
            return None;
        }
    }

    let id = val.get("id")?.as_str()?.to_string();
    let library_id = val
        .get("libraryId")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    let media = val.get("media")?;
    let metadata = media.get("metadata")?;

    let title = metadata
        .get("title")
        .and_then(|v| v.as_str())
        .unwrap_or("Untitled")
        .to_string();

    let subtitle = metadata
        .get("subtitle")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .map(ToString::to_string);

    let (author_name, author_id) = extract_author(metadata);
    let narrator_name = extract_narrator(metadata);
    let (series_name, series_id, series_sequence) = extract_series(metadata, val);

    let genres = metadata
        .get("genres")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|g| g.as_str().map(ToString::to_string))
                .collect()
        })
        .unwrap_or_default();

    let duration = media
        .get("duration")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);

    let has_cover = media
        .get("coverPath")
        .and_then(|v| v.as_str())
        .map(|s| !s.is_empty())
        .unwrap_or(false);

    let num_chapters = media
        .get("numChapters")
        .and_then(|v| v.as_u64())
        .map(|n| n as usize)
        .or_else(|| {
            media
                .get("chapters")
                .and_then(|v| v.as_array())
                .map(|a| a.len())
        })
        .unwrap_or(0);

    let added_at = val.get("addedAt").and_then(|v| v.as_i64());

    // Progress can come either embedded on the item (`userMediaProgress`) or from `/api/me` map
    let embedded_prog = val.get("userMediaProgress");
    let map_prog = pmap.and_then(|m| m.get(&id));

    let (current_time, progress, is_finished) =
        if let Some(ep) = embedded_prog.filter(|v| v.is_object()) {
            let ct = ep
                .get("currentTime")
                .and_then(|v| v.as_f64())
                .unwrap_or(0.0);
            let fin = ep
                .get("isFinished")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let pr = ep
                .get("progress")
                .and_then(|v| v.as_f64())
                .unwrap_or_else(|| {
                    if fin {
                        1.0
                    } else if duration > 0.0 {
                        (ct / duration).clamp(0.0, 1.0)
                    } else {
                        0.0
                    }
                });
            (ct, pr, fin)
        } else if let Some(mp) = map_prog {
            let pr = if mp.is_finished {
                1.0
            } else if mp.progress > 0.0 {
                mp.progress
            } else if duration > 0.0 {
                (mp.current_time / duration).clamp(0.0, 1.0)
            } else {
                0.0
            };
            (mp.current_time, pr, mp.is_finished)
        } else {
            (0.0, 0.0, false)
        };

    Some(BookSummary {
        id,
        library_id,
        title,
        subtitle,
        author_name,
        author_id,
        narrator_name,
        series_name,
        series_id,
        series_sequence,
        genres,
        duration,
        current_time,
        progress,
        is_finished,
        has_cover,
        added_at,
        num_chapters,
    })
}

fn extract_author(metadata: &Value) -> (String, Option<String>) {
    if let Some(arr) = metadata.get("authors").and_then(|v| v.as_array()) {
        if !arr.is_empty() {
            let names: Vec<&str> = arr
                .iter()
                .filter_map(|a| a.get("name").and_then(|v| v.as_str()))
                .collect();
            let first_id = arr
                .first()
                .and_then(|a| a.get("id"))
                .and_then(|v| v.as_str())
                .map(ToString::to_string);
            if !names.is_empty() {
                return (names.join(", "), first_id);
            }
        }
    }
    let fallback = metadata
        .get("authorName")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .unwrap_or("Unknown Author")
        .to_string();
    (fallback, None)
}

fn extract_narrator(metadata: &Value) -> Option<String> {
    if let Some(arr) = metadata.get("narrators").and_then(|v| v.as_array()) {
        let names: Vec<&str> = arr.iter().filter_map(|n| n.as_str()).collect();
        if !names.is_empty() {
            return Some(names.join(", "));
        }
    }
    metadata
        .get("narratorName")
        .and_then(|v| v.as_str())
        .filter(|s| !s.trim().is_empty())
        .map(ToString::to_string)
}

fn extract_series(
    metadata: &Value,
    item: &Value,
) -> (Option<String>, Option<String>, Option<String>) {
    // Collapsed series entry (e.g. inside Series shelf/detail)
    if let Some(seq) = item.get("sequence").and_then(|v| v.as_str()) {
        if !seq.is_empty() {
            let sname = metadata
                .get("seriesName")
                .and_then(|v| v.as_str())
                .map(|s| s.split('#').next().unwrap_or(s).trim().to_string());
            return (sname, None, Some(seq.to_string()));
        }
    }

    if let Some(series_val) = metadata.get("series") {
        if let Some(arr) = series_val.as_array() {
            if let Some(first) = arr.first() {
                let name = first
                    .get("name")
                    .and_then(|v| v.as_str())
                    .map(ToString::to_string);
                let id = first
                    .get("id")
                    .and_then(|v| v.as_str())
                    .map(ToString::to_string);
                let seq = first.get("sequence").and_then(|v| match v {
                    Value::String(s) if !s.is_empty() => Some(s.clone()),
                    Value::Number(n) => Some(n.to_string()),
                    _ => None,
                });
                if name.is_some() {
                    return (name, id, seq);
                }
            }
        } else if let Some(obj) = series_val.as_object() {
            let name = obj
                .get("name")
                .and_then(|v| v.as_str())
                .map(ToString::to_string);
            let id = obj
                .get("id")
                .and_then(|v| v.as_str())
                .map(ToString::to_string);
            let seq = obj
                .get("sequence")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .map(ToString::to_string);
            if name.is_some() {
                return (name, id, seq);
            }
        }
    }

    if let Some(raw) = metadata.get("seriesName").and_then(|v| v.as_str()) {
        let trimmed = raw.trim();
        if !trimmed.is_empty() {
            if let Some((name_part, seq_part)) = trimmed.rsplit_once('#') {
                return (
                    Some(name_part.trim().trim_end_matches(',').to_string()),
                    None,
                    Some(seq_part.trim().to_string()),
                );
            }
            return (Some(trimmed.to_string()), None, None);
        }
    }

    (None, None, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_abs_progress_filter_properly() {
        assert_eq!(
            encode_abs_filter("progress", "in-progress"),
            "progress.aW4tcHJvZ3Jlc3M%3D"
        );
    }

    #[test]
    fn parses_book_summary_and_ignores_podcasts() {
        let book_json = serde_json::json!({
            "id": "li_1",
            "libraryId": "lib_1",
            "mediaType": "book",
            "addedAt": 1700000000000_i64,
            "media": {
                "coverPath": "/covers/dune.jpg",
                "duration": 75600.0,
                "numChapters": 48,
                "metadata": {
                    "title": "Dune",
                    "subtitle": "Book One",
                    "authors": [{"id": "aut_1", "name": "Frank Herbert"}],
                    "narrators": ["Simon Vance"],
                    "series": [{"id": "ser_1", "name": "Dune Saga", "sequence": "1"}],
                    "genres": ["Science Fiction"]
                }
            },
            "userMediaProgress": {
                "currentTime": 18900.0,
                "progress": 0.25,
                "isFinished": false
            }
        });

        let summary = parse_book_summary(&book_json, None).expect("parse book");
        assert_eq!(summary.title, "Dune");
        assert_eq!(summary.author_name, "Frank Herbert");
        assert_eq!(summary.series_name.as_deref(), Some("Dune Saga"));
        assert_eq!(summary.series_sequence.as_deref(), Some("1"));
        assert!((summary.progress - 0.25).abs() < 1e-6);
        assert!(summary.has_cover);

        let podcast_json = serde_json::json!({
            "id": "li_pod",
            "mediaType": "podcast",
            "media": { "metadata": { "title": "Some Podcast" } }
        });
        assert!(parse_book_summary(&podcast_json, None).is_none());
    }

    #[test]
    fn parses_multi_track_playback_session() {
        let session_json = serde_json::json!({
            "id": "ps_123",
            "libraryItemId": "li_1",
            "displayTitle": "Project Hail Mary",
            "displayAuthor": "Andy Weir",
            "playMethod": 0,
            "duration": 58000.0,
            "currentTime": 1450.5,
            "chapters": [
                {"id": 0, "start": 0.0, "end": 1200.0, "title": "Chapter 1"},
                {"id": 1, "start": 1200.0, "end": 2600.0, "title": "Chapter 2"}
            ],
            "audioTracks": [
                {"index": 1, "startOffset": 0.0, "duration": 1200.0, "title": "Part 1", "contentUrl": "/s/item/li_1/part1.mp3", "mimeType": "audio/mpeg"},
                {"index": 2, "startOffset": 1200.0, "duration": 1400.0, "title": "Part 2", "contentUrl": "/s/item/li_1/part2.mp3", "mimeType": "audio/mpeg"}
            ]
        });

        let parsed = parse_playback_session(&session_json, "li_1").expect("parse session");
        assert_eq!(parsed.id, "ps_123");
        assert_eq!(parsed.audio_tracks.len(), 2);
        assert_eq!(parsed.chapters.len(), 2);
        assert!((parsed.current_time - 1450.5).abs() < 1e-6);
    }

    #[test]
    fn server_supplied_file_urls_are_dropped() {
        let session_json = serde_json::json!({
            "id": "ps_evil",
            "audioTracks": [
                {"duration": 10.0, "contentUrl": "file:///etc/passwd"},
                {"duration": 10.0, "contentUrl": "FILE:///home/user/.ssh/id_rsa"}
            ]
        });
        assert!(parse_playback_session(&session_json, "li_1").is_err());
    }

    #[test]
    fn resolve_server_url_keeps_credentials_on_server_origin() {
        let server = "https://abs.example.com";
        assert_eq!(
            resolve_server_url(server, "/api/me").unwrap(),
            "https://abs.example.com/api/me"
        );
        assert!(resolve_server_url(server, "https://abs.example.com/s/a.mp3").is_ok());
        assert!(resolve_server_url(server, "https://evil.example.net/a.mp3").is_err());
    }
}
