use std::path::Path;
use anyhow::{Context, Result};
use vibe_core::types::{Color, Palette};

/// Compute vibrancy score for an RGB color in `0.0..=1.0`, filtering out
/// muddy grays, near-blacks, and washed-out whites.
fn vibrancy_score(c: Color) -> f32 {
    let max_c = c.r.max(c.g).max(c.b);
    let min_c = c.r.min(c.g).min(c.b);
    let delta = max_c - min_c;
    let value = max_c;
    let saturation = if max_c > 1e-5 { delta / max_c } else { 0.0 };

    // Filter out near-black, washed-out white, and muddy low-saturation grays
    if value < 0.15 || saturation < 0.18 || (value > 0.93 && saturation < 0.25) {
        return 0.0;
    }

    // Favor high saturation with mid-to-high luminance
    let lum_weight = 1.0 - (value - 0.65).abs() * 0.6;
    saturation * lum_weight.max(0.2)
}

/// Extract a dominant, vibrant colour palette from an image file path or data buffer.
pub fn extract_palette_from_bytes(bytes: &[u8]) -> Result<Palette> {
    let img = image::load_from_memory(bytes).context("Failed to decode image data")?;
    let rgb_img = img.to_rgb8();
    let raw_pixels = rgb_img.as_raw();

    let palette_colors = color_thief::get_palette(raw_pixels, color_thief::ColorFormat::Rgb, 10, 8)
        .map_err(|e| anyhow::anyhow!("Color thief palette extraction error: {:?}", e))?;

    if palette_colors.is_empty() {
        return Ok(Palette::default());
    }

    let mut candidates: Vec<(Color, f32)> = palette_colors
        .iter()
        .map(|c| {
            let color = Color::new(c.r as f32 / 255.0, c.g as f32 / 255.0, c.b as f32 / 255.0);
            (color, vibrancy_score(color))
        })
        .collect();

    // Sort descending by vibrancy; fall back to original order if all are monochrome
    candidates.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    let primary = candidates[0].0;

    let secondary = candidates
        .iter()
        .skip(1)
        .find(|(c, score)| {
            *score > 0.05
                && ((c.r - primary.r).abs() + (c.g - primary.g).abs() + (c.b - primary.b).abs()) > 0.18
        })
        .map(|(c, _)| *c)
        .or_else(|| candidates.get(1).map(|(c, _)| *c))
        .unwrap_or_else(|| {
            Color::new(
                (primary.r * 0.7 + 0.2).clamp(0.0, 1.0),
                (primary.g * 0.5 + 0.3).clamp(0.0, 1.0),
                (primary.b * 0.9).clamp(0.0, 1.0),
            )
        });

    let accent = candidates
        .get(2)
        .map(|(c, _)| *c)
        .unwrap_or_else(|| primary.lerp(secondary, 0.5));

    Ok(Palette {
        primary,
        secondary,
        accent,
    })
}

/// Extract palette from a file path or URI (e.g. file:///path/to/cover.jpg or https://...).
pub fn extract_palette_from_uri(uri: &str) -> Result<Palette> {
    if uri.starts_with("http://") || uri.starts_with("https://") {
        // Fetch remote artwork with curl (standard on Linux)
        let output = std::process::Command::new("curl")
            .args(["-sL", "--max-time", "3", uri])
            .output()
            .with_context(|| format!("Failed to download remote cover art from {}", uri))?;

        if output.status.success() && !output.stdout.is_empty() {
            return extract_palette_from_bytes(&output.stdout);
        } else {
            anyhow::bail!("Failed to fetch cover art HTTP status: {:?}", output.status);
        }
    }

    let file_path = if let Some(stripped) = uri.strip_prefix("file://") {
        stripped
    } else {
        uri
    };

    // Decode URL-encoded characters (like %20 for space)
    let decoded_path = urlencoding_decode(file_path);
    let bytes = std::fs::read(Path::new(&decoded_path))
        .with_context(|| format!("Failed to read album art at {}", decoded_path))?;
    extract_palette_from_bytes(&bytes)
}

fn urlencoding_decode(s: &str) -> String {
    let mut result = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(ch) = chars.next() {
        if ch == '%' {
            let hex: String = chars.by_ref().take(2).collect();
            if hex.len() == 2 {
                if let Ok(byte) = u8::from_str_radix(&hex, 16) {
                    result.push(byte as char);
                    continue;
                }
            }
            result.push('%');
            result.push_str(&hex);
        } else {
            result.push(ch);
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vibrancy_filters_muddy_grays_and_blacks() {
        assert_eq!(vibrancy_score(Color::new(0.05, 0.05, 0.05)), 0.0);
        assert_eq!(vibrancy_score(Color::new(0.45, 0.45, 0.45)), 0.0);
        assert!(vibrancy_score(Color::new(0.9, 0.2, 0.6)) > 0.4);
    }
}
