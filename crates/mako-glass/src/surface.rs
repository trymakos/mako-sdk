use mako_core::{Color, QualityTier, Rect};

use crate::blur::{PixelClip, blur_planes, gather_region, sample_bilinear};
use crate::sdf::rounded_rect_sdf;
use crate::{GlassProfile, GlassScratch, ToolbarGlassTokens};

#[inline]
pub(crate) fn blend_premul_over(dst: u32, src: Color, extra_cov: f32) -> u32 {
    let a = ((f32::from(src.a) * extra_cov).round().clamp(0.0, 255.0)) as u32;
    if a == 0 {
        return dst;
    }
    let sr = (u32::from(src.r) * a + 127) / 255;
    let sg = (u32::from(src.g) * a + 127) / 255;
    let sb = (u32::from(src.b) * a + 127) / 255;
    if a == 255 {
        return (255 << 24) | (sr << 16) | (sg << 8) | sb;
    }
    let inv = 255 - a;
    let da = (dst >> 24) & 0xFF;
    let dr = (dst >> 16) & 0xFF;
    let dg = (dst >> 8) & 0xFF;
    let db = dst & 0xFF;
    let oa = (a + (da * inv + 127) / 255).min(255);
    let or = (sr + (dr * inv + 127) / 255).min(255);
    let og = (sg + (dg * inv + 127) / 255).min(255);
    let ob = (sb + (db * inv + 127) / 255).min(255);
    (oa << 24) | (or << 16) | (og << 8) | ob
}

#[inline]
fn pack_f32_premul(c: [f32; 4]) -> u32 {
    let a = c[0].round().clamp(0.0, 255.0) as u32;
    let r = c[1].round().clamp(0.0, 255.0) as u32;
    let g = c[2].round().clamp(0.0, 255.0) as u32;
    let b = c[3].round().clamp(0.0, 255.0) as u32;
    (a << 24) | (r << 16) | (g << 8) | b
}

#[inline]
fn blend_premul_u32(dst: u32, src: u32, cov: f32) -> u32 {
    let c = (cov.clamp(0.0, 1.0) * 255.0).round() as u32;
    if c == 0 {
        return dst;
    }
    let sa = (((src >> 24) & 0xFF) * c + 127) / 255;
    let sr = (((src >> 16) & 0xFF) * c + 127) / 255;
    let sg = (((src >> 8) & 0xFF) * c + 127) / 255;
    let sb = ((src & 0xFF) * c + 127) / 255;
    if sa == 255 {
        return (255 << 24) | (sr << 16) | (sg << 8) | sb;
    }
    let inv = 255 - sa;
    let da = (dst >> 24) & 0xFF;
    let dr = (dst >> 16) & 0xFF;
    let dg = (dst >> 8) & 0xFF;
    let db = dst & 0xFF;
    let oa = (sa + (da * inv + 127) / 255).min(255);
    let or = (sr + (dr * inv + 127) / 255).min(255);
    let og = (sg + (dg * inv + 127) / 255).min(255);
    let ob = (sb + (db * inv + 127) / 255).min(255);
    (oa << 24) | (or << 16) | (og << 8) | ob
}

/// Draws a continuous-squircle specular hairline around `rect`, interpolating from `top` to `bottom`.
#[allow(clippy::too_many_arguments)]
pub fn stroke_specular_rim(
    pixels: &mut [u32],
    stride: usize,
    clip: PixelClip,
    rect: Rect,
    radius: f32,
    scale: f32,
    top: Color,
    bottom: Color,
) {
    let sub = clip.intersect(rect.expand(2.0));
    if sub.is_empty() {
        return;
    }
    let inv_h = 1.0 / rect.height.max(1.0);
    let band = (1.1 * scale).max(1.0);
    for y in sub.y0..sub.y1 {
        let py = y as f32 + 0.5;
        let row = y as usize * stride;
        let rim = top.mix(bottom, ((py - rect.y) * inv_h).clamp(0.0, 1.0));
        if rim.a == 0 {
            continue;
        }
        for x in sub.x0..sub.x1 {
            let (d, _, _) = rounded_rect_sdf(x as f32 + 0.5, py, rect, radius);
            if d > -band - 0.5 && d < 0.5 {
                let cov = (1.0 - (d + band * 0.5).abs() / (band * 0.65).max(0.6)).clamp(0.0, 1.0);
                if cov > 0.0 {
                    let idx = row + x as usize;
                    pixels[idx] = blend_premul_over(pixels[idx], rim, cov);
                }
            }
        }
    }
}

