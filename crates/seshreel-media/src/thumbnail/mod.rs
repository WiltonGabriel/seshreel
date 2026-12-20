pub mod bitmap_font;
pub mod editorial;

use bitmap_font::{blend_pixel, glyph_5x7, overlay_logo, parse_hex_color, rounded_rect_edge_dist};
use editorial::{apply_editorial_scrim, draw_editorial_text_fallback, draw_editorial_text_ffmpeg};
use image::{Rgba, RgbaImage, imageops};
use seshreel_core::{AppError, ErrorModule, ThumbnailConfig, ThumbnailStyle};
use std::path::Path;

#[derive(Debug, Clone)]
pub struct ThumbnailRenderOptions {
    pub style: ThumbnailStyle,
    pub enhance: bool,
    pub episode_number: i64,
    pub headline: Option<String>,
    pub sublabel: String,
    pub accent_color: String,
    pub bg_color: String,
    pub text_color: String,
    pub badge_position: String,
    pub logo_path: Option<String>,
}

impl ThumbnailRenderOptions {
    pub fn from_config(
        cfg: &ThumbnailConfig,
        style_override: Option<ThumbnailStyle>,
        episode_number: i64,
        headline: Option<String>,
    ) -> Self {
        Self {
            style: style_override.unwrap_or(cfg.style),
            enhance: cfg.enhance,
            episode_number,
            headline,
            sublabel: cfg.editorial_sublabel.clone(),
            accent_color: cfg.accent_color.clone(),
            bg_color: cfg.bg_color.clone(),
            text_color: cfg.text_color.clone(),
            badge_position: cfg.badge_position.clone(),
            logo_path: cfg.logo_path.clone(),
        }
    }
}

/// Backward-compatible wrapper preserving the original signature.
pub fn render_thumbnail(
    source_frame: &Path,
    output_path: &Path,
    episode_number: i64,
    enhance: bool,
    badge: bool,
) -> Result<(), AppError> {
    let opts = ThumbnailRenderOptions {
        style: if badge {
            ThumbnailStyle::Episode
        } else {
            ThumbnailStyle::Clean
        },
        enhance,
        episode_number,
        headline: None,
        sublabel: String::new(),
        accent_color: "#1E3A8A".to_string(),
        bg_color: "#0F172A".to_string(),
        text_color: "#F8FAFC".to_string(),
        badge_position: "bottom_right".to_string(),
        logo_path: None,
    };
    render_thumbnail_with_options(source_frame, output_path, &opts)
}

/// Renders a local thumbnail (`Clean`, `Episode`, or `Editorial`) using user-configurable colors & branding.
pub fn render_thumbnail_with_options(
    source_frame: &Path,
    output_path: &Path,
    opts: &ThumbnailRenderOptions,
) -> Result<(), AppError> {
    let img = image::open(source_frame).map_err(|e| {
        AppError::new(
            ErrorModule::Ffmpeg,
            "thumbnail_open_failed",
            format!("Falha ao abrir frame '{}' para thumbnail: {e}", source_frame.display()),
            "Verifique se o frame extraído existe e não está vazio.",
        )
    })?;

    let mut rgba = img.to_rgba8();

    if opts.enhance {
        let contrasted = imageops::contrast(&rgba, 8.0);
        rgba = imageops::unsharpen(&contrasted, 1.0, 4);
    }

    if let Some(parent) = output_path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| {
            AppError::storage(
                "thumbnail_dir_failed",
                format!("Falha ao criar pasta da thumbnail '{}': {e}", parent.display()),
                "Verifique permissões de escrita.",
            )
        })?;
    }

    let h = rgba.height();
    match opts.style {
        ThumbnailStyle::Clean => {
            if let Some(logo) = opts.logo_path.as_deref().filter(|s| !s.trim().is_empty()) {
                let p = Path::new(logo);
                if p.exists() {
                    overlay_logo(&mut rgba, p, (h / 24).max(16), (h / 8).max(40));
                }
            }
            save_rgba(&rgba, output_path)
        }
        ThumbnailStyle::Episode => {
            let label = format!("#{:02}", opts.episode_number.max(1));
            draw_episode_badge(
                &mut rgba,
                &label,
                &opts.accent_color,
                &opts.bg_color,
                &opts.text_color,
                &opts.badge_position,
            );
            if let Some(logo) = opts.logo_path.as_deref().filter(|s| !s.trim().is_empty()) {
                let p = Path::new(logo);
                if p.exists() {
                    overlay_logo(&mut rgba, p, (h / 24).max(16), (h / 8).max(40));
                }
            }
            save_rgba(&rgba, output_path)
        }
        ThumbnailStyle::Editorial | ThumbnailStyle::AiGenerated => {
            apply_editorial_scrim(&mut rgba, &opts.accent_color, &opts.bg_color);
            if let Some(logo) = opts.logo_path.as_deref().filter(|s| !s.trim().is_empty()) {
                let p = Path::new(logo);
                if p.exists() {
                    overlay_logo(&mut rgba, p, (h / 20).max(20), (h / 7).max(44));
                }
            }

            let headline = opts
                .headline
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("");
            let sublabel = opts.sublabel.trim();

            if headline.is_empty() && sublabel.is_empty() {
                return save_rgba(&rgba, output_path);
            }

            let scrim_tmp = output_path.with_extension("scrim.png");
            save_rgba(&rgba, &scrim_tmp)?;
            let ok = draw_editorial_text_ffmpeg(
                &scrim_tmp,
                output_path,
                headline,
                sublabel,
                &opts.accent_color,
                &opts.text_color,
                rgba.width(),
                rgba.height(),
            );
            let _ = std::fs::remove_file(&scrim_tmp);
            if ok {
                Ok(())
            } else {
                draw_editorial_text_fallback(&mut rgba, headline, sublabel, &opts.text_color);
                save_rgba(&rgba, output_path)
            }
        }
    }
}

