use crate::editor::progress::{
    FfmpegRunHooks, build_low_priority_ffmpeg_command, run_ffmpeg_streaming,
};
use crate::installer::resolve_media_binary;
use crate::probe::probe_video;
use seshreel_core::{AppError, ErrorModule};
use std::path::{Path, PathBuf};

/// Returns true when the trailing segment of a multi-segment session is short enough
/// to be merged back into the previous segment.
pub fn should_merge_tail(last_duration_secs: f64, threshold_mins: u32) -> bool {
    if threshold_mins == 0 {
        return false;
    }
    last_duration_secs > 0.0 && last_duration_secs < (threshold_mins as f64) * 60.0
}

/// Guards against corrupt container timestamps after stream-copy concatenation (e.g., mismatched timebases
/// multiplying a 2h video header into 288h).
pub fn is_merged_duration_sane(actual_secs: f64, expected_secs: f64) -> bool {
    if !actual_secs.is_finite() || actual_secs <= 0.0 {
        return false;
    }
    if expected_secs < 10.0 {
        return true;
    }
    let max_allowed = expected_secs * 1.5 + 30.0;
    let min_allowed = (expected_secs * 0.5 - 30.0).max(0.1);
    actual_secs >= min_allowed && actual_secs <= max_allowed
}

/// Picks a consistent `video_track_timescale` across segments: preserves the shared timescale when all
/// segments match, otherwise picks the largest known timescale (or `90_000` if unknown).
pub fn pick_target_timescale(scales: &[Option<u32>]) -> u32 {
    let known: Vec<u32> = scales.iter().copied().flatten().filter(|&s| s > 0).collect();
    if known.is_empty() {
        return 90_000;
    }
    let first = known[0];
    if known.iter().all(|&s| s == first) {
        first
    } else {
        *known.iter().max().unwrap_or(&90_000)
    }
}

/// Losslessly remuxes a single segment to a target `video_track_timescale` without re-encoding.
async fn normalize_segment_timescale(
    ffmpeg_str: &str,
    input: &Path,
    output: &Path,
    target_ts: u32,
) -> Result<(), AppError> {
    let ts_arg = target_ts.to_string();
    let mut cmd = build_low_priority_ffmpeg_command(ffmpeg_str);
    cmd.args(["-y", "-hide_banner", "-nostats", "-v", "warning", "-i"])
        .arg(input)
        .args([
            "-map",
            "0:v:0",
            "-map",
            "0:a?",
            "-c",
            "copy",
            "-video_track_timescale",
            &ts_arg,
        ])
        .arg(output);
    run_ffmpeg_streaming(&mut cmd, 0.0, None).await?;
    Ok(())
}

/// Losslessly concatenates segments using `ffmpeg -f concat -c copy` (zero re-encoding).
pub async fn concat_segments(segments: &[PathBuf], output: &Path) -> Result<(), AppError> {
    concat_segments_with_hooks(segments, output, 0.0, None).await
}

