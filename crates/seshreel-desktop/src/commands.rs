use chrono::Utc;
use serde_json::{Value, json};
use seshreel_ai::build_provider;
use seshreel_core::{
    AiConfig, AiTestResult, AppConfig, AudioDeviceInfo, DailyQuotaSummary, Episode, ErrorPayload,
    Game, GameInput, LogEvent, LogFilter, ObsConfig, ObsConnectionInfo, ObsSceneSetupResult,
    RunningProcessCandidate, SanitizedConfig, SecretStore, SystemDiagnosticsInfo,
    VideoFormatOverride, YoutubeAuthStatus,
};
use seshreel_db::Database;
use seshreel_destination::sanitize_filename;
use seshreel_logging::{export_diagnostics_text, export_diagnostics_zip};
use seshreel_obs::{
    ObsWsClient, ensure_game_capture_scene, list_audio_input_devices, sync_microphone_to_obs,
};
use seshreel_pipeline::{SessionCoordinator, detect_media_tools};
use seshreel_watcher::list_running_candidates;
use seshreel_web::{CoordinatorHandle, KNOWN_SECRET_KEYS, SECRET_OBS_PASSWORD};
use std::path::PathBuf;
use std::sync::Arc;
use tauri::State;

pub struct DesktopState {
    pub db: Database,
    pub secrets: Arc<dyn SecretStore>,
    pub coordinator: Arc<SessionCoordinator>,
    pub data_dir: PathBuf,
    pub logs_dir: PathBuf,
}

fn err_payload(err: seshreel_core::AppError) -> ErrorPayload {
    err.to_payload()
}

#[tauri::command]
pub async fn get_health(state: State<'_, DesktopState>) -> Result<Value, ErrorPayload> {
    let recording = state.coordinator.live_status().await;
    let disk = state.coordinator.disk_status().await;
    let app_storage = state.coordinator.app_storage_status().await;
    let cfg = state.db.settings().load_config().unwrap_or_default();
    Ok(json!({
        "status": "ok",
        "version": env!("CARGO_PKG_VERSION"),
        "obs_connected": recording.obs_connected,
        "recording": recording,
        "disk": disk,
        "app_storage": app_storage,
        "wizard_completed": cfg.ui.wizard_completed,
    }))
}

#[tauri::command]
pub async fn get_system_info(
    state: State<'_, DesktopState>,
) -> Result<SystemDiagnosticsInfo, ErrorPayload> {
    let (ffmpeg_available, ffprobe_available) =
        tokio::task::spawn_blocking(detect_media_tools)
            .await
            .unwrap_or((false, false));
    Ok(SystemDiagnosticsInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        data_dir: state.data_dir.display().to_string(),
        logs_dir: state.logs_dir.display().to_string(),
        ffmpeg_available,
        ffprobe_available,
    })
}

#[tauri::command]
pub async fn list_games(state: State<'_, DesktopState>) -> Result<Vec<Game>, ErrorPayload> {
    state.db.games().list().map_err(err_payload)
}

#[tauri::command]
pub async fn create_game(
    state: State<'_, DesktopState>,
    input: GameInput,
) -> Result<Game, ErrorPayload> {
    let game = state.db.games().create(&input).map_err(err_payload)?;
    tracing::info!(module = "watcher", "Jogo cadastrado: {}", game.name);
    Ok(game)
}

#[tauri::command]
pub async fn update_game(
    state: State<'_, DesktopState>,
    id: i64,
    input: GameInput,
) -> Result<Game, ErrorPayload> {
    state.db.games().update(id, &input).map_err(err_payload)
}

#[tauri::command]
pub async fn delete_game(state: State<'_, DesktopState>, id: i64) -> Result<(), ErrorPayload> {
    state.db.games().delete(id).map_err(err_payload)
}

#[tauri::command]
pub async fn list_processes() -> Result<Vec<RunningProcessCandidate>, ErrorPayload> {
    Ok(tokio::task::spawn_blocking(list_running_candidates)
        .await
        .unwrap_or_default())
}

