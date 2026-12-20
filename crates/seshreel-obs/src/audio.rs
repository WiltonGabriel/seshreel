use obws::Client;
use obws::requests::inputs::{Create, InputId, SetSettings};
use obws::requests::scene_items::{CreateSceneItem, Id};
use obws::requests::scenes::SceneId;
use obws::requests::sources::SourceId;
use seshreel_core::{AppError, AudioDeviceInfo, ObsConfig};

pub const DEFAULT_GAME_AUDIO_SOURCE_NAME: &str = "SeshReel Audio";
pub const DEFAULT_MIC_SOURCE_NAME: &str = "SeshReel Mic";
pub const SESHREEL_SINK_NAME: &str = "seshreel_game_sink";
pub const SESHREEL_MONITOR_SOURCE: &str = "seshreel_game_sink.monitor";

const IGNORED_AUDIO_APPS: &[&str] = &[
    "firefox",
    "chromium",
    "chrome",
    "brave",
    "discord",
    "vesktop",
    "spotify",
    "vlc",
    "mpv",
    "obs",
    "pipewire",
];

#[derive(Default)]
pub struct GameAudioIsolator {
    null_sink_module: Option<String>,
    loopback_module: Option<String>,
}

impl GameAudioIsolator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_active(&self) -> bool {
        self.null_sink_module.is_some()
    }

    #[cfg(target_os = "linux")]
    pub fn activate(&mut self) -> Result<bool, AppError> {
        use std::process::Command;

        if self.null_sink_module.is_some() {
            return Ok(true);
        }

        let pactl_ok = Command::new("pactl")
            .arg("info")
            .output()
            .is_ok_and(|o| o.status.success());
        if !pactl_ok {
            tracing::warn!(
                module = "obs",
                "pactl indisponível; captura de áudio seguirá usando saída padrão do sistema."
            );
            return Ok(false);
        }

        cleanup_stale_seshreel_modules();

        let sink_out = Command::new("pactl")
            .args([
                "load-module",
                "module-null-sink",
                &format!("sink_name={SESHREEL_SINK_NAME}"),
                "sink_properties=device.description=SeshReel_Game_Audio",
            ])
            .output()
            .map_err(|e| {
                AppError::obs(
                    "obs_audio_sink_failed",
                    format!("Falha ao criar sink isolado de áudio do jogo: {e}"),
                    "Verifique se o PipeWire/PulseAudio está em execução.",
                )
            })?;

        if !sink_out.status.success() {
            let err = String::from_utf8_lossy(&sink_out.stderr);
            return Err(AppError::obs(
                "obs_audio_sink_failed",
                format!("pactl recusou criar sink isolado: {}", err.trim()),
                "Confirme suporte a module-null-sink no PipeWire.",
            ));
        }

        let sink_id = String::from_utf8_lossy(&sink_out.stdout).trim().to_string();
        if sink_id.is_empty() {
            return Ok(false);
        }
        self.null_sink_module = Some(sink_id);

        // Omit explicit `sink=` so PipeWire dynamically follows @DEFAULT_SINK@ (e.g. headset switch).
        let loop_out = Command::new("pactl")
            .args([
                "load-module",
                "module-loopback",
                &format!("source={SESHREEL_MONITOR_SOURCE}"),
                "latency_msec=20",
            ])
            .output();

        match loop_out {
            Ok(out) if out.status.success() => {
                let id = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !id.is_empty() {
                    self.loopback_module = Some(id);
                }
            }
            Ok(out) => {
                let err = String::from_utf8_lossy(&out.stderr);
                tracing::warn!(
                    module = "obs",
                    "Loopback do sink isolado falhou ({}); você pode não ouvir o jogo no fone.",
                    err.trim()
                );
            }
            Err(e) => {
                tracing::warn!(
                    module = "obs",
                    "Falha ao executar module-loopback: {e}"
                );
            }
        }

        tracing::info!(
            module = "obs",
            "Isolamento de áudio do jogo ativado ({SESHREEL_SINK_NAME})."
        );
        Ok(true)
    }

    #[cfg(not(target_os = "linux"))]
    pub fn activate(&mut self) -> Result<bool, AppError> {
        Ok(false)
    }

    pub fn deactivate(&mut self) {
        #[cfg(target_os = "linux")]
        {
            use std::process::Command;
            if let Some(id) = self.loopback_module.take() {
                let _ = Command::new("pactl").args(["unload-module", &id]).output();
            }
            if let Some(id) = self.null_sink_module.take() {
                let _ = Command::new("pactl").args(["unload-module", &id]).output();
            }
        }
        #[cfg(not(target_os = "linux"))]
        {
            self.loopback_module = None;
            self.null_sink_module = None;
        }
    }
}

