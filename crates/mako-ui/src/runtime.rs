use mako_core::{
    ColorMode, Locale, MotionPreference, Point, QualityTier, Rect, Size, ThemeId, now_unix_seconds,
};
use mako_theme::ThemeSpec;

use crate::anim::UiAnimator;
use crate::element::Element;
use crate::events::{Command, ContextMenu, HitZone, MenuItem, PopupAnchor, TrafficButton};
use crate::layout::resolve_tree;
use crate::paint::{PaintList, compute_dirty_rects};
use crate::paint_build::{InteractionState, build_paint_list};
use crate::popup_paint::build_popup_paint_list;
use crate::resolved::{MenuGeometry, ResolvedTree, resolve_popup};
use crate::text_field::TextEditState;
use crate::{MakoApp, ViewContext};

/// Output produced when rendering a frame through `UiSession`.
#[derive(Debug, Clone)]
pub struct FrameOutput {
    pub paint_list: PaintList,
    pub dirty_rects: Vec<Rect>,
    pub shadow_dirty: bool,
    pub resize_window_to: Option<Size>,
    pub animating: bool,
}

pub(crate) struct ActivePopup<M> {
    pub(crate) anchor: PopupAnchor,
    pub(crate) menu: ContextMenu<M>,
}

struct ClosingSidebar<M> {
    width: f32,
    header: Option<Element<M>>,
    body: Element<M>,
}

