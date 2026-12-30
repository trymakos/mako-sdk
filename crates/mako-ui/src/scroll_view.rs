//! Generic vertical `ScrollView` container: element, layout resolution and wheel input.

use std::collections::HashMap;

use mako_core::{Point, Rect};
use mako_theme::ThemeSpec;
use taffy::prelude::{
    Dimension, Display, FlexDirection, LengthPercentageAuto, NodeId, Style, length,
};
use taffy::{Overflow, Point as TaffyPoint};

use crate::MakoApp;
use crate::element::{Element, LayoutStyle};
use crate::layout::TreeBuilder;
use crate::resolved::{ResolvedKind, ResolvedTree};
use crate::runtime::UiSession;
use crate::style::convert_style;

/// Vertical scroll container clipping its child to its viewport bounds.
#[derive(Debug, Clone)]
pub struct ScrollView<M> {
    pub id: String,
    pub style: LayoutStyle,
    pub child: Box<Element<M>>,
}

/// Resolved viewport and scroll range for a `ScrollView` instance.
#[derive(Debug, Clone, PartialEq)]
pub struct ScrollViewGeometry {
    pub id: String,
    pub viewport: Rect,
    pub scroll_y: f32,
    pub max_scroll: f32,
}

impl<M> Element<M> {
    /// Wraps `child` in a vertically scrollable viewport with a stable `id`.
    pub fn scroll_view(id: impl Into<String>, child: Self) -> ScrollView<M> {
        ScrollView {
            id: id.into(),
            style: LayoutStyle::default(),
            child: Box::new(child),
        }
    }
}

impl<M> ScrollView<M> {
    pub fn style(mut self, style: LayoutStyle) -> Self {
        self.style = style;
        self
    }

    pub fn into_element(self) -> Element<M> {
        Element::ScrollView(self)
    }
}

impl<M: Clone> TreeBuilder<M> {
    pub(crate) fn build_scroll_view(&mut self, sv: &ScrollView<M>, theme: &ThemeSpec) -> NodeId {
        let sb = self.in_sidebar_body;
        let parent_scroll = self.active_scroll_id.replace(sv.id.clone());
        let child_id = self.build_element(&sv.child, theme);
        let content_wrap = self
            .taffy
            .new_with_children(
                Style {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Column,
                    flex_shrink: 0.0,
                    ..Style::default()
                },
                &[child_id],
            )
            .expect("taffy scroll content");
        self.active_scroll_id = parent_scroll;

        let mut style = convert_style(sv.style);
        style.display = Display::Flex;
        style.flex_direction = FlexDirection::Column;
        style.overflow = TaffyPoint {
            x: Overflow::Hidden,
            y: Overflow::Hidden,
        };
        if style.size.height == Dimension::auto()
            && style.min_size.height == LengthPercentageAuto::auto()
        {
            style.min_size.height = length(0.0);
        }
        if sb || self.active_scroll_id.is_some() {
            style.flex_shrink = 0.0;
        }
        let viewport_id = self
            .taffy
            .new_with_children(style, &[content_wrap])
            .expect("taffy scroll viewport");
        if let Some(parent_id) = &self.active_scroll_id {
            self.scroll_owners.insert(viewport_id, parent_id.clone());
        }
        self.scroll_views
            .push((sv.id.clone(), viewport_id, content_wrap));
        self.entries.push((
            viewport_id,
            sb,
            ResolvedKind::Container {
                id: Some(sv.id.clone()),
            },
        ));
        viewport_id
    }
}

pub(crate) fn resolve_scroll_views(
    records: &[(String, NodeId, NodeId)],
    offsets: &HashMap<NodeId, Rect>,
    scroll_offsets: &HashMap<String, f32>,
) -> (Vec<ScrollViewGeometry>, HashMap<String, (Rect, f32)>) {
    let mut geometries = Vec::with_capacity(records.len());
    let mut map = HashMap::with_capacity(records.len());
    for (id, viewport_id, content_id) in records {
        let Some(&viewport) = offsets.get(viewport_id) else {
            continue;
        };
        let content_h = offsets.get(content_id).map_or(0.0, |r| r.height);
        let max_scroll = (content_h - viewport.height).max(0.0);
        let raw = scroll_offsets.get(id).copied().unwrap_or(0.0);
        let scroll_y = raw.clamp(0.0, max_scroll);
        geometries.push(ScrollViewGeometry {
            id: id.clone(),
            viewport,
            scroll_y,
            max_scroll,
        });
        map.insert(id.clone(), (viewport, scroll_y));
    }
    (geometries, map)
}

impl<A: MakoApp> UiSession<A> {
    /// Current vertical scroll offset in DIPs for `ScrollView` `id`.
    pub fn scroll_offset(&self, id: &str) -> f32 {
        self.resolved_tree()
            .scroll_views
            .iter()
            .find(|sv| sv.id == id)
            .map_or(0.0, |sv| sv.scroll_y)
    }

    /// Maximum vertical scroll offset in DIPs for `ScrollView` `id`.
    pub fn scroll_max(&self, id: &str) -> f32 {
        self.resolved_tree()
            .scroll_views
            .iter()
            .find(|sv| sv.id == id)
            .map_or(0.0, |sv| sv.max_scroll)
    }

    pub(crate) fn sync_scroll_offsets(&mut self, tree: &ResolvedTree<A::Message>) {
        self.scroll_offsets
            .retain(|id, _| tree.scroll_views.iter().any(|sv| &sv.id == id));
        for sv in &tree.scroll_views {
            if let Some(val) = self.scroll_offsets.get_mut(&sv.id) {
                *val = val.clamp(0.0, sv.max_scroll);
            }
        }
    }

    pub(crate) fn handle_scroll_view(&mut self, point: Point, delta_lines: f32) -> bool {
        let target = self
            .resolved_tree()
            .scroll_views
            .iter()
            .rev()
            .find(|sv| sv.viewport.contains(point) && sv.max_scroll > 0.5)
            .map(|sv| (sv.id.clone(), sv.scroll_y, sv.max_scroll));
        let Some((id, current, max_scroll)) = target else {
            return false;
        };
        let next = (current - delta_lines * 36.0).clamp(0.0, max_scroll);
        if (next - current).abs() < 0.01 {
            return false;
        }
        self.scroll_offsets.insert(id, next);
        self.relayout();
        true
    }
}
