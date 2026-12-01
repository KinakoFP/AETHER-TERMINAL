//! aefetch : collecte des informations et mise en page selon fetch.toml.
//!
//! `render` est une fonction pure (informations + réglages + thème → lignes
//! colorées) : `aefetch` l'affiche, `aefetch --config` s'en sert pour
//! l'aperçu en direct, et les tests la vérifient sans toucher au système.

use crate::{bar, human_bytes, paint, paint_bold, visible_width};
use aether_config::{FetchAlign, FetchFile, FetchFrame, FetchKeys, FetchPalette, LogoPosition, Theme};

// ------------------------------------------------------------------ logos

/// Dessins intégrés, dans le style à blocs du logo d'Aether. `{1}`…`{6}`
/// changent de couleur : 1 accent, 2 seconde couleur, 3 rouge, 4 vert,
/// 5 bleu, 6 jaune (en mode `theme`).
pub const LOGOS: &[(&str, &str, &[&str])] = &[
    (
        "aether",
        "Aether",
        &[
            "  ▄▄▄          ",
            "   ▀███▄       ",
            "     ▀███▄     ",
            "       ▀███▄   ",
            "       ▄███▀   ",
            "     ▄███▀     ",
            "   ▄███▀       ",
            "  ▀▀▀    {2}▀▀▀▀▀▀",
            "               ",
        ],
    ),
    (
        "arch",
        "Arch",
        &[
            "        ▄        ",
            "       ▟█▙       ",
            "      ▟███▙      ",
            "     ▜█████▙     ",
            "    ▟▄▀████▙     ",
            "   ▟████▀▀███▙   ",
            "  ▟███▀   ▀███▙  ",
            " ▟███{2}▄     ▄{1}███▙ ",
            "▟▀▀           ▀▀▙",
        ],
    ),
    (
        "windows",
        "Windows",
        &[
            "{3}███████ {4}███████",
            "{3}███████ {4}███████",
            "{3}███████ {4}███████",
            "",
            "{5}███████ {6}███████",
            "{5}███████ {6}███████",
            "{5}███████ {6}███████",
        ],
    ),
    (
        "linux",
        "Linux (Tux)",
        &[
            "    ▄▄▄▄▄    ",
            "   █{2}▀{1}█{2}▀{1}█    ",
            "   █{6}▄▄▄{1}█    ",
            "  ▄█{2}   {1}█▄   ",
            " ██{2}     {1}██  ",
            " ▀█▄{2}▄▄▄{1}▄█▀  ",
            " {6}▀▀▀   ▀▀▀  ",
        ],
    ),
    (
        "apple",
        "Apple",
        &[
            "       ▄█    ",
            "   ▄▄  ▀ ▄▄  ",
            " ▟█████████▙ ",
            " ████████▀   ",
            " ████████▄   ",
            " ▜█████████▛ ",
            "  ▀██▀ ▀██▀  ",
        ],
    ),
    (
        "debian",
        "Debian",
        &[
            "   ▄▄███▄▄   ",
            " ▄█▀     ▀█▄ ",
            "██   {2}▄▄▄{1}   █ ",
            "██  {2}█▀  ▀{1}  ▀ ",
            " ██  {2}▀▀▀▀{1}    ",
            "  ▀██▄       ",
            "     ▀▀▀▄    ",
        ],
    ),
    (
        "ubuntu",
        "Ubuntu",
        &[
            "      ▄▄▄▄▄  {2}▄▄ ",
            "   ▄█▀▀   ▀{2}████",
            "  █▀         {2}▀▀ ",
            "{2}▄▄{1}█           ",
            "{2}██{1}█           ",
            "  █▄         {2}▄▄ ",
            "   ▀█▄▄   ▄{2}████",
            "      ▀▀▀▀▀  {2}▀▀ ",
        ],
    ),
    (
        "fedora",
        "Fedora",
        &[
            "      ▄▄▄▄▄      ",
            "   ▄█████████▄   ",
            "  ████▀  {2}▄▄{1}████  ",
            " ████  {2}█▀  {1}█████ ",
            " ████ {2}▄█▄▄▄{1}█████ ",
            " ████  {2}█  {1}██████ ",
            "  ▀██▄{2}▄█{1}███████▀ ",
            "    ▀▀▀▀▀▀▀▀▀    ",
        ],
    ),
    ("small", "Aether (petit)", &["▄▄▄    ", " ▀██▄  ", " ▄██▀  ", "▀▀▀ {2}▀▀▀"]),
];

