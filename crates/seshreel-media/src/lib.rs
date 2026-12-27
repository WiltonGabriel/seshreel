pub mod audio_extract;
pub mod concat;
pub mod editor;
pub mod frames;
pub mod installer;
pub mod probe;
pub mod thumbnail;
pub mod verify;

pub use audio_extract::extract_ai_audio;
pub use concat::{concat_segments, concat_segments_with_hooks, should_merge_tail};
pub use editor::{
    EditOutcome, FfmpegProgressUpdate, FfmpegRunHooks, HwEncoder, KeepSegment, RenderOutcome,
    apply_video_editing, apply_video_editing_with_freezes_and_hooks,
    apply_video_editing_with_hooks, build_keep_segments, burn_subtitles_into_video,
    burn_subtitles_into_video_with_hooks, detect_afk_freezes, detect_hw_video_encoder,
    detect_is_short, detect_silences, detect_silences_with_hooks, effective_cpu_threads,
    is_full_video_span, merge_cut_intervals, merge_cut_intervals_checked,
    parse_freezedetect_stderr, render_edited_video_with_hooks,
};
pub use frames::{ExtractedFrame, compute_frame_timestamps, extract_frames};
pub use installer::{detect_media_tools_in, install_portable_ffmpeg, resolve_media_binary};
pub use probe::{VideoProbe, probe_video, probe_video_with_retry};
pub use thumbnail::{
    ThumbnailRenderOptions, render_thumbnail, render_thumbnail_with_options,
};
pub use verify::{
    MediaVerification, analyze_test_recording, parse_blackdetect_total_secs,
    parse_volumedetect_max_db, quick_health_check_video,
};
