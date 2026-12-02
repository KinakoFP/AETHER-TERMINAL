//! `aeport` : ports ouverts en écoute, avec le programme qui les tient.
//!
//! Sources : `netstat -ano` (Windows), `lsof` (macOS), `ss` (Linux, `lsof`
//! sinon). On tape `/` pour filtrer, `k` ou Suppr arrête le programme
//! (confirmation), `o` ouvre http://localhost:<port>, `u` montre aussi l'UDP.
//!
//! `aeport 3000` : qui écoute sur le port 3000 (code 1 si personne).
//! `aeport --list` : la liste, sans interface.

use aether_cli::tui::{bold, fg, highlight, Palette, Screen};
use aether_cli::widgets::{self, capture, header, key_within, keys_bar, row, Edit, LineEdit, List};
use aether_cli::fit;
use crossterm::event::KeyCode;
use std::collections::HashMap;
use std::process::ExitCode;
use std::time::{Duration, Instant};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

#[derive(Debug, Clone, PartialEq, Eq)]
struct Port {
    proto: &'static str,
    addr: String,
    port: u16,
    pid: Option<u32>,
    program: String,
}

/// Sépare « adresse:port » (IPv6 entre crochets ou non).
fn split_addr(s: &str) -> Option<(String, u16)> {
    let (a, p) = s.rsplit_once(':').or_else(|| s.rsplit_once('.'))?;
    let port = p.parse().ok()?;
    let a = a.trim_start_matches('[').trim_end_matches(']');
    let a = match a {
        "" | "*" | "0.0.0.0" | "::" | "[::]" => "*".to_string(),
        other => other.split('%').next().unwrap_or(other).to_string(),
    };
    Some((a, port))
}

/// `netstat -ano` (Windows). Les états sont traduits selon la langue : une
/// connexion TCP en écoute se reconnaît à son adresse distante de port 0.
fn parse_netstat(text: &str) -> Vec<Port> {
    let mut out = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        match f.as_slice() {
            ["TCP", local, remote, _state, pid] if remote.ends_with(":0") => {
                if let Some((addr, port)) = split_addr(local) {
                    out.push(Port { proto: "tcp", addr, port, pid: pid.parse().ok(), program: String::new() });
                }
            }
            ["UDP", local, _remote, pid] => {
                if let Some((addr, port)) = split_addr(local) {
                    out.push(Port { proto: "udp", addr, port, pid: pid.parse().ok(), program: String::new() });
                }
            }
            _ => {}
        }
    }
    out
}

/// `lsof -nP -iTCP -sTCP:LISTEN` et `lsof -nP -iUDP` (macOS, Linux).
fn parse_lsof(text: &str) -> Vec<Port> {
    let mut out = Vec::new();
    for line in text.lines().skip(1) {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 9 {
            continue;
        }
        let proto = match f[7] {
            "TCP" => "tcp",
            "UDP" => "udp",
            _ => continue,
        };
        // NAME : « *:5000 (LISTEN) » ou « 127.0.0.1:631 » ; on écarte les connexions établies.
        let name = f[8];
        if name.contains("->") {
            continue;
        }
        if let Some((addr, port)) = split_addr(name) {
            out.push(Port { proto, addr, port, pid: f[1].parse().ok(), program: f[0].replace("\\x20", " ") });
        }
    }
    out
}

/// `ss -ltnupH` (Linux).
fn parse_ss(text: &str) -> Vec<Port> {
    let mut out = Vec::new();
    for line in text.lines() {
        let f: Vec<&str> = line.split_whitespace().collect();
        if f.len() < 5 {
            continue;
        }
        let proto = match f[0] {
            "tcp" => "tcp",
            "udp" => "udp",
            _ => continue,
        };
        let Some((addr, port)) = split_addr(f[4]) else { continue };
        let users = f.get(6).copied().unwrap_or("");
        let program = users.split('"').nth(1).unwrap_or("").to_string();
        let pid = users.split("pid=").nth(1).and_then(|s| s.split(|c: char| !c.is_ascii_digit()).next()).and_then(|s| s.parse().ok());
        out.push(Port { proto, addr, port, pid, program });
    }
    out
}

