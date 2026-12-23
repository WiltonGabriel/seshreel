use crate::editor::progress::{
    FfmpegRunHooks, build_low_priority_ffmpeg_command, run_ffmpeg_streaming,
};
use crate::installer::resolve_media_binary;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KeepSegment {
    pub start: f64,
    pub end: f64,
}

/// Runs FFmpeg `silencedetect` (audio-only via `-vn`) and returns `(start, end)` silence intervals in seconds.
pub async fn detect_silences(
    video_path: &Path,
    noise_db: i32,
    min_duration_secs: f32,
) -> Vec<(f64, f64)> {
    detect_silences_with_hooks(video_path, noise_db, min_duration_secs, 0.0, None).await
}

/// Runs audio-only (`-vn`) FFmpeg `silencedetect` with low CPU priority and optional live progress/cancel hooks.
pub async fn detect_silences_with_hooks(
    video_path: &Path,
    noise_db: i32,
    min_duration_secs: f32,
    total_duration_secs: f64,
    hooks: Option<&FfmpegRunHooks>,
) -> Vec<(f64, f64)> {
    let filter = format!(
        "silencedetect=noise={}dB:d={:.2}",
        noise_db,
        min_duration_secs.max(0.3)
    );
    let ffmpeg = resolve_media_binary("ffmpeg", None);
    let mut cmd = build_low_priority_ffmpeg_command(&ffmpeg.to_string_lossy());
    cmd.args([
        "-hide_banner",
        "-nostats",
        "-progress",
        "pipe:1",
        "-i",
    ])
    .arg(video_path)
    .args(["-vn", "-af", &filter, "-f", "null", "-"]);

    match run_ffmpeg_streaming(&mut cmd, total_duration_secs, hooks).await {
        Ok(stderr) => parse_silencedetect_stderr(&stderr),
        Err(_) => Vec::new(),
    }
}

pub fn parse_silencedetect_stderr(stderr: &str) -> Vec<(f64, f64)> {
    let mut intervals = Vec::new();
    let mut current_start: Option<f64> = None;

    for line in stderr.lines() {
        if let Some(pos) = line.find("silence_start:") {
            let num = line[pos + "silence_start:".len()..]
                .split_whitespace()
                .next()
                .and_then(|s| s.parse::<f64>().ok());
            current_start = num;
        } else if let Some(pos) = line.find("silence_end:") {
            let num = line[pos + "silence_end:".len()..]
                .split('|')
                .next()
                .and_then(|s| s.trim().parse::<f64>().ok());
            if let (Some(start), Some(end)) = (current_start.take(), num)
                && end > start
            {
                intervals.push((start, end));
            }
        }
    }

    intervals
}

/// Converts silence intervals into non-silent segments to keep, respecting margin padding.
pub fn build_keep_segments(
    total_duration: f64,
    silences: &[(f64, f64)],
    trim_edges: bool,
    cut_middle: bool,
    margin_secs: f64,
) -> Vec<KeepSegment> {
    if total_duration <= 0.5 {
        return vec![KeepSegment {
            start: 0.0,
            end: total_duration.max(0.0),
        }];
    }
    if silences.is_empty() || (!trim_edges && !cut_middle) {
        return vec![KeepSegment {
            start: 0.0,
            end: total_duration,
        }];
    }

    let mut cut_ranges: Vec<(f64, f64)> = Vec::new();
    for (idx, &(s, e)) in silences.iter().enumerate() {
        let is_leading = idx == 0 && s <= 0.5;
        let is_trailing = e >= total_duration - 0.5;
        let should_cut = (trim_edges && (is_leading || is_trailing))
            || (cut_middle && !is_leading && !is_trailing);
        if !should_cut {
            continue;
        }
        let adj_start = if is_leading { 0.0 } else { (s + margin_secs).min(e) };
        let adj_end = if is_trailing {
            total_duration
        } else {
            (e - margin_secs).max(adj_start)
        };
        if adj_end - adj_start > 0.25 {
            cut_ranges.push((adj_start, adj_end));
        }
    }

    if cut_ranges.is_empty() {
        return vec![KeepSegment {
            start: 0.0,
            end: total_duration,
        }];
    }

    cut_ranges.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut keeps = Vec::new();
    let mut cursor = 0.0;
    for (cs, ce) in cut_ranges {
        if cs > cursor + 0.15 {
            keeps.push(KeepSegment {
                start: cursor,
                end: cs.min(total_duration),
            });
        }
        cursor = cursor.max(ce);
    }
    if total_duration > cursor + 0.15 {
        keeps.push(KeepSegment {
            start: cursor,
            end: total_duration,
        });
    }

    if keeps.is_empty() {
        vec![KeepSegment {
            start: 0.0,
            end: total_duration,
        }]
    } else {
        keeps
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_silencedetect_and_trims_edges_and_middle() {
        let log = "\
[silencedetect @ 0x1] silence_start: 0
[silencedetect @ 0x1] silence_end: 3.5 | silence_duration: 3.5
[silencedetect @ 0x1] silence_start: 10.0
[silencedetect @ 0x1] silence_end: 13.0 | silence_duration: 3.0
[silencedetect @ 0x1] silence_start: 27.0
[silencedetect @ 0x1] silence_end: 30.0 | silence_duration: 3.0";

        let silences = parse_silencedetect_stderr(log);
        assert_eq!(silences.len(), 3);

        let edge_only = build_keep_segments(30.0, &silences, true, false, 0.2);
        assert_eq!(edge_only.len(), 1);
        assert!((edge_only[0].start - 3.3).abs() < 0.01);
        assert!((edge_only[0].end - 27.2).abs() < 0.01);

        let full = build_keep_segments(30.0, &silences, true, true, 0.2);
        assert_eq!(full.len(), 2);
        assert!((full[0].start - 3.3).abs() < 0.01);
        assert!((full[0].end - 10.2).abs() < 0.01);
        assert!((full[1].start - 12.8).abs() < 0.01);
        assert!((full[1].end - 27.2).abs() < 0.01);
    }
}
