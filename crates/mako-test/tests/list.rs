use mako_core::Locale;
use mako_test::TestHarness;
use mako_ui::{
    A11yAction, A11yRole, Command, Element, Key, LayoutStyle, MakoApp, Modifiers, ViewContext,
    WindowScaffold,
};

const ITEMS: &[(&str, &str)] = &[("alpha", "Alpha"), ("beta", "Beta"), ("gamma", "Gamma")];

struct ListApp {
    selected: Option<String>,
    picks: u32,
}

impl Default for ListApp {
    fn default() -> Self {
        Self {
            selected: Some("alpha".into()),
            picks: 0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    Select(String),
}

impl MakoApp for ListApp {
    type Message = Msg;

    fn title(&self, _locale: Locale) -> String {
        "List Test".into()
    }

    fn update(&mut self, message: Msg, _now_unix_s: i64) -> Vec<Command> {
        match message {
            Msg::Select(key) => {
                self.selected = Some(key);
                self.picks += 1;
            }
        }
        Vec::new()
    }

    fn view(&self, _ctx: &ViewContext<'_>) -> Element<Msg> {
        let list = Element::list("items", ITEMS, self.selected.as_deref(), |key| {
            Msg::Select(key.to_string())
        })
        .style(LayoutStyle::default().width(260.0).gap(4.0));
        Element::WindowScaffold(WindowScaffold::new(
            "List Test",
            Element::vstack(vec![list.into_element()]).into_element(),
        ))
    }
}

fn none() -> Modifiers {
    Modifiers::default()
}

#[test]
fn pointer_click_focuses_and_selects_then_arrows_navigate() {
    let mut harness = TestHarness::new(ListApp::default());
    harness.click("items-beta");
    assert_eq!(harness.app().selected.as_deref(), Some("beta"));
    assert_eq!(harness.app().picks, 1);
    assert_eq!(harness.focus_id(), Some("items-beta"));

    harness.press_key(Key::ArrowDown, none());
    assert_eq!(harness.app().selected.as_deref(), Some("gamma"));
    assert_eq!(harness.app().picks, 2);
    assert_eq!(harness.focus_id(), Some("items-gamma"));

    harness.press_key(Key::ArrowDown, none());
    assert_eq!(harness.app().selected.as_deref(), Some("gamma"));
    assert_eq!(harness.app().picks, 2, "boundary is consumed");

    harness.press_key(
        Key::ArrowUp,
        Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    );
    assert_eq!(harness.app().selected.as_deref(), Some("gamma"));
    assert_eq!(harness.app().picks, 2);

    harness.press_key(Key::Home, none());
    assert_eq!(harness.app().selected.as_deref(), Some("alpha"));
    assert_eq!(harness.app().picks, 3);
    harness.press_key(Key::End, none());
    assert_eq!(harness.app().selected.as_deref(), Some("gamma"));
    assert_eq!(harness.app().picks, 4);
}

#[test]
fn tab_focuses_first_row_and_arrow_selects() {
    let mut harness = TestHarness::new(ListApp::default());
    harness.press_key(Key::Tab, none());
    assert_eq!(harness.focus_id(), Some("items-alpha"));
    harness.press_key(Key::ArrowDown, none());
    assert_eq!(harness.app().selected.as_deref(), Some("beta"));
    assert_eq!(harness.focus_id(), Some("items-beta"));
    assert_eq!(harness.app().picks, 1);
}

#[test]
fn list_exposes_container_with_nested_selected_items() {
    let harness = TestHarness::new(ListApp::default());
    let snapshot = harness.accessibility_snapshot();
    let list = snapshot
        .nodes
        .iter()
        .find(|node| node.role == A11yRole::List)
        .expect("list container");
    assert_eq!(list.children.len(), 3);

    let items: Vec<_> = list
        .children
        .iter()
        .map(|id| {
            snapshot
                .nodes
                .iter()
                .find(|node| node.node_id == *id)
                .expect("list item")
        })
        .collect();
    let labels: Vec<&str> = items.iter().map(|item| item.label.as_str()).collect();
    assert_eq!(labels, vec!["Alpha", "Beta", "Gamma"]);
    for item in &items {
        assert_eq!(item.role, A11yRole::ListItem);
        assert_eq!(item.actions, vec![A11yAction::Click, A11yAction::Focus]);
    }
    assert!(items[0].selected);
    assert!(!items[1].selected);
    assert!(!items[2].selected);

    let root = &snapshot.nodes[0];
    assert!(root.children.contains(&list.node_id));
    assert!(
        !root.children.iter().any(|id| list.children.contains(id)),
        "list items live under the list, not the window"
    );
}

#[test]
fn a11y_focus_and_click_on_list_items_drive_selection() {
    let mut harness = TestHarness::new(ListApp::default());
    let snapshot = harness.accessibility_snapshot();
    let beta = snapshot
        .nodes
        .iter()
        .find(|node| node.role == A11yRole::ListItem && node.label == "Beta")
        .expect("beta")
        .node_id;
    assert!(harness.perform_a11y_action(beta, A11yAction::Focus));
    assert_eq!(harness.focus_id(), Some("items-beta"));
    harness.press_key(Key::ArrowDown, none());
    assert_eq!(harness.app().selected.as_deref(), Some("gamma"));
    assert_eq!(harness.focus_id(), Some("items-gamma"));
    assert_eq!(harness.app().picks, 1);

    let snapshot = harness.accessibility_snapshot();
    let gamma = snapshot
        .nodes
        .iter()
        .find(|node| node.role == A11yRole::ListItem && node.label == "Gamma")
        .expect("gamma");
    assert!(gamma.selected);

    let alpha = snapshot
        .nodes
        .iter()
        .find(|node| node.role == A11yRole::ListItem && node.label == "Alpha")
        .expect("alpha")
        .node_id;
    assert!(harness.perform_a11y_action(alpha, A11yAction::Click));
    assert_eq!(harness.app().selected.as_deref(), Some("alpha"));
    assert_eq!(harness.app().picks, 2);
}
