use crate::state::{WebState, app_error_response};
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use chrono::Utc;
use serde::Deserialize;

#[derive(Deserialize)]
pub struct StartRecordingPayload {
    pub game_id: i64,
}

pub async fn get_queue(State(state): State<WebState>) -> Response {
    let recording = state.coordinator.live_status().await;
    let smart_pause = state.coordinator.smart_pause_status().await;
    let items = match state.db.episodes().list_queue() {
        Ok(list) => list,
        Err(e) => return app_error_response(e),
    };
    (
        StatusCode::OK,
        Json(serde_json::json!({
            "recording": recording,
            "smart_pause": smart_pause,
            "items": items
        })),
    )
        .into_response()
}

#[derive(Deserialize)]
pub struct ApproveEpisodePayload {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
}

pub async fn approve_episode(
    State(state): State<WebState>,
    Path(id): Path<String>,
    Json(payload): Json<ApproveEpisodePayload>,
) -> Response {
    match state
        .coordinator
        .approve_episode(&id, payload.title, payload.description)
        .await
    {
        Ok(()) => (StatusCode::OK, Json(serde_json::json!({ "approved": true }))).into_response(),
        Err(e) => app_error_response(e),
    }
}

pub async fn stop_recording(State(state): State<WebState>) -> Response {
    match state.coordinator.stop_active_recording().await {
        Ok(()) => (StatusCode::OK, Json(serde_json::json!({ "stopped": true }))).into_response(),
        Err(e) => app_error_response(e),
    }
}

pub async fn start_recording(
    State(state): State<WebState>,
    Json(payload): Json<StartRecordingPayload>,
) -> Response {
    match state.coordinator.start_manual_recording(payload.game_id).await {
        Ok(session_id) => (
            StatusCode::OK,
            Json(serde_json::json!({ "started": true, "session_id": session_id })),
        )
            .into_response(),
        Err(e) => app_error_response(e),
    }
}

pub async fn retry_episode(State(state): State<WebState>, Path(id): Path<String>) -> Response {
    match state.coordinator.retry_episode_ai(&id).await {
        Ok(()) => (StatusCode::OK, Json(serde_json::json!({ "queued": true }))).into_response(),
        Err(e) => app_error_response(e),
    }
}

pub async fn publish_without_ai(State(state): State<WebState>, Path(id): Path<String>) -> Response {
    match state.coordinator.publish_episode_without_ai(&id).await {
        Ok(()) => (StatusCode::OK, Json(serde_json::json!({ "queued": true }))).into_response(),
        Err(e) => app_error_response(e),
    }
}

pub async fn get_history(State(state): State<WebState>) -> Response {
    match state.db.episodes().list_history(100) {
        Ok(items) => (StatusCode::OK, Json(items)).into_response(),
        Err(e) => app_error_response(e),
    }
}

pub async fn get_quota(State(state): State<WebState>) -> Response {
    let cfg = state.db.settings().load_config().unwrap_or_default();
    let date = Utc::now().format("%Y-%m-%d").to_string();
    match state
        .db
        .quota()
        .daily_summary(&date, cfg.destination.youtube_daily_quota_limit)
    {
        Ok(summary) => (StatusCode::OK, Json(summary)).into_response(),
        Err(e) => app_error_response(e),
    }
}

pub async fn scan_recoverable_recordings(State(state): State<WebState>) -> Response {
    match state.coordinator.scan_recoverable_recordings().await {
        Ok(items) => (StatusCode::OK, Json(items)).into_response(),
        Err(e) => app_error_response(e),
    }
}
