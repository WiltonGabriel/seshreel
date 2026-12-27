use super::{DesktopState, err_payload};
use serde_json::{Value, json};
use seshreel_core::ErrorPayload;
use seshreel_web::CoordinatorHandle;
use std::path::PathBuf;
use tauri::State;

#[tauri::command(rename_all = "snake_case")]
pub async fn open_recoverable_file(
    state: State<'_, DesktopState>,
    file_path: String,
) -> Result<Value, ErrorPayload> {
    state
        .coordinator
        .open_recoverable_file(PathBuf::from(file_path.trim()))
        .await
        .map_err(err_payload)?;
    Ok(json!({ "opened": true }))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn delete_recoverable_file(
    state: State<'_, DesktopState>,
    file_path: String,
) -> Result<Value, ErrorPayload> {
    state
        .coordinator
        .delete_recoverable_file(PathBuf::from(file_path.trim()))
        .await
        .map_err(err_payload)?;
    Ok(json!({ "deleted": true }))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn merge_recoverable_recordings(
    state: State<'_, DesktopState>,
    file_paths: Vec<String>,
    game_id: Option<i64>,
    delete_originals: Option<bool>,
) -> Result<Value, ErrorPayload> {
    let paths: Vec<PathBuf> = file_paths
        .into_iter()
        .map(|s| PathBuf::from(s.trim()))
        .collect();
    let episode_id = state
        .coordinator
        .merge_recoverable_recordings(paths, game_id, delete_originals.unwrap_or(false))
        .await
        .map_err(err_payload)?;
    Ok(json!({ "merged": true, "episode_id": episode_id }))
}
