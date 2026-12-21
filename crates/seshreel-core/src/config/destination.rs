use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum YoutubePrivacy {
    #[default]
    Private,
    Unlisted,
    Public,
}

impl YoutubePrivacy {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Private => "private",
            Self::Unlisted => "unlisted",
            Self::Public => "public",
        }
    }

    pub fn from_db(s: &str) -> Option<Self> {
        match s {
            "private" => Some(Self::Private),
            "unlisted" => Some(Self::Unlisted),
            "public" => Some(Self::Public),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DestinationMode {
    #[default]
    Local,
    Youtube,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum FolderLayout {
    #[default]
    AppRoot,
    ByGame,
    ByGameDate,
    ByDate,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DestinationConfig {
    pub mode: DestinationMode,
    pub local_output_dir: Option<String>,
    #[serde(default)]
    pub folder_layout: FolderLayout,
    pub youtube_daily_quota_limit: u32,
    pub youtube_auto_playlist: bool,
    pub youtube_privacy: YoutubePrivacy,
    pub local_filename_template: String,
}

impl Default for DestinationConfig {
    fn default() -> Self {
        Self {
            mode: DestinationMode::Local,
            local_output_dir: None,
            folder_layout: FolderLayout::AppRoot,
            // Reserve ~1 upload (1600 units) below Google's 10,000/day default so quota always has margin.
            youtube_daily_quota_limit: 8_400,
            youtube_auto_playlist: true,
            youtube_privacy: YoutubePrivacy::Private,
            local_filename_template: "{ep:02} - {title}".to_string(),
        }
    }
}
