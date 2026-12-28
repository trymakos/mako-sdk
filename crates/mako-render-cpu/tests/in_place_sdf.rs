use mako_core::{Color, Point, Rect, Size};
use mako_glass::{GlassProfile, ToolbarGlassTokens};
use mako_render_cpu::CpuRenderer;
use mako_ui::{FontWeight, IconKind, PaintCmd, PaintList, TextAlign};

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

    let center = pixels[(total_h / 2) as usize * total_w as usize + (total_w / 2) as usize];
    assert_eq!(center, 0xFF_1C1C1E);

    let shadow_y = (shadow_margin + body_h + 4.0) as usize;
    let shadow_px = pixels[shadow_y * total_w as usize + (total_w / 2) as usize];
    let shadow_a = shadow_px >> 24;
    assert!(shadow_a > 0 && shadow_a < 255);

    let corner_a = pixels[0] >> 24;
    assert!(corner_a < 8);
}

#[test]
fn embedded_ipanema_loads_compact_mkcm_subset_and_tabular_digits() {
    let mut renderer = CpuRenderer::new();
    let count = renderer.regular_subset_glyph_count();
    assert!(
        count > 100 && count <= 520,
        "MakoiPanema mkcm subset should stay compact (<=520 glyphs), got {count}"
    );
    let w1 = renderer.measure_text_px("111111", FontWeight::Regular, 24.0);
    let w8 = renderer.measure_text_px("888888", FontWeight::Regular, 24.0);
    assert!(
        (w1 - w8).abs() < 0.05,
        "MakoiPanema digits must be tabular: width(111111)={w1}, width(888888)={w8}"
    );
}

#[test]
fn release_idle_caches_drops_glyph_and_glass_scratch_and_redraws_cleanly() {
    let mut renderer = CpuRenderer::new();
    let mut pixels = vec![0xFF_1C1C1E_u32; 120 * 48];
    let list = PaintList {
        size: Size::new(120.0, 48.0),
        commands: vec![
            PaintCmd::GlassPanel {
                rect: Rect::new(4.0, 4.0, 112.0, 40.0),
                radius: 12.0,
                tint: Color::rgba(0x2A, 0x2A, 0x2C, 0xC8),
                spec_top: Color::rgba(255, 255, 255, 0x30),
                spec_bottom: Color::rgba(255, 255, 255, 0x14),
                profile: GlassProfile::default(),
                dark: true,
            },
            PaintCmd::Text {
                rect: Rect::new(0.0, 0.0, 120.0, 48.0),
                text: "12345".into(),
                font_size: 24.0,
                weight: FontWeight::Regular,
                color: Color::WHITE,
                align: TextAlign::Center,
                fade_left: 0.0,
                fade_bg: Color::rgb(0x1C, 0x1C, 0x1E),
                ellipsis: false,
                quantized_sizes: None,
            },
        ],
    };
    let dirty = [Rect::new(0.0, 0.0, 120.0, 48.0)];

    renderer.render_into_bgra(&mut pixels, 120, 48, Point::ZERO, &list, &dirty, 1.0);
    assert!(renderer.has_cached_font_resources());

    renderer.release_idle_caches();
    assert!(!renderer.has_cached_font_resources());

    pixels.fill(0xFF_1C1C1E);
    renderer.render_into_bgra(&mut pixels, 120, 48, Point::ZERO, &list, &dirty, 1.0);
    assert!(renderer.has_cached_font_resources());
    assert!(pixels.iter().any(|&p| p != 0xFF_1C1C1E));
}

#[test]
fn push_clip_and_pop_clip_confine_drawing_to_clip_rect() {
    let mut renderer = CpuRenderer::new();
    let mut pixels = vec![0xFF_000000_u32; 64 * 64];
    let list = PaintList {
        size: Size::new(64.0, 64.0),
        commands: vec![
            PaintCmd::PushClip(Rect::new(0.0, 0.0, 20.0, 64.0)),
            PaintCmd::FillRoundedRect {
                rect: Rect::new(0.0, 0.0, 64.0, 64.0),
                radius: 0.0,
                color: Color::rgb(0xFF, 0x00, 0x00),
            },
            PaintCmd::PopClip,
        ],
    };
    let dirty = [Rect::new(0.0, 0.0, 64.0, 64.0)];
    renderer.render_into_bgra(&mut pixels, 64, 64, Point::ZERO, &list, &dirty, 1.0);
    assert_eq!(pixels[32 * 64 + 10], 0xFF_FF0000);
    assert_eq!(pixels[32 * 64 + 40], 0xFF_000000);
}

#[test]
fn toolbar_glass_and_sdf_icons_render_visibly() {
    let mut renderer = CpuRenderer::new();
    let mut pixels = vec![0xFF_1C1C1E_u32; 40 * 40];
    let list = PaintList {
        size: Size::new(40.0, 40.0),
        commands: vec![
            PaintCmd::ToolbarGlass {
                rect: Rect::new(5.0, 5.0, 30.0, 30.0),
                radius: 15.0,
                tokens: ToolbarGlassTokens::new(true),
                hovered: false,
                pressed: false,
                disabled: false,
            },
            PaintCmd::Icon {
                rect: Rect::new(5.0, 5.0, 30.0, 30.0),
                icon: IconKind::CalculatorMode,
                color: Color::WHITE,
            },
        ],
    };
    let dirty = [Rect::new(0.0, 0.0, 40.0, 40.0)];
    renderer.render_into_bgra(&mut pixels, 40, 40, Point::ZERO, &list, &dirty, 1.0);
    assert!(pixels.iter().any(|&p| (p & 0xFF) > 0xA0));
}

