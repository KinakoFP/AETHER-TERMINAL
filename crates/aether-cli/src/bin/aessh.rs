//! `aessh` : les serveurs de ~/.ssh/config en un coup d'œil.
//!
//! Entrée se connecte, `t` ouvre un tunnel (`ssh -N -L`) qui reste actif tant
//! qu'aessh est ouvert, `c` / `C` envoient ou récupèrent un fichier (scp),
//! `a` ajoute un serveur, `e` ouvre la configuration dans l'éditeur, `w` ouvre
//! le serveur dans une nouvelle fenêtre d'Aether.
//!
//! `aessh --list` affiche les serveurs, sans interface.

use aether_cli::tui::{bold, fg, highlight, Palette, Screen};
use aether_cli::widgets::{self, draw_box, header, help_lines, key_within, keys_bar, Edit, LineEdit, List, Wait};
use aether_cli::fit;
use crossterm::event::KeyCode;
use std::path::PathBuf;
use std::process::{Child, Command, ExitCode, Stdio};
use std::time::{Duration, Instant};

#[derive(Debug, Clone, Default, PartialEq)]
struct Host {
    alias: String,
    hostname: String,
    user: String,
    port: String,
    identity: String,
    proxy_jump: String,
    forwards: Vec<String>,
    /// Ligne du `Host` dans le fichier (à partir de 1).
    line: usize,
}

impl Host {
    fn target(&self) -> String {
        let host = if self.hostname.is_empty() { &self.alias } else { &self.hostname };
        let mut t = if self.user.is_empty() { host.clone() } else { format!("{}@{host}", self.user) };
        if !self.port.is_empty() && self.port != "22" {
            t.push_str(&format!(":{}", self.port));
        }
        t
    }
}

fn config_path() -> PathBuf {
    dirs_home().join(".ssh").join("config")
}

fn dirs_home() -> PathBuf {
    aether_cli::data::home().map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

/// Lit les blocs `Host` nommés (les motifs `*`, `?`, `!` sont ignorés).
fn parse(text: &str) -> Vec<Host> {
    let mut out: Vec<Host> = Vec::new();
    // Index (dans `out`) des hôtes du bloc en cours.
    let mut current: Vec<usize> = Vec::new();
    for (n, raw) in text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = match line.split_once(|c: char| c == '=' || c.is_whitespace()) {
            Some((k, v)) => (k.trim().to_ascii_lowercase(), v.trim().trim_start_matches('=').trim().trim_matches('"').to_string()),
            None => (line.to_ascii_lowercase(), String::new()),
        };
        match key.as_str() {
            "host" => {
                current.clear();
                for alias in value.split_whitespace() {
                    if alias.contains(['*', '?', '!']) {
                        continue;
                    }
                    current.push(out.len());
                    out.push(Host { alias: alias.to_string(), line: n + 1, ..Host::default() });
                }
            }
            "match" => current.clear(),
            _ => {
                for &i in &current {
                    let h = &mut out[i];
                    match key.as_str() {
                        "hostname" => h.hostname = value.clone(),
                        "user" => h.user = value.clone(),
                        "port" => h.port = value.clone(),
                        "identityfile" => h.identity = value.clone(),
                        "proxyjump" => h.proxy_jump = value.clone(),
                        "localforward" => h.forwards.push(format!("L {value}")),
                        "remoteforward" => h.forwards.push(format!("R {value}")),
                        "dynamicforward" => h.forwards.push(format!("D {value}")),
                        _ => {}
                    }
                }
            }
        }
    }
    out
}

/// Bloc à ajouter à la configuration pour un nouveau serveur.
fn new_block(alias: &str, hostname: &str, user: &str, port: &str) -> String {
    let mut b = format!("\nHost {alias}\n    HostName {hostname}\n");
    if !user.is_empty() {
        b.push_str(&format!("    User {user}\n"));
    }
    if !port.is_empty() && port != "22" {
        b.push_str(&format!("    Port {port}\n"));
    }
    b
}

/// « 8080 » → « 8080:localhost:8080 » ; « 8080:db:5432 » tel quel.
fn tunnel_spec(input: &str) -> Option<String> {
    let s = input.trim();
    let parts: Vec<&str> = s.split(':').collect();
    let ok_port = |p: &str| p.parse::<u16>().is_ok_and(|n| n > 0);
    match parts.as_slice() {
        [p] if ok_port(p) => Some(format!("{p}:localhost:{p}")),
        [l, r] if ok_port(l) && ok_port(r) => Some(format!("{l}:localhost:{r}")),
        [l, h, r] if ok_port(l) && !h.is_empty() && ok_port(r) => Some(s.to_string()),
        [b, l, h, r] if !b.is_empty() && ok_port(l) && !h.is_empty() && ok_port(r) => Some(s.to_string()),
        _ => None,
    }
}

