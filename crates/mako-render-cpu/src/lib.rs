#![forbid(unsafe_code)]

//! Zero-copy in-place SDF premultiplied-BGRA CPU renderer with idle cache release.

mod sdf;
mod text;

use mako_core::{Point, Rect};
use mako_ui::{PaintCmd, PaintList};

use crate::sdf::{
    PixelClip, draw_traffic_light, draw_window_body_shadow, fill_rounded_rect, stroke_rounded_rect,
};
use crate::text::LazyFontCache;

/// Lightweight CPU rasterizer painting directly into a caller-owned premultiplied BGRA buffer.
pub struct CpuRenderer {
    fonts: LazyFontCache,
    staging: Vec<u32>,
}

impl Default for CpuRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl CpuRenderer {
    pub fn new() -> Self {
        Self {
            fonts: LazyFontCache::new(),
            staging: Vec::new(),
        }
    }

    /// True when font bytes or rasterized glyphs are currently held in RAM.
    pub fn has_cached_font_resources(&self) -> bool {
        self.fonts.has_cached_resources()
    }

    /// Releases font bytes, glyph cache, and any optional staging buffer back to the allocator.
    pub fn release_idle_caches(&mut self) {
        self.fonts.release_idle();
        self.staging.clear();
        self.staging.shrink_to_fit();
    }

    /// Renders `list` **directly in-place** into a premultiplied BGRA `pixels` slice (`0xAARRGGBB`),
    /// offsetting logical coordinates by `origin` (for integrated shadow margins) and updating
    /// only `dirty_rects` (in frame-space logical coordinates).
    #[allow(clippy::too_many_arguments)]
    pub fn render_into_bgra(
        &mut self,
        pixels: &mut [u32],
        width_px: u32,
        height_px: u32,
        origin: Point,
        list: &PaintList,
        dirty_rects: &[Rect],
        scale: f32,
    ) {
        let scale = scale.max(1.0);
        let stride = width_px as usize;
        if pixels.len() < stride * (height_px as usize) || dirty_rects.is_empty() {
            return;
        }

        for dirty in dirty_rects {
            let scaled_dirty = scale_rect(*dirty, Point::ZERO, scale);
            let clip = PixelClip::from_rect(scaled_dirty, width_px, height_px);
            if clip.is_empty() {
                continue;
            }
            for cmd in &list.commands {
                draw_cmd(pixels, stride, clip, origin, cmd, scale, &mut self.fonts);
            }
        }
    }

    /// Renders into an internal packed-XRGB buffer (used by the Linux `softbuffer` backend).
    pub fn render_xrgb(
        &mut self,
        list: &PaintList,
        dirty_rects: &[Rect],
        scale: f32,
    ) -> (u32, u32, &[u32]) {
        let scale = scale.max(1.0);
        let w = (list.size.width * scale).round().max(1.0) as u32;
        let h = (list.size.height * scale).round().max(1.0) as u32;
        let needed = (w as usize) * (h as usize);
        let resized = self.staging.len() != needed;
        if resized {
            self.staging.resize(needed, 0);
        }
        let dirty = if resized {
            vec![Rect::new(0.0, 0.0, list.size.width, list.size.height)]
        } else {
            dirty_rects.to_vec()
        };
        let mut buf = std::mem::take(&mut self.staging);
        self.render_into_bgra(&mut buf, w, h, Point::ZERO, list, &dirty, scale);
        self.staging = buf;
        (w, h, &self.staging)
    }
}

fn draw_cmd(
    pixels: &mut [u32],
    stride: usize,
    clip: PixelClip,
    origin: Point,
    cmd: &PaintCmd,
    scale: f32,
    fonts: &mut LazyFontCache,
) {
    match cmd {
        PaintCmd::WindowBodyShadow {
            body,
            radius,
            body_color,
            spec_top,
            spec_bottom,
            active,
            dark,
        } => {
            let r = scale_rect(*body, origin, scale);
            draw_window_body_shadow(
                pixels,
                stride,
                clip,
                r,
                *radius * scale,
                *body_color,
                *spec_top,
                *spec_bottom,
                scale,
                *active,
                *dark,
            );
        }
        PaintCmd::TrafficLight {
            rect,
            color,
            border,
            glyph,
        } => {
            let r = scale_rect(*rect, origin, scale);
            draw_traffic_light(pixels, stride, clip, r, *color, *border, *glyph, scale);
        }
        PaintCmd::FillRoundedRect {
            rect,
            radius,
            color,
        } => {
            let r = scale_rect(*rect, origin, scale);
            fill_rounded_rect(pixels, stride, clip, r, *radius * scale, *color, *color);
        }
        PaintCmd::LinearGradientRoundedRect {
            rect,
            radius,
            top,
            bottom,
        } => {
            let r = scale_rect(*rect, origin, scale);
            fill_rounded_rect(pixels, stride, clip, r, *radius * scale, *top, *bottom);
        }
        PaintCmd::StrokeRoundedRect {
            rect,
            radius,
            width,
            color,
        } => {
            let r = scale_rect(*rect, origin, scale);
            stroke_rounded_rect(
                pixels,
                stride,
                clip,
                r,
                *radius * scale,
                *width * scale,
                *color,
            );
        }
        PaintCmd::Text {
            rect,
            text,
            font_size,
            color,
            align,
        } => {
            let r = scale_rect(*rect, origin, scale);
            fonts.draw_text_bgra(
                pixels,
                stride,
                clip,
                r,
                text,
                *font_size * scale,
                *color,
                *align,
            );
        }
        PaintCmd::PushClip(_) | PaintCmd::PopClip => {}
    }
}

#[inline]
fn scale_rect(r: Rect, origin: Point, scale: f32) -> Rect {
    Rect::new(
        (r.x + origin.x) * scale,
        (r.y + origin.y) * scale,
        r.width * scale,
        r.height * scale,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use mako_core::{Color, Size};

    #[test]
    fn renders_rounded_rect_into_bgra_buffer() {
        let mut renderer = CpuRenderer::new();
        let list = PaintList {
            size: Size::new(64.0, 64.0),
            commands: vec![PaintCmd::FillRoundedRect {
                rect: Rect::new(0.0, 0.0, 64.0, 64.0),
                radius: 8.0,
                color: Color::rgb(12, 34, 56),
            }],
        };
        let (w, h, pixels) = renderer.render_xrgb(&list, &[Rect::new(0.0, 0.0, 64.0, 64.0)], 1.0);
        assert_eq!((w, h), (64, 64));
        assert_eq!(
            pixels[32 * 64 + 32],
            0xFF00_0000 | (12 << 16) | (34 << 8) | 56
        );
    }
}
