//! Sculpted 3D Liquid Glass macOS traffic-light orb rasterizer (matched verbatim to `mako-chrome`).
//!
//! Renders convex gel-glass shading, lower-belly caustic bounce, dual-opposite anisotropic Fresnel
//! meniscus specular arcs, adaptive outer halo, frosted disabled glass beads, and hover glyphs.

use mako_core::Rect;

use crate::blur::PixelClip;

/// Logical kind of macOS traffic-light window button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrafficLightOrbKind {
    Close,
    Minimize,
    Zoom,
}

/// Complete visual state for painting one Liquid Glass traffic-light orb.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrafficLightSpec {
    pub kind: TrafficLightOrbKind,
    pub active_window: bool,
    pub show_glyph: bool,
    pub pressed: bool,
    pub disabled: bool,
    pub dark_surface: bool,
}

#[derive(Clone, Copy)]
struct Rgb {
    r: f32,
    g: f32,
    b: f32,
}

impl Rgb {
    const WHITE: Self = Self {
        r: 1.0,
        g: 1.0,
        b: 1.0,
    };

    #[inline]
    fn from_u32(argb: u32) -> Self {
        const INV: f32 = 1.0 / 255.0;
        Self {
            r: ((argb >> 16) & 0xFF) as f32 * INV,
            g: ((argb >> 8) & 0xFF) as f32 * INV,
            b: (argb & 0xFF) as f32 * INV,
        }
    }

    #[inline]
    fn lerp(self, other: Self, t: f32) -> Self {
        let t = t.clamp(0.0, 1.0);
        Self {
            r: self.r + (other.r - self.r) * t,
            g: self.g + (other.g - self.g) * t,
            b: self.b + (other.b - self.b) * t,
        }
    }

    #[inline]
    fn scale(self, f: f32) -> Self {
        Self {
            r: (self.r * f).clamp(0.0, 1.0),
            g: (self.g * f).clamp(0.0, 1.0),
            b: (self.b * f).clamp(0.0, 1.0),
        }
    }

    #[inline]
    fn pack_premul(self, alpha: f32) -> u32 {
        let a = (alpha.clamp(0.0, 1.0) * 255.0 + 0.5) as u32;
        if a == 0 {
            return 0;
        }
        let af = a as f32;
        let r = (self.r.clamp(0.0, 1.0) * af + 0.5) as u32;
        let g = (self.g.clamp(0.0, 1.0) * af + 0.5) as u32;
        let b = (self.b.clamp(0.0, 1.0) * af + 0.5) as u32;
        (a << 24) | (r.min(255) << 16) | (g.min(255) << 8) | b.min(255)
    }
}

#[derive(Clone, Copy)]
struct OrbColors {
    fill: u32,
    caustic: u32,
    meniscus: u32,
    border: u32,
    pressed_fill: u32,
    glyph: u32,
}

fn orb_colors(kind: TrafficLightOrbKind, dark: bool) -> OrbColors {
    match (kind, dark) {
        (TrafficLightOrbKind::Close, true) => OrbColors {
            fill: 0xFF_FA4E46,
            caustic: 0xFF_FF8A7E,
            meniscus: 0xFF_FFE2DE,
            border: 0x58_FF6B63,
            pressed_fill: 0xFF_C43B35,
            glyph: 0xDC_4A0000,
        },
        (TrafficLightOrbKind::Close, false) => OrbColors {
            fill: 0xFF_FA524A,
            caustic: 0xFF_FF8F84,
            meniscus: 0xFF_FFE6E2,
            border: 0x50_FF6259,
            pressed_fill: 0xFF_CE4039,
            glyph: 0xDC_4D0000,
        },
        (TrafficLightOrbKind::Minimize, true) => OrbColors {
            fill: 0xFF_FBB418,
            caustic: 0xFF_FFE468,
            meniscus: 0xFF_FFF4C8,
            border: 0x58_FFC845,
            pressed_fill: 0xFF_C48B16,
            glyph: 0xDC_6B3800,
        },
        (TrafficLightOrbKind::Minimize, false) => OrbColors {
            fill: 0xFF_FBB81E,
            caustic: 0xFF_FFE674,
            meniscus: 0xFF_FFF6D2,
            border: 0x50_F5B82E,
            pressed_fill: 0xFF_CE931A,
            glyph: 0xDC_6E3B00,
        },
        (TrafficLightOrbKind::Zoom, true) => OrbColors {
            fill: 0xFF_20C43A,
            caustic: 0xFF_7AFF7E,
            meniscus: 0xFF_DCFFE0,
            border: 0x58_42E05A,
            pressed_fill: 0xFF_18942B,
            glyph: 0xDC_004A00,
        },
        (TrafficLightOrbKind::Zoom, false) => OrbColors {
            fill: 0xFF_24C83E,
            caustic: 0xFF_86FF8A,
            meniscus: 0xFF_E0FFE4,
            border: 0x50_3CD854,
            pressed_fill: 0xFF_1C9C30,
            glyph: 0xDC_004D00,
        },
    }
}

