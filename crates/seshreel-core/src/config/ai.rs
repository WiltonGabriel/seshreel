use crate::prompts::DEFAULT_SYSTEM_PROMPT;
use serde::{Deserialize, Serialize};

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
    #[serde(default)]
    pub daily_token_limit: u64,
    #[serde(default)]
    pub daily_request_limit: u32,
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
            daily_token_limit: 0,
            daily_request_limit: 0,
            system_prompt: DEFAULT_SYSTEM_PROMPT.to_string(),
        }
    }
}
