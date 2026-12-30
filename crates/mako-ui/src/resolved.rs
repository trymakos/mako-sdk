use mako_core::{Color, Point, Rect, Size};
use mako_glass::sdf_continuous_rect;
use mako_theme::{ButtonRole, SurfaceRole};

use crate::element::{ListItemMeta, TableCellMeta};
use crate::events::{
    ContextMenu, FontWeight, HitZone, IconKind, MenuItem, PopupAnchor, TrafficButton,
};
use crate::paint::TextAlign;
use crate::scroll_view::ScrollViewGeometry;

/// Kind of resolved visual/interactive node produced by `taffy`.
#[derive(Debug, Clone)]
pub enum ResolvedKind<M> {
    WindowBackdrop,
    SheetBackdrop,
    Titlebar {
        title: String,
    },
    SidebarFrame,
    Panel {
        role: SurfaceRole,
    },
    Divider,
    Button {
        id: String,
        label: String,
        sublabel: Option<String>,
        left_tag: Option<String>,
        icon: Option<IconKind>,
        role: ButtonRole,
        toggle: Option<bool>,
        choice: Option<bool>,
        list_item: Option<ListItemMeta>,
        tooltip: Option<String>,
        font_size: f32,
        font_weight: FontWeight,
        text_align: TextAlign,
        keypad_style: bool,
        selected: bool,
        disabled: bool,
        circular: bool,
        opens_menu: Option<ContextMenu<M>>,
        on_press: M,
    },
    TextField {
        id: String,
        value: String,
        placeholder: String,
        font_size: f32,
        on_change: fn(String) -> M,
    },
    Slider {
        id: String,
        label: String,
        tooltip: Option<String>,
        value: f32,
        min: f32,
        max: f32,
        step: f32,
        on_change: fn(f32) -> M,
    },
    Label {
        id: Option<String>,
        text: String,
        font_size: f32,
        weight: FontWeight,
        align: TextAlign,
        secondary: bool,
        color_override: Option<Color>,
        fade_left: f32,
        ellipsis: bool,
        quantized_sizes: Option<&'static [f32]>,
        table_cell: Option<TableCellMeta>,
    },
    List {
        id: String,
    },
    Table {
        id: String,
    },
    Container {
        id: Option<String>,
    },
}

/// A single resolved node with absolute window-space bounds.
#[derive(Debug, Clone)]
pub struct ResolvedNode<M> {
    pub rect: Rect,
    pub in_sidebar_body: bool,
    pub scroll_clip: Option<Rect>,
    pub kind: ResolvedKind<M>,
}

/// Result of hit-testing an interactive button.
#[derive(Debug, Clone)]
pub struct HitButton<M> {
    pub id: String,
    pub rect: Rect,
    pub on_press: M,
    pub opens_menu: Option<ContextMenu<M>>,
}

/// Resolved popup geometry for a canonical `ContextMenu` or button popup.
#[derive(Debug, Clone)]
pub struct MenuGeometry<M> {
    pub bounds: Rect,
    pub rows: Vec<(Rect, MenuItem<M>)>,
}

/// Placement of the modal sheet overlay appended above the normal frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SheetGeometry {
    pub bounds: Rect,
    /// First appended overlay node (the backdrop); normal content ends before it.
    pub first_node: usize,
}

/// Complete resolved layout tree for a frame.
#[derive(Debug, Clone)]
pub struct ResolvedTree<M> {
    pub window_size: Size,
    pub preferred_size: Size,
    pub window_radius: f32,
    pub header_rect: Rect,
    pub sidebar_frame_rect: Option<Rect>,
    pub sidebar_header_rect: Option<Rect>,
    pub sidebar_viewport: Option<Rect>,
    pub sidebar_scroll: f32,
    pub sidebar_max_scroll: f32,
    pub traffic_lights: [Rect; 3],
    pub nodes: Vec<ResolvedNode<M>>,
    pub scroll_views: Vec<ScrollViewGeometry>,
    pub context_menu: Option<ContextMenu<M>>,
    pub sheet: Option<SheetGeometry>,
}

impl<M: Clone> ResolvedTree<M> {
    /// Returns the window-space bounding rectangle of a traffic-light button.
    pub fn traffic_light_rect(&self, button: TrafficButton) -> Rect {
        match button {
            TrafficButton::Close => self.traffic_lights[0],
            TrafficButton::Minimize => self.traffic_lights[1],
            TrafficButton::Zoom => self.traffic_lights[2],
        }
    }

