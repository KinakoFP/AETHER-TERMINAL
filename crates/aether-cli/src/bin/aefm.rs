//! `aefm` : gestionnaire de fichiers au clavier, façon yazi / ranger.
//!
//! Dossier parent | dossier courant | aperçu (texte, image, contenu d'un
//! dossier). On y copie, coupe, colle, renomme, crée, met à la corbeille,
//! filtre, trie, marque des dossiers et lance des commandes.
//!
//! `q` quitte en écrivant le dossier courant sur la sortie standard : la
//! fonction `aefm` (et `aefiles`) installée dans le shell s'y rend. Échap
//! quitte sans changer de dossier. `?` affiche toutes les touches.

use aether_cli::data::{head, home, tilde};
use aether_cli::tui::{bold, fg, highlight, on, Palette, Screen};
use aether_cli::{fit, visible_width};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::SystemTime;

// ------------------------------------------------------------------ entrées

#[derive(Clone, Debug)]
struct Entry {
    name: String,
    dir: bool,
    size: u64,
    modified: Option<SystemTime>,
    link: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Sort {
    Name,
    Size,
    Date,
    Ext,
}

impl Sort {
    fn next(self) -> Self {
        match self {
            Sort::Name => Sort::Size,
            Sort::Size => Sort::Date,
            Sort::Date => Sort::Ext,
            Sort::Ext => Sort::Name,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Sort::Name => "nom",
            Sort::Size => "taille",
            Sort::Date => "date",
            Sort::Ext => "type",
        }
    }
}

fn ext(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((stem, e)) if !stem.is_empty() => e.to_lowercase(),
        _ => String::new(),
    }
}

/// Dossiers d'abord, puis selon le tri choisi (le nom départage).
fn sort_entries(v: &mut [Entry], sort: Sort, reverse: bool) {
    v.sort_by(|a, b| {
        let by = match sort {
            Sort::Name => std::cmp::Ordering::Equal,
            Sort::Size => b.size.cmp(&a.size),
            Sort::Date => b.modified.cmp(&a.modified),
            Sort::Ext => ext(&a.name).cmp(&ext(&b.name)),
        };
        let by = if reverse { by.reverse() } else { by };
        let name = a.name.to_lowercase().cmp(&b.name.to_lowercase());
        b.dir.cmp(&a.dir).then(by).then(if reverse && sort == Sort::Name { name.reverse() } else { name })
    });
}

fn list(dir: &Path, hidden: bool) -> Vec<Entry> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    rd.flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if !hidden && (name.starts_with('.') || is_hidden_windows(&e)) {
                return None;
            }
            let link = e.file_type().is_ok_and(|t| t.is_symlink());
            let meta = std::fs::metadata(e.path()).ok();
            Some(Entry {
                name,
                dir: meta.as_ref().is_some_and(|m| m.is_dir()),
                size: meta.as_ref().map(|m| m.len()).unwrap_or(0),
                modified: meta.and_then(|m| m.modified().ok()),
                link,
            })
        })
        .collect()
}

#[cfg(windows)]
fn is_hidden_windows(e: &std::fs::DirEntry) -> bool {
    use std::os::windows::fs::MetadataExt;
    e.metadata().is_ok_and(|m| m.file_attributes() & 0x2 != 0)
}

#[cfg(not(windows))]
fn is_hidden_windows(_: &std::fs::DirEntry) -> bool {
    false
}

#[cfg(unix)]
fn perms(p: &Path) -> String {
    use std::os::unix::fs::PermissionsExt;
    let Ok(m) = std::fs::metadata(p) else { return String::new() };
    let mode = m.permissions().mode();
    let mut s = String::from(if m.is_dir() { "d" } else { "-" });
    for shift in [6, 3, 0] {
        let bits = (mode >> shift) & 7;
        s.push(if bits & 4 != 0 { 'r' } else { '-' });
        s.push(if bits & 2 != 0 { 'w' } else { '-' });
        s.push(if bits & 1 != 0 { 'x' } else { '-' });
    }
    s
}

#[cfg(not(unix))]
fn perms(p: &Path) -> String {
    match std::fs::metadata(p) {
        Ok(m) if m.permissions().readonly() => "lecture seule".into(),
        _ => String::new(),
    }
}

/// Genre d'un fichier, pour sa couleur et son symbole.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Dir,
    Code,
    Image,
    Archive,
    Exec,
    Doc,
    Other,
}

fn kind_of(e: &Entry) -> Kind {
    if e.dir {
        return Kind::Dir;
    }
    match ext(&e.name).as_str() {
        "rs" | "ts" | "tsx" | "js" | "jsx" | "py" | "go" | "c" | "h" | "cpp" | "hpp" | "cs" | "java" | "kt" | "rb" | "php" | "lua" | "sh" | "bash" | "zsh"
        | "fish" | "ps1" | "psm1" | "toml" | "json" | "yaml" | "yml" | "html" | "css" | "scss" | "vue" | "svelte" | "sql" => Kind::Code,
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "ico" => Kind::Image,
        "zip" | "7z" | "rar" | "tar" | "gz" | "xz" | "bz2" | "zst" | "tgz" => Kind::Archive,
        "exe" | "msi" | "bat" | "cmd" | "com" | "appimage" => Kind::Exec,
        "md" | "txt" | "pdf" | "doc" | "docx" | "odt" | "rtf" | "csv" | "xlsx" | "pptx" => Kind::Doc,
        _ => Kind::Other,
    }
}

fn is_previewable_image(name: &str) -> bool {
    matches!(ext(name).as_str(), "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp")
}

// ------------------------------------------------------ opérations fichiers

/// `rapport.txt` déjà présent → `rapport (2).txt`, `rapport (3).txt`…
fn unique_target(dir: &Path, name: &str) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let (stem, dot_ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (name.to_string(), String::new()),
    };
    (2..)
        .map(|i| dir.join(format!("{stem} ({i}){dot_ext}")))
        .find(|p| !p.exists())
        .expect("nom libre")
}