impl Drop for GameAudioIsolator {
    fn drop(&mut self) {
        self.deactivate();
    }
}

#[cfg(target_os = "linux")]
fn cleanup_stale_seshreel_modules() {
    use std::process::Command;
    let Ok(out) = Command::new("pactl").args(["list", "short", "modules"]).output() else {
        return;
    };
    if !out.status.success() {
        return;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut loopbacks = Vec::new();
    let mut sinks = Vec::new();
    for line in text.lines() {
        let mut cols = line.split('\t');
        let Some(id) = cols.next().map(str::trim) else {
            continue;
        };
        let rest = cols.collect::<Vec<_>>().join("\t");
        if rest.contains(&format!("source={SESHREEL_MONITOR_SOURCE}")) {
            loopbacks.push(id.to_string());
        } else if rest.contains(&format!("sink_name={SESHREEL_SINK_NAME}")) {
            sinks.push(id.to_string());
        }
    }
    for id in loopbacks.into_iter().chain(sinks) {
        let _ = Command::new("pactl").args(["unload-module", &id]).output();
    }
}

/// Parses `pactl -f json list sources`, excluding `.monitor` sources so only real microphones remain.
pub fn parse_pactl_sources_json(raw: &str) -> Vec<AudioDeviceInfo> {
    let Ok(serde_json::Value::Array(sources)) = serde_json::from_str::<serde_json::Value>(raw)
    else {
        return Vec::new();
    };
    sources
        .into_iter()
        .filter_map(|s| {
            let name = s.get("name")?.as_str()?.to_string();
            if name.is_empty() || name.ends_with(".monitor") {
                return None;
            }
            let desc = s
                .get("description")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .trim();
            let label = if desc.is_empty() {
                name.clone()
            } else {
                desc.to_string()
            };
            Some(AudioDeviceInfo {
                id: name,
                label,
                is_default: false,
                is_obs_current: false,
            })
        })
        .collect()
}

pub fn matches_game_sink_input(
    app_name: &str,
    process_binary: &str,
    media_name: &str,
    game_name: &str,
    executables: &[String],
) -> bool {
    let app_l = app_name.to_ascii_lowercase();
    let bin_l = process_binary.to_ascii_lowercase();
    let media_l = media_name.to_ascii_lowercase();

    for ignored in IGNORED_AUDIO_APPS {
        if bin_l == *ignored
            || bin_l.starts_with(&format!("{ignored}-"))
            || app_l == *ignored
            || app_l.starts_with(&format!("{ignored} "))
        {
            return false;
        }
    }

    let is_exe_game = executables
        .iter()
        .any(|e| e.trim().to_ascii_lowercase().ends_with(".exe"));

    let mut tokens: Vec<String> = Vec::new();
    for exe in executables {
        let lower = exe.trim().to_ascii_lowercase();
        if lower.len() >= 3 {
            tokens.push(lower.clone());
        }
        if let Some(stem) = lower.strip_suffix(".exe")
            && stem.len() >= 3
        {
            tokens.push(stem.to_string());
        }
    }
    for word in game_name
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() >= 4)
    {
        tokens.push(word.to_ascii_lowercase());
    }

    let haystack = format!("{app_l} {bin_l} {media_l}");
    if tokens.iter().any(|t| haystack.contains(t)) {
        return true;
    }

    if is_exe_game {
        const WINE_AUDIO_HINTS: &[&str] = &[
            "wine64-preloader",
            "wine-preloader",
            "wine",
            "fmod",
            "openal",
            "sdl",
        ];
        if WINE_AUDIO_HINTS
            .iter()
            .any(|h| bin_l.contains(h) || app_l.contains(h))
        {
            return true;
        }
    }

    false
}

