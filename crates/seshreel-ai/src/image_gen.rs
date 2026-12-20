use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use reqwest::Client;
use serde_json::{Value, json};
use seshreel_core::{AiConfig, AppError, ErrorModule, ThumbnailConfig};
use std::path::Path;
use std::time::Duration;

/// Generates a custom thumbnail image via Gemini native image generation (`responseModalities: ["IMAGE", "TEXT"]`).
/// Returns an actionable error when the API key or image model is unavailable so callers can fall back locally.
pub async fn generate_ai_thumbnail(
    ai_cfg: &AiConfig,
    thumb_cfg: &ThumbnailConfig,
    api_key: Option<&str>,
    reference_frame: &Path,
    title: &str,
    headline: &str,
    output_path: &Path,
) -> Result<(), AppError> {
    let key = api_key.filter(|s| !s.trim().is_empty()).ok_or_else(|| {
        AppError::new(
            ErrorModule::Ai,
            "ai_image_key_missing",
            "Chave de API Gemini não configurada para geração de thumbnail por IA",
            "Informe sua chave Gemini em Ajustes > IA ou use o estilo Editorial local.",
        )
    })?;

    let base_url = if ai_cfg.api_base_url.contains("generativelanguage.googleapis.com") {
        ai_cfg.api_base_url.trim_end_matches('/').to_string()
    } else {
        "https://generativelanguage.googleapis.com".to_string()
    };
    let model = thumb_cfg.ai_image_model.trim();
    let model_name = if model.is_empty() {
        "gemini-2.5-flash-image"
    } else {
        model
    };

    let url = format!("{base_url}/v1beta/models/{model_name}:generateContent");

    let prompt = thumb_cfg
        .thumbnail_system_prompt
        .replace("{accent_color}", &thumb_cfg.accent_color)
        .replace("{headline}", headline)
        .replace("{title}", title);

    let mut parts = vec![json!({ "text": prompt })];
    if let Ok(bytes) = tokio::fs::read(reference_frame).await {
        let mime = match reference_frame
            .extension()
            .and_then(|e| e.to_str())
            .map(|s| s.to_ascii_lowercase())
            .as_deref()
        {
            Some("png") => "image/png",
            Some("jpg") | Some("jpeg") => "image/jpeg",
            _ => "image/webp",
        };
        parts.push(json!({
            "inlineData": {
                "mimeType": mime,
                "data": BASE64.encode(bytes)
            }
        }));
    }

    let body = json!({
        "contents": [{ "role": "user", "parts": parts }],
        "generationConfig": {
            "responseModalities": ["IMAGE", "TEXT"]
        }
    });

    let http = Client::builder()
        .https_only(true)
        .timeout(Duration::from_secs(90))
        .build()
        .unwrap_or_default();

    let res = http
        .post(&url)
        .header("x-goog-api-key", key)
        .json(&body)
        .send()
        .await
        .map_err(|e| {
        AppError::new(
            ErrorModule::Ai,
            "ai_image_network_error",
            format!("Falha de rede ao gerar thumbnail com IA: {e}"),
            "Verifique sua conexão com a internet.",
        )
    })?;

    let status = res.status();
    let text = res.text().await.unwrap_or_default();
    if !status.is_success() {
        let snippet: String = text.chars().take(180).collect();
        return Err(AppError::new(
            ErrorModule::Ai,
            "ai_image_http_error",
            format!("Erro HTTP {status} ao gerar thumbnail por IA: {snippet}"),
            "Confirme se sua conta Gemini tem acesso ao modelo de imagem selecionado.",
        ));
    }

    let json: Value = serde_json::from_str(&text).map_err(|e| {
        AppError::new(
            ErrorModule::Ai,
            "ai_image_parse_error",
            format!("Resposta JSON inválida da geração de imagem: {e}"),
            "Tente novamente ou use o estilo Editorial local.",
        )
    })?;

    let b64 = json["candidates"][0]["content"]["parts"]
        .as_array()
        .and_then(|parts| {
            parts.iter().find_map(|p| {
                p["inlineData"]["data"]
                    .as_str()
                    .or_else(|| p["inline_data"]["data"].as_str())
            })
        })
        .ok_or_else(|| {
            AppError::new(
                ErrorModule::Ai,
                "ai_image_empty",
                "O modelo não retornou imagem na resposta",
                "Ajuste o prompt de thumbnail ou use o estilo Editorial local.",
            )
        })?;

    let bytes = BASE64.decode(b64).map_err(|e| {
        AppError::new(
            ErrorModule::Ai,
            "ai_image_decode_failed",
            format!("Falha ao decodificar imagem retornada pela IA: {e}"),
            "Tente novamente.",
        )
    })?;

    if let Some(parent) = output_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(output_path, bytes).map_err(|e| {
        AppError::storage(
            "ai_image_write_failed",
            format!("Falha ao salvar thumbnail gerada por IA: {e}"),
            "Verifique espaço em disco e permissões.",
        )
    })?;

    Ok(())
}
