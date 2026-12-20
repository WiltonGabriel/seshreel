use crate::state::{WebState, app_error_response};
use axum::Json;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use chrono::Utc;
use serde::Deserialize;
use seshreel_core::{
    AppError, ImportVideoOptions, UploadProcessingMode, VideoFormatOverride, YoutubePrivacy,
};
use std::path::PathBuf;

#[derive(Deserialize)]
pub struct ImportVideoPayload {
    pub file_path: String,
    #[serde(flatten)]
    pub options: ImportVideoOptions,
}

pub async fn import_video_path(
    State(state): State<WebState>,
    Json(payload): Json<ImportVideoPayload>,
) -> Response {
    let path = PathBuf::from(payload.file_path.trim());
    match state
        .coordinator
        .import_video_path(path, payload.options)
        .await
    {
        Ok(episode_id) => (
            StatusCode::CREATED,
            Json(serde_json::json!({ "imported": true, "episode_id": episode_id })),
        )
            .into_response(),
        Err(e) => app_error_response(e),
    }
}

fn decode_header_utf8(headers: &HeaderMap, key: &str) -> Option<String> {
    let raw = headers.get(key)?.to_str().ok()?;
    let bytes = raw.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hi = (bytes[i + 1] as char).to_digit(16);
            let lo = (bytes[i + 2] as char).to_digit(16);
            if let (Some(h), Some(l)) = (hi, lo) {
                out.push(((h << 4) | l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8(out).ok()
}

/// Accepts raw video bytes (drag-and-drop in browser mode) and saves them to `data_dir/imports/`.
pub async fn upload_video_raw(
    State(state): State<WebState>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if body.is_empty() {
        return app_error_response(AppError::storage(
            "upload_empty",
            "Arquivo enviado está vazio",
            "Selecione um arquivo de vídeo válido.",
        ));
    }

    let raw_name = decode_header_utf8(&headers, "x-filename").unwrap_or_else(|| "video.mp4".to_string());
    let safe_name: String = raw_name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '.' || c == '-' || c == '_' { c } else { '_' })
        .collect();

    let game_id = headers
        .get("x-game-id")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.parse::<i64>().ok())
        .filter(|&id| id > 0);

    let user_context = decode_header_utf8(&headers, "x-context")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let video_format = match headers
        .get("x-video-format")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("auto")
    {
        "short" => VideoFormatOverride::Short,
        "long" => VideoFormatOverride::Long,
        _ => VideoFormatOverride::Auto,
    };

    let data_dir = state
        .logs_dir
        .parent()
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    let imports_dir = data_dir.join("imports");
    if let Err(e) = std::fs::create_dir_all(&imports_dir) {
        return app_error_response(AppError::storage(
            "import_dir_failed",
            format!("Falha ao criar pasta de imports: {e}"),
            "Verifique permissões de escrita.",
        ));
    }

    let target = imports_dir.join(format!("{}_{}", Utc::now().timestamp_millis(), safe_name));
    if let Err(e) = tokio::fs::write(&target, &body).await {
        return app_error_response(AppError::storage(
            "import_write_failed",
            format!("Falha ao gravar vídeo enviado: {e}"),
            "Verifique o espaço em disco.",
        ));
    }

    let upload_mode = headers
        .get("x-upload-mode")
        .and_then(|v| v.to_str().ok())
        .map(UploadProcessingMode::from_str_lossy)
        .unwrap_or(UploadProcessingMode::Raw);

    let use_ai = headers
        .get("x-use-ai")
        .and_then(|v| v.to_str().ok())
        .map(|s| !matches!(s.trim().to_ascii_lowercase().as_str(), "false" | "0" | "no"))
        .unwrap_or(true);

    let custom_title = decode_header_utf8(&headers, "x-custom-title")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    let skip_thumbnail = headers
        .get("x-skip-thumbnail")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|s| matches!(s.trim().to_ascii_lowercase().as_str(), "true" | "1" | "yes"));

    let privacy_override = headers
        .get("x-privacy")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| match s.trim().to_ascii_lowercase().as_str() {
            "private" => Some(YoutubePrivacy::Private),
            "unlisted" => Some(YoutubePrivacy::Unlisted),
            _ => None,
        });

    let review_before_publish = headers
        .get("x-review")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| match s.trim().to_ascii_lowercase().as_str() {
            "true" | "1" | "yes" => Some(true),
            "false" | "0" | "no" => Some(false),
            _ => None,
        });

    let options = ImportVideoOptions {
        game_id,
        user_context,
        video_format,
        copy_into_imports: false,
        upload_mode,
        use_ai,
        custom_title,
        custom_thumbnail_path: None,
        skip_thumbnail,
        privacy_override,
        review_before_publish,
    };

    match state.coordinator.import_video_path(target, options).await
    {
        Ok(episode_id) => (
            StatusCode::CREATED,
            Json(serde_json::json!({ "imported": true, "episode_id": episode_id })),
        )
            .into_response(),
        Err(e) => app_error_response(e),
    }
}
