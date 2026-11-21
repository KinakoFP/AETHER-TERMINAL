//! `aethemes` : choisir un thème depuis le terminal.
//!
//! ```text
//! aethemes config        sélecteur plein écran (↑ ↓, Entrée, confirmation)
//! aethemes list          liste des thèmes
//! aethemes use <id>      appliquer un thème
//! aethemes current       thème actif
//! ```

use aether_cli::{fit, paint, paint_bold, FullScreen};
use aether_config::{edit, Config, ConfigPaths, PromptStyle, Theme, Variant};
use aether_prompt::{ansi::bg_seq, ansi::RESET, render, transient, Context, Shell};
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::{cursor, queue, terminal};
use std::io::Write;
use std::process::ExitCode;

const UI_TEXT: &str = "#cdd6f4";
const UI_MUTED: &str = "#7f849c";
const UI_ACCENT: &str = "#cba6f7";
const UI_BORDER: &str = "#45475a";
const UI_OK: &str = "#a6e3a1";
const UI_WARN: &str = "#f9e2af";

fn style_name(s: Option<PromptStyle>) -> &'static str {
    match s.unwrap_or(PromptStyle::Twoline) {
        PromptStyle::Twoline => "deux lignes",
        PromptStyle::Powerline => "powerline",
        PromptStyle::Pills => "pastilles",
        PromptStyle::Minimal => "minimal",
        PromptStyle::Brackets => "crochets",
        PromptStyle::Breadcrumb => "fil d'Ariane",
        PromptStyle::Box => "cadre",
        PromptStyle::Badge => "badge",
        PromptStyle::Classic => "classique",
        PromptStyle::Capsule => "capsule",
        PromptStyle::Slant => "biseau",
        PromptStyle::Hairline => "trait fin",
        PromptStyle::Ghost => "fantôme",
        PromptStyle::Rail => "rail",
        PromptStyle::Tags => "étiquettes",
    }
}

/// Thèmes dans l'ordre d'affichage : les thèmes complets d'abord.
fn ordered(config: &Config) -> Vec<Theme> {
    const FIRST: [&str; 12] = [
        "aether", "dusk", "ember", "nebula", "minimal", "arch-classic", "hyprdots", "nordic", "neon-city", "vampire-box", "paper", "phosphor",
    ];
    let mut list: Vec<Theme> = FIRST.iter().filter_map(|id| config.themes.get(*id).cloned()).collect();
    let mut rest: Vec<Theme> = config.themes.values().filter(|t| !FIRST.contains(&t.id.as_str())).cloned().collect();
    rest.sort_by_key(|t| (t.builtin, t.name.to_lowercase()));
    list.extend(rest);
    list
}

fn apply(paths: &ConfigPaths, id: &str) -> Result<Option<String>, String> {
    edit::set_top_level_string(paths, "appearance.toml", "theme", id)
        .map(|b| b.map(|p| p.display().to_string()))
        .map_err(|e| e.to_string())
}

