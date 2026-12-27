pub mod afk;
pub mod filtergraph;
pub mod hw_encoder;
pub mod lossless_cut;
pub mod progress;
pub mod render;
pub mod silence;
pub mod subtitles;

pub use afk::{
    detect_afk_freezes, merge_cut_intervals, merge_cut_intervals_checked, parse_freezedetect_stderr,
};
pub use hw_encoder::{
    HwEncoder, detect_hw_video_encoder, effective_cpu_threads, is_full_video_span,
};
pub use progress::{FfmpegProgressUpdate, FfmpegRunHooks};
pub use render::{RenderOutcome, render_edited_video, render_edited_video_with_hooks};
pub use silence::{KeepSegment, build_keep_segments, detect_silences, detect_silences_with_hooks};
pub use subtitles::{
    burn_subtitles_into_video, burn_subtitles_into_video_with_hooks, escape_subtitles_filter_path,
};

use crate::probe::VideoProbe;
use seshreel_core::{AiEditPlan, AppError, EditingConfig, EditingPreset};
use std::path::{Path, PathBuf};

/// Classifies a video as Short (YouTube Shorts / TikTok) based on user-configured thresholds.
pub fn detect_is_short(probe: &VideoProbe, max_duration_secs: u32, require_vertical: bool) -> bool {
    if probe.duration_secs <= 0.0 || probe.duration_secs > max_duration_secs.max(1) as f64 {
        return false;
    }
    if require_vertical {
        probe.height >= probe.width && probe.height > 0
    } else {
        true
    }
}

#[derive(Debug, Clone)]
pub struct EditOutcome {
    pub output_path: PathBuf,
    pub edited: bool,
    pub segments_kept: usize,
    pub encoder_used: String,
    pub all_static_frozen: bool,
    pub afk_cuts_count: u32,
    pub afk_removed_secs: u64,
}

