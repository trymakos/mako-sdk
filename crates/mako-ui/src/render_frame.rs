use crate::MakoApp;
use crate::paint::compute_dirty_rects;
use crate::paint_build::{InteractionState, build_paint_list};
use crate::runtime::{FrameOutput, UiSession};

impl<A: MakoApp> UiSession<A> {
    /// Builds the current frame's `PaintList`, localized dirty rects, and any needed window resize.
    pub fn render_frame(&mut self) -> FrameOutput {
        let prev_size = self.last_paint.as_ref().map(|p| p.size);
        let inline_popup = if self.popup_is_external() {
            None
        } else {
            self.open_menu()
        };
        let inline_submenu = if inline_popup.is_some() {
            self.open_submenu()
        } else {
            None
        };
        let tree = self.resolved_tree();
        let state = InteractionState {
            active_window: self.active_window,
            hovered_button: self.hovered_button.as_deref(),
            pressed_button: self.pressed_button.as_deref(),
            hovered_traffic: self.hovered_traffic,
            pressed_traffic: self.pressed_traffic,
            inline_popup,
            inline_submenu,
            hovered_menu_row: self.hovered_menu_row,
            hovered_submenu_row: self.hovered_submenu_row,
            anim: &self.anim,
            live_window_size: self.window_size(),
            sidebar_t: self.anim.sidebar_t.value,
            focused_button: self.focus_id.as_deref(),
            field_edit: self.field_edit_view(),
        };
        let paint_list = build_paint_list(tree, self.theme(), &state);
        let dirty_rects = compute_dirty_rects(self.last_paint.as_ref(), &paint_list);
        let shadow_dirty = match &self.last_paint {
            None => true,
            Some(prev) => {
                prev.size != paint_list.size || prev.commands.first() != paint_list.commands.first()
            }
        };
        let resize_window_to = match prev_size {
            Some(old) if old != paint_list.size => Some(paint_list.size),
            None => Some(paint_list.size),
            _ => None,
        };
        self.last_paint = Some(paint_list.clone());
        FrameOutput {
            paint_list,
            dirty_rects,
            shadow_dirty,
            resize_window_to,
            animating: self.is_animating(),
        }
    }
}
