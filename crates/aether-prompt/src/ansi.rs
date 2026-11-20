//! Séquences de couleur 24 bits et construction de lignes de prompt.

use unicode_width::UnicodeWidthStr;

/// Shell cible : chacun a sa façon de marquer les séquences « sans largeur »
/// pour que l'éditeur de ligne calcule bien la position du curseur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shell {
    Pwsh,
    Bash,
    Zsh,
    Fish,
    /// Sortie brute (aperçus, tests).
    Plain,
}

impl Shell {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "pwsh" | "powershell" => Some(Shell::Pwsh),
            "bash" => Some(Shell::Bash),
            "zsh" => Some(Shell::Zsh),
            "fish" => Some(Shell::Fish),
            "plain" => Some(Shell::Plain),
            _ => None,
        }
    }

    /// Entoure une séquence invisible.
    fn zero_width(self, seq: &str) -> String {
        match self {
            Shell::Bash => format!("\\[{seq}\\]"),
            Shell::Zsh => format!("%{{{seq}%}}"),
            _ => seq.to_string(),
        }
    }

    /// Échappe le texte visible pour le langage de prompt du shell.
    fn escape_text(self, text: &str) -> String {
        match self {
            Shell::Bash => text.replace('\\', "\\\\").replace('$', "\\044").replace('`', "\\140"),
            Shell::Zsh => text.replace('%', "%%"),
            _ => text.to_string(),
        }
    }
}

pub fn rgb(hex: &str) -> Option<(u8, u8, u8)> {
    let h = hex.strip_prefix('#')?;
    let full: String = match h.len() {
        3 => h.chars().flat_map(|c| [c, c]).collect(),
        6 | 8 => h[..6].to_string(),
        _ => return None,
    };
    let n = u32::from_str_radix(&full, 16).ok()?;
    Some(((n >> 16) as u8, (n >> 8) as u8, n as u8))
}

pub fn fg_seq(hex: &str) -> String {
    rgb(hex).map(|(r, g, b)| format!("\x1b[38;2;{r};{g};{b}m")).unwrap_or_default()
}

pub fn bg_seq(hex: &str) -> String {
    rgb(hex).map(|(r, g, b)| format!("\x1b[48;2;{r};{g};{b}m")).unwrap_or_default()
}

pub const RESET: &str = "\x1b[0m";

#[derive(Debug, Clone, Default)]
pub struct Style<'a> {
    pub fg: Option<&'a str>,
    pub bg: Option<&'a str>,
    pub bold: bool,
}

pub fn fg(c: &str) -> Style<'_> {
    Style { fg: Some(c), bg: None, bold: false }
}

pub fn fg_bold(c: &str) -> Style<'_> {
    Style { fg: Some(c), bg: None, bold: true }
}

pub fn block<'a>(bg: &'a str, text: &'a str, bold: bool) -> Style<'a> {
    Style { fg: Some(text), bg: Some(bg), bold }
}

#[derive(Default)]
struct Line {
    out: String,
    width: usize,
    right: Option<(String, usize)>,
}

/// Assemble les lignes du prompt en suivant leur largeur visible.
pub struct PromptBuilder {
    shell: Shell,
    lines: Vec<Line>,
}

impl PromptBuilder {
    pub fn new(shell: Shell) -> Self {
        Self { shell, lines: vec![Line::default()] }
    }

    fn styled(&self, text: &str, style: &Style) -> String {
        let mut seq = String::new();
        if style.bold {
            seq.push_str("\x1b[1m");
        }
        if let Some(c) = style.fg {
            seq.push_str(&fg_seq(c));
        }
        if let Some(c) = style.bg {
            seq.push_str(&bg_seq(c));
        }
        let mut s = String::new();
        if !seq.is_empty() {
            s.push_str(&self.shell.zero_width(&seq));
        }
        s.push_str(&self.shell.escape_text(text));
        if !seq.is_empty() {
            s.push_str(&self.shell.zero_width(RESET));
        }
        s
    }

    pub fn push(&mut self, text: &str, style: Style) -> &mut Self {
        if text.is_empty() {
            return self;
        }
        let s = self.styled(text, &style);
        let line = self.lines.last_mut().expect("au moins une ligne");
        line.out.push_str(&s);
        line.width += UnicodeWidthStr::width(text);
        self
    }

    pub fn plain(&mut self, text: &str) -> &mut Self {
        self.push(text, Style::default())
    }

    /// Texte aligné à droite sur la ligne courante (nécessite la largeur du terminal).
    pub fn right(&mut self, text: &str, style: Style) -> &mut Self {
        let s = self.styled(text, &style);
        let line = self.lines.last_mut().expect("au moins une ligne");
        line.right = Some((s, UnicodeWidthStr::width(text)));
        self
    }

