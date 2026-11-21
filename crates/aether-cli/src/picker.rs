//! Liste filtrable plein écran, façon fzf : on tape, la liste se resserre,
//! Entrée choisit, Échap annule.

use crate::fuzzy;
use crate::tui::{bold, fg, highlight, Palette, Screen};
use crate::{fit, visible_width};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use std::io;

/// Aperçu de l'élément sélectionné (lignes déjà colorées), affiché à droite.
pub type Preview<'a> = &'a dyn Fn(&str) -> Vec<String>;

pub struct Picker<'a> {
    pub title: &'a str,
    pub items: Vec<String>,
    pub query: String,
    pub preview: Option<Preview<'a>>,
}

impl<'a> Picker<'a> {
    pub fn new(title: &'a str, items: Vec<String>) -> Self {
        Self { title, items, query: String::new(), preview: None }
    }

    pub fn query(mut self, q: &str) -> Self {
        self.query = q.to_string();
        self
    }

    pub fn preview(mut self, f: Preview<'a>) -> Self {
        self.preview = Some(f);
        self
    }

    /// Affiche la liste ; renvoie l'élément choisi, ou `None` si annulé.
    pub fn run(mut self) -> io::Result<Option<String>> {
        let pal = Palette::current();
        let mut screen = Screen::enter()?;
        let mut matches = fuzzy::filter(&self.query, &self.items);
        let mut sel = 0usize;
        let mut top = 0usize;
        screen.clear()?;
        loop {
            let (cols, rows) = crate::tui::size();
            let list_h = rows.saturating_sub(3).max(1);
            if sel >= matches.len() {
                sel = matches.len().saturating_sub(1);
            }
            if sel < top {
                top = sel;
            } else if sel >= top + list_h {
                top = sel + 1 - list_h;
            }
            let with_preview = self.preview.is_some() && cols >= 90;
            let list_w = if with_preview { cols / 2 } else { cols };

            screen.begin()?;
            let prompt = format!("{} {}", bold(&pal.accent, "❯"), self.query);
            screen.line(0, 0, &prompt)?;
            let count = format!("  {}/{}  {}", matches.len(), self.items.len(), self.title);
            screen.line(0, 1, &fg(&pal.muted, &fit(&count, cols.saturating_sub(1))))?;
            for row in 0..list_h {
                let y = (row + 2) as u16;
                match matches.get(top + row) {
                    Some(&i) => {
                        let text = &self.items[i];
                        if top + row == sel {
                            let line = format!("{} {}", bold(&pal.accent, "▌"), text);
                            screen.line(0, y, &highlight(&pal.selection, &line, list_w.saturating_sub(1)))?;
                        } else {
                            screen.line(0, y, &format!("  {}", fit(text, list_w.saturating_sub(3))))?;
                        }
                    }
                    None => screen.line(0, y, "")?,
                }
            }
            if with_preview {
                let px = (list_w + 1) as u16;
                let pw = cols.saturating_sub(list_w + 2);
                let lines = matches.get(sel).map(|&i| (self.preview.unwrap())(&self.items[i])).unwrap_or_default();
                for row in 0..list_h + 1 {
                    let y = (row + 1) as u16;
                    screen.put(list_w as u16, y, &fg(&pal.muted, "│"))?;
                    let text = lines.get(row).map(String::as_str).unwrap_or("");
                    screen.put(px, y, &fit(text, pw))?;
                }
            }
            let hint = "Entrée choisir · Échap annuler · ↑↓ naviguer";
            screen.line(0, (rows - 1) as u16, &fg(&pal.muted, &fit(hint, cols.saturating_sub(1))))?;
            let cx = 2 + visible_width(&self.query);
            screen.show_cursor_at(cx.min(cols.saturating_sub(1)) as u16, 0)?;
            screen.end()?;

            let Event::Key(KeyEvent { code, modifiers, kind, .. }) = event::read()? else { continue };
            if kind == KeyEventKind::Release {
                continue;
            }
            let ctrl = modifiers.contains(KeyModifiers::CONTROL);
            let mut changed = false;
            match code {
                KeyCode::Esc => return Ok(None),
                KeyCode::Char('c' | 'g' | 'q') if ctrl => return Ok(None),
                KeyCode::Enter => return Ok(matches.get(sel).map(|&i| self.items[i].clone())),
                KeyCode::Up => sel = sel.saturating_sub(1),
                KeyCode::Char('p' | 'k') if ctrl => sel = sel.saturating_sub(1),
                KeyCode::Down | KeyCode::Tab => sel += 1,
                KeyCode::Char('n' | 'j') if ctrl => sel += 1,
                KeyCode::PageUp => sel = sel.saturating_sub(list_h),
                KeyCode::PageDown => sel += list_h,
                KeyCode::Home => sel = 0,
                KeyCode::End => sel = matches.len().saturating_sub(1),
                KeyCode::Backspace => changed = self.query.pop().is_some(),
                KeyCode::Char('u') if ctrl => {
                    self.query.clear();
                    changed = true;
                }
                KeyCode::Char('w') if ctrl => {
                    let t = self.query.trim_end().rfind(' ').map(|i| i + 1).unwrap_or(0);
                    self.query.truncate(t);
                    changed = true;
                }
                KeyCode::Char(c) if !ctrl => {
                    self.query.push(c);
                    changed = true;
                }
                _ => {}
            }
            if changed {
                matches = fuzzy::filter(&self.query, &self.items);
                sel = 0;
                top = 0;
            }
        }
    }
}
