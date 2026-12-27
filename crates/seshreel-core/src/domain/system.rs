use crate::domain::TriggerMode;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiskStatus {
    pub path: String,
    pub free_bytes: u64,
    pub total_bytes: u64,
    pub free_gb: f64,
    pub min_guard_gb: u64,
    pub is_low: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct AppStorageStatus {
    pub path: String,
    pub used_bytes: u64,
    pub used_gb: f64,
    pub max_gb: u64,
    pub usage_pct: f64,
    pub warning: bool,
    pub exceeded: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct YoutubeAuthStatus {
    pub configured: bool,
    pub connected: bool,
    pub channel_title: Option<String>,
    pub account_email: Option<String>,
    pub redirect_uri: Option<String>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinalizingStatus {
    pub session_id: String,
    pub game_id: i64,
    pub game_name: String,
    pub stage: String, // "flushing_obs" | "probing" | "merging" | "queueing"
    pub detail: String,
    pub segment_count: usize,
    #[serde(default)]
    pub percent: Option<f32>,
    #[serde(default)]
    pub speed: Option<String>,
    pub output_size_bytes: u64,
    pub total_source_bytes: u64,
    pub started_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveRecordingStatus {
    pub active: bool,
    #[serde(default = "default_true")]
    pub recording_enabled: bool,
    pub session_id: Option<String>,
    pub game_id: Option<i64>,
    pub game_name: Option<String>,
    pub episode_number: Option<i64>,
    pub trigger_mode: Option<TriggerMode>,
    pub started_at: Option<String>,
    pub elapsed_secs: u64,
    pub next_split_in_secs: Option<u64>,
    pub current_file: Option<String>,
    pub split_supported: bool,
    pub obs_connected: bool,
    #[serde(default)]
    pub pending_start_in_secs: Option<u64>,
    #[serde(default)]
    pub pending_game_name: Option<String>,
    #[serde(default)]
    pub finalizing: Option<FinalizingStatus>,
}

impl Default for LiveRecordingStatus {
    fn default() -> Self {
        Self {
            active: false,
            recording_enabled: true,
            session_id: None,
            game_id: None,
            game_name: None,
            episode_number: None,
            trigger_mode: None,
            started_at: None,
            elapsed_secs: 0,
            next_split_in_secs: None,
            current_file: None,
            split_supported: true,
            obs_connected: false,
            pending_start_in_secs: None,
            pending_game_name: None,
            finalizing: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunningProcessCandidate {
    pub pid: u32,
    pub name: String,
    pub executable: String,
    pub cmdline_hint: Option<String>,
    pub is_proton_or_wine: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemDiagnosticsInfo {
    pub version: String,
    pub os: String,
    pub arch: String,
    pub data_dir: String,
    pub logs_dir: String,
    pub ffmpeg_available: bool,
    pub ffprobe_available: bool,
    #[serde(default)]
    pub obs_encoder_hint: Option<String>,
    #[serde(default)]
    pub obs_pipewire_hint: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct EpisodeLiveProgress {
    pub episode_id: String,
    pub stage: String,
    pub percent: f32,
    pub speed: Option<String>,
    pub fps: Option<f32>,
    pub eta_secs: Option<u64>,
    pub encoder: Option<String>,
    pub output_size_bytes: u64,
    pub paused_by_user: bool,
    pub paused_by_game: bool,
    pub wait_remaining_secs: Option<u64>,
    pub awaiting_confirmation: bool,
    #[serde(default)]
    pub logs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TestRecordingResult {
    pub ok: bool,
    pub width: u32,
    pub height: u32,
    pub duration_secs: f64,
    pub is_black_screen: bool,
    pub has_audio_stream: bool,
    pub max_volume_db: Option<f64>,
    pub audio_silent: bool,
    pub obs_audio_attached: bool,
    pub summary: String,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecoverableRecording {
    pub file_path: String,
    pub file_name: String,
    pub size_bytes: u64,
    pub modified_at: String,
    pub suggested_game_id: Option<i64>,
    pub suggested_game_name: Option<String>,
    #[serde(default)]
    pub duration_secs: Option<f64>,
    #[serde(default)]
    pub merge_group_id: Option<String>,
    #[serde(default)]
    pub merge_reason: Option<String>,
}
