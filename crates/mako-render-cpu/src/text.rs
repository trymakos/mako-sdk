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

/// Lazy single-font rasterizer that can drop all font bytes and glyph bitmaps when idle.
pub(crate) struct LazyFontCache {
    font: Option<Font>,
    attempted_load: bool,
    glyphs: HashMap<(char, u16), CachedGlyph>,
}

impl LazyFontCache {
    pub(crate) fn new() -> Self {
        Self {
            font: None,
            attempted_load: false,
            glyphs: HashMap::new(),
        }
    }

    pub(crate) fn has_cached_resources(&self) -> bool {
        self.font.is_some() || !self.glyphs.is_empty()
    }

    /// Releases both parsed font bytes and all cached glyphs back to the allocator for < 1 MB idle RAM.
    pub(crate) fn release_idle(&mut self) {
        self.font = None;
        self.attempted_load = false;
        self.glyphs.clear();
        self.glyphs.shrink_to_fit();
    }

    pub(crate) fn measure_text(&mut self, text: &str, size_px: f32) -> (f32, f32) {
        self.ensure_loaded();
        let px = size_px.max(8.0);
        if self.font.is_none() {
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

        // Auto-shrink large display labels slightly when text exceeds available width.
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
        self.ensure_loaded();
        let px_key = size_px.round().clamp(8.0, 200.0) as u16;
        let key = (ch, px_key);
        if !self.glyphs.contains_key(&key) {
            if self.glyphs.len() >= MAX_CACHED_GLYPHS {
                self.glyphs.clear();
            }
            let font = self.font.as_ref()?;
            let (metrics, bitmap) = font.rasterize(ch, f32::from(px_key));
            self.glyphs.insert(key, CachedGlyph { metrics, bitmap });
        }
        self.glyphs.get(&key)
    }

    fn ensure_loaded(&mut self) {
        if self.attempted_load {
            return;
        }
        self.attempted_load = true;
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
                self.font = Some(font);
                return;
            }
        }
    }
}