/// Renders a real CPU Liquid Glass panel over `pixels`: downsampled backdrop blur, edge bevel
/// refraction, directional specular highlight, premultiplied tint, and continuous squircle rim.
#[allow(clippy::too_many_arguments)]
pub fn render_glass_panel(
    pixels: &mut [u32],
    width: u32,
    height: u32,
    clip: PixelClip,
    rect: Rect,
    radius: f32,
    scale: f32,
    quality: QualityTier,
    profile: GlassProfile,
    tint: Color,
    rim_top: Color,
    rim_bottom: Color,
    scratch: &mut GlassScratch,
) {
    let stride = width as usize;
    let sub = clip.intersect(rect.expand(1.0));
    if sub.is_empty() {
        return;
    }

    // Lite tier skips backdrop blur for zero-cost frosted surfaces on legacy hardware.
    if quality == QualityTier::Lite {
        let lite_tint = tint.with_alpha(tint.a.max(216));
        for y in sub.y0..sub.y1 {
            let py = y as f32 + 0.5;
            let row = y as usize * stride;
            for x in sub.x0..sub.x1 {
                let (d, _, _) = rounded_rect_sdf(x as f32 + 0.5, py, rect, radius);
                if d < 0.5 {
                    let idx = row + x as usize;
                    pixels[idx] =
                        blend_premul_over(pixels[idx], lite_tint, (0.5 - d).clamp(0.0, 1.0));
                }
            }
        }
        stroke_specular_rim(
            pixels, stride, clip, rect, radius, scale, rim_top, rim_bottom,
        );
        return;
    }

    let step = match quality {
        QualityTier::High => 1,
        QualityTier::Balanced => 2,
        QualityTier::Lite => 4,
    };
    let blur_px = ((profile.blur_radius.clamp(0.0, 3.0) * 2.5 * scale) / step as f32)
        .round()
        .max(1.0) as usize;
    let bevel = (profile.bevel_width.clamp(4.0, 40.0) * 0.34 * scale).min(radius.max(2.0));
    let pull = bevel * 0.80 * profile.refraction_strength.clamp(0.0, 2.0);
    let margin = (blur_px * step * 2) as i32 + pull.ceil() as i32 + 2;

    let src_region = PixelClip {
        x0: sub.x0 - margin,
        y0: sub.y0 - margin,
        x1: sub.x1 + margin,
        y1: sub.y1 + margin,
    }
    .intersect_clip(PixelClip::from_size(width, height));
    if src_region.is_empty() {
        return;
    }

    let (cw, ch) = gather_region(pixels, stride, src_region, step, scratch);
    blur_planes(cw, ch, blur_px, scratch);

    let tint_a = f32::from(tint.a) / 255.0;
    let tint_r = f32::from(tint.r) * tint_a;
    let tint_g = f32::from(tint.g) * tint_a;
    let tint_b = f32::from(tint.b) * tint_a;
    let inv_ta = 1.0 - tint_a;
    let rim_boost = profile.rim_light_intensity.clamp(0.0, 1.5);

    for y in sub.y0..sub.y1 {
        let py = y as f32 + 0.5;
        let row = y as usize * stride;
        for x in sub.x0..sub.x1 {
            let px = x as f32 + 0.5;
            let (d, nx, ny) = rounded_rect_sdf(px, py, rect, radius);
            if d >= 0.5 {
                continue;
            }
            let cov = (0.5 - d).clamp(0.0, 1.0);
            let depth = (-d).max(0.0);
            let edge = if depth < bevel && bevel > 0.01 {
                1.0 - depth / bevel
            } else {
                0.0
            };
            let refract = edge * edge * pull;
            let sx = px - nx * refract;
            let sy = py - ny * refract;

            let bg = sample_bilinear(&scratch.planes, cw, ch, src_region, step, sx, sy);
            // Directional specular bevel light along the curved glass rim.
            let light_dot =
                (-0.55 * nx - 0.83 * ny).max(0.0) + (0.55 * nx + 0.83 * ny).max(0.0) * 0.35;
            let spec = light_dot * edge * edge * edge * 54.0 * rim_boost;

            let out = [
                (bg[0] * inv_ta + 255.0 * tint_a).min(255.0),
                (bg[1] * inv_ta + tint_r + spec).min(255.0),
                (bg[2] * inv_ta + tint_g + spec).min(255.0),
                (bg[3] * inv_ta + tint_b + spec).min(255.0),
            ];
            let idx = row + x as usize;
            pixels[idx] = blend_premul_u32(pixels[idx], pack_f32_premul(out), cov);
        }
    }

    stroke_specular_rim(
        pixels, stride, clip, rect, radius, scale, rim_top, rim_bottom,
    );
}

