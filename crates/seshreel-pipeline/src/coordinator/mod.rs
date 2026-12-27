mod finalize;
mod import;
mod lifecycle;
mod pre_edit;
pub(crate) mod progress;
mod recording;
mod recovery;
mod split;
mod storage_loop;
mod test_recording;
mod youtube_auth;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use lifecycle::InFlightGuard;
use progress::{PreEditCommand, ProcessingRegistry};
use seshreel_core::{
    AppError, AppMode, AppStorageStatus, DiskStatus, EditingPreset, EpisodeLiveProgress,
    EpisodeState, ImportVideoOptions, LiveRecordingStatus, NotificationConfig,
    RecoverableRecording, SecretStore, TestRecordingResult, TriggerMode, YoutubeAuthStatus,
};
use seshreel_db::Database;
use seshreel_obs::{ObsProcessManager, ObsWsClient};
use seshreel_watcher::WatcherEvent;
use seshreel_web::CoordinatorHandle;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, Weak};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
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

#[async_trait]
impl CoordinatorHandle for SessionCoordinator {
    async fn live_status(&self) -> LiveRecordingStatus {
        self.build_live_status().await
    }

    async fn set_recording_enabled(&self, enabled: bool) -> Result<bool, AppError> {
        let mut cfg = self.db.settings().load_config()?;
        cfg.rules.recording_enabled = enabled;
        self.db.settings().save_config(&cfg)?;
        if !enabled
            && let Some(mut pending) = self.pending_start.lock().await.take()
            && let Some(tx) = pending.cancel_tx.take()
        {
            let _ = tx.send(());
        }
        tracing::info!(
            module = "system",
            "Gravação {}.",
            if enabled { "ligada" } else { "desligada" }
        );
        Ok(enabled)
    }

    async fn stop_active_recording(&self) -> Result<(), AppError> {
        self.stop_session_for_game(None, None).await
    }

    async fn cancel_active_recording(&self, delete_file: bool) -> Result<(), AppError> {
        self.cancel_recording_session(delete_file).await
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
        let registry_c = self.progress_registry.clone();
        let ep_id = episode_id.to_string();
        let guard = InFlightGuard::acquire(&self.in_flight_tasks);
        tokio::spawn(async move {
            let _guard = guard;
            let _ = crate::processor::process_episode_with_registry(
                db_c,
                secrets_c,
                data_c,
                ep_id.clone(),
                true,
                Some(registry_c.clone()),
                false,
            )
            .await;
            registry_c.remove(&ep_id).await;
        });
        Ok(())
    }

    async fn publish_episode_without_ai(&self, episode_id: &str) -> Result<(), AppError> {
        let db_c = self.db.clone();
        let secrets_c = self.secrets.clone();
        let data_c = self.data_dir.clone();
        let registry_c = self.progress_registry.clone();
        let ep_id = episode_id.to_string();
        let guard = InFlightGuard::acquire(&self.in_flight_tasks);
        tokio::spawn(async move {
            let _guard = guard;
            let _ = crate::processor::process_episode_with_registry(
                db_c,
                secrets_c,
                data_c,
                ep_id.clone(),
                false,
                Some(registry_c.clone()),
                false,
            )
            .await;
            registry_c.remove(&ep_id).await;
        });
        Ok(())
    }

