use std::collections::HashMap;

use mako_core::{Edges, Point, Rect, Size};
use mako_theme::ThemeSpec;
use taffy::prelude::{
    AlignItems, AvailableSpace, Dimension, Display, FlexDirection, GridPlacement, JustifyContent,
    LengthPercentage, LengthPercentageAuto, NodeId, Rect as TaffyRect, Size as TaffySize, Style,
    TaffyTree, length,
};

use crate::element::{Align, Element, Justify, LayoutStyle, StackDir};
use crate::events::ContextMenu;
use crate::resolved::{ResolvedKind, ResolvedNode, ResolvedTree};

const TRAFFIC_DIAMETER: f32 = 12.0;
const TRAFFIC_STEP: f32 = 20.0;
const GG_TRAFFIC_LEFT: f32 = 12.0;
const GG_TRAFFIC_TOP: f32 = 16.0;
const GG_SIDEBAR_TRAFFIC_INSET: f32 = 12.0;

pub(crate) struct TreeBuilder<M> {
    pub(crate) taffy: TaffyTree<()>,
    pub(crate) entries: Vec<(NodeId, bool, ResolvedKind<M>)>,
    pub(crate) context_menu: Option<ContextMenu<M>>,
    pub(crate) header_node: Option<NodeId>,
    pub(crate) sidebar_frame_node: Option<NodeId>,
    pub(crate) sidebar_header_node: Option<NodeId>,
    pub(crate) sidebar_viewport_node: Option<NodeId>,
    pub(crate) sidebar_content_node: Option<NodeId>,
    pub(crate) sidebar_relocated_lights: bool,
    pub(crate) sidebar_t: f32,
    pub(crate) in_sidebar_body: bool,
}

impl<M: Clone> TreeBuilder<M> {
    fn new(sidebar_t: f32) -> Self {
        Self {
            taffy: TaffyTree::new(),
            entries: Vec::new(),
            context_menu: None,
            header_node: None,
            sidebar_frame_node: None,
            sidebar_header_node: None,
            sidebar_viewport_node: None,
            sidebar_content_node: None,
            sidebar_relocated_lights: false,
            sidebar_t: sidebar_t.clamp(0.0, 1.0),
            in_sidebar_body: false,
        }
    }