struct Tunnel {
    alias: String,
    spec: String,
    child: Child,
    started: Instant,
}

enum Prompt {
    Filter,
    Tunnel,
    Send,
    Fetch,
    /// Assistant d'ajout : étape et réponses déjà données.
    Add(usize, Vec<String>),
}

const ADD_STEPS: [&str; 4] = ["Nom court (alias)", "Adresse (HostName)", "Utilisateur", "Port"];

const HELP: &[(&str, &str)] = &[
    ("Entrée", "se connecter"),
    ("w", "ouvrir dans une nouvelle fenêtre d'Aether"),
    ("t", "ouvrir un tunnel (ex. 8080 ou 8080:db:5432)"),
    ("x", "fermer les tunnels du serveur"),
    ("c", "envoyer un fichier (scp)"),
    ("C", "récupérer un fichier (scp)"),
    ("y", "copier la commande ssh"),
    ("a", "ajouter un serveur"),
    ("e", "modifier ~/.ssh/config"),
    ("/", "filtrer"),
    ("q Échap", "quitter (ferme les tunnels)"),
];

fn filtered<'a>(hosts: &'a [Host], q: &str) -> Vec<&'a Host> {
    let q = q.to_lowercase();
    hosts.iter().filter(|h| q.is_empty() || h.alias.to_lowercase().contains(&q) || h.hostname.to_lowercase().contains(&q) || h.user.to_lowercase().contains(&q)).collect()
}

fn reap(tunnels: &mut Vec<Tunnel>, message: &mut String) {
    tunnels.retain_mut(|t| match t.child.try_wait() {
        Ok(Some(st)) => {
            *message = format!("Le tunnel {} vers {} s'est arrêté ({}).", t.spec, t.alias, if t.started.elapsed() < Duration::from_secs(3) { "échec : port pris ou connexion refusée ; il faut une clé SSH, pas de mot de passe".to_string() } else { format!("code {}", st.code().unwrap_or(-1)) });
            false
        }
        _ => true,
    });
}

