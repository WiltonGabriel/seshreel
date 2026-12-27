use async_trait::async_trait;
use axum::Json;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use seshreel_core::{
    AppError, AppStorageStatus, DiskStatus, EditingPreset, EpisodeLiveProgress, ImportVideoOptions,
    LiveRecordingStatus, RecoverableRecording, SecretStore, TestRecordingResult, YoutubeAuthStatus,
};
use seshreel_db::Database;
use seshreel_logging::LogHandle;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

pub const SECRET_OBS_PASSWORD: &str = "obs_password";
pub const SECRET_YT_CLIENT: &str = "youtube_oauth_client";
pub const SECRET_YT_TOKENS: &str = "youtube_oauth_tokens";
pub const KNOWN_SECRET_KEYS: &[&str] = &[
    SECRET_OBS_PASSWORD,
    "ai_api_key",
    "webhook_url",
    SECRET_YT_CLIENT,
    SECRET_YT_TOKENS,
];

#[async_trait]
pub trait CoordinatorHandle: Send + Sync {
    async fn live_status(&self) -> LiveRecordingStatus;
    async fn set_recording_enabled(&self, enabled: bool) -> Result<bool, AppError> {
        Ok(enabled)
    }
    async fn stop_active_recording(&self) -> Result<(), AppError>;
    async fn cancel_active_recording(&self, _delete_file: bool) -> Result<(), AppError> {
        Ok(())
    }
    async fn start_manual_recording(&self, game_id: i64) -> Result<String, AppError>;
    async fn retry_episode_ai(&self, episode_id: &str) -> Result<(), AppError>;
    async fn publish_episode_without_ai(&self, episode_id: &str) -> Result<(), AppError>;
    async fn approve_episode(
        &self,
        _episode_id: &str,
        _title: Option<String>,
        _description: Option<String>,
    ) -> Result<(), AppError> {
        Ok(())
    }
    async fn smart_pause_status(&self) -> serde_json::Value {
        serde_json::json!({
            "paused": false,
            "reason": null,
            "cpu_percent": 0.0,
            "active_game": null
        })
    }
    async fn test_notifications(
        &self,
        _config: &seshreel_core::NotificationConfig,
        _webhook_url: Option<&str>,
    ) -> Result<String, AppError> {
        Err(AppError::system(
            "notifications_unavailable",
            "Serviço de alertas não conectado",
            "Reinicie o SeshReel.",
        ))
    }
    async fn install_portable_ffmpeg(&self) -> Result<String, AppError> {
        Err(AppError::new(
            seshreel_core::ErrorModule::Ffmpeg,
            "ffmpeg_install_unavailable",
            "Instalador de FFmpeg não conectado",
            "Reinicie o SeshReel.",
        ))
    }
    async fn start_cli_session(&self, game_name: &str, executable: Option<&str>) -> Result<String, AppError>;
    async fn end_cli_session(&self, game_name: &str) -> Result<(), AppError>;
    async fn disk_status(&self) -> DiskStatus;
    async fn app_storage_status(&self) -> AppStorageStatus {
        AppStorageStatus::default()
    }
    async fn cleanup_uploaded_files(&self) -> Result<(usize, u64), AppError> {
        Ok((0, 0))
    }
    async fn import_video_path(
        &self,
        _file_path: PathBuf,
        _options: ImportVideoOptions,
    ) -> Result<String, AppError> {
        Err(AppError::system(
            "import_unavailable",
            "Importação de vídeo não conectada",
            "Reinicie o SeshReel.",
        ))
    }
    async fn youtube_status(&self) -> YoutubeAuthStatus {
        YoutubeAuthStatus::default()
    }
    async fn save_youtube_credentials(
        &self,
        _client_json: Option<String>,
        _client_id: Option<String>,
        _client_secret: Option<String>,
    ) -> Result<YoutubeAuthStatus, AppError> {
        Err(AppError::new(
            seshreel_core::ErrorModule::Youtube,
            "yt_unavailable",
            "Serviço YouTube não conectado",
            "Reinicie o SeshReel.",
        ))
    }
    async fn start_youtube_auth(&self) -> Result<YoutubeAuthStatus, AppError> {
        Err(AppError::new(
            seshreel_core::ErrorModule::Youtube,
            "yt_unavailable",
            "Serviço YouTube não conectado",
            "Reinicie o SeshReel.",
        ))
    }
    async fn disconnect_youtube(&self) -> Result<(), AppError> {
        Ok(())
    }
    async fn test_obs_recording(&self) -> Result<TestRecordingResult, AppError> {
        Err(AppError::obs(
            "obs_test_unavailable",
            "Serviço de teste de gravação não conectado",
            "Reinicie o SeshReel.",
        ))
    }
    async fn scan_recoverable_recordings(&self) -> Result<Vec<RecoverableRecording>, AppError> {
        Ok(Vec::new())
    }
    async fn open_recoverable_file(&self, _file_path: PathBuf) -> Result<(), AppError> {
        Ok(())
    }
    async fn delete_recoverable_file(&self, _file_path: PathBuf) -> Result<(), AppError> {
        Ok(())
    }
    async fn merge_recoverable_recordings(
        &self,
        _file_paths: Vec<PathBuf>,
        _game_id: Option<i64>,
        _delete_originals: bool,
    ) -> Result<String, AppError> {
        Err(AppError::system(
            "merge_unavailable",
            "Serviço de união de vídeos não conectado",
            "Reinicie o SeshReel.",
        ))
    }
    async fn episode_progress_map(&self) -> HashMap<String, EpisodeLiveProgress> {
        HashMap::new()
    }
    async fn start_episode_now(
        &self,
        _episode_id: &str,
        _editing_preset: Option<EditingPreset>,
        _user_context: Option<String>,
    ) -> Result<(), AppError> {
        Ok(())
    }
    async fn snooze_episode(&self, _episode_id: &str, _extra_secs: u64) -> Result<(), AppError> {
        Ok(())
    }
    async fn skip_episode_edit(&self, _episode_id: &str) -> Result<(), AppError> {
        Ok(())
    }
    async fn toggle_episode_pause(&self, _episode_id: &str) -> Result<bool, AppError> {
        Ok(false)
    }
    async fn discard_episode(
        &self,
        _episode_id: &str,
        _delete_file: bool,
    ) -> Result<(), AppError> {
        Ok(())
    }
    async fn open_episode_file(&self, _episode_id: &str, _kind: &str) -> Result<(), AppError> {
        Ok(())
    }
}

#[derive(Clone)]
pub struct WebState {
    pub db: Database,
    pub secrets: Arc<dyn SecretStore>,
    pub logs: LogHandle,
    pub coordinator: Arc<dyn CoordinatorHandle>,
    pub logs_dir: PathBuf,
    pub focus_tx: Option<tokio::sync::mpsc::UnboundedSender<()>>,
}

pub fn app_error_response(err: AppError) -> Response {
    let status = match err.code.as_str() {
        "game_not_found" => StatusCode::NOT_FOUND,
        "game_name_empty" | "config_parse_failed" => StatusCode::BAD_REQUEST,
        "obs_ws_unreachable" | "obs_not_connected" => StatusCode::BAD_GATEWAY,
        _ => StatusCode::INTERNAL_SERVER_ERROR,
    };
    (status, Json(err.to_payload())).into_response()
}
