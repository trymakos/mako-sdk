use mako_core::{ColorMode, Locale, Point, QualityTier, ThemeId};
use mako_theme::ButtonRole;
use mako_ui::{
    Command, ContextMenu, Element, HitZone, IconKind, Key, KeyEvent, Label, LayoutStyle, MakoApp,
    MenuItem, Modifiers, PaintCmd, PopupAnchor, TrafficButton, UiSession, ViewContext,
    WindowScaffold,
};

struct DummyApp {
    sidebar: bool,
    clicks: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Msg {
    Clicked,
    MenuPicked,
}

impl MakoApp for DummyApp {
    type Message = Msg;

    fn title(&self, _locale: Locale) -> String {
        "Demo".into()
    }

    fn update(&mut self, message: Self::Message, _now_unix_s: i64) -> Vec<Command> {
        if message == Msg::Clicked || message == Msg::MenuPicked {
            self.clicks += 1;
        }
        Vec::new()
    }

    fn view(&self, _ctx: &ViewContext<'_>) -> Element<Self::Message> {
        let menu = ContextMenu::new(vec![
            MenuItem::action("pick", "Pick Me", Msg::MenuPicked).checked(true),
        ]);
        let left_btn = Element::button("btn-side", "", Msg::Clicked)
            .icon(IconKind::Sidebar)
            .role(ButtonRole::Toolbar)
            .circular()
            .style(LayoutStyle::default().width(30.0).height(30.0))
            .into_element();
        let right_btn = Element::button("btn-mode", "", Msg::Clicked)
            .icon(IconKind::CalculatorMode)
            .role(ButtonRole::Toolbar)
            .circular()
            .opens_menu(menu.clone())
            .style(LayoutStyle::default().width(30.0).height(30.0))
            .into_element();

        let body = Element::vstack(vec![
            Label::new("Body")
                .style(LayoutStyle::default().width(208.0).height(326.0))
                .into_element(),
        ])
        .into_element();

        let mut scaffold = WindowScaffold::new("Demo", body)
            .header_left(left_btn)
            .header_right(right_btn)
            .sidebar_header(
                Element::button("btn-sb-close", "", Msg::Clicked)
                    .icon(IconKind::Sidebar)
                    .role(ButtonRole::Toolbar)
                    .circular()
                    .style(LayoutStyle::default().width(30.0).height(30.0))
                    .into_element(),
            )
            .context_menu(menu);
        if self.sidebar {
            scaffold = scaffold.sidebar(220.0, Label::new("Side").into_element());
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

    let header = session.resolved_tree().header_rect;
    let drag_pt = Point::new(
        header.x + header.width * 0.5,
        header.y + header.height * 0.5,
    );
    assert_eq!(session.hit_zone(drag_pt), HitZone::Caption);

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
    assert_eq!(session.hit_zone(Point::new(1.0, 1.0)), HitZone::Transparent);
    let s = session.window_size();
    assert_eq!(
        session.hit_zone(Point::new(s.width * 0.5, s.height * 0.5)),
        HitZone::Client
    );
}

#[test]
fn golden_gate_open_sidebar_relocates_traffic_lights_and_matches_460x378() {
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
    assert_eq!((gg_size.width, gg_size.height), (460.0, 378.0));
    let close = session
        .resolved_tree()
        .traffic_light_rect(TrafficButton::Close);
    assert_eq!((close.x, close.y), (20.0, 20.0));

    let frame = session.render_frame();
    assert!(
        frame
            .paint_list
            .commands
            .iter()
            .any(|c| matches!(c, PaintCmd::GlassPanel { .. }))
    );
    assert!(
        frame
            .paint_list
            .commands
            .iter()
            .any(|c| matches!(c, PaintCmd::ToolbarGlass { .. }))
    );

    session.set_theme(ThemeId::MacOs10);
    let m10_size = session.window_size();
    assert!(session.resolved_tree().window_radius < 14.0);
    assert_ne!(gg_size, m10_size);
}

#[test]
fn button_with_opens_menu_anchors_popup_below_button_and_supports_keyboard() {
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
    let btn_rect = session.resolved_tree().rect_by_id("btn-mode").unwrap();
    let center = Point::new(
        btn_rect.x + btn_rect.width * 0.5,
        btn_rect.y + btn_rect.height * 0.5,
    );
    session.handle_left_down(center);
    session.handle_left_up(center);

    let (anchor, geom) = session.open_popup().expect("popup should open");
    assert_eq!(anchor, PopupAnchor::BelowRect(btn_rect));
    assert_eq!(geom.rows.len(), 1);

    // ArrowDown highlights first action, Enter invokes it.
    assert!(session.handle_key(KeyEvent {
        key: Key::ArrowDown,
        modifiers: Modifiers::default(),
    }));
    assert!(session.handle_key(KeyEvent {
        key: Key::Enter,
        modifiers: Modifiers::default(),
    }));
    assert_eq!(session.app().clicks, 1);
    assert!(session.open_popup().is_none());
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
    assert!(after_blur.shadow_dirty);

    session.set_color_mode(ColorMode::Light);
    let after_light = session.render_frame();
    assert!(after_light.shadow_dirty);
}

#[test]
fn deactivate_and_cancel_press_clears_state() {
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
    let _ = session.handle_left_up(close_pt);
    assert!(session.take_commands().is_empty());
}
