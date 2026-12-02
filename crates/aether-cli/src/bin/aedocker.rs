//! `aedocker` : conteneurs et images Docker (ou Podman) sans retenir les commandes.
//!
//! Tab passe des conteneurs aux images. Sur un conteneur : `s` démarre ou
//! arrête, `r` redémarre, `l` montre les journaux (suivis en direct), `e`
//! ouvre un shell dedans, `d` le supprime (confirmation). Sur une image :
//! `d` la supprime. La liste se met à jour toute seule.

use aether_cli::tui::{bold, fg, highlight, Palette, Screen};
use aether_cli::widgets::{self, capture, draw_box, header, help_lines, key_within, keys_bar, Wait};
use aether_cli::widgets::List;
use aether_cli::{fit, strip_ansi};
use crossterm::event::KeyCode;
use serde_json::Value;
use std::process::{Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq)]
struct Container {
    id: String,
    name: String,
    image: String,
    status: String,
    state: String,
    ports: String,
}

impl Container {
    fn running(&self) -> bool {
        self.state == "running" || self.status.starts_with("Up")
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Image {
    id: String,
    name: String,
    size: String,
    created: String,
}

/// Valeur texte d'un champ (les tableaux de Podman sont joints).
fn field(v: &Value, k: &str) -> String {
    match v.get(k) {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(a)) => a.iter().map(|x| x.as_str().map(String::from).unwrap_or_else(|| x.to_string())).collect::<Vec<_>>().join(", "),
        Some(Value::Null) | None => String::new(),
        Some(o) => o.to_string(),
    }
}

fn parse_ps(text: &str) -> Vec<Container> {
    text.lines()
        .filter_map(|l| serde_json::from_str::<Value>(l.trim()).ok())
        .map(|v| Container {
            id: field(&v, "ID").chars().take(12).collect(),
            name: field(&v, "Names"),
            image: field(&v, "Image"),
            status: field(&v, "Status"),
            state: field(&v, "State").to_lowercase(),
            ports: short_ports(&field(&v, "Ports")),
        })
        .collect()
}

fn parse_images(text: &str) -> Vec<Image> {
    text.lines()
        .filter_map(|l| serde_json::from_str::<Value>(l.trim()).ok())
        .map(|v| {
            let (repo, tag) = (field(&v, "Repository"), field(&v, "Tag"));
            Image {
                id: field(&v, "ID").trim_start_matches("sha256:").chars().take(12).collect(),
                name: if tag.is_empty() || tag == "<none>" { repo } else { format!("{repo}:{tag}") },
                size: field(&v, "Size"),
                created: field(&v, "CreatedSince"),
            }
        })
        .collect()
}

/// « 0.0.0.0:8080->80/tcp, :::8080->80/tcp » → « 8080→80 ».
fn short_ports(p: &str) -> String {
    let mut out: Vec<String> = Vec::new();
    for part in p.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let s = match part.split_once("->") {
            Some((host, cont)) => format!("{}→{}", host.rsplit(':').next().unwrap_or(host), cont.trim_end_matches("/tcp")),
            None => part.trim_end_matches("/tcp").to_string(),
        };
        if !out.contains(&s) {
            out.push(s);
        }
    }
    out.join(" ")
}

/// Traduction courte de « Up 3 hours », « Exited (0) 2 days ago »…
fn status_fr(s: &str) -> String {
    let t = s
        .replace("Up ", "actif depuis ")
        .replace("Exited ", "arrêté ")
        .replace("Created", "créé")
        .replace("Restarting", "redémarre")
        .replace("Paused", "en pause")
        .replace(" ago", "")
        .replace("About an hour", "1 heure")
        .replace("About a minute", "1 minute")
        .replace("Less than a second", "1 seconde");
    let t = [("seconds", "s"), ("second", "s"), ("minutes", "min"), ("minute", "min"), ("hours", "h"), ("hour", "h"), ("days", "j"), ("day", "j"), ("weeks", "sem."), ("week", "sem."), ("months", "mois"), ("month", "mois")]
        .iter()
        .fold(t, |acc, (en, fr)| acc.replace(&format!(" {en}"), &format!(" {fr}")));
    t.replace("(healthy)", "(sain)").replace("(unhealthy)", "(malade)")
}

