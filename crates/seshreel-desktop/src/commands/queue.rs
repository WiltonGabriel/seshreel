use super::{DesktopState, err_payload};
use chrono::{Local, TimeZone, Utc};
use serde_json::{Value, json};
use seshreel_core::{
    AiProviderKind, DailyQuotaSummary, EditingPreset, Episode, ErrorPayload, ImportVideoOptions,
    RecoverableRecording, UploadProcessingMode, VideoFormatOverride, YoutubePrivacy,
};
use seshreel_web::CoordinatorHandle;
use std::path::PathBuf;
use tauri::State;

fn start_of_local_today_rfc3339() -> String {
    let today = Local::now().date_naive();
    let naive_midnight = today.and_hms_opt(0, 0, 0).expect("valid midnight");
    Local
        .from_local_datetime(&naive_midnight)
        .earliest()
        .or_else(|| Local.from_local_datetime(&naive_midnight).latest())
        .map(|dt| dt.with_timezone(&Utc).to_rfc3339())
        .unwrap_or_else(|| Utc::now().date_naive().and_hms_opt(0, 0, 0).unwrap().and_utc().to_rfc3339())
}

#[tauri::command]
pub async fn get_queue(state: State<'_, DesktopState>) -> Result<Value, ErrorPayload> {
    let recording = state.coordinator.live_status().await;
    let smart_pause = state.coordinator.smart_pause_status().await;
    let progress = state.coordinator.episode_progress_map().await;
    let items = state.db.episodes().list_queue().map_err(err_payload)?;
    let since_today = start_of_local_today_rfc3339();
    let completed_today = state
        .db
        .episodes()
        .list_completed_since(&since_today, 50)
        .unwrap_or_default();
    Ok(json!({
        "recording": recording,
        "smart_pause": smart_pause,
        "items": items,
        "completed_today": completed_today,
        "progress": progress
    }))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn start_episode_now(
    state: State<'_, DesktopState>,
    id: String,
    editing_preset: Option<EditingPreset>,
    user_context: Option<String>,
) -> Result<Value, ErrorPayload> {
    state
        .coordinator
        .start_episode_now(&id, editing_preset, user_context)
        .await
        .map_err(err_payload)?;
    Ok(json!({ "started": true }))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn snooze_episode(
    state: State<'_, DesktopState>,
    id: String,
    extra_secs: Option<u64>,
) -> Result<Value, ErrorPayload> {
    state
        .coordinator
        .snooze_episode(&id, extra_secs.unwrap_or(60))
        .await
        .map_err(err_payload)?;
    Ok(json!({ "snoozed": true }))
}

#[tauri::command]
pub async fn skip_episode_edit(
    state: State<'_, DesktopState>,
    id: String,
) -> Result<Value, ErrorPayload> {
    state
        .coordinator
        .skip_episode_edit(&id)
        .await
        .map_err(err_payload)?;
    Ok(json!({ "skipped": true }))
}

#[tauri::command]
pub async fn toggle_episode_pause(
    state: State<'_, DesktopState>,
    id: String,
) -> Result<Value, ErrorPayload> {
    let paused = state
        .coordinator
        .toggle_episode_pause(&id)
        .await
        .map_err(err_payload)?;
    Ok(json!({ "paused": paused }))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn discard_episode(
    state: State<'_, DesktopState>,
    id: String,
    delete_file: Option<bool>,
) -> Result<Value, ErrorPayload> {
    state
        .coordinator
        .discard_episode(&id, delete_file.unwrap_or(false))
        .await
        .map_err(err_payload)?;
    Ok(json!({ "discarded": true }))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn open_episode_file(
    state: State<'_, DesktopState>,
    id: String,
    kind: Option<String>,
) -> Result<Value, ErrorPayload> {
    state
        .coordinator
        .open_episode_file(&id, kind.as_deref().unwrap_or("source"))
        .await
        .map_err(err_payload)?;
    Ok(json!({ "opened": true }))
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

#[tauri::command(rename_all = "snake_case")]
pub async fn set_recording_enabled(
    state: State<'_, DesktopState>,
    enabled: bool,
) -> Result<Value, ErrorPayload> {
    let next = state
        .coordinator
        .set_recording_enabled(enabled)
        .await
        .map_err(err_payload)?;
    Ok(json!({ "recording_enabled": next }))
}

#[tauri::command(rename_all = "snake_case")]
pub async fn cancel_recording(
    state: State<'_, DesktopState>,
    delete_file: Option<bool>,
) -> Result<Value, ErrorPayload> {
    state
        .coordinator
        .cancel_active_recording(delete_file.unwrap_or(false))
        .await
        .map_err(err_payload)?;
    Ok(json!({ "cancelled": true }))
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
    let date = Local::now().format("%Y-%m-%d").to_string();
    let (active_provider, active_model) = match cfg.ai.provider {
        AiProviderKind::Api => ("api", cfg.ai.api_model.as_str()),
        AiProviderKind::Cli => ("cli", cfg.ai.cli_command.as_str()),
    };
    let mut summary = state
        .db
        .quota()
        .daily_summary(&date, cfg.destination.youtube_daily_quota_limit)
        .map_err(err_payload)?;
    summary.ai = state
        .db
        .quota()
        .ai_daily_summary(
            &date,
            active_provider,
            active_model,
            cfg.ai.daily_token_limit,
            cfg.ai.daily_request_limit,
        )
        .ok();
    Ok(summary)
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
