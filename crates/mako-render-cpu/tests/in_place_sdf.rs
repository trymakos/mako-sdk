use mako_core::{Color, Point, Rect, Size};
use mako_render_cpu::CpuRenderer;
use mako_ui::{PaintCmd, PaintList, TextAlign};

#[test]
fn renders_squircle_shadow_and_body_in_place_bgra() {
    let mut renderer = CpuRenderer::new();
    let shadow_margin = 20.0;
    let body_w = 120.0;
    let body_h = 120.0;
    let total_w = (body_w + shadow_margin * 2.0) as u32;
    let total_h = (body_h + shadow_margin * 2.0) as u32;
    let mut pixels = vec![0u32; (total_w * total_h) as usize];

    let list = PaintList {
        size: Size::new(body_w, body_h),
        commands: vec![PaintCmd::WindowBodyShadow {
            body: Rect::new(0.0, 0.0, body_w, body_h),
            radius: 26.0,
            body_color: Color::rgb(0x1C, 0x1C, 0x1E),
            spec_top: Color::rgba(255, 255, 255, 0x30),
            spec_bottom: Color::rgba(255, 255, 255, 0x14),
            active: true,
            dark: true,
        }],
    };
    let dirty = [Rect::new(0.0, 0.0, total_w as f32, total_h as f32)];
    renderer.render_into_bgra(
        &mut pixels,
        total_w,
        total_h,
        Point::new(shadow_margin, shadow_margin),
        &list,
        &dirty,
        1.0,
    );

    // Center pixel is opaque premul BGRA #1C1C1E => 0xFF_1C1C1E.
    let center = pixels[(total_h / 2) as usize * total_w as usize + (total_w / 2) as usize];
    assert_eq!(center, 0xFF_1C1C1E);

    // Pixel just below the bottom edge inside shadow margin has non-zero shadow alpha.
    let shadow_y = (shadow_margin + body_h + 4.0) as usize;
    let shadow_px = pixels[shadow_y * total_w as usize + (total_w / 2) as usize];
    let shadow_a = shadow_px >> 24;
    assert!(
        shadow_a > 0 && shadow_a < 255,
        "expected soft shadow alpha, got {shadow_a}"
    );

    // Far top-left corner outside squircle + shadow falloff is nearly transparent.
    let corner_a = pixels[0] >> 24;
    assert!(corner_a < 8, "expected transparent corner, got {corner_a}");
}

#[test]
fn release_idle_caches_drops_font_and_reloads_cleanly_on_next_draw() {
    let mut renderer = CpuRenderer::new();
    let mut pixels = vec![0xFF_1C1C1E_u32; 120 * 48];
    let list = PaintList {
        size: Size::new(120.0, 48.0),
        commands: vec![PaintCmd::Text {
            rect: Rect::new(0.0, 0.0, 120.0, 48.0),
            text: "12345".into(),
            font_size: 24.0,
            color: Color::WHITE,
            align: TextAlign::Center,
        }],
    };
    let dirty = [Rect::new(0.0, 0.0, 120.0, 48.0)];

    renderer.render_into_bgra(&mut pixels, 120, 48, Point::ZERO, &list, &dirty, 1.0);
    assert!(renderer.has_cached_font_resources());

    renderer.release_idle_caches();
    assert!(!renderer.has_cached_font_resources());

    pixels.fill(0xFF_1C1C1E);
    renderer.render_into_bgra(&mut pixels, 120, 48, Point::ZERO, &list, &dirty, 1.0);
    assert!(renderer.has_cached_font_resources());
    assert!(
        pixels.iter().any(|&p| p != 0xFF_1C1C1E),
        "reloaded font must draw visible glyphs"
    );
}
