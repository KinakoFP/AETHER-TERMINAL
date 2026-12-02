//! `aeocean` : sous la surface. Des rayons de lumière dansent, des méduses
//! pulsent en remontant, les algues ondulent et les bulles filent vers le haut.
//!
//! ```text
//! aeocean              au large
//! aeocean --abysses    plus sombre, plancton lumineux
//! ```
//!
//! Touches : clic bulles, m une méduse de plus, Espace pause, q quitter.

use aether_cli::scene::{self, mix, Args, Canvas, Ctx, Key, Scene};
use std::process::ExitCode;

const USAGE: &str = "usage : aeocean [--abysses] [--speed 1-5]";

/// Méduse : le haut de l'ombrelle, puis deux poses des tentacules.
const JELLY_TOP: &str = " .-~-. ";
const JELLY_LEGS: [[&str; 2]; 2] = [[" )|(|( ", " (|)|) "], [" (|)|) ", "  )|(  "]];

struct Jelly {
    x: f32,
    y: f32,
    phase: f32,
    color: usize,
}

struct Ocean {
    w: usize,
    h: usize,
    abyss: bool,
    jellies: Vec<Jelly>,
    bubbles: Vec<(f32, f32, f32)>,
    weeds: Vec<(i32, i32, f32)>,
    plankton: Vec<(f32, f32, f32)>,
}

impl Ocean {
    fn new(abyss: bool) -> Self {
        Ocean { w: 0, h: 0, abyss, jellies: Vec::new(), bubbles: Vec::new(), weeds: Vec::new(), plankton: Vec::new() }
    }

    fn jelly(&self, cx: &mut Ctx, anywhere: bool) -> Jelly {
        let y = if anywhere { cx.rng.range(0.0, self.h as f32) } else { self.h as f32 + 4.0 };
        Jelly { x: cx.rng.range(2.0, (self.w as f32 - 8.0).max(3.0)), y, phase: cx.rng.range(0.0, 6.3), color: cx.rng.below(3) }
    }
}

