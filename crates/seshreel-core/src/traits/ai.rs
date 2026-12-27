use crate::domain::EpisodeMemory;
use crate::error::AppError;
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiGenerateRequest {
    pub system_prompt: String,
    pub game_name: String,
    pub episode_number: i64,
    pub duration_secs: u64,
    pub custom_prompt: Option<String>,
    pub recent_memory: Vec<EpisodeMemory>,
    pub frame_paths: Vec<PathBuf>,
    pub frame_labels: Vec<String>,
    #[serde(default)]
    pub audio_path: Option<PathBuf>,
    #[serde(default)]
    pub user_context: Option<String>,
    #[serde(default)]
    pub is_short: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiChapter {
    pub timestamp: String,
    pub title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiGenerateResponse {
    pub title: String,
    pub description: String,
    pub chapters: Vec<AiChapter>,
    pub tags: Vec<String>,
    pub memory_summary: String,
    pub thumbnail_frame_index: usize,
    #[serde(default)]
    pub thumbnail_headline: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AiEditSegment {
    pub start_secs: f64,
    pub end_secs: f64,
    #[serde(default)]
    pub reason: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AiUsageMetrics {
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub total_tokens: u64,
    pub is_estimated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AiEditPlan {
    #[serde(default)]
    pub keep_segments: Vec<AiEditSegment>,
    #[serde(default)]
    pub lower_third_title: Option<String>,
    #[serde(default)]
    pub lower_third_subtitle: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub skip_recommended: bool,
    #[serde(default)]
    pub skip_reason: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiEditPlanRequest {
    pub system_prompt: String,
    pub duration_secs: f64,
    pub silences: Vec<(f64, f64)>,
    #[serde(default)]
    pub freezes: Vec<(f64, f64)>,
    #[serde(default)]
    pub user_context: Option<String>,
    #[serde(default)]
    pub is_short: bool,
    #[serde(default)]
    pub audio_path: Option<PathBuf>,
    #[serde(default)]
    pub frame_paths: Vec<PathBuf>,
    #[serde(default)]
    pub frame_labels: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiTestResult {
    pub provider: String,
    pub model: String,
    pub latency_ms: u64,
    pub reply_preview: String,
}

#[async_trait]
pub trait AiProvider: Send + Sync {
    fn name(&self) -> &str;
    async fn generate_metadata(&self, req: AiGenerateRequest) -> Result<AiGenerateResponse, AppError>;
    async fn test_connection(&self) -> Result<AiTestResult, AppError>;
}