/// Paints a single sculpted 3D Liquid Glass macOS traffic-light orb into `pixels`.
#[allow(clippy::too_many_arguments)]
pub fn draw_liquid_glass_orb(
    pixels: &mut [u32],
    stride: usize,
    clip: PixelClip,
    rect: Rect,
    scale: f32,
    spec: TrafficLightSpec,
) {
    let radius = rect.width.min(rect.height) * 0.5;
    if radius <= 1.0 {
        return;
    }
    let cx = rect.x + rect.width * 0.5;
    let cy = rect.y + rect.height * 0.5;
    let halo_w = (1.5 * scale).clamp(1.1, 3.2);
    let pad = halo_w + 1.5;
    let sub = clip.intersect(Rect::new(
        cx - radius - pad,
        cy - radius - pad,
        (radius + pad) * 2.0,
        (radius + pad) * 2.0,
    ));
    if sub.is_empty() {
        return;
    }

    let is_dark = spec.dark_surface;
    let colors = orb_colors(spec.kind, is_dark);
    let active_t = if spec.active_window || spec.show_glyph {
        1.0_f32
    } else {
        0.0_f32
    };
    let press_t = if spec.pressed { 1.0_f32 } else { 0.0_f32 };
    let disabled_t = if spec.disabled { 1.0_f32 } else { 0.0_f32 };
    let enabled_w = 1.0 - disabled_t;

    let unfocused = Rgb::from_u32(if is_dark { 0xFF_4F5058 } else { 0xFF_CACCD4 });
    let core = Rgb::from_u32(colors.fill).lerp(Rgb::from_u32(colors.pressed_fill), press_t);
    let base_active = unfocused.lerp(core, active_t);
    let caustic = Rgb::from_u32(colors.caustic)
        .lerp(core, press_t * 0.65)
        .lerp(unfocused.lerp(Rgb::WHITE, 0.22), 1.0 - active_t);
    let meniscus = Rgb::from_u32(colors.meniscus).lerp(Rgb::WHITE, 0.35);
    let halo_rgb = Rgb::from_u32(colors.border).lerp(unfocused, 1.0 - active_t);

    let (dis_top, dis_bot, dis_alpha, dis_rim, dis_rim_a, dis_border, dis_border_a) = if is_dark {
        (
            Rgb::from_u32(0xD0_686B74),
            Rgb::from_u32(0xC8_4D5058),
            0xD0 as f32 / 255.0,
            Rgb::WHITE,
            0x42 as f32 / 255.0,
            Rgb::WHITE,
            0x32 as f32 / 255.0,
        )
    } else {
        (
            Rgb::from_u32(0xEC_EAECEF),
            Rgb::from_u32(0xE6_D7D9DF),
            0xEC as f32 / 255.0,
            Rgb::WHITE,
            0x88 as f32 / 255.0,
            Rgb::from_u32(0x22_000000),
            0x22 as f32 / 255.0,
        )
    };

    let inv_r = 1.0 / radius;
    let arm = radius * 0.48;
    let stroke = (0.9 * scale).max(0.8);
    let glyph_rgb = Rgb::from_u32(colors.glyph);
    let glyph_a = ((colors.glyph >> 24) & 0xFF) as f32 / 255.0;

    for y in sub.y0..sub.y1 {
        let dy = (y as f32 + 0.5) - cy;
        let row = y as usize * stride;
        for x in sub.x0..sub.x1 {
            let dx = (x as f32 + 0.5) - cx;
            let dist = (dx * dx + dy * dy).sqrt();
            let idx = row + x as usize;
            let outer_d = dist - radius;

            // 1. Adaptive outer translucent halo / micro contact AO
            if outer_d > -0.6 && outer_d < halo_w {
                let falloff = (1.0 - outer_d.max(0.0) / halo_w).clamp(0.0, 1.0);
                let falloff_sq = falloff * falloff;
                let (h_rgb, h_alpha) = if enabled_w > 0.01 {
                    if is_dark {
                        (
                            Rgb {
                                r: 0.0,
                                g: 0.0,
                                b: 0.0,
                            },
                            0.28 * falloff_sq * enabled_w,
                        )
                    } else {
                        (
                            halo_rgb,
                            0.30 * falloff_sq * enabled_w * (0.45 + 0.55 * active_t),
                        )
                    }
                } else {
                    (dis_border, dis_border_a * 0.45 * falloff_sq)
                };
                if h_alpha > 1e-3 {
                    pixels[idx] = premul_over(pixels[idx], h_rgb.pack_premul(h_alpha));
                }
            }

            // 2. Sculpted Liquid Glass interior orb
            let cov = (0.5 - outer_d).clamp(0.0, 1.0);
            if cov <= 1e-3 {
                continue;
            }
            let nx = (dx * inv_r).clamp(-1.0, 1.0);
            let ny = (dy * inv_r).clamp(-1.0, 1.0);
            let r_norm = (dist * inv_r).min(1.0);

            let (final_rgb, final_a) = if enabled_w > 0.01 {
                let mut col = base_active;
                let tir = smoothstep(0.58, 0.88, r_norm) * (1.0 - smoothstep(0.88, 1.0, r_norm));
                col = col.scale(1.0 - tir * (0.14 + 0.06 * press_t));

                let cdx = nx * 0.92;
                let cdy = ny - 0.34;
                let c_dist = (cdx * cdx + cdy * cdy).sqrt();
                let caustic_s = (1.0 - smoothstep(0.0, 0.72, c_dist))
                    * (1.0 - smoothstep(0.84, 1.0, r_norm))
                    * (0.56 - 0.24 * press_t)
                    * (0.42 + 0.58 * active_t);
                col = col.lerp(caustic, caustic_s);

                let rim_band = smoothstep(0.68, 0.97, r_norm);
                let top_arc = (-ny).max(0.0);
                let top_glare = (top_arc * top_arc) * rim_band * (0.86 - 0.42 * press_t);
                let bot_arc = ny.max(0.0);
                let bot_glare =
                    (bot_arc * bot_arc) * smoothstep(0.72, 0.98, r_norm) * (0.64 - 0.28 * press_t);
                let side_fresnel = (nx * nx) * smoothstep(0.78, 1.0, r_norm) * 0.18;
                let spec_s = (top_glare + bot_glare + side_fresnel)
                    * if is_dark { 0.88 } else { 0.74 }
                    * (0.55 + 0.45 * active_t);
                col = col.lerp(meniscus, spec_s.clamp(0.0, 0.86));
                (col, cov)
            } else {
                let vt = (ny * 0.5 + 0.5).clamp(0.0, 1.0);
                let mut col = dis_top.lerp(dis_bot, vt);
                let top_soft = (-ny).max(0.0) * smoothstep(0.72, 0.98, r_norm);
                col = col.lerp(dis_rim, top_soft * dis_rim_a * 0.55);
                let edge_soft = smoothstep(0.80, 1.0, r_norm) * (0.45 + 0.55 * vt);
                col = col.lerp(dis_border, edge_soft * dis_border_a * 0.65);
                (col, dis_alpha * cov)
            };

            let mut out = premul_over(pixels[idx], final_rgb.pack_premul(final_a));

            if spec.show_glyph && !spec.disabled {
                let gd = match spec.kind {
                    TrafficLightOrbKind::Close => {
                        let d1 = seg_dist(dx, dy, -arm, -arm, arm, arm);
                        let d2 = seg_dist(dx, dy, -arm, arm, arm, -arm);
                        d1.min(d2) - stroke * 0.65
                    }
                    TrafficLightOrbKind::Minimize => {
                        seg_dist(dx, dy, -arm, 0.0, arm, 0.0) - stroke * 0.65
                    }
                    TrafficLightOrbKind::Zoom => 10.0,
                };
                if gd < 0.5 {
                    let g_cov = (0.5 - gd).clamp(0.0, 1.0) * glyph_a;
                    out = premul_over(out, glyph_rgb.pack_premul(g_cov));
                }
            }
            pixels[idx] = out;
        }
    }
}

