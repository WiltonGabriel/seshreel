use super::{DesktopState, err_payload};
use serde_json::{Value, json};
use seshreel_core::{ErrorPayload, YoutubeAuthStatus};
use seshreel_web::CoordinatorHandle;
use tauri::State;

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
