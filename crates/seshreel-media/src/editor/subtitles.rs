use crate::editor::progress::{
    FfmpegRunHooks, build_low_priority_ffmpeg_command, run_ffmpeg_streaming,
};
use crate::editor::hw_encoder::effective_cpu_threads;
use crate::installer::resolve_media_binary;
use seshreel_core::AppError;
use std::path::{Path, PathBuf};

/// Escapes a filesystem path for safe interpolation inside FFmpeg's `subtitles=` filtergraph.
pub fn escape_subtitles_filter_path(path: &Path) -> String {
    let raw = path.display().to_string().replace('\\', "/");
    let mut out = String::with_capacity(raw.len() + 8);
    for ch in raw.chars() {
        match ch {
            ':' | '\'' | '[' | ']' | ',' | ';' => {
                out.push('\\');
                out.push(ch);
            }
            _ => out.push(ch),
        }
    }
    out
}

/// Burns an `.srt` subtitle file directly into the video using libass via FFmpeg.
pub async fn burn_subtitles_into_video(
    input_path: &Path,
    srt_path: &Path,
    output_path: &Path,
    is_short: bool,
) -> Result<PathBuf, AppError> {
    burn_subtitles_into_video_with_hooks(input_path, srt_path, output_path, is_short, 0.0, 0, None)
        .await
}

pub async fn burn_subtitles_into_video_with_hooks(
    input_path: &Path,
    srt_path: &Path,
    output_path: &Path,
    is_short: bool,
    total_duration_secs: f64,
    max_cpu_threads: u32,
    hooks: Option<&FfmpegRunHooks>,
) -> Result<PathBuf, AppError> {
    if let Some(parent) = output_path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }

    let escaped_srt = escape_subtitles_filter_path(srt_path);
    let font_size = if is_short { 16 } else { 20 };
    let margin_v = if is_short { 62 } else { 28 };
    let vf = format!(
        "subtitles='{escaped_srt}':force_style='FontName=DejaVu Sans,FontSize={font_size},Bold=1,PrimaryColour=&H00FFFFFF,OutlineColour=&H00000000,BackColour=&H64000000,BorderStyle=1,Outline=2,Shadow=1,Alignment=2,MarginV={margin_v}'"
    );
    let threads = effective_cpu_threads(max_cpu_threads);
    let ffmpeg = resolve_media_binary("ffmpeg", None);
    let mut cmd = build_low_priority_ffmpeg_command(&ffmpeg.to_string_lossy());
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
        "-vf",
        &vf,
        "-c:v",
        "libx264",
        "-preset",
        "veryfast",
        "-crf",
        "20",
        "-threads",
        &threads.to_string(),
        "-pix_fmt",
        "yuv420p",
        "-c:a",
        "copy",
        "-colorspace",
        "bt709",
        "-color_primaries",
        "bt709",
        "-color_trc",
        "bt709",
        "-color_range",
        "tv",
        "-movflags",
        "+faststart",
    ])
    .arg(output_path);

    run_ffmpeg_streaming(&mut cmd, total_duration_secs, hooks).await?;
    Ok(output_path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_special_chars_for_ffmpeg_subtitles_filter() {
        let p = Path::new(r"C:\Users\Joao's Videos\[demo],test;1.srt");
        let esc = escape_subtitles_filter_path(p);
        assert_eq!(esc, r"C\:/Users/Joao\'s Videos/\[demo\]\,test\;1.srt");
    }
}
