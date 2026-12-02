//! `aejson` : explorer un JSON en arbre repliable.
//!
//! `aejson fichier.json` ou `commande | aejson`. Entrée replie ou déplie,
//! ← → pour fermer / ouvrir, `/` cherche (clés et valeurs), `y` copie la
//! valeur, `p` copie son chemin (`.users[0].name`), `E` / `C` ouvrent ou
//! ferment tout.
//!
//! Hors terminal (`aejson f.json > joli.json`), ou avec `--print`, le JSON
//! est simplement réindenté. `aejson f.json .users[0]` n'affiche que ce chemin.

use aether_cli::json::{self, key_segment, pretty, scalar, Colors, Json};
use aether_cli::tui::{bold, fg, highlight, Palette, Screen};
use aether_cli::widgets::{self, draw_box, header, help_lines, key_within, keys_bar, Edit, LineEdit, List};
use aether_cli::fit;
use crossterm::event::KeyCode;
use std::collections::HashSet;
use std::io::{IsTerminal, Read};
use std::process::ExitCode;
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Kind {
    Leaf,
    Open,
    Closed,
    End,
}

struct Row<'a> {
    depth: usize,
    /// Clé (objet) ou index (tableau) ; None pour la racine.
    label: Option<String>,
    path: String,
    node: &'a Json,
    kind: Kind,
    /// Dernier élément de son parent (pas de virgule).
    last: bool,
}

/// Lignes visibles ; `open` = chemins dépliés (None : tout déplié, pour la recherche).
fn flatten<'a>(root: &'a Json, open: Option<&HashSet<String>>) -> Vec<Row<'a>> {
    let mut out = Vec::new();
    walk(root, None, String::new(), 0, true, open, &mut out);
    out
}

fn walk<'a>(node: &'a Json, label: Option<String>, path: String, depth: usize, last: bool, open: Option<&HashSet<String>>, out: &mut Vec<Row<'a>>) {
    if !node.is_container() || node.children() == 0 {
        out.push(Row { depth, label, path, node, kind: Kind::Leaf, last });
        return;
    }
    let is_open = open.is_none_or(|o| o.contains(&path));
    out.push(Row { depth, label, path: path.clone(), node, kind: if is_open { Kind::Open } else { Kind::Closed }, last });
    if !is_open {
        return;
    }
    match node {
        Json::Obj(o) => {
            for (i, (k, v)) in o.iter().enumerate() {
                walk(v, Some(k.clone()), format!("{path}{}", key_segment(k)), depth + 1, i + 1 == o.len(), open, out);
            }
        }
        Json::Arr(a) => {
            for (i, v) in a.iter().enumerate() {
                walk(v, Some(i.to_string()), format!("{path}[{i}]"), depth + 1, i + 1 == a.len(), open, out);
            }
        }
        _ => {}
    }
    out.push(Row { depth, label: None, path: path.clone(), node, kind: Kind::End, last });
}

/// Tous les chemins de conteneurs (pour « tout déplier »).
fn all_containers(root: &Json) -> HashSet<String> {
    flatten(root, None).into_iter().filter(|r| r.kind == Kind::Open).map(|r| r.path).collect()
}

/// Chemins des conteneurs parents de `path` (`.a.b[2]` → "", ".a", ".a.b").
fn ancestors(root: &Json, path: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut cur = root;
    let mut p = String::new();
    for seg in segments(path).unwrap_or_default() {
        let next = match (&seg, cur) {
            (Seg::Key(k), Json::Obj(o)) => {
                p.push_str(&key_segment(k));
                o.iter().find(|(kk, _)| kk == k).map(|(_, v)| v)
            }
            (Seg::Index(i), Json::Arr(a)) => {
                p.push_str(&format!("[{i}]"));
                a.get(*i)
            }
            _ => None,
        };
        let Some(n) = next else { break };
        cur = n;
        if cur.is_container() {
            out.push(p.clone());
        }
    }
    out
}

#[derive(Debug, PartialEq)]
enum Seg {
    Key(String),
    Index(usize),
}

/// `.users[0]["a b"].name` → segments.
fn segments(path: &str) -> Option<Vec<Seg>> {
    let mut out = Vec::new();
    let s: Vec<char> = path.chars().collect();
    let mut i = 0;
    while i < s.len() {
        match s[i] {
            '.' => {
                i += 1;
                let start = i;
                while i < s.len() && s[i] != '.' && s[i] != '[' {
                    i += 1;
                }
                if i > start {
                    out.push(Seg::Key(s[start..i].iter().collect()));
                }
            }
            '[' => {
                let close = s[i..].iter().position(|&c| c == ']')? + i;
                let inner: String = s[i + 1..close].iter().collect();
                if inner.starts_with('"') {
                    match json::parse(&inner).ok()? {
                        Json::Str(k) => out.push(Seg::Key(k)),
                        _ => return None,
                    }
                } else {
                    out.push(Seg::Index(inner.trim().parse().ok()?));
                }
                i = close + 1;
            }
            _ => return None,
        }
    }
    Some(out)
}