/// Moves matching active game audio streams into `seshreel_game_sink` on Linux.
#[cfg(target_os = "linux")]
pub fn route_game_streams_to_sink(game_name: &str, executables: &[String]) -> usize {
    use std::process::Command;

    let Ok(out) = Command::new("pactl")
        .args(["-f", "json", "list", "sink-inputs"])
        .output()
    else {
        return 0;
    };
    if !out.status.success() {
        return 0;
    }
    let Ok(serde_json::Value::Array(inputs)) =
        serde_json::from_slice::<serde_json::Value>(&out.stdout)
    else {
        return 0;
    };

    let mut moved = 0usize;
    for si in inputs {
        let Some(index) = si.get("index").and_then(|v| v.as_u64()) else {
            continue;
        };
        if si.get("sink_name").and_then(|v| v.as_str()) == Some(SESHREEL_SINK_NAME) {
            continue;
        }
        let props = si.get("properties");
        let get_prop = |key: &str| {
            props
                .and_then(|p| p.get(key))
                .and_then(|v| v.as_str())
                .unwrap_or("")
        };
        let app_name = get_prop("application.name");
        let bin = get_prop("application.process.binary");
        let media = get_prop("media.name");
        if matches_game_sink_input(app_name, bin, media, game_name, executables) {
            let status = Command::new("pactl")
                .args(["move-sink-input", &index.to_string(), SESHREEL_SINK_NAME])
                .output();
            if status.is_ok_and(|o| o.status.success()) {
                moved += 1;
            }
        }
    }
    moved
}

#[cfg(not(target_os = "linux"))]
pub fn route_game_streams_to_sink(_game_name: &str, _executables: &[String]) -> usize {
    0
}

async fn ensure_input_in_scene(
    client: &Client,
    scene_name: &str,
    source_name: &str,
    kind: &str,
    settings: serde_json::Value,
    muted: bool,
) -> Result<(), AppError> {
    let inputs = client.inputs().list(None).await.map_err(|e| {
        AppError::obs(
            "obs_audio_list_failed",
            format!("Falha ao listar fontes de áudio do OBS: {e}"),
            "Verifique se o OBS está totalmente inicializado.",
        )
    })?;

    if let Some(existing) = inputs.iter().find(|i| i.id.name == source_name) {
        if existing.kind == kind || existing.unversioned_kind == kind {
            // Ensure it is attached to the dedicated scene.
            let in_scene = client
                .scene_items()
                .id(Id {
                    scene: SceneId::Name(scene_name),
                    source: source_name,
                    search_offset: None,
                })
                .await;
            if in_scene.is_err() {
                let _ = client
                    .scene_items()
                    .create(CreateSceneItem {
                        scene: SceneId::Name(scene_name),
                        source: SourceId::Name(source_name),
                        enabled: Some(true),
                    })
                    .await;
            }
            client
                .inputs()
                .set_settings(SetSettings {
                    input: InputId::Name(source_name),
                    settings: &settings,
                    overlay: Some(true),
                })
                .await
                .map_err(|e| {
                    AppError::obs(
                        "obs_audio_update_failed",
                        format!("Falha ao atualizar fonte de áudio '{source_name}': {e}"),
                        "Verifique se o dispositivo de áudio ainda está conectado.",
                    )
                })?;
        } else {
            tracing::warn!(
                module = "obs",
                "Fonte '{}' existente é do tipo '{}', esperado '{}'; mantendo fonte atual.",
                source_name,
                existing.kind,
                kind
            );
        }
    } else {
        client
            .inputs()
            .create(Create {
                scene: SceneId::Name(scene_name),
                input: source_name,
                kind,
                settings: Some(settings),
                enabled: Some(true),
            })
            .await
            .map_err(|e| {
                AppError::obs(
                    "obs_audio_create_failed",
                    format!("Falha ao criar fonte de áudio '{source_name}' ({kind}): {e}"),
                    "Confirme se o plugin de áudio do sistema está disponível no OBS.",
                )
            })?;
    }

    let _ = client
        .inputs()
        .set_muted(InputId::Name(source_name), muted)
        .await;
    Ok(())
}

