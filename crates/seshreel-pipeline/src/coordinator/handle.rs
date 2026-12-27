use super::SessionCoordinator;
use super::progress::PreEditCommand;
use async_trait::async_trait;
use seshreel_core::{
    AppError, AppMode, AppStorageStatus, DiskStatus, EditingPreset, EpisodeLiveProgress,
    ImportVideoOptions, LiveRecordingStatus, NotificationConfig, RecoverableRecording,
    TestRecordingResult, TriggerMode, YoutubeAuthStatus,
};
use seshreel_web::CoordinatorHandle;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::Ordering;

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
        self.handle_retry_episode_ai(episode_id).await
    }

    async fn publish_episode_without_ai(&self, episode_id: &str) -> Result<(), AppError> {
        self.handle_publish_episode_without_ai(episode_id).await
    }

    async fn approve_episode(
        &self,
        episode_id: &str,
        title: Option<String>,
        description: Option<String>,
    ) -> Result<(), AppError> {
        self.handle_approve_episode(episode_id, title, description)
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

    async fn open_recoverable_file(&self, file_path: PathBuf) -> Result<(), AppError> {
        self.handle_open_recoverable_file(file_path).await
    }

    async fn delete_recoverable_file(&self, file_path: PathBuf) -> Result<(), AppError> {
        self.handle_delete_recoverable_file(file_path).await
    }

    async fn merge_recoverable_recordings(
        &self,
        file_paths: Vec<PathBuf>,
        game_id: Option<i64>,
        delete_originals: bool,
    ) -> Result<String, AppError> {
        self.handle_merge_recoverable_recordings(file_paths, game_id, delete_originals)
            .await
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
        self.handle_start_episode_now(episode_id, editing_preset, user_context)
            .await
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
        self.handle_toggle_episode_pause(episode_id).await
    }

    async fn discard_episode(
        &self,
        episode_id: &str,
        delete_file: bool,
    ) -> Result<(), AppError> {
        self.handle_discard_episode(episode_id, delete_file).await
    }

    async fn open_episode_file(&self, episode_id: &str, kind: &str) -> Result<(), AppError> {
        self.handle_open_episode_file(episode_id, kind).await
    }
}