#[test]
fn window_body_clips_square_macos10_sidebar_inside_rounded_bottom_left_corner() {
    let mut renderer = CpuRenderer::new();
    let m = 20.0;
    let body_w = 120.0;
    let body_h = 120.0;
    let total_w = (body_w + m * 2.0) as u32;
    let total_h = (body_h + m * 2.0) as u32;
    let mut pixels = vec![0u32; (total_w * total_h) as usize];

    let list = PaintList {
        size: Size::new(body_w, body_h),
        commands: vec![
            PaintCmd::WindowBodyShadow {
                body: Rect::new(0.0, 0.0, body_w, body_h),
                radius: 10.0,
                body_color: Color::rgb(0xD8, 0xD8, 0xD8),
                spec_top: Color::rgba(255, 255, 255, 0xCC),
                spec_bottom: Color::rgba(0, 0, 0, 0x38),
                active: true,
                dark: false,
            },
            PaintCmd::FillRoundedRect {
                rect: Rect::new(0.0, 28.0, 50.0, 92.0),
                radius: 0.0,
                color: Color::rgb(0xFF, 0x00, 0x00),
            },
        ],
    };
    let dirty = [Rect::new(0.0, 0.0, total_w as f32, total_h as f32)];
    renderer.render_into_bgra(
        &mut pixels,
        total_w,
        total_h,
        Point::new(m, m),
        &list,
        &dirty,
        1.0,
    );

    let corner = pixels[(m + body_h - 1.0) as usize * total_w as usize + m as usize];
    let red = (corner >> 16) & 0xFF;
    assert!(
        red < 10,
        "square sidebar bled past rounded bottom-left corner: pixel={corner:#010x}"
    );
}

#[test]
fn partial_dirty_rect_update_matches_full_redraw_pixel_for_pixel() {
    let mut partial_renderer = CpuRenderer::new();
    let mut full_renderer = CpuRenderer::new();
    let m = 20.0;
    let body_w = 232.0;
    let body_h = 140.0;
    let total_w = (body_w + m * 2.0) as u32;
    let total_h = (body_h + m * 2.0) as u32;
    let make_list = |txt: &str| PaintList {
        size: Size::new(body_w, body_h),
        commands: vec![
            PaintCmd::WindowBodyShadow {
                body: Rect::new(0.0, 0.0, body_w, body_h),
                radius: 26.0,
                body_color: Color::rgb(0x1C, 0x1C, 0x1E),
                spec_top: Color::rgba(255, 255, 255, 0x30),
                spec_bottom: Color::rgba(255, 255, 255, 0x14),
                active: true,
                dark: true,
            },
            PaintCmd::Text {
                rect: Rect::new(16.0, 58.0, 200.0, 42.0),
                text: txt.into(),
                font_size: 48.0,
                weight: FontWeight::Regular,
                color: Color::WHITE,
                align: TextAlign::Right,
                fade_left: 24.0,
                fade_bg: Color::rgb(0x1C, 0x1C, 0x1E),
                ellipsis: false,
                quantized_sizes: Some(&[48.0, 44.0, 40.0, 36.0, 32.0, 28.0, 26.0]),
            },
        ],
    };

    let list1 = make_list("0");
    let list2 = make_list("80,235");
    let full_dirty = [Rect::new(0.0, 0.0, total_w as f32, total_h as f32)];

    let mut partial_buf = vec![0u32; (total_w * total_h) as usize];
    partial_renderer.render_into_bgra(
        &mut partial_buf,
        total_w,
        total_h,
        Point::new(m, m),
        &list1,
        &full_dirty,
        1.0,
    );
    let dirty_body = mako_ui::compute_dirty_rects(Some(&list1), &list2);
    assert_eq!(dirty_body.len(), 1);
    let dirty_frame: Vec<Rect> = dirty_body
        .into_iter()
        .map(|r| Rect::new(r.x + m, r.y + m, r.width, r.height))
        .collect();
    partial_renderer.render_into_bgra(
        &mut partial_buf,
        total_w,
        total_h,
        Point::new(m, m),
        &list2,
        &dirty_frame,
        1.0,
    );

    let mut full_buf = vec![0u32; (total_w * total_h) as usize];
    full_renderer.render_into_bgra(
        &mut full_buf,
        total_w,
        total_h,
        Point::new(m, m),
        &list2,
        &full_dirty,
        1.0,
    );

    assert_eq!(
        partial_buf, full_buf,
        "partial dirty-rect redraw must match full redraw pixel-for-pixel"
    );
}

#[test]
fn opaque_xrgb_render_fills_corners_without_black_artifacts() {
    let mut renderer = CpuRenderer::new();
    let list = PaintList {
        size: Size::new(80.0, 80.0),
        commands: vec![PaintCmd::WindowBodyShadow {
            body: Rect::new(0.0, 0.0, 80.0, 80.0),
            radius: 26.0,
            body_color: Color::rgb(0xFB, 0xFB, 0xFB),
            spec_top: Color::WHITE,
            spec_bottom: Color::BLACK,
            active: true,
            dark: false,
        }],
    };
    let (_, _, pixels) = renderer.render_xrgb(&list, &[Rect::new(0.0, 0.0, 80.0, 80.0)], 1.0);
    assert_eq!(pixels[0] & 0x00FF_FFFF, 0x00FB_FBFB);
}
