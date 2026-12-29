use mako_core::Locale;

/// Labels owned by the validator slice; both locales ship together.
#[derive(Debug, Clone, Copy)]
pub struct Strings {
    pub app_title: &'static str,
    pub nav_general: &'static str,
    pub nav_appearance: &'static str,
    pub section_general: &'static str,
    pub section_appearance: &'static str,
    pub general_intro: &'static str,
    pub login_label: &'static str,
    pub admin_label: &'static str,
    pub on_label: &'static str,
    pub off_label: &'static str,
    pub validator_note: &'static str,
    pub display_name_label: &'static str,
    pub display_name_hint: &'static str,
    pub theme_label: &'static str,
    pub theme_golden_gate: &'static str,
    pub theme_macos_10: &'static str,
    pub color_label: &'static str,
    pub color_dark: &'static str,
    pub color_light: &'static str,
    pub quality_label: &'static str,
    pub quality_high: &'static str,
    pub quality_balanced: &'static str,
    pub quality_lite: &'static str,
}

pub const EN_US: Strings = Strings {
    app_title: "Settings",
    nav_general: "General",
    nav_appearance: "Appearance",
    section_general: "General",
    section_appearance: "Appearance",
    general_intro: "A small Settings validator slice built only on the Mako SDK.",
    login_label: "Start Mako at login",
    admin_label: "Run as administrator",
    on_label: "On",
    off_label: "Off",
    validator_note: "Validator only: these controls stay in memory.",
    display_name_label: "Display name",
    display_name_hint: "Type a name",
    theme_label: "Theme",
    theme_golden_gate: "Golden Gate",
    theme_macos_10: "macOS 10",
    color_label: "Color",
    color_dark: "Dark",
    color_light: "Light",
    quality_label: "Quality",
    quality_high: "High",
    quality_balanced: "Balanced",
    quality_lite: "Lite",
};

pub const PT_BR: Strings = Strings {
    app_title: "Configurações",
    nav_general: "Geral",
    nav_appearance: "Aparência",
    section_general: "Geral",
    section_appearance: "Aparência",
    general_intro: "Uma pequena fatia validadora de Configurações feita só com o Mako SDK.",
    login_label: "Iniciar o Mako ao entrar",
    admin_label: "Executar como administrador",
    on_label: "Ativado",
    off_label: "Desativado",
    validator_note: "Apenas validador: estes controles ficam em memória.",
    display_name_label: "Nome de exibição",
    display_name_hint: "Digite um nome",
    theme_label: "Tema",
    theme_golden_gate: "Golden Gate",
    theme_macos_10: "macOS 10",
    color_label: "Cor",
    color_dark: "Escuro",
    color_light: "Claro",
    quality_label: "Qualidade",
    quality_high: "Alta",
    quality_balanced: "Equilibrada",
    quality_lite: "Leve",
};

pub const fn strings(locale: Locale) -> &'static Strings {
    match locale {
        Locale::EnUs => &EN_US,
        Locale::PtBr => &PT_BR,
    }
}
