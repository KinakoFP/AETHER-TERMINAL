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
    pub session: SessionOptions,
    pub notifications: Notifications,
    pub editor: Editor,
    pub startup: Startup,
}

/// Fenêtre au lancement.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum StartWindow {
    /// Taille d'origine, centrée sur l'écran principal (comportement habituel).
    #[default]
    Default,
    /// Fenêtre de `width` × `height` % de l'écran, placée selon `position`.
    Windowed,
    Maximized,
    Fullscreen,
}

/// Place d'une fenêtre « windowed » sur son écran.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum StartPosition {
    #[default]
    Center,
    Left,
    Right,
    Top,
    Bottom,
    TopLeft,
    TopRight,
    BottomLeft,
    BottomRight,
}

/// Démarrage : écran, taille, et ce qui s'ouvre.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Startup {
    pub window: StartWindow,
    /// 1 = écran principal, 2, 3… = les autres, de gauche à droite.
    pub monitor: u32,
    /// Taille en « windowed », en % de l'écran.
    pub width: u32,
    pub height: u32,
    pub position: StartPosition,
    /// Disposition de layouts.toml ouverte au lancement ("" : la session précédente).
    pub layout: String,
    /// N'appliquer ces réglages que quand Aether démarre avec Windows.
    pub only_at_boot: bool,
}

impl Default for Startup {
    fn default() -> Self {
        Self {
            window: StartWindow::Default,
            monitor: 1,
            width: 70,
            height: 75,
            position: StartPosition::Center,
            layout: String::new(),
            only_at_boot: false,
        }
    }
}

/// Rouvrir les espaces, fenêtres et dossiers de la dernière fois.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SessionOptions {
    pub restore: bool,
}

impl Default for SessionOptions {
    fn default() -> Self {
        Self { restore: true }
    }
}

/// Notification quand une longue commande se termine hors de vue.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Notifications {
    /// Durée minimale (secondes) d'une commande pour être signalée. 0 = jamais.
    pub long_command: u32,
    /// Notifier aussi quand Aether est au premier plan mais la fenêtre ailleurs.
    pub when_focused: bool,
}

impl Default for Notifications {
    fn default() -> Self {
        Self { long_command: 10, when_focused: true }
    }
}

/// Éditeur ouvert par Ctrl+clic sur un chemin `fichier:ligne`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Editor {
    /// `auto` : VS Code s'il est installé, sinon l'application par défaut.
    pub command: String,
    /// Arguments ; `{file}`, `{line}` et `{col}` sont remplacés. Vide : selon l'éditeur.
    pub args: Vec<String>,
}

impl Default for Editor {
    fn default() -> Self {
        Self { command: "auto".into(), args: Vec::new() }
    }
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
    /// Images dans le terminal (Sixel, protocole iTerm).
    pub images: bool,
    /// Rendu du texte par la carte graphique (WebGL). À couper si le texte
    /// s'affiche en blocs illisibles avec certains pilotes.
    pub gpu: bool,
}

