//! `aefetch` : informations système façon neofetch / fastfetch, aux couleurs
//! du thème, entièrement réglable dans fetch.toml.
//!
//! ```text
//! aefetch             afficher
//! aefetch --config    tout régler en voyant le résultat (logo, image, disposition, lignes, couleurs, démarrage)
//! aefetch --logos     les logos intégrés
//! ```

use aether_cli::fetch::{self, collect, render, Info, Rendered, LOGOS};
use aether_cli::tui::{bold, fg, highlight, on, Palette, Screen};
use aether_cli::{fit, visible_width};
use aether_config::{edit, ConfigPaths, FetchFile, Theme, FETCH_MODULES};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use std::io::Write;
use std::process::ExitCode;

/// Sortie dans un tube fermé (`| head`) : on s'arrête sans erreur.
fn quiet_pipe() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg = info.to_string();
        if msg.contains("Broken pipe") || msg.contains("os error 232") {
            std::process::exit(0);
        }
        default(info);
    }));
}

const IMAGE_MAX: u64 = 8 * 1024 * 1024;

fn read_logo_file(fe: &FetchFile) -> Option<String> {
    (fe.logo.kind == "file" && !fe.logo.file.is_empty())
        .then(|| std::fs::read_to_string(aether_shells_expand(&fe.logo.file)).ok())
        .flatten()
        .map(|t| t.chars().take(20_000).collect())
}

/// `~/x` → dossier personnel.
fn aether_shells_expand(p: &str) -> std::path::PathBuf {
    if let Some(rest) = p.strip_prefix("~/").or_else(|| p.strip_prefix("~\\")) {
        if let Some(h) = aether_cli::data::home() {
            return std::path::Path::new(&h).join(rest);
        }
    }
    std::path::PathBuf::from(p)
}

fn read_image(fe: &FetchFile) -> Option<Vec<u8>> {
    if fe.logo.kind != "image" || fe.logo.image.is_empty() || !fetch::terminal_has_images() {
        return None;
    }
    let path = aether_shells_expand(&fe.logo.image);
    if std::fs::metadata(&path).ok()?.len() > IMAGE_MAX {
        return None;
    }
    std::fs::read(path).ok()
}

fn print_fetch() {
    let (config, _) = aether_cli::load_config();
    let theme = aether_cli::active_theme(&config);
    let fe = &config.fetch;
    let info = collect(fe, &config);
    let image = read_image(fe);
    let logo_text = read_logo_file(fe);
    let r = render(fe, &theme, &info, image.is_some(), logo_text.as_deref());
    let mut out = std::io::stdout().lock();
    for l in &r.lines {
        let _ = writeln!(out, "{l}");
    }
    // L'image se pose dans la place laissée libre : on remonte, on l'affiche, on revient.
    if let (Some(bytes), Some((col, row, w, h))) = (image, r.image) {
        let up = r.lines.len() - row;
        let _ = write!(out, "\x1b7\x1b[{up}A\x1b[{}G{}\x1b8", col + 1, fetch::image_sequence(&bytes, w, h));
    }
    let _ = out.flush();
}

// ======================================================= aefetch --config

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Layout,
    Logo,
    Lines,
    Colors,
    Startup,
}

const TABS: [(Tab, &str); 5] =
    [(Tab::Layout, "Disposition"), (Tab::Logo, "Logo"), (Tab::Lines, "Lignes"), (Tab::Colors, "Couleurs"), (Tab::Startup, "Démarrage")];