fn copy_recursive(src: &Path, dst: &Path) -> io::Result<()> {
    let meta = std::fs::symlink_metadata(src)?;
    if meta.is_dir() {
        std::fs::create_dir(dst)?;
        for e in std::fs::read_dir(src)? {
            let e = e?;
            copy_recursive(&e.path(), &dst.join(e.file_name()))?;
        }
        Ok(())
    } else {
        std::fs::copy(src, dst).map(|_| ())
    }
}

/// Déplace ; d'un disque à l'autre, copie puis supprime l'original.
fn move_path(src: &Path, dst: &Path) -> io::Result<()> {
    if std::fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    copy_recursive(src, dst)?;
    if std::fs::symlink_metadata(src)?.is_dir() {
        std::fs::remove_dir_all(src)
    } else {
        std::fs::remove_file(src)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum ClipOp {
    Copy,
    Cut,
}

/// Colle `items` dans `dir`. Renvoie le nombre d'éléments traités.
fn paste(op: ClipOp, items: &[PathBuf], dir: &Path) -> Result<usize, String> {
    let mut n = 0;
    for src in items {
        let name = src.file_name().ok_or("chemin sans nom")?.to_string_lossy().into_owned();
        if dir.starts_with(src) {
            return Err(format!("« {name} » ne peut pas aller dans lui-même"));
        }
        if op == ClipOp::Cut && src.parent() == Some(dir) {
            continue; // couper-coller au même endroit : rien à faire
        }
        let dst = unique_target(dir, &name);
        let r = match op {
            ClipOp::Copy => copy_recursive(src, &dst),
            ClipOp::Cut => move_path(src, &dst),
        };
        r.map_err(|e| format!("{name} : {e}"))?;
        n += 1;
    }
    Ok(n)
}

/// `nom/` crée un dossier, sinon un fichier vide (les dossiers intermédiaires aussi).
fn create(dir: &Path, input: &str) -> Result<PathBuf, String> {
    let input = input.trim();
    if input.is_empty() || input.contains("..") {
        return Err("nom invalide".into());
    }
    let is_dir = input.ends_with('/') || input.ends_with('\\');
    let path = dir.join(input.trim_end_matches(['/', '\\']));
    if path.exists() {
        return Err("existe déjà".into());
    }
    if is_dir {
        std::fs::create_dir_all(&path).map_err(|e| e.to_string())?;
    } else {
        if let Some(p) = path.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        std::fs::OpenOptions::new().write(true).create_new(true).open(&path).map_err(|e| e.to_string())?;
    }
    Ok(path)
}

fn rename(dir: &Path, from: &str, to: &str) -> Result<(), String> {
    let to = to.trim();
    if to.is_empty() || to.contains(['/', '\\']) {
        return Err("nom invalide".into());
    }
    if to == from {
        return Ok(());
    }
    let dst = dir.join(to);
    // Seule la casse change (Windows, macOS) : le fichier « existe » déjà.
    if dst.exists() && !from.eq_ignore_ascii_case(to) {
        return Err(format!("« {to} » existe déjà"));
    }
    std::fs::rename(dir.join(from), dst).map_err(|e| e.to_string())
}

fn delete_forever(items: &[PathBuf]) -> Result<usize, String> {
    for p in items {
        let r = if std::fs::symlink_metadata(p).is_ok_and(|m| m.is_dir()) { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) };
        r.map_err(|e| format!("{} : {e}", p.display()))?;
    }
    Ok(items.len())
}

/// Corbeille du système (Windows : la Corbeille, avec « Restaurer »).
fn to_trash(items: &[PathBuf]) -> Result<usize, String> {
    #[allow(unused_mut)]
    let mut ctx = trash::TrashContext::default();
    // macOS : sans passer par le Finder (qui demande une autorisation et peut bloquer).
    #[cfg(target_os = "macos")]
    {
        use trash::macos::{DeleteMethod, TrashContextExtMacos};
        ctx.set_delete_method(DeleteMethod::NsFileManager);
    }
    ctx.delete_all(items).map(|_| items.len()).map_err(|e| e.to_string())
}

/// Ouvre avec l'application par défaut du système, sans attendre.
fn open_default(path: &Path) -> io::Result<()> {
    use std::process::{Command, Stdio};
    let mut c = if cfg!(windows) {
        let mut c = Command::new("cmd");
        c.args(["/C", "start", ""]).arg(path);
        c
    } else if cfg!(target_os = "macos") {
        let mut c = Command::new("open");
        c.arg(path);
        c
    } else {
        let mut c = Command::new("xdg-open");
        c.arg(path);
        c
    };
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map(|_| ())
}

// ------------------------------------------------------------- signets

fn marks_file() -> PathBuf {
    aether_config::ConfigPaths::discover().root.join("data").join("aefm-marks.tsv")
}

fn load_marks(file: &Path) -> BTreeMap<char, PathBuf> {
    std::fs::read_to_string(file)
        .unwrap_or_default()
        .lines()
        .filter_map(|l| {
            let (k, p) = l.split_once('\t')?;
            let mut c = k.chars();
            let k = c.next().filter(|_| c.next().is_none())?;
            Some((k, PathBuf::from(p)))
        })
        .collect()
}

fn save_marks(file: &Path, marks: &BTreeMap<char, PathBuf>) -> io::Result<()> {
    if let Some(d) = file.parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::write(file, marks.iter().map(|(k, p)| format!("{k}\t{}\n", p.display())).collect::<String>())
}

// ---------------------------------------------------------------- état

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Ask {
    Rename,
    Create,
    Command,
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum Mode {
    Normal,
    Filter,
    Input { ask: Ask, text: String, cursor: usize },
    Confirm { forever: bool, items: Vec<PathBuf> },
    SetMark,
    GotoMark,
    Help,
}

struct State {
    cwd: PathBuf,
    all: Vec<Entry>,
    entries: Vec<Entry>,
    sel: usize,
    top: usize,
    hidden: bool,
    sort: Sort,
    reverse: bool,
    filter: String,
    picked: BTreeSet<PathBuf>,
    clip: Option<(ClipOp, Vec<PathBuf>)>,
    prev: Option<PathBuf>,
    marks: BTreeMap<char, PathBuf>,
    message: Option<(String, bool)>,
    mode: Mode,
}

impl State {
    fn new(cwd: PathBuf) -> Self {
        let mut st = State {
            cwd,
            all: Vec::new(),
            entries: Vec::new(),
            sel: 0,
            top: 0,
            hidden: false,
            sort: Sort::Name,
            reverse: false,
            filter: String::new(),
            picked: BTreeSet::new(),
            clip: None,
            prev: None,
            marks: load_marks(&marks_file()),
            message: None,
            mode: Mode::Normal,
        };
        st.load(None);
        st
    }

    fn load(&mut self, select: Option<&str>) {
        self.all = list(&self.cwd, self.hidden);
        sort_entries(&mut self.all, self.sort, self.reverse);
        self.apply_filter(select);
    }

    fn apply_filter(&mut self, select: Option<&str>) {
        let keep = select.map(str::to_string).or_else(|| self.selected().map(|e| e.name.clone()));
        let f = self.filter.to_lowercase();
        self.entries = self.all.iter().filter(|e| f.is_empty() || e.name.to_lowercase().contains(&f)).cloned().collect();
        self.sel = keep.and_then(|n| self.entries.iter().position(|e| e.name == n)).unwrap_or(0);
    }

    fn selected(&self) -> Option<&Entry> {
        self.entries.get(self.sel)
    }

    fn path_of(&self, e: &Entry) -> PathBuf {
        self.cwd.join(&e.name)
    }

    /// Ce sur quoi agit une commande : les éléments marqués, sinon celui sous le curseur.
    fn targets(&self) -> Vec<PathBuf> {
        if self.picked.is_empty() {
            self.selected().map(|e| vec![self.path_of(e)]).unwrap_or_default()
        } else {
            self.picked.iter().cloned().collect()
        }
    }

    fn go(&mut self, dir: PathBuf, select: Option<&str>) {
        if std::fs::read_dir(&dir).is_err() {
            self.say(format!("Accès refusé : {}", dir.display()), true);
            return;
        }
        if dir != self.cwd {
            self.prev = Some(std::mem::replace(&mut self.cwd, dir));
            self.filter.clear();
            self.picked.clear();
        }
        self.load(select);
        self.top = 0;
    }

    fn enter(&mut self) {
        let Some(e) = self.selected().cloned() else { return };
        if e.dir {
            self.go(self.path_of(&e), None);
        } else {
            match open_default(&self.path_of(&e)) {
                Ok(()) => self.say(format!("Ouvert : {}", e.name), false),
                Err(err) => self.say(format!("Impossible d'ouvrir : {err}"), true),
            }
        }
    }

    fn up(&mut self) {
        if let Some(parent) = self.cwd.parent().map(Path::to_path_buf) {
            let name = self.cwd.file_name().map(|n| n.to_string_lossy().into_owned());
            self.go(parent, name.as_deref());
        }
    }

    fn say(&mut self, text: impl Into<String>, error: bool) {
        self.message = Some((text.into(), error));
    }

    fn reload_keep(&mut self) {
        let name = self.selected().map(|e| e.name.clone());
        self.load(name.as_deref());
    }
}

/// Taille lisible d'un fichier : 512 o, 3,4 Ko, 12 Mo, 1,5 Go.
fn size_text(b: u64) -> String {
    const K: f64 = 1024.0;
    let f = b as f64;
    let s = if f < K {
        format!("{b} o")
    } else if f < K * K {
        format!("{:.1} Ko", f / K)
    } else if f < K * K * K {
        format!("{:.1} Mo", f / K / K)
    } else {
        format!("{:.1} Go", f / K / K / K)
    };
    s.replace(".0 ", " ").replace('.', ",")
}

fn plural(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n > 1 { "s" } else { "" })
}

// ---------------------------------------------------------------- dessin

fn glyph(k: Kind) -> &'static str {
    match k {
        Kind::Dir => "▸",
        Kind::Code => "◆",
        Kind::Image => "◈",
        Kind::Archive => "▣",
        Kind::Exec => "▶",
        Kind::Doc => "≡",
        Kind::Other => "·",
    }
}

