use mako_core::Edges;
use mako_theme::ThemeSpec;
use taffy::prelude::{
    AlignItems, AlignSelf, Dimension, Display, FlexDirection, JustifyContent, LengthPercentageAuto,
    NodeId, Size as TaffySize, Style, length,
};
use taffy::{Overflow, Point as TaffyPoint};

use crate::element::WindowScaffold;
use crate::layout::TreeBuilder;
use crate::resolved::ResolvedKind;
use crate::style::{to_taffy_margin, to_taffy_rect};

const GG_HEADER_LEFT_PAD: f32 = 78.0;

impl<M: Clone> TreeBuilder<M> {
    pub(crate) fn build_scaffold(
        &mut self,
        scaffold: &WindowScaffold<M>,
        theme: &ThemeSpec,
    ) -> NodeId {
        self.context_menu = scaffold.context_menu.clone();
        if theme.chrome.sidebar_full_height && scaffold.sidebar.is_some() {
            return self.build_full_height_sidebar_scaffold(scaffold, theme);
        }
        self.build_stacked_scaffold(scaffold, theme)
    }

    /// Golden Gate open-sidebar layout: full-height floating glass card (`y = 8..H-8`) on the left
    /// housing relocated traffic lights + sidebar controls, beside the main column.
    fn build_full_height_sidebar_scaffold(
        &mut self,
        scaffold: &WindowScaffold<M>,
        theme: &ThemeSpec,
    ) -> NodeId {
        let chrome = theme.chrome;
        self.sidebar_relocated_lights = true;

        let mut sb_children = Vec::new();
        let mut sb_hdr_items = Vec::new();
        let sb_spacer = self
            .taffy
            .new_leaf(Style {
                flex_grow: 1.0,
                ..Style::default()
            })
            .expect("sb spacer");
        sb_hdr_items.push(sb_spacer);
        if let Some(sb_hdr) = &scaffold.sidebar_header {
            sb_hdr_items.push(self.build_element(sb_hdr, theme));
        }
        let t = self.sidebar_t;
        let live_w = (scaffold.sidebar_width * t).max(1.0);
        let sb_hdr_id = self
            .taffy
            .new_with_children(
                Style {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::CENTER,
                    size: TaffySize {
                        width: length(live_w),
                        height: length(chrome.header_btn_size + 10.0),
                    },
                    padding: to_taffy_rect(Edges::new(3.0, 8.0, 7.0, 72.0)),
                    flex_shrink: 0.0,
                    ..Style::default()
                },
                &sb_hdr_items,
            )
            .expect("sidebar header");
        self.sidebar_header_node = Some(sb_hdr_id);
        sb_children.push(sb_hdr_id);

        if let Some(sidebar) = &scaffold.sidebar {
            self.in_sidebar_body = true;
            let sb_body_child = self.build_element(sidebar, theme);
            self.in_sidebar_body = false;
            self.sidebar_content_node = Some(sb_body_child);

            let sb_body_wrap = self
                .taffy
                .new_with_children(
                    Style {
                        display: Display::Flex,
                        flex_direction: FlexDirection::Column,
                        flex_grow: 1.0,
                        flex_basis: length(0.0),
                        size: TaffySize {
                            width: length(scaffold.sidebar_width),
                            height: Dimension::auto(),
                        },
                        min_size: TaffySize {
                            width: length(scaffold.sidebar_width),
                            height: length(0.0),
                        },
                        overflow: TaffyPoint {
                            x: Overflow::Hidden,
                            y: Overflow::Hidden,
                        },
                        margin: to_taffy_margin(Edges::new(0.0, 0.0, 10.0, 0.0)),
                        padding: to_taffy_rect(Edges::new(2.0, 6.0, 2.0, 6.0)),
                        ..Style::default()
                    },
                    &[sb_body_child],
                )
                .expect("sidebar body wrapper");
            self.sidebar_viewport_node = Some(sb_body_wrap);
            sb_children.push(sb_body_wrap);
        }

        let m = chrome.sidebar_outer_margin;
        let live_margin = Edges::new(m.top, m.right * t, m.bottom, m.left * t);
        let sb_id = self
            .taffy
            .new_with_children(
                Style {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Column,
                    size: TaffySize {
                        width: length(live_w),
                        height: Dimension::auto(),
                    },
                    overflow: TaffyPoint {
                        x: Overflow::Hidden,
                        y: Overflow::Hidden,
                    },
                    flex_shrink: 0.0,
                    margin: to_taffy_margin(live_margin),
                    ..Style::default()
                },
                &sb_children,
            )
            .expect("taffy sidebar");
        self.sidebar_frame_node = Some(sb_id);
        self.entries
            .push((sb_id, false, ResolvedKind::SidebarFrame));

        let main_hdr = self.build_header_bar(scaffold, theme, false);
        let main_content = self.build_main_content(scaffold, theme, false);
        let main_col = self
            .taffy
            .new_with_children(
                Style {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Column,
                    flex_grow: 1.0,
                    ..Style::default()
                },
                &[main_hdr, main_content],
            )
            .expect("main col");

        let root_id = self
            .taffy
            .new_with_children(
                Style {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Row,
                    ..Style::default()
                },
                &[sb_id, main_col],
            )
            .expect("taffy root");
        self.entries
            .push((root_id, false, ResolvedKind::WindowBackdrop));
        root_id
    }

