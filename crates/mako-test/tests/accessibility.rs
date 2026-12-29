use mako_core::Locale;
use mako_test::TestHarness;
use mako_theme::ButtonRole;
use mako_ui::{
    A11Y_ROOT_NODE_ID, A11yAction, A11yRole, A11ySnapshot, Button, Command, ContextMenu, Element,
    Key, Label, LayoutStyle, MakoApp, MenuItem, Modifiers, PaintCmd, ViewContext,
};

#[derive(Default)]
struct A11yApp {
    clicks: Vec<&'static str>,
    removed: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    Alpha,
    Beta,
    Disabled,
    Menu,
    Row,
    Remove,
}

impl MakoApp for A11yApp {
    type Message = Msg;

    fn title(&self, _locale: Locale) -> String {
        "Accessibility Test".into()
    }

    fn update(&mut self, message: Msg, _now_unix_s: i64) -> Vec<Command> {
        match message {
            Msg::Alpha => self.clicks.push("alpha"),
            Msg::Beta => self.clicks.push("beta"),
            Msg::Remove => self.removed = true,
            Msg::Disabled | Msg::Menu | Msg::Row => {}
        }
        Vec::new()
    }

    fn view(&self, _ctx: &ViewContext<'_>) -> Element<Msg> {
        if self.removed {
            return Element::vstack(vec![
                Label::new("Empty")
                    .style(LayoutStyle::default().width(100.0).height(20.0))
                    .into_element(),
            ])
            .into_element();
        }
        Element::vstack(vec![
            Label::new("Name")
                .id("name-label")
                .style(LayoutStyle::default().width(100.0).height(20.0))
                .into_element(),
            sized(Element::button("btn-alpha", "Alpha", Msg::Alpha)),
            sized(Element::button("btn-beta", "Beta", Msg::Beta)),
            sized(Element::button("btn-disabled", "Disabled", Msg::Disabled).disabled(true)),
            sized(
                Element::button("btn-menu", "Menu", Msg::Menu).opens_menu(ContextMenu::new(vec![
                    MenuItem::action("menu-item", "Item", Msg::Menu),
                ])),
            ),
            sized(Element::button("btn-row", "Row", Msg::Row).role(ButtonRole::ListRow)),
            sized(Element::button("btn-remove", "Remove", Msg::Remove)),
        ])
        .into_element()
    }
}

fn button<'a>(snap: &'a A11ySnapshot, label: &str) -> &'a mako_ui::A11yNode {
    snap.nodes
        .iter()
        .find(|node| node.role == A11yRole::Button && node.label == label)
        .unwrap_or_else(|| panic!("expected accessible button `{label}`"))
}

fn sized(button: Button<Msg>) -> Element<Msg> {
    button
        .style(LayoutStyle::default().width(120.0).height(32.0))
        .into_element()
}

#[test]
fn snapshot_exposes_window_labels_and_buttons_with_stable_ids() {
    let harness = TestHarness::new(A11yApp::default());
    let snap = harness.accessibility_snapshot();
    let root = &snap.nodes[0];

    assert_eq!(root.node_id, A11Y_ROOT_NODE_ID);
    assert_eq!(root.role, A11yRole::Window);
    assert_eq!(root.label, "Accessibility Test");
    assert_eq!(snap.focus, root.node_id);

    let name = snap
        .nodes
        .iter()
        .find(|node| node.role == A11yRole::Label && node.label == "Name")
        .expect("label exposed");
    assert_eq!(name.value.as_deref(), Some("Name"));
    assert!(name.actions.is_empty());

    let alpha = button(&snap, "Alpha");
    assert!(!alpha.disabled);
    assert_eq!(alpha.actions, vec![A11yAction::Click, A11yAction::Focus]);
    assert_eq!(alpha.bounds, harness.rect("btn-alpha"));

    let disabled = button(&snap, "Disabled");
    assert!(disabled.disabled);
    assert!(disabled.actions.is_empty());

    let row = snap
        .nodes
        .iter()
        .find(|node| node.label == "Row")
        .expect("sidebar ListRow is exposed as a Tab");
    assert_eq!(row.role, A11yRole::Tab);
    assert!(!row.selected);
    assert!(!snap.nodes.iter().any(|node| node.label == "Menu"));

    let again = harness.accessibility_snapshot();
    assert_eq!(snap, again, "snapshot ids and order must be stable");
}

#[test]
fn tab_cycles_focus_and_paints_a_focus_ring() {
    let mut harness = TestHarness::new(A11yApp::default());
    let none = Modifiers::default();
    harness.press_key(Key::Tab, none);
    assert_eq!(harness.focus_id(), Some("btn-alpha"));
    let snap = harness.accessibility_snapshot();
    assert_eq!(snap.focus, button(&snap, "Alpha").node_id);

    let frame = harness.render();
    assert!(frame.paint_list.commands.iter().any(|cmd| matches!(
        cmd,
        PaintCmd::StrokeRoundedRect { width, color, .. }
            if *width == 2.0 && *color == harness.theme().palette.accent
    )));

    harness.press_key(Key::Tab, none);
    assert_eq!(harness.focus_id(), Some("btn-beta"));
    harness.press_key(Key::Tab, none);
    assert_eq!(harness.focus_id(), Some("btn-row"));
    harness.press_key(Key::Tab, none);
    assert_eq!(harness.focus_id(), Some("btn-remove"));
    harness.press_key(Key::Tab, none);
    assert_eq!(harness.focus_id(), Some("btn-alpha"));

    harness.press_key(
        Key::Tab,
        Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    );
    assert_eq!(harness.focus_id(), Some("btn-remove"));
}

#[test]
fn activation_keys_and_uia_actions_dispatch_exposed_controls() {
    let mut harness = TestHarness::new(A11yApp::default());
    let none = Modifiers::default();
    harness.press_key(Key::Tab, none);
    harness.press_key(Key::Enter, none);
    assert_eq!(harness.app().clicks, vec!["alpha"]);

    harness.press_key(Key::Character(" ".into()), none);
    assert_eq!(harness.app().clicks, vec!["alpha", "alpha"]);

    let snap = harness.accessibility_snapshot();
    let beta = button(&snap, "Beta");
    assert!(harness.perform_a11y_action(beta.node_id, A11yAction::Click));
    assert_eq!(harness.app().clicks, vec!["alpha", "alpha", "beta"]);

    let alpha = button(&snap, "Alpha");
    assert!(harness.perform_a11y_action(alpha.node_id, A11yAction::Focus));
    assert_eq!(harness.focus_id(), Some("btn-alpha"));

    let disabled = button(&snap, "Disabled");
    assert!(!harness.perform_a11y_action(disabled.node_id, A11yAction::Click));
    assert!(!harness.perform_a11y_action(disabled.node_id, A11yAction::Focus));
}

#[test]
fn focus_is_cleared_when_the_focused_control_disappears() {
    let mut harness = TestHarness::new(A11yApp::default());
    harness.press_key(Key::Tab, Modifiers::default());
    assert_eq!(harness.focus_id(), Some("btn-alpha"));

    harness.click("btn-remove");
    assert_eq!(harness.focus_id(), None);
    let snap = harness.accessibility_snapshot();
    assert_eq!(snap.focus, A11Y_ROOT_NODE_ID);
    assert_eq!(snap.nodes.len(), 2);
    assert_eq!(snap.nodes[1].role, A11yRole::Label);
}