/// Ensures `SeshReel Audio` (and optionally `SeshReel Mic`) exist and match the audio policy.
pub async fn ensure_scene_audio_sources(
    client: &Client,
    scene_name: &str,
    config: &ObsConfig,
    game_executables: &[String],
    isolated_sink_active: bool,
) -> Result<bool, AppError> {
    let kinds = client.inputs().list_kinds(false).await.map_err(|e| {
        AppError::obs(
            "obs_kinds_failed",
            format!("Falha ao consultar fontes disponíveis no OBS: {e}"),
            "Verifique se o OBS está totalmente inicializado.",
        )
    })?;
    let has = |k: &str| kinds.iter().any(|item| item == k);

    let game_only = config.audio_mode.trim().eq_ignore_ascii_case("game_only");

    // 1. Game / desktop audio source.
    let audio_spec = if game_only && has("wasapi_process_output_capture") {
        let exe = game_executables.first().map(String::as_str).unwrap_or("");
        let settings = if !exe.is_empty() {
            serde_json::json!({ "window": format!(":{exe}:"), "priority": 2 })
        } else {
            serde_json::json!({})
        };
        Some(("wasapi_process_output_capture", settings))
    } else if has("pulse_output_capture") {
        let device_id = if game_only && isolated_sink_active {
            SESHREEL_MONITOR_SOURCE
        } else {
            "default"
        };
        Some((
            "pulse_output_capture",
            serde_json::json!({ "device_id": device_id }),
        ))
    } else if has("wasapi_output_capture") {
        Some((
            "wasapi_output_capture",
            serde_json::json!({ "device_id": "default" }),
        ))
    } else {
        None
    };

    let mut configured = false;
    if let Some((kind, settings)) = audio_spec {
        ensure_input_in_scene(
            client,
            scene_name,
            DEFAULT_GAME_AUDIO_SOURCE_NAME,
            kind,
            settings,
            false,
        )
        .await?;
        configured = true;
    }

    // 2. Microphone: mirror OBS global `Mic/Aux` (`mic1`) whenever present so user filters/gain are preserved.
    let specials = client.inputs().specials().await.ok();
    let obs_mic1 = specials.and_then(|s| s.mic1);

    if let Some(mic1) = obs_mic1 {
        // Avoid double-capturing if a leftover `SeshReel Mic` source exists.
        let _ = client
            .inputs()
            .set_muted(InputId::Name(DEFAULT_MIC_SOURCE_NAME), true)
            .await;

        if config.record_microphone
            && let Some(device_id) = config
                .microphone_device
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("obs"))
        {
            let _ = client
                .inputs()
                .set_settings(SetSettings {
                    input: InputId::Name(&mic1),
                    settings: &serde_json::json!({ "device_id": device_id }),
                    overlay: Some(true),
                })
                .await;
        }
        configured = true;
    } else if config.record_microphone {
        let mic_kind = if has("pulse_input_capture") {
            Some("pulse_input_capture")
        } else if has("wasapi_input_capture") {
            Some("wasapi_input_capture")
        } else {
            None
        };
        if let Some(kind) = mic_kind {
            let device_id = config
                .microphone_device
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("default");
            ensure_input_in_scene(
                client,
                scene_name,
                DEFAULT_MIC_SOURCE_NAME,
                kind,
                serde_json::json!({ "device_id": device_id }),
                false,
            )
            .await?;
            configured = true;
        }
    } else {
        let _ = client
            .inputs()
            .set_muted(InputId::Name(DEFAULT_MIC_SOURCE_NAME), true)
            .await;
    }

    Ok(configured)
}

/// Temporarily mutes OBS global special audio inputs during recording, keeping `mic1` unmuted when `record_microphone` is true.
pub async fn mute_global_obs_audio(
    client: &Client,
    record_microphone: bool,
) -> Vec<(String, bool)> {
    let Ok(specials) = client.inputs().specials().await else {
        return Vec::new();
    };
    let entries = [
        (specials.desktop1, false),
        (specials.desktop2, false),
        (specials.mic1, true),
        (specials.mic2, false),
        (specials.mic3, false),
        (specials.mic4, false),
    ];
    let mut saved = Vec::new();
    for (maybe_name, is_primary_mic) in entries {
        let Some(name) = maybe_name else {
            continue;
        };
        let was_muted = client
            .inputs()
            .muted(InputId::Name(&name))
            .await
            .unwrap_or(false);
        let target_muted = if is_primary_mic && record_microphone {
            false
        } else {
            true
        };
        if was_muted != target_muted {
            let _ = client
                .inputs()
                .set_muted(InputId::Name(&name), target_muted)
                .await;
        }
        saved.push((name, was_muted));
    }
    saved
}

/// Restores global OBS special audio inputs to their original mute state.
pub async fn restore_global_obs_audio(client: &Client, saved: &[(String, bool)]) {
    for (name, was_muted) in saved {
        let _ = client
            .inputs()
            .set_muted(InputId::Name(name), *was_muted)
            .await;
    }
}

/// Best-effort sync of the chosen microphone device into OBS's global `Mic/Aux` input.
pub async fn sync_microphone_to_obs(config: &ObsConfig, password: Option<&str>) {
    if !config.record_microphone {
        return;
    }
    let Some(device_id) = config
        .microphone_device
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("obs"))
    else {
        return;
    };

    let Ok(mut client) = Client::connect(&config.host, config.port, password).await else {
        return;
    };
    if let Ok(specials) = client.inputs().specials().await
        && let Some(mic1) = specials.mic1
    {
        let _ = client
            .inputs()
            .set_settings(SetSettings {
                input: InputId::Name(&mic1),
                settings: &serde_json::json!({ "device_id": device_id }),
                overlay: Some(true),
            })
            .await;
    }
    let _ = client.disconnect().await;
}

