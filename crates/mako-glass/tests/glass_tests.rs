use mako_core::{Color, QualityTier, Rect};
use mako_glass::{
    GlassProfile, GlassScratch, PixelClip, ToolbarGlassTokens, TrafficLightOrbKind,
    TrafficLightSpec, draw_liquid_glass_orb, render_glass_panel, render_toolbar_glass,
    sdf_continuous_rect,
};

#[test]
fn squircle_corners_differ_from_circle_while_circles_stay_exact() {
    let d_sq = sdf_continuous_rect(48.0, 48.0, 60.0, 60.0, 26.0);
    let d_circ = ((48.0_f32 - 34.0).hypot(48.0 - 34.0)) - 26.0;
    assert!(
        (d_sq - d_circ).abs() > 0.3,
        "continuous squircle must differ from circular arc at r=26 (sq={d_sq}, circ={d_circ})"
    );

    let d_pill = sdf_continuous_rect(23.0, 0.0, 23.0, 23.0, 23.0);
    assert!(
        d_pill.abs() < 0.05,
        "full circle must remain exact (got {d_pill})"
    );
}

#[test]
fn glass_panel_blurs_backdrop_and_scratch_releases_to_zero() {
    let (w, h) = (96u32, 96u32);
    let mut pixels = vec![0xFF_1C1C1E_u32; (w * h) as usize];
    for y in 0..h {
        for x in 0..w {
            if ((x / 8) + (y / 8)) % 2 == 0 {
                pixels[(y * w + x) as usize] = 0xFF_4060A0;
            }
        }
    }
    let before = pixels.clone();
    let mut scratch = GlassScratch::new();
    render_glass_panel(
        &mut pixels,
        w,
        h,
        PixelClip::from_size(w, h),
        Rect::new(12.0, 12.0, 72.0, 72.0),
        18.0,
        1.0,
        QualityTier::High,
        GlassProfile::default(),
        Color::rgba(0x2A, 0x2A, 0x2C, 0xB8),
        Color::rgba(255, 255, 255, 0x30),
        Color::rgba(255, 255, 255, 0x14),
        &mut scratch,
    );
    assert_ne!(pixels, before);
    assert!(scratch.allocated_elements() > 0);

    scratch.release_idle();
    assert_eq!(scratch.allocated_elements(), 0);
}

#[test]
fn toolbar_glass_renders_elevated_specular_circle_cleanly() {
    let (w, h) = (48u32, 48u32);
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
        false,
        &mut scratch,
    );
    let center = pixels[(24 * w + 24) as usize];
    assert_ne!(center, 0xFF_1C1C1E);
}

#[test]
fn liquid_glass_traffic_light_orb_has_3d_caustic_and_meniscus_variation() {
    let (w, h) = (32u32, 32u32);
    let mut pixels = vec![0xFF_2A2A2C_u32; (w * h) as usize];
    draw_liquid_glass_orb(
        &mut pixels,
        w as usize,
        PixelClip::from_size(w, h),
        Rect::new(4.0, 4.0, 24.0, 24.0),
        2.0,
        TrafficLightSpec {
            kind: TrafficLightOrbKind::Close,
            active_window: true,
            show_glyph: false,
            pressed: false,
            disabled: false,
            dark_surface: true,
        },
    );
    let top_rim = pixels[(5 * w + 16) as usize];
    let center = pixels[(16 * w + 16) as usize];
    let lower_belly = pixels[(20 * w + 16) as usize];
    // 3D Liquid Glass shading produces distinct top meniscus, core, and lower-belly caustic pixels!
    assert_ne!(top_rim, center);
    assert_ne!(lower_belly, center);
}
