use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TriggerMode {
    Watcher,
    CliWrapper,
    Manual,
}

impl TriggerMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Watcher => "watcher",
            Self::CliWrapper => "cli_wrapper",
            Self::Manual => "manual",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "cli_wrapper" => Self::CliWrapper,
            "manual" => Self::Manual,
            _ => Self::Watcher,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SessionState {
    Recording,
    Processing,
    Done,
    Discarded,
    Failed,
}

impl SessionState {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Recording => "recording",
            Self::Processing => "processing",
            Self::Done => "done",
            Self::Discarded => "discarded",
            Self::Failed => "failed",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "processing" => Self::Processing,
            "done" => Self::Done,
            "discarded" => Self::Discarded,
            "failed" => Self::Failed,
            _ => Self::Recording,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Session {
    pub id: String,
    pub game_id: i64,
    pub trigger_mode: TriggerMode,
    pub state: SessionState,
    pub obs_launched_by_us: bool,
    pub started_at: String,
    pub ended_at: Option<String>,
    pub total_duration_secs: i64,
    pub error_module: Option<String>,
    pub error_code: Option<String>,
    pub error_message: Option<String>,
    pub error_action: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SegmentStatus {
    Recording,
    Recorded,
    Merged,
    Discarded,
    Missing,
}

impl SegmentStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Recording => "recording",
            Self::Recorded => "recorded",
            Self::Merged => "merged",
            Self::Discarded => "discarded",
            Self::Missing => "missing",
        }
    }

    pub fn from_db(s: &str) -> Self {
        match s {
            "recorded" => Self::Recorded,
            "merged" => Self::Merged,
            "discarded" => Self::Discarded,
            "missing" => Self::Missing,
            _ => Self::Recording,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Segment {
    pub id: i64,
    pub session_id: String,
    pub segment_index: i64,
    pub file_path: String,
    pub duration_secs: Option<f64>,
    pub size_bytes: Option<i64>,
    pub status: SegmentStatus,
    pub started_at: String,
    pub ended_at: Option<String>,
}
