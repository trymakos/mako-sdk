use mako_core::Color;
use mako_theme::{ButtonRole, SurfaceRole};

use crate::events::{ContextMenu, FontWeight, IconKind};
use crate::paint::TextAlign;
pub use crate::style::{Align, Justify, LayoutStyle, StackDir};

/// Top-level semantic window layout arranged dynamically by the active `ThemeSpec::chrome`.
#[derive(Debug, Clone)]
pub struct WindowScaffold<M> {
    pub title: String,
    pub toolbar: Option<Box<Element<M>>>,
    pub header_left: Option<Box<Element<M>>>,
    pub header_right: Option<Box<Element<M>>>,
    pub sidebar_header: Option<Box<Element<M>>>,
    pub sidebar: Option<Box<Element<M>>>,
    pub sidebar_width: f32,
    pub content: Box<Element<M>>,
    /// Optional right-hand inspector column beside the content.
    pub inspector: Option<Box<Element<M>>>,
    /// Optional bottom status bar below the content and inspector.
    pub status_bar: Option<Box<Element<M>>>,
    pub context_menu: Option<ContextMenu<M>>,
}

/// Linear flex container.
#[derive(Debug, Clone)]
pub struct Stack<M> {
    pub id: Option<String>,
    pub dir: StackDir,
    pub style: LayoutStyle,
    pub children: Vec<Element<M>>,
    /// When true, this stack is a semantic `List` container (see `Element::list`).
    pub list: bool,
    /// When set, this stack is a semantic `Table` container with this id.
    pub table: Option<String>,
}

/// Position of a button inside a semantic `List`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListItemMeta {
    pub list_id: String,
    pub index: usize,
    pub count: usize,
}

/// Position and role of a label used as a table cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableCellMeta {
    pub table_id: String,
    pub row_index: usize,
    pub col_index: usize,
    pub row_count: usize,
    pub col_count: usize,
    pub header: bool,
}

/// Uniform CSS-Grid container backed by `taffy`.
#[derive(Debug, Clone)]
pub struct Grid<M> {
    pub id: Option<String>,
    pub columns: usize,
    pub column_width: f32,
    pub row_height: f32,
    pub gap: f32,
    pub style: LayoutStyle,
    pub children: Vec<Element<M>>,
}

/// Semantic interactive button, list row, or readout card.
#[derive(Debug, Clone)]
pub struct Button<M> {
    pub id: String,
    pub label: String,
    /// Optional top secondary line (used by 2-line sidebar `ListRow` entries).
    pub sublabel: Option<String>,
    /// Optional left semantic tag (used by `Card` rows such as `HEX`/`DEC`/`OCT`/`BIN`).
    pub left_tag: Option<String>,
    pub icon: Option<IconKind>,
    pub role: ButtonRole,
    /// When present, this button renders and behaves as a toggle switch with this state.
    pub toggle: Option<bool>,
    /// When present, this button is a segmented-control choice with this selected state.
    pub choice: Option<bool>,
    /// Optional help text shown on hover/focus and exposed as an accessibility description.
    pub tooltip: Option<String>,
    pub font_size: f32,
    pub font_weight: FontWeight,
    pub text_align: TextAlign,
    pub keypad_style: bool,
    pub selected: bool,
    pub disabled: bool,
    pub circular: bool,
    pub col_span: u16,
    /// Some when this button is a row of a semantic `List`.
    pub list_item: Option<ListItemMeta>,
    pub opens_menu: Option<ContextMenu<M>>,
    pub style: LayoutStyle,
    pub on_press: M,
}

/// Single-line editable text field. `on_change` receives the complete new value.
#[derive(Debug, Clone)]
pub struct TextField<M> {
    pub id: String,
    pub value: String,
    pub placeholder: String,
    pub font_size: f32,
    pub style: LayoutStyle,
    pub on_change: fn(String) -> M,
}

/// Text label element.
#[derive(Debug, Clone)]
pub struct Label {
    pub id: Option<String>,
    pub text: String,
    pub font_size: f32,
    pub weight: FontWeight,
    pub align: TextAlign,
    pub secondary: bool,
    pub color_override: Option<Color>,
    pub fade_left: f32,
    pub ellipsis: bool,
    pub quantized_sizes: Option<&'static [f32]>,
    pub table_cell: Option<TableCellMeta>,
    pub style: LayoutStyle,
}

/// Styled container surface (`Window`, `Glass`, `Inset`, `Popup`, `Card`).
#[derive(Debug, Clone)]
pub struct Panel<M> {
    pub id: Option<String>,
    pub role: SurfaceRole,
    pub style: LayoutStyle,
    pub child: Box<Element<M>>,
}

/// Declarative UI tree node.
#[derive(Debug, Clone)]
pub enum Element<M> {
    WindowScaffold(WindowScaffold<M>),
    Stack(Stack<M>),
    Grid(Grid<M>),
    Button(Button<M>),
    TextField(TextField<M>),
    Slider(crate::slider::Slider<M>),
    Label(Label),
    Panel(Panel<M>),
    ScrollView(crate::scroll_view::ScrollView<M>),
    Divider,
    Spacer { grow: f32 },
}

impl<M> Element<M> {
    pub fn vstack(children: Vec<Self>) -> Stack<M> {
        Stack {
            id: None,
            dir: StackDir::Vertical,
            style: LayoutStyle::default(),
            children,
            list: false,
            table: None,
        }
    }

    pub fn hstack(children: Vec<Self>) -> Stack<M> {
        Stack {
            id: None,
            dir: StackDir::Horizontal,
            style: LayoutStyle::default(),
            children,
            list: false,
            table: None,
        }
    }