    pub fn newline(&mut self) -> &mut Self {
        self.lines.push(Line::default());
        self
    }

    pub fn current_width(&self) -> usize {
        self.lines.last().map(|l| l.width).unwrap_or(0)
    }

    pub fn finish(self, columns: Option<usize>) -> String {
        let shell = self.shell;
        let mut out = Vec::new();
        for line in self.lines {
            let mut s = line.out;
            if let Some((right, w)) = line.right {
                match columns {
                    Some(cols) if cols > line.width + w + 1 => {
                        // Sauvegarde du curseur, saut en colonne, texte, restauration :
                        // l'ensemble est invisible pour l'éditeur de ligne.
                        let col = cols - w + 1;
                        let seq = format!("\x1b7\x1b[{col}G{right}\x1b8");
                        s = format!("{}{}", shell.zero_width(&strip_zero_width(shell, &seq)), s);
                    }
                    _ => {}
                }
            }
            out.push(s);
        }
        out.join("\n")
    }
}

/// Retire les marqueurs de largeur nulle déjà posés (pour les imbriquer une fois).
fn strip_zero_width(shell: Shell, s: &str) -> String {
    match shell {
        Shell::Bash => s.replace("\\[", "").replace("\\]", ""),
        Shell::Zsh => s.replace("%{", "").replace("%}", ""),
        _ => s.to_string(),
    }
}

/// Supprime toutes les séquences d'échappement (pour les tests et les largeurs).
pub fn strip_ansi(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            match chars.peek() {
                Some('[') => {
                    chars.next();
                    for c in chars.by_ref() {
                        if c.is_ascii_alphabetic() {
                            break;
                        }
                    }
                }
                Some('7') | Some('8') => {
                    chars.next();
                }
                _ => {}
            }
        } else {
            out.push(c);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors() {
        assert_eq!(rgb("#1e1e2e"), Some((0x1e, 0x1e, 0x2e)));
        assert_eq!(rgb("#fff"), Some((255, 255, 255)));
        assert_eq!(rgb("nope"), None);
        assert_eq!(fg_seq("#ff0000"), "\x1b[38;2;255;0;0m");
    }

    #[test]
    fn zero_width_markers_per_shell() {
        let mut b = PromptBuilder::new(Shell::Bash);
        b.push("~/a$b", fg("#ffffff"));
        let s = b.finish(None);
        assert!(s.starts_with("\\[\x1b[38;2;255;255;255m\\]"), "{s:?}");
        assert!(s.contains("~/a\\044b"));
        let mut z = PromptBuilder::new(Shell::Zsh);
        z.push("100%", fg("#ffffff"));
        let s = z.finish(None);
        assert!(s.contains("%{") && s.contains("100%%"), "{s:?}");
    }

    #[test]
    fn right_alignment_needs_room() {
        let mut b = PromptBuilder::new(Shell::Plain);
        b.plain("gauche").right("14:32", fg("#888888"));
        let s = b.finish(Some(40));
        assert!(s.contains("\x1b[36G"), "{s:?}");
        let mut b = PromptBuilder::new(Shell::Plain);
        b.plain("gauche").right("14:32", fg("#888888"));
        assert_eq!(strip_ansi(&b.finish(Some(8))), "gauche");
    }
}

/// Remplace l'alignement à droite (ESC 7 … ESC 8, en colonnes absolues) par
/// des espaces, pour afficher un prompt dans une zone plus petite que l'écran.
pub fn inline_right(s: &str, width: usize) -> String {
    s.lines()
        .map(|line| {
            let (Some(a), Some(b)) = (line.find("\x1b7"), line.find("\x1b8")) else { return line.to_string() };
            if b < a {
                return line.to_string();
            }
            let inner = &line[a + 2..b];
            let right = match inner.find('G') {
                Some(g) if inner.starts_with("\x1b[") => &inner[g + 1..],
                _ => inner,
            };
            let left = format!("{}{}", &line[..a], &line[b + 2..]);
            let lw = UnicodeWidthStr::width(strip_ansi(&left).as_str());
            let rw = UnicodeWidthStr::width(strip_ansi(right).as_str());
            let pad = width.saturating_sub(lw + rw).max(1);
            format!("{left}{}{right}", " ".repeat(pad))
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod inline_tests {
    use super::*;

    #[test]
    fn right_part_becomes_padding() {
        let mut b = PromptBuilder::new(Shell::Plain);
        b.plain("gauche").right("14:32", fg("#888888"));
        let s = inline_right(&b.finish(Some(40)), 20);
        assert_eq!(strip_ansi(&s), "gauche         14:32");
    }
}
