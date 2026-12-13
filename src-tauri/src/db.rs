use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::path::Path;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub server_url: String,
    pub auth_mode: String,
    pub username: Option<String>,
    pub active_library_id: Option<String>,
    pub theme: String,
    pub skip_back_sec: u32,
    pub skip_forward_sec: u32,
    pub smart_rewind_sec: u32,
    pub progress_mode: String,
    pub overlay_opacity: f64,
    pub overlay_dim_when_inactive: bool,
    pub overlay_idle_opacity: f64,
    pub overlay_x: Option<f64>,
    pub overlay_y: Option<f64>,
    pub overlay_width: f64,
    pub overlay_height: f64,
    pub overlay_visible: bool,
    pub overlay_click_through: bool,
    pub global_shortcuts_enabled: bool,
    pub shortcut_toggle_overlay: String,
    pub shortcut_play_pause: String,
    pub shortcut_skip_back: String,
    pub shortcut_skip_forward: String,
    pub shortcut_toggle_ghost: String,
    pub close_to_tray: bool,
    pub volume: f64,
    pub muted: bool,
    pub playback_speed: f64,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            server_url: String::new(),
            auth_mode: "none".to_string(),
            username: None,
            active_library_id: None,
            theme: "dark".to_string(),
            skip_back_sec: 15,
            skip_forward_sec: 30,
            smart_rewind_sec: 5,
            progress_mode: "chapter".to_string(),
            overlay_opacity: 0.92,
            overlay_dim_when_inactive: true,
            overlay_idle_opacity: 0.62,
            overlay_x: Some(28.0),
            overlay_y: Some(28.0),
            overlay_width: 430.0,
            overlay_height: 70.0,
            overlay_visible: false,
            overlay_click_through: false,
            global_shortcuts_enabled: true,
            shortcut_toggle_overlay: "Alt+Shift+O".to_string(),
            shortcut_play_pause: "Alt+Shift+Space".to_string(),
            shortcut_skip_back: "Alt+Shift+Left".to_string(),
            shortcut_skip_forward: "Alt+Shift+Right".to_string(),
            shortcut_toggle_ghost: "Alt+Shift+G".to_string(),
            close_to_tray: true,
            volume: 0.85,
            muted: false,
            playback_speed: 1.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadedBookRecord {
    pub item_id: String,
    pub library_id: String,
    pub summary_json: String,
    pub detail_json: String,
    pub tracks_json: String,
    pub total_bytes: u64,
    pub downloaded_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PendingSync {
    pub id: String,
    /// Identifies the server + user that produced this progress so it is never
    /// replayed against a different account (see `account_key`).
    pub account_key: String,
    pub library_item_id: String,
    pub session_id: Option<String>,
    pub current_time: f64,
    pub duration: f64,
    pub time_listened: f64,
    pub updated_at: i64,
}

#[derive(Clone)]
pub struct Database {
    conn: Arc<Mutex<Connection>>,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, String> {
        let conn = Connection::open(path).map_err(|e| format!("Failed to open SQLite DB: {e}"))?;
        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        db.init_schema()?;
        Ok(db)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, String> {
        let conn =
            Connection::open_in_memory().map_err(|e| format!("Failed to open memory DB: {e}"))?;
        let db = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;

             CREATE TABLE IF NOT EXISTS settings (
                 key TEXT PRIMARY KEY,
                 value TEXT NOT NULL
             );

             CREATE TABLE IF NOT EXISTS pending_syncs (
                 id TEXT PRIMARY KEY,
                 library_item_id TEXT NOT NULL,
                 session_id TEXT,
                 position_sec REAL NOT NULL,
                 duration REAL NOT NULL,
                 time_listened REAL NOT NULL,
                 updated_at INTEGER NOT NULL
             );

             CREATE INDEX IF NOT EXISTS idx_pending_syncs_item
                 ON pending_syncs(library_item_id);

             CREATE TABLE IF NOT EXISTS local_meta (
                 key TEXT PRIMARY KEY,
                 value TEXT NOT NULL
             );

             CREATE TABLE IF NOT EXISTS downloaded_books (
                 item_id TEXT PRIMARY KEY,
                 library_id TEXT NOT NULL,
                 summary_json TEXT NOT NULL,
                 detail_json TEXT NOT NULL,
                 tracks_json TEXT NOT NULL,
                 total_bytes INTEGER NOT NULL,
                 downloaded_at INTEGER NOT NULL
             );

             CREATE INDEX IF NOT EXISTS idx_downloaded_books_lib
                 ON downloaded_books(library_id);",
        )
        .map_err(|e| format!("Failed to initialize DB schema: {e}"))?;

        // Migration: scope queued progress to the account that produced it.
        let has_account_key = conn
            .prepare("SELECT 1 FROM pragma_table_info('pending_syncs') WHERE name = 'account_key'")
            .and_then(|mut stmt| stmt.exists([]))
            .map_err(|e| format!("Failed inspecting pending_syncs schema: {e}"))?;
        if !has_account_key {
            conn.execute(
                "ALTER TABLE pending_syncs ADD COLUMN account_key TEXT NOT NULL DEFAULT ''",
                [],
            )
            .map_err(|e| format!("Failed migrating pending_syncs: {e}"))?;
            // Rows queued before this migration belong to whichever account was signed in.
            let legacy_owner = conn
                .query_row(
                    "SELECT value FROM settings WHERE key = 'app_settings'",
                    [],
                    |row| row.get::<_, String>(0),
                )
                .optional()
                .ok()
                .flatten()
                .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
                .and_then(|v| {
                    account_key(
                        v.get("serverUrl").and_then(|x| x.as_str()).unwrap_or(""),
                        v.get("username").and_then(|x| x.as_str()),
                    )
                });
            match legacy_owner {
                Some(key) => conn.execute(
                    "UPDATE pending_syncs SET account_key = ?1 WHERE account_key = ''",
                    params![key],
                ),
                None => conn.execute("DELETE FROM pending_syncs WHERE account_key = ''", []),
            }
            .map_err(|e| format!("Failed migrating legacy pending_syncs: {e}"))?;
        }
        Ok(())
    }

    pub fn get_settings(&self) -> Result<AppSettings, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let raw: Option<String> = conn
            .query_row(
                "SELECT value FROM settings WHERE key = 'app_settings'",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(|e| format!("Failed reading settings: {e}"))?;

        match raw {
            Some(json) => {
                // Merge onto defaults so newly added fields remain backward-compatible
                let mut base =
                    serde_json::to_value(AppSettings::default()).map_err(|e| e.to_string())?;
                if let Ok(serde_json::Value::Object(incoming)) = serde_json::from_str(&json) {
                    if let serde_json::Value::Object(ref mut map) = base {
                        for (k, v) in incoming {
                            map.insert(k, v);
                        }
                    }
                }
                serde_json::from_value(base)
                    .map_err(|e| format!("Failed deserializing settings: {e}"))
            }
            None => Ok(AppSettings::default()),
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), String> {
        let json = serde_json::to_string(settings)
            .map_err(|e| format!("Failed serializing settings: {e}"))?;
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO settings (key, value) VALUES ('app_settings', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![json],
        )
        .map_err(|e| format!("Failed writing settings: {e}"))?;
        Ok(())
    }

    pub fn get_meta(&self, key: &str) -> Result<Option<String>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.query_row(
            "SELECT value FROM local_meta WHERE key = ?1",
            params![key],
            |row| row.get(0),
        )
        .optional()
        .map_err(|e| format!("Failed reading meta '{key}': {e}"))
    }

    pub fn set_meta(&self, key: &str, value: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO local_meta (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )
        .map_err(|e| format!("Failed writing meta '{key}': {e}"))?;
        Ok(())
    }

    pub fn delete_meta(&self, key: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM local_meta WHERE key = ?1", params![key])
            .map_err(|e| format!("Failed deleting meta '{key}': {e}"))?;
        Ok(())
    }

    pub fn get_or_create_device_id(&self) -> Result<String, String> {
        if let Some(existing) = self.get_meta("device_id")? {
            if !existing.trim().is_empty() {
                return Ok(existing);
            }
        }
        let fresh = format!("absdesktop-{}", Uuid::new_v4());
        self.set_meta("device_id", &fresh)?;
        Ok(fresh)
    }

    /// Upserts a pending sync record by library_item_id, accumulating `time_listened`
    /// while updating `current_time`, `duration`, `session_id`, and `updated_at`.
    pub fn upsert_pending_sync(&self, sync: &PendingSync) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let existing: Option<(String, f64)> = conn
            .query_row(
                "SELECT id, time_listened FROM pending_syncs
                 WHERE library_item_id = ?1 AND account_key = ?2 LIMIT 1",
                params![sync.library_item_id, sync.account_key],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|e| format!("Failed checking existing pending sync: {e}"))?;

        match existing {
            Some((existing_id, prev_listened)) => {
                conn.execute(
                    "UPDATE pending_syncs
                     SET session_id = ?1,
                         position_sec = ?2,
                         duration = ?3,
                         time_listened = ?4,
                         updated_at = ?5
                     WHERE id = ?6",
                    params![
                        sync.session_id,
                        sync.current_time,
                        sync.duration,
                        prev_listened + sync.time_listened.max(0.0),
                        sync.updated_at,
                        existing_id
                    ],
                )
                .map_err(|e| format!("Failed updating pending sync: {e}"))?;
            }
            None => {
                conn.execute(
                    "INSERT INTO pending_syncs (id, library_item_id, session_id, position_sec, duration, time_listened, updated_at, account_key)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                    params![
                        sync.id,
                        sync.library_item_id,
                        sync.session_id,
                        sync.current_time,
                        sync.duration,
                        sync.time_listened.max(0.0),
                        sync.updated_at,
                        sync.account_key
                    ],
                )
                .map_err(|e| format!("Failed inserting pending sync: {e}"))?;
            }
        }
        Ok(())
    }

    /// Lists queued progress belonging to `account_key` only.
    pub fn list_pending_syncs(&self, account_key: &str) -> Result<Vec<PendingSync>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, library_item_id, session_id, position_sec, duration, time_listened, updated_at, account_key
                 FROM pending_syncs
                 WHERE account_key = ?1
                 ORDER BY updated_at ASC",
            )
            .map_err(|e| format!("Failed preparing pending sync query: {e}"))?;

        let rows = stmt
            .query_map(params![account_key], |row| {
                Ok(PendingSync {
                    id: row.get(0)?,
                    account_key: row.get(7)?,
                    library_item_id: row.get(1)?,
                    session_id: row.get(2)?,
                    current_time: row.get(3)?,
                    duration: row.get(4)?,
                    time_listened: row.get(5)?,
                    updated_at: row.get(6)?,
                })
            })
            .map_err(|e| format!("Failed querying pending syncs: {e}"))?;

        let mut list = Vec::new();
        for item in rows {
            list.push(item.map_err(|e| format!("Failed reading pending sync row: {e}"))?);
        }
        Ok(list)
    }

    pub fn remove_pending_sync(&self, id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM pending_syncs WHERE id = ?1", params![id])
            .map_err(|e| format!("Failed deleting pending sync: {e}"))?;
        Ok(())
    }

    pub fn clear_pending_syncs(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM pending_syncs", [])
            .map_err(|e| format!("Failed clearing pending syncs: {e}"))?;
        Ok(())
    }

    pub fn upsert_downloaded_book(&self, rec: &DownloadedBookRecord) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO downloaded_books (item_id, library_id, summary_json, detail_json, tracks_json, total_bytes, downloaded_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(item_id) DO UPDATE SET
                 library_id = excluded.library_id,
                 summary_json = excluded.summary_json,
                 detail_json = excluded.detail_json,
                 tracks_json = excluded.tracks_json,
                 total_bytes = excluded.total_bytes,
                 downloaded_at = excluded.downloaded_at",
            params![
                rec.item_id,
                rec.library_id,
                rec.summary_json,
                rec.detail_json,
                rec.tracks_json,
                rec.total_bytes as i64,
                rec.downloaded_at
            ],
        )
        .map_err(|e| format!("Failed saving downloaded book record: {e}"))?;
        Ok(())
    }

    pub fn get_downloaded_book(
        &self,
        item_id: &str,
    ) -> Result<Option<DownloadedBookRecord>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.query_row(
            "SELECT item_id, library_id, summary_json, detail_json, tracks_json, total_bytes, downloaded_at
             FROM downloaded_books
             WHERE item_id = ?1",
            params![item_id],
            |row| {
                let bytes_i64: i64 = row.get(5)?;
                Ok(DownloadedBookRecord {
                    item_id: row.get(0)?,
                    library_id: row.get(1)?,
                    summary_json: row.get(2)?,
                    detail_json: row.get(3)?,
                    tracks_json: row.get(4)?,
                    total_bytes: bytes_i64.max(0) as u64,
                    downloaded_at: row.get(6)?,
                })
            },
        )
        .optional()
        .map_err(|e| format!("Failed reading downloaded book '{item_id}': {e}"))
    }

    pub fn list_downloaded_books(
        &self,
        library_id: Option<&str>,
    ) -> Result<Vec<DownloadedBookRecord>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut list = Vec::new();

        let map_row = |row: &rusqlite::Row<'_>| -> rusqlite::Result<DownloadedBookRecord> {
            let bytes_i64: i64 = row.get(5)?;
            Ok(DownloadedBookRecord {
                item_id: row.get(0)?,
                library_id: row.get(1)?,
                summary_json: row.get(2)?,
                detail_json: row.get(3)?,
                tracks_json: row.get(4)?,
                total_bytes: bytes_i64.max(0) as u64,
                downloaded_at: row.get(6)?,
            })
        };

        if let Some(lib_id) = library_id {
            let mut stmt = conn
                .prepare(
                    "SELECT item_id, library_id, summary_json, detail_json, tracks_json, total_bytes, downloaded_at
                     FROM downloaded_books
                     WHERE library_id = ?1
                     ORDER BY downloaded_at DESC",
                )
                .map_err(|e| format!("Failed preparing downloaded_books query: {e}"))?;
            let rows = stmt
                .query_map(params![lib_id], map_row)
                .map_err(|e| format!("Failed querying downloaded_books: {e}"))?;
            for item in rows {
                list.push(item.map_err(|e| e.to_string())?);
            }
        } else {
            let mut stmt = conn
                .prepare(
                    "SELECT item_id, library_id, summary_json, detail_json, tracks_json, total_bytes, downloaded_at
                     FROM downloaded_books
                     ORDER BY downloaded_at DESC",
                )
                .map_err(|e| format!("Failed preparing downloaded_books query: {e}"))?;
            let rows = stmt
                .query_map([], map_row)
                .map_err(|e| format!("Failed querying downloaded_books: {e}"))?;
            for item in rows {
                list.push(item.map_err(|e| e.to_string())?);
            }
        }

        Ok(list)
    }

    pub fn remove_downloaded_book(&self, item_id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "DELETE FROM downloaded_books WHERE item_id = ?1",
            params![item_id],
        )
        .map_err(|e| format!("Failed deleting downloaded book '{item_id}': {e}"))?;
        Ok(())
    }
}