/// Logo intégré par son nom ; `auto` choisit selon le système.
pub fn builtin_logo(kind: &str) -> &'static [&'static str] {
    let kind = if kind == "auto" {
        if cfg!(windows) {
            "windows"
        } else if cfg!(target_os = "macos") {
            "apple"
        } else {
            let os = std::fs::read_to_string("/etc/os-release").unwrap_or_default().to_lowercase();
            ["arch", "debian", "ubuntu", "fedora"].into_iter().find(|d| os.contains(&format!("id={d}"))).unwrap_or("linux")
        }
    } else {
        kind
    };
    LOGOS.iter().find(|(id, _, _)| *id == kind).map(|(_, _, l)| *l).unwrap_or(LOGOS[0].2)
}

// ------------------------------------------------------------- informations

/// Ce qu'affiche aefetch, collecté une fois.
#[derive(Debug, Clone, Default)]
pub struct Info {
    pub user: String,
    pub host: String,
    pub os: String,
    pub kernel: String,
    pub uptime_secs: u64,
    pub shell: String,
    pub terminal: String,
    pub profile: String,
    pub font: String,
    pub cpu: String,
    pub cores: usize,
    pub cpu_usage: Option<f32>,
    pub mem: (u64, u64),
    pub swap: (u64, u64),
    /// (point de montage, utilisé, total), le disque du dossier courant d'abord.
    pub disks: Vec<(String, u64, u64)>,
    pub ip: Option<String>,
    pub locale: String,
    pub processes: usize,
    pub date: String,
    pub time: String,
}

fn shell_name() -> String {
    if let Ok(s) = std::env::var("SHELL") {
        if !s.is_empty() {
            return s.rsplit(['/', '\\']).next().unwrap_or(&s).to_string();
        }
    }
    if std::env::var_os("PSModulePath").is_some() {
        return "PowerShell".into();
    }
    "inconnu".into()
}

const MONTHS: [&str; 12] = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
const DAYS: [&str; 7] = ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"];

