//! `aeaurora` : une aurore boréale ondule au-dessus d'un paysage enneigé.
//! Les rideaux de lumière prennent les couleurs du thème.
//!
//! ```text
//! aeaurora                  vert et violet, comme les vraies
//! aeaurora --couleurs theme accent du thème
//! aeaurora --couleurs feu   rouge et orange (aurore rare)
//! ```
//!
//! Touches : ↑ ↓ intensité, c couleurs, Espace pause, q quitter.

use aether_cli::scene::{self, block, fbm, mix, noise2, ramp, Args, Canvas, Colors, Ctx, Key, Rgb, Scene};
use std::process::ExitCode;

const USAGE: &str = "usage : aeaurora [--couleurs nature|theme|feu] [--speed 1-5]";
const PALETTES: [&[&str]; 3] = [&["nature", "vert"], &["theme", "thème"], &["feu", "rouge"]];

struct Aurora {
    w: usize,
    h: usize,
    palette: usize,
    power: f32,
    stars: Vec<(i32, i32, f32)>,
}

impl Aurora {
    fn new(palette: usize) -> Self {
        Aurora { w: 0, h: 0, palette, power: 1.0, stars: Vec::new() }
    }

    fn stops(&self, c: &Colors) -> [Rgb; 3] {
        match self.palette {
            1 => [c.cyan, c.accent, c.pink],
            2 => [c.orange, c.red, c.magenta],
            _ => [c.green, mix(c.green, c.cyan, 0.5), c.magenta],
        }
    }

    /// Ligne de crête du paysage (en pixels).
    fn land(&self, x: f32) -> f32 {
        let ph = (self.h * 2) as f32;
        ph * 0.8 - fbm(x * 0.015, 3.3, 4, 5) * ph * 0.22
    }
}

impl Scene for Aurora {
    fn resize(&mut self, w: usize, h: usize, cx: &mut Ctx) {
        self.w = w;
        self.h = h;
        self.stars = (0..(w * h / 70).max(10)).map(|_| (cx.rng.below(w) as i32, cx.rng.below(h * 2) as i32, cx.rng.range(0.0, 6.3))).collect();
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let t = cx.t as f32 * 0.02;
        let ph = self.h * 2;
        let k = block(self.w, ph);
        let stops = self.stops(&c);
        let sky_top = c.bg;
        let sky_low = mix(c.bg, c.blue, 0.18);
        // Le bas de chaque rideau ondule doucement.
        let base: Vec<f32> = (0..self.w).map(|x| ph as f32 * (0.46 + 0.1 * (fbm(x as f32 * 0.02 + t * 0.6, t * 0.3, 3, 9) - 0.5) * 2.0)).collect();
        for by in (0..ph).step_by(k) {
            for bx in (0..self.w).step_by(k) {
                let (x, y) = (bx as f32, by as f32);
                let mut col = mix(sky_top, sky_low, y / ph as f32);
                let b = base[bx];
                if y < b + 2.0 {
                    // Rayons verticaux : bruit fin en x, étiré en hauteur.
                    let rays = noise2(x * 0.18 + t * 1.5, t * 0.4, 21) * 0.6 + noise2(x * 0.05 - t * 0.7, 1.0, 22) * 0.6;
                    let curtain = (rays - 0.3).max(0.0) * 2.6;
                    let up = (b - y).max(0.0) / (ph as f32 * 0.5);
                    let fall = (-up * 2.2).exp();
                    let edge = if y > b { 1.0 - (y - b) / 2.0 } else { 1.0 };
                    let i = (curtain * fall * edge * self.power).clamp(0.0, 1.0);
                    if i > 0.02 {
                        col = mix(col, ramp(&stops, up.min(1.0)), i);
                    }
                }
                for dy in 0..k {
                    for dx in 0..k {
                        cv.pixel((bx + dx) as i32, (by + dy) as i32, col);
                    }
                }
            }
        }
        for &(x, y, s) in &self.stars {
            if (y as f32) < self.land(x as f32) && (cx.t as f32 * 0.07 + s * 4.0).sin() > -0.3 {
                cv.pixel(x, y, mix(c.muted, c.white, (s / 6.3).min(1.0)));
            }
        }
        // Le paysage enneigé, éclairé par l'aurore.
        let glow = mix(c.white, stops[0], 0.15 * self.power);
        for x in 0..self.w {
            let top = self.land(x as f32);
            for py in top.max(0.0) as usize..ph {
                let d = (py as f32 - top) / (ph as f32 * 0.3);
                cv.pixel(x as i32, py as i32, mix(glow, c.fade(c.blue, 0.5), d.min(1.0)));
            }
            // Quelques sapins sur les crêtes.
            let seed = (x as u32).wrapping_mul(2_654_435_761) >> 24;
            if seed % 9 == 0 && x > 1 {
                let hgt = 3 + (seed % 5) as i32;
                for k in 0..hgt {
                    let half = (hgt - k) / 2;
                    for dx in -half..=half {
                        cv.pixel(x as i32 + dx, top as i32 - k, c.fade(c.green, 0.25));
                    }
                }
            }
        }
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Up => self.power = (self.power + 0.2).min(2.0),
            Key::Down => self.power = (self.power - 0.2).max(0.2),
            Key::Char('c') => {
                self.palette = (self.palette + 1) % PALETTES.len();
                cx.say(PALETTES[self.palette][0]);
            }
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        60
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("↑ ↓", "intensité"), ("c", "couleurs")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aeaurora", USAGE);
    let palette = a.choice(&["--couleurs", "--colors", "-c"], &PALETTES).unwrap_or(0);
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aeaurora", speed, Aurora::new(palette))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(|| Aurora::new(0));
        scene::smoke(|| Aurora::new(2));
    }
}
