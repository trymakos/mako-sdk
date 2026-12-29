use mako_core::Point;

use crate::MakoApp;
use crate::events::{Command, Key, KeyEvent, MenuItem, Modifiers, PopupAnchor, TrafficButton};
use crate::resolved::ResolvedKind;
use crate::runtime::{ActivePopup, UiSession};

impl<A: MakoApp> UiSession<A> {
    pub fn handle_scroll(&mut self, point: Point, delta_lines: f32) -> bool {
        if self.resolved_tree().sheet.is_some() {
            return false;
        }
        let tree = self.resolved_tree();
        let Some(vp) = tree.sidebar_viewport else {
            return false;
        };
        if !vp.contains(point) || tree.sidebar_max_scroll <= 0.5 {
            return false;
        }
        let target =
            (self.anim.scroll_y.target - delta_lines * 36.0).clamp(0.0, tree.sidebar_max_scroll);
        if !self.anim.set_scroll_target(target) {
            return false;
        }
        self.relayout();
        true
    }

    pub fn handle_pointer_leave(&mut self) -> bool {
        let prev_h = self.hovered_button.clone();
        let changed = self.hovered_button.is_some()
            || self.hovered_traffic.is_some()
            || self.hovered_menu_row.is_some();
        self.hovered_button = None;
        self.hovered_traffic = None;
        self.hovered_menu_row = None;
        self.anim.sync_button_targets(
            prev_h.as_deref(),
            None,
            self.pressed_button.as_deref(),
            self.pressed_button.as_deref(),
        );
        self.sync_sidebar_pill();
        changed
    }

    pub fn handle_pointer_move(&mut self, point: Point) -> bool {
        if !self.external_popup
            && let Some(menu) = self.open_menu()
        {
            let new_row = menu.rows.iter().position(|(r, item)| {
                matches!(item, MenuItem::Action { enabled: true, .. }) && r.contains(point)
            });
            let changed = self.hovered_menu_row != new_row;
            self.hovered_menu_row = new_row;
            return changed;
        }
        if self.drag_slider_to(point) {
            return true;
        }
        let next_traffic = self.resolved_tree().hit_traffic_light(point);
        let next_btn = if next_traffic.is_some() {
            None
        } else {
            self.resolved_tree().hit_button(point).map(|(id, _)| id)
        };
        let changed = self.hovered_traffic != next_traffic || self.hovered_button != next_btn;
        let prev_h = self.hovered_button.clone();
        self.hovered_traffic = next_traffic;
        self.hovered_button = next_btn;
        if changed {
            self.anim.sync_button_targets(
                prev_h.as_deref(),
                self.hovered_button.as_deref(),
                self.pressed_button.as_deref(),
                self.pressed_button.as_deref(),
            );
            self.sync_sidebar_pill();
        }
        changed
    }

    pub fn handle_left_down(&mut self, point: Point) -> bool {
        if self.handle_sheet_click(point) {
            return true;
        }
        if !self.external_popup
            && let Some(menu) = self.open_menu()
        {
            if let Some((idx, _)) = menu.rows.iter().enumerate().find(|(_, (r, item))| {
                matches!(item, MenuItem::Action { enabled: true, .. }) && r.contains(point)
            }) {
                return self.select_popup_row(idx);
            }
            self.dismiss_popup();
            return true;
        }
        if self.focus_text_field_at(point) {
            return true;
        }
        if self.focus_slider_at(point) {
            return true;
        }
        if let Some(traffic) = self.resolved_tree().hit_traffic_light(point) {
            let prev_p = self.pressed_button.take();
            self.pressed_traffic = Some(traffic);
            self.anim.sync_button_targets(
                self.hovered_button.as_deref(),
                self.hovered_button.as_deref(),
                prev_p.as_deref(),
                None,
            );
            return true;
        }
        let hit = self.resolved_tree().hit_button(point).map(|(id, _)| id);
        let changed = self.pressed_button != hit || self.pressed_traffic.is_some();
        let prev_p = self.pressed_button.clone();
        self.pressed_traffic = None;
        self.pressed_button = hit;
        if changed {
            self.anim.sync_button_targets(
                self.hovered_button.as_deref(),
                self.hovered_button.as_deref(),
                prev_p.as_deref(),
                self.pressed_button.as_deref(),
            );
        }
        changed
    }

