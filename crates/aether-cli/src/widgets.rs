//! Briques communes des plugins plein écran (aedisk, aeport, aessh, aedocker,
//! aelog, aejson, aehttp, aemeteo, aemusic) : liste avec sélection, ligne de
//! saisie, barre de touches, commandes lancées hors du plein écran,
//! presse-papiers par OSC 52.

use crate::tui::{bold, fg, on, Palette, Screen};
use crate::{fit, visible_width};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use std::io::{self, Write};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

/// Sélection et défilement d'une liste.
#[derive(Default, Debug, Clone, Copy)]
pub struct List {
    pub sel: usize,
    pub top: usize,
}

impl List {
    /// Garde la sélection dans la liste et visible dans `h` lignes.
    pub fn clamp(&mut self, len: usize, h: usize) {
        if self.sel >= len {
            self.sel = len.saturating_sub(1);
        }
        if self.sel < self.top {
            self.top = self.sel;
        } else if h > 0 && self.sel >= self.top + h {
            self.top = self.sel + 1 - h;
        }
        if len <= h {
            self.top = 0;
        }
    }

    /// Touches de déplacement (j k ↑ ↓ g G Début Fin PgPréc PgSuiv). Vrai si la touche a servi.
    pub fn nav(&mut self, code: KeyCode, len: usize, page: usize) -> bool {
        match code {
            KeyCode::Char('j') | KeyCode::Down => self.sel = (self.sel + 1).min(len.saturating_sub(1)),
            KeyCode::Char('k') | KeyCode::Up => self.sel = self.sel.saturating_sub(1),
            KeyCode::Char('g') | KeyCode::Home => self.sel = 0,
            KeyCode::Char('G') | KeyCode::End => self.sel = len.saturating_sub(1),
            KeyCode::PageDown => self.sel = (self.sel + page.max(1)).min(len.saturating_sub(1)),
            KeyCode::PageUp => self.sel = self.sel.saturating_sub(page.max(1)),
            _ => return false,
        }
        true
    }
}

/// Résultat d'une touche dans une ligne de saisie.
#[derive(Debug, PartialEq, Eq)]
pub enum Edit {
    Continue,
    Submit,
    Cancel,
}

/// Ligne de saisie avec curseur (←, →, Début, Fin, Retour arrière, Suppr, Ctrl+U).
#[derive(Default, Debug, Clone)]
pub struct LineEdit {
    pub text: String,
    pub cursor: usize,
}

impl LineEdit {
    pub fn new(text: &str) -> Self {
        Self { text: text.to_string(), cursor: text.chars().count() }
    }

    fn byte(&self, i: usize) -> usize {
        self.text.char_indices().nth(i).map(|(b, _)| b).unwrap_or(self.text.len())
    }

    pub fn handle(&mut self, k: &KeyEvent) -> Edit {
        let len = self.text.chars().count();
        let ctrl = k.modifiers.contains(KeyModifiers::CONTROL);
        match k.code {
            KeyCode::Enter => return Edit::Submit,
            KeyCode::Esc => return Edit::Cancel,
            KeyCode::Left => self.cursor = self.cursor.saturating_sub(1),
            KeyCode::Right => self.cursor = (self.cursor + 1).min(len),
            KeyCode::Home => self.cursor = 0,
            KeyCode::End => self.cursor = len,
            KeyCode::Backspace if self.cursor > 0 => {
                let b = self.byte(self.cursor - 1);
                self.text.remove(b);
                self.cursor -= 1;
            }
            KeyCode::Delete if self.cursor < len => {
                let b = self.byte(self.cursor);
                self.text.remove(b);
            }
            KeyCode::Char('u') if ctrl => {
                self.text.clear();
                self.cursor = 0;
            }
            KeyCode::Char(c) if !ctrl => {
                let b = self.byte(self.cursor);
                self.text.insert(b, c);
                self.cursor += 1;
            }
            _ => {}
        }
        Edit::Continue
    }

    /// Colonne du curseur quand la ligne est affichée après `label`.
    pub fn cursor_col(&self, label: &str) -> u16 {
        let before: String = self.text.chars().take(self.cursor).collect();
        (visible_width(label) + visible_width(&before)) as u16
    }
}

/// Attend une touche pendant `timeout` au plus (None : rien, ou autre événement).
pub fn key_within(timeout: Duration) -> io::Result<Option<KeyEvent>> {
    if !event::poll(timeout)? {
        return Ok(None);
    }
    match event::read()? {
        Event::Key(k) if k.kind != KeyEventKind::Release => Ok(Some(k)),
        _ => Ok(None),
    }
}

