//! `aehist` : historique enrichi des shells, façon atuin.
//!
//! Chaque commande est retenue avec son dossier, son code de sortie, sa durée
//! et le shell (le prompt d'Aether s'en charge quand le plugin est activé).
//!
//! ```text
//! aehist [--query TEXTE]     choisir une commande (Ctrl+R) ; elle est écrite sur la sortie
//! aehist stats               statistiques : commandes favorites, réussite, heures, dossiers
//! aehist list [N]            les N dernières commandes (20 par défaut)
//! aehist import [shell]      reprendre l'historique existant du shell (pwsh, bash, zsh, fish)
//! ```
//!
//! Dans la liste : Tab change la portée (tout / ce dossier / ce shell / échecs),
//! Entrée choisit, Échap annule.

use aether_cli::data::{ago, duration, history_file, now_secs, parse_history, tilde, HistDb, HistEntry};
use aether_cli::fuzzy;
use aether_cli::tui::{bold, fg, highlight, Palette, Screen};
use aether_cli::{fit, visible_width};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use std::collections::HashMap;
use std::io::Write;
use std::process::ExitCode;

fn usage() -> ExitCode {
    eprintln!("usage : aehist [--query TEXTE] [--shell S] | stats | list [N] | import [pwsh|bash|zsh|fish]");
    ExitCode::from(2)
}

/// Une commande distincte : sa dernière exécution et le nombre de fois.
struct Item {
    last: HistEntry,
    count: usize,
    failures: usize,
}

/// Commandes distinctes, la plus récente d'abord.
fn distinct(entries: &[HistEntry]) -> Vec<Item> {
    let mut map: HashMap<&str, usize> = HashMap::new();
    let mut items: Vec<Item> = Vec::new();
    for e in entries.iter().rev() {
        let failed = e.code.is_some_and(|c| c != 0) as usize;
        match map.get(e.command.as_str()) {
            Some(&i) => {
                items[i].count += 1;
                items[i].failures += failed;
            }
            None => {
                map.insert(&e.command, items.len());
                items.push(Item { last: e.clone(), count: 1, failures: failed });
            }
        }
    }
    items
}

#[derive(Clone, Copy, PartialEq)]
enum Scope {
    All,
    Here,
    Shell,
    Failed,
}

impl Scope {
    fn next(self) -> Self {
        match self {
            Scope::All => Scope::Here,
            Scope::Here => Scope::Shell,
            Scope::Shell => Scope::Failed,
            Scope::Failed => Scope::All,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Scope::All => "tout",
            Scope::Here => "ce dossier",
            Scope::Shell => "ce shell",
            Scope::Failed => "échecs",
        }
    }
}

fn same_dir(a: &str, b: &str) -> bool {
    let n = |s: &str| s.trim_end_matches(['/', '\\']).to_string();
    if cfg!(windows) {
        n(a).eq_ignore_ascii_case(&n(b))
    } else {
        n(a) == n(b)
    }
}

