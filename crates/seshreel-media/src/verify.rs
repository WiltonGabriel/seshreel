use crate::installer::resolve_media_binary;
use crate::probe::probe_video;
use serde::{Deserialize, Serialize};
use seshreel_core::{AppError, ErrorModule};
use std::path::Path;
use tokio::process::Command;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaVerification {
    pub width: u32,
    pub height: u32,
    pub duration_secs: f64,
    pub has_video: bool,
    pub is_black_screen: bool,
    pub has_audio_stream: bool,
    pub max_volume_db: Option<f64>,
    pub audio_silent: bool,
}

/// Parses `max_volume: -XX.X dB` (or `-inf dB`) from FFmpeg `volumedetect` stderr.
pub fn parse_volumedetect_max_db(stderr: &str) -> Option<f64> {
    for line in stderr.lines() {
        if let Some(pos) = line.find("max_volume:") {
            let rest = line[pos + "max_volume:".len()..].trim();
            let token = rest.split_whitespace().next()?;
            if token.eq_ignore_ascii_case("-inf") {
                return Some(-91.0);
            }
            if let Ok(val) = token.parse::<f64>() {
                return Some(val);
            }
        }
    }
    None
}

/// Sums `black_duration:<secs>` entries from FFmpeg `blackdetect` stderr.
pub fn parse_blackdetect_total_secs(stderr: &str) -> f64 {
    let mut total = 0.0;
    for line in stderr.lines() {
        if let Some(pos) = line.find("black_duration:") {
            let rest = line[pos + "black_duration:".len()..].trim();
            if let Some(token) = rest.split_whitespace().next()
                && let Ok(val) = token.parse::<f64>()
                && val.is_finite()
                && val > 0.0
            {
                total += val;
            }
        }
    }
    total
}

/// Verifies a short test recording for valid video resolution, non-black frames, and audio level.
pub async fn analyze_test_recording(path: &Path) -> Result<MediaVerification, AppError> {
    let probe = probe_video(path).await?;
    let has_video = probe.width > 0 && probe.height > 0;

    let ffmpeg = resolve_media_binary("ffmpeg", None);

    // 1. Check audio stream + volume via volumedetect
    let vol_out = Command::new(&ffmpeg)
        .args(["-hide_banner", "-i"])
        .arg(path)
        .args(["-af", "volumedetect", "-vn", "-f", "null", "-"])
        .output()
        .await
        .map_err(|e| {
            AppError::new(
                ErrorModule::Ffmpeg,
                "ffmpeg_missing",
                format!("Falha ao executar ffmpeg volumedetect: {e}"),
                "Instale o FFmpeg ou baixe a versão portátil em Ajustes > Sistema.",
            )
        })?;
    let vol_stderr = String::from_utf8_lossy(&vol_out.stderr);
    let max_volume_db = parse_volumedetect_max_db(&vol_stderr);
    let has_audio_stream = max_volume_db.is_some();
    let audio_silent = max_volume_db.map_or(true, |db| db <= -85.0);

    // 2. Check for black screen via blackdetect
    let black_out = Command::new(&ffmpeg)
        .args(["-hide_banner", "-i"])
        .arg(path)
        .args([
            "-vf",
            "blackdetect=d=0.5:pix_th=0.10",
            "-an",
            "-f",
            "null",
            "-",
        ])
        .output()
        .await
        .map_err(|e| {
            AppError::new(
                ErrorModule::Ffmpeg,
                "ffmpeg_missing",
                format!("Falha ao executar ffmpeg blackdetect: {e}"),
                "Instale o FFmpeg ou baixe a versão portátil em Ajustes > Sistema.",
            )
        })?;
    let black_stderr = String::from_utf8_lossy(&black_out.stderr);
    let black_secs = parse_blackdetect_total_secs(&black_stderr);
    let is_black_screen = probe.duration_secs > 0.5 && black_secs >= probe.duration_secs * 0.85;

    Ok(MediaVerification {
        width: probe.width,
        height: probe.height,
        duration_secs: probe.duration_secs,
        has_video,
        is_black_screen,
        has_audio_stream,
        max_volume_db,
        audio_silent,
    })
}

