//! `aedisk` : ce qui prend de la place sur le disque (façon ncdu).
//!
//! Le dossier est parcouru en arrière-plan, puis on navigue dans
//! l'arborescence triée par taille : Entrée ou → entre dans un dossier,
//! ← ou Retour arrière remonte, `d` met à la corbeille (confirmation),
//! `o` ouvre, `r` recompte, `s` change le tri, `?` l'aide.
//!
//! `aedisk --list [dossier] [N]` affiche les N plus gros éléments, sans interface.

use aether_cli::tui::{bold, fg, highlight, Palette, Screen};
use aether_cli::widgets::{self, draw_box, header, help_lines, keys_bar, key_within, size_text, spinner, List};
use aether_cli::{bar, fit};
use crossterm::event::KeyCode;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

#[derive(Debug, Clone)]
struct Node {
    name: String,
    size: u64,
    /// Nombre de fichiers contenus (1 pour un fichier).
    files: u64,
    dir: bool,
    /// Dossier illisible (droits) : sa taille est incomplète.
    denied: bool,
    children: Vec<Node>,
}

#[derive(Default)]
struct Progress {
    files: AtomicU64,
    bytes: AtomicU64,
    stop: AtomicBool,
}

fn scan(path: &Path, name: String, prog: &Progress) -> Node {
    let meta = std::fs::symlink_metadata(path);
    let Ok(meta) = meta else {
        return Node { name, size: 0, files: 0, dir: false, denied: true, children: vec![] };
    };
    if !meta.is_dir() {
        prog.files.fetch_add(1, Ordering::Relaxed);
        prog.bytes.fetch_add(meta.len(), Ordering::Relaxed);
        return Node { name, size: meta.len(), files: 1, dir: false, denied: false, children: vec![] };
    }
    let mut node = Node { name, size: 0, files: 0, dir: true, denied: false, children: vec![] };
    match std::fs::read_dir(path) {
        Ok(rd) => {
            for e in rd.flatten() {
                if prog.stop.load(Ordering::Relaxed) {
                    break;
                }
                let child = scan(&e.path(), e.file_name().to_string_lossy().into_owned(), prog);
                node.size += child.size;
                node.files += child.files;
                node.denied |= child.denied && child.dir;
                node.children.push(child);
            }
        }
        Err(_) => node.denied = true,
    }
    sort(&mut node.children, Sort::Size);
    node
}

#[derive(Clone, Copy, PartialEq)]
enum Sort {
    Size,
    Name,
    Files,
}

impl Sort {
    fn next(self) -> Self {
        match self {
            Sort::Size => Sort::Name,
            Sort::Name => Sort::Files,
            Sort::Files => Sort::Size,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Sort::Size => "taille",
            Sort::Name => "nom",
            Sort::Files => "nombre de fichiers",
        }
    }
}

fn sort(list: &mut [Node], by: Sort) {
    match by {
        Sort::Size => list.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.name.cmp(&b.name))),
        Sort::Name => list.sort_by(|a, b| b.dir.cmp(&a.dir).then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))),
        Sort::Files => list.sort_by(|a, b| b.files.cmp(&a.files).then_with(|| b.size.cmp(&a.size))),
    }
}

fn node_at<'a>(root: &'a Node, path: &[usize]) -> &'a Node {
    path.iter().fold(root, |n, &i| &n.children[i])
}

fn node_at_mut<'a>(root: &'a mut Node, path: &[usize]) -> &'a mut Node {
    path.iter().fold(root, |n, &i| &mut n.children[i])
}

/// Retire l'enfant `idx` du dossier `path` et met à jour les tailles au-dessus.
fn remove_child(root: &mut Node, path: &[usize], idx: usize) -> Node {
    let removed = node_at_mut(root, path).children.remove(idx);
    for depth in 0..=path.len() {
        let n = node_at_mut(root, &path[..depth]);
        n.size = n.size.saturating_sub(removed.size);
        n.files = n.files.saturating_sub(removed.files);
    }
    removed
}

/// Remplace le dossier `path` par un nouveau comptage, en corrigeant les totaux au-dessus.
fn replace_node(root: &mut Node, path: &[usize], fresh: Node) {
    let old = node_at(root, path);
    let (ds, df) = (fresh.size as i128 - old.size as i128, fresh.files as i128 - old.files as i128);
    for depth in 0..path.len() {
        let n = node_at_mut(root, &path[..depth]);
        n.size = (n.size as i128 + ds).max(0) as u64;
        n.files = (n.files as i128 + df).max(0) as u64;
    }
    let name = node_at(root, path).name.clone();
    *node_at_mut(root, path) = Node { name, ..fresh };
}

