//! Outils communs aux commandes d'Aether (aethemes, plugins).

use aether_prompt::ansi::{bg_seq, fg_seq, RESET};
use crossterm::{cursor, execute, terminal};
use std::io::Write;
use unicode_width::UnicodeWidthStr;

pub use aether_prompt::{active_theme, load_config, strip_ansi};

pub mod data;
pub mod fetch;
pub mod fuzzy;
pub mod help;
pub mod json;
pub mod picker;
pub mod scene;
pub mod bigfont;
pub mod tui;
pub mod widgets;

/// Texte coloré (couleur hexadécimale du thème).
pub fn paint(hex: &str, text: &str) -> String {
    format!("{}{text}{RESET}", fg_seq(hex))
}

pub fn paint_bold(hex: &str, text: &str) -> String {
    format!("\x1b[1m{}{text}{RESET}", fg_seq(hex))
}

pub fn on(bg: &str, fg: &str, text: &str) -> String {
    format!("{}{}{text}{RESET}", bg_seq(bg), fg_seq(fg))
}

/// Largeur visible d'une chaîne qui peut contenir des couleurs.
pub fn visible_width(s: &str) -> usize {
    UnicodeWidthStr::width(strip_ansi(s).as_str())
}

/// Coupe ou complète à `width` colonnes visibles, en gardant les couleurs.
pub fn fit(s: &str, width: usize) -> String {
    let w = visible_width(s);
    if w <= width {
        return format!("{s}{}", " ".repeat(width - w));
    }
    // Coupe en parcourant le texte visible sans casser les séquences.
    let mut out = String::new();
    let mut used = 0;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            out.push(c);
            if let Some(&n) = chars.peek() {
                out.push(n);
                chars.next();
                if n == '[' {
                    for c in chars.by_ref() {
                        out.push(c);
                        if c.is_ascii_alphabetic() {
                            break;
                        }
                    }
                }
            }
            continue;
        }
        let cw = UnicodeWidthStr::width(c.to_string().as_str());
        if used + cw > width.saturating_sub(1) {
            out.push('…');
            used += 1;
            break;
        }
        out.push(c);
        used += cw;
    }
    out.push_str(RESET);
    out.push_str(&" ".repeat(width.saturating_sub(used)));
    out
}

/// Écran plein (mode brut, écran alternatif, curseur masqué), restauré à la
/// sortie, même en cas d'erreur.
pub struct FullScreen;

impl FullScreen {
    pub fn enter() -> std::io::Result<Self> {
        terminal::enable_raw_mode()?;
        execute!(std::io::stdout(), terminal::EnterAlternateScreen, cursor::Hide)?;
        Ok(FullScreen)
    }
}

impl Drop for FullScreen {
    fn drop(&mut self) {
        let _ = execute!(std::io::stdout(), cursor::Show, terminal::LeaveAlternateScreen);
        let _ = terminal::disable_raw_mode();
        let _ = std::io::stdout().flush();
    }
}

/// Chiffres en blocs (5 lignes), pour aeclock et aemeteo (aussi « - », « ° » et « C »).
pub fn big_text(s: &str) -> [String; 5] {
    const GLYPHS: [(char, [&str; 5]); 15] = [
        ('0', ["###", "#.#", "#.#", "#.#", "###"]),
        ('1', [".#.", "##.", ".#.", ".#.", "###"]),
        ('2', ["###", "..#", "###", "#..", "###"]),
        ('3', ["###", "..#", "###", "..#", "###"]),
        ('4', ["#.#", "#.#", "###", "..#", "..#"]),
        ('5', ["###", "#..", "###", "..#", "###"]),
        ('6', ["###", "#..", "###", "#.#", "###"]),
        ('7', ["###", "..#", "..#", "..#", "..#"]),
        ('8', ["###", "#.#", "###", "#.#", "###"]),
        ('9', ["###", "#.#", "###", "..#", "###"]),
        (':', [".", "#", ".", "#", "."]),
        (' ', [".", ".", ".", ".", "."]),
        ('-', ["...", "...", "###", "...", "..."]),
        ('°', ["##", "##", "..", "..", ".."]),
        ('C', ["###", "#..", "#..", "#..", "###"]),
    ];
    let mut rows: [String; 5] = Default::default();
    for (i, ch) in s.chars().enumerate() {
        let Some((_, g)) = GLYPHS.iter().find(|(c, _)| *c == ch) else { continue };
        for (r, row) in rows.iter_mut().enumerate() {
            if i > 0 {
                row.push_str("  ");
            }
            for px in g[r].chars() {
                row.push_str(if px == '#' { "██" } else { "  " });
            }
        }
    }
    rows
}

/// Barre de progression colorée selon le taux.
pub fn bar(ratio: f64, width: usize, ok: &str, warn: &str, bad: &str, empty: &str) -> String {
    let ratio = ratio.clamp(0.0, 1.0);
    let filled = (ratio * width as f64).round() as usize;
    let color = if ratio > 0.85 {
        bad
    } else if ratio > 0.6 {
        warn
    } else {
        ok
    };
    format!("{}{}", paint(color, &"█".repeat(filled)), paint(empty, &"█".repeat(width - filled)))
}

/// Courbe miniature ▁▂▃▄▅▆▇█.
pub fn sparkline(values: &[f64]) -> String {
    const LEVELS: [char; 8] = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    values.iter().map(|v| LEVELS[((v.clamp(0.0, 1.0) * 7.0).round()) as usize]).collect()
}

pub fn human_bytes(b: u64) -> String {
    let gb = b as f64 / 1_073_741_824.0;
    if gb >= 1.0 {
        format!("{gb:.1} Go").replace('.', ",")
    } else {
        format!("{:.0} Mo", b as f64 / 1_048_576.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_pads_and_truncates_with_colors() {
        let s = paint("#ff0000", "bonjour");
        assert_eq!(visible_width(&fit(&s, 10)), 10);
        let cut = fit(&s, 5);
        assert_eq!(visible_width(&cut), 5);
        assert!(strip_ansi(&cut).starts_with("bonj…"));
    }

    #[test]
    fn big_digits() {
        let rows = big_text("14:32");
        assert_eq!(rows[0], "  ██    ██  ██      ██████  ██████");
        assert!(rows.iter().all(|r| r.chars().count() == rows[0].chars().count()));
    }

    #[test]
    fn bars_and_sparklines() {
        assert_eq!(strip_ansi(&bar(0.5, 10, "#0f0", "#ff0", "#f00", "#333")).chars().count(), 10);
        assert_eq!(sparkline(&[0.0, 0.5, 1.0]), "▁▅█");
        assert_eq!(human_bytes(3 * 1_073_741_824 / 2), "1,5 Go");
    }
}
