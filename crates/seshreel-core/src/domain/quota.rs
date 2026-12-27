use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiProviderUsageBreakdown {
    pub provider: String,
    pub model: String,
    pub requests_today: u32,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub total_tokens: u64,
    pub has_estimated: bool,
    pub quota_errors_today: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiQuotaSummary {
    pub usage_date: String,
    pub active_provider: String,
    pub active_model: String,
    pub requests_today: u32,
    pub input_tokens_today: u64,
    pub output_tokens_today: u64,
    pub total_tokens_today: u64,
    pub total_tokens_all_time: u64,
    pub has_estimated_tokens: bool,
    pub daily_token_limit: u64,
    pub daily_request_limit: u32,
    pub quota_exhausted: bool,
    pub quota_errors_today: u32,
    pub last_quota_error: Option<String>,
    pub last_quota_error_at: Option<String>,
    #[serde(default)]
    pub by_provider: Vec<AiProviderUsageBreakdown>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyQuotaSummary {
    pub quota_date: String,
    pub units_used: u32,
    pub daily_limit: u32,
    pub uploads_today: u32,
    pub remaining_units: u32,
    #[serde(default)]
    pub ai: Option<AiQuotaSummary>,
}
