use crate::state::{WebState, app_error_response};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct HookSessionStart {
    pub game_name: String,
    #[serde(default)]
    pub executable: Option<String>,
}

#[derive(Deserialize)]
pub struct HookSessionEnd {
    pub game_name: String,
}

pub async fn session_start(
    State(state): State<WebState>,
    Json(payload): Json<HookSessionStart>,
) -> Response {
    match state
        .coordinator
        .start_cli_session(&payload.game_name, payload.executable.as_deref())
        .await
    {
        Ok(session_id) if session_id == "recording_disabled" => (
            StatusCode::OK,
            Json(serde_json::json!({ "started": false, "reason": "recording_disabled" })),
        )
            .into_response(),
        Ok(session_id) => (
            StatusCode::OK,
            Json(serde_json::json!({ "started": true, "session_id": session_id })),
        )
            .into_response(),
        Err(e) => app_error_response(e),
    }
}

pub async fn session_end(
    State(state): State<WebState>,
    Json(payload): Json<HookSessionEnd>,
) -> Response {
    match state.coordinator.end_cli_session(&payload.game_name).await {
        Ok(()) => (StatusCode::OK, Json(serde_json::json!({ "ended": true }))).into_response(),
        Err(e) => app_error_response(e),
    }
}
