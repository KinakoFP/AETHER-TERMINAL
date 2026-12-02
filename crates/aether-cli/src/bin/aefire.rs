//! `aefire` : un feu de cheminée en caractères (façon doom fire).
//!
//! ```text
//! aefire                     braises aux couleurs du thème
//! aefire --palette glace     braise, glace, spectre, foret
//! aefire --speed 4           1 (lent) à 5 (rapide)
//! ```
//!
//! Touches : ↑ ↓ intensité, ← → vent, c palette, Espace pause, q quitter.

use aether_cli::scene::{self, ramp, Args, Canvas, Colors, Ctx, Key, Rgb, Scene};
use std::process::ExitCode;

const USAGE: &str = "usage : aefire [--palette braise|glace|spectre|foret] [--speed 1-5]";
const PALETTES: [&[&str]; 4] = [&["braise", "feu"], &["glace", "ice"], &["spectre", "violet"], &["foret", "forêt", "vert"]];
const RAMP: &[char] = &[' ', '.', ':', '-', '=', '+', '*', '#', '%', '@'];

struct Fire {
    w: usize,
    h: usize,
    heat: Vec<f32>,
    palette: usize,
    /// 0,5 à 1,5 : hauteur des flammes.
    power: f32,
    wind: i32,
}

impl Fire {
    fn new(palette: usize) -> Self {
        Fire { w: 0, h: 0, heat: Vec::new(), palette, power: 1.0, wind: 0 }
    }

    fn stops(&self, c: &Colors) -> Vec<Rgb> {
        let ember = c.fade(c.red, 0.45);
        match self.palette {
            1 => vec![c.fade(c.blue, 0.4), c.blue, c.cyan, c.white],
            2 => vec![c.fade(c.magenta, 0.4), c.accent, c.pink, c.white],
            3 => vec![c.fade(c.green, 0.4), c.green, c.yellow, c.white],
            _ => vec![ember, c.red, c.orange, c.yellow, c.white],
        }
    }
}

impl Scene for Fire {
    fn resize(&mut self, w: usize, h: usize, _cx: &mut Ctx) {
        self.w = w;
        self.h = h;
        self.heat = vec![0.0; w * h];
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let (w, h) = (self.w, self.h);
        // Le foyer : la dernière ligne brûle, avec quelques trous qui vacillent.
        for x in 0..w {
            self.heat[(h - 1) * w + x] = if cx.rng.chance(0.08) { 0.6 } else { 1.0 };
        }
        // Les flammes montent jusqu'aux deux tiers de l'écran environ.
        let decay = 1.0 / (h as f32 * 0.62 * self.power).max(2.0);
        for y in 1..h {
            for x in 0..w {
                let src = self.heat[y * w + x];
                let r = cx.rng.below(3) as i32;
                let dx = (x as i32 - r + 1 + self.wind).rem_euclid(w as i32) as usize;
                self.heat[(y - 1) * w + dx] = (src - cx.rng.f() * 2.0 * decay).max(0.0);
            }
        }
        let stops = self.stops(&cx.colors);
        for y in 0..h {
            for x in 0..w {
                let k = self.heat[y * w + x];
                if k < 0.08 {
                    continue;
                }
                let ch = RAMP[((k * 10.0) as usize).min(9)];
                cv.set(x as i32, y as i32, ch, ramp(&stops, k));
            }
        }
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Up => self.power = (self.power + 0.15).min(1.6),
            Key::Down => self.power = (self.power - 0.15).max(0.4),
            Key::Left => self.wind = (self.wind - 1).max(-1),
            Key::Right => self.wind = (self.wind + 1).min(1),
            Key::Char('c') => {
                self.palette = (self.palette + 1) % PALETTES.len();
                cx.say(PALETTES[self.palette][0]);
            }
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        55
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("↑ ↓", "intensité"), ("← →", "vent"), ("c", "palette")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aefire", USAGE);
    let palette = a.choice(&["--palette", "-p"], &PALETTES).unwrap_or(0);
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aefire", speed, Fire::new(palette))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(|| Fire::new(0));
    }

    #[test]
    fn flames_rise_from_the_bottom() {
        let mut cx = Ctx::new(Colors::fallback(), 3);
        let mut f = Fire::new(0);
        f.resize(40, 20, &mut cx);
        let mut cv = Canvas::new(40, 20);
        for _ in 0..60 {
            cv.clear();
            f.tick(&mut cv, &mut cx);
        }
        let text = cv.plain();
        let rows: Vec<&str> = text.lines().collect();
        let filled = |r: &str| r.chars().filter(|c| *c != ' ').count();
        assert!(filled(rows[19]) > 30, "le foyer brûle");
        assert!(filled(rows[0]) < filled(rows[15]), "les flammes s'éteignent en montant");
    }
}
