use super::{DesktopState, err_payload};
use serde_json::{Value, json};
use seshreel_core::{ErrorPayload, LogEvent, LogFilter, SanitizedConfig, SystemDiagnosticsInfo};
use seshreel_logging::{export_diagnostics_text, export_diagnostics_zip};
use seshreel_pipeline::detect_media_tools;
use seshreel_web::{CoordinatorHandle, KNOWN_SECRET_KEYS};
use tauri::State;

fn build_diagnostics_bundle(
    state: &DesktopState,
) -> Result<(SanitizedConfig, Vec<LogEvent>), ErrorPayload> {
    let config = state.db.settings().load_config().map_err(err_payload)?;
    let configured = state.secrets.list_configured_keys(KNOWN_SECRET_KEYS);
    let sanitized = config.sanitized(configured);
    let events = state
        .db
        .logs()
        .query(&LogFilter {
            limit: Some(500),
            ..LogFilter::default()
        })
        .unwrap_or_default();
    Ok((sanitized, events))
}

#[tauri::command]
pub async fn get_health(state: State<'_, DesktopState>) -> Result<Value, ErrorPayload> {
    let recording = state.coordinator.live_status().await;
    let disk = state.coordinator.disk_status().await;
    let app_storage = state.coordinator.app_storage_status().await;
    let cfg = state.db.settings().load_config().unwrap_or_default();
    Ok(json!({
        "status": "ok",
        "version": env!("CARGO_PKG_VERSION"),
        "obs_connected": recording.obs_connected,
        "recording": recording,
        "disk": disk,
        "app_storage": app_storage,
        "wizard_completed": cfg.ui.wizard_completed,
    }))
}

#[tauri::command]
pub async fn get_system_info(
    state: State<'_, DesktopState>,
) -> Result<SystemDiagnosticsInfo, ErrorPayload> {
    let (ffmpeg_available, ffprobe_available) =
        tokio::task::spawn_blocking(detect_media_tools)
            .await
            .unwrap_or((false, false));
    let obs_cfg = state.db.settings().load_config().unwrap_or_default().obs;
    let obs_encoder_hint =
        tokio::task::spawn_blocking(seshreel_obs::detect_obs_software_encoder_hint)
            .await
            .ok()
            .flatten();
    let obs_pipewire_hint =
        tokio::task::spawn_blocking(move || seshreel_obs::detect_obs_pipewire_warning(&obs_cfg))
            .await
            .ok()
            .flatten();
    Ok(SystemDiagnosticsInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        data_dir: state.data_dir.display().to_string(),
        logs_dir: state.logs_dir.display().to_string(),
        ffmpeg_available,
        ffprobe_available,
        obs_encoder_hint,
        obs_pipewire_hint,
    })
}

#[tauri::command]
pub async fn get_logs(
    state: State<'_, DesktopState>,
    level: Option<String>,
    module: Option<String>,
    search: Option<String>,
    limit: Option<usize>,
) -> Result<Vec<LogEvent>, ErrorPayload> {
    state
        .db
        .logs()
        .query(&LogFilter {
            level,
            module,
            search,
            limit,
        })
        .map_err(err_payload)
}

#[tauri::command]
pub async fn clear_logs(state: State<'_, DesktopState>) -> Result<Value, ErrorPayload> {
    let deleted = state.db.logs().clear().map_err(err_payload)?;
    Ok(json!({ "deleted": deleted }))
}

#[tauri::command]
pub async fn install_ffmpeg(state: State<'_, DesktopState>) -> Result<Value, ErrorPayload> {
    let bin_dir = state
        .coordinator
        .install_portable_ffmpeg()
        .await
        .map_err(err_payload)?;
    Ok(json!({ "installed": true, "bin_dir": bin_dir }))
}

#[tauri::command]
pub async fn cleanup_uploaded_files(state: State<'_, DesktopState>) -> Result<Value, ErrorPayload> {
    let (removed, freed_bytes) = state
        .coordinator
        .cleanup_uploaded_files()
        .await
        .map_err(err_payload)?;
    Ok(json!({
        "removed_count": removed,
        "freed_bytes": freed_bytes,
        "freed_gb": freed_bytes as f64 / (1024.0 * 1024.0 * 1024.0),
    }))
}

#[tauri::command]
pub async fn export_diagnostics(state: State<'_, DesktopState>) -> Result<Vec<u8>, ErrorPayload> {
    let (sanitized, events) = build_diagnostics_bundle(&state)?;
    export_diagnostics_zip(&sanitized, &events, &state.logs_dir).map_err(err_payload)
}

#[tauri::command]
pub async fn get_diagnostics_text(state: State<'_, DesktopState>) -> Result<String, ErrorPayload> {
    let (sanitized, events) = build_diagnostics_bundle(&state)?;
    Ok(export_diagnostics_text(&sanitized, &events))
}

#[tauri::command]
pub async fn save_diagnostics_to_path(
    state: State<'_, DesktopState>,
    path: String,
) -> Result<Value, ErrorPayload> {
    let (sanitized, events) = build_diagnostics_bundle(&state)?;
    let bytes = export_diagnostics_zip(&sanitized, &events, &state.logs_dir).map_err(err_payload)?;
    std::fs::write(&path, &bytes).map_err(|e| {
        seshreel_core::AppError::storage(
            "diagnostics_save_failed",
            format!("Falha ao salvar diagnóstico em '{path}': {e}"),
            "Escolha outra pasta com permissão de escrita.",
        )
        .to_payload()
    })?;
    Ok(json!({ "saved": true, "path": path }))
}
