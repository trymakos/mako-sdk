#![forbid(unsafe_code)]

//! Zero-copy in-place continuous-squircle, Liquid Glass, and `MakoiPanema` CPU renderer.

mod icons;
mod sdf;
mod text;
mod typeface;

use mako_core::{Point, QualityTier, Rect};
use mako_glass::{
    GlassProfile, GlassScratch, PixelClip, TrafficLightSpec, draw_liquid_glass_orb,
    render_glass_panel, render_toolbar_glass,
};
use mako_ui::{FontWeight, PaintCmd, PaintList};

use crate::icons::draw_icon;
use crate::sdf::{
    BodyClip, draw_overlay_scrollbar, draw_window_body_shadow, fill_rounded_rect,
    paint_outer_shadow_only, stroke_rounded_rect,
};
use crate::text::LazyFontCache;

/// Lightweight CPU rasterizer painting directly into a caller-owned premultiplied BGRA buffer.
pub struct CpuRenderer {
    fonts: LazyFontCache,
    glass: GlassScratch,
    quality: QualityTier,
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
            glass: GlassScratch::new(),
            quality: QualityTier::Balanced,
            staging: Vec::new(),
        }
    }

    pub fn set_quality(&mut self, quality: QualityTier) {
        self.quality = quality;
    }

    /// True when rasterized glyph bitmaps or glass scratch buffers are currently held in RAM.
    pub fn has_cached_font_resources(&self) -> bool {
        self.fonts.has_cached_resources() || self.glass.allocated_elements() > 0
    }

    /// Number of glyphs loaded in the fast `MakoiPanema` `mkcm` Regular subset.
    pub fn regular_subset_glyph_count(&self) -> usize {
        self.fonts.regular_subset_glyph_count()
    }

    /// Measures `text` width in pixels using embedded `MakoiPanema` (used for tabular-digit tests).
    pub fn measure_text_px(&mut self, text: &str, weight: FontWeight, size_px: f32) -> f32 {
        self.fonts.measure_text(text, weight, size_px)
    }

    /// True when `ch` resolves to a real glyph in `MakoiPanema` or script fallback.
    pub fn resolved_glyph_exists(&self, ch: char) -> bool {
        self.fonts.resolved_glyph_exists(ch)
    }

    /// Releases rasterized glyph bitmaps, glass scratch buffers, and staging back to the allocator.
    pub fn release_idle_caches(&mut self) {
        self.fonts.release_idle();
        self.glass.release_idle();
        self.staging.clear();
        self.staging.shrink_to_fit();
    }

    /// Paints soft macOS drop shadow strictly outside a floating popup's rounded body while
    /// keeping the captured desktop backdrop inside the body untouched for optical Liquid Glass.
    #[allow(clippy::too_many_arguments)]
    pub fn paint_popup_outer_shadow(
        &self,
        pixels: &mut [u32],
        width_px: u32,
        height_px: u32,
        origin: Point,
        body_dip: Rect,
        radius_dip: f32,
        scale: f32,
        dark: bool,
    ) {
        let scale = scale.max(1.0);
        let clip = PixelClip::from_size(width_px, height_px);
        let body = scale_rect(body_dip, origin, scale);
        paint_outer_shadow_only(
            pixels,
            width_px as usize,
            clip,
            body,
            radius_dip * scale,
            scale,
            dark,
        );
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
        self.render_internal(
            pixels,
            width_px,
            height_px,
            origin,
            list,
            dirty_rects,
            scale,
            false,
        );
    }

    /// Renders into an internal opaque packed-XRGB buffer (used by the Linux `softbuffer` backend).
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
        self.render_internal(&mut buf, w, h, Point::ZERO, list, &dirty, scale, true);
        self.staging = buf;
        (w, h, &self.staging)
    }

    #[allow(clippy::too_many_arguments)]
    fn render_internal(
        &mut self,
        pixels: &mut [u32],
        width_px: u32,
        height_px: u32,
        origin: Point,
        list: &PaintList,
        dirty_rects: &[Rect],
        scale: f32,
        opaque_surface: bool,
    ) {
        let scale = scale.max(1.0);
        let stride = width_px as usize;
        if pixels.len() < stride * (height_px as usize) || dirty_rects.is_empty() {
            return;
        }

        for dirty in dirty_rects {
            let scaled_dirty = scale_rect(*dirty, Point::ZERO, scale);
            let base_clip = PixelClip::from_rect(scaled_dirty, width_px, height_px);
            if base_clip.is_empty() {
                continue;
            }
            let mut clip_stack = vec![base_clip];
            let mut body_clip: Option<BodyClip> = None;

            for cmd in &list.commands {
                match cmd {
                    PaintCmd::PushClip(rect) => {
                        let r = scale_rect(*rect, origin, scale);
                        let cur = *clip_stack.last().unwrap_or(&base_clip);
                        clip_stack.push(cur.intersect(r));
                    }
                    PaintCmd::PopClip => {
                        if clip_stack.len() > 1 {
                            clip_stack.pop();
                        }
                    }
                    _ => {
                        let cur_clip = *clip_stack.last().unwrap_or(&base_clip);
                        if cur_clip.is_empty() {
                            continue;
                        }
                        draw_cmd(
                            pixels,
                            width_px,
                            height_px,
                            cur_clip,
                            &mut body_clip,
                            origin,
                            cmd,
                            scale,
                            opaque_surface,
                            self.quality,
                            &mut self.fonts,
                            &mut self.glass,
                        );
                    }
                }
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_cmd(
    pixels: &mut [u32],
    width_px: u32,
    height_px: u32,
    clip: PixelClip,
    body_clip: &mut Option<BodyClip>,
    origin: Point,
    cmd: &PaintCmd,
    scale: f32,
    opaque_surface: bool,
    quality: QualityTier,
    fonts: &mut LazyFontCache,
    glass: &mut GlassScratch,
) {
    let stride = width_px as usize;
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
            let rad = *radius * scale;
            draw_window_body_shadow(
                pixels,
                stride,
                clip,
                r,
                rad,
                *body_color,
                *spec_top,
                *spec_bottom,
                scale,
                *active,
                *dark,
                opaque_surface,
            );
            *body_clip = (!opaque_surface && rad > 0.01).then_some(BodyClip {
                rect: r,
                radius: rad,
            });
        }
        PaintCmd::GlassPanel {
            rect,
            radius,
            tint,
            spec_top,
            spec_bottom,
            profile,
            ..
        } => {
            let r = scale_rect(*rect, origin, scale);
            let rad = *radius * scale;
            render_glass_panel(
                pixels,
                width_px,
                height_px,
                clip,
                r,
                rad,
                scale,
                quality,
                *profile,
                *tint,
                *spec_top,
                *spec_bottom,
                glass,
            );
        }
        PaintCmd::ToolbarGlass {
            rect,
            radius,
            tokens,
            hovered,
            pressed,
            disabled,
        } => {
            let r = scale_rect(*rect, origin, scale);
            render_toolbar_glass(
                pixels,
                width_px,
                height_px,
                clip,
                r,
                *radius * scale,
                scale,
                quality,
                GlassProfile::default(),
                *tokens,
                *hovered,
                *pressed,
                *disabled,
                glass,
            );
        }
        PaintCmd::TrafficLight {
            rect,
            kind,
            active_window,
            show_glyph,
            pressed,
            disabled,
            dark,
        } => {
            let r = scale_rect(*rect, origin, scale);
            draw_liquid_glass_orb(
                pixels,
                stride,
                clip,
                r,
                scale,
                TrafficLightSpec {
                    kind: *kind,
                    active_window: *active_window,
                    show_glyph: *show_glyph,
                    pressed: *pressed,
                    disabled: *disabled,
                    dark_surface: *dark,
                },
            );
        }
        PaintCmd::OverlayScrollbar {
            viewport,
            scroll,
            max_scroll,
            color,
        } => {
            let vp = scale_rect(*viewport, origin, scale);
            draw_overlay_scrollbar(
                pixels,
                stride,
                clip,
                vp,
                *scroll * scale,
                *max_scroll * scale,
                *color,
                scale,
            );
        }
        PaintCmd::FillRoundedRect {
            rect,
            radius,
            color,
        } => {
            let r = scale_rect(*rect, origin, scale);
            fill_rounded_rect(
                pixels,
                stride,
                clip,
                *body_clip,
                r,
                *radius * scale,
                *color,
                *color,
            );
        }
        PaintCmd::LinearGradientRoundedRect {
            rect,
            radius,
            top,
            bottom,
        } => {
            let r = scale_rect(*rect, origin, scale);
            fill_rounded_rect(
                pixels,
                stride,
                clip,
                *body_clip,
                r,
                *radius * scale,
                *top,
                *bottom,
            );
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
                *body_clip,
                r,
                *radius * scale,
                *width * scale,
                *color,
            );
        }
        PaintCmd::Icon { rect, icon, color } => {
            let r = scale_rect(*rect, origin, scale);
            draw_icon(pixels, stride, clip, r, *icon, *color, scale);
        }
        PaintCmd::Text {
            rect,
            text,
            font_size,
            weight,
            color,
            align,
            fade_left,
            fade_bg,
            ellipsis,
            quantized_sizes,
        } => {
            let r = scale_rect(*rect, origin, scale);
            fonts.draw_text_bgra(
                pixels,
                stride,
                clip,
                r,
                text,
                *font_size * scale,
                *weight,
                *color,
                *align,
                *fade_left * scale,
                *fade_bg,
                *ellipsis,
                *quantized_sizes,
                scale,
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
