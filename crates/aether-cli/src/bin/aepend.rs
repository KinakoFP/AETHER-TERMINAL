//! `aepend` : des doubles pendules lancés presque pareil, à un millième de
//! radian près. Au début ils dansent ensemble, puis le chaos les sépare.
//!
//! ```text
//! aepend                 3 pendules
//! aepend --pendules 6    de 1 à 8
//! ```
//!
//! Touches : n un pendule de plus, r relancer, t traînées, Espace pause,
//! q quitter.

use aether_cli::scene::{self, mix, Args, Canvas, Ctx, Key, Scene};
use std::collections::VecDeque;
use std::process::ExitCode;

const USAGE: &str = "usage : aepend [--pendules 1-8] [--speed 1-5]";
const G: f64 = 9.81;
const TRAIL: usize = 260;

/// État : angles et vitesses angulaires des deux bras (longueurs et masses 1).
type State = [f64; 4];

fn deriv(s: State) -> State {
    let [t1, t2, w1, w2] = s;
    let d = t1 - t2;
    let den = 3.0 - (2.0 * d).cos();
    let a1 = (-G * 3.0 * t1.sin() - G * (t1 - 2.0 * t2).sin() - 2.0 * d.sin() * (w2 * w2 + w1 * w1 * d.cos())) / den;
    let a2 = (2.0 * d.sin() * (w1 * w1 * 2.0 + G * 2.0 * t1.cos() + w2 * w2 * d.cos())) / den;
    [w1, w2, a1, a2]
}

fn rk4(s: State, dt: f64) -> State {
    let step = |s: State, k: State, h: f64| [s[0] + k[0] * h, s[1] + k[1] * h, s[2] + k[2] * h, s[3] + k[3] * h];
    let k1 = deriv(s);
    let k2 = deriv(step(s, k1, dt / 2.0));
    let k3 = deriv(step(s, k2, dt / 2.0));
    let k4 = deriv(step(s, k3, dt));
    let mut out = s;
    for (i, o) in out.iter_mut().enumerate() {
        *o += dt / 6.0 * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]);
    }
    out
}

/// Énergie totale (pour vérifier l'intégration).
#[cfg(test)]
fn energy(s: State) -> f64 {
    let [t1, t2, w1, w2] = s;
    let kinetic = 0.5 * 2.0 * w1 * w1 + 0.5 * w2 * w2 + w1 * w2 * (t1 - t2).cos();
    let potential = -G * 2.0 * t1.cos() - G * t2.cos();
    kinetic + potential
}

struct Pendulums {
    w: usize,
    h: usize,
    count: usize,
    states: Vec<State>,
    trails: Vec<VecDeque<(f32, f32)>>,
    show_trails: bool,
}

impl Pendulums {
    fn new(count: usize) -> Self {
        Pendulums { w: 0, h: 0, count, states: Vec::new(), trails: Vec::new(), show_trails: true }
    }

    fn launch(&mut self) {
        self.states = (0..self.count).map(|i| [2.2 + i as f64 * 1e-3, 2.6, 0.0, 0.0]).collect();
        self.trails = vec![VecDeque::new(); self.count];
    }
}

impl Scene for Pendulums {
    fn resize(&mut self, w: usize, h: usize, _cx: &mut Ctx) {
        self.w = w;
        self.h = h;
        self.launch();
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let ph = (self.h * 2) as f32;
        let (px, py) = (self.w as f32 / 2.0, ph / 2.0);
        let arm = (self.w as f32 / 2.0).min(ph / 2.0) * 0.46;
        let tones = [c.accent, c.cyan, c.pink, c.yellow, c.green, c.orange, c.blue, c.red];
        for (i, s) in self.states.iter_mut().enumerate() {
            for _ in 0..6 {
                *s = rk4(*s, 0.005);
            }
            let (x1, y1) = (px + s[0].sin() as f32 * arm, py + s[0].cos() as f32 * arm);
            let (x2, y2) = (x1 + s[1].sin() as f32 * arm, y1 + s[1].cos() as f32 * arm);
            let tr = &mut self.trails[i];
            tr.push_back((x2, y2));
            if tr.len() > TRAIL {
                tr.pop_front();
            }
        }
        if self.show_trails {
            for (i, tr) in self.trails.iter().enumerate() {
                let n = tr.len();
                for (k, pair) in tr.iter().zip(tr.iter().skip(1)).enumerate() {
                    let fade = k as f32 / n as f32;
                    let col = mix(c.bg, tones[i % tones.len()], fade * 0.8);
                    cv.pline(pair.0 .0, pair.0 .1, pair.1 .0, pair.1 .1, col);
                }
            }
        }
        for (i, s) in self.states.iter().enumerate() {
            let col = tones[i % tones.len()];
            let (x1, y1) = (px + s[0].sin() as f32 * arm, py + s[0].cos() as f32 * arm);
            let (x2, y2) = (x1 + s[1].sin() as f32 * arm, y1 + s[1].cos() as f32 * arm);
            cv.pline(px, py, x1, y1, mix(c.muted, col, 0.3));
            cv.pline(x1, y1, x2, y2, mix(c.muted, col, 0.3));
            cv.pdisk(x1, y1, 1.2, col);
            cv.pdisk(x2, y2, 1.6, mix(col, c.white, 0.3));
        }
        cv.pdisk(px, py, 1.0, c.fg);
        // Écart entre le premier et le dernier pendule : le chaos en chiffres.
        if self.states.len() > 1 {
            let a = self.states[0];
            let b = self.states[self.states.len() - 1];
            let gap = ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt();
            cv.text(1, self.h as i32 - 1, &format!("écart {gap:.4} rad"), c.muted);
        }
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Char('n') if self.count < 8 => {
                self.count += 1;
                self.launch();
                cx.say(format!("{} pendules", self.count));
            }
            Key::Char('r') => self.launch(),
            Key::Char('t') => self.show_trails = !self.show_trails,
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        30
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("n", "un pendule de plus"), ("r", "relancer"), ("t", "traînées")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aepend", USAGE);
    let count = a.number(&["--pendules", "--pendulums", "-n"], 1, 8, 3) as usize;
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aepend", speed, Pendulums::new(count))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(|| Pendulums::new(3));
    }

    #[test]
    fn energy_is_conserved_and_chaos_grows() {
        let mut a: State = [2.2, 2.6, 0.0, 0.0];
        let mut b: State = [2.201, 2.6, 0.0, 0.0];
        let e0 = energy(a);
        for _ in 0..4000 {
            a = rk4(a, 0.005);
            b = rk4(b, 0.005);
        }
        assert!(((energy(a) - e0) / e0).abs() < 0.01);
        assert!((a[0] - b[0]).abs() > 0.01);
    }

    #[test]
    fn a_hanging_pendulum_stays_still() {
        let s = rk4([0.0, 0.0, 0.0, 0.0], 0.01);
        assert!(s.iter().all(|v| v.abs() < 1e-12));
    }
}
