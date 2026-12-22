use serde::{Deserialize, Serialize};

fn default_use_isolated_collection() -> bool {
    cfg!(target_os = "linux")
}

fn default_scene_collection_name() -> Option<String> {
    Some("SeshReel".to_string())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ObsConfig {
    pub host: String,
    pub port: u16,
    pub auto_launch: bool,
    pub auto_close: bool,
    pub executable_path: Option<String>,
    pub launch_args: Vec<String>,
    pub respect_manual_recording: bool,
    pub capture_scene: Option<String>,
    #[serde(default = "default_use_isolated_collection")]
    pub use_isolated_collection: bool,
    #[serde(default = "default_scene_collection_name")]
    pub scene_collection_name: Option<String>,
    pub auto_switch_scene: bool,
    pub capture_mode: String,
    pub auto_fit_canvas: bool,
    pub audio_mode: String,
    pub fallback_to_desktop_audio: bool,
    pub record_microphone: bool,
    pub microphone_device: Option<String>,
}

impl Default for ObsConfig {
    fn default() -> Self {
        Self {
            host: "127.0.0.1".to_string(),
            port: 4455,
            auto_launch: true,
            auto_close: true,
            executable_path: None,
            launch_args: vec!["--minimize-to-tray".to_string()],
            respect_manual_recording: true,
            capture_scene: Some("SeshReel".to_string()),
            use_isolated_collection: cfg!(target_os = "linux"),
            scene_collection_name: Some("SeshReel".to_string()),
            auto_switch_scene: true,
            capture_mode: "auto".to_string(),
            auto_fit_canvas: true,
            audio_mode: "game_only".to_string(),
            fallback_to_desktop_audio: false,
            record_microphone: false,
            microphone_device: None,
        }
    }
}
