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

/// Renders a soft rounded drop shadow beneath a floating button or card.
#[allow(clippy::too_many_arguments)]
pub fn draw_rounded_shadow(
    pixels: &mut [u32],
    stride: usize,
    clip: PixelClip,
    rect: Rect,
    radius: f32,
    spread: f32,
    offset_y: f32,
    color: Color,
) {
    if color.a == 0 || spread <= 0.5 {
        return;
    }
    let shifted = Rect::new(rect.x, rect.y + offset_y, rect.width, rect.height);
    let sub = clip.intersect(shifted.expand(spread + 1.0));
    if sub.is_empty() {
        return;
    }
    let inv_spread = 1.0 / spread;
    for y in sub.y0..sub.y1 {
        let py = y as f32 + 0.5;
        let row = y as usize * stride;
        for x in sub.x0..sub.x1 {
            let (d, _, _) = rounded_rect_sdf(x as f32 + 0.5, py, shifted, radius);
            if d > -1.0 && d < spread {
                let t = (1.0 - d.max(0.0) * inv_spread).clamp(0.0, 1.0);
                let cov = t * t;
                if cov > 1e-3 {
                    let idx = row + x as usize;
                    pixels[idx] = blend_premul_over(pixels[idx], color, cov);
                }
            }
        }
    }
}

/// Draws Mako's signature 1px inner specular glass rim (`top` fading linearly to `bottom`)
/// using the exact continuous squircle distance band (`d in -1.6..0.4`).
#[allow(clippy::too_many_arguments)]
pub fn stroke_specular_rim(
    pixels: &mut [u32],
    stride: usize,
    clip: PixelClip,
    rect: Rect,
    radius: f32,
    _scale: f32,
    top: Color,
    bottom: Color,
) {
    let sub = clip.intersect(rect.expand(1.5));
    if sub.is_empty() {
        return;
    }
    let inv_h = 1.0 / rect.height.max(1.0);
    for y in sub.y0..sub.y1 {
        let py = y as f32 + 0.5;
        let row = y as usize * stride;
        let rim = top.mix(bottom, ((py - rect.y) * inv_h).clamp(0.0, 1.0));
        if rim.a == 0 {
            continue;
        }
        for x in sub.x0..sub.x1 {
            let (d, _, _) = rounded_rect_sdf(x as f32 + 0.5, py, rect, radius);
            if d > -1.6 && d < 0.4 {
                let ring = (1.0 - ((d + 0.55).abs() / 0.85)).clamp(0.0, 1.0);
                if ring > 1e-3 {
                    let idx = row + x as usize;
                    pixels[idx] = blend_premul_over(pixels[idx], rim, ring);
                }
            }
        }
    }
}

/// Renders Mako's real CPU Liquid Glass panel over `pixels`: downsampled backdrop blur,
/// curved edge bevel refraction, upper-left & lower-right meniscus bevel glare (`70.0 * rim`),
/// premultiplied tint, and continuous squircle specular rim.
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
    let bevel = (profile.bevel_width.clamp(4.0, 40.0) * 0.32 * scale).min(radius.max(2.0));
    let pull = bevel * 0.85 * profile.refraction_strength.clamp(0.0, 2.0);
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
    let rim_boost = profile.rim_light_intensity.clamp(0.0, 2.0);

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
            let edge = (1.0 + d / bevel).clamp(0.0, 1.0);
            let refract = edge * edge * pull;
            let sx = px + nx * refract;
            let sy = py + ny * refract;

            let bg = sample_bilinear(&scratch.planes, cw, ch, src_region, step, sx, sy);
            // Light from upper left catches the curved bevel; the far side gets a faint glint.
            let light = (-0.55 * nx - 0.83 * ny).max(0.0);
            let glint = (0.55 * nx + 0.83 * ny).max(0.0) * 0.35;
            let alpha = (bg[0] * inv_ta + 255.0 * tint_a).min(255.0);
            let spec = (light + glint) * edge.powi(3) * 70.0 * rim_boost * (alpha / 255.0);

            let out = [
                alpha,
                (bg[1] * inv_ta + tint_r + spec).min(alpha),
                (bg[2] * inv_ta + tint_g + spec).min(alpha),
                (bg[3] * inv_ta + tint_b + spec).min(alpha),
            ];
            let idx = row + x as usize;
            pixels[idx] = blend_premul_u32(pixels[idx], pack_f32_premul(out), cov);
        }
    }

    stroke_specular_rim(
        pixels, stride, clip, rect, radius, scale, rim_top, rim_bottom,
    );
}

/// Renders Mako's Golden Gate elevated circular/capsule header button (`draw_button` Secondary):
/// soft drop shadow beneath, crisp elevated fill, and top-bright -> bottom-subtle specular rim.
#[allow(clippy::too_many_arguments)]
pub fn render_toolbar_glass(
    pixels: &mut [u32],
    width: u32,
    height: u32,
    clip: PixelClip,
    rect: Rect,
    radius: f32,
    scale: f32,
    _quality: QualityTier,
    _profile: GlassProfile,
    tokens: ToolbarGlassTokens,
    hovered: bool,
    pressed: bool,
    disabled: bool,
    _scratch: &mut GlassScratch,
) {
    let stride = width as usize;
    let fade = |c: Color| {
        if disabled {
            c.with_alpha(((u32::from(c.a) * 45) / 100) as u8)
        } else {
            c
        }
    };
    let shadow = fade(tokens.shadow);
    draw_rounded_shadow(
        pixels,
        stride,
        clip,
        rect,
        radius,
        1.8 * scale,
        0.75 * scale,
        shadow,
    );

    let bg = if disabled {
        fade(tokens.fill)
    } else if pressed {
        tokens.pressed
    } else if hovered {
        tokens.hover
    } else {
        tokens.fill
    };
    let sub = clip
        .intersect(rect.expand(1.0))
        .intersect_clip(PixelClip::from_size(width, height));
    for y in sub.y0..sub.y1 {
        let py = y as f32 + 0.5;
        let row = y as usize * stride;
        for x in sub.x0..sub.x1 {
            let (d, _, _) = rounded_rect_sdf(x as f32 + 0.5, py, rect, radius);
            if d < 0.5 {
                let idx = row + x as usize;
                pixels[idx] = blend_premul_over(pixels[idx], bg, (0.5 - d).clamp(0.0, 1.0));
            }
        }
    }
    stroke_specular_rim(
        pixels,
        stride,
        clip,
        rect,
        radius,
        scale,
        fade(tokens.rim_top),
        fade(tokens.rim_bottom),
    );
}