fn color(pal: &Palette, k: Kind) -> &str {
    match k {
        Kind::Dir => &pal.info,
        Kind::Code => &pal.ok,
        Kind::Image => &pal.accent,
        Kind::Archive => &pal.warn,
        Kind::Exec => &pal.bad,
        Kind::Doc | Kind::Other => &pal.text,
    }
}

struct Column<'a> {
    x: u16,
    w: usize,
    h: usize,
    entries: &'a [Entry],
    sel: Option<usize>,
    top: usize,
    picked: Option<(&'a Path, &'a BTreeSet<PathBuf>)>,
    cut: Option<&'a [PathBuf]>,
    sizes: bool,
}

fn draw_column(screen: &mut Screen, pal: &Palette, c: Column) -> io::Result<()> {
    for row in 0..c.h {
        let y = (row + 2) as u16;
        let i = c.top + row;
        let text = match c.entries.get(i) {
            Some(e) => {
                let k = kind_of(e);
                let path = c.picked.map(|(d, _)| d.join(&e.name));
                let picked = matches!((&path, c.picked), (Some(p), Some((_, set))) if set.contains(p));
                let cut = matches!((&path, c.cut), (Some(p), Some(list)) if list.contains(p));
                let mark = if picked { "●" } else { " " };
                let link = if e.link { " →" } else { "" };
                let right = if c.sizes && !e.dir { size_text(e.size) } else { String::new() };
                let room = c.w.saturating_sub(visible_width(&right) + 1);
                let label = fit(&format!("{mark}{} {}{link}", glyph(k), e.name), room);
                let label = format!("{label}{right} ");
                if Some(i) == c.sel {
                    highlight(&pal.selection, &bold(color(pal, k), &label), c.w)
                } else if cut {
                    fg(&pal.muted, &fit(&label, c.w))
                } else if picked {
                    bold(&pal.warn, &fit(&label, c.w))
                } else {
                    fg(color(pal, k), &fit(&label, c.w))
                }
            }
            None => " ".repeat(c.w),
        };
        screen.put(c.x, y, &text)?;
    }
    Ok(())
}

fn when(t: Option<SystemTime>) -> String {
    t.map(|t| chrono::DateTime::<chrono::Local>::from(t).format("%d/%m/%Y %H:%M").to_string()).unwrap_or_default()
}