/// Lignes de l'aperçu d'un thème, sur son propre fond.
fn preview_lines(theme: &Theme, width: usize) -> Vec<String> {
    let bg = bg_seq(&theme.terminal.background);
    let mut ctx = Context::sample();
    ctx.columns = Some(width.saturating_sub(2));
    // La commande tapée suit le prompt ; l'alignement à droite est ensuite
    // converti en espaces pour tenir dans la zone d'aperçu.
    let raw = format!("{}{}", render(theme, &ctx, Shell::Plain), "\u{1}");
    let s = &theme.syntax;
    let col = |o: &Option<String>| o.clone().unwrap_or_else(|| theme.terminal.foreground.clone());
    let cmd = col(&s.command);
    let arg = theme.argument_color().to_string();
    let flag = col(&s.flag);
    let string = col(&s.string);
    let comment = col(&s.comment);
    let unknown = col(&s.unknown);
    let short = transient(theme, 0, Shell::Plain);
    let mut lines = vec![String::new()];
    lines.push(format!("{short}{} {}", paint_bold(&cmd, "git"), format_args!("{} {} {}", paint(&arg, "commit"), paint(&flag, "-m"), paint(&string, "\"fix: ConPTY\""))));
    lines.push(paint(&comment, "[main 4f2c1a9] fix: ConPTY"));
    lines.push(format!("{short}{} {}", paint_bold(&unknown, "opne"), paint(&arg, ".")));
    lines.push(paint(&unknown, "opne : commande introuvable"));
    let typed = format!("{} {}", paint_bold(&cmd, "open"), paint(&arg, "."));
    let prompt = aether_prompt::ansi::inline_right(&raw.replace('\u{1}', &typed), width.saturating_sub(2));
    for l in prompt.lines() {
        lines.push(l.to_string());
    }
    lines.push(String::new());
    let t = &theme.terminal;
    let normal = [&t.black, &t.red, &t.green, &t.yellow, &t.blue, &t.magenta, &t.cyan, &t.white];
    let bright = [&t.bright_black, &t.bright_red, &t.bright_green, &t.bright_yellow, &t.bright_blue, &t.bright_magenta, &t.bright_cyan, &t.bright_white];
    lines.push(normal.iter().map(|c| paint(c, "███")).collect::<Vec<_>>().join(""));
    lines.push(bright.iter().map(|c| paint(c, "███")).collect::<Vec<_>>().join(""));
    // Le fond du thème doit survivre aux remises à zéro des couleurs.
    lines
        .into_iter()
        .map(|l| {
            let body = fit(&format!(" {l}"), width).replace(RESET, &format!("{RESET}{bg}"));
            format!("{bg}{body}{RESET}")
        })
        .collect()
}

struct Picker {
    themes: Vec<Theme>,
    current: String,
    index: usize,
    filter: Option<String>,
    confirm: bool,
    message: Option<(String, &'static str)>,
}

impl Picker {
    fn visible(&self) -> Vec<usize> {
        let f = self.filter.as_deref().unwrap_or("").to_lowercase();
        (0..self.themes.len()).filter(|&i| f.is_empty() || self.themes[i].name.to_lowercase().contains(&f) || self.themes[i].id.contains(&f)).collect()
    }

