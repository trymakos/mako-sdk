use mako_core::{Color, QualityTier, Rect};
use mako_glass::{
    GlassProfile, GlassScratch, PixelClip, ToolbarGlassTokens, continuous_corner_mix,
    render_glass_panel, render_toolbar_glass, sdf_continuous_rect,
};

#[test]
fn squircle_corners_differ_from_circle_while_circles_stay_exact() {
    // 232x378 window with r=26 uses full continuous squircle (mix == 1.0).
    assert!((continuous_corner_mix(116.0, 189.0, 26.0) - 1.0).abs() < 1e-4);
    // 46x46 circular button with r=23 blends to exact circle (mix == 0.0).
    assert!(continuous_corner_mix(23.0, 23.0, 23.0).abs() < 1e-4);

    // At 45-degree diagonal of a 26 DIP corner, squircle is fuller (more negative SDF) than circle.
    let d_sq = sdf_continuous_rect(116.0 - 7.6, 189.0 - 7.6, 116.0, 189.0, 26.0);
    let d_circ = ((26.0 - 7.6_f32).hypot(26.0 - 7.6)) - 26.0;
    assert!(
        d_sq < d_circ - 0.5,
        "squircle corner must be fuller than circular arc ({d_sq} vs {d_circ})"
    );
}

#[test]
fn glass_panel_blurs_backdrop_and_scratch_releases_to_zero() {
    let w = 80u32;
    let h = 80u32;
    let mut pixels = vec![0xFF_1C1C1E_u32; (w * h) as usize];
    // Draw a bright orange stripe down the middle under the glass pane.
    for y in 0..h as usize {
        for x in 38..42 {
            pixels[y * w as usize + x] = 0xFF_FF9F0A;
        }
    }
    let mut scratch = GlassScratch::new();
    render_glass_panel(
        &mut pixels,
        w,
        h,
        PixelClip::from_size(w, h),
        Rect::new(10.0, 10.0, 60.0, 60.0),
        14.0,
        1.0,
        QualityTier::Balanced,
        GlassProfile::default(),
        Color::rgba(0x2A, 0x2A, 0x2C, 0xB8),
        Color::rgba(255, 255, 255, 0x30),
        Color::rgba(255, 255, 255, 0x14),
        &mut scratch,
    );
    // Neighbor pixel at x=35 (3 px away from stripe) must pick up warm blurred orange spill.
    let spill = pixels[40 * w as usize + 35];
    let r = (spill >> 16) & 0xFF;
    let b = spill & 0xFF;
    assert!(
        r > b + 10,
        "expected warm blurred spill from orange stripe, got {spill:#010x}"
    );
    assert!(scratch.allocated_elements() > 0);

    scratch.release_idle();
    assert_eq!(scratch.allocated_elements(), 0);
}

#[test]
fn toolbar_glass_renders_specular_circle_cleanly() {
    let w = 48u32;
    let h = 48u32;
    let mut pixels = vec![0xFF_1C1C1E_u32; (w * h) as usize];
    let mut scratch = GlassScratch::new();
    render_toolbar_glass(
        &mut pixels,
        w,
        h,
        PixelClip::from_size(w, h),
        Rect::new(9.0, 9.0, 30.0, 30.0),
        15.0,
        1.0,
        QualityTier::Balanced,
        GlassProfile::default(),
        ToolbarGlassTokens::new(true),
        false,
        false,
        &mut scratch,
    );
    assert_ne!(pixels[24 * w as usize + 24], 0xFF_1C1C1E);
}
