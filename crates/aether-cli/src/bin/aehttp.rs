//! `aehttp` : requêtes HTTP lisibles (façon httpie), envoyées par `curl`.
//!
//! En ligne de commande :
//!   aehttp api.exemple.fr/users                 GET
//!   aehttp POST :3000/users nom=Ana age:=31     corps JSON {"nom":"Ana","age":31}
//!   aehttp :8080/recherche q==chat Accept:text/html
//! `cle:valeur` = en-tête, `cle=valeur` = champ JSON (texte), `cle:=valeur` =
//! champ JSON brut, `cle==valeur` = paramètre d'URL. `:3000` = http://localhost:3000.
//!
//! Sans argument : un formulaire (méthode, URL, en-têtes, corps), F5 ou
//! Entrée pour envoyer, l'historique avec F2.

use aether_cli::json::{self, pretty, quote, Colors, Json};
use aether_cli::tui::{bold, fg, highlight, Palette, Screen};
use aether_cli::widgets::{self, header, key_within, keys_bar, LineEdit, List};
use aether_cli::{fit, strip_ansi};
use crossterm::event::{KeyCode, KeyModifiers};
use std::io::{IsTerminal, Write};
use std::process::{Command, ExitCode, Stdio};
use std::time::Duration;

const METHODS: [&str; 7] = ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"];

#[derive(Debug, Clone, Default, PartialEq)]
struct Request {
    method: String,
    url: String,
    headers: Vec<(String, String)>,
    body: Option<String>,
}

#[derive(Debug, Clone, Default)]
struct Response {
    status: u16,
    reason: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
    seconds: f64,
}

/// `:3000/x` → `http://localhost:3000/x` ; sans schéma : http pour localhost, https sinon.
fn normalize_url(u: &str) -> String {
    let u = u.trim();
    if let Some(rest) = u.strip_prefix(':') {
        return format!("http://localhost:{rest}");
    }
    if u.contains("://") {
        return u.to_string();
    }
    let host = u.split(['/', ':']).next().unwrap_or("");
    let local = host == "localhost" || host.starts_with("127.") || host.ends_with(".local") || host.ends_with(".test");
    format!("{}://{u}", if local { "http" } else { "https" })
}

fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            b' ' => "+".into(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Arguments façon httpie → requête.
fn parse_args(args: &[String]) -> Result<Request, String> {
    let mut it = args.iter().peekable();
    let mut method = None;
    if let Some(a) = it.peek() {
        if METHODS.contains(&a.to_uppercase().as_str()) && args.len() > 1 {
            method = Some(a.to_uppercase());
            it.next();
        }
    }
    let url = it.next().ok_or("URL manquante")?;
    let mut url = normalize_url(url);
    let mut headers = Vec::new();
    let mut query = Vec::new();
    let mut fields: Vec<(String, String)> = Vec::new();
    for item in it {
        // L'ordre compte : « == » avant « = », « := » avant « : » et « = ».
        if let Some((k, v)) = item.split_once("==") {
            query.push(format!("{}={}", encode(k), encode(v)));
        } else if let Some((k, v)) = item.split_once(":=") {
            json::parse(v).map_err(|e| format!("{k}:= n'est pas du JSON valide : {e}"))?;
            fields.push((k.to_string(), v.to_string()));
        } else if let Some((k, v)) = item.split_once('=').filter(|(k, _)| !k.contains(':')) {
            fields.push((k.to_string(), quote(v)));
        } else if let Some((k, v)) = item.split_once(':') {
            headers.push((k.trim().to_string(), v.trim().to_string()));
        } else {
            return Err(format!("élément incompris : {item} (attendu cle:valeur, cle=valeur, cle:=json ou cle==valeur)"));
        }
    }
    if !query.is_empty() {
        url.push(if url.contains('?') { '&' } else { '?' });
        url.push_str(&query.join("&"));
    }
    let body = if fields.is_empty() {
        None
    } else {
        if !headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("content-type")) {
            headers.push(("Content-Type".into(), "application/json".into()));
        }
        Some(format!("{{{}}}", fields.iter().map(|(k, v)| format!("{}: {v}", quote(k))).collect::<Vec<_>>().join(", ")))
    };
    if !headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("accept")) {
        headers.push(("Accept".into(), "application/json, */*;q=0.5".into()));
    }
    let method = method.unwrap_or_else(|| if body.is_some() { "POST".into() } else { "GET".into() });
    Ok(Request { method, url, headers, body })
}