    /// Closed-sidebar Golden Gate OR classic macOS 10 stacked scaffold (separate titlebar + body).
    fn build_stacked_scaffold(
        &mut self,
        scaffold: &WindowScaffold<M>,
        theme: &ThemeSpec,
    ) -> NodeId {
        let chrome = theme.chrome;
        let mut root_children = Vec::new();

        if chrome.separate_titlebar {
            let tb_id = self
                .taffy
                .new_leaf(Style {
                    size: TaffySize {
                        width: Dimension::auto(),
                        height: length(chrome.titlebar_height),
                    },
                    flex_shrink: 0.0,
                    ..Style::default()
                })
                .expect("taffy titlebar");
            self.entries.push((
                tb_id,
                false,
                ResolvedKind::Titlebar {
                    title: scaffold.title.clone(),
                },
            ));
            self.header_node = Some(tb_id);
            root_children.push(tb_id);
        } else {
            root_children.push(self.build_header_bar(scaffold, theme, true));
        }

        let mut body_children = Vec::new();
        if let Some(sidebar) = &scaffold.sidebar {
            let mut sb_children = Vec::new();
            if let Some(sb_hdr) = &scaffold.sidebar_header {
                sb_children.push(self.build_element(sb_hdr, theme));
            }
            self.in_sidebar_body = true;
            let sb_body = self.build_element(sidebar, theme);
            self.in_sidebar_body = false;
            self.sidebar_content_node = Some(sb_body);

            let sb_wrap = self
                .taffy
                .new_with_children(
                    Style {
                        display: Display::Flex,
                        flex_direction: FlexDirection::Column,
                        flex_grow: 1.0,
                        flex_basis: length(0.0),
                        min_size: TaffySize {
                            width: LengthPercentageAuto::auto(),
                            height: length(0.0),
                        },
                        overflow: TaffyPoint {
                            x: Overflow::Visible,
                            y: Overflow::Hidden,
                        },
                        ..Style::default()
                    },
                    &[sb_body],
                )
                .expect("sb body");
            self.sidebar_viewport_node = Some(sb_wrap);
            sb_children.push(sb_wrap);
            let t = self.sidebar_t;
            let live_w = (scaffold.sidebar_width * t).max(1.0);
            let sb_id = self
                .taffy
                .new_with_children(
                    Style {
                        display: Display::Flex,
                        flex_direction: FlexDirection::Column,
                        size: TaffySize {
                            width: length(live_w),
                            height: Dimension::auto(),
                        },
                        overflow: TaffyPoint {
                            x: Overflow::Hidden,
                            y: Overflow::Hidden,
                        },
                        flex_shrink: 0.0,
                        margin: to_taffy_margin(chrome.sidebar_outer_margin),
                        padding: to_taffy_rect(Edges::all(8.0)),
                        gap: TaffySize {
                            width: length(6.0),
                            height: length(6.0),
                        },
                        ..Style::default()
                    },
                    &sb_children,
                )
                .expect("taffy sidebar");
            self.sidebar_frame_node = Some(sb_id);
            self.entries
                .push((sb_id, false, ResolvedKind::SidebarFrame));
            body_children.push(sb_id);
        }

        body_children.push(self.build_main_content(scaffold, theme, chrome.separate_titlebar));

        let body_id = self
            .taffy
            .new_with_children(
                Style {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Row,
                    flex_grow: 1.0,
                    ..Style::default()
                },
                &body_children,
            )
            .expect("taffy body");
        root_children.push(body_id);

        let root_id = self
            .taffy
            .new_with_children(
                Style {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Column,
                    ..Style::default()
                },
                &root_children,
            )
            .expect("taffy root");
        self.entries
            .push((root_id, false, ResolvedKind::WindowBackdrop));
        root_id
    }

