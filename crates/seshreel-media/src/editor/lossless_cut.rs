use crate::concat::{concat_segments_with_hooks, is_merged_duration_sane};
use crate::editor::progress::{
    FfmpegRunHooks, build_low_priority_ffmpeg_command, run_ffmpeg_streaming,
};
use crate::editor::silence::KeepSegment;
use crate::probe::probe_video;
use seshreel_core::{AppError, ErrorModule};
use std::path::{Path, PathBuf};

fn is_cancelled(hooks: Option<&FfmpegRunHooks>) -> bool {
    hooks
        .and_then(|h| h.cancel_rx.as_ref())
        .is_some_and(|rx| *rx.borrow())
}

/// Losslessly cuts `keep_segments` from `input_path` using stream copy (`-c copy`) and concatenates
/// them when there are multiple spans. Avoids expensive full re-encoding for AFK/static-screen trims.
pub async fn render_lossless_cuts(
    ffmpeg_str: &str,
    input_path: &Path,
    output_path: &Path,
    keep_segments: &[KeepSegment],
    hooks: Option<&FfmpegRunHooks>,
) -> Result<(), AppError> {
    let valid_segments: Vec<&KeepSegment> = keep_segments
        .iter()
        .filter(|s| (s.end - s.start) > 0.5)
        .collect();
    if valid_segments.is_empty() {
        return Err(AppError::new(
            ErrorModule::Ffmpeg,
            "lossless_cut_empty",
            "Nenhum segmento válido para corte lossless",
            "Use renderização completa ou mantenha o arquivo original.",
        ));
    }

    let target_ts = probe_video(input_path)
        .await
        .ok()
        .and_then(|p| p.video_timescale)
        .unwrap_or(90_000);
    let ts_arg = target_ts.to_string();
    let expected_kept_secs: f64 = valid_segments.iter().map(|s| s.end - s.start).sum();

    if valid_segments.len() == 1 {
        let seg = valid_segments[0];
        let start = seg.start.max(0.0);
        let dur = (seg.end - start).max(0.5);
        let mut cmd = build_low_priority_ffmpeg_command(ffmpeg_str);
        cmd.args([
            "-y",
            "-hide_banner",
            "-nostats",
            "-v",
            "warning",
            "-progress",
            "pipe:1",
            "-ss",
            &format!("{start:.3}"),
            "-i",
        ])
        .arg(input_path)
        .args([
            "-t",
            &format!("{dur:.3}"),
            "-map",
            "0:v:0",
            "-map",
            "0:a?",
            "-c",
            "copy",
            "-avoid_negative_ts",
            "make_zero",
            "-video_track_timescale",
            &ts_arg,
            "-movflags",
            "+faststart",
        ])
        .arg(output_path);
        run_ffmpeg_streaming(&mut cmd, expected_kept_secs, hooks).await?;
    } else {
        let tmp_dir = output_path.with_extension("cuts_tmp");
        std::fs::create_dir_all(&tmp_dir).map_err(|e| {
            AppError::storage(
                "lossless_cut_dir_failed",
                format!("Falha ao criar pasta temporária de corte: {e}"),
                "Verifique espaço em disco e permissões.",
            )
        })?;

        let mut parts: Vec<PathBuf> = Vec::with_capacity(valid_segments.len());
        let total_parts = valid_segments.len();
        for (idx, seg) in valid_segments.iter().enumerate() {
            if is_cancelled(hooks) {
                let _ = std::fs::remove_dir_all(&tmp_dir);
                return Err(AppError::new(
                    ErrorModule::Ffmpeg,
                    "ffmpeg_cancelled",
                    "Edição cancelada pelo usuário",
                    "Prosseguindo sem a etapa cancelada.",
                ));
            }
            if let Some(cb) = hooks.and_then(|h| h.on_log_line.as_ref()) {
                cb(format!(
                    "Extraindo parte {}/{total_parts} sem re-encode ({:.0}s - {:.0}s)...",
                    idx + 1,
                    seg.start,
                    seg.end
                ));
            }
            let start = seg.start.max(0.0);
            let dur = (seg.end - start).max(0.5);
            let part_path = tmp_dir.join(format!("part_{idx:03}.mp4"));
            let mut cmd = build_low_priority_ffmpeg_command(ffmpeg_str);
            cmd.args([
                "-y",
                "-hide_banner",
                "-nostats",
                "-v",
                "warning",
                "-progress",
                "pipe:1",
                "-ss",
                &format!("{start:.3}"),
                "-i",
            ])
            .arg(input_path)
            .args([
                "-t",
                &format!("{dur:.3}"),
                "-map",
                "0:v:0",
                "-map",
                "0:a?",
                "-c",
                "copy",
                "-avoid_negative_ts",
                "make_zero",
                "-video_track_timescale",
                &ts_arg,
            ])
            .arg(&part_path);
            if let Err(e) = run_ffmpeg_streaming(&mut cmd, dur, hooks).await {
                let _ = std::fs::remove_dir_all(&tmp_dir);
                return Err(e);
            }
            parts.push(part_path);
        }

        let concat_res =
            concat_segments_with_hooks(&parts, output_path, expected_kept_secs, hooks).await;
        let _ = std::fs::remove_dir_all(&tmp_dir);
        concat_res?;
    }

    let valid_size = output_path.metadata().map(|m| m.len() > 0).unwrap_or(false);
    if !valid_size {
        let _ = std::fs::remove_file(output_path);
        return Err(AppError::new(
            ErrorModule::Ffmpeg,
            "lossless_cut_empty_output",
            "Corte lossless concluiu sem gerar arquivo válido",
            "Tentando renderização completa.",
        ));
    }

    if expected_kept_secs >= 10.0
        && let Ok(out_probe) = probe_video(output_path).await
        && !is_merged_duration_sane(out_probe.duration_secs, expected_kept_secs)
    {
        let _ = std::fs::remove_file(output_path);
        return Err(AppError::new(
            ErrorModule::Ffmpeg,
            "lossless_cut_corrupt_duration",
            format!(
                "Duração após corte lossless ficou inconsistente ({:.0}s vs {:.0}s)",
                out_probe.duration_secs, expected_kept_secs
            ),
            "Tentando renderização completa.",
        ));
    }

    Ok(())
}
