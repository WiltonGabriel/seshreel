use crate::state::{KNOWN_SECRET_KEYS, WebState, app_error_response};
use axum::Json;
use axum::extract::State;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use seshreel_core::{LogFilter, SystemDiagnosticsInfo};
use seshreel_logging::{export_diagnostics_text, export_diagnostics_zip};

pub async fn system_info(State(state): State<WebState>) -> Response {
    let data_dir_opt = state.logs_dir.parent().map(|p| p.to_path_buf());
    let (ffmpeg_available, ffprobe_available) = tokio::task::spawn_blocking(move || {
        seshreel_media::detect_media_tools_in(data_dir_opt.as_deref())
    })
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

    let data_dir = state
        .logs_dir
        .parent()
        .map(|p| p.display().to_string())
        .unwrap_or_default();

    (
        StatusCode::OK,
        Json(SystemDiagnosticsInfo {
            version: env!("CARGO_PKG_VERSION").to_string(),
            os: std::env::consts::OS.to_string(),
            arch: std::env::consts::ARCH.to_string(),
            data_dir,
            logs_dir: state.logs_dir.display().to_string(),
            ffmpeg_available,
            ffprobe_available,
            obs_encoder_hint,
            obs_pipewire_hint,
        }),
    )
        .into_response()
}

pub async fn health(State(state): State<WebState>) -> Response {
    let recording = state.coordinator.live_status().await;
    let disk = state.coordinator.disk_status().await;
    let app_storage = state.coordinator.app_storage_status().await;
    let cfg = state.db.settings().load_config().unwrap_or_default();

    (
        StatusCode::OK,
        Json(serde_json::json!({
            "status": "ok",
            "version": env!("CARGO_PKG_VERSION"),
            "obs_connected": recording.obs_connected,
            "recording": recording,
            "disk": disk,
            "app_storage": app_storage,
            "wizard_completed": cfg.ui.wizard_completed,
        })),
    )
        .into_response()
}

pub async fn cleanup_uploaded(State(state): State<WebState>) -> Response {
    match state.coordinator.cleanup_uploaded_files().await {
        Ok((removed, freed_bytes)) => (
            StatusCode::OK,
            Json(serde_json::json!({
                "removed_count": removed,
                "freed_bytes": freed_bytes,
                "freed_gb": freed_bytes as f64 / (1024.0 * 1024.0 * 1024.0),
            })),
        )
            .into_response(),
        Err(e) => app_error_response(e),
    }
}

pub async fn export_diagnostics(State(state): State<WebState>) -> Response {
    let config = match state.db.settings().load_config() {
        Ok(c) => c,
        Err(e) => return app_error_response(e),
    };
    let configured_secrets = state.secrets.list_configured_keys(KNOWN_SECRET_KEYS);
    let sanitized = config.sanitized(configured_secrets);
    let events = state
        .db
        .logs()
        .query(&LogFilter {
            limit: Some(500),
            ..LogFilter::default()
        })
        .unwrap_or_default();

    match export_diagnostics_zip(&sanitized, &events, &state.logs_dir) {
        Ok(bytes) => {
            let mut res = (StatusCode::OK, bytes).into_response();
            res.headers_mut().insert(
                header::CONTENT_TYPE,
                HeaderValue::from_static("application/zip"),
            );
            res.headers_mut().insert(
                header::CONTENT_DISPOSITION,
                HeaderValue::from_static("attachment; filename=\"seshreel-diagnostics.zip\""),
            );
            res
        }
        Err(e) => app_error_response(e),
    }
}

pub async fn export_diagnostics_text_route(State(state): State<WebState>) -> Response {
    let config = match state.db.settings().load_config() {
        Ok(c) => c,
        Err(e) => return app_error_response(e),
    };
    let configured_secrets = state.secrets.list_configured_keys(KNOWN_SECRET_KEYS);
    let sanitized = config.sanitized(configured_secrets);
    let events = state
        .db
        .logs()
        .query(&LogFilter {
            limit: Some(500),
            ..LogFilter::default()
        })
        .unwrap_or_default();

    let text = export_diagnostics_text(&sanitized, &events);
    let mut res = (StatusCode::OK, text).into_response();
    res.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/plain; charset=utf-8"),
    );
    res
}

pub async fn install_ffmpeg(State(state): State<WebState>) -> Response {
    match state.coordinator.install_portable_ffmpeg().await {
        Ok(bin_dir) => (
            StatusCode::OK,
            Json(serde_json::json!({ "installed": true, "bin_dir": bin_dir })),
        )
            .into_response(),
        Err(e) => app_error_response(e),
    }
}

pub async fn focus_window(State(state): State<WebState>) -> Response {
    let focused = if let Some(tx) = &state.focus_tx {
        tx.send(()).is_ok()
    } else {
        false
    };
    (StatusCode::OK, Json(serde_json::json!({ "focused": focused }))).into_response()
}
