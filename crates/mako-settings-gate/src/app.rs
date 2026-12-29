use mako_core::{ColorMode, Edges, Locale, QualityTier, Size, ThemeId};
use mako_theme::ButtonRole;
use mako_ui::{
    Align, Command, Element, FontWeight, Label, LayoutStyle, MakoApp, ViewContext, WindowScaffold,
};

use crate::i18n::{Strings, strings};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Section {
    #[default]
    General,
    Appearance,
}

#[derive(Debug, Clone, PartialEq)]
pub struct State {
    pub section: Section,
    pub launch_at_login: bool,
    pub run_as_admin: bool,
    pub display_name: String,
    pub dock_icon_size: f32,
}

impl Default for State {
    fn default() -> Self {
        Self {
            section: Section::default(),
            launch_at_login: false,
            run_as_admin: false,
            display_name: String::new(),
            dock_icon_size: 48.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Msg {
    Section(Section),
    ToggleLogin,
    ToggleAdmin,
    DisplayName(String),
    DockIconSize(f32),
    SetTheme(ThemeId),
    SetColor(ColorMode),
    SetQuality(QualityTier),
}

/// A small real Settings slice (General + Appearance) over the Mako SDK.
#[derive(Debug, Clone, Default)]
pub struct SettingsGateApp {
    state: State,
}

impl SettingsGateApp {
    pub fn section(&self) -> Section {
        self.state.section
    }

    pub fn launch_at_login(&self) -> bool {
        self.state.launch_at_login
    }

    pub fn run_as_admin(&self) -> bool {
        self.state.run_as_admin
    }

    pub fn display_name(&self) -> &str {
        &self.state.display_name
    }

    pub fn dock_icon_size(&self) -> f32 {
        self.state.dock_icon_size
    }
}

impl MakoApp for SettingsGateApp {
    type Message = Msg;

    fn title(&self, locale: Locale) -> String {
        strings(locale).app_title.to_string()
    }

    fn resizable(&self) -> bool {
        true
    }

    fn min_size(&self) -> Size {
        Size::new(600.0, 260.0)
    }

    fn update(&mut self, message: Msg, _now_unix_s: i64) -> Vec<Command> {
        match message {
            Msg::Section(section) => self.state.section = section,
            Msg::ToggleLogin => self.state.launch_at_login = !self.state.launch_at_login,
            Msg::ToggleAdmin => self.state.run_as_admin = !self.state.run_as_admin,
            Msg::DisplayName(name) => self.state.display_name = name,
            Msg::DockIconSize(size) => self.state.dock_icon_size = size,
            Msg::SetTheme(theme) => return vec![Command::SetTheme(theme)],
            Msg::SetColor(mode) => return vec![Command::SetColorMode(mode)],
            Msg::SetQuality(quality) => return vec![Command::SetQuality(quality)],
        }
        Vec::new()
    }

    fn view(&self, ctx: &ViewContext<'_>) -> Element<Msg> {
        let s = strings(ctx.locale);
        let sidebar = self.sidebar(s);
        let content = match self.state.section {
            Section::General => self.general_pane(s),
            Section::Appearance => self.appearance_pane(ctx, s),
        };
        Element::WindowScaffold(
            WindowScaffold::new(self.title(ctx.locale), content)
                .sidebar(176.0, sidebar)
                .status_bar(self.status_bar(s)),
        )
    }
}

impl SettingsGateApp {
    fn sidebar(&self, s: &Strings) -> Element<Msg> {
        let item = |label: &str, id: &str, section: Section| {
            Element::button(id, label, Msg::Section(section))
                .role(ButtonRole::ListRow)
                .selected(self.state.section == section)
                .font_size(13.0)
                .style(LayoutStyle::default().width(148.0).height(32.0))
                .into_element()
        };
        Element::vstack(vec![
            item(s.nav_general, "nav-general", Section::General),
            item(s.nav_appearance, "nav-appearance", Section::Appearance),
        ])
        .id("settings-nav")
        .style(
            LayoutStyle::default()
                .padding(Edges::new(10.0, 10.0, 10.0, 10.0))
                .gap(4.0),
        )
        .into_element()
    }

    fn status_bar(&self, s: &Strings) -> Element<Msg> {
        Element::hstack(vec![
            Label::new(s.validator_note)
                .id("settings-status")
                .font_size(11.0)
                .secondary()
                .style(LayoutStyle::default().width(420.0))
                .into_element(),
        ])
        .id("settings-status-bar")
        .style(LayoutStyle::default().height(24.0))
        .into_element()
    }

    fn pane(&self, heading: &str, children: Vec<Element<Msg>>) -> Element<Msg> {
        let mut items = vec![
            Label::new(heading)
                .font_size(20.0)
                .weight(FontWeight::Semibold)
                .style(LayoutStyle::default().height(30.0))
                .into_element(),
        ];
        items.extend(children);
        Element::vstack(items)
            .id("settings-pane")
            .style(
                LayoutStyle::default()
                    .width(420.0)
                    .padding(Edges::new(18.0, 16.0, 18.0, 16.0))
                    .gap(12.0),
            )
            .into_element()
    }

    fn general_pane(&self, s: &Strings) -> Element<Msg> {
        self.pane(
            s.section_general,
            vec![
                Label::new(s.general_intro)
                    .font_size(12.5)
                    .secondary()
                    .into_element(),
                Label::new(s.display_name_label)
                    .font_size(12.5)
                    .into_element(),
                Element::text_field(
                    "general-display-name",
                    self.state.display_name.as_str(),
                    s.display_name_hint,
                    Msg::DisplayName,
                )
                .style(LayoutStyle::default().width(320.0))
                .into_element(),
                Element::toggle_row(
                    "toggle-login",
                    s.login_label,
                    self.state.launch_at_login,
                    Msg::ToggleLogin,
                    Some(s.tooltip_login),
                ),
                Element::toggle_row(
                    "toggle-admin",
                    s.admin_label,
                    self.state.run_as_admin,
                    Msg::ToggleAdmin,
                    Some(s.tooltip_admin),
                ),
            ],
        )
    }

    fn appearance_pane(&self, ctx: &ViewContext<'_>, s: &Strings) -> Element<Msg> {
        let theme_selected = match ctx.theme().id {
            ThemeId::GoldenGate => "golden-gate",
            ThemeId::MacOs10 => "macos-10",
        };
        let theme = Element::segmented_control(
            "theme",
            &[
                ("golden-gate", s.theme_golden_gate),
                ("macos-10", s.theme_macos_10),
            ],
            theme_selected,
            |key| {
                Msg::SetTheme(if key == "golden-gate" {
                    ThemeId::GoldenGate
                } else {
                    ThemeId::MacOs10
                })
            },
        );

        let color_selected = match ctx.theme().mode {
            ColorMode::Dark => "dark",
            ColorMode::Light => "light",
        };
        let color = Element::segmented_control(
            "color",
            &[("dark", s.color_dark), ("light", s.color_light)],
            color_selected,
            |key| {
                Msg::SetColor(if key == "dark" {
                    ColorMode::Dark
                } else {
                    ColorMode::Light
                })
            },
        );

        let quality_selected = match ctx.theme().quality {
            QualityTier::High => "high",
            QualityTier::Balanced => "balanced",
            QualityTier::Lite => "lite",
        };
        let quality = Element::segmented_control(
            "quality",
            &[
                ("high", s.quality_high),
                ("balanced", s.quality_balanced),
                ("lite", s.quality_lite),
            ],
            quality_selected,
            |key| {
                Msg::SetQuality(match key {
                    "high" => QualityTier::High,
                    "balanced" => QualityTier::Balanced,
                    _ => QualityTier::Lite,
                })
            },
        );
        let icon_size = Element::slider(
            "dock-icon-size",
            s.dock_icon_size_label,
            self.state.dock_icon_size,
            32.0,
            64.0,
            2.0,
            Msg::DockIconSize,
        )
        .style(LayoutStyle::default().width(220.0).height(26.0))
        .tooltip(s.tooltip_dock_icon_size)
        .into_element();

        self.pane(
            s.section_appearance,
            vec![
                row(s.theme_label, theme),
                row(s.color_label, color),
                row(s.quality_label, quality),
                row(s.dock_icon_size_label, icon_size),
            ],
        )
    }
}

fn row(label: &str, control: Element<Msg>) -> Element<Msg> {
    Element::hstack(vec![
        Label::new(label)
            .font_size(12.5)
            .style(LayoutStyle::default().width(92.0))
            .into_element(),
        control,
    ])
    .style(LayoutStyle::default().gap(12.0).align(Align::Center))
    .into_element()
}