fn get<'a>(root: &'a Json, path: &str) -> Option<&'a Json> {
    let mut cur = root;
    for seg in segments(path)? {
        cur = match (seg, cur) {
            (Seg::Key(k), Json::Obj(o)) => &o.iter().find(|(kk, _)| *kk == k)?.1,
            (Seg::Index(i), Json::Arr(a)) => a.get(i)?,
            _ => return None,
        };
    }
    Some(cur)
}

fn row_matches(r: &Row, q: &str) -> bool {
    if r.kind == Kind::End {
        return false;
    }
    let q = q.to_lowercase();
    r.label.as_ref().is_some_and(|l| l.to_lowercase().contains(&q))
        || match r.node {
            Json::Str(s) => s.to_lowercase().contains(&q),
            Json::Num(n) => n.contains(&q),
            Json::Bool(b) => b.to_string() == q,
            Json::Null => q == "null",
            _ => false,
        }
}

const HELP: &[(&str, &str)] = &[
    ("↑ ↓ j k", "se déplacer"),
    ("Entrée Espace", "replier / déplier"),
    ("→ l", "déplier"),
    ("← h", "replier ou remonter au parent"),
    ("E / C", "tout déplier / tout replier"),
    ("/ n N", "chercher, suivant, précédent"),
    ("y", "copier la valeur (JSON)"),
    ("p", "copier le chemin (.a.b[0])"),
    ("q Échap", "quitter"),
];

