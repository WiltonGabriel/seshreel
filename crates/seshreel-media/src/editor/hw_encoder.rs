use crate::editor::silence::KeepSegment;
use std::path::Path;
use tokio::process::Command;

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
