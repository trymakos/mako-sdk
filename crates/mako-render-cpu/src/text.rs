use std::collections::HashMap;
use std::sync::LazyLock;

use fontdue::Metrics;
use mako_core::{Color, Rect};
use mako_glass::PixelClip;
use mako_ui::{FontWeight, TextAlign};

use crate::sdf::blend_premul_over;
use crate::typeface::IpanemaFaces;

/// Bitmap budget for the glyph cache (font bytes are separate; the warm Regular subset stays).
const MAX_GLYPH_BYTES: usize = 2 * 1024 * 1024;
/// Baseline offset fraction for `MakoiPanema` cap-height centering inside a line box.
const BASELINE_RATIO: f32 = 0.354;
/// Gentle macOS-calibrated stem-darkening gamma (`mako/crates/mako-ui/src/text.rs`).
const LETTER_GAMMA: f32 = 0.86;
const LIGHT_LETTERS: [f32; 11] = [
    0.0, 0.35, 0.45, 0.55, 0.65, 0.76, 0.83, 0.92, 0.98, 0.99, 1.0,
];
const COLOURS: &[(f32, f32)] = &[
    (0.32, 0.0),
    (0.4, 0.26),
    (0.6, 0.27),
    (0.7, 0.5),
    (0.8, 0.51),
    (0.88, 0.75),
    (1.0, 1.0),
];
const GREYS: &[(f32, f32)] = &[(0.52, 0.0), (0.6, 1.0)];
const OF_THE_MACS: f32 = 0.85;
const CURVES: usize = 16;

pub(crate) struct CachedGlyph {
    pub metrics: Metrics,
    pub bitmap: Vec<u8>,
    last_used: u64,
}

/// Embedded `MakoiPanema` rasterizer with macOS ink calibration, quantized auto-scaling,
/// tabular digits, 24 DIP left-edge fade mask, and low-RAM idle cache release.
pub(crate) struct LazyFontCache {
    faces: IpanemaFaces,
    glyphs: HashMap<(FontWeight, char, u16), CachedGlyph>,
    glyph_bytes: usize,
    glyph_clock: u64,
    gamma_lut: [u8; 256],
}

impl LazyFontCache {
    pub(crate) fn new() -> Self {
        let mut gamma_lut = [0u8; 256];
        for (i, slot) in gamma_lut.iter_mut().enumerate() {
            let v = i as f32 / 255.0;
            *slot = (v.powf(LETTER_GAMMA) * 255.0 + 0.5).clamp(0.0, 255.0) as u8;
        }
        Self {
            faces: IpanemaFaces::new(),
            glyphs: HashMap::new(),
            glyph_bytes: 0,
            glyph_clock: 0,
            gamma_lut,
        }
    }

    pub(crate) fn has_cached_resources(&self) -> bool {
        !self.glyphs.is_empty()
    }

    pub(crate) fn regular_subset_glyph_count(&self) -> usize {
        self.faces.regular_subset_glyph_count()
    }

    pub(crate) fn resolved_glyph_exists(&self, ch: char) -> bool {
        if script_fallback(ch).is_some() {
            return true;
        }
        self.faces.has_glyph(FontWeight::Regular, ch)
    }

    /// Drops all rasterized glyph bitmaps and secondary faces at idle.
    ///
    /// Keeps the tiny 489-glyph `MakoiPanema` Regular subset warm so waking up to type a digit
    /// incurs zero >20 MB font re-parse spikes.
    pub(crate) fn release_idle(&mut self) {
        self.faces.trim_idle();
        self.glyphs.clear();
        self.glyphs.shrink_to_fit();
        self.glyph_bytes = 0;
    }

    #[cfg(test)]
    fn glyph_cache_bytes(&self) -> usize {
        self.glyph_bytes
    }