#[derive(Clone, Copy)]
enum Kind {
    /// Valeurs proposées (valeur, libellé) ; `free` : Entrée permet de taper une valeur.
    Choice(&'static [(&'static str, &'static str)], bool),
    Number(u32, u32),
    Toggle,
    /// Texte libre (chemin…).
    Text,
    /// Couleur : thème ou couleurs de la palette, Entrée pour un #rrggbb.
    Color,
    /// Action (Entrée).
    Action,
}

struct Setting {
    tab: Tab,
    key: &'static str,
    label: &'static str,
    help: &'static str,
    kind: Kind,
}

const POSITIONS: &[(&str, &str)] = &[("left", "à gauche"), ("right", "à droite"), ("top", "au-dessus"), ("none", "aucun logo")];
const ALIGNS: &[(&str, &str)] = &[("top", "en haut"), ("center", "centré")];
const SEPARATORS: &[(&str, &str)] = &[(" ", "espace"), (" : ", " : "), (" → ", " → "), (" │ ", " │ "), (" ➜ ", " ➜ "), (" ▸ ", " ▸ "), (" = ", " = ")];
const FRAMES: &[(&str, &str)] = &[("none", "aucun"), ("rounded", "arrondi ╭╮"), ("sharp", "droit ┌┐"), ("double", "double ╔╗"), ("heavy", "épais ┏┓")];
const KEYS: &[(&str, &str)] = &[("text", "texte"), ("icons", "symboles"), ("both", "symbole + texte")];
const TITLES: &[(&str, &str)] = &[("{user}@{host}", "{user}@{host}"), ("{user} sur {host}", "{user} sur {host}"), ("{host}", "{host}"), ("{os}", "{os}"), ("", "aucun")];
const LOGO_COLORS: &[(&str, &str)] = &[("theme", "couleurs du logo"), ("accent", "accent"), ("gradient", "dégradé"), ("rainbow", "arc-en-ciel")];
const PALETTES: &[(&str, &str)] = &[("blocks", "blocs ███"), ("circles", "ronds ●"), ("dots", "points ▪"), ("line", "trait ━━"), ("none", "cachée")];
const LOGO_KINDS: &[(&str, &str)] = &[
    ("aether", "Aether"),
    ("auto", "selon le système"),
    ("arch", "Arch"),
    ("windows", "Windows"),
    ("linux", "Linux (Tux)"),
    ("apple", "Apple"),
    ("debian", "Debian"),
    ("ubuntu", "Ubuntu"),
    ("fedora", "Fedora"),
    ("small", "Aether (petit)"),
    ("file", "dessin ASCII (fichier)"),
    ("image", "image"),
    ("none", "aucun"),
];

const SETTINGS: &[Setting] = &[
    Setting { tab: Tab::Layout, key: "layout.logo_position", label: "Position du logo", help: "À gauche, à droite, au-dessus des infos, ou sans logo.", kind: Kind::Choice(POSITIONS, false) },
    Setting { tab: Tab::Layout, key: "layout.align", label: "Alignement", help: "La colonne la plus courte se cale en haut ou au milieu de l'autre.", kind: Kind::Choice(ALIGNS, false) },
    Setting { tab: Tab::Layout, key: "layout.margin", label: "Marge à gauche", help: "Colonnes vides avant le logo.", kind: Kind::Number(0, 40) },
    Setting { tab: Tab::Layout, key: "layout.gap", label: "Espace logo ↔ infos", help: "Colonnes entre le logo et les infos.", kind: Kind::Number(0, 20) },
    Setting { tab: Tab::Layout, key: "layout.padding", label: "Lignes vides autour", help: "Au-dessus et en dessous de l'ensemble.", kind: Kind::Number(0, 10) },
    Setting { tab: Tab::Layout, key: "layout.key_width", label: "Largeur des noms", help: "0 : la largeur du nom le plus long.", kind: Kind::Number(0, 30) },
    Setting { tab: Tab::Layout, key: "layout.separator", label: "Séparateur", help: "Entre le nom et la valeur. Entrée pour taper le vôtre.", kind: Kind::Choice(SEPARATORS, true) },
    Setting { tab: Tab::Layout, key: "layout.frame", label: "Cadre", help: "Un cadre autour des infos.", kind: Kind::Choice(FRAMES, false) },
    Setting { tab: Tab::Layout, key: "layout.keys", label: "Noms des lignes", help: "Texte, symboles, ou les deux.", kind: Kind::Choice(KEYS, false) },
    Setting { tab: Tab::Layout, key: "layout.bars", label: "Barres", help: "Barres de remplissage pour la mémoire, le swap, les disques et la charge.", kind: Kind::Toggle },
    Setting { tab: Tab::Layout, key: "layout.title", label: "Titre", help: "{user}, {host}, {os}, {shell} sont remplacés. Entrée pour taper le vôtre.", kind: Kind::Choice(TITLES, true) },
    Setting { tab: Tab::Logo, key: "logo.kind", label: "Logo", help: "Les logos intégrés, un dessin ASCII à vous, ou une image.", kind: Kind::Choice(LOGO_KINDS, false) },
    Setting { tab: Tab::Logo, key: "logo.color", label: "Couleur", help: "Couleurs d'origine, accent, dégradé, arc-en-ciel. Entrée pour un #rrggbb.", kind: Kind::Choice(LOGO_COLORS, true) },
    Setting { tab: Tab::Logo, key: "logo.file", label: "Fichier ASCII", help: "Logo « dessin ASCII » : un fichier texte. {1}…{6} y changent de couleur.", kind: Kind::Text },
    Setting { tab: Tab::Logo, key: "logo.image", label: "Image", help: "Logo « image » : png, jpg ou gif (8 Mo max). Affichée dans Aether, iTerm2 et WezTerm.", kind: Kind::Text },
    Setting { tab: Tab::Logo, key: "logo.width", label: "Largeur de l'image", help: "En colonnes.", kind: Kind::Number(4, 120) },
    Setting { tab: Tab::Logo, key: "logo.height", label: "Hauteur de l'image", help: "En lignes.", kind: Kind::Number(2, 60) },
    Setting { tab: Tab::Colors, key: "colors.title", label: "Titre", help: "← → parcourt les couleurs du thème, Entrée pour un #rrggbb.", kind: Kind::Color },
    Setting { tab: Tab::Colors, key: "colors.key", label: "Noms", help: "← → parcourt les couleurs du thème, Entrée pour un #rrggbb.", kind: Kind::Color },
    Setting { tab: Tab::Colors, key: "colors.value", label: "Valeurs", help: "← → parcourt les couleurs du thème, Entrée pour un #rrggbb.", kind: Kind::Color },
    Setting { tab: Tab::Colors, key: "colors.separator", label: "Séparateur", help: "← → parcourt les couleurs du thème, Entrée pour un #rrggbb.", kind: Kind::Color },
    Setting { tab: Tab::Colors, key: "colors.palette", label: "Palette du thème", help: "Les 16 couleurs du thème sous les infos.", kind: Kind::Choice(PALETTES, false) },
    Setting { tab: Tab::Startup, key: "startup.fetch", label: "Afficher à l'ouverture", help: "aefetch à l'ouverture de chaque shell d'Aether (plugins.toml › [startup] fetch).", kind: Kind::Toggle },
    Setting { tab: Tab::Startup, key: "reset", label: "Tout remettre par défaut", help: "L'aefetch d'origine. Rien n'est écrit avant « s ».", kind: Kind::Action },
];

fn enum_str<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_value(v).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default()
}

