//! `aegit` : l'état git en un coup d'œil, façon lazygit (en plus simple).
//!
//! Liste des fichiers modifiés en haut, diff du fichier sélectionné en bas.
//! Espace indexe ou retire de l'index, `a` indexe tout, `c` valide avec un
//! message, `p` pousse, `P` tire, `r` rafraîchit, `q` quitte.

use aether_cli::fit;
use aether_cli::tui::{bold, fg, highlight, on, Palette, Screen};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use std::io;
use std::process::{Command, ExitCode};

struct FileStatus {
    index: char,
    work: char,
    path: String,
}

impl FileStatus {
    fn staged(&self) -> bool {
        self.index != ' ' && self.index != '?'
    }
    fn untracked(&self) -> bool {
        self.index == '?'
    }
}

struct Status {
    branch: String,
    files: Vec<FileStatus>,
}

fn git(args: &[&str]) -> Result<String, String> {
    let out = Command::new("git")
        .args(args)
        // Pas de demande de mot de passe invisible derrière l'interface.
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_PAGER", "cat")
        .output()
        .map_err(|e| format!("git introuvable : {e}"))?;
    let stdout = String::from_utf8_lossy(&out.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&out.stderr).into_owned();
    if out.status.success() {
        Ok(if stdout.trim().is_empty() { stderr } else { stdout })
    } else {
        Err(if stderr.trim().is_empty() { stdout } else { stderr })
    }
}

/// Lit `git status --porcelain=v1 --branch`.
fn parse_status(text: &str) -> Status {
    let mut branch = String::new();
    let mut files = Vec::new();
    for line in text.lines() {
        if let Some(b) = line.strip_prefix("## ") {
            let b = b.strip_prefix("No commits yet on ").unwrap_or(b);
            // « main...origin/main [ahead 2, behind 1] » → « main ↑2 ↓1 »
            let (name, rest) = b.split_once("...").map(|(n, r)| (n, Some(r))).unwrap_or((b, None));
            let name = name.split(' ').next().unwrap_or(name);
            branch = name.to_string();
            if let Some(r) = rest.and_then(|r| r.split_once('[')).map(|(_, r)| r.trim_end_matches(']')) {
                for part in r.split(", ") {
                    if let Some(n) = part.strip_prefix("ahead ") {
                        branch.push_str(&format!(" ↑{n}"));
                    } else if let Some(n) = part.strip_prefix("behind ") {
                        branch.push_str(&format!(" ↓{n}"));
                    }
                }
            }
            continue;
        }
        let mut chars = line.chars();
        let (Some(x), Some(y)) = (chars.next(), chars.next()) else { continue };
        let path = line.get(3..).unwrap_or("").to_string();
        // Renommage : « ancien -> nouveau », on garde le nouveau.
        let path = path.rsplit(" -> ").next().unwrap_or(&path).trim_matches('"').to_string();
        files.push(FileStatus { index: x, work: y, path });
    }
    Status { branch, files }
}

fn load() -> Result<Status, String> {
    git(&["status", "--porcelain=v1", "--branch", "--untracked-files=all"]).map(|t| parse_status(&t))
}

fn diff_of(f: &FileStatus) -> Vec<String> {
    let text = if f.untracked() {
        std::fs::read_to_string(&f.path).map(|t| t.lines().map(|l| format!("+{l}")).collect::<Vec<_>>().join("\n")).unwrap_or_default()
    } else if f.staged() && f.work == ' ' {
        git(&["diff", "--no-color", "--cached", "--", &f.path]).unwrap_or_default()
    } else {
        git(&["diff", "--no-color", "--", &f.path]).unwrap_or_default()
    };
    text.lines()
        .filter(|l| !l.starts_with("diff --git") && !l.starts_with("index ") && !l.starts_with("--- ") && !l.starts_with("+++ "))
        .map(|l| l.replace('\t', "    "))
        .collect()
}

enum Mode {
    Browse,
    Commit(String),
}

