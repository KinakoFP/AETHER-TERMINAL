//! `aematrix` : pluie de caractères façon Matrix, aux couleurs du thème.
//!
//! ```text
//! aematrix                    couleur verte du thème
//! aematrix --color cyan       red, green, yellow, blue, magenta, cyan, accent ou #rrggbb
//! aematrix --speed 2          1 (lent) à 5 (rapide)
//! aematrix --density 60       part des colonnes qui pleuvent, en %
//! aematrix --chars binaire    katakana (défaut), binaire, lettres, symboles
//! ```
//!
//! Touches : q ou Échap quitter, Espace pause, + / - vitesse, c couleur suivante.

use aether_cli::tui::Screen;
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use std::process::ExitCode;
use std::time::{Duration, Instant};

const KATAKANA: &str = "ｱｲｳｴｵｶｷｸｹｺｻｼｽｾｿﾀﾁﾂﾃﾄﾅﾆﾇﾈﾉﾊﾋﾌﾍﾎﾏﾐﾑﾒﾓﾔﾕﾖﾗﾘﾙﾚﾛﾜﾝ0123456789Z:.=*+-<>";
const BINARY: &str = "01";
const LETTERS: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789";
const SYMBOLS: &str = "!#$%&*+-/<=>?@[]^{}|~:;.";

/// Petit générateur pseudo-aléatoire (xorshift) : pas besoin de dépendance.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
    fn chance(&mut self, percent: u32) -> bool {
        self.below(100) < percent as usize
    }
}

#[derive(Clone)]
struct Drop {
    head: f32,
    speed: f32,
    len: usize,
}

fn rgb(hex: &str) -> (u8, u8, u8) {
    aether_prompt::ansi::rgb(hex).unwrap_or((0, 255, 70))
}

fn blend(a: (u8, u8, u8), b: (u8, u8, u8), k: f32) -> (u8, u8, u8) {
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * k).round() as u8;
    (l(a.0, b.0), l(a.1, b.1), l(a.2, b.2))
}

struct Options {
    color: String,
    speed: u32,
    density: u32,
    chars: Vec<char>,
}

fn parse() -> Result<Options, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut o = Options { color: "green".into(), speed: 3, density: 70, chars: KATAKANA.chars().collect() };
    let mut i = 0;
    while i < args.len() {
        let val = args.get(i + 1).cloned().unwrap_or_default();
        match args[i].as_str() {
            "--color" | "-c" => o.color = val,
            "--speed" | "-s" => o.speed = val.parse().ok().filter(|v| (1..=5).contains(v)).ok_or("--speed : 1 à 5")?,
            "--density" | "-d" => o.density = val.parse().ok().filter(|v| (5..=100).contains(v)).ok_or("--density : 5 à 100")?,
            "--chars" => {
                o.chars = match val.as_str() {
                    "katakana" => KATAKANA,
                    "binaire" | "binary" => BINARY,
                    "lettres" | "letters" => LETTERS,
                    "symboles" | "symbols" => SYMBOLS,
                    _ => return Err("--chars : katakana, binaire, lettres ou symboles".into()),
                }
                .chars()
                .collect()
            }
            "-h" | "--help" => return Err(String::new()),
            other => return Err(format!("option inconnue : {other}")),
        }
        i += 2;
    }
    Ok(o)
}

const COLORS: [&str; 7] = ["green", "cyan", "blue", "magenta", "red", "yellow", "accent"];

fn resolve(name: &str, theme: &aether_config::Theme) -> String {
    let t = &theme.terminal;
    match name {
        "green" | "vert" => t.green.clone(),
        "cyan" => t.cyan.clone(),
        "blue" | "bleu" => t.blue.clone(),
        "magenta" => t.magenta.clone(),
        "red" | "rouge" => t.red.clone(),
        "yellow" | "jaune" => t.yellow.clone(),
        "accent" => theme.ui.accent.clone(),
        hex if aether_config::validate::is_hex_color(hex) => hex.to_string(),
        _ => t.green.clone(),
    }
}

