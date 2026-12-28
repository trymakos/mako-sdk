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

/// Lazy UI + symbol fallback font rasterizer that drops all font bytes and glyphs when idle.
pub(crate) struct LazyFontCache {
    primary: Option<Font>,
    fallback: Option<Font>,
    attempted_primary: bool,
    attempted_fallback: bool,
    glyphs: HashMap<(char, u16), CachedGlyph>,
}

impl LazyFontCache {
    pub(crate) fn new() -> Self {
        Self {
            primary: None,
            fallback: None,
            attempted_primary: false,
            attempted_fallback: false,
            glyphs: HashMap::new(),
        }
    }

    pub(crate) fn has_cached_resources(&self) -> bool {
        self.primary.is_some() || self.fallback.is_some() || !self.glyphs.is_empty()
    }

    pub(crate) fn resolved_glyph_exists(&mut self, ch: char) -> bool {
        self.ensure_primary_loaded();
        if self
            .primary
            .as_ref()
            .is_some_and(|f| f.lookup_glyph_index(ch) != 0)
        {
            return true;
        }
        self.ensure_fallback_loaded();
        self.fallback
            .as_ref()
            .is_some_and(|f| f.lookup_glyph_index(ch) != 0)
    }

    /// Releases primary + fallback font bytes and all cached glyphs back to the allocator.
    pub(crate) fn release_idle(&mut self) {
        self.primary = None;
        self.fallback = None;
        self.attempted_primary = false;
        self.attempted_fallback = false;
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
            if let Some(glyph) = self.rasterize(ch, px) {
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
            let Some(glyph) = self.rasterize(ch, effective_px) else {
                pen_x += effective_px * 0.55;
                continue;
            };
            let gx0 = (pen_x + glyph.metrics.xmin as f32).round() as i32;
            let gy0 = (baseline_y - glyph.metrics.height as f32 - glyph.metrics.ymin as f32).round()
                as i32;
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
            let primary_has = self
                .primary
                .as_ref()
                .is_some_and(|f| f.lookup_glyph_index(ch) != 0);
            if !primary_has {
                self.ensure_fallback_loaded();
            }
            let font = if primary_has {
                self.primary.as_ref()?
            } else if let Some(fb) = self
                .fallback
                .as_ref()
                .filter(|f| f.lookup_glyph_index(ch) != 0)
            {
                fb
            } else {
                self.primary.as_ref()?
            };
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
        self.primary = load_first_font(candidates);
    }

    fn ensure_fallback_loaded(&mut self) {
        if self.attempted_fallback {
            return;
        }
        self.attempted_fallback = true;
        let candidates: &[&str] = if cfg!(windows) {
            &[
                r"C:\Windows\Fonts\seguisym.ttf",
                r"C:\Windows\Fonts\cambria.ttc",
            ]
        } else {
            &[
                "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
                "/usr/share/fonts/truetype/noto/NotoSansSymbols2-Regular.ttf",
                "/usr/share/fonts/noto/NotoSansSymbols2-Regular.ttf",
            ]
        };
        self.fallback = load_first_font(candidates);
    }
}

fn load_first_font(candidates: &[&str]) -> Option<Font> {
    for path in candidates {
        if Path::new(path).exists()
            && let Ok(bytes) = std::fs::read(path)
            && let Ok(font) = Font::from_bytes(bytes, FontSettings::default())
        {
            return Some(font);
        }
    }
    None
}
