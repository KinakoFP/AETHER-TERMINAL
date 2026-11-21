//! `aefiles` : explorateur en trois colonnes au clavier, façon yazi / ranger.
//!
//! Dossier parent | dossier courant | aperçu. `q` quitte en écrivant le
//! dossier courant sur la sortie standard : la fonction `aefiles` installée
//! dans le shell s'y rend. Échap quitte sans changer de dossier.

use aether_cli::data::{head, tilde};
use aether_cli::tui::{bold, fg, highlight, on, Palette, Screen};
use aether_cli::{fit, human_bytes};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

#[derive(Clone)]
struct Entry {
    name: String,
    dir: bool,
    size: u64,
}

fn list(dir: &Path, hidden: bool) -> Vec<Entry> {
    let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
    let mut v: Vec<Entry> = rd
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            if !hidden && name.starts_with('.') {
                return None;
            }
            let meta = std::fs::metadata(e.path()).ok();
            let dir = meta.as_ref().is_some_and(|m| m.is_dir());
            Some(Entry { name, dir, size: meta.map(|m| m.len()).unwrap_or(0) })
        })
        .collect();
    v.sort_by(|a, b| b.dir.cmp(&a.dir).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    v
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
        Ok(m) if m.is_dir() => "dossier".into(),
        Ok(_) => "fichier".into(),
        Err(_) => String::new(),
    }
}

struct State {
    cwd: PathBuf,
    entries: Vec<Entry>,
    sel: usize,
    top: usize,
    hidden: bool,
    message: String,
}

impl State {
    fn load(&mut self, select: Option<&str>) {
        self.entries = list(&self.cwd, self.hidden);
        self.sel = select.and_then(|n| self.entries.iter().position(|e| e.name == n)).unwrap_or(0);
        self.top = 0;
    }

    fn selected(&self) -> Option<&Entry> {
        self.entries.get(self.sel)
    }

    fn enter(&mut self) {
        if let Some(e) = self.selected().filter(|e| e.dir).cloned() {
            let next = self.cwd.join(&e.name);
            if std::fs::read_dir(&next).is_ok() {
                self.cwd = next;
                self.load(None);
            } else {
                self.message = format!("Accès refusé : {}", e.name);
            }
        }
    }

    fn up(&mut self) {
        if let Some(parent) = self.cwd.parent().map(Path::to_path_buf) {
            let name = self.cwd.file_name().map(|n| n.to_string_lossy().into_owned());
            self.cwd = parent;
            self.load(name.as_deref());
        }
    }
}

/// Une colonne de noms : `area` = (x, largeur, hauteur).
fn draw_column(screen: &mut Screen, pal: &Palette, area: (u16, usize, usize), entries: &[Entry], sel: Option<usize>, top: usize) -> io::Result<()> {
    let (x, w, h) = area;
    for row in 0..h {
        let y = (row + 2) as u16;
        let text = match entries.get(top + row) {
            Some(e) => {
                let label = if e.dir { format!("▸ {}", e.name) } else { format!("  {}", e.name) };
                if Some(top + row) == sel {
                    highlight(&pal.selection, &bold(&pal.text, &label), w)
                } else if e.dir {
                    fg(&pal.info, &fit(&label, w))
                } else {
                    fit(&label, w)
                }
            }
            None => " ".repeat(w),
        };
        screen.put(x, y, &text)?;
    }
    Ok(())
}

