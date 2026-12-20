use crate::installer::resolve_media_binary;
use seshreel_core::{AppError, ErrorModule};
use std::path::{Path, PathBuf};
use tokio::process::Command;

/// Extracts a compact mono 16kHz 32kbps MP3 audio track suitable for multimodal AI (e.g. Gemini).
/// Caps duration automatically if needed so the file stays well below inlineData limits.
pub async fn extract_ai_audio(
    video_path: &Path,
    out_path: &Path,
    duration_secs: f64,
    max_bytes: usize,
) -> Result<PathBuf, AppError> {
    if let Some(parent) = out_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| {
            AppError::storage(
                "audio_dir_failed",
                format!("Falha ao criar pasta temporária de áudio: {e}"),
                "Verifique permissões de escrita.",
            )
        })?;
    }

    // 32 kbps = 4000 bytes/sec; leave ~10% headroom for MP3 framing.
    let safe_max_secs = ((max_bytes as f64) * 0.9 / 4000.0).max(30.0);
    let target_secs = if duration_secs > 0.0 {
        duration_secs.min(safe_max_secs)
    } else {
        safe_max_secs
    };

    let output = Command::new(resolve_media_binary("ffmpeg", None))
        .args(["-y", "-v", "error", "-i"])
        .arg(video_path)
        .args([
            "-t",
            &format!("{target_secs:.1}"),
            "-vn",
            "-ac",
            "1",
            "-ar",
            "16000",
            "-b:a",
            "32k",
        ])
        .arg(out_path)
        .output()
        .await
        .map_err(|e| {
            AppError::new(
                ErrorModule::Ffmpeg,
                "audio_extract_missing",
                format!("Falha ao executar ffmpeg para extrair áudio: {e}"),
                "Verifique se o FFmpeg está instalado.",
            )
        })?;

    if !output.status.success() || !out_path.exists() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(AppError::new(
            ErrorModule::Ffmpeg,
            "audio_extract_failed",
            format!("Não foi possível extrair áudio para a IA: {}", stderr.trim()),
            "O vídeo pode não possuir faixa de áudio; desative 'Analisar áudio' ou tente novamente.",
        ));
    }

    let size = std::fs::metadata(out_path).map(|m| m.len()).unwrap_or(0);
    if size == 0 || size as usize > max_bytes {
        let _ = std::fs::remove_file(out_path);
        return Err(AppError::new(
            ErrorModule::Ffmpeg,
            "audio_too_large",
            "Áudio extraído ficou vazio ou excedeu o limite seguro da API",
            "Tente enviar um vídeo mais curto ou use apenas análise por frames.",
        ));
    }

    Ok(out_path.to_path_buf())
}