    fn draw(&self, out: &mut impl Write) -> std::io::Result<()> {
        let (cols, rows) = terminal::size()?;
        let (cols, rows) = (cols as usize, rows as usize);
        queue!(out, terminal::Clear(terminal::ClearType::All), cursor::MoveTo(0, 0))?;
        if cols < 72 || rows < 20 {
            write!(out, "Fenêtre trop petite pour aethemes ({cols}×{rows}, il faut 72×20).\r\nq pour quitter.")?;
            return out.flush();
        }
        let list_w = 34;
        let prev_w = cols - list_w - 5;
        let visible = self.visible();
        let pos = visible.iter().position(|&i| i == self.index).map(|p| p + 1).unwrap_or(0);
        let mut screen: Vec<String> = Vec::new();
        let head_left = format!("{} {}", paint_bold(UI_ACCENT, "AETHEMES"), paint(UI_MUTED, &format!("{pos}/{}", visible.len())));
        let theme = &self.themes[self.index];
        let variant = if theme.variant == Variant::Light { "clair" } else { "sombre" };
        let head_right = format!("{} {}", paint_bold("#89b4fa", &format!("APERÇU · {}", theme.name)), paint(UI_MUTED, &format!("· {} · {variant}", style_name(theme.prompt.style))));
        screen.push(format!(" {} {} {}", fit(&head_left, list_w), paint(UI_BORDER, "│"), fit(&head_right, prev_w)));
        screen.push(paint(UI_BORDER, &format!(" {}┼{}", "─".repeat(list_w + 1), "─".repeat(prev_w + 1))));

        let body_rows = rows - 6;
        let start = pos.saturating_sub(body_rows).min(visible.len().saturating_sub(body_rows));
        let preview = preview_lines(theme, prev_w);
        for r in 0..body_rows {
            let left = match visible.get(start + r) {
                Some(&i) => {
                    let t = &self.themes[i];
                    let sel = i == self.index;
                    let marker = if sel { paint_bold(UI_ACCENT, "▶") } else { " ".into() };
                    let dots = [t.prompt.colors.path.as_deref(), t.syntax.command.as_deref(), t.prompt.colors.symbol.as_deref()]
                        .iter()
                        .map(|c| paint(c.unwrap_or(&t.terminal.foreground), "■"))
                        .collect::<String>();
                    let active = if t.id == self.current { paint(UI_OK, " ●") } else { "  ".into() };
                    let name = if sel { paint_bold("#f5f5ff", &t.name) } else { paint(UI_TEXT, &t.name) };
                    let tag = if t.builtin { String::new() } else { paint(UI_MUTED, " perso") };
                    let row = format!("{marker} {}{tag}", name);
                    format!("{}{dots}{active}", fit(&row, list_w - 5))
                }
                None => " ".repeat(list_w),
            };
            let right = preview.get(r).cloned().unwrap_or_else(|| " ".repeat(prev_w));
            screen.push(format!(" {} {} {}", fit(&left, list_w), paint(UI_BORDER, "│"), right));
        }
        screen.push(paint(UI_BORDER, &format!(" {}┴{}", "─".repeat(list_w + 1), "─".repeat(prev_w + 1))));
        let status = if self.confirm {
            format!("Appliquer {} ? L'ancien réglage est sauvegardé dans backups/.  {}", paint_bold(UI_WARN, &format!("« {} »", theme.name)), paint(UI_MUTED, "[O/n]"))
        } else if let Some((m, c)) = &self.message {
            paint(c, m)
        } else if let Some(f) = &self.filter {
            format!("{} {}{}", paint(UI_ACCENT, "/"), paint(UI_TEXT, f), paint(UI_ACCENT, "▏"))
        } else {
            String::new()
        };
        screen.push(format!(" {status}"));
        screen.push(paint(UI_MUTED, " ↑↓ naviguer · Entrée choisir · / filtrer · q quitter"));
        for (i, line) in screen.iter().enumerate() {
            queue!(out, cursor::MoveTo(0, i as u16))?;
            write!(out, "{line}")?;
        }
        out.flush()
    }
}

fn run_picker(config: &Config, paths: &ConfigPaths) -> std::io::Result<Option<String>> {
    let themes = ordered(config);
    let current = config.appearance.theme.clone();
    let index = themes.iter().position(|t| t.id == current).unwrap_or(0);
    let mut p = Picker { themes, current, index, filter: None, confirm: false, message: None };
    let _screen = FullScreen::enter()?;
    let mut out = std::io::stdout();
    let mut applied = None;
    loop {
        p.draw(&mut out)?;
        let Event::Key(key) = event::read()? else { continue };
        if key.kind != KeyEventKind::Press {
            continue;
        }
        if key.modifiers.contains(KeyModifiers::CONTROL) && key.code == KeyCode::Char('c') {
            break;
        }
        if p.confirm {
            match key.code {
                KeyCode::Enter | KeyCode::Char('o' | 'O' | 'y' | 'Y') => {
                    let t = p.themes[p.index].clone();
                    match apply(paths, &t.id) {
                        Ok(_) => {
                            p.current = t.id.clone();
                            applied = Some(t.name.clone());
                            p.message = Some((format!("✓ Thème « {} » appliqué. Le prompt change à la prochaine commande.", t.name), UI_OK));
                        }
                        Err(e) => p.message = Some((format!("Échec : {e}"), "#f38ba8")),
                    }
                    p.confirm = false;
                }
                _ => {
                    p.confirm = false;
                    p.message = None;
                }
            }
            continue;
        }
        if let Some(f) = p.filter.as_mut() {
            match key.code {
                KeyCode::Esc => p.filter = None,
                KeyCode::Backspace => {
                    if f.pop().is_none() {
                        p.filter = None;
                    }
                }
                KeyCode::Char(c) => f.push(c),
                KeyCode::Enter => p.confirm = true,
                KeyCode::Up | KeyCode::Down => {}
                _ => {}
            }
            if let Some(&first) = p.visible().first() {
                if !p.visible().contains(&p.index) {
                    p.index = first;
                }
            }
            if !matches!(key.code, KeyCode::Up | KeyCode::Down) {
                continue;
            }
        }
        let visible = p.visible();
        let pos = visible.iter().position(|&i| i == p.index).unwrap_or(0);
        p.message = None;
        match key.code {
            KeyCode::Up | KeyCode::Char('k') if !visible.is_empty() => p.index = visible[(pos + visible.len() - 1) % visible.len()],
            KeyCode::Down | KeyCode::Char('j') if !visible.is_empty() => p.index = visible[(pos + 1) % visible.len()],
            KeyCode::Home => p.index = *visible.first().unwrap_or(&0),
            KeyCode::End => p.index = *visible.last().unwrap_or(&0),
            KeyCode::Enter => p.confirm = true,
            KeyCode::Char('/') => p.filter = Some(String::new()),
            KeyCode::Esc | KeyCode::Char('q') => break,
            _ => {}
        }
    }
    Ok(applied)
}

/// Sortie dans un tube fermé (`| head`) : on s'arrête sans erreur.
fn quiet_pipe() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg = info.to_string();
        if msg.contains("Broken pipe") || msg.contains("os error 232") {
            std::process::exit(0);
        }
        default(info);
    }));
}