    pub fn handle_left_up(&mut self, point: Point) -> bool {
        if self.release_slider() {
            return true;
        }
        if let Some(pressed_t) = self.pressed_traffic.take() {
            if self.resolved_tree().hit_traffic_light(point) == Some(pressed_t) {
                match pressed_t {
                    TrafficButton::Close => self.pending_commands.push(Command::Quit),
                    TrafficButton::Minimize => self.pending_commands.push(Command::Minimize),
                    TrafficButton::Zoom => {}
                }
            }
            return true;
        }
        let Some(pressed) = self.pressed_button.take() else {
            return false;
        };
        self.anim.sync_button_targets(
            self.hovered_button.as_deref(),
            self.hovered_button.as_deref(),
            Some(pressed.as_str()),
            None,
        );
        if let Some(hit) = self.resolved_tree().hit_button_full(point)
            && hit.id == pressed
        {
            if let Some(menu) = hit.opens_menu {
                self.active_popup = Some(ActivePopup {
                    anchor: PopupAnchor::BelowRect(hit.rect),
                    menu,
                });
                self.hovered_menu_row = None;
            } else {
                let is_list_item = self.resolved_tree().nodes.iter().any(|node| {
                    matches!(
                        &node.kind,
                        ResolvedKind::Button { id, list_item: Some(_), .. } if id == &hit.id
                    )
                });
                if is_list_item {
                    self.focus_id = Some(hit.id.clone());
                    self.sync_text_edit_with_focus();
                }
                self.dispatch(hit.on_press);
            }
        }
        true
    }

    pub fn handle_right_click(&mut self, point: Point) -> bool {
        if self.handle_sheet_click(point) {
            return true;
        }
        if self.resolved_tree().sheet.is_some() {
            return true;
        }
        let Some(menu) = self.resolved_tree().context_menu.clone() else {
            return false;
        };
        if menu.items.is_empty() {
            return false;
        }
        let prev_p = self.pressed_button.take();
        self.pressed_traffic = None;
        self.anim.sync_button_targets(
            self.hovered_button.as_deref(),
            self.hovered_button.as_deref(),
            prev_p.as_deref(),
            None,
        );
        self.active_popup = Some(ActivePopup {
            anchor: PopupAnchor::Cursor(point),
            menu,
        });
        self.hovered_menu_row = None;
        true
    }

    pub fn handle_key(&mut self, event: KeyEvent) -> bool {
        if self.active_popup.is_none()
            && event.key == Key::Escape
            && self.resolved_tree().sheet.is_some()
        {
            if let Some(msg) = self.sheet_dismiss.clone() {
                self.dispatch(msg);
            }
            return true;
        }
        if self.active_popup.is_some() {
            match event.key {
                Key::Escape => return self.dismiss_popup(),
                Key::ArrowDown => return self.step_popup_focus(1),
                Key::ArrowUp => return self.step_popup_focus(-1),
                Key::Enter => {
                    if let Some(idx) = self.hovered_menu_row {
                        return self.select_popup_row(idx);
                    }
                    return self.dismiss_popup();
                }
                _ => {}
            }
        }
        if self.active_popup.is_none() && self.handle_text_key(&event) {
            return true;
        }
        if self.active_popup.is_none() && self.handle_slider_key(&event) {
            return true;
        }
        if self.active_popup.is_none() && self.handle_list_key(&event) {
            return true;
        }
        if event.key == Key::Tab
            && !event.modifiers.ctrl
            && !event.modifiers.alt
            && !event.modifiers.meta
        {
            return self.move_focus(!event.modifiers.shift);
        }
        let is_activate = matches!(event.key, Key::Enter)
            || matches!(&event.key, Key::Character(text) if text == " ");
        if is_activate
            && !event.modifiers.ctrl
            && !event.modifiers.alt
            && !event.modifiers.meta
            && self.activate_focused_button()
        {
            return true;
        }
        if let Some(msg) = self.menu_accelerator(&event) {
            self.dismiss_popup();
            self.dispatch(msg);
            return true;
        }
        if let Some(msg) = self.app.on_key(event) {
            self.dismiss_popup();
            self.dispatch(msg);
            return true;
        }
        false
    }

