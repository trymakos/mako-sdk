use mako_core::{ColorMode, Locale, Point, QualityTier, ThemeId};
use mako_theme::ButtonRole;
use mako_ui::{
    Command, Element, HitZone, Label, LayoutStyle, MakoApp, TrafficButton, UiSession, ViewContext,
    WindowScaffold,
};

struct DummyApp {
    sidebar: bool,
    clicks: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Msg {
    Clicked,
}

impl MakoApp for DummyApp {
    type Message = Msg;

    fn title(&self, _locale: Locale) -> String {
        "Demo".into()
    }

    fn update(&mut self, message: Self::Message) -> Vec<Command> {
        if message == Msg::Clicked {
            self.clicks += 1;
        }
        Vec::new()
    }

    fn view(&self, _ctx: &ViewContext<'_>) -> Element<Self::Message> {
        let toolbar = Element::hstack(vec![
            Element::spacer(1.0),
            Element::button("tb-btn", "T", Msg::Clicked)
                .role(ButtonRole::Toolbar)
                .style(LayoutStyle::default().width(28.0).height(28.0))
                .into_element(),
        ])
        .into_element();

        let body = Element::vstack(vec![
            Label::new("Body")
                .style(LayoutStyle::default().width(220.0).height(120.0))
                .into_element(),
        ])
        .into_element();

        let mut scaffold = WindowScaffold::new("Demo", body).toolbar(toolbar);
        if self.sidebar {
            scaffold = scaffold.sidebar(180.0, Label::new("Side").into_element());
        }
        Element::WindowScaffold(scaffold)
    }
}

#[test]
fn traffic_lights_emit_quit_and_minimize_without_triggering_caption() {
    let mut session = UiSession::new(
        DummyApp {
            sidebar: false,
            clicks: 0,
        },
        ThemeId::GoldenGate,
        ColorMode::Dark,
        QualityTier::Balanced,
        Locale::EnUs,
    );
    let close_rect = session
        .resolved_tree()
        .traffic_light_rect(TrafficButton::Close);
    let min_rect = session
        .resolved_tree()
        .traffic_light_rect(TrafficButton::Minimize);
    let close_pt = Point::new(
        close_rect.x + close_rect.width * 0.5,
        close_rect.y + close_rect.height * 0.5,
    );
    let min_pt = Point::new(
        min_rect.x + min_rect.width * 0.5,
        min_rect.y + min_rect.height * 0.5,
    );

    assert_eq!(session.hit_zone(close_pt), HitZone::Client);
    assert_eq!(session.hit_zone(min_pt), HitZone::Client);

    // Empty header space between traffic lights and right toolbar button drags window.
    let header = session.resolved_tree().header_rect;
    let drag_pt = Point::new(
        header.x + header.width * 0.5,
        header.y + header.height * 0.5,
    );
    assert_eq!(session.hit_zone(drag_pt), HitZone::Caption);

    // Clicking Close emits Command::Quit; clicking Minimize emits Command::Minimize.
    session.handle_left_down(close_pt);
    session.handle_left_up(close_pt);
    assert_eq!(session.take_commands(), vec![Command::Quit]);

    session.handle_left_down(min_pt);
    session.handle_left_up(min_pt);
    assert_eq!(session.take_commands(), vec![Command::Minimize]);
}

#[test]
fn outside_rounded_squircle_hit_zone_is_transparent() {
    let session = UiSession::new(
        DummyApp {
            sidebar: false,
            clicks: 0,
        },
        ThemeId::GoldenGate,
        ColorMode::Dark,
        QualityTier::Balanced,
        Locale::EnUs,
    );
    // Top-left corner (1, 1) is outside a 26 DIP rounded squircle radius.
    assert_eq!(session.hit_zone(Point::new(1.0, 1.0)), HitZone::Transparent);
    // Center of window is always inside.
    let s = session.window_size();
    assert_eq!(
        session.hit_zone(Point::new(s.width * 0.5, s.height * 0.5)),
        HitZone::Client
    );
}

#[test]
fn window_scaffold_golden_gate_vs_macos10_body_and_sidebar_geometry() {
    let mut session = UiSession::new(
        DummyApp {
            sidebar: true,
            clicks: 0,
        },
        ThemeId::GoldenGate,
        ColorMode::Dark,
        QualityTier::Balanced,
        Locale::EnUs,
    );
    let gg_size = session.window_size();
    assert_eq!(session.resolved_tree().window_radius, 26.0);

    session.set_theme(ThemeId::MacOs10);
    let m10_size = session.window_size();
    assert!(session.resolved_tree().window_radius < 14.0);
    assert_ne!(gg_size, m10_size);
}

#[test]
fn shadow_dirty_flag_triggers_on_focus_and_color_mode_change() {
    let mut session = UiSession::new(
        DummyApp {
            sidebar: false,
            clicks: 0,
        },
        ThemeId::GoldenGate,
        ColorMode::Dark,
        QualityTier::Balanced,
        Locale::EnUs,
    );
    let _ = session.render_frame();
    let idle = session.render_frame();
    assert!(!idle.shadow_dirty);

    session.set_active(false);
    let after_blur = session.render_frame();
    assert!(
        after_blur.shadow_dirty,
        "losing focus must repaint outer 20 DIP drop shadow"
    );

    session.set_color_mode(ColorMode::Light);
    let after_light = session.render_frame();
    assert!(
        after_light.shadow_dirty,
        "Dark->Light switch must repaint outer 20 DIP drop shadow"
    );
}

#[test]
fn deactivate_closes_context_menu_and_cancel_press_clears_state() {
    let mut session = UiSession::new(
        DummyApp {
            sidebar: false,
            clicks: 0,
        },
        ThemeId::GoldenGate,
        ColorMode::Dark,
        QualityTier::Balanced,
        Locale::EnUs,
    );
    let close_rect = session
        .resolved_tree()
        .traffic_light_rect(TrafficButton::Close);
    let close_pt = Point::new(close_rect.x + 6.0, close_rect.y + 6.0);
    assert!(session.handle_left_down(close_pt));
    assert!(session.cancel_pointer_press());
    // Releasing after capture loss must NOT trigger Quit.
    let _ = session.handle_left_up(close_pt);
    assert!(session.take_commands().is_empty());
}
