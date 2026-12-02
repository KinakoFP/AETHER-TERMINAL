//! `aelog` : lire un journal qui défile, en couleurs.
//!
//! `aelog fichier.log` suit le fichier (comme `tail -f`, même s'il est vidé
//! ou remplacé) ; `commande | aelog` lit l'entrée standard. Les niveaux
//! (ERROR, WARN, INFO, DEBUG) sont colorés, `/` filtre, `e` ne garde que les
//! avertissements et erreurs, Espace met en pause, `w` replie les lignes longues.

use aether_cli::tui::{bold, fg, Palette, Screen};
use aether_cli::widgets::{self, header, key_within, keys_bar, Edit, LineEdit};
use aether_cli::{fit, strip_ansi, visible_width};
use crossterm::event::KeyCode;
use std::io::{BufRead, Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

const MAX_LINES: usize = 100_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Level {
    Trace,
    Debug,
    Info,
    Other,
    Warn,
    Error,
}

/// Niveau d'une ligne, d'après les mots habituels (ERROR, warn, [E], level=info…).
fn level(line: &str) -> Level {
    let up = line.to_uppercase();
    let has = |w: &str| {
        up.match_indices(w).any(|(i, _)| {
            let before = up[..i].chars().next_back();
            let after = up[i + w.len()..].chars().next();
            !before.is_some_and(|c| c.is_ascii_alphanumeric()) && !after.is_some_and(|c| c.is_ascii_alphabetic())
        })
    };
    if has("ERROR") || has("ERR") || has("FATAL") || has("PANIC") || has("CRITICAL") || has("CRIT") || has("EXCEPTION") || has("TRACEBACK") {
        Level::Error
    } else if has("WARN") || has("WARNING") {
        Level::Warn
    } else if has("INFO") || has("NOTICE") {
        Level::Info
    } else if has("DEBUG") || has("DBG") {
        Level::Debug
    } else if has("TRACE") {
        Level::Trace
    } else {
        Level::Other
    }
}

/// Source des lignes : un fichier suivi, ou l'entrée standard.
enum Source {
    File { path: PathBuf, pos: u64, partial: String, id: Option<u64> },
    Stdin(Receiver<String>),
}

fn file_id(path: &PathBuf) -> Option<u64> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        std::fs::metadata(path).ok().map(|m| m.ino())
    }
    #[cfg(not(unix))]
    {
        std::fs::metadata(path).ok().and_then(|m| m.created().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos() as u64)
    }
}

impl Source {
    /// Nouvelles lignes depuis le dernier appel, et un message (fichier vidé, remplacé…).
    fn poll(&mut self) -> (Vec<String>, Option<String>) {
        match self {
            Source::Stdin(rx) => (rx.try_iter().take(20_000).collect(), None),
            Source::File { path, pos, partial, id } => {
                let mut note = None;
                let now_id = file_id(path);
                let len = std::fs::metadata(&*path).map(|m| m.len()).unwrap_or(0);
                if now_id != *id {
                    if id.is_some() {
                        note = Some("Fichier remplacé : lecture depuis le début.".to_string());
                    }
                    *id = now_id;
                    *pos = 0;
                    partial.clear();
                } else if len < *pos {
                    note = Some("Fichier vidé : lecture depuis le début.".to_string());
                    *pos = 0;
                    partial.clear();
                }
                if len == *pos {
                    return (vec![], note);
                }
                let Ok(mut f) = std::fs::File::open(&*path) else { return (vec![], note) };
                // Premier passage sur un gros fichier : seulement la fin.
                if *pos == 0 && len > 8 * 1024 * 1024 {
                    *pos = len - 8 * 1024 * 1024;
                }
                if f.seek(SeekFrom::Start(*pos)).is_err() {
                    return (vec![], note);
                }
                let mut buf = Vec::new();
                let n = f.take(16 * 1024 * 1024).read_to_end(&mut buf).unwrap_or(0);
                *pos += n as u64;
                partial.push_str(&String::from_utf8_lossy(&buf));
                let mut lines: Vec<String> = partial.split('\n').map(|s| s.trim_end_matches('\r').to_string()).collect();
                *partial = lines.pop().unwrap_or_default();
                (lines, note)
            }
        }
    }
}

struct Filter {
    text: String,
    errors_only: bool,
}

impl Filter {
    fn keep(&self, line: &str, lv: Level) -> bool {
        (!self.errors_only || lv >= Level::Warn) && (self.text.is_empty() || line.to_lowercase().contains(&self.text.to_lowercase()))
    }
}

