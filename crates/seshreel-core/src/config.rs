pub use crate::prompts::{
    DEFAULT_CREATOR_SYSTEM_PROMPT_EN, DEFAULT_CREATOR_SYSTEM_PROMPT_PT,
    DEFAULT_EDIT_SYSTEM_PROMPT_EN, DEFAULT_EDIT_SYSTEM_PROMPT_PT, DEFAULT_SYSTEM_PROMPT,
    DEFAULT_SYSTEM_PROMPT_EN, DEFAULT_THUMBNAIL_SYSTEM_PROMPT_EN,
    DEFAULT_THUMBNAIL_SYSTEM_PROMPT_PT,
};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AppMode {
    #[default]
    Obs,
    Creator,
    Both,
}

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
#[serde(rename_all = "snake_case")]
pub enum StorageLimitAction {
    #[default]
    Warn,
    Pause,
    CleanupUploaded,
}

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
    #[default]
    None,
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

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct AppConfig {
    pub mode: AppMode,
    pub server: ServerConfig,
    pub obs: ObsConfig,
    pub rules: RecordingRulesConfig,
    pub destination: DestinationConfig,
    pub ai: AiConfig,
    pub editing: EditingConfig,
    pub thumbnail: ThumbnailConfig,
    pub notifications: NotificationConfig,
    pub ui: UiConfig,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerConfig {
    pub host: String,
    pub port: u16,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_string(),
            port: 48765,
        }
    }
}

/// Removed duplicate constants — now sourced from `crate::prompts`.

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ObsConfig {
    pub host: String,
    pub port: u16,
    pub auto_launch: bool,
    pub auto_close: bool,
    pub executable_path: Option<String>,
    pub launch_args: Vec<String>,
    pub respect_manual_recording: bool,
    pub capture_scene: Option<String>,
    pub auto_switch_scene: bool,
    pub capture_mode: String,
    pub auto_fit_canvas: bool,
    pub audio_mode: String,
    pub record_microphone: bool,
    pub microphone_device: Option<String>,
}

