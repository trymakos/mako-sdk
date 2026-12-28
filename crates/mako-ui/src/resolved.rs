use mako_core::{Color, Point, Rect, Size};
use mako_theme::{ButtonRole, SurfaceRole};

use crate::events::{ContextMenu, HitZone, MenuItem, TrafficButton};
use crate::paint::TextAlign;

/// Kind of resolved visual/interactive node produced by `taffy`.
#[derive(Debug, Clone)]
pub enum ResolvedKind<M> {
    WindowBackdrop,
    Titlebar {
        title: String,
    },
    SidebarFrame,
    Panel {
        role: SurfaceRole,
    },
    Button {
        id: String,
        label: String,
        role: ButtonRole,
        font_size: f32,
        keypad_style: bool,
        on_press: M,
    },
    Label {
        id: Option<String>,
        text: String,
        font_size: f32,
        align: TextAlign,
        secondary: bool,
        color_override: Option<Color>,
    },
    Container {
        id: Option<String>,
    },
}

/// A single resolved node with absolute window-space bounds.
#[derive(Debug, Clone)]
pub struct ResolvedNode<M> {
    pub rect: Rect,
    pub kind: ResolvedKind<M>,
}

/// Resolved popup geometry for the canonical `ContextMenu`.
#[derive(Debug, Clone)]
pub struct MenuGeometry<M> {
    pub bounds: Rect,
    pub rows: Vec<(Rect, MenuItem<M>)>,
}

/// Complete resolved layout tree for a frame.
#[derive(Debug, Clone)]
pub struct ResolvedTree<M> {
    pub window_size: Size,
    pub preferred_size: Size,
    pub window_radius: f32,
    pub header_rect: Rect,
    pub traffic_lights: [Rect; 3],
    pub nodes: Vec<ResolvedNode<M>>,
    pub context_menu: Option<ContextMenu<M>>,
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
        if !point_in_rounded_rect(point, body, self.window_radius) {
            return HitZone::Transparent;
        }
        if menu_open || self.hit_traffic_light(point).is_some() || self.hit_button(point).is_some()
        {
            return HitZone::Client;
        }
        if self.header_rect.contains(point) {
            return HitZone::Caption;
        }
        HitZone::Client
    }

    /// Finds a button or named container/label by its `id`.
    pub fn rect_by_id(&self, target: &str) -> Option<Rect> {
        self.nodes.iter().find_map(|node| match &node.kind {
            ResolvedKind::Button { id, .. } if id == target => Some(node.rect),
            ResolvedKind::Label { id: Some(id), .. } if id == target => Some(node.rect),
            ResolvedKind::Container { id: Some(id) } if id == target => Some(node.rect),
            _ => None,
        })
    }

    /// Hit-tests the topmost interactive button containing `point`.
    pub fn hit_button(&self, point: Point) -> Option<(String, M)> {
        self.nodes.iter().rev().find_map(|node| match &node.kind {
            ResolvedKind::Button { id, on_press, .. } if node.rect.contains(point) => {
                Some((id.clone(), on_press.clone()))
            }
            _ => None,
        })
    }

    /// Returns every button that falls outside the current window bounds (for headless assertions).
    pub fn clipped_buttons(&self) -> Vec<(String, Rect)> {
        let eps = 0.5;
        self.nodes
            .iter()
            .filter_map(|node| match &node.kind {
                ResolvedKind::Button { id, .. } => {
                    let r = node.rect;
                    let out = r.x < -eps
                        || r.y < -eps
                        || r.right() > self.window_size.width + eps
                        || r.bottom() > self.window_size.height + eps;
                    out.then(|| (id.clone(), r))
                }
                _ => None,
            })
            .collect()
    }

    /// Computes clamped popup geometry for the canonical `ContextMenu` anchored at `anchor`.
    pub fn resolve_menu(&self, anchor: Point) -> Option<MenuGeometry<M>> {
        let menu = self.context_menu.as_ref()?;
        if menu.items.is_empty() {
            return None;
        }
        let pad = 6.0;
        let row_h = 28.0;
        let sep_h = 9.0;
        let width = 216.0_f32.min((self.window_size.width - 12.0).max(120.0));
        let inner_h: f32 = menu
            .items
            .iter()
            .map(|item| match item {
                MenuItem::Action { .. } => row_h,
                MenuItem::Separator => sep_h,
            })
            .sum();
        let height = inner_h + pad * 2.0;
        let x = anchor
            .x
            .min((self.window_size.width - width - 6.0).max(6.0))
            .max(6.0);
        let y = anchor
            .y
            .min((self.window_size.height - height - 6.0).max(6.0))
            .max(6.0);

        let mut rows = Vec::with_capacity(menu.items.len());
        let mut cursor_y = y + pad;
        for item in &menu.items {
            let h = match item {
                MenuItem::Action { .. } => row_h,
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
}

fn point_in_rounded_rect(p: Point, r: Rect, radius: f32) -> bool {
    if !r.contains(p) {
        return false;
    }
    let rad = radius.min(r.width * 0.5).min(r.height * 0.5).max(0.0);
    if rad <= 0.01 {
        return true;
    }
    let cx = r.x + r.width * 0.5;
    let cy = r.y + r.height * 0.5;
    let hx = r.width * 0.5 - rad;
    let hy = r.height * 0.5 - rad;
    let dx = ((p.x - cx).abs() - hx).max(0.0);
    let dy = ((p.y - cy).abs() - hy).max(0.0);
    dx * dx + dy * dy <= rad * rad
}
