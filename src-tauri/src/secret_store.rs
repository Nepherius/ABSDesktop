use crate::error::{AppError, AppResult};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

const KEYRING_SERVICE: &str = "com.absdesktop.client";
const KEY_ACCESS_TOKEN: &str = "access_token";
const KEY_REFRESH_TOKEN: &str = "refresh_token";

#[derive(Debug, Clone)]
pub struct StoredTokens {
    pub access_token: Option<String>,
    pub refresh_token: Option<String>,
    pub backend_name: &'static str,
}

/// Port abstraction for credential persistence (Dependency Inversion Principle).
/// Allows `AuthManager` to operate identically against the Linux OS Keyring,
/// local `0600` fallback file, or an isolated in-memory test double.
pub trait SecretStore: Send + Sync {
    fn read_tokens(&self) -> StoredTokens;
    fn write_tokens(
        &self,
        access_token: &str,
        refresh_token: Option<&str>,
    ) -> AppResult<&'static str>;
    fn clear_tokens(&self) -> AppResult<()>;
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
struct FallbackSecrets {
    access_token: Option<String>,
    refresh_token: Option<String>,
}

pub struct OsKeyringWithFallbackStore {
    fallback_path: PathBuf,
}

impl OsKeyringWithFallbackStore {
    pub fn new(app_data_dir: &Path) -> Self {
        Self {
            fallback_path: app_data_dir.join("secrets.json"),
        }
    }
}

impl SecretStore for OsKeyringWithFallbackStore {
    fn read_tokens(&self) -> StoredTokens {
        if let Ok(entry_access) = keyring::Entry::new(KEYRING_SERVICE, KEY_ACCESS_TOKEN) {
            match entry_access.get_password() {
                Ok(access) if !access.is_empty() => {
                    let refresh = keyring::Entry::new(KEYRING_SERVICE, KEY_REFRESH_TOKEN)
                        .ok()
                        .and_then(|e| e.get_password().ok())
                        .filter(|s| !s.is_empty());
                    return StoredTokens {
                        access_token: Some(access),
                        refresh_token: refresh,
                        backend_name: "keyring",
                    };
                }
                Ok(_) | Err(keyring::Error::NoEntry) => {
                    if let Some(fb) = read_fallback_file(&self.fallback_path) {
                        if fb.access_token.is_some() {
                            return StoredTokens {
                                access_token: fb.access_token,
                                refresh_token: fb.refresh_token,
                                backend_name: "file_fallback",
                            };
                        }
                    }
                    return StoredTokens {
                        access_token: None,
                        refresh_token: None,
                        backend_name: "keyring",
                    };
                }
                Err(err) => {
                    log::warn!("OS keyring unavailable ({err}); checking 0600 local fallback");
                }
            }
        }

        if let Some(fb) = read_fallback_file(&self.fallback_path) {
            return StoredTokens {
                access_token: fb.access_token,
                refresh_token: fb.refresh_token,
                backend_name: "file_fallback",
            };
        }

        StoredTokens {
            access_token: None,
            refresh_token: None,
            backend_name: "file_fallback",
        }
    }

    fn write_tokens(
        &self,
        access_token: &str,
        refresh_token: Option<&str>,
    ) -> AppResult<&'static str> {
        let keyring_result = (|| -> Result<(), keyring::Error> {
            let entry_access = keyring::Entry::new(KEYRING_SERVICE, KEY_ACCESS_TOKEN)?;
            entry_access.set_password(access_token)?;
            let entry_refresh = keyring::Entry::new(KEYRING_SERVICE, KEY_REFRESH_TOKEN)?;
            match refresh_token {
                Some(rt) if !rt.is_empty() => entry_refresh.set_password(rt)?,
                _ => match entry_refresh.delete_credential() {
                    Ok(()) | Err(keyring::Error::NoEntry) => {}
                    Err(e) => return Err(e),
                },
            }
            Ok(())
        })();

