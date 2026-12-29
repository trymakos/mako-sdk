use mako_core::{Locale, Size, ThemeId};
use mako_test::TestHarness;
use mako_ui::{Command, Element, Label, LayoutStyle, MakoApp, ViewContext};

#[derive(Default)]
struct ResizeApp {
    clicks: u32,
}

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    Ping,
}

impl MakoApp for ResizeApp {
    type Message = Msg;

    fn title(&self, _locale: Locale) -> String {
        "Resize Test".into()
    }

    fn resizable(&self) -> bool {
        true
    }

    fn min_size(&self) -> Size {
        Size::new(300.0, 200.0)
    }

    fn update(&mut self, message: Msg, _now_unix_s: i64) -> Vec<Command> {
        match message {
            Msg::Ping => self.clicks += 1,
        }
        Vec::new()
    }

    fn view(&self, _ctx: &ViewContext<'_>) -> Element<Msg> {
        Element::vstack(vec![
            Label::new("Resizable")
                .style(LayoutStyle::default().width(500.0).height(300.0))
                .into_element(),
            Element::button("btn-ping", "Ping", Msg::Ping)
                .style(LayoutStyle::default().width(120.0).height(32.0))
                .into_element(),
        ])
        .into_element()
    }
}

#[test]
fn user_size_can_shrink_below_preferred_and_persists_across_updates() {
    let mut harness = TestHarness::new(ResizeApp::default());
    assert!(harness.window_size().width >= 500.0);

    harness.set_window_size(Size::new(380.0, 260.0));
    harness.settle_animations();
    assert_eq!(harness.window_size(), Size::new(380.0, 260.0));
    assert!(harness.is_user_resized());

    harness.click("btn-ping");
    assert_eq!(harness.app().clicks, 1);
    assert_eq!(
        harness.window_size(),
        Size::new(380.0, 260.0),
        "a dispatch must not snap back to the preferred size"
    );

    harness.set_theme(ThemeId::MacOs10);
    harness.settle_animations();
    assert_eq!(
        harness.window_size(),
        Size::new(380.0, 260.0),
        "a theme change must not snap back to the preferred size"
    );
}

#[test]
fn user_size_is_clamped_to_the_app_minimum() {
    let mut harness = TestHarness::new(ResizeApp::default());
    harness.set_window_size(Size::new(100.0, 100.0));
    harness.settle_animations();
    assert_eq!(harness.window_size(), Size::new(300.0, 200.0));
}

#[test]
fn user_size_can_grow_above_preferred() {
    let mut harness = TestHarness::new(ResizeApp::default());
    harness.set_window_size(Size::new(700.0, 500.0));
    harness.settle_animations();
    assert_eq!(harness.window_size(), Size::new(700.0, 500.0));
}
