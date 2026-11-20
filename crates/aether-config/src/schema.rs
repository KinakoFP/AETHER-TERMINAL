//! Schéma des fichiers de configuration.
//!
//! Chaque structure refuse les clés inconnues (`deny_unknown_fields`) pour
//! signaler les fautes de frappe, et chaque champ a une valeur par défaut
//! pour qu'un fichier partiel reste valide.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

// ---------------------------------------------------------------- main.toml

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MainConfig {
    pub general: General,
    pub shell: ShellIntegration,
    pub topbar: Topbar,
    pub statusbar: Statusbar,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct General {
    pub default_profile: String,
    pub scrollback: u32,
    pub confirm_close: bool,
    pub copy_on_select: bool,
    /// Lancer Aether à l'ouverture de session Windows.
    pub launch_at_startup: bool,
}

impl Default for General {
    fn default() -> Self {
        Self { default_profile: "auto".into(), scrollback: 10_000, confirm_close: true, copy_on_select: false, launch_at_startup: false }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Topbar {
    pub enabled: bool,
    pub show_profile: bool,
}

impl Default for Topbar {
    fn default() -> Self {
        Self { enabled: true, show_profile: true }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StatusItem {
    Profile,
    Cwd,
    Exit,
    Size,
    Pid,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Statusbar {
    pub enabled: bool,
    pub items: Vec<StatusItem>,
}

impl Default for Statusbar {
    fn default() -> Self {
        Self { enabled: true, items: vec![StatusItem::Profile, StatusItem::Cwd, StatusItem::Exit, StatusItem::Size] }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ShellIntegration {
    /// Charge le moteur de prompt d'Aether dans PowerShell à l'ouverture.
    pub integration: bool,
}

impl Default for ShellIntegration {
    fn default() -> Self {
        Self { integration: true }
    }
}

// ------------------------------------------------------------- plugins.toml

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PluginsFile {
    pub startup: StartupPlugins,
}

/// Plugins intégrés lancés à l'ouverture d'un shell intégré. Seuls des
/// plugins fournis avec Aether peuvent figurer ici : aucune commande libre.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct StartupPlugins {
    pub fetch: bool,
}

// ---------------------------------------------------------- appearance.toml

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Appearance {
    pub theme: String,
    pub accent: String,
    pub font: Font,
    pub cursor: Cursor,
    pub window: Window,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            theme: "aether".into(),
            accent: String::new(),
            font: Font::default(),
            cursor: Cursor::default(),
            window: Window::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Font {
    pub family: String,
    pub size: f32,
    pub line_height: f32,
    pub weight: String,
    pub weight_bold: String,
}

impl Default for Font {
    fn default() -> Self {
        Self {
            family: "Cascadia Code, JetBrains Mono, Consolas, monospace".into(),
            size: 14.0,
            line_height: 1.2,
            weight: "normal".into(),
            weight_bold: "bold".into(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CursorStyle {
    Block,
    Bar,
    Underline,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Cursor {
    pub style: CursorStyle,
    pub blink: bool,
}

impl Default for Cursor {
    fn default() -> Self {
        Self { style: CursorStyle::Bar, blink: true }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WindowEffect {
    None,
    Mica,
    Acrylic,
    Blur,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Window {
    pub opacity: f32,
    pub effect: WindowEffect,
    pub padding: u32,
    pub radius: u32,
    pub border_width: u32,
    pub gap: u32,
}

impl Default for Window {
    fn default() -> Self {
        Self { opacity: 0.92, effect: WindowEffect::Mica, padding: 10, radius: 10, border_width: 1, gap: 6 }
    }
}

// ---------------------------------------------------------- animations.toml

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Animations {
    pub enabled: bool,
    pub duration_ms: u32,
}

impl Default for Animations {
    fn default() -> Self {
        Self { enabled: true, duration_ms: 140 }
    }
}

// --------------------------------------------------------- keybindings.toml

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct KeybindingsFile {
    pub bindings: BTreeMap<String, String>,
}

/// Raccourci résolu : combinaison normalisée → action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Binding {
    pub keys: String,
    pub action: String,
}

// ----------------------------------------------------------- profiles.toml

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ProfilesFile {
    pub auto_detect: bool,
    pub profile: Vec<ProfileDef>,
}

impl Default for ProfilesFile {
    fn default() -> Self {
        Self { auto_detect: true, profile: Vec::new() }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ProfileDef {
    pub id: String,
    pub name: String,
    pub command: String,
    pub args: Vec<String>,
    pub cwd: Option<String>,
    pub env: BTreeMap<String, String>,
    pub theme: Option<String>,
    pub font_size: Option<f32>,
    /// Intégration du moteur de prompt pour ce profil (défaut : `[shell]` de main.toml).
    pub integration: Option<bool>,
    /// Masque un profil (utile pour cacher un profil détecté).
    pub hidden: bool,
}

// ------------------------------------------------------------------ thèmes

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Variant {
    Dark,
    Light,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Theme {
    pub id: String,
    pub name: String,
    pub variant: Variant,
    pub ui: UiColors,
    pub terminal: TerminalColors,
    /// Coloration de la ligne tapée (facultatif, déduit de la palette).
    #[serde(default)]
    pub syntax: crate::theme_ext::SyntaxColors,
    /// Dessin de la ligne de commande (facultatif).
    #[serde(default)]
    pub prompt: crate::theme_ext::PromptDef,
    /// Surcharges de fenêtre (facultatif).
    #[serde(default)]
    pub window: crate::theme_ext::WindowOverride,
    /// Renseigné au chargement : `true` si le thème vient du binaire.
    #[serde(default, skip_deserializing)]
    pub builtin: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiColors {
    pub background: String,
    pub surface: String,
    pub surface_alt: String,
    pub border: String,
    pub text: String,
    pub muted: String,
    pub accent: String,
    pub danger: String,
    pub success: String,
    pub warning: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TerminalColors {
    pub foreground: String,
    pub background: String,
    pub cursor: String,
    pub cursor_text: String,
    pub selection: String,
    pub black: String,
    pub red: String,
    pub green: String,
    pub yellow: String,
    pub blue: String,
    pub magenta: String,
    pub cyan: String,
    pub white: String,
    pub bright_black: String,
    pub bright_red: String,
    pub bright_green: String,
    pub bright_yellow: String,
    pub bright_blue: String,
    pub bright_magenta: String,
    pub bright_cyan: String,
    pub bright_white: String,
}

impl Theme {
    /// Toutes les couleurs du thème, avec leur nom de clé, pour la validation.
    pub fn colors(&self) -> Vec<(&'static str, &str)> {
        let u = &self.ui;
        let t = &self.terminal;
        vec![
            ("ui.background", &u.background),
            ("ui.surface", &u.surface),
            ("ui.surface_alt", &u.surface_alt),
            ("ui.border", &u.border),
            ("ui.text", &u.text),
            ("ui.muted", &u.muted),
            ("ui.accent", &u.accent),
            ("ui.danger", &u.danger),
            ("ui.success", &u.success),
            ("ui.warning", &u.warning),
            ("terminal.foreground", &t.foreground),
            ("terminal.background", &t.background),
            ("terminal.cursor", &t.cursor),
            ("terminal.cursor_text", &t.cursor_text),
            ("terminal.selection", &t.selection),
            ("terminal.black", &t.black),
            ("terminal.red", &t.red),
            ("terminal.green", &t.green),
            ("terminal.yellow", &t.yellow),
            ("terminal.blue", &t.blue),
            ("terminal.magenta", &t.magenta),
            ("terminal.cyan", &t.cyan),
            ("terminal.white", &t.white),
            ("terminal.bright_black", &t.bright_black),
            ("terminal.bright_red", &t.bright_red),
            ("terminal.bright_green", &t.bright_green),
            ("terminal.bright_yellow", &t.bright_yellow),
            ("terminal.bright_blue", &t.bright_blue),
            ("terminal.bright_magenta", &t.bright_magenta),
            ("terminal.bright_cyan", &t.bright_cyan),
            ("terminal.bright_white", &t.bright_white),
        ]
    }
}

// ------------------------------------------------------------ config finale

/// Configuration complète, validée, telle que l'interface la reçoit.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Config {
    pub main: MainConfig,
    pub appearance: Appearance,
    pub animations: Animations,
    pub keybindings: Vec<Binding>,
    pub profiles: ProfilesFile,
    pub plugins: PluginsFile,
    pub themes: BTreeMap<String, Theme>,
}
