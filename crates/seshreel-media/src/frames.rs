use crate::installer::resolve_media_binary;
use serde::{Deserialize, Serialize};
use seshreel_core::{AppError, ErrorModule};
use std::path::{Path, PathBuf};
use tokio::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExtractedFrame {
    pub index: usize,
    pub timestamp_secs: u64,
    pub timestamp_label: String,
    pub file_name: String,
    pub path: PathBuf,
}

/// Computes evenly spaced timestamps across a video, avoiding exact 0s and final black fade.
pub fn compute_frame_timestamps(duration_secs: f64, count: u32) -> Vec<u64> {
    let n = count.max(1) as usize;
    let total = duration_secs.max(1.0);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let fraction = (i as f64 + 0.5) / (n as f64);
        let ts = (total * fraction).floor().min((total - 0.1).max(0.0)) as u64;
        out.push(ts);
    }
    out
}

pub fn format_hms_label(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    if h > 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

pub fn format_hms_filename(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    format!("{h:02}-{m:02}-{s:02}.webp")
}

/// Extracts ~12 `.webp` frames named with exact timestamps (e.g. `00-05-00.webp`).
pub async fn extract_frames(
    video_path: &Path,
    duration_secs: f64,
    out_dir: &Path,
    count: u32,
) -> Result<Vec<ExtractedFrame>, AppError> {
    std::fs::create_dir_all(out_dir).map_err(|e| {
        AppError::storage(
            "frames_dir_failed",
            format!("Falha ao criar pasta temporária de frames '{}': {e}", out_dir.display()),
            "Verifique as permissões de escrita no diretório de dados.",
        )
    })?;

    let timestamps = compute_frame_timestamps(duration_secs, count);
    let mut frames = Vec::with_capacity(timestamps.len());

    for (index, ts) in timestamps.into_iter().enumerate() {
        let base_name = format_hms_filename(ts);
        let file_name = format!("frame_{index:02}_{base_name}");
        let out_path = out_dir.join(&file_name);
        let ts_arg = ts.to_string();

        let status = Command::new(resolve_media_binary("ffmpeg", None))
            .args(["-y", "-ss", &ts_arg, "-i"])
            .arg(video_path)
            .args([
                "-frames:v",
                "1",
                "-vf",
                "scale='min(1280,iw)':-2",
                "-q:v",
                "75",
            ])
            .arg(&out_path)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .await
            .map_err(|e| {
                AppError::new(
                    ErrorModule::Ffmpeg,
                    "ffmpeg_missing",
                    format!("Falha ao executar ffmpeg para extrair frames: {e}"),
                    "Instale o FFmpeg e confirme que está no PATH.",
                )
            })?;

        if status.success() && out_path.exists() {
            frames.push(ExtractedFrame {
                index,
                timestamp_secs: ts,
                timestamp_label: format_hms_label(ts),
                file_name,
                path: out_path,
            });
        }
    }

    if frames.is_empty() {
        return Err(AppError::new(
            ErrorModule::Ffmpeg,
            "frames_empty",
            "Nenhum frame pôde ser extraído do vídeo",
            "Verifique se o vídeo tem duração válida e pode ser aberto no FFmpeg.",
        ));
    }

    Ok(frames)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn computes_evenly_spaced_timestamps_and_labels() {
        let ts = compute_frame_timestamps(3600.0, 12);
        assert_eq!(ts.len(), 12);
        assert_eq!(ts[0], 150);
        assert_eq!(ts[11], 3450);
        assert_eq!(format_hms_filename(300), "00-05-00.webp");
        assert_eq!(format_hms_label(300), "05:00");
        assert_eq!(format_hms_label(3665), "01:01:05");
    }
}
