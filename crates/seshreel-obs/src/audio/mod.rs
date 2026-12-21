pub mod devices;
pub mod isolator;
pub mod obs_sources;
pub mod routing;

pub use devices::{list_audio_input_devices, parse_pactl_sources_json};
pub use isolator::{GameAudioIsolator, cleanup_orphaned_game_sink};
pub use obs_sources::{
    ensure_scene_audio_sources, mute_global_obs_audio, restore_global_obs_audio,
    sync_microphone_to_obs,
};
pub use routing::{
    count_streams_on_seshreel_sink, is_obs_capturing_seshreel_sink, matches_game_sink_input,
    parse_obs_source_output_attached, route_game_streams_to_sink,
};

pub const DEFAULT_GAME_AUDIO_SOURCE_NAME: &str = "SeshReel Audio";
pub const DEFAULT_MIC_SOURCE_NAME: &str = "SeshReel Mic";
pub const SESHREEL_SINK_NAME: &str = "seshreel_game_sink";
pub const SESHREEL_MONITOR_SOURCE: &str = "seshreel_game_sink.monitor";
