use crate::editor::filtergraph::{probe_has_audio, run_filtergraph_render};
use crate::editor::hw_encoder::{
    detect_hw_video_encoder, effective_cpu_threads, is_full_video_span,
};
use crate::editor::lossless_cut::render_lossless_cuts;
use crate::editor::progress::{
    FfmpegRunHooks, build_low_priority_ffmpeg_command, run_ffmpeg_streaming,
};
use crate::editor::silence::KeepSegment;
use crate::installer::resolve_media_binary;
use crate::thumbnail::editorial::find_system_bold_font;
use seshreel_core::{AppError, EditingConfig, ErrorModule};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct RenderOutcome {
    pub output_path: PathBuf,
    pub edited: bool,
    pub encoder_used: String,
}

fn emit_log(hooks: Option<&FfmpegRunHooks>, line: impl Into<String>) {
    if let Some(cb) = hooks.and_then(|h| h.on_log_line.as_ref()) {
        cb(line.into());
    }
}

/// Executes deterministic FFmpeg editing:
/// - Fast-path `-c:v copy` when no video frames change (only audio filters like `loudnorm`/`afftdn`).
/// - Hardware GPU encoding (`VAAPI` / `NVENC` / `AMF` / `QSV`) with automatic CPU fallback when re-encoding is needed.
/// - Low CPU priority and gentle thread cap so desktop UI and games stay responsive.
#[allow(clippy::too_many_arguments)]
pub async fn render_edited_video(
    input_path: &Path,
    output_path: &Path,
    keep_segments: &[KeepSegment],
    cfg: &EditingConfig,
    lower_third_title: Option<&str>,
    lower_third_subtitle: Option<&str>,
    width: u32,
    height: u32,
    is_short: bool,
) -> Result<PathBuf, AppError> {
    let outcome = render_edited_video_with_hooks(
        input_path,
        output_path,
        keep_segments,
        cfg,
        lower_third_title,
        lower_third_subtitle,
        width,
        height,
        is_short,
        0.0,
        None,
    )
    .await?;
    Ok(outcome.output_path)
}

