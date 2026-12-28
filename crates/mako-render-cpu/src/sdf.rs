use mako_core::{Color, Rect};
use mako_glass::{PixelClip, rounded_rect_sdf as squircle_sdf};

/// Optional continuous-squircle window-body silhouette clipping interior primitives to corners.
#[derive(Debug, Clone, Copy)]
pub(crate) struct BodyClip {
    pub rect: Rect,
    pub radius: f32,
}

impl BodyClip {
    #[inline]
    pub(crate) fn coverage(self, px: f32, py: f32) -> f32 {
        (0.5 - rounded_rect_sdf(px, py, self.rect, self.radius)).clamp(0.0, 1.0)
    }
}

/// Continuous G3 squircle SDF (`< 0` inside, `0` on boundary, `> 0` outside).
#[inline]
pub(crate) fn rounded_rect_sdf(px: f32, py: f32, rect: Rect, radius: f32) -> f32 {
    squircle_sdf(px, py, rect, radius).0
}

/// Integrated macOS drop shadow outside `body`, returning `0.0` inside the body.
pub(crate) fn integrated_shadow_alpha(
    px: f32,
    py: f32,
    body: Rect,
    radius_px: f32,
    scale: f32,
    active: bool,
    dark: bool,
) -> f32 {
    let body_d = rounded_rect_sdf(px, py, body, radius_px);
    if body_d <= 0.0 {
        return 0.0;
    }
    let y_off = if active { 6.0 * scale } else { 3.5 * scale };
    let shifted = Rect::new(body.x, body.y + y_off, body.width, body.height);
    let ambient_d = rounded_rect_sdf(px, py, shifted, radius_px).max(0.0);
    let ambient_sigma = if active { 7.5 * scale } else { 5.5 * scale }.max(1.0);
    let ambient_peak = match (dark, active) {
        (true, true) => 0.44,
        (true, false) => 0.24,
        (false, true) => 0.26,
        (false, false) => 0.14,
    };
    let ambient = ambient_peak * (-0.5 * (ambient_d / ambient_sigma).powi(2)).exp();

    let contact_sigma = (2.0 * scale).max(1.0);
    let contact_peak = match (dark, active) {
        (true, true) => 0.22,
        (true, false) => 0.10,
        (false, true) => 0.12,
        (false, false) => 0.06,
    };
    let contact = contact_peak * (-0.5 * (body_d / contact_sigma).powi(2)).exp();
    (ambient + contact).clamp(0.0, 0.90)
}

#[inline]
pub(crate) fn pack_premul_bgra(c: Color) -> u32 {
    let a = u32::from(c.a);
    let r = (u32::from(c.r) * a + 127) / 255;
    let g = (u32::from(c.g) * a + 127) / 255;
    let b = (u32::from(c.b) * a + 127) / 255;
    (a << 24) | (r << 16) | (g << 8) | b
}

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

/// Paints soft macOS drop shadow strictly outside `body` while leaving interior pixels intact.
///
/// Used by floating Liquid Glass popups where interior pixels hold the captured desktop backdrop.
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_outer_shadow_only(
    pixels: &mut [u32],
    stride: usize,
    clip: PixelClip,
    body: Rect,
    radius: f32,
    scale: f32,
    dark: bool,
) {
    for y in clip.y0..clip.y1 {
        let py = y as f32 + 0.5;
        let row = y as usize * stride;
        for x in clip.x0..clip.x1 {
            let px = x as f32 + 0.5;
            let d = rounded_rect_sdf(px, py, body, radius);
            if d > 0.0 {
                let sh_a = integrated_shadow_alpha(px, py, body, radius, scale, true, dark);
                pixels[row + x as usize] = ((sh_a * 255.0).round() as u32) << 24;
            }
        }
    }
}