pub fn is_ctrl_c(k: &KeyEvent) -> bool {
    k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('c')
}

/// Ligne du haut : titre en couleur à gauche, détails à droite.
pub fn header(pal: &Palette, title: &str, left: &str, right: &str, cols: usize) -> String {
    let l = format!("{} {}", on(&pal.accent, &pal.on_accent, &format!(" {title} ")), left);
    let r = fg(&pal.muted, right);
    let room = cols.saturating_sub(visible_width(&r) + 2);
    let l = if visible_width(&l) > room { fit(&l, room) } else { l };
    let gap = cols.saturating_sub(visible_width(&l) + visible_width(&r) + 1);
    format!("{l}{}{r}", " ".repeat(gap))
}

/// Barre des touches : « q quitter · / filtrer ».
pub fn keys_bar(pal: &Palette, keys: &[(&str, &str)], cols: usize) -> String {
    let s = keys.iter().map(|(k, d)| format!("{} {}", bold(&pal.text, k), fg(&pal.muted, d))).collect::<Vec<_>>().join(&fg(&pal.muted, " · "));
    fit(&s, cols.saturating_sub(1))
}

/// Colonnes d'un tableau : chaque texte coupé ou complété à sa largeur.
pub fn row(cells: &[(&str, usize)]) -> String {
    cells.iter().map(|(t, w)| fit(t, *w)).collect::<Vec<_>>().join(" ")
}

/// Quand attendre Entrée après une commande lancée hors du plein écran.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wait {
    Never,
    Always,
    /// Seulement si la commande échoue (pour lire son message).
    OnError,
}

/// Lance un programme hors du plein écran (ssh, éditeur…), puis revient.
pub fn run_outside(screen: &mut Screen, prog: &str, args: &[String], cwd: Option<&Path>, wait: Wait) -> Result<i32, String> {
    screen.suspend().map_err(|e| e.to_string())?;
    let mut c = Command::new(prog);
    c.args(args);
    if let Some(d) = cwd {
        c.current_dir(d);
    }
    let status = c.status();
    let failed = !matches!(&status, Ok(s) if s.success());
    if wait == Wait::Always || (wait == Wait::OnError && failed) {
        let mut out = io::stdout();
        let _ = write!(out, "\n\x1b[2m── Entrée pour revenir ──\x1b[0m");
        let _ = out.flush();
        let mut s = String::new();
        let _ = io::stdin().read_line(&mut s);
    }
    screen.resume().map_err(|e| e.to_string())?;
    match status {
        Ok(s) => Ok(s.code().unwrap_or(-1)),
        Err(e) => Err(format!("impossible de lancer {prog} : {e}")),
    }
}

/// Lance un programme et renvoie sa sortie (erreur : sa sortie d'erreur).
pub fn capture(prog: &str, args: &[&str]) -> Result<String, String> {
    let out = Command::new(prog)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| if e.kind() == io::ErrorKind::NotFound { format!("{prog} introuvable") } else { format!("{prog} : {e}") })?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if err.is_empty() { format!("{prog} : code {}", out.status.code().unwrap_or(-1)) } else { err })
    }
}

/// Copie dans le presse-papiers par OSC 52 (Aether, Windows Terminal, kitty, iTerm2…).
pub fn copy_osc52(text: &str) {
    let mut out = crate::tui::tty_out();
    let _ = write!(out, "\x1b]52;c;{}\x07", crate::fetch::base64(text.as_bytes()));
    let _ = out.flush();
}

/// Demande à Aether d'ouvrir une fenêtre avec un profil (ignoré ailleurs).
pub fn open_profile_in_aether(profile: &str) -> bool {
    if std::env::var("TERM_PROGRAM").ok().as_deref() != Some("Aether") {
        return false;
    }
    let mut out = crate::tui::tty_out();
    let _ = write!(out, "\x1b]6973;open;{profile}\x07");
    out.flush().is_ok()
}

/// Ouvre un fichier ou une URL avec l'application par défaut, sans attendre.
pub fn open_default(target: &str) -> io::Result<()> {
    let mut c = if cfg!(windows) {
        let mut c = Command::new("cmd");
        c.args(["/C", "start", "", target]);
        c
    } else if cfg!(target_os = "macos") {
        let mut c = Command::new("open");
        c.arg(target);
        c
    } else {
        let mut c = Command::new("xdg-open");
        c.arg(target);
        c
    };
    c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().map(|_| ())
}