/// Informations du système. Les plus lentes (charge du processeur, disques,
/// réseau, processus) ne sont lues que si une ligne les affiche.
pub fn collect(fe: &FetchFile, config: &aether_config::Config) -> Info {
    use chrono::{Datelike, Timelike};
    use sysinfo::{CpuRefreshKind, Disks, MemoryRefreshKind, Networks, ProcessesToUpdate, RefreshKind, System};
    let wants = |m: &str| fe.modules.iter().any(|x| x == m);
    let mut sys = System::new_with_specifics(
        RefreshKind::nothing().with_memory(MemoryRefreshKind::everything()).with_cpu(CpuRefreshKind::nothing()),
    );
    sys.refresh_memory();
    let mut info = Info {
        user: std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_else(|_| "user".into()),
        host: System::host_name().unwrap_or_else(|| "localhost".into()).to_lowercase(),
        os: System::long_os_version().unwrap_or_else(|| std::env::consts::OS.into()),
        kernel: System::kernel_version().unwrap_or_else(|| "?".into()),
        uptime_secs: System::uptime(),
        shell: shell_name(),
        terminal: match (std::env::var("TERM_PROGRAM"), std::env::var("TERM_PROGRAM_VERSION")) {
            (Ok(p), Ok(v)) => format!("{p} {v}"),
            (Ok(p), _) => p,
            _ => "inconnu".into(),
        },
        profile: std::env::var("AETHER_PROFILE").unwrap_or_else(|_| "—".into()),
        font: format!(
            "{} {}",
            config.appearance.font.family.split(',').next().unwrap_or("").trim().trim_matches('"'),
            config.appearance.font.size
        ),
        cpu: sys.cpus().first().map(|c| c.brand().trim().to_string()).filter(|b| !b.is_empty()).unwrap_or_else(|| "inconnu".into()),
        cores: sys.cpus().len(),
        mem: (sys.used_memory(), sys.total_memory()),
        swap: (sys.used_swap(), sys.total_swap()),
        locale: std::env::var("LC_ALL")
            .or_else(|_| std::env::var("LANG"))
            .ok()
            .filter(|s| !s.is_empty())
            .map(|s| s.split('.').next().unwrap_or(&s).to_string())
            .unwrap_or_else(|| "—".into()),
        ..Default::default()
    };
    let now = chrono::Local::now();
    info.date = format!("{} {} {} {}", DAYS[now.weekday().num_days_from_monday() as usize], now.day(), MONTHS[now.month0() as usize], now.year());
    info.time = format!("{:02}:{:02}", now.hour(), now.minute());
    if wants("cpu_usage") {
        sys.refresh_cpu_usage();
        std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
        sys.refresh_cpu_usage();
        info.cpu_usage = Some(sys.global_cpu_usage());
    }
    if wants("disk") || wants("disks") {
        let disks = Disks::new_with_refreshed_list();
        let here = std::env::current_dir().map(|p| p.to_string_lossy().to_lowercase()).unwrap_or_default();
        let mut list: Vec<(String, u64, u64)> = disks
            .list()
            .iter()
            .filter(|d| d.total_space() > 0)
            .map(|d| (d.mount_point().to_string_lossy().into_owned(), d.total_space() - d.available_space(), d.total_space()))
            .collect();
        list.dedup_by(|a, b| a.0 == b.0);
        // Le disque du dossier courant en premier (le point de montage le plus long qui le contient).
        list.sort_by_key(|(m, _, _)| std::cmp::Reverse(if here.starts_with(&m.to_lowercase()) { m.len() } else { 0 }));
        info.disks = list;
    }
    if wants("ip") {
        let nets = Networks::new_with_refreshed_list();
        info.ip = nets
            .values()
            .flat_map(|n| n.ip_networks().iter())
            .find(|ip| ip.addr.is_ipv4() && !ip.addr.is_loopback())
            .map(|ip| ip.addr.to_string());
    }
    if wants("processes") {
        sys.refresh_processes(ProcessesToUpdate::All, true);
        info.processes = sys.processes().len();
    }
    info
}

/// Exemple fixe pour les tests et l'aperçu hors système.
pub fn sample() -> Info {
    Info {
        user: "kinako".into(),
        host: "kin".into(),
        os: "Windows 11 Pro 24H2".into(),
        kernel: "26100".into(),
        uptime_secs: 3 * 3600 + 12 * 60,
        shell: "pwsh".into(),
        terminal: "Aether 0.1.0".into(),
        profile: "PowerShell 7".into(),
        font: "Cascadia Code 14".into(),
        cpu: "AMD Ryzen 7 7800X3D".into(),
        cores: 16,
        cpu_usage: Some(12.0),
        mem: (12 * 1_073_741_824, 32 * 1_073_741_824),
        swap: (1_073_741_824, 8 * 1_073_741_824),
        disks: vec![("C:\\".into(), 300 * 1_073_741_824, 1000 * 1_073_741_824)],
        ip: Some("192.168.1.24".into()),
        locale: "fr-FR".into(),
        processes: 284,
        date: "lundi 1 décembre 2026".into(),
        time: "14:32".into(),
    }
}

pub fn uptime_text(secs: u64) -> String {
    let (d, h, m) = (secs / 86_400, (secs % 86_400) / 3600, (secs % 3600) / 60);
    match (d, h) {
        (0, 0) => format!("{m} min"),
        (0, _) => format!("{h} h {m:02} min"),
        _ => format!("{d} j {h} h {m:02} min"),
    }
}

// ------------------------------------------------------------------ rendu

