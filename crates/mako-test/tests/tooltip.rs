use mako_core::{Locale, Point};
use mako_test::TestHarness;
use mako_ui::{
    A11yRole, Command, Element, Key, LayoutStyle, MakoApp, Modifiers, PaintCmd, ViewContext,
    WindowScaffold,
};

#[derive(Default)]
struct TipApp {
    clicks: u32,
}

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    Press,
}

impl MakoApp for TipApp {
    type Message = Msg;

    fn title(&self, _locale: Locale) -> String {
        "Tip Test".into()
    }

    fn update(&mut self, message: Msg, _now_unix_s: i64) -> Vec<Command> {
        match message {
            Msg::Press => self.clicks += 1,
        }
        Vec::new()
    }

    fn view(&self, _ctx: &ViewContext<'_>) -> Element<Msg> {
        Element::WindowScaffold(WindowScaffold::new(
            "Tip Test",
            Element::vstack(vec![
                Element::button("btn-tip", "Hover me", Msg::Press)
                    .tooltip("Helpful hint")
                    .style(LayoutStyle::default().width(120.0).height(32.0))
                    .into_element(),
            ])
            .into_element(),
        ))
    }
}

fn has_tip(list: &mako_ui::PaintList, text: &str) -> bool {
    list.commands
        .iter()
        .any(|command| matches!(command, PaintCmd::Text { text: shown, .. } if shown == text))
}

#[test]
fn tooltip_shows_on_hover_and_focus_and_exposes_a_description() {
    let mut harness = TestHarness::new(TipApp::default());
    assert!(!has_tip(&harness.render().paint_list, "Helpful hint"));

    harness.hover("btn-tip");
    assert!(has_tip(&harness.render().paint_list, "Helpful hint"));
    let snapshot = harness.accessibility_snapshot();
    let button = snapshot
        .nodes
        .iter()
        .find(|node| node.role == A11yRole::Button && node.label == "Hover me")
        .expect("button node");
    let description = snapshot
        .descriptions
        .iter()
        .find(|(id, _)| *id == button.node_id)
        .map(|(_, text)| text.as_str());
    assert_eq!(description, Some("Helpful hint"));

    let _ = harness.move_pointer(Point::new(1.0, 1.0));
    assert!(!has_tip(&harness.render().paint_list, "Helpful hint"));

    harness.press_key(Key::Tab, Modifiers::default());
    assert_eq!(harness.focus_id(), Some("btn-tip"));
    assert!(has_tip(&harness.render().paint_list, "Helpful hint"));
}
