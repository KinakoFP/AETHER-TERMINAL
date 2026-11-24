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
        Self { default_profile: "auto".into(), scrollback: 10_000, confirm_close: true, copy_on_select: true, launch_at_startup: false }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TopbarStyle {
    /// Barre d'onglets classique, collée en haut.
    #[default]
    Tabs,
    /// Deux capsules flottantes : onglets numérotés à gauche, infos à droite.
    Pills,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Topbar {
    pub enabled: bool,
    pub show_profile: bool,
    pub style: TopbarStyle,
}

impl Default for Topbar {
    fn default() -> Self {
        Self { enabled: true, show_profile: true, style: TopbarStyle::Tabs }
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PluginsFile {
    /// Plugins branchés dans le shell (raccourcis, fonctions, autosuggestion).
    pub enabled: Vec<PluginId>,
    pub startup: StartupPlugins,
    pub aefind: AefindOptions,
    pub aejump: AejumpOptions,
}

impl Default for PluginsFile {
    fn default() -> Self {
        Self {
            enabled: PluginId::ALL.to_vec(),
            startup: StartupPlugins::default(),
            aefind: AefindOptions::default(),
            aejump: AejumpOptions::default(),
        }
    }
}

impl PluginsFile {
    pub fn has(&self, id: PluginId) -> bool {
        self.enabled.contains(&id)
    }
}

/// Plugins qui s'installent dans le shell. Les autres commandes (aegit,
/// aepeek, aehelp…) sont toujours disponibles et n'ont rien à brancher.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PluginId {
    /// `j motif` : aller dans un dossier fréquent.
    Aejump,
    /// Raccourcis de recherche floue (fichiers, historique, dossiers).
    Aefind,
    /// Suggestion grisée tirée de l'historique.
    Aesuggest,
    /// `aefiles` change le dossier du shell en sortant.
    Aefiles,
}

impl PluginId {
    pub const ALL: [PluginId; 4] = [PluginId::Aejump, PluginId::Aefind, PluginId::Aesuggest, PluginId::Aefiles];
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AefindOptions {
    /// Insérer un fichier choisi dans la ligne.
    pub files: String,
    /// Remplacer la ligne par une commande de l'historique.
    pub history: String,
    /// Aller dans un dossier choisi.
    pub folders: String,
}

impl Default for AefindOptions {
    fn default() -> Self {
        Self { files: "ctrl+t".into(), history: "ctrl+r".into(), folders: "alt+c".into() }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AejumpOptions {
    /// Nom de la commande de saut (`j` par défaut ; `<nom>i` pour la liste).
    pub command: String,
}

impl Default for AejumpOptions {
    fn default() -> Self {
        Self { command: "j".into() }
    }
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
    /// `classic` : fenêtre avec barre d'onglets. `tiling` : bureau en tuiles
    /// façon Arch/Hyprland, quel que soit le thème.
    pub mode: DisplayMode,
    pub theme: String,
    pub accent: String,
    pub font: Font,
    pub cursor: Cursor,
    pub window: Window,
    /// Forme de la ligne de commande, indépendante du thème.
    pub prompt: PromptOverride,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DisplayMode {
    /// Fenêtre classique : barre d'onglets, contrôles de fenêtre.
    #[default]
    Classic,
    /// Bureau en tuiles : fenêtres flottantes et transparentes, barre façon
    /// Waybar, pas de cadre Windows, fenêtre agrandie. Le thème garde ses
    /// couleurs mais n'impose plus ni opacité ni effet.
    Tiling,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PromptOverride {
    /// Absent : la forme choisie par le thème.
    pub style: Option<crate::theme_ext::PromptStyle>,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            mode: DisplayMode::Classic,
            theme: "aether".into(),
            accent: String::new(),
            font: Font::default(),
            cursor: Cursor::default(),
            window: Window::default(),
            prompt: PromptOverride::default(),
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

/// Façon de présenter les panneaux (fond, bord, coins, focus).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WindowStyle {
    /// Fond translucide, bord de 1 px, coins presque droits.
    Glass,
    /// Bord à peine visible, crochets aux coins du panneau actif.
    Brackets,
    /// Panneaux opaques, coins arrondis, ombre (l'apparence d'origine).
    #[default]
    Solid,
    /// Comme glass, panneau actif entouré d'un halo d'accent.
    Neon,
    /// Verre clair et flou, grands coins.
    Frost,
    /// Presque aucun fond, un simple trait.
    Outline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FocusStyle {
    /// Bord du panneau actif à la couleur d'accent.
    #[default]
    Accent,
    /// Bord d'accent et halo.
    Glow,
    /// Aucun repère.
    None,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Window {
    /// Opacité du fond des panneaux. Absente : celle du thème, sinon 0.92.
    /// Présente : elle passe avant celle du thème.
    pub opacity: Option<f32>,
    /// Effet de fond Windows. Absent : celui du thème, sinon Mica.
    pub effect: Option<WindowEffect>,
    pub padding: u32,
    pub radius: u32,
    pub border_width: u32,
    pub gap: u32,
    pub style: WindowStyle,
    pub focus: FocusStyle,
    /// Assombrit les panneaux inactifs (0 = pas du tout).
    pub inactive_dim: f32,
    /// Crochets aux coins du panneau actif (toujours présents en style brackets).
    pub corner_marks: bool,
    /// Opacité du fond de la fenêtre, entre les panneaux. Absent : 0 pour les
    /// styles translucides (le fond d'écran se voit dans les espaces), `opacity` pour solid.
    pub frame_opacity: Option<f32>,
}

impl Default for Window {
    fn default() -> Self {
        Self {
            opacity: None,
            effect: None,
            padding: 10,
            radius: 10,
            border_width: 1,
            gap: 6,
            style: WindowStyle::Solid,
            focus: FocusStyle::Accent,
            inactive_dim: 0.0,
            corner_marks: false,
            frame_opacity: None,
        }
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

/// Opacité quand ni appearance.toml ni le thème n'en fixent une.
pub const DEFAULT_OPACITY: f32 = 0.92;
/// Opacité par défaut du mode bureau en tuiles.
pub const TILING_OPACITY: f32 = 0.35;

impl Config {
    pub fn tiling(&self) -> bool {
        self.appearance.mode == DisplayMode::Tiling
    }

    /// Opacité effective. Classique : appearance.toml, sinon le thème, sinon
    /// 0.92. Bureau en tuiles : appearance.toml, sinon 0.35 (le thème n'impose rien).
    pub fn window_opacity(&self) -> f32 {
        if self.tiling() {
            return self.appearance.window.opacity.unwrap_or(TILING_OPACITY);
        }
        self.appearance
            .window
            .opacity
            .or_else(|| self.themes.get(&self.appearance.theme).and_then(|t| t.window.opacity))
            .unwrap_or(DEFAULT_OPACITY)
    }

    /// Effet de fenêtre effectif. Classique : appearance.toml, sinon le
    /// thème, sinon Mica. Bureau en tuiles : jamais Mica (fond opaque qui
    /// cacherait le fond d'écran) ; appearance.toml sinon aucun.
    pub fn window_effect(&self) -> WindowEffect {
        if self.tiling() {
            return match self.appearance.window.effect {
                Some(WindowEffect::Mica) | None => WindowEffect::None,
                Some(e) => e,
            };
        }
        self.appearance
            .window
            .effect
            .or_else(|| self.themes.get(&self.appearance.theme).and_then(|t| t.window.effect))
            .unwrap_or(WindowEffect::Mica)
    }

    /// Style de panneau effectif : en bureau en tuiles, `solid` devient `glass`.
    pub fn window_style(&self) -> WindowStyle {
        match (self.tiling(), self.appearance.window.style) {
            (true, WindowStyle::Solid) => WindowStyle::Glass,
            (_, s) => s,
        }
    }
}