    fn build_header_bar(
        &mut self,
        scaffold: &WindowScaffold<M>,
        theme: &ThemeSpec,
        include_left: bool,
    ) -> NodeId {
        let chrome = theme.chrome;
        let mut children = Vec::new();
        let has_split = scaffold.header_left.is_some() || scaffold.header_right.is_some();
        if has_split {
            if include_left && let Some(left) = &scaffold.header_left {
                children.push(self.build_element(left, theme));
            }
            children.push(
                self.taffy
                    .new_leaf(Style {
                        flex_grow: 1.0,
                        ..Style::default()
                    })
                    .expect("hdr spacer"),
            );
            if let Some(right) = &scaffold.header_right {
                children.push(self.build_element(right, theme));
            }
        } else if let Some(tb) = &scaffold.toolbar {
            let tb_node = self.build_element(tb, theme);
            let wrap = self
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
                    &[tb_node],
                )
                .expect("tb wrap");
            children.push(wrap);
        }

        let left_pad = if include_left {
            GG_HEADER_LEFT_PAD
        } else {
            12.0
        };
        let hdr_id = self
            .taffy
            .new_with_children(
                Style {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Row,
                    align_items: AlignItems::CENTER,
                    size: TaffySize {
                        width: Dimension::auto(),
                        height: length(chrome.titlebar_height),
                    },
                    padding: to_taffy_rect(Edges::new(7.0, 12.0, 3.0, left_pad)),
                    flex_shrink: 0.0,
                    ..Style::default()
                },
                &children,
            )
            .expect("integrated header");
        self.header_node = Some(hdr_id);
        hdr_id
    }

    fn build_main_content(
        &mut self,
        scaffold: &WindowScaffold<M>,
        theme: &ThemeSpec,
        include_classic_toolbar: bool,
    ) -> NodeId {
        let chrome = theme.chrome;
        let mut children = Vec::new();
        if include_classic_toolbar {
            let has_split = scaffold.header_left.is_some() || scaffold.header_right.is_some();
            if has_split {
                let mut bar = Vec::new();
                let hide_left = scaffold.sidebar.is_some() && scaffold.sidebar_header.is_some();
                if !hide_left && let Some(left) = &scaffold.header_left {
                    bar.push(self.build_element(left, theme));
                }
                bar.push(
                    self.taffy
                        .new_leaf(Style {
                            flex_grow: 1.0,
                            ..Style::default()
                        })
                        .expect("tb spacer"),
                );
                if let Some(right) = &scaffold.header_right {
                    bar.push(self.build_element(right, theme));
                }
                let row = self
                    .taffy
                    .new_with_children(
                        Style {
                            display: Display::Flex,
                            flex_direction: FlexDirection::Row,
                            align_items: AlignItems::CENTER,
                            flex_shrink: 0.0,
                            ..Style::default()
                        },
                        &bar,
                    )
                    .expect("classic toolbar");
                children.push(row);
            } else if let Some(tb) = &scaffold.toolbar {
                children.push(self.build_element(tb, theme));
            }
        }
        let gap = if include_classic_toolbar {
            chrome.control_gap
        } else {
            0.0
        };
        let content_node = self.build_element(&scaffold.content, theme);
        if let Some(inspector) = &scaffold.inspector {
            let inspector_node = self.build_element(inspector, theme);
            let mut content_style = self
                .taffy
                .style(content_node)
                .expect("content style")
                .clone();
            content_style.flex_grow = 1.0;
            self.taffy
                .set_style(content_node, content_style)
                .expect("content style set");
            let mut inspector_style = self
                .taffy
                .style(inspector_node)
                .expect("inspector style")
                .clone();
            inspector_style.flex_shrink = 0.0;
            self.taffy
                .set_style(inspector_node, inspector_style)
                .expect("inspector style set");
            let row = self
                .taffy
                .new_with_children(
                    Style {
                        display: Display::Flex,
                        flex_direction: FlexDirection::Row,
                        flex_grow: 1.0,
                        align_self: Some(AlignSelf::STRETCH),
                        size: TaffySize {
                            width: Dimension::percent(1.0),
                            height: Dimension::auto(),
                        },
                        gap: TaffySize {
                            width: length(gap),
                            height: length(gap),
                        },
                        ..Style::default()
                    },
                    &[content_node, inspector_node],
                )
                .expect("main and inspector row");
            children.push(row);
        } else {
            children.push(content_node);
        }
        if let Some(status_bar) = &scaffold.status_bar {
            let status_node = self.build_element(status_bar, theme);
            let mut status_style = self.taffy.style(status_node).expect("status style").clone();
            status_style.flex_shrink = 0.0;
            status_style.align_self = Some(AlignSelf::STRETCH);
            self.taffy
                .set_style(status_node, status_style)
                .expect("status style set");
            children.push(status_node);
        }
        self.taffy
            .new_with_children(
                Style {
                    display: Display::Flex,
                    flex_direction: FlexDirection::Column,
                    flex_grow: 1.0,
                    padding: to_taffy_rect(chrome.content_padding),
                    gap: TaffySize {
                        width: length(gap),
                        height: length(gap),
                    },
                    ..Style::default()
                },
                &children,
            )
            .expect("taffy main")
    }
}
