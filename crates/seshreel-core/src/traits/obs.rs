use crate::error::AppError;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObsConnectionInfo {
    pub obs_version: String,
    pub websocket_version: String,
    pub is_recording: bool,
    pub split_supported: bool,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioDeviceInfo {
    pub id: String,
    pub label: String,
    pub is_default: bool,
    #[serde(default)]
    pub is_obs_current: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ObsSceneSetupResult {
    pub scene_name: String,
    pub source_name: String,
    pub capture_kind: String,
    pub created_scene: bool,
    pub created_source: bool,
    #[serde(default)]
    pub canvas_fitted: bool,
    #[serde(default)]
    pub audio_configured: bool,
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ObsEvent {
    RecordingStarted { output_path: Option<String> },
    RecordingStopped { output_path: Option<String> },
    RecordFileChanged { new_output_path: String },
    Disconnected,
}

#[async_trait]
pub trait ObsController: Send + Sync {
    async fn is_connected(&self) -> bool;
    async fn connect(&self) -> Result<ObsConnectionInfo, AppError>;
    async fn disconnect(&self) -> Result<(), AppError>;
    async fn is_recording(&self) -> Result<bool, AppError>;
    async fn start_record(&self) -> Result<(), AppError>;
    async fn start_record_for_game(
        &self,
        _game_name: &str,
        _executables: &[String],
    ) -> Result<(), AppError> {
        self.start_record().await
    }
    async fn split_record_file(&self) -> Result<(), AppError>;
    async fn stop_record(&self) -> Result<Option<String>, AppError>;
    async fn record_directory(&self) -> Result<Option<String>, AppError> {
        Ok(None)
    }
    async fn set_record_directory(&self, _dir: &str) -> Result<(), AppError> {
        Ok(())
    }
}
