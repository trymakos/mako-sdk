#![forbid(unsafe_code)]

//! Headless UI test harness for verifying Mako apps without opening real windows.

mod snapshot;

/// Fixed clock used by the headless harness unless a test injects another value.
pub const TEST_NOW_UNIX_S: i64 = 1_700_000_000;

use std::path::Path;

use mako_core::{
    Color, ColorMode, Locale, MotionPreference, Point, QualityTier, Rect, Size, ThemeId,
};
use mako_theme::ThemeSpec;
use mako_ui::{
    A11yAction, A11ySnapshot, Command, FrameOutput, HitZone, Key, KeyEvent, MakoApp, MenuItem,
    Modifiers, TrafficButton, UiSession,
};

/// Drives any `MakoApp` completely in memory for fast, non-intrusive TDD.
pub struct TestHarness<A: MakoApp> {
    session: UiSession<A>,
}

impl<A: MakoApp> TestHarness<A> {
    pub fn new(app: A) -> Self {
        let mut session = UiSession::new(
            app,
            ThemeId::GoldenGate,
            ColorMode::Dark,
            QualityTier::Balanced,
            Locale::EnUs,
        );
        session.set_motion_preference(MotionPreference::Reduced);
        session.set_now_unix_s(TEST_NOW_UNIX_S);
        Self { session }
    }

    pub fn set_motion_preference(&mut self, pref: MotionPreference) {
        self.session.set_motion_preference(pref);
    }

    pub fn is_animating(&self) -> bool {
        self.session.is_animating()
    }

    pub fn step_animations(&mut self, dt_secs: f32) -> bool {
        self.session.step_animations(dt_secs)
    }

    /// Advances active springs at 120 Hz until settled; returns the number of frames animated.
    pub fn settle_animations(&mut self) -> usize {
        let mut frames = 0;
        while self.session.step_animations(1.0 / 120.0) {
            frames += 1;
            assert!(frames < 360, "animations failed to settle within 3 seconds");
        }
        frames
    }

    pub fn app(&self) -> &A {
        self.session.app()
    }

    pub fn theme(&self) -> &ThemeSpec {
        self.session.theme()
    }

    pub fn window_size(&self) -> Size {
        self.session.window_size()
    }

    pub fn set_window_size(&mut self, size: Size) {
        self.session.set_window_size(size);
    }

    pub fn is_user_resized(&self) -> bool {
        self.session.is_user_resized()
    }

    pub fn header_rect(&self) -> Rect {
        self.session.resolved_tree().header_rect
    }

    pub fn hit_zone(&self, point: Point) -> HitZone {
        self.session.hit_zone(point)
    }

    pub fn traffic_light_rect(&self, button: TrafficButton) -> Rect {
        self.session.resolved_tree().traffic_light_rect(button)
    }

    pub fn click_traffic_light(&mut self, button: TrafficButton) {
        let r = self.traffic_light_rect(button);
        let c = Point::new(r.x + r.width * 0.5, r.y + r.height * 0.5);
        assert!(self.session.handle_left_down(c));
        assert!(self.session.handle_left_up(c));
    }

    pub fn set_theme(&mut self, id: ThemeId) {
        self.session.set_theme(id);
    }

    pub fn set_color_mode(&mut self, mode: ColorMode) {
        self.session.set_color_mode(mode);
    }

    pub fn set_locale(&mut self, locale: Locale) {
        self.session.set_locale(locale);
    }

    pub fn set_now_unix_s(&mut self, now: i64) {
        self.session.set_now_unix_s(now);
    }

    pub fn now_unix_s(&self) -> i64 {
        self.session.now_unix_s()
    }

    pub fn rect(&self, id: &str) -> Rect {
        self.session
            .resolved_tree()
            .rect_by_id(id)
            .unwrap_or_else(|| panic!("expected UI node with id `{id}`"))
    }

    pub fn has_node(&self, id: &str) -> bool {
        self.session.resolved_tree().rect_by_id(id).is_some()
    }

    pub fn set_active(&mut self, active: bool) {
        self.session.set_active(active);
    }

    pub fn scroll_at(&mut self, point: Point, delta_lines: f32) -> bool {
        self.session.handle_scroll(point, delta_lines)
    }

    pub fn sidebar_max_scroll(&self) -> f32 {
        self.session.sidebar_max_scroll()
    }

    pub fn scroll_offset(&self, id: &str) -> f32 {
        self.session.scroll_offset(id)
    }

    pub fn scroll_max(&self, id: &str) -> f32 {
        self.session.scroll_max(id)
    }

    pub fn click(&mut self, id: &str) {
        let rect = self.rect(id);
        let center = Point::new(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5);
        assert!(self.session.handle_left_down(center), "left down on `{id}`");
        assert!(self.session.handle_left_up(center), "left up on `{id}`");
    }

    pub fn click_at(&mut self, point: Point) {
        let _ = self.session.handle_left_down(point);
        let _ = self.session.handle_left_up(point);
    }

    pub fn right_click_at(&mut self, point: Point) {
        assert!(
            self.session.handle_right_click(point),
            "expected canonical ContextMenu to open"
        );
    }

    pub fn right_click_node(&mut self, id: &str) {
        let rect = self.rect(id);
        self.right_click_at(Point::new(
            rect.x + rect.width * 0.5,
            rect.y + rect.height * 0.5,
        ));
    }

    pub fn menu_item_ids(&self) -> Vec<String> {
        let Some(menu) = self.session.open_menu() else {
            return Vec::new();
        };
        menu.rows
            .into_iter()
            .filter_map(|(_, item)| match item {
                MenuItem::Action { id, .. } | MenuItem::Submenu { id, .. } => Some(id),
                MenuItem::Separator => None,
            })
            .collect()
    }

