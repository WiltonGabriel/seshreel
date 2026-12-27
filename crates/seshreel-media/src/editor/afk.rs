use crate::editor::progress::{FfmpegRunHooks, build_low_priority_ffmpeg_command, run_ffmpeg_streaming};
use crate::editor::silence::KeepSegment;
use crate::installer::resolve_media_binary;
use std::path::Path;

/// Runs FFmpeg `freezedetect` decoding keyframes only (`-discard nokey`) at low resolution
/// to quickly find long AFK / static-screen intervals `(start, end)` in seconds.
pub async fn detect_afk_freezes(
    video_path: &Path,
    min_freeze_secs: u32,
    total_duration_secs: f64,
    hooks: Option<&FfmpegRunHooks>,
) -> Vec<(f64, f64)> {
    let min_secs = min_freeze_secs.max(10);
    let filter = format!("scale=160:-2,freezedetect=n=-35dB:d={min_secs}");
    let ffmpeg = resolve_media_binary("ffmpeg", None);
    let mut cmd = build_low_priority_ffmpeg_command(&ffmpeg.to_string_lossy());
    cmd.args([
        "-hide_banner",
        "-nostats",
        "-progress",
        "pipe:1",
        "-discard",
        "nokey",
        "-i",
    ])
    .arg(video_path)
    .args(["-vf", &filter, "-an", "-f", "null", "-"]);

    match run_ffmpeg_streaming(&mut cmd, total_duration_secs, hooks).await {
        Ok(stderr) => parse_freezedetect_stderr(&stderr, total_duration_secs),
        Err(_) => Vec::new(),
    }
}

/// Parses FFmpeg `freezedetect` stderr lines into `(start, end)` intervals.
pub fn parse_freezedetect_stderr(stderr: &str, total_duration_secs: f64) -> Vec<(f64, f64)> {
    let mut intervals = Vec::new();
    let mut current_start: Option<f64> = None;

    for line in stderr.lines() {
        if let Some(pos) = line.find("freeze_start:") {
            let num = line[pos + "freeze_start:".len()..]
                .split_whitespace()
                .next()
                .and_then(|s| s.parse::<f64>().ok());
            current_start = num;
        } else if let Some(pos) = line.find("freeze_end:") {
            let num = line[pos + "freeze_end:".len()..]
                .split_whitespace()
                .next()
                .and_then(|s| s.parse::<f64>().ok());
            if let (Some(start), Some(end)) = (current_start.take(), num)
                && end > start
            {
                intervals.push((start, end));
            }
        }
    }

    if let Some(start) = current_start
        && total_duration_secs > start
    {
        intervals.push((start, total_duration_secs));
    }

    intervals
}

/// Subtracts long AFK freeze intervals (leaving `margin_secs` breathing room on each edge) from `base_keeps`.
/// Also returns `all_frozen = true` when virtually the entire video is static/loading.
pub fn merge_cut_intervals_checked(
    total_duration: f64,
    base_keeps: &[KeepSegment],
    freeze_cuts: &[(f64, f64)],
    margin_secs: f64,
) -> (Vec<KeepSegment>, bool) {
    if freeze_cuts.is_empty() {
        return (base_keeps.to_vec(), false);
    }

    let mut adjusted_cuts: Vec<(f64, f64)> = freeze_cuts
        .iter()
        .filter_map(|&(s, e)| {
            let cs = (s + margin_secs).max(0.0);
            let ce = (e - margin_secs).min(total_duration.max(0.0));
            if ce - cs > 1.0 { Some((cs, ce)) } else { None }
        })
        .collect();
    if adjusted_cuts.is_empty() {
        return (base_keeps.to_vec(), false);
    }
    adjusted_cuts.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut out = Vec::new();
    for seg in base_keeps {
        let mut cursor = seg.start;
        for &(cs, ce) in &adjusted_cuts {
            if ce <= cursor || cs >= seg.end {
                continue;
            }
            if cs > cursor + 0.2 {
                out.push(KeepSegment {
                    start: cursor,
                    end: cs.min(seg.end),
                });
            }
            cursor = cursor.max(ce);
        }
        if seg.end > cursor + 0.2 {
            out.push(KeepSegment {
                start: cursor,
                end: seg.end,
            });
        }
    }

    let kept_secs: f64 = out.iter().map(|s| (s.end - s.start).max(0.0)).sum();
    let all_frozen = out.is_empty()
        || (total_duration >= 30.0
            && (kept_secs < 3.0 || kept_secs < total_duration * 0.03));

    if out.is_empty() || all_frozen {
        (base_keeps.to_vec(), true)
    } else {
        (out, false)
    }
}

/// Subtracts long AFK freeze intervals (leaving `margin_secs` breathing room on each edge) from `base_keeps`.
pub fn merge_cut_intervals(
    total_duration: f64,
    base_keeps: &[KeepSegment],
    freeze_cuts: &[(f64, f64)],
    margin_secs: f64,
) -> Vec<KeepSegment> {
    merge_cut_intervals_checked(total_duration, base_keeps, freeze_cuts, margin_secs).0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_freezedetect_intervals_including_trailing_freeze() {
        let stderr = "\
[freezedetect @ 0x1] lavfi.freezedetect.freeze_start: 120.5
[freezedetect @ 0x1] lavfi.freezedetect.freeze_duration: 180.0
[freezedetect @ 0x1] lavfi.freezedetect.freeze_end: 300.5
[freezedetect @ 0x1] lavfi.freezedetect.freeze_start: 500.0";
        let freezes = parse_freezedetect_stderr(stderr, 650.0);
        assert_eq!(freezes.len(), 2);
        assert!((freezes[0].0 - 120.5).abs() < 0.01);
        assert!((freezes[0].1 - 300.5).abs() < 0.01);
        assert!((freezes[1].0 - 500.0).abs() < 0.01);
        assert!((freezes[1].1 - 650.0).abs() < 0.01);
    }

    #[test]
    fn subtracts_afk_freeze_with_margin_from_keep_segments() {
        let base = vec![KeepSegment {
            start: 0.0,
            end: 600.0,
        }];
        let freezes = vec![(120.0, 300.0)];
        let merged = merge_cut_intervals(600.0, &base, &freezes, 1.0);
        assert_eq!(merged.len(), 2);
        assert!((merged[0].start - 0.0).abs() < 0.01);
        assert!((merged[0].end - 121.0).abs() < 0.01);
        assert!((merged[1].start - 299.0).abs() < 0.01);
        assert!((merged[1].end - 600.0).abs() < 0.01);
    }

    #[test]
    fn flags_entirely_frozen_loading_screen_video() {
        let base = vec![KeepSegment {
            start: 0.0,
            end: 300.0,
        }];
        let freezes = vec![(0.0, 300.0)];
        let (_, all_frozen) = merge_cut_intervals_checked(300.0, &base, &freezes, 1.0);
        assert!(all_frozen);

        let partial = vec![(60.0, 180.0)];
        let (kept, partial_frozen) = merge_cut_intervals_checked(300.0, &base, &partial, 1.0);
        assert!(!partial_frozen);
        assert_eq!(kept.len(), 2);
    }
}
