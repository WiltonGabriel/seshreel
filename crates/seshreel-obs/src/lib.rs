pub mod audio;
pub mod client;
pub mod diagnostics;
pub mod process;
pub mod scene;

pub use audio::{
    DEFAULT_GAME_AUDIO_SOURCE_NAME, DEFAULT_MIC_SOURCE_NAME, GameAudioIsolator,
    SESHREEL_MONITOR_SOURCE, SESHREEL_SINK_NAME, cleanup_orphaned_game_sink,
    count_streams_on_seshreel_sink, ensure_scene_audio_sources, is_obs_capturing_seshreel_sink,
    list_audio_input_devices, mute_global_obs_audio, restore_global_obs_audio,
    route_game_streams_to_sink, sync_microphone_to_obs,
};
pub use client::{ObsWsClient, supports_record_split};
pub use diagnostics::{
    clear_stale_obs_sentinels, detect_obs_pipewire_warning, detect_obs_software_encoder_hint,
    detect_pipewire_sources_in_scene_json, obs_collection_exists, obs_scenes_dir,
    parse_obs_encoder_hint_from_ini,
};
pub use process::ObsProcessManager;
pub use scene::{
    DEFAULT_SCENE_NAME, DEFAULT_SOURCE_NAME, ensure_game_capture_scene, fit_scene_item_to_canvas,
    pick_game_capture_kind,
};
