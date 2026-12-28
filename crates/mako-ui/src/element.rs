use mako_core::{Color, Edges};
use mako_theme::{ButtonRole, SurfaceRole};

use crate::events::ContextMenu;
use crate::paint::TextAlign;

/// Stack layout axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StackDir {
    #[default]
    Vertical,
    Horizontal,
}

/// Cross-axis alignment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Align {
    #[default]
    Stretch,
    Start,
    Center,
    End,
}

/// Main-axis justification.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Justify {
    #[default]
    Start,
    Center,
    End,
    SpaceBetween,
}

/// Declarative layout constraints translated into `taffy::Style`.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct LayoutStyle {
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub min_width: Option<f32>,
    pub min_height: Option<f32>,
    pub padding: Edges,
    pub margin: Edges,
    pub gap: f32,
    pub grow: f32,
    pub align: Align,
    pub justify: Justify,
}

impl LayoutStyle {
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }

    pub fn height(mut self, h: f32) -> Self {
        self.height = Some(h);
        self
    }

    pub fn min_width(mut self, w: f32) -> Self {
        self.min_width = Some(w);
        self
    }

    pub fn min_height(mut self, h: f32) -> Self {
        self.min_height = Some(h);
        self
    }

    pub fn padding(mut self, p: Edges) -> Self {
        self.padding = p;
        self
    }

    pub fn margin(mut self, m: Edges) -> Self {
        self.margin = m;
        self
    }

    pub fn gap(mut self, g: f32) -> Self {
        self.gap = g;
        self
    }

    pub fn grow(mut self, factor: f32) -> Self {
        self.grow = factor;
        self
    }

    pub fn align(mut self, a: Align) -> Self {
        self.align = a;
        self
    }

    pub fn justify(mut self, j: Justify) -> Self {
        self.justify = j;
        self
    }
}

/// Top-level semantic window layout arranged dynamically by the active `ThemeSpec::chrome`.
#[derive(Debug, Clone)]
pub struct WindowScaffold<M> {
    pub title: String,
    pub toolbar: Option<Box<Element<M>>>,
    pub sidebar: Option<Box<Element<M>>>,
    pub sidebar_width: f32,
    pub content: Box<Element<M>>,
    pub context_menu: Option<ContextMenu<M>>,
}

impl<M> WindowScaffold<M> {
    pub fn new(title: impl Into<String>, content: Element<M>) -> Self {
        Self {
            title: title.into(),
            toolbar: None,
            sidebar: None,
            sidebar_width: 220.0,
            content: Box::new(content),
            context_menu: None,
        }
    }

    pub fn toolbar(mut self, el: Element<M>) -> Self {
        self.toolbar = Some(Box::new(el));
        self
    }

    pub fn sidebar(mut self, width: f32, el: Element<M>) -> Self {
        self.sidebar_width = width;
        self.sidebar = Some(Box::new(el));
        self
    }

    pub fn context_menu(mut self, menu: ContextMenu<M>) -> Self {
        self.context_menu = Some(menu);
        self
    }
}

/// Linear flex container.
#[derive(Debug, Clone)]
pub struct Stack<M> {
    pub id: Option<String>,
    pub dir: StackDir,
    pub style: LayoutStyle,
    pub children: Vec<Element<M>>,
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

/// Semantic interactive button.
#[derive(Debug, Clone)]
pub struct Button<M> {
    pub id: String,
    pub label: String,
    pub role: ButtonRole,
    pub font_size: f32,
    pub keypad_style: bool,
    pub col_span: u16,
    pub style: LayoutStyle,
    pub on_press: M,
}

/// Text label element.
#[derive(Debug, Clone)]
pub struct Label {
    pub id: Option<String>,
    pub text: String,
    pub font_size: f32,
    pub align: TextAlign,
    pub secondary: bool,
    pub color_override: Option<Color>,
    pub style: LayoutStyle,
}

/// Styled container surface (`Window`, `Glass`, `Inset`, `Popup`).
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
    Label(Label),
    Panel(Panel<M>),
    Spacer { grow: f32 },
}

impl<M> Element<M> {
    pub fn vstack(children: Vec<Self>) -> Stack<M> {
        Stack {
            id: None,
            dir: StackDir::Vertical,
            style: LayoutStyle::default(),
            children,
        }
    }

    pub fn hstack(children: Vec<Self>) -> Stack<M> {
        Stack {
            id: None,
            dir: StackDir::Horizontal,
            style: LayoutStyle::default(),
            children,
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
            role: ButtonRole::Secondary,
            font_size: 16.0,
            keypad_style: false,
            col_span: 1,
            style: LayoutStyle::default(),
            on_press,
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
    pub fn role(mut self, role: ButtonRole) -> Self {
        self.role = role;
        self
    }

    pub fn font_size(mut self, size: f32) -> Self {
        self.font_size = size;
        self
    }

    pub fn keypad(mut self) -> Self {
        self.keypad_style = true;
        self
    }

    pub fn col_span(mut self, span: u16) -> Self {
        self.col_span = span.max(1);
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

impl Label {
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            id: None,
            text: text.into(),
            font_size: 14.0,
            align: TextAlign::Left,
            secondary: false,
            color_override: None,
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

    pub fn align(mut self, align: TextAlign) -> Self {
        self.align = align;
        self
    }

    pub fn secondary(mut self) -> Self {
        self.secondary = true;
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
