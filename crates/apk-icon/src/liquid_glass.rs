//! Light static Liquid Glass rendering for per-file icons.
//!
//! This is deliberately **not** live backdrop refraction: Explorer `.ico` files cannot sample
//! what is behind them. We render a light glass tile, translucent fill, Fresnel/specular rim,
//! soft contact shadow, and a centred app icon. The recipe follows the light translucent-glass
//! principles in `LiquidGlassEffect` and `AndroidLiquidGlass`; no code is copied and no native
//! Liquid Glass DLL is required. `LiquidGlassLight` is the default; `Original` keeps raw extraction.

use image::imageops::FilterType;
use image::RgbaImage;

pub const RENDERER_ID: &str = "liquid-glass-light-v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconStyle {
    Original,
    LiquidGlassLight,
}

impl Default for IconStyle {
    fn default() -> Self {
        Self::LiquidGlassLight
    }
}

fn clamp01(v: f32) -> f32 {
    v.clamp(0.0, 1.0)
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * clamp01(t)
}

fn blend(dst: [f32; 4], src: [f32; 4]) -> [f32; 4] {
    let sa = clamp01(src[3]);
    let da = clamp01(dst[3]);
    let out_a = sa + da * (1.0 - sa);
    if out_a <= f32::EPSILON {
        return [0.0; 4];
    }
    let out_rgb = [
        (src[0] * sa + dst[0] * da * (1.0 - sa)) / out_a,
        (src[1] * sa + dst[1] * da * (1.0 - sa)) / out_a,
        (src[2] * sa + dst[2] * da * (1.0 - sa)) / out_a,
    ];
    [out_rgb[0], out_rgb[1], out_rgb[2], out_a]
}

fn put(canvas: &mut RgbaImage, x: u32, y: u32, rgba: [f32; 4], alpha_scale: f32) {
    if x >= canvas.width() || y >= canvas.height() {
        return;
    }
    let old = canvas.get_pixel(x, y).0;
    let old_f = [
        old[0] as f32,
        old[1] as f32,
        old[2] as f32,
        old[3] as f32 / 255.0,
    ];
    // blend() takes 0..1 RGB; convert old channels from bytes first.
    let old_f = [
        old_f[0] / 255.0,
        old_f[1] / 255.0,
        old_f[2] / 255.0,
        old_f[3],
    ];
    let src = [rgba[0], rgba[1], rgba[2], clamp01(rgba[3] * alpha_scale)];
    let out = blend(old_f, src);
    let bytes = [
        (clamp01(out[0]) * 255.0).round() as u8,
        (clamp01(out[1]) * 255.0).round() as u8,
        (clamp01(out[2]) * 255.0).round() as u8,
        (clamp01(out[3]) * 255.0).round() as u8,
    ];
    canvas.put_pixel(x, y, image::Rgba(bytes));
}

fn put_bytes(canvas: &mut RgbaImage, x: u32, y: u32, rgba: [u8; 4]) {
    if x >= canvas.width() || y >= canvas.height() {
        return;
    }
    let dst = canvas.get_pixel(x, y).0;
    let dst_f = [
        dst[0] as f32 / 255.0,
        dst[1] as f32 / 255.0,
        dst[2] as f32 / 255.0,
        dst[3] as f32 / 255.0,
    ];
    let src_f = [
        rgba[0] as f32 / 255.0,
        rgba[1] as f32 / 255.0,
        rgba[2] as f32 / 255.0,
        rgba[3] as f32 / 255.0,
    ];
    let out = blend(dst_f, src_f);
    canvas.put_pixel(
        x,
        y,
        image::Rgba([
            (clamp01(out[0]) * 255.0).round() as u8,
            (clamp01(out[1]) * 255.0).round() as u8,
            (clamp01(out[2]) * 255.0).round() as u8,
            (clamp01(out[3]) * 255.0).round() as u8,
        ]),
    );
}

/// Signed distance to a rounded rectangle. Negative inside, zero on edge, positive outside.
fn sd_round_rect(px: f32, py: f32, hx: f32, hy: f32, r: f32) -> f32 {
    let qx = px.abs() - hx + r;
    let qy = py.abs() - hy + r;
    let ax = qx.max(0.0);
    let ay = qy.max(0.0);
    (ax * ax + ay * ay).sqrt() + qx.max(qy).min(0.0) - r
}

