use crate::db::Database;
use crate::error::{AppError, AppResult};
use crate::secret_store::{OsKeyringWithFallbackStore, SecretStore};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::{Arc, RwLock};
use tokio::sync::Mutex as AsyncMutex;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AbsBookmark {
    pub library_item_id: Option<String>,
    pub title: String,
    pub time: f64,
    pub created_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct AbsMediaProgress {
    pub id: Option<String>,
    pub library_item_id: String,
    #[serde(default)]
    pub episode_id: Option<String>,
    #[serde(default)]
    pub duration: f64,
    #[serde(default)]
    pub progress: f64,
    #[serde(default)]
    pub current_time: f64,
    #[serde(default)]
    pub is_finished: bool,
    #[serde(default)]
    pub hide_from_continue_listening: bool,
    #[serde(default)]
    pub last_update: Option<i64>,
    #[serde(default)]
    pub started_at: Option<i64>,
    #[serde(default)]
    pub finished_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AbsUser {
    pub id: String,
    pub username: String,
    #[serde(rename = "type", default)]
    pub user_type: String,
    // Credentials are read from server responses but never sent back to the webview.
    #[serde(default, skip_serializing)]
    pub token: Option<String>,
    #[serde(default, skip_serializing)]
    pub access_token: Option<String>,
    #[serde(default, skip_serializing)]
    pub refresh_token: Option<String>,
    #[serde(default)]
    pub media_progress: Vec<AbsMediaProgress>,
    #[serde(default)]
    pub bookmarks: Vec<AbsBookmark>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AbsLoginResponse {
    pub user: AbsUser,
    #[serde(default)]
    pub user_default_library_id: Option<String>,
    #[serde(default)]
    pub access_token: Option<String>,
    #[serde(default)]
    pub refresh_token: Option<String>,
}

impl AbsLoginResponse {
    pub fn resolved_tokens(&self) -> AppResult<(String, Option<String>)> {
        let access = self
            .access_token
            .clone()
            .or_else(|| self.user.access_token.clone())
            .or_else(|| self.user.token.clone())
            .filter(|t| !t.trim().is_empty())
            .ok_or_else(|| {
                AppError::Auth("Server login response did not include an access token".to_string())
            })?;

        let refresh = self
            .refresh_token
            .clone()
            .or_else(|| self.user.refresh_token.clone())
            .filter(|t| !t.trim().is_empty());

        Ok((access, refresh))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthStatus {
    pub authenticated: bool,
    pub server_url: String,
    pub auth_mode: String,
    pub storage_backend: String,
    pub user: Option<AbsUser>,
    pub default_library_id: Option<String>,
    pub offline_warning: Option<String>,
}

#[derive(Debug, Clone, Default)]
struct CachedSecrets {
    server_url: String,
    auth_mode: String,
    access_token: Option<String>,
    refresh_token: Option<String>,
    storage_backend: String,
}

/// Maximum number of characters of a server error body surfaced to the UI.
const MAX_ERROR_DETAIL_CHARS: usize = 300;

pub(crate) fn truncate_detail(body: &str) -> String {
    let trimmed = body.trim();
    let mut out: String = trimmed.chars().take(MAX_ERROR_DETAIL_CHARS).collect();
    if trimmed.chars().count() > MAX_ERROR_DETAIL_CHARS {
        out.push('…');
    }
    out
}

/// True when `url` points at the same scheme/host/port as `server_url`.
/// Bearer tokens must only ever be attached to requests that pass this check.
pub fn is_same_origin(server_url: &str, url: &str) -> bool {
    match (reqwest::Url::parse(server_url), reqwest::Url::parse(url)) {
        (Ok(a), Ok(b)) => a.origin() == b.origin(),
        _ => false,
    }
}

pub fn normalize_server_url(raw: &str) -> AppResult<String> {
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err(AppError::Validation(
            "Server URL cannot be empty".to_string(),
        ));
    }
    if !trimmed.starts_with("http://") && !trimmed.starts_with("https://") {
        return Err(AppError::Validation(
            "Server URL must start with http:// or https://".to_string(),
        ));
    }
    let parsed = reqwest::Url::parse(trimmed)
        .map_err(|e| AppError::Validation(format!("Invalid server URL '{trimmed}': {e}")))?;
    if parsed.host_str().is_none() {
        return Err(AppError::Validation(
            "Server URL is missing a valid hostname".to_string(),
        ));
    }
    Ok(trimmed.to_string())
}

#[derive(Clone)]
pub struct AuthManager {
    db: Database,
    secret_store: Arc<dyn SecretStore>,
    cache: Arc<RwLock<CachedSecrets>>,
    refresh_lock: Arc<AsyncMutex<()>>,
}

impl AuthManager {
    pub fn new(db: Database, app_data_dir: &Path) -> Self {
        let store = Arc::new(OsKeyringWithFallbackStore::new(app_data_dir));
        Self::with_secret_store(db, store)
    }

    pub fn with_secret_store(db: Database, secret_store: Arc<dyn SecretStore>) -> Self {
        let manager = Self {
            db,
            secret_store,
            cache: Arc::new(RwLock::new(CachedSecrets {
                storage_backend: "keyring".to_string(),
                ..Default::default()
            })),
            refresh_lock: Arc::new(AsyncMutex::new(())),
        };
        manager.load_initial_secrets();
        manager
    }

    fn load_initial_secrets(&self) {
        let settings = self.db.get_settings().unwrap_or_default();
        let stored = self.secret_store.read_tokens();
        if let Ok(mut guard) = self.cache.write() {
            guard.server_url = settings.server_url;
            guard.auth_mode = settings.auth_mode;
            guard.access_token = stored.access_token;
            guard.refresh_token = stored.refresh_token;
            guard.storage_backend = stored.backend_name.to_string();
        }
    }

    pub fn clear_tokens(&self) -> AppResult<()> {
        self.secret_store.clear_tokens()?;
        if let Ok(mut guard) = self.cache.write() {
            guard.access_token = None;
            guard.refresh_token = None;
            guard.auth_mode = "none".to_string();
        }
        Ok(())
    }

    pub fn server_url(&self) -> String {
        self.cache
            .read()
            .map(|c| c.server_url.clone())
            .unwrap_or_default()
    }

    pub fn access_token(&self) -> Option<String> {
        self.cache.read().ok().and_then(|c| c.access_token.clone())
    }

    /// Identity of the signed-in account (server + username), used to scope
    /// locally queued data. `None` when signed out.
    pub fn account_key(&self) -> Option<String> {
        self.access_token()?;
        let username = self.db.get_settings().ok()?.username;
        crate::db::account_key(&self.server_url(), username.as_deref())
    }

    pub fn storage_backend(&self) -> String {
        self.cache
            .read()
            .map(|c| c.storage_backend.clone())
            .unwrap_or_else(|_| "keyring".to_string())
    }

    pub async fn login_with_password(
        &self,
        http: &reqwest::Client,
        raw_server_url: &str,
        username: &str,
        password: &str,
    ) -> AppResult<AuthStatus> {
        let server_url = normalize_server_url(raw_server_url)?;
        if username.trim().is_empty() {
            return Err(AppError::Validation("Username cannot be empty".to_string()));
        }

        let url = format!("{server_url}/login");
        let resp = http
            .post(&url)
            .header("x-return-tokens", "true")
            .json(&serde_json::json!({
                "username": username.trim(),
                "password": password,
            }))
            .send()
            .await
            .map_err(|e| {
                AppError::Network(format!(
                    "Could not reach Audiobookshelf server at {server_url}: {e}"
                ))
            })?;

        if !resp.status().is_success() {
            let status = resp.status();
            let body = resp.text().await.unwrap_or_default();
            let detail = if body.trim().is_empty() {
                status.to_string()
            } else {
                truncate_detail(&body)
            };
            return Err(AppError::Auth(format!(
                "Sign in failed ({status}): {detail}"
            )));
        }

        let login_data: AbsLoginResponse = resp.json().await.map_err(|e| {
            AppError::Network(format!("Failed parsing Audiobookshelf login response: {e}"))
        })?;

        let (access_token, refresh_token) = login_data.resolved_tokens()?;
        let backend = self
            .secret_store
            .write_tokens(&access_token, refresh_token.as_deref())?
            .to_string();

        if let Ok(mut guard) = self.cache.write() {
            guard.server_url = server_url.clone();
            guard.auth_mode = "password".to_string();
            guard.access_token = Some(access_token);
            guard.refresh_token = refresh_token;
            guard.storage_backend = backend.clone();
        }

        let mut settings = self.db.get_settings().unwrap_or_default();
        settings.server_url = server_url.clone();
        settings.auth_mode = "password".to_string();
        settings.username = Some(login_data.user.username.clone());
        if settings.active_library_id.is_none() {
            settings.active_library_id = login_data.user_default_library_id.clone();
        }
        self.db.save_settings(&settings)?;

        Ok(AuthStatus {
            authenticated: true,
            server_url,
            auth_mode: "password".to_string(),
            storage_backend: backend,
            user: Some(login_data.user),
            default_library_id: login_data.user_default_library_id,
            offline_warning: None,
        })
    }

    pub async fn login_with_api_key(
        &self,
        http: &reqwest::Client,
        raw_server_url: &str,
        api_key: &str,
    ) -> AppResult<AuthStatus> {
        let server_url = normalize_server_url(raw_server_url)?;
        let token = api_key.trim();
        if token.is_empty() {
            return Err(AppError::Validation("API key cannot be empty".to_string()));
        }

        let url = format!("{server_url}/api/me");
        let resp = http
            .get(&url)
            .bearer_auth(token)
            .send()
            .await
            .map_err(|e| {
                AppError::Network(format!(
                    "Could not reach Audiobookshelf server at {server_url}: {e}"
                ))
            })?;

        if !resp.status().is_success() {
            let status = resp.status();
            return Err(AppError::Auth(format!(
                "API key validation failed ({status}). Verify the key in Audiobookshelf Settings -> Users / API Keys."
            )));
        }

        let user: AbsUser = resp
            .json()
            .await
            .map_err(|e| AppError::Network(format!("Failed parsing /api/me user profile: {e}")))?;

        let backend = self.secret_store.write_tokens(token, None)?.to_string();

        if let Ok(mut guard) = self.cache.write() {
            guard.server_url = server_url.clone();
            guard.auth_mode = "api_key".to_string();
            guard.access_token = Some(token.to_string());
            guard.refresh_token = None;
            guard.storage_backend = backend.clone();
        }

        let mut settings = self.db.get_settings().unwrap_or_default();
        settings.server_url = server_url.clone();
        settings.auth_mode = "api_key".to_string();
        settings.username = Some(user.username.clone());
        self.db.save_settings(&settings)?;

        Ok(AuthStatus {
            authenticated: true,
            server_url,
            auth_mode: "api_key".to_string(),
            storage_backend: backend,
            user: Some(user),
            default_library_id: settings.active_library_id,
            offline_warning: None,
        })
    }

    pub async fn refresh_access_token(
        &self,
        http: &reqwest::Client,
        failed_token: Option<&str>,
    ) -> AppResult<String> {
        let _guard = self.refresh_lock.lock().await;

        let (server_url, current_access, current_refresh) = {
            let cache = self
                .cache
                .read()
                .map_err(|e| AppError::Auth(e.to_string()))?;
            (
                cache.server_url.clone(),
                cache.access_token.clone(),
                cache.refresh_token.clone(),
            )
        };

        if let (Some(failed), Some(latest)) = (failed_token, current_access.as_deref()) {
            if failed != latest && !latest.is_empty() {
                return Ok(latest.to_string());
            }
        }

        let refresh_token = current_refresh.ok_or_else(|| {
            AppError::Auth(
                "Session expired and no refresh token is available. Please sign in again."
                    .to_string(),
            )
        })?;

        if server_url.is_empty() {
            return Err(AppError::Auth("No server URL configured".to_string()));
        }

        let url = format!("{server_url}/auth/refresh");
        let mut req = http.post(&url).header("x-refresh-token", &refresh_token);
        if let Some(existing) = current_access.as_deref() {
            req = req.bearer_auth(existing);
        }

        let resp = req
            .send()
            .await
            .map_err(|e| AppError::Network(format!("Token refresh network error: {e}")))?;

        if !resp.status().is_success() {
            let status = resp.status();
            return Err(AppError::Auth(format!(
                "Token refresh rejected by server ({status})"
            )));
        }

        let refresh_data: AbsLoginResponse = resp.json().await.map_err(|e| {
            AppError::Network(format!("Failed parsing token refresh response: {e}"))
        })?;

        let (new_access, maybe_new_refresh) = refresh_data.resolved_tokens()?;
        let final_refresh = maybe_new_refresh.or(Some(refresh_token));
        let backend = self
            .secret_store
            .write_tokens(&new_access, final_refresh.as_deref())?
            .to_string();

        if let Ok(mut cache) = self.cache.write() {
            cache.access_token = Some(new_access.clone());
            cache.refresh_token = final_refresh;
            cache.storage_backend = backend;
        }

        Ok(new_access)
    }

    pub async fn restore_session(&self, http: &reqwest::Client) -> AppResult<AuthStatus> {
        let settings = self.db.get_settings().unwrap_or_default();
        let (server_url, auth_mode, access_token, storage_backend) = {
            let cache = self
                .cache
                .read()
                .map_err(|e| AppError::Auth(e.to_string()))?;
            (
                cache.server_url.clone(),
                cache.auth_mode.clone(),
                cache.access_token.clone(),
                cache.storage_backend.clone(),
            )
        };

        if server_url.is_empty() || auth_mode == "none" || access_token.is_none() {
            return Ok(AuthStatus {
                authenticated: false,
                server_url: settings.server_url,
                auth_mode: "none".to_string(),
                storage_backend,
                user: None,
                default_library_id: settings.active_library_id,
                offline_warning: None,
            });
        }

        let token = access_token.unwrap_or_default();
        let me_url = format!("{server_url}/api/me");

        match http.get(&me_url).bearer_auth(&token).send().await {
            Ok(resp) if resp.status().is_success() => {
                let user: AbsUser = resp.json().await.map_err(|e| {
                    AppError::Network(format!("Failed parsing /api/me response: {e}"))
                })?;
                Ok(AuthStatus {
                    authenticated: true,
                    server_url,
                    auth_mode,
                    storage_backend,
                    user: Some(user),
                    default_library_id: settings.active_library_id,
                    offline_warning: None,
                })
            }
            Ok(resp) if resp.status() == reqwest::StatusCode::UNAUTHORIZED => {
                match self.refresh_access_token(http, Some(&token)).await {
                    Ok(fresh_token) => {
                        let retry = http
                            .get(&me_url)
                            .bearer_auth(&fresh_token)
                            .send()
                            .await
                            .map_err(|e| {
                                AppError::Network(format!("Failed verifying refreshed token: {e}"))
                            })?;
                        if retry.status().is_success() {
                            let user: AbsUser = retry.json().await.map_err(|e| {
                                AppError::Network(format!("Failed parsing /api/me response: {e}"))
                            })?;
                            return Ok(AuthStatus {
                                authenticated: true,
                                server_url,
                                auth_mode,
                                storage_backend: self.storage_backend(),
                                user: Some(user),
                                default_library_id: settings.active_library_id,
                                offline_warning: None,
                            });
                        }
                        if retry.status() != reqwest::StatusCode::UNAUTHORIZED {
                            return Err(AppError::Network(format!(
                                "Audiobookshelf returned unexpected status {} on /api/me",
                                retry.status()
                            )));
                        }
                        let _ = self.logout();
                        Ok(AuthStatus {
                            authenticated: false,
                            server_url,
                            auth_mode: "none".to_string(),
                            storage_backend: self.storage_backend(),
                            user: None,
                            default_library_id: None,
                            offline_warning: None,
                        })
                    }
                    // A network failure while refreshing is not a rejection: keep the stored
                    // credentials and start in offline mode instead of signing the user out.
                    Err(AppError::Network(err)) => Ok(AuthStatus {
                        authenticated: true,
                        server_url,
                        auth_mode,
                        storage_backend,
                        user: settings.username.map(cached_offline_user),
                        default_library_id: settings.active_library_id,
                        offline_warning: Some(format!("Server currently unreachable: {err}")),
                    }),
                    Err(_) => {
                        let _ = self.logout();
                        Ok(AuthStatus {
                            authenticated: false,
                            server_url,
                            auth_mode: "none".to_string(),
                            storage_backend,
                            user: None,
                            default_library_id: None,
                            offline_warning: None,
                        })
                    }
                }
            }
            Ok(resp) => Err(AppError::Network(format!(
                "Audiobookshelf returned unexpected status {} on /api/me",
                resp.status()
            ))),
            Err(err) => Ok(AuthStatus {
                authenticated: true,
                server_url,
                auth_mode,
                storage_backend,
                user: settings.username.map(cached_offline_user),
                default_library_id: settings.active_library_id,
                offline_warning: Some(format!("Server currently unreachable: {err}")),
            }),
        }
    }

    pub fn logout(&self) -> AppResult<()> {
        self.clear_tokens()?;
        let mut settings = self.db.get_settings().unwrap_or_default();
        settings.auth_mode = "none".to_string();
        self.db.save_settings(&settings)?;
        Ok(())
    }
}

fn cached_offline_user(username: String) -> AbsUser {
    AbsUser {
        id: "cached".to_string(),
        username,
        user_type: "user".to_string(),
        token: None,
        access_token: None,
        refresh_token: None,
        media_progress: Vec::new(),
        bookmarks: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::secret_store::test_support::InMemorySecretStore;

    #[test]
    fn normalizes_server_urls_and_rejects_invalid() {
        assert_eq!(
            normalize_server_url(" https://abs.example.com/ ").unwrap(),
            "https://abs.example.com"
        );
        assert_eq!(
            normalize_server_url("http://192.168.1.50:13378///").unwrap(),
            "http://192.168.1.50:13378"
        );
        assert!(normalize_server_url("").is_err());
        assert!(normalize_server_url("abs.example.com").is_err());
    }

    #[test]
    fn parses_v2_26_jwt_tokens_and_legacy_user_token() {
        let modern_json = r#"{
            "user": {
                "id": "usr_1",
                "username": "alex",
                "type": "root",
                "accessToken": "jwt_access_123",
                "refreshToken": "jwt_refresh_456",
                "mediaProgress": [],
                "bookmarks": []
            },
            "userDefaultLibraryId": "lib_books"
        }"#;
        let modern: AbsLoginResponse = serde_json::from_str(modern_json).expect("parse modern");
        let (acc, refr) = modern.resolved_tokens().expect("resolve modern");
        assert_eq!(acc, "jwt_access_123");
        assert_eq!(refr.as_deref(), Some("jwt_refresh_456"));

        let legacy_json = r#"{
            "user": {
                "id": "usr_1",
                "username": "alex",
                "type": "root",
                "token": "legacy_token_abc"
            }
        }"#;
        let legacy: AbsLoginResponse = serde_json::from_str(legacy_json).expect("parse legacy");
        let (acc2, refr2) = legacy.resolved_tokens().expect("resolve legacy");
        assert_eq!(acc2, "legacy_token_abc");
        assert!(refr2.is_none());
    }

    #[test]
    fn same_origin_check_rejects_foreign_hosts() {
        let server = "https://abs.example.com";
        assert!(is_same_origin(
            server,
            "https://abs.example.com/api/items/1/file"
        ));
        assert!(!is_same_origin(server, "https://evil.example.net/x.mp3"));
        assert!(!is_same_origin(server, "http://abs.example.com/x.mp3"));
        assert!(!is_same_origin(
            server,
            "https://abs.example.com:8443/x.mp3"
        ));
        assert!(!is_same_origin(
            server,
            "https://abs.example.com@evil.net/x"
        ));
    }

    #[test]
    fn user_tokens_are_not_serialized_to_frontend() {
        let user = AbsUser {
            token: Some("legacy".into()),
            access_token: Some("acc".into()),
            refresh_token: Some("ref".into()),
            ..cached_offline_user("alex".into())
        };
        let json = serde_json::to_string(&user).unwrap();
        assert!(!json.contains("legacy") && !json.contains("acc") && !json.contains("ref"));
    }

    #[test]
    fn auth_manager_isolates_secret_store_via_trait() {
        let db = Database::open_in_memory().expect("memory db");
        let store = Arc::new(InMemorySecretStore::default());
        store
            .write_tokens("injected_access", Some("injected_refresh"))
            .unwrap();

        let mut settings = db.get_settings().unwrap();
        settings.server_url = "https://abs.local".to_string();
        settings.auth_mode = "password".to_string();
        db.save_settings(&settings).unwrap();

        let auth = AuthManager::with_secret_store(db, store);
        assert_eq!(auth.server_url(), "https://abs.local");
        assert_eq!(auth.access_token().as_deref(), Some("injected_access"));
        assert_eq!(auth.storage_backend(), "memory_test");

        auth.logout().expect("logout");
        assert!(auth.access_token().is_none());
    }
}
