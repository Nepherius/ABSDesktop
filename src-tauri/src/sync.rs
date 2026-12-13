use crate::abs_client::{AbsClient, SessionSyncPayload};
use crate::db::{Database, PendingSync};
use chrono::Utc;
use tokio::sync::{mpsc, oneshot};
use uuid::Uuid;

pub enum SyncCommand {
    StartSession {
        session_id: String,
        library_item_id: String,
        duration: f64,
        initial_time: f64,
    },
    Tick {
        current_time: f64,
        delta_listened: f64,
    },
    FlushNow {
        current_time: f64,
    },
    CloseActive {
        current_time: Option<f64>,
        done: Option<oneshot::Sender<()>>,
    },
    RetryPending,
}

#[derive(Clone)]
pub struct SessionSyncer {
    tx: mpsc::UnboundedSender<SyncCommand>,
}

struct ActiveSyncSession {
    /// Account that owns this session, captured when it starts so queued progress
    /// can never be replayed against a different user or server.
    account_key: Option<String>,
    session_id: String,
    library_item_id: String,
    duration: f64,
    current_time: f64,
    unflushed_listened: f64,
    seconds_since_last_sync: f64,
}

impl SessionSyncer {
    pub fn start(client: AbsClient, db: Database) -> Self {
        let (tx, mut rx) = mpsc::unbounded_channel::<SyncCommand>();

        tauri::async_runtime::spawn(async move {
            let mut active: Option<ActiveSyncSession> = None;

            // Attempt draining any queued syncs from a previous run shortly after startup
            drain_pending_syncs(&client, &db).await;

            while let Some(cmd) = rx.recv().await {
                match cmd {
                    SyncCommand::StartSession {
                        session_id,
                        library_item_id,
                        duration,
                        initial_time,
                    } => {
                        if let Some(prev) = active.take() {
                            close_or_queue(&client, &db, prev).await;
                        }
                        drain_pending_syncs(&client, &db).await;
                        active = Some(ActiveSyncSession {
                            account_key: client.auth().account_key(),
                            session_id,
                            library_item_id,
                            duration,
                            current_time: initial_time,
                            unflushed_listened: 0.0,
                            seconds_since_last_sync: 0.0,
                        });
                    }
                    SyncCommand::Tick {
                        current_time,
                        delta_listened,
                    } => {
                        if let Some(ref mut sess) = active {
                            sess.current_time = current_time;
                            sess.unflushed_listened += delta_listened.max(0.0);
                            sess.seconds_since_last_sync += delta_listened.max(0.0);

                            if sess.seconds_since_last_sync >= 15.0 {
                                flush_active_session(&client, &db, sess).await;
                            }
                        }
                    }
                    SyncCommand::FlushNow { current_time } => {
                        if let Some(ref mut sess) = active {
                            sess.current_time = current_time;
                            flush_active_session(&client, &db, sess).await;
                        }
                    }
                    SyncCommand::CloseActive { current_time, done } => {
                        if let Some(mut sess) = active.take() {
                            if let Some(ct) = current_time {
                                sess.current_time = ct;
                            }
                            close_or_queue(&client, &db, sess).await;
                        }
                        if let Some(tx_done) = done {
                            let _ = tx_done.send(());
                        }
                    }
                    SyncCommand::RetryPending => {
                        drain_pending_syncs(&client, &db).await;
                    }
                }
            }
        });

        Self { tx }
    }

    pub fn start_session(
        &self,
        session_id: String,
        library_item_id: String,
        duration: f64,
        initial_time: f64,
    ) {
        let _ = self.tx.send(SyncCommand::StartSession {
            session_id,
            library_item_id,
            duration,
            initial_time,
        });
    }

    pub fn record_tick(&self, current_time: f64, delta_listened: f64) {
        let _ = self.tx.send(SyncCommand::Tick {
            current_time,
            delta_listened,
        });
    }

    pub fn flush_now(&self, current_time: f64) {
        let _ = self.tx.send(SyncCommand::FlushNow { current_time });
    }

    pub fn retry_pending(&self) {
        let _ = self.tx.send(SyncCommand::RetryPending);
    }

    pub async fn close_active_and_wait(&self, current_time: Option<f64>) {
        let (done_tx, done_rx) = oneshot::channel();
        if self
            .tx
            .send(SyncCommand::CloseActive {
                current_time,
                done: Some(done_tx),
            })
            .is_ok()
        {
            let _ = tokio::time::timeout(std::time::Duration::from_secs(3), done_rx).await;
        }
    }
}

