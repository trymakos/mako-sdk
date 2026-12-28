//! Crisp analytic SDF icons calibrated verbatim to Mako's chrome and math glyphs.

use mako_core::{Color, Rect};
use mako_glass::{PixelClip, rounded_rect_sdf};
use mako_ui::IconKind;

use crate::sdf::blend_premul_over;

/// Draws an analytic vector icon centered inside `rect` (physical pixels) at DPI `scale`.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_icon(
    pixels: &mut [u32],
    stride: usize,
    clip: PixelClip,
    rect: Rect,
    icon: IconKind,
    color: Color,
    scale: f32,
) {
    if color.a == 0 {
        return;
    }
    let cx = rect.x + rect.width * 0.5;
    let cy = rect.y + rect.height * 0.5;
    match icon {
        IconKind::Sidebar => draw_sidebar(pixels, stride, clip, cx, cy, scale, color),
        IconKind::CalculatorMode => draw_mode(pixels, stride, clip, cx, cy, scale, color),
        IconKind::Trash => draw_trash(pixels, stride, clip, cx, cy, scale, color),
        IconKind::Backspace => draw_backspace(pixels, stride, clip, cx, cy, scale, color),
        IconKind::PlusMinus => draw_plus_minus(pixels, stride, clip, cx, cy, scale, color),
        IconKind::Divide => draw_divide(pixels, stride, clip, cx, cy, scale, color),
        IconKind::Multiply => draw_multiply(pixels, stride, clip, cx, cy, scale, color),
        IconKind::Minus => draw_minus(pixels, stride, clip, cx, cy, scale, color),
        IconKind::Plus => draw_plus(pixels, stride, clip, cx, cy, scale, color),
        IconKind::Equals => draw_equals(pixels, stride, clip, cx, cy, scale, color),
        IconKind::Checkmark => draw_checkmark(pixels, stride, clip, cx, cy, scale, color),
    }
}

fn fill_sdf<F: Fn(f32, f32) -> f32>(
    pixels: &mut [u32],
    stride: usize,
    clip: PixelClip,
    bounds: Rect,
    color: Color,
    sdf: F,
) {
    let sub = clip.intersect(bounds.expand(1.5));
    if sub.is_empty() {
        return;
    }
    for y in sub.y0..sub.y1 {
        let py = y as f32 + 0.5;
        let row = y as usize * stride;
        for x in sub.x0..sub.x1 {
            let d = sdf(x as f32 + 0.5, py);
            if d < 0.5 {
                let idx = row + x as usize;
                pixels[idx] = blend_premul_over(pixels[idx], color, (0.5 - d).clamp(0.0, 1.0));
            }
        }
    }
}

#[inline]
fn seg_dist(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let pax = px - ax;
    let pay = py - ay;
    let bax = bx - ax;
    let bay = by - ay;
    let denom = bax * bax + bay * bay;
    let h = if denom > 1e-6 {
        ((pax * bax + pay * bay) / denom).clamp(0.0, 1.0)
    } else {
        0.0
    };
    ((pax - bax * h).powi(2) + (pay - bay * h).powi(2)).sqrt()
}

fn draw_plus(
    pixels: &mut [u32],
    stride: usize,
    clip: PixelClip,
    cx: f32,
    cy: f32,
    s: f32,
    color: Color,
) {
    let half = 6.5 * s;
    let t = (1.0 * s).max(0.9);
    let b = Rect::new(
        cx - half - 2.0,
        cy - half - 2.0,
        (half + 2.0) * 2.0,
        (half + 2.0) * 2.0,
    );
    fill_sdf(pixels, stride, clip, b, color, |x, y| {
        seg_dist(x, y, cx - half, cy, cx + half, cy).min(seg_dist(
            x,
            y,
            cx,
            cy - half,
            cx,
            cy + half,
        )) - t
    });
}

