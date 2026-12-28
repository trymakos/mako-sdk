use mako_core::{ColorMode, Locale, Point, QualityTier, Rect, Size, ThemeId};
use mako_theme::ThemeSpec;

use crate::events::{Command, HitZone, Key, KeyEvent, MenuItem, TrafficButton};
use crate::layout::resolve_tree;
use crate::paint::{PaintList, compute_dirty_rects};
use crate::paint_build::{InteractionState, build_paint_list};
use crate::resolved::{MenuGeometry, ResolvedTree};
use crate::{MakoApp, ViewContext};

/// Output produced when rendering a frame through `UiSession`.
#[derive(Debug, Clone)]
pub struct FrameOutput {
    pub paint_list: PaintList,
    pub dirty_rects: Vec<Rect>,
    pub shadow_dirty: bool,
    pub resize_window_to: Option<Size>,
}

/// Platform-agnostic UI runtime shared by `mako-platform` and `mako-test`.
pub struct UiSession<A: MakoApp> {
    app: A,
    theme: ThemeSpec,
    locale: Locale,
    window_size: Size,
    user_resized: bool,
    active_window: bool,
    hovered_button: Option<String>,
    pressed_button: Option<String>,
    hovered_traffic: Option<TrafficButton>,
    pressed_traffic: Option<TrafficButton>,
    menu_anchor: Option<Point>,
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
            hovered_button: None,
            pressed_button: None,
            hovered_traffic: None,
            pressed_traffic: None,
            menu_anchor: None,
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

    pub fn set_active(&mut self, active: bool) -> bool {
        let mut changed = self.active_window != active;
        self.active_window = active;
        if !active {
            if self.menu_anchor.take().is_some() {
                self.hovered_menu_row = None;
                changed = true;
            }
            if self.cancel_pointer_press() {
                changed = true;
            }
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

    pub fn resolved_tree(&self) -> &ResolvedTree<A::Message> {
        self.last_tree
            .as_ref()
            .expect("UiSession always has a resolved tree")
    }

    pub fn hit_zone(&self, point: Point) -> HitZone {
        self.resolved_tree()
            .hit_zone(point, self.menu_anchor.is_some())
    }

    pub fn open_menu(&self) -> Option<MenuGeometry<A::Message>> {
        let anchor = self.menu_anchor?;
        self.resolved_tree().resolve_menu(anchor)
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
        if let Some(menu) = self.open_menu() {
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
        if let Some(menu) = self.open_menu() {
            if let Some((
                _,
                MenuItem::Action {
                    enabled: true,
                    on_select,
                    ..
                },
            )) = menu.rows.into_iter().find(|(r, _)| r.contains(point))
            {
                self.menu_anchor = None;
                self.hovered_menu_row = None;
                self.dispatch(on_select);
                return true;
            }
            self.menu_anchor = None;
            self.hovered_menu_row = None;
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
        if let Some((hit_id, msg)) = self.resolved_tree().hit_button(point)
            && hit_id == pressed
        {
            self.dispatch(msg);
        }
        true
    }

    pub fn handle_right_click(&mut self, point: Point) -> bool {
        if self.resolved_tree().context_menu.is_none() {
            return false;
        }
        self.pressed_button = None;
        self.pressed_traffic = None;
        self.menu_anchor = Some(point);
        self.hovered_menu_row = None;
        true
    }

    pub fn handle_key(&mut self, event: KeyEvent) -> bool {
        if self.menu_anchor.is_some() && event.key == Key::Escape {
            self.menu_anchor = None;
            self.hovered_menu_row = None;
            return true;
        }
        if let Some(msg) = self.app.on_key(event) {
            self.menu_anchor = None;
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
        let tree = self.resolved_tree();
        let state = InteractionState {
            active_window: self.active_window,
            hovered_button: self.hovered_button.as_deref(),
            pressed_button: self.pressed_button.as_deref(),
            hovered_traffic: self.hovered_traffic,
            pressed_traffic: self.pressed_traffic,
            menu_anchor: self.menu_anchor,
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

    fn relayout(&mut self) {
        let ctx = ViewContext {
            theme: &self.theme,
            locale: self.locale,
            window_size: self.window_size,
        };
        let root = self.app.view(&ctx);
        let req = self.user_resized.then_some(self.window_size);
        let tree = resolve_tree(&root, &self.theme, req);
        self.window_size = tree.window_size;
        self.last_tree = Some(tree);
    }
}