/// Renders a macOS 27 Golden Gate circular/capsule toolbar glass button (header sidebar/mode buttons).
#[allow(clippy::too_many_arguments)]
pub fn render_toolbar_glass(
    pixels: &mut [u32],
    width: u32,
    height: u32,
    clip: PixelClip,
    rect: Rect,
    radius: f32,
    scale: f32,
    quality: QualityTier,
    profile: GlassProfile,
    tokens: ToolbarGlassTokens,
    hovered: bool,
    pressed: bool,
    scratch: &mut GlassScratch,
) {
    let mut tint = tokens.tint;
    if pressed {
        tint = tint.mix(
            if tokens.dark {
                Color::WHITE
            } else {
                Color::BLACK
            },
            0.16,
        );
        tint = tint.with_alpha(tint.a.saturating_add(40));
    } else if hovered {
        tint = tint.mix(
            if tokens.dark {
                Color::WHITE
            } else {
                Color::BLACK
            },
            0.08,
        );
        tint = tint.with_alpha(tint.a.saturating_add(24));
    }

    let tb_profile = GlassProfile {
        rim_light_intensity: 0.45,
        ..profile
    };
    render_glass_panel(
        pixels,
        width,
        height,
        clip,
        rect,
        radius,
        scale,
        quality,
        tb_profile,
        tint,
        tokens.line,
        tokens.line.with_alpha(tokens.line.a / 2),
        scratch,
    );

    // Subtle inner top/bottom glow + dark outer hairline strongest along sides.
    let stride = width as usize;
    let sub = clip.intersect(rect.expand(2.0));
    let glow_d = (tokens.glow_depth * scale).max(2.0);
    for y in sub.y0..sub.y1 {
        let py = y as f32 + 0.5;
        let row = y as usize * stride;
        for x in sub.x0..sub.x1 {
            let px = x as f32 + 0.5;
            let (d, nx, ny) = rounded_rect_sdf(px, py, rect, radius);
            let idx = row + x as usize;
            if d < 0.0 && d > -glow_d {
                let vert = ny.abs();
                let t = (1.0 - (-d) / glow_d).clamp(0.0, 1.0);
                let g_cov = t * t * vert * 0.55;
                if g_cov > 0.01 {
                    pixels[idx] = blend_premul_over(pixels[idx], tokens.glow, g_cov);
                }
            } else if d >= 0.0 && d < 1.0 * scale {
                let outer = tokens.edge.mix(tokens.edge_side, nx.abs());
                let e_cov = (1.0 - d / (1.0 * scale).max(1.0)).clamp(0.0, 1.0);
                pixels[idx] = blend_premul_over(pixels[idx], outer, e_cov);
            }
        }
    }
}