fn draw_minus(
    pixels: &mut [u32],
    stride: usize,
    clip: PixelClip,
    cx: f32,
    cy: f32,
    s: f32,
    color: Color,
) {
    let half = 6.5 * s;
    let t = (1.0 * s).max(0.9);
    let b = Rect::new(
        cx - half - 2.0,
        cy - t - 2.0,
        (half + 2.0) * 2.0,
        (t + 2.0) * 2.0,
    );
    fill_sdf(pixels, stride, clip, b, color, |x, y| {
        seg_dist(x, y, cx - half, cy, cx + half, cy) - t
    });
}

fn draw_multiply(
    pixels: &mut [u32],
    stride: usize,
    clip: PixelClip,
    cx: f32,
    cy: f32,
    s: f32,
    color: Color,
) {
    let half = 5.0 * s;
    let t = (1.0 * s).max(0.9);
    let b = Rect::new(
        cx - half - 2.0,
        cy - half - 2.0,
        (half + 2.0) * 2.0,
        (half + 2.0) * 2.0,
    );
    fill_sdf(pixels, stride, clip, b, color, |x, y| {
        seg_dist(x, y, cx - half, cy - half, cx + half, cy + half).min(seg_dist(
            x,
            y,
            cx + half,
            cy - half,
            cx - half,
            cy + half,
        )) - t
    });
}

fn draw_divide(
    pixels: &mut [u32],
    stride: usize,
    clip: PixelClip,
    cx: f32,
    cy: f32,
    s: f32,
    color: Color,
) {
    let half = 6.5 * s;
    let t = (1.0 * s).max(0.9);
    let dot_off = 4.6 * s;
    let dot_r = 1.45 * s;
    let b = Rect::new(
        cx - half - 2.0,
        cy - dot_off - dot_r - 2.0,
        (half + 2.0) * 2.0,
        (dot_off + dot_r + 2.0) * 2.0,
    );
    fill_sdf(pixels, stride, clip, b, color, |x, y| {
        let bar = seg_dist(x, y, cx - half, cy, cx + half, cy) - t;
        let top = ((x - cx).powi(2) + (y - (cy - dot_off)).powi(2)).sqrt() - dot_r;
        let bot = ((x - cx).powi(2) + (y - (cy + dot_off)).powi(2)).sqrt() - dot_r;
        bar.min(top).min(bot)
    });
}

fn draw_equals(
    pixels: &mut [u32],
    stride: usize,
    clip: PixelClip,
    cx: f32,
    cy: f32,
    s: f32,
    color: Color,
) {
    let half = 6.2 * s;
    let gap = 2.8 * s;
    let t = (1.0 * s).max(0.9);
    let b = Rect::new(
        cx - half - 2.0,
        cy - gap - t - 2.0,
        (half + 2.0) * 2.0,
        (gap + t + 2.0) * 2.0,
    );
    fill_sdf(pixels, stride, clip, b, color, |x, y| {
        seg_dist(x, y, cx - half, cy - gap, cx + half, cy - gap).min(seg_dist(
            x,
            y,
            cx - half,
            cy + gap,
            cx + half,
            cy + gap,
        )) - t
    });
}

fn draw_plus_minus(
    pixels: &mut [u32],
    stride: usize,
    clip: PixelClip,
    cx: f32,
    cy: f32,
    s: f32,
    color: Color,
) {
    let t = (0.85 * s).max(0.75);
    let b = Rect::new(cx - 8.5 * s, cy - 8.5 * s, 17.0 * s, 17.0 * s);
    fill_sdf(pixels, stride, clip, b, color, |x, y| {
        let slash = seg_dist(x, y, cx - 4.6 * s, cy + 5.2 * s, cx + 4.6 * s, cy - 5.2 * s);
        let p_h = seg_dist(x, y, cx - 6.8 * s, cy - 3.6 * s, cx - 1.8 * s, cy - 3.6 * s);
        let p_v = seg_dist(x, y, cx - 4.3 * s, cy - 6.1 * s, cx - 4.3 * s, cy - 1.1 * s);
        let minus = seg_dist(x, y, cx + 1.8 * s, cy + 3.6 * s, cx + 6.8 * s, cy + 3.6 * s);
        slash.min(p_h).min(p_v).min(minus) - t
    });
}

