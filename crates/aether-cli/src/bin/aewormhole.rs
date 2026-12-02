//! `aewormhole` : un trou de ver. Des milliers de particules tournent en
//! spirale et accélèrent vers le centre, où la lumière disparaît.
//!
//! ```text
//! aewormhole               4 bras
//! aewormhole --bras 7      de 1 à 9
//! ```
//!
//! Touches : ← → sens de rotation, ↑ ↓ particules, Espace pause, q quitter.

use aether_cli::scene::{self, mix, ramp, Args, Canvas, Ctx, Key, Scene};
use std::f32::consts::TAU;
use std::process::ExitCode;

const USAGE: &str = "usage : aewormhole [--bras 1-9] [--speed 1-5]";

struct Particle {
    a: f32,
    r: f32,
    v: f32,
}

struct Wormhole {
    w: usize,
    h: usize,
    arms: u32,
    spin: f32,
    count: usize,
    parts: Vec<Particle>,
}

impl Wormhole {
    fn new(arms: u32) -> Self {
        Wormhole { w: 0, h: 0, arms, spin: 1.0, count: 1400, parts: Vec::new() }
    }

    fn spawn(&self, cx: &mut Ctx, anywhere: bool) -> Particle {
        let arm = cx.rng.below(self.arms as usize) as f32;
        let r = if anywhere { cx.rng.range(0.05, 1.2) } else { cx.rng.range(1.0, 1.25) };
        // Les particules naissent groupées en bras ; la rotation les enroule.
        let a = arm * TAU / self.arms as f32 + cx.rng.range(-0.35, 0.35) - r.ln() * 2.2 * self.spin;
        Particle { a, r, v: cx.rng.range(0.6, 1.4) }
    }
}

impl Scene for Wormhole {
    fn resize(&mut self, w: usize, h: usize, cx: &mut Ctx) {
        self.w = w;
        self.h = h;
        self.parts = (0..self.count).map(|_| self.spawn(cx, true)).collect();
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let t = cx.t as f32;
        let ph = self.h * 2;
        let (cxp, cyp) = (self.w as f32 / 2.0, ph as f32 / 2.0);
        let big = (self.w as f32 / 2.0).hypot(cyp);
        // Lueur de fond autour du centre.
        for py in 0..ph {
            for x in 0..self.w {
                let d = ((x as f32 - cxp).hypot(py as f32 - cyp) / big).min(1.0);
                let glow = (1.0 - d).powf(3.0) * 0.35;
                if glow > 0.01 {
                    cv.pixel(x as i32, py as i32, mix(c.bg, c.accent, glow));
                }
            }
        }
        let stops = [c.fade(c.blue, 0.5), c.accent, c.pink, c.cyan, c.white];
        for i in 0..self.parts.len() {
            let p = &mut self.parts[i];
            let (oa, or) = (p.a, p.r);
            p.r *= 1.0 - 0.012 * p.v * (1.0 + 0.8 / (p.r + 0.15));
            p.a += self.spin * 0.012 * p.v / (p.r + 0.08);
            let pos = |a: f32, r: f32| (cxp + a.cos() * r * big, cyp + a.sin() * r * big);
            let (x0, y0) = pos(oa, or);
            let (x1, y1) = pos(p.a, p.r);
            let k = (1.0 - p.r).clamp(0.0, 1.0);
            let col = ramp(&stops, k);
            if p.r < 0.2 {
                cv.pline(x0, y0, x1, y1, col);
            } else {
                cv.pixel(x1 as i32, y1 as i32, col);
            }
            if p.r < 0.04 {
                self.parts[i] = self.spawn(cx, false);
            }
        }
        // Le cœur noir et son anneau de lumière.
        let core = (big * 0.05).max(1.5);
        cv.pdisk(cxp, cyp, core + 1.2, mix(c.white, c.accent, 0.3 + 0.2 * (t * 0.1).sin()));
        cv.pdisk(cxp, cyp, core, c.bg);
        while self.parts.len() < self.count {
            let p = self.spawn(cx, false);
            self.parts.push(p);
        }
        self.parts.truncate(self.count);
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Left => self.spin = -1.0,
            Key::Right => self.spin = 1.0,
            Key::Up => self.count = (self.count + 200).min(4000),
            Key::Down => self.count = self.count.saturating_sub(200).max(100),
            _ => return false,
        }
        if matches!(k, Key::Up | Key::Down) {
            cx.say(format!("{} particules", self.count));
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        40
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("← →", "sens de rotation"), ("↑ ↓", "particules")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aewormhole", USAGE);
    let arms = a.number(&["--bras", "--arms", "-b"], 1, 9, 4) as u32;
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aewormhole", speed, Wormhole::new(arms))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(|| Wormhole::new(4));
        scene::smoke(|| Wormhole::new(1));
    }
}