fn run(mut o: Options) -> std::io::Result<()> {
    let (config, _) = aether_cli::load_config();
    let theme = aether_cli::active_theme(&config);
    let bg = rgb(&theme.terminal.background);
    let white = rgb(&theme.terminal.bright_white);
    let mut base = rgb(&resolve(&o.color, &theme));
    let mut color_i = COLORS.iter().position(|c| *c == o.color).unwrap_or(0);
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(42) | 1;
    let mut rng = Rng(seed);
    let mut screen = Screen::enter()?;
    screen.clear()?;
    let (mut cols, mut rows) = aether_cli::tui::size();
    // Les katakana demi-chasse font une colonne : une goutte par colonne.
    let mut glyphs: Vec<Vec<char>> = vec![vec![' '; cols]; rows];
    let mut drops: Vec<Option<Drop>> = vec![None; cols];
    let mut paused = false;
    let frame = Duration::from_millis(50);
    loop {
        let started = Instant::now();
        let (c, r) = aether_cli::tui::size();
        if (c, r) != (cols, rows) {
            (cols, rows) = (c, r);
            glyphs = vec![vec![' '; cols]; rows];
            drops = vec![None; cols];
            screen.clear()?;
        }
        if !paused {
            let speed = o.speed as f32 * 0.22;
            for (x, d) in drops.iter_mut().enumerate() {
                match d {
                    None => {
                        if rng.chance(o.density / 12 + 1) {
                            *d = Some(Drop { head: 0.0, speed: speed * (0.6 + rng.below(80) as f32 / 100.0), len: 6 + rng.below(rows.max(8)) });
                        }
                    }
                    Some(drop) => {
                        drop.head += drop.speed;
                        let y = drop.head as usize;
                        if y < rows {
                            glyphs[y][x] = o.chars[rng.below(o.chars.len())];
                        }
                        if drop.head as usize > rows + drop.len {
                            *d = None;
                        }
                    }
                }
                // Quelques caractères changent en route, comme dans le film.
                if rng.chance(2) {
                    let y = rng.below(rows);
                    if glyphs[y][x] != ' ' {
                        glyphs[y][x] = o.chars[rng.below(o.chars.len())];
                    }
                }
            }
        }
        screen.begin()?;
        for (y, row) in glyphs.iter().enumerate() {
            let mut line = String::with_capacity(cols * 20);
            let mut last: Option<(u8, u8, u8)> = None;
            for (x, &ch) in row.iter().enumerate() {
                let shade = drops[x].as_ref().and_then(|d| {
                    let head = d.head as usize;
                    (y <= head && head - y <= d.len).then(|| (head - y) as f32 / d.len as f32)
                });
                let (glyph, color) = match shade {
                    Some(0.0) if ch != ' ' => (ch, Some(white)),
                    Some(k) if ch != ' ' => (ch, Some(blend(base, bg, k.powf(1.4) * 0.92))),
                    _ => (' ', None),
                };
                if let Some(c) = color {
                    if last != Some(c) {
                        line.push_str(&format!("\x1b[38;2;{};{};{}m", c.0, c.1, c.2));
                        last = Some(c);
                    }
                }
                line.push(glyph);
            }
            screen.line(0, y as u16, &line)?;
        }
        if paused {
            screen.put(1, 0, "\x1b[7m pause · Espace pour reprendre \x1b[0m")?;
        }
        screen.end()?;
        let wait = frame.saturating_sub(started.elapsed());
        if event::poll(wait)? {
            if let Event::Key(k) = event::read()? {
                if k.kind == KeyEventKind::Release {
                    continue;
                }
                match k.code {
                    KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
                    KeyCode::Char('c') if k.modifiers.contains(KeyModifiers::CONTROL) => return Ok(()),
                    KeyCode::Char(' ') => paused = !paused,
                    KeyCode::Char('+') => o.speed = (o.speed + 1).min(5),
                    KeyCode::Char('-') => o.speed = o.speed.saturating_sub(1).max(1),
                    KeyCode::Char('c') => {
                        color_i = (color_i + 1) % COLORS.len();
                        base = rgb(&resolve(COLORS[color_i], &theme));
                    }
                    _ => {}
                }
            }
        }
    }
}

fn main() -> ExitCode {
    match parse() {
        Ok(o) => match run(o) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("aematrix : {e}");
                ExitCode::from(1)
            }
        },
        Err(e) => {
            if !e.is_empty() {
                eprintln!("aematrix : {e}");
            }
            eprintln!("usage : aematrix [--color green|cyan|blue|magenta|red|yellow|accent|#rrggbb] [--speed 1-5] [--density 5-100] [--chars katakana|binaire|lettres|symboles]");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rng_and_blend() {
        let mut r = Rng(7);
        assert!((0..100).all(|_| r.below(5) < 5));
        assert_eq!(blend((0, 0, 0), (200, 100, 50), 0.5), (100, 50, 25));
        assert_eq!(rgb("#00ff00"), (0, 255, 0));
    }
}
