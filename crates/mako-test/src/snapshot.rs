use std::fs;
use std::path::Path;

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

    let zlib = wrap_zlib_stored(&raw);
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

fn wrap_zlib_stored(raw: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(raw.len() + (raw.len() / 65535 + 1) * 5 + 6);
    out.push(0x78); // CMF: DEFLATE, 32K window
    out.push(0x01); // FLG: no dict, check bits

    let mut offset = 0;
    while offset < raw.len() || (raw.is_empty() && offset == 0) {
        let end = (offset + 65535).min(raw.len());
        let final_block = end == raw.len();
        let chunk = &raw[offset..end];
        let len = chunk.len() as u16;
        out.push(if final_block { 0x01 } else { 0x00 });
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(chunk);
        offset = end;
        if raw.is_empty() {
            break;
        }
    }

    let adler = adler32(raw);
    out.extend_from_slice(&adler.to_be_bytes());
    out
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

fn adler32(bytes: &[u8]) -> u32 {
    let mut s1 = 1u32;
    let mut s2 = 0u32;
    for &b in bytes {
        s1 = (s1 + b as u32) % 65521;
        s2 = (s2 + s1) % 65521;
    }
    (s2 << 16) | s1
}