#[derive(Clone, Copy, PartialEq)]
enum Tab {
    Containers,
    Images,
}

enum Confirm {
    RmContainer(String),
    RmImage(String),
}

struct Logs {
    name: String,
    lines: Vec<String>,
    scroll: usize,
    follow: bool,
    last: Instant,
}

const HELP: &[(&str, &str)] = &[
    ("Tab", "conteneurs ↔ images"),
    ("s", "démarrer / arrêter"),
    ("r", "redémarrer"),
    ("l", "journaux (f : suivre, Échap : retour)"),
    ("e", "shell dans le conteneur"),
    ("d", "supprimer (confirmation)"),
    ("a", "afficher aussi les conteneurs arrêtés"),
    ("c", "copier l'identifiant"),
    ("q Échap", "quitter"),
];

fn tool() -> Option<&'static str> {
    ["docker", "podman"].into_iter().find(|t| Command::new(t).arg("--version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success()))
}

fn load(bin: &str, all: bool) -> (Result<Vec<Container>, String>, Result<Vec<Image>, String>) {
    let mut args = vec!["ps", "--format", "{{json .}}"];
    if all {
        args.insert(1, "-a");
    }
    let c = capture(bin, &args).map(|t| parse_ps(&t));
    let i = capture(bin, &["images", "--format", "{{json .}}"]).map(|t| parse_images(&t));
    (c, i)
}

fn fetch_logs(bin: &str, name: &str) -> Vec<String> {
    match Command::new(bin).args(["logs", "--tail", "800", name]).stdin(Stdio::null()).output() {
        Ok(o) => {
            // Le conteneur écrit sur ses deux sorties : on les mélange (ordre approximatif).
            let mut t = String::from_utf8_lossy(&o.stdout).into_owned();
            t.push_str(&String::from_utf8_lossy(&o.stderr));
            t.lines().map(|l| strip_ansi(l).replace('\t', "    ")).collect()
        }
        Err(e) => vec![format!("impossible de lire les journaux : {e}")],
    }
}

fn level_color<'a>(pal: &'a Palette, line: &str) -> &'a str {
    let u = line.to_uppercase();
    if u.contains("ERROR") || u.contains("FATAL") || u.contains("PANIC") || u.contains("EXCEPTION") {
        &pal.bad
    } else if u.contains("WARN") {
        &pal.warn
    } else {
        &pal.text
    }
}