impl Default for General {
    fn default() -> Self {
        Self {
            default_profile: "auto".into(),
            scrollback: 10_000,
            confirm_close: true,
            copy_on_select: true,
            launch_at_startup: false,
            images: true,
            gpu: true,
        }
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
    /// `aefm` (et son ancien nom `aefiles`) change le dossier du shell en sortant.
    Aefiles,
    /// Historique enrichi (dossier, code, durée) ; Ctrl+R l'ouvre.
    Aehist,
    /// Rappel des notes du projet en entrant dans son dossier.
    Aenote,
}

impl PluginId {
    pub const ALL: [PluginId; 6] =
        [PluginId::Aejump, PluginId::Aefind, PluginId::Aesuggest, PluginId::Aefiles, PluginId::Aehist, PluginId::Aenote];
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

// --------------------------------------------------------------- fetch.toml

/// Réglages d'aefetch (`aefetch --config` pour les changer en voyant le résultat).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FetchFile {
    pub layout: FetchLayout,
    pub logo: FetchLogo,
    pub colors: FetchColors,
    /// Lignes affichées, dans l'ordre (voir FETCH_MODULES ; `text:…` pour une ligne libre).
    pub modules: Vec<String>,
    /// Noms des lignes : `os = "Système"`.
    pub labels: BTreeMap<String, String>,
}

impl Default for FetchFile {
    fn default() -> Self {
        Self {
            layout: FetchLayout::default(),
            logo: FetchLogo::default(),
            colors: FetchColors::default(),
            modules: FETCH_DEFAULT_MODULES.iter().map(|s| s.to_string()).collect(),
            labels: BTreeMap::new(),
        }
    }
}

/// Lignes disponibles dans aefetch.
pub const FETCH_MODULES: &[&str] = &[
    "title", "rule", "os", "host", "kernel", "uptime", "shell", "terminal", "profile", "theme", "font", "cpu", "cpu_usage",
    "memory", "swap", "disk", "disks", "ip", "locale", "processes", "date", "time", "palette", "blank",
];

/// Lignes de l'aefetch d'origine.
pub const FETCH_DEFAULT_MODULES: &[&str] =
    &["title", "rule", "os", "kernel", "uptime", "shell", "terminal", "theme", "font", "cpu", "memory", "blank", "palette"];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LogoPosition {
    #[default]
    Left,
    Right,
    Top,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FetchAlign {
    #[default]
    Top,
    Center,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FetchFrame {
    #[default]
    None,
    Rounded,
    Sharp,
    Double,
    Heavy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FetchKeys {
    /// « OS », « Noyau »…
    #[default]
    Text,
    /// Un symbole par ligne.
    Icons,
    /// Symbole puis nom.
    Both,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FetchPalette {
    #[default]
    Blocks,
    Circles,
    Dots,
    Line,
    None,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FetchLayout {
    /// Place du logo : à gauche, à droite, au-dessus, ou aucun.
    pub logo_position: LogoPosition,
    /// Marge à gauche (colonnes).
    pub margin: u32,
    /// Espace entre le logo et les infos.
    pub gap: u32,
    /// Lignes vides au-dessus et en dessous.
    pub padding: u32,
    /// Alignement vertical de la colonne la plus courte.
    pub align: FetchAlign,
    /// Largeur des noms (0 : automatique).
    pub key_width: u32,
    /// Entre le nom et la valeur.
    pub separator: String,
    /// Cadre autour des infos.
    pub frame: FetchFrame,
    pub keys: FetchKeys,
    /// Barres pour la mémoire, le swap et les disques.
    pub bars: bool,
    /// Titre : `{user}`, `{host}`, `{os}`, `{shell}` sont remplacés.
    pub title: String,
}

impl Default for FetchLayout {
    fn default() -> Self {
        Self {
            logo_position: LogoPosition::Left,
            margin: 2,
            gap: 2,
            padding: 1,
            align: FetchAlign::Top,
            key_width: 9,
            separator: " ".into(),
            frame: FetchFrame::None,
            keys: FetchKeys::Text,
            bars: true,
            title: "{user}@{host}".into(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FetchLogo {
    /// `aether`, `auto` (selon le système), `arch`, `windows`, `linux`,
    /// `apple`, `debian`, `ubuntu`, `fedora`, `small`, `file`, `image`, `none`.
    pub kind: String,
    /// Fichier texte (dessin ASCII) pour `kind = "file"`.
    pub file: String,
    /// Image (png, jpg, gif) pour `kind = "image"` : affichée dans Aether,
    /// le logo `aether` sinon.
    pub image: String,
    /// Taille de l'image en colonnes et en lignes.
    pub width: u32,
    pub height: u32,
    /// `accent`, `gradient`, `rainbow`, `theme` (couleurs propres au logo) ou `#rrggbb`.
    pub color: String,
}

impl Default for FetchLogo {
    fn default() -> Self {
        Self { kind: "aether".into(), file: String::new(), image: String::new(), width: 28, height: 12, color: "theme".into() }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct FetchColors {
    /// "" : couleur du thème ; sinon `#rrggbb`.
    pub title: String,
    pub key: String,
    pub value: String,
    pub separator: String,
    pub palette: FetchPalette,
}

impl Default for FetchColors {
    fn default() -> Self {
        Self { title: String::new(), key: String::new(), value: String::new(), separator: String::new(), palette: FetchPalette::Blocks }
    }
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
    /// Disposition des fenêtres d'un espace.
    pub tiling: Tiling,
    /// Image derrière les fenêtres.
    pub background: Background,
    /// Effets visuels : écran cathodique, traînée du curseur.
    pub effects: Effects,
}

/// Imitation d'un écran cathodique (lignes de balayage, vignette, lueur).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Crt {
    #[default]
    Off,
    /// Lignes fines et vignette légère : lisible toute la journée.
    Subtle,
    /// Lignes marquées, lueur des caractères, léger scintillement.
    Strong,
}

#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Effects {
    pub crt: Crt,
    /// Le curseur laisse une traînée quand il saute (façon Neovide).
    pub cursor_trail: bool,
}

/// Façon de ranger les fenêtres d'un espace.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Arrangement {
    /// Chaque fenêtre divise celle d'où elle vient (à droite ou dessous).
    #[default]
    Dwindle,
    /// Une grande fenêtre à gauche, les autres empilées à droite.
    Master,
    /// Toutes les fenêtres côte à côte, en colonnes égales.
    Columns,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Tiling {
    pub layout: Arrangement,
    /// Part de la grande fenêtre en disposition `master` (0.2 à 0.8).
    pub master_ratio: f32,
}

impl Default for Tiling {
    fn default() -> Self {
        Self { layout: Arrangement::Dwindle, master_ratio: 0.55 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum BackgroundFit {
    #[default]
    Cover,
    Contain,
    Center,
    Tile,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Background {
    /// Chemin d'une image (png, jpg, webp, gif, bmp). Vide : aucune.
    pub image: String,
    /// Flou en pixels (0 à 40).
    pub blur: u32,
    /// Assombrissement (0 à 0.9).
    pub dim: f32,
    pub fit: BackgroundFit,
}

impl Default for Background {
    fn default() -> Self {
        Self { image: String::new(), blur: 0, dim: 0.25, fit: BackgroundFit::Cover }
    }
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
            tiling: Tiling::default(),
            background: Background::default(),
            effects: Effects::default(),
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
    /// Ouverture et fermeture des fenêtres.
    pub windows: WindowAnimation,
    /// Changement d'espace (Ctrl+1…9).
    pub workspaces: WorkspaceAnimation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WindowAnimation {
    /// Légère mise à l'échelle, comme Hyprland.
    #[default]
    Pop,
    Slide,
    Fade,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WorkspaceAnimation {
    #[default]
    Slide,
    Fade,
    None,
}

impl Default for Animations {
    fn default() -> Self {
        Self { enabled: true, duration_ms: 140, windows: WindowAnimation::Pop, workspaces: WorkspaceAnimation::Slide }
    }
}

// -------------------------------------------------------------- rules.toml

/// Règles de fenêtres, façon `windowrule` de Hyprland : quand une fenêtre
/// correspond aux conditions, ses effets s'appliquent (les suivants l'emportent).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RulesFile {
    pub rule: Vec<WindowRule>,
}

/// Conditions : expressions régulières (sans casse) ; une expression invalide
/// est cherchée telle quelle. Toutes celles indiquées doivent correspondre.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WindowRule {
    pub name: String,
    pub enabled: bool,
    /// Identifiant du profil (`pwsh`, `wsl-ubuntu`, `ssh-serveur`…).
    pub profile: Option<String>,
    /// Dossier courant.
    pub cwd: Option<String>,
    /// Commande en cours d'exécution.
    pub command: Option<String>,
    /// Titre de la fenêtre (envoyé par le shell ou le programme).
    pub title: Option<String>,
    /// Hôte SSH (profil SSH ou commande `ssh` en cours).
    pub ssh: Option<String>,

    /// Bordure de la fenêtre.
    pub border: Option<String>,
    /// Voile coloré sur le fond.
    pub tint: Option<String>,
    /// Étiquette dans l'en-tête (`PROD`, `docker`…).
    pub label: Option<String>,
    /// Thème du terminal.
    pub theme: Option<String>,
    /// Opacité de la fenêtre, 0.2 à 1.
    pub opacity: Option<f32>,
    /// Taille du texte.
    pub font_size: Option<f32>,
    /// Demander avant de fermer la fenêtre.
    pub confirm_close: Option<bool>,
    /// Notifier à la fin de chaque commande, même courte.
    pub notify: Option<bool>,
}

impl Default for WindowRule {
    fn default() -> Self {
        Self {
            name: String::new(),
            enabled: true,
            profile: None,
            cwd: None,
            command: None,
            title: None,
            ssh: None,
            border: None,
            tint: None,
            label: None,
            theme: None,
            opacity: None,
            font_size: None,
            confirm_close: None,
            notify: None,
        }
    }
}

impl WindowRule {
    pub fn has_condition(&self) -> bool {
        [&self.profile, &self.cwd, &self.command, &self.title, &self.ssh].iter().any(|c| c.as_deref().is_some_and(|s| !s.trim().is_empty()))
    }
}

// ------------------------------------------------------------ layouts.toml

/// Dispositions nommées : un espace prêt à l'emploi (fenêtres, dossiers, commandes).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LayoutsFile {
    pub layout: Vec<LayoutDef>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LayoutDef {
    pub id: String,
    pub name: String,
    /// Disposition de l'espace (celle de appearance.toml si absente).
    pub arrangement: Option<Arrangement>,
    /// Dossier de toutes les fenêtres (sauf si une fenêtre a le sien).
    pub cwd: Option<String>,
    pub pane: Vec<LayoutPane>,
    /// Grille dessinée : une chaîne par rangée, un nom par case ; un même nom
    /// sur plusieurs cases = une fenêtre qui les couvre (rectangle).
    pub grid: Vec<String>,
    /// Largeurs relatives des colonnes de la grille (vide : égales).
    pub columns: Vec<f32>,
    /// Hauteurs relatives des rangées (vide : égales).
    pub rows: Vec<f32>,
    /// Ce qui tourne dans chaque case : `A = "aefetch"` ou `A = { command = …, cwd = …, profile = … }`.
    pub cells: BTreeMap<String, Cell>,
    /// Plusieurs espaces ouverts ensemble (Ctrl+1, Ctrl+2…).
    pub workspace: Vec<WorkspaceDef>,
    /// Arbre calculé depuis `grid` au chargement (pour l'interface).
    #[serde(skip_deserializing)]
    pub tree: Option<GridNode>,
}

/// Un espace d'une disposition à plusieurs espaces.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WorkspaceDef {
    pub name: String,
    pub arrangement: Option<Arrangement>,
    pub cwd: Option<String>,
    pub pane: Vec<LayoutPane>,
    pub grid: Vec<String>,
    pub columns: Vec<f32>,
    pub rows: Vec<f32>,
    pub cells: BTreeMap<String, Cell>,
    #[serde(skip_deserializing)]
    pub tree: Option<GridNode>,
}

/// Contenu d'une case : une commande seule, ou commande + dossier + profil.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "CellRaw")]
pub struct Cell {
    pub profile: Option<String>,
    pub cwd: Option<String>,
    pub command: Option<String>,
}

#[derive(Deserialize)]
#[serde(untagged)]
enum CellRaw {
    Command(String),
    Full(LayoutPane),
}

impl From<CellRaw> for Cell {
    fn from(r: CellRaw) -> Self {
        match r {
            CellRaw::Command(c) => Cell { command: Some(c).filter(|c| !c.trim().is_empty()), ..Default::default() },
            CellRaw::Full(p) => Cell { profile: p.profile, cwd: p.cwd, command: p.command },
        }
    }
}

/// Arbre de divisions tiré d'une grille.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum GridNode {
    Cell { name: String },
    /// `dir` : "row" (côte à côte) ou "column" (empilées) ; `ratio` : part de `a`.
    Split { dir: &'static str, ratio: f32, a: Box<GridNode>, b: Box<GridNode> },
}

/// Découpe une grille en divisions successives (comme le ferait Alt+D).
pub fn grid_tree(grid: &[String], columns: &[f32], rows: &[f32]) -> Result<GridNode, String> {
    let cells: Vec<Vec<&str>> = grid.iter().map(|r| r.split_whitespace().collect()).collect();
    let h = cells.len();
    if h == 0 {
        return Err("grille vide".into());
    }
    let w = cells[0].len();
    if w == 0 || cells.iter().any(|r| r.len() != w) {
        return Err("chaque rangée de la grille doit avoir le même nombre de cases".into());
    }
    if w > 12 || h > 12 {
        return Err("12 colonnes et 12 rangées au plus".into());
    }
    for name in cells.iter().flatten() {
        if name.chars().count() > 16 || !name.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '-') {
            return Err(format!("nom de case « {name} » : lettres, chiffres, - ou _"));
        }
    }
    for (what, list, n) in [("columns", columns, w), ("rows", rows, h)] {
        if !list.is_empty() && (list.len() != n || list.iter().any(|v| v.is_nan() || *v <= 0.0)) {
            return Err(format!("{what} : {n} valeurs positives attendues (une par {})", if what == "columns" { "colonne" } else { "rangée" }));
        }
    }
    // Chaque nom doit former un rectangle plein.
    let mut names: Vec<&str> = Vec::new();
    for name in cells.iter().flatten() {
        if !names.contains(name) {
            names.push(name);
        }
    }
    if names.len() > 16 {
        return Err("16 fenêtres au plus par espace".into());
    }
    for name in &names {
        let pos: Vec<(usize, usize)> = (0..h).flat_map(|r| (0..w).map(move |c| (r, c))).filter(|&(r, c)| cells[r][c] == *name).collect();
        let (r0, r1) = (pos.iter().map(|p| p.0).min().unwrap(), pos.iter().map(|p| p.0).max().unwrap());
        let (c0, c1) = (pos.iter().map(|p| p.1).min().unwrap(), pos.iter().map(|p| p.1).max().unwrap());
        if pos.len() != (r1 - r0 + 1) * (c1 - c0 + 1) {
            return Err(format!("la case « {name} » doit former un rectangle"));
        }
    }
    let weight = |list: &[f32], i: usize| if list.is_empty() { 1.0 } else { list[i] };
    fn cut(
        cells: &[Vec<&str>],
        (r0, r1, c0, c1): (usize, usize, usize, usize),
        weight: &dyn Fn(bool, usize) -> f32,
    ) -> Result<GridNode, String> {
        let first = cells[r0][c0];
        if (r0..r1).all(|r| (c0..c1).all(|c| cells[r][c] == first)) {
            return Ok(GridNode::Cell { name: first.to_string() });
        }
        for k in c0 + 1..c1 {
            if (r0..r1).all(|r| cells[r][k - 1] != cells[r][k]) {
                let total: f32 = (c0..c1).map(|c| weight(true, c)).sum();
                let part: f32 = (c0..k).map(|c| weight(true, c)).sum();
                let a = cut(cells, (r0, r1, c0, k), weight)?;
                let b = cut(cells, (r0, r1, k, c1), weight)?;
                return Ok(GridNode::Split { dir: "row", ratio: part / total, a: Box::new(a), b: Box::new(b) });
            }
        }
        for k in r0 + 1..r1 {
            if (c0..c1).all(|c| cells[k - 1][c] != cells[k][c]) {
                let total: f32 = (r0..r1).map(|r| weight(false, r)).sum();
                let part: f32 = (r0..k).map(|r| weight(false, r)).sum();
                let a = cut(cells, (r0, k, c0, c1), weight)?;
                let b = cut(cells, (k, r1, c0, c1), weight)?;
                return Ok(GridNode::Split { dir: "column", ratio: part / total, a: Box::new(a), b: Box::new(b) });
            }
        }
        Err("la grille ne se découpe pas en divisions simples (fenêtres imbriquées en moulinet)".into())
    }
    let wf = |col: bool, i: usize| if col { weight(columns, i) } else { weight(rows, i) };
    cut(&cells, (0, h, 0, w), &wf)
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LayoutPane {
    /// Profil (celui par défaut si absent).
    pub profile: Option<String>,
    pub cwd: Option<String>,
    /// Commande tapée dans le shell une fois prêt.
    pub command: Option<String>,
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
    /// Un profil par hôte de ~/.ssh/config.
    pub ssh_detect: bool,
    pub profile: Vec<ProfileDef>,
}

impl Default for ProfilesFile {
    fn default() -> Self {
        Self { auto_detect: true, ssh_detect: true, profile: Vec::new() }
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
    /// Relancer la session si elle se coupe (défaut : oui pour SSH).
    pub reconnect: Option<bool>,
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
    pub fetch: FetchFile,
    pub layouts: Vec<LayoutDef>,
    pub rules: Vec<WindowRule>,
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