        match keyring_result {
            Ok(()) => {
                let _ = fs::remove_file(&self.fallback_path);
                Ok("keyring")
            }
            Err(err) => {
                log::warn!("Keyring write failed ({err}); falling back to 0600 secrets file");
                write_fallback_file(
                    &self.fallback_path,
                    &FallbackSecrets {
                        access_token: Some(access_token.to_string()),
                        refresh_token: refresh_token.map(ToString::to_string),
                    },
                )?;
                Ok("file_fallback")
            }
        }
    }

    fn clear_tokens(&self) -> AppResult<()> {
        if let Ok(e) = keyring::Entry::new(KEYRING_SERVICE, KEY_ACCESS_TOKEN) {
            let _ = e.delete_credential();
        }
        if let Ok(e) = keyring::Entry::new(KEYRING_SERVICE, KEY_REFRESH_TOKEN) {
            let _ = e.delete_credential();
        }
        if self.fallback_path.exists() {
            let _ = fs::remove_file(&self.fallback_path);
        }
        Ok(())
    }
}

fn read_fallback_file(path: &Path) -> Option<FallbackSecrets> {
    let raw = fs::read_to_string(path).ok()?;
    serde_json::from_str(&raw).ok()
}

fn write_fallback_file(path: &Path, secrets: &FallbackSecrets) -> AppResult<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)
            .map_err(|e| AppError::Auth(format!("Failed creating app data dir: {e}")))?;
    }
    let json = serde_json::to_string_pretty(secrets)?;

    #[cfg(unix)]
    {
        use std::io::Write;
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        let mut file = fs::OpenOptions::new()
            .create(true)
            .write(true)
            .truncate(true)
            .mode(0o600)
            .open(path)
            .map_err(|e| AppError::Auth(format!("Failed writing fallback secrets: {e}")))?;
        file.write_all(json.as_bytes())
            .map_err(|e| AppError::Auth(format!("Failed writing fallback secrets content: {e}")))?;
        let _ = fs::set_permissions(path, fs::Permissions::from_mode(0o600));
    }

    #[cfg(not(unix))]
    {
        fs::write(path, json)
            .map_err(|e| AppError::Auth(format!("Failed writing fallback secrets: {e}")))?;
    }

    Ok(())
}

#[cfg(test)]
pub mod test_support {
    use super::*;
    use std::sync::Mutex;

    #[derive(Default)]
    pub struct InMemorySecretStore {
        tokens: Mutex<(Option<String>, Option<String>)>,
    }

    impl SecretStore for InMemorySecretStore {
        fn read_tokens(&self) -> StoredTokens {
            let guard = self.tokens.lock().unwrap();
            StoredTokens {
                access_token: guard.0.clone(),
                refresh_token: guard.1.clone(),
                backend_name: "memory_test",
            }
        }

        fn write_tokens(
            &self,
            access_token: &str,
            refresh_token: Option<&str>,
        ) -> AppResult<&'static str> {
            let mut guard = self.tokens.lock().unwrap();
            guard.0 = Some(access_token.to_string());
            guard.1 = refresh_token.map(ToString::to_string);
            Ok("memory_test")
        }

        fn clear_tokens(&self) -> AppResult<()> {
            let mut guard = self.tokens.lock().unwrap();
            *guard = (None, None);
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_secrets_file_enforces_0600_permissions() {
        let temp_dir =
            std::env::temp_dir().join(format!("absdesktop-sec-{}", uuid::Uuid::new_v4()));
        let path = temp_dir.join("secrets.json");
        write_fallback_file(
            &path,
            &FallbackSecrets {
                access_token: Some("tok_a".to_string()),
                refresh_token: Some("tok_r".to_string()),
            },
        )
        .expect("write fallback");

        let read_back = read_fallback_file(&path).expect("read fallback");
        assert_eq!(read_back.access_token.as_deref(), Some("tok_a"));
        assert_eq!(read_back.refresh_token.as_deref(), Some("tok_r"));

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }

        let _ = fs::remove_dir_all(&temp_dir);
    }
}
