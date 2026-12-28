use std::collections::HashMap;

use mako_core::{Edges, Point, Rect, Size};
use mako_theme::ThemeSpec;
use taffy::prelude::{
    AlignItems, AvailableSpace, Dimension, Display, FlexDirection, GridPlacement, JustifyContent,
    LengthPercentage, LengthPercentageAuto, NodeId, Rect as TaffyRect, Size as TaffySize, Style,
    TaffyTree, length,
};

use crate::element::{Align, Element, Justify, LayoutStyle, StackDir, WindowScaffold};
use crate::events::ContextMenu;
use crate::resolved::{ResolvedKind, ResolvedNode, ResolvedTree};

const TRAFFIC_DIAMETER: f32 = 12.0;
const TRAFFIC_STEP: f32 = 20.0;
const TRAFFIC_LEFT_PAD: f32 = 14.0;
const TRAFFIC_RESERVE_W: f32 = 72.0;

struct TreeBuilder<M> {
    taffy: TaffyTree<()>,
    entries: Vec<(NodeId, ResolvedKind<M>)>,
    context_menu: Option<ContextMenu<M>>,
    header_node: Option<NodeId>,
}

impl<M: Clone> TreeBuilder<M> {
    fn new() -> Self {
        Self {
            taffy: TaffyTree::new(),
            entries: Vec::new(),
            context_menu: None,
            header_node: None,
        }
    }