fn run() -> std::io::Result<()> {
    let pal = Palette::current();
    let path = config_path();
    let mut hosts = parse(&std::fs::read_to_string(&path).unwrap_or_default());
    let mut list = List::default();
    let mut filter = String::new();
    let mut prompt: Option<(Prompt, LineEdit)> = None;
    let mut tunnels: Vec<Tunnel> = Vec::new();
    let mut message = String::new();
    let mut help = false;
    let mut quit_confirm = false;
    let mut screen = Screen::enter()?;
    screen.clear()?;
    let result = loop {
        reap(&mut tunnels, &mut message);
        let (cols, rows) = aether_cli::tui::size();
        let shown = filtered(&hosts, &filter);
        let h = rows.saturating_sub(3).max(1);
        list.clamp(shown.len(), h);
        let left_w = if cols >= 80 { (cols * 2 / 5).max(30) } else { cols };
        screen.begin()?;
        let right = format!("{} serveurs · {} tunnel{}", hosts.len(), tunnels.len(), if tunnels.len() > 1 { "s" } else { "" });
        let left = if filter.is_empty() { fg(&pal.muted, &aether_cli::data::tilde(&path.to_string_lossy())) } else { format!("/ {filter}") };
        screen.line(0, 0, &header(&pal, "aessh", &left, &right, cols))?;
        // Détails du serveur choisi, à droite.
        let mut details: Vec<String> = Vec::new();
        if let Some(sel) = shown.get(list.sel) {
            let kv = |k: &str, v: &str| format!("{}{}", fg(&pal.muted, &fit(k, 14)), if v.is_empty() { fg(&pal.muted, "—") } else { fg(&pal.text, v) });
            details.push(bold(&pal.accent, &sel.alias));
            details.push(String::new());
            details.push(kv("Adresse", &sel.hostname));
            details.push(kv("Utilisateur", &sel.user));
            details.push(kv("Port", if sel.port.is_empty() { "22" } else { &sel.port }));
            details.push(kv("Clé", &sel.identity));
            details.push(kv("Rebond", &sel.proxy_jump));
            for f in &sel.forwards {
                details.push(kv("Redirection", f));
            }
            details.push(String::new());
            details.push(fg(&pal.muted, &format!("ssh {}", sel.alias)));
            let mine: Vec<&Tunnel> = tunnels.iter().filter(|t| t.alias == sel.alias).collect();
            if !mine.is_empty() {
                details.push(String::new());
                details.push(bold(&pal.ok, "Tunnels actifs"));
                for t in mine {
                    let local = t.spec.split(':').rev().nth(2).unwrap_or(&t.spec);
                    details.push(format!("{} {}  {}", fg(&pal.ok, "●"), t.spec, fg(&pal.muted, &format!("→ localhost:{local}"))));
                }
            }
        }
        for r in 0..h {
            let y = (r + 1) as u16;
            let item = shown.get(list.top + r).map(|host| {
                let active = tunnels.iter().any(|t| t.alias == host.alias);
                let line = format!("{} {}  {}", if active { fg(&pal.ok, "●") } else { " ".into() }, bold(&pal.text, &host.alias), fg(&pal.muted, &host.target()));
                if list.top + r == list.sel {
                    highlight(&pal.selection, &format!("{}{}", bold(&pal.accent, "▌"), fit(&line, left_w.saturating_sub(2))), left_w.saturating_sub(1))
                } else {
                    format!(" {}", fit(&line, left_w.saturating_sub(2)))
                }
            });
            let item = match item {
                Some(i) => i,
                None if r == 0 && hosts.is_empty() => fg(&pal.muted, &fit(" Aucun serveur : a pour en ajouter un.", left_w.saturating_sub(1))),
                None => " ".repeat(left_w.saturating_sub(1)),
            };
            let det = if left_w < cols { details.get(r).map(|d| format!("{} {}", fg(&pal.selection, "│"), fit(d, cols - left_w - 3))).unwrap_or_else(|| fg(&pal.selection, "│")) } else { String::new() };
            screen.line(0, y, &format!("{item}{det}"))?;
        }
        let foot = if quit_confirm {
            bold(&pal.warn, &format!("{} tunnel(s) actif(s) seront fermés. Quitter ? o / n", tunnels.len()))
        } else if let Some((p, e)) = &prompt {
            let label = match p {
                Prompt::Filter => "Filtrer : ".to_string(),
                Prompt::Tunnel => "Tunnel (port local[:hôte:port distant]) : ".to_string(),
                Prompt::Send => "Envoyer (fichier local [destination distante]) : ".to_string(),
                Prompt::Fetch => "Récupérer (chemin distant [destination locale]) : ".to_string(),
                Prompt::Add(step, _) => format!("Nouveau serveur — {} : ", ADD_STEPS[*step]),
            };
            let col = e.cursor_col(&label);
            screen.show_cursor_at(col.min(cols as u16 - 1), (rows - 1) as u16)?;
            format!("{}{}", bold(&pal.accent, &label), e.text)
        } else if !message.is_empty() {
            fg(&pal.warn, &message)
        } else {
            keys_bar(&pal, &[("Entrée", "connecter"), ("w", "fenêtre"), ("t", "tunnel"), ("c/C", "scp"), ("a", "ajouter"), ("e", "éditer"), ("/", "filtrer"), ("?", "aide"), ("q", "quitter")], cols)
        };
        screen.line(0, (rows - 1) as u16, &fit(&foot, cols.saturating_sub(1)))?;
        if help {
            draw_box(&mut screen, &pal, "aessh — touches", &help_lines(&pal, HELP), 64)?;
        }
        screen.end()?;

        let Some(k) = key_within(Duration::from_millis(700))? else { continue };
        if help {
            help = false;
            screen.clear()?;
            continue;
        }
        if quit_confirm {
            quit_confirm = false;
            if matches!(k.code, KeyCode::Char('o' | 'O' | 'y' | 'Y')) {
                break Ok(());
            }
            continue;
        }
        let sel = shown.get(list.sel).map(|h| (*h).clone());
        if let Some((p, mut e)) = prompt.take() {
            let r = e.handle(&k);
            match (r, p) {
                (Edit::Cancel, Prompt::Filter) => filter.clear(),
                (Edit::Cancel, _) => message = "Annulé.".into(),
                (Edit::Continue, Prompt::Filter) => {
                    filter = e.text.clone();
                    list = List::default();
                    prompt = Some((Prompt::Filter, e));
                }
                (Edit::Continue, p) => prompt = Some((p, e)),
                (Edit::Submit, Prompt::Filter) => {}
                (Edit::Submit, Prompt::Tunnel) => {
                    let Some(host) = sel else { continue };
                    match tunnel_spec(&e.text) {
                        None => message = "Forme attendue : 8080, 8080:5432 ou 8080:db.interne:5432.".into(),
                        Some(spec) => {
                            let child = Command::new("ssh")
                                .args(["-N", "-o", "ExitOnForwardFailure=yes", "-o", "BatchMode=yes", "-L", &spec, &host.alias])
                                .stdin(Stdio::null())
                                .stdout(Stdio::null())
                                .stderr(Stdio::null())
                                .spawn();
                            match child {
                                Ok(child) => {
                                    let local = spec.split(':').rev().nth(2).unwrap_or(&spec).to_string();
                                    message = format!("Tunnel ouvert : localhost:{local} → {} via {}.", spec.split_once(':').map(|x| x.1).unwrap_or(&spec), host.alias);
                                    tunnels.push(Tunnel { alias: host.alias, spec, child, started: Instant::now() });
                                }
                                Err(e) => message = format!("Impossible de lancer ssh : {e}"),
                            }
                        }
                    }
                }
                (Edit::Submit, p @ (Prompt::Send | Prompt::Fetch)) => {
                    let Some(host) = sel else { continue };
                    let mut words = e.text.split_whitespace();
                    let Some(src) = words.next() else { continue };
                    let dst = words.next();
                    let args: Vec<String> = match p {
                        Prompt::Send => vec!["-r".into(), src.into(), format!("{}:{}", host.alias, dst.unwrap_or(""))],
                        _ => vec!["-r".into(), format!("{}:{src}", host.alias), dst.unwrap_or(".").into()],
                    };
                    let code = widgets::run_outside(&mut screen, "scp", &args, None, Wait::Always);
                    message = match code {
                        Ok(0) => "Copie terminée.".into(),
                        Ok(c) => format!("scp a échoué (code {c})."),
                        Err(e) => e,
                    };
                }
                (Edit::Submit, Prompt::Add(step, mut answers)) => {
                    let v = e.text.trim().to_string();
                    if v.is_empty() && step < 2 {
                        message = format!("{} obligatoire.", ADD_STEPS[step]);
                        prompt = Some((Prompt::Add(step, answers), LineEdit::default()));
                        continue;
                    }
                    if step == 0 && hosts.iter().any(|h| h.alias == v) {
                        message = format!("« {v} » existe déjà.");
                        prompt = Some((Prompt::Add(step, answers), e));
                        continue;
                    }
                    answers.push(v);
                    if step + 1 < ADD_STEPS.len() {
                        let next = if step + 1 == 3 { LineEdit::new("22") } else { LineEdit::default() };
                        prompt = Some((Prompt::Add(step + 1, answers), next));
                        continue;
                    }
                    let block = new_block(&answers[0], &answers[1], &answers[2], &answers[3]);
                    match append_config(&path, &block) {
                        Ok(()) => {
                            hosts = parse(&std::fs::read_to_string(&path).unwrap_or_default());
                            list.sel = hosts.iter().position(|h| h.alias == answers[0]).unwrap_or(0);
                            message = format!("« {} » ajouté à {}.", answers[0], path.display());
                        }
                        Err(e) => message = format!("Échec de l'écriture : {e}"),
                    }
                }
            }
            continue;
        }
        message.clear();
        if list.nav(k.code, shown.len(), h) {
            continue;
        }
        match k.code {
            KeyCode::Char('q') | KeyCode::Esc if !filter.is_empty() && k.code == KeyCode::Esc => {
                filter.clear();
            }
            KeyCode::Char('q') | KeyCode::Esc => {
                if tunnels.is_empty() {
                    break Ok(());
                }
                quit_confirm = true;
            }
            _ if widgets::is_ctrl_c(&k) => break Ok(()),
            KeyCode::Char('?') => help = true,
            KeyCode::Char('/') => prompt = Some((Prompt::Filter, LineEdit::new(&filter))),
            KeyCode::Char('a') => prompt = Some((Prompt::Add(0, vec![]), LineEdit::default())),
            KeyCode::Char('e') => {
                if !path.exists() {
                    let _ = append_config(&path, "");
                }
                let ed = widgets::editor();
                let mut parts = ed.split_whitespace().map(String::from);
                let prog = parts.next().unwrap_or_else(|| "nano".into());
                let mut args: Vec<String> = parts.collect();
                if let (Some(s), true) = (sel.as_ref(), prog.contains("vi") || prog.contains("nano") || prog == "hx" || prog == "micro") {
                    args.push(format!("+{}", s.line));
                }
                args.push(path.to_string_lossy().into_owned());
                if let Err(e) = widgets::run_outside(&mut screen, &prog, &args, None, Wait::OnError) {
                    message = e;
                }
                hosts = parse(&std::fs::read_to_string(&path).unwrap_or_default());
            }
            _ => {
                let Some(host) = sel else { continue };
                match k.code {
                    KeyCode::Enter => {
                        let r = widgets::run_outside(&mut screen, "ssh", std::slice::from_ref(&host.alias), None, Wait::OnError);
                        message = match r {
                            Ok(0) => format!("Déconnecté de {}.", host.alias),
                            Ok(c) => format!("ssh s'est terminé avec le code {c}."),
                            Err(e) => e,
                        };
                    }
                    KeyCode::Char('w') => {
                        let id = aether_shells::ssh_profile_id(&host.alias);
                        message = if widgets::open_profile_in_aether(&id) { format!("{} ouvert dans une nouvelle fenêtre.", host.alias) } else { "Ouverture en fenêtre : seulement dans Aether.".into() };
                    }
                    KeyCode::Char('t') => prompt = Some((Prompt::Tunnel, LineEdit::default())),
                    KeyCode::Char('x') => {
                        let before = tunnels.len();
                        tunnels.retain_mut(|t| {
                            if t.alias == host.alias {
                                let _ = t.child.kill();
                                let _ = t.child.wait();
                                false
                            } else {
                                true
                            }
                        });
                        message = format!("{} tunnel(s) fermé(s).", before - tunnels.len());
                    }
                    KeyCode::Char('c') => prompt = Some((Prompt::Send, LineEdit::default())),
                    KeyCode::Char('C') => prompt = Some((Prompt::Fetch, LineEdit::default())),
                    KeyCode::Char('y') => {
                        widgets::copy_osc52(&format!("ssh {}", host.alias));
                        message = format!("« ssh {} » copié.", host.alias);
                    }
                    _ => {}
                }
            }
        }
    };
    for t in tunnels.iter_mut() {
        let _ = t.child.kill();
        let _ = t.child.wait();
    }
    result
}