    pub(crate) fn measure_text(&mut self, text: &str, weight: FontWeight, size_px: f32) -> f32 {
        let px = size_px.max(8.0);
        let mut width = 0.0_f32;
        for ch in text.chars() {
            let (draw_ch, draw_px, _) = self.resolve_char(weight, ch, px);
            if let Some(glyph) = self.rasterize(weight, draw_ch, draw_px) {
                width += glyph.metrics.advance_width;
            } else {
                width += draw_px * 0.55;
            }
        }
        width
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_text_bgra(
        &mut self,
        pixels: &mut [u32],
        stride: usize,
        clip: PixelClip,
        rect: Rect,
        text: &str,
        size_px: f32,
        weight: FontWeight,
        color: Color,
        align: TextAlign,
        fade_left_px: f32,
        fade_bg: Color,
        ellipsis: bool,
        quantized_sizes: Option<&'static [f32]>,
        scale: f32,
    ) {
        if text.is_empty() || color.a == 0 {
            return;
        }
        let sub = clip.intersect(rect);
        if sub.is_empty() {
            return;
        }

        let mut owned_trunc = String::new();
        let (effective_px, text_w, draw_str) = if let Some(steps) = quantized_sizes {
            let (px, w) = self.pick_quantized_size(text, weight, steps, rect.width, scale);
            (px, w, text)
        } else if ellipsis {
            let px = size_px.max(8.0);
            let w = self.measure_text(text, weight, px);
            if w > rect.width && rect.width > 12.0 {
                let ell_w = self.measure_text("…", weight, px);
                let budget = (rect.width - ell_w).max(0.0);
                let mut acc = 0.0_f32;
                for ch in text.chars() {
                    let (dch, dpx, _) = self.resolve_char(weight, ch, px);
                    let cw = self
                        .rasterize(weight, dch, dpx)
                        .map_or(dpx * 0.55, |g| g.metrics.advance_width);
                    if acc + cw > budget && !owned_trunc.is_empty() {
                        break;
                    }
                    acc += cw;
                    owned_trunc.push(ch);
                }
                owned_trunc.push('…');
                let final_w = acc + ell_w;
                (px, final_w, owned_trunc.as_str())
            } else {
                (px, w, text)
            }
        } else {
            let mut px = size_px.max(8.0);
            let mut w = self.measure_text(text, weight, px);
            if fade_left_px <= 0.0 && w > rect.width && rect.width > 16.0 && px > 14.0 {
                let ratio = (rect.width / w).clamp(0.45, 1.0);
                px = (px * ratio).floor().max(12.0);
                w = self.measure_text(text, weight, px);
            }
            (px, w, text)
        };

        let start_x = match align {
            TextAlign::Left => rect.x,
            TextAlign::Center => rect.x + (rect.width - text_w) * 0.5,
            TextAlign::Right => rect.right() - text_w,
        };
        let baseline_y = rect.y + rect.height * 0.5 + effective_px * BASELINE_RATIO;
        let curve = letter_curve(color);

        let mut pen_x = start_x;
        for ch in draw_str.chars() {
            let (draw_ch, draw_px, y_lift) = self.resolve_char(weight, ch, effective_px);
            let Some(glyph) = self.rasterize(weight, draw_ch, draw_px) else {
                pen_x += draw_px * 0.55;
                continue;
            };
            let gx0 = (pen_x + glyph.metrics.xmin as f32).round() as i32;
            let gy0 =
                (baseline_y - y_lift - glyph.metrics.height as f32 - glyph.metrics.ymin as f32)
                    .round() as i32;
            let gw = glyph.metrics.width;
            let gh = glyph.metrics.height;

            for row in 0..gh {
                let py = gy0 + row as i32;
                if py < sub.y0 || py >= sub.y1 {
                    continue;
                }
                let row_off = py as usize * stride;
                for col in 0..gw {
                    let px = gx0 + col as i32;
                    if px < sub.x0 || px >= sub.x1 {
                        continue;
                    }
                    let raw = glyph.bitmap[row * gw + col];
                    if raw == 0 {
                        continue;
                    }
                    let cov = match curve {
                        Some(lut) => lut[usize::from(raw)],
                        None => raw,
                    };
                    let idx = row_off + px as usize;
                    pixels[idx] = blend_premul_over(pixels[idx], color, f32::from(cov) / 255.0);
                }
            }
            pen_x += glyph.metrics.advance_width;
        }

        // Left-edge 24 DIP fade mask when right-aligned display overflows to the left.
        if align == TextAlign::Right
            && fade_left_px > 0.5
            && text_w > rect.width + 0.5
            && start_x < rect.x
        {
            let fade_w = fade_left_px.min(rect.width).max(1.0);
            let fx0 = sub.x0;
            let fx1 = ((rect.x + fade_w).ceil() as i32).min(sub.x1);
            for y in sub.y0..sub.y1 {
                let row_off = y as usize * stride;
                for x in fx0..fx1 {
                    let t = ((x as f32 + 0.5 - rect.x) / fade_w).clamp(0.0, 1.0);
                    let idx = row_off + x as usize;
                    pixels[idx] = blend_premul_over(pixels[idx], fade_bg, 1.0 - t);
                }
            }
        }
    }

    fn pick_quantized_size(
        &mut self,
        text: &str,
        weight: FontWeight,
        steps_dip: &[f32],
        available_w: f32,
        scale: f32,
    ) -> (f32, f32) {
        let mut last_px = 26.0 * scale;
        let mut last_w = 0.0;
        for &dip in steps_dip {
            let px = (dip * scale).round().max(8.0);
            let w = self.measure_text(text, weight, px);
            last_px = px;
            last_w = w;
            if w <= available_w {
                return (px, w);
            }
        }
        (last_px, last_w)
    }

    fn resolve_char(&self, weight: FontWeight, ch: char, px: f32) -> (char, f32, f32) {
        if let Some((base, is_sup)) = script_fallback(ch)
            && !self.faces.has_glyph(weight, ch)
        {
            let sub_px = (px * 0.62).max(8.0);
            let lift = if is_sup { px * 0.34 } else { -px * 0.14 };
            return (base, sub_px, lift);
        }
        (ch, px, 0.0)
    }

    fn rasterize(&mut self, weight: FontWeight, ch: char, size_px: f32) -> Option<&CachedGlyph> {
        let px_key = size_px.round().clamp(8.0, 200.0) as u16;
        let key = (weight, ch, px_key);
        if self.glyphs.contains_key(&key) {
            self.glyph_clock = self.glyph_clock.wrapping_add(1);
            let tick = self.glyph_clock;
            if let Some(glyph) = self.glyphs.get_mut(&key) {
                glyph.last_used = tick;
            }
            return self.glyphs.get(&key);
        }
        let font = self.faces.face_for(weight, ch)?;
        let (metrics, mut bitmap) = font.rasterize(ch, f32::from(px_key));
        for b in &mut bitmap {
            *b = self.gamma_lut[usize::from(*b)];
        }
        self.insert_glyph(
            key,
            CachedGlyph {
                metrics,
                bitmap,
                last_used: 0,
            },
        );
        self.glyphs.get(&key)
    }

    fn insert_glyph(&mut self, key: (FontWeight, char, u16), mut glyph: CachedGlyph) {
        self.glyph_clock = self.glyph_clock.wrapping_add(1);
        glyph.last_used = self.glyph_clock;
        let bytes = glyph.bitmap.len();
        if let Some(old) = self.glyphs.insert(key, glyph) {
            self.glyph_bytes = self.glyph_bytes.saturating_sub(old.bitmap.len());
        }
        self.glyph_bytes += bytes;
        while self.glyph_bytes > MAX_GLYPH_BYTES {
            let Some(oldest) = self
                .glyphs
                .iter()
                .min_by_key(|(_, glyph)| glyph.last_used)
                .map(|(key, _)| *key)
            else {
                break;
            };
            let Some(removed) = self.glyphs.remove(&oldest) else {
                break;
            };
            self.glyph_bytes = self.glyph_bytes.saturating_sub(removed.bitmap.len());
        }
    }
}

const fn script_fallback(ch: char) -> Option<(char, bool)> {
    match ch {
        'ˣ' => Some(('x', true)),
        'ʸ' => Some(('y', true)),
        '²' => Some(('2', true)),
        '³' => Some(('3', true)),
        '¹' => Some(('1', true)),
        '⁻' => Some(('-', true)),
        '₀' => Some(('0', false)),
        '₁' => Some(('1', false)),
        '₂' => Some(('2', false)),
        _ => None,
    }
}

fn letter_curve(color: Color) -> Option<&'static [u8; 256]> {
    static ALL: LazyLock<[[u8; 256]; CURVES]> = LazyLock::new(|| {
        std::array::from_fn(|n| {
            let part = (n + 1) as f32 / CURVES as f32 * OF_THE_MACS;
            std::array::from_fn(|kept| {
                let kept = kept as f32 / 255.0;
                let tenth = kept.powf(1.0 / LETTER_GAMMA) * 10.0;
                let at = (tenth as usize).min(9);
                let mac = LIGHT_LETTERS[at]
                    + (LIGHT_LETTERS[at + 1] - LIGHT_LETTERS[at]) * (tenth - at as f32);
                ((kept + (mac - kept) * part) * 255.0 + 0.5) as u8
            })
        })
    });
    let r = f32::from(color.r) / 255.0;
    let g = f32::from(color.g) / 255.0;
    let b = f32::from(color.b) / 255.0;
    let light = r * 0.2126 + g * 0.7152 + b * 0.0722;
    let by = |steps: &[(f32, f32)]| {
        steps
            .windows(2)
            .find(|pair| light <= pair[1].0)
            .map_or(1.0, |pair| {
                let ((from, low), (to, high)) = (pair[0], pair[1]);
                low + (high - low) * ((light - from) / (to - from)).max(0.0)
            })
    };
    let most = r.max(g).max(b);
    let least = r.min(g).min(b);
    let coloured = ((most - least - 0.08) / 0.12).clamp(0.0, 1.0);
    let strength = by(GREYS) * (1.0 - coloured) + by(COLOURS) * coloured;
    let n = (strength * CURVES as f32).round() as usize;
    n.checked_sub(1).map(|n| &ALL[n])
}