/// Nom affiché par défaut et symbole de chaque ligne.
pub fn module_meta(m: &str) -> (&'static str, &'static str) {
    match m {
        "title" => ("Titre", "◆"),
        "rule" => ("Trait", "─"),
        "os" => ("OS", "◆"),
        "host" => ("Machine", "⌂"),
        "kernel" => ("Noyau", "◇"),
        "uptime" => ("Uptime", "◷"),
        "shell" => ("Shell", "❯"),
        "terminal" => ("Terminal", "▣"),
        "profile" => ("Profil", "◉"),
        "theme" => ("Thème", "◐"),
        "font" => ("Police", "ƒ"),
        "cpu" => ("CPU", "▦"),
        "cpu_usage" => ("Charge", "▥"),
        "memory" => ("Mémoire", "▤"),
        "swap" => ("Swap", "⇄"),
        "disk" => ("Disque", "◫"),
        "disks" => ("Disques", "◫"),
        "ip" => ("IP", "⇅"),
        "locale" => ("Langue", "¶"),
        "processes" => ("Processus", "≡"),
        "date" => ("Date", "▸"),
        "time" => ("Heure", "◴"),
        "palette" => ("Palette", "■"),
        "blank" => ("Ligne vide", " "),
        _ => ("Texte", "»"),
    }
}

/// Couleurs résolues (thème, sauf réglage explicite dans fetch.toml).
struct Colors {
    accent: String,
    second: String,
    title: String,
    key: String,
    value: String,
    sep: String,
    muted: String,
}

fn colors(fe: &FetchFile, theme: &Theme) -> Colors {
    let t = &theme.terminal;
    let accent = theme.prompt.colors.symbol.clone().unwrap_or_else(|| theme.ui.accent.clone());
    let second = theme.prompt.colors.path.clone().unwrap_or_else(|| t.blue.clone());
    let muted = theme.syntax.comment.clone().unwrap_or_else(|| t.bright_black.clone());
    let or = |v: &str, d: &str| if v.is_empty() { d.to_string() } else { v.to_string() };
    Colors {
        title: or(&fe.colors.title, &accent),
        key: or(&fe.colors.key, &second),
        value: or(&fe.colors.value, &t.foreground),
        sep: or(&fe.colors.separator, &t.foreground),
        accent,
        second,
        muted,
    }
}

/// Couleur d'un mélange linéaire entre deux `#rrggbb`.
fn mix(a: &str, b: &str, k: f64) -> String {
    let (Some(x), Some(y)) = (aether_prompt::ansi::rgb(a), aether_prompt::ansi::rgb(b)) else { return a.to_string() };
    let l = |p: u8, q: u8| (p as f64 + (q as f64 - p as f64) * k).round() as u8;
    format!("#{:02x}{:02x}{:02x}", l(x.0, y.0), l(x.1, y.1), l(x.2, y.2))
}

/// Colore un logo (`{1}`…`{6}`) selon `logo.color`.
fn paint_logo(lines: &[String], fe: &FetchFile, theme: &Theme, c: &Colors) -> Vec<String> {
    let t = &theme.terminal;
    let slots = [c.accent.clone(), c.second.clone(), t.red.clone(), t.green.clone(), t.blue.clone(), t.yellow.clone()];
    let rainbow = [&t.red, &t.yellow, &t.green, &t.cyan, &t.blue, &t.magenta];
    let n = lines.len().max(1);
    lines
        .iter()
        .enumerate()
        .map(|(i, line)| {
            let line_color: Option<String> = match fe.logo.color.as_str() {
                "theme" => None,
                "accent" => Some(c.accent.clone()),
                "gradient" => Some(mix(&c.accent, &c.second, i as f64 / (n.saturating_sub(1).max(1)) as f64)),
                "rainbow" => Some(rainbow[i % rainbow.len()].clone()),
                hex => Some(hex.to_string()),
            };
            let mut out = String::new();
            let mut color = line_color.clone().unwrap_or_else(|| slots[0].clone());
            let mut rest = line.as_str();
            while !rest.is_empty() {
                if let Some(after) = rest.strip_prefix('{') {
                    if let Some((d, tail)) = after.split_once('}') {
                        if let Ok(k) = d.parse::<usize>() {
                            if (1..=6).contains(&k) {
                                if line_color.is_none() {
                                    color = slots[k - 1].clone();
                                }
                                rest = tail;
                                continue;
                            }
                        }
                    }
                }
                let first = rest.chars().next().map(char::len_utf8).unwrap_or(1);
                let next = rest[first..].find('{').map(|i| i + first).unwrap_or(rest.len());
                out.push_str(&paint_bold(&color, &rest[..next]));
                rest = &rest[next..];
            }
            out
        })
        .collect()
}

