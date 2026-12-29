use mako_core::{Locale, Point};
use mako_test::TestHarness;
use mako_ui::{
    A11yAction, A11yRole, Command, Element, Key, Label, LayoutStyle, MakoApp, Modifiers,
    ViewContext,
};

#[derive(Default)]
struct FormApp {
    name: String,
    other: String,
    actions: u32,
}

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    Name(String),
    Other(String),
    Action,
}

impl MakoApp for FormApp {
    type Message = Msg;

    fn title(&self, _locale: Locale) -> String {
        "Form".into()
    }

    fn update(&mut self, message: Msg, _now_unix_s: i64) -> Vec<Command> {
        match message {
            Msg::Name(value) => self.name = value,
            Msg::Other(value) => self.other = value,
            Msg::Action => self.actions += 1,
        }
        Vec::new()
    }

    fn view(&self, _ctx: &ViewContext<'_>) -> Element<Msg> {
        Element::vstack(vec![
            Label::new("Name")
                .style(LayoutStyle::default().width(100.0).height(20.0))
                .into_element(),
            Element::text_field("field-name", self.name.as_str(), "Type name", Msg::Name)
                .style(LayoutStyle::default().width(240.0))
                .into_element(),
            Element::text_field("field-other", self.other.as_str(), "Other", Msg::Other)
                .style(LayoutStyle::default().width(240.0))
                .into_element(),
            Element::button("btn-action", "Action", Msg::Action)
                .style(LayoutStyle::default().width(120.0).height(32.0))
                .into_element(),
        ])
        .into_element()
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

fn type_text(harness: &mut TestHarness<FormApp>, text: &str) {
    for ch in text.chars() {
        harness.press_key(Key::Character(ch.to_string()), none());
    }
}

#[test]
fn typing_and_selection_editing_preserve_unicode() {
    let mut harness = TestHarness::new(FormApp::default());
    harness.press_key(Key::Tab, none());
    assert_eq!(harness.focus_id(), Some("field-name"));

    type_text(&mut harness, "aé😀b");
    assert_eq!(harness.app().name, "aé😀b");

    harness.press_key(Key::Home, none());
    harness.press_key(Key::ArrowRight, none());
    harness.press_key(Key::ArrowRight, none());
    harness.press_key(Key::Delete, none());
    assert_eq!(harness.app().name, "aéb");

    harness.press_key(Key::End, none());
    harness.press_key(Key::Backspace, none());
    assert_eq!(harness.app().name, "aé");

    harness.press_key(Key::Home, none());
    harness.press_key(Key::ArrowRight, none());
    harness.press_key(
        Key::ArrowRight,
        Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    );
    harness.press_key(Key::Character("E".into()), none());
    assert_eq!(harness.app().name, "aE");
}

#[test]
fn clipboard_shortcuts_and_tab_order_work_across_fields() {
    let mut harness = TestHarness::new(FormApp::default());
    harness.press_key(Key::Tab, none());
    type_text(&mut harness, "hello");

    harness.press_key(Key::Character("a".into()), ctrl());
    harness.press_key(Key::Character("c".into()), ctrl());
    assert_eq!(
        harness.take_commands(),
        vec![Command::SetClipboard("hello".into())]
    );

    harness.press_key(Key::Character("x".into()), ctrl());
    assert_eq!(
        harness.take_commands(),
        vec![Command::SetClipboard("hello".into())]
    );
    assert_eq!(harness.app().name, "");

    harness.press_key(Key::Character("v".into()), ctrl());
    assert_eq!(harness.take_commands(), vec![Command::RequestPaste]);
    harness.paste("world");
    assert_eq!(harness.app().name, "world");

    harness.press_key(Key::Tab, none());
    assert_eq!(harness.focus_id(), Some("field-other"));
    type_text(&mut harness, "x");
    assert_eq!(harness.app().other, "x");

    harness.press_key(Key::Tab, none());
    assert_eq!(harness.focus_id(), Some("btn-action"));
    harness.press_key(
        Key::Tab,
        Modifiers {
            shift: true,
            ..Modifiers::default()
        },
    );
    assert_eq!(harness.focus_id(), Some("field-other"));
    type_text(&mut harness, "y");
    assert_eq!(harness.app().other, "xy");
}

#[test]
fn mouse_click_focuses_and_places_the_caret() {
    let mut harness = TestHarness::new(FormApp::default());
    let rect = harness.rect("field-name");
    let mid_y = rect.y + rect.height * 0.5;

    harness.click_at(Point::new(rect.x + 12.0, mid_y));
    assert_eq!(harness.focus_id(), Some("field-name"));
    type_text(&mut harness, "one");
    assert_eq!(harness.app().name, "one");

    harness.click_at(Point::new(rect.x + rect.width - 12.0, mid_y));
    type_text(&mut harness, "!");
    assert_eq!(harness.app().name, "one!");

    harness.click_at(Point::new(rect.x + 12.0, mid_y));
    type_text(&mut harness, ">");
    assert_eq!(harness.app().name, ">one!");
}

#[test]
fn ime_preedit_commit_and_cancel_do_not_leak_into_the_value() {
    let mut harness = TestHarness::new(FormApp::default());
    harness.press_key(Key::Tab, none());

    assert!(harness.set_ime_preedit("にほ"));
    assert_eq!(harness.ime_preedit(), Some("にほ"));
    type_text(&mut harness, "x");
    assert_eq!(harness.app().name, "");

    assert!(harness.commit_ime_text("日本"));
    assert_eq!(harness.app().name, "日本");
    assert_eq!(harness.ime_preedit(), Some(""));

    assert!(harness.set_ime_preedit("か"));
    harness.press_key(Key::Escape, none());
    assert_eq!(harness.ime_preedit(), Some(""));
    assert_eq!(harness.app().name, "日本");

    assert!(harness.set_ime_preedit("かな"));
    assert!(harness.cancel_ime_preedit());
    assert_eq!(harness.app().name, "日本");

    harness.press_key(Key::Character("a".into()), ctrl());
    assert!(harness.commit_ime_text("X"));
    assert_eq!(harness.app().name, "X");
}

#[test]
fn accessibility_exposes_text_input_text_run_and_uia_actions() {
    let mut harness = TestHarness::new(FormApp::default());
    harness.press_key(Key::Tab, none());
    type_text(&mut harness, "aé");

    let snapshot = harness.accessibility_snapshot();
    let input = snapshot
        .nodes
        .iter()
        .find(|node| node.role == A11yRole::TextInput)
        .expect("text input node");
    assert_eq!(input.label, "Type name");
    assert_eq!(input.value.as_deref(), Some("aé"));
    assert_eq!(
        input.actions,
        vec![
            A11yAction::Focus,
            A11yAction::SetValue,
            A11yAction::SetTextSelection
        ]
    );
    assert_eq!(input.selection, Some((2, 2)));
    assert_eq!(snapshot.focus, input.node_id);

    let run = snapshot
        .nodes
        .iter()
        .find(|node| node.node_id == input.children[0])
        .expect("text run child");
    assert_eq!(run.role, A11yRole::TextRun);
    assert_eq!(run.value.as_deref(), Some("aé"));
    assert_eq!(run.character_lengths, vec![1, 2]);

    assert!(harness.a11y_set_value(input.node_id, "novo"));
    assert_eq!(harness.app().name, "novo");

    let snapshot = harness.accessibility_snapshot();
    let input = snapshot
        .nodes
        .iter()
        .find(|node| node.role == A11yRole::TextInput)
        .expect("text input node");
    assert_eq!(input.value.as_deref(), Some("novo"));
    assert!(harness.a11y_set_text_selection(input.node_id, 1, 3));

    let snapshot = harness.accessibility_snapshot();
    let input = snapshot
        .nodes
        .iter()
        .find(|node| node.role == A11yRole::TextInput)
        .expect("text input node");
    assert_eq!(input.selection, Some((1, 3)));

    let other = snapshot
        .nodes
        .iter()
        .find(|node| node.role == A11yRole::TextInput && node.label == "Other")
        .expect("second text input");
    assert!(harness.perform_a11y_action(other.node_id, A11yAction::Focus));
    assert_eq!(harness.focus_id(), Some("field-other"));
}