fn run(bin: &'static str) -> std::io::Result<()> {
    let pal = Palette::current();
    let mut all = true;
    let (mut containers, mut images) = load(bin, all);
    let mut last = Instant::now();
    let mut tab = Tab::Containers;
    let mut lists = [List::default(), List::default()];
    let mut confirm: Option<Confirm> = None;
    let mut logs: Option<Logs> = None;
    let mut message = String::new();
    let mut help = false;
    let mut screen = Screen::enter()?;
    screen.clear()?;
    loop {
        let (cols, rows) = aether_cli::tui::size();
        let h = rows.saturating_sub(4).max(1);

        if let Some(lg) = logs.as_mut() {
            if lg.follow && lg.last.elapsed() > Duration::from_secs(2) {
                lg.lines = fetch_logs(bin, &lg.name);
                lg.last = Instant::now();
            }
            let view_h = rows.saturating_sub(2).max(1);
            let max_scroll = lg.lines.len().saturating_sub(view_h);
            if lg.follow {
                lg.scroll = max_scroll;
            }
            lg.scroll = lg.scroll.min(max_scroll);
            screen.begin()?;
            let right = format!("{} lignes · {}", lg.lines.len(), if lg.follow { "suivi en direct" } else { "en pause" });
            screen.line(0, 0, &header(&pal, "aedocker", &bold(&pal.text, &format!("journaux de {}", lg.name)), &right, cols))?;
            for r in 0..view_h {
                let l = lg.lines.get(lg.scroll + r).map(|l| fg(level_color(&pal, l), &fit(l, cols.saturating_sub(1)))).unwrap_or_default();
                screen.line(0, (r + 1) as u16, &l)?;
            }
            screen.line(0, (rows - 1) as u16, &keys_bar(&pal, &[("↑↓ PgPréc PgSuiv", "défiler"), ("f", "suivre"), ("G", "fin"), ("Échap", "retour")], cols))?;
            screen.end()?;
            let Some(k) = key_within(Duration::from_millis(400))? else { continue };
            match k.code {
                KeyCode::Esc | KeyCode::Char('q') => {
                    logs = None;
                    screen.clear()?;
                }
                KeyCode::Char('f') => lg.follow = !lg.follow,
                KeyCode::Up | KeyCode::Char('k') => {
                    lg.follow = false;
                    lg.scroll = lg.scroll.saturating_sub(1);
                }
                KeyCode::Down | KeyCode::Char('j') => lg.scroll += 1,
                KeyCode::PageUp => {
                    lg.follow = false;
                    lg.scroll = lg.scroll.saturating_sub(view_h);
                }
                KeyCode::PageDown => lg.scroll += view_h,
                KeyCode::Char('g') | KeyCode::Home => {
                    lg.follow = false;
                    lg.scroll = 0;
                }
                KeyCode::Char('G') | KeyCode::End => lg.follow = true,
                _ if widgets::is_ctrl_c(&k) => return Ok(()),
                _ => {}
            }
            continue;
        }

        if last.elapsed() > Duration::from_secs(2) && confirm.is_none() {
            (containers, images) = load(bin, all);
            last = Instant::now();
        }
        let ti = tab as usize;
        let len = match tab {
            Tab::Containers => containers.as_ref().map(Vec::len).unwrap_or(0),
            Tab::Images => images.as_ref().map(Vec::len).unwrap_or(0),
        };
        lists[ti].clamp(len, h.saturating_sub(1));
        let list = lists[ti];
        screen.begin()?;
        let tabs = [("Conteneurs", Tab::Containers), ("Images", Tab::Images)]
            .iter()
            .map(|(n, t)| if *t == tab { bold(&pal.accent, &format!("[{n}]")) } else { fg(&pal.muted, &format!(" {n} ")) })
            .collect::<Vec<_>>()
            .join(" ");
        let running = containers.as_ref().map(|c| c.iter().filter(|c| c.running()).count()).unwrap_or(0);
        let right = format!("{bin} · {running} actif(s)");
        screen.line(0, 0, &header(&pal, "aedocker", &tabs, &right, cols))?;
        let err = match tab {
            Tab::Containers => containers.as_ref().err(),
            Tab::Images => images.as_ref().err(),
        };
        match tab {
            Tab::Containers => {
                let w_name = (cols / 4).clamp(12, 28);
                let w_img = (cols / 4).clamp(12, 30);
                screen.line(0, 1, &bold(&pal.muted, &format!("    {} {} {} {}", fit("NOM", w_name), fit("IMAGE", w_img), fit("ÉTAT", 22), "PORTS")))?;
                let items = containers.as_deref().unwrap_or(&[]);
                for r in 0..h.saturating_sub(1) {
                    let y = (r + 2) as u16;
                    let Some(c) = items.get(list.top + r) else {
                        screen.line(0, y, &if r == 0 && items.is_empty() { fg(&pal.muted, &format!("  {}", err.cloned().unwrap_or_else(|| "aucun conteneur".into()))) } else { String::new() })?;
                        continue;
                    };
                    let dot = if c.running() { fg(&pal.ok, "●") } else if c.state == "exited" { fg(&pal.muted, "○") } else { fg(&pal.warn, "◐") };
                    let line = format!("{dot} {} {} {} {}", bold(&pal.text, &fit(&c.name, w_name)), fg(&pal.muted, &fit(&c.image, w_img)), fg(if c.running() { &pal.ok } else { &pal.muted }, &fit(&status_fr(&c.status), 22)), fg(&pal.info, &c.ports));
                    if list.top + r == list.sel {
                        screen.line(0, y, &highlight(&pal.selection, &format!("{}{}", bold(&pal.accent, "▌ "), fit(&line, cols.saturating_sub(4))), cols.saturating_sub(1)))?;
                    } else {
                        screen.line(0, y, &format!("  {}", fit(&line, cols.saturating_sub(3))))?;
                    }
                }
            }
            Tab::Images => {
                let w = (cols / 2).clamp(20, 50);
                screen.line(0, 1, &bold(&pal.muted, &format!("  {} {} {} {}", fit("IMAGE", w), fit("ID", 13), fit("TAILLE", 10), "CRÉÉE")))?;
                let items = images.as_deref().unwrap_or(&[]);
                for r in 0..h.saturating_sub(1) {
                    let y = (r + 2) as u16;
                    let Some(i) = items.get(list.top + r) else {
                        screen.line(0, y, &if r == 0 && items.is_empty() { fg(&pal.muted, &format!("  {}", err.cloned().unwrap_or_else(|| "aucune image".into()))) } else { String::new() })?;
                        continue;
                    };
                    let line = format!("{} {} {} {}", bold(&pal.text, &fit(&i.name, w)), fg(&pal.muted, &fit(&i.id, 13)), fit(&i.size, 10), fg(&pal.muted, &i.created));
                    if list.top + r == list.sel {
                        screen.line(0, y, &highlight(&pal.selection, &format!("{}{}", bold(&pal.accent, "▌ "), fit(&line, cols.saturating_sub(4))), cols.saturating_sub(1)))?;
                    } else {
                        screen.line(0, y, &format!("  {}", fit(&line, cols.saturating_sub(3))))?;
                    }
                }
            }
        }
        let foot = match &confirm {
            Some(Confirm::RmContainer(n)) => bold(&pal.bad, &format!("Supprimer le conteneur {n} (il sera arrêté) ? o / n")),
            Some(Confirm::RmImage(n)) => bold(&pal.bad, &format!("Supprimer l'image {n} ? o / n")),
            None if !message.is_empty() => fg(&pal.warn, &message),
            None if tab == Tab::Containers => keys_bar(&pal, &[("Tab", "images"), ("s", "démarrer/arrêter"), ("r", "redémarrer"), ("l", "journaux"), ("e", "shell"), ("d", "supprimer"), ("?", "aide"), ("q", "quitter")], cols),
            None => keys_bar(&pal, &[("Tab", "conteneurs"), ("d", "supprimer"), ("c", "copier l'id"), ("q", "quitter")], cols),
        };
        screen.line(0, (rows - 2) as u16, "")?;
        screen.line(0, (rows - 1) as u16, &fit(&foot, cols.saturating_sub(1)))?;
        if help {
            draw_box(&mut screen, &pal, "aedocker — touches", &help_lines(&pal, HELP), 60)?;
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
                let r = match &c {
                    Confirm::RmContainer(n) => capture(bin, &["rm", "-f", n]),
                    Confirm::RmImage(n) => capture(bin, &["rmi", n]),
                };
                message = match r {
                    Ok(_) => "Supprimé.".into(),
                    Err(e) => e.lines().next().unwrap_or("échec").to_string(),
                };
                (containers, images) = load(bin, all);
                last = Instant::now();
            } else {
                message = "Annulé.".into();
            }
            continue;
        }
        message.clear();
        if lists[ti].nav(k.code, len, h.saturating_sub(1)) {
            continue;
        }
        match k.code {
            KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
            _ if widgets::is_ctrl_c(&k) => return Ok(()),
            KeyCode::Tab | KeyCode::BackTab => tab = if tab == Tab::Containers { Tab::Images } else { Tab::Containers },
            KeyCode::Char('?') => help = true,
            KeyCode::Char('a') => {
                all = !all;
                (containers, images) = load(bin, all);
                message = if all { "Tous les conteneurs.".into() } else { "Conteneurs actifs seulement.".into() };
            }
            _ => match tab {
                Tab::Containers => {
                    let Some(c) = containers.as_ref().ok().and_then(|v| v.get(list.sel)).cloned() else { continue };
                    let act = |verb: &str| match capture(bin, &[verb, &c.name]) {
                        Ok(_) => String::new(),
                        Err(e) => e.lines().next().unwrap_or("échec").to_string(),
                    };
                    match k.code {
                        KeyCode::Char('s') => {
                            let verb = if c.running() { "stop" } else { "start" };
                            message = format!("{} {}…", if verb == "stop" { "Arrêt de" } else { "Démarrage de" }, c.name);
                            screen.begin()?;
                            screen.line(0, (rows - 1) as u16, &fg(&pal.warn, &message))?;
                            screen.end()?;
                            let e = act(verb);
                            message = if e.is_empty() { format!("{} {}.", c.name, if verb == "stop" { "arrêté" } else { "démarré" }) } else { e };
                        }
                        KeyCode::Char('r') => {
                            let e = act("restart");
                            message = if e.is_empty() { format!("{} redémarré.", c.name) } else { e };
                        }
                        KeyCode::Char('d') | KeyCode::Delete => confirm = Some(Confirm::RmContainer(c.name.clone())),
                        KeyCode::Char('l') | KeyCode::Enter => {
                            logs = Some(Logs { lines: fetch_logs(bin, &c.name), name: c.name.clone(), scroll: usize::MAX, follow: true, last: Instant::now() });
                            screen.clear()?;
                        }
                        KeyCode::Char('e') => {
                            if !c.running() {
                                message = "Le conteneur est arrêté : s pour le démarrer.".into();
                            } else {
                                let args: Vec<String> = ["exec", "-it", &c.name, "sh", "-c", "command -v bash >/dev/null && exec bash || exec sh"].iter().map(|s| s.to_string()).collect();
                                if let Err(e) = widgets::run_outside(&mut screen, bin, &args, None, Wait::OnError) {
                                    message = e;
                                }
                            }
                        }
                        KeyCode::Char('c') => {
                            widgets::copy_osc52(&c.id);
                            message = format!("Identifiant {} copié.", c.id);
                        }
                        _ => continue,
                    }
                    (containers, images) = load(bin, all);
                    last = Instant::now();
                }
                Tab::Images => {
                    let Some(i) = images.as_ref().ok().and_then(|v| v.get(list.sel)).cloned() else { continue };
                    match k.code {
                        KeyCode::Char('d') | KeyCode::Delete => confirm = Some(Confirm::RmImage(if i.name.contains("<none>") { i.id.clone() } else { i.name.clone() })),
                        KeyCode::Char('c') => {
                            widgets::copy_osc52(&i.id);
                            message = format!("Identifiant {} copié.", i.id);
                        }
                        _ => {}
                    }
                }
            },
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if !args.is_empty() {
        println!("usage : aedocker    conteneurs et images (Docker ou Podman)");
        return if matches!(args[0].as_str(), "-h" | "--help") { ExitCode::SUCCESS } else { ExitCode::from(2) };
    }
    let Some(bin) = tool() else {
        eprintln!("aedocker : ni docker ni podman n'est installé (ou le service Docker n'est pas lancé).");
        return ExitCode::from(1);
    };
    match run(bin) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("aedocker : {e}");
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_docker_json() {
        let ps = r#"{"Command":"\"docker-entrypoint.s…\"","ID":"a1b2c3d4e5f6a7b8","Image":"postgres:16","Names":"db","Ports":"0.0.0.0:5432->5432/tcp, :::5432->5432/tcp","State":"running","Status":"Up 3 hours (healthy)"}
{"ID":"ffff","Image":"nginx","Names":["web"],"Ports":"","State":"exited","Status":"Exited (0) 2 days ago"}"#;
        let c = parse_ps(ps);
        assert_eq!(c.len(), 2);
        assert_eq!((c[0].id.as_str(), c[0].ports.as_str()), ("a1b2c3d4e5f6", "5432→5432"));
        assert!(c[0].running() && !c[1].running());
        assert_eq!(c[1].name, "web");
        assert_eq!(status_fr(&c[0].status), "actif depuis 3 h (sain)");
        assert_eq!(status_fr(&c[1].status), "arrêté (0) 2 j");
        let im = parse_images(r#"{"ID":"sha256:0123456789abcdef","Repository":"postgres","Tag":"16","Size":"432MB","CreatedSince":"3 weeks ago"}"#);
        assert_eq!((im[0].name.as_str(), im[0].id.as_str()), ("postgres:16", "0123456789ab"));
    }
}
