use image::{Rgba, RgbaImage};

/// Parses `#RRGGBB` or `RRGGBB` hex colors, falling back to `default`.
pub fn parse_hex_color(hex: &str, default: [u8; 3]) -> [u8; 3] {
    let cleaned = hex.trim().trim_start_matches('#');
    if cleaned.len() != 6 {
        return default;
    }
    let r = u8::from_str_radix(&cleaned[0..2], 16);
    let g = u8::from_str_radix(&cleaned[2..4], 16);
    let b = u8::from_str_radix(&cleaned[4..6], 16);
    match (r, g, b) {
        (Ok(r), Ok(g), Ok(b)) => [r, g, b],
        _ => default,
    }
}

/// 5x7 crisp bitmap font supporting uppercase A-Z, digits, `#`, basic punctuation, and PT accents.
pub fn glyph_5x7(ch: char) -> [u8; 7] {
    let upper = match ch.to_ascii_uppercase() {
        'Á' | 'À' | 'Â' | 'Ã' | 'Ä' => 'A',
        'É' | 'È' | 'Ê' | 'Ë' => 'E',
        'Í' | 'Ì' | 'Î' | 'Ï' => 'I',
        'Ó' | 'Ò' | 'Ô' | 'Õ' | 'Ö' => 'O',
        'Ú' | 'Ù' | 'Û' | 'Ü' => 'U',
        'Ç' => 'C',
        c => c,
    };
    match upper {
        '#' => [0b01010, 0b01010, 0b11111, 0b01010, 0b11111, 0b01010, 0b01010],
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00110, 0b01000, 0b10000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b01110, 0b10000, 0b11110, 0b10001, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100],
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'D' => [0b11100, 0b10010, 0b10001, 0b10001, 0b10001, 0b10010, 0b11100],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01110],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        'J' => [0b00111, 0b00010, 0b00010, 0b00010, 0b10010, 0b10010, 0b01100],
        'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
        'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        '-' | '—' | '–' => [0b00000, 0b00000, 0b00000, 0b11111, 0b00000, 0b00000, 0b00000],
        ':' => [0b00000, 0b00100, 0b00100, 0b00000, 0b00100, 0b00100, 0b00000],
        '.' => [0b00000, 0b00000, 0b00000, 0b00000, 0b00000, 0b00110, 0b00110],
        '/' => [0b00001, 0b00010, 0b00010, 0b00100, 0b01000, 0b01000, 0b10000],
        '!' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00000, 0b00100],
        _ => [0; 7],
    }
}

pub fn rounded_rect_edge_dist(x: u32, y: u32, w: u32, h: u32, r: u32) -> f32 {
    let fx = x as f32 + 0.5;
    let fy = y as f32 + 0.5;
    let hw = w as f32 / 2.0;
    let hh = h as f32 / 2.0;
    let fr = r as f32;
    let qx = (fx - hw).abs() - (hw - fr);
    let qy = (fy - hh).abs() - (hh - fr);
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    let inside = qx.max(qy).min(0.0);
    outside + inside - fr
}

pub fn blend_pixel(img: &mut RgbaImage, x: u32, y: u32, src: Rgba<u8>) {
    if x >= img.width() || y >= img.height() {
        return;
    }
    let dst = img.get_pixel_mut(x, y);
    let alpha = src[3] as f32 / 255.0;
    let inv = 1.0 - alpha;
    dst[0] = (src[0] as f32 * alpha + dst[0] as f32 * inv).round() as u8;
    dst[1] = (src[1] as f32 * alpha + dst[1] as f32 * inv).round() as u8;
    dst[2] = (src[2] as f32 * alpha + dst[2] as f32 * inv).round() as u8;
    dst[3] = 255;
}

pub fn draw_bitmap_text(
    img: &mut RgbaImage,
    text: &str,
    x0: u32,
    y0: u32,
    scale: u32,
    color: Rgba<u8>,
) {
    let glyph_w = 5 * scale;
    let gap = scale;
    for (idx, ch) in text.chars().enumerate() {
        if ch == ' ' {
            continue;
        }
        let rows = glyph_5x7(ch);
        let gx = x0 + (idx as u32) * (glyph_w + gap);
        for (ry, bits) in rows.iter().enumerate() {
            for rx in 0..5u32 {
                if (bits >> (4 - rx)) & 1 == 1 {
                    for sy in 0..scale {
                        for sx in 0..scale {
                            blend_pixel(
                                img,
                                gx + rx * scale + sx,
                                y0 + ry as u32 * scale + sy,
                                color,
                            );
                        }
                    }
                }
            }
        }
    }
}

pub fn overlay_logo(img: &mut RgbaImage, logo_path: &std::path::Path, margin: u32, max_h: u32) {
    let Ok(logo_img) = image::open(logo_path) else {
        return;
    };
    let ratio = (max_h as f32 / logo_img.height().max(1) as f32).min(1.0);
    let target_w = ((logo_img.width() as f32) * ratio).max(16.0) as u32;
    let target_h = ((logo_img.height() as f32) * ratio).max(16.0) as u32;
    let resized = image::imageops::resize(
        &logo_img.to_rgba8(),
        target_w,
        target_h,
        image::imageops::FilterType::Lanczos3,
    );
    let x0 = img.width().saturating_sub(target_w + margin);
    let y0 = margin;
    for dy in 0..target_h {
        for dx in 0..target_w {
            let p = *resized.get_pixel(dx, dy);
            if p[3] > 0 {
                blend_pixel(img, x0 + dx, y0 + dy, p);
            }
        }
    }
}
