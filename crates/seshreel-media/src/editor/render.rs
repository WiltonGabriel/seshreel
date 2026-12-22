use crate::editor::progress::{
    FfmpegRunHooks, build_low_priority_ffmpeg_command, run_ffmpeg_streaming,
};
use crate::editor::silence::KeepSegment;
use crate::installer::resolve_media_binary;
use crate::thumbnail::editorial::{escape_drawtext, find_system_bold_font};
use seshreel_core::{AppError, EditingConfig, ErrorModule};
use std::path::{Path, PathBuf};
use tokio::process::Command;

#[derive(Debug, Clone)]
pub struct RenderOutcome {
    pub output_path: PathBuf,
    pub edited: bool,
    pub encoder_used: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HwEncoder {
    Vaapi,
    Nvenc,
    Amf,
    Qsv,
}

impl HwEncoder {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Vaapi => "GPU VAAPI (h264_vaapi)",
            Self::Nvenc => "GPU NVENC (h264_nvenc)",
            Self::Amf => "GPU AMF (h264_amf)",
            Self::Qsv => "GPU QSV (h264_qsv)",
        }
    }

    pub fn codec_name(&self) -> &'static str {
        match self {
            Self::Vaapi => "h264_vaapi",
            Self::Nvenc => "h264_nvenc",
            Self::Amf => "h264_amf",
            Self::Qsv => "h264_qsv",
        }
    }
}

/// Returns `true` when `keep_segments` covers the entire video with no trimming/cutting.
pub fn is_full_video_span(keep_segments: &[KeepSegment], total_duration_secs: f64) -> bool {
    if keep_segments.is_empty() {
        return true;
    }
    if keep_segments.len() != 1 {
        return false;
    }
    let seg = &keep_segments[0];
    let starts_at_zero = seg.start <= 0.15;
    let ends_at_end = total_duration_secs <= 0.0 || seg.end >= total_duration_secs - 0.15;
    starts_at_zero && ends_at_end
}

/// Computes the CPU thread cap for `libx264` so editing stays gentle when `max_cpu_threads == 0`.
pub fn effective_cpu_threads(max_cpu_threads: u32) -> u32 {
    if max_cpu_threads > 0 {
        return max_cpu_threads.clamp(1, 64);
    }
    let logical = std::thread::available_parallelism()
        .map(|n| n.get() as u32)
        .unwrap_or(4);
    (logical / 2).max(1)
}

