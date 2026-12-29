use mako_core::Locale;
use mako_test::TestHarness;
use mako_ui::{
    Command, ContextMenu, Element, Key, Label, LayoutStyle, MakoApp, MenuItem, Modifiers,
    ViewContext, WindowScaffold,
};

#[derive(Default)]
struct SubmenuApp {
    hits: Vec<&'static str>,
}

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    New,
    Alpha,
    Beta,
    Quit,
}

impl MakoApp for SubmenuApp {
    type Message = Msg;

    fn title(&self, _locale: Locale) -> String {
        "Submenu Test".into()
    }

    fn update(&mut self, message: Msg, _now_unix_s: i64) -> Vec<Command> {
        match message {
            Msg::New => self.hits.push("new"),
            Msg::Alpha => self.hits.push("alpha"),
            Msg::Beta => self.hits.push("beta"),
            Msg::Quit => self.hits.push("quit"),
        }
        Vec::new()
    }

    fn view(&self, _ctx: &ViewContext<'_>) -> Element<Msg> {
        let menu = ContextMenu::new(vec![
            MenuItem::action("new", "New", Msg::New),
            MenuItem::submenu(
                "more",
                "More",
                vec![
                    MenuItem::action("alpha", "Alpha", Msg::Alpha),
                    MenuItem::action("beta", "Beta", Msg::Beta),
                    MenuItem::Separator,
                    MenuItem::action("disabled", "Disabled", Msg::Beta).enabled(false),
                ],
            ),
            MenuItem::action("quit", "Quit", Msg::Quit),
        ]);
        let body = Element::vstack(vec![
            Label::new("Surface")
                .id("surface")
                .style(LayoutStyle::default().width(260.0).height(80.0))
                .into_element(),
        ])
        .into_element();
        Element::WindowScaffold(WindowScaffold::new("Submenu Test", body).context_menu(menu))
    }
}

fn none() -> Modifiers {
    Modifiers::default()
}

#[test]
fn keyboard_opens_submenu_and_selects_an_action() {
    let mut harness = TestHarness::new(SubmenuApp::default());
    harness.right_click_node("surface");
    harness.assert_menu_open();
    harness.press_key(Key::ArrowDown, none());
    harness.press_key(Key::ArrowDown, none());
    harness.press_key(Key::ArrowRight, none());
    harness.press_key(Key::ArrowDown, none());
    harness.press_key(Key::ArrowDown, none());
    harness.press_key(Key::Enter, none());
    assert_eq!(harness.app().hits, vec!["beta"]);
    harness.assert_menu_closed();
}

#[test]
fn left_and_escape_close_submenu_before_the_menu() {
    let mut harness = TestHarness::new(SubmenuApp::default());
    harness.right_click_node("surface");
    harness.press_key(Key::ArrowDown, none());
    harness.press_key(Key::ArrowDown, none());
    harness.press_key(Key::ArrowRight, none());
    harness.press_key(Key::Escape, none());
    harness.assert_menu_open();
    harness.press_key(Key::ArrowRight, none());
    harness.press_key(Key::ArrowLeft, none());
    harness.assert_menu_open();
    harness.press_key(Key::Escape, none());
    harness.assert_menu_closed();
    assert!(harness.app().hits.is_empty());
}

#[test]
fn pointer_hover_opens_submenu_and_click_selects() {
    let mut harness = TestHarness::new(SubmenuApp::default());
    harness.right_click_node("surface");
    let more = harness.menu_row_rect("more").expect("More row");
    let more_center = mako_core::Point::new(more.x + more.width * 0.5, more.y + more.height * 0.5);
    harness.move_pointer(more_center);

    let beta = harness.submenu_row_rect("beta").expect("Beta row");
    let beta_center = mako_core::Point::new(beta.x + beta.width * 0.5, beta.y + beta.height * 0.5);
    harness.move_pointer(beta_center);
    harness.click_at(beta_center);
    assert_eq!(harness.app().hits, vec!["beta"]);
    harness.assert_menu_closed();
}
