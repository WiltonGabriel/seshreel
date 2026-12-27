use crate::editor::hw_encoder::{HwEncoder, effective_cpu_threads};
use crate::editor::progress::{
    FfmpegRunHooks, build_low_priority_ffmpeg_command, run_ffmpeg_streaming,
};
use crate::editor::silence::KeepSegment;
use crate::installer::resolve_media_binary;
use crate::thumbnail::editorial::{escape_drawtext, find_system_bold_font};
use seshreel_core::{AppError, EditingConfig};
use std::path::Path;
use tokio::process::Command;

#[allow(clippy::too_many_arguments)]
pub(crate) async fn run_filtergraph_render(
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

pub(crate) async fn probe_has_audio(path: &Path) -> bool {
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