fn draw_backspace(
    pixels: &mut [u32],
    stride: usize,
    clip: PixelClip,
    cx: f32,
    cy: f32,
    s: f32,
    color: Color,
) {
    let t = (0.85 * s).max(0.75);
    let b = Rect::new(cx - 11.0 * s, cy - 8.5 * s, 22.0 * s, 17.0 * s);
    fill_sdf(pixels, stride, clip, b, color, |x, y| {
        let tip_x = cx - 8.2 * s;
        let l_x = cx - 3.5 * s;
        let r_x = cx + 8.0 * s;
        let top = cy - 5.8 * s;
        let bot = cy + 5.8 * s;
        let outline = seg_dist(x, y, tip_x, cy, l_x, top)
            .min(seg_dist(x, y, l_x, top, r_x, top))
            .min(seg_dist(x, y, r_x, top, r_x, bot))
            .min(seg_dist(x, y, r_x, bot, l_x, bot))
            .min(seg_dist(x, y, l_x, bot, tip_x, cy));
        let x1 = seg_dist(x, y, cx - 0.5 * s, cy - 2.3 * s, cx + 4.3 * s, cy + 2.3 * s);
        let x2 = seg_dist(x, y, cx + 4.3 * s, cy - 2.3 * s, cx - 0.5 * s, cy + 2.3 * s);
        outline.min(x1).min(x2) - t
    });
}

/// The sidebar mark measured for Safari 26 and used by Sonari's toolbar: a rounded window split
/// by a rail that holds three rows, with the pane to the right left open.
fn draw_sidebar(
    pixels: &mut [u32],
    stride: usize,
    clip: PixelClip,
    cx: f32,
    cy: f32,
    s: f32,
    color: Color,
) {
    // Sonari draws the mark in a 36-DIP room; the calculator's header buttons are 30, so the
    // geometry is scaled down together, keeping the stroke weight of the other icons.
    const MARK_SCALE: f32 = 0.9;
    let t = 0.70 * s;
    let frame = Rect::new(
        cx - 8.955 * MARK_SCALE * s,
        cy - 6.85 * MARK_SCALE * s,
        17.91 * MARK_SCALE * s,
        13.70 * MARK_SCALE * s,
    );
    let radius = 2.52 * MARK_SCALE * s;
    let rail_x = cx - 2.605 * MARK_SCALE * s;
    let rail_t = 0.66 * s;
    let row_t = 0.48 * s;
    let row_x0 = cx - 6.535 * MARK_SCALE * s;
    let row_x1 = cx - 4.925 * MARK_SCALE * s;
    let rows = [-3.61 * MARK_SCALE, -1.42 * MARK_SCALE, 0.77 * MARK_SCALE];
    let b = Rect::new(cx - 10.0 * s, cy - 8.0 * s, 20.0 * s, 16.0 * s);
    fill_sdf(pixels, stride, clip, b, color, |x, y| {
        let edge = rounded_rect_sdf(x, y, frame, radius).0;
        let frame_d = edge.abs() - t;
        // The rail stops at the frame's inside edge instead of poking out of the rounded corners.
        let rail = (x - rail_x).abs().max(edge) - rail_t;
        let mut d = frame_d.min(rail);
        for offset in rows {
            d = d.min(seg_dist(x, y, row_x0, cy + offset * s, row_x1, cy + offset * s) - row_t);
        }
        d
    });
}

