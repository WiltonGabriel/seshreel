mod disk_merge;
mod disk_recordings;
mod episode_control;
mod finalize;
mod finalize_guard;
mod handle;
mod import;
mod lifecycle;
mod obs_connect;
mod pre_edit;
pub(crate) mod progress;
mod recording;
mod recording_guards;
mod recovery;
mod split;
mod storage_loop;
mod test_recording;
mod youtube_auth;

use chrono::{DateTime, Utc};
use progress::ProcessingRegistry;
use seshreel_core::{AppMode, AppStorageStatus, FinalizingStatus, SecretStore, TriggerMode};
use seshreel_db::Database;
use seshreel_obs::{ObsProcessManager, ObsWsClient};
use seshreel_watcher::WatcherEvent;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock, Weak};
use std::sync::atomic::{AtomicBool, AtomicUsize};
use std::time::Instant;
use tokio::sync::{Mutex, mpsc, oneshot, watch};

pub(crate) struct PendingRecording {
    pub game_id: i64,
    pub game_name: String,
    pub starts_at: DateTime<Utc>,
    pub cancel_tx: Option<oneshot::Sender<()>>,
}

pub(crate) struct ActiveSession {
    pub session_id: String,
    pub game_id: i64,
    pub game_name: String,
    pub episode_number: i64,
    pub trigger_mode: TriggerMode,
    pub started_at: DateTime<Utc>,
    pub split_supported: bool,
    pub obs_launched_by_us: bool,
    pub obs_record_dir: Option<PathBuf>,
    pub pre_existing_files: HashSet<String>,
}

pub(crate) struct CachedStorage {
    pub computed_at: Instant,
    pub status: AppStorageStatus,
}

pub struct SessionCoordinator {
    pub(crate) db: Database,
    pub(crate) secrets: Arc<dyn SecretStore>,
    pub(crate) data_dir: PathBuf,
    pub(crate) active: Arc<Mutex<Option<ActiveSession>>>,
    pub(crate) pending_start: Arc<Mutex<Option<PendingRecording>>>,
    pub(crate) obs_client: Arc<Mutex<Option<ObsWsClient>>>,
    pub(crate) obs_process: Arc<Mutex<ObsProcessManager>>,
    pub(crate) transition_lock: Arc<Mutex<()>>,
    pub(crate) storage_cache: Arc<Mutex<Option<CachedStorage>>>,
    pub(crate) shutdown_tx: watch::Sender<bool>,
    pub(crate) session_ended_flag: Arc<AtomicBool>,
    pub(crate) is_splitting: Arc<AtomicBool>,
    pub(crate) last_split_finished_at: Arc<Mutex<Option<DateTime<Utc>>>>,
    pub(crate) in_flight_tasks: Arc<AtomicUsize>,
    pub(crate) self_weak: OnceLock<Weak<Self>>,
    pub(crate) progress_registry: ProcessingRegistry,
    pub(crate) focus_tx: OnceLock<mpsc::UnboundedSender<()>>,
    pub(crate) finalizing: Arc<std::sync::Mutex<Option<FinalizingStatus>>>,
    pub(crate) busy_file_paths: Arc<std::sync::Mutex<HashSet<String>>>,
}

impl SessionCoordinator {
    pub fn new(db: Database, secrets: Arc<dyn SecretStore>, data_dir: PathBuf) -> Self {
        let (shutdown_tx, _) = watch::channel(false);
        Self {
            db,
            secrets,
            data_dir,
            active: Arc::new(Mutex::new(None)),
            pending_start: Arc::new(Mutex::new(None)),
            obs_client: Arc::new(Mutex::new(None)),
            obs_process: Arc::new(Mutex::new(ObsProcessManager::new())),
            transition_lock: Arc::new(Mutex::new(())),
            storage_cache: Arc::new(Mutex::new(None)),
            shutdown_tx,
            session_ended_flag: Arc::new(AtomicBool::new(false)),
            is_splitting: Arc::new(AtomicBool::new(false)),
            last_split_finished_at: Arc::new(Mutex::new(None)),
            in_flight_tasks: Arc::new(AtomicUsize::new(0)),
            self_weak: OnceLock::new(),
            progress_registry: ProcessingRegistry::new(),
            focus_tx: OnceLock::new(),
            finalizing: Arc::new(std::sync::Mutex::new(None)),
            busy_file_paths: Arc::new(std::sync::Mutex::new(HashSet::new())),
        }
    }

    pub(crate) fn mark_files_busy(&self, paths: &[PathBuf]) {
        if let Ok(mut set) = self.busy_file_paths.lock() {
            for p in paths {
                set.insert(p.display().to_string());
            }
        }
    }

    pub fn set_self_arc(self: &Arc<Self>) {
        let _ = self.self_weak.set(Arc::downgrade(self));
    }

    pub fn set_focus_tx(&self, tx: mpsc::UnboundedSender<()>) {
        let _ = self.focus_tx.set(tx);
    }

    pub async fn invalidate_storage_cache(&self) {
        *self.storage_cache.lock().await = None;
    }

    pub async fn handle_watcher_event(&self, event: WatcherEvent) {
        let cfg = self.db.settings().load_config().unwrap_or_default();
        if cfg.mode == AppMode::Creator {
            return;
        }
        match event {
            WatcherEvent::GameStarted { game_id, game_name } => {
                if !cfg.rules.recording_enabled {
                    tracing::info!(
                        module = "obs",
                        "Gravação desligada — ignorando detecção automática de '{}'.",
                        game_name
                    );
                    return;
                }
                if let Err(e) = self
                    .schedule_or_start_session(game_id, &game_name, TriggerMode::Watcher)
                    .await
                {
                    tracing::error!(
                        module = %e.module,
                        error_code = %e.code,
                        suggested_action = %e.suggested_action,
                        "{}",
                        e.root_cause
                    );
                    self.notify_recording_start_failure(&game_name, &e).await;
                }
            }
            WatcherEvent::GameStopped { game_id, .. } => {
                if let Err(e) = self.stop_session_for_game(Some(game_id), None).await {
                    tracing::error!(
                        module = %e.module,
                        error_code = %e.code,
                        suggested_action = %e.suggested_action,
                        "{}",
                        e.root_cause
                    );
                }
            }
        }
    }

    /// Periodic disk guard, app storage quota check, and retention cleanup loop.
    pub fn spawn_disk_guard_loop(self: Arc<Self>) -> tokio::task::JoinHandle<()> {
        storage_loop::spawn_disk_guard_loop(self)
    }
}

#[cfg(test)]
mod tests;
