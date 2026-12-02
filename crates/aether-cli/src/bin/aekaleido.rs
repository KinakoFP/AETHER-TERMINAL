//! `aekaleido` : un kaléidoscope. Un motif tourne et se replie en miroir
//! autour du centre, les couleurs du thème glissent lentement.
//!
//! ```text
//! aekaleido                6 miroirs
//! aekaleido --miroirs 8    de 3 à 16
//! ```
//!
//! Touches : ← → miroirs, c couleurs, z zoom, Espace pause, q quitter.

use aether_cli::scene::{self, fbm, mix, ramp, Args, Canvas, Colors, Ctx, Key, Rgb, Scene};
use std::f32::consts::{PI, TAU};
use std::process::ExitCode;

const USAGE: &str = "usage : aekaleido [--miroirs 3-16] [--speed 1-5]";

/// Replie un angle dans un seul secteur, avec un miroir sur deux.
fn fold(a: f32, wedge: f32) -> f32 {
    let a = a.rem_euclid(wedge);
    if a > wedge / 2.0 {
        wedge - a
    } else {
        a
    }
}

struct Kaleido {
    w: usize,
    h: usize,
    mirrors: u32,
    palette: usize,
    zoom: f32,
}

impl Kaleido {
    fn new(mirrors: u32) -> Self {
        Kaleido { w: 0, h: 0, mirrors, palette: 0, zoom: 1.0 }
    }

    fn colors(&self, c: &Colors) -> Vec<Rgb> {
        match self.palette {
            1 => vec![c.bg, c.blue, c.cyan, c.white, c.cyan, c.blue, c.bg],
            2 => vec![c.bg, c.red, c.orange, c.yellow, c.white, c.yellow, c.orange, c.red, c.bg],
            _ => vec![c.bg, c.accent, c.pink, c.yellow, c.cyan, c.blue, c.accent, c.bg],
        }
    }
}

impl Scene for Kaleido {
    fn resize(&mut self, w: usize, h: usize, _cx: &mut Ctx) {
        self.w = w;
        self.h = h;
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let t = cx.t as f32 * 0.02;
        let pal = self.colors(&c);
        let ph = self.h * 2;
        let (cxp, cyp) = (self.w as f32 / 2.0, ph as f32 / 2.0);
        let unit = (self.w as f32).min(ph as f32) / 2.0 * self.zoom;
        let wedge = TAU / self.mirrors as f32;
        for py in 0..ph {
            for x in 0..self.w {
                let (dx, dy) = ((x as f32 - cxp) / unit, (py as f32 - cyp) / unit);
                let r = (dx * dx + dy * dy).sqrt();
                let a = fold(dy.atan2(dx) + t * 0.25, wedge);
                let (u, v) = (r * a.cos(), r * a.sin());
                let n = fbm(u * 2.2 - t * 0.4, v * 2.2 + t * 0.3, 3, 17);
                let rings = (r * 6.0 - t * 1.5 + n * 4.0).sin() * 0.5 + 0.5;
                let petals = ((a / wedge) * PI * 2.0 + r * 3.0 - t).cos() * 0.5 + 0.5;
                let k = (n * 0.55 + rings * 0.3 + petals * 0.25 + t * 0.05).fract();
                let mut col = ramp(&pal, k);
                // Bord du disque assombri.
                let edge = (r * 0.9).min(1.4);
                col = mix(col, c.bg, (edge - 1.0).max(0.0) * 1.5);
                cv.pixel(x as i32, py as i32, col);
            }
        }
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Left => self.mirrors = (self.mirrors - 1).max(3),
            Key::Right => self.mirrors = (self.mirrors + 1).min(16),
            Key::Char('c') => self.palette = (self.palette + 1) % 3,
            Key::Char('z') => self.zoom = if self.zoom > 1.5 { 0.6 } else { self.zoom + 0.4 },
            _ => return false,
        }
        if matches!(k, Key::Left | Key::Right) {
            cx.say(format!("{} miroirs", self.mirrors));
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        50
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("← →", "nombre de miroirs"), ("c", "couleurs"), ("z", "zoom")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aekaleido", USAGE);
    let mirrors = a.number(&["--miroirs", "--mirrors", "-m"], 3, 16, 6) as u32;
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aekaleido", speed, Kaleido::new(mirrors))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(|| Kaleido::new(6));
    }

    #[test]
    fn angles_fold_like_mirrors() {
        let wedge = TAU / 6.0;
        for i in 0..100 {
            let a = i as f32 * 0.13;
            assert!((fold(a, wedge) - fold(-a, wedge)).abs() < 1e-4);
            assert!((fold(a, wedge) - fold(a + wedge, wedge)).abs() < 1e-3);
            assert!((0.0..=wedge / 2.0 + 1e-5).contains(&fold(a, wedge)));
        }
    }
}
