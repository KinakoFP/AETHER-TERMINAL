//! `aeglobe` : une planète qui tourne, avec son côté jour et son côté nuit.
//! Chaque graine invente une planète ; quatre genres de planètes.
//!
//! ```text
//! aeglobe                    planète tellurique au hasard
//! aeglobe --type gazeuse     tellurique, gazeuse, glace, lave
//! aeglobe --graine 42        toujours la même planète
//! ```
//!
//! Touches : ← → rotation, g nouvelle graine, p genre suivant, Espace pause,
//! q quitter.

use aether_cli::scene::{self, mix, Args, Canvas, Ctx, Key, Rgb, Rng, Scene};
use std::process::ExitCode;

const USAGE: &str = "usage : aeglobe [--type tellurique|gazeuse|glace|lave] [--graine N] [--speed 1-5]";
const KINDS: [&[&str]; 4] = [&["tellurique", "terre"], &["gazeuse", "gaz"], &["glace", "ice"], &["lave", "lava"]];

struct Globe {
    w: usize,
    h: usize,
    kind: usize,
    seed: u64,
    /// Fréquences et phases du relief, tirées de la graine.
    waves: Vec<(f32, f32, f32, f32)>,
    spin: f32,
    angle: f32,
    bg: Vec<(i32, i32)>,
}

impl Globe {
    fn new(kind: usize, seed: u64) -> Self {
        let mut g = Globe { w: 0, h: 0, kind, seed, waves: Vec::new(), spin: 0.035, angle: 0.0, bg: Vec::new() };
        g.reseed(seed);
        g
    }

    fn reseed(&mut self, seed: u64) {
        self.seed = seed;
        let mut r = Rng::seeded(seed);
        self.waves = (0..5).map(|_| (r.range(1.0, 4.0).round(), r.range(1.0, 6.0), r.range(0.0, 6.3), r.range(0.3, 1.0))).collect();
    }

    /// Relief entre -1 et 1 à une longitude / latitude.
    fn relief(&self, lon: f32, lat: f32) -> f32 {
        let mut v = 0.0;
        let mut total = 0.0;
        for &(fl, fa, ph, amp) in &self.waves {
            v += amp * (lon * fl + ph).sin() * (lat * fa + ph * 0.7).cos();
            total += amp;
        }
        v / total
    }

    /// Caractère et couleur d'un point de la surface (`light` : 0 nuit, 1 plein jour).
    fn surface(&self, lon: f32, lat: f32, light: f32, cx: &Ctx) -> (char, Rgb) {
        let c = cx.colors;
        let v = self.relief(lon, lat);
        let shade = |col: Rgb| mix(c.fade(col, 0.25), col, light);
        let ch = |a: char, b: char, n: char| if light > 0.6 { a } else if light > 0.08 { b } else { n };
        match self.kind {
            1 => {
                let band = ((lat * 7.0 + v * 1.5).sin() + 1.0) / 2.0;
                let col = mix(c.orange, c.yellow, band);
                (ch('=', '-', '.'), shade(if v > 0.75 { c.red } else { col }))
            }
            2 => {
                if v > 0.2 {
                    (ch('#', '%', ':'), shade(c.white))
                } else {
                    (ch('~', '-', '.'), shade(c.cyan))
                }
            }
            3 => {
                if v > 0.35 {
                    (ch('#', '%', ':'), shade(c.yellow))
                } else if v > 0.1 {
                    (ch('*', '+', '.'), shade(c.red))
                } else {
                    (ch('.', '.', ' '), shade(c.fade(c.red, 0.4)))
                }
            }
            _ => {
                if lat.abs() > 1.15 {
                    (ch('*', '+', '.'), shade(c.white))
                } else if v > 0.3 {
                    (ch('#', '%', ':'), shade(if v > 0.65 { c.yellow } else { c.green }))
                } else {
                    (ch('~', '-', '.'), shade(c.blue))
                }
            }
        }
    }
}

impl Scene for Globe {
    fn resize(&mut self, w: usize, h: usize, cx: &mut Ctx) {
        self.w = w;
        self.h = h;
        self.bg = (0..(w * h / 45).max(6)).map(|_| (cx.rng.below(w) as i32, cx.rng.below(h) as i32)).collect();
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        self.angle += self.spin;
        for &(x, y) in &self.bg {
            cv.set(x, y, '.', c.dim);
        }
        let r = (self.h as f32 / 2.0 - 1.0).min(self.w as f32 / 4.4).max(2.0);
        let (gx, gy) = (self.w as f32 / 2.0 - 0.5, self.h as f32 / 2.0 - 0.5);
        for y in 0..self.h as i32 {
            for x in 0..self.w as i32 {
                let nx = (x as f32 - gx) / (r * 2.05);
                let ny = (y as f32 - gy) / r;
                let d = nx * nx + ny * ny;
                if d > 1.0 {
                    // Fine atmosphère autour de la planète.
                    if d < 1.0 + 3.0 / r {
                        cv.set(x, y, '·', c.fade(c.blue, 0.5));
                    }
                    continue;
                }
                let nz = (1.0 - d).sqrt();
                let lat = (-ny).asin();
                let lon = nx.atan2(nz) + self.angle;
                let light = (-nx * 0.55 - ny * 0.25 + nz * 0.8).clamp(0.0, 1.0);
                let (ch, col) = self.surface(lon, lat, light, cx);
                cv.set(x, y, ch, col);
                // Lumières des villes côté nuit, sur les terres.
                if self.kind == 0 && light < 0.05 && self.relief(lon, lat) > 0.5 && (x * 7 + y * 13) % 5 == 0 {
                    cv.set(x, y, '·', c.yellow);
                }
            }
        }
        cv.text(1, self.h as i32 - 1, &format!("{} · graine {}", KINDS[self.kind][0], self.seed), c.muted);
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Left => self.spin = (self.spin - 0.015).max(-0.12),
            Key::Right => self.spin = (self.spin + 0.015).min(0.12),
            Key::Char('g') => {
                let s = cx.rng.below(100_000) as u64;
                self.reseed(s);
            }
            Key::Char('p') => self.kind = (self.kind + 1) % KINDS.len(),
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        70
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("← →", "rotation"), ("g", "nouvelle graine"), ("p", "genre de planète")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aeglobe", USAGE);
    let kind = a.choice(&["--type", "-t"], &KINDS).unwrap_or(0);
    let seed = a.number(&["--graine", "--seed", "-g"], 0, 99_999, -1);
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    let seed = if seed < 0 { Rng::from_time().below(100_000) as u64 } else { seed as u64 };
    scene::run("aeglobe", speed, Globe::new(kind, seed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        for k in 0..4 {
            scene::smoke(|| Globe::new(k, 7));
        }
    }

    #[test]
    fn same_seed_same_planet() {
        let a = Globe::new(0, 42);
        let b = Globe::new(0, 42);
        assert_eq!(a.relief(1.0, 0.3), b.relief(1.0, 0.3));
        assert!((-1.0..=1.0).contains(&a.relief(2.0, -0.4)));
    }
}