    fn build_element(&mut self, el: &Element<M>, theme: &ThemeSpec) -> NodeId {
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
                let children: Vec<NodeId> = stack
                    .children
                    .iter()
                    .map(|c| self.build_element(c, theme))
                    .collect();
                let id = self
                    .taffy
                    .new_with_children(style, &children)
                    .expect("taffy stack");
                self.entries.push((
                    id,
                    ResolvedKind::Container {
                        id: stack.id.clone(),
                    },
                ));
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
                    ResolvedKind::Container {
                        id: grid.id.clone(),
                    },
                ));
                id
            }
            Element::Button(btn) => {
                let mut style = convert_style(btn.style);
                if btn.col_span > 1 {
                    style.grid_column = taffy::Line {
                        start: GridPlacement::Auto,
                        end: GridPlacement::Span(btn.col_span),
                    };
                }
                let id = self.taffy.new_leaf(style).expect("taffy button");
                self.entries.push((
                    id,
                    ResolvedKind::Button {
                        id: btn.id.clone(),
                        label: btn.label.clone(),
                        role: btn.role,
                        font_size: btn.font_size,
                        keypad_style: btn.keypad_style,
                        on_press: btn.on_press.clone(),
                    },
                ));
                id
            }
            Element::Label(lbl) => {
                let mut style = convert_style(lbl.style);
                if style.size.height == Dimension::auto() {
                    style.size.height = length((lbl.font_size * 1.35).ceil());
                }
                let id = self.taffy.new_leaf(style).expect("taffy label");
                self.entries.push((
                    id,
                    ResolvedKind::Label {
                        id: lbl.id.clone(),
                        text: lbl.text.clone(),
                        font_size: lbl.font_size,
                        align: lbl.align,
                        secondary: lbl.secondary,
                        color_override: lbl.color_override,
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
                    .push((id, ResolvedKind::Panel { role: panel.role }));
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

    fn build_scaffold(&mut self, scaffold: &WindowScaffold<M>, theme: &ThemeSpec) -> NodeId {
        self.context_menu = scaffold.context_menu.clone();
        let chrome = theme.chrome;

        let mut root_children = Vec::new();
        if chrome.separate_titlebar {
            let tb_style = Style {
                size: TaffySize {
                    width: Dimension::auto(),
                    height: length(chrome.titlebar_height),
                },
                flex_shrink: 0.0,
                ..Style::default()
            };
            let tb_id = self.taffy.new_leaf(tb_style).expect("taffy titlebar");
            self.entries.push((
                tb_id,
                ResolvedKind::Titlebar {
                    title: scaffold.title.clone(),
                },
            ));
            self.header_node = Some(tb_id);
            root_children.push(tb_id);
        } else {
            // Golden Gate integrated header: reserves top-left for traffic lights, right for toolbar.
            let mut hdr_children = Vec::new();
            let traffic_spacer = self
                .taffy
                .new_leaf(Style {
                    size: TaffySize {
                        width: length(TRAFFIC_RESERVE_W),
                        height: length(chrome.titlebar_height),
                    },
                    flex_shrink: 0.0,
                    ..Style::default()
                })
                .expect("traffic spacer");
            hdr_children.push(traffic_spacer);
            if let Some(toolbar) = &scaffold.toolbar {
                let tb_wrap = self.build_element(toolbar, theme);
                let wrapper = self
                    .taffy
                    .new_with_children(
                        Style {
                            display: Display::Flex,
                            flex_direction: FlexDirection::Row,
                            flex_grow: 1.0,
                            align_items: AlignItems::CENTER,
                            justify_content: JustifyContent::FLEX_END,
                            ..Style::default()
                        },
                        &[tb_wrap],
                    )
                    .expect("toolbar wrapper");
                hdr_children.push(wrapper);
            }
            let hdr_style = Style {
                display: Display::Flex,
                flex_direction: FlexDirection::Row,
                align_items: AlignItems::CENTER,
                size: TaffySize {
                    width: Dimension::auto(),
                    height: length(chrome.titlebar_height),
                },
                padding: to_taffy_rect(Edges::new(6.0, 10.0, 0.0, 0.0)),
                flex_shrink: 0.0,
                ..Style::default()
            };
            let hdr_id = self
                .taffy
                .new_with_children(hdr_style, &hdr_children)
                .expect("integrated header");
            self.header_node = Some(hdr_id);
            root_children.push(hdr_id);
        }

        let mut body_children = Vec::new();
        if let Some(sidebar) = &scaffold.sidebar {
            let sb_child = self.build_element(sidebar, theme);
            let sb_style = Style {
                display: Display::Flex,
                flex_direction: FlexDirection::Column,
                size: TaffySize {
                    width: length(scaffold.sidebar_width),
                    height: Dimension::auto(),
                },
                flex_shrink: 0.0,
                margin: to_taffy_margin(chrome.sidebar_outer_margin),
                padding: to_taffy_rect(Edges::all(10.0)),
                ..Style::default()
            };
            let sb_id = self
                .taffy
                .new_with_children(sb_style, &[sb_child])
                .expect("taffy sidebar");
            self.entries.push((sb_id, ResolvedKind::SidebarFrame));
            body_children.push(sb_id);
        }

        let mut main_children = Vec::new();
        if chrome.separate_titlebar
            && let Some(toolbar) = &scaffold.toolbar
        {
            main_children.push(self.build_element(toolbar, theme));
        }
        main_children.push(self.build_element(&scaffold.content, theme));

        let main_style = Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            flex_grow: 1.0,
            padding: to_taffy_rect(chrome.content_padding),
            gap: TaffySize {
                width: length(chrome.control_gap),
                height: length(chrome.control_gap),
            },
            ..Style::default()
        };
        let main_id = self
            .taffy
            .new_with_children(main_style, &main_children)
            .expect("taffy main");
        body_children.push(main_id);

        let body_style = Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Row,
            flex_grow: 1.0,
            ..Style::default()
        };
        let body_id = self
            .taffy
            .new_with_children(body_style, &body_children)
            .expect("taffy body");
        root_children.push(body_id);

        let root_style = Style {
            display: Display::Flex,
            flex_direction: FlexDirection::Column,
            ..Style::default()
        };
        let root_id = self
            .taffy
            .new_with_children(root_style, &root_children)
            .expect("taffy root");
        self.entries.push((root_id, ResolvedKind::WindowBackdrop));
        root_id
    }
}

/// Solves layout using `taffy` and derives both the natural preferred size and final bounds.
pub fn resolve_tree<M: Clone>(
    root: &Element<M>,
    theme: &ThemeSpec,
    requested_size: Option<Size>,
) -> ResolvedTree<M> {
    let mut builder = TreeBuilder::new();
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
    let pref_layout = builder.taffy.layout(root_id).expect("root layout");
    let preferred_size = Size::new(
        pref_layout.size.width.ceil(),
        pref_layout.size.height.ceil(),
    );

    let final_size = match requested_size {
        Some(req) => Size::new(
            req.width.max(preferred_size.width),
            req.height.max(preferred_size.height),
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
    let cy = header_rect.y
        + (header_rect.height - TRAFFIC_DIAMETER) * 0.5
        + if theme.chrome.separate_titlebar {
            0.0
        } else {
            3.0
        };
    let traffic_lights = [
        Rect::new(TRAFFIC_LEFT_PAD, cy, TRAFFIC_DIAMETER, TRAFFIC_DIAMETER),
        Rect::new(
            TRAFFIC_LEFT_PAD + TRAFFIC_STEP,
            cy,
            TRAFFIC_DIAMETER,
            TRAFFIC_DIAMETER,
        ),
        Rect::new(
            TRAFFIC_LEFT_PAD + TRAFFIC_STEP * 2.0,
            cy,
            TRAFFIC_DIAMETER,
            TRAFFIC_DIAMETER,
        ),
    ];

    let mut nodes = Vec::with_capacity(builder.entries.len());
    for (node_id, kind) in builder.entries {
        if let Some(rect) = offsets.get(&node_id).copied() {
            nodes.push(ResolvedNode { rect, kind });
        }
    }
    nodes.sort_by_key(|n| match n.kind {
        ResolvedKind::WindowBackdrop => 0,
        ResolvedKind::Titlebar { .. } | ResolvedKind::SidebarFrame => 1,
        ResolvedKind::Panel { .. } => 2,
        ResolvedKind::Container { .. } => 3,
        ResolvedKind::Button { .. } | ResolvedKind::Label { .. } => 4,
    });

    ResolvedTree {
        window_size: final_size,
        preferred_size,
        window_radius: theme.chrome.window_radius,
        header_rect,
        traffic_lights,
        nodes,
        context_menu: builder.context_menu,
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

fn to_taffy_rect(e: Edges) -> TaffyRect<LengthPercentage> {
    TaffyRect {
        top: length(e.top),
        right: length(e.right),
        bottom: length(e.bottom),
        left: length(e.left),
    }
}

fn to_taffy_margin(e: Edges) -> TaffyRect<LengthPercentageAuto> {
    TaffyRect {
        top: length(e.top),
        right: length(e.right),
        bottom: length(e.bottom),
        left: length(e.left),
    }
}