fn enum_parse<T: serde::de::DeserializeOwned>(s: &str) -> Option<T> {
    serde_json::from_value(serde_json::Value::String(s.to_string())).ok()
}

struct State {
    fe: FetchFile,
    startup: bool,
}

impl State {
    fn get(&self, key: &str) -> String {
        let f = &self.fe;
        match key {
            "layout.logo_position" => enum_str(&f.layout.logo_position),
            "layout.align" => enum_str(&f.layout.align),
            "layout.margin" => f.layout.margin.to_string(),
            "layout.gap" => f.layout.gap.to_string(),
            "layout.padding" => f.layout.padding.to_string(),
            "layout.key_width" => f.layout.key_width.to_string(),
            "layout.separator" => f.layout.separator.clone(),
            "layout.frame" => enum_str(&f.layout.frame),
            "layout.keys" => enum_str(&f.layout.keys),
            "layout.bars" => f.layout.bars.to_string(),
            "layout.title" => f.layout.title.clone(),
            "logo.kind" => f.logo.kind.clone(),
            "logo.color" => f.logo.color.clone(),
            "logo.file" => f.logo.file.clone(),
            "logo.image" => f.logo.image.clone(),
            "logo.width" => f.logo.width.to_string(),
            "logo.height" => f.logo.height.to_string(),
            "colors.title" => f.colors.title.clone(),
            "colors.key" => f.colors.key.clone(),
            "colors.value" => f.colors.value.clone(),
            "colors.separator" => f.colors.separator.clone(),
            "colors.palette" => enum_str(&f.colors.palette),
            "startup.fetch" => self.startup.to_string(),
            _ => String::new(),
        }
    }

