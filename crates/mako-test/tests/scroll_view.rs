use mako_core::{Locale, Point};
use mako_test::TestHarness;
use mako_ui::{Command, Element, LayoutStyle, MakoApp, PaintCmd, ViewContext, WindowScaffold};

struct ScrollApp {
    clicks: Vec<usize>,
    row_count: usize,
}

impl Default for ScrollApp {
    fn default() -> Self {
        Self {
            clicks: Vec::new(),
            row_count: 10,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Msg {
    Click(usize),
}

impl MakoApp for ScrollApp {
    type Message = Msg;

    fn title(&self, _locale: Locale) -> String {
        "Scroll Test".into()
    }

    fn update(&mut self, message: Msg, _now_unix_s: i64) -> Vec<Command> {
        match message {
            Msg::Click(index) => self.clicks.push(index),
        }
        Vec::new()
    }

    fn view(&self, _ctx: &ViewContext<'_>) -> Element<Msg> {
        let rows: Vec<Element<Msg>> = (0..self.row_count)
            .map(|i| {
                Element::button(format!("row-{i}"), format!("Row {i}"), Msg::Click(i))
                    .style(LayoutStyle::default().height(30.0))
                    .into_element()
            })
            .collect();
        let scroll = Element::scroll_view(
            "items-scroll",
            Element::vstack(rows)
                .style(LayoutStyle::default().gap(4.0))
                .into_element(),
        )
        .style(LayoutStyle::default().width(220.0).height(120.0))
        .into_element();
        Element::WindowScaffold(WindowScaffold::new(
            "Scroll Test",
            Element::vstack(vec![scroll])
                .style(LayoutStyle::default().gap(8.0))
                .into_element(),
        ))
    }
}

#[test]
fn scroll_view_scrolls_content_clamps_bounds_and_emits_clip_and_scrollbar() {
    let mut harness = TestHarness::new(ScrollApp::default());
    let viewport = harness.rect("items-scroll");
    assert!((viewport.height - 120.0).abs() < 1.0);
    assert_eq!(harness.scroll_offset("items-scroll"), 0.0);
    let max_scroll = harness.scroll_max("items-scroll");
    assert!(
        max_scroll > 180.0,
        "expected scrollable overflow, got {max_scroll}"
    );
    harness.assert_no_clipped_buttons();

    let row0_before = harness.rect("row-0");
    let center = Point::new(
        viewport.x + viewport.width * 0.5,
        viewport.y + viewport.height * 0.5,
    );

    assert!(harness.scroll_at(center, -2.0));
    let offset = harness.scroll_offset("items-scroll");
    assert!(offset > 0.0 && offset < max_scroll);
    let row0_after = harness.rect("row-0");
    assert!((row0_before.y - row0_after.y - offset).abs() < 0.5);

    // Clamp at bottom
    assert!(harness.scroll_at(center, -50.0));
    assert!((harness.scroll_offset("items-scroll") - max_scroll).abs() < 0.5);
    assert!(
        !harness.scroll_at(center, -5.0),
        "scrolling past bottom returns false"
    );

    let frame = harness.render();
    let has_clip = frame.paint_list.commands.iter().any(
        |cmd| matches!(cmd, PaintCmd::PushClip(r) if (r.height - viewport.height).abs() < 1.0),
    );
    let has_bar = frame
        .paint_list
        .commands
        .iter()
        .any(|cmd| matches!(cmd, PaintCmd::OverlayScrollbar { max_scroll: m, .. } if *m > 1.0));
    assert!(has_clip, "expected PushClip for ScrollView viewport");
    assert!(
        has_bar,
        "expected OverlayScrollbar for overflowing ScrollView"
    );

    // Off-screen top row must be culled from painted labels
    let painted_row0 = frame
        .paint_list
        .commands
        .iter()
        .any(|cmd| matches!(cmd, PaintCmd::Text { text, .. } if text == "Row 0"));
    let painted_row9 = frame
        .paint_list
        .commands
        .iter()
        .any(|cmd| matches!(cmd, PaintCmd::Text { text, .. } if text == "Row 9"));
    assert!(!painted_row0, "scrolled-out row-0 should be culled");
    assert!(painted_row9, "visible row-9 should be painted");

    // Clamp back to top
    assert!(harness.scroll_at(center, 50.0));
    assert_eq!(harness.scroll_offset("items-scroll"), 0.0);
    assert!(
        !harness.scroll_at(center, 5.0),
        "scrolling above top returns false"
    );
}

#[test]
fn scroll_view_blocks_hits_outside_viewport_and_allows_visible_clicks() {
    let mut harness = TestHarness::new(ScrollApp::default());
    let viewport = harness.rect("items-scroll");
    let center = Point::new(
        viewport.x + viewport.width * 0.5,
        viewport.y + viewport.height * 0.5,
    );

    // row-9 starts below the viewport and must not be clickable
    let row9_initial = harness.rect("row-9");
    assert!(row9_initial.y >= viewport.bottom());
    harness.click_at(Point::new(
        row9_initial.x + row9_initial.width * 0.5,
        row9_initial.y + row9_initial.height * 0.5,
    ));
    assert!(
        harness.app().clicks.is_empty(),
        "off-screen row inside ScrollView must ignore clicks"
    );

    // row-0 is visible and clickable
    harness.click("row-0");
    assert_eq!(harness.app().clicks, vec![0]);

    // Scroll to bottom: row-9 becomes clickable, row-0 is now above viewport and ignored
    assert!(harness.scroll_at(center, -50.0));
    let row0_scrolled = harness.rect("row-0");
    assert!(row0_scrolled.bottom() <= viewport.y);
    harness.click_at(Point::new(
        row0_scrolled.x + row0_scrolled.width * 0.5,
        row0_scrolled.y + row0_scrolled.height * 0.5,
    ));
    assert_eq!(harness.app().clicks, vec![0]);

    harness.click("row-9");
    assert_eq!(harness.app().clicks, vec![0, 9]);
}

#[test]
fn scroll_view_settles_with_zero_idle_dirty_rects() {
    let mut harness = TestHarness::new(ScrollApp::default());
    let viewport = harness.rect("items-scroll");
    let center = Point::new(
        viewport.x + viewport.width * 0.5,
        viewport.y + viewport.height * 0.5,
    );
    assert!(harness.scroll_at(center, -2.0));
    let first = harness.render();
    assert!(!first.dirty_rects.is_empty());
    assert!(!harness.is_animating());

    let idle = harness.render();
    assert!(
        idle.dirty_rects.is_empty(),
        "idle frame must emit 0 dirty rects"
    );
}

#[test]
fn scroll_view_exposes_only_visible_rows_in_accessibility_snapshot() {
    let mut harness = TestHarness::new(ScrollApp::default());
    let viewport = harness.rect("items-scroll");
    let center = Point::new(
        viewport.x + viewport.width * 0.5,
        viewport.y + viewport.height * 0.5,
    );

    let initial_labels: Vec<String> = harness
        .accessibility_snapshot()
        .nodes
        .into_iter()
        .map(|n| n.label)
        .collect();
    assert!(initial_labels.iter().any(|l| l == "Row 0"));
    assert!(!initial_labels.iter().any(|l| l == "Row 9"));

    assert!(harness.scroll_at(center, -50.0));
    let scrolled_labels: Vec<String> = harness
        .accessibility_snapshot()
        .nodes
        .into_iter()
        .map(|n| n.label)
        .collect();
    assert!(!scrolled_labels.iter().any(|l| l == "Row 0"));
    assert!(scrolled_labels.iter().any(|l| l == "Row 9"));
}
