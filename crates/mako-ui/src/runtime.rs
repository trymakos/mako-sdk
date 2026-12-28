use mako_core::{ColorMode, Locale, Point, QualityTier, Rect, Size, ThemeId};
use mako_theme::ThemeSpec;

use crate::events::{
    Command, ContextMenu, HitZone, Key, KeyEvent, MenuItem, PopupAnchor, TrafficButton,
};
use crate::layout::resolve_tree;
use crate::paint::{PaintList, compute_dirty_rects};
use crate::paint_build::{InteractionState, build_paint_list};
use crate::popup_paint::build_popup_paint_list;
use crate::resolved::{MenuGeometry, ResolvedTree, resolve_popup};
use crate::{MakoApp, ViewContext};

/// Output produced when rendering a frame through `UiSession`.
#[derive(Debug, Clone)]
pub struct FrameOutput {
    pub paint_list: PaintList,
    pub dirty_rects: Vec<Rect>,
    pub shadow_dirty: bool,
    pub resize_window_to: Option<Size>,
}

struct ActivePopup<M> {
    anchor: PopupAnchor,
    menu: ContextMenu<M>,
}

/// Platform-agnostic UI runtime shared by `mako-platform` and `mako-test`.
pub struct UiSession<A: MakoApp> {
    app: A,
    theme: ThemeSpec,
    locale: Locale,
    window_size: Size,
    user_resized: bool,
    active_window: bool,
    external_popup: bool,
    hovered_button: Option<String>,
    pressed_button: Option<String>,
    hovered_traffic: Option<TrafficButton>,
    pressed_traffic: Option<TrafficButton>,
    sidebar_scroll: f32,
    active_popup: Option<ActivePopup<A::Message>>,
    hovered_menu_row: Option<usize>,
    last_tree: Option<ResolvedTree<A::Message>>,
    last_paint: Option<PaintList>,
    pending_commands: Vec<Command>,
}

impl<A: MakoApp> UiSession<A> {
    pub fn new(
        app: A,
        theme_id: ThemeId,
        mode: ColorMode,
        quality: QualityTier,
        locale: Locale,
    ) -> Self {
        let theme = ThemeSpec::resolve(theme_id, mode, quality);
        let mut session = Self {
            app,
            theme,
            locale,
            window_size: Size::ZERO,
            user_resized: false,
            active_window: true,
            external_popup: false,
            hovered_button: None,
            pressed_button: None,
            hovered_traffic: None,
            pressed_traffic: None,
            sidebar_scroll: 0.0,
            active_popup: None,
            hovered_menu_row: None,
            last_tree: None,
            last_paint: None,
            pending_commands: Vec::new(),
        };
        session.relayout();
        session
    }

    pub fn app(&self) -> &A {
        &self.app
    }

    pub fn app_mut(&mut self) -> &mut A {
        &mut self.app
    }

    pub fn theme(&self) -> &ThemeSpec {
        &self.theme
    }

    pub fn locale(&self) -> Locale {
        self.locale
    }

    pub fn set_locale(&mut self, locale: Locale) {
        self.locale = locale;
        self.relayout();
    }

    /// Tells `UiSession` that the platform host renders open popups in a separate floating window.
    pub fn set_external_popup(&mut self, enabled: bool) {
        self.external_popup = enabled;
    }

    pub fn set_active(&mut self, active: bool) -> bool {
        let mut changed = self.active_window != active;
        self.active_window = active;
        if !active {
            if !self.external_popup && self.dismiss_popup() {
                changed = true;
            }
            changed |= self.cancel_pointer_press();
        }
        changed
    }

    pub fn cancel_pointer_press(&mut self) -> bool {
        let changed = self.pressed_button.is_some() || self.pressed_traffic.is_some();
        self.pressed_button = None;
        self.pressed_traffic = None;
        changed
    }

    pub fn is_active(&self) -> bool {
        self.active_window
    }

