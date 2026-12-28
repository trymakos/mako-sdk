use mako_core::{ColorMode, Point, QualityTier, Rect, ThemeId};

/// Analytic vector icon identifiers painted crisply at any DPI by renderers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IconKind {
    Sidebar,
    CalculatorMode,
    Trash,
    Backspace,
    PlusMinus,
    Divide,
    Multiply,
    Minus,
    Plus,
    Equals,
    Checkmark,
}

/// Font weight slot mapped onto embedded `MakoiPanema` faces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum FontWeight {
    #[default]
    Regular,
    Semibold,
}

/// Anchor for a canonical floating `ContextMenu` / button popup in window-local DIPs.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PopupAnchor {
    /// Context menu opened at a right-click cursor position.
    Cursor(Point),
    /// Menu opened below a button (e.g., top-right Calculator Mode menu trigger).
    BelowRect(Rect),
}

/// Canonical context-menu entry owned by `mako-ui`.
#[derive(Debug, Clone, PartialEq)]
pub enum MenuItem<M> {
    Action {
        id: String,
        label: String,
        shortcut: Option<String>,
        enabled: bool,
        checked: bool,
        destructive: bool,
        icon: Option<IconKind>,
        on_select: M,
    },
    Separator,
}

impl<M> MenuItem<M> {
    pub fn action(id: impl Into<String>, label: impl Into<String>, on_select: M) -> Self {
        Self::Action {
            id: id.into(),
            label: label.into(),
            shortcut: None,
            enabled: true,
            checked: false,
            destructive: false,
            icon: None,
            on_select,
        }
    }

    pub fn shortcut(mut self, key: impl Into<String>) -> Self {
        if let Self::Action { shortcut, .. } = &mut self {
            *shortcut = Some(key.into());
        }
        self
    }

    pub fn enabled(mut self, is_enabled: bool) -> Self {
        if let Self::Action { enabled, .. } = &mut self {
            *enabled = is_enabled;
        }
        self
    }

    pub fn checked(mut self, is_checked: bool) -> Self {
        if let Self::Action { checked, .. } = &mut self {
            *checked = is_checked;
        }
        self
    }

    pub fn destructive(mut self, is_destructive: bool) -> Self {
        if let Self::Action { destructive, .. } = &mut self {
            *destructive = is_destructive;
        }
        self
    }

    pub fn icon(mut self, kind: IconKind) -> Self {
        if let Self::Action { icon, .. } = &mut self {
            *icon = Some(kind);
        }
        self
    }
}

/// Canonical context menu attached to a window or menu-trigger button.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ContextMenu<M> {
    pub items: Vec<MenuItem<M>>,
}

impl<M> ContextMenu<M> {
    pub fn new(items: Vec<MenuItem<M>>) -> Self {
        Self { items }
    }
}

/// Platform-agnostic keyboard modifiers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Modifiers {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
}

/// Platform-agnostic logical key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Key {
    Character(String),
    Enter,
    Escape,
    Backspace,
    Delete,
    Tab,
    ArrowUp,
    ArrowDown,
}

/// Keyboard press event passed to `MakoApp::on_key`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeyEvent {
    pub key: Key,
    pub modifiers: Modifiers,
}

/// Window hit-test classification for borderless chrome dragging and corner click-through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitZone {
    /// Outside the rounded squircle silhouette (click-through on layered windows).
    Transparent,
    /// Draggable empty header/titlebar space (`HTCAPTION`).
    Caption,
    /// Interactive client surface (`HTCLIENT`).
    Client,
}

/// Interactive macOS-style traffic-light window button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TrafficButton {
    Close,
    Minimize,
    Zoom,
}

/// Symbol drawn inside a hovered traffic-light button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrafficGlyph {
    Close,
    Minimize,
}

/// Side-effect commands returned by `MakoApp::update`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    SetClipboard(String),
    RequestPaste,
    SetTheme(ThemeId),
    SetColorMode(ColorMode),
    SetQuality(QualityTier),
    Minimize,
    Quit,
}
