use crate::audio::ensure_scene_audio_sources;
use obws::Client;
use obws::common::{Alignment, BoundsType};
use obws::requests::inputs::Create;
use obws::requests::scene_items::{Bounds, CreateSceneItem, Crop, Id, Position, SceneItemTransform, SetTransform};
use obws::requests::scenes::SceneId;
use obws::requests::sources::SourceId;
use seshreel_core::{AppError, ObsConfig, ObsSceneSetupResult};

pub const DEFAULT_SCENE_NAME: &str = "SeshReel";
pub const DEFAULT_SOURCE_NAME: &str = "SeshReel Game";

/// Scales and centers a scene item to fill the OBS base canvas preserving aspect ratio (no cropping).
pub async fn fit_scene_item_to_canvas(
    client: &Client,
    scene_name: &str,
    source_name: &str,
) -> Result<bool, AppError> {
    let (base_w, base_h) = match client.config().video_settings().await {
        Ok(v) => (v.base_width.max(1), v.base_height.max(1)),
        Err(e) => {
            tracing::warn!(
                module = "obs",
                "Não foi possível ler resolução base do OBS ({e}); usando 1920x1080."
            );
            (1920, 1080)
        }
    };

    let item_id = match client
        .scene_items()
        .id(Id {
            scene: SceneId::Name(scene_name),
            source: source_name,
            search_offset: None,
        })
        .await
    {
        Ok(id) => id,
        Err(_) => client
            .scene_items()
            .create(CreateSceneItem {
                scene: SceneId::Name(scene_name),
                source: SourceId::Name(source_name),
                enabled: Some(true),
            })
            .await
            .map_err(|e| {
                AppError::obs(
                    "obs_scene_item_failed",
                    format!("Falha ao vincular fonte '{source_name}' na cena '{scene_name}': {e}"),
                    "Reconfigure a cena em Ajustes > OBS.",
                )
            })?,
    };

    client
        .scene_items()
        .set_transform(SetTransform {
            scene: SceneId::Name(scene_name),
            item_id,
            transform: SceneItemTransform {
                position: Some(Position {
                    x: Some(0.0),
                    y: Some(0.0),
                }),
                rotation: Some(0.0),
                scale: None,
                alignment: Some(Alignment::TOP | Alignment::LEFT),
                bounds: Some(Bounds {
                    r#type: Some(BoundsType::ScaleInner),
                    alignment: Some(Alignment::CENTER),
                    width: Some(base_w as f32),
                    height: Some(base_h as f32),
                }),
                crop: Some(Crop {
                    left: Some(0),
                    right: Some(0),
                    top: Some(0),
                    bottom: Some(0),
                }),
            },
        })
        .await
        .map_err(|e| {
            AppError::obs(
                "obs_transform_failed",
                format!("Falha ao autoajustar escala de '{source_name}' no canvas ({base_w}x{base_h}): {e}"),
                "Verifique se a fonte está desbloqueada na cena do OBS.",
            )
        })?;

    Ok(true)
}

/// Picks strictly a game or window capture input kind — never a full-screen monitor capture.
pub fn pick_game_capture_kind(available_kinds: &[String], requested_mode: &str) -> Option<String> {
    let has = |k: &str| available_kinds.iter().any(|item| item == k);

    let mode = requested_mode.trim().to_ascii_lowercase();
    if mode != "auto" && !mode.is_empty() {
        let explicit = match mode.as_str() {
            "game_capture" => "game_capture",
            "vkcapture" => "vkcapture-source",
            "window" => {
                if has("pipewire-window-capture-source") {
                    "pipewire-window-capture-source"
                } else if has("window_capture") {
                    "window_capture"
                } else {
                    "xcomposite_input"
                }
            }
            other => other,
        };
        if has(explicit) {
            return Some(explicit.to_string());
        }
    }

    // Priority order strictly excludes full-screen sources (monitor_capture, xshm_input, etc.)
    const PRIORITY: &[&str] = &[
        "game_capture",
        "vkcapture-source",
        "obs-vkcapture",
        "pipewire-window-capture-source",
        "window_capture",
        "xcomposite_input",
    ];
    PRIORITY
        .iter()
        .find(|k| has(k))
        .map(|k| (*k).to_string())
}