fn collect(sys: &mut System) -> Result<Vec<Port>, String> {
    let mut ports = if cfg!(windows) {
        parse_netstat(&capture("netstat", &["-ano"])?)
    } else if cfg!(target_os = "linux") && capture("ss", &["-V"]).is_ok() {
        parse_ss(&capture("ss", &["-ltnupH"])?)
    } else {
        let mut p = parse_lsof(&capture("lsof", &["+c", "0", "-nP", "-iTCP", "-sTCP:LISTEN"]).unwrap_or_default());
        p.extend(parse_lsof(&capture("lsof", &["+c", "0", "-nP", "-iUDP"]).unwrap_or_default()));
        if p.is_empty() && capture("lsof", &["-v"]).is_err() {
            return Err("lsof introuvable".into());
        }
        p
    };
    // Noms des programmes manquants (Windows, ss sans droits).
    if ports.iter().any(|p| p.program.is_empty() && p.pid.is_some()) {
        sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
        for p in ports.iter_mut().filter(|p| p.program.is_empty()) {
            if let Some(proc_) = p.pid.and_then(|pid| sys.process(Pid::from_u32(pid))) {
                p.program = proc_.name().to_string_lossy().into_owned();
            }
        }
    }
    for p in ports.iter_mut().filter(|p| p.program.is_empty()) {
        p.program = if p.pid == Some(4) && cfg!(windows) { "System".into() } else { "?".into() };
    }
    ports.sort_by(|a, b| a.port.cmp(&b.port).then(a.proto.cmp(b.proto)).then(a.addr.cmp(&b.addr)));
    ports.dedup();
    Ok(ports)
}

/// Une ligne par port et par programme : les adresses IPv4/IPv6 sont réunies.
fn merged(ports: &[Port]) -> Vec<(Port, Vec<String>)> {
    let mut out: Vec<(Port, Vec<String>)> = Vec::new();
    let mut seen: HashMap<(&str, u16, Option<u32>), usize> = HashMap::new();
    for p in ports {
        match seen.get(&(p.proto, p.port, p.pid)) {
            Some(&i) => {
                if !out[i].1.contains(&p.addr) {
                    out[i].1.push(p.addr.clone());
                }
            }
            None => {
                seen.insert((p.proto, p.port, p.pid), out.len());
                out.push((p.clone(), vec![p.addr.clone()]));
            }
        }
    }
    out
}

fn addr_text(addrs: &[String]) -> String {
    if addrs.iter().any(|a| a == "*") {
        "toutes".into()
    } else if addrs.iter().all(|a| a == "127.0.0.1" || a == "::1" || a == "localhost") {
        "locale".into()
    } else {
        addrs.join(", ")
    }
}

fn matches_filter(p: &Port, addrs: &[String], q: &str) -> bool {
    if q.is_empty() {
        return true;
    }
    let q = q.to_lowercase();
    p.port.to_string().contains(&q) || p.program.to_lowercase().contains(&q) || p.pid.is_some_and(|x| x.to_string() == q) || addrs.iter().any(|a| a.contains(&q))
}

fn kill(sys: &mut System, pid: u32) -> bool {
    sys.refresh_processes_specifics(ProcessesToUpdate::Some(&[Pid::from_u32(pid)]), true, ProcessRefreshKind::nothing());
    sys.process(Pid::from_u32(pid)).map(|p| p.kill_with(sysinfo::Signal::Term).unwrap_or_else(|| p.kill())).unwrap_or(false)
}

