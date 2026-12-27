pub mod ai;
pub mod destination;
pub mod obs;
pub mod rules;
pub mod studio;
pub mod ui;

pub use ai::{AiConfig, AiProviderKind, CliPreset};
pub use destination::{DestinationConfig, DestinationMode, FolderLayout, YoutubePrivacy};
pub use obs::ObsConfig;
pub use rules::{AfkRecordingAction, PostRecordEditMode, RecordingRulesConfig, StorageLimitAction};
pub use studio::{EditingConfig, EditingPreset, ThumbnailConfig, ThumbnailStyle, VideoFormatOverride};
pub use ui::{LanguagePreference, NotificationConfig, ThemePreference, UiConfig};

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
        assert!(cfg.ui.launch_at_login);
        assert!(!cfg.ui.auto_exit_after_session);
        assert!(cfg.rules.recording_enabled);
        assert_eq!(cfg.rules.disk_guard_min_gb, 15);
        assert_eq!(cfg.rules.max_app_storage_gb, 100);
        assert_eq!(
            cfg.rules.max_app_storage_action,
            StorageLimitAction::CleanupUploaded
        );
        assert_eq!(cfg.rules.retention_days_after_upload, 14);
        assert_eq!(cfg.rules.split_interval_mins, 60);
        assert_eq!(cfg.rules.start_delay_secs, 10);
        assert_eq!(cfg.destination.mode, DestinationMode::Local);
        assert_eq!(cfg.ai.frame_count, 12);
        assert_eq!(cfg.editing.preset, EditingPreset::Basic);
        assert!(!cfg.editing.trim_silence_edges);
        assert!(!cfg.editing.normalize_audio);
        assert!(cfg.editing.cut_afk_freeze);
        assert_eq!(cfg.editing.afk_min_secs, 60);
        assert!(cfg.editing.show_afk_trim_summary);
        assert!(cfg.rules.afk_guard_enabled);
        assert_eq!(cfg.rules.afk_guard_mins, 15);
        assert_eq!(cfg.rules.afk_guard_action, AfkRecordingAction::Notify);
        assert!(cfg.rules.long_recording_reminder_enabled);
        assert_eq!(cfg.rules.long_recording_reminder_mins, 90);
    }

    #[test]
    fn auto_exit_after_session_round_trips() {
        let mut cfg = AppConfig::default();
        cfg.ui.auto_exit_after_session = true;
        let json = serde_json::to_string(&cfg).expect("serialize");
        let parsed: AppConfig = serde_json::from_str(&json).expect("deserialize");
        assert!(parsed.ui.auto_exit_after_session);
    }

    #[test]
    fn recording_enabled_round_trips_and_defaults_true() {
        let mut cfg = AppConfig::default();
        assert!(cfg.rules.recording_enabled);
        cfg.rules.recording_enabled = false;
        let json = serde_json::to_string(&cfg).expect("serialize");
        let parsed: AppConfig = serde_json::from_str(&json).expect("deserialize");
        assert!(!parsed.rules.recording_enabled);

        let missing: AppConfig = serde_json::from_str(r#"{"rules":{}}"#).expect("deserialize");
        assert!(missing.rules.recording_enabled);
    }
}