/// Ensures the dedicated game-only capture scene and source exist in OBS Studio.
pub async fn ensure_game_capture_scene(
    config: &ObsConfig,
    password: Option<&str>,
) -> Result<ObsSceneSetupResult, AppError> {
    let mut client = Client::connect(&config.host, config.port, password)
        .await
        .map_err(|e| {
            AppError::obs(
                "obs_ws_unreachable",
                format!("Não foi possível conectar ao OBS WebSocket: {e}"),
                "Abra o OBS com WebSocket v5 ativo antes de configurar a cena.",
            )
        })?;

    let scene_name = config
        .capture_scene
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(DEFAULT_SCENE_NAME)
        .to_string();

    if config.use_isolated_collection {
        let col_name = config
            .scene_collection_name
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("SeshReel")
            .to_string();
        if let Ok(cols) = client.scene_collections().list().await {
            if !cols.current.eq_ignore_ascii_case(&col_name) {
                let exists = cols
                    .collections
                    .iter()
                    .any(|c| c.eq_ignore_ascii_case(&col_name));
                let switch_res = if exists {
                    client.scene_collections().set_current(&col_name).await
                } else {
                    client.scene_collections().create(&col_name).await
                };
                match switch_res {
                    Ok(()) => {
                        tracing::info!(
                            module = "obs",
                            "Coleção de cenas isolada '{col_name}' ativada no OBS ({}).",
                            if exists { "existente" } else { "criada" }
                        );
                        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                    }
                    Err(e) => {
                        tracing::warn!(
                            module = "obs",
                            "Não foi possível ativar coleção isolada '{col_name}': {e}"
                        );
                    }
                }
            }
        }
    }

    let kinds = client.inputs().list_kinds(false).await.map_err(|e| {
        AppError::obs(
            "obs_kinds_failed",
            format!("Falha ao consultar fontes disponíveis no OBS: {e}"),
            "Verifique se o OBS está totalmente inicializado.",
        )
    })?;

    let capture_kind = pick_game_capture_kind(&kinds, &config.capture_mode).ok_or_else(|| {
        AppError::obs(
            "obs_no_game_capture_source",
            "Nenhuma fonte de captura de jogo/janela encontrada no OBS",
            "No Linux Wayland instale obs-vkcapture ou habilite o portal PipeWire de janela; no Windows use Game Capture.",
        )
    })?;

    let scenes = client.scenes().list().await.map_err(|e| {
        AppError::obs(
            "obs_scene_list_failed",
            format!("Falha ao listar cenas do OBS: {e}"),
            "Verifique a conexão WebSocket com o OBS.",
        )
    })?;

    let mut created_scene = false;
    if !scenes.scenes.iter().any(|s| s.id.name == scene_name) {
        client.scenes().create(&scene_name).await.map_err(|e| {
            AppError::obs(
                "obs_scene_create_failed",
                format!("Falha ao criar cena '{scene_name}' no OBS: {e}"),
                "Verifique se não há diálogo aberto no OBS e tente novamente.",
            )
        })?;
        created_scene = true;
    }

    let inputs = client.inputs().list(None).await.map_err(|e| {
        AppError::obs(
            "obs_input_list_failed",
            format!("Falha ao listar fontes do OBS: {e}"),
            "Tente novamente com o OBS aberto.",
        )
    })?;

    let mut created_source = false;
    let source_name = DEFAULT_SOURCE_NAME.to_string();
    let existing_source = inputs.iter().find(|i| i.id.name == source_name);
    let needs_recreate = existing_source
        .is_some_and(|i| i.kind != capture_kind && i.unversioned_kind != capture_kind);
    if needs_recreate {
        let _ = client
            .inputs()
            .remove(obws::requests::inputs::InputId::Name(&source_name))
            .await;
        tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    }
    if existing_source.is_none() || needs_recreate {
        let settings = serde_json::json!({});
        client
            .inputs()
            .create(Create {
                scene: SceneId::Name(&scene_name),
                input: &source_name,
                kind: &capture_kind,
                settings: Some(settings),
                enabled: Some(true),
            })
            .await
            .map_err(|e| {
                AppError::obs(
                    "obs_input_create_failed",
                    format!("Falha ao criar fonte '{source_name}' ({capture_kind}): {e}"),
                    "Confirme se o plugin de captura selecionado está instalado no OBS.",
                )
            })?;
        created_source = true;
    }

    let canvas_fitted = if config.auto_fit_canvas {
        match fit_scene_item_to_canvas(&client, &scene_name, &source_name).await {
            Ok(fitted) => fitted,
            Err(e) => {
                tracing::warn!(
                    module = "obs",
                    "Autoajuste de escala falhou (não fatal): {}",
                    e.root_cause
                );
                false
            }
        }
    } else {
        false
    };

    let audio_configured = match ensure_scene_audio_sources(&client, &scene_name, config, &[], false).await {
        Ok(ok) => ok,
        Err(e) => {
            tracing::warn!(
                module = "obs",
                "Configuração de áudio da cena falhou (não fatal): {}",
                e.root_cause
            );
            false
        }
    };

    if config.auto_switch_scene {
        let _ = client
            .scenes()
            .set_current_program_scene(SceneId::Name(&scene_name))
            .await;
    }

    let pw_leftovers: Vec<String> = inputs
        .iter()
        .filter(|i| {
            matches!(
                i.unversioned_kind.as_str(),
                "pipewire-screen-capture-source"
                    | "pipewire-window-capture-source"
                    | "pipewire-desktop-capture-source"
            ) || matches!(
                i.kind.as_str(),
                "pipewire-screen-capture-source"
                    | "pipewire-window-capture-source"
                    | "pipewire-desktop-capture-source"
            )
        })
        .map(|i| i.id.name.clone())
        .collect();

    let mut note_parts = Vec::new();
    if capture_kind == "pipewire-window-capture-source" {
        note_parts.push("Fonte de janela PipeWire criada. No Linux Wayland, para captura 100% automática sem janela de seleção, instale obs-vkcapture.".to_string());
    } else if capture_kind == "game_capture" {
        note_parts.push("Fonte Game Capture criada: captura exclusivamente a janela do jogo em foco.".to_string());
    }
    if !pw_leftovers.is_empty() {
        note_parts.push(format!(
            "Aviso: a coleção ativa ainda contém fonte(s) PipeWire ({}), que podem abrir o popup de compartilhamento no Wayland.",
            pw_leftovers.join(", ")
        ));
    }
    let note = if note_parts.is_empty() {
        None
    } else {
        Some(note_parts.join(" "))
    };

    let _ = client.disconnect().await;

    Ok(ObsSceneSetupResult {
        scene_name,
        source_name,
        capture_kind,
        created_scene,
        created_source,
        canvas_fitted,
        audio_configured,
        note,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn never_picks_fullscreen_monitor_capture() {
        let only_screen = vec![
            "monitor_capture".to_string(),
            "xshm_input".to_string(),
            "pipewire-screen-capture-source".to_string(),
        ];
        assert_eq!(pick_game_capture_kind(&only_screen, "auto"), None);
    }

    #[test]
    fn picks_best_game_capture_per_platform() {
        let win = vec!["monitor_capture".into(), "window_capture".into(), "game_capture".into()];
        assert_eq!(pick_game_capture_kind(&win, "auto").as_deref(), Some("game_capture"));

        let linux_vk = vec!["pipewire-window-capture-source".into(), "vkcapture-source".into()];
        assert_eq!(pick_game_capture_kind(&linux_vk, "auto").as_deref(), Some("vkcapture-source"));

        let linux_wayland = vec!["pipewire-screen-capture-source".into(), "pipewire-window-capture-source".into()];
        assert_eq!(pick_game_capture_kind(&linux_wayland, "auto").as_deref(), Some("pipewire-window-capture-source"));

        let linux_x11 = vec!["xshm_input".into(), "xcomposite_input".into()];
        assert_eq!(pick_game_capture_kind(&linux_x11, "auto").as_deref(), Some("xcomposite_input"));
    }
}