    pub(crate) fn build_element(&mut self, el: &Element<M>, theme: &ThemeSpec) -> NodeId {
        let sb = self.in_sidebar_body;
        match el {
            Element::WindowScaffold(scaffold) => self.build_scaffold(scaffold, theme),
            Element::Stack(stack) => {
                let mut style = convert_style(stack.style);
                style.display = Display::Flex;
                style.flex_direction = match stack.dir {
                    StackDir::Vertical => FlexDirection::Column,
                    StackDir::Horizontal => FlexDirection::Row,
                };
                style.gap = TaffySize {
                    width: length(stack.style.gap),
                    height: length(stack.style.gap),
                };
                if sb {
                    style.flex_shrink = 0.0;
                }
                let children: Vec<NodeId> = stack
                    .children
                    .iter()
                    .map(|c| self.build_element(c, theme))
                    .collect();
                let id = self
                    .taffy
                    .new_with_children(style, &children)
                    .expect("taffy stack");
                let kind = if stack.list {
                    ResolvedKind::List {
                        id: stack.id.clone().unwrap_or_default(),
                    }
                } else if let Some(table_id) = &stack.table {
                    ResolvedKind::Table {
                        id: table_id.clone(),
                    }
                } else {
                    ResolvedKind::Container {
                        id: stack.id.clone(),
                    }
                };
                self.entries.push((id, sb, kind));
                id
            }
            Element::Grid(grid) => {
                let mut style = convert_style(grid.style);
                style.display = Display::Grid;
                style.grid_template_columns = (0..grid.columns)
                    .map(|_| length(grid.column_width))
                    .collect();
                style.grid_auto_rows = vec![length(grid.row_height)];
                style.gap = TaffySize {
                    width: length(grid.gap),
                    height: length(grid.gap),
                };
                let children: Vec<NodeId> = grid
                    .children
                    .iter()
                    .map(|c| self.build_element(c, theme))
                    .collect();
                let id = self
                    .taffy
                    .new_with_children(style, &children)
                    .expect("taffy grid");
                self.entries.push((
                    id,
                    sb,
                    ResolvedKind::Container {
                        id: grid.id.clone(),
                    },
                ));
                id
            }
            Element::Button(btn) => {
                let mut style = convert_style(btn.style);
                if sb {
                    style.flex_shrink = 0.0;
                }
                if btn.col_span > 1 {
                    style.grid_column = taffy::Line {
                        start: GridPlacement::Auto,
                        end: GridPlacement::Span(btn.col_span),
                    };
                }
                let id = self.taffy.new_leaf(style).expect("taffy button");
                self.entries.push((
                    id,
                    sb,
                    ResolvedKind::Button {
                        id: btn.id.clone(),
                        label: btn.label.clone(),
                        sublabel: btn.sublabel.clone(),
                        left_tag: btn.left_tag.clone(),
                        icon: btn.icon,
                        role: btn.role,
                        toggle: btn.toggle,
                        choice: btn.choice,
                        list_item: btn.list_item.clone(),
                        tooltip: btn.tooltip.clone(),
                        font_size: btn.font_size,
                        font_weight: btn.font_weight,
                        text_align: btn.text_align,
                        keypad_style: btn.keypad_style,
                        selected: btn.selected,
                        disabled: btn.disabled,
                        circular: btn.circular,
                        opens_menu: btn.opens_menu.clone(),
                        on_press: btn.on_press.clone(),
                    },
                ));
                id
            }
            Element::TextField(field) => {
                let mut style = convert_style(field.style);
                if style.size.width == Dimension::auto() {
                    style.size.width = length(240.0);
                }
                if style.size.height == Dimension::auto() {
                    style.size.height = length(34.0);
                }
                if sb {
                    style.flex_shrink = 0.0;
                }
                let id = self.taffy.new_leaf(style).expect("taffy text field");
                self.entries.push((
                    id,
                    sb,
                    ResolvedKind::TextField {
                        id: field.id.clone(),
                        value: field.value.clone(),
                        placeholder: field.placeholder.clone(),
                        font_size: field.font_size,
                        on_change: field.on_change,
                    },
                ));
                id
            }
            Element::Slider(slider) => {
                let mut style = convert_style(slider.style);
                if style.size.width == Dimension::auto() {
                    style.size.width = length(220.0);
                }
                if style.size.height == Dimension::auto() {
                    style.size.height = length(26.0);
                }
                if sb {
                    style.flex_shrink = 0.0;
                }
                let id = self.taffy.new_leaf(style).expect("taffy slider");
                self.entries.push((
                    id,
                    sb,
                    ResolvedKind::Slider {
                        id: slider.id.clone(),
                        label: slider.label.clone(),
                        tooltip: slider.tooltip.clone(),
                        value: slider.value,
                        min: slider.min,
                        max: slider.max,
                        step: slider.step,
                        on_change: slider.on_change,
                    },
                ));
                id
            }
            Element::Label(lbl) => {
                let mut style = convert_style(lbl.style);
                if sb {
                    style.flex_shrink = 0.0;
                }
                if style.size.height == Dimension::auto() {
                    style.size.height = length((lbl.font_size * 1.35).ceil());
                }
                let id = self.taffy.new_leaf(style).expect("taffy label");
                self.entries.push((
                    id,
                    sb,
                    ResolvedKind::Label {
                        id: lbl.id.clone(),
                        text: lbl.text.clone(),
                        font_size: lbl.font_size,
                        weight: lbl.weight,
                        align: lbl.align,
                        secondary: lbl.secondary,
                        color_override: lbl.color_override,
                        fade_left: lbl.fade_left,
                        ellipsis: lbl.ellipsis,
                        quantized_sizes: lbl.quantized_sizes,
                        table_cell: lbl.table_cell.clone(),
                    },
                ));
                id
            }
            Element::Panel(panel) => {
                let mut style = convert_style(panel.style);
                style.display = Display::Flex;
                style.flex_direction = FlexDirection::Column;
                let child = self.build_element(&panel.child, theme);
                let id = self
                    .taffy
                    .new_with_children(style, &[child])
                    .expect("taffy panel");
                self.entries
                    .push((id, sb, ResolvedKind::Panel { role: panel.role }));
                id
            }
            Element::Divider => {
                let style = Style {
                    size: TaffySize {
                        width: Dimension::auto(),
                        height: length(7.0),
                    },
                    flex_shrink: 0.0,
                    ..Style::default()
                };
                let id = self.taffy.new_leaf(style).expect("taffy divider");
                self.entries.push((id, sb, ResolvedKind::Divider));
                id
            }
            Element::Spacer { grow } => {
                let style = Style {
                    flex_grow: *grow,
                    ..Style::default()
                };
                self.taffy.new_leaf(style).expect("taffy spacer")
            }
        }
    }
}

