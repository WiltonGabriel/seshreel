use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyQuotaSummary {
    pub quota_date: String,
    pub units_used: u32,
    pub daily_limit: u32,
    pub uploads_today: u32,
    pub remaining_units: u32,
}
