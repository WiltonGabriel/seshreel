use super::{DesktopState, err_payload};
use crate::autostart;
use serde_json::{Value, json};
use seshreel_ai::build_provider;
use seshreel_core::{
    AiConfig, AiTestResult, AppConfig, AudioDeviceInfo, ErrorPayload, NotificationConfig,
    ObsConfig, ObsConnectionInfo, ObsSceneSetupResult, SanitizedConfig, TestRecordingResult,
};
use seshreel_obs::{
    ObsWsClient, ensure_game_capture_scene, list_audio_input_devices, sync_microphone_to_obs,
};
use seshreel_web::{CoordinatorHandle, KNOWN_SECRET_KEYS, SECRET_OBS_PASSWORD};
use tauri::State;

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

    autostart::sync_autostart(config.ui.launch_at_login);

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
                if e.code == "obs_not_running" {
                    tracing::info!(module = "obs", "{}", e.root_cause);
                } else {
                    tracing::error!(
                        module = "obs",
                        error_code = %e.code,
                        suggested_action = %e.suggested_action,
                        "{}",
                        e.root_cause
                    );
                }
            }
            Err(e.to_payload())
        }
    }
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
            if matches!(e.code.as_str(), "ai_rate_limited" | "ai_cli_quota_exceeded") {
                let usage_date = chrono::Local::now().format("%Y-%m-%d").to_string();
                let (provider, model) = match config.provider {
                    seshreel_core::AiProviderKind::Api => ("api", config.api_model.as_str()),
                    seshreel_core::AiProviderKind::Cli => ("cli", config.cli_command.as_str()),
                };
                let _ = state.db.quota().record_ai_usage(
                    &usage_date,
                    provider,
                    model,
                    "test",
                    None,
                    0,
                    0,
                    0,
                    false,
                    "quota_exceeded",
                    Some(&e.code),
                    Some(&e.root_cause),
                );
            }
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

#[tauri::command]
pub async fn list_audio_devices(
    state: State<'_, DesktopState>,
) -> Result<Vec<AudioDeviceInfo>, ErrorPayload> {
    let cfg = state.db.settings().load_config().unwrap_or_default();
    let saved_pwd = state.secrets.get(SECRET_OBS_PASSWORD).ok().flatten();
    Ok(list_audio_input_devices(&cfg.obs, saved_pwd.as_deref()).await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn test_notification(
    state: State<'_, DesktopState>,
    config: NotificationConfig,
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
pub async fn test_obs_recording(
    state: State<'_, DesktopState>,
) -> Result<TestRecordingResult, ErrorPayload> {
    state
        .coordinator
        .test_obs_recording()
        .await
        .map_err(err_payload)
}