/// Sortie de curl : blocs d'en-têtes (le dernier compte, après redirections) puis le marqueur.
/// Statut, raison, en-têtes et durée (secondes).
type CurlHead = (u16, String, Vec<(String, String)>, f64);

fn parse_curl_output(stdout: &str) -> Option<CurlHead> {
    let (heads, tail) = stdout.rsplit_once("@@aether ")?;
    let seconds: f64 = tail.split_whitespace().next()?.replace(',', ".").parse().ok()?;
    let block = heads.replace("\r\n", "\n");
    let last = block.split("\n\n").filter(|b| b.trim_start().starts_with("HTTP/")).last()?;
    let mut lines = last.trim_start().lines();
    let status_line = lines.next()?;
    let mut parts = status_line.splitn(3, ' ');
    parts.next();
    let status = parts.next()?.parse().ok()?;
    let reason = parts.next().unwrap_or("").trim().to_string();
    let headers = lines.filter_map(|l| l.split_once(':')).map(|(k, v)| (k.trim().to_string(), v.trim().to_string())).collect();
    Some((status, reason, headers, seconds))
}

fn send(req: &Request, follow: bool, timeout: u32) -> Result<Response, String> {
    let tmp = std::env::temp_dir().join(format!("aehttp-{}-{}.bin", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0)));
    let mut args: Vec<String> = vec!["-sS".into(), "-D".into(), "-".into(), "-o".into(), tmp.to_string_lossy().into_owned(), "-w".into(), "\n@@aether %{time_total}".into(), "--max-time".into(), timeout.to_string(), "-X".into(), req.method.clone()];
    if follow {
        args.push("-L".into());
    }
    if req.method == "HEAD" {
        args.retain(|a| a != "-X" && a != "HEAD");
        args.push("-I".into());
    }
    for (k, v) in &req.headers {
        args.push("-H".into());
        args.push(format!("{k}: {v}"));
    }
    if req.body.is_some() {
        args.push("--data-binary".into());
        args.push("@-".into());
    }
    args.push("--".into());
    args.push(req.url.clone());
    let mut child = Command::new("curl")
        .args(&args)
        .stdin(if req.body.is_some() { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| if e.kind() == std::io::ErrorKind::NotFound { "curl introuvable (intégré à Windows 10+, macOS et Linux)".to_string() } else { e.to_string() })?;
    if let (Some(body), Some(mut stdin)) = (&req.body, child.stdin.take()) {
        let _ = stdin.write_all(body.as_bytes());
    }
    let out = child.wait_with_output().map_err(|e| e.to_string())?;
    let body = std::fs::read(&tmp).unwrap_or_default();
    let _ = std::fs::remove_file(&tmp);
    let stdout = String::from_utf8_lossy(&out.stdout);
    match parse_curl_output(&stdout) {
        Some((status, reason, headers, seconds)) => Ok(Response { status, reason, headers, body, seconds }),
        None => {
            let err = String::from_utf8_lossy(&out.stderr).trim().trim_start_matches("curl: ").to_string();
            Err(if err.is_empty() { "pas de réponse".into() } else { err })
        }
    }
}

fn status_color(pal: &Palette, s: u16) -> &str {
    match s {
        200..=299 => &pal.ok,
        300..=399 => &pal.info,
        400..=499 => &pal.warn,
        _ => &pal.bad,
    }
}

/// Corps lisible : JSON réindenté et coloré, texte tel quel, sinon un résumé.
fn body_lines(resp: &Response, colors: Option<&Colors>) -> Vec<String> {
    if resp.body.is_empty() {
        return vec![];
    }
    let Ok(text) = std::str::from_utf8(&resp.body) else {
        return vec![format!("(corps binaire de {})", widgets::size_text(resp.body.len() as u64))];
    };
    match json::parse(text) {
        Ok(v) => pretty(&v, colors).lines().map(String::from).collect(),
        Err(_) => text.lines().map(|l| strip_ansi(l).replace('\t', "    ")).collect(),
    }
}

fn status_line(pal: &Palette, r: &Response) -> String {
    format!(
        "{} {}  {}",
        bold(status_color(pal, r.status), &r.status.to_string()),
        bold(status_color(pal, r.status), &r.reason),
        fg(&pal.muted, &format!("{:.0} ms · {}", r.seconds * 1000.0, widgets::size_text(r.body.len() as u64)))
    )
}

