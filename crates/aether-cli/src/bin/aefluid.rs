//! `aefluid` : de l'encre dans l'eau. Une vraie simulation de fluide : des
//! jets tournent et mélangent les couleurs du thème ; la souris remue.
//!
//! ```text
//! aefluid             jets automatiques
//! aefluid --calme     pas de jets, seulement la souris
//! ```
//!
//! Touches : glisser remuer, a jets auto, r vider, Espace pause, q quitter.

use aether_cli::scene::{self, block, Args, Canvas, Ctx, Key, Rgb, Scene};
use std::process::ExitCode;

const USAGE: &str = "usage : aefluid [--calme] [--speed 1-5]";

struct Fluid {
    w: usize,
    h: usize,
    /// Taille de la grille de calcul (sans les bords).
    gw: usize,
    gh: usize,
    k: usize,
    u: Vec<f32>,
    v: Vec<f32>,
    dye: [Vec<f32>; 3],
    auto: bool,
    last_mouse: Option<(i32, i32)>,
}

impl Fluid {
    fn new(calm: bool) -> Self {
        Fluid { w: 0, h: 0, gw: 0, gh: 0, k: 1, u: Vec::new(), v: Vec::new(), dye: [Vec::new(), Vec::new(), Vec::new()], auto: !calm, last_mouse: None }
    }

    fn ix(&self, i: usize, j: usize) -> usize {
        j * (self.gw + 2) + i
    }

    fn reset(&mut self) {
        let n = (self.gw + 2) * (self.gh + 2);
        self.u = vec![0.0; n];
        self.v = vec![0.0; n];
        self.dye = [vec![0.0; n], vec![0.0; n], vec![0.0; n]];
    }

    /// Bords : la vitesse ne traverse pas les parois.
    fn bounds(&self, f: &mut [f32], mode: u8) {
        let (gw, gh) = (self.gw, self.gh);
        for j in 1..=gh {
            let (a, b) = (self.ix(0, j), self.ix(1, j));
            f[a] = if mode == 1 { -f[b] } else { f[b] };
            let (a, b) = (self.ix(gw + 1, j), self.ix(gw, j));
            f[a] = if mode == 1 { -f[b] } else { f[b] };
        }
        for i in 1..=gw {
            let (a, b) = (self.ix(i, 0), self.ix(i, 1));
            f[a] = if mode == 2 { -f[b] } else { f[b] };
            let (a, b) = (self.ix(i, gh + 1), self.ix(i, gh));
            f[a] = if mode == 2 { -f[b] } else { f[b] };
        }
    }

    fn sample(&self, f: &[f32], x: f32, y: f32) -> f32 {
        let x = x.clamp(0.5, self.gw as f32 + 0.5);
        let y = y.clamp(0.5, self.gh as f32 + 0.5);
        let (i0, j0) = (x.floor() as usize, y.floor() as usize);
        let (s, t) = (x - i0 as f32, y - j0 as f32);
        let (i1, j1) = ((i0 + 1).min(self.gw + 1), (j0 + 1).min(self.gh + 1));
        (1.0 - s) * ((1.0 - t) * f[self.ix(i0, j0)] + t * f[self.ix(i0, j1)]) + s * ((1.0 - t) * f[self.ix(i1, j0)] + t * f[self.ix(i1, j1)])
    }

    /// Transport semi-lagrangien : chaque case reprend ce qui était en amont.
    fn advect(&self, f: &[f32], mode: u8) -> Vec<f32> {
        let mut out = vec![0.0; f.len()];
        for j in 1..=self.gh {
            for i in 1..=self.gw {
                let id = self.ix(i, j);
                out[id] = self.sample(f, i as f32 - self.u[id], j as f32 - self.v[id]);
            }
        }
        self.bounds(&mut out, mode);
        out
    }