#[allow(clippy::too_many_arguments)]
pub async fn render_edited_video_with_hooks(
    input_path: &Path,
    output_path: &Path,
    keep_segments: &[KeepSegment],
    cfg: &EditingConfig,
    lower_third_title: Option<&str>,
    lower_third_subtitle: Option<&str>,
    width: u32,
    height: u32,
    is_short: bool,
    total_duration_secs: f64,
    hooks: Option<&FfmpegRunHooks>,
) -> Result<RenderOutcome, AppError> {
    if let Some(parent) = output_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| {
            AppError::storage(
                "edit_dir_failed",
                format!("Falha ao criar pasta de edição: {e}"),
                "Verifique permissões de escrita.",
            )
        })?;
    }

    let watermark_path = cfg
        .watermark_path
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .filter(|p| p.exists());
    let has_lower_third = cfg.lower_third_enabled
        && lower_third_title.is_some_and(|s| !s.trim().is_empty())
        && find_system_bold_font().is_some();
    let has_audio = probe_has_audio(input_path).await;
    let has_audio_filters = has_audio && (cfg.denoise_audio || cfg.normalize_audio);
    let ffmpeg_bin = resolve_media_binary("ffmpeg", None);
    let ffmpeg_str = ffmpeg_bin.to_string_lossy().to_string();

    // Fast-path: no video cut, no lower third, no watermark.
    if is_full_video_span(keep_segments, total_duration_secs)
        && !has_lower_third
        && watermark_path.is_none()
    {
        if !has_audio_filters {
            emit_log(hooks, "Nenhuma alteração necessária — mantendo arquivo original.");
            return Ok(RenderOutcome {
                output_path: input_path.to_path_buf(),
                edited: false,
                encoder_used: "Original (sem re-encode)".to_string(),
            });
        }

        let mut a_filters = Vec::new();
        if cfg.denoise_audio {
            a_filters.push("highpass=f=80".to_string());
            a_filters.push("lowpass=f=12000".to_string());
            a_filters.push("afftdn=nf=-25".to_string());
        }
        if cfg.normalize_audio {
            a_filters.push("loudnorm=I=-16:TP=-1.5:LRA=11".to_string());
        }

        emit_log(
            hooks,
            "Fast-path ativado: copiando vídeo intacto (-c:v copy) e processando apenas o áudio.",
        );
        let mut cmd = build_low_priority_ffmpeg_command(&ffmpeg_str);
        cmd.args([
            "-y",
            "-hide_banner",
            "-nostats",
            "-v",
            "warning",
            "-progress",
            "pipe:1",
            "-i",
        ])
        .arg(input_path)
        .args([
            "-c:v",
            "copy",
            "-af",
            &a_filters.join(","),
            "-c:a",
            "aac",
            "-b:a",
            "192k",
            "-movflags",
            "+faststart",
        ])
        .arg(output_path);

        run_ffmpeg_streaming(&mut cmd, total_duration_secs, hooks).await?;
        if !output_path.exists() {
            return Err(AppError::new(
                ErrorModule::Ffmpeg,
                "edit_render_failed",
                "FFmpeg concluiu, mas o arquivo de saída não foi encontrado",
                "Verifique o espaço em disco e tente novamente.",
            ));
        }
        return Ok(RenderOutcome {
            output_path: output_path.to_path_buf(),
            edited: true,
            encoder_used: "Cópia direta (-c:v copy)".to_string(),
        });
    }

    // Fast-path lossless cut: only cuts (e.g., AFK/static-screen trims), no overlays or audio filters.
    if !has_lower_third && watermark_path.is_none() && !has_audio_filters && !keep_segments.is_empty()
    {
        emit_log(
            hooks,
            "Fast-path lossless: cortando trechos sem re-encodar (-c copy)...",
        );
        match render_lossless_cuts(&ffmpeg_str, input_path, output_path, keep_segments, hooks).await
        {
            Ok(()) => {
                return Ok(RenderOutcome {
                    output_path: output_path.to_path_buf(),
                    edited: true,
                    encoder_used: "Corte rápido sem re-encode (-c copy)".to_string(),
                });
            }
            Err(e) if e.code == "ffmpeg_cancelled" => return Err(e),
            Err(e) => {
                emit_log(
                    hooks,
                    format!(
                        "Corte lossless falhou ({}); usando renderização completa.",
                        e.root_cause
                    ),
                );
            }
        }
    }

    // Full filtergraph path (cuts / lower-third / watermark)
    let target_dur = if keep_segments.is_empty() {
        total_duration_secs
    } else {
        keep_segments.iter().map(|s| (s.end - s.start).max(0.0)).sum()
    };

    let hw_encoder = if cfg.use_hw_accel {
        detect_hw_video_encoder(&ffmpeg_bin).await
    } else {
        None
    };

    if let Some(hw) = hw_encoder {
        emit_log(hooks, format!("Tentando renderização acelerada por {}.", hw.label()));
        let hw_res = run_filtergraph_render(
            &ffmpeg_str,
            input_path,
            output_path,
            keep_segments,
            cfg,
            lower_third_title,
            lower_third_subtitle,
            watermark_path.as_deref(),
            width,
            height,
            is_short,
            has_audio,
            Some(hw),
            target_dur,
            hooks,
        )
        .await;
        match hw_res {
            Ok(()) if output_path.exists() => {
                return Ok(RenderOutcome {
                    output_path: output_path.to_path_buf(),
                    edited: true,
                    encoder_used: hw.label().to_string(),
                });
            }
            Err(e) if e.code == "ffmpeg_cancelled" => return Err(e),
            Err(e) => {
                emit_log(
                    hooks,
                    format!("GPU {} falhou ({}); usando fallback CPU libx264.", hw.label(), e.root_cause),
                );
            }
            Ok(()) => {}
        }
    }

    let threads = effective_cpu_threads(cfg.max_cpu_threads);
    emit_log(
        hooks,
        format!("Renderizando via CPU libx264 ({threads} threads, prioridade baixa)."),
    );
    run_filtergraph_render(
        &ffmpeg_str,
        input_path,
        output_path,
        keep_segments,
        cfg,
        lower_third_title,
        lower_third_subtitle,
        watermark_path.as_deref(),
        width,
        height,
        is_short,
        has_audio,
        None,
        target_dur,
        hooks,
    )
    .await?;

    if !output_path.exists() {
        return Err(AppError::new(
            ErrorModule::Ffmpeg,
            "edit_render_failed",
            "FFmpeg finalizou sem gerar o arquivo editado",
            "Verifique as configurações em Ajustes > Estúdio ou use preset 'Nenhuma'.",
        ));
    }

    Ok(RenderOutcome {
        output_path: output_path.to_path_buf(),
        edited: true,
        encoder_used: format!("CPU libx264 ({threads}t)"),
    })
}