#[tauri::command]
pub async fn get_queue(state: State<'_, DesktopState>) -> Result<Value, ErrorPayload> {
    let recording = state.coordinator.live_status().await;
    let smart_pause = state.coordinator.smart_pause_status().await;
    let items = state.db.episodes().list_queue().map_err(err_payload)?;
    Ok(json!({
        "recording": recording,
        "smart_pause": smart_pause,
        "items": items
    }))
}

#[tauri::command]
pub async fn stop_recording(state: State<'_, DesktopState>) -> Result<Value, ErrorPayload> {
    state
        .coordinator
        .stop_active_recording()
        .await
        .map_err(err_payload)?;
    Ok(json!({ "stopped": true }))
}

#[tauri::command]
pub async fn get_history(state: State<'_, DesktopState>) -> Result<Vec<Episode>, ErrorPayload> {
    state.db.episodes().list_history(100).map_err(err_payload)
}

#[tauri::command]
pub async fn get_quota(state: State<'_, DesktopState>) -> Result<DailyQuotaSummary, ErrorPayload> {
    let cfg = state.db.settings().load_config().unwrap_or_default();
    let date = Utc::now().format("%Y-%m-%d").to_string();
    state
        .db
        .quota()
        .daily_summary(&date, cfg.destination.youtube_daily_quota_limit)
        .map_err(err_payload)
}

#[tauri::command]
pub async fn get_logs(
    state: State<'_, DesktopState>,
    level: Option<String>,
    module: Option<String>,
    search: Option<String>,
    limit: Option<usize>,
) -> Result<Vec<LogEvent>, ErrorPayload> {
    state
        .db
        .logs()
        .query(&LogFilter {
            level,
            module,
            search,
            limit,
        })
        .map_err(err_payload)
}