/// Largeur visible d'une ligne de logo (sans les repères de couleur).
pub fn logo_width(line: &str) -> usize {
    let mut s = line.to_string();
    for k in 1..=6 {
        s = s.replace(&format!("{{{k}}}"), "");
    }
    unicode_width::UnicodeWidthStr::width(s.as_str())
}

/// Résultat de la mise en page.
pub struct Rendered {
    pub lines: Vec<String>,
    /// Emplacement réservé à l'image : (colonne, ligne, largeur, hauteur), 0 = première.
    pub image: Option<(usize, usize, usize, usize)>,
}

fn pad(s: &str, width: usize) -> String {
    let w = visible_width(s);
    format!("{s}{}", " ".repeat(width.saturating_sub(w)))
}

/// Met en page aefetch. `image` : l'image peut s'afficher (sinon le logo
/// `aether` la remplace) ; `logo_text` : dessin lu depuis `logo.file`.
pub fn render(fe: &FetchFile, theme: &Theme, info: &Info, image: bool, logo_text: Option<&str>) -> Rendered {
    let c = colors(fe, theme);
    let t = &theme.terminal;
    let lay = &fe.layout;

    // ---- colonne des infos
    let label = |m: &str| -> String {
        let (name, icon) = module_meta(m);
        let name = fe.labels.get(m).cloned().unwrap_or_else(|| name.to_string());
        match lay.keys {
            FetchKeys::Text => name,
            FetchKeys::Icons => icon.to_string(),
            FetchKeys::Both => format!("{icon} {name}"),
        }
    };
    let keys: Vec<String> = fe
        .modules
        .iter()
        .filter(|m| !matches!(m.as_str(), "title" | "rule" | "palette" | "blank") && !m.starts_with("text:"))
        .map(|m| label(m))
        .collect();
    // Jamais plus étroit que le nom le plus long : un nom ne touche pas sa valeur.
    let longest = keys.iter().map(|k| visible_width(k)).max().unwrap_or(0);
    let key_w = if lay.key_width == 0 { longest } else { (lay.key_width as usize).max(longest) };
    let row = |k: &str, v: String| format!("{}{}{}", paint_bold(&c.key, &pad(k, key_w)), paint(&c.sep, &lay.separator), v);
    let val = |v: &str| paint(&c.value, v);
    let gauge = |used: u64, total: u64| {
        let ratio = if total > 0 { used as f64 / total as f64 } else { 0.0 };
        let text = val(&format!("{} / {}", human_bytes(used), human_bytes(total)));
        if lay.bars {
            format!("{}  {text}", bar(ratio, 16, &t.green, &t.yellow, &t.red, &t.bright_black))
        } else {
            format!("{text} {}", paint(&c.muted, &format!("({:.0} %)", ratio * 100.0)))
        }
    };
    let title = lay
        .title
        .replace("{user}", &info.user)
        .replace("{host}", &info.host)
        .replace("{os}", &info.os)
        .replace("{shell}", &info.shell);
    // Le titre d'origine : nom et machine en gras, « @ » en couleur normale.
    let title_painted = match title.split_once('@') {
        Some((a, b)) => format!("{}{}{}", paint_bold(&c.title, a), paint(&t.foreground, "@"), paint_bold(&c.title, b)),
        None => paint_bold(&c.title, &title),
    };
    let title_w = visible_width(&title);
    let swatch = |cols: &[&String]| -> String {
        let glyph = match fe.colors.palette {
            FetchPalette::Blocks => "███",
            FetchPalette::Circles => "● ",
            FetchPalette::Dots => "▪ ",
            FetchPalette::Line => "━━",
            FetchPalette::None => "",
        };
        cols.iter().map(|col| paint(col, glyph)).collect()
    };
    let mut info_lines: Vec<String> = Vec::new();
    for m in &fe.modules {
        match m.as_str() {
            "title" => info_lines.push(title_painted.clone()),
            "rule" => info_lines.push(paint(&c.muted, &"─".repeat(title_w.max(8)))),
            "blank" => info_lines.push(String::new()),
            "palette" => {
                if fe.colors.palette != FetchPalette::None {
                    info_lines.push(swatch(&[&t.black, &t.red, &t.green, &t.yellow, &t.blue, &t.magenta, &t.cyan, &t.white]));
                    info_lines.push(swatch(&[
                        &t.bright_black,
                        &t.bright_red,
                        &t.bright_green,
                        &t.bright_yellow,
                        &t.bright_blue,
                        &t.bright_magenta,
                        &t.bright_cyan,
                        &t.bright_white,
                    ]));
                }
            }
            "os" => info_lines.push(row(&label(m), val(&info.os))),
            "host" => info_lines.push(row(&label(m), val(&info.host))),
            "kernel" => info_lines.push(row(&label(m), val(&info.kernel))),
            "uptime" => info_lines.push(row(&label(m), val(&uptime_text(info.uptime_secs)))),
            "shell" => info_lines.push(row(&label(m), val(&info.shell))),
            "terminal" => info_lines.push(row(&label(m), val(&info.terminal))),
            "profile" => info_lines.push(row(&label(m), val(&info.profile))),
            "theme" => info_lines.push(row(&label(m), val(&format!("{} ({})", theme.name, theme.id)))),
            "font" => info_lines.push(row(&label(m), val(&info.font))),
            "cpu" => info_lines.push(row(&label(m), val(&format!("{} ({} threads)", info.cpu, info.cores)))),
            "cpu_usage" => {
                let u = info.cpu_usage.unwrap_or(0.0) as f64 / 100.0;
                let text = val(&format!("{:.0} %", u * 100.0));
                let v = if lay.bars { format!("{}  {text}", bar(u, 16, &t.green, &t.yellow, &t.red, &t.bright_black)) } else { text };
                info_lines.push(row(&label(m), v));
            }
            "memory" => info_lines.push(row(&label(m), gauge(info.mem.0, info.mem.1))),
            "swap" => info_lines.push(row(&label(m), gauge(info.swap.0, info.swap.1))),
            "disk" => {
                if let Some((mount, u, tot)) = info.disks.first() {
                    info_lines.push(row(&label(m), format!("{}  {}", gauge(*u, *tot), paint(&c.muted, mount))));
                }
            }
            "disks" => {
                for (mount, u, tot) in &info.disks {
                    info_lines.push(row(&format!("{} {}", label(m), mount), gauge(*u, *tot)));
                }
            }
            "ip" => info_lines.push(row(&label(m), val(info.ip.as_deref().unwrap_or("hors ligne")))),
            "locale" => info_lines.push(row(&label(m), val(&info.locale))),
            "processes" => info_lines.push(row(&label(m), val(&info.processes.to_string()))),
            "date" => info_lines.push(row(&label(m), val(&info.date))),
            "time" => info_lines.push(row(&label(m), val(&info.time))),
            other => {
                if let Some(text) = other.strip_prefix("text:") {
                    info_lines.push(val(text));
                }
            }
        }
    }

    // ---- cadre
    if lay.frame != FetchFrame::None {
        let (tl, tr, bl, br, h, v) = match lay.frame {
            FetchFrame::Rounded => ("╭", "╮", "╰", "╯", "─", "│"),
            FetchFrame::Sharp => ("┌", "┐", "└", "┘", "─", "│"),
            FetchFrame::Double => ("╔", "╗", "╚", "╝", "═", "║"),
            _ => ("┏", "┓", "┗", "┛", "━", "┃"),
        };
        let w = info_lines.iter().map(|l| visible_width(l)).max().unwrap_or(0);
        let mut framed = vec![paint(&c.muted, &format!("{tl}{}{tr}", h.repeat(w + 2)))];
        for l in &info_lines {
            framed.push(format!("{} {} {}", paint(&c.muted, v), pad(l, w), paint(&c.muted, v)));
        }
        framed.push(paint(&c.muted, &format!("{bl}{}{br}", h.repeat(w + 2))));
        info_lines = framed;
    }

    // ---- logo
    let use_image = fe.logo.kind == "image" && image && !fe.logo.image.is_empty();
    let (logo_lines, logo_w): (Vec<String>, usize) = if use_image || fe.logo.kind == "none" || lay.logo_position == LogoPosition::None {
        let w = if use_image { fe.logo.width as usize } else { 0 };
        let hgt = if use_image { fe.logo.height as usize } else { 0 };
        (vec![" ".repeat(w); hgt], w)
    } else {
        let raw: Vec<String> = match (fe.logo.kind.as_str(), logo_text) {
            ("file", Some(text)) => text.lines().take(60).map(|l| l.replace('\t', "    ")).collect(),
            ("image", _) | ("file", None) => builtin_logo("aether").iter().map(|s| s.to_string()).collect(),
            (k, _) => builtin_logo(k).iter().map(|s| s.to_string()).collect(),
        };
        let w = raw.iter().map(|l| logo_width(l)).max().unwrap_or(0);
        let painted = paint_logo(&raw, fe, theme, &c);
        (painted.iter().map(|l| pad(l, w)).collect(), w)
    };

    // ---- assemblage
    let margin = " ".repeat(lay.margin as usize);
    let gap = " ".repeat(lay.gap as usize);
    let mut lines: Vec<String> = vec![String::new(); lay.padding as usize];
    let top = lines.len();
    let mut image_at = None;
    let shift = |longer: usize, shorter: usize| if lay.align == FetchAlign::Center { (longer - shorter) / 2 } else { 0 };
    match (lay.logo_position, logo_lines.is_empty()) {
        (LogoPosition::None, _) | (_, true) => lines.extend(info_lines.iter().map(|l| format!("{margin}{l}"))),
        (LogoPosition::Top, false) => {
            if use_image {
                image_at = Some((lay.margin as usize, top, logo_w, logo_lines.len()));
            }
            lines.extend(logo_lines.iter().map(|l| format!("{margin}{l}")));
            lines.push(String::new());
            lines.extend(info_lines.iter().map(|l| format!("{margin}{l}")));
        }
        (pos, false) => {
            let n = logo_lines.len().max(info_lines.len());
            let lo = shift(n, logo_lines.len());
            let io = shift(n, info_lines.len());
            let info_w = info_lines.iter().map(|l| visible_width(l)).max().unwrap_or(0);
            if use_image {
                let col = if pos == LogoPosition::Left { lay.margin as usize } else { lay.margin as usize + info_w + lay.gap as usize };
                image_at = Some((col, top + lo, logo_w, logo_lines.len()));
            }
            for i in 0..n {
                let logo = i.checked_sub(lo).and_then(|k| logo_lines.get(k)).cloned().unwrap_or_else(|| " ".repeat(logo_w));
                let inf = i.checked_sub(io).and_then(|k| info_lines.get(k)).cloned().unwrap_or_default();
                let line = if pos == LogoPosition::Left { format!("{margin}{logo}{gap}{inf}") } else { format!("{margin}{}{gap}{logo}", pad(&inf, info_w)) };
                lines.push(line.trim_end().to_string());
            }
        }
    }
    lines.extend(std::iter::repeat_n(String::new(), lay.padding as usize));
    Rendered { lines, image: image_at }
}

