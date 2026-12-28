use std::collections::HashMap;
use std::path::Path;

use fontdue::{Font, FontSettings, Metrics};
use mako_core::{Color, Rect};
use mako_ui::TextAlign;

use crate::sdf::{PixelClip, blend_premul_over};

const MAX_CACHED_GLYPHS: usize = 384;

pub(crate) struct CachedGlyph {
    pub metrics: Metrics,
    pub bitmap: Vec<u8>,
}

/// Lazy single-font rasterizer with zero-RAM vector symbol fallback (`⌫`, `≡`, superscripts)
/// and full idle release back to 0 bytes.
pub(crate) struct LazyFontCache {
    primary: Option<Font>,
    attempted_primary: bool,
    glyphs: HashMap<(char, u16), CachedGlyph>,
}

impl LazyFontCache {
    pub(crate) fn new() -> Self {
        Self {
            primary: None,
            attempted_primary: false,
            glyphs: HashMap::new(),
        }
    }

    pub(crate) fn has_cached_resources(&self) -> bool {
        self.primary.is_some() || !self.glyphs.is_empty()
    }

    pub(crate) fn resolved_glyph_exists(&mut self, ch: char) -> bool {
        if is_vector_symbol(ch) || superscript_base(ch).is_some() {
            return true;
        }
        self.ensure_primary_loaded();
        self.primary
            .as_ref()
            .is_some_and(|f| f.lookup_glyph_index(ch) != 0)
    }

    /// Releases font bytes and all cached glyphs back to the allocator for < 1 MB idle RAM.
    pub(crate) fn release_idle(&mut self) {
        self.primary = None;
        self.attempted_primary = false;
        self.glyphs.clear();
        self.glyphs.shrink_to_fit();
    }

    pub(crate) fn measure_text(&mut self, text: &str, size_px: f32) -> (f32, f32) {
        self.ensure_primary_loaded();
        let px = size_px.max(8.0);
        if self.primary.is_none() {
            return (text.chars().count() as f32 * px * 0.55, px);
        }
        let mut width = 0.0_f32;
        for ch in text.chars() {
            if is_vector_symbol(ch) {
                width += px * 0.85;
            } else if let Some(base) = superscript_base(ch) {
                let sup_px = (px * 0.65).max(8.0);
                width += self
                    .rasterize(base, sup_px)
                    .map_or(sup_px * 0.55, |g| g.metrics.advance_width);
            } else if let Some(glyph) = self.rasterize(ch, px) {
                width += glyph.metrics.advance_width;
            }
        }
        (width, px)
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
        color: Color,
        align: TextAlign,
    ) {
        if text.is_empty() || color.a == 0 {
            return;
        }
        let sub = clip.intersect(rect);
        if sub.is_empty() {
            return;
        }

        let mut effective_px = size_px.max(8.0);
        let (mut text_w, _) = self.measure_text(text, effective_px);
        if text_w > rect.width && rect.width > 16.0 && effective_px > 16.0 {
            let ratio = (rect.width / text_w).clamp(0.45, 1.0);
            effective_px = (effective_px * ratio).floor().max(14.0);
            text_w = self.measure_text(text, effective_px).0;
        }

        let start_x = match align {
            TextAlign::Left => rect.x,
            TextAlign::Center => rect.x + (rect.width - text_w) * 0.5,
            TextAlign::Right => rect.right() - text_w,
        };
        let baseline_y = rect.y + (rect.height + effective_px * 0.72) * 0.5;

        let mut pen_x = start_x;
        for ch in text.chars() {
            if is_vector_symbol(ch) {
                let adv = effective_px * 0.85;
                let sym_rect = Rect::new(
                    pen_x,
                    rect.y + (rect.height - effective_px) * 0.5,
                    adv,
                    effective_px,
                );
                draw_vector_symbol(pixels, stride, sub, sym_rect, ch, color);
                pen_x += adv;
                continue;
            }
            let (draw_ch, draw_px, y_lift) = match superscript_base(ch) {
                Some(base) => (base, (effective_px * 0.65).max(8.0), effective_px * 0.34),
                None => (ch, effective_px, 0.0),
            };
            let Some(glyph) = self.rasterize(draw_ch, draw_px) else {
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
                    let cov = glyph.bitmap[row * gw + col];
                    if cov == 0 {
                        continue;
                    }
                    let idx = row_off + px as usize;
                    pixels[idx] = blend_premul_over(pixels[idx], color, f32::from(cov) / 255.0);
                }
            }
            pen_x += glyph.metrics.advance_width;
        }
    }

    fn rasterize(&mut self, ch: char, size_px: f32) -> Option<&CachedGlyph> {
        self.ensure_primary_loaded();
        let px_key = size_px.round().clamp(8.0, 200.0) as u16;
        let key = (ch, px_key);
        if !self.glyphs.contains_key(&key) {
            if self.glyphs.len() >= MAX_CACHED_GLYPHS {
                self.glyphs.clear();
            }
            let font = self.primary.as_ref()?;
            let (metrics, bitmap) = font.rasterize(ch, f32::from(px_key));
            self.glyphs.insert(key, CachedGlyph { metrics, bitmap });
        }
        self.glyphs.get(&key)
    }

    fn ensure_primary_loaded(&mut self) {
        if self.attempted_primary {
            return;
        }
        self.attempted_primary = true;
        let candidates: &[&str] = if cfg!(windows) {
            &[
                r"C:\Windows\Fonts\segoeui.ttf",
                r"C:\Windows\Fonts\arial.ttf",
                r"C:\Windows\Fonts\calibri.ttf",
            ]
        } else {
            &[
                "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
                "/usr/share/fonts/TTF/DejaVuSans.ttf",
                "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
                "/usr/share/fonts/noto/NotoSans-Regular.ttf",
            ]
        };
        for path in candidates {
            if Path::new(path).exists()
                && let Ok(bytes) = std::fs::read(path)
                && let Ok(font) = Font::from_bytes(bytes, FontSettings::default())
            {
                self.primary = Some(font);
                return;
            }
        }
    }
}