/// Solves layout using `taffy`, computes scrollable sidebar extents, and returns final bounds.
pub fn resolve_tree<M: Clone>(
    root: &Element<M>,
    theme: &ThemeSpec,
    requested_size: Option<Size>,
    sidebar_scroll: f32,
    sidebar_t: f32,
    min_size: Size,
) -> ResolvedTree<M> {
    let mut builder = TreeBuilder::new(sidebar_t);
    let root_id = builder.build_element(root, theme);

    builder
        .taffy
        .compute_layout(
            root_id,
            TaffySize {
                width: AvailableSpace::MaxContent,
                height: AvailableSpace::MaxContent,
            },
        )
        .expect("compute preferred layout");
    let pref = builder.taffy.layout(root_id).expect("root layout");
    let preferred_size = Size::new(pref.size.width.ceil(), pref.size.height.ceil());
    let final_size = match requested_size {
        Some(req) => Size::new(
            req.width.max(min_size.width),
            req.height.max(min_size.height),
        ),
        None => preferred_size,
    };

    builder
        .taffy
        .compute_layout(
            root_id,
            TaffySize {
                width: AvailableSpace::Definite(final_size.width),
                height: AvailableSpace::Definite(final_size.height),
            },
        )
        .expect("compute final layout");

    let mut offsets = HashMap::new();
    collect_offsets(&builder.taffy, root_id, Point::ZERO, &mut offsets);

    let header_rect = builder
        .header_node
        .and_then(|id| offsets.get(&id).copied())
        .unwrap_or_else(|| Rect::new(0.0, 0.0, final_size.width, theme.chrome.titlebar_height));
    let sidebar_frame_rect = builder
        .sidebar_frame_node
        .and_then(|id| offsets.get(&id).copied());
    let sidebar_header_rect = builder
        .sidebar_header_node
        .and_then(|id| offsets.get(&id).copied());
    let sidebar_viewport = builder
        .sidebar_viewport_node
        .and_then(|id| offsets.get(&id).copied());

    let sidebar_max_scroll = match (sidebar_viewport, builder.sidebar_content_node) {
        (Some(vp), Some(content_id)) => offsets
            .get(&content_id)
            .map_or(0.0, |c| (c.height - vp.height + 12.0).max(0.0)),
        _ => 0.0,
    };
    let clamped_scroll = sidebar_scroll.clamp(0.0, sidebar_max_scroll);

    let (tl_x, tl_y) = if builder.sidebar_relocated_lights {
        let inset = theme.chrome.sidebar_outer_margin;
        let t = builder.sidebar_t;
        (
            GG_TRAFFIC_LEFT + (inset.left + GG_SIDEBAR_TRAFFIC_INSET - GG_TRAFFIC_LEFT) * t,
            GG_TRAFFIC_TOP + (inset.top + GG_SIDEBAR_TRAFFIC_INSET - GG_TRAFFIC_TOP) * t,
        )
    } else if theme.chrome.separate_titlebar {
        (
            GG_TRAFFIC_LEFT,
            header_rect.y + (header_rect.height - TRAFFIC_DIAMETER) * 0.5,
        )
    } else {
        (GG_TRAFFIC_LEFT, GG_TRAFFIC_TOP)
    };
    let traffic_lights = [
        Rect::new(tl_x, tl_y, TRAFFIC_DIAMETER, TRAFFIC_DIAMETER),
        Rect::new(
            tl_x + TRAFFIC_STEP,
            tl_y,
            TRAFFIC_DIAMETER,
            TRAFFIC_DIAMETER,
        ),
        Rect::new(
            tl_x + TRAFFIC_STEP * 2.0,
            tl_y,
            TRAFFIC_DIAMETER,
            TRAFFIC_DIAMETER,
        ),
    ];

    let mut nodes = Vec::with_capacity(builder.entries.len());
    for (node_id, in_sb, kind) in builder.entries {
        if let Some(mut rect) = offsets.get(&node_id).copied() {
            if in_sb && clamped_scroll > 0.0 {
                rect.y -= clamped_scroll;
            }
            nodes.push(ResolvedNode {
                rect,
                in_sidebar_body: in_sb,
                kind,
            });
        }
    }
    nodes.sort_by_key(|n| match n.kind {
        ResolvedKind::WindowBackdrop => 0,
        ResolvedKind::SheetBackdrop => 6,
        ResolvedKind::Titlebar { .. } | ResolvedKind::SidebarFrame => 1,
        ResolvedKind::Panel { .. } => 2,
        ResolvedKind::Container { .. } | ResolvedKind::List { .. } | ResolvedKind::Table { .. } => {
            3
        }
        ResolvedKind::Divider => 4,
        ResolvedKind::Button { .. }
        | ResolvedKind::Label { .. }
        | ResolvedKind::TextField { .. }
        | ResolvedKind::Slider { .. } => 5,
    });

    ResolvedTree {
        window_size: final_size,
        preferred_size,
        window_radius: theme.chrome.window_radius,
        header_rect,
        sidebar_frame_rect,
        sidebar_header_rect,
        sidebar_viewport,
        sidebar_scroll: clamped_scroll,
        sidebar_max_scroll,
        traffic_lights,
        nodes,
        context_menu: builder.context_menu,
        sheet: None,
    }
}