fn full_path(base: &Path, root: &Node, path: &[usize]) -> PathBuf {
    let mut p = base.to_path_buf();
    let mut n = root;
    for &i in path {
        n = &n.children[i];
        p.push(&n.name);
    }
    p
}

/// Parcours en arrière-plan avec affichage de la progression ; None si annulé.
fn scan_with_progress(screen: &mut Screen, pal: &Palette, dir: &Path) -> std::io::Result<Option<Node>> {
    let prog = Arc::new(Progress::default());
    let p2 = prog.clone();
    let d2 = dir.to_path_buf();
    let name = dir.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| dir.display().to_string());
    let handle = std::thread::spawn(move || scan(&d2, name, &p2));
    let mut tick = 0;
    while !handle.is_finished() {
        let (cols, rows) = aether_cli::tui::size();
        screen.begin()?;
        screen.clear()?;
        let msg = format!(
            "{} Analyse de {}",
            fg(&pal.accent, &spinner(tick).to_string()),
            bold(&pal.text, &dir.display().to_string())
        );
        let stats = fg(&pal.muted, &format!("{} fichiers · {}", prog.files.load(Ordering::Relaxed), size_text(prog.bytes.load(Ordering::Relaxed))));
        let y = (rows / 2) as u16;
        screen.line(2, y.saturating_sub(1), &fit(&msg, cols.saturating_sub(4)))?;
        screen.line(4, y, &stats)?;
        screen.line(4, y + 2, &fg(&pal.muted, "Échap pour annuler"))?;
        screen.end()?;
        tick += 1;
        if let Some(k) = key_within(Duration::from_millis(80))? {
            if matches!(k.code, KeyCode::Esc | KeyCode::Char('q')) || widgets::is_ctrl_c(&k) {
                prog.stop.store(true, Ordering::Relaxed);
                let _ = handle.join();
                return Ok(None);
            }
        }
    }
    Ok(handle.join().ok())
}

const HELP: &[(&str, &str)] = &[
    ("↑ ↓ j k", "choisir"),
    ("Entrée → l", "entrer dans le dossier"),
    ("← h Retour", "remonter"),
    ("d", "mettre à la corbeille (confirmation)"),
    ("D", "supprimer définitivement (confirmation)"),
    ("o", "ouvrir avec l'application par défaut"),
    ("c", "copier le chemin"),
    ("r", "recompter le dossier"),
    ("s", "changer le tri (taille, nom, fichiers)"),
    ("q Échap", "quitter (affiche le dossier courant)"),
];

enum Confirm {
    Trash(usize),
    Delete(usize),
}