    pub fn handle_paste(&mut self, text: String) -> bool {
        if let Some(msg) = self.app.on_paste(text) {
            self.dispatch(msg);
            return true;
        }
        false
    }

    /// Delivers a native file-dialog result to the app. `None` path means cancelled.
    pub fn handle_file_result(&mut self, id: &str, path: Option<String>) -> bool {
        if let Some(msg) = self.app.on_file_result(id, path) {
            self.dispatch(msg);
            return true;
        }
        false
    }

    fn step_popup_focus(&mut self, delta: isize) -> bool {
        let Some(popup) = &self.active_popup else {
            return false;
        };
        let enabled: Vec<usize> = popup
            .menu
            .items
            .iter()
            .enumerate()
            .filter_map(|(i, it)| matches!(it, MenuItem::Action { enabled: true, .. }).then_some(i))
            .collect();
        if enabled.is_empty() {
            return false;
        }
        let next = match self
            .hovered_menu_row
            .and_then(|c| enabled.iter().position(|&i| i == c))
        {
            None => {
                if delta > 0 {
                    enabled[0]
                } else {
                    *enabled.last().unwrap()
                }
            }
            Some(pos) => {
                enabled[(pos as isize + delta).rem_euclid(enabled.len() as isize) as usize]
            }
        };
        self.hovered_menu_row = Some(next);
        true
    }

    fn handle_list_key(&mut self, event: &KeyEvent) -> bool {
        if event.modifiers != Modifiers::default() {
            return false;
        }
        let Some(focused) = self.focus_id.clone() else {
            return false;
        };
        let Some((list_id, index, count)) =
            self.resolved_tree()
                .nodes
                .iter()
                .find_map(|node| match &node.kind {
                    ResolvedKind::Button {
                        id,
                        list_item: Some(meta),
                        ..
                    } if id == &focused => Some((meta.list_id.clone(), meta.index, meta.count)),
                    _ => None,
                })
        else {
            return false;
        };
        let target = match event.key {
            Key::ArrowUp => index.checked_sub(1),
            Key::ArrowDown => (index + 1 < count).then_some(index + 1),
            Key::Home => Some(0),
            Key::End => count.checked_sub(1),
            _ => return false,
        };
        let Some(target) = target else {
            return true;
        };
        if target == index {
            return true;
        }
        let next = self
            .resolved_tree()
            .nodes
            .iter()
            .find_map(|node| match &node.kind {
                ResolvedKind::Button {
                    id,
                    list_item: Some(meta),
                    disabled,
                    on_press,
                    ..
                } if !*disabled && meta.list_id == list_id && meta.index == target => {
                    Some((id.clone(), on_press.clone()))
                }
                _ => None,
            });
        if let Some((id, message)) = next {
            self.focus_id = Some(id);
            self.sync_text_edit_with_focus();
            self.dispatch(message);
        }
        true
    }

    /// Matches enabled menu accelerators from the open popup or the current frame.
    fn handle_sheet_click(&mut self, point: Point) -> bool {
        let outside = self
            .resolved_tree()
            .sheet
            .as_ref()
            .is_some_and(|sheet| !sheet.bounds.contains(point));
        if !outside {
            return false;
        }
        if let Some(msg) = self.sheet_dismiss.clone() {
            self.dispatch(msg);
        }
        true
    }

    fn menu_accelerator(&self, event: &KeyEvent) -> Option<A::Message> {
        if self.resolved_tree().sheet.is_some() {
            return None;
        }
        if let Some(popup) = &self.active_popup
            && let Some(message) = popup.menu.accelerator(event)
        {
            return Some(message);
        }
        let tree = self.resolved_tree();
        if let Some(menu) = &tree.context_menu
            && let Some(message) = menu.accelerator(event)
        {
            return Some(message);
        }
        tree.nodes
            .iter()
            .filter(|node| node.rect.width > 0.0 && node.rect.height > 0.0)
            .find_map(|node| match &node.kind {
                ResolvedKind::Button {
                    opens_menu: Some(menu),
                    ..
                } => menu.accelerator(event),
                _ => None,
            })
    }
}
