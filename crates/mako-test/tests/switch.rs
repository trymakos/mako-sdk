use mako_core::Locale;
use mako_test::TestHarness;
use mako_ui::{
    A11yAction, A11yRole, Command, Element, Key, LayoutStyle, MakoApp, Modifiers, ViewContext,
    WindowScaffold,
};

#[derive(Default)]
struct SwitchApp {
    on: bool,
}

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    Toggle,
}

impl MakoApp for SwitchApp {
    type Message = Msg;

    fn title(&self, _locale: Locale) -> String {
        "Switch Test".into()
    }

    fn update(&mut self, message: Msg, _now_unix_s: i64) -> Vec<Command> {
        match message {
            Msg::Toggle => self.on = !self.on,
        }
        Vec::new()
    }

    fn view(&self, _ctx: &ViewContext<'_>) -> Element<Msg> {
        Element::WindowScaffold(WindowScaffold::new(
            "Switch Test",
            Element::vstack(vec![
                Element::switch("wifi", "Wi-Fi", self.on, Msg::Toggle)
                    .style(LayoutStyle::default().width(48.0).height(28.0))
                    .into_element(),
            ])
            .into_element(),
        ))
    }
}

fn none() -> Modifiers {
    Modifiers::default()
}

#[test]
fn switch_toggles_with_keyboard_and_pointer() {
    let mut harness = TestHarness::new(SwitchApp::default());
    harness.press_key(Key::Tab, none());
    assert_eq!(harness.focus_id(), Some("wifi"));

    harness.press_key(Key::Character(" ".into()), none());
    assert!(harness.app().on);
    harness.press_key(Key::Enter, none());
    assert!(!harness.app().on);

    harness.click("wifi");
    assert!(harness.app().on);
    harness.click("wifi");
    assert!(!harness.app().on);
}

#[test]
fn switch_exposes_role_toggled_state_and_actions() {
    let mut harness = TestHarness::new(SwitchApp::default());
    harness.press_key(Key::Tab, none());
    let snapshot = harness.accessibility_snapshot();
    let switch = snapshot
        .nodes
        .iter()
        .find(|node| node.role == A11yRole::Switch)
        .expect("switch node");
    assert_eq!(switch.label, "Wi-Fi");
    assert_eq!(switch.actions, vec![A11yAction::Click, A11yAction::Focus]);
    assert_eq!(snapshot.focus, switch.node_id);
    let toggled = snapshot
        .toggles
        .iter()
        .find(|(id, _)| *id == switch.node_id)
        .map(|(_, on)| *on);
    assert_eq!(toggled, Some(false));

    assert!(harness.perform_a11y_action(switch.node_id, A11yAction::Click));
    assert!(harness.app().on);
    let snapshot = harness.accessibility_snapshot();
    let toggled = snapshot
        .toggles
        .iter()
        .find(|(id, _)| *id == switch.node_id)
        .map(|(_, on)| *on);
    assert_eq!(toggled, Some(true));
}
