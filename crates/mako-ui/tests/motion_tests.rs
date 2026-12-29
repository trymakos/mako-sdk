use mako_core::{ColorMode, Locale, MotionPreference, Point, QualityTier, Rect, ThemeId};
use mako_theme::ButtonRole;
use mako_ui::{
    Command, ContextMenu, Element, LayoutStyle, MakoApp, MenuItem, PopupAnchor, PopupAnim,
    UiSession, ViewContext, WindowScaffold, build_animated_popup_paint_list, resolve_popup,
};

#[derive(Clone, PartialEq)]
enum Msg {
    ToggleSidebar,
    ToggleWide,
    SelectRow(usize),
}

struct MotionApp {
    sidebar: bool,
    wide: bool,
    selected: usize,
}

impl MakoApp for MotionApp {
    type Message = Msg;

    fn title(&self, _locale: Locale) -> String {
        "Motion".into()
    }

    fn update(&mut self, msg: Msg, _now_unix_s: i64) -> Vec<Command> {
        match msg {
            Msg::ToggleSidebar => self.sidebar = !self.sidebar,
            Msg::ToggleWide => self.wide = !self.wide,
            Msg::SelectRow(i) => self.selected = i,
        }
        Vec::new()
    }

    fn view(&self, _ctx: &ViewContext<'_>) -> Element<Msg> {
        let main_w = if self.wide { 420.0 } else { 208.0 };
        let content = Element::vstack(vec![
            Element::button("btn-wide", "Wide", Msg::ToggleWide)
                .role(ButtonRole::Primary)
                .keypad()
                .style(LayoutStyle::default().width(main_w).height(46.0))
                .into_element(),
        ])
        .style(LayoutStyle::default().width(main_w).height(260.0))
        .into_element();

        let mut sc = WindowScaffold::new("Motion", content).header_left(
            Element::button("btn-sb", "SB", Msg::ToggleSidebar)
                .role(ButtonRole::Toolbar)
                .circular()
                .style(LayoutStyle::default().width(30.0).height(30.0))
                .into_element(),
        );
        if self.sidebar {
            let rows: Vec<_> = (0..12)
                .map(|i| {
                    Element::button(format!("row-{i}"), format!("Item {i}"), Msg::SelectRow(i))
                        .sublabel(format!("expr {i}"))
                        .role(ButtonRole::ListRow)
                        .selected(self.selected == i)
                        .style(LayoutStyle::default().height(48.0))
                        .into_element()
                })
                .collect();
            sc = sc.sidebar(220.0, Element::vstack(rows).into_element());
        }
        Element::WindowScaffold(sc)
    }
}

#[test]
fn sidebar_open_and_close_animate_smoothly_and_settle_to_zero_idle() {
    let mut session = UiSession::new(
        MotionApp {
            sidebar: false,
            wide: false,
            selected: 0,
        },
        ThemeId::GoldenGate,
        ColorMode::Dark,
        QualityTier::Balanced,
        Locale::EnUs,
    );
    let closed_w = session.window_size().width;
    assert!(!session.is_animating());

    session.dispatch(Msg::ToggleSidebar);
    assert!(session.is_animating());
    assert!(session.anchor_right_during_resize());

    // Mid-animation width is strictly between closed and full open.
    for _ in 0..12 {
        session.step_animations(1.0 / 120.0);
    }
    let mid_w = session.window_size().width;
    assert!(
        mid_w > closed_w + 30.0 && mid_w < closed_w + 215.0,
        "mid_w={mid_w}"
    );

    let mut frames = 0;
    while session.step_animations(1.0 / 120.0) {
        frames += 1;
        assert!(frames < 240);
    }
    assert!(!session.is_animating());
    assert!(!session.anchor_right_during_resize());
    let open_w = session.window_size().width;
    assert!(
        (open_w - (closed_w + 228.0)).abs() <= 2.0,
        "open_w={open_w}"
    );

    // Closing smoothly shrinks back to closed_w and stops animating (0% idle).
    session.dispatch(Msg::ToggleSidebar);
    assert!(session.is_animating());
    for _ in 0..12 {
        session.step_animations(1.0 / 120.0);
    }
    let closing_w = session.window_size().width;
    assert!(closing_w > closed_w + 15.0 && closing_w < open_w - 15.0);

    while session.step_animations(1.0 / 120.0) {}
    assert!(!session.is_animating());
    assert!((session.window_size().width - closed_w).abs() <= 1.0);

    // Settled idle frame emits zero dirty rects.
    let _ = session.render_frame();
    let idle = session.render_frame();
    assert!(!idle.animating);
    assert!(idle.dirty_rects.is_empty());
}