#[tauri::command]
pub async fn get_settings(state: State<'_, DesktopState>) -> Result<SanitizedConfig, ErrorPayload> {
    let cfg = state.db.settings().load_config().map_err(err_payload)?;
    let configured = state.secrets.list_configured_keys(KNOWN_SECRET_KEYS);
    Ok(cfg.sanitized(configured))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn save_settings(
    state: State<'_, DesktopState>,
    config: AppConfig,
    obs_password: Option<String>,
    ai_api_key: Option<String>,
    webhook_url: Option<String>,
) -> Result<SanitizedConfig, ErrorPayload> {
    state
        .db
        .settings()
        .save_config(&config)
        .map_err(err_payload)?;

    if let Some(pwd) = obs_password.filter(|s| !s.is_empty()) {
        state
            .secrets
            .set(SECRET_OBS_PASSWORD, &pwd)
            .map_err(err_payload)?;
    }
    if let Some(key) = ai_api_key.filter(|s| !s.is_empty()) {
        state
            .secrets
            .set("ai_api_key", &key)
            .map_err(err_payload)?;
    }
    if let Some(url) = webhook_url.filter(|s| !s.is_empty()) {
        state
            .secrets
            .set("webhook_url", &url)
            .map_err(err_payload)?;
    }

    let obs_pwd = state.secrets.get(SECRET_OBS_PASSWORD).ok().flatten();
    sync_microphone_to_obs(&config.obs, obs_pwd.as_deref()).await;

    tracing::info!(module = "system", "Ajustes salvos.");
    let configured = state.secrets.list_configured_keys(KNOWN_SECRET_KEYS);
    Ok(config.sanitized(configured))
}

#[tauri::command]
pub async fn test_obs(
    state: State<'_, DesktopState>,
    host: String,
    port: u16,
    password: Option<String>,
    silent: Option<bool>,
) -> Result<ObsConnectionInfo, ErrorPayload> {
    let saved_pwd = state.secrets.get(SECRET_OBS_PASSWORD).ok().flatten();
    let effective_pwd = password.filter(|s| !s.is_empty()).or(saved_pwd);
    let is_silent = silent.unwrap_or(false);
    let cfg = ObsConfig {
        host,
        port,
        ..ObsConfig::default()
    };

    match ObsWsClient::test_connection(&cfg, effective_pwd.as_deref()).await {
        Ok(info) => {
            if !is_silent {
                tracing::info!(
                    module = "obs",
                    "Teste OBS OK: {} (WS {})",
                    info.obs_version,
                    info.websocket_version
                );
            }
            Ok(info)
        }
        Err(e) => {
            if !is_silent {
                tracing::error!(
                    module = "obs",
                    error_code = %e.code,
                    suggested_action = %e.suggested_action,
                    "{}",
                    e.root_cause
                );
            }
            Err(e.to_payload())
        }
    }
}

#[tauri::command]
pub async fn export_diagnostics(state: State<'_, DesktopState>) -> Result<Vec<u8>, ErrorPayload> {
    let config = state.db.settings().load_config().map_err(err_payload)?;
    let configured = state.secrets.list_configured_keys(KNOWN_SECRET_KEYS);
    let sanitized = config.sanitized(configured);
    let events = state
        .db
        .logs()
        .query(&LogFilter {
            limit: Some(500),
            ..LogFilter::default()
        })
        .unwrap_or_default();
    export_diagnostics_zip(&sanitized, &events, &state.logs_dir).map_err(err_payload)
}

#[tauri::command]
pub async fn get_diagnostics_text(state: State<'_, DesktopState>) -> Result<String, ErrorPayload> {
    let config = state.db.settings().load_config().map_err(err_payload)?;
    let configured = state.secrets.list_configured_keys(KNOWN_SECRET_KEYS);
    let sanitized = config.sanitized(configured);
    let events = state
        .db
        .logs()
        .query(&LogFilter {
            limit: Some(500),
            ..LogFilter::default()
        })
        .unwrap_or_default();
    Ok(export_diagnostics_text(&sanitized, &events))
}

#[tauri::command]
pub async fn save_diagnostics_to_path(
    state: State<'_, DesktopState>,
    path: String,
) -> Result<Value, ErrorPayload> {
    let config = state.db.settings().load_config().map_err(err_payload)?;
    let configured = state.secrets.list_configured_keys(KNOWN_SECRET_KEYS);
    let sanitized = config.sanitized(configured);
    let events = state
        .db
        .logs()
        .query(&LogFilter {
            limit: Some(500),
            ..LogFilter::default()
        })
        .unwrap_or_default();
    let bytes = export_diagnostics_zip(&sanitized, &events, &state.logs_dir).map_err(err_payload)?;
    std::fs::write(&path, &bytes).map_err(|e| {
        seshreel_core::AppError::storage(
            "diagnostics_save_failed",
            format!("Falha ao salvar diagnóstico em '{path}': {e}"),
            "Escolha outra pasta com permissão de escrita.",
        )
        .to_payload()
    })?;
    Ok(json!({ "saved": true, "path": path }))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn test_ai(
    state: State<'_, DesktopState>,
    config: AiConfig,
    api_key: Option<String>,
) -> Result<AiTestResult, ErrorPayload> {
    let saved = state.secrets.get("ai_api_key").ok().flatten();
    let effective_key = api_key.filter(|s| !s.trim().is_empty()).or(saved);
    let provider = build_provider(&config, effective_key);
    match provider.test_connection().await {
        Ok(res) => {
            tracing::info!(
                module = "ai",
                "Teste IA OK: {} ({}ms)",
                res.model,
                res.latency_ms
            );
            Ok(res)
        }
        Err(e) => {
            tracing::error!(
                module = "ai",
                error_code = %e.code,
                suggested_action = %e.suggested_action,
                "{}",
                e.root_cause
            );
            Err(e.to_payload())
        }
    }
}

#[tauri::command(rename_all = "snake_case")]
pub async fn list_ai_models(
    state: State<'_, DesktopState>,
    config: AiConfig,
    api_key: Option<String>,
) -> Result<Vec<String>, ErrorPayload> {
    let saved = state.secrets.get("ai_api_key").ok().flatten();
    let effective_key = api_key.filter(|s| !s.trim().is_empty()).or(saved);
    let provider = seshreel_ai::ApiAiProvider::new(
        config.api_provider_preset,
        config.api_base_url,
        config.api_model,
        effective_key,
    );
    provider.list_models().await.map_err(err_payload)
}

#[tauri::command]
pub async fn setup_obs_scene(
    state: State<'_, DesktopState>,
    config: ObsConfig,
) -> Result<ObsSceneSetupResult, ErrorPayload> {
    let saved_pwd = state.secrets.get(SECRET_OBS_PASSWORD).ok().flatten();
    match ensure_game_capture_scene(&config, saved_pwd.as_deref()).await {
        Ok(res) => {
            tracing::info!(
                module = "obs",
                "Cena OBS configurada: {} ({})",
                res.scene_name,
                res.capture_kind
            );
            Ok(res)
        }
        Err(e) => {
            tracing::error!(
                module = "obs",
                error_code = %e.code,
                suggested_action = %e.suggested_action,
                "{}",
                e.root_cause
            );
            Err(e.to_payload())
        }
    }
}

#[tauri::command(rename_all = "snake_case")]
pub async fn start_manual_recording(
    state: State<'_, DesktopState>,
    game_id: i64,
) -> Result<Value, ErrorPayload> {
    let session_id = state
        .coordinator
        .start_manual_recording(game_id)
        .await
        .map_err(err_payload)?;
    Ok(json!({ "started": true, "session_id": session_id }))
}

#[tauri::command]
pub async fn retry_episode(
    state: State<'_, DesktopState>,
    id: String,
) -> Result<Value, ErrorPayload> {
    state
        .coordinator
        .retry_episode_ai(&id)
        .await
        .map_err(err_payload)?;
    Ok(json!({ "queued": true }))
}

#[tauri::command]
pub async fn publish_without_ai(
    state: State<'_, DesktopState>,
    id: String,
) -> Result<Value, ErrorPayload> {
    state
        .coordinator
        .publish_episode_without_ai(&id)
        .await
        .map_err(err_payload)?;
    Ok(json!({ "queued": true }))
}

#[tauri::command]
pub async fn get_game_memory(
    state: State<'_, DesktopState>,
    id: i64,
) -> Result<Option<Episode>, ErrorPayload> {
    state
        .db
        .episodes()
        .last_episode_for_game(id)
        .map_err(err_payload)
}

#[tauri::command]
pub async fn open_game_folder(
    state: State<'_, DesktopState>,
    id: i64,
) -> Result<Value, ErrorPayload> {
    let game = state
        .db
        .games()
        .get(id)
        .map_err(err_payload)?
        .ok_or_else(|| {
            seshreel_core::AppError::storage("game_not_found", "Jogo não encontrado", "Recarregue.")
                .to_payload()
        })?;
    let cfg = state.db.settings().load_config().unwrap_or_default();
    let base = cfg
        .destination
        .local_output_dir
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| state.data_dir.join("recordings"));
    let folder = game
        .local_folder_name
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(sanitize_filename)
        .unwrap_or_else(|| sanitize_filename(&game.name));
    let target = base.join(folder);
    let _ = std::fs::create_dir_all(&target);
    let _ = open::that(&target);
    Ok(json!({ "opened": true, "path": target.display().to_string() }))
}

#[tauri::command]
pub async fn clear_logs(state: State<'_, DesktopState>) -> Result<Value, ErrorPayload> {
    let deleted = state.db.logs().clear().map_err(err_payload)?;
    Ok(json!({ "deleted": deleted }))
}

#[tauri::command]
pub async fn list_audio_devices(
    state: State<'_, DesktopState>,
) -> Result<Vec<AudioDeviceInfo>, ErrorPayload> {
    let cfg = state.db.settings().load_config().unwrap_or_default();
    let saved_pwd = state.secrets.get(SECRET_OBS_PASSWORD).ok().flatten();
    Ok(list_audio_input_devices(&cfg.obs, saved_pwd.as_deref()).await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn approve_episode(
    state: State<'_, DesktopState>,
    id: String,
    title: Option<String>,
    description: Option<String>,
) -> Result<Value, ErrorPayload> {
    state
        .coordinator
        .approve_episode(&id, title, description)
        .await
        .map_err(err_payload)?;
    Ok(json!({ "approved": true }))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn test_notification(
    state: State<'_, DesktopState>,
    config: seshreel_core::NotificationConfig,
    webhook_url: Option<String>,
) -> Result<Value, ErrorPayload> {
    let message = state
        .coordinator
        .test_notifications(&config, webhook_url.as_deref())
        .await
        .map_err(err_payload)?;
    Ok(json!({ "message": message }))
}

#[tauri::command]
pub async fn install_ffmpeg(state: State<'_, DesktopState>) -> Result<Value, ErrorPayload> {
    let bin_dir = state
        .coordinator
        .install_portable_ffmpeg()
        .await
        .map_err(err_payload)?;
    Ok(json!({ "installed": true, "bin_dir": bin_dir }))
}

#[tauri::command(rename_all = "snake_case")]
#[allow(clippy::too_many_arguments)]
pub async fn import_video(
    state: State<'_, DesktopState>,
    file_path: String,
    game_id: Option<i64>,
    user_context: Option<String>,
    video_format: Option<VideoFormatOverride>,
    copy_into_imports: Option<bool>,
    upload_mode: Option<seshreel_core::UploadProcessingMode>,
    use_ai: Option<bool>,
    custom_title: Option<String>,
    custom_thumbnail_path: Option<String>,
    skip_thumbnail: Option<bool>,
    privacy_override: Option<seshreel_core::YoutubePrivacy>,
    review_before_publish: Option<bool>,
) -> Result<Value, ErrorPayload> {
    let options = seshreel_core::ImportVideoOptions {
        game_id,
        user_context,
        video_format: video_format.unwrap_or_default(),
        copy_into_imports: copy_into_imports.unwrap_or(false),
        upload_mode: upload_mode.unwrap_or_default(),
        use_ai: use_ai.unwrap_or(true),
        custom_title,
        custom_thumbnail_path,
        skip_thumbnail: skip_thumbnail.unwrap_or(false),
        privacy_override,
        review_before_publish,
    };
    let ep_id = state
        .coordinator
        .import_video_path(PathBuf::from(file_path.trim()), options)
        .await
        .map_err(err_payload)?;
    Ok(json!({ "imported": true, "episode_id": ep_id }))
}

#[tauri::command]
pub async fn cleanup_uploaded_files(state: State<'_, DesktopState>) -> Result<Value, ErrorPayload> {
    let (removed, freed_bytes) = state
        .coordinator
        .cleanup_uploaded_files()
        .await
        .map_err(err_payload)?;
    Ok(json!({
        "removed_count": removed,
        "freed_bytes": freed_bytes,
        "freed_gb": freed_bytes as f64 / (1024.0 * 1024.0 * 1024.0),
    }))
}

#[tauri::command]
pub async fn get_youtube_status(
    state: State<'_, DesktopState>,
) -> Result<YoutubeAuthStatus, ErrorPayload> {
    Ok(state.coordinator.youtube_status().await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn save_youtube_credentials(
    state: State<'_, DesktopState>,
    client_json: Option<String>,
    client_id: Option<String>,
    client_secret: Option<String>,
) -> Result<YoutubeAuthStatus, ErrorPayload> {
    state
        .coordinator
        .save_youtube_credentials(client_json, client_id, client_secret)
        .await
        .map_err(err_payload)
}

#[tauri::command]
pub async fn start_youtube_auth(
    state: State<'_, DesktopState>,
) -> Result<YoutubeAuthStatus, ErrorPayload> {
    state
        .coordinator
        .start_youtube_auth()
        .await
        .map_err(err_payload)
}

#[tauri::command]
pub async fn disconnect_youtube(state: State<'_, DesktopState>) -> Result<Value, ErrorPayload> {
    state
        .coordinator
        .disconnect_youtube()
        .await
        .map_err(err_payload)?;
    Ok(json!({ "disconnected": true }))
}
