use crate::state::{WebState, app_error_response};
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use seshreel_core::GameInput;
use seshreel_destination::sanitize_filename;
use seshreel_watcher::list_running_candidates;
use std::path::PathBuf;

pub async fn list_games(State(state): State<WebState>) -> Response {
    match state.db.games().list() {
        Ok(games) => (StatusCode::OK, Json(games)).into_response(),
        Err(e) => app_error_response(e),
    }
}

pub async fn create_game(State(state): State<WebState>, Json(input): Json<GameInput>) -> Response {
    match state.db.games().create(&input) {
        Ok(game) => {
            tracing::info!(module = "watcher", "Jogo cadastrado: {}", game.name);
            (StatusCode::CREATED, Json(game)).into_response()
        }
        Err(e) => app_error_response(e),
    }
}

pub async fn update_game(
    State(state): State<WebState>,
    Path(id): Path<i64>,
    Json(input): Json<GameInput>,
) -> Response {
    match state.db.games().update(id, &input) {
        Ok(game) => (StatusCode::OK, Json(game)).into_response(),
        Err(e) => app_error_response(e),
    }
}

pub async fn delete_game(State(state): State<WebState>, Path(id): Path<i64>) -> Response {
    match state.db.games().delete(id) {
        Ok(()) => StatusCode::NO_CONTENT.into_response(),
        Err(e) => app_error_response(e),
    }
}

pub async fn list_processes() -> Response {
    let candidates = tokio::task::spawn_blocking(list_running_candidates)
        .await
        .unwrap_or_default();
    (StatusCode::OK, Json(candidates)).into_response()
}

pub async fn get_game_memory(State(state): State<WebState>, Path(id): Path<i64>) -> Response {
    match state.db.episodes().last_episode_for_game(id) {
        Ok(ep) => (StatusCode::OK, Json(ep)).into_response(),
        Err(e) => app_error_response(e),
    }
}

pub async fn open_game_folder(State(state): State<WebState>, Path(id): Path<i64>) -> Response {
    let game = match state.db.games().get(id) {
        Ok(Some(g)) => g,
        Ok(None) => return StatusCode::NOT_FOUND.into_response(),
        Err(e) => return app_error_response(e),
    };
    let cfg = state.db.settings().load_config().unwrap_or_default();
    let base = cfg
        .destination
        .local_output_dir
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            state
                .logs_dir
                .parent()
                .map(|p| p.join("recordings"))
                .unwrap_or_else(|| PathBuf::from("."))
        });
    let folder = game
        .local_folder_name
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(sanitize_filename)
        .unwrap_or_else(|| sanitize_filename(&game.name));
    let target = base.join(folder);
    let _ = std::fs::create_dir_all(&target);
    let _ = open::that(&target);
    (
        StatusCode::OK,
        Json(serde_json::json!({ "opened": true, "path": target.display().to_string() })),
    )
        .into_response()
}
