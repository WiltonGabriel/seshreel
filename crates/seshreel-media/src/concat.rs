use crate::installer::resolve_media_binary;
use seshreel_core::{AppError, ErrorModule};
use std::path::{Path, PathBuf};
use tokio::process::Command;

/// Returns true when the trailing segment of a multi-segment session is short enough
/// to be merged back into the previous segment.
pub fn should_merge_tail(last_duration_secs: f64, threshold_mins: u32) -> bool {
    if threshold_mins == 0 {
        return false;
    }
    last_duration_secs > 0.0 && last_duration_secs < (threshold_mins as f64) * 60.0
}

/// Losslessly concatenates segments using `ffmpeg -f concat -c copy` (zero re-encoding).
pub async fn concat_segments(segments: &[PathBuf], output: &Path) -> Result<(), AppError> {
    if segments.len() < 2 {
        return Err(AppError::new(
            ErrorModule::Ffmpeg,
            "concat_insufficient",
            "São necessários pelo menos 2 segmentos para unir",
            "Use o arquivo original diretamente quando houver apenas um segmento.",
        ));
    }

    if let Some(parent) = output.parent() {
        std::fs::create_dir_all(parent).map_err(|e| {
            AppError::storage(
                "concat_dir_failed",
                format!("Falha ao criar pasta de saída '{}': {e}", parent.display()),
                "Verifique as permissões de escrita.",
            )
        })?;
    }

    let list_path = output.with_extension("concat.txt");
    let mut content = String::new();
    for seg in segments {
        let escaped = seg.display().to_string().replace('\'', "'\\''");
        content.push_str(&format!("file '{escaped}'\n"));
    }
    std::fs::write(&list_path, content).map_err(|e| {
        AppError::storage(
            "concat_list_failed",
            format!("Falha ao criar lista temporária de concatenação: {e}"),
            "Verifique espaço em disco e permissões.",
        )
    })?;

    let status = Command::new(resolve_media_binary("ffmpeg", None))
        .args(["-y", "-fflags", "+genpts", "-f", "concat", "-safe", "0", "-i"])
        .arg(&list_path)
        .args(["-c", "copy", "-avoid_negative_ts", "make_zero", "-movflags", "+faststart"])
        .arg(output)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::piped())
        .output()
        .await
        .map_err(|e| {
            let _ = std::fs::remove_file(&list_path);
            AppError::new(
                ErrorModule::Ffmpeg,
                "ffmpeg_missing",
                format!("Falha ao executar ffmpeg para unir segmentos: {e}"),
                "Instale o FFmpeg e confirme que está no PATH.",
            )
        })?;

    let _ = std::fs::remove_file(&list_path);

    if !status.status.success() {
        let stderr = String::from_utf8_lossy(&status.stderr);
        return Err(AppError::new(
            ErrorModule::Ffmpeg,
            "concat_failed",
            format!("FFmpeg falhou ao unir segmentos: {}", stderr.chars().take(240).collect::<String>()),
            "Verifique se todos os segmentos possuem o mesmo codec e resolução.",
        ));
    }

    let valid_size = output
        .metadata()
        .map(|m| m.len() > 0)
        .unwrap_or(false);
    if !valid_size {
        return Err(AppError::new(
            ErrorModule::Ffmpeg,
            "concat_empty_output",
            "FFmpeg concluiu a junção, mas o arquivo final está vazio ou ausente",
            "Verifique o espaço em disco e os segmentos originais.",
        ));
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_short_tail_for_merge() {
        assert!(should_merge_tail(600.0, 15));
        assert!(!should_merge_tail(900.0, 15));
        assert!(!should_merge_tail(1200.0, 15));
        assert!(!should_merge_tail(100.0, 0));
    }
}
