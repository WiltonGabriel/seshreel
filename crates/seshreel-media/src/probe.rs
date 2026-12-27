use crate::installer::resolve_media_binary;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use seshreel_core::{AppError, ErrorModule};
use std::path::Path;
use tokio::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoProbe {
    pub duration_secs: f64,
    pub width: u32,
    pub height: u32,
    pub size_bytes: u64,
    #[serde(default)]
    pub video_timescale: Option<u32>,
}

/// Parses an ffprobe stream `time_base` string (e.g. `"1/60"`, `"1/15360"`) into its integer timescale denominator.
pub fn parse_time_base_den(tb: &str) -> Option<u32> {
    let (num_s, den_s) = tb.trim().split_once('/')?;
    let num: u32 = num_s.parse().ok()?;
    let den: u32 = den_s.parse().ok()?;
    if num == 1 && den > 0 { Some(den) } else { None }
}

/// Inspects a video file using `ffprobe` without modifying it.
pub async fn probe_video(path: &Path) -> Result<VideoProbe, AppError> {
    let output = Command::new(resolve_media_binary("ffprobe", None))
        .args(["-v", "quiet", "-print_format", "json", "-show_format", "-show_streams"])
        .arg(path)
        .output()
        .await
        .map_err(|e| {
            AppError::new(
                ErrorModule::Ffmpeg,
                "ffprobe_missing",
                format!("Falha ao executar ffprobe em '{}': {e}", path.display()),
                "Instale o FFmpeg/FFprobe e confirme que está no PATH do sistema.",
            )
        })?;

    if !output.status.success() {
        return Err(AppError::new(
            ErrorModule::Ffmpeg,
            "ffprobe_failed",
            format!("ffprobe retornou erro ao ler '{}'", path.display()),
            "Verifique se o arquivo de vídeo não está corrompido ou ainda aberto pelo OBS.",
        ));
    }

    let json: Value = serde_json::from_slice(&output.stdout).map_err(|e| {
        AppError::new(
            ErrorModule::Ffmpeg,
            "ffprobe_parse_failed",
            format!("Saída JSON inválida do ffprobe: {e}"),
            "Atualize o FFmpeg para uma versão recente.",
        )
    })?;

    let duration_secs = json["format"]["duration"]
        .as_str()
        .and_then(|s| s.parse::<f64>().ok())
        .unwrap_or(0.0);

    let size_bytes = json["format"]["size"]
        .as_str()
        .and_then(|s| s.parse::<u64>().ok())
        .or_else(|| std::fs::metadata(path).ok().map(|m| m.len()))
        .unwrap_or(0);

    let (width, height, video_timescale) = json["streams"]
        .as_array()
        .and_then(|arr| arr.iter().find(|s| s["codec_type"].as_str() == Some("video")))
        .map(|v| {
            let ts = v["time_base"].as_str().and_then(parse_time_base_den);
            (
                v["width"].as_u64().unwrap_or(0) as u32,
                v["height"].as_u64().unwrap_or(0) as u32,
                ts,
            )
        })
        .unwrap_or((0, 0, None));

    Ok(VideoProbe {
        duration_secs,
        width,
        height,
        size_bytes,
        video_timescale,
    })
}

/// Retries `probe_video` when OBS may still be flushing MP4/MKV headers.
pub async fn probe_video_with_retry(
    path: &Path,
    attempts: usize,
    delay_ms: u64,
) -> Result<VideoProbe, AppError> {
    let max_attempts = attempts.max(1);
    let mut last_err = None;
    for attempt in 0..max_attempts {
        match probe_video(path).await {
            Ok(probe) if probe.duration_secs > 0.0 => return Ok(probe),
            Ok(probe) => {
                if attempt + 1 == max_attempts {
                    return Ok(probe);
                }
            }
            Err(e) => {
                last_err = Some(e);
                if attempt + 1 == max_attempts {
                    break;
                }
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(delay_ms)).await;
    }
    Err(last_err.unwrap_or_else(|| {
        AppError::new(
            ErrorModule::Ffmpeg,
            "ffprobe_failed",
            format!("ffprobe não obteve duração válida para '{}'", path.display()),
            "Verifique se o arquivo não está corrompido ou ainda aberto pelo OBS.",
        )
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_video_time_base_denominators() {
        assert_eq!(parse_time_base_den("1/60"), Some(60));
        assert_eq!(parse_time_base_den("1/15360"), Some(15360));
        assert_eq!(parse_time_base_den("0/1"), None);
        assert_eq!(parse_time_base_den("1/0"), None);
        assert_eq!(parse_time_base_den("2/60"), None);
        assert_eq!(parse_time_base_den("invalid"), None);
    }
}