/// Stable identity of a signed-in account: normalized server URL plus username.
/// Returns `None` when either part is missing.
pub fn account_key(server_url: &str, username: Option<&str>) -> Option<String> {
    let server = server_url.trim().trim_end_matches('/').to_ascii_lowercase();
    let user = username.map(str::trim).filter(|u| !u.is_empty())?;
    if server.is_empty() {
        return None;
    }
    Some(format!("{server}|{user}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_roundtrip_and_defaults() {
        let db = Database::open_in_memory().expect("open in-memory db");
        let defaults = db.get_settings().expect("default settings");
        assert_eq!(defaults.theme, "dark");
        assert_eq!(defaults.skip_back_sec, 15);
        assert_eq!(defaults.skip_forward_sec, 30);
        assert!(defaults.close_to_tray);

        let mut updated = defaults.clone();
        updated.server_url = "https://abs.example.com".to_string();
        updated.theme = "light".to_string();
        updated.playback_speed = 1.25;
        updated.overlay_opacity = 0.85;
        db.save_settings(&updated).expect("save settings");

        let loaded = db.get_settings().expect("reload settings");
        assert_eq!(loaded.server_url, "https://abs.example.com");
        assert_eq!(loaded.theme, "light");
        assert!((loaded.playback_speed - 1.25).abs() < 1e-6);
        assert!((loaded.overlay_opacity - 0.85).abs() < 1e-6);
    }

    #[test]
    fn device_id_is_persisted_once() {
        let db = Database::open_in_memory().expect("open in-memory db");
        let first = db.get_or_create_device_id().expect("create device id");
        let second = db.get_or_create_device_id().expect("read device id");
        assert_eq!(first, second);
        assert!(first.starts_with("absdesktop-"));
    }

    #[test]
    fn pending_sync_upserts_and_accumulates_time_listened() {
        let db = Database::open_in_memory().expect("open in-memory db");
        let s1 = PendingSync {
            id: "sync-1".to_string(),
            account_key: "https://abs|alice".to_string(),
            library_item_id: "li_dune".to_string(),
            session_id: Some("sess-a".to_string()),
            current_time: 120.0,
            duration: 3600.0,
            time_listened: 15.0,
            updated_at: 1000,
        };
        db.upsert_pending_sync(&s1).expect("insert pending sync");

        let s2 = PendingSync {
            id: "sync-2".to_string(),
            account_key: "https://abs|alice".to_string(),
            library_item_id: "li_dune".to_string(),
            session_id: Some("sess-a".to_string()),
            current_time: 135.0,
            duration: 3600.0,
            time_listened: 15.0,
            updated_at: 1015,
        };
        db.upsert_pending_sync(&s2).expect("update pending sync");

        let all = db
            .list_pending_syncs("https://abs|alice")
            .expect("list pending syncs");
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].id, "sync-1");
        assert!((all[0].current_time - 135.0).abs() < 1e-6);
        assert!((all[0].time_listened - 30.0).abs() < 1e-6);

        db.remove_pending_sync("sync-1")
            .expect("remove pending sync");
        assert!(db
            .list_pending_syncs("https://abs|alice")
            .expect("empty")
            .is_empty());
    }

    #[test]
    fn pending_syncs_are_isolated_per_account() {
        let db = Database::open_in_memory().expect("open in-memory db");
        let alice = PendingSync {
            id: "sync-a".to_string(),
            account_key: account_key("https://abs.local/", Some("alice")).unwrap(),
            library_item_id: "li_dune".to_string(),
            session_id: None,
            current_time: 500.0,
            duration: 3600.0,
            time_listened: 10.0,
            updated_at: 1000,
        };
        db.upsert_pending_sync(&alice).expect("queue alice");

        let bob_key = account_key("https://abs.local", Some("bob")).unwrap();
        assert!(db.list_pending_syncs(&bob_key).unwrap().is_empty());
        assert_eq!(db.list_pending_syncs(&alice.account_key).unwrap().len(), 1);
        assert!(account_key("https://abs.local", None).is_none());
    }

    #[test]
    fn downloaded_books_crud_roundtrip() {
        let db = Database::open_in_memory().expect("open in-memory db");
        let rec = DownloadedBookRecord {
            item_id: "li_phm".to_string(),
            library_id: "lib_main".to_string(),
            summary_json: "{\"id\":\"li_phm\"}".to_string(),
            detail_json: "{\"summary\":{\"id\":\"li_phm\"}}".to_string(),
            tracks_json: "[{\"contentUrl\":\"file:///tmp/t0.m4b\"}]".to_string(),
            total_bytes: 104_857_600,
            downloaded_at: 1700000100,
        };
        db.upsert_downloaded_book(&rec).expect("upsert download");

        let loaded = db
            .get_downloaded_book("li_phm")
            .expect("get download")
            .expect("record exists");
        assert_eq!(loaded.total_bytes, 104_857_600);
        assert_eq!(loaded.library_id, "lib_main");

        let by_lib = db
            .list_downloaded_books(Some("lib_main"))
            .expect("list by lib");
        assert_eq!(by_lib.len(), 1);

        db.remove_downloaded_book("li_phm")
            .expect("remove download");
        assert!(db
            .get_downloaded_book("li_phm")
            .expect("after remove")
            .is_none());
    }
}
