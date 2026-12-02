//! `aelorenz` : un attracteur étrange trace son chemin en direct, avec une
//! traîne qui s'efface.
//!
//! ```text
//! aelorenz                       le papillon de Lorenz
//! aelorenz --attracteur aizawa   lorenz, rossler, aizawa, thomas
//! aelorenz --traine 1500         longueur de la traîne (100 à 4000)
//! ```
//!
//! Touches : a attracteur suivant, ← → rotation, ] [ traîne, Espace pause,
//! q quitter.

use aether_cli::scene::{self, ramp, Args, Canvas, Ctx, Key, Scene};
use std::collections::VecDeque;
use std::process::ExitCode;

const USAGE: &str = "usage : aelorenz [--attracteur lorenz|rossler|aizawa|thomas] [--traine 100-4000] [--speed 1-5]";
const NAMES: [&[&str]; 4] = [&["lorenz"], &["rossler", "rössler"], &["aizawa"], &["thomas"]];

type P = [f64; 3];

/// Dérivée, pas de temps, point de départ.
fn system(kind: usize) -> (fn(P) -> P, f64, P) {
    match kind {
        1 => (|p| [-p[1] - p[2], p[0] + 0.2 * p[1], 0.2 + p[2] * (p[0] - 5.7)], 0.02, [1.0, 1.0, 0.0]),
        2 => (
            |p| {
                let (a, b, c, d, e, f) = (0.95, 0.7, 0.6, 3.5, 0.25, 0.1);
                let (x, y, z) = (p[0], p[1], p[2]);
                [(z - b) * x - d * y, d * x + (z - b) * y, c + a * z - z * z * z / 3.0 - (x * x + y * y) * (1.0 + e * z) + f * z * x * x * x]
            },
            0.01,
            [0.1, 0.0, 0.0],
        ),
        3 => (|p| [p[1].sin() - 0.208 * p[0], p[2].sin() - 0.208 * p[1], p[0].sin() - 0.208 * p[2]], 0.05, [1.1, 1.1, -0.01]),
        _ => (|p| [10.0 * (p[1] - p[0]), p[0] * (28.0 - p[2]) - p[1], p[0] * p[1] - 8.0 / 3.0 * p[2]], 0.008, [0.1, 0.0, 20.0]),
    }
}

/// Un pas de Runge-Kutta d'ordre 4.
fn rk4(f: fn(P) -> P, p: P, dt: f64) -> P {
    let add = |a: P, b: P, k: f64| [a[0] + b[0] * k, a[1] + b[1] * k, a[2] + b[2] * k];
    let k1 = f(p);
    let k2 = f(add(p, k1, dt / 2.0));
    let k3 = f(add(p, k2, dt / 2.0));
    let k4 = f(add(p, k3, dt));
    [
        p[0] + dt / 6.0 * (k1[0] + 2.0 * k2[0] + 2.0 * k3[0] + k4[0]),
        p[1] + dt / 6.0 * (k1[1] + 2.0 * k2[1] + 2.0 * k3[1] + k4[1]),
        p[2] + dt / 6.0 * (k1[2] + 2.0 * k2[2] + 2.0 * k3[2] + k4[2]),
    ]
}

struct Lorenz {
    w: usize,
    h: usize,
    kind: usize,
    p: P,
    trail: VecDeque<P>,
    max: usize,
    angle: f64,
    spin: f64,
    /// Cadre lissé (min x, max x, min y, max y) pour que la figure tienne à l'écran.
    frame: Option<[f64; 4]>,
}

impl Lorenz {
    fn new(kind: usize, max: usize) -> Self {
        let mut l = Lorenz { w: 0, h: 0, kind, p: [0.0; 3], trail: VecDeque::new(), max, angle: 0.0, spin: 0.01, frame: None };
        l.restart();
        l
    }

    fn restart(&mut self) {
        let (f, dt, start) = system(self.kind);
        self.p = start;
        self.trail.clear();
        self.frame = None;
        // On laisse passer le début, avant que la trajectoire se pose.
        for _ in 0..500 {
            self.p = rk4(f, self.p, dt);
        }
    }

    fn view(&self, p: &P) -> (f64, f64) {
        let (s, c) = self.angle.sin_cos();
        match self.kind {
            // Rössler et Aizawa tournent autour de z : on les regarde un peu de biais.
            1 | 2 => {
                let x = p[0] * c - p[1] * s;
                let d = p[0] * s + p[1] * c;
                (x, p[2] + d * 0.35)
            }
            _ => (p[0] * c - p[1] * s, p[2]),
        }
    }
}