/// Applies the configured video editing preset (`None`, `Basic`, `Polished`, `AiDirected`).
/// For `EditingPreset::None`, returns the input path untouched with zero re-encoding.
#[allow(clippy::too_many_arguments)]
pub async fn apply_video_editing(
    input_path: &Path,
    output_path: &Path,
    probe: &VideoProbe,
    cfg: &EditingConfig,
    effective_preset: EditingPreset,
    ai_plan: Option<&AiEditPlan>,
    is_short: bool,
) -> Result<EditOutcome, AppError> {
    apply_video_editing_with_hooks(
        input_path,
        output_path,
        probe,
        cfg,
        effective_preset,
        ai_plan,
        is_short,
        None,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn apply_video_editing_with_hooks(
    input_path: &Path,
    output_path: &Path,
    probe: &VideoProbe,
    cfg: &EditingConfig,
    effective_preset: EditingPreset,
    ai_plan: Option<&AiEditPlan>,
    is_short: bool,
    hooks: Option<&FfmpegRunHooks>,
) -> Result<EditOutcome, AppError> {
    apply_video_editing_with_freezes_and_hooks(
        input_path,
        output_path,
        probe,
        cfg,
        effective_preset,
        ai_plan,
        is_short,
        None,
        hooks,
    )
    .await
}

#[allow(clippy::too_many_arguments)]
pub async fn apply_video_editing_with_freezes_and_hooks(
    input_path: &Path,
    output_path: &Path,
    probe: &VideoProbe,
    cfg: &EditingConfig,
    effective_preset: EditingPreset,
    ai_plan: Option<&AiEditPlan>,
    is_short: bool,
    precomputed_freezes: Option<&[(f64, f64)]>,
    hooks: Option<&FfmpegRunHooks>,
) -> Result<EditOutcome, AppError> {
    if effective_preset == EditingPreset::None {
        return Ok(EditOutcome {
            output_path: input_path.to_path_buf(),
            edited: false,
            segments_kept: 1,
            encoder_used: "Original (sem edição)".to_string(),
            all_static_frozen: false,
            afk_cuts_count: 0,
            afk_removed_secs: 0,
        });
    }

    let (trim_edges, cut_middle, use_denoise, use_lower_third) = match effective_preset {
        EditingPreset::None => unreachable!(),
        EditingPreset::Basic => (cfg.trim_silence_edges, false, false, false),
        EditingPreset::Polished => (
            cfg.trim_silence_edges,
            cfg.cut_middle_pauses,
            cfg.denoise_audio,
            cfg.lower_third_enabled,
        ),
        EditingPreset::AiDirected => (
            cfg.trim_silence_edges,
            cfg.cut_middle_pauses,
            cfg.denoise_audio,
            cfg.lower_third_enabled,
        ),
    };

    let mut keep_segments = if let Some(plan) = ai_plan
        && !plan.keep_segments.is_empty()
    {
        plan.keep_segments
            .iter()
            .map(|s| KeepSegment {
                start: s.start_secs,
                end: s.end_secs,
            })
            .collect()
    } else if trim_edges || cut_middle {
        if let Some(cb) = hooks.and_then(|h| h.on_log_line.as_ref()) {
            cb("Analisando silêncios no áudio (-vn, sem decodificar vídeo)...".to_string());
        }
        let silences = detect_silences_with_hooks(
            input_path,
            cfg.silence_noise_db,
            cfg.min_silence_secs,
            probe.duration_secs,
            hooks,
        )
        .await;
        if is_cancelled(hooks) {
            return Err(AppError::new(
                seshreel_core::ErrorModule::Ffmpeg,
                "ffmpeg_cancelled",
                "Edição cancelada pelo usuário",
                "Prosseguindo sem a etapa cancelada.",
            ));
        }
        build_keep_segments(probe.duration_secs, &silences, trim_edges, cut_middle, 0.25)
    } else {
        vec![KeepSegment {
            start: 0.0,
            end: probe.duration_secs,
        }]
    };

    let all_static_frozen = false;
    let mut afk_cuts_count: u32 = 0;
    let mut afk_removed_secs: u64 = 0;
    if cfg.cut_afk_freeze && probe.duration_secs > cfg.afk_min_secs.max(10) as f64 {
        let freezes = if let Some(pre) = precomputed_freezes {
            pre.to_vec()
        } else {
            if let Some(cb) = hooks.and_then(|h| h.on_log_line.as_ref()) {
                cb(format!(
                    "Verificando trechos parados/AFK (mín. {}s)...",
                    cfg.afk_min_secs.max(10)
                ));
            }
            let detected =
                detect_afk_freezes(input_path, cfg.afk_min_secs, probe.duration_secs, hooks).await;
            if is_cancelled(hooks) {
                return Err(AppError::new(
                    seshreel_core::ErrorModule::Ffmpeg,
                    "ffmpeg_cancelled",
                    "Edição cancelada pelo usuário",
                    "Prosseguindo sem a etapa cancelada.",
                ));
            }
            detected
        };
        if !freezes.is_empty() {
            let kept_before: f64 = keep_segments
                .iter()
                .map(|s| (s.end - s.start).max(0.0))
                .sum();
            let (merged, frozen_all) =
                merge_cut_intervals_checked(probe.duration_secs, &keep_segments, &freezes, 1.0);
            if frozen_all {
                if let Some(cb) = hooks.and_then(|h| h.on_log_line.as_ref()) {
                    cb("Vídeo quase 100% tela parada/loading — pausando para revisão sem re-encodar.".to_string());
                }
                return Ok(EditOutcome {
                    output_path: input_path.to_path_buf(),
                    edited: false,
                    segments_kept: 0,
                    encoder_used: "Tela estática/AFK detectada".to_string(),
                    all_static_frozen: true,
                    afk_cuts_count: freezes.len() as u32,
                    afk_removed_secs: probe.duration_secs.round().max(0.0) as u64,
                });
            }
            let kept_after: f64 = merged.iter().map(|s| (s.end - s.start).max(0.0)).sum();
            let removed = (kept_before - kept_after).max(0.0).round() as u64;
            if removed > 0 {
                afk_cuts_count = freezes.len() as u32;
                afk_removed_secs = removed;
            }
            if let Some(cb) = hooks.and_then(|h| h.on_log_line.as_ref()) {
                cb(format!(
                    "Detectado(s) {} trecho(s) AFK/tela parada — removendo automaticamente.",
                    freezes.len()
                ));
            }
            keep_segments = merged;
        }
    }

    let mut effective_cfg = cfg.clone();
    effective_cfg.denoise_audio = use_denoise;
    effective_cfg.lower_third_enabled = use_lower_third;

    let lt_title = ai_plan
        .and_then(|p| p.lower_third_title.as_deref())
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            if !cfg.lower_third_name.trim().is_empty() {
                Some(cfg.lower_third_name.as_str())
            } else {
                None
            }
        });
    let lt_sub = ai_plan
        .and_then(|p| p.lower_third_subtitle.as_deref())
        .filter(|s| !s.trim().is_empty())
        .or_else(|| {
            if !cfg.lower_third_role.trim().is_empty() {
                Some(cfg.lower_third_role.as_str())
            } else {
                None
            }
        });

    let rendered = render_edited_video_with_hooks(
        input_path,
        output_path,
        &keep_segments,
        &effective_cfg,
        lt_title,
        lt_sub,
        probe.width,
        probe.height,
        is_short,
        probe.duration_secs,
        hooks,
    )
    .await?;

    Ok(EditOutcome {
        output_path: rendered.output_path,
        edited: rendered.edited,
        segments_kept: keep_segments.len(),
        encoder_used: rendered.encoder_used,
        all_static_frozen,
        afk_cuts_count: if rendered.edited { afk_cuts_count } else { 0 },
        afk_removed_secs: if rendered.edited { afk_removed_secs } else { 0 },
    })
}

fn is_cancelled(hooks: Option<&FfmpegRunHooks>) -> bool {
    hooks
        .and_then(|h| h.cancel_rx.as_ref())
        .is_some_and(|rx| *rx.borrow())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_shorts_and_long_videos_by_threshold() {
        let vertical_short = VideoProbe {
            duration_secs: 55.0,
            width: 1080,
            height: 1920,
            size_bytes: 1,
            video_timescale: Some(60),
        };
        let vertical_long = VideoProbe {
            duration_secs: 240.0,
            width: 1080,
            height: 1920,
            size_bytes: 1,
            video_timescale: Some(60),
        };
        let horizontal_short = VideoProbe {
            duration_secs: 90.0,
            width: 1920,
            height: 1080,
            size_bytes: 1,
            video_timescale: Some(60),
        };

        assert!(detect_is_short(&vertical_short, 180, true));
        assert!(!detect_is_short(&vertical_long, 180, true));
        assert!(!detect_is_short(&horizontal_short, 180, true));
        assert!(detect_is_short(&horizontal_short, 180, false));
    }
}