    /// Change une valeur ; renvoie un message si elle est refusée.
    fn set(&mut self, key: &str, v: &str) -> Result<(), String> {
        let f = &mut self.fe;
        let num = |lo: u32, hi: u32| v.parse::<u32>().ok().filter(|n| (lo..=hi).contains(n)).ok_or(format!("nombre entre {lo} et {hi} attendu"));
        let color = || {
            if v.is_empty() || aether_config::validate::is_hex_color(v) {
                Ok(v.to_string())
            } else {
                Err("couleur #rrggbb attendue (ou vide : celle du thème)".to_string())
            }
        };
        match key {
            "layout.logo_position" => f.layout.logo_position = enum_parse(v).ok_or("valeur inconnue")?,
            "layout.align" => f.layout.align = enum_parse(v).ok_or("valeur inconnue")?,
            "layout.margin" => f.layout.margin = num(0, 40)?,
            "layout.gap" => f.layout.gap = num(0, 20)?,
            "layout.padding" => f.layout.padding = num(0, 10)?,
            "layout.key_width" => f.layout.key_width = num(0, 30)?,
            "layout.separator" => {
                if v.chars().count() > 6 {
                    return Err("6 caractères au plus".into());
                }
                f.layout.separator = v.to_string();
            }
            "layout.frame" => f.layout.frame = enum_parse(v).ok_or("valeur inconnue")?,
            "layout.keys" => f.layout.keys = enum_parse(v).ok_or("valeur inconnue")?,
            "layout.bars" => f.layout.bars = v == "true",
            "layout.title" => {
                if v.chars().count() > 80 {
                    return Err("80 caractères au plus".into());
                }
                f.layout.title = v.to_string();
            }
            "logo.kind" => f.logo.kind = v.to_string(),
            "logo.color" => {
                if !(matches!(v, "theme" | "accent" | "gradient" | "rainbow") || aether_config::validate::is_hex_color(v)) {
                    return Err("theme, accent, gradient, rainbow ou #rrggbb".into());
                }
                f.logo.color = v.to_string();
            }
            "logo.file" => f.logo.file = v.trim().trim_matches('"').to_string(),
            "logo.image" => f.logo.image = v.trim().trim_matches('"').to_string(),
            "logo.width" => f.logo.width = num(4, 120)?,
            "logo.height" => f.logo.height = num(2, 60)?,
            "colors.title" => f.colors.title = color()?,
            "colors.key" => f.colors.key = color()?,
            "colors.value" => f.colors.value = color()?,
            "colors.separator" => f.colors.separator = color()?,
            "colors.palette" => f.colors.palette = enum_parse(v).ok_or("valeur inconnue")?,
            "startup.fetch" => self.startup = v == "true",
            _ => {}
        }
        Ok(())
    }
}

/// Couleurs proposées pour un réglage de couleur : thème (vide) puis la palette.
fn color_choices(theme: &Theme) -> Vec<(String, &'static str)> {
    let t = &theme.terminal;
    vec![
        (String::new(), "thème"),
        (theme.ui.accent.clone(), "accent"),
        (t.foreground.clone(), "texte"),
        (t.red.clone(), "rouge"),
        (t.green.clone(), "vert"),
        (t.yellow.clone(), "jaune"),
        (t.blue.clone(), "bleu"),
        (t.magenta.clone(), "magenta"),
        (t.cyan.clone(), "cyan"),
        (t.bright_black.clone(), "gris"),
        (t.white.clone(), "blanc"),
    ]
}

