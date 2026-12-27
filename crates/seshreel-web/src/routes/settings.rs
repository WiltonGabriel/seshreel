use crate::state::{KNOWN_SECRET_KEYS, SECRET_OBS_PASSWORD, WebState, app_error_response};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use seshreel_ai::build_provider;
use seshreel_core::{AiConfig, AppConfig, ObsConfig};
use seshreel_obs::{
    ObsWsClient, ensure_game_capture_scene, list_audio_input_devices, sync_microphone_to_obs,
};

#[derive(Deserialize)]
pub struct SaveSettingsPayload {
    pub config: AppConfig,
    #[serde(default)]
    pub obs_password: Option<String>,
    #[serde(default)]
    pub ai_api_key: Option<String>,
    #[serde(default)]
    pub webhook_url: Option<String>,
}

#[derive(Deserialize)]
pub struct TestObsPayload {
    pub host: String,
    pub port: u16,
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default)]
    pub silent: bool,
}

pub async fn get_settings(State(state): State<WebState>) -> Response {
    match state.db.settings().load_config() {
        Ok(cfg) => {
            let configured = state.secrets.list_configured_keys(KNOWN_SECRET_KEYS);
            (StatusCode::OK, Json(cfg.sanitized(configured))).into_response()
        }
        Err(e) => app_error_response(e),
    }
}

pub async fn save_settings(
    State(state): State<WebState>,
    Json(payload): Json<SaveSettingsPayload>,
) -> Response {
    if let Err(e) = state.db.settings().save_config(&payload.config) {
        return app_error_response(e);
    }

    if let Some(pwd) = payload.obs_password.filter(|s| !s.is_empty())
        && let Err(e) = state.secrets.set(SECRET_OBS_PASSWORD, &pwd)
    {
        return app_error_response(e);
    }

    if let Some(key) = payload.ai_api_key.filter(|s| !s.is_empty())
        && let Err(e) = state.secrets.set("ai_api_key", &key)
    {
        return app_error_response(e);
    }

    if let Some(url) = payload.webhook_url.filter(|s| !s.is_empty())
        && let Err(e) = state.secrets.set("webhook_url", &url)
    {
        return app_error_response(e);
    }

    let obs_pwd = state.secrets.get(SECRET_OBS_PASSWORD).ok().flatten();
    sync_microphone_to_obs(&payload.config.obs, obs_pwd.as_deref()).await;

    let configured = state.secrets.list_configured_keys(KNOWN_SECRET_KEYS);
    tracing::info!(module = "system", "Ajustes salvos.");
    (
        StatusCode::OK,
        Json(payload.config.sanitized(configured)),
    )
        .into_response()
}

pub async fn test_obs(
    State(state): State<WebState>,
    Json(payload): Json<TestObsPayload>,
) -> Response {
    let saved_pwd = state.secrets.get(SECRET_OBS_PASSWORD).ok().flatten();
    let password = payload
        .password
        .filter(|s| !s.is_empty())
        .or(saved_pwd);

    let cfg = ObsConfig {
        host: payload.host,
        port: payload.port,
        ..ObsConfig::default()
    };

    match ObsWsClient::test_connection(&cfg, password.as_deref()).await {
        Ok(info) => {
            if !payload.silent {
                tracing::info!(
                    module = "obs",
                    "Teste OBS OK: {} (WS {})",
                    info.obs_version,
                    info.websocket_version
                );
            }
            (StatusCode::OK, Json(info)).into_response()
        }
        Err(e) => {
            if !payload.silent {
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
            app_error_response(e)
        }
    }
}

#[derive(Deserialize)]
pub struct TestAiPayload {
    pub config: AiConfig,
    #[serde(default)]
    pub api_key: Option<String>,
}

pub async fn test_ai(State(state): State<WebState>, Json(payload): Json<TestAiPayload>) -> Response {
    let saved_key = state.secrets.get("ai_api_key").ok().flatten();
    let api_key = payload
        .api_key
        .filter(|s| !s.trim().is_empty())
        .or(saved_key);

    let provider = build_provider(&payload.config, api_key);
    match provider.test_connection().await {
        Ok(result) => {
            tracing::info!(
                module = "ai",
                "Teste IA OK: {} ({}ms)",
                result.model,
                result.latency_ms
            );
            (StatusCode::OK, Json(result)).into_response()
        }
        Err(e) => {
            if matches!(e.code.as_str(), "ai_rate_limited" | "ai_cli_quota_exceeded") {
                let usage_date = chrono::Local::now().format("%Y-%m-%d").to_string();
                let (provider, model) = match payload.config.provider {
                    seshreel_core::AiProviderKind::Api => ("api", payload.config.api_model.as_str()),
                    seshreel_core::AiProviderKind::Cli => ("cli", payload.config.cli_command.as_str()),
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
            app_error_response(e)
        }
    }
}

pub async fn list_ai_models(
    State(state): State<WebState>,
    Json(payload): Json<TestAiPayload>,
) -> Response {
    let saved_key = state.secrets.get("ai_api_key").ok().flatten();
    let api_key = payload
        .api_key
        .filter(|s| !s.trim().is_empty())
        .or(saved_key);

    let provider = seshreel_ai::ApiAiProvider::new(
        payload.config.api_provider_preset,
        payload.config.api_base_url,
        payload.config.api_model,
        api_key,
    );
    match provider.list_models().await {
        Ok(models) => (StatusCode::OK, Json(serde_json::json!({ "models": models }))).into_response(),
        Err(e) => app_error_response(e),
    }
}

pub async fn setup_obs_scene(
    State(state): State<WebState>,
    Json(config): Json<ObsConfig>,
) -> Response {
    let saved_pwd = state.secrets.get(SECRET_OBS_PASSWORD).ok().flatten();
    match ensure_game_capture_scene(&config, saved_pwd.as_deref()).await {
        Ok(result) => {
            tracing::info!(
                module = "obs",
                "Cena OBS configurada: {} ({})",
                result.scene_name,
                result.capture_kind
            );
            (StatusCode::OK, Json(result)).into_response()
        }
        Err(e) => {
            tracing::error!(
                module = "obs",
                error_code = %e.code,
                suggested_action = %e.suggested_action,
                "{}",
                e.root_cause
            );
            app_error_response(e)
        }
    }
}

pub async fn list_audio_devices(State(state): State<WebState>) -> Response {
    let cfg = state.db.settings().load_config().unwrap_or_default();
    let saved_pwd = state.secrets.get(SECRET_OBS_PASSWORD).ok().flatten();
    let devices = list_audio_input_devices(&cfg.obs, saved_pwd.as_deref()).await;
    (StatusCode::OK, Json(devices)).into_response()
}

#[derive(Deserialize)]
pub struct TestNotificationPayload {
    pub config: seshreel_core::NotificationConfig,
    #[serde(default)]
    pub webhook_url: Option<String>,
}

pub async fn test_notification(
    State(state): State<WebState>,
    Json(payload): Json<TestNotificationPayload>,
) -> Response {
    match state
        .coordinator
        .test_notifications(&payload.config, payload.webhook_url.as_deref())
        .await
    {
        Ok(message) => (StatusCode::OK, Json(serde_json::json!({ "message": message }))).into_response(),
        Err(e) => app_error_response(e),
    }
}

pub async fn test_obs_recording(State(state): State<WebState>) -> Response {
    match state.coordinator.test_obs_recording().await {
        Ok(result) => (StatusCode::OK, Json(result)).into_response(),
        Err(e) => app_error_response(e),
    }
}
