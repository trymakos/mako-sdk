use mako_core::Rect;

/// Corner reach multiplier for Apple-style continuous G3 squircle corners.
pub const CONTINUOUS_CORNER_SPAN: f32 = 1.35;

/// Smoothly blends from a continuous squircle (`1.0`) for rounded rectangles down to an exact
/// circular arc (`0.0`) as `corner_radius` approaches `min(half_x, half_y)`.
#[inline]
pub fn continuous_corner_mix(half_x: f32, half_y: f32, corner_radius: f32) -> f32 {
    let min_half = half_x.min(half_y);
    if min_half <= 0.0 || corner_radius <= 0.0 {
        return 0.0;
    }
    let r = corner_radius.min(min_half);
    let round_ratio = r / min_half;
    let t = ((round_ratio - 0.72) / (0.94 - 0.72)).clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

/// Effective corner span along each axis for a continuous squircle rounded rectangle.
#[inline]
pub fn continuous_corner_span(half_x: f32, half_y: f32, corner_radius: f32) -> f32 {
    let min_half = half_x.min(half_y).max(0.0);
    let r = corner_radius.clamp(0.0, min_half);
    if r <= 0.0 {
        return 0.0;
    }
    let mix = continuous_corner_mix(half_x, half_y, r);
    (r * (1.0 + (CONTINUOUS_CORNER_SPAN - 1.0) * mix)).min(min_half)
}

/// Signed distance and outward unit normal `(d, nx, ny)` for a centered continuous squircle.
///
/// Uses a `G3`-continuous quartic superellipse (`n = 4`) on windows/cards/menus while blending
/// smoothly to an exact circular arc (`n = 2`) on full circles and capsules.
#[inline]
pub fn sdf_continuous_rect_with_grad(
    px: f32,
    py: f32,
    half_x: f32,
    half_y: f32,
    corner_radius: f32,
) -> (f32, f32, f32) {
    let a = half_x.max(0.0);
    let b = half_y.max(0.0);
    let mix = continuous_corner_mix(a, b, corner_radius);
    let r = continuous_corner_span(a, b, corner_radius);

    let qx = px.abs() - (a - r);
    let qy = py.abs() - (b - r);
    let sx = if px < 0.0 { -1.0 } else { 1.0 };
    let sy = if py < 0.0 { -1.0 } else { 1.0 };

    if qx <= 0.0 || qy <= 0.0 {
        return if qx > qy {
            (qx - r, sx, 0.0)
        } else {
            (qy - r, 0.0, sy)
        };
    }

    let dist2 = (qx * qx + qy * qy).sqrt();
    let inv2 = dist2.max(1e-6).recip();
    let n2x = qx * inv2;
    let n2y = qy * inv2;
    let d2 = dist2 - r;

    if r <= 1e-4 || mix <= 1e-4 {
        return (d2, sx * n2x, sy * n2y);
    }

    let qx2 = qx * qx;
    let qy2 = qy * qy;
    let sum4 = qx2 * qx2 + qy2 * qy2;
    let s2 = sum4.sqrt();
    let dist4 = s2.sqrt();
    let inv_d3 = (s2 * dist4).max(1e-12).recip();
    let gx = qx * qx2 * inv_d3;
    let gy = qy * qy2 * inv_d3;
    let slope = (gx * gx + gy * gy).sqrt().max(1e-6);
    let inv_slope = slope.recip();
    let n4x = gx * inv_slope;
    let n4y = gy * inv_slope;
    let d4 = (dist4 - r) * inv_slope;

    if mix >= 1.0 - 1e-4 {
        return (d4, sx * n4x, sy * n4y);
    }

    let nx = n2x + (n4x - n2x) * mix;
    let ny = n2y + (n4y - n2y) * mix;
    let n_inv = (nx * nx + ny * ny).sqrt().max(1e-6).recip();
    let d = d2 + (d4 - d2) * mix;
    (d, sx * nx * n_inv, sy * ny * n_inv)
}

/// Signed distance for a centered continuous squircle (`< 0` inside, `0` on boundary).
#[inline]
pub fn sdf_continuous_rect(px: f32, py: f32, half_x: f32, half_y: f32, corner_radius: f32) -> f32 {
    sdf_continuous_rect_with_grad(px, py, half_x, half_y, corner_radius).0
}

/// Signed distance and outward unit normal from `(px, py)` to a continuous squircle `Rect`.
#[inline]
pub fn rounded_rect_sdf(px: f32, py: f32, rect: Rect, radius: f32) -> (f32, f32, f32) {
    let cx = rect.x + rect.width * 0.5;
    let cy = rect.y + rect.height * 0.5;
    sdf_continuous_rect_with_grad(
        px - cx,
        py - cy,
        rect.width * 0.5,
        rect.height * 0.5,
        radius,
    )
}