    /// Rend le champ de vitesse sans divergence (l'eau ne se comprime pas).
    fn project(&mut self) {
        let n = self.u.len();
        let mut div = vec![0.0; n];
        let mut p = vec![0.0; n];
        for j in 1..=self.gh {
            for i in 1..=self.gw {
                let id = self.ix(i, j);
                div[id] = -0.5 * (self.u[id + 1] - self.u[id - 1] + self.v[self.ix(i, j + 1)] - self.v[self.ix(i, j - 1)]);
            }
        }
        self.bounds(&mut div, 0);
        for _ in 0..18 {
            for j in 1..=self.gh {
                for i in 1..=self.gw {
                    let id = self.ix(i, j);
                    p[id] = (div[id] + p[id - 1] + p[id + 1] + p[self.ix(i, j - 1)] + p[self.ix(i, j + 1)]) / 4.0;
                }
            }
            self.bounds(&mut p, 0);
        }
        let (mut u, mut v) = (std::mem::take(&mut self.u), std::mem::take(&mut self.v));
        for j in 1..=self.gh {
            for i in 1..=self.gw {
                let id = self.ix(i, j);
                u[id] -= 0.5 * (p[id + 1] - p[id - 1]);
                v[id] -= 0.5 * (p[self.ix(i, j + 1)] - p[self.ix(i, j - 1)]);
            }
        }
        self.bounds(&mut u, 1);
        self.bounds(&mut v, 2);
        (self.u, self.v) = (u, v);
    }

    /// Relance les tourbillons que le calcul a tendance à lisser.
    fn vorticity(&mut self, eps: f32) {
        let n = self.u.len();
        let mut curl = vec![0.0; n];
        for j in 1..=self.gh {
            for i in 1..=self.gw {
                let id = self.ix(i, j);
                curl[id] = 0.5 * ((self.v[id + 1] - self.v[id - 1]) - (self.u[self.ix(i, j + 1)] - self.u[self.ix(i, j - 1)]));
            }
        }
        for j in 2..self.gh {
            for i in 2..self.gw {
                let id = self.ix(i, j);
                let gx = 0.5 * (curl[id + 1].abs() - curl[id - 1].abs());
                let gy = 0.5 * (curl[self.ix(i, j + 1)].abs() - curl[self.ix(i, j - 1)].abs());
                let len = (gx * gx + gy * gy).sqrt() + 1e-5;
                self.u[id] += eps * (gy / len) * curl[id];
                self.v[id] -= eps * (gx / len) * curl[id];
            }
        }
    }

    /// Pousse le fluide et dépose de l'encre autour de (x, y), en cases de grille.
    fn splat(&mut self, x: f32, y: f32, fx: f32, fy: f32, color: Rgb, radius: f32) {
        let r2 = radius * radius;
        for j in 1..=self.gh {
            for i in 1..=self.gw {
                let (dx, dy) = (i as f32 - x, j as f32 - y);
                let d2 = dx * dx + dy * dy;
                if d2 < r2 * 4.0 {
                    let k = (-d2 / r2).exp();
                    let id = self.ix(i, j);
                    self.u[id] += fx * k;
                    self.v[id] += fy * k;
                    for (c, amount) in [color.0, color.1, color.2].iter().enumerate() {
                        self.dye[c][id] = (self.dye[c][id] + *amount as f32 / 255.0 * k * 0.22).min(1.0);
                    }
                }
            }
        }
    }
}

