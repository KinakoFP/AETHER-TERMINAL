//! `aegalaxy` : une galaxie spirale de milliers d'étoiles qui tourne
//! lentement. Les bras sont des ondes de densité : les étoiles les traversent
//! sans les défaire.
//!
//! ```text
//! aegalaxy                 vue inclinée
//! aegalaxy --etoiles 8000  de 500 à 20000
//! ```
//!
//! Touches : ↑ ↓ inclinaison, z zoom, Espace pause, q quitter.

use aether_cli::scene::{self, mix, Args, Canvas, Ctx, Key, Rgb, Scene};
use std::process::ExitCode;

const USAGE: &str = "usage : aegalaxy [--etoiles 500-20000] [--speed 1-5]";

struct Star {
    a: f32,
    e: f32,
    m: f32,
    tone: u8,
    bright: f32,
}

struct Galaxy {
    w: usize,
    h: usize,
    count: usize,
    stars: Vec<Star>,
    tilt: f32,
    zoom: f32,
    acc: Vec<[f32; 3]>,
    far: Vec<(i32, i32, f32)>,
}

impl Galaxy {
    fn new(count: usize) -> Self {
        Galaxy { w: 0, h: 0, count, stars: Vec::new(), tilt: 0.5, zoom: 1.0, acc: Vec::new(), far: Vec::new() }
    }

    /// Orientation de l'ellipse d'une étoile : elle tourne avec le rayon,
    /// ce qui dessine les deux bras.
    fn twist(a: f32) -> f32 {
        a * 5.5
    }

    fn ecc(a: f32) -> f32 {
        if a < 0.12 {
            a / 0.12 * 0.25
        } else {
            (0.25 + (a - 0.12) * 0.1).min(0.35)
        }
    }
}

impl Scene for Galaxy {
    fn resize(&mut self, w: usize, h: usize, cx: &mut Ctx) {
        self.w = w;
        self.h = h;
        if self.stars.is_empty() {
            self.stars = (0..self.count)
                .map(|_| {
                    let a = cx.rng.f().powf(1.6) * 1.0 + 0.005;
                    let tone = if a < 0.15 { 0 } else if cx.rng.chance(0.08) { 3 } else { 1 + cx.rng.below(2) as u8 };
                    Star { a, e: Self::ecc(a) + cx.rng.range(-0.03, 0.03), m: cx.rng.range(0.0, std::f32::consts::TAU), tone, bright: cx.rng.range(0.3, 1.0) }
                })
                .collect();
        }
        self.acc = vec![[0.0; 3]; w * h * 2];
        self.far = (0..(w * h / 30).max(8)).map(|_| (cx.rng.below(w) as i32, cx.rng.below(h * 2) as i32, cx.rng.f())).collect();
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let t = cx.t as f32;
        let ph = self.h * 2;
        let (cxp, cyp) = (self.w as f32 / 2.0, ph as f32 / 2.0);
        let radius = (self.w as f32 / 2.0).min(ph as f32 / 2.0 / self.tilt.max(0.25)) * 0.95 * self.zoom;
        let view = t * 0.0015;
        let (cv_a, sv_a) = (view.cos(), view.sin());
        for &(x, y, b) in &self.far {
            cv.pixel(x, y, mix(c.bg, c.muted, b * 0.6));
        }
        self.acc.iter_mut().for_each(|p| *p = [0.0; 3]);
        let tones: [Rgb; 4] = [mix(c.yellow, c.orange, 0.4), mix(c.white, c.blue, 0.35), c.white, c.pink];
        for s in &mut self.stars {
            // Les étoiles du centre tournent plus vite.
            s.m += 0.004 / (s.a + 0.08);
            let b = s.a * (1.0 - s.e);
            let (ex, ey) = (s.a * s.m.cos(), b * s.m.sin());
            let o = Self::twist(s.a);
            let (x, y) = (ex * o.cos() - ey * o.sin(), ex * o.sin() + ey * o.cos());
            let (x, y) = (x * cv_a - y * sv_a, x * sv_a + y * cv_a);
            let (sx, sy) = (cxp + x * radius, cyp + y * radius * self.tilt);
            if sx < 0.0 || sy < 0.0 || sx >= self.w as f32 || sy >= ph as f32 {
                continue;
            }
            let i = sy as usize * self.w + sx as usize;
            let col = tones[s.tone as usize];
            let k = s.bright * 0.45;
            self.acc[i][0] += col.0 as f32 / 255.0 * k;
            self.acc[i][1] += col.1 as f32 / 255.0 * k;
            self.acc[i][2] += col.2 as f32 / 255.0 * k;
        }
        let core = mix(c.yellow, c.white, 0.3);
        for py in 0..ph {
            for x in 0..self.w {
                let i = py * self.w + x;
                let (dx, dy) = ((x as f32 - cxp) / radius, (py as f32 - cyp) / (radius * self.tilt));
                let bulge = (-(dx * dx + dy * dy) / 0.012).exp() * 0.9;
                let [r, g, b] = self.acc[i];
                let (r, g, b) = (r + core.0 as f32 / 255.0 * bulge, g + core.1 as f32 / 255.0 * bulge, b + core.2 as f32 / 255.0 * bulge);
                if r + g + b < 0.02 {
                    continue;
                }
                // Somme des lumières, adoucie pour ne pas saturer.
                let tone = |v: f32, base: u8| -> u8 {
                    let v = 1.0 - (-v * 1.6).exp();
                    (base as f32 + (255.0 - base as f32) * v) as u8
                };
                cv.pixel(x as i32, py as i32, (tone(r, c.bg.0), tone(g, c.bg.1), tone(b, c.bg.2)));
            }
        }
    }

    fn key(&mut self, k: Key, _cx: &mut Ctx) -> bool {
        match k {
            Key::Up => self.tilt = (self.tilt + 0.1).min(1.0),
            Key::Down => self.tilt = (self.tilt - 0.1).max(0.15),
            Key::Char('z') => self.zoom = if self.zoom >= 2.0 { 0.7 } else { self.zoom + 0.33 },
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        50
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("↑ ↓", "inclinaison"), ("z", "zoom")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aegalaxy", USAGE);
    let count = a.number(&["--etoiles", "--étoiles", "--stars", "-n"], 500, 20_000, 6000) as usize;
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aegalaxy", speed, Galaxy::new(count))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(|| Galaxy::new(1500));
    }

    #[test]
    fn orbits_stay_elliptical() {
        for i in 0..100 {
            let a = i as f32 / 100.0;
            let e = Galaxy::ecc(a);
            assert!((0.0..0.4).contains(&e));
        }
    }
}