const HELP: &[(&str, &str)] = &[
    ("h j k l  ← ↓ ↑ →", "se déplacer, entrer, remonter"),
    ("Entrée  o", "entrer / ouvrir avec l'application par défaut"),
    ("g G  PgPréc PgSuiv", "début, fin, page"),
    ("~  -", "dossier personnel, dossier précédent"),
    ("Espace  Ctrl+A", "marquer / tout marquer"),
    ("y  x  p", "copier, couper, coller ici"),
    ("r  a", "renommer, créer (finir par / = dossier)"),
    ("d  D", "corbeille, supprimer définitivement"),
    ("/", "filtrer (Entrée garde le filtre)"),
    ("s  S", "trier (nom, taille, date, type), inverser"),
    (".", "fichiers cachés"),
    ("m<lettre>  '<lettre>", "poser un signet, y aller"),
    ("e", "éditer dans le terminal ($EDITOR)"),
    (":", "lancer une commande ici"),
    ("R", "relire le dossier"),
    ("q", "quitter et aller dans ce dossier"),
    ("Échap", "annuler, puis quitter sans bouger"),
];

/// Lance une commande ou un éditeur hors du plein écran, puis revient.
fn run_outside(screen: &mut Screen, cwd: &Path, prog: &str, args: &[String], wait: bool) -> Result<(), String> {
    screen.suspend().map_err(|e| e.to_string())?;
    let status = std::process::Command::new(prog).args(args).current_dir(cwd).status();
    if wait {
        let mut out = io::stdout();
        let _ = write!(out, "\n\x1b[2m── Entrée pour revenir à aefm ──\x1b[0m");
        let _ = out.flush();
        let mut s = String::new();
        let _ = io::stdin().read_line(&mut s);
    }
    screen.resume().map_err(|e| e.to_string())?;
    match status {
        Ok(s) if s.success() || wait => Ok(()),
        Ok(s) => Err(format!("{prog} : code {}", s.code().unwrap_or(-1))),
        Err(e) => Err(format!("impossible de lancer {prog} : {e}")),
    }
}

fn shell_command(cmd: &str) -> (String, Vec<String>) {
    if cfg!(windows) {
        ("cmd".into(), vec!["/C".into(), cmd.into()])
    } else {
        (std::env::var("SHELL").unwrap_or_else(|_| "sh".into()), vec!["-c".into(), cmd.into()])
    }
}

fn editor() -> (String, Vec<String>) {
    let e = std::env::var("VISUAL")
        .or_else(|_| std::env::var("EDITOR"))
        .unwrap_or_else(|_| if cfg!(windows) { "notepad".into() } else { "nano".into() });
    let mut parts = e.split_whitespace().map(str::to_string);
    (parts.next().unwrap_or_else(|| "nano".into()), parts.collect())
}

