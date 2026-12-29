use mako_core::{Locale, Point};
use mako_test::TestHarness;
use mako_ui::{
    A11yAction, A11yNumeric, A11yRole, Command, Element, Key, LayoutStyle, MakoApp, Modifiers,
    ViewContext,
};

struct SliderApp {
    value: f32,
}

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    Volume(f32),
}

impl MakoApp for SliderApp {
    type Message = Msg;

    fn title(&self, _locale: Locale) -> String {
        "Slider Test".into()
    }

    fn update(&mut self, message: Msg, _now_unix_s: i64) -> Vec<Command> {
        match message {
            Msg::Volume(value) => self.value = value,
        }
        Vec::new()
    }

    fn view(&self, _ctx: &ViewContext<'_>) -> Element<Msg> {
        Element::vstack(vec![
            Element::slider("volume", "Volume", self.value, 0.0, 100.0, 5.0, Msg::Volume)
                .style(LayoutStyle::default().width(240.0).height(28.0))
                .into_element(),
        ])
        .into_element()
    }
}

fn app() -> SliderApp {
    SliderApp { value: 50.0 }
}

fn none() -> Modifiers {
    Modifiers::default()
}

fn assert_value(harness: &TestHarness<SliderApp>, expected: f32) {
    assert!(
        (harness.app().value - expected).abs() < 0.001,
        "expected {expected}, got {}",
        harness.app().value
    );
}

#[test]
fn keyboard_steps_the_slider_and_respects_bounds() {
    let mut harness = TestHarness::new(app());
    harness.press_key(Key::Tab, none());
    assert_eq!(harness.focus_id(), Some("volume"));

    harness.press_key(Key::ArrowLeft, none());
    assert_value(&harness, 45.0);
    harness.press_key(Key::ArrowRight, none());
    assert_value(&harness, 50.0);
    harness.press_key(Key::End, none());
    assert_value(&harness, 100.0);
    harness.press_key(Key::ArrowRight, none());
    assert_value(&harness, 100.0);
    harness.press_key(Key::Home, none());
    assert_value(&harness, 0.0);
    harness.press_key(Key::ArrowLeft, none());
    assert_value(&harness, 0.0);
    harness.press_key(Key::ArrowUp, none());
    assert_value(&harness, 5.0);
    harness.press_key(Key::ArrowDown, none());
    assert_value(&harness, 0.0);
}

#[test]
fn pointer_click_and_drag_update_the_slider() {
    let mut harness = TestHarness::new(app());
    let rect = harness.rect("volume");
    let cy = rect.y + rect.height * 0.5;
    let center = Point::new(rect.x + rect.width * 0.5, cy);
    let right = Point::new(rect.x + rect.width - 2.0, cy);
    let left = Point::new(rect.x + 2.0, cy);

    assert!(harness.press_at(center));
    assert_value(&harness, 50.0);
    assert!(harness.move_pointer(right));
    assert_value(&harness, 100.0);
    assert!(harness.release_at(right));
    let before = harness.app().value;
    let _ = harness.move_pointer(left);
    assert_value(&harness, before);

    assert!(harness.press_at(left));
    assert_value(&harness, 0.0);
    assert!(harness.release_at(left));
    assert_eq!(harness.focus_id(), Some("volume"));
}

#[test]
fn slider_exposes_numeric_range_and_uia_actions() {
    let mut harness = TestHarness::new(app());
    harness.press_key(Key::Tab, none());
    let snapshot = harness.accessibility_snapshot();
    let slider = snapshot
        .nodes
        .iter()
        .find(|node| node.role == A11yRole::Slider)
        .expect("slider node");
    assert_eq!(slider.label, "Volume");
    assert_eq!(
        slider.actions,
        vec![
            A11yAction::Focus,
            A11yAction::SetValue,
            A11yAction::Increment,
            A11yAction::Decrement
        ]
    );
    assert_eq!(snapshot.focus, slider.node_id);
    let numeric = snapshot
        .numeric_ranges
        .iter()
        .find(|(id, _)| *id == slider.node_id)
        .map(|(_, numeric)| *numeric)
        .expect("numeric range");
    assert_eq!(
        numeric,
        A11yNumeric {
            value: 50.0,
            min: 0.0,
            max: 100.0,
            step: 5.0
        }
    );

    assert!(harness.a11y_set_slider_value(slider.node_id, 73.0));
    assert_value(&harness, 75.0);
    assert!(harness.a11y_step_slider(slider.node_id, -2.0));
    assert_value(&harness, 65.0);
    assert!(harness.perform_a11y_action(slider.node_id, A11yAction::Focus));
    assert_eq!(harness.focus_id(), Some("volume"));
    let snapshot = harness.accessibility_snapshot();
    let numeric = snapshot
        .numeric_ranges
        .iter()
        .find(|(id, _)| *id == slider.node_id)
        .map(|(_, numeric)| *numeric)
        .expect("numeric range");
    assert_eq!(numeric.value, 65.0);
}
