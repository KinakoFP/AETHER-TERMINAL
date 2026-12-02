//! `aeblackhole` : un trou noir et son disque d'accrétion. La gravité courbe
//! la lumière : l'arrière du disque apparaît au-dessus de l'ombre, les étoiles
//! du fond se dédoublent en passant derrière.
//!
//! (Une approximation qui en donne l'impression, pas un calcul de
//! relativité.)
//!
//! ```text
//! aeblackhole                vue presque de profil
//! aeblackhole --inclinaison 30   de 2 à 80 degrés
//! ```
//!
//! Touches : ↑ ↓ inclinaison, Espace pause, q quitter.

use aether_cli::scene::{self, block, mix, noise2, ramp, Args, Canvas, Ctx, Key, Rgb, Scene};
use std::process::ExitCode;

const USAGE: &str = "usage : aeblackhole [--inclinaison 2-80] [--speed 1-5]";
/// Rayon de l'ombre, du disque intérieur et extérieur (unités du trou noir).
const SHADOW: f32 = 2.6;
const R_IN: f32 = 3.0;
const R_OUT: f32 = 9.0;

struct BlackHole {
    w: usize,
    h: usize,
    tilt: f32,
    stars: Vec<(f32, f32, f32)>,
}

impl BlackHole {
    fn new(tilt_deg: f32) -> Self {
        BlackHole { w: 0, h: 0, tilt: tilt_deg.to_radians(), stars: Vec::new() }
    }

    /// Éclat du disque au rayon `r` et à l'angle `phi`, à l'instant `t`.
    fn disk(r: f32, phi: f32, t: f32) -> f32 {
        if !(R_IN..=R_OUT).contains(&r) {
            return 0.0;
        }
        // Rotation képlérienne : l'intérieur tourne bien plus vite.
        let spin = phi - t * 1.4 / r.powf(1.5);
        // L'angle passe par un cercle dans le bruit : pas de couture au tour complet.
        let (ca, sa) = (spin.cos(), spin.sin());
        let swirl = noise2(r * 1.4 + ca * 2.5, sa * 2.5, 5) * 0.55 + noise2(r * 3.5 + ca * 6.0, sa * 6.0, 6) * 0.25;
        // Le côté qui vient vers nous est plus brillant (effet Doppler).
        let doppler = 1.0 - 0.55 * phi.cos();
        let edge = ((r - R_IN) * 2.0).min(1.0) * ((R_OUT - r) * 0.5).min(1.0);
        (R_IN / r).powf(1.2) * (0.5 + swirl) * doppler * edge
    }
}

impl Scene for BlackHole {
    fn resize(&mut self, w: usize, h: usize, cx: &mut Ctx) {
        self.w = w;
        self.h = h;
        self.stars = (0..(w * h / 12).max(20)).map(|_| (cx.rng.range(-1.0, 1.0), cx.rng.range(-1.0, 1.0), cx.rng.f())).collect();
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let t = cx.t as f32 * 0.05;
        let ph = self.h * 2;
        let k = block(self.w, ph);
        let (cxp, cyp) = (self.w as f32 / 2.0, ph as f32 / 2.0);
        // Unités : le disque extérieur occupe la largeur ou la hauteur.
        let unit = (self.w as f32 / 2.0 / (R_OUT + 1.0)).min(ph as f32 / 2.0 / 6.5);
        let s = self.tilt.sin().max(0.03);
        let heat: [Rgb; 5] = [c.bg, mix(c.red, c.bg, 0.4), c.orange, c.yellow, c.white];
        // Étoiles du fond, déviées : chacune donne deux images (lentille).
        let span = (self.w as f32).max(ph as f32) / unit / 2.0;
        let drift = t * 0.02;
        for &(sx, sy, b) in &self.stars {
            let (x, y) = (((sx + drift + 1.0).rem_euclid(2.0) - 1.0) * span, sy * span);
            let beta = (x * x + y * y).sqrt().max(1e-3);
            let einstein = SHADOW * 1.15;
            let root = (beta * beta + 4.0 * einstein * einstein).sqrt();
            for (theta, keep) in [((beta + root) / 2.0, 1.0), ((beta - root) / 2.0, 0.6)] {
                let (ix, iy) = (x / beta * theta, y / beta * theta);
                let col = mix(c.bg, c.white, b * keep * 0.9);
                cv.pixel((cxp + ix * unit) as i32, (cyp + iy * unit) as i32, col);
            }
        }
        for by in (0..ph).step_by(k) {
            for bx in (0..self.w).step_by(k) {
                let (u, v) = ((bx as f32 - cxp) / unit, (by as f32 - cyp) / unit);
                let b = (u * u + v * v).sqrt();
                let mut light = 0.0f32;
                // Image principale du disque (ellipse aplatie).
                let (dr, dphi) = ((u * u + (v / s).powi(2)).sqrt(), (v / s).atan2(u));
                let front = v > 0.0;
                if front || b > SHADOW {
                    light = light.max(Self::disk(dr, dphi, t));
                }
                // L'arrière du disque, courbé par-dessus l'ombre.
                if b > SHADOW && v < 0.0 {
                    let lr = R_IN + (b - SHADOW - 0.15) * 2.4;
                    let arc = (-v / b).powf(0.4);
                    light = light.max(Self::disk(lr, -u.atan2(-v) - std::f32::consts::FRAC_PI_2, t) * 0.85 * arc);
                }
                // Image secondaire, fine, sous l'ombre.
                if b > SHADOW && v > 0.0 && b < SHADOW + 0.8 {
                    let lr = R_IN + (b - SHADOW) * 6.0;
                    light = light.max(Self::disk(lr, u.atan2(v), t) * 0.45);
                }
                // L'anneau de photons.
                if (b - SHADOW).abs() < 0.12 {
                    light = light.max(0.9);
                }
                let col = if b < SHADOW && !(front && Self::disk(dr, dphi, t) > 0.0) {
                    c.bg
                } else if light > 0.02 {
                    ramp(&heat, light.min(1.0))
                } else {
                    continue;
                };
                for dy in 0..k {
                    for dx in 0..k {
                        cv.pixel((bx + dx) as i32, (by + dy) as i32, col);
                    }
                }
            }
        }
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        let step = 4f32.to_radians();
        match k {
            Key::Up => self.tilt = (self.tilt + step).min(80f32.to_radians()),
            Key::Down => self.tilt = (self.tilt - step).max(2f32.to_radians()),
            _ => return false,
        }
        cx.say(format!("inclinaison {:.0}°", self.tilt.to_degrees()));
        true
    }

    fn frame_ms(&self) -> u64 {
        50
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("↑ ↓", "inclinaison")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aeblackhole", USAGE);
    let tilt = a.number(&["--inclinaison", "--tilt", "-i"], 2, 80, 12) as f32;
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aeblackhole", speed, BlackHole::new(tilt))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(|| BlackHole::new(12.0));
        scene::smoke(|| BlackHole::new(70.0));
    }

    #[test]
    fn the_disk_has_edges_and_a_bright_side() {
        assert_eq!(BlackHole::disk(R_IN - 0.5, 0.0, 0.0), 0.0);
        assert_eq!(BlackHole::disk(R_OUT + 0.5, 0.0, 0.0), 0.0);
        let mean = |phi: f32| (0..50).map(|i| BlackHole::disk(5.0, phi, i as f32)).sum::<f32>();
        assert!(mean(std::f32::consts::PI) > mean(0.0) * 1.5);
    }
}