fn run(start: PathBuf) -> io::Result<Option<PathBuf>> {
    let pal = Palette::current();
    let images = aether_cli::fetch::terminal_has_images();
    let mut st = State::new(start);
    let mut screen = Screen::enter()?;
    screen.clear()?;
    let mut shown_image: Option<PathBuf> = None;
    let mut last_size = (0, 0);
    loop {
        let (cols, rows) = aether_cli::tui::size();
        if (cols, rows) != last_size {
            last_size = (cols, rows);
            shown_image = None;
            screen.clear()?;
        }
        let h = rows.saturating_sub(4).max(1);
        if st.sel >= st.entries.len() {
            st.sel = st.entries.len().saturating_sub(1);
        }
        if st.sel < st.top {
            st.top = st.sel;
        } else if st.sel >= st.top + h {
            st.top = st.sel + 1 - h;
        }
        let w1 = (cols / 6).max(12);
        let w2 = (cols * 2 / 5).max(24);
        let w3 = cols.saturating_sub(w1 + w2 + 3);
        let x2 = (w1 + 1) as u16;
        let x3 = (w1 + w2 + 2) as u16;

        screen.begin()?;
        // Ligne du haut : chemin, filtre, marqués, presse-papiers.
        let mut top = bold(&pal.accent, &tilde(&st.cwd.to_string_lossy()));
        if !st.filter.is_empty() || st.mode == Mode::Filter {
            top.push_str(&fg(&pal.warn, &format!("  /{}", st.filter)));
        }
        let mut right = Vec::new();
        if !st.picked.is_empty() {
            right.push(fg(&pal.warn, &format!("● {}", plural(st.picked.len(), "marqué"))));
        }
        if let Some((op, items)) = &st.clip {
            right.push(fg(&pal.muted, &format!("{} {}", if *op == ClipOp::Copy { "⧉" } else { "✂" }, plural(items.len(), if *op == ClipOp::Copy { "copié" } else { "coupé" }))));
        }
        let right = right.join("  ");
        // Chemin trop long : il est coupé, les compteurs restent visibles.
        let room = cols.saturating_sub(visible_width(&right) + 3);
        if visible_width(&top) > room {
            top = fit(&top, room);
        }
        let gap = cols.saturating_sub(visible_width(&top) + visible_width(&right) + 1);
        screen.line(0, 0, &format!("{top}{}{right}", " ".repeat(gap)))?;
        screen.line(0, 1, "")?;

        // Colonne 1 : le dossier parent.
        let (parent_entries, parent_sel) = match st.cwd.parent() {
            Some(p) => {
                let mut entries = list(p, st.hidden);
                sort_entries(&mut entries, st.sort, st.reverse);
                let name = st.cwd.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let sel = entries.iter().position(|e| e.name == name);
                (entries, sel)
            }
            None => (Vec::new(), None),
        };
        let ptop = parent_sel.map(|s| s.saturating_sub(h / 2)).unwrap_or(0);
        let cut = st.clip.as_ref().filter(|(op, _)| *op == ClipOp::Cut).map(|(_, v)| v.as_slice());
        draw_column(&mut screen, &pal, Column { x: 0, w: w1, h, entries: &parent_entries, sel: parent_sel, top: ptop, picked: None, cut: None, sizes: false })?;
        draw_column(
            &mut screen,
            &pal,
            Column { x: x2, w: w2, h, entries: &st.entries, sel: Some(st.sel), top: st.top, picked: Some((&st.cwd, &st.picked)), cut, sizes: w2 >= 36 },
        )?;
        for row in 0..h {
            let y = (row + 2) as u16;
            screen.put(w1 as u16, y, &fg(&pal.muted, "│"))?;
            screen.put((w1 + w2 + 1) as u16, y, &fg(&pal.muted, "│"))?;
        }

        // Colonne 3 : aperçu (image, contenu du dossier, début du fichier).
        let sel = st.selected().cloned();
        let image = sel
            .as_ref()
            .filter(|e| images && !e.dir && e.size < 12 * 1024 * 1024 && is_previewable_image(&e.name) && w3 >= 10)
            .map(|e| st.path_of(e));
        if image.is_none() {
            shown_image = None;
            let preview: Vec<String> = match &sel {
                Some(e) if e.dir => {
                    let mut inner = list(&st.path_of(e), st.hidden);
                    sort_entries(&mut inner, st.sort, st.reverse);
                    if inner.is_empty() {
                        vec![fg(&pal.muted, "(dossier vide)")]
                    } else {
                        inner.iter().map(|c| fg(color(&pal, kind_of(c)), &format!("{} {}", glyph(kind_of(c)), c.name))).collect()
                    }
                }
                Some(e) => match head(&st.path_of(e), h) {
                    Some(lines) => {
                        let n = lines.len().to_string().len();
                        lines.iter().enumerate().map(|(i, l)| format!("{} {l}", fg(&pal.muted, &format!("{:>n$}", i + 1)))).collect()
                    }
                    None => vec![
                        fg(&pal.muted, "fichier binaire"),
                        String::new(),
                        format!("{}  {}", fg(&pal.muted, "taille  "), size_text(e.size)),
                        format!("{}  {}", fg(&pal.muted, "modifié "), when(e.modified)),
                    ],
                },
                None => vec![fg(&pal.muted, if st.filter.is_empty() { "(dossier vide)" } else { "(aucun résultat pour ce filtre)" })],
            };
            for row in 0..h {
                let text = preview.get(row).map(String::as_str).unwrap_or("");
                screen.put(x3, (row + 2) as u16, &fit(text, w3))?;
            }
        } else if shown_image != image {
            // L'image n'est envoyée qu'une fois : la redessiner à chaque touche la ferait clignoter.
            let path = image.clone().unwrap();
            for row in 0..h {
                screen.put(x3, (row + 2) as u16, &" ".repeat(w3))?;
            }
            if let Ok(bytes) = std::fs::read(&path) {
                screen.put(x3, 2, &aether_cli::fetch::image_sequence(&bytes, w3, h))?;
            }
            shown_image = image;
        }

        // Barre d'état : mode, nom, détails, tri, position.
        let (badge, badge_bg) = match &st.mode {
            Mode::Normal | Mode::Help => (" NOR ", &pal.accent),
            Mode::Filter => (" FILTRE ", &pal.warn),
            Mode::Input { ask: Ask::Rename, .. } => (" RENOMMER ", &pal.warn),
            Mode::Input { ask: Ask::Create, .. } => (" CRÉER ", &pal.ok),
            Mode::Input { ask: Ask::Command, .. } => (" COMMANDE ", &pal.info),
            Mode::Confirm { .. } => (" CONFIRMER ", &pal.bad),
            Mode::SetMark | Mode::GotoMark => (" SIGNET ", &pal.info),
        };
        let details = sel
            .as_ref()
            .map(|e| {
                let p = perms(&st.path_of(e));
                let size = if e.dir { String::new() } else { size_text(e.size) };
                [p, size, when(e.modified)].into_iter().filter(|s| !s.is_empty()).collect::<Vec<_>>().join("  ")
            })
            .unwrap_or_default();
        let pos = format!(" {}/{} ", if st.entries.is_empty() { 0 } else { st.sel + 1 }, st.entries.len());
        let sort = format!("tri : {}{}", st.sort.label(), if st.reverse { " ↑" } else { "" });
        let left = format!("{} {}", on(badge_bg, &pal.on_accent, badge), sel.as_ref().map(|e| e.name.as_str()).unwrap_or(""));
        let right = format!("{}  {}  {}", fg(&pal.muted, &details), fg(&pal.muted, &sort), on(&pal.selection, &pal.text, &pos));
        let gap = cols.saturating_sub(visible_width(&left) + visible_width(&right) + 1);
        screen.line(0, (rows - 2) as u16, &fit(&format!("{left}{}{right}", " ".repeat(gap)), cols.saturating_sub(1)))?;

        // Dernière ligne : saisie en cours, question, message ou aide.
        let mut cursor: Option<u16> = None;
        let last = match &st.mode {
            Mode::Input { ask, text, cursor: c } => {
                let label = match ask {
                    Ask::Rename => "Nouveau nom : ",
                    Ask::Create => "Créer (finir par / pour un dossier) : ",
                    Ask::Command => ": ",
                };
                let before: String = text.chars().take(*c).collect();
                cursor = Some((visible_width(label) + visible_width(&before)) as u16);
                format!("{}{text}", fg(&pal.muted, label))
            }
            Mode::Filter => {
                cursor = Some((1 + visible_width(&st.filter)) as u16);
                format!("/{}", st.filter)
            }
            Mode::Confirm { forever, items } => {
                let what = if items.len() == 1 {
                    format!("« {} »", items[0].file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default())
                } else {
                    plural(items.len(), "élément")
                };
                if *forever {
                    bold(&pal.bad, &format!("Supprimer DÉFINITIVEMENT {what} ? o pour confirmer, autre touche pour annuler"))
                } else {
                    fg(&pal.warn, &format!("Mettre {what} à la corbeille ? o / n"))
                }
            }
            Mode::SetMark => fg(&pal.info, "Signet : tapez une lettre pour marquer ce dossier"),
            Mode::GotoMark => {
                let known: String = st.marks.keys().collect();
                fg(&pal.info, &format!("Aller au signet : {}", if known.is_empty() { "(aucun, m<lettre> pour en poser)".into() } else { known }))
            }
            _ => match st.message.take() {
                Some((m, true)) => fg(&pal.bad, &m),
                Some((m, false)) => fg(&pal.ok, &m),
                None => fg(&pal.muted, "? toutes les touches · y x p copier couper coller · r a d renommer créer corbeille · / filtrer · q aller ici"),
            },
        };
        screen.line(0, (rows - 1) as u16, &fit(&last, cols.saturating_sub(1)))?;

        if st.mode == Mode::Help {
            let bw = 64.min(cols.saturating_sub(4));
            let bh = (HELP.len() + 4).min(rows.saturating_sub(2));
            let bx = ((cols - bw) / 2) as u16;
            let by = ((rows - bh) / 2) as u16;
            let line = |s: &str| format!("{}{}{}", fg(&pal.accent, "│ "), fit(s, bw.saturating_sub(4)), fg(&pal.accent, " │"));
            screen.put(bx, by, &fg(&pal.accent, &format!("╭{}╮", "─".repeat(bw - 2))))?;
            screen.put(bx, by + 1, &line(&bold(&pal.accent, "aefm · touches")))?;
            for (i, (k, d)) in HELP.iter().enumerate().take(bh.saturating_sub(4)) {
                screen.put(bx, by + 2 + i as u16, &line(&format!("{}{d}", bold(&pal.text, &fit(k, 24)))))?;
            }
            screen.put(bx, by + bh as u16 - 2, &line(&fg(&pal.muted, "une touche pour fermer")))?;
            screen.put(bx, by + bh as u16 - 1, &fg(&pal.accent, &format!("╰{}╯", "─".repeat(bw - 2))))?;
            shown_image = None;
        }
        if let Some(x) = cursor {
            screen.show_cursor_at(x, (rows - 1) as u16)?;
        }
        screen.end()?;

        let Event::Key(KeyEvent { code, modifiers, kind, .. }) = event::read()? else { continue };
        if kind == KeyEventKind::Release {
            continue;
        }
        let ctrl = modifiers.contains(KeyModifiers::CONTROL);
        if ctrl && code == KeyCode::Char('c') {
            return Ok(None);
        }

        match std::mem::replace(&mut st.mode, Mode::Normal) {
            Mode::Help => {}
            Mode::SetMark => {
                if let KeyCode::Char(c) = code {
                    st.marks.insert(c, st.cwd.clone());
                    match save_marks(&marks_file(), &st.marks) {
                        Ok(()) => st.say(format!("Signet « {c} » → {}", tilde(&st.cwd.to_string_lossy())), false),
                        Err(e) => st.say(format!("Signet non enregistré : {e}"), true),
                    }
                }
            }
            Mode::GotoMark => {
                if let KeyCode::Char(c) = code {
                    match st.marks.get(&c).cloned() {
                        Some(p) => st.go(p, None),
                        None => st.say(format!("Pas de signet « {c} »"), true),
                    }
                }
            }
            Mode::Confirm { forever, items } => {
                if matches!(code, KeyCode::Char('o' | 'O' | 'y' | 'Y')) {
                    let r = if forever { delete_forever(&items) } else { to_trash(&items) };
                    match r {
                        Ok(n) => st.say(format!("{} {}", plural(n, "élément"), if forever { "supprimé(s)" } else { "mis à la corbeille" }), false),
                        Err(e) => st.say(e, true),
                    }
                    st.picked.clear();
                    st.reload_keep();
                } else {
                    st.say("Annulé", false);
                }
            }
            Mode::Filter => match code {
                KeyCode::Esc => {
                    st.filter.clear();
                    st.apply_filter(None);
                }
                KeyCode::Enter => {}
                KeyCode::Down => {
                    st.sel += 1;
                    st.mode = Mode::Filter;
                }
                KeyCode::Up => {
                    st.sel = st.sel.saturating_sub(1);
                    st.mode = Mode::Filter;
                }
                KeyCode::Backspace => {
                    st.filter.pop();
                    st.apply_filter(None);
                    st.mode = Mode::Filter;
                }
                KeyCode::Char(c) if !ctrl => {
                    st.filter.push(c);
                    st.apply_filter(None);
                    st.sel = 0;
                    st.mode = Mode::Filter;
                }
                _ => st.mode = Mode::Filter,
            },
            Mode::Input { ask, mut text, mut cursor } => {
                let len = text.chars().count();
                let byte = |t: &str, i: usize| t.char_indices().nth(i).map(|(b, _)| b).unwrap_or(t.len());
                match code {
                    KeyCode::Esc => continue,
                    KeyCode::Enter => {
                        match ask {
                            Ask::Rename => {
                                if let Some(e) = st.selected().cloned() {
                                    match rename(&st.cwd, &e.name, &text) {
                                        Ok(()) => {
                                            st.load(Some(text.trim()));
                                            st.say("Renommé", false);
                                        }
                                        Err(err) => st.say(err, true),
                                    }
                                }
                            }
                            Ask::Create => match create(&st.cwd, &text) {
                                Ok(p) => {
                                    let first = p.strip_prefix(&st.cwd).ok().and_then(|r| r.components().next()).map(|c| c.as_os_str().to_string_lossy().into_owned());
                                    st.load(first.as_deref());
                                    st.say(format!("Créé : {}", text.trim()), false);
                                }
                                Err(err) => st.say(err, true),
                            },
                            Ask::Command => {
                                if !text.trim().is_empty() {
                                    let (prog, args) = shell_command(&text);
                                    if let Err(e) = run_outside(&mut screen, &st.cwd, &prog, &args, true) {
                                        st.say(e, true);
                                    }
                                    shown_image = None;
                                    st.reload_keep();
                                }
                            }
                        }
                        continue;
                    }
                    KeyCode::Left => cursor = cursor.saturating_sub(1),
                    KeyCode::Right => cursor = (cursor + 1).min(len),
                    KeyCode::Home => cursor = 0,
                    KeyCode::End => cursor = len,
                    KeyCode::Backspace if cursor > 0 => {
                        let b = byte(&text, cursor - 1);
                        text.remove(b);
                        cursor -= 1;
                    }
                    KeyCode::Delete if cursor < len => {
                        let b = byte(&text, cursor);
                        text.remove(b);
                    }
                    KeyCode::Char(c) if !ctrl => {
                        let b = byte(&text, cursor);
                        text.insert(b, c);
                        cursor += 1;
                    }
                    _ => {}
                }
                st.mode = Mode::Input { ask, text, cursor };
            }
            Mode::Normal => match code {
                KeyCode::Char('q') => return Ok(Some(st.cwd)),
                KeyCode::Esc => {
                    if !st.picked.is_empty() {
                        st.picked.clear();
                    } else if !st.filter.is_empty() {
                        st.filter.clear();
                        st.apply_filter(None);
                    } else if st.clip.is_some() {
                        st.clip = None;
                        st.say("Presse-papiers vidé", false);
                    } else {
                        return Ok(None);
                    }
                }
                KeyCode::Char('?') => st.mode = Mode::Help,
                KeyCode::Char('j') | KeyCode::Down => st.sel += 1,
                KeyCode::Char('k') | KeyCode::Up => st.sel = st.sel.saturating_sub(1),
                KeyCode::Char('h') | KeyCode::Left | KeyCode::Backspace => st.up(),
                KeyCode::Char('l') | KeyCode::Right | KeyCode::Enter => st.enter(),
                KeyCode::Char('o') => {
                    if let Some(e) = st.selected().cloned() {
                        match open_default(&st.path_of(&e)) {
                            Ok(()) => st.say(format!("Ouvert : {}", e.name), false),
                            Err(err) => st.say(format!("Impossible d'ouvrir : {err}"), true),
                        }
                    }
                }
                KeyCode::Char('g') | KeyCode::Home => st.sel = 0,
                KeyCode::Char('G') | KeyCode::End => st.sel = st.entries.len().saturating_sub(1),
                KeyCode::PageDown => st.sel += h,
                KeyCode::PageUp => st.sel = st.sel.saturating_sub(h),
                KeyCode::Char('.') => {
                    st.hidden = !st.hidden;
                    st.reload_keep();
                    st.say(if st.hidden { "Fichiers cachés affichés" } else { "Fichiers cachés masqués" }, false);
                }
                KeyCode::Char('~') => {
                    if let Some(hm) = home() {
                        st.go(PathBuf::from(hm), None);
                    }
                }
                KeyCode::Char('-') => {
                    if let Some(p) = st.prev.clone() {
                        let name = st.cwd.file_name().map(|n| n.to_string_lossy().into_owned());
                        st.go(p, name.as_deref());
                    }
                }
                KeyCode::Char(' ') => {
                    if let Some(e) = st.selected().cloned() {
                        let p = st.path_of(&e);
                        if !st.picked.remove(&p) {
                            st.picked.insert(p);
                        }
                        st.sel += 1;
                    }
                }
                KeyCode::Char('a') if ctrl => {
                    if st.picked.len() == st.entries.len() {
                        st.picked.clear();
                    } else {
                        st.picked = st.entries.iter().map(|e| st.cwd.join(&e.name)).collect();
                    }
                }
                KeyCode::Char('y') | KeyCode::Char('x') => {
                    let items = st.targets();
                    if !items.is_empty() {
                        let op = if code == KeyCode::Char('y') { ClipOp::Copy } else { ClipOp::Cut };
                        st.say(format!("{} — p pour coller", plural(items.len(), if op == ClipOp::Copy { "élément copié" } else { "élément coupé" })), false);
                        st.clip = Some((op, items));
                        st.picked.clear();
                    }
                }
                KeyCode::Char('p') => match st.clip.clone() {
                    Some((op, items)) => {
                        match paste(op, &items, &st.cwd) {
                            Ok(n) => st.say(format!("{} collé(s) ici", plural(n, "élément")), false),
                            Err(e) => st.say(e, true),
                        }
                        if op == ClipOp::Cut {
                            st.clip = None;
                        }
                        let first = items.first().and_then(|p| p.file_name()).map(|n| n.to_string_lossy().into_owned());
                        st.load(first.as_deref());
                    }
                    None => st.say("Rien à coller (y copie, x coupe)", true),
                },
                KeyCode::Char('r') => {
                    if let Some(e) = st.selected() {
                        let text = e.name.clone();
                        // Curseur avant l'extension : on renomme le plus souvent le nom.
                        let cursor = if e.dir { text.chars().count() } else { text.rfind('.').filter(|&i| i > 0).map(|i| text[..i].chars().count()).unwrap_or(text.chars().count()) };
                        st.mode = Mode::Input { ask: Ask::Rename, text, cursor };
                    }
                }
                KeyCode::Char('a') => st.mode = Mode::Input { ask: Ask::Create, text: String::new(), cursor: 0 },
                KeyCode::Char(':') | KeyCode::Char('!') => st.mode = Mode::Input { ask: Ask::Command, text: String::new(), cursor: 0 },
                KeyCode::Char('d') | KeyCode::Delete => {
                    let items = st.targets();
                    if !items.is_empty() {
                        st.mode = Mode::Confirm { forever: false, items };
                    }
                }
                KeyCode::Char('D') => {
                    let items = st.targets();
                    if !items.is_empty() {
                        st.mode = Mode::Confirm { forever: true, items };
                    }
                }
                KeyCode::Char('/') => st.mode = Mode::Filter,
                KeyCode::Char('s') => {
                    st.sort = st.sort.next();
                    st.reload_keep();
                }
                KeyCode::Char('S') => {
                    st.reverse = !st.reverse;
                    st.reload_keep();
                }
                KeyCode::Char('m') => st.mode = Mode::SetMark,
                KeyCode::Char('\'') | KeyCode::Char('`') => st.mode = Mode::GotoMark,
                KeyCode::Char('e') => {
                    if let Some(e) = st.selected().cloned().filter(|e| !e.dir) {
                        let (prog, mut args) = editor();
                        args.push(st.path_of(&e).to_string_lossy().into_owned());
                        if let Err(err) = run_outside(&mut screen, &st.cwd, &prog, &args, false) {
                            st.say(err, true);
                        }
                        shown_image = None;
                        st.reload_keep();
                    }
                }
                KeyCode::Char('R') => {
                    shown_image = None;
                    st.reload_keep();
                    screen.clear()?;
                }
                _ => {}
            },
        }
    }
}