fn run(pal: &Palette) -> io::Result<()> {
    let mut status = match load() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("aegit : {}", e.trim());
            return Ok(());
        }
    };
    let mut sel = 0usize;
    let mut message = String::new();
    let mut mode = Mode::Browse;
    let mut screen = Screen::enter()?;
    screen.clear()?;
    loop {
        let (cols, rows) = aether_cli::tui::size();
        if sel >= status.files.len() {
            sel = status.files.len().saturating_sub(1);
        }
        let list_h = (status.files.len().max(1)).min(rows.saturating_sub(6) / 2).max(1);
        let diff_h = rows.saturating_sub(list_h + 5);
        let top = sel.saturating_sub(list_h.saturating_sub(1));

        screen.begin()?;
        let staged = status.files.iter().filter(|f| f.staged()).count();
        let head = format!("{}  {}", bold(&pal.accent, &format!(" {}", status.branch)), fg(&pal.muted, &format!("{} fichier(s), {} indexé(s)", status.files.len(), staged)));
        screen.line(0, 0, &head)?;
        for row in 0..list_h {
            let y = (row + 1) as u16;
            match status.files.get(top + row) {
                Some(f) => {
                    let (code, color) = if f.untracked() {
                        ("??".to_string(), &pal.muted)
                    } else if f.staged() && f.work == ' ' {
                        (format!("{}{}", f.index, f.work), &pal.ok)
                    } else if f.staged() {
                        (format!("{}{}", f.index, f.work), &pal.warn)
                    } else {
                        (format!("{}{}", f.index, f.work), &pal.bad)
                    };
                    let text = format!("{} {}", fg(color, &code), f.path);
                    if top + row == sel {
                        screen.line(0, y, &highlight(&pal.selection, &format!("{} {text}", bold(&pal.accent, "▌")), cols.saturating_sub(1)))?;
                    } else {
                        screen.line(0, y, &format!("  {}", fit(&text, cols.saturating_sub(3))))?;
                    }
                }
                None if row == 0 => screen.line(0, y, &fg(&pal.ok, "  Rien à valider, l'arbre de travail est propre."))?,
                None => screen.line(0, y, "")?,
            }
        }
        let sep_y = (list_h + 1) as u16;
        screen.line(0, sep_y, &fg(&pal.muted, &"─".repeat(cols.saturating_sub(1))))?;
        let diff = status.files.get(sel).map(diff_of).unwrap_or_default();
        for row in 0..diff_h {
            let y = sep_y + 1 + row as u16;
            let text = match diff.get(row) {
                Some(l) if l.starts_with('+') => fg(&pal.ok, &fit(l, cols.saturating_sub(1))),
                Some(l) if l.starts_with('-') => fg(&pal.bad, &fit(l, cols.saturating_sub(1))),
                Some(l) if l.starts_with("@@") => fg(&pal.info, &fit(l, cols.saturating_sub(1))),
                Some(l) => fit(l, cols.saturating_sub(1)),
                None => String::new(),
            };
            screen.line(0, y, &text)?;
        }
        let status_y = (rows - 2) as u16;
        match &mode {
            Mode::Browse => {
                let m = if message.is_empty() { String::new() } else { message.lines().next().unwrap_or("").to_string() };
                screen.line(0, status_y, &fg(&pal.muted, &fit(&m, cols.saturating_sub(1))))?;
                let hint = "Espace indexer · a tout indexer · c valider · p pousser · P tirer · r rafraîchir · q quitter";
                screen.line(0, (rows - 1) as u16, &fg(&pal.muted, &fit(hint, cols.saturating_sub(1))))?;
            }
            Mode::Commit(msg) => {
                let label = on(&pal.accent, &pal.on_accent, " Message ");
                screen.line(0, status_y, &format!("{label} {msg}"))?;
                screen.line(0, (rows - 1) as u16, &fg(&pal.muted, "Entrée valider · Échap annuler"))?;
                screen.show_cursor_at((10 + aether_cli::visible_width(msg)) as u16, status_y)?;
            }
        }
        screen.end()?;

        let Event::Key(KeyEvent { code, modifiers, kind, .. }) = event::read()? else { continue };
        if kind == KeyEventKind::Release {
            continue;
        }
        let ctrl = modifiers.contains(KeyModifiers::CONTROL);
        if let Mode::Commit(msg) = &mut mode {
            match code {
                KeyCode::Esc => mode = Mode::Browse,
                KeyCode::Enter => {
                    let text = msg.trim().to_string();
                    mode = Mode::Browse;
                    if text.is_empty() {
                        message = "Message vide : rien n'a été validé.".into();
                    } else {
                        message = match git(&["commit", "-m", &text]) {
                            Ok(o) => o,
                            Err(e) => format!("Échec : {e}"),
                        };
                    }
                }
                KeyCode::Backspace => {
                    msg.pop();
                }
                KeyCode::Char(c) if !ctrl => msg.push(c),
                _ => {}
            }
            if matches!(mode, Mode::Browse) {
                status = load().unwrap_or(status);
            }
            continue;
        }
        let refresh = |message: &mut String, r: Result<String, String>| match r {
            Ok(o) => *message = o,
            Err(e) => *message = format!("Échec : {e}"),
        };
        match code {
            KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
            KeyCode::Char('c') if ctrl => return Ok(()),
            KeyCode::Char('j') | KeyCode::Down => sel += 1,
            KeyCode::Char('k') | KeyCode::Up => sel = sel.saturating_sub(1),
            KeyCode::Char(' ') | KeyCode::Char('s') | KeyCode::Enter => {
                if let Some(f) = status.files.get(sel) {
                    let r = if f.staged() { git(&["restore", "--staged", "--", &f.path]) } else { git(&["add", "--", &f.path]) };
                    refresh(&mut message, r.map(|_| String::new()));
                }
            }
            KeyCode::Char('a') => refresh(&mut message, git(&["add", "-A"]).map(|_| "Tout est indexé.".into())),
            KeyCode::Char('c') => {
                if status.files.iter().any(FileStatus::staged) {
                    mode = Mode::Commit(String::new());
                } else {
                    message = "Rien d'indexé : Espace ou a pour indexer d'abord.".into();
                }
            }
            KeyCode::Char('p') => {
                message = "Envoi…".into();
                refresh(&mut message, git(&["push"]));
            }
            KeyCode::Char('P') => refresh(&mut message, git(&["pull", "--ff-only"])),
            KeyCode::Char('r') => message.clear(),
            _ => {}
        }
        status = load().unwrap_or(status);
    }
}

fn main() -> ExitCode {
    if std::env::args().nth(1).is_some_and(|a| a == "--version" || a == "-V") {
        println!("aegit {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    if let Err(e) = git(&["rev-parse", "--is-inside-work-tree"]) {
        eprintln!("aegit : pas de dépôt git ici ({})", e.trim());
        return ExitCode::from(1);
    }
    let pal = Palette::current();
    match run(&pal) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("aegit : {e}");
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_branch_and_files() {
        let s = parse_status("## main...origin/main [ahead 2, behind 1]\nM  app/a.ts\n M b.rs\n?? new.txt\nR  old.rs -> new.rs\n");
        assert_eq!(s.branch, "main ↑2 ↓1");
        assert_eq!(s.files.len(), 4);
        assert!(s.files[0].staged() && s.files[0].work == ' ');
        assert!(!s.files[1].staged());
        assert!(s.files[2].untracked());
        assert_eq!(s.files[3].path, "new.rs");
        assert_eq!(parse_status("## No commits yet on main\n").branch, "main");
    }
}
