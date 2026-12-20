use crate::config::{DestinationMode, EditingPreset, ThumbnailStyle, YoutubePrivacy};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum AppKind {
    #[default]
    Game,
    App,
}

impl AppKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Game => "game",
            Self::App => "app",
        }
    }

    pub fn from_db(raw: &str) -> Self {
        match raw {
            "app" => Self::App,
            _ => Self::Game,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Game {
    pub id: i64,
    pub name: String,
    pub slug: String,
    #[serde(default)]
    pub app_kind: AppKind,
    pub executables: Vec<String>,
    pub match_cmdline: bool,
    pub enabled: bool,
    pub destination_override: Option<DestinationMode>,
    pub youtube_playlist_id: Option<String>,
    #[serde(default = "default_true")]
    pub auto_playlist: bool,
    pub next_episode_number: i64,
    pub custom_ai_prompt: Option<String>,
    pub local_folder_name: Option<String>,
    #[serde(default)]
    pub editing_preset_override: Option<EditingPreset>,
    #[serde(default)]
    pub thumbnail_style_override: Option<ThumbnailStyle>,
    #[serde(default)]
    pub youtube_privacy_override: Option<YoutubePrivacy>,
    #[serde(default)]
    pub start_delay_secs_override: Option<u32>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameInput {
    pub name: String,
    #[serde(default)]
    pub app_kind: AppKind,
    #[serde(default)]
    pub executables: Vec<String>,
    #[serde(default = "default_true")]
    pub match_cmdline: bool,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub destination_override: Option<DestinationMode>,
    #[serde(default = "default_true")]
    pub auto_playlist: bool,
    #[serde(default = "default_episode_one")]
    pub next_episode_number: i64,
    #[serde(default)]
    pub custom_ai_prompt: Option<String>,
    #[serde(default)]
    pub local_folder_name: Option<String>,
    #[serde(default)]
    pub editing_preset_override: Option<EditingPreset>,
    #[serde(default)]
    pub thumbnail_style_override: Option<ThumbnailStyle>,
    #[serde(default)]
    pub youtube_privacy_override: Option<YoutubePrivacy>,
    #[serde(default)]
    pub start_delay_secs_override: Option<u32>,
}

fn default_true() -> bool {
    true
}

fn default_episode_one() -> i64 {
    1
}
