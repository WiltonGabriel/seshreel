use crate::state::{WebState, app_error_response};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use serde::Deserialize;
use std::path::PathBuf;

#[derive(Deserialize)]
pub struct RecoverableFilePayload {
    pub file_path: String,
}

#[derive(Deserialize)]
pub struct MergeRecoverablePayload {
    pub file_paths: Vec<String>,
    #[serde(default)]
    pub game_id: Option<i64>,
    #[serde(default)]
    pub delete_originals: bool,
}

pub async fn open_recoverable_file(
    State(state): State<WebState>,
    Json(payload): Json<RecoverableFilePayload>,
) -> Response {
    match state
        .coordinator
        .open_recoverable_file(PathBuf::from(payload.file_path.trim()))
        .await
    {
        Ok(()) => (StatusCode::OK, Json(serde_json::json!({ "opened": true }))).into_response(),
        Err(e) => app_error_response(e),
    }
}

pub async fn delete_recoverable_file(
    State(state): State<WebState>,
    Json(payload): Json<RecoverableFilePayload>,
) -> Response {
    match state
        .coordinator
        .delete_recoverable_file(PathBuf::from(payload.file_path.trim()))
        .await
    {
        Ok(()) => (StatusCode::OK, Json(serde_json::json!({ "deleted": true }))).into_response(),
        Err(e) => app_error_response(e),
    }
}

pub async fn merge_recoverable_recordings(
    State(state): State<WebState>,
    Json(payload): Json<MergeRecoverablePayload>,
) -> Response {
    let paths: Vec<PathBuf> = payload
        .file_paths
        .into_iter()
        .map(|s| PathBuf::from(s.trim()))
        .collect();
    match state
        .coordinator
        .merge_recoverable_recordings(paths, payload.game_id, payload.delete_originals)
        .await
    {
        Ok(episode_id) => (
            StatusCode::OK,
            Json(serde_json::json!({ "merged": true, "episode_id": episode_id })),
        )
            .into_response(),
        Err(e) => app_error_response(e),
    }
}
