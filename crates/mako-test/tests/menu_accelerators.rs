use mako_core::Locale;
use mako_test::TestHarness;
use mako_ui::{
    A11yAction, A11yRole, Command, ContextMenu, Element, Key, Label, LayoutStyle, MakoApp,
    MenuItem, Modifiers, ViewContext, WindowScaffold,
};

#[derive(Default)]
struct AccelApp {
    hits: Vec<&'static str>,
    name: String,
}

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    Menu,
    New,
    Save,
    Delete,
    Symbol,
    SelectAll,
    Disabled,
    ButtonAction,
    Name(String),
}

impl MakoApp for AccelApp {
    type Message = Msg;

    fn title(&self, _locale: Locale) -> String {
        "Accel Test".into()
    }

    fn update(&mut self, message: Msg, _now_unix_s: i64) -> Vec<Command> {
        match message {
            Msg::Menu => {}
            Msg::New => self.hits.push("new"),
            Msg::Save => self.hits.push("save"),
            Msg::Delete => self.hits.push("delete"),
            Msg::Symbol => self.hits.push("symbol"),
            Msg::SelectAll => self.hits.push("select-all"),
            Msg::Disabled => self.hits.push("disabled"),
            Msg::ButtonAction => self.hits.push("button"),
            Msg::Name(name) => self.name = name,
        }
        Vec::new()
    }

    fn view(&self, _ctx: &ViewContext<'_>) -> Element<Msg> {
        let window_menu = ContextMenu::new(vec![
            MenuItem::action("new", "New", Msg::New).shortcut("Ctrl+N"),
            MenuItem::action("save", "Save", Msg::Save).shortcut("Ctrl+Shift+S"),
            MenuItem::action("delete", "Delete", Msg::Delete).shortcut("Del"),
            MenuItem::action("symbol", "Symbol", Msg::Symbol).shortcut("⌘K"),
            MenuItem::action("select-all", "Select All", Msg::SelectAll).shortcut("Ctrl+A"),
            MenuItem::action("disabled", "Disabled", Msg::Disabled)
                .shortcut("Ctrl+D")
                .enabled(false),
        ]);
        let button_menu = ContextMenu::new(vec![
            MenuItem::action("from-button", "From Button", Msg::ButtonAction).shortcut("Ctrl+B"),
        ]);
        let body = Element::vstack(vec![
            Label::new("Surface")
                .id("surface")
                .style(LayoutStyle::default().width(200.0).height(24.0))
                .into_element(),
            Element::text_field("field-name", self.name.as_str(), "Name", Msg::Name)
                .style(LayoutStyle::default().width(200.0))
                .into_element(),
            Element::button("menu-btn", "Menu", Msg::Menu)
                .opens_menu(button_menu)
                .style(LayoutStyle::default().width(120.0).height(32.0))
                .into_element(),
        ])
        .into_element();
        Element::WindowScaffold(WindowScaffold::new("Accel Test", body).context_menu(window_menu))
    }
}

fn none() -> Modifiers {
    Modifiers::default()
}

fn ctrl() -> Modifiers {
    Modifiers {
        ctrl: true,
        ..Modifiers::default()
    }
}

#[test]
fn accelerators_dispatch_from_menus_and_respect_modifiers() {
    let mut harness = TestHarness::new(AccelApp::default());
    harness.press_key(Key::Character("n".into()), ctrl());
    assert_eq!(harness.app().hits, vec!["new"]);
    harness.assert_menu_closed();

    harness.press_key(
        Key::Character("n".into()),
        Modifiers {
            ctrl: true,
            shift: true,
            ..Modifiers::default()
        },
    );
    assert_eq!(
        harness.app().hits,
        vec!["new"],
        "extra Shift must not match"
    );

    harness.press_key(
        Key::Character("S".into()),
        Modifiers {
            ctrl: true,
            shift: true,
            ..Modifiers::default()
        },
    );
    assert_eq!(harness.app().hits, vec!["new", "save"]);
    harness.press_key(Key::Character("s".into()), ctrl());
    assert_eq!(harness.app().hits, vec!["new", "save"]);

    harness.press_key(Key::Delete, none());
    assert_eq!(harness.app().hits, vec!["new", "save", "delete"]);
    harness.press_key(
        Key::Character("k".into()),
        Modifiers {
            meta: true,
            ..Modifiers::default()
        },
    );
    assert_eq!(harness.app().hits, vec!["new", "save", "delete", "symbol"]);
    harness.press_key(Key::Character("d".into()), ctrl());
    assert_eq!(harness.app().hits, vec!["new", "save", "delete", "symbol"]);
    harness.press_key(Key::Character("b".into()), ctrl());
    assert_eq!(
        harness.app().hits,
        vec!["new", "save", "delete", "symbol", "button"]
    );
}

#[test]
fn text_field_editing_wins_over_menu_accelerator() {
    let mut harness = TestHarness::new(AccelApp::default());
    let snapshot = harness.accessibility_snapshot();
    let field = snapshot
        .nodes
        .iter()
        .find(|node| node.role == A11yRole::TextInput)
        .expect("text field");
    assert!(harness.perform_a11y_action(field.node_id, A11yAction::Focus));

    harness.press_key(Key::Character("a".into()), none());
    harness.press_key(Key::Character("a".into()), ctrl());
    assert!(
        harness.app().hits.is_empty(),
        "Ctrl+A is select-all in a field"
    );
    harness.press_key(Key::Character("x".into()), none());
    assert_eq!(harness.app().name, "x", "typing replaced the selection");
    assert!(harness.app().hits.is_empty());
}

#[test]
fn accelerator_dispatches_and_closes_open_button_menu() {
    let mut harness = TestHarness::new(AccelApp::default());
    harness.click("menu-btn");
    harness.assert_menu_open();

    harness.press_key(Key::Character("b".into()), ctrl());
    assert_eq!(harness.app().hits, vec!["button"]);
    harness.assert_menu_closed();

    harness.right_click_node("surface");
    harness.assert_menu_open();
    harness.press_key(Key::Character("n".into()), ctrl());
    assert_eq!(harness.app().hits, vec!["button", "new"]);
    harness.assert_menu_closed();
}
