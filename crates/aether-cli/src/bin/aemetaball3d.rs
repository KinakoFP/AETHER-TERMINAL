//! `aemetaball3d` : des sphères liquides qui se frôlent et fusionnent,
//! rendues en 3D avec lumière, reflets et contours brillants.
//!
//! ```text
//! aemetaball3d              5 gouttes aux couleurs du thème
//! aemetaball3d --gouttes 8  de 2 à 10
//! aemetaball3d --chrome     métal poli
//! ```
//!
//! Touches : ↑ ↓ gouttes, c couleurs / chrome, Espace pause, q quitter.

use aether_cli::scene::{self, block, mix, Args, Canvas, Ctx, Key, Rgb, Scene};
use std::process::ExitCode;

const USAGE: &str = "usage : aemetaball3d [--gouttes 2-10] [--chrome] [--speed 1-5]";

type V3 = [f32; 3];

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn mul(a: V3, k: f32) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn norm(a: V3) -> V3 {
    mul(a, 1.0 / dot(a, a).sqrt().max(1e-6))
}

struct Blobs {
    w: usize,
    h: usize,
    count: usize,
    chrome: bool,
    balls: Vec<(V3, f32)>,
}

impl Blobs {
    fn new(count: usize, chrome: bool) -> Self {
        Blobs { w: 0, h: 0, count, chrome, balls: Vec::new() }
    }

    fn place(&mut self, t: f32) {
        self.balls = (0..self.count)
            .map(|i| {
                let f = i as f32;
                let p = [(t * (0.37 + f * 0.07) + f * 1.7).sin() * 0.95, (t * (0.29 + f * 0.05) + f * 2.3).cos() * 0.55, (t * (0.23 + f * 0.04) + f).sin() * 0.5];
                (p, 0.45 + 0.15 * ((f * 1.9).sin() * 0.5 + 0.5))
            })
            .collect();
    }

    /// Distance signée à la surface, fusion douce des sphères.
    fn sdf(&self, p: V3) -> f32 {
        let k = 0.6;
        let mut d = 10.0f32;
        for &(c, r) in &self.balls {
            let s = dot(sub(p, c), sub(p, c)).sqrt() - r;
            let h = (0.5 + 0.5 * (s - d) / k).clamp(0.0, 1.0);
            d = s + (d - s) * h - k * h * (1.0 - h);
        }
        d
    }

    fn normal(&self, p: V3) -> V3 {
        let e = 0.002;
        let k = [[1.0, -1.0, -1.0], [-1.0, -1.0, 1.0], [-1.0, 1.0, -1.0], [1.0, 1.0, 1.0f32]];
        let mut n = [0.0; 3];
        for v in k {
            n = add(n, mul(v, self.sdf(add(p, mul(v, e)))));
        }
        norm(n)
    }

    /// Couleur d'un point : mélange des couleurs des gouttes les plus proches.
    fn tint(&self, p: V3, pal: &[Rgb]) -> Rgb {
        let (mut r, mut g, mut b, mut wsum) = (0.0, 0.0, 0.0, 0.0);
        for (i, &(c, rad)) in self.balls.iter().enumerate() {
            let d = (dot(sub(p, c), sub(p, c)).sqrt() - rad).max(0.02);
            let wgt = 1.0 / (d * d * d);
            let col = pal[i % pal.len()];
            r += col.0 as f32 * wgt;
            g += col.1 as f32 * wgt;
            b += col.2 as f32 * wgt;
            wsum += wgt;
        }
        ((r / wsum) as u8, (g / wsum) as u8, (b / wsum) as u8)
    }
}

impl Scene for Blobs {
    fn resize(&mut self, w: usize, h: usize, _cx: &mut Ctx) {
        self.w = w;
        self.h = h;
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        self.place(cx.t as f32 * 0.04);
        let pal = if self.chrome { vec![c.white] } else { vec![c.accent, c.pink, c.cyan, c.blue, c.yellow, c.green] };
        let ph = self.h * 2;
        let k = block(self.w, ph);
        let half = ph as f32 / 2.0;
        let eye = [0.0, 0.0, -4.0];
        let light = norm([-0.5, 0.7, -0.6]);
        let back_top = mix(c.bg, c.accent, 0.12);
        for by in (0..ph).step_by(k) {
            for bx in (0..self.w).step_by(k) {
                let u = (bx as f32 + k as f32 / 2.0 - self.w as f32 / 2.0) / half;
                let v = -(by as f32 + k as f32 / 2.0 - half) / half;
                let dir = norm([u, v, 2.2]);
                let mut dist = 0.0;
                let mut hit = None;
                for _ in 0..56 {
                    let p = add(eye, mul(dir, dist));
                    let d = self.sdf(p);
                    if d < 0.004 {
                        hit = Some(p);
                        break;
                    }
                    dist += d;
                    if dist > 8.0 {
                        break;
                    }
                }
                let col = match hit {
                    None => mix(back_top, c.bg, (by as f32 / ph as f32).powf(0.6)),
                    Some(p) => {
                        let n = self.normal(p);
                        let diff = dot(n, light).max(0.0);
                        let half_v = norm(sub(light, dir));
                        let spec = dot(n, half_v).max(0.0).powf(if self.chrome { 60.0 } else { 28.0 });
                        let rim = (1.0 + dot(n, dir)).powf(3.0);
                        if self.chrome {
                            // Le chrome reflète un ciel et un sol imaginaires.
                            let r = sub(dir, mul(n, 2.0 * dot(dir, n)));
                            let env = if r[1] > 0.0 { mix(c.blue, c.white, r[1].powf(0.5)) } else { mix(c.bg, c.orange, (-r[1]).powf(0.7) * 0.6) };
                            mix(mix(env, c.white, spec), c.accent, rim * 0.3)
                        } else {
                            let base = self.tint(p, &pal);
                            let lit = mix(mix(c.bg, base, 0.25 + diff * 0.75), c.white, spec * 0.85);
                            mix(lit, mix(base, c.white, 0.5), rim * 0.6)
                        }
                    }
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
        match k {
            Key::Up => self.count = (self.count + 1).min(10),
            Key::Down => self.count = self.count.saturating_sub(1).max(2),
            Key::Char('c') => {
                self.chrome = !self.chrome;
                cx.say(if self.chrome { "chrome" } else { "couleurs" });
            }
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        50
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("↑ ↓", "nombre de gouttes"), ("c", "couleurs / chrome")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aemetaball3d", USAGE);
    let count = a.number(&["--gouttes", "--balls", "-n"], 2, 10, 5) as usize;
    let chrome = a.flag(&["--chrome"]);
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aemetaball3d", speed, Blobs::new(count, chrome))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(|| Blobs::new(5, false));
        scene::smoke(|| Blobs::new(3, true));
    }

    #[test]
    fn surface_is_inside_the_balls() {
        let mut b = Blobs::new(1, false);
        b.place(0.0);
        let (c, r) = b.balls[0];
        assert!(b.sdf(c) < 0.0);
        assert!((b.sdf(add(c, [r, 0.0, 0.0]))).abs() < 0.05);
        assert!(b.sdf(add(c, [3.0, 0.0, 0.0])) > 2.0);
    }
}