impl Scene for Ocean {
    fn resize(&mut self, w: usize, h: usize, cx: &mut Ctx) {
        self.w = w;
        self.h = h;
        let n = (w / 30).clamp(1, 6);
        self.jellies = (0..n).map(|_| self.jelly(cx, true)).collect();
        self.weeds = (0..w / 5).map(|_| (cx.rng.below(w) as i32, 2 + cx.rng.below((h / 3).max(3)) as i32, cx.rng.range(0.0, 6.3))).collect();
        self.plankton = (0..(w * h / 50).max(5)).map(|_| (cx.rng.range(0.0, w as f32), cx.rng.range(0.0, h as f32), cx.rng.range(0.0, 6.3))).collect();
        self.bubbles.clear();
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let t = cx.t as f32;
        let (w, h) = (self.w as f32, self.h as f32);
        let (top, deep) = if self.abyss { (mix(c.bg, c.blue, 0.3), c.bg) } else { (mix(c.blue, c.cyan, 0.4), mix(c.bg, c.blue, 0.2)) };
        // Eau : dégradé et rayons de lumière obliques qui oscillent.
        for y in 0..self.h {
            let ky = y as f32 / h;
            for x in 0..self.w {
                let mut col = mix(top, deep, ky.powf(0.7));
                if !self.abyss {
                    let u = x as f32 + y as f32 * 0.6 + (t * 0.02).sin() * 6.0;
                    let ray = ((u * 0.09 + t * 0.01).sin() * (u * 0.037 - t * 0.013).sin()).max(0.0);
                    col = mix(col, c.white, ray * 0.22 * (1.0 - ky));
                }
                cv.back(x as i32, y as i32, col);
            }
        }
        // Surface miroitante.
        if !self.abyss {
            for x in 0..self.w {
                if ((x as f32 * 0.5 + t * 0.2).sin() + (x as f32 * 0.13 - t * 0.07).sin()) > 0.6 {
                    cv.set(x as i32, 0, '~', mix(c.white, c.cyan, 0.3));
                }
            }
        }
        for p in &mut self.plankton {
            p.0 = (p.0 + (t * 0.01 + p.2).sin() * 0.05).rem_euclid(w);
            p.1 = (p.1 - 0.02).rem_euclid(h);
            let glow = (t * 0.05 + p.2 * 7.0).sin();
            if glow > 0.2 {
                let col = if self.abyss { mix(c.cyan, c.green, p.2 / 6.3) } else { mix(c.white, c.cyan, 0.5) };
                cv.plot(p.0, p.1, if glow > 0.85 && self.abyss { '*' } else { '·' }, col);
            }
        }
        // Le fond : sable et rochers.
        let floor = self.h as i32 - 1;
        for x in 0..self.w as i32 {
            let bump = ((x as f32 * 0.21).sin() * 0.8) as i32;
            cv.set(x, floor, if bump > 0 { '▄' } else { '_' }, mix(c.yellow, c.bg, 0.45));
        }
        // Les algues ondulent avec le courant.
        for &(x, len, k) in &self.weeds {
            for j in 0..len {
                let sway = ((t * 0.04 + k + j as f32 * 0.35).sin() * j as f32 * 0.25).round() as i32;
                let ch = if (j + (t as i32 / 10)) % 2 == 0 { '(' } else { ')' };
                cv.set(x + sway, floor - 1 - j, ch, mix(c.green, c.bg, 0.15 + 0.35 * (k / 6.3)));
            }
        }
        // Les méduses remontent par à-coups.
        let cols = [c.pink, c.accent, c.cyan];
        let mut gone = Vec::new();
        for (i, j) in self.jellies.iter_mut().enumerate() {
            let pulse = (t * 0.08 + j.phase).sin();
            j.y -= if pulse > 0.5 { 0.12 } else { 0.02 };
            j.x += (t * 0.01 + j.phase).cos() * 0.05;
            let col = cols[j.color];
            let (x, y) = (j.x.round() as i32, j.y.round() as i32);
            let bell = if pulse > 0.5 { "(  .  )" } else { "( . . )" };
            cv.sprite(x, y, JELLY_TOP, col);
            cv.sprite(x, y + 1, bell, col);
            let legs = JELLY_LEGS[(pulse > 0.0) as usize];
            cv.sprite(x, y + 2, legs[0], c.fade(col, 0.7));
            cv.sprite(x, y + 3, legs[1], c.fade(col, 0.5));
            if j.y < -5.0 {
                gone.push(i);
            }
        }
        for i in gone.into_iter().rev() {
            self.jellies.remove(i);
        }
        let wanted = (self.w / 30).clamp(1, 6);
        if self.jellies.len() < wanted && cx.rng.chance(0.01) {
            let j = self.jelly(cx, false);
            self.jellies.push(j);
        }
        // Les bulles.
        if cx.rng.chance(0.15) {
            let x = cx.rng.range(0.0, w);
            self.bubbles.push((x, h - 1.0, cx.rng.range(0.0, 6.3)));
        }
        if let Some((x, y)) = cx.click {
            for _ in 0..6 {
                let jx = cx.rng.range(-1.5, 1.5);
                let jy = cx.rng.range(0.0, 2.0);
                self.bubbles.push((x as f32 + jx, y as f32 + jy, cx.rng.range(0.0, 6.3)));
            }
        }
        for b in &mut self.bubbles {
            b.1 -= 0.25;
            b.0 += (t * 0.15 + b.2).sin() * 0.15;
            let ch = if b.1 > h * 0.6 { '.' } else if b.1 > h * 0.3 { 'o' } else { 'O' };
            cv.plot(b.0, b.1, ch, mix(c.white, c.cyan, 0.3));
        }
        self.bubbles.retain(|b| b.1 > 0.5);
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Char('m') if self.jellies.len() < 20 => {
                let j = self.jelly(cx, false);
                self.jellies.push(j);
            }
            Key::Char('a') => self.abyss = !self.abyss,
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        60
    }

    fn wants_mouse(&self) -> bool {
        true
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("clic", "bulles"), ("m", "une méduse"), ("a", "abysses")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aeocean", USAGE);
    let abyss = a.flag(&["--abysses", "--abyss", "-a"]);
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aeocean", speed, Ocean::new(abyss))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(|| Ocean::new(false));
        scene::smoke(|| Ocean::new(true));
    }
}
