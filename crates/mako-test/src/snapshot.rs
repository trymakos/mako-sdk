use std::fs;
use std::io::Write;
use std::path::Path;

use flate2::{Compression, write::ZlibEncoder};
use mako_core::{Color, Point, Rect};
use mako_render_cpu::CpuRenderer;
use mako_ui::PaintList;

/// Renders a full window frame (including integrated macOS drop shadow) into a premultiplied
/// BGRA buffer, composites it onto `backdrop`, and writes a standard 32-bit RGBA PNG file.
pub fn write_window_snapshot_png(
    list: &PaintList,
    shadow_margin_dip: f32,
    scale: f32,
    backdrop: Color,
    path: &Path,
) -> Result<(u32, u32), String> {
    let scale = scale.max(1.0);
    let m = shadow_margin_dip.max(0.0);
    let total_w = ((list.size.width + m * 2.0) * scale).round().max(1.0) as u32;
    let total_h = ((list.size.height + m * 2.0) * scale).round().max(1.0) as u32;

    let mut pixels = vec![0u32; (total_w as usize) * (total_h as usize)];
    let dirty = [Rect::new(
        0.0,
        0.0,
        total_w as f32 / scale,
        total_h as f32 / scale,
    )];
    let mut renderer = CpuRenderer::new();
    renderer.render_into_bgra(
        &mut pixels,
        total_w,
        total_h,
        Point::new(m, m),
        list,
        &dirty,
        scale,
    );

    let rgba = composite_premul_bgra_over_backdrop(&pixels, backdrop);
    write_rgba_png(path, total_w, total_h, &rgba)?;
    Ok((total_w, total_h))
}

fn composite_premul_bgra_over_backdrop(pixels: &[u32], bg: Color) -> Vec<u8> {
    let mut rgba = Vec::with_capacity(pixels.len() * 4);
    let bg_r = bg.r as u32;
    let bg_g = bg.g as u32;
    let bg_b = bg.b as u32;

    for &px in pixels {
        let a = (px >> 24) & 0xFF;
        let r = (px >> 16) & 0xFF;
        let g = (px >> 8) & 0xFF;
        let b = px & 0xFF;
        let inv = 255 - a;
        let out_r = (r + ((bg_r * inv + 127) / 255)).min(255) as u8;
        let out_g = (g + ((bg_g * inv + 127) / 255)).min(255) as u8;
        let out_b = (b + ((bg_b * inv + 127) / 255)).min(255) as u8;
        rgba.extend_from_slice(&[out_r, out_g, out_b, 255]);
    }
    rgba
}

/// Writes an uncompressed valid PNG (RFC 2083 + zlib stored blocks) with zero external crates.
fn write_rgba_png(path: &Path, width: u32, height: u32, rgba: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("create snapshot dir: {e}"))?;
    }
    let row_bytes = (width as usize) * 4;
    let mut raw = Vec::with_capacity((height as usize) * (row_bytes + 1));
    for y in 0..(height as usize) {
        raw.push(0u8); // Filter type 0 (None)
        let start = y * row_bytes;
        raw.extend_from_slice(&rgba[start..start + row_bytes]);
    }

    let zlib = zlib_compress(&raw).map_err(|e| format!("compress PNG: {e}"))?;
    let mut out = Vec::with_capacity(zlib.len() + 64);
    out.extend_from_slice(&[137, 80, 78, 71, 13, 10, 26, 10]);

    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&width.to_be_bytes());
    ihdr.extend_from_slice(&height.to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8-bit RGBA
    push_chunk(&mut out, b"IHDR", &ihdr);
    push_chunk(&mut out, b"IDAT", &zlib);
    push_chunk(&mut out, b"IEND", &[]);

    fs::write(path, out).map_err(|e| format!("write {}: {e}", path.display()))
}

fn zlib_compress(raw: &[u8]) -> std::io::Result<Vec<u8>> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(raw)?;
    encoder.finish()
}

fn push_chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let mut crc = crc32_update(0xFFFF_FFFF, kind);
    crc = crc32_update(crc, data) ^ 0xFFFF_FFFF;
    out.extend_from_slice(&crc.to_be_bytes());
}

fn crc32_update(mut crc: u32, bytes: &[u8]) -> u32 {
    for &b in bytes {
        crc ^= b as u32;
        for _ in 0..8 {
            crc = if (crc & 1) != 0 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    crc
}

#[cfg(test)]
mod tests {
    use super::*;
    use flate2::read::ZlibDecoder;
    use std::io::Read;

    #[test]
    fn png_output_is_compressed_and_roundtrips() {
        let width = 256u32;
        let height = 64u32;
        let mut rgba = Vec::with_capacity((width * height * 4) as usize);
        for y in 0..height {
            for x in 0..width {
                let r = ((x / 8) % 256) as u8;
                let g = (y * 3) as u8;
                let b = ((x + y) % 256) as u8;
                rgba.extend_from_slice(&[r, g, b, 255]);
            }
        }

        let dir = std::env::temp_dir().join(format!("mako-test-png-{}", std::process::id()));
        let path = dir.join("roundtrip.png");
        write_rgba_png(&path, width, height, &rgba).expect("write PNG");
        let bytes = fs::read(&path).expect("read PNG");
        let _ = fs::remove_dir_all(&dir);

        assert!(
            bytes.len() < rgba.len(),
            "PNG payload must be compressed: {} bytes vs {} raw RGBA bytes",
            bytes.len(),
            rgba.len()
        );

        assert_eq!(&bytes[..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
        let mut offset = 8usize;
        let mut ihdr: Option<Vec<u8>> = None;
        let mut idat = Vec::new();
        while offset + 12 <= bytes.len() {
            let len = u32::from_be_bytes(bytes[offset..offset + 4].try_into().unwrap()) as usize;
            let kind = &bytes[offset + 4..offset + 8];
            let data = &bytes[offset + 8..offset + 8 + len];
            match kind {
                b"IHDR" => ihdr = Some(data.to_vec()),
                b"IDAT" => idat.extend_from_slice(data),
                b"IEND" => break,
                _ => {}
            }
            offset += 12 + len;
        }

        let ihdr = ihdr.expect("PNG must contain IHDR");
        assert_eq!(&ihdr[0..4], &width.to_be_bytes());
        assert_eq!(&ihdr[4..8], &height.to_be_bytes());
        assert_eq!(&ihdr[8..10], &[8, 6], "8-bit RGBA expected");

        let mut decoder = ZlibDecoder::new(&idat[..]);
        let mut raw = Vec::new();
        decoder
            .read_to_end(&mut raw)
            .expect("IDAT must be valid zlib");
        let mut expected = Vec::with_capacity(rgba.len() + height as usize);
        for row in rgba.chunks_exact(width as usize * 4) {
            expected.push(0);
            expected.extend_from_slice(row);
        }
        assert_eq!(raw, expected, "decoded scanlines must match the RGBA input");
    }
}
