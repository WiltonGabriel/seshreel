use crate::prompts::{DEFAULT_EDIT_SYSTEM_PROMPT_PT, DEFAULT_THUMBNAIL_SYSTEM_PROMPT_PT};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum VideoFormatOverride {
    #[default]
    Auto,
    Short,
    Long,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum EditingPreset {
    None,
    #[default]
    Basic,
    Polished,
    AiDirected,
}

impl EditingPreset {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Basic => "basic",
            Self::Polished => "polished",
            Self::AiDirected => "ai_directed",
        }
    }

    pub fn from_db(s: &str) -> Option<Self> {
        match s {
            "none" => Some(Self::None),
            "basic" => Some(Self::Basic),
            "polished" => Some(Self::Polished),
            "ai_directed" => Some(Self::AiDirected),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum ThumbnailStyle {
    #[default]
    Clean,
    Episode,
    Editorial,
    AiGenerated,
}

impl ThumbnailStyle {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Clean => "clean",
            Self::Episode => "episode",
            Self::Editorial => "editorial",
            Self::AiGenerated => "ai_generated",
        }
    }

    pub fn from_db(s: &str) -> Option<Self> {
        match s {
            "clean" => Some(Self::Clean),
            "episode" => Some(Self::Episode),
            "editorial" => Some(Self::Editorial),
            "ai_generated" => Some(Self::AiGenerated),
            _ => None,
        }
    }
}

fn default_afk_min_secs() -> u32 {
    60
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct EditingConfig {
    pub preset: EditingPreset,
    #[serde(default)]
    pub game_editing_preset: Option<EditingPreset>,
    pub trim_silence_edges: bool,
    pub cut_middle_pauses: bool,
    #[serde(default = "default_true")]
    pub cut_afk_freeze: bool,
    #[serde(default = "default_afk_min_secs")]
    pub afk_min_secs: u32,
    #[serde(default = "default_true")]
    pub show_afk_trim_summary: bool,
    #[serde(default = "default_true")]
    pub use_hw_accel: bool,
    #[serde(default)]
    pub max_cpu_threads: u32,
    pub silence_noise_db: i32,
    pub min_silence_secs: f32,
    pub normalize_audio: bool,
    pub denoise_audio: bool,
    pub intro_path: Option<String>,
    pub outro_path: Option<String>,
    pub watermark_path: Option<String>,
    pub lower_third_enabled: bool,
    pub lower_third_name: String,
    pub lower_third_role: String,
    pub lower_third_accent_hex: String,
    pub lower_third_duration_secs: u32,
    #[serde(default)]
    pub subtitles_enabled: bool,
    pub auto_detect_shorts: bool,
    pub short_max_duration_secs: u32,
    pub short_require_vertical: bool,
    pub short_auto_hashtag: bool,
    pub short_editing_preset: Option<EditingPreset>,
    pub short_thumbnail_style: Option<ThumbnailStyle>,
    pub edit_system_prompt: String,
}

impl Default for EditingConfig {
    fn default() -> Self {
        Self {
            preset: EditingPreset::Basic,
            game_editing_preset: None,
            trim_silence_edges: false,
            cut_middle_pauses: false,
            cut_afk_freeze: true,
            afk_min_secs: 60,
            show_afk_trim_summary: true,
            use_hw_accel: true,
            max_cpu_threads: 0,
            silence_noise_db: -35,
            min_silence_secs: 1.2,
            normalize_audio: false,
            denoise_audio: false,
            intro_path: None,
            outro_path: None,
            watermark_path: None,
            lower_third_enabled: false,
            lower_third_name: String::new(),
            lower_third_role: String::new(),
            lower_third_accent_hex: "#1E3A8A".to_string(),
            lower_third_duration_secs: 6,
            subtitles_enabled: false,
            auto_detect_shorts: true,
            short_max_duration_secs: 180,
            short_require_vertical: true,
            short_auto_hashtag: true,
            short_editing_preset: None,
            short_thumbnail_style: None,
            edit_system_prompt: DEFAULT_EDIT_SYSTEM_PROMPT_PT.to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ThumbnailConfig {
    pub style: ThumbnailStyle,
    pub enhance: bool,
    pub accent_color: String,
    pub bg_color: String,
    pub text_color: String,
    pub badge_position: String,
    pub logo_path: Option<String>,
    pub editorial_sublabel: String,
    pub ai_image_model: String,
    pub thumbnail_system_prompt: String,
}

impl Default for ThumbnailConfig {
    fn default() -> Self {
        Self {
            style: ThumbnailStyle::Clean,
            enhance: true,
            accent_color: "#1E3A8A".to_string(),
            bg_color: "#0F172A".to_string(),
            text_color: "#F8FAFC".to_string(),
            badge_position: "bottom_right".to_string(),
            logo_path: None,
            editorial_sublabel: String::new(),
            ai_image_model: "gemini-2.5-flash-image".to_string(),
            thumbnail_system_prompt: DEFAULT_THUMBNAIL_SYSTEM_PROMPT_PT.to_string(),
        }
    }
}
