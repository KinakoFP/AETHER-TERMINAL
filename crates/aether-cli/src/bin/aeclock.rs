//! `aeclock` : grande horloge, couleur d'accent du thème. q ou Échap pour quitter.

use aether_cli::{big_text, paint, paint_bold, visible_width, FullScreen};
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::{cursor, queue, terminal};
use std::io::Write;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// Heure locale : décalage fourni par le shell (AETHER_UTC_OFFSET en minutes),
/// sinon lu sur le système.
fn local_offset_minutes() -> i64 {
    if let Ok(v) = std::env::var("AETHER_UTC_OFFSET") {
        if let Ok(m) = v.parse() {
            return m;
        }
    }
    #[cfg(windows)]
    {
        let out = std::process::Command::new("powershell")
            .args(["-NoProfile", "-Command", "[int][TimeZoneInfo]::Local.GetUtcOffset([DateTime]::Now).TotalMinutes"])
            .output();
        if let Ok(o) = out {
            if let Ok(m) = String::from_utf8_lossy(&o.stdout).trim().parse() {
                return m;
            }
        }
    }
    #[cfg(not(windows))]
    {
        if let Ok(o) = std::process::Command::new("date").arg("+%z").output() {
            let s = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if s.len() == 5 {
                let sign = if s.starts_with('-') { -1 } else { 1 };
                let h: i64 = s[1..3].parse().unwrap_or(0);
                let m: i64 = s[3..5].parse().unwrap_or(0);
                return sign * (h * 60 + m);
            }
        }
    }
    0
}

fn main() -> std::io::Result<()> {
    let (config, _) = aether_cli::load_config();
    let theme = aether_cli::active_theme(&config);
    let accent = theme.prompt.colors.symbol.clone().unwrap_or_else(|| theme.ui.accent.clone());
    let muted = theme.syntax.comment.clone().unwrap_or_else(|| theme.terminal.bright_black.clone());
    let offset = local_offset_minutes() * 60;
    let _screen = FullScreen::enter()?;
    let mut out = std::io::stdout();
    // Ne redessine que si l'heure ou la taille changent, sans jamais effacer
    // tout l'écran : l'ancien Clear(All) toutes les 250 ms faisait clignoter.
    let mut last: Option<(String, u16, u16)> = None;
    loop {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0) + offset;
        let secs = now.rem_euclid(86_400);
        let text = format!("{:02}:{:02}:{:02}", secs / 3600, (secs % 3600) / 60, secs % 60);
        let (cols, lines) = terminal::size()?;
        let resized = last.as_ref().is_none_or(|(_, c, l)| (*c, *l) != (cols, lines));
        if resized || last.as_ref().is_none_or(|(t, _, _)| *t != text) {
            let rows = big_text(&text);
            let w = visible_width(&rows[0]) as u16;
            let x = cols.saturating_sub(w) / 2;
            let y = lines.saturating_sub(7) / 2;
            // Mise à jour synchronisée (DEC 2026) : le terminal affiche l'image d'un coup.
            write!(out, "\x1b[?2026h")?;
            if resized {
                queue!(out, terminal::Clear(terminal::ClearType::All))?;
            }
            for (i, r) in rows.iter().enumerate() {
                queue!(out, cursor::MoveTo(x, y + i as u16))?;
                write!(out, "{}", paint_bold(&accent, r))?;
            }
            if resized {
                let hint = "q pour quitter";
                queue!(out, cursor::MoveTo(cols.saturating_sub(hint.len() as u16) / 2, y + 7))?;
                write!(out, "{}", paint(&muted, hint))?;
            }
            write!(out, "\x1b[?2026l")?;
            out.flush()?;
            last = Some((text, cols, lines));
        }
        if event::poll(Duration::from_millis(250))? {
            if let Event::Key(k) = event::read()? {
                if k.kind == KeyEventKind::Press
                    && (matches!(k.code, KeyCode::Char('q') | KeyCode::Esc)
                        || (k.code == KeyCode::Char('c') && k.modifiers.contains(KeyModifiers::CONTROL)))
                {
                    break;
                }
            }
        }
    }
    Ok(())
}
