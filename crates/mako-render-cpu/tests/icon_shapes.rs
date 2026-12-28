//! Shape checks for the analytic chrome icons: they should keep the legibility and
//! proportions of the marks the apps use, not merely put some ink on screen.

use mako_core::{Color, Point, Rect, Size};
use mako_render_cpu::CpuRenderer;
use mako_ui::{IconKind, PaintCmd, PaintList};

const SIDE: f32 = 40.0;
const ICON: Rect = Rect::new(5.0, 5.0, 30.0, 30.0);

fn render(icon: IconKind, scale: f32) -> (Vec<u32>, usize) {
    let px = (SIDE * scale) as usize;
    let mut pixels = vec![0u32; px * px];
    let list = PaintList {
        size: Size::new(SIDE, SIDE),
        commands: vec![PaintCmd::Icon {
            rect: ICON,
            icon,
            color: Color::WHITE,
        }],
    };
    let dirty = [Rect::new(0.0, 0.0, SIDE, SIDE)];
    CpuRenderer::new().render_into_bgra(
        &mut pixels,
        px as u32,
        px as u32,
        Point::ZERO,
        &list,
        &dirty,
        scale,
    );
    (pixels, px)
}

/// Ink coverage, 0..=1, at the pixel whose top-left corner is `(x, y)`.
fn ink(pixels: &[u32], width: usize, x: usize, y: usize) -> f32 {
    (pixels[y * width + x] >> 24) as f32 / 255.0
}

#[test]
fn sidebar_icon_has_a_rail_with_three_rows_inside_a_rounded_window() {
    // Rendered at 2x in a 40-DIP canvas: the 30-DIP icon's middle is at pixel (40, 40).
    let (pixels, w) = render(IconKind::Sidebar, 2.0);
    // Window frame: a stroke down the left side.
    assert!(ink(&pixels, w, 23, 40) > 0.6, "left window edge");
    // The divider sits a third of the way in; the pane to its right stays empty.
    assert!(ink(&pixels, w, 35, 40) > 0.9, "rail divider");
    assert!(ink(&pixels, w, 46, 40) < 0.05, "main pane stays clear");
    // Three short rows live in the rail, with open gaps between them.
    for y in [33, 37, 41] {
        assert!(ink(&pixels, w, 30, y) > 0.6, "rail row at y={y}");
    }
    for y in [35, 39] {
        assert!(ink(&pixels, w, 30, y) < 0.05, "gap at y={y}");
    }
}