/// Losslessly concatenates segments using `ffmpeg -f concat -c copy` with timebase normalization,
/// streaming progress, logs, PID callback, cancellation support, and post-merge duration sanity check.
pub async fn concat_segments_with_hooks(
    segments: &[PathBuf],
    output: &Path,
    total_duration_secs: f64,
    hooks: Option<&FfmpegRunHooks>,
) -> Result<(), AppError> {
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

    let ffmpeg_bin = resolve_media_binary("ffmpeg", None);
    let ffmpeg_str = ffmpeg_bin.to_string_lossy().to_string();

    let mut scales = Vec::with_capacity(segments.len());
    let mut probed_total = 0.0_f64;
    for seg in segments {
        if let Ok(pr) = probe_video(seg).await {
            scales.push(pr.video_timescale);
            probed_total += pr.duration_secs.max(0.0);
        } else {
            scales.push(None);
        }
    }
    let expected_dur = if total_duration_secs > 0.0 {
        total_duration_secs
    } else {
        probed_total
    };
    let target_ts = pick_target_timescale(&scales);
    let has_mismatch = scales.iter().any(|&s| s.is_some_and(|v| v != target_ts));

    let norm_dir = output.with_extension("norm_tmp");
    let mut effective_segments = Vec::with_capacity(segments.len());
    if has_mismatch {
        if let Some(cb) = hooks.and_then(|h| h.on_log_line.as_ref()) {
            cb(format!(
                "Normalizando timescale dos vídeos para {target_ts} (sem re-encode) antes da junção..."
            ));
        }
        std::fs::create_dir_all(&norm_dir).map_err(|e| {
            AppError::storage(
                "concat_norm_dir_failed",
                format!("Falha ao criar pasta temporária de normalização: {e}"),
                "Verifique espaço em disco e permissões.",
            )
        })?;
        for (idx, (seg, scale)) in segments.iter().zip(scales.iter()).enumerate() {
            if scale.is_some_and(|v| v != target_ts) {
                let ext = seg.extension().and_then(|e| e.to_str()).unwrap_or("mp4");
                let norm_path = norm_dir.join(format!("norm_{idx:03}.{ext}"));
                let norm_res =
                    normalize_segment_timescale(&ffmpeg_str, seg, &norm_path, target_ts).await;
                if let Err(e) = norm_res {
                    let _ = std::fs::remove_dir_all(&norm_dir);
                    return Err(e);
                }
                effective_segments.push(norm_path);
            } else {
                effective_segments.push(seg.clone());
            }
        }
    } else {
        effective_segments.extend(segments.iter().cloned());
    }

    let list_path = output.with_extension("concat.txt");
    let mut content = String::new();
    for seg in &effective_segments {
        let escaped = seg.display().to_string().replace('\'', "'\\''");
        content.push_str(&format!("file '{escaped}'\n"));
    }
    if let Err(e) = std::fs::write(&list_path, content) {
        let _ = std::fs::remove_dir_all(&norm_dir);
        return Err(AppError::storage(
            "concat_list_failed",
            format!("Falha ao criar lista temporária de concatenação: {e}"),
            "Verifique espaço em disco e permissões.",
        ));
    }

    let ts_arg = target_ts.to_string();
    let mut cmd = build_low_priority_ffmpeg_command(&ffmpeg_str);
    cmd.args([
        "-y",
        "-hide_banner",
        "-nostats",
        "-v",
        "warning",
        "-fflags",
        "+genpts",
        "-f",
        "concat",
        "-safe",
        "0",
        "-progress",
        "pipe:1",
        "-i",
    ])
    .arg(&list_path)
    .args([
        "-c",
        "copy",
        "-avoid_negative_ts",
        "make_zero",
        "-video_track_timescale",
        &ts_arg,
        "-movflags",
        "+faststart",
    ])
    .arg(output);

    let run_res = run_ffmpeg_streaming(&mut cmd, expected_dur, hooks).await;
    let _ = std::fs::remove_file(&list_path);
    let _ = std::fs::remove_dir_all(&norm_dir);
    run_res?;

    let valid_size = output.metadata().map(|m| m.len() > 0).unwrap_or(false);
    if !valid_size {
        return Err(AppError::new(
            ErrorModule::Ffmpeg,
            "concat_empty_output",
            "FFmpeg concluiu a junção, mas o arquivo final está vazio ou ausente",
            "Verifique o espaço em disco e os segmentos originais.",
        ));
    }

    if expected_dur >= 10.0
        && let Ok(out_probe) = probe_video(output).await
        && !is_merged_duration_sane(out_probe.duration_secs, expected_dur)
    {
        let _ = std::fs::remove_file(output);
        return Err(AppError::new(
            ErrorModule::Ffmpeg,
            "concat_corrupt_timestamps",
            format!(
                "Duração do vídeo unido ficou inconsistente ({:.0}s vs {:.0}s esperado); arquivo descartado",
                out_probe.duration_secs, expected_dur
            ),
            "Os arquivos originais podem ter codecs ou timestamps incompatíveis. Tente enfileirá-los separadamente.",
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

    #[test]
    fn rejects_corrupt_288h_merged_duration_regression() {
        // Real regression: ~2h14m (8086s) merged exploded to 1039046s (~288h)
        assert!(!is_merged_duration_sane(1_039_046.8, 8_086.0));
        assert!(is_merged_duration_sane(4_043.0, 4_043.0));
        assert!(is_merged_duration_sane(4_060.0, 4_043.0));
        assert!(!is_merged_duration_sane(0.0, 4_043.0));
        assert!(is_merged_duration_sane(5.0, 4.0));
    }

    #[test]
    fn picks_consistent_target_timescale() {
        assert_eq!(pick_target_timescale(&[Some(60), Some(60)]), 60);
        assert_eq!(pick_target_timescale(&[Some(60), Some(15360)]), 15360);
        assert_eq!(pick_target_timescale(&[None, Some(60)]), 60);
        assert_eq!(pick_target_timescale(&[None, None]), 90_000);
    }
}
