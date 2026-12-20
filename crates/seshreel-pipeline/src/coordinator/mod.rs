mod finalize;
mod import;
mod lifecycle;
mod recording;
mod storage_loop;
mod youtube_auth;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use lifecycle::InFlightGuard;
use seshreel_core::{
    AppError, AppMode, AppStorageStatus, DiskStatus, EpisodeState, ImportVideoOptions,
    LiveRecordingStatus, NotificationConfig, SecretStore, TriggerMode, YoutubeAuthStatus,
};
use seshreel_db::Database;
use seshreel_obs::{ObsProcessManager, ObsWsClient};
use seshreel_watcher::WatcherEvent;
use seshreel_web::CoordinatorHandle;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::{Arc, OnceLock, Weak};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Instant;
use tokio::sync::{Mutex, oneshot, watch};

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
    pub(crate) in_flight_tasks: Arc<AtomicUsize>,
    pub(crate) self_weak: OnceLock<Weak<Self>>,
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
            in_flight_tasks: Arc::new(AtomicUsize::new(0)),
            self_weak: OnceLock::new(),
        }
    }

    pub fn set_self_arc(self: &Arc<Self>) {
        let _ = self.self_weak.set(Arc::downgrade(self));
    }

    /// Startup crash recovery: restores/unloads any orphaned `seshreel_game_sink`, closes leftover
    /// `recording` sessions, and marks interrupted `processing`/`uploading` episodes as failed
    /// (preserving `awaiting_review`/`paused_quota`).
    pub fn recover_stale_sessions(&self) {
        std::thread::spawn(|| {
            seshreel_obs::cleanup_orphaned_game_sink();
        });

        if let Ok(stale) = self.db.sessions().find_recording_sessions() {
            for session in stale {
                let err = AppError::system(
                    "recovered_after_crash",
                    "Sessão interrompida antes do encerramento normal (possível reinício ou crash)",
                    "Verifique o arquivo bruto na pasta de gravação do OBS.",
                );
                let _ = self.db.sessions().mark_failed(&session.id, &err);
                tracing::warn!(
                    module = "system",
                    session_id = %session.id,
                    error_code = %err.code,
                    suggested_action = %err.suggested_action,
                    "Sessão anterior marcada para recuperação no boot."
                );
            }
        }

        if let Ok(queued) = self.db.episodes().list_queue() {
            for ep in queued {
                let is_in_flight = matches!(ep.state, EpisodeState::Processing | EpisodeState::Uploading);
                let is_paused = matches!(
                    ep.substate.as_deref(),
                    Some("awaiting_review") | Some("paused_quota")
                );
                if is_in_flight && !is_paused {
                    let err = AppError::system(
                        "recovered_after_crash",
                        "Processamento interrompido antes de concluir (reinício ou fechamento do app)",
                        "Clique em Retentar para continuar.",
                    );
                    let _ = self.db.episodes().mark_failed(&ep.id, &err);
                }
            }
        }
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

#[async_trait]
impl CoordinatorHandle for SessionCoordinator {
    async fn live_status(&self) -> LiveRecordingStatus {
        self.build_live_status().await
    }

    async fn stop_active_recording(&self) -> Result<(), AppError> {
        self.stop_session_for_game(None, None).await
    }

    async fn start_manual_recording(&self, game_id: i64) -> Result<String, AppError> {
        let game = self.db.games().get(game_id)?.ok_or_else(|| {
            AppError::storage(
                "game_not_found",
                format!("Jogo com id {game_id} não encontrado"),
                "Selecione um jogo válido para gravar.",
            )
        })?;
        self.start_session_internal(game.id, &game.name, TriggerMode::Manual)
            .await
    }

    async fn retry_episode_ai(&self, episode_id: &str) -> Result<(), AppError> {
        let db_c = self.db.clone();
        let secrets_c = self.secrets.clone();
        let data_c = self.data_dir.clone();
        let ep_id = episode_id.to_string();
        let guard = InFlightGuard::acquire(&self.in_flight_tasks);
        tokio::spawn(async move {
            let _guard = guard;
            let _ = crate::processor::process_episode(db_c, secrets_c, data_c, ep_id, true).await;
        });
        Ok(())
    }

    async fn publish_episode_without_ai(&self, episode_id: &str) -> Result<(), AppError> {
        let db_c = self.db.clone();
        let secrets_c = self.secrets.clone();
        let data_c = self.data_dir.clone();
        let ep_id = episode_id.to_string();
        let guard = InFlightGuard::acquire(&self.in_flight_tasks);
        tokio::spawn(async move {
            let _guard = guard;
            let _ = crate::processor::process_episode(db_c, secrets_c, data_c, ep_id, false).await;
        });
        Ok(())
    }

    async fn approve_episode(
        &self,
        episode_id: &str,
        title: Option<String>,
        description: Option<String>,
    ) -> Result<(), AppError> {
        crate::processor::approve_and_publish_episode(
            self.db.clone(),
            self.secrets.clone(),
            self.data_dir.clone(),
            episode_id.to_string(),
            title,
            description,
        )
        .await
    }

    async fn smart_pause_status(&self) -> serde_json::Value {
        let recording_active = self.active.lock().await.is_some();
        let cfg = self.db.settings().load_config().unwrap_or_default();
        let games = self.db.games().list().unwrap_or_default();
        let status = tokio::task::spawn_blocking(move || {
            seshreel_watcher::check_smart_pause(&cfg.rules, &games, recording_active)
        })
        .await
        .unwrap_or_default();
        serde_json::to_value(status).unwrap_or_default()
    }

    async fn test_notifications(
        &self,
        config: &NotificationConfig,
        webhook_url: Option<&str>,
    ) -> Result<String, AppError> {
        let saved = self.secrets.get("webhook_url").ok().flatten();
        let url = webhook_url
            .filter(|s| !s.trim().is_empty())
            .map(ToString::to_string)
            .or(saved);
        crate::notifications::test_notifications(config, url.as_deref()).await
    }

    async fn install_portable_ffmpeg(&self) -> Result<String, AppError> {
        let dir = seshreel_media::install_portable_ffmpeg(&self.data_dir).await?;
        Ok(dir.display().to_string())
    }

    async fn start_cli_session(
        &self,
        game_name: &str,
        executable: Option<&str>,
    ) -> Result<String, AppError> {
        let game = self.db.games().ensure_by_name(game_name, executable)?;
        self.schedule_or_start_session(game.id, &game.name, TriggerMode::CliWrapper)
            .await
    }

    async fn end_cli_session(&self, game_name: &str) -> Result<(), AppError> {
        let res = self.stop_session_for_game(None, Some(game_name)).await;
        // Also signal session end when no OBS recording was active (e.g. quick exit or OBS offline).
        if self.active.lock().await.is_none() {
            self.session_ended_flag.store(true, Ordering::Release);
        }
        res
    }

    async fn disk_status(&self) -> DiskStatus {
        self.compute_disk_status().await
    }

    async fn app_storage_status(&self) -> AppStorageStatus {
        self.compute_app_storage_status().await
    }

    async fn cleanup_uploaded_files(&self) -> Result<(usize, u64), AppError> {
        self.perform_cleanup_uploaded_files().await
    }

    async fn import_video_path(
        &self,
        file_path: PathBuf,
        options: ImportVideoOptions,
    ) -> Result<String, AppError> {
        self.perform_import_video_path(file_path, options).await
    }

    async fn youtube_status(&self) -> YoutubeAuthStatus {
        self.query_youtube_status().await
    }

    async fn save_youtube_credentials(
        &self,
        client_json: Option<String>,
        client_id: Option<String>,
        client_secret: Option<String>,
    ) -> Result<YoutubeAuthStatus, AppError> {
        self.perform_save_youtube_credentials(client_json, client_id, client_secret)
            .await
    }

    async fn start_youtube_auth(&self) -> Result<YoutubeAuthStatus, AppError> {
        self.perform_start_youtube_auth().await
    }

    async fn disconnect_youtube(&self) -> Result<(), AppError> {
        self.perform_disconnect_youtube().await
    }
}