fn run(base: PathBuf) -> std::io::Result<Option<PathBuf>> {
    let pal = Palette::current();
    let mut screen = Screen::enter()?;
    let Some(mut root) = scan_with_progress(&mut screen, &pal, &base)? else { return Ok(None) };
    let mut path: Vec<usize> = Vec::new();
    let mut stack: Vec<List> = Vec::new();
    let mut list = List::default();
    let mut by = Sort::Size;
    let mut confirm: Option<Confirm> = None;
    let mut message = String::new();
    let mut help = false;
    screen.clear()?;
    loop {
        let (cols, rows) = aether_cli::tui::size();
        let h = rows.saturating_sub(4).max(1);
        let here = node_at(&root, &path);
        let n = here.children.len();
        list.clamp(n, h);
        let parent_size = here.size.max(1);
        let cur = full_path(&base, &root, &path);
        screen.begin()?;
        let right = format!("{} · {} fichiers · tri : {}", size_text(here.size), here.files, by.label());
        screen.line(0, 0, &header(&pal, "aedisk", &bold(&pal.text, &cur.display().to_string()), &right, cols))?;
        let bar_w = 12usize;
        for row in 0..h {
            let y = (row + 1) as u16;
            let Some(c) = here.children.get(list.top + row) else {
                screen.line(0, y, if row == 0 && n == 0 { "  (dossier vide)" } else { "" })?;
                continue;
            };
            let ratio = c.size as f64 / parent_size as f64;
            let pct = format!("{:>5.1} %", ratio * 100.0).replace('.', ",");
            let name = if c.dir { bold(&pal.accent, &format!("{}/", c.name)) } else { fg(&pal.text, &c.name) };
            let extra = match (c.dir, c.denied) {
                (true, true) => fg(&pal.warn, &format!("  {} fichiers · accès refusé en partie", c.files)),
                (true, false) => fg(&pal.muted, &format!("  {} fichiers", c.files)),
                _ => String::new(),
            };
            let line = format!(
                "{:>10}  {}  {}  {}{}",
                size_text(c.size),
                bar(ratio, bar_w, &pal.accent, &pal.warn, &pal.bad, &pal.selection),
                fg(&pal.muted, &pct),
                name,
                extra
            );
            if list.top + row == list.sel {
                screen.line(0, y, &highlight(&pal.selection, &format!("{}{}", bold(&pal.accent, "▌"), fit(&line, cols.saturating_sub(2))), cols.saturating_sub(1)))?;
            } else {
                screen.line(0, y, &format!(" {}", fit(&line, cols.saturating_sub(2))))?;
            }
        }
        let foot = match &confirm {
            Some(Confirm::Trash(i)) => bold(&pal.warn, &format!("Mettre « {} » à la corbeille ? o / n", here.children[*i].name)),
            Some(Confirm::Delete(i)) => bold(&pal.bad, &format!("Supprimer DÉFINITIVEMENT « {} » ({}) ? o / n", here.children[*i].name, size_text(here.children[*i].size))),
            None if !message.is_empty() => fg(&pal.warn, &message),
            None => keys_bar(&pal, &[("→", "entrer"), ("←", "remonter"), ("d", "corbeille"), ("o", "ouvrir"), ("r", "recompter"), ("s", "tri"), ("?", "aide"), ("q", "quitter")], cols),
        };
        screen.line(0, (rows - 2) as u16, "")?;
        screen.line(0, (rows - 1) as u16, &fit(&foot, cols.saturating_sub(1)))?;
        if help {
            draw_box(&mut screen, &pal, "aedisk — touches", &help_lines(&pal, HELP), 60)?;
        }
        screen.end()?;

        let Some(k) = key_within(Duration::from_millis(500))? else { continue };
        if help {
            help = false;
            screen.clear()?;
            continue;
        }
        if let Some(c) = confirm.take() {
            if matches!(k.code, KeyCode::Char('o' | 'O' | 'y' | 'Y')) {
                let (idx, forever) = match c {
                    Confirm::Trash(i) => (i, false),
                    Confirm::Delete(i) => (i, true),
                };
                let target = cur.join(&node_at(&root, &path).children[idx].name);
                let res = if forever {
                    if target.is_dir() { std::fs::remove_dir_all(&target) } else { std::fs::remove_file(&target) }.map_err(|e| e.to_string())
                } else {
                    to_trash(&target)
                };
                match res {
                    Ok(()) => {
                        let gone = remove_child(&mut root, &path, idx);
                        message = format!("{} libérés ({}).", size_text(gone.size), gone.name);
                    }
                    Err(e) => message = format!("Échec : {e}"),
                }
            } else {
                message = "Annulé.".into();
            }
            continue;
        }
        message.clear();
        if list.nav(k.code, n, h) {
            continue;
        }
        let sel_node = here.children.get(list.sel);
        match k.code {
            KeyCode::Char('q') | KeyCode::Esc => return Ok(Some(cur)),
            _ if widgets::is_ctrl_c(&k) => return Ok(None),
            KeyCode::Enter | KeyCode::Right | KeyCode::Char('l') => {
                if let Some(c) = sel_node {
                    if c.dir {
                        path.push(list.sel);
                        stack.push(list);
                        list = List::default();
                        let d = node_at_mut(&mut root, &path);
                        sort(&mut d.children, by);
                    } else {
                        message = "C'est un fichier : o pour l'ouvrir.".into();
                    }
                }
            }
            KeyCode::Left | KeyCode::Backspace | KeyCode::Char('h') => {
                if path.pop().is_some() {
                    list = stack.pop().unwrap_or_default();
                } else {
                    message = "Déjà à la racine de l'analyse.".into();
                }
            }
            KeyCode::Char('d') | KeyCode::Delete if sel_node.is_some() => confirm = Some(Confirm::Trash(list.sel)),
            KeyCode::Char('D') if sel_node.is_some() => confirm = Some(Confirm::Delete(list.sel)),
            KeyCode::Char('o') => {
                if let Some(c) = sel_node {
                    let p = cur.join(&c.name);
                    message = match widgets::open_default(&p.to_string_lossy()) {
                        Ok(()) => format!("Ouverture de {}…", c.name),
                        Err(e) => format!("Impossible d'ouvrir : {e}"),
                    };
                }
            }
            KeyCode::Char('c') => {
                if let Some(c) = sel_node {
                    widgets::copy_osc52(&cur.join(&c.name).to_string_lossy());
                    message = "Chemin copié.".into();
                }
            }
            KeyCode::Char('s') => {
                by = by.next();
                let d = node_at_mut(&mut root, &path);
                sort(&mut d.children, by);
                list = List::default();
            }
            KeyCode::Char('r') => {
                if let Some(mut fresh) = scan_with_progress(&mut screen, &pal, &cur)? {
                    sort(&mut fresh.children, by);
                    replace_node(&mut root, &path, fresh);
                    message = "Dossier recompté.".into();
                }
                screen.clear()?;
            }
            KeyCode::Char('?') => help = true,
            _ => {}
        }
    }
}

