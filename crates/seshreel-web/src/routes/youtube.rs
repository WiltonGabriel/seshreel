use crate::state::{WebState, app_error_response};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct SaveYoutubeCredentialsPayload {
    #[serde(default)]
    pub client_json: Option<String>,
    #[serde(default)]
    pub client_id: Option<String>,
    #[serde(default)]
    pub client_secret: Option<String>,
}

pub async fn get_status(State(state): State<WebState>) -> Response {
    let status = state.coordinator.youtube_status().await;
    (StatusCode::OK, Json(status)).into_response()
}

pub async fn save_credentials(
    State(state): State<WebState>,
    Json(payload): Json<SaveYoutubeCredentialsPayload>,
) -> Response {
    match state
        .coordinator
        .save_youtube_credentials(payload.client_json, payload.client_id, payload.client_secret)
        .await
    {
        Ok(status) => (StatusCode::OK, Json(status)).into_response(),
        Err(e) => app_error_response(e),
    }
}

pub async fn start_auth(State(state): State<WebState>) -> Response {
    match state.coordinator.start_youtube_auth().await {
        Ok(status) => (StatusCode::OK, Json(status)).into_response(),
        Err(e) => app_error_response(e),
    }
}

pub async fn disconnect(State(state): State<WebState>) -> Response {
    match state.coordinator.disconnect_youtube().await {
        Ok(()) => (StatusCode::OK, Json(serde_json::json!({ "disconnected": true }))).into_response(),
        Err(e) => app_error_response(e),
    }
}
