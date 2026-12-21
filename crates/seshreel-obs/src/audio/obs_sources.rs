use super::{DEFAULT_GAME_AUDIO_SOURCE_NAME, DEFAULT_MIC_SOURCE_NAME, SESHREEL_MONITOR_SOURCE};
use obws::Client;
use obws::requests::inputs::{Create, InputId, SetSettings};
use obws::requests::scene_items::{CreateSceneItem, Id};
use obws::requests::scenes::SceneId;
use obws::requests::sources::SourceId;
use seshreel_core::{AppError, ObsConfig};

async fn ensure_input_in_scene(
    client: &Client,
    scene_name: &str,
    source_name: &str,
    kind: &str,
    settings: serde_json::Value,
    muted: bool,
    force_recreate: bool,
) -> Result<(), AppError> {
    let inputs = client.inputs().list(None).await.map_err(|e| {
        AppError::obs(
            "obs_audio_list_failed",
            format!("Falha ao listar fontes de áudio do OBS: {e}"),
            "Verifique se o OBS está totalmente inicializado.",
        )
    })?;

    if let Some(existing) = inputs.iter().find(|i| i.id.name == source_name) {
        let same_kind = existing.kind == kind || existing.unversioned_kind == kind;
        if force_recreate || !same_kind {
            if !same_kind {
                tracing::info!(
                    module = "obs",
                    "Recriando fonte '{}' ({} -> {}) para alinhar com o modo de áudio.",
                    source_name,
                    existing.kind,
                    kind
                );
            }
            let _ = client.inputs().remove(InputId::Name(source_name)).await;
            tokio::time::sleep(std::time::Duration::from_millis(150)).await;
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
                        format!("Falha ao recriar fonte de áudio '{source_name}' ({kind}): {e}"),
                        "Confirme se o plugin de áudio do sistema está disponível no OBS.",
                    )
                })?;
        } else {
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
        // OBS expects `title:class:executable` for priority=2 (WINDOW_PRIORITY_EXE).
        let exe = game_executables
            .first()
            .map(|e| e.rsplit(['/', '\\']).next().unwrap_or(e))
            .unwrap_or("");
        let settings = if !exe.is_empty() {
            serde_json::json!({ "window": format!("::{exe}"), "priority": 2 })
        } else {
            serde_json::json!({})
        };
        Some(("wasapi_process_output_capture", settings))
    } else if has("pulse_output_capture") {
        let device_id = if game_only && isolated_sink_active {
            SESHREEL_MONITOR_SOURCE
        } else if game_only {
            if config.fallback_to_desktop_audio {
                tracing::warn!(
                    module = "obs",
                    "Fallback opcional para áudio do desktop ativado porque o sink isolado não pôde ser criado."
                );
                "default"
            } else {
                // Privacy first: NEVER silently switch to "default" desktop audio.
                SESHREEL_MONITOR_SOURCE
            }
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
        let force_recreate = game_only && isolated_sink_active && kind == "pulse_output_capture";
        ensure_input_in_scene(
            client,
            scene_name,
            DEFAULT_GAME_AUDIO_SOURCE_NAME,
            kind,
            settings,
            false,
            force_recreate,
        )
        .await?;
        configured = true;
    }

    // 2. Microphone: mirror OBS global `Mic/Aux` (`mic1`) whenever present so user filters/gain are preserved.
    let specials = client.inputs().specials().await.ok();
    let obs_mic1 = specials.and_then(|s| s.mic1);

    if let Some(mic1) = obs_mic1 {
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
        let target_muted = !(is_primary_mic && record_microphone);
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