#[test]
fn mode_resize_button_springs_and_smooth_scroll_settle_cleanly() {
    let mut session = UiSession::new(
        MotionApp {
            sidebar: true,
            wide: false,
            selected: 0,
        },
        ThemeId::GoldenGate,
        ColorMode::Dark,
        QualityTier::Balanced,
        Locale::EnUs,
    );
    let start_w = session.window_size().width;

    // Mode resize animates smoothly across frames.
    session.dispatch(Msg::ToggleWide);
    assert!(session.is_animating());
    for _ in 0..10 {
        session.step_animations(1.0 / 120.0);
    }
    let mid_w = session.window_size().width;
    assert!(mid_w > start_w + 20.0 && mid_w < start_w + 205.0);
    while session.step_animations(1.0 / 120.0) {}
    assert!(!session.is_animating());

    // Hover & press on button smoothly animate and settle to idle.
    let btn = session.resolved_tree().rect_by_id("btn-wide").unwrap();
    let pt = Point::new(btn.x + btn.width * 0.5, btn.y + btn.height * 0.5);
    assert!(session.handle_pointer_move(pt));
    assert!(session.is_animating());
    while session.step_animations(1.0 / 120.0) {}
    assert!(!session.is_animating());

    // Smooth wheel scroll animates toward target and settles cleanly.
    let vp = session.resolved_tree().sidebar_viewport.unwrap();
    let vp_center = Point::new(vp.x + vp.width * 0.5, vp.y + vp.height * 0.5);
    assert!(session.handle_scroll(vp_center, -2.0));
    assert!(session.is_animating());
    let mut steps = 0;
    while session.step_animations(1.0 / 120.0) {
        steps += 1;
        assert!(steps < 240);
    }
    assert!(session.sidebar_scroll() > 40.0);
    assert!(!session.is_animating());
}

#[test]
fn popup_droplet_morph_and_gliding_pill_converge() {
    let menu = ContextMenu::new(vec![
        MenuItem::Action {
            id: "a".into(),
            label: "Basic".into(),
            shortcut: Some("Ctrl+1".into()),
            enabled: true,
            checked: true,
            destructive: false,
            icon: None,
            on_select: (),
        },
        MenuItem::Action {
            id: "b".into(),
            label: "Scientific".into(),
            shortcut: Some("Ctrl+2".into()),
            enabled: true,
            checked: false,
            destructive: false,
            icon: None,
            on_select: (),
        },
    ]);
    let geom = resolve_popup(
        &menu,
        PopupAnchor::Cursor(Point::new(10.0, 10.0)),
        mako_core::Size::new(300.0, 300.0),
        false,
    )
    .unwrap();
    let theme =
        mako_theme::ThemeSpec::resolve(ThemeId::GoldenGate, ColorMode::Dark, QualityTier::Balanced);

    let mut anim = PopupAnim::new(MotionPreference::Standard);
    assert!(anim.is_animating());
    assert!(!anim.interactive());

    let mut frames = 0;
    while anim.step(1.0 / 120.0) {
        frames += 1;
        let _ = build_animated_popup_paint_list(&geom, &theme, None, &anim);
        assert!(frames < 240);
    }
    assert!(anim.interactive());
    assert!(!anim.is_animating());

    // Hover pill glides from row 0 to row 1 and settles cleanly.
    anim.set_hovered_row(&geom, Some(0));
    while anim.step(1.0 / 120.0) {}
    anim.set_hovered_row(&geom, Some(1));
    assert!(anim.is_animating());
    while anim.step(1.0 / 120.0) {}
    assert!(!anim.is_animating());
    let _ = Rect::ZERO;
}