fn collect_offsets(
    taffy: &TaffyTree<()>,
    node: NodeId,
    origin: Point,
    out: &mut HashMap<NodeId, Rect>,
) {
    let Ok(layout) = taffy.layout(node) else {
        return;
    };
    let abs_x = origin.x + layout.location.x;
    let abs_y = origin.y + layout.location.y;
    out.insert(
        node,
        Rect::new(abs_x, abs_y, layout.size.width, layout.size.height),
    );
    if let Ok(children) = taffy.children(node) {
        for child in children {
            collect_offsets(taffy, child, Point::new(abs_x, abs_y), out);
        }
    }
}

fn convert_style(s: LayoutStyle) -> Style {
    Style {
        size: TaffySize {
            width: s.width.map(length).unwrap_or(Dimension::auto()),
            height: s.height.map(length).unwrap_or(Dimension::auto()),
        },
        min_size: TaffySize {
            width: s
                .min_width
                .map(length)
                .unwrap_or(LengthPercentageAuto::auto()),
            height: s
                .min_height
                .map(length)
                .unwrap_or(LengthPercentageAuto::auto()),
        },
        padding: to_taffy_rect(s.padding),
        margin: to_taffy_margin(s.margin),
        flex_grow: s.grow,
        align_items: match s.align {
            Align::Stretch => AlignItems::STRETCH,
            Align::Start => AlignItems::FLEX_START,
            Align::Center => AlignItems::CENTER,
            Align::End => AlignItems::FLEX_END,
        },
        justify_content: match s.justify {
            Justify::Start => JustifyContent::FLEX_START,
            Justify::Center => JustifyContent::CENTER,
            Justify::End => JustifyContent::FLEX_END,
            Justify::SpaceBetween => JustifyContent::SPACE_BETWEEN,
        },
        ..Style::default()
    }
}

pub(crate) fn to_taffy_rect(e: Edges) -> TaffyRect<LengthPercentage> {
    TaffyRect {
        top: length(e.top),
        right: length(e.right),
        bottom: length(e.bottom),
        left: length(e.left),
    }
}

pub(crate) fn to_taffy_margin(e: Edges) -> TaffyRect<LengthPercentageAuto> {
    TaffyRect {
        top: length(e.top),
        right: length(e.right),
        bottom: length(e.bottom),
        left: length(e.left),
    }
}