impl Scene for Lorenz {
    fn resize(&mut self, w: usize, h: usize, _cx: &mut Ctx) {
        self.w = w;
        self.h = h;
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let (f, dt, _) = system(self.kind);
        for _ in 0..4 {
            self.p = rk4(f, self.p, dt);
            if !self.p.iter().all(|v| v.is_finite() && v.abs() < 1e4) {
                self.restart();
            }
            self.trail.push_back(self.p);
        }
        while self.trail.len() > self.max {
            self.trail.pop_front();
        }
        self.angle += self.spin;
        let pts: Vec<(f64, f64)> = self.trail.iter().map(|p| self.view(p)).collect();
        let mut b = [f64::MAX, f64::MIN, f64::MAX, f64::MIN];
        for &(x, y) in &pts {
            b = [b[0].min(x), b[1].max(x), b[2].min(y), b[3].max(y)];
        }
        let frame = match self.frame {
            Some(old) => {
                // S'agrandit tout de suite, rétrécit lentement.
                let k = 0.03;
                [
                    if b[0] < old[0] { b[0] } else { old[0] + (b[0] - old[0]) * k },
                    if b[1] > old[1] { b[1] } else { old[1] + (b[1] - old[1]) * k },
                    if b[2] < old[2] { b[2] } else { old[2] + (b[2] - old[2]) * k },
                    if b[3] > old[3] { b[3] } else { old[3] + (b[3] - old[3]) * k },
                ]
            }
            None => b,
        };
        self.frame = Some(frame);
        let (fw, fh) = ((frame[1] - frame[0]).max(1e-3), (frame[3] - frame[2]).max(1e-3));
        let (sw, sh) = (self.w as f64 - 4.0, self.h as f64 - 3.0);
        let scale = (sw / (fw * 2.0)).min(sh / fh);
        let (mx, my) = ((frame[0] + frame[1]) / 2.0, (frame[2] + frame[3]) / 2.0);
        let stops = [c.dim, c.fade(c.blue, 0.7), c.blue, c.accent, c.pink];
        let chars = ['.', '.', '·', ':', '+', '*', 'o'];
        let n = pts.len().max(1);
        for (j, &(x, y)) in pts.iter().enumerate() {
            let k = j as f32 / n as f32;
            let sx = self.w as f64 / 2.0 + (x - mx) * scale * 2.0;
            let sy = self.h as f64 / 2.0 - (y - my) * scale;
            cv.plot(sx as f32, sy as f32, chars[((k * chars.len() as f32) as usize).min(chars.len() - 1)], ramp(&stops, k));
        }
        if let Some(&(x, y)) = pts.last() {
            cv.plot((self.w as f64 / 2.0 + (x - mx) * scale * 2.0) as f32, (self.h as f64 / 2.0 - (y - my) * scale) as f32, '@', c.white);
        }
        cv.text(1, self.h as i32 - 1, NAMES[self.kind][0], c.muted);
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Char('a') => {
                self.kind = (self.kind + 1) % NAMES.len();
                self.restart();
                cx.say(NAMES[self.kind][0]);
            }
            Key::Left => self.spin -= 0.005,
            Key::Right => self.spin += 0.005,
            Key::Char(']') => self.max = (self.max * 5 / 4).min(4000),
            Key::Char('[') => self.max = (self.max * 4 / 5).max(100),
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        40
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("a", "attracteur suivant"), ("← →", "rotation"), ("] [", "traîne plus longue / courte")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aelorenz", USAGE);
    let kind = a.choice(&["--attracteur", "--attractor", "-a"], &NAMES).unwrap_or(0);
    let max = a.number(&["--traine", "--traîne", "--trail", "-t"], 100, 4000, 1200) as usize;
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aelorenz", speed, Lorenz::new(kind, max))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        for k in 0..NAMES.len() {
            scene::smoke(|| Lorenz::new(k, 600));
        }
    }

    #[test]
    fn attractors_stay_bounded() {
        for k in 0..NAMES.len() {
            let (f, dt, start) = system(k);
            let mut p = start;
            for _ in 0..20_000 {
                p = rk4(f, p, dt);
            }
            assert!(p.iter().all(|v| v.is_finite() && v.abs() < 100.0), "{k} : {p:?}");
        }
    }
}
