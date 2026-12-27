use crate::config::{DestinationMode, VideoFormatOverride, YoutubePrivacy};
use serde::{Deserialize, Serialize};

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UploadProcessingMode {
    #[default]
    Raw,
    Ready,
    EditOnly,
}

impl UploadProcessingMode {
    pub fn from_str_lossy(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "ready" => Self::Ready,
            "edit_only" => Self::EditOnly,
            _ => Self::Raw,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EpisodeProcessingOverrides {
    #[serde(default)]
    pub upload_mode: UploadProcessingMode,
    #[serde(default = "default_true")]
    pub use_ai: bool,
    #[serde(default)]
    pub custom_title: Option<String>,
    #[serde(default)]
    pub custom_thumbnail_path: Option<String>,
    #[serde(default)]
    pub skip_thumbnail: bool,
    #[serde(default)]
    pub privacy_override: Option<YoutubePrivacy>,
    #[serde(default)]
    pub review_before_publish: Option<bool>,
    #[serde(default)]
    pub editing_preset_override: Option<crate::config::EditingPreset>,
    #[serde(default)]
    pub merged_parts_count: Option<u32>,
    #[serde(default)]
    pub afk_cuts_count: Option<u32>,
    #[serde(default)]
    pub afk_removed_secs: Option<u64>,
}

impl Default for EpisodeProcessingOverrides {
    fn default() -> Self {
        Self {
            upload_mode: UploadProcessingMode::Raw,
            use_ai: true,
            custom_title: None,
            custom_thumbnail_path: None,
            skip_thumbnail: false,
            privacy_override: None,
            review_before_publish: None,
            editing_preset_override: None,
            merged_parts_count: None,
            afk_cuts_count: None,
            afk_removed_secs: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportVideoOptions {
    #[serde(default)]
    pub game_id: Option<i64>,
    #[serde(default)]
    pub user_context: Option<String>,
    #[serde(default)]
    pub video_format: VideoFormatOverride,
    #[serde(default)]
    pub copy_into_imports: bool,
    #[serde(default)]
    pub upload_mode: UploadProcessingMode,
    #[serde(default = "default_true")]
    pub use_ai: bool,
    #[serde(default)]
    pub custom_title: Option<String>,
    #[serde(default)]
    pub custom_thumbnail_path: Option<String>,
    #[serde(default)]
    pub skip_thumbnail: bool,
    #[serde(default)]
    pub privacy_override: Option<YoutubePrivacy>,
    #[serde(default)]
    pub review_before_publish: Option<bool>,
}

impl Default for ImportVideoOptions {
    fn default() -> Self {
        Self {
            game_id: None,
            user_context: None,
            video_format: VideoFormatOverride::Auto,
            copy_into_imports: false,
            upload_mode: UploadProcessingMode::Raw,
            use_ai: true,
            custom_title: None,
            custom_thumbnail_path: None,
            skip_thumbnail: false,
            privacy_override: None,
            review_before_publish: None,
        }
    }
}

impl ImportVideoOptions {
    pub fn to_processing_overrides(&self) -> EpisodeProcessingOverrides {
        EpisodeProcessingOverrides {
            upload_mode: self.upload_mode,
            use_ai: self.use_ai,
            custom_title: self
                .custom_title
                .as_ref()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
            custom_thumbnail_path: self
                .custom_thumbnail_path
                .as_ref()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
            skip_thumbnail: self.skip_thumbnail,
            privacy_override: self.privacy_override,
            review_before_publish: self.review_before_publish,
            editing_preset_override: None,
            merged_parts_count: None,
            afk_cuts_count: None,
            afk_removed_secs: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum EpisodeState {
    Recording,
    Processing,
    Uploading,
    Done,
    Failed,
}

impl EpisodeState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Recording => "recording",
            Self::Processing => "processing",
            Self::Uploading => "uploading",
            Self::Done => "done",
            Self::Failed => "failed",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "processing" => Self::Processing,
            "uploading" => Self::Uploading,
            "done" => Self::Done,
            "failed" => Self::Failed,
            _ => Self::Recording,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Episode {
    pub id: String,
    pub session_id: String,
    pub game_id: i64,
    pub game_name: Option<String>,
    pub episode_number: i64,
    pub state: EpisodeState,
    pub substate: Option<String>,
    pub source_file_path: String,
    pub final_file_path: Option<String>,
    pub duration_secs: i64,
    pub file_size_bytes: i64,
    pub title: Option<String>,
    pub description: Option<String>,
    pub memory_summary: Option<String>,
    pub thumbnail_path: Option<String>,
    pub destination: DestinationMode,
    pub youtube_video_id: Option<String>,
    pub youtube_bytes_uploaded: i64,
    pub local_file_deleted: bool,
    pub retry_count: i64,
    pub error_module: Option<String>,
    pub error_code: Option<String>,
    pub error_message: Option<String>,
    pub error_action: Option<String>,
    #[serde(default)]
    pub user_context: Option<String>,
    #[serde(default)]
    pub is_short: bool,
    #[serde(default)]
    pub thumbnail_headline: Option<String>,
    #[serde(default)]
    pub processing_overrides: Option<EpisodeProcessingOverrides>,
    pub recorded_at: String,
    pub completed_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EpisodeMemory {
    pub episode_number: i64,
    pub title: String,
    pub memory_summary: String,
}
