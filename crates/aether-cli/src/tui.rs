//! Écran des plugins interactifs (aefind, aefiles, aegit, aejump pick).
//!
//! Ces commandes sont souvent appelées par le shell sous la forme
//! `$(aefind files)` : leur sortie standard est capturée et ne doit contenir
//! que le résultat. L'interface est donc dessinée sur le terminal lui-même
//! (`/dev/tty` sous Unix, la sortie d'erreur sous Windows, qui reste reliée
//! à la console).

use aether_config::Theme;
use crossterm::style::{Attribute, Color, SetAttribute, SetBackgroundColor, SetForegroundColor};
use crossterm::{cursor, execute, queue, terminal};
use std::io::{self, IsTerminal, Write};

/// Sortie de l'interface : le terminal, jamais la sortie capturée.
pub fn tty_out() -> Box<dyn Write> {
    #[cfg(unix)]
    {
        if let Ok(f) = std::fs::OpenOptions::new().write(true).open("/dev/tty") {
            return Box::new(io::BufWriter::new(f));
        }
    }
    if io::stdout().is_terminal() {
        Box::new(io::BufWriter::new(io::stdout()))
    } else {
        Box::new(io::BufWriter::new(io::stderr()))
    }
}

/// Taille du terminal en colonnes × lignes, jamais trop petite (certains
/// pseudo-terminaux annoncent 0×0 au démarrage).
pub fn size() -> (usize, usize) {
    let (c, r) = terminal::size().unwrap_or((80, 24));
    let c = if c == 0 { 80 } else { c as usize };
    let r = if r == 0 { 24 } else { r as usize };
    (c.max(20), r.max(6))
}

/// Plein écran (écran alternatif, mode brut, curseur masqué), restauré à la
/// sortie même en cas d'erreur ou de panique.
pub struct Screen {
    pub out: Box<dyn Write>,
}

impl Screen {
    pub fn enter() -> io::Result<Self> {
        let mut out = tty_out();
        terminal::enable_raw_mode()?;
        execute!(out, terminal::EnterAlternateScreen, cursor::Hide)?;
        Ok(Screen { out })
    }

    /// Début d'une image : tout ce qui suit s'affiche d'un coup (pas de clignotement).
    pub fn begin(&mut self) -> io::Result<()> {
        write!(self.out, "\x1b[?2026h")?;
        queue!(self.out, cursor::Hide)
    }

    pub fn end(&mut self) -> io::Result<()> {
        write!(self.out, "\x1b[?2026l")?;
        self.out.flush()
    }

    /// Écrit `text` à la ligne `y`, colonne `x`, et efface le reste de la ligne.
    pub fn line(&mut self, x: u16, y: u16, text: &str) -> io::Result<()> {
        queue!(self.out, cursor::MoveTo(x, y))?;
        write!(self.out, "{text}\x1b[0m")?;
        queue!(self.out, terminal::Clear(terminal::ClearType::UntilNewLine))
    }

    /// Écrit `text` à une position sans rien effacer.
    pub fn put(&mut self, x: u16, y: u16, text: &str) -> io::Result<()> {
        queue!(self.out, cursor::MoveTo(x, y))?;
        write!(self.out, "{text}\x1b[0m")
    }

    pub fn clear(&mut self) -> io::Result<()> {
        queue!(self.out, terminal::Clear(terminal::ClearType::All))
    }

    /// Rend le terminal au shell (pour lancer un éditeur, une commande…).
    pub fn suspend(&mut self) -> io::Result<()> {
        execute!(self.out, cursor::Show, terminal::LeaveAlternateScreen)?;
        terminal::disable_raw_mode()
    }

    /// Reprend le plein écran après [`Screen::suspend`].
    pub fn resume(&mut self) -> io::Result<()> {
        terminal::enable_raw_mode()?;
        execute!(self.out, terminal::EnterAlternateScreen, cursor::Hide, terminal::Clear(terminal::ClearType::All))
    }

    pub fn show_cursor_at(&mut self, x: u16, y: u16) -> io::Result<()> {
        queue!(self.out, cursor::MoveTo(x, y), cursor::Show)
    }
}

impl Drop for Screen {
    fn drop(&mut self) {
        let _ = execute!(self.out, cursor::Show, terminal::LeaveAlternateScreen);
        let _ = terminal::disable_raw_mode();
        let _ = self.out.flush();
    }
}

/// Couleurs des plugins, tirées du thème actif.
#[derive(Debug, Clone)]
pub struct Palette {
    pub accent: String,
    pub text: String,
    pub muted: String,
    pub ok: String,
    pub warn: String,
    pub bad: String,
    pub info: String,
    pub selection: String,
    pub on_accent: String,
}

impl Palette {
    pub fn from_theme(t: &Theme) -> Self {
        let muted = t.syntax.comment.clone().unwrap_or_else(|| t.terminal.bright_black.clone());
        Palette {
            accent: t.prompt.colors.symbol.clone().unwrap_or_else(|| t.ui.accent.clone()),
            text: t.terminal.foreground.clone(),
            muted,
            ok: t.terminal.green.clone(),
            warn: t.terminal.yellow.clone(),
            bad: t.terminal.red.clone(),
            info: t.terminal.blue.clone(),
            selection: t.terminal.selection.clone(),
            on_accent: t.terminal.background.clone(),
        }
    }

    /// Palette du thème actif (configuration de l'utilisateur).
    pub fn current() -> Self {
        let (config, _) = crate::load_config();
        Self::from_theme(&crate::active_theme(&config))
    }
}

fn rgb(hex: &str) -> Color {
    match aether_prompt::ansi::rgb(hex) {
        Some((r, g, b)) => Color::Rgb { r, g, b },
        None => Color::Reset,
    }
}

/// Texte en couleur.
pub fn fg(hex: &str, text: &str) -> String {
    format!("{}{text}{}", SetForegroundColor(rgb(hex)), SetForegroundColor(Color::Reset))
}

/// Texte en gras et en couleur.
pub fn bold(hex: &str, text: &str) -> String {
    format!("{}{}{text}{}{}", SetAttribute(Attribute::Bold), SetForegroundColor(rgb(hex)), SetAttribute(Attribute::NormalIntensity), SetForegroundColor(Color::Reset))
}

/// Texte sur fond coloré.
pub fn on(bg: &str, fg_hex: &str, text: &str) -> String {
    format!(
        "{}{}{text}{}{}",
        SetBackgroundColor(rgb(bg)),
        SetForegroundColor(rgb(fg_hex)),
        SetBackgroundColor(Color::Reset),
        SetForegroundColor(Color::Reset)
    )
}

/// Ligne surlignée sur toute sa largeur (la sélection d'une liste).
pub fn highlight(bg: &str, text: &str, width: usize) -> String {
    format!("{}{}{}", SetBackgroundColor(rgb(bg)), crate::fit(text, width).replace("\x1b[0m", ""), SetBackgroundColor(Color::Reset))
}