#[derive(Clone)]
enum EditTarget {
    Setting(&'static str),
    AddText,
    Rename(String),
    EditText(usize),
}

struct Editing {
    target: EditTarget,
    prompt: String,
    buf: String,
}

/// Lignes de l'onglet « Lignes » : les actives dans l'ordre, puis les autres.
fn line_items(fe: &FetchFile) -> Vec<(String, bool)> {
    let mut v: Vec<(String, bool)> = fe.modules.iter().map(|m| (m.clone(), true)).collect();
    for m in FETCH_MODULES {
        if !fe.modules.iter().any(|x| x == m) || *m == "blank" {
            v.push((m.to_string(), false));
        }
    }
    v
}

fn save(paths: &ConfigPaths, st: &State, startup_before: bool) -> Result<(), String> {
    use toml_edit::Value;
    let f = &st.fe;
    let modules: toml_edit::Array = f.modules.iter().map(|s| s.as_str()).collect();
    let n = |x: u32| Value::from(x as i64);
    let s = |x: &str| Value::from(x);
    let values: Vec<(&[&str], Value)> = vec![
        (&["modules"], Value::Array(modules)),
        (&["layout", "logo_position"], s(&enum_str(&f.layout.logo_position))),
        (&["layout", "margin"], n(f.layout.margin)),
        (&["layout", "gap"], n(f.layout.gap)),
        (&["layout", "padding"], n(f.layout.padding)),
        (&["layout", "align"], s(&enum_str(&f.layout.align))),
        (&["layout", "key_width"], n(f.layout.key_width)),
        (&["layout", "separator"], s(&f.layout.separator)),
        (&["layout", "frame"], s(&enum_str(&f.layout.frame))),
        (&["layout", "keys"], s(&enum_str(&f.layout.keys))),
        (&["layout", "bars"], Value::from(f.layout.bars)),
        (&["layout", "title"], s(&f.layout.title)),
        (&["logo", "kind"], s(&f.logo.kind)),
        (&["logo", "file"], s(&f.logo.file)),
        (&["logo", "image"], s(&f.logo.image)),
        (&["logo", "width"], n(f.logo.width)),
        (&["logo", "height"], n(f.logo.height)),
        (&["logo", "color"], s(&f.logo.color)),
        (&["colors", "title"], s(&f.colors.title)),
        (&["colors", "key"], s(&f.colors.key)),
        (&["colors", "value"], s(&f.colors.value)),
        (&["colors", "separator"], s(&f.colors.separator)),
        (&["colors", "palette"], s(&enum_str(&f.colors.palette))),
    ];
    let labels: Vec<(String, Value)> = f.labels.iter().map(|(k, v)| (k.clone(), Value::from(v.as_str()))).collect();
    edit::set_many(paths, "fetch.toml", aether_config::defaults::config_file("fetch.toml"), &values, &[("labels", labels)], true).map_err(|e| e.to_string())?;
    if st.startup != startup_before {
        let v: (&[&str], toml_edit::Value) = (&["startup", "fetch"], st.startup.into());
        edit::set_many(paths, "plugins.toml", aether_config::defaults::config_file("plugins.toml"), &[v], &[], true).map_err(|e| e.to_string())?;
    }
    // Vérification : la configuration rechargée doit être valide.
    if let Err(errs) = aether_config::load(paths) {
        if let Some(e) = errs.iter().find(|e| e.file == "fetch.toml" || e.file == "plugins.toml") {
            return Err(format!("enregistré, mais {} signale : {}", e.file, e.message));
        }
    }
    Ok(())
}

fn configure() -> std::io::Result<()> {
    let (config, paths) = aether_cli::load_config();
    let theme = aether_cli::active_theme(&config);
    let pal = Palette::from_theme(&theme);
    let invalid = aether_config::load(&paths).err().is_some_and(|errs| errs.iter().any(|e| e.file == "fetch.toml"));
    // Toutes les informations, pour que chaque ligne activée montre sa valeur.
    let mut all = config.fetch.clone();
    all.modules = FETCH_MODULES.iter().map(|s| s.to_string()).collect();
    let info: Info = collect(&all, &config);
    let original = State { fe: config.fetch.clone(), startup: config.plugins.startup.fetch };
    let mut st = State { fe: config.fetch.clone(), startup: config.plugins.startup.fetch };
    let colors = color_choices(&theme);

    let mut tab = 0usize;
    let mut sel = [0usize; 5];
    let mut edit: Option<Editing> = None;
    let mut message = if invalid { "fetch.toml contient une erreur : réglages par défaut affichés. « s » réécrit le fichier.".to_string() } else { String::new() };
    let mut confirm_quit = false;
    let mut screen = Screen::enter()?;
    screen.clear()?;
    loop {
        let (cols, rows) = aether_cli::tui::size();
        let dirty = st.fe != original.fe || st.startup != original.startup;
        let cur_tab = TABS[tab].0;
        let settings: Vec<&Setting> = SETTINGS.iter().filter(|s| s.tab == cur_tab).collect();
        let items = line_items(&st.fe);
        let count = if cur_tab == Tab::Lines { items.len() } else { settings.len() };
        sel[tab] = sel[tab].min(count.saturating_sub(1));
        let left_w = (cols * 2 / 5).clamp(34, 52).min(cols.saturating_sub(10));
        let body_h = rows.saturating_sub(6);

        screen.begin()?;
        // En-tête et onglets.
        let state = if dirty { fg(&pal.warn, "● modifié — s pour enregistrer") } else { fg(&pal.muted, "enregistré") };
        let head = format!("{}  {}", bold(&pal.accent, "aefetch"), fg(&pal.muted, "configuration"));
        let pad = cols.saturating_sub(visible_width(&head) + visible_width(&state) + 2);
        screen.line(0, 0, &format!(" {head}{}{state}", " ".repeat(pad)))?;
        let tabs: String = TABS
            .iter()
            .enumerate()
            .map(|(i, (_, name))| if i == tab { on(&pal.accent, &pal.on_accent, &format!(" {} {name} ", i + 1)) } else { fg(&pal.muted, &format!(" {} {name} ", i + 1)) })
            .collect::<Vec<_>>()
            .join(" ");
        screen.line(0, 1, &format!(" {tabs}"))?;
        screen.line(0, 2, &fg(&pal.muted, &format!(" {}", "─".repeat(cols.saturating_sub(2)))))?;

        // Colonne de gauche : réglages.
        let mut left: Vec<String> = Vec::new();
        if cur_tab == Tab::Lines {
            let active = st.fe.modules.len();
            for (i, (m, on_)) in items.iter().enumerate() {
                if i == active && active > 0 {
                    left.push(fg(&pal.muted, "  ── disponibles ──"));
                }
                let (name, icon) = fetch::module_meta(m);
                let label = st.fe.labels.get(m).cloned().unwrap_or_else(|| name.to_string());
                let text = match m.strip_prefix("text:") {
                    Some(t) => format!("« {t} »"),
                    None => label,
                };
                let mark = if *on_ { fg(&pal.ok, "■") } else { fg(&pal.muted, "□") };
                let id = if m.starts_with("text:") { "texte".to_string() } else { m.clone() };
                let line = format!("{mark} {icon} {}  {}", if *on_ { text } else { fg(&pal.muted, &text) }, fg(&pal.muted, &id));
                left.push(if i == sel[tab] { highlight(&pal.selection, &format!("{}{line}", bold(&pal.accent, "▌")), left_w) } else { format!(" {line}") });
            }
        } else {
            for (i, s) in settings.iter().enumerate() {
                let raw = st.get(s.key);
                let shown = match s.kind {
                    Kind::Choice(list, _) => list.iter().find(|(v, _)| *v == raw).map(|(_, l)| l.to_string()).unwrap_or_else(|| format!("« {raw} »")),
                    Kind::Toggle => if raw == "true" { fg(&pal.ok, "● oui") } else { fg(&pal.muted, "○ non") },
                    Kind::Number(0, _) if raw == "0" && s.key == "layout.key_width" => "auto".into(),
                    Kind::Number(..) => raw.clone(),
                    Kind::Text => if raw.is_empty() { fg(&pal.muted, "(vide)") } else { raw.clone() },
                    Kind::Color => match colors.iter().find(|(c, _)| *c == raw) {
                        Some((c, name)) if !c.is_empty() => format!("{} {name}", fg(c, "██")),
                        Some(_) => fg(&pal.muted, "couleur du thème"),
                        None => format!("{} {raw}", fg(&raw, "██")),
                    },
                    Kind::Action => fg(&pal.muted, "Entrée"),
                };
                let arrows = matches!(s.kind, Kind::Choice(..) | Kind::Number(..) | Kind::Color);
                let value = if arrows && i == sel[tab] { format!("‹ {shown} ›") } else { shown };
                let label_w = 22usize.min(left_w.saturating_sub(12));
                let line = format!("{}{}", fit(s.label, label_w), value);
                left.push(if i == sel[tab] { highlight(&pal.selection, &format!("{} {line}", bold(&pal.accent, "▌")), left_w) } else { format!("  {line}") });
            }
        }
        // Défilement de la colonne de gauche.
        let top = sel[tab].saturating_sub(body_h.saturating_sub(2));
        for r in 0..body_h {
            let y = (r + 3) as u16;
            let text = left.get(top + r).cloned().unwrap_or_default();
            screen.line(0, y, &fit(&text, left_w))?;
            screen.put(left_w as u16, y, &fg(&pal.muted, "│"))?;
        }

        // Colonne de droite : aperçu en direct.
        let px = (left_w + 2) as u16;
        let pw = cols.saturating_sub(left_w + 3);
        let logo_text = read_logo_file(&st.fe);
        let r: Rendered = render(&st.fe, &theme, &info, st.fe.logo.kind == "image" && !st.fe.logo.image.is_empty(), logo_text.as_deref());
        for row in 0..body_h {
            let line = r.lines.get(row).map(String::as_str).unwrap_or("");
            screen.put(px, (row + 3) as u16, &fit(line, pw))?;
        }
        // Image : un cadre à sa place (elle s'affiche avec « aefetch »).
        if let Some((col, row, w, h)) = r.image {
            let name = std::path::Path::new(&st.fe.logo.image).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            for k in 0..h.min(body_h.saturating_sub(row)) {
                if col >= pw {
                    break;
                }
                let w = w.min(pw - col);
                let fill = if k == h / 2 { fit(&format!(" ▣ {name}"), w) } else { "░".repeat(w) };
                screen.put(px + col as u16, (row + k + 3) as u16, &fg(&pal.muted, &fill))?;
            }
        }

        // Aide, message ou saisie, puis touches.
        let help_line = if let Some(e) = &edit {
            format!(" {} {}{}", bold(&pal.accent, &format!("✎ {} :", e.prompt)), e.buf, fg(&pal.accent, "▏"))
        } else if confirm_quit {
            bold(&pal.warn, " Enregistrer les changements ?  o oui · n non · Échap rester")
        } else if !message.is_empty() {
            format!(" {}", fg(&pal.warn, &message))
        } else if cur_tab == Tab::Lines {
            fg(&pal.muted, " Espace activer/retirer · Maj+↑↓ (ou [ ]) déplacer · a ajouter un texte · r renommer · Suppr enlever")
        } else {
            settings.get(sel[tab]).map(|s| fg(&pal.muted, &format!(" {}", s.help))).unwrap_or_default()
        };
        screen.line(0, (rows - 2) as u16, &fit(&help_line, cols.saturating_sub(1)))?;
        let keys = if edit.is_some() { "Entrée valider · Échap annuler · Ctrl+U effacer" } else { "Tab / 1-5 onglet · ↑↓ choisir · ←→ changer · Entrée modifier · s enregistrer · Échap quitter" };
        screen.line(0, (rows - 1) as u16, &fg(&pal.muted, &fit(&format!(" {keys}"), cols.saturating_sub(1))))?;
        screen.end()?;

        let Event::Key(KeyEvent { code, modifiers, kind, .. }) = event::read()? else { continue };
        if kind == KeyEventKind::Release {
            continue;
        }
        let ctrl = modifiers.contains(KeyModifiers::CONTROL);
        let shift = modifiers.contains(KeyModifiers::SHIFT);

        // ---- saisie de texte
        if let Some(e) = edit.as_mut() {
            match code {
                KeyCode::Esc => edit = None,
                KeyCode::Enter => {
                    let e = edit.take().unwrap();
                    let v = e.buf.clone();
                    message.clear();
                    match e.target {
                        EditTarget::Setting(key) => {
                            if let Err(m) = st.set(key, &v) {
                                message = m;
                            }
                        }
                        EditTarget::AddText => {
                            let t = v.trim();
                            if !t.is_empty() {
                                st.fe.modules.push(format!("text:{}", t.chars().take(120).collect::<String>()));
                                sel[tab] = st.fe.modules.len() - 1;
                            }
                        }
                        EditTarget::EditText(i) => {
                            let t = v.trim();
                            if t.is_empty() {
                                st.fe.modules.remove(i);
                            } else {
                                st.fe.modules[i] = format!("text:{}", t.chars().take(120).collect::<String>());
                            }
                        }
                        EditTarget::Rename(m) => {
                            let t = v.trim().chars().take(30).collect::<String>();
                            if t.is_empty() || t == fetch::module_meta(&m).0 {
                                st.fe.labels.remove(&m);
                            } else {
                                st.fe.labels.insert(m, t);
                            }
                        }
                    }
                }
                KeyCode::Backspace => {
                    e.buf.pop();
                }
                KeyCode::Char('u') if ctrl => e.buf.clear(),
                KeyCode::Char(c) if !ctrl => e.buf.push(c),
                _ => {}
            }
            continue;
        }

        // ---- confirmation de sortie
        if confirm_quit {
            match code {
                KeyCode::Char('o' | 'O' | 'y' | 'Y') => match save(&paths, &st, original.startup) {
                    Ok(()) => return Ok(()),
                    Err(m) => {
                        message = m;
                        confirm_quit = false;
                    }
                },
                KeyCode::Char('n' | 'N') => return Ok(()),
                _ => confirm_quit = false,
            }
            continue;
        }

        message.clear();
        match code {
            KeyCode::Esc | KeyCode::Char('q') => {
                if dirty {
                    confirm_quit = true;
                } else {
                    return Ok(());
                }
            }
            KeyCode::Char('c') if ctrl => return Ok(()),
            KeyCode::Char('s') if !shift => match save(&paths, &st, original.startup) {
                Ok(()) => {
                    drop(screen);
                    println!("aefetch : réglages enregistrés dans {}", paths.file("fetch.toml").display());
                    return Ok(());
                }
                Err(m) => message = m,
            },
            KeyCode::Tab => tab = (tab + 1) % TABS.len(),
            KeyCode::BackTab => tab = (tab + TABS.len() - 1) % TABS.len(),
            KeyCode::Char(c @ '1'..='5') => tab = (c as usize) - ('1' as usize),
            KeyCode::Up if !shift => sel[tab] = sel[tab].saturating_sub(1),
            KeyCode::Down if !shift => sel[tab] = (sel[tab] + 1).min(count.saturating_sub(1)),
            KeyCode::Char('k') if cur_tab != Tab::Lines => sel[tab] = sel[tab].saturating_sub(1),
            KeyCode::Char('j') if cur_tab != Tab::Lines => sel[tab] = (sel[tab] + 1).min(count.saturating_sub(1)),
            _ if cur_tab == Tab::Lines => {
                let i = sel[tab];
                let active = st.fe.modules.len();
                let Some((m, on_)) = items.get(i).cloned() else { continue };
                match code {
                    KeyCode::Char(' ') | KeyCode::Enter if !on_ => {
                        st.fe.modules.push(m);
                        sel[tab] = st.fe.modules.len() - 1;
                    }
                    KeyCode::Char(' ') => {
                        st.fe.modules.remove(i);
                    }
                    KeyCode::Enter if m.starts_with("text:") => {
                        edit = Some(Editing { target: EditTarget::EditText(i), prompt: "Texte (vide : enlever)".into(), buf: m[5..].to_string() });
                    }
                    KeyCode::Enter | KeyCode::Char('r') if !m.starts_with("text:") => {
                        let cur = st.fe.labels.get(&m).cloned().unwrap_or_else(|| fetch::module_meta(&m).0.to_string());
                        edit = Some(Editing { target: EditTarget::Rename(m), prompt: "Nom de la ligne".into(), buf: cur });
                    }
                    KeyCode::Up | KeyCode::Char('[') if on_ && i > 0 => {
                        st.fe.modules.swap(i, i - 1);
                        sel[tab] = i - 1;
                    }
                    KeyCode::Down | KeyCode::Char(']') if on_ && i + 1 < active => {
                        st.fe.modules.swap(i, i + 1);
                        sel[tab] = i + 1;
                    }
                    KeyCode::Char('a' | '+') => {
                        edit = Some(Editing { target: EditTarget::AddText, prompt: "Nouvelle ligne de texte".into(), buf: String::new() });
                    }
                    KeyCode::Delete | KeyCode::Char('x') if on_ => {
                        st.fe.modules.remove(i);
                    }
                    _ => {}
                }
            }
            _ => {
                let Some(s) = settings.get(sel[tab]) else { continue };
                let raw = st.get(s.key);
                let step: i64 = match code {
                    KeyCode::Left | KeyCode::Char('h') => -1,
                    KeyCode::Right | KeyCode::Char('l') => 1,
                    _ => 0,
                };
                let big = if shift { 5 } else { 1 };
                match (s.kind, code) {
                    (Kind::Choice(list, _), _) if step != 0 => {
                        let i = list.iter().position(|(v, _)| *v == raw).map(|i| i as i64).unwrap_or(-1);
                        let n = list.len() as i64;
                        let next = ((i + step) % n + n) % n;
                        let _ = st.set(s.key, list[next as usize].0);
                    }
                    (Kind::Number(lo, hi), _) if step != 0 => {
                        let v = (raw.parse::<i64>().unwrap_or(lo as i64) + step * big).clamp(lo as i64, hi as i64);
                        let _ = st.set(s.key, &v.to_string());
                    }
                    (Kind::Color, _) if step != 0 => {
                        let i = colors.iter().position(|(c, _)| *c == raw).map(|i| i as i64).unwrap_or(0);
                        let n = colors.len() as i64;
                        let next = ((i + step) % n + n) % n;
                        let _ = st.set(s.key, &colors[next as usize].0);
                    }
                    (Kind::Toggle, KeyCode::Enter | KeyCode::Char(' ')) | (Kind::Toggle, KeyCode::Left | KeyCode::Right) => {
                        let _ = st.set(s.key, if raw == "true" { "false" } else { "true" });
                    }
                    (Kind::Choice(_, true) | Kind::Text | Kind::Color | Kind::Number(..), KeyCode::Enter) => {
                        edit = Some(Editing { target: EditTarget::Setting(s.key), prompt: s.label.to_string(), buf: raw });
                    }
                    (Kind::Action, KeyCode::Enter) => {
                        st.fe = FetchFile::default();
                        message = "Réglages d'origine rétablis (pas encore enregistrés).".into();
                    }
                    _ => {}
                }
            }
        }
    }
}

fn main() -> ExitCode {
    quiet_pipe();
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        None => print_fetch(),
        Some("--config" | "config") => {
            if let Err(e) = configure() {
                eprintln!("aefetch : {e}");
                return ExitCode::from(1);
            }
        }
        Some("--logos") => {
            let (config, _) = aether_cli::load_config();
            let theme = aether_cli::active_theme(&config);
            let mut fe = FetchFile { modules: vec!["blank".into()], ..Default::default() };
            fe.layout.padding = 0;
            for (id, name, _) in LOGOS {
                fe.logo.kind = id.to_string();
                println!("{}  {}", bold(&theme.ui.accent, id), fg(&theme.terminal.bright_black, name));
                for l in render(&fe, &theme, &fetch::sample(), false, None).lines {
                    println!("{l}");
                }
                println!();
            }
        }
        Some(_) => {
            eprintln!("usage : aefetch [--config | --logos]");
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}
