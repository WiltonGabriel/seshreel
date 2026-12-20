use serde::{Deserialize, Serialize};

fn default_true() -> bool {
    true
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
    #[serde(default = "default_true")]
    pub launch_at_login: bool,
    #[serde(default)]
    pub auto_exit_after_session: bool,
}

impl Default for UiConfig {
    fn default() -> Self {
        Self {
            theme: ThemePreference::System,
            language: LanguagePreference::Auto,
            wizard_completed: false,
            minimize_to_tray: true,
            start_minimized: false,
            launch_at_login: true,
            auto_exit_after_session: false,
        }
    }
}