fn append_config(path: &PathBuf, block: &str) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
    f.write_all(block.as_bytes())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("-h" | "--help") => {
            println!("usage : aessh           serveurs de ~/.ssh/config (interface)");
            println!("        aessh --list    liste sans interface");
            ExitCode::SUCCESS
        }
        Some("--list") => {
            let hosts = parse(&std::fs::read_to_string(config_path()).unwrap_or_default());
            if hosts.is_empty() {
                println!("Aucun serveur dans {}.", config_path().display());
                return ExitCode::from(1);
            }
            let w = hosts.iter().map(|h| h.alias.chars().count()).max().unwrap_or(4);
            for h in hosts {
                println!("{:<w$}  {}", h.alias, h.target());
            }
            ExitCode::SUCCESS
        }
        Some(_) => {
            eprintln!("usage : aessh [--list]");
            ExitCode::from(2)
        }
        None => match run() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("aessh : {e}");
                ExitCode::from(1)
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_hosts() {
        let t = "Host *\n  User root\n\nHost prod web\n  HostName 10.0.0.5\n  User=deploy\n  Port 2222\n  IdentityFile ~/.ssh/prod\n  LocalForward 8080 localhost:80\n\n# commentaire\nHost bastion-?\n  User x\nHost db\n  hostname db.interne\n  ProxyJump prod\nMatch host foo\n  User ignoré\n";
        let h = parse(t);
        assert_eq!(h.iter().map(|h| h.alias.as_str()).collect::<Vec<_>>(), ["prod", "web", "db"]);
        assert_eq!(h[0].target(), "deploy@10.0.0.5:2222");
        assert_eq!(h[1].identity, "~/.ssh/prod");
        assert_eq!(h[0].forwards, ["L 8080 localhost:80"]);
        assert_eq!((h[2].proxy_jump.as_str(), h[2].user.as_str(), h[2].line), ("prod", "", 14));
    }

    #[test]
    fn tunnels_and_blocks() {
        assert_eq!(tunnel_spec("8080").as_deref(), Some("8080:localhost:8080"));
        assert_eq!(tunnel_spec("8080:5432").as_deref(), Some("8080:localhost:5432"));
        assert_eq!(tunnel_spec("15432:db.interne:5432").as_deref(), Some("15432:db.interne:5432"));
        assert_eq!(tunnel_spec("abc"), None);
        assert_eq!(tunnel_spec("0"), None);
        assert_eq!(new_block("pi", "192.168.1.9", "pi", "22"), "\nHost pi\n    HostName 192.168.1.9\n    User pi\n");
        let back = parse(&new_block("vps", "1.2.3.4", "", "2200"));
        assert_eq!(back[0].target(), "1.2.3.4:2200");
    }
}
