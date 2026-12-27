use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum StorageLimitAction {
    #[default]
    Warn,
    Pause,
    CleanupUploaded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum PostRecordEditMode {
    #[default]
    AutoDelay,
    WaitConfirmation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum AfkRecordingAction {
    #[default]
    Notify,
    Stop,
}

fn default_start_delay_secs() -> u32 {
    10
}

fn default_edit_start_delay_secs() -> u32 {
    15
}

fn default_afk_guard_mins() -> u32 {
    15
}

fn default_long_recording_reminder_mins() -> u32 {
    90
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct RecordingRulesConfig {
    #[serde(default = "default_true")]
    pub recording_enabled: bool,
    pub split_interval_mins: u32,
    pub short_tail_merge_mins: u32,
    pub min_session_discard_secs: u32,
    #[serde(default = "default_start_delay_secs")]
    pub start_delay_secs: u32,
    #[serde(default)]
    pub post_record_edit_mode: PostRecordEditMode,
    #[serde(default = "default_edit_start_delay_secs")]
    pub edit_start_delay_secs: u32,
    #[serde(default = "default_true")]
    pub notify_on_edit_start: bool,
    #[serde(default)]
    pub focus_window_on_record_end: bool,
    #[serde(default = "default_true")]
    pub pre_upload_health_check: bool,
    #[serde(default = "default_true")]
    pub afk_guard_enabled: bool,
    #[serde(default = "default_afk_guard_mins")]
    pub afk_guard_mins: u32,
    #[serde(default)]
    pub afk_guard_action: AfkRecordingAction,
    #[serde(default = "default_true")]
    pub long_recording_reminder_enabled: bool,
    #[serde(default = "default_long_recording_reminder_mins")]
    pub long_recording_reminder_mins: u32,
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
            recording_enabled: true,
            split_interval_mins: 60,
            short_tail_merge_mins: 15,
            min_session_discard_secs: 120,
            start_delay_secs: 10,
            post_record_edit_mode: PostRecordEditMode::AutoDelay,
            edit_start_delay_secs: 15,
            notify_on_edit_start: true,
            focus_window_on_record_end: false,
            pre_upload_health_check: true,
            afk_guard_enabled: true,
            afk_guard_mins: 15,
            afk_guard_action: AfkRecordingAction::Notify,
            long_recording_reminder_enabled: true,
            long_recording_reminder_mins: 90,
            disk_guard_min_gb: 15,
            max_app_storage_gb: 100,
            max_app_storage_action: StorageLimitAction::CleanupUploaded,
            retention_days_after_upload: 14,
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