/// Render one square source image into one `size`x`size` Liquid Glass Light icon frame.
pub fn render_liquid_glass_light(square: &RgbaImage, size: u32) -> RgbaImage {
    let size = size.max(1);
    let mut canvas = RgbaImage::new(size, size);
    if size == 1 {
        return image::imageops::resize(square, 1, 1, FilterType::Lanczos3);
    }

    let sf = size as f32;
    let center = (sf - 1.0) * 0.5;
    let hx = sf * 0.5 - 0.5;
    let hy = hx;
    let radius = (sf * 0.22).max(1.0).min(sf * 0.5);
    let inner_scale = if size <= 16 { 0.88 } else { 0.78 };
    let inner_size = ((sf * inner_scale).round() as u32).max(1).min(size);
    let inner = image::imageops::resize(square, inner_size, inner_size, FilterType::Lanczos3);
    let inner_offset_x = (size - inner_size) / 2;
    let inner_offset_y = (size - inner_size) / 2;

    for y in 0..size {
        for x in 0..size {
            let px = x as f32 - center;
            let py = y as f32 - center;
            let sd = sd_round_rect(px, py, hx, hy, radius);
            let coverage = clamp01(0.5 - sd);
            if coverage <= 0.0 {
                continue;
            }

            let yn = y as f32 / sf;
            let xn = x as f32 / sf;
            // Light Liquid Glass: restrained blue-white tint, not opaque card. Fallback fill is
            // intentionally visible; actual refraction is impossible inside a static .ico.
            let vertical = lerp(0.985, 0.935, yn);
            let diagonal = 0.018 * clamp01(1.0 - (xn + yn) * 0.55);
            let base = [
                clamp01(vertical + diagonal + 0.008),
                clamp01(vertical + diagonal + 0.004),
                clamp01(vertical + diagonal + 0.014),
                lerp(0.88, 0.78, yn) * coverage,
            ];
            put(&mut canvas, x, y, base, 1.0);

            // Bottom contact shadow + inner darkness, restrained so app art remains dominant.
            let bottom = clamp01((yn - 0.58) / 0.42);
            let inner_dark = clamp01((1.2 + sd) / 1.2).max(0.0); // strongest at rim
            let shadow_alpha = (0.055 * bottom + 0.035 * inner_dark).min(0.09) * coverage;
            if shadow_alpha > 0.001 {
                put(&mut canvas, x, y, [0.03, 0.06, 0.10, shadow_alpha], 1.0);
            }

            // Fresnel / dual-edge recipe: white highlight on upper-left, cool dark rim below-right.
            let rim = clamp01(1.0 - sd.abs() / 1.35);
            if rim > 0.0 {
                let upper = clamp01(1.0 - (xn + yn) * 0.55);
                let lower = clamp01((xn + yn - 0.85) * 0.9);
                let white_alpha = rim * (0.32 * upper + 0.12) * coverage;
                let dark_alpha = rim * 0.10 * lower * coverage;
                if white_alpha > 0.001 {
                    put(&mut canvas, x, y, [1.0, 1.0, 1.0, white_alpha], 1.0);
                }
                if dark_alpha > 0.001 {
                    put(&mut canvas, x, y, [0.18, 0.24, 0.32, dark_alpha], 1.0);
                }
            }

            // Concentrated specular sweep, not a flashy animation.
            let spec = clamp01(1.0 - (xn * 0.82 + yn * 0.45)) * clamp01(1.0 - xn * 0.25);
            let spec_alpha =
                spec * 0.14 * coverage * clamp01(1.0 - (sd + radius * 0.55).abs() / radius);
            if spec_alpha > 0.001 {
                put(&mut canvas, x, y, [1.0, 1.0, 1.0, spec_alpha], 1.0);
            }
        }
    }

    // Draw centred app icon last. No recolouring, invented icon, or extra badge; just padding.
    for iy in 0..inner.height() {
        for ix in 0..inner.width() {
            let src = inner.get_pixel(ix, iy).0;
            if src[3] == 0 {
                continue;
            }
            put_bytes(&mut canvas, inner_offset_x + ix, inner_offset_y + iy, src);
        }
    }

    canvas
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid(rgba: [u8; 4], side: u32) -> RgbaImage {
        RgbaImage::from_pixel(side, side, image::Rgba(rgba))
    }

    #[test]
    fn liquid_glass_light_is_default() {
        assert_eq!(IconStyle::default(), IconStyle::LiquidGlassLight);
    }

    #[test]
    fn output_size_and_transparent_corners() {
        let out = render_liquid_glass_light(&solid([255, 0, 0, 255], 64), 64);
        assert_eq!(out.dimensions(), (64, 64));
        assert_eq!(out.get_pixel(0, 0).0[3], 0);
        assert_eq!(out.get_pixel(63, 0).0[3], 0);
    }

    #[test]
    fn inside_has_visible_nonzero_light_face() {
        let out = render_liquid_glass_light(&solid([0, 0, 0, 0], 64), 64);
        let p = out.get_pixel(32, 8).0; // top edge inside rounded tile, outside centred icon
        assert!(p[3] > 0, "no visible glass face: {p:?}");
        assert!(
            p[0] > 180 && p[1] > 180 && p[2] > 180,
            "not light glass: {p:?}"
        );
    }

    #[test]
    fn app_art_remains_centred_and_dominant() {
        let out = render_liquid_glass_light(&solid([255, 0, 0, 255], 64), 64);
        let p = out.get_pixel(32, 32).0;
        assert!(
            p[0] > 180 && p[1] < 60 && p[2] < 60,
            "centre app icon lost: {p:?}"
        );
    }

    #[test]
    fn fresnel_and_specular_edges_exist() {
        let out = render_liquid_glass_light(&solid([0, 0, 0, 0], 128), 128);
        let mut bright_rim = false;
        let mut inside = false;
        for y in 0..128 {
            for x in 0..128 {
                let p = out.get_pixel(x, y).0;
                if p[3] > 0 {
                    inside = true;
                    if p[0] > 245 && p[1] > 245 && p[2] > 245 {
                        bright_rim = true;
                    }
                }
            }
        }
        assert!(inside && bright_rim);
    }
}