fn main() -> ExitCode {
    quiet_pipe();
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (config, paths) = aether_cli::load_config();
    match args.first().map(String::as_str).unwrap_or("config") {
        "config" => match run_picker(&config, &paths) {
            Ok(Some(name)) => println!("Thème « {name} » appliqué."),
            Ok(None) => {}
            Err(e) => {
                eprintln!("aethemes : {e}");
                return ExitCode::from(1);
            }
        },
        "list" | "ls" => {
            for t in ordered(&config) {
                let mark = if t.id == config.appearance.theme { paint(UI_OK, "●") } else { " ".into() };
                let sw: String = [&t.terminal.red, &t.terminal.green, &t.terminal.yellow, &t.terminal.blue, &t.terminal.magenta, &t.terminal.cyan]
                    .iter()
                    .map(|c| paint(c, "■"))
                    .collect();
                println!("{mark} {:<16} {sw}  {}", t.id, paint(UI_MUTED, &format!("{} · {}", t.name, style_name(t.prompt.style))));
            }
        }
        "current" => println!("{}", config.appearance.theme),
        "use" => {
            let Some(id) = args.get(1) else {
                eprintln!("usage : aethemes use <thème>");
                return ExitCode::from(2);
            };
            if !config.themes.contains_key(id) {
                eprintln!("thème inconnu : {id} (aethemes list)");
                return ExitCode::from(1);
            }
            match apply(&paths, id) {
                Ok(_) => println!("Thème « {id} » appliqué."),
                Err(e) => {
                    eprintln!("aethemes : {e}");
                    return ExitCode::from(1);
                }
            }
        }
        "preview" => {
            let id = args.get(1).cloned().unwrap_or_else(|| config.appearance.theme.clone());
            let Some(t) = config.themes.get(&id) else {
                eprintln!("thème inconnu : {id}");
                return ExitCode::from(1);
            };
            for l in preview_lines(t, 70) {
                println!("{l}");
            }
        }
        "--help" | "-h" | "help" => {
            println!("aethemes config        choisir un thème (flèches, Entrée)\naethemes list          lister les thèmes\naethemes use <id>      appliquer un thème\naethemes current       thème actif\naethemes preview [id]  aperçu");
        }
        other => {
            eprintln!("commande inconnue : {other} (aethemes help)");
            return ExitCode::from(2);
        }
    }
    ExitCode::SUCCESS
}
