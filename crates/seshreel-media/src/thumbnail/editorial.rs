use crate::installer::resolve_media_binary;
use crate::thumbnail::bitmap_font::{blend_pixel, draw_bitmap_text, parse_hex_color};
use image::{Rgba, RgbaImage};
use std::path::Path;
use std::process::Command;

/// Resolves a bold sans-serif TTF font on Linux/Windows/macOS for FFmpeg `drawtext`.
pub fn find_system_bold_font() -> Option<String> {
    let candidates = [
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/liberation/LiberationSans-Bold.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
        "/usr/share/fonts/noto/NotoSans-Bold.ttf",
        "C:\\Windows\\Fonts\\segoeuib.ttf",
        "C:\\Windows\\Fonts\\arialbd.ttf",
        "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
    ];
    for c in candidates {
        if Path::new(c).exists() {
            return Some(c.to_string());
        }
    }
    if let Ok(out) = Command::new("fc-match")
        .args(["-f", "%{file}", "sans:bold"])
        .output()
        && out.status.success()
    {
        let p = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !p.is_empty() && Path::new(&p).exists() {
            return Some(p);
        }
    }
    None
}

/// Escapes text for FFmpeg `drawtext=text='...'` filter expressions.
pub fn escape_drawtext(input: &str) -> String {
    input
        .replace('\\', "\\\\")
        .replace('\'', "\\'")
        .replace(':', "\\:")
        .replace('%', "\\%")
}

/// Wraps a short headline into at most 2 concise lines.
pub fn wrap_headline(text: &str, max_chars_per_line: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    for word in text.split_whitespace() {
        if current.is_empty() {
            current.push_str(word);
        } else if current.chars().count() + 1 + word.chars().count() <= max_chars_per_line {
            current.push(' ');
            current.push_str(word);
        } else {
            lines.push(current);
            current = word.to_string();
            if lines.len() >= 2 {
                break;
            }
        }
    }
    if !current.is_empty() && lines.len() < 2 {
        lines.push(current);
    }
    lines
}

/// Draws a dark bottom broadcast gradient scrim and accent bar directly on the RGBA canvas.
pub fn apply_editorial_scrim(img: &mut RgbaImage, accent_hex: &str, bg_hex: &str) {
    let (w, h) = img.dimensions();
    let accent = parse_hex_color(accent_hex, [30, 58, 138]);
    let bg = parse_hex_color(bg_hex, [15, 23, 42]);

    // Bottom gradient covering lower 52% of the image for crisp readability
    let start_y = (h as f32 * 0.45) as u32;
    let span = (h.saturating_sub(start_y)).max(1) as f32;
    for y in start_y..h {
        let t = (y - start_y) as f32 / span;
        let alpha = (t * t * 230.0).min(235.0) as u8;
        let col = Rgba([bg[0], bg[1], bg[2], alpha]);
        for x in 0..w {
            blend_pixel(img, x, y, col);
        }
    }

    // Crisp bottom accent rule
    let bar_h = (h / 55).clamp(6, 14);
    let accent_col = Rgba([accent[0], accent[1], accent[2], 255]);
    for y in h.saturating_sub(bar_h)..h {
        for x in 0..w {
            blend_pixel(img, x, y, accent_col);
        }
    }

    // Vertical editorial accent bar on bottom-left text anchor
    let vx0 = (w / 22).max(24);
    let vx1 = vx0 + (w / 140).clamp(6, 12);
    let vy0 = (h as f32 * 0.66) as u32;
    let vy1 = h.saturating_sub(bar_h + (h / 18).max(20));
    for y in vy0..vy1 {
        for x in vx0..vx1 {
            blend_pixel(img, x, y, accent_col);
        }
    }
}

/// Renders editorial typography over an already-scrimmed image using FFmpeg `drawtext`,
/// returning `true` on success. Falls back gracefully if TTF/drawtext is unavailable.
#[allow(clippy::too_many_arguments)]
pub fn draw_editorial_text_ffmpeg(
    input_png: &Path,
    output_png: &Path,
    headline: &str,
    sublabel: &str,
    accent_hex: &str,
    text_hex: &str,
    width: u32,
    height: u32,
) -> bool {
    let Some(font_path) = find_system_bold_font() else {
        return false;
    };
    let clean_headline = headline.trim();
    if clean_headline.is_empty() && sublabel.trim().is_empty() {
        return false;
    }

    let font_escaped = font_path.replace('\\', "/").replace(':', "\\:");
    let x_pos = ((width / 22).max(24) + (width / 140).clamp(6, 12) + 22) as i32;
    let lines = wrap_headline(&clean_headline.to_uppercase(), 24);
    let main_size = (height / 11).clamp(32, 72);
    let sub_size = (height / 24).clamp(16, 30);
    let text_color = format!("0x{}", text_hex.trim().trim_start_matches('#'));
    let accent_color = format!("0x{}", accent_hex.trim().trim_start_matches('#'));

    let mut filters = Vec::new();
    let base_y = if lines.len() >= 2 {
        (height as f32 * 0.66) as i32
    } else {
        (height as f32 * 0.72) as i32
    };

    if !sublabel.trim().is_empty() {
        let sub_esc = escape_drawtext(&sublabel.trim().to_uppercase());
        let sub_y = (base_y - (sub_size as i32) - 18).max(16);
        filters.push(format!(
            "drawtext=fontfile='{font_escaped}':text='{sub_esc}':x={x_pos}:y={sub_y}:fontsize={sub_size}:fontcolor={text_color}:box=1:boxcolor={accent_color}@0.95:boxborderw=8"
        ));
    }

    for (idx, line) in lines.iter().enumerate() {
        let line_esc = escape_drawtext(line);
        let ly = base_y + (idx as i32) * ((main_size as i32) + 10);
        filters.push(format!(
            "drawtext=fontfile='{font_escaped}':text='{line_esc}':x={x_pos}:y={ly}:fontsize={main_size}:fontcolor={text_color}:shadowcolor=black@0.55:shadowx=2:shadowy=2"
        ));
    }

    if filters.is_empty() {
        return false;
    }

    let vf = filters.join(",");
    Command::new(resolve_media_binary("ffmpeg", None))
        .args(["-y", "-v", "error", "-i"])
        .arg(input_png)
        .args(["-vf", &vf, "-frames:v", "1"])
        .arg(output_png)
        .status()
        .is_ok_and(|s| s.success() && output_png.exists())
}

/// Pure-Rust bitmap fallback for editorial text when FFmpeg `drawtext` or system fonts are absent.
pub fn draw_editorial_text_fallback(
    img: &mut RgbaImage,
    headline: &str,
    sublabel: &str,
    text_hex: &str,
) {
    let (w, h) = img.dimensions();
    let txt = parse_hex_color(text_hex, [248, 250, 252]);
    let color = Rgba([txt[0], txt[1], txt[2], 255]);
    let x0 = (w / 22).max(24) + (w / 140).clamp(6, 12) + 20;
    let lines = wrap_headline(&headline.to_uppercase(), 22);
    let main_scale = (h / 120).clamp(3, 8);
    let sub_scale = (main_scale / 2).max(2);
    let base_y = (h as f32 * 0.67) as u32;

    if !sublabel.trim().is_empty() {
        let sub_y = base_y.saturating_sub(sub_scale * 10 + 12);
        draw_bitmap_text(img, &sublabel.to_uppercase(), x0, sub_y, sub_scale, color);
    }
    for (idx, line) in lines.iter().enumerate() {
        let ly = base_y + (idx as u32) * (main_scale * 9);
        draw_bitmap_text(img, line, x0, ly, main_scale, color);
    }
}
