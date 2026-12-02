//! `aeplasma` : le plasma des démos des années 90, avec les couleurs du
//! thème (il change de lui-même avec aethemes).
//!
//! ```text
//! aeplasma               premier effet, en caractères
//! aeplasma --blocs       en blocs pleins
//! aeplasma --effet 2     1 à 3
//! ```
//!
//! Touches : e effet suivant, b blocs / caractères, Espace pause, q quitter.

use aether_cli::scene::{self, ramp, Args, Canvas, Ctx, Key, Rgb, Scene};
use std::process::ExitCode;

const USAGE: &str = "usage : aeplasma [--effet 1-3] [--blocs] [--speed 1-5]";
const GLYPHS: &[char] = &['·', '.', ':', '-', '=', '+', '*', '#', '%', '@'];
const SHADES: &[char] = &['░', '░', '▒', '▒', '▓', '▓', '█', '█', '█', '█'];

struct Plasma {
    w: usize,
    h: usize,
    effect: usize,
    blocks: bool,
}

impl Plasma {
    fn value(&self, x: f32, y: f32, t: f32) -> f32 {
        let (w, h) = (self.w as f32, self.h as f32);
        let v = match self.effect {
            1 => {
                // Anneaux qui se croisent autour de deux centres mobiles.
                let (ax, ay) = (w * (0.5 + 0.3 * (t * 0.4).sin()), h * (0.5 + 0.3 * (t * 0.3).cos()));
                let (bx, by) = (w * (0.5 + 0.3 * (t * 0.25).cos()), h * (0.5 + 0.3 * (t * 0.35).sin()));
                let da = (((x - ax) / 2.0).powi(2) + (y - ay).powi(2)).sqrt();
                let db = (((x - bx) / 2.0).powi(2) + (y - by).powi(2)).sqrt();
                (da / 2.5 - t).sin() + (db / 3.0 + t * 0.8).sin()
            }
            2 => {
                // Interférences diagonales.
                let xx = x / 2.0;
                (xx / 5.0 + t).sin() * (y / 4.0 - t * 0.6).cos() + ((xx + y) / 6.0 + t * 0.7).sin() + ((xx - y) / 7.0 - t * 0.5).cos()
            }
            _ => {
                let xx = x / 2.0;
                let (cxp, cyp) = (xx - w / 4.0 + (t * 0.7).sin() * w / 8.0, y - h / 2.0 + (t * 0.5).cos() * h / 4.0);
                (xx / 6.0 + t).sin() + ((y / 3.0 + t) / 1.5).sin() + ((xx + y + t) / 8.0).sin() + ((cxp * cxp + cyp * cyp).sqrt() / 3.5 - t).sin()
            }
        };
        let n = if self.effect == 1 { 2.0 } else { 4.0 };
        (v + n) / (2.0 * n)
    }
}

impl Scene for Plasma {
    fn resize(&mut self, w: usize, h: usize, _cx: &mut Ctx) {
        self.w = w;
        self.h = h;
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let t = cx.t as f32 * 0.08;
        let pal: [Rgb; 9] = [c.blue, c.cyan, c.green, c.yellow, c.orange, c.red, c.pink, c.accent, c.blue];
        let glyphs = if self.blocks { SHADES } else { GLYPHS };
        for y in 0..self.h {
            for x in 0..self.w {
                let v = self.value(x as f32, y as f32, t);
                // La couleur tourne doucement dans la palette.
                let hue = (v * 1.5 + t * 0.05).rem_euclid(1.0);
                let bright = ((v * std::f32::consts::TAU * 1.5).sin().abs()).min(0.999);
                let col = c.fade(ramp(&pal, hue), 0.35 + 0.65 * bright);
                cv.set(x as i32, y as i32, glyphs[(bright * glyphs.len() as f32) as usize], col);
            }
        }
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Char('e') => {
                self.effect = (self.effect + 1) % 3;
                cx.say(format!("effet {}", self.effect + 1));
            }
            Key::Char('b') => self.blocks = !self.blocks,
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        60
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("e", "effet suivant"), ("b", "blocs / caractères")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aeplasma", USAGE);
    let effect = a.number(&["--effet", "--effect", "-e"], 1, 3, 1) as usize - 1;
    let blocks = a.flag(&["--blocs", "--blocks", "-b"]);
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aeplasma", speed, Plasma { w: 0, h: 0, effect, blocks })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        for e in 0..3 {
            scene::smoke(|| Plasma { w: 0, h: 0, effect: e, blocks: e == 1 });
        }
    }

    #[test]
    fn values_stay_between_zero_and_one() {
        for e in 0..3 {
            let p = Plasma { w: 80, h: 24, effect: e, blocks: false };
            for i in 0..500 {
                let v = p.value((i % 80) as f32, (i % 24) as f32, i as f32 * 0.3);
                assert!((0.0..=1.0).contains(&v), "effet {e} : {v}");
            }
        }
    }
}