/// Lists available microphone input devices (always starting with `"default"`) and marks OBS's current `Mic/Aux` device.
pub async fn list_audio_input_devices(
    config: &ObsConfig,
    password: Option<&str>,
) -> Vec<AudioDeviceInfo> {
    let mut devices = vec![AudioDeviceInfo {
        id: "default".to_string(),
        label: "default".to_string(),
        is_default: true,
        is_obs_current: false,
    }];

    let mut obs_current_device: Option<String> = None;

    // Best-effort query OBS for its active `Mic/Aux` device (and fallback list on Windows).
    if let Ok(mut client) = Client::connect(&config.host, config.port, password).await {
        let specials = client.inputs().specials().await.ok();
        let mic1_name = specials.and_then(|s| s.mic1);
        if let Some(ref mic1) = mic1_name
            && let Ok(settings) = client
                .inputs()
                .settings::<serde_json::Value>(InputId::Name(mic1))
                .await
        {
            let dev = settings
                .settings
                .get("device_id")
                .and_then(|v| v.as_str())
                .filter(|s| !s.trim().is_empty())
                .unwrap_or("default");
            obs_current_device = Some(dev.to_string());
        }

        #[cfg(not(target_os = "linux"))]
        {
            let candidate = mic1_name.unwrap_or_else(|| DEFAULT_MIC_SOURCE_NAME.to_string());
            if let Ok(items) = client
                .inputs()
                .properties_list_property_items(InputId::Name(&candidate), "device_id")
                .await
            {
                for item in items {
                    let id = item.value.as_str().unwrap_or("").to_string();
                    if id.is_empty() || id == "default" {
                        continue;
                    }
                    devices.push(AudioDeviceInfo {
                        id,
                        label: item.name,
                        is_default: false,
                        is_obs_current: false,
                    });
                }
            }
        }
        let _ = client.disconnect().await;
    }

    #[cfg(target_os = "linux")]
    {
        if let Ok(out) = std::process::Command::new("pactl")
            .args(["-f", "json", "list", "sources"])
            .output()
            && out.status.success()
        {
            let raw = String::from_utf8_lossy(&out.stdout);
            let parsed = parse_pactl_sources_json(&raw);
            if !parsed.is_empty() {
                devices.extend(parsed);
            }
        }
    }

    if let Some(current) = obs_current_device {
        for dev in &mut devices {
            if dev.id == current {
                dev.is_obs_current = true;
            }
        }
    }

    devices
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_game_streams_and_rejects_chat_or_browser() {
        let exes = vec!["SampleGame.exe".to_string()];
        assert!(matches_game_sink_input(
            "SampleGame.exe",
            "wine64-preloader",
            "Audio Stream",
            "Sample Game",
            &exes
        ));
        assert!(matches_game_sink_input(
            "FMOD Ex App",
            "wine64-preloader",
            "FMOD",
            "Sample Game",
            &exes
        ));
        assert!(!matches_game_sink_input(
            "Discord",
            "discord",
            "Playback",
            "Sample Game",
            &exes
        ));
        assert!(!matches_game_sink_input(
            "Firefox",
            "firefox",
            "YouTube",
            "Sample Game",
            &exes
        ));
        assert!(!matches_game_sink_input(
            "Spotify",
            "spotify",
            "Track",
            "Sample Game",
            &exes
        ));
        assert!(!matches_game_sink_input(
            "OBS",
            "obs",
            "Monitor",
            "Sample Game",
            &exes
        ));
    }

    #[test]
    fn parse_pactl_sources_filters_out_monitors() {
        let sample = r#"[
            {"name": "alsa_output.foo.monitor", "description": "Monitor of Speaker"},
            {"name": "alsa_input.usb-mic-1", "description": "Headset Mic"},
            {"name": "alsa_input.usb-cam-1", "description": "Webcam Mic"}
        ]"#;
        let parsed = parse_pactl_sources_json(sample);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].id, "alsa_input.usb-mic-1");
        assert_eq!(parsed[0].label, "Headset Mic");
        assert_eq!(parsed[1].id, "alsa_input.usb-cam-1");
    }
}