impl Scene for Fluid {
    fn resize(&mut self, w: usize, h: usize, _cx: &mut Ctx) {
        self.w = w;
        self.h = h;
        self.k = block(w, h * 2).max(2);
        self.gw = w.div_ceil(self.k).max(4);
        self.gh = (h * 2).div_ceil(self.k).max(4);
        self.reset();
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let t = cx.t as f32;
        // Encres saturées : les tons pastel mélangés tourneraient au gris.
        let vivid = |c: Rgb| -> Rgb {
            let g = (c.0 as f32 + c.1 as f32 + c.2 as f32) / 3.0;
            let p = |v: u8| (g + (v as f32 - g) * 2.2).clamp(0.0, 255.0) as u8;
            (p(c.0), p(c.1), p(c.2))
        };
        let tones = [c.accent, c.cyan, c.pink, c.yellow, c.blue, c.green].map(vivid);
        let (gw, gh) = (self.gw as f32, self.gh as f32);
        if self.auto {
            for n in 0..3 {
                let a = t * 0.013 + n as f32 * std::f32::consts::TAU / 3.0;
                let (x, y) = (gw / 2.0 + a.cos() * gw * 0.3, gh / 2.0 + a.sin() * gh * 0.3);
                // Les jets visent un peu à côté du centre : ça tourbillonne.
                let aim = a + std::f32::consts::PI + 0.6 + (t * 0.05 + n as f32 * 2.0).sin() * 0.7;
                let col = tones[(n + (cx.t / 300) as usize) % tones.len()];
                self.splat(x, y, aim.cos() * 0.9, aim.sin() * 0.9, col, (gw.min(gh) * 0.04).max(1.0));
            }
        }
        match (cx.click, self.last_mouse) {
            (Some((mx, my)), Some((lx, ly))) => {
                let k = self.k as f32;
                let (fx, fy) = ((mx - lx) as f32 / k * 1.5, ((my - ly) * 2) as f32 / k * 1.5);
                let col = tones[(cx.t / 60) as usize % tones.len()];
                self.splat(mx as f32 / k + 1.0, (my * 2) as f32 / k + 1.0, fx, fy, col, (gw.min(gh) * 0.05).max(1.0));
                self.last_mouse = Some((mx, my));
            }
            (Some(p), None) => self.last_mouse = Some(p),
            (None, _) => self.last_mouse = None,
        }
        self.vorticity(0.35);
        self.project();
        let (u, v) = (self.advect(&self.u, 1), self.advect(&self.v, 2));
        (self.u, self.v) = (u, v);
        self.project();
        for ch in 0..3 {
            let mut d = self.advect(&self.dye[ch], 0);
            d.iter_mut().for_each(|x| *x *= 0.988);
            self.dye[ch] = d;
        }
        // Rendu lissé : chaque pixel lit la grille par interpolation.
        let k = self.k as f32;
        let bg = (c.bg.0 as f32, c.bg.1 as f32, c.bg.2 as f32);
        for py in 0..self.h * 2 {
            for x in 0..self.w {
                let (gx, gy) = (x as f32 / k + 1.0, py as f32 / k + 1.0);
                let (r, g, b) = (self.sample(&self.dye[0], gx, gy), self.sample(&self.dye[1], gx, gy), self.sample(&self.dye[2], gx, gy));
                let px = |base: f32, d: f32| (base + d * 255.0).clamp(0.0, 255.0) as u8;
                cv.pixel(x as i32, py as i32, (px(bg.0, r), px(bg.1, g), px(bg.2, b)));
            }
        }
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Char('a') => {
                self.auto = !self.auto;
                cx.say(if self.auto { "jets" } else { "calme" });
            }
            Key::Char('r') => self.reset(),
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        40
    }

    fn wants_mouse(&self) -> bool {
        true
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("glisser", "remuer l'eau"), ("a", "jets automatiques"), ("r", "vider")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aefluid", USAGE);
    let calm = a.flag(&["--calme", "--calm"]);
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aefluid", speed, Fluid::new(calm))
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_cli::scene::Colors;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(|| Fluid::new(false));
    }

    #[test]
    fn projection_removes_divergence() {
        let mut cx = Ctx::new(Colors::fallback(), 3);
        let mut f = Fluid::new(true);
        f.resize(40, 20, &mut cx);
        f.splat(10.0, 10.0, 2.0, 0.0, (255, 0, 0), 3.0);
        let div = |f: &Fluid| -> f32 {
            let mut s = 0.0;
            for j in 2..f.gh {
                for i in 2..f.gw {
                    let id = f.ix(i, j);
                    s += (f.u[id + 1] - f.u[id - 1] + f.v[f.ix(i, j + 1)] - f.v[f.ix(i, j - 1)]).abs();
                }
            }
            s
        };
        let before = div(&f);
        f.project();
        assert!(div(&f) < before * 0.5);
    }
}
