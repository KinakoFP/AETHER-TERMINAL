//! `aesynth` : la route synthwave. Une grille fuit vers l'horizon, des
//! montagnes en fil de fer, un soleil couchant à bandes.
//!
//! ```text
//! aesynth                    néons du thème
//! aesynth --style vapeur     outrun, vapeur, theme
//! ```
//!
//! Touches : ← → virer, ↑ ↓ vitesse de la route, c style, Espace pause,
//! q quitter.

use aether_cli::scene::{self, mix, ramp, Args, Canvas, Colors, Ctx, Key, Rgb, Scene};
use std::process::ExitCode;

const USAGE: &str = "usage : aesynth [--style outrun|vapeur|theme] [--speed 1-5]";
const STYLES: [&[&str]; 3] = [&["outrun"], &["vapeur", "vapor", "vaporwave"], &["theme", "thème"]];

struct Synth {
    w: usize,
    h: usize,
    style: usize,
    road: f32,
    pace: f32,
    steer: f32,
    stars: Vec<(i32, i32, f32)>,
}

struct Look {
    sky: [Rgb; 3],
    sun: [Rgb; 2],
    grid: Rgb,
    ground: Rgb,
    hills: Rgb,
}

impl Synth {
    fn new(style: usize) -> Self {
        Synth { w: 0, h: 0, style, road: 0.0, pace: 1.0, steer: 0.0, stars: Vec::new() }
    }

    fn look(&self, c: &Colors) -> Look {
        match self.style {
            1 => Look { sky: [mix(c.bg, c.blue, 0.4), c.pink, mix(c.pink, c.white, 0.5)], sun: [c.yellow, c.pink], grid: c.cyan, ground: mix(c.bg, c.magenta, 0.2), hills: c.cyan },
            2 => Look { sky: [c.bg, mix(c.bg, c.accent, 0.4), mix(c.accent, c.pink, 0.5)], sun: [c.yellow, c.accent], grid: c.accent, ground: mix(c.bg, c.accent, 0.1), hills: c.cyan },
            _ => Look { sky: [c.bg, mix(c.bg, c.magenta, 0.45), mix(c.red, c.orange, 0.5)], sun: [c.yellow, c.red], grid: c.magenta, ground: mix(c.bg, c.magenta, 0.12), hills: c.pink },
        }
    }
}