/// Boîte centrée (aide, détails) dessinée par-dessus l'écran.
pub fn draw_box(screen: &mut Screen, pal: &Palette, title: &str, lines: &[String], width: usize) -> io::Result<()> {
    let (cols, rows) = crate::tui::size();
    let bw = width.min(cols.saturating_sub(4)).max(20);
    let bh = (lines.len() + 4).min(rows.saturating_sub(2));
    let bx = ((cols - bw) / 2) as u16;
    let by = ((rows - bh) / 2) as u16;
    let line = |s: &str| format!("{}{}{}", fg(&pal.accent, "│ "), fit(s, bw.saturating_sub(4)), fg(&pal.accent, " │"));
    screen.put(bx, by, &fg(&pal.accent, &format!("╭{}╮", "─".repeat(bw - 2))))?;
    screen.put(bx, by + 1, &line(&bold(&pal.accent, title)))?;
    for (i, l) in lines.iter().enumerate().take(bh.saturating_sub(4)) {
        screen.put(bx, by + 2 + i as u16, &line(l))?;
    }
    screen.put(bx, by + bh as u16 - 2, &line(&fg(&pal.muted, "une touche pour fermer")))?;
    screen.put(bx, by + bh as u16 - 1, &fg(&pal.accent, &format!("╰{}╯", "─".repeat(bw - 2))))
}

/// Liste d'aide « touche → effet » pour `draw_box`.
pub fn help_lines(pal: &Palette, keys: &[(&str, &str)]) -> Vec<String> {
    keys.iter().map(|(k, d)| format!("{}{d}", bold(&pal.text, &fit(k, 20)))).collect()
}

/// Taille lisible : 512 o, 3,4 Ko, 12 Mo, 1,5 Go.
pub fn size_text(b: u64) -> String {
    const K: f64 = 1024.0;
    let f = b as f64;
    let s = if f < K {
        format!("{b} o")
    } else if f < K * K {
        format!("{:.1} Ko", f / K)
    } else if f < K * K * K {
        format!("{:.1} Mo", f / K / K)
    } else if f < K * K * K * K {
        format!("{:.1} Go", f / K / K / K)
    } else {
        format!("{:.1} To", f / K / K / K / K)
    };
    s.replace(".0 ", " ").replace('.', ",")
}

/// Fichier de données d'Aether (`<config>/data/<nom>`).
pub fn data_file(name: &str) -> std::path::PathBuf {
    aether_config::ConfigPaths::discover().root.join("data").join(name)
}

/// Éditeur de texte de l'utilisateur ($VISUAL, $EDITOR, sinon un éditeur courant).
pub fn editor() -> String {
    for v in ["VISUAL", "EDITOR"] {
        if let Ok(e) = std::env::var(v) {
            if !e.trim().is_empty() {
                return e;
            }
        }
    }
    if cfg!(windows) { "notepad".into() } else { "nano".into() }
}

/// Toupie pour les attentes (index de trame).
pub fn spinner(i: usize) -> char {
    ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏'][i % 10]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(c: KeyCode) -> KeyEvent {
        KeyEvent::new(c, KeyModifiers::NONE)
    }

    #[test]
    fn line_edit() {
        let mut e = LineEdit::new("héllo");
        assert_eq!(e.cursor, 5);
        e.handle(&key(KeyCode::Left));
        e.handle(&key(KeyCode::Backspace));
        assert_eq!(e.text, "hélo");
        e.handle(&key(KeyCode::Home));
        e.handle(&key(KeyCode::Char('»')));
        assert_eq!(e.text, "»hélo");
        assert_eq!(e.cursor_col("> "), 3);
        assert_eq!(e.handle(&key(KeyCode::Enter)), Edit::Submit);
    }

    #[test]
    fn list_nav_and_clamp() {
        let mut l = List::default();
        l.nav(KeyCode::Char('G'), 50, 10);
        l.clamp(50, 10);
        assert_eq!((l.sel, l.top), (49, 40));
        l.nav(KeyCode::PageUp, 50, 10);
        l.clamp(50, 10);
        assert_eq!((l.sel, l.top), (39, 39));
        l.clamp(5, 10);
        assert_eq!((l.sel, l.top), (4, 0));
    }

    #[test]
    fn sizes() {
        assert_eq!(size_text(512), "512 o");
        assert_eq!(size_text(3 * 1024 + 400), "3,4 Ko");
        assert_eq!(size_text(5 * 1024 * 1024 * 1024), "5 Go");
    }
}
