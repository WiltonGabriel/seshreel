pub mod coordinator;
pub mod notifications;
pub mod processor;
pub mod segments;

pub use coordinator::SessionCoordinator;
pub use notifications::{notify_event, send_desktop_notification, send_webhook_notification, test_notifications};
pub use processor::{
    approve_and_publish_episode, process_episode, process_episode_with_registry, resolve_output_dir,
};
pub use seshreel_media::{detect_media_tools_in, install_portable_ffmpeg};

/// Checks whether `ffmpeg` and `ffprobe` are callable (local portable bin or `PATH`).
pub fn detect_media_tools() -> (bool, bool) {
    detect_media_tools_in(None)
}