/// Découpe une ligne en morceaux de `width` colonnes (repli des lignes longues).
fn wrap(line: &str, width: usize) -> Vec<String> {
    if width == 0 || visible_width(line) <= width {
        return vec![line.to_string()];
    }
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut w = 0;
    for c in line.chars() {
        let cw = unicode_w(c);
        if w + cw > width {
            out.push(std::mem::take(&mut cur));
            w = 0;
        }
        cur.push(c);
        w += cw;
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

fn unicode_w(c: char) -> usize {
    visible_width(c.encode_utf8(&mut [0; 4]))
}

fn color_line(pal: &Palette, line: &str, lv: Level, query: &str) -> String {
    let base = match lv {
        Level::Error => &pal.bad,
        Level::Warn => &pal.warn,
        Level::Info => &pal.text,
        Level::Debug | Level::Trace => &pal.muted,
        Level::Other => &pal.text,
    };
    if query.is_empty() {
        return fg(base, line);
    }
    // Surligne les occurrences du filtre.
    let lower = line.to_lowercase();
    let q = query.to_lowercase();
    let mut out = String::new();
    let mut last = 0;
    for (i, _) in lower.match_indices(&q) {
        if i < last || !line.is_char_boundary(i) || !line.is_char_boundary(i + q.len()) {
            continue;
        }
        out.push_str(&fg(base, &line[last..i]));
        out.push_str(&bold(&pal.accent, &line[i..i + q.len()]));
        last = i + q.len();
    }
    out.push_str(&fg(base, &line[last..]));
    out
}

fn run(mut src: Source, title: String) -> std::io::Result<()> {
    let pal = Palette::current();
    let mut lines: Vec<(String, Level)> = Vec::new();
    let mut filter = Filter { text: String::new(), errors_only: false };
    let mut edit: Option<LineEdit> = None;
    let mut paused = false;
    let mut wrap_on = false;
    // Décalage depuis la fin (0 : on suit les nouvelles lignes).
    let mut from_end = 0usize;
    let mut message = String::new();
    let mut counts = [0usize; 2];
    let mut screen = Screen::enter()?;
    screen.clear()?;
    loop {
        if !paused {
            let (new, note) = src.poll();
            if let Some(n) = note {
                message = n;
                lines.clear();
                counts = [0, 0];
            }
            for l in new {
                let l = strip_ansi(&l).replace('\t', "    ");
                let lv = level(&l);
                match lv {
                    Level::Error => counts[0] += 1,
                    Level::Warn => counts[1] += 1,
                    _ => {}
                }
                if from_end > 0 && filter.keep(&l, lv) {
                    from_end += 1;
                }
                lines.push((l, lv));
            }
            if lines.len() > MAX_LINES {
                lines.drain(..lines.len() - MAX_LINES);
            }
        }
        let (cols, rows) = aether_cli::tui::size();
        let view_h = rows.saturating_sub(2).max(1);
        let width = cols.saturating_sub(1);
        // Lignes visibles (après filtre), en partant de la fin.
        let kept: Vec<&(String, Level)> = lines.iter().filter(|(l, lv)| filter.keep(l, *lv)).collect();
        from_end = from_end.min(kept.len().saturating_sub(1));
        let end = kept.len() - from_end.min(kept.len());
        let mut rows_out: Vec<String> = Vec::new();
        let mut i = end;
        while i > 0 && rows_out.len() < view_h {
            i -= 1;
            let (l, lv) = kept[i];
            let parts = if wrap_on { wrap(l, width) } else { vec![fit(l, width)] };
            for p in parts.into_iter().rev() {
                rows_out.push(color_line(&pal, p.trim_end(), *lv, &filter.text));
                if rows_out.len() >= view_h {
                    break;
                }
            }
        }
        rows_out.reverse();
        screen.begin()?;
        let state = if paused { bold(&pal.warn, "⏸ pause") } else if from_end > 0 { fg(&pal.info, &format!("↑ {from_end} lignes plus haut")) } else { fg(&pal.ok, "● en direct") };
        let right = format!("{} lignes · {} erreurs · {} avert.", kept.len(), counts[0], counts[1]);
        let mut left = format!("{} {}", bold(&pal.text, &title), state);
        if filter.errors_only {
            left.push_str(&fg(&pal.warn, " · erreurs seulement"));
        }
        screen.line(0, 0, &header(&pal, "aelog", &left, &right, cols))?;
        for r in 0..view_h {
            screen.line(0, (r + 1) as u16, rows_out.get(r).map(String::as_str).unwrap_or(""))?;
        }
        let foot = if let Some(e) = &edit {
            screen.show_cursor_at(e.cursor_col("Filtrer : "), (rows - 1) as u16)?;
            format!("{}{}", bold(&pal.accent, "Filtrer : "), e.text)
        } else if !message.is_empty() {
            fg(&pal.warn, &message)
        } else {
            keys_bar(&pal, &[("/", "filtrer"), ("e", "erreurs"), ("Espace", "pause"), ("w", "repli"), ("↑↓ PgPréc", "défiler"), ("G", "fin"), ("c", "vider"), ("q", "quitter")], cols)
        };
        screen.line(0, (rows - 1) as u16, &fit(&foot, cols.saturating_sub(1)))?;
        screen.end()?;

        let Some(k) = key_within(Duration::from_millis(200))? else { continue };
        if let Some(mut e) = edit.take() {
            match e.handle(&k) {
                Edit::Cancel => filter.text.clear(),
                Edit::Submit => {}
                Edit::Continue => {
                    filter.text = e.text.clone();
                    from_end = 0;
                    edit = Some(e);
                }
            }
            continue;
        }
        message.clear();
        match k.code {
            KeyCode::Char('q') => return Ok(()),
            KeyCode::Esc if !filter.text.is_empty() || filter.errors_only => {
                filter.text.clear();
                filter.errors_only = false;
            }
            KeyCode::Esc => return Ok(()),
            _ if widgets::is_ctrl_c(&k) => return Ok(()),
            KeyCode::Char('/') => edit = Some(LineEdit::new(&filter.text)),
            KeyCode::Char('e') => {
                filter.errors_only = !filter.errors_only;
                from_end = 0;
            }
            KeyCode::Char(' ') | KeyCode::Char('p') => paused = !paused,
            KeyCode::Char('w') => wrap_on = !wrap_on,
            KeyCode::Char('c') => {
                lines.clear();
                counts = [0, 0];
                from_end = 0;
            }
            KeyCode::Up | KeyCode::Char('k') => from_end += 1,
            KeyCode::Down | KeyCode::Char('j') => from_end = from_end.saturating_sub(1),
            KeyCode::PageUp => from_end += view_h,
            KeyCode::PageDown => from_end = from_end.saturating_sub(view_h),
            KeyCode::Char('g') | KeyCode::Home => from_end = usize::MAX,
            KeyCode::Char('G') | KeyCode::End => from_end = 0,
            _ => {}
        }
    }
}

fn main() -> ExitCode {
    use std::io::IsTerminal;
    let args: Vec<String> = std::env::args().skip(1).collect();
    if matches!(args.first().map(String::as_str), Some("-h" | "--help")) {
        println!("usage : aelog <fichier>       suivre un fichier journal");
        println!("        commande | aelog      lire la sortie d'une commande");
        return ExitCode::SUCCESS;
    }
    let (src, title) = match args.first() {
        Some(p) => {
            let path = PathBuf::from(p);
            if !path.is_file() {
                eprintln!("aelog : {p} introuvable");
                return ExitCode::from(2);
            }
            (Source::File { path, pos: 0, partial: String::new(), id: None }, p.clone())
        }
        None if !std::io::stdin().is_terminal() => {
            let (tx, rx) = mpsc::channel();
            std::thread::spawn(move || {
                let stdin = std::io::stdin();
                let mut lock = stdin.lock();
                let mut buf = Vec::new();
                loop {
                    buf.clear();
                    match lock.read_until(b'\n', &mut buf) {
                        Ok(0) | Err(_) => break,
                        Ok(_) => {
                            let l = String::from_utf8_lossy(&buf).trim_end_matches(['\n', '\r']).to_string();
                            if tx.send(l).is_err() {
                                break;
                            }
                        }
                    }
                }
            });
            (Source::Stdin(rx), "entrée standard".to_string())
        }
        None => {
            eprintln!("usage : aelog <fichier>  ou  commande | aelog");
            return ExitCode::from(2);
        }
    };
    match run(src, title) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("aelog : {e}");
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn levels() {
        assert_eq!(level("2024-01-01 ERROR db down"), Level::Error);
        assert_eq!(level("[warn] disk 90%"), Level::Warn);
        assert_eq!(level("level=info msg=ok"), Level::Info);
        assert_eq!(level("DEBUG x"), Level::Debug);
        assert_eq!(level("errors=0 terrorist"), Level::Other);
        assert_eq!(level("Traceback (most recent call last):"), Level::Error);
    }

    #[test]
    fn follows_truncation() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("a.log");
        std::fs::write(&p, "un\ndeux\ntro").unwrap();
        let mut s = Source::File { path: p.clone(), pos: 0, partial: String::new(), id: None };
        assert_eq!(s.poll().0, ["un", "deux"]);
        std::fs::OpenOptions::new().append(true).open(&p).unwrap().write_all(b"is\nquatre\n").unwrap();
        assert_eq!(s.poll().0, ["trois", "quatre"]);
        std::fs::write(&p, "neuf\n").unwrap();
        let (l, note) = s.poll();
        assert_eq!(l, ["neuf"]);
        assert!(note.is_some());
    }

    #[test]
    fn wrapping_and_filter() {
        assert_eq!(wrap("abcdefg", 3), ["abc", "def", "g"]);
        let f = Filter { text: "DB".into(), errors_only: true };
        assert!(f.keep("error: db", Level::Error));
        assert!(!f.keep("info: db", Level::Info));
    }
}
