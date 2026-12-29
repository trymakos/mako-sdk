use mako_core::{Locale, Point};
use mako_test::TestHarness;
use mako_ui::{
    A11yAction, A11yRole, Command, Element, Key, Label, LayoutStyle, MakoApp, Modifiers, PaintCmd,
    Sheet, ViewContext, WindowScaffold,
};

#[derive(Default)]
struct SheetApp {
    open: bool,
    sheet_clicks: u32,
    background_clicks: u32,
}

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    Open,
    Dismiss,
    SheetAction,
    Background,
}

impl MakoApp for SheetApp {
    type Message = Msg;

    fn title(&self, _locale: Locale) -> String {
        "Sheet Test".into()
    }

    fn update(&mut self, message: Msg, _now_unix_s: i64) -> Vec<Command> {
        match message {
            Msg::Open => self.open = true,
            Msg::Dismiss => self.open = false,
            Msg::SheetAction => self.sheet_clicks += 1,
            Msg::Background => self.background_clicks += 1,
        }
        Vec::new()
    }

    fn view(&self, _ctx: &ViewContext<'_>) -> Element<Msg> {
        let body = Element::vstack(vec![
            Element::button("open-sheet", "Open sheet", Msg::Open)
                .style(LayoutStyle::default().width(160.0).height(32.0))
                .into_element(),
            Element::button("bg-action", "Background action", Msg::Background)
                .style(LayoutStyle::default().width(160.0).height(32.0))
                .into_element(),
            Label::new("Background content").into_element(),
        ])
        .style(LayoutStyle::default().width(260.0).gap(8.0))
        .into_element();
        Element::WindowScaffold(WindowScaffold::new("Sheet Test", body))
    }

    fn sheet(&self, _ctx: &ViewContext<'_>) -> Option<Sheet<Msg>> {
        if !self.open {
            return None;
        }
        let content = Element::vstack(vec![
            Label::new("Sheet title")
                .id("sheet-title")
                .font_size(16.0)
                .style(LayoutStyle::default().width(240.0).height(22.0))
                .into_element(),
            Element::button("sheet-action", "Do it", Msg::SheetAction)
                .style(LayoutStyle::default().width(160.0).height(30.0))
                .into_element(),
            Element::button("sheet-close", "Close", Msg::Dismiss)
                .style(LayoutStyle::default().width(160.0).height(30.0))
                .into_element(),
        ])
        .style(LayoutStyle::default().width(240.0).gap(8.0))
        .into_element();
        Some(Sheet::new("demo-sheet", 300.0, content, Msg::Dismiss))
    }
}

fn none() -> Modifiers {
    Modifiers::default()
}

#[test]
fn sheet_takes_focus_hides_background_from_a11y_and_cycles_tab() {
    let mut harness = TestHarness::new(SheetApp::default());
    harness.click("open-sheet");
    assert!(harness.app().open);
    assert_eq!(harness.focus_id(), Some("sheet-action"));

    let snapshot = harness.accessibility_snapshot();
    let dialog = snapshot
        .nodes
        .iter()
        .find(|node| node.role == A11yRole::Dialog)
        .expect("sheet dialog");
    assert_eq!(snapshot.nodes[0].children, vec![dialog.node_id]);
    assert!(dialog.children.len() >= 3);
    let buttons: Vec<&str> = snapshot
        .nodes
        .iter()
        .filter(|node| node.role == A11yRole::Button)
        .map(|node| node.label.as_str())
        .collect();
    assert_eq!(buttons, vec!["Do it", "Close"]);
    assert!(
        !snapshot
            .nodes
            .iter()
            .any(|node| node.label.contains("Background") || node.label == "Open sheet")
    );

    let frame = harness.render();
    let texts: Vec<&str> = frame
        .paint_list
        .commands
        .iter()
        .filter_map(|command| match command {
            PaintCmd::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(texts.contains(&"Sheet title"));
    assert!(texts.contains(&"Background content"));

    harness.press_key(Key::Tab, none());
    assert_eq!(harness.focus_id(), Some("sheet-close"));
    harness.press_key(Key::Tab, none());
    assert_eq!(harness.focus_id(), Some("sheet-action"));
}

#[test]
fn sheet_closes_with_escape_close_button_and_backdrop_click() {
    let mut harness = TestHarness::new(SheetApp::default());
    harness.click("open-sheet");
    assert!(harness.app().open);
    harness.press_key(Key::Escape, none());
    assert!(!harness.app().open);
    assert!(harness.focus_id().is_none());
    let snapshot = harness.accessibility_snapshot();
    assert!(snapshot.nodes.iter().any(|node| node.label == "Open sheet"));
    assert!(
        !snapshot
            .nodes
            .iter()
            .any(|node| node.role == A11yRole::Dialog)
    );

    harness.click("open-sheet");
    assert!(harness.app().open);
    harness.click("sheet-close");
    assert!(!harness.app().open);

    harness.click("open-sheet");
    assert!(harness.app().open);
    harness.click_at(Point::new(2.0, 2.0));
    assert!(!harness.app().open);
}

#[test]
fn sheet_actions_work_and_background_clicks_are_blocked() {
    let mut harness = TestHarness::new(SheetApp::default());
    harness.click("open-sheet");
    harness.click("sheet-action");
    assert_eq!(harness.app().sheet_clicks, 1);
    assert!(harness.app().open);

    let snapshot = harness.accessibility_snapshot();
    let action = snapshot
        .nodes
        .iter()
        .find(|node| node.role == A11yRole::Button && node.label == "Do it")
        .expect("sheet action");
    assert!(harness.perform_a11y_action(action.node_id, A11yAction::Click));
    assert_eq!(harness.app().sheet_clicks, 2);

    harness.click("sheet-close");
    assert!(!harness.app().open);
    let background = harness.rect("bg-action");
    harness.click_at(Point::new(
        background.x + background.width * 0.5,
        background.y + background.height * 0.5,
    ));
    assert_eq!(harness.app().background_clicks, 1);

    harness.click("open-sheet");
    let background = harness.rect("bg-action");
    let before = harness.app().background_clicks;
    harness.click_at(Point::new(
        background.x + background.width * 0.5,
        background.y + background.height * 0.5,
    ));
    assert_eq!(harness.app().background_clicks, before);
}
