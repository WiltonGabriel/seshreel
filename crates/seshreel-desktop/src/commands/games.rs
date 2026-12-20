use super::{DesktopState, err_payload};
use serde_json::{Value, json};
use seshreel_core::{Episode, ErrorPayload, Game, GameInput, RunningProcessCandidate};
use seshreel_destination::sanitize_filename;
use seshreel_watcher::list_running_candidates;
use std::path::PathBuf;
use tauri::State;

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
