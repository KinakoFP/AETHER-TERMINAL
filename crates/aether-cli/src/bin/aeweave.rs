//! `aeweave` : un métier à tisser. La navette fait l'aller-retour, chaque
//! passage ajoute un fil de trame, et un tartan apparaît rang après rang.
//!
//! ```text
//! aeweave                    sergé, tartan du thème
//! aeweave --armure satin     toile, serge, satin, chevron
//! ```
//!
//! Touches : a armure suivante, c tartan suivant, Espace pause, q quitter.

use aether_cli::scene::{self, mix, Args, Canvas, Colors, Ctx, Key, Rgb, Scene};
use std::process::ExitCode;

const USAGE: &str = "usage : aeweave [--armure toile|serge|satin|chevron] [--speed 1-5]";
const WEAVES: [&[&str]; 4] = [&["toile", "plain"], &["serge", "sergé", "twill"], &["satin"], &["chevron", "herringbone"]];
const TARTANS: usize = 3;

/// Le fil de chaîne (vertical) passe-t-il dessus en (x, y) ?
fn warp_on_top(weave: usize, x: i64, y: i64) -> bool {
    match weave {
        0 => (x + y).rem_euclid(2) == 0,
        2 => (x * 2 + y).rem_euclid(5) == 0,
        3 => {
            let xx = if (x / 8).rem_euclid(2) == 0 { x } else { -x };
            (xx + y).rem_euclid(4) < 2
        }
        _ => (x + y).rem_euclid(4) < 2,
    }
}

/// Couleur du fil n° `i` dans la suite (le « sett ») d'un tartan.
fn sett(tartan: usize, i: usize, c: &Colors) -> Rgb {
    let dark = mix(c.bg, c.fg, 0.12);
    let seq: Vec<(Rgb, usize)> = match tartan {
        1 => vec![(c.accent, 6), (dark, 6), (c.pink, 2), (dark, 6)],
        2 => vec![(c.cyan, 4), (c.blue, 8), (c.white, 1), (c.blue, 8)],
        _ => vec![(c.red, 8), (c.green, 4), (c.blue, 6), (c.yellow, 1), (c.blue, 6), (c.green, 4)],
    };
    let total: usize = seq.iter().map(|s| s.1).sum();
    let mut k = i % total;
    for (col, n) in seq {
        if k < n {
            return col;
        }
        k -= n;
    }
    c.fg
}

struct Weave {
    w: usize,
    h: usize,
    weave: usize,
    tartan: usize,
    /// Rangs déjà tissés : (n° du rang, armure, tartan).
    rows: Vec<(i64, usize, usize)>,
    next: i64,
    shuttle: f32,
}

impl Weave {
    fn new(weave: usize) -> Self {
        Weave { w: 0, h: 0, weave, tartan: 0, rows: Vec::new(), next: 0, shuttle: 0.0 }
    }

    fn cloth_rows(&self) -> usize {
        self.h.saturating_sub(4).max(1)
    }
}

impl Scene for Weave {
    fn resize(&mut self, w: usize, h: usize, _cx: &mut Ctx) {
        self.w = w;
        self.h = h;
        self.rows.clear();
        self.shuttle = 0.0;
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let w = self.w as f32;
        // La navette avance ; à chaque traversée, un rang de plus.
        self.shuttle += (w / 18.0).max(1.5);
        if self.shuttle > w + 3.0 {
            self.rows.push((self.next, self.weave, self.tartan));
            self.next += 1;
            self.shuttle = 0.0;
            if self.rows.len() > self.cloth_rows() {
                self.rows.remove(0);
            }
        }
        let shade = |col: Rgb, on_top: bool| if on_top { col } else { mix(col, c.bg, 0.25) };
        for (y, &(n, weave, tartan)) in self.rows.iter().enumerate() {
            for x in 0..self.w {
                let up = warp_on_top(weave, x as i64, n);
                let (ch, col) = if up { ('┃', sett(tartan, x, &c)) } else { ('━', sett(tartan, n as usize, &c)) };
                cv.set(x as i32, y as i32, ch, shade(col, true));
                cv.back(x as i32, y as i32, shade(if up { sett(tartan, n as usize, &c) } else { sett(tartan, x, &c) }, false));
            }
        }
        // Le rang en cours : la trame suit la navette (de gauche à droite un
        // rang sur deux, puis dans l'autre sens).
        let y = self.rows.len() as i32;
        let forward = self.next % 2 == 0;
        let pos = if forward { self.shuttle } else { w - self.shuttle };
        for x in 0..self.w as i32 {
            let woven = if forward { (x as f32) < pos } else { (x as f32) > pos };
            let warp = sett(self.tartan, x as usize, &c);
            if woven {
                let up = warp_on_top(self.weave, x as i64, self.next);
                let weft = sett(self.tartan, self.next as usize, &c);
                cv.set(x, y, if up { '┃' } else { '━' }, if up { warp } else { weft });
            } else {
                cv.set(x, y, '│', mix(warp, c.bg, 0.3));
            }
            // Les fils de chaîne encore libres, jusqu'aux lisses.
            for yy in y + 1..self.h as i32 - 1 {
                let lifted = warp_on_top(self.weave, x as i64, self.next);
                let ch = if yy == self.h as i32 - 2 { if lifted { '╽' } else { '╿' } } else { '│' };
                cv.set(x, yy, ch, mix(warp, c.bg, 0.45));
            }
        }
        let sx = pos.round() as i32;
        cv.text(sx - 2, y, if forward { "═══▶" } else { "◀═══" }, c.white);
        cv.text(1, self.h as i32 - 1, &format!("{} · rang {}", WEAVES[self.weave][0], self.next), c.muted);
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Char('a') => {
                self.weave = (self.weave + 1) % WEAVES.len();
                cx.say(WEAVES[self.weave][0]);
            }
            Key::Char('c') => self.tartan = (self.tartan + 1) % TARTANS,
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        40
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("a", "armure"), ("c", "tartan")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aeweave", USAGE);
    let weave = a.choice(&["--armure", "--weave", "-a"], &WEAVES).unwrap_or(1);
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aeweave", speed, Weave::new(weave))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        for w in 0..WEAVES.len() {
            scene::smoke(|| Weave::new(w));
        }
    }

    #[test]
    fn weaves_interlace() {
        // Chaque armure fait passer la chaîne dessus et dessous dans un rang.
        for weave in 0..WEAVES.len() {
            for y in 0..10 {
                let up = (0..20).filter(|&x| warp_on_top(weave, x, y)).count();
                assert!(up > 0 && up < 20, "armure {weave}, rang {y}");
            }
        }
        // La toile alterne une case sur deux.
        assert!(warp_on_top(0, 0, 0) && !warp_on_top(0, 1, 0) && !warp_on_top(0, 0, 1));
    }
}
