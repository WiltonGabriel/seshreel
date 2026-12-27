pub mod guards;
pub mod watchers;

pub use guards::{
    SmartPauseStatus, calculate_app_storage, check_disk_space, check_smart_pause,
    disk as disk_guard, evaluate_smart_pause_inputs, idle as idle_guard, smart_pause,
    storage as storage_guard, system_idle_secs,
};
pub use watchers::{
    InboxVideoEvent, WatcherEvent, inbox as inbox_watcher, list_running_candidates, matcher,
    process as process_watcher, process_matches_game, spawn_inbox_watcher, spawn_process_watcher,
};