/// Draws the borderless squircle window body, integrated macOS drop shadow, and outer specular rim.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_window_body_shadow(
    pixels: &mut [u32],
    stride: usize,
    clip: PixelClip,
    body: Rect,
    radius: f32,
    body_color: Color,
    spec_top: Color,
    spec_bottom: Color,
    scale: f32,
    active: bool,
    dark: bool,
    opaque_surface: bool,
) {
    let body_premul = pack_premul_bgra(body_color);
    if opaque_surface {
        for y in clip.y0..clip.y1 {
            let row = y as usize * stride;
            for x in clip.x0..clip.x1 {
                pixels[row + x as usize] = body_premul;
            }
        }
        return;
    }

    let body_x0 = body.x.ceil() as i32;
    let body_x1 = body.right().floor() as i32;
    let rim_pad = (1.5 * scale).ceil() as i32 + 1;
    let r_i = (radius * mako_glass::CONTINUOUS_CORNER_SPAN).ceil() as i32 + 2;
    let flat_y0 = body.y.ceil() as i32 + r_i;
    let flat_y1 = body.bottom().floor() as i32 - r_i;
    let inv_h = 1.0 / body.height.max(1.0);

    for y in clip.y0..clip.y1 {
        let py = y as f32 + 0.5;
        let row = y as usize * stride;
        let in_flat_y = y >= flat_y0 && y < flat_y1;
        let t_y = ((py - body.y) * inv_h).clamp(0.0, 1.0);
        let rim_color = spec_top.mix(spec_bottom, t_y);

        for x in clip.x0..clip.x1 {
            if in_flat_y && x > body_x0 + rim_pad && x < body_x1 - rim_pad {
                pixels[row + x as usize] = body_premul;
                continue;
            }
            let px = x as f32 + 0.5;
            let d = rounded_rect_sdf(px, py, body, radius);
            let mut out = if d <= -0.5 {
                body_premul
            } else if d < 0.5 {
                let cov = (0.5 - d).clamp(0.0, 1.0);
                let sh_a = integrated_shadow_alpha(px, py, body, radius, scale, active, dark);
                let sh_px = ((sh_a * 255.0).round() as u32) << 24;
                blend_premul_over(sh_px, body_color, cov)
            } else {
                let sh_a = integrated_shadow_alpha(px, py, body, radius, scale, active, dark);
                ((sh_a * 255.0).round() as u32) << 24
            };

            if d > -1.5 * scale && d < 0.5 {
                let rim_cov = (1.0 - (d + 0.5 * scale).abs() / scale.max(1.0)).clamp(0.0, 1.0);
                if rim_cov > 0.0 {
                    out = blend_premul_over(out, rim_color, rim_cov);
                }
            }
            pixels[row + x as usize] = out;
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn fill_rounded_rect(
    pixels: &mut [u32],
    stride: usize,
    clip: PixelClip,
    body_clip: Option<BodyClip>,
    rect: Rect,
    radius: f32,
    top: Color,
    bottom: Color,
) {
    let sub = clip.intersect(rect.expand(1.0));
    if sub.is_empty() || (top.a == 0 && bottom.a == 0) {
        return;
    }
    let solid = top == bottom;
    let inv_h = 1.0 / rect.height.max(1.0);
    let corner_span = (radius * mako_glass::CONTINUOUS_CORNER_SPAN).ceil() as i32 + 1;
    let inner_x0 = rect.x.ceil() as i32 + corner_span;
    let inner_x1 = rect.right().floor() as i32 - corner_span;
    let inner_y0 = rect.y.ceil() as i32 + corner_span;
    let inner_y1 = rect.bottom().floor() as i32 - corner_span;
    let opaque_solid = solid && top.a == 255 && body_clip.is_none();
    let solid_px = pack_premul_bgra(top);

    for y in sub.y0..sub.y1 {
        let py = y as f32 + 0.5;
        let row = y as usize * stride;
        let color = if solid {
            top
        } else {
            top.mix(bottom, ((py - rect.y) * inv_h).clamp(0.0, 1.0))
        };
        let fast_y = opaque_solid && y >= inner_y0 && y < inner_y1;

        for x in sub.x0..sub.x1 {
            if fast_y && x >= inner_x0 && x < inner_x1 {
                pixels[row + x as usize] = solid_px;
                continue;
            }
            let px = x as f32 + 0.5;
            let d = rounded_rect_sdf(px, py, rect, radius);
            if d < 0.5 {
                let mut cov = (0.5 - d).clamp(0.0, 1.0);
                if let Some(bc) = body_clip {
                    cov *= bc.coverage(px, py);
                    if cov <= 0.0 {
                        continue;
                    }
                }
                let idx = row + x as usize;
                pixels[idx] = blend_premul_over(pixels[idx], color, cov);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn stroke_rounded_rect(
    pixels: &mut [u32],
    stride: usize,
    clip: PixelClip,
    body_clip: Option<BodyClip>,
    rect: Rect,
    radius: f32,
    width: f32,
    color: Color,
) {
    if color.a == 0 || width <= 0.0 {
        return;
    }
    let sub = clip.intersect(rect.expand(width + 1.0));
    if sub.is_empty() {
        return;
    }
    let half = width * 0.5;
    for y in sub.y0..sub.y1 {
        let py = y as f32 + 0.5;
        let row = y as usize * stride;
        for x in sub.x0..sub.x1 {
            let px = x as f32 + 0.5;
            let d = rounded_rect_sdf(px, py, rect, radius);
            let ring_d = (d + half).abs() - half;
            if ring_d < 0.5 {
                let mut cov = (0.5 - ring_d).clamp(0.0, 1.0);
                if let Some(bc) = body_clip {
                    cov *= bc.coverage(px, py);
                    if cov <= 0.0 {
                        continue;
                    }
                }
                let idx = row + x as usize;
                pixels[idx] = blend_premul_over(pixels[idx], color, cov);
            }
        }
    }
}

/// Draws Mako's thin rounded vertical overlay scrollbar pill hugging the right edge of `viewport`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_overlay_scrollbar(
    pixels: &mut [u32],
    stride: usize,
    clip: PixelClip,
    viewport: Rect,
    scroll: f32,
    max_scroll: f32,
    color: Color,
    scale: f32,
) {
    if max_scroll <= 0.5 || viewport.height <= 12.0 * scale {
        return;
    }
    let pad = 3.0 * scale;
    let track = (viewport.height - pad * 2.0).max(8.0 * scale);
    let content = viewport.height + max_scroll;
    let len = ((viewport.height / content) * track)
        .clamp(26.0 * scale, track)
        .round();
    let ratio = (scroll / max_scroll).clamp(0.0, 1.0);
    let thumb_w = (5.5 * scale).round().max(3.0);
    let thumb = Rect::new(
        (viewport.right() - thumb_w - 2.0 * scale).round(),
        (viewport.y + pad + ratio * (track - len)).round(),
        thumb_w,
        len,
    );
    let pill_color = color.with_alpha(128);
    fill_rounded_rect(
        pixels,
        stride,
        clip,
        None,
        thumb,
        thumb_w * 0.5,
        pill_color,
        pill_color,
    );
}
