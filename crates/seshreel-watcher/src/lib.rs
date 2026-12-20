pub mod disk_guard;
pub mod inbox_watcher;
pub mod matcher;
pub mod process_watcher;
pub mod smart_pause;
pub mod storage_guard;

pub use disk_guard::check_disk_space;
pub use inbox_watcher::{InboxVideoEvent, spawn_inbox_watcher};
pub use matcher::process_matches_game;
pub use process_watcher::{WatcherEvent, list_running_candidates, spawn_process_watcher};
pub use smart_pause::{SmartPauseStatus, check_smart_pause, evaluate_smart_pause_inputs};
pub use storage_guard::calculate_app_storage;