#[cfg(test)]
mod tests {
    use super::*;
    use fontdue::Metrics;

    #[test]
    fn glyph_cache_stays_within_byte_budget_while_rasterizing() {
        let mut cache = LazyFontCache::new();
        for px in [200.0_f32, 180.0, 160.0, 140.0, 120.0] {
            for ch in ('A'..='Z').chain('a'..='z').chain('0'..='9') {
                let exists = cache.rasterize(FontWeight::Regular, ch, px).is_some();
                if exists {
                    let cached = cache.glyph_cache_bytes();
                    assert!(
                        cached <= MAX_GLYPH_BYTES,
                        "cache exceeded 2 MiB: {cached} bytes after {ch}@{px}"
                    );
                }
            }
        }
    }

    #[test]
    fn glyph_cache_evicts_least_recently_used_under_byte_budget() {
        let mut cache = LazyFontCache::new();
        let glyph = |byte: u8| CachedGlyph {
            metrics: Metrics::default(),
            bitmap: vec![byte; 200_000],
            last_used: 0,
        };
        let key = |i: u32| {
            (
                FontWeight::Regular,
                char::from_u32(0xE000 + i).unwrap(),
                40u16,
            )
        };

        for i in 0..20 {
            cache.insert_glyph(key(i), glyph(i as u8));
            assert!(cache.glyph_cache_bytes() <= MAX_GLYPH_BYTES);
        }
        assert!(cache.glyphs.len() <= 10);
        assert!(cache.glyphs.contains_key(&key(10)));
        assert!(cache.glyphs.contains_key(&key(19)));
        assert!(!cache.glyphs.contains_key(&key(0)));

        // Refreshing the oldest retained entry must keep it when one more glyph arrives.
        cache.insert_glyph(key(10), glyph(10));
        cache.insert_glyph(key(20), glyph(20));
        assert!(cache.glyphs.contains_key(&key(10)));
        assert!(!cache.glyphs.contains_key(&key(11)));
        assert!(cache.glyphs.contains_key(&key(20)));
        assert!(cache.glyph_cache_bytes() <= MAX_GLYPH_BYTES);
    }

    #[test]
    fn release_idle_resets_glyph_cache_budget() {
        let mut cache = LazyFontCache::new();
        cache.insert_glyph(
            (FontWeight::Regular, 'A', 40u16),
            CachedGlyph {
                metrics: Metrics::default(),
                bitmap: vec![0; 512],
                last_used: 0,
            },
        );
        assert_eq!(cache.glyph_cache_bytes(), 512);
        cache.release_idle();
        assert_eq!(cache.glyph_cache_bytes(), 0);
        assert!(cache.glyphs.is_empty());
    }
}