fn pick(entries: Vec<HistEntry>, query: &str, shell: Option<&str>) -> std::io::Result<Option<String>> {
    let pal = Palette::current();
    let items = distinct(&entries);
    let here = std::env::current_dir().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
    let now = now_secs();
    let mut query = query.to_string();
    let mut scope = Scope::All;
    let mut screen = Screen::enter()?;
    screen.clear()?;
    let mut sel = 0usize;
    let mut top = 0usize;
    let compute = |scope: Scope, q: &str| -> Vec<usize> {
        let pool: Vec<usize> = (0..items.len())
            .filter(|&i| {
                let e = &items[i].last;
                match scope {
                    Scope::All => true,
                    Scope::Here => same_dir(&e.cwd, &here),
                    Scope::Shell => shell.is_none_or(|s| e.shell == s),
                    Scope::Failed => e.code.is_some_and(|c| c != 0),
                }
            })
            .collect();
        if q.is_empty() {
            return pool;
        }
        let texts: Vec<String> = pool.iter().map(|&i| items[i].last.command.clone()).collect();
        fuzzy::filter(q, &texts).into_iter().map(|j| pool[j]).collect()
    };
    let mut matches = compute(scope, &query);
    loop {
        let (cols, rows) = aether_cli::tui::size();
        let list_h = rows.saturating_sub(4).max(1);
        sel = sel.min(matches.len().saturating_sub(1));
        if sel < top {
            top = sel;
        } else if sel >= top + list_h {
            top = sel + 1 - list_h;
        }
        screen.begin()?;
        screen.line(0, 0, &format!("{} {}", bold(&pal.accent, "❯"), query))?;
        let scopes = [Scope::All, Scope::Here, Scope::Shell, Scope::Failed]
            .iter()
            .map(|s| if *s == scope { bold(&pal.accent, &format!("[{}]", s.label())) } else { fg(&pal.muted, s.label()) })
            .collect::<Vec<_>>()
            .join("  ");
        let head = format!("  {}  {}", fg(&pal.muted, &format!("{}/{} commandes ·", matches.len(), items.len())), scopes);
        screen.line(0, 1, &fit(&head, cols.saturating_sub(1)))?;
        let dir_w = (cols / 4).clamp(12, 40);
        for row in 0..list_h {
            let y = (row + 2) as u16;
            let Some(&i) = matches.get(top + row) else {
                screen.line(0, y, "")?;
                continue;
            };
            let it = &items[i];
            let e = &it.last;
            let mark = match e.code {
                Some(0) => fg(&pal.ok, "✓"),
                Some(_) => fg(&pal.bad, "✗"),
                None => fg(&pal.muted, "·"),
            };
            let when = fg(&pal.muted, &format!("{:>6}", ago(e.ts, now)));
            let count = if it.count > 1 { fg(&pal.muted, &format!(" ×{}", it.count)) } else { String::new() };
            let dir = fg(&pal.muted, &fit(&tilde(&e.cwd), dir_w));
            let cmd_w = cols.saturating_sub(dir_w + 14);
            let cmd = e.command.replace('\n', " ⏎ ");
            let text = format!("{when} {mark} {}{count}", fit(&cmd, cmd_w.saturating_sub(visible_width(&count))));
            let line = format!("{} {dir}", fit(&text, cols.saturating_sub(dir_w + 3)));
            if top + row == sel {
                screen.line(0, y, &highlight(&pal.selection, &format!("{}{line}", bold(&pal.accent, "▌")), cols.saturating_sub(1)))?;
            } else {
                screen.line(0, y, &format!(" {line}"))?;
            }
        }
        // Détail de la commande choisie.
        let detail = matches
            .get(sel)
            .map(|&i| {
                let it = &items[i];
                let e = &it.last;
                let mut parts = vec![format!("{} fois", it.count)];
                if it.failures > 0 {
                    parts.push(format!("{} échec{}", it.failures, if it.failures > 1 { "s" } else { "" }));
                }
                if e.duration_ms > 0 {
                    parts.push(format!("dernière : {}", duration(e.duration_ms)));
                }
                if !e.shell.is_empty() {
                    parts.push(e.shell.clone());
                }
                parts.join(" · ")
            })
            .unwrap_or_default();
        screen.line(0, (rows - 2) as u16, &fg(&pal.muted, &fit(&format!("  {detail}"), cols.saturating_sub(1))))?;
        let hint = "Entrée choisir · Tab portée · Échap annuler · ↑↓ naviguer";
        screen.line(0, (rows - 1) as u16, &fg(&pal.muted, &fit(hint, cols.saturating_sub(1))))?;
        screen.show_cursor_at((2 + visible_width(&query)).min(cols.saturating_sub(1)) as u16, 0)?;
        screen.end()?;

        let Event::Key(KeyEvent { code, modifiers, kind, .. }) = event::read()? else { continue };
        if kind == KeyEventKind::Release {
            continue;
        }
        let ctrl = modifiers.contains(KeyModifiers::CONTROL);
        let mut changed = false;
        match code {
            KeyCode::Esc => return Ok(None),
            KeyCode::Char('c' | 'g' | 'q') if ctrl => return Ok(None),
            KeyCode::Enter => return Ok(matches.get(sel).map(|&i| items[i].last.command.clone())),
            KeyCode::Tab => {
                scope = scope.next();
                changed = true;
            }
            KeyCode::BackTab => {
                scope = scope.next().next().next();
                changed = true;
            }
            KeyCode::Char('r') if ctrl => {
                scope = scope.next();
                changed = true;
            }
            KeyCode::Up => sel = sel.saturating_sub(1),
            KeyCode::Char('p' | 'k') if ctrl => sel = sel.saturating_sub(1),
            KeyCode::Down => sel += 1,
            KeyCode::Char('n' | 'j') if ctrl => sel += 1,
            KeyCode::PageUp => sel = sel.saturating_sub(list_h),
            KeyCode::PageDown => sel += list_h,
            KeyCode::Backspace => changed = query.pop().is_some(),
            KeyCode::Char('u') if ctrl => {
                query.clear();
                changed = true;
            }
            KeyCode::Char(c) if !ctrl => {
                query.push(c);
                changed = true;
            }
            _ => {}
        }
        if changed {
            matches = compute(scope, &query);
            sel = 0;
            top = 0;
        }
    }
}

