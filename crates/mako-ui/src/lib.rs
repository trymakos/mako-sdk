#![forbid(unsafe_code)]

//! Declarative MVU UI engine, `taffy` layout solver, canonical `ContextMenu`, and `PaintList` emitter.

mod a11y;
mod a11y_actions;
mod a11y_labels;
mod a11y_lists;
mod a11y_sheet;
mod a11y_tables;
mod anim;
mod controls;
mod element;
mod events;
mod input;
mod layout;
mod list;
mod menu_submenu;
mod paint;
mod paint_build;
mod paint_button;
mod popup_paint;
mod render_frame;
mod resolved;
mod runtime;
mod scaffold;
mod scroll_view;
mod sheet;
mod sheet_host;
mod shortcut;
mod slider;
mod style;
mod switch;
mod table;
mod text_field;
mod text_field_paint;
mod tooltip;
mod window_scaffold;

pub use a11y::{A11Y_ROOT_NODE_ID, A11yAction, A11yNode, A11yNumeric, A11yRole, A11ySnapshot};
pub use element::{
    Align, Button, Element, Grid, Justify, Label, LayoutStyle, ListItemMeta, Panel, Stack,
    StackDir, TableCellMeta, TextField, WindowScaffold,
};
pub use events::{
    Command, ContextMenu, FileDialogMode, FileDialogRequest, FileFilter, FontWeight, HitZone,
    IconKind, Key, KeyEvent, MenuItem, Modifiers, PopupAnchor, TrafficButton, TrafficGlyph,
};
pub use paint::{PaintCmd, PaintList, TextAlign, compute_dirty_rects};
pub use popup_paint::{PopupAnim, build_animated_popup_paint_list, build_popup_paint_list};
pub use resolved::{
    HitButton, MenuGeometry, ResolvedNode, ResolvedTree, resolve_popup, resolve_submenu,
};
pub use runtime::{FrameOutput, UiSession};
pub use scroll_view::{ScrollView, ScrollViewGeometry};
pub use sheet::Sheet;
pub use slider::Slider;

use mako_core::{ColorMode, Locale, QualityTier, Size, ThemeId};
use mako_theme::ThemeSpec;

/// Read-only context passed into `MakoApp::view`.
#[derive(Debug, Clone, Copy)]
pub struct ViewContext<'a> {
    pub theme: &'a ThemeSpec,
    pub locale: Locale,
    pub window_size: Size,
    /// Session clock (Unix seconds), injected by the host or a test harness.
    pub now_unix_s: i64,
}

impl<'a> ViewContext<'a> {
    pub fn theme(&self) -> &'a ThemeSpec {
        self.theme
    }

    pub fn theme_id(&self) -> ThemeId {
        self.theme.id
    }

    pub fn color_mode(&self) -> ColorMode {
        self.theme.mode
    }

    pub fn quality(&self) -> QualityTier {
        self.theme.quality
    }
}

/// Trait implemented by every declarative Mako application.
pub trait MakoApp {
    type Message: Clone + PartialEq + 'static;

    /// Window title shown in native chrome and classic titlebars.
    fn title(&self, locale: Locale) -> String;

    /// Whether the user may resize the window by dragging its edges.
    fn resizable(&self) -> bool {
        false
    }

    /// Minimum body size in DIPs enforced while the user resizes the window.
    fn min_size(&self) -> Size {
        Size::new(240.0, 160.0)
    }

    /// Pure state transition; `now_unix_s` is the session clock, which tests can inject.
    /// Returns optional side-effect commands (clipboard, theme switch, quit).
    fn update(&mut self, message: Self::Message, now_unix_s: i64) -> Vec<Command>;

    /// Builds the declarative semantic element tree for the current state.
    fn view(&self, ctx: &ViewContext<'_>) -> Element<Self::Message>;

    /// Optional modal sheet shown above the window content while it returns `Some`.
    fn sheet(&self, _ctx: &ViewContext<'_>) -> Option<Sheet<Self::Message>> {
        None
    }

    /// Optional keyboard mapping from logical key events to app messages.
    fn on_key(&self, _event: KeyEvent) -> Option<Self::Message> {
        None
    }

    /// Optional paste handler invoked after `Command::RequestPaste` resolves.
    fn on_paste(&self, _text: String) -> Option<Self::Message> {
        None
    }

    /// Optional callback for a `Command::FileDialog` result; `None` means the dialog was cancelled.
    fn on_file_result(&self, _id: &str, _path: Option<String>) -> Option<Self::Message> {
        None
    }
}