fn main() -> ExitCode {
    let start = match std::env::args().nth(1) {
        Some(a) if a == "--version" || a == "-V" => {
            println!("aefm {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Some(a) if a == "--help" || a == "-h" => {
            println!("usage : aefm [dossier]\n\nGestionnaire de fichiers au clavier. ? dans aefm affiche toutes les touches.\nq quitte et le shell va dans le dossier affiché ; Échap quitte sans bouger.");
            for (k, d) in HELP {
                println!("  {k:<24}{d}");
            }
            return ExitCode::SUCCESS;
        }
        Some(a) => PathBuf::from(a),
        None => std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
    };
    let start = std::fs::canonicalize(&start).map(strip_verbatim).unwrap_or(start);
    match run(start) {
        Ok(Some(dir)) => {
            let _ = write!(io::stdout(), "{}", dir.to_string_lossy());
            ExitCode::SUCCESS
        }
        Ok(None) => ExitCode::from(1),
        Err(e) => {
            eprintln!("aefm : {e}");
            ExitCode::from(1)
        }
    }
}

/// `\\?\C:\dossier` (canonicalize sous Windows) → `C:\dossier`.
fn strip_verbatim(p: PathBuf) -> PathBuf {
    let s = p.to_string_lossy();
    match s.strip_prefix(r"\\?\") {
        Some(rest) if !rest.starts_with("UNC") => PathBuf::from(rest),
        _ => p,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(dir: &Path) -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
        v.sort();
        v
    }

    #[test]
    fn unique_names() {
        let d = tempfile::tempdir().unwrap();
        assert_eq!(unique_target(d.path(), "a.txt"), d.path().join("a.txt"));
        std::fs::write(d.path().join("a.txt"), "").unwrap();
        std::fs::write(d.path().join("a (2).txt"), "").unwrap();
        assert_eq!(unique_target(d.path(), "a.txt"), d.path().join("a (3).txt"));
        std::fs::create_dir(d.path().join(".git")).unwrap();
        assert_eq!(unique_target(d.path(), ".git"), d.path().join(".git (2)"));
    }

    #[test]
    fn copy_cut_paste() {
        let d = tempfile::tempdir().unwrap();
        let src = d.path().join("src");
        let dst = d.path().join("dst");
        std::fs::create_dir_all(src.join("sous")).unwrap();
        std::fs::create_dir(&dst).unwrap();
        std::fs::write(src.join("sous/f.txt"), "bonjour").unwrap();
        std::fs::write(src.join("g.txt"), "x").unwrap();

        assert_eq!(paste(ClipOp::Copy, std::slice::from_ref(&src), &dst), Ok(1));
        assert_eq!(std::fs::read_to_string(dst.join("src/sous/f.txt")).unwrap(), "bonjour");
        // Deuxième copie : pas d'écrasement.
        assert_eq!(paste(ClipOp::Copy, &[src.join("g.txt")], &src), Ok(1));
        assert_eq!(names(&src), ["g (2).txt", "g.txt", "sous"]);
        // Un dossier dans lui-même : refusé.
        assert!(paste(ClipOp::Copy, std::slice::from_ref(&src), &src.join("sous")).is_err());
        // Couper.
        assert_eq!(paste(ClipOp::Cut, &[src.join("g.txt")], &dst), Ok(1));
        assert!(!src.join("g.txt").exists());
        assert!(dst.join("g.txt").exists());
        // Couper-coller au même endroit : rien.
        assert_eq!(paste(ClipOp::Cut, &[dst.join("g.txt")], &dst), Ok(0));
    }

    #[test]
    fn create_rename_delete() {
        let d = tempfile::tempdir().unwrap();
        assert!(create(d.path(), "notes/").unwrap().is_dir());
        assert!(create(d.path(), "notes/2026/plan.md").unwrap().is_file());
        assert!(create(d.path(), "notes/").is_err());
        assert!(create(d.path(), "../dehors").is_err());
        rename(d.path(), "notes", "Notes").unwrap();
        assert!(names(d.path()).contains(&"Notes".to_string()));
        std::fs::write(d.path().join("x"), "").unwrap();
        assert!(rename(d.path(), "x", "Notes").is_err());
        assert!(rename(d.path(), "x", "a/b").is_err());
        assert_eq!(delete_forever(&[d.path().join("Notes"), d.path().join("x")]), Ok(2));
        assert!(names(d.path()).is_empty());
    }

    #[test]
    fn sorting_and_kinds() {
        let e = |name: &str, dir: bool, size: u64| Entry { name: name.into(), dir, size, modified: None, link: false };
        let mut v = vec![e("b.rs", false, 10), e("A.png", false, 300), e("zeta", true, 0), e("c.md", false, 50)];
        sort_entries(&mut v, Sort::Name, false);
        assert_eq!(v.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["zeta", "A.png", "b.rs", "c.md"]);
        sort_entries(&mut v, Sort::Size, false);
        assert_eq!(v.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["zeta", "A.png", "c.md", "b.rs"]);
        sort_entries(&mut v, Sort::Ext, false);
        assert_eq!(v.iter().map(|e| e.name.as_str()).collect::<Vec<_>>(), ["zeta", "c.md", "A.png", "b.rs"]);
        assert_eq!(kind_of(&v[0]), Kind::Dir);
        assert_eq!(kind_of(&e("x.PNG", false, 0)), Kind::Image);
        assert_eq!(ext(".bashrc"), "");
    }

    #[test]
    fn sizes() {
        assert_eq!(size_text(512), "512 o");
        assert_eq!(size_text(3 * 1024 + 400), "3,4 Ko");
        assert_eq!(size_text(12 * 1024 * 1024), "12 Mo");
    }

    #[test]
    fn marks_round_trip() {
        let d = tempfile::tempdir().unwrap();
        let f = d.path().join("data/marks.tsv");
        let mut m = BTreeMap::new();
        m.insert('p', PathBuf::from("/home/moi/projets"));
        m.insert('é', PathBuf::from("C:\\Users\\moi\\Été"));
        save_marks(&f, &m).unwrap();
        assert_eq!(load_marks(&f), m);
    }
}