fn save_rgba(img: &RgbaImage, output_path: &Path) -> Result<(), AppError> {
    img.save(output_path).map_err(|e| {
        AppError::new(
            ErrorModule::Ffmpeg,
            "thumbnail_save_failed",
            format!("Falha ao salvar thumbnail '{}': {e}", output_path.display()),
            "Verifique espaço em disco e permissões.",
        )
    })
}

fn draw_episode_badge(
    img: &mut RgbaImage,
    label: &str,
    accent_hex: &str,
    bg_hex: &str,
    text_hex: &str,
    position: &str,
) {
    let (w, h) = img.dimensions();
    let scale = (h / 110).clamp(4, 12);
    let glyph_w = 5 * scale;
    let glyph_h = 7 * scale;
    let gap = scale * 2;
    let char_count = label.chars().count() as u32;
    let text_w = char_count * glyph_w + char_count.saturating_sub(1) * gap;
    let pad_x = scale * 5;
    let pad_y = scale * 3;
    let box_w = text_w + pad_x * 2;
    let box_h = glyph_h + pad_y * 2;
    let margin = (h / 20).max(16);

    if w < box_w + margin || h < box_h + margin {
        return;
    }

    let (x0, y0) = match position {
        "bottom_left" => (margin, h - box_h - margin),
        "top_left" => (margin, margin),
        "top_right" => (w - box_w - margin, margin),
        _ => (w - box_w - margin, h - box_h - margin),
    };

    let radius = box_h / 4;
    let bg_rgb = parse_hex_color(bg_hex, [15, 23, 42]);
    let accent_rgb = parse_hex_color(accent_hex, [30, 58, 138]);
    let text_rgb = parse_hex_color(text_hex, [248, 250, 252]);

    let bg = Rgba([bg_rgb[0], bg_rgb[1], bg_rgb[2], 228]);
    let border = Rgba([accent_rgb[0], accent_rgb[1], accent_rgb[2], 245]);
    let border_thickness = (scale / 2).max(2);

    for dy in 0..box_h {
        for dx in 0..box_w {
            let dist = rounded_rect_edge_dist(dx, dy, box_w, box_h, radius);
            if dist <= 0.0 {
                let color = if dist >= -(border_thickness as f32) {
                    border
                } else {
                    bg
                };
                blend_pixel(img, x0 + dx, y0 + dy, color);
            }
        }
    }

    let text_color = Rgba([text_rgb[0], text_rgb[1], text_rgb[2], 255]);
    let hash_color = Rgba([accent_rgb[0], accent_rgb[1], accent_rgb[2], 255]);
    for (idx, ch) in label.chars().enumerate() {
        let rows = glyph_5x7(ch);
        let gx = x0 + pad_x + (idx as u32) * (glyph_w + gap);
        let gy = y0 + pad_y;
        let col = if ch == '#' { hash_color } else { text_color };
        for (ry, bits) in rows.iter().enumerate() {
            for rx in 0..5u32 {
                if (bits >> (4 - rx)) & 1 == 1 {
                    for sy in 0..scale {
                        for sx in 0..scale {
                            blend_pixel(img, gx + rx * scale + sx, gy + ry as u32 * scale + sy, col);
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_episode_and_editorial_thumbnails() {
        let dir = std::env::temp_dir().join(format!("seshreel-thumb-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let src = dir.join("frame.png");
        let out_ep = dir.join("thumb_ep.png");
        let out_ed = dir.join("thumb_ed.png");

        let mut img = RgbaImage::new(1280, 720);
        for p in img.pixels_mut() {
            *p = Rgba([44, 52, 66, 255]);
        }
        img.save(&src).unwrap();

        render_thumbnail(&src, &out_ep, 4, true, true).expect("render episode");
        let loaded = image::open(&out_ep).expect("open episode");
        assert_eq!(loaded.width(), 1280);
        assert_eq!(loaded.height(), 720);

        let opts = ThumbnailRenderOptions {
            style: ThumbnailStyle::Editorial,
            enhance: true,
            episode_number: 1,
            headline: Some("PRESTACAO DE CONTAS".into()),
            sublabel: "CAMARA".into(),
            accent_color: "#1E3A8A".into(),
            bg_color: "#0F172A".into(),
            text_color: "#F8FAFC".into(),
            badge_position: "bottom_right".into(),
            logo_path: None,
        };
        render_thumbnail_with_options(&src, &out_ed, &opts).expect("render editorial");
        let loaded_ed = image::open(&out_ed).expect("open editorial");
        assert_eq!(loaded_ed.width(), 1280);
        assert_eq!(loaded_ed.height(), 720);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