fn run() -> std::io::Result<()> {
    let pal = Palette::current();
    let mut sys = System::new();
    let mut ports = collect(&mut sys);
    let mut last = Instant::now();
    let mut list = List::default();
    let mut filter = LineEdit::default();
    let mut editing = false;
    let mut udp = false;
    let mut confirm: Option<(u32, String)> = None;
    let mut message = String::new();
    let mut screen = Screen::enter()?;
    screen.clear()?;
    loop {
        if last.elapsed() > Duration::from_secs(3) && confirm.is_none() {
            ports = collect(&mut sys);
            last = Instant::now();
        }
        let (cols, rows) = aether_cli::tui::size();
        let h = rows.saturating_sub(4).max(1);
        let all = match &ports {
            Ok(p) => merged(p),
            Err(_) => vec![],
        };
        let shown: Vec<&(Port, Vec<String>)> = all.iter().filter(|(p, a)| (udp || p.proto == "tcp") && matches_filter(p, a, &filter.text)).collect();
        list.clamp(shown.len(), h);
        screen.begin()?;
        let right = format!("{} ports · {}", shown.len(), if udp { "TCP + UDP" } else { "TCP" });
        let left = if editing || !filter.text.is_empty() { format!("/ {}", filter.text) } else { String::new() };
        screen.line(0, 0, &header(&pal, "aeport", &left, &right, cols))?;
        let widths = [7usize, 5, 9, 8, 22];
        screen.line(0, 1, &bold(&pal.muted, &format!("  {}", row(&[("PORT", widths[0]), ("PROTO", widths[1]), ("ADRESSE", widths[2]), ("PID", widths[3]), ("PROGRAMME", widths[4])]))))?;
        for r in 0..h.saturating_sub(1) {
            let y = (r + 2) as u16;
            let Some((p, addrs)) = shown.get(list.top + r) else {
                let empty = match &ports {
                    Err(e) if r == 0 => fg(&pal.bad, &format!("  {e}")),
                    Ok(_) if r == 0 && shown.is_empty() => fg(&pal.muted, "  aucun port en écoute ne correspond"),
                    _ => String::new(),
                };
                screen.line(0, y, &empty)?;
                continue;
            };
            let pid = p.pid.map(|x| x.to_string()).unwrap_or_else(|| "—".into());
            let addr = addr_text(addrs);
            let port_col = if p.port < 1024 { &pal.warn } else { &pal.accent };
            let line = format!(
                "{} {} {} {} {}",
                bold(port_col, &fit(&p.port.to_string(), widths[0])),
                fg(&pal.muted, &fit(p.proto, widths[1])),
                fg(if addr == "toutes" { &pal.warn } else { &pal.text }, &fit(&addr, widths[2])),
                fg(&pal.muted, &fit(&pid, widths[3])),
                fg(&pal.text, &p.program)
            );
            if list.top + r == list.sel {
                screen.line(0, y, &highlight(&pal.selection, &format!("{}{}", bold(&pal.accent, "▌ "), fit(&line, cols.saturating_sub(4))), cols.saturating_sub(1)))?;
            } else {
                screen.line(0, y, &format!("  {}", fit(&line, cols.saturating_sub(3))))?;
            }
        }
        let foot = match &confirm {
            Some((pid, name)) => bold(&pal.bad, &format!("Arrêter {name} (pid {pid}) ? o / n")),
            None if !message.is_empty() => fg(&pal.warn, &message),
            None => keys_bar(&pal, &[("/", "filtrer"), ("k", "arrêter"), ("o", "ouvrir dans le navigateur"), ("c", "copier"), ("u", "UDP"), ("r", "actualiser"), ("q", "quitter")], cols),
        };
        screen.line(0, (rows - 2) as u16, &fg(&pal.muted, "  « toutes » : joignable depuis le réseau · « locale » : seulement cette machine"))?;
        screen.line(0, (rows - 1) as u16, &fit(&foot, cols.saturating_sub(1)))?;
        if editing {
            screen.show_cursor_at(filter.cursor_col(" aeport  / "), 0)?;
        }
        screen.end()?;

        let Some(k) = key_within(Duration::from_millis(500))? else { continue };
        if editing {
            match filter.handle(&k) {
                Edit::Submit => editing = false,
                Edit::Cancel => {
                    editing = false;
                    filter = LineEdit::default();
                }
                Edit::Continue => list = List::default(),
            }
            continue;
        }
        if let Some((pid, name)) = confirm.take() {
            if matches!(k.code, KeyCode::Char('o' | 'O' | 'y' | 'Y')) {
                message = if kill(&mut sys, pid) { format!("{name} (pid {pid}) arrêté.") } else { format!("Impossible d'arrêter {name} (droits insuffisants ?).") };
                std::thread::sleep(Duration::from_millis(300));
                ports = collect(&mut sys);
                last = Instant::now();
            } else {
                message = "Annulé.".into();
            }
            continue;
        }
        message.clear();
        if list.nav(k.code, shown.len(), h) {
            continue;
        }
        let cur = shown.get(list.sel).map(|(p, _)| p.clone());
        match k.code {
            KeyCode::Char('q') => return Ok(()),
            KeyCode::Esc if !filter.text.is_empty() => filter = LineEdit::default(),
            KeyCode::Esc => return Ok(()),
            _ if widgets::is_ctrl_c(&k) => return Ok(()),
            KeyCode::Char('/') => editing = true,
            KeyCode::Char('u') => udp = !udp,
            KeyCode::Char('r') => {
                ports = collect(&mut sys);
                last = Instant::now();
                message = "Actualisé.".into();
            }
            KeyCode::Char('k') | KeyCode::Delete => match cur {
                Some(Port { pid: Some(pid), program, .. }) => confirm = Some((pid, program)),
                Some(_) => message = "Programme inconnu (droits administrateur nécessaires ?).".into(),
                None => {}
            },
            KeyCode::Char('o') => {
                if let Some(p) = cur {
                    let url = format!("http://localhost:{}", p.port);
                    message = match widgets::open_default(&url) {
                        Ok(()) => format!("Ouverture de {url}…"),
                        Err(e) => format!("Impossible d'ouvrir : {e}"),
                    };
                }
            }
            KeyCode::Char('c') => {
                if let Some(p) = cur {
                    widgets::copy_osc52(&format!("localhost:{}", p.port));
                    message = format!("localhost:{} copié.", p.port);
                }
            }
            _ => {}
        }
    }
}