fn cli(args: &[String]) -> ExitCode {
    let follow = args.iter().any(|a| a == "-L" || a == "--follow");
    let verbose = args.iter().any(|a| a == "-v" || a == "--verbose");
    let only_body = args.iter().any(|a| a == "-b" || a == "--body");
    let rest: Vec<String> = args.iter().filter(|a| !matches!(a.as_str(), "-L" | "--follow" | "-v" | "--verbose" | "-b" | "--body")).cloned().collect();
    let req = match parse_args(&rest) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("aehttp : {e}");
            return ExitCode::from(2);
        }
    };
    let tty = std::io::stdout().is_terminal();
    let pal = Palette::current();
    let colors = Colors::from(&pal);
    if verbose {
        println!("{} {}", bold(&pal.accent, &req.method), req.url);
        for (k, v) in &req.headers {
            println!("{}: {v}", fg(&pal.info, k));
        }
        if let Some(b) = &req.body {
            println!("\n{b}");
        }
        println!();
    }
    let resp = match send(&req, follow, 60) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("aehttp : {e}");
            return ExitCode::from(1);
        }
    };
    if !tty || only_body {
        // Redirigé : seulement le corps, octet pour octet.
        let _ = std::io::stdout().write_all(&resp.body);
    } else {
        println!("{}", status_line(&pal, &resp));
        for (k, v) in &resp.headers {
            println!("{}{} {}", fg(&pal.info, k), fg(&pal.muted, ":"), v);
        }
        let body = body_lines(&resp, Some(&colors));
        if !body.is_empty() {
            println!();
            for l in body {
                println!("{l}");
            }
        }
    }
    if resp.status >= 400 { ExitCode::from(4) } else { ExitCode::SUCCESS }
}

// ---------- Formulaire ----------

#[derive(Clone, Copy, PartialEq)]
enum Focus {
    Method,
    Url,
    Headers,
    Body,
    Response,
}

const FOCUS_ORDER: [Focus; 5] = [Focus::Method, Focus::Url, Focus::Headers, Focus::Body, Focus::Response];

struct Form {
    method: usize,
    url: LineEdit,
    headers: LineEdit,
    body: LineEdit,
}

impl Form {
    fn request(&self) -> Result<Request, String> {
        if self.url.text.trim().is_empty() {
            return Err("URL vide.".into());
        }
        let mut headers = Vec::new();
        for part in self.headers.text.split(';').map(str::trim).filter(|s| !s.is_empty()) {
            let (k, v) = part.split_once(':').ok_or(format!("en-tête « {part} » : forme cle: valeur attendue"))?;
            headers.push((k.trim().to_string(), v.trim().to_string()));
        }
        let body = Some(self.body.text.trim().to_string()).filter(|b| !b.is_empty());
        if let Some(b) = &body {
            if json::parse(b).is_ok() && !headers.iter().any(|(k, _)| k.eq_ignore_ascii_case("content-type")) {
                headers.push(("Content-Type".into(), "application/json".into()));
            }
        }
        Ok(Request { method: METHODS[self.method].into(), url: normalize_url(&self.url.text), headers, body })
    }
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n")
}

