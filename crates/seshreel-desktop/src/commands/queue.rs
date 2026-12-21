use super::{DesktopState, err_payload};
use chrono::Utc;
use serde_json::{Value, json};
use seshreel_core::{
    DailyQuotaSummary, Episode, ErrorPayload, ImportVideoOptions, RecoverableRecording,
    UploadProcessingMode, VideoFormatOverride, YoutubePrivacy,
};
use seshreel_web::CoordinatorHandle;
use std::path::PathBuf;
use tauri::State;

#[tauri::command]
pub async fn get_queue(state: State<'_, DesktopState>) -> Result<Value, ErrorPayload> {
    let recording = state.coordinator.live_status().await;
    let smart_pause = state.coordinator.smart_pause_status().await;
    let items = state.db.episodes().list_queue().map_err(err_payload)?;
    Ok(json!({
        "recording": recording,
        "smart_pause": smart_pause,
        "items": items
    }))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn start_manual_recording(
    state: State<'_, DesktopState>,
    game_id: i64,
) -> Result<Value, ErrorPayload> {
    let session_id = state
        .coordinator
        .start_manual_recording(game_id)
        .await
        .map_err(err_payload)?;
    Ok(json!({ "started": true, "session_id": session_id }))
}

#[tauri::command]
pub async fn stop_recording(state: State<'_, DesktopState>) -> Result<Value, ErrorPayload> {
    state
        .coordinator
        .stop_active_recording()
        .await
        .map_err(err_payload)?;
    Ok(json!({ "stopped": true }))
}

#[tauri::command]
pub async fn retry_episode(
    state: State<'_, DesktopState>,
    id: String,
) -> Result<Value, ErrorPayload> {
    state
        .coordinator
        .retry_episode_ai(&id)
        .await
        .map_err(err_payload)?;
    Ok(json!({ "queued": true }))
}

#[tauri::command]
pub async fn publish_without_ai(
    state: State<'_, DesktopState>,
    id: String,
) -> Result<Value, ErrorPayload> {
    state
        .coordinator
        .publish_episode_without_ai(&id)
        .await
        .map_err(err_payload)?;
    Ok(json!({ "queued": true }))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn approve_episode(
    state: State<'_, DesktopState>,
    id: String,
    title: Option<String>,
    description: Option<String>,
) -> Result<Value, ErrorPayload> {
    state
        .coordinator
        .approve_episode(&id, title, description)
        .await
        .map_err(err_payload)?;
    Ok(json!({ "approved": true }))
}

#[tauri::command]
pub async fn get_history(state: State<'_, DesktopState>) -> Result<Vec<Episode>, ErrorPayload> {
    state.db.episodes().list_history(100).map_err(err_payload)
}

#[tauri::command]
pub async fn get_quota(state: State<'_, DesktopState>) -> Result<DailyQuotaSummary, ErrorPayload> {
    let cfg = state.db.settings().load_config().unwrap_or_default();
    let date = Utc::now().format("%Y-%m-%d").to_string();
    state
        .db
        .quota()
        .daily_summary(&date, cfg.destination.youtube_daily_quota_limit)
        .map_err(err_payload)
}

#[tauri::command(rename_all = "snake_case")]
#[allow(clippy::too_many_arguments)]
pub async fn import_video(
    state: State<'_, DesktopState>,
    file_path: String,
    game_id: Option<i64>,
    user_context: Option<String>,
    video_format: Option<VideoFormatOverride>,
    copy_into_imports: Option<bool>,
    upload_mode: Option<UploadProcessingMode>,
    use_ai: Option<bool>,
    custom_title: Option<String>,
    custom_thumbnail_path: Option<String>,
    skip_thumbnail: Option<bool>,
    privacy_override: Option<YoutubePrivacy>,
    review_before_publish: Option<bool>,
) -> Result<Value, ErrorPayload> {
    let options = ImportVideoOptions {
        game_id,
        user_context,
        video_format: video_format.unwrap_or_default(),
        copy_into_imports: copy_into_imports.unwrap_or(false),
        upload_mode: upload_mode.unwrap_or_default(),
        use_ai: use_ai.unwrap_or(true),
        custom_title,
        custom_thumbnail_path,
        skip_thumbnail: skip_thumbnail.unwrap_or(false),
        privacy_override,
        review_before_publish,
    };
    let ep_id = state
        .coordinator
        .import_video_path(PathBuf::from(file_path.trim()), options)
        .await
        .map_err(err_payload)?;
    Ok(json!({ "imported": true, "episode_id": ep_id }))
}

#[tauri::command]
pub async fn scan_recoverable_recordings(
    state: State<'_, DesktopState>,
) -> Result<Vec<RecoverableRecording>, ErrorPayload> {
    state
        .coordinator
        .scan_recoverable_recordings()
        .await
        .map_err(err_payload)
}
