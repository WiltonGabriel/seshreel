use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum StorageLimitAction {
    #[default]
    Warn,
    Pause,
    CleanupUploaded,
}

fn default_start_delay_secs() -> u32 {
    10
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RecordingRulesConfig {
    pub split_interval_mins: u32,
    pub short_tail_merge_mins: u32,
    pub min_session_discard_secs: u32,
    #[serde(default = "default_start_delay_secs")]
    pub start_delay_secs: u32,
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
            start_delay_secs: 10,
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