    /// Hit-tests the three macOS-style traffic-light controls.
    pub fn hit_traffic_light(&self, point: Point) -> Option<TrafficButton> {
        if self.sheet.is_some() {
            return None;
        }
        let buttons = [
            TrafficButton::Close,
            TrafficButton::Minimize,
            TrafficButton::Zoom,
        ];
        buttons
            .into_iter()
            .zip(self.traffic_lights)
            .find_map(|(btn, rect)| rect.expand(2.0).contains(point).then_some(btn))
    }

    /// Classifies `point` into `Transparent`, `Caption` (draggable header), or `Client`.
    pub fn hit_zone(&self, point: Point, menu_open: bool) -> HitZone {
        let body = Rect::new(0.0, 0.0, self.window_size.width, self.window_size.height);
        if !point_in_squircle(point, body, self.window_radius) {
            return HitZone::Transparent;
        }
        if self.sheet.is_some() {
            return HitZone::Client;
        }
        if menu_open || self.hit_traffic_light(point).is_some() || self.hit_button(point).is_some()
        {
            return HitZone::Client;
        }
        if self.header_rect.contains(point)
            || self.sidebar_header_rect.is_some_and(|r| r.contains(point))
        {
            return HitZone::Caption;
        }
        HitZone::Client
    }

    /// Finds a button or named container/label by its `id`.
    pub fn rect_by_id(&self, target: &str) -> Option<Rect> {
        self.nodes.iter().find_map(|node| match &node.kind {
            ResolvedKind::Button { id, .. } if id == target => Some(node.rect),
            ResolvedKind::TextField { id, .. } if id == target => Some(node.rect),
            ResolvedKind::Slider { id, .. } if id == target => Some(node.rect),
            ResolvedKind::Label { id: Some(id), .. } if id == target => Some(node.rect),
            ResolvedKind::Container { id: Some(id) } if id == target => Some(node.rect),
            _ => None,
        })
    }

    /// Hit-tests the topmost enabled interactive button containing `point`.
    pub fn hit_button_full(&self, point: Point) -> Option<HitButton<M>> {
        self.interactive_nodes()
            .iter()
            .rev()
            .find_map(|node| match &node.kind {
                ResolvedKind::Button {
                    id,
                    disabled,
                    circular,
                    opens_menu,
                    on_press,
                    ..
                } => {
                    if *disabled {
                        return None;
                    }
                    if node.in_sidebar_body
                        && self.sidebar_viewport.is_some_and(|vp| !vp.contains(point))
                    {
                        return None;
                    }
                    if node.scroll_clip.is_some_and(|vp| !vp.contains(point)) {
                        return None;
                    }
                    let inside = if *circular {
                        point_in_circle(point, node.rect)
                    } else {
                        node.rect.contains(point)
                    };
                    inside.then(|| HitButton {
                        id: id.clone(),
                        rect: node.rect,
                        on_press: on_press.clone(),
                        opens_menu: opens_menu.clone(),
                    })
                }
                _ => None,
            })
    }

    /// Hit-tests the topmost enabled interactive button and returns `(id, on_press)`.
    pub fn hit_button(&self, point: Point) -> Option<(String, M)> {
        self.hit_button_full(point).map(|b| (b.id, b.on_press))
    }

    /// Nodes that can receive pointer input: the sheet overlay when one is open.
    pub(crate) fn interactive_nodes(&self) -> &[ResolvedNode<M>] {
        match &self.sheet {
            Some(sheet) => &self.nodes[sheet.first_node..],
            None => &self.nodes[..],
        }
    }

    /// Returns every non-scrolling button that falls outside the current window bounds.
    pub fn clipped_buttons(&self) -> Vec<(String, Rect)> {
        let eps = 0.5;
        self.nodes
            .iter()
            .filter_map(|node| {
                if node.in_sidebar_body || node.scroll_clip.is_some() {
                    return None;
                }
                match &node.kind {
                    ResolvedKind::Button { id, .. } => {
                        let r = node.rect;
                        let out = r.x < -eps
                            || r.y < -eps
                            || r.right() > self.window_size.width + eps
                            || r.bottom() > self.window_size.height + eps;
                        out.then(|| (id.clone(), r))
                    }
                    _ => None,
                }
            })
            .collect()
    }