impl Default for ObsConfig {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_string(),
            port: 4455,
            auto_launch: true,
            auto_close: true,
            executable_path: None,
            launch_args: vec!["--minimize-to-tray".to_string()],
            respect_manual_recording: true,
            capture_scene: Some("SeshReel".to_string()),
            auto_switch_scene: true,
            capture_mode: "auto".to_string(),
            auto_fit_canvas: true,
            audio_mode: "game_only".to_string(),
            record_microphone: false,
            microphone_device: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RecordingRulesConfig {
    pub split_interval_mins: u32,
    pub short_tail_merge_mins: u32,
    pub min_session_discard_secs: u32,
    pub disk_guard_min_gb: u64,
    pub max_app_storage_gb: u64,
    pub max_app_storage_action: StorageLimitAction,
    pub retention_days_after_upload: u32,
    pub inbox_dir: Option<String>,
    pub delete_local_after_upload: bool,
    pub review_before_publish: bool,
    pub watcher_poll_secs: u64,
    pub watcher_exit_debounce_secs: u64,
    pub smart_pause_on_game: bool,
    pub smart_pause_fullscreen: bool,
    pub smart_pause_cpu_threshold: u8,
    pub upload_bandwidth_limit_mbps: u32,
}

impl Default for RecordingRulesConfig {
    fn default() -> Self {
        Self {
            split_interval_mins: 60,
            short_tail_merge_mins: 15,
            min_session_discard_secs: 120,
            disk_guard_min_gb: 10,
            max_app_storage_gb: 0,
            max_app_storage_action: StorageLimitAction::Warn,
            retention_days_after_upload: 0,
            inbox_dir: None,
            delete_local_after_upload: false,
            review_before_publish: false,
            watcher_poll_secs: 2,
            watcher_exit_debounce_secs: 5,
            smart_pause_on_game: true,
            smart_pause_fullscreen: true,
            smart_pause_cpu_threshold: 85,
            upload_bandwidth_limit_mbps: 0,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct DestinationConfig {
    pub mode: DestinationMode,
    pub local_output_dir: Option<String>,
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
            // Reserve ~1 upload (1600 units) below Google's 10,000/day default so quota always has margin.
            youtube_daily_quota_limit: 8_400,
            youtube_auto_playlist: true,
            youtube_privacy: YoutubePrivacy::Private,
            local_filename_template: "{ep:02} - {title}".to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum AiProviderKind {
    #[default]
    Cli,
    Api,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum CliPreset {
    #[default]
    Agy,
    Claude,
    Codex,
    Custom,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AiConfig {
    pub provider: AiProviderKind,
    pub cli_preset: CliPreset,
    pub cli_command: String,
    pub cli_timeout_secs: u64,
    pub api_provider_preset: String,
    pub api_base_url: String,
    pub api_model: String,
    pub frame_count: u32,
    pub memory_episodes_count: u32,
    pub analyze_audio: bool,
    pub thumbnail_enhance: bool,
    pub thumbnail_badge: bool,
    pub system_prompt: String,
}

impl Default for AiConfig {
    fn default() -> Self {
        Self {
            provider: AiProviderKind::Cli,
            cli_preset: CliPreset::Agy,
            cli_command: "agy -p".to_string(),
            cli_timeout_secs: 90,
            api_provider_preset: "gemini".to_string(),
            api_base_url: "https://generativelanguage.googleapis.com".to_string(),
            api_model: "gemini-2.5-flash".to_string(),
            frame_count: 12,
            memory_episodes_count: 5,
            analyze_audio: false,
            thumbnail_enhance: true,
            thumbnail_badge: false,
            system_prompt: DEFAULT_SYSTEM_PROMPT.to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct EditingConfig {
    pub preset: EditingPreset,
    pub trim_silence_edges: bool,
    pub cut_middle_pauses: bool,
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
            preset: EditingPreset::None,
            trim_silence_edges: true,
            cut_middle_pauses: false,
            silence_noise_db: -35,
            min_silence_secs: 1.2,
            normalize_audio: true,
            denoise_audio: false,
            intro_path: None,
            outro_path: None,
            watermark_path: None,
            lower_third_enabled: false,
            lower_third_name: String::new(),
            lower_third_role: String::new(),
            lower_third_accent_hex: "#1E3A8A".to_string(),
            lower_third_duration_secs: 6,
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

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct NotificationConfig {
    pub desktop_enabled: bool,
    pub webhook_enabled: bool,
    pub webhook_kind: String,
}

impl Default for NotificationConfig {
    fn default() -> Self {
        Self {
            desktop_enabled: true,
            webhook_enabled: false,
            webhook_kind: "discord".to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum ThemePreference {
    Light,
    Dark,
    #[default]
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum LanguagePreference {
    #[default]
    #[serde(rename = "auto")]
    Auto,
    #[serde(rename = "pt-BR")]
    PtBr,
    #[serde(rename = "en")]
    En,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct UiConfig {
    pub theme: ThemePreference,
    pub language: LanguagePreference,
    pub wizard_completed: bool,
    pub minimize_to_tray: bool,
    pub start_minimized: bool,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            theme: ThemePreference::System,
            language: LanguagePreference::Auto,
            wizard_completed: false,
            minimize_to_tray: true,
            start_minimized: false,
        }
    }
}

/// Sanitized configuration view guaranteed free of any secret values.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SanitizedConfig {
    pub config: AppConfig,
    pub secrets_configured: Vec<String>,
}

impl AppConfig {
    pub fn sanitized(&self, configured_secret_keys: Vec<String>) -> SanitizedConfig {
        SanitizedConfig {
            config: self.clone(),
            secrets_configured: configured_secret_keys,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_safe_and_non_invasive() {
        let cfg = AppConfig::default();
        assert_eq!(cfg.server.host, "127.0.0.1");
        assert_eq!(cfg.server.port, 48765);
        assert!(cfg.obs.respect_manual_recording);
        assert_eq!(cfg.rules.disk_guard_min_gb, 10);
        assert_eq!(cfg.rules.split_interval_mins, 60);
        assert_eq!(cfg.destination.mode, DestinationMode::Local);
        assert_eq!(cfg.ai.frame_count, 12);
    }
}