fn stats(entries: &[HistEntry], out: &mut impl Write) -> std::io::Result<()> {
    let pal = Palette::current();
    if entries.is_empty() {
        writeln!(out, "Aucune commande retenue pour l'instant. Activez « aehist » dans plugins.toml, ou « aehist import ».")?;
        return Ok(());
    }
    let known: Vec<&HistEntry> = entries.iter().filter(|e| e.code.is_some()).collect();
    let ok = known.iter().filter(|e| e.code == Some(0)).count();
    let title = |t: &str| bold(&pal.accent, t);
    writeln!(out, "{}  {} commandes retenues", title("aehist"), entries.len())?;
    if !known.is_empty() {
        writeln!(out, "  réussite : {} %  ({} échecs)", ok * 100 / known.len(), known.len() - ok)?;
    }
    let bar = |n: usize, max: usize, w: usize| "█".repeat(((n * w) as f64 / max.max(1) as f64).ceil() as usize);
    let top = |map: HashMap<String, usize>, n: usize| {
        let mut v: Vec<(String, usize)> = map.into_iter().collect();
        v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
        v.truncate(n);
        v
    };
    let mut programs: HashMap<String, usize> = HashMap::new();
    let mut dirs: HashMap<String, usize> = HashMap::new();
    let mut hours = [0usize; 24];
    for e in entries {
        if let Some(w) = e.command.split_whitespace().next() {
            *programs.entry(w.to_string()).or_default() += 1;
        }
        if !e.cwd.is_empty() {
            *dirs.entry(tilde(&e.cwd)).or_default() += 1;
        }
        if e.ts > 0 {
            // Heure UTC décalée par le fuseau local approximatif n'est pas connue : on garde UTC.
            hours[((e.ts % 86_400) / 3_600) as usize] += 1;
        }
    }
    writeln!(out, "\n{}", title("Programmes les plus utilisés"))?;
    let tp = top(programs, 10);
    let max = tp.first().map(|x| x.1).unwrap_or(1);
    for (p, n) in &tp {
        writeln!(out, "  {:<18} {:>6}  {}", fit(p, 18), n, fg(&pal.accent, &bar(*n, max, 30)))?;
    }
    writeln!(out, "\n{}", title("Dossiers"))?;
    for (d, n) in top(dirs, 6) {
        writeln!(out, "  {:>6}  {}", n, d)?;
    }
    let mut slow: Vec<&HistEntry> = entries.iter().filter(|e| e.duration_ms > 0).collect();
    slow.sort_by(|a, b| b.duration_ms.cmp(&a.duration_ms));
    if !slow.is_empty() {
        writeln!(out, "\n{}", title("Commandes les plus longues"))?;
        for e in slow.iter().take(5) {
            writeln!(out, "  {:>10}  {}", duration(e.duration_ms), fit(&e.command.replace('\n', " "), 70))?;
        }
    }
    let hmax = *hours.iter().max().unwrap_or(&0);
    if hmax > 0 {
        writeln!(out, "\n{} {}", title("Activité par heure"), fg(&pal.muted, "(UTC)"))?;
        let blocks = [" ", "▁", "▂", "▃", "▄", "▅", "▆", "▇", "█"];
        let line: String = hours.iter().map(|&n| blocks[(n * 8).div_ceil(hmax)]).collect();
        writeln!(out, "  {}", fg(&pal.accent, &line))?;
        writeln!(out, "  {}", fg(&pal.muted, "0     6     12    18   23"))?;
    }
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let db = HistDb::open(HistDb::default_file());
    let mut out = std::io::stdout().lock();
    match args.first().map(String::as_str) {
        Some("stats") => {
            let _ = stats(&db.load(), &mut out);
        }
        Some("list") => {
            let n: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(20);
            let all = db.load();
            let now = now_secs();
            for e in &all[all.len().saturating_sub(n)..] {
                let code = e.code.map(|c| c.to_string()).unwrap_or_else(|| "·".into());
                let _ = writeln!(out, "{:>6}  {:>3}  {}  ({})", ago(e.ts, now), code, e.command.replace('\n', " ⏎ "), tilde(&e.cwd));
            }
        }
        Some("import") => {
            let shell = args.get(1).cloned().unwrap_or_else(|| if cfg!(windows) { "pwsh".into() } else { "bash".into() });
            let Some(file) = history_file(&shell) else { return usage() };
            let Ok(text) = std::fs::read_to_string(&file) else {
                eprintln!("aehist : historique introuvable ({})", file.display());
                return ExitCode::from(1);
            };
            let known: std::collections::HashSet<String> = db.load().into_iter().map(|e| e.command).collect();
            // parse_history donne la plus récente d'abord : on ajoute de la plus ancienne à la plus récente.
            let mut added = 0;
            for cmd in parse_history(&text, &shell).into_iter().rev() {
                if known.contains(&cmd) {
                    continue;
                }
                let e = HistEntry { ts: 0, code: None, duration_ms: 0, shell: shell.clone(), cwd: String::new(), command: cmd };
                if db.append(&e).is_ok() {
                    added += 1;
                }
            }
            let _ = writeln!(out, "aehist : {added} commande(s) importée(s) depuis {}", file.display());
        }
        Some("-h" | "--help") => return usage(),
        _ => {
            let mut query = String::new();
            let mut shell = None;
            let mut i = 0;
            while i < args.len() {
                match args[i].as_str() {
                    "--query" => {
                        query = args.get(i + 1).cloned().unwrap_or_default();
                        i += 1;
                    }
                    "--shell" => {
                        shell = args.get(i + 1).cloned();
                        i += 1;
                    }
                    _ => return usage(),
                }
                i += 1;
            }
            match pick(db.load(), &query, shell.as_deref()) {
                Ok(Some(c)) => {
                    let _ = write!(out, "{c}");
                }
                Ok(None) => return ExitCode::from(1),
                Err(e) => {
                    eprintln!("aehist : {e}");
                    return ExitCode::from(1);
                }
            }
        }
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(cmd: &str, code: i32, ts: u64) -> HistEntry {
        HistEntry { ts, code: Some(code), duration_ms: 0, shell: "zsh".into(), cwd: "/p".into(), command: cmd.into() }
    }

    #[test]
    fn distinct_keeps_latest_and_counts() {
        let list = vec![e("ls", 0, 1), e("make", 2, 2), e("ls", 1, 3)];
        let d = distinct(&list);
        assert_eq!(d.len(), 2);
        assert_eq!(d[0].last.ts, 3);
        assert_eq!(d[0].count, 2);
        assert_eq!(d[0].failures, 1);
        assert_eq!(d[1].last.command, "make");
    }

    #[test]
    fn stats_render() {
        let mut buf = Vec::new();
        stats(&[e("git status", 0, 3_600), e("git push", 1, 7_200), e("ls", 0, 10)], &mut buf).unwrap();
        let s = aether_cli::strip_ansi(&String::from_utf8(buf).unwrap());
        assert!(s.contains("3 commandes"), "{s}");
        assert!(s.contains("réussite : 66 %"), "{s}");
        assert!(s.contains("git "), "{s}");
    }
}