#[inline]
fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0).max(1e-6)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[inline]
fn seg_dist(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let abx = bx - ax;
    let aby = by - ay;
    let len2 = abx * abx + aby * aby;
    let t = if len2 > 0.0 {
        (((px - ax) * abx + (py - ay) * aby) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let dx = px - (ax + abx * t);
    let dy = py - (ay + aby * t);
    (dx * dx + dy * dy).sqrt()
}

#[inline]
const fn premul_over(dst: u32, src: u32) -> u32 {
    let sa = (src >> 24) & 0xFF;
    if sa == 0 {
        return dst;
    }
    if sa == 255 {
        return src;
    }
    let inv = 255 - sa;
    let da = (dst >> 24) & 0xFF;
    let dr = (dst >> 16) & 0xFF;
    let dg = (dst >> 8) & 0xFF;
    let db = dst & 0xFF;
    let sr = (src >> 16) & 0xFF;
    let sg = (src >> 8) & 0xFF;
    let sb = src & 0xFF;
    let oa = sa + (da * inv + 127) / 255;
    let or = sr + (dr * inv + 127) / 255;
    let og = sg + (dg * inv + 127) / 255;
    let ob = sb + (db * inv + 127) / 255;
    let oa = if oa > 255 { 255 } else { oa };
    let or = if or > 255 { 255 } else { or };
    let og = if og > 255 { 255 } else { og };
    let ob = if ob > 255 { 255 } else { ob };
    (oa << 24) | (or << 16) | (og << 8) | ob
}