    /// Computes in-window clamped geometry for the window's canonical `ContextMenu`.
    pub fn resolve_menu(&self, anchor: Point) -> Option<MenuGeometry<M>> {
        let menu = self.context_menu.as_ref()?;
        resolve_popup(menu, PopupAnchor::Cursor(anchor), self.window_size, true)
    }
}

/// Computes popup geometry for any `ContextMenu`.
pub fn resolve_popup<M: Clone>(
    menu: &ContextMenu<M>,
    anchor: PopupAnchor,
    window_size: Size,
    clamp_to_window: bool,
) -> Option<MenuGeometry<M>> {
    if menu.items.is_empty() {
        return None;
    }
    let pad = 6.0;
    let row_h = 26.0;
    let sep_h = 9.0;
    let natural_w = 224.0_f32;
    let width = if clamp_to_window {
        natural_w.min((window_size.width - 12.0).max(120.0))
    } else {
        natural_w
    };
    let inner_h: f32 = menu
        .items
        .iter()
        .map(|item| match item {
            MenuItem::Action { .. } | MenuItem::Submenu { .. } => row_h,
            MenuItem::Separator => sep_h,
        })
        .sum();
    let height = inner_h + pad * 2.0;

    let (raw_x, raw_y) = match anchor {
        PopupAnchor::Cursor(p) => (p.x, p.y),
        PopupAnchor::BelowRect(r) => (r.right() - width, r.bottom() + 6.0),
    };

    let (x, y) = if clamp_to_window {
        (
            raw_x
                .min((window_size.width - width - 6.0).max(6.0))
                .max(6.0),
            raw_y
                .min((window_size.height - height - 6.0).max(6.0))
                .max(6.0),
        )
    } else {
        (raw_x, raw_y)
    };

    let mut rows = Vec::with_capacity(menu.items.len());
    let mut cursor_y = y + pad;
    for item in &menu.items {
        let h = match item {
            MenuItem::Action { .. } | MenuItem::Submenu { .. } => row_h,
            MenuItem::Separator => sep_h,
        };
        rows.push((
            Rect::new(x + pad, cursor_y, width - pad * 2.0, h),
            item.clone(),
        ));
        cursor_y += h;
    }

    Some(MenuGeometry {
        bounds: Rect::new(x, y, width, height),
        rows,
    })
}

/// Resolves a submenu panel beside its parent row (flipping left when it would overflow).
pub fn resolve_submenu<M: Clone>(
    parent: &MenuGeometry<M>,
    row_index: usize,
    window_size: Size,
    clamp_to_window: bool,
) -> Option<MenuGeometry<M>> {
    let (row_rect, item) = parent.rows.get(row_index)?;
    let MenuItem::Submenu {
        enabled: true,
        items,
        ..
    } = item
    else {
        return None;
    };
    if items.is_empty() {
        return None;
    }
    let submenu = ContextMenu::new(items.clone());
    let y = row_rect.y - 6.0;
    let right_x = row_rect.right() - 2.0;
    let mut geom = resolve_popup(
        &submenu,
        PopupAnchor::Cursor(Point::new(right_x, y)),
        window_size,
        clamp_to_window,
    )?;
    if clamp_to_window && right_x + geom.bounds.width > window_size.width - 6.0 {
        let left_x = (parent.bounds.x - geom.bounds.width + 2.0).max(6.0);
        geom = resolve_popup(
            &submenu,
            PopupAnchor::Cursor(Point::new(left_x, y)),
            window_size,
            clamp_to_window,
        )?;
    }
    Some(geom)
}

fn point_in_squircle(p: Point, r: Rect, radius: f32) -> bool {
    if !r.contains(p) {
        return false;
    }
    let half_w = r.width * 0.5;
    let half_h = r.height * 0.5;
    let rad = radius.min(half_w).min(half_h).max(0.0);
    if rad <= 0.01 {
        return true;
    }
    let cx = r.x + half_w;
    let cy = r.y + half_h;
    sdf_continuous_rect(p.x - cx, p.y - cy, half_w, half_h, rad) <= 0.0
}

fn point_in_circle(p: Point, r: Rect) -> bool {
    let rad = r.width.min(r.height) * 0.5;
    let cx = r.x + r.width * 0.5;
    let cy = r.y + r.height * 0.5;
    let dx = p.x - cx;
    let dy = p.y - cy;
    dx * dx + dy * dy <= rad * rad
}