fn to_trash(p: &Path) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        use trash::macos::{DeleteMethod, TrashContextExtMacos};
        let mut ctx = trash::TrashContext::default();
        ctx.set_delete_method(DeleteMethod::NsFileManager);
        ctx.delete(p).map_err(|e| e.to_string())
    }
    #[cfg(not(target_os = "macos"))]
    {
        trash::delete(p).map_err(|e| e.to_string())
    }
}

fn list_mode(dir: &Path, n: usize) -> ExitCode {
    let prog = Progress::default();
    let root = scan(dir, dir.display().to_string(), &prog);
    println!("{}  {}  ({} fichiers)", size_text(root.size), dir.display(), root.files);
    for c in root.children.iter().take(n) {
        let pct = c.size as f64 * 100.0 / root.size.max(1) as f64;
        println!("{:>10}  {:>7}  {}{}", size_text(c.size), format!("{pct:.1} %").replace('.', ","), c.name, if c.dir { "/" } else { "" });
    }
    ExitCode::SUCCESS
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if matches!(args.first().map(String::as_str), Some("-h" | "--help")) {
        println!("usage : aedisk [dossier]          explorer l'occupation du disque");
        println!("        aedisk --list [dossier] [N]  les N plus gros éléments");
        return ExitCode::SUCCESS;
    }
    if args.first().map(String::as_str) == Some("--list") {
        let dir = args.get(1).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
        let n = args.get(2).and_then(|s| s.parse().ok()).unwrap_or(20);
        return list_mode(&dir, n);
    }
    let dir = args.first().map(PathBuf::from).unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let dir = dir.canonicalize().unwrap_or(dir);
    if !dir.is_dir() {
        eprintln!("aedisk : {} n'est pas un dossier", dir.display());
        return ExitCode::from(2);
    }
    match run(dir) {
        Ok(_) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("aedisk : {e}");
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scan_sort_remove_replace() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir(d.path().join("gros")).unwrap();
        std::fs::write(d.path().join("gros/a.bin"), vec![0u8; 5000]).unwrap();
        std::fs::write(d.path().join("gros/b.bin"), vec![0u8; 3000]).unwrap();
        std::fs::write(d.path().join("petit.txt"), b"abc").unwrap();
        let prog = Progress::default();
        let mut root = scan(d.path(), "racine".into(), &prog);
        assert_eq!(root.size, 8003);
        assert_eq!(root.files, 3);
        assert_eq!(root.children[0].name, "gros");
        assert_eq!(prog.files.load(Ordering::Relaxed), 3);

        let gone = remove_child(&mut root, &[0], 0);
        assert_eq!(gone.name, "a.bin");
        assert_eq!((root.size, root.files, root.children[0].size), (3003, 2, 3000));

        let fresh = Node { name: "x".into(), size: 10, files: 4, dir: true, denied: false, children: vec![] };
        replace_node(&mut root, &[0], fresh);
        assert_eq!((root.size, root.files), (13, 5));
        assert_eq!(root.children[0].name, "gros");
        assert_eq!(full_path(Path::new("/b"), &root, &[0]), PathBuf::from("/b/gros"));

        sort(&mut root.children, Sort::Name);
        assert_eq!(root.children[0].name, "gros");
    }
}
