pub mod audio_extract;
pub mod concat;
pub mod editor;
pub mod frames;
pub mod installer;
pub mod probe;
pub mod thumbnail;
pub mod verify;

pub use audio_extract::extract_ai_audio;
pub use concat::{concat_segments, should_merge_tail};
pub use editor::{
    EditOutcome, KeepSegment, apply_video_editing, build_keep_segments, burn_subtitles_into_video,
    detect_is_short, detect_silences,
};
pub use frames::{ExtractedFrame, compute_frame_timestamps, extract_frames};
pub use installer::{detect_media_tools_in, install_portable_ffmpeg, resolve_media_binary};
pub use probe::{VideoProbe, probe_video};
pub use thumbnail::{
    ThumbnailRenderOptions, render_thumbnail, render_thumbnail_with_options,
};
pub use verify::{
    MediaVerification, analyze_test_recording, parse_blackdetect_total_secs,
    parse_volumedetect_max_db,
};