fn run(start: PathBuf) -> io::Result<Option<PathBuf>> {
    let pal = Palette::current();
    let mut st = State { cwd: start, entries: Vec::new(), sel: 0, top: 0, hidden: false, message: String::new() };
    st.load(None);
    let mut screen = Screen::enter()?;
    screen.clear()?;
    loop {
        let (cols, rows) = aether_cli::tui::size();
        let h = rows.saturating_sub(4).max(1);
        if st.sel >= st.entries.len() {
            st.sel = st.entries.len().saturating_sub(1);
        }
        if st.sel < st.top {
            st.top = st.sel;
        } else if st.sel >= st.top + h {
            st.top = st.sel + 1 - h;
        }
        let w1 = (cols / 5).max(12);
        let w2 = (cols * 2 / 5).max(20);
        let w3 = cols.saturating_sub(w1 + w2 + 3);
        let x2 = (w1 + 1) as u16;
        let x3 = (w1 + w2 + 2) as u16;

        screen.begin()?;
        screen.line(0, 0, &bold(&pal.accent, &tilde(&st.cwd.to_string_lossy())))?;
        screen.line(0, 1, "")?;

        // Colonne 1 : le dossier parent, dossier courant en surbrillance.
        let (parent_entries, parent_sel) = match st.cwd.parent() {
            Some(p) => {
                let entries = list(p, st.hidden);
                let name = st.cwd.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                let sel = entries.iter().position(|e| e.name == name);
                (entries, sel)
            }
            None => (Vec::new(), None),
        };
        let ptop = parent_sel.map(|s| s.saturating_sub(h / 2)).unwrap_or(0);
        draw_column(&mut screen, &pal, (0, w1, h), &parent_entries, parent_sel, ptop)?;
        draw_column(&mut screen, &pal, (x2, w2, h), &st.entries, Some(st.sel), st.top)?;

        // Colonne 3 : aperçu.
        let preview: Vec<String> = match st.selected() {
            Some(e) if e.dir => list(&st.cwd.join(&e.name), st.hidden)
                .into_iter()
                .map(|c| if c.dir { fg(&pal.info, &format!("▸ {}", c.name)) } else { format!("  {}", c.name) })
                .collect(),
            Some(e) => head(&st.cwd.join(&e.name), h).unwrap_or_else(|| vec![fg(&pal.muted, &format!("fichier binaire · {}", human_bytes(e.size)))]),
            None => vec![fg(&pal.muted, "(dossier vide)")],
        };
        for row in 0..h {
            let y = (row + 2) as u16;
            screen.put((w1) as u16, y, &fg(&pal.muted, "│"))?;
            screen.put((w1 + w2 + 1) as u16, y, &fg(&pal.muted, "│"))?;
            let text = preview.get(row).map(String::as_str).unwrap_or("");
            screen.put(x3, y, &fit(text, w3))?;
        }

        // Barre du bas : mode, nom, droits, position.
        let name = st.selected().map(|e| e.name.clone()).unwrap_or_default();
        let info = st.selected().map(|e| perms(&st.cwd.join(&e.name))).unwrap_or_default();
        let pos = format!(" {}/{} ", if st.entries.is_empty() { 0 } else { st.sel + 1 }, st.entries.len());
        let left = format!("{} {}", on(&pal.accent, &pal.on_accent, " NOR "), name);
        let right = format!("{}  {}", fg(&pal.muted, &info), on(&pal.selection, &pal.text, &pos));
        let gap = cols.saturating_sub(aether_cli::visible_width(&left) + aether_cli::visible_width(&right) + 1);
        screen.line(0, (rows - 2) as u16, &format!("{left}{}{right}", " ".repeat(gap)))?;
        let hint = if st.message.is_empty() {
            "h/j/k/l ou flèches · Entrée ouvrir · . cachés · ~ accueil · q aller ici · Échap annuler".to_string()
        } else {
            std::mem::take(&mut st.message)
        };
        screen.line(0, (rows - 1) as u16, &fg(&pal.muted, &fit(&hint, cols.saturating_sub(1))))?;
        screen.end()?;

        let Event::Key(KeyEvent { code, modifiers, kind, .. }) = event::read()? else { continue };
        if kind == KeyEventKind::Release {
            continue;
        }
        let ctrl = modifiers.contains(KeyModifiers::CONTROL);
        match code {
            KeyCode::Char('q') => return Ok(Some(st.cwd)),
            KeyCode::Esc => return Ok(None),
            KeyCode::Char('c') if ctrl => return Ok(None),
            KeyCode::Char('j') | KeyCode::Down => st.sel += 1,
            KeyCode::Char('k') | KeyCode::Up => st.sel = st.sel.saturating_sub(1),
            KeyCode::Char('h') | KeyCode::Left | KeyCode::Backspace => st.up(),
            KeyCode::Char('l') | KeyCode::Right | KeyCode::Enter => st.enter(),
            KeyCode::Char('g') | KeyCode::Home => st.sel = 0,
            KeyCode::Char('G') | KeyCode::End => st.sel = st.entries.len().saturating_sub(1),
            KeyCode::PageDown => st.sel += h,
            KeyCode::PageUp => st.sel = st.sel.saturating_sub(h),
            KeyCode::Char('.') => {
                st.hidden = !st.hidden;
                let name = st.selected().map(|e| e.name.clone());
                st.load(name.as_deref());
            }
            KeyCode::Char('~') => {
                if let Some(h) = aether_cli::data::home() {
                    st.cwd = PathBuf::from(h);
                    st.load(None);
                }
            }
            _ => {}
        }
    }
}

fn main() -> ExitCode {
    let start = match std::env::args().nth(1) {
        Some(a) if a == "--version" || a == "-V" => {
            println!("aefiles {}", env!("CARGO_PKG_VERSION"));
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
            eprintln!("aefiles : {e}");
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