/// Platform-agnostic UI runtime shared by `mako-platform` and `mako-test`.
pub struct UiSession<A: MakoApp> {
    pub(crate) app: A,
    theme: ThemeSpec,
    locale: Locale,
    now_override: Option<i64>,
    window_size: Size,
    user_resized: bool,
    active_window: bool,
    pub(crate) external_popup: bool,
    pub(crate) hovered_button: Option<String>,
    pub(crate) pressed_button: Option<String>,
    pub(crate) hovered_traffic: Option<TrafficButton>,
    pub(crate) pressed_traffic: Option<TrafficButton>,
    pub(crate) anim: UiAnimator,
    closing_sidebar: Option<ClosingSidebar<A::Message>>,
    sidebar_was_open: bool,
    layout_initialized: bool,
    pub(crate) active_popup: Option<ActivePopup<A::Message>>,
    pub(crate) hovered_menu_row: Option<usize>,
    pub(crate) focus_id: Option<String>,
    pub(crate) text_edit: Option<TextEditState>,
    last_tree: Option<ResolvedTree<A::Message>>,
    last_paint: Option<PaintList>,
    pub(crate) pending_commands: Vec<Command>,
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
            now_override: None,
            window_size: Size::ZERO,
            user_resized: false,
            active_window: true,
            external_popup: false,
            hovered_button: None,
            pressed_button: None,
            hovered_traffic: None,
            pressed_traffic: None,
            anim: UiAnimator::new(MotionPreference::Standard),
            closing_sidebar: None,
            sidebar_was_open: false,
            layout_initialized: false,
            active_popup: None,
            hovered_menu_row: None,
            focus_id: None,
            text_edit: None,
            last_tree: None,
            last_paint: None,
            pending_commands: Vec::new(),
        };
        session.relayout();
        session.layout_initialized = true;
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

    /// The session clock. Production uses the system clock; tests inject an override.
    pub fn now_unix_s(&self) -> i64 {
        self.now_override.unwrap_or_else(now_unix_seconds)
    }

    /// Injects a fixed clock (for tests) and re-renders the view with it.
    pub fn set_now_unix_s(&mut self, now_unix_s: i64) {
        self.now_override = Some(now_unix_s);
        self.relayout();
        self.invalidate_full_frame();
    }

    pub fn motion_preference(&self) -> MotionPreference {
        self.anim.motion
    }

    pub fn set_motion_preference(&mut self, pref: MotionPreference) {
        self.anim.set_motion(pref);
        if pref == MotionPreference::Reduced {
            self.closing_sidebar = None;
            self.relayout();
        }
    }

    /// True while any spring (sidebar, mode resize, button hover/press, pill, scroll) is in motion.
    pub fn is_animating(&self) -> bool {
        self.anim.is_animating()
    }

    /// True when the platform host should anchor the right window edge during resize (left sidebar).
    pub fn anchor_right_during_resize(&self) -> bool {
        self.anim.anchor_right
    }

    /// Advances all active UI springs by `dt_secs`. Returns `true` if another frame is needed.
    pub fn step_animations(&mut self, dt_secs: f32) -> bool {
        let (still, needs_relayout) = self.anim.step(dt_secs);
        if !self.sidebar_was_open && self.anim.sidebar_t.value <= 0.004 {
            self.closing_sidebar = None;
        }
        if needs_relayout {
            self.relayout_from_springs();
        } else {
            self.window_size = self.anim.live_window_size(self.resolved_tree().window_size);
        }
        still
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
        let prev_p = self.pressed_button.take();
        let changed = prev_p.is_some() || self.pressed_traffic.is_some();
        self.pressed_traffic = None;
        if changed {
            self.anim.sync_button_targets(
                self.hovered_button.as_deref(),
                self.hovered_button.as_deref(),
                prev_p.as_deref(),
                None,
            );
        }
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

    /// Whether the app opts into edge-drag window resizing.
    pub fn resizable(&self) -> bool {
        self.app.resizable()
    }

    /// Minimum body size in DIPs for user resizing.
    pub fn min_size(&self) -> Size {
        self.app.min_size()
    }

    /// True after `set_window_size` until the session is replaced.
    pub fn is_user_resized(&self) -> bool {
        self.user_resized
    }

    pub fn sidebar_scroll(&self) -> f32 {
        self.anim.scroll_y.value
    }

    pub fn sidebar_max_scroll(&self) -> f32 {
        self.resolved_tree().sidebar_max_scroll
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
        self.relayout_with_snap(true);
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
        self.anim.set_target_window_size(size, true);
        self.relayout();
    }

    pub fn invalidate_full_frame(&mut self) {
        self.last_paint = None;
    }

    pub fn dispatch(&mut self, msg: A::Message) {
        let cmds = self.app.update(msg, self.now_unix_s());
        let mut theme_changed = false;
        for cmd in cmds {
            match cmd {
                Command::SetTheme(id) => {
                    self.theme = ThemeSpec::resolve(id, self.theme.mode, self.theme.quality);
                    theme_changed = true;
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
        self.relayout_with_snap(theme_changed);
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
            anim: &self.anim,
            live_window_size: self.window_size,
            sidebar_t: self.anim.sidebar_t.value,
            focused_button: self.focus_id.as_deref(),
            field_edit: self.field_edit_view(),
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
            animating: self.is_animating(),
        }
    }

    pub(crate) fn sync_sidebar_pill(&mut self) {
        if let Some(tree) = &self.last_tree {
            self.anim
                .sync_sidebar_pill(tree, self.hovered_button.as_deref());
        }
    }

    pub(crate) fn relayout(&mut self) {
        self.relayout_with_snap(false);
    }

    fn relayout_with_snap(&mut self, snap_window: bool) {
        let ctx = ViewContext {
            theme: &self.theme,
            locale: self.locale,
            window_size: self.window_size,
            now_unix_s: self.now_unix_s(),
        };
        let mut root = self.app.view(&ctx);
        let mut want_sidebar_open = false;
        if let Element::WindowScaffold(ref mut sc) = root {
            if let Some(sb) = &sc.sidebar {
                want_sidebar_open = true;
                self.closing_sidebar = Some(ClosingSidebar {
                    width: sc.sidebar_width,
                    header: sc.sidebar_header.as_deref().cloned(),
                    body: (**sb).clone(),
                });
            } else if self.sidebar_was_open
                && self.anim.motion == MotionPreference::Standard
                && self.anim.sidebar_t.value > 0.01
                && let Some(cached) = &self.closing_sidebar
            {
                sc.sidebar_width = cached.width;
                sc.sidebar_header = cached.header.clone().map(Box::new);
                sc.sidebar = Some(Box::new(cached.body.clone()));
            }
        }
        self.sidebar_was_open = want_sidebar_open;
        self.anim
            .set_sidebar_open(want_sidebar_open, self.layout_initialized);

        let sb_t = self.anim.sidebar_t.value;
        let req = self.user_resized.then_some(self.window_size);
        let tree = resolve_tree(
            &root,
            &self.theme,
            req,
            self.anim.scroll_y.value,
            sb_t,
            self.min_size(),
        );
        self.anim.clamp_scroll(tree.sidebar_max_scroll);

        // When sidebar_t is driving width, snap win_w directly to the spring-solved tree width so
        // sidebar_t and win_w never double-ease against each other.
        let snap_size = snap_window || self.anim.sidebar_t.is_moving() || self.user_resized;
        self.anim
            .set_target_window_size(tree.window_size, snap_size);
        self.window_size = self.anim.live_window_size(tree.window_size);
        self.last_tree = Some(tree);
        self.sync_sidebar_pill();
        self.prune_focus();
    }

    fn relayout_from_springs(&mut self) {
        let ctx = ViewContext {
            theme: &self.theme,
            locale: self.locale,
            window_size: self.window_size,
            now_unix_s: self.now_unix_s(),
        };
        let mut root = self.app.view(&ctx);
        if let Element::WindowScaffold(ref mut sc) = root
            && sc.sidebar.is_none()
            && self.anim.sidebar_t.value > 0.004
            && let Some(cached) = &self.closing_sidebar
        {
            sc.sidebar_width = cached.width;
            sc.sidebar_header = cached.header.clone().map(Box::new);
            sc.sidebar = Some(Box::new(cached.body.clone()));
        }
        let sb_t = self.anim.sidebar_t.value;
        let req = self.user_resized.then_some(self.window_size);
        let tree = resolve_tree(
            &root,
            &self.theme,
            req,
            self.anim.scroll_y.value,
            sb_t,
            self.min_size(),
        );
        self.anim.clamp_scroll(tree.sidebar_max_scroll);
        if self.anim.sidebar_t.is_moving() {
            self.anim.set_target_window_size(tree.window_size, true);
        }
        self.window_size = self.anim.live_window_size(tree.window_size);
        self.last_tree = Some(tree);
        self.sync_sidebar_pill();
        self.prune_focus();
    }
}