fn unesc(s: &str) -> String {
    let mut out = String::new();
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.next() {
                Some('t') => out.push('\t'),
                Some('n') => out.push('\n'),
                Some(o) => out.push(o),
                None => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

/// Historique : méthode, URL, en-têtes, corps (le plus récent en dernier).
fn load_history() -> Vec<[String; 4]> {
    let text = std::fs::read_to_string(widgets::data_file("aehttp.tsv")).unwrap_or_default();
    text.lines()
        .filter_map(|l| {
            let f: Vec<&str> = l.split('\t').collect();
            (f.len() == 4).then(|| [unesc(f[0]), unesc(f[1]), unesc(f[2]), unesc(f[3])])
        })
        .collect()
}

fn save_history(entry: [String; 4]) {
    let mut all = load_history();
    all.retain(|e| e != &entry);
    all.push(entry);
    let start = all.len().saturating_sub(200);
    let text: String = all[start..].iter().map(|e| format!("{}\t{}\t{}\t{}\n", esc(&e[0]), esc(&e[1]), esc(&e[2]), esc(&e[3]))).collect();
    let p = widgets::data_file("aehttp.tsv");
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(p, text);
}

fn form() -> std::io::Result<()> {
    let pal = Palette::current();
    let colors = Colors::from(&pal);
    let history = load_history();
    let mut f = Form { method: 0, url: LineEdit::default(), headers: LineEdit::default(), body: LineEdit::default() };
    if let Some(last) = history.last() {
        f.method = METHODS.iter().position(|m| *m == last[0]).unwrap_or(0);
        f.url = LineEdit::new(&last[1]);
        f.headers = LineEdit::new(&last[2]);
        f.body = LineEdit::new(&last[3]);
    }
    let mut history = history;
    let mut focus = Focus::Url;
    let mut resp: Option<Result<Response, String>> = None;
    let mut body_cache: Vec<String> = Vec::new();
    let mut scroll = 0usize;
    let mut show_headers = false;
    let mut picker: Option<List> = None;
    let mut message = String::new();
    let mut screen = Screen::enter()?;
    screen.clear()?;
    loop {
        let (cols, rows) = aether_cli::tui::size();
        screen.begin()?;
        screen.line(0, 0, &header(&pal, "aehttp", "", "via curl", cols))?;
        let label = |name: &str, fo: Focus| if focus == fo { bold(&pal.accent, &format!("{name:<10}")) } else { fg(&pal.muted, &format!("{name:<10}")) };
        let methods = METHODS
            .iter()
            .enumerate()
            .map(|(i, m)| if i == f.method { bold(if focus == Focus::Method { &pal.accent } else { &pal.text }, &format!("[{m}]")) } else { fg(&pal.muted, &format!(" {m} ")) })
            .collect::<Vec<_>>()
            .join("");
        screen.line(1, 2, &format!("{}{methods}", label("Méthode", Focus::Method)))?;
        let field = |e: &LineEdit, ph: &str| if e.text.is_empty() { fg(&pal.muted, ph) } else { fg(&pal.text, &e.text) };
        screen.line(1, 3, &fit(&format!("{}{}", label("URL", Focus::Url), field(&f.url, ":3000/api ou https://exemple.fr")), cols - 2))?;
        screen.line(1, 4, &fit(&format!("{}{}", label("En-têtes", Focus::Headers), field(&f.headers, "Authorization: Bearer xxx; X-Autre: 1")), cols - 2))?;
        screen.line(1, 5, &fit(&format!("{}{}", label("Corps", Focus::Body), field(&f.body, r#"{"nom": "Ana"}"#)), cols - 2))?;
        screen.line(0, 6, &fg(&pal.selection, &"─".repeat(cols.saturating_sub(1))))?;
        let top = 7usize;
        let view_h = rows.saturating_sub(top + 1).max(1);
        let mut out: Vec<String> = Vec::new();
        match &resp {
            None => out.push(fg(&pal.muted, "Entrée ou F5 pour envoyer · F2 historique")),
            Some(Err(e)) => out.push(fg(&pal.bad, e)),
            Some(Ok(r)) => {
                out.push(status_line(&pal, r));
                if show_headers {
                    for (k, v) in &r.headers {
                        out.push(format!("{}{} {v}", fg(&pal.info, k), fg(&pal.muted, ":")));
                    }
                } else {
                    out.push(fg(&pal.muted, &format!("{} en-têtes (Ctrl+E pour les voir)", r.headers.len())));
                }
                out.push(String::new());
                out.extend(body_cache.iter().cloned());
            }
        }
        scroll = scroll.min(out.len().saturating_sub(view_h));
        for i in 0..view_h {
            screen.line(1, (top + i) as u16, &out.get(scroll + i).map(|l| fit(l, cols.saturating_sub(2))).unwrap_or_default())?;
        }
        if let Some(pl) = picker.as_mut() {
            // Historique par-dessus la réponse, le plus récent en haut.
            let items: Vec<&[String; 4]> = history.iter().rev().collect();
            pl.clamp(items.len(), view_h);
            for i in 0..view_h {
                let y = (top + i) as u16;
                let line = items.get(pl.top + i).map(|e| format!("{} {}", bold(&pal.accent, &format!("{:<7}", e[0])), e[1])).unwrap_or_default();
                if pl.top + i == pl.sel && !items.is_empty() {
                    screen.line(0, y, &highlight(&pal.selection, &fit(&format!(" {line}"), cols - 1), cols - 1))?;
                } else {
                    screen.line(0, y, &fit(&format!(" {line}"), cols - 1))?;
                }
            }
        }
        let foot = if picker.is_some() {
            keys_bar(&pal, &[("Entrée", "reprendre"), ("Suppr", "oublier"), ("Échap", "fermer")], cols)
        } else if !message.is_empty() {
            fg(&pal.warn, &message)
        } else if focus == Focus::Response {
            keys_bar(&pal, &[("↑↓ PgPréc PgSuiv", "défiler"), ("Ctrl+E", "en-têtes"), ("y", "copier le corps"), ("Tab", "formulaire"), ("Échap", "quitter")], cols)
        } else {
            keys_bar(&pal, &[("Tab", "champ suivant"), ("←→", "méthode"), ("Entrée/F5", "envoyer"), ("F2", "historique"), ("Ctrl+E", "en-têtes"), ("Échap", "quitter")], cols)
        };
        screen.line(0, (rows - 1) as u16, &fit(&foot, cols.saturating_sub(1)))?;
        let edit = match focus {
            Focus::Url => Some((&f.url, 3)),
            Focus::Headers => Some((&f.headers, 4)),
            Focus::Body => Some((&f.body, 5)),
            _ => None,
        };
        if let (Some((e, y)), None) = (edit, &picker) {
            screen.show_cursor_at((1 + 10 + e.cursor_col("") as usize).min(cols - 1) as u16, y)?;
        }
        screen.end()?;

        let Some(k) = key_within(Duration::from_secs(1))? else { continue };
        message.clear();
        if widgets::is_ctrl_c(&k) {
            return Ok(());
        }
        if let Some(mut pl) = picker.take() {
            let items: Vec<[String; 4]> = history.iter().rev().cloned().collect();
            if pl.nav(k.code, items.len(), view_h) {
                picker = Some(pl);
                continue;
            }
            match k.code {
                KeyCode::Enter => {
                    if let Some(e) = items.get(pl.sel) {
                        f.method = METHODS.iter().position(|m| *m == e[0]).unwrap_or(0);
                        f.url = LineEdit::new(&e[1]);
                        f.headers = LineEdit::new(&e[2]);
                        f.body = LineEdit::new(&e[3]);
                        focus = Focus::Url;
                    }
                }
                KeyCode::Delete => {
                    if let Some(e) = items.get(pl.sel) {
                        history.retain(|x| x != e);
                        let p = widgets::data_file("aehttp.tsv");
                        let text: String = history.iter().map(|e| format!("{}\t{}\t{}\t{}\n", esc(&e[0]), esc(&e[1]), esc(&e[2]), esc(&e[3]))).collect();
                        let _ = std::fs::write(p, text);
                    }
                    picker = Some(pl);
                }
                _ => {}
            }
            screen.clear()?;
            continue;
        }
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        let send_now = matches!(k.code, KeyCode::F(5)) || (k.code == KeyCode::Enter && focus != Focus::Response);
        if send_now {
            match f.request() {
                Err(e) => message = e,
                Ok(req) => {
                    screen.begin()?;
                    screen.line(1, top as u16, &fg(&pal.warn, &format!("{} {}…", req.method, req.url)))?;
                    screen.end()?;
                    let r = send(&req, true, 60);
                    body_cache = r.as_ref().map(|r| body_lines(r, Some(&colors))).unwrap_or_default();
                    resp = Some(r);
                    scroll = 0;
                    let entry = [METHODS[f.method].to_string(), f.url.text.clone(), f.headers.text.clone(), f.body.text.clone()];
                    save_history(entry.clone());
                    history.retain(|e| e != &entry);
                    history.push(entry);
                }
            }
            continue;
        }
        match k.code {
            KeyCode::Esc => return Ok(()),
            KeyCode::F(2) => {
                if history.is_empty() {
                    message = "Historique vide.".into();
                } else {
                    picker = Some(List::default());
                }
                continue;
            }
            KeyCode::Char('e') if ctrl => {
                show_headers = !show_headers;
                continue;
            }
            KeyCode::Tab | KeyCode::BackTab => {
                let i = FOCUS_ORDER.iter().position(|x| *x == focus).unwrap_or(0);
                let n = FOCUS_ORDER.len();
                focus = FOCUS_ORDER[if k.code == KeyCode::Tab { (i + 1) % n } else { (i + n - 1) % n }];
                continue;
            }
            KeyCode::Up if focus != Focus::Response => {
                let i = FOCUS_ORDER.iter().position(|x| *x == focus).unwrap_or(0);
                focus = FOCUS_ORDER[i.saturating_sub(1)];
                continue;
            }
            KeyCode::Down if focus != Focus::Response => {
                let i = FOCUS_ORDER.iter().position(|x| *x == focus).unwrap_or(0);
                focus = FOCUS_ORDER[(i + 1).min(FOCUS_ORDER.len() - 1)];
                continue;
            }
            _ => {}
        }
        match focus {
            Focus::Method => match k.code {
                KeyCode::Left => f.method = (f.method + METHODS.len() - 1) % METHODS.len(),
                KeyCode::Right | KeyCode::Char(' ') => f.method = (f.method + 1) % METHODS.len(),
                KeyCode::Char(c) => {
                    if let Some(i) = METHODS.iter().position(|m| m.starts_with(c.to_ascii_uppercase())) {
                        f.method = i;
                    }
                }
                _ => {}
            },
            Focus::Url => {
                f.url.handle(&k);
            }
            Focus::Headers => {
                f.headers.handle(&k);
            }
            Focus::Body => {
                f.body.handle(&k);
            }
            Focus::Response => match k.code {
                KeyCode::Up | KeyCode::Char('k') => scroll = scroll.saturating_sub(1),
                KeyCode::Down | KeyCode::Char('j') => scroll += 1,
                KeyCode::PageUp => scroll = scroll.saturating_sub(view_h),
                KeyCode::PageDown => scroll += view_h,
                KeyCode::Home | KeyCode::Char('g') => scroll = 0,
                KeyCode::Char('y') => {
                    if let Some(Ok(r)) = &resp {
                        let text = String::from_utf8_lossy(&r.body).into_owned();
                        let text = json::parse(&text).map(|v: Json| pretty(&v, None)).unwrap_or(text);
                        widgets::copy_osc52(&text);
                        message = "Corps copié.".into();
                    }
                }
                _ => {}
            },
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("usage : aehttp [MÉTHODE] URL [éléments…] [-L] [-v] [-b]");
        println!("  cle:valeur   en-tête          cle=valeur   champ JSON (texte)");
        println!("  cle:=json    champ JSON brut  cle==valeur  paramètre d'URL");
        println!("  :3000/x      http://localhost:3000/x");
        println!("  -L suivre les redirections · -v montrer la requête · -b corps seulement");
        println!("Sans argument : formulaire interactif avec historique.");
        return ExitCode::SUCCESS;
    }
    if !args.is_empty() {
        return cli(&args);
    }
    match form() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("aehttp : {e}");
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn httpie_items() {
        let r = parse_args(&s(&["post", ":3000/users", "nom=Ana Lou", "age:=31", "X-Id:7", "q==chat noir"])).unwrap();
        assert_eq!(r.method, "POST");
        assert_eq!(r.url, "http://localhost:3000/users?q=chat+noir");
        assert_eq!(r.body.as_deref(), Some(r#"{"nom": "Ana Lou", "age": 31}"#));
        assert!(r.headers.contains(&("X-Id".into(), "7".into())));
        assert!(r.headers.iter().any(|(k, _)| k == "Content-Type"));
        let g = parse_args(&s(&["api.exemple.fr/x"])).unwrap();
        assert_eq!((g.method.as_str(), g.url.as_str()), ("GET", "https://api.exemple.fr/x"));
        assert!(parse_args(&s(&["x", "n:={pas json"])).is_err());
        assert_eq!(normalize_url("localhost:8080"), "http://localhost:8080");
    }

    #[test]
    fn curl_output_after_redirect() {
        let out = "HTTP/1.1 301 Moved Permanently\r\nLocation: /b\r\n\r\nHTTP/2 200 \r\ncontent-type: application/json\r\nx-a: 1\r\n\r\n\n@@aether 0.123456";
        let (st, reason, h, t) = parse_curl_output(out).unwrap();
        assert_eq!((st, reason.as_str(), h.len()), (200, "", 2));
        assert!((t - 0.123456).abs() < 1e-9);
        assert_eq!(h[0], ("content-type".into(), "application/json".into()));
    }

    #[test]
    fn history_escaping_and_form() {
        assert_eq!(unesc(&esc("a\tb\\n\nc")), "a\tb\\n\nc");
        let f = Form { method: 1, url: LineEdit::new(":8080"), headers: LineEdit::new("A: 1; B:2"), body: LineEdit::new("{\"x\":1}") };
        let r = f.request().unwrap();
        assert_eq!(r.headers.len(), 3);
        assert_eq!(r.method, "POST");
        let bad = Form { headers: LineEdit::new("oops"), ..f };
        assert!(bad.request().is_err());
    }
}