/// The trash can in the proportions of the mark Sonari's menus draw, itself fitted to Safari 26:
/// an arched handle, a lid overhanging tapered walls, two inner ribs and a rounded foot.
fn draw_trash(
    pixels: &mut [u32],
    stride: usize,
    clip: PixelClip,
    cx: f32,
    cy: f32,
    s: f32,
    color: Color,
) {
    let t = 0.70 * s;
    let rib_t = 0.62 * s;
    let lid_y = cy - 4.725 * s;
    let foot_y = cy + 7.77 * s;
    let corner = 1.095 * s;
    let side_bottom_y = foot_y - corner;
    let top_half = 5.25 * s;
    let bottom_half = 4.725 * s;
    let corner_x = bottom_half - corner;
    let lid_half = 6.615 * s;
    let handle_half = 2.76 * s;
    let handle_top = cy - 7.77 * s;
    let handle_radius = 1.65 * s;
    // The bottom of this frame is hidden below the lid; only its crown and sides show.
    let handle_rect = Rect::new(cx - handle_half, handle_top, handle_half * 2.0, 9.0 * s);
    let rib_x = 1.8 * s;
    let rib_top = cy - 1.425 * s;
    let rib_bottom = cy + 4.77 * s;
    let b = Rect::new(cx - 9.0 * s, cy - 9.0 * s, 18.0 * s, 18.0 * s);
    fill_sdf(pixels, stride, clip, b, color, |x, y| {
        let lid = seg_dist(x, y, cx - lid_half, lid_y, cx + lid_half, lid_y) - t;
        let handle = rounded_rect_sdf(x, y, handle_rect, handle_radius)
            .0
            .abs()
            .max(y - lid_y)
            - t;
        let left = seg_dist(x, y, cx - top_half, lid_y, cx - bottom_half, side_bottom_y) - t;
        let right = seg_dist(x, y, cx + top_half, lid_y, cx + bottom_half, side_bottom_y) - t;
        let foot = seg_dist(x, y, cx - corner_x, foot_y, cx + corner_x, foot_y) - t;
        let ax = (x - cx).abs() - corner_x;
        let ay = y - side_bottom_y;
        let rounded_corner = if ax >= 0.0 && ay >= 0.0 {
            (ax.hypot(ay) - corner).abs()
        } else {
            ((ax - corner).powi(2) + ay.powi(2))
                .sqrt()
                .min((ax.powi(2) + (ay - corner).powi(2)).sqrt())
        } - t;
        let ribs = seg_dist(x, y, cx - rib_x, rib_top, cx - rib_x, rib_bottom).min(seg_dist(
            x,
            y,
            cx + rib_x,
            rib_top,
            cx + rib_x,
            rib_bottom,
        )) - rib_t;
        lid.min(handle)
            .min(left)
            .min(right)
            .min(foot)
            .min(rounded_corner)
            .min(ribs)
    });
}

fn draw_mode(
    pixels: &mut [u32],
    stride: usize,
    clip: PixelClip,
    cx: f32,
    cy: f32,
    s: f32,
    color: Color,
) {
    let t = (0.72 * s).max(0.65);
    let body = Rect::new(cx - 4.8 * s, cy - 6.4 * s, 9.6 * s, 12.8 * s);
    let b = Rect::new(cx - 8.0 * s, cy - 9.0 * s, 16.0 * s, 18.0 * s);
    fill_sdf(pixels, stride, clip, b, color, |x, y| {
        let frame = rounded_rect_sdf(x, y, body, 1.8 * s).0.abs() - t;
        let screen = seg_dist(x, y, cx - 2.6 * s, cy - 3.4 * s, cx + 2.6 * s, cy - 3.4 * s) - t;
        let mut dots = f32::MAX;
        for row in [0.0f32, 2.8] {
            for col in [-2.2f32, 0.0, 2.2] {
                let d =
                    ((x - (cx + col * s)).powi(2) + (y - (cy + row * s)).powi(2)).sqrt() - 0.72 * s;
                dots = dots.min(d);
            }
        }
        frame.min(screen).min(dots)
    });
}

fn draw_checkmark(
    pixels: &mut [u32],
    stride: usize,
    clip: PixelClip,
    cx: f32,
    cy: f32,
    s: f32,
    color: Color,
) {
    let t = (0.85 * s).max(0.75);
    let b = Rect::new(cx - 6.5 * s, cy - 6.5 * s, 13.0 * s, 13.0 * s);
    fill_sdf(pixels, stride, clip, b, color, |x, y| {
        let a = seg_dist(x, y, cx - 4.2 * s, cy + 0.2 * s, cx - 1.2 * s, cy + 3.4 * s);
        let b_seg = seg_dist(x, y, cx - 1.2 * s, cy + 3.4 * s, cx + 4.4 * s, cy - 3.2 * s);
        a.min(b_seg) - t
    });
}