async fn flush_active_session(client: &AbsClient, db: &Database, sess: &mut ActiveSyncSession) {
    let is_offline_session = sess.session_id.starts_with("offline-");
    let sync_res = if is_offline_session {
        let is_finished = sess.duration > 0.0 && sess.current_time >= sess.duration - 2.0;
        client
            .update_media_progress(
                &sess.library_item_id,
                is_finished,
                sess.current_time,
                sess.duration,
            )
            .await
    } else {
        let payload = SessionSyncPayload {
            current_time: sess.current_time,
            time_listened: sess.unflushed_listened.max(0.0),
            duration: sess.duration,
        };
        client.sync_session(&sess.session_id, &payload).await
    };

    match sync_res {
        Ok(()) => {
            sess.unflushed_listened = 0.0;
            sess.seconds_since_last_sync = 0.0;
            drain_pending_syncs(client, db).await;
        }
        Err(err) => {
            log::warn!("Progress sync failed ({err}); queuing in SQLite pending_syncs");
            let Some(account_key) = sess.account_key.clone() else {
                log::warn!("No signed-in account for this session; dropping unsynced progress");
                return;
            };
            let pending = PendingSync {
                id: Uuid::new_v4().to_string(),
                account_key,
                library_item_id: sess.library_item_id.clone(),
                session_id: if is_offline_session {
                    None
                } else {
                    Some(sess.session_id.clone())
                },
                current_time: sess.current_time,
                duration: sess.duration,
                time_listened: sess.unflushed_listened.max(0.0),
                updated_at: Utc::now().timestamp(),
            };
            if db.upsert_pending_sync(&pending).is_ok() {
                sess.unflushed_listened = 0.0;
                sess.seconds_since_last_sync = 0.0;
            }
        }
    }
}

async fn close_or_queue(client: &AbsClient, db: &Database, sess: ActiveSyncSession) {
    let is_offline_session = sess.session_id.starts_with("offline-");
    let close_res = if is_offline_session {
        let is_finished = sess.duration > 0.0 && sess.current_time >= sess.duration - 2.0;
        client
            .update_media_progress(
                &sess.library_item_id,
                is_finished,
                sess.current_time,
                sess.duration,
            )
            .await
    } else {
        let payload = SessionSyncPayload {
            current_time: sess.current_time,
            time_listened: sess.unflushed_listened.max(0.0),
            duration: sess.duration,
        };
        client.close_session(&sess.session_id, Some(&payload)).await
    };

    if let Err(err) = close_res {
        log::warn!("Closing playback session failed ({err}); saving final state to pending_syncs");
        let Some(account_key) = sess.account_key else {
            log::warn!("No signed-in account for this session; dropping unsynced progress");
            return;
        };
        let pending = PendingSync {
            id: Uuid::new_v4().to_string(),
            account_key,
            library_item_id: sess.library_item_id,
            session_id: if is_offline_session {
                None
            } else {
                Some(sess.session_id)
            },
            current_time: sess.current_time,
            duration: sess.duration,
            time_listened: sess.unflushed_listened.max(0.0),
            updated_at: Utc::now().timestamp(),
        };
        let _ = db.upsert_pending_sync(&pending);
    }
}

async fn drain_pending_syncs(client: &AbsClient, db: &Database) {
    let Some(account_key) = client.auth().account_key() else {
        return;
    };

    let Ok(items) = db.list_pending_syncs(&account_key) else {
        return;
    };
    if items.is_empty() {
        return;
    }

    for item in items {
        let mut succeeded = false;
        if let Some(ref sid) = item.session_id {
            let payload = SessionSyncPayload {
                current_time: item.current_time,
                time_listened: item.time_listened,
                duration: item.duration,
            };
            if client.sync_session(sid, &payload).await.is_ok() {
                succeeded = true;
            }
        }

        // Fallback to direct progress PATCH if the session already expired on the ABS server
        if !succeeded {
            let is_finished = item.duration > 0.0 && item.current_time >= item.duration - 2.0;
            if client
                .update_media_progress(
                    &item.library_item_id,
                    is_finished,
                    item.current_time,
                    item.duration,
                )
                .await
                .is_ok()
            {
                succeeded = true;
            }
        }

        if succeeded {
            let _ = db.remove_pending_sync(&item.id);
        } else {
            // Server still offline; keep remaining entries queued
            break;
        }
    }
}
