use mako_core::{Locale, Size};
use mako_test::TestHarness;
use mako_ui::{Command, Element, Label, LayoutStyle, MakoApp, ViewContext, WindowScaffold};

fn content() -> Element<()> {
    Element::vstack(vec![Label::new("Main content").into_element()])
        .id("content")
        .style(LayoutStyle::default().width(420.0))
        .into_element()
}

fn sidebar() -> Element<()> {
    Element::vstack(vec![Label::new("Sidebar").into_element()])
        .id("side")
        .style(LayoutStyle::default().width(180.0))
        .into_element()
}

fn inspector() -> Element<()> {
    Element::vstack(vec![Label::new("Inspector").into_element()])
        .id("inspector")
        .style(LayoutStyle::default().width(200.0))
        .into_element()
}

fn status_bar() -> Element<()> {
    Element::hstack(vec![
        Label::new("Ready")
            .id("status-text")
            .style(LayoutStyle::default().width(120.0))
            .into_element(),
    ])
    .id("status")
    .style(LayoutStyle::default().height(24.0))
    .into_element()
}

struct SlotsApp;

impl MakoApp for SlotsApp {
    type Message = ();

    fn title(&self, _locale: Locale) -> String {
        "Slots".into()
    }

    fn update(&mut self, _message: (), _now_unix_s: i64) -> Vec<Command> {
        Vec::new()
    }

    fn view(&self, _ctx: &ViewContext<'_>) -> Element<()> {
        Element::WindowScaffold(
            WindowScaffold::new("Slots", content())
                .sidebar(180.0, sidebar())
                .inspector(inspector())
                .status_bar(status_bar()),
        )
    }
}

struct PlainApp;

impl MakoApp for PlainApp {
    type Message = ();

    fn title(&self, _locale: Locale) -> String {
        "Plain".into()
    }

    fn update(&mut self, _message: (), _now_unix_s: i64) -> Vec<Command> {
        Vec::new()
    }

    fn view(&self, _ctx: &ViewContext<'_>) -> Element<()> {
        Element::WindowScaffold(WindowScaffold::new("Plain", content()).sidebar(180.0, sidebar()))
    }
}

#[test]
fn inspector_sits_right_of_content_and_status_bar_below_both() {
    let mut harness = TestHarness::new(SlotsApp);
    harness.set_window_size(Size::new(900.0, 600.0));
    harness.settle_animations();

    let content = harness.rect("content");
    let inspector = harness.rect("inspector");
    let status = harness.rect("status");
    assert!((content.width - 420.0).abs() < 1.0, "{content:?}");
    assert!(inspector.x >= content.x + content.width - 1.0);
    assert!((inspector.width - 200.0).abs() < 1.0, "{inspector:?}");
    assert!(status.y >= content.y + content.height - 1.0);
    assert!(status.x <= content.x + 1.0);
    assert!(status.x + status.width >= inspector.x + inspector.width - 1.0);
    assert!(status.height >= 23.0, "{status:?}");

    let snapshot = harness.accessibility_snapshot();
    for label in ["Sidebar", "Main content", "Inspector", "Ready"] {
        assert!(
            snapshot.nodes.iter().any(|node| node.label == label),
            "missing {label}"
        );
    }
}

#[test]
fn scaffold_without_slots_keeps_content_direct_in_main_column() {
    let mut harness = TestHarness::new(PlainApp);
    harness.set_window_size(Size::new(900.0, 600.0));
    harness.settle_animations();

    let content = harness.rect("content");
    assert!((content.width - 420.0).abs() < 1.0, "{content:?}");
    assert!(!harness.has_node("inspector"));
    assert!(!harness.has_node("status"));
    let snapshot = harness.accessibility_snapshot();
    assert!(!snapshot.nodes.iter().any(|node| node.label == "Inspector"));
}
