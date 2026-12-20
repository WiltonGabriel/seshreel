pub mod inbox;
pub mod matcher;
pub mod process;

pub use inbox::{InboxVideoEvent, spawn_inbox_watcher};
pub use matcher::process_matches_game;
pub use process::{WatcherEvent, list_running_candidates, spawn_process_watcher};