/// Fast health check for large recordings (samples audio + 3 short video windows instead of scanning everything).
pub async fn quick_health_check_video(path: &Path) -> Result<MediaVerification, AppError> {
    let probe = probe_video(path).await?;
    let has_video = probe.width > 0 && probe.height > 0;
    let ffmpeg = resolve_media_binary("ffmpeg", None);

    let vol_out = Command::new(&ffmpeg)
        .args(["-hide_banner", "-t", "60", "-i"])
        .arg(path)
        .args(["-af", "volumedetect", "-vn", "-f", "null", "-"])
        .output()
        .await
        .map_err(|e| {
            AppError::new(
                ErrorModule::Ffmpeg,
                "ffmpeg_missing",
                format!("Falha ao executar ffmpeg volumedetect: {e}"),
                "Instale o FFmpeg ou baixe a versão portátil em Ajustes > Sistema.",
            )
        })?;
    let vol_stderr = String::from_utf8_lossy(&vol_out.stderr);
    let max_volume_db = parse_volumedetect_max_db(&vol_stderr);
    let has_audio_stream = max_volume_db.is_some();
    let audio_silent = max_volume_db.map_or(true, |db| db <= -85.0);

    let mut black_hits = 0usize;
    let mut samples_checked = 0usize;
    let dur = probe.duration_secs.max(1.0);
    let sample_starts = if dur <= 12.0 {
        vec![0.0]
    } else {
        vec![dur * 0.15, dur * 0.50, dur * 0.85]
    };
    for start in sample_starts {
        let out = Command::new(&ffmpeg)
            .args(["-hide_banner", "-ss", &format!("{start:.2}"), "-t", "3", "-i"])
            .arg(path)
            .args([
                "-vf",
                "blackdetect=d=0.5:pix_th=0.10",
                "-an",
                "-f",
                "null",
                "-",
            ])
            .output()
            .await;
        if let Ok(o) = out {
            samples_checked += 1;
            let black_secs = parse_blackdetect_total_secs(&String::from_utf8_lossy(&o.stderr));
            if black_secs >= 2.4 {
                black_hits += 1;
            }
        }
    }
    let is_black_screen = samples_checked > 0 && black_hits == samples_checked;

    Ok(MediaVerification {
        width: probe.width,
        height: probe.height,
        duration_secs: probe.duration_secs,
        has_video,
        is_black_screen,
        has_audio_stream,
        max_volume_db,
        audio_silent,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_volumedetect_max_volume() {
        let stderr_silent = "[Parsed_volumedetect_0 @ 0x1] mean_volume: -91.0 dB\n[Parsed_volumedetect_0 @ 0x1] max_volume: -91.0 dB\n";
        assert_eq!(parse_volumedetect_max_db(stderr_silent), Some(-91.0));

        let stderr_loud = "[Parsed_volumedetect_0 @ 0x1] max_volume: -6.4 dB\n";
        assert_eq!(parse_volumedetect_max_db(stderr_loud), Some(-6.4));

        let stderr_inf = "[Parsed_volumedetect_0 @ 0x1] max_volume: -inf dB\n";
        assert_eq!(parse_volumedetect_max_db(stderr_inf), Some(-91.0));

        assert_eq!(parse_volumedetect_max_db("no audio stream"), None);
    }

    #[test]
    fn sums_blackdetect_durations() {
        let stderr = "[blackdetect @ 0x1] black_start:0 black_end:2.5 black_duration:2.5\n\
                      [blackdetect @ 0x1] black_start:3.0 black_end:5.0 black_duration:2.0\n";
        assert!((parse_blackdetect_total_secs(stderr) - 4.5).abs() < 0.001);
        assert_eq!(parse_blackdetect_total_secs("clean video"), 0.0);
    }
}