// ------------------------------------------------------------------ image

/// Le terminal sait afficher une image (protocole iTerm) : Aether, iTerm2, WezTerm.
pub fn terminal_has_images() -> bool {
    let p = std::env::var("TERM_PROGRAM").unwrap_or_default();
    matches!(p.as_str(), "Aether" | "iTerm.app" | "WezTerm") || std::env::var("LC_TERMINAL").is_ok_and(|v| v == "iTerm2")
}

/// Séquence qui affiche une image dans une case de `w`×`h` cellules.
pub fn image_sequence(bytes: &[u8], w: usize, h: usize) -> String {
    format!("\x1b]1337;File=inline=1;size={};width={w};height={h};preserveAspectRatio=1:{}\x07", bytes.len(), base64(bytes))
}

pub fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [chunk[0], *chunk.get(1).unwrap_or(&0), *chunk.get(2).unwrap_or(&0)];
        let n = (b[0] as u32) << 16 | (b[1] as u32) << 8 | b[2] as u32;
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::strip_ansi;

    fn theme() -> Theme {
        let c = aether_config::builtin();
        c.themes["aether"].clone()
    }

    #[test]
    fn default_matches_the_original_aefetch() {
        let fe = FetchFile::default();
        let r = render(&fe, &theme(), &sample(), false, None);
        let plain: Vec<String> = r.lines.iter().map(|l| strip_ansi(l)).collect();
        assert_eq!(plain[0], "");
        assert_eq!(plain[1], "    ▄▄▄            kinako@kin");
        assert_eq!(plain[2], "     ▀███▄         ──────────");
        assert_eq!(plain[3], "       ▀███▄       OS        Windows 11 Pro 24H2");
        assert!(plain[8].starts_with("    ▀▀▀    ▀▀▀▀▀▀  Thème     "), "{:?}", plain[8]);
        assert!(plain.iter().any(|l| l.contains("Mémoire   ") && l.contains("12,0 Go / 32,0 Go")));
        assert_eq!(plain.last().unwrap(), "");
        assert!(r.image.is_none());
    }

    #[test]
    fn layouts_frames_labels_and_text() {
        let mut fe = FetchFile::default();
        fe.layout.logo_position = LogoPosition::Right;
        fe.layout.frame = FetchFrame::Rounded;
        fe.layout.keys = FetchKeys::Both;
        fe.layout.separator = " : ".into();
        fe.layout.padding = 0;
        fe.modules = vec!["os".into(), "text:Bonjour".into(), "memory".into()];
        fe.labels.insert("os".into(), "Système".into());
        let r = render(&fe, &theme(), &sample(), false, None);
        let plain: Vec<String> = r.lines.iter().map(|l| strip_ansi(l)).collect();
        assert!(plain[0].trim_start().starts_with('╭'), "{plain:?}");
        assert!(plain[1].contains("◆ Système") && plain[1].contains(" : Windows"), "{plain:?}");
        assert!(plain[2].contains("Bonjour"));
        assert!(plain[0].trim_end().ends_with("▄▄▄"), "logo à droite : {:?}", plain[0]);

        fe.layout.logo_position = LogoPosition::Top;
        fe.layout.frame = FetchFrame::None;
        let plain: Vec<String> = render(&fe, &theme(), &sample(), false, None).lines.iter().map(|l| strip_ansi(l)).collect();
        assert!(plain[0].contains("▄▄▄"));
        assert!(plain.iter().any(|l| l.trim().starts_with("◆ Système")));
    }

    #[test]
    fn image_reserves_space_and_centers() {
        let mut fe = FetchFile::default();
        fe.logo.kind = "image".into();
        fe.logo.image = "/x.png".into();
        fe.logo.width = 10;
        fe.logo.height = 20;
        fe.layout.align = FetchAlign::Center;
        let r = render(&fe, &theme(), &sample(), true, None);
        assert_eq!(r.image, Some((2, 1, 10, 20)));
        assert!(strip_ansi(&r.lines[4]).starts_with(&" ".repeat(14)));
        // Sans prise en charge des images : le logo d'Aether.
        let r = render(&fe, &theme(), &sample(), false, None);
        assert!(r.image.is_none());
        assert!(strip_ansi(&r.lines.join("\n")).contains("▀███▄"));
    }

    #[test]
    fn logos_and_helpers() {
        for (id, _, lines) in LOGOS {
            assert!(!lines.is_empty(), "{id}");
        }
        assert_eq!(logo_width("{2}██{1}█"), 3);
        assert_eq!(base64(b"Man"), "TWFu");
        assert_eq!(base64(b"Ma"), "TWE=");
        assert_eq!(base64(b"M"), "TQ==");
        let mut fe = FetchFile::default();
        fe.logo.color = "rainbow".into();
        let r = render(&fe, &theme(), &sample(), false, None);
        assert!(r.lines[1].contains("\x1b"));
        fe.logo.kind = "file".into();
        let r = render(&fe, &theme(), &sample(), false, Some("<o>\n/|\\"));
        assert!(strip_ansi(&r.lines[1]).starts_with("  <o>"));
    }
}