fn run(root: &Json, title: &str) -> std::io::Result<()> {
    let pal = Palette::current();
    let colors = Colors::from(&pal);
    let total = flatten(root, None).len();
    let mut open: HashSet<String> = if total < 2000 {
        all_containers(root)
    } else {
        // Gros fichier : seulement les deux premiers niveaux.
        flatten(root, None).into_iter().filter(|r| r.kind == Kind::Open && r.depth < 2).map(|r| r.path).collect()
    };
    let mut list = List::default();
    let mut search: Option<LineEdit> = None;
    let mut query = String::new();
    let mut message = String::new();
    let mut help = false;
    let mut screen = Screen::enter()?;
    screen.clear()?;
    loop {
        let rows_v = flatten(root, Some(&open));
        let (cols, rows) = aether_cli::tui::size();
        let h = rows.saturating_sub(2).max(1);
        list.clamp(rows_v.len(), h);
        let cur_path = rows_v.get(list.sel).map(|r| r.path.clone()).unwrap_or_default();
        screen.begin()?;
        let shown_path = if cur_path.is_empty() { ".".to_string() } else { cur_path.clone() };
        screen.line(0, 0, &header(&pal, "aejson", &format!("{} {}", bold(&pal.text, title), fg(&pal.info, &shown_path)), &format!("{total} nœuds"), cols))?;
        for i in 0..h {
            let y = (i + 1) as u16;
            let Some(r) = rows_v.get(list.top + i) else {
                screen.line(0, y, "")?;
                continue;
            };
            let indent = "  ".repeat(r.depth);
            let in_arr = r.label.as_ref().is_some_and(|l| l.parse::<usize>().is_ok());
            let label = match &r.label {
                Some(l) if in_arr => fg(&pal.muted, &format!("{l}: ")),
                Some(l) => format!("{}{}", fg(&pal.accent, &json::quote(l)), fg(&pal.muted, ": ")),
                None => String::new(),
            };
            let comma = if r.last { "" } else { "," };
            let (arrow, body) = match r.kind {
                Kind::Leaf => ("  ", format!("{}{}", scalar(r.node, Some(&colors)), fg(&pal.muted, comma))),
                Kind::Open => ("▾ ", fg(&pal.muted, if matches!(r.node, Json::Obj(_)) { "{" } else { "[" })),
                Kind::Closed => {
                    let (o, c) = if matches!(r.node, Json::Obj(_)) { ("{", "}") } else { ("[", "]") };
                    ("▸ ", fg(&pal.muted, &format!("{o} … {} {c}{comma}", r.node.children())))
                }
                Kind::End => ("  ", fg(&pal.muted, &format!("{}{comma}", if matches!(r.node, Json::Obj(_)) { "}" } else { "]" }))),
            };
            let label = if r.kind == Kind::End { String::new() } else { label };
            let hit = !query.is_empty() && row_matches(r, &query);
            let mark = if hit { bold(&pal.warn, "•") } else { " ".into() };
            let line = format!("{mark}{indent}{}{label}{body}", fg(&pal.muted, arrow));
            if list.top + i == list.sel {
                screen.line(0, y, &highlight(&pal.selection, &fit(&line, cols.saturating_sub(1)), cols.saturating_sub(1)))?;
            } else {
                screen.line(0, y, &fit(&line, cols.saturating_sub(1)))?;
            }
        }
        let foot = if let Some(e) = &search {
            screen.show_cursor_at(e.cursor_col("Chercher : "), (rows - 1) as u16)?;
            format!("{}{}", bold(&pal.accent, "Chercher : "), e.text)
        } else if !message.is_empty() {
            fg(&pal.warn, &message)
        } else {
            keys_bar(&pal, &[("Entrée", "replier"), ("/", "chercher"), ("y", "copier"), ("p", "chemin"), ("E/C", "tout"), ("?", "aide"), ("q", "quitter")], cols)
        };
        screen.line(0, (rows - 1) as u16, &fit(&foot, cols.saturating_sub(1)))?;
        if help {
            draw_box(&mut screen, &pal, "aejson — touches", &help_lines(&pal, HELP), 56)?;
        }
        screen.end()?;

        let Some(k) = key_within(Duration::from_secs(1))? else { continue };
        if help {
            help = false;
            screen.clear()?;
            continue;
        }
        // Va à la correspondance suivante (ou précédente), en dépliant ses parents.
        let jump = |forward: bool, open: &mut HashSet<String>, list: &mut List, query: &str| -> String {
            let all = flatten(root, None);
            let here = all.iter().position(|r| r.path == cur_path && r.kind != Kind::End).unwrap_or(0);
            let n = all.len();
            let found = (1..=n).map(|d| if forward { (here + d) % n } else { (here + n - d) % n }).find(|&i| row_matches(&all[i], query));
            let Some(i) = found else { return format!("« {query} » introuvable.") };
            let target = all[i].path.clone();
            for a in ancestors(root, &target) {
                if a != target {
                    open.insert(a);
                }
            }
            let vis = flatten(root, Some(open));
            list.sel = vis.iter().position(|r| r.path == target && r.kind != Kind::End).unwrap_or(0);
            let count = all.iter().filter(|r| row_matches(r, query)).count();
            format!("{count} correspondance(s) · n / N pour naviguer")
        };
        if let Some(mut e) = search.take() {
            match e.handle(&k) {
                Edit::Cancel => {}
                Edit::Submit => {
                    query = e.text.clone();
                    if !query.is_empty() {
                        message = jump(true, &mut open, &mut list, &query);
                    }
                }
                Edit::Continue => search = Some(e),
            }
            continue;
        }
        message.clear();
        if list.nav(k.code, rows_v.len(), h) {
            continue;
        }
        let Some(r) = rows_v.get(list.sel) else {
            if matches!(k.code, KeyCode::Char('q') | KeyCode::Esc) {
                return Ok(());
            }
            continue;
        };
        match k.code {
            KeyCode::Char('q') => return Ok(()),
            KeyCode::Esc if !query.is_empty() => query.clear(),
            KeyCode::Esc => return Ok(()),
            _ if widgets::is_ctrl_c(&k) => return Ok(()),
            KeyCode::Char('?') => help = true,
            KeyCode::Enter | KeyCode::Char(' ') => match r.kind {
                Kind::Open | Kind::End => {
                    open.remove(&r.path);
                    let p = r.path.clone();
                    list.sel = flatten(root, Some(&open)).iter().position(|x| x.path == p).unwrap_or(list.sel);
                }
                Kind::Closed => {
                    open.insert(r.path.clone());
                }
                Kind::Leaf => {}
            },
            KeyCode::Right | KeyCode::Char('l') => match r.kind {
                Kind::Closed => {
                    open.insert(r.path.clone());
                }
                Kind::Open => list.sel += 1,
                _ => {}
            },
            KeyCode::Left | KeyCode::Char('h') => {
                if r.kind == Kind::Open {
                    open.remove(&r.path);
                } else {
                    // Remonte au parent.
                    let parents = ancestors(root, &r.path);
                    let parent = parents.iter().rev().find(|p| **p != r.path).cloned().unwrap_or_default();
                    list.sel = rows_v.iter().position(|x| x.path == parent && x.kind != Kind::End).unwrap_or(0);
                }
            }
            KeyCode::Char('E') => open = all_containers(root),
            KeyCode::Char('C') => {
                open = HashSet::from([String::new()]);
                list = List::default();
            }
            KeyCode::Char('/') => search = Some(LineEdit::new(&query)),
            KeyCode::Char('n') if !query.is_empty() => message = jump(true, &mut open, &mut list, &query),
            KeyCode::Char('N') if !query.is_empty() => message = jump(false, &mut open, &mut list, &query),
            KeyCode::Char('y') => {
                let text = match r.node {
                    Json::Str(s) => s.clone(),
                    n => pretty(n, None),
                };
                widgets::copy_osc52(&text);
                message = format!("Valeur copiée ({} caractères).", text.chars().count());
            }
            KeyCode::Char('p') => {
                let p = if r.path.is_empty() { ".".to_string() } else { r.path.clone() };
                widgets::copy_osc52(&p);
                message = format!("Chemin copié : {p}");
            }
            _ => {}
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("usage : aejson [fichier] [chemin]      explorer un JSON (ou : commande | aejson)");
        println!("        aejson --print [fichier]       réindenter en couleurs");
        println!("chemin : .users[0].name");
        return ExitCode::SUCCESS;
    }
    let force_print = args.iter().any(|a| a == "--print" || a == "-p");
    let rest: Vec<&String> = args.iter().filter(|a| !a.starts_with("--") && a.as_str() != "-p").collect();
    let (file, path) = match rest.as_slice() {
        [p] if p.starts_with('.') || p.starts_with('[') => (None, Some(p.as_str())),
        [f] => (Some(f.as_str()), None),
        [f, p, ..] => (Some(f.as_str()), Some(p.as_str())),
        [] => (None, None),
    };
    let text = match file {
        Some(f) => match std::fs::read_to_string(f) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("aejson : {f} : {e}");
                return ExitCode::from(2);
            }
        },
        None if !std::io::stdin().is_terminal() => {
            let mut s = String::new();
            if let Err(e) = std::io::stdin().read_to_string(&mut s) {
                eprintln!("aejson : {e}");
                return ExitCode::from(2);
            }
            s
        }
        None => {
            eprintln!("usage : aejson <fichier>  ou  commande | aejson");
            return ExitCode::from(2);
        }
    };
    let root = match json::parse(&text) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("aejson : JSON invalide : {e}");
            if let Some(l) = text.lines().nth(e.line.saturating_sub(1)) {
                eprintln!("  {l}");
                eprintln!("  {}^", " ".repeat(e.col.saturating_sub(1)));
            }
            return ExitCode::from(1);
        }
    };
    let root = match path {
        Some(p) => match get(&root, p) {
            Some(v) => v.clone(),
            None => {
                eprintln!("aejson : chemin {p} introuvable");
                return ExitCode::from(1);
            }
        },
        None => root,
    };
    let title = file.unwrap_or("entrée standard").to_string();
    let tty = std::io::stdout().is_terminal();
    if force_print || !tty || path.is_some() {
        let pal = Palette::current();
        let colors = Colors::from(&pal);
        let text = match (&root, path.is_some(), tty) {
            // Une chaîne demandée par son chemin s'affiche telle quelle (pratique dans un script).
            (Json::Str(s), true, _) => s.clone(),
            (_, _, true) => pretty(&root, Some(&colors)),
            _ => pretty(&root, None),
        };
        println!("{text}");
        return ExitCode::SUCCESS;
    }
    match run(&root, &title) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("aejson : {e}");
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doc() -> Json {
        json::parse(r#"{"users": [{"name": "Ana", "tags": ["a"]}, {"name": "Bo"}], "a b": {"x": null}, "n": 3}"#).unwrap()
    }

    #[test]
    fn flatten_and_collapse() {
        let d = doc();
        let all = flatten(&d, None);
        assert_eq!(all.first().unwrap().kind, Kind::Open);
        assert_eq!(all.last().unwrap().kind, Kind::End);
        assert!(all.iter().any(|r| r.path == ".users[0].tags[0]"));
        let open = HashSet::from([String::new()]);
        let top = flatten(&d, Some(&open));
        assert_eq!(top.len(), 5);
        assert_eq!(top[1].kind, Kind::Closed);
        assert_eq!(top[2].path, "[\"a b\"]");
    }

    #[test]
    fn paths() {
        let d = doc();
        assert_eq!(get(&d, ".users[1].name"), Some(&Json::Str("Bo".into())));
        assert_eq!(get(&d, "[\"a b\"].x"), Some(&Json::Null));
        assert_eq!(get(&d, ".nope"), None);
        assert_eq!(ancestors(&d, ".users[0].tags[0]"), ["", ".users", ".users[0]", ".users[0].tags"]);
        assert_eq!(segments(".a[2][\"b.c\"]").unwrap(), vec![Seg::Key("a".into()), Seg::Index(2), Seg::Key("b.c".into())]);
    }

    #[test]
    fn search_matches() {
        let d = doc();
        let all = flatten(&d, None);
        let hits: Vec<_> = all.iter().filter(|r| row_matches(r, "bo")).map(|r| r.path.clone()).collect();
        assert_eq!(hits, [".users[1].name"]);
    }
}
