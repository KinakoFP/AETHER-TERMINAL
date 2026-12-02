//! `aeboids` : une nuée d'étourneaux. Chaque oiseau suit ses voisins, sans
//! chef de file ; la nuée fuit le faucon (la souris, sinon il rôde seul).
//!
//! ```text
//! aeboids              60 oiseaux
//! aeboids --nuee 150   de 10 à 400
//! ```
//!
//! Touches : + − oiseaux, t traînées, souris faucon, Espace pause, q quitter.

use aether_cli::scene::{self, Args, Canvas, Ctx, Key, Scene};
use std::process::ExitCode;

const USAGE: &str = "usage : aeboids [--nuee 10-400] [--speed 1-5]";
const ARROWS: [char; 8] = ['→', '↘', '↓', '↙', '←', '↖', '↑', '↗'];

#[derive(Clone)]
struct Bird {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
}

struct Boids {
    w: usize,
    h: usize,
    birds: Vec<Bird>,
    count: usize,
    trails: bool,
    history: Vec<Vec<(f32, f32)>>,
}

impl Boids {
    fn new(count: usize) -> Self {
        Boids { w: 0, h: 0, birds: Vec::new(), count, trails: false, history: Vec::new() }
    }

    fn bird(&self, cx: &mut Ctx) -> Bird {
        let a = cx.rng.range(0.0, std::f32::consts::TAU);
        Bird { x: cx.rng.range(0.0, self.w as f32), y: cx.rng.range(0.0, self.h as f32), vx: a.cos() * 0.5, vy: a.sin() * 0.25 }
    }

    fn hawk(&self, cx: &Ctx) -> (f32, f32) {
        match cx.mouse {
            Some((x, y)) => (x as f32, y as f32),
            None => {
                let t = cx.t as f32;
                (self.w as f32 / 2.0 + (t * 0.021).cos() * self.w as f32 * 0.4, self.h as f32 / 2.0 + (t * 0.033).sin() * self.h as f32 * 0.35)
            }
        }
    }
}

impl Scene for Boids {
    fn resize(&mut self, w: usize, h: usize, cx: &mut Ctx) {
        self.w = w;
        self.h = h;
        self.birds = (0..self.count).map(|_| self.bird(cx)).collect();
        self.history.clear();
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let (w, h) = (self.w as f32, self.h as f32);
        let (hx, hy) = self.hawk(cx);
        let snapshot = self.birds.clone();
        for b in &mut self.birds {
            let (mut cxs, mut cys, mut axs, mut ays, mut sx, mut sy, mut n) = (0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0);
            for o in &snapshot {
                // Distances en « cases carrées » : une colonne vaut une demi-ligne.
                let dx = (o.x - b.x) / 2.0;
                let dy = o.y - b.y;
                let d = dx * dx + dy * dy;
                if d > 0.0 && d < 16.0 {
                    cxs += o.x;
                    cys += o.y;
                    axs += o.vx;
                    ays += o.vy;
                    n += 1.0;
                    if d < 1.4 {
                        sx -= dx;
                        sy -= dy;
                    }
                }
            }
            if n > 0.0 {
                b.vx += (cxs / n - b.x) * 0.003 + (axs / n - b.vx) * 0.06;
                b.vy += (cys / n - b.y) * 0.003 + (ays / n - b.vy) * 0.06;
            }
            b.vx += sx * 0.06;
            b.vy += sy * 0.05;
            let (fx, fy) = ((b.x - hx) / 2.0, b.y - hy);
            let fd = fx * fx + fy * fy;
            if fd < 30.0 {
                b.vx += fx / (fd + 1.0) * 0.9;
                b.vy += fy / (fd + 1.0) * 0.5;
            }
            let margin = 3.0;
            if b.x < margin {
                b.vx += 0.06;
            }
            if b.x > w - margin {
                b.vx -= 0.06;
            }
            if b.y < 1.5 {
                b.vy += 0.04;
            }
            if b.y > h - 2.5 {
                b.vy -= 0.04;
            }
            let sp = (b.vx * b.vx / 4.0 + b.vy * b.vy).sqrt().max(1e-4);
            let (lo, hi) = (0.14, 0.34);
            if sp > hi {
                b.vx *= hi / sp;
                b.vy *= hi / sp;
            } else if sp < lo {
                b.vx *= lo / sp;
                b.vy *= lo / sp;
            }
            b.x = (b.x + b.vx).clamp(0.0, w - 1.0);
            b.y = (b.y + b.vy).clamp(0.0, h - 1.0);
        }
        if self.trails {
            self.history.push(self.birds.iter().map(|b| (b.x, b.y)).collect());
            if self.history.len() > 6 {
                self.history.remove(0);
            }
            let n = self.history.len();
            for (k, frame) in self.history.iter().enumerate() {
                let col = c.fade(c.cyan, 0.15 + 0.35 * k as f32 / n as f32);
                for &(x, y) in frame {
                    cv.plot(x, y, '·', col);
                }
            }
        }
        for b in &self.birds {
            let a = (b.vy * 2.0).atan2(b.vx);
            let k = ((a / (std::f32::consts::PI / 4.0)).round() as i32).rem_euclid(8) as usize;
            cv.plot(b.x, b.y, ARROWS[k], if k % 2 == 0 { c.fg } else { c.cyan });
        }
        cv.text(hx.round() as i32 - 1, hy.round() as i32, "<v>", c.red);
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Char('+') | Key::Char('=') => {
                self.count = (self.count + 20).min(400);
                while self.birds.len() < self.count {
                    let b = self.bird(cx);
                    self.birds.push(b);
                }
                cx.say(format!("{} oiseaux", self.count));
            }
            Key::Char('-') => {
                self.count = self.count.saturating_sub(20).max(10);
                self.birds.truncate(self.count);
                cx.say(format!("{} oiseaux", self.count));
            }
            Key::Char('t') => {
                self.trails = !self.trails;
                self.history.clear();
            }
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
        &[("+ / -", "oiseaux (au lieu de la vitesse)"), ("t", "traînées"), ("souris", "le faucon")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aeboids", USAGE);
    let count = a.number(&["--nuee", "--nuée", "--flock", "-n"], 10, 400, 60) as usize;
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aeboids", speed, Boids::new(count))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(|| Boids::new(60));
    }
}