impl Scene for Synth {
    fn resize(&mut self, w: usize, h: usize, cx: &mut Ctx) {
        self.w = w;
        self.h = h;
        self.stars = (0..(w * h / 50).max(6)).map(|_| (cx.rng.below(w) as i32, cx.rng.below(h * 2 / 5 + 1) as i32, cx.rng.range(0.0, 6.3))).collect();
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let look = self.look(&c);
        let t = cx.t as f32;
        self.road += 0.06 * self.pace;
        self.steer *= 0.97;
        let (w, ph) = (self.w as f32, (self.h * 2) as f32);
        let horizon = (ph * 0.56).round();
        let mid = w / 2.0 + self.steer * w * 0.15;
        // Ciel.
        for py in 0..horizon as i32 {
            let col = ramp(&look.sky, py as f32 / horizon);
            for x in 0..self.w as i32 {
                cv.pixel(x, py, col);
            }
        }
        for &(x, y, k) in &self.stars {
            if (t * 0.05 + k * 3.0).sin() > 0.0 {
                cv.set(x, y, '.', mix(c.white, look.sky[0], 0.3));
            }
        }
        // Soleil à bandes, posé sur l'horizon.
        let r = (ph * 0.22).min(w * 0.18).max(3.0);
        let (sx, sy) = (w / 2.0, horizon - r * 0.35);
        for py in (sy - r) as i32..horizon as i32 {
            let k = ((py as f32 - (sy - r)) / (r * 2.0)).clamp(0.0, 1.0);
            // Fentes de plus en plus larges vers le bas, qui défilent.
            if k > 0.5 {
                let band = ((py as f32 - sy + t * 0.15 * self.pace) % (r * 0.25)).abs() / (r * 0.25);
                if band < (k - 0.5) * 1.1 {
                    continue;
                }
            }
            let half = (r * r - (py as f32 - sy).powi(2)).max(0.0).sqrt();
            for x in (sx - half) as i32..=(sx + half) as i32 {
                cv.pixel(x, py, mix(look.sun[0], look.sun[1], k));
            }
        }
        // Montagnes en fil de fer, derrière la grille.
        let peaks = |x: f32| -> f32 {
            let u = (x - mid) / w;
            let side = u.abs();
            let base = (side - 0.08).max(0.0) * 1.6;
            let jag = ((x * 0.09).sin() * 0.5 + (x * 0.23 + 1.3).sin() * 0.3 + (x * 0.041).cos() * 0.4).abs();
            base * (0.6 + jag) * ph * 0.22
        };
        for x in 0..self.w as i32 {
            let hgt = peaks(x as f32);
            let top = horizon - hgt;
            for py in top.max(0.0) as i32..horizon as i32 {
                cv.pixel(x, py, look.ground);
            }
            if hgt > 0.5 {
                cv.pixel(x, top as i32, look.hills);
                // Arêtes verticales régulières sur les flancs.
                if x % 6 == 0 {
                    for py in top as i32..horizon as i32 {
                        if (py - top as i32) % 2 == 0 {
                            cv.pixel(x, py, mix(look.ground, look.hills, 0.45));
                        }
                    }
                }
            }
        }
        // La grille au sol.
        let depth = ph - horizon;
        let shade = |py: f32| mix(look.ground, look.grid, 0.25 + 0.75 * ((py - horizon + 1.0) / depth).powf(0.8));
        for py in horizon as i32..ph as i32 {
            let d = (py as f32 - horizon + 1.0) / depth;
            for x in 0..self.w as i32 {
                cv.pixel(x, py, look.ground);
            }
            // Près de l'horizon, les lignes trop serrées se fondent en une teinte.
            let gap = w * 0.14 * d;
            if gap < 5.0 {
                for x in 0..self.w as i32 {
                    cv.pixel(x, py, mix(look.ground, shade(py as f32), 0.6 / gap.max(0.6)));
                }
            }
        }
        // Lignes de fuite, en traits continus vers le point de fuite.
        let start = horizon - 1.0 + depth * 5.0 / (w * 0.14);
        let n = 12;
        for i in -n..=n {
            let at = |py: f32| {
                let d = (py - horizon + 1.0) / depth;
                (mid + i as f32 * w * 0.14 * d - self.steer * w * 0.2 * d, py)
            };
            let steps = 8;
            for k in 0..steps {
                let y0 = start + (ph - start) * k as f32 / steps as f32;
                let y1 = start + (ph - start) * (k + 1) as f32 / steps as f32;
                let (a, b) = (at(y0), at(y1));
                cv.pline(a.0, a.1, b.0, b.1, shade(y1));
            }
        }
        // Lignes transversales : une par unité de distance, elles avancent vers nous.
        for n in 0..24 {
            let z = n as f32 + 1.0 - self.road.fract();
            if z < 0.6 {
                continue;
            }
            let py = (horizon - 1.0 + depth / z).round();
            if py < ph {
                for x in 0..self.w as i32 {
                    cv.pixel(x, py as i32, shade(py));
                }
            }
        }
        // Brume sur l'horizon.
        for x in 0..self.w as i32 {
            cv.pixel(x, horizon as i32 - 1, mix(look.sky[2], look.grid, 0.3));
        }
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Left => self.steer = (self.steer - 0.35).max(-1.5),
            Key::Right => self.steer = (self.steer + 0.35).min(1.5),
            Key::Up => self.pace = (self.pace + 0.25).min(4.0),
            Key::Down => self.pace = (self.pace - 0.25).max(0.0),
            Key::Char('c') => {
                self.style = (self.style + 1) % STYLES.len();
                cx.say(STYLES[self.style][0]);
            }
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        50
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("← →", "virer"), ("↑ ↓", "vitesse de la route"), ("c", "style")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aesynth", USAGE);
    let style = a.choice(&["--style", "-t"], &STYLES).unwrap_or(0);
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aesynth", speed, Synth::new(style))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        for s in 0..STYLES.len() {
            scene::smoke(|| Synth::new(s));
        }
    }
}