fn print_table(list: &[(Port, Vec<String>)]) {
    println!("{:<7} {:<5} {:<9} {:<8} PROGRAMME", "PORT", "PROTO", "ADRESSE", "PID");
    for (p, a) in list {
        let pid = p.pid.map(|x| x.to_string()).unwrap_or_else(|| "—".into());
        println!("{:<7} {:<5} {:<9} {:<8} {}", p.port, p.proto, addr_text(a), pid, p.program);
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let first = args.first().map(String::as_str);
    if matches!(first, Some("-h" | "--help")) {
        println!("usage : aeport            ports en écoute (interface)");
        println!("        aeport <port>     qui écoute sur ce port");
        println!("        aeport --list     liste sans interface (TCP ; --udp pour l'UDP aussi)");
        return ExitCode::SUCCESS;
    }
    if first == Some("--list") || first.is_some_and(|a| a.parse::<u16>().is_ok()) {
        let mut sys = System::new();
        let ports = match collect(&mut sys) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("aeport : {e}");
                return ExitCode::from(1);
            }
        };
        let udp = args.iter().any(|a| a == "--udp");
        let want: Option<u16> = first.and_then(|a| a.parse().ok());
        let list: Vec<_> = merged(&ports).into_iter().filter(|(p, _)| match want {
            Some(w) => p.port == w,
            None => udp || p.proto == "tcp",
        }).collect();
        if list.is_empty() {
            if let Some(w) = want {
                println!("Personne n'écoute sur le port {w}.");
            }
            return ExitCode::from(1);
        }
        print_table(&list);
        return ExitCode::SUCCESS;
    }
    if first.is_some() {
        eprintln!("usage : aeport [port | --list]");
        return ExitCode::from(2);
    }
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("aeport : {e}");
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn netstat_windows_any_language() {
        let t = "\nConnexions actives\n\n  Proto  Adresse locale         Adresse distante       État\n  TCP    0.0.0.0:135            0.0.0.0:0              LISTENING       1044\n  TCP    127.0.0.1:5000         0.0.0.0:0              ABHÖREN         777\n  TCP    192.168.1.2:50000      140.82.1.1:443         ESTABLISHED     900\n  TCP    [::]:445               [::]:0                 LISTENING       4\n  UDP    0.0.0.0:5353           *:*                                    2222\n";
        let p = parse_netstat(t);
        assert_eq!(p.len(), 4);
        assert_eq!((p[0].port, p[0].addr.as_str(), p[0].pid), (135, "*", Some(1044)));
        assert_eq!(p[1].addr, "127.0.0.1");
        assert_eq!((p[2].port, p[2].addr.as_str()), (445, "*"));
        assert_eq!((p[3].proto, p[3].port), ("udp", 5353));
    }

    #[test]
    fn lsof_and_ss() {
        let l = "COMMAND   PID   USER   FD   TYPE DEVICE SIZE/OFF NODE NAME\nnode    4242 kinako   23u  IPv6 0xabc      0t0  TCP *:3000 (LISTEN)\nControlCe 612 kinako 9u IPv4 0xdef 0t0 TCP 127.0.0.1:7000 (LISTEN)\nfoo 1 a 1u IPv4 0x1 0t0 UDP 192.168.1.2:5000->1.1.1.1:53\n";
        let p = parse_lsof(l);
        assert_eq!(p.len(), 2);
        assert_eq!((p[0].program.as_str(), p[0].port, p[0].pid), ("node", 3000, Some(4242)));
        let s = "tcp   LISTEN 0      4096   127.0.0.53%lo:53   0.0.0.0:*    users:((\"systemd-resolve\",pid=612,fd=14))\ntcp   LISTEN 0 511 [::]:8080 [::]:*\n";
        let p = parse_ss(s);
        assert_eq!((p[0].addr.as_str(), p[0].port, p[0].pid, p[0].program.as_str()), ("127.0.0.53", 53, Some(612), "systemd-resolve"));
        assert_eq!((p[1].addr.as_str(), p[1].port, p[1].pid), ("*", 8080, None));
    }

    #[test]
    fn merge_v4_v6() {
        let a = Port { proto: "tcp", addr: "*".into(), port: 80, pid: Some(1), program: "nginx".into() };
        let b = Port { addr: "127.0.0.1".into(), ..a.clone() };
        let m = merged(&[a, b]);
        assert_eq!(m.len(), 1);
        assert_eq!(addr_text(&m[0].1), "toutes");
        assert_eq!(addr_text(&["127.0.0.1".into(), "::1".into()]), "locale");
        assert!(matches_filter(&m[0].0, &m[0].1, "ngi"));
    }
}
