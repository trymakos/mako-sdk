use mako_core::Rect;

use crate::GlassScratch;

/// Integer clip region in physical pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelClip {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl PixelClip {
    pub fn from_rect(r: Rect, width: u32, height: u32) -> Self {
        let x0 = (r.x.floor() as i32).clamp(0, width as i32);
        let y0 = (r.y.floor() as i32).clamp(0, height as i32);
        let x1 = (r.right().ceil() as i32).clamp(0, width as i32);
        let y1 = (r.bottom().ceil() as i32).clamp(0, height as i32);
        Self { x0, y0, x1, y1 }
    }

    pub fn from_size(width: u32, height: u32) -> Self {
        Self {
            x0: 0,
            y0: 0,
            x1: width as i32,
            y1: height as i32,
        }
    }

    pub fn intersect(self, r: Rect) -> Self {
        Self {
            x0: self.x0.max(r.x.floor() as i32),
            y0: self.y0.max(r.y.floor() as i32),
            x1: self.x1.min(r.right().ceil() as i32),
            y1: self.y1.min(r.bottom().ceil() as i32),
        }
    }

    pub fn intersect_clip(self, other: Self) -> Self {
        Self {
            x0: self.x0.max(other.x0),
            y0: self.y0.max(other.y0),
            x1: self.x1.min(other.x1),
            y1: self.y1.min(other.y1),
        }
    }

    pub fn is_empty(self) -> bool {
        self.x0 >= self.x1 || self.y0 >= self.y1
    }

    pub fn width(self) -> usize {
        (self.x1 - self.x0).max(0) as usize
    }

    pub fn height(self) -> usize {
        (self.y1 - self.y0).max(0) as usize
    }
}

/// Extracts premultiplied BGRA pixels inside `region` into `scratch.planes` (with optional `step` downsampling).
pub(crate) fn gather_region(
    pixels: &[u32],
    stride: usize,
    region: PixelClip,
    step: usize,
    scratch: &mut GlassScratch,
) -> (usize, usize) {
    let step = step.max(1);
    let rw = region.width();
    let rh = region.height();
    let cw = rw.div_ceil(step).max(1);
    let ch = rh.div_ceil(step).max(1);
    scratch.planes.clear();
    scratch.planes.resize(cw * ch, [0.0; 4]);

    for cy in 0..ch {
        let y0 = region.y0 as usize + cy * step;
        let y1 = (y0 + step).min(region.y1 as usize);
        for cx in 0..cw {
            let x0 = region.x0 as usize + cx * step;
            let x1 = (x0 + step).min(region.x1 as usize);
            let mut acc = [0.0_f32; 4];
            let mut count = 0.0_f32;
            for y in y0..y1 {
                let row = y * stride;
                for x in x0..x1 {
                    let px = pixels[row + x];
                    acc[0] += ((px >> 24) & 0xFF) as f32;
                    acc[1] += ((px >> 16) & 0xFF) as f32;
                    acc[2] += ((px >> 8) & 0xFF) as f32;
                    acc[3] += (px & 0xFF) as f32;
                    count += 1.0;
                }
            }
            if count > 0.0 {
                let inv = 1.0 / count;
                scratch.planes[cy * cw + cx] =
                    [acc[0] * inv, acc[1] * inv, acc[2] * inv, acc[3] * inv];
            }
        }
    }
    (cw, ch)
}

/// Runs a fast 2-pass separable prefix-sum box blur over `scratch.planes` (`cw × ch`).
pub(crate) fn blur_planes(cw: usize, ch: usize, radius: usize, scratch: &mut GlassScratch) {
    if radius == 0 || cw == 0 || ch == 0 {
        return;
    }
    // Flat-backdrop fast path: blurring a uniform color is a no-op.
    if let Some((first, rest)) = scratch.planes.split_first()
        && rest.iter().all(|p| p == first)
    {
        return;
    }

    scratch.temp.resize(cw * ch, [0.0; 4]);
    let max_dim = cw.max(ch);
    scratch.sums.resize(max_dim + 1, [0.0; 4]);

    for _ in 0..2 {
        // Horizontal pass: planes -> temp
        for y in 0..ch {
            let row = y * cw;
            scratch.sums[0] = [0.0; 4];
            for x in 0..cw {
                let prev = scratch.sums[x];
                let p = scratch.planes[row + x];
                scratch.sums[x + 1] = [
                    prev[0] + p[0],
                    prev[1] + p[1],
                    prev[2] + p[2],
                    prev[3] + p[3],
                ];
            }
            for x in 0..cw {
                let lo = x.saturating_sub(radius);
                let hi = (x + radius + 1).min(cw);
                let inv = 1.0 / (hi - lo) as f32;
                let a = scratch.sums[hi];
                let b = scratch.sums[lo];
                scratch.temp[row + x] = [
                    (a[0] - b[0]) * inv,
                    (a[1] - b[1]) * inv,
                    (a[2] - b[2]) * inv,
                    (a[3] - b[3]) * inv,
                ];
            }
        }
        // Vertical pass: temp -> planes
        for x in 0..cw {
            scratch.sums[0] = [0.0; 4];
            for y in 0..ch {
                let prev = scratch.sums[y];
                let p = scratch.temp[y * cw + x];
                scratch.sums[y + 1] = [
                    prev[0] + p[0],
                    prev[1] + p[1],
                    prev[2] + p[2],
                    prev[3] + p[3],
                ];
            }
            for y in 0..ch {
                let lo = y.saturating_sub(radius);
                let hi = (y + radius + 1).min(ch);
                let inv = 1.0 / (hi - lo) as f32;
                let a = scratch.sums[hi];
                let b = scratch.sums[lo];
                scratch.planes[y * cw + x] = [
                    (a[0] - b[0]) * inv,
                    (a[1] - b[1]) * inv,
                    (a[2] - b[2]) * inv,
                    (a[3] - b[3]) * inv,
                ];
            }
        }
    }
}

/// Bilinearly samples `planes` (`cw × ch`) at continuous pixel coordinates `(fx, fy)` relative to `region`.
#[inline]
pub(crate) fn sample_bilinear(
    planes: &[[f32; 4]],
    cw: usize,
    ch: usize,
    region: PixelClip,
    step: usize,
    fx: f32,
    fy: f32,
) -> [f32; 4] {
    let lx = ((fx - region.x0 as f32) / step as f32 - 0.5).clamp(0.0, (cw - 1) as f32);
    let ly = ((fy - region.y0 as f32) / step as f32 - 0.5).clamp(0.0, (ch - 1) as f32);
    let x0 = (lx.floor() as usize).min(cw - 1);
    let y0 = (ly.floor() as usize).min(ch - 1);
    let x1 = (x0 + 1).min(cw - 1);
    let y1 = (y0 + 1).min(ch - 1);
    let tx = lx - x0 as f32;
    let ty = ly - y0 as f32;

    let c00 = planes[y0 * cw + x0];
    let c10 = planes[y0 * cw + x1];
    let c01 = planes[y1 * cw + x0];
    let c11 = planes[y1 * cw + x1];

    let mut out = [0.0_f32; 4];
    for k in 0..4 {
        let top = c00[k] + (c10[k] - c00[k]) * tx;
        let bot = c01[k] + (c11[k] - c01[k]) * tx;
        out[k] = top + (bot - top) * ty;
    }
    out
}