    async fn approve_episode(
        &self,
        episode_id: &str,
        title: Option<String>,
        description: Option<String>,
    ) -> Result<(), AppError> {
        let _ = self
            .db
            .episodes()
            .update_state(episode_id, EpisodeState::Processing, Some("publishing"));
        let db_c = self.db.clone();
        let secrets_c = self.secrets.clone();
        let data_c = self.data_dir.clone();
        let registry_c = self.progress_registry.clone();
        let ep_id = episode_id.to_string();
        let guard = InFlightGuard::acquire(&self.in_flight_tasks);
        tokio::spawn(async move {
            let _guard = guard;
            let _ = crate::processor::approve_and_publish_episode(
                db_c,
                secrets_c,
                data_c,
                ep_id.clone(),
                title,
                description,
                Some(registry_c.clone()),
            )
            .await;
            registry_c.remove(&ep_id).await;
        });
        Ok(())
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
        let cfg = self.db.settings().load_config().unwrap_or_default();
        if cfg.mode == AppMode::Creator || !cfg.rules.recording_enabled {
            tracing::info!(
                module = "obs",
                "Gravação desligada — ignorando início de '{}' via Steam/CLI.",
                game_name
            );
            return Ok("recording_disabled".to_string());
        }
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

    async fn test_obs_recording(&self) -> Result<TestRecordingResult, AppError> {
        self.perform_test_obs_recording().await
    }

    async fn scan_recoverable_recordings(&self) -> Result<Vec<RecoverableRecording>, AppError> {
        self.scan_recoverable_recordings().await
    }

    async fn episode_progress_map(&self) -> HashMap<String, EpisodeLiveProgress> {
        self.progress_registry.snapshot_all().await
    }

    async fn start_episode_now(
        &self,
        episode_id: &str,
        editing_preset: Option<EditingPreset>,
        user_context: Option<String>,
    ) -> Result<(), AppError> {
        let send_res = self
            .progress_registry
            .send_pre_edit(
                episode_id,
                PreEditCommand::StartNow {
                    editing_preset,
                    user_context: user_context.clone(),
                },
            )
            .await;

        if send_res.is_ok() {
            return Ok(());
        }

        // Fallback for episodes persisted in `awaiting_edit_confirm` across app restarts
        // where no in-memory pre-edit channel exists anymore.
        let ep = self.db.episodes().get(episode_id)?.ok_or_else(|| {
            AppError::storage(
                "episode_not_found",
                format!("Episódio '{episode_id}' não encontrado"),
                "Atualize a fila e tente novamente.",
            )
        })?;
        if ep.substate.as_deref() != Some("awaiting_edit_confirm") {
            return send_res;
        }

        pre_edit::apply_pre_edit_overrides(&self.db, episode_id, editing_preset, user_context);
        let _ = self
            .db
            .episodes()
            .update_state(episode_id, EpisodeState::Processing, Some("queued"));

        let db_c = self.db.clone();
        let secrets_c = self.secrets.clone();
        let data_c = self.data_dir.clone();
        let registry_c = self.progress_registry.clone();
        let ep_id = episode_id.to_string();
        let guard = InFlightGuard::acquire(&self.in_flight_tasks);
        tokio::spawn(async move {
            let _guard = guard;
            let _ = crate::processor::process_episode_with_registry(
                db_c,
                secrets_c,
                data_c,
                ep_id.clone(),
                true,
                Some(registry_c.clone()),
                true,
            )
            .await;
            registry_c.remove(&ep_id).await;
        });
        Ok(())
    }

    async fn snooze_episode(&self, episode_id: &str, extra_secs: u64) -> Result<(), AppError> {
        self.progress_registry
            .send_pre_edit(episode_id, PreEditCommand::Snooze(extra_secs.max(10)))
            .await
    }

    async fn skip_episode_edit(&self, episode_id: &str) -> Result<(), AppError> {
        self.progress_registry.skip_edit(episode_id).await
    }

    async fn toggle_episode_pause(&self, episode_id: &str) -> Result<bool, AppError> {
        if self.progress_registry.has_job(episode_id).await {
            let paused = self.progress_registry.toggle_pause(episode_id).await?;
            if let Ok(Some(ep)) = self.db.episodes().get(episode_id) {
                if paused {
                    let _ = self
                        .db
                        .episodes()
                        .update_state(episode_id, ep.state, Some("paused_user"));
                } else {
                    let resume_sub = self
                        .progress_registry
                        .current_stage(episode_id)
                        .await
                        .unwrap_or_else(|| "processing".to_string());
                    let _ =
                        self.db
                            .episodes()
                            .update_state(episode_id, ep.state, Some(&resume_sub));
                }
            }
            return Ok(paused);
        }

        let ep = self.db.episodes().get(episode_id)?.ok_or_else(|| {
            AppError::storage(
                "episode_not_found",
                format!("Episódio '{episode_id}' não encontrado"),
                "Atualize a fila e tente novamente.",
            )
        })?;
        match ep.substate.as_deref() {
            Some("paused_user") | Some("paused_quota") => {
                let _ = self.db.episodes().update_state(
                    episode_id,
                    EpisodeState::Processing,
                    Some("queued"),
                );
                let db_c = self.db.clone();
                let secrets_c = self.secrets.clone();
                let data_c = self.data_dir.clone();
                let registry_c = self.progress_registry.clone();
                let ep_id = episode_id.to_string();
                let guard = InFlightGuard::acquire(&self.in_flight_tasks);
                tokio::spawn(async move {
                    let _guard = guard;
                    let _ = crate::processor::process_episode_with_registry(
                        db_c,
                        secrets_c,
                        data_c,
                        ep_id.clone(),
                        true,
                        Some(registry_c.clone()),
                        false,
                    )
                    .await;
                    registry_c.remove(&ep_id).await;
                });
                Ok(false)
            }
            _ if matches!(ep.state, EpisodeState::Processing | EpisodeState::Uploading) => {
                let _ = self
                    .db
                    .episodes()
                    .update_state(episode_id, ep.state, Some("paused_user"));
                Ok(true)
            }
            _ => Err(AppError::storage(
                "episode_not_pausable",
                "Este episódio não pode ser pausado no estado atual",
                "Atualize a fila e tente novamente.",
            )),
        }
    }

    async fn discard_episode(
        &self,
        episode_id: &str,
        delete_file: bool,
    ) -> Result<(), AppError> {
        let ep = self.db.episodes().get(episode_id)?;
        let mut paths_to_delete: Vec<PathBuf> = Vec::new();
        if delete_file && let Some(ref e) = ep {
            paths_to_delete.push(PathBuf::from(&e.source_file_path));
            if let Some(ref final_path) = e.final_file_path
                && final_path != &e.source_file_path
            {
                paths_to_delete.push(PathBuf::from(final_path));
            }
        }

        let had_job = self
            .progress_registry
            .mark_discarded(episode_id, delete_file, paths_to_delete.clone())
            .await;

        let _ = self.db.episodes().delete(episode_id);
        if let Some(ref e) = ep {
            crate::processor::sync_session_state(&self.db, &e.session_id);
        }

        let _ = std::fs::remove_dir_all(self.data_dir.join("tmp").join(episode_id));
        if delete_file {
            for p in &paths_to_delete {
                let _ = std::fs::remove_file(p);
            }
        }

        if !had_job {
            self.progress_registry.remove(episode_id).await;
        }
        self.invalidate_storage_cache().await;

        tracing::info!(
            module = "system",
            episode_id = %episode_id,
            "Episódio cancelado na fila (arquivo removido: {delete_file})."
        );
        Ok(())
    }

    async fn open_episode_file(&self, episode_id: &str, kind: &str) -> Result<(), AppError> {
        let ep = self.db.episodes().get(episode_id)?.ok_or_else(|| {
            AppError::storage(
                "episode_not_found",
                format!("Episódio '{episode_id}' não encontrado"),
                "Atualize a lista.",
            )
        })?;
        let pending_edited = self.data_dir.join("tmp").join(episode_id).join("edited.mp4");
        let best_edited_or_source = || {
            if let Some(ref final_path) = ep.final_file_path
                && Path::new(final_path).exists()
            {
                return final_path.clone();
            }
            if pending_edited.exists() {
                return pending_edited.display().to_string();
            }
            ep.source_file_path.clone()
        };
        let target = match kind {
            "edited" | "final" => best_edited_or_source(),
            "folder" => {
                let file_str = best_edited_or_source();
                Path::new(&file_str)
                    .parent()
                    .map(|p| p.display().to_string())
                    .unwrap_or(file_str)
            }
            _ => ep.source_file_path,
        };
        open::that(&target).map_err(|e| {
            AppError::storage(
                "open_file_failed",
                format!("Falha ao abrir '{target}': {e}"),
                "Verifique se o arquivo ainda existe no disco.",
            )
        })
    }
}

#[cfg(test)]
mod tests;