const fn is_vector_symbol(ch: char) -> bool {
    matches!(ch, '⌫' | '≡')
}

const fn superscript_base(ch: char) -> Option<char> {
    match ch {
        'ˣ' => Some('x'),
        'ʸ' => Some('y'),
        _ => None,
    }
}

fn draw_vector_symbol(
    pixels: &mut [u32],
    stride: usize,
    clip: PixelClip,
    rect: Rect,
    ch: char,
    color: Color,
) {
    let sub = clip.intersect(rect.expand(1.0));
    if sub.is_empty() {
        return;
    }
    let stroke = (rect.height * 0.085).max(1.1);
    let half = stroke * 0.5;
    let x0 = rect.x + rect.width * 0.12;
    let x1 = rect.x + rect.width * 0.88;
    let cy = rect.y + rect.height * 0.50;

    for y in sub.y0..sub.y1 {
        let py = y as f32 + 0.5;
        let row = y as usize * stride;
        for x in sub.x0..sub.x1 {
            let px = x as f32 + 0.5;
            let d =
                match ch {
                    '≡' => {
                        let dy = rect.height * 0.23;
                        let d1 = seg(px, py, x0, cy - dy, x1, cy - dy);
                        let d2 = seg(px, py, x0, cy, x1, cy);
                        let d3 = seg(px, py, x0, cy + dy, x1, cy + dy);
                        d1.min(d2).min(d3) - half
                    }
                    '⌫' => {
                        let tip_x = rect.x + rect.width * 0.10;
                        let mid_x = rect.x + rect.width * 0.34;
                        let right_x = rect.x + rect.width * 0.90;
                        let top_y = rect.y + rect.height * 0.24;
                        let bot_y = rect.y + rect.height * 0.76;
                        let outline = seg(px, py, tip_x, cy, mid_x, top_y)
                            .min(seg(px, py, mid_x, top_y, right_x, top_y))
                            .min(seg(px, py, right_x, top_y, right_x, bot_y))
                            .min(seg(px, py, right_x, bot_y, mid_x, bot_y))
                            .min(seg(px, py, mid_x, bot_y, tip_x, cy));
                        let cx_x = rect.x + rect.width * 0.60;
                        let arm = rect.height * 0.14;
                        let cross = seg(px, py, cx_x - arm, cy - arm, cx_x + arm, cy + arm)
                            .min(seg(px, py, cx_x - arm, cy + arm, cx_x + arm, cy - arm));
                        outline.min(cross) - half
                    }
                    _ => 10.0,
                };
            if d < 0.5 {
                let idx = row + x as usize;
                pixels[idx] = blend_premul_over(pixels[idx], color, (0.5 - d).clamp(0.0, 1.0));
            }
        }
    }
}

#[inline]
fn seg(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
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