    pub fn grid(
        columns: usize,
        column_width: f32,
        row_height: f32,
        children: Vec<Self>,
    ) -> Grid<M> {
        Grid {
            id: None,
            columns: columns.max(1),
            column_width,
            row_height,
            gap: 8.0,
            style: LayoutStyle::default(),
            children,
        }
    }

    pub fn button(id: impl Into<String>, label: impl Into<String>, on_press: M) -> Button<M> {
        Button {
            id: id.into(),
            label: label.into(),
            sublabel: None,
            left_tag: None,
            icon: None,
            role: ButtonRole::Secondary,
            toggle: None,
            choice: None,
            tooltip: None,
            font_size: 16.0,
            font_weight: FontWeight::Regular,
            text_align: TextAlign::Center,
            keypad_style: false,
            selected: false,
            disabled: false,
            circular: false,
            col_span: 1,
            list_item: None,
            opens_menu: None,
            style: LayoutStyle::default(),
            on_press,
        }
    }

    pub fn text_field(
        id: impl Into<String>,
        value: impl Into<String>,
        placeholder: impl Into<String>,
        on_change: fn(String) -> M,
    ) -> TextField<M> {
        TextField {
            id: id.into(),
            value: value.into(),
            placeholder: placeholder.into(),
            font_size: 14.0,
            style: LayoutStyle::default(),
            on_change,
        }
    }

    pub fn panel(role: SurfaceRole, child: Self) -> Panel<M> {
        Panel {
            id: None,
            role,
            style: LayoutStyle::default(),
            child: Box::new(child),
        }
    }

    pub fn divider() -> Self {
        Self::Divider
    }

    pub fn spacer(grow: f32) -> Self {
        Self::Spacer { grow }
    }
}

impl<M> Stack<M> {
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    pub fn style(mut self, style: LayoutStyle) -> Self {
        self.style = style;
        self
    }

    pub fn into_element(self) -> Element<M> {
        Element::Stack(self)
    }
}

impl<M> Grid<M> {
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap;
        self
    }

    pub fn style(mut self, style: LayoutStyle) -> Self {
        self.style = style;
        self
    }

    pub fn into_element(self) -> Element<M> {
        Element::Grid(self)
    }
}

impl<M> Button<M> {
    pub fn sublabel(mut self, text: impl Into<String>) -> Self {
        self.sublabel = Some(text.into());
        self
    }

    pub fn left_tag(mut self, tag: impl Into<String>) -> Self {
        self.left_tag = Some(tag.into());
        self
    }

    pub fn icon(mut self, icon: IconKind) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn role(mut self, role: ButtonRole) -> Self {
        self.role = role;
        self
    }

    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size = size;
        self
    }

    pub fn font_weight(mut self, weight: FontWeight) -> Self {
        self.font_weight = weight;
        self
    }

    pub fn text_align(mut self, align: TextAlign) -> Self {
        self.text_align = align;
        self
    }

    pub fn keypad(mut self) -> Self {
        self.keypad_style = true;
        self
    }

    pub fn selected(mut self, is_selected: bool) -> Self {
        self.selected = is_selected;
        self
    }

    pub fn disabled(mut self, is_disabled: bool) -> Self {
        self.disabled = is_disabled;
        self
    }

    pub fn circular(mut self) -> Self {
        self.circular = true;
        self
    }

    pub fn col_span(mut self, span: u16) -> Self {
        self.col_span = span.max(1);
        self
    }

    pub fn opens_menu(mut self, menu: ContextMenu<M>) -> Self {
        self.opens_menu = Some(menu);
        self
    }

    pub fn style(mut self, style: LayoutStyle) -> Self {
        self.style = style;
        self
    }

    pub fn into_element(self) -> Element<M> {
        Element::Button(self)
    }
}

impl<M> TextField<M> {
    pub fn style(mut self, style: LayoutStyle) -> Self {
        self.style = style;
        self
    }

    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size = size;
        self
    }

    pub fn into_element(self) -> Element<M> {
        Element::TextField(self)
    }
}

impl Label {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            id: None,
            text: text.into(),
            font_size: 14.0,
            weight: FontWeight::Regular,
            align: TextAlign::Left,
            secondary: false,
            color_override: None,
            fade_left: 0.0,
            ellipsis: false,
            quantized_sizes: None,
            table_cell: None,
            style: LayoutStyle::default(),
        }
    }

    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size = size;
        self
    }

    pub fn weight(mut self, weight: FontWeight) -> Self {
        self.weight = weight;
        self
    }

    pub fn align(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }

    pub fn secondary(mut self) -> Self {
        self.secondary = true;
        self
    }

    pub fn color(mut self, c: Color) -> Self {
        self.color_override = Some(c);
        self
    }

    pub fn fade_left(mut self, dip: f32) -> Self {
        self.fade_left = dip.max(0.0);
        self
    }

    pub fn ellipsis(mut self) -> Self {
        self.ellipsis = true;
        self
    }

    pub fn quantized_sizes(mut self, sizes: &'static [f32]) -> Self {
        self.quantized_sizes = Some(sizes);
        self
    }

    pub fn style(mut self, style: LayoutStyle) -> Self {
        self.style = style;
        self
    }

    pub fn into_element<M>(self) -> Element<M> {
        Element::Label(self)
    }
}

impl<M> Panel<M> {
    pub fn id(mut self, id: impl Into<String>) -> Self {
        self.id = Some(id.into());
        self
    }

    pub fn style(mut self, style: LayoutStyle) -> Self {
        self.style = style;
        self
    }

    pub fn into_element(self) -> Element<M> {
        Element::Panel(self)
    }
}