/// Detects an available hardware H.264 encoder for the current platform.
pub async fn detect_hw_video_encoder(ffmpeg_bin: &Path) -> Option<HwEncoder> {
    let out = Command::new(ffmpeg_bin)
        .args(["-hide_banner", "-encoders"])
        .output()
        .await
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let list = String::from_utf8_lossy(&out.stdout);

    #[cfg(target_os = "linux")]
    {
        if Path::new("/dev/dri/renderD128").exists() && list.contains("h264_vaapi") {
            return Some(HwEncoder::Vaapi);
        }
        None
    }

    #[cfg(target_os = "windows")]
    {
        if list.contains("h264_nvenc") {
            return Some(HwEncoder::Nvenc);
        }
        if list.contains("h264_amf") {
            return Some(HwEncoder::Amf);
        }
        if list.contains("h264_qsv") {
            return Some(HwEncoder::Qsv);
        }
        None
    }

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    {
        let _ = list;
        None
    }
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

#[allow(clippy::too_many_arguments)]
async fn run_filtergraph_render(
    ffmpeg_str: &str,
    input_path: &Path,
    output_path: &Path,
    keep_segments: &[KeepSegment],
    cfg: &EditingConfig,
    lower_third_title: Option<&str>,
    lower_third_subtitle: Option<&str>,
    watermark_path: Option<&Path>,
    width: u32,
    height: u32,
    is_short: bool,
    has_audio: bool,
    hw: Option<HwEncoder>,
    target_duration_secs: f64,
    hooks: Option<&FfmpegRunHooks>,
) -> Result<(), AppError> {
    let mut args: Vec<String> = vec![
        "-y".into(),
        "-hide_banner".into(),
        "-nostats".into(),
        "-v".into(),
        "warning".into(),
        "-progress".into(),
        "pipe:1".into(),
    ];

    if hw == Some(HwEncoder::Vaapi) {
        args.extend(["-vaapi_device".into(), "/dev/dri/renderD128".into()]);
    }

    args.push("-i".into());
    args.push(input_path.display().to_string());

    if let Some(wm) = watermark_path {
        args.push("-i".into());
        args.push(wm.display().to_string());
    }

    let mut fc_parts = Vec::new();
    let seg_count = keep_segments.len().max(1);

    // 1. Video & audio segment trimming/concatenation
    let (v_base, a_base) = if keep_segments.is_empty() {
        ("[0:v]".to_string(), "[0:a]".to_string())
    } else if keep_segments.len() == 1 {
        let s = &keep_segments[0];
        fc_parts.push(format!(
            "[0:v]trim=start={:.3}:end={:.3},setpts=PTS-STARTPTS[v0]",
            s.start, s.end
        ));
        if has_audio {
            fc_parts.push(format!(
                "[0:a]atrim=start={:.3}:end={:.3},asetpts=PTS-STARTPTS[a0]",
                s.start, s.end
            ));
        }
        ("[v0]".to_string(), "[a0]".to_string())
    } else {
        let mut concat_inputs = String::new();
        for (i, s) in keep_segments.iter().enumerate() {
            fc_parts.push(format!(
                "[0:v]trim=start={:.3}:end={:.3},setpts=PTS-STARTPTS[vs{i}]",
                s.start, s.end
            ));
            if has_audio {
                fc_parts.push(format!(
                    "[0:a]atrim=start={:.3}:end={:.3},asetpts=PTS-STARTPTS[as{i}]",
                    s.start, s.end
                ));
                concat_inputs.push_str(&format!("[vs{i}][as{i}]"));
            } else {
                concat_inputs.push_str(&format!("[vs{i}]"));
            }
        }
        if has_audio {
            fc_parts.push(format!("{concat_inputs}concat=n={seg_count}:v=1:a=1[vcat][acat]"));
            ("[vcat]".to_string(), "[acat]".to_string())
        } else {
            fc_parts.push(format!("{concat_inputs}concat=n={seg_count}:v=1:a=0[vcat]"));
            ("[vcat]".to_string(), String::new())
        }
    };

    // 2. Audio filters (denoise + EBU R128 loudness normalization)
    let a_out = if !has_audio {
        String::new()
    } else {
        let mut a_filters = Vec::new();
        if cfg.denoise_audio {
            a_filters.push("highpass=f=80".to_string());
            a_filters.push("lowpass=f=12000".to_string());
            a_filters.push("afftdn=nf=-25".to_string());
        }
        if cfg.normalize_audio {
            a_filters.push("loudnorm=I=-16:TP=-1.5:LRA=11".to_string());
        }
        if a_filters.is_empty() {
            a_base
        } else {
            fc_parts.push(format!("{a_base}{}[aout]", a_filters.join(",")));
            "[aout]".to_string()
        }
    };

    // 3. Video overlays: optional lower-third bar & optional watermark
    let mut v_cur = v_base;
    if cfg.lower_third_enabled
        && let Some(name) = lower_third_title.filter(|s| !s.trim().is_empty())
        && let Some(font_path) = find_system_bold_font()
    {
        let dur = cfg.lower_third_duration_secs.max(2);
        let h = height.max(360);
        let w = width.max(360);
        let box_h = if is_short { (h / 11).clamp(72, 120) } else { (h / 9).clamp(68, 110) };
        let box_y = h.saturating_sub(box_h + (h / 14).max(28));
        let box_x = (w / 24).max(20);
        let accent = format!("0x{}", cfg.lower_third_accent_hex.trim().trim_start_matches('#'));
        let font_esc = font_path.replace('\\', "/").replace(':', "\\:");
        let title_esc = escape_drawtext(name.trim());
        let name_size = (box_h / 3).clamp(20, 34);
        let role_size = (box_h / 5).clamp(14, 22);
        let text_x = box_x + 22;

        let mut lt = format!(
            "{v_cur}drawbox=x={box_x}:y={box_y}:w=iw*0.58:h={box_h}:color=0x0F172A@0.82:t=fill:enable='between(t,0.4,{dur})',drawbox=x={box_x}:y={box_y}:w=8:h={box_h}:color={accent}@1.0:t=fill:enable='between(t,0.4,{dur})',drawtext=fontfile='{font_esc}':text='{title_esc}':x={text_x}:y={}:fontsize={name_size}:fontcolor=white:enable='between(t,0.4,{dur})'",
            box_y + (box_h / 5)
        );
        if let Some(sub) = lower_third_subtitle.filter(|s| !s.trim().is_empty()) {
            let sub_esc = escape_drawtext(sub.trim());
            lt.push_str(&format!(
                ",drawtext=fontfile='{font_esc}':text='{sub_esc}':x={text_x}:y={}:fontsize={role_size}:fontcolor=0xCBD5E1:enable='between(t,0.4,{dur})'",
                box_y + (box_h * 3 / 5)
            ));
        }
        lt.push_str("[vlt]");
        fc_parts.push(lt);
        v_cur = "[vlt]".to_string();
    }

    if watermark_path.is_some() {
        let wm_h = (height / 14).clamp(32, 84);
        fc_parts.push(format!("[1:v]scale=-1:{wm_h}[wm]"));
        fc_parts.push(format!("{v_cur}[wm]overlay=W-w-24:24[vout]"));
        v_cur = "[vout]".to_string();
    }

    if hw == Some(HwEncoder::Vaapi) {
        fc_parts.push(format!("{v_cur}format=nv12,hwupload[vvaapi]"));
        v_cur = "[vvaapi]".to_string();
    }

    if !fc_parts.is_empty() {
        args.push("-filter_complex".into());
        args.push(fc_parts.join(";"));
        args.push("-map".into());
        args.push(v_cur);
        if has_audio && !a_out.is_empty() {
            args.push("-map".into());
            args.push(a_out);
        }
    }

    match hw {
        Some(HwEncoder::Vaapi) => {
            args.extend(["-c:v".into(), "h264_vaapi".into(), "-qp".into(), "20".into()]);
        }
        Some(HwEncoder::Nvenc) => {
            args.extend([
                "-c:v".into(),
                "h264_nvenc".into(),
                "-preset".into(),
                "p4".into(),
                "-cq".into(),
                "20".into(),
                "-pix_fmt".into(),
                "yuv420p".into(),
            ]);
        }
        Some(HwEncoder::Amf) => {
            args.extend([
                "-c:v".into(),
                "h264_amf".into(),
                "-quality".into(),
                "balanced".into(),
                "-qp_i".into(),
                "20".into(),
                "-qp_p".into(),
                "20".into(),
                "-pix_fmt".into(),
                "yuv420p".into(),
            ]);
        }
        Some(HwEncoder::Qsv) => {
            args.extend([
                "-c:v".into(),
                "h264_qsv".into(),
                "-global_quality".into(),
                "20".into(),
                "-pix_fmt".into(),
                "yuv420p".into(),
            ]);
        }
        None => {
            let threads = effective_cpu_threads(cfg.max_cpu_threads);
            args.extend([
                "-c:v".into(),
                "libx264".into(),
                "-preset".into(),
                "veryfast".into(),
                "-crf".into(),
                "20".into(),
                "-threads".into(),
                threads.to_string(),
                "-pix_fmt".into(),
                "yuv420p".into(),
            ]);
        }
    }

    if has_audio {
        args.extend(["-c:a".into(), "aac".into(), "-b:a".into(), "192k".into()]);
    } else {
        args.push("-an".into());
    }
    args.extend([
        "-colorspace".into(),
        "bt709".into(),
        "-color_primaries".into(),
        "bt709".into(),
        "-color_trc".into(),
        "bt709".into(),
        "-color_range".into(),
        "tv".into(),
        "-movflags".into(),
        "+faststart".into(),
        output_path.display().to_string(),
    ]);

    let mut cmd = build_low_priority_ffmpeg_command(ffmpeg_str);
    cmd.args(&args);
    run_ffmpeg_streaming(&mut cmd, target_duration_secs, hooks).await?;
    Ok(())
}

async fn probe_has_audio(path: &Path) -> bool {
    let out = Command::new(resolve_media_binary("ffprobe", None))
        .args([
            "-v",
            "error",
            "-select_streams",
            "a",
            "-show_entries",
            "stream=index",
            "-of",
            "csv=p=0",
        ])
        .arg(path)
        .output()
        .await;
    match out {
        Ok(o) if o.status.success() => !String::from_utf8_lossy(&o.stdout).trim().is_empty(),
        // Default to true if ffprobe is unavailable so normal videos keep audio.
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_full_video_span_for_copy_fast_path() {
        assert!(is_full_video_span(&[], 120.0));
        assert!(is_full_video_span(
            &[KeepSegment {
                start: 0.0,
                end: 120.0
            }],
            120.0
        ));
        assert!(is_full_video_span(
            &[KeepSegment {
                start: 0.1,
                end: 119.9
            }],
            120.0
        ));
        assert!(!is_full_video_span(
            &[KeepSegment {
                start: 5.0,
                end: 120.0
            }],
            120.0
        ));
        assert!(!is_full_video_span(
            &[
                KeepSegment {
                    start: 0.0,
                    end: 50.0
                },
                KeepSegment {
                    start: 60.0,
                    end: 120.0
                }
            ],
            120.0
        ));
    }

    #[test]
    fn computes_gentle_cpu_threads() {
        assert_eq!(effective_cpu_threads(4), 4);
        assert!(effective_cpu_threads(0) >= 1);
    }
}