    pub fn title(&self) -> String {
        self.app.title(self.locale)
    }

    pub fn window_size(&self) -> Size {
        self.window_size
    }

    pub fn sidebar_scroll(&self) -> f32 {
        self.sidebar_scroll
    }

    pub fn sidebar_max_scroll(&self) -> f32 {
        self.resolved_tree().sidebar_max_scroll
    }

    pub fn handle_scroll(&mut self, point: Point, delta_lines: f32) -> bool {
        let tree = self.resolved_tree();
        let Some(vp) = tree.sidebar_viewport else {
            return false;
        };
        if !vp.contains(point) || tree.sidebar_max_scroll <= 0.5 {
            return false;
        }
        let next = (self.sidebar_scroll - delta_lines * 32.0).clamp(0.0, tree.sidebar_max_scroll);
        if (next - self.sidebar_scroll).abs() < 0.25 {
            return false;
        }
        self.sidebar_scroll = next;
        self.relayout();
        true
    }

    pub fn resolved_tree(&self) -> &ResolvedTree<A::Message> {
        self.last_tree
            .as_ref()
            .expect("UiSession always has a resolved tree")
    }

    pub fn hit_zone(&self, point: Point) -> HitZone {
        self.resolved_tree()
            .hit_zone(point, self.active_popup.is_some())
    }

    /// Returns the currently open popup geometry (clamped to window when in-window, unclamped when external).
    pub fn open_menu(&self) -> Option<MenuGeometry<A::Message>> {
        let popup = self.active_popup.as_ref()?;
        resolve_popup(
            &popup.menu,
            popup.anchor,
            self.window_size,
            !self.external_popup,
        )
    }

    /// Returns the open popup's anchor and natural unclamped geometry for floating OS popup hosts.
    pub fn open_popup(&self) -> Option<(PopupAnchor, MenuGeometry<A::Message>)> {
        let popup = self.active_popup.as_ref()?;
        let geom = resolve_popup(&popup.menu, popup.anchor, self.window_size, false)?;
        Some((popup.anchor, geom))
    }

    /// Builds a standalone `PaintList` for rendering an external floating popup window.
    pub fn popup_paint_list(
        &self,
        geom: &MenuGeometry<A::Message>,
        hovered_row: Option<usize>,
    ) -> PaintList {
        build_popup_paint_list(geom, &self.theme, hovered_row)
    }

    pub fn select_popup_row(&mut self, index: usize) -> bool {
        let Some(popup) = self.active_popup.take() else {
            return false;
        };
        self.hovered_menu_row = None;
        if let Some(MenuItem::Action {
            enabled: true,
            on_select,
            ..
        }) = popup.menu.items.into_iter().nth(index)
        {
            self.dispatch(on_select);
        }
        true
    }

    pub fn dismiss_popup(&mut self) -> bool {
        self.hovered_menu_row = None;
        self.active_popup.take().is_some()
    }

    pub fn take_commands(&mut self) -> Vec<Command> {
        std::mem::take(&mut self.pending_commands)
    }

    pub fn set_theme(&mut self, id: ThemeId) {
        self.theme = ThemeSpec::resolve(id, self.theme.mode, self.theme.quality);
        self.user_resized = false;
        self.relayout();
    }

    pub fn set_color_mode(&mut self, mode: ColorMode) {
        self.theme = ThemeSpec::resolve(self.theme.id, mode, self.theme.quality);
        self.relayout();
    }

    pub fn set_quality(&mut self, quality: QualityTier) {
        self.theme = ThemeSpec::resolve(self.theme.id, self.theme.mode, quality);
        self.relayout();
    }

    pub fn set_window_size(&mut self, size: Size) {
        if size.width <= 0.0 || size.height <= 0.0 {
            return;
        }
        self.user_resized = true;
        self.window_size = size;
        self.relayout();
    }

    pub fn invalidate_full_frame(&mut self) {
        self.last_paint = None;
    }

