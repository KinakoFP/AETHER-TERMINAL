//! `aesnow` : des flocons qui dérivent et la neige qui s'entasse en bas.
//!
//! ```text
//! aesnow               neige douce
//! aesnow --densite 8   de 1 à 10
//! ```
//!
//! Touches : ↑ ↓ densité, ← → vent, r déblayer, Espace pause, q quitter.

use aether_cli::scene::{self, Args, Canvas, Ctx, Key, Scene};
use std::process::ExitCode;

const USAGE: &str = "usage : aesnow [--densite 1-10] [--speed 1-5]";

struct Flake {
    x: f32,
    y: f32,
    v: f32,
    phase: f32,
    ch: char,
}

struct Snow {
    w: usize,
    h: usize,
    flakes: Vec<Flake>,
    ground: Vec<f32>,
    density: u32,
    wind: f32,
    melting: bool,
}

impl Snow {
    fn new(density: u32) -> Self {
        Snow { w: 0, h: 0, flakes: Vec::new(), ground: Vec::new(), density, wind: 0.0, melting: false }
    }

    fn target(&self) -> usize {
        self.w * self.h * self.density as usize / 220 + 3
    }

    fn flake(&self, cx: &mut Ctx, anywhere: bool) -> Flake {
        let v = cx.rng.range(0.12, 0.45);
        Flake {
            x: cx.rng.range(0.0, self.w as f32),
            y: if anywhere { cx.rng.range(0.0, self.h as f32) } else { -1.0 },
            v,
            phase: cx.rng.range(0.0, 6.3),
            ch: if v > 0.35 { *cx.rng.pick(&['*', '*', '+']) } else { *cx.rng.pick(&['.', '·', '*']) },
        }
    }
}

impl Scene for Snow {
    fn resize(&mut self, w: usize, h: usize, cx: &mut Ctx) {
        self.w = w;
        self.h = h;
        self.ground = vec![0.0; w];
        self.flakes = (0..self.target()).map(|_| self.flake(cx, true)).collect();
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let (w, h) = (self.w, self.h);
        while self.flakes.len() < self.target() {
            let f = self.flake(cx, false);
            self.flakes.push(f);
        }
        self.flakes.truncate(self.target());
        let t = cx.t as f32;
        for i in 0..self.flakes.len() {
            let f = &mut self.flakes[i];
            f.y += f.v;
            f.x += (t * 0.07 + f.phase).sin() * 0.22 + self.wind * f.v * 2.0;
            f.x = f.x.rem_euclid(w as f32);
            let col = (f.x.round() as usize).min(w - 1);
            if f.y >= h as f32 - 1.0 - self.ground[col] {
                if !self.melting {
                    self.ground[col] += 0.3;
                    // La neige glisse si la pente est trop forte.
                    for n in [col.wrapping_sub(1), col + 1] {
                        if n < w && self.ground[n] + 1.0 < self.ground[col] {
                            self.ground[col] -= 0.3;
                            self.ground[n] += 0.3;
                            break;
                        }
                    }
                }
                self.flakes[i] = self.flake(cx, false);
                continue;
            }
            cv.plot(f.x, f.y, f.ch, if f.v > 0.3 { c.white } else { c.muted });
        }
        let top = self.ground.iter().cloned().fold(0.0, f32::max);
        if top > h as f32 * 0.4 {
            self.melting = true;
        }
        if self.melting {
            self.ground.iter_mut().for_each(|g| *g = (*g - 0.04).max(0.0));
            if self.ground.iter().all(|g| *g < 0.5) {
                self.melting = false;
            }
        }
        for (x, &g) in self.ground.iter().enumerate() {
            let full = g.floor() as i32;
            for k in 0..full {
                cv.set(x as i32, h as i32 - 1 - k, '█', if k == 0 { c.muted } else { c.white });
            }
            let frac = g - g.floor();
            if frac > 0.3 {
                cv.set(x as i32, h as i32 - 1 - full, if frac > 0.66 { '▆' } else { '▂' }, c.white);
            }
        }
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Up => self.density = (self.density + 1).min(10),
            Key::Down => self.density = self.density.saturating_sub(1).max(1),
            Key::Left => self.wind = (self.wind - 0.1).max(-0.5),
            Key::Right => self.wind = (self.wind + 0.1).min(0.5),
            Key::Char('r') => {
                self.ground.iter_mut().for_each(|g| *g = 0.0);
                cx.say("déblayé");
            }
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        80
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("↑ ↓", "densité"), ("← →", "vent"), ("r", "déblayer")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aesnow", USAGE);
    let density = a.number(&["--densite", "--density", "-d"], 1, 10, 5) as u32;
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aesnow", speed, Snow::new(density))
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_cli::scene::Colors;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(|| Snow::new(10));
    }

    #[test]
    fn snow_piles_up() {
        let mut cx = Ctx::new(Colors::fallback(), 3);
        let mut s = Snow::new(10);
        s.resize(30, 20, &mut cx);
        let mut cv = Canvas::new(30, 20);
        for _ in 0..400 {
            cv.clear();
            s.tick(&mut cv, &mut cx);
        }
        assert!(s.ground.iter().sum::<f32>() > 5.0);
    }
}