    pub fn click_menu_item(&mut self, target_id: &str) {
        let menu = self
            .session
            .open_menu()
            .expect("expected ContextMenu to be open");
        let row_rect = menu
            .rows
            .iter()
            .find_map(|(r, item)| match item {
                MenuItem::Action { id, .. } if id == target_id => Some(*r),
                _ => None,
            })
            .unwrap_or_else(|| panic!("expected ContextMenu item `{target_id}`"));
        let center = Point::new(
            row_rect.x + row_rect.width * 0.5,
            row_rect.y + row_rect.height * 0.5,
        );
        assert!(self.session.handle_left_down(center));
    }

    pub fn menu_row_rect(&self, id: &str) -> Option<Rect> {
        let menu = self.session.open_menu()?;
        menu.rows.iter().find_map(|(rect, item)| match item {
            MenuItem::Action { id: item_id, .. } | MenuItem::Submenu { id: item_id, .. }
                if item_id == id =>
            {
                Some(*rect)
            }
            _ => None,
        })
    }

    pub fn submenu_row_rect(&self, id: &str) -> Option<Rect> {
        let submenu = self.session.open_submenu()?;
        submenu.rows.iter().find_map(|(rect, item)| match item {
            MenuItem::Action { id: item_id, .. } if item_id == id => Some(*rect),
            _ => None,
        })
    }

    pub fn press_key(&mut self, key: Key, modifiers: Modifiers) {
        let _ = self.session.handle_key(KeyEvent { key, modifiers });
    }

    pub fn accessibility_snapshot(&self) -> A11ySnapshot {
        self.session.accessibility_snapshot()
    }

    pub fn perform_a11y_action(&mut self, node_id: u64, action: A11yAction) -> bool {
        self.session.perform_a11y_action(node_id, action)
    }

    pub fn focus_id(&self) -> Option<&str> {
        self.session.focus_id()
    }

    pub fn paste(&mut self, text: impl Into<String>) {
        let _ = self.session.handle_clipboard_text(text.into());
    }

    pub fn set_ime_preedit(&mut self, text: impl Into<String>) -> bool {
        self.session.set_ime_preedit(text.into())
    }

    pub fn commit_ime_text(&mut self, text: impl Into<String>) -> bool {
        let text = text.into();
        self.session.commit_ime_text(&text)
    }

    pub fn cancel_ime_preedit(&mut self) -> bool {
        self.session.cancel_ime_preedit()
    }

    pub fn ime_preedit(&self) -> Option<&str> {
        self.session.ime_preedit()
    }

    pub fn handle_file_result(&mut self, id: &str, path: Option<String>) -> bool {
        self.session.handle_file_result(id, path)
    }

    pub fn a11y_set_value(&mut self, node_id: u64, value: &str) -> bool {
        self.session.a11y_set_value(node_id, value)
    }

    pub fn a11y_set_text_selection(&mut self, node_id: u64, anchor: usize, focus: usize) -> bool {
        self.session.a11y_set_text_selection(node_id, anchor, focus)
    }

    pub fn a11y_set_slider_value(&mut self, node_id: u64, value: f64) -> bool {
        self.session.a11y_set_slider_value(node_id, value)
    }

    pub fn a11y_step_slider(&mut self, node_id: u64, steps: f64) -> bool {
        self.session.a11y_step_slider(node_id, steps)
    }

    pub fn press_at(&mut self, point: Point) -> bool {
        self.session.handle_left_down(point)
    }

    pub fn release_at(&mut self, point: Point) -> bool {
        self.session.handle_left_up(point)
    }

    pub fn render(&mut self) -> FrameOutput {
        self.session.render_frame()
    }

    pub fn move_pointer(&mut self, point: Point) -> bool {
        self.session.handle_pointer_move(point)
    }

    pub fn hover(&mut self, id: &str) {
        let rect = self.rect(id);
        let center = Point::new(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5);
        let _ = self.session.handle_pointer_move(center);
    }

    pub fn hover_traffic_light(&mut self, button: TrafficButton) {
        let r = self.traffic_light_rect(button);
        let c = Point::new(r.x + r.width * 0.5, r.y + r.height * 0.5);
        let _ = self.session.handle_pointer_move(c);
    }

    pub fn press_down(&mut self, id: &str) {
        let rect = self.rect(id);
        let center = Point::new(rect.x + rect.width * 0.5, rect.y + rect.height * 0.5);
        let _ = self.session.handle_left_down(center);
    }

    /// Renders the full current window frame offline (with integrated shadow) and writes a PNG.
    pub fn write_snapshot_png(
        &mut self,
        scale: f32,
        backdrop: Color,
        path: impl AsRef<Path>,
    ) -> Result<(u32, u32), String> {
        self.session.invalidate_full_frame();
        let frame = self.session.render_frame();
        let margin = self.session.theme().chrome.shadow_margin;
        snapshot::write_window_snapshot_png(
            &frame.paint_list,
            margin,
            scale,
            backdrop,
            path.as_ref(),
        )
    }

    pub fn take_commands(&mut self) -> Vec<Command> {
        self.session.take_commands()
    }

    pub fn assert_menu_open(&self) {
        assert!(
            self.session.open_menu().is_some(),
            "expected canonical mako_ui::ContextMenu to be open"
        );
    }

    pub fn assert_menu_closed(&self) {
        assert!(
            self.session.open_menu().is_none(),
            "expected ContextMenu to be closed"
        );
    }

    /// Asserts that zero interactive buttons clip outside the window bounds.
    pub fn assert_no_clipped_buttons(&self) {
        let clipped = self.session.resolved_tree().clipped_buttons();
        assert!(
            clipped.is_empty(),
            "Buttons clipped outside window {:?}: {:?}",
            self.window_size(),
            clipped
        );
    }
}