    pub fn dispatch(&mut self, msg: A::Message) {
        let cmds = self.app.update(msg);
        for cmd in cmds {
            match cmd {
                Command::SetTheme(id) => {
                    self.theme = ThemeSpec::resolve(id, self.theme.mode, self.theme.quality);
                }
                Command::SetColorMode(mode) => {
                    self.theme = ThemeSpec::resolve(self.theme.id, mode, self.theme.quality);
                }
                Command::SetQuality(q) => {
                    self.theme = ThemeSpec::resolve(self.theme.id, self.theme.mode, q);
                }
                other => self.pending_commands.push(other),
            }
        }
        self.user_resized = false;
        self.relayout();
    }

    pub fn handle_pointer_leave(&mut self) -> bool {
        let changed = self.hovered_button.is_some()
            || self.hovered_traffic.is_some()
            || self.hovered_menu_row.is_some();
        self.hovered_button = None;
        self.hovered_traffic = None;
        self.hovered_menu_row = None;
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
        let next_traffic = self.resolved_tree().hit_traffic_light(point);
        let next_btn = if next_traffic.is_some() {
            None
        } else {
            self.resolved_tree().hit_button(point).map(|(id, _)| id)
        };
        let changed = self.hovered_traffic != next_traffic || self.hovered_button != next_btn;
        self.hovered_traffic = next_traffic;
        self.hovered_button = next_btn;
        changed
    }

    pub fn handle_left_down(&mut self, point: Point) -> bool {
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
        if let Some(traffic) = self.resolved_tree().hit_traffic_light(point) {
            self.pressed_traffic = Some(traffic);
            self.pressed_button = None;
            return true;
        }
        let hit = self.resolved_tree().hit_button(point).map(|(id, _)| id);
        let changed = self.pressed_button != hit || self.pressed_traffic.is_some();
        self.pressed_traffic = None;
        self.pressed_button = hit;
        changed
    }

    pub fn handle_left_up(&mut self, point: Point) -> bool {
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
                self.dispatch(hit.on_press);
            }
        }
        true
    }

    pub fn handle_right_click(&mut self, point: Point) -> bool {
        let Some(menu) = self.resolved_tree().context_menu.clone() else {
            return false;
        };
        if menu.items.is_empty() {
            return false;
        }
        self.pressed_button = None;
        self.pressed_traffic = None;
        self.active_popup = Some(ActivePopup {
            anchor: PopupAnchor::Cursor(point),
            menu,
        });
        self.hovered_menu_row = None;
        true
    }

    pub fn handle_key(&mut self, event: KeyEvent) -> bool {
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

    /// Builds the current frame's `PaintList`, localized dirty rects, and any needed window resize.
    pub fn render_frame(&mut self) -> FrameOutput {
        let prev_size = self.last_paint.as_ref().map(|p| p.size);
        let inline_popup = if self.external_popup {
            None
        } else {
            self.open_menu()
        };
        let tree = self.resolved_tree();
        let state = InteractionState {
            active_window: self.active_window,
            hovered_button: self.hovered_button.as_deref(),
            pressed_button: self.pressed_button.as_deref(),
            hovered_traffic: self.hovered_traffic,
            pressed_traffic: self.pressed_traffic,
            inline_popup,
            hovered_menu_row: self.hovered_menu_row,
        };
        let paint_list = build_paint_list(tree, &self.theme, &state);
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
        }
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

    fn relayout(&mut self) {
        let ctx = ViewContext {
            theme: &self.theme,
            locale: self.locale,
            window_size: self.window_size,
        };
        let root = self.app.view(&ctx);
        let req = self.user_resized.then_some(self.window_size);
        let tree = resolve_tree(&root, &self.theme, req, self.sidebar_scroll);
        self.sidebar_scroll = tree.sidebar_scroll;
        self.window_size = tree.window_size;
        self.last_tree = Some(tree);
    }
}
