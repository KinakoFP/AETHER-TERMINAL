//! `aestars` : voyage dans les étoiles.
//!
//! ```text
//! aestars           vitesse de croisière
//! aestars --cpu     plus la machine travaille, plus on file vite
//! aestars --warp    hyperespace dès le départ
//! ```
//!
//! Touches : ↑ ↓ vitesse, w hyperespace, Espace pause, q quitter.

use aether_cli::scene::{self, Args, Canvas, Ctx, Key, Scene};
use std::process::ExitCode;
use std::time::Instant;
use sysinfo::{CpuRefreshKind, RefreshKind, System};

const USAGE: &str = "usage : aestars [--cpu] [--warp] [--speed 1-5]";

struct Star {
    x: f32,
    y: f32,
    z: f32,
}

struct Stars {
    w: usize,
    h: usize,
    stars: Vec<Star>,
    cruise: f32,
    warp: bool,
    cpu: Option<(System, Instant, f32)>,
}

const FAR: f32 = 24.0;

impl Stars {
    fn new(cpu: bool, warp: bool) -> Self {
        let cpu = cpu.then(|| {
            let mut s = System::new_with_specifics(RefreshKind::nothing().with_cpu(CpuRefreshKind::nothing().with_cpu_usage()));
            s.refresh_cpu_usage();
            (s, Instant::now(), 0.0)
        });
        Stars { w: 0, h: 0, stars: Vec::new(), cruise: 0.16, warp, cpu }
    }

    fn star(cx: &mut Ctx, z: f32) -> Star {
        Star { x: cx.rng.range(-1.0, 1.0), y: cx.rng.range(-1.0, 1.0), z }
    }

    fn project(&self, s: &Star, z: f32) -> (f32, f32) {
        let (w, h) = (self.w as f32, self.h as f32);
        (w / 2.0 + s.x / z * w * 0.9, h / 2.0 + s.y / z * h * 0.9)
    }
}

impl Scene for Stars {
    fn resize(&mut self, w: usize, h: usize, cx: &mut Ctx) {
        self.w = w;
        self.h = h;
        let n = (w * h / 14).clamp(40, 900);
        self.stars = (0..n).map(|_| {
            let z = cx.rng.range(0.5, FAR);
            Self::star(cx, z)
        }).collect();
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let mut load = 0.0;
        if let Some((sys, at, last)) = &mut self.cpu {
            if at.elapsed().as_millis() > 800 {
                sys.refresh_cpu_usage();
                *last = sys.global_cpu_usage() / 100.0;
                *at = Instant::now();
            }
            load = *last;
        }
        let v = if self.warp { 0.55 } else { self.cruise * (1.0 + load * 4.0) };
        let streaks = v > 0.35;
        for i in 0..self.stars.len() {
            let old_z = self.stars[i].z;
            self.stars[i].z -= v;
            let s = &self.stars[i];
            let (sx, sy) = self.project(s, s.z.max(0.05));
            if s.z < 0.3 || !cv.inside(sx.round() as i32, sy.round() as i32) {
                self.stars[i] = Self::star(cx, FAR);
                continue;
            }
            let k = 1.0 - s.z / FAR;
            let (ch, col) = match k {
                k if k > 0.85 => ('@', c.white),
                k if k > 0.65 => ('*', c.white),
                k if k > 0.4 => ('+', c.fade(c.blue, 0.9)),
                k if k > 0.2 => ('·', c.muted),
                _ => ('.', c.dim),
            };
            if streaks {
                let (ox, oy) = self.project(s, old_z);
                let (dx, dy) = (sx - ox, sy - oy);
                let tail = if dx.abs() > dy.abs() * 2.0 {
                    '-'
                } else if dy.abs() > dx.abs() {
                    '|'
                } else if dx * dy > 0.0 {
                    '\\'
                } else {
                    '/'
                };
                let steps = (dx.abs().max(dy.abs()).ceil() as i32).clamp(1, 6);
                for j in 1..=steps {
                    let f = j as f32 / steps as f32;
                    cv.plot(sx - dx * f, sy - dy * f, tail, c.fade(c.accent, 0.6 * (1.0 - f) + 0.2));
                }
            }
            cv.plot(sx, sy, ch, col);
        }
        if self.cpu.is_some() {
            let label = format!(" CPU {:>3.0} % ", load * 100.0);
            cv.text(1, self.h as i32 - 1, &label, c.muted);
        }
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Up => self.cruise = (self.cruise * 1.25).min(0.5),
            Key::Down => self.cruise = (self.cruise / 1.25).max(0.03),
            Key::Char('w') => {
                self.warp = !self.warp;
                cx.say(if self.warp { "hyperespace" } else { "croisière" });
            }
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        45
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("↑ ↓", "vitesse de croisière"), ("w", "hyperespace")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aestars", USAGE);
    let cpu = a.flag(&["--cpu"]);
    let warp = a.flag(&["--warp", "-w"]);
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aestars", speed, Stars::new(cpu, warp))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(|| Stars::new(false, false));
        scene::smoke(|| Stars::new(false, true));
    }
}
