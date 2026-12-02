//! `aedonut` : le fameux donut 3D en caractères, et d'autres formes.
//!
//! ```text
//! aedonut                  le tore
//! aedonut --forme noeud    tore, cube, sphere, noeud
//! ```
//!
//! La lumière suit la souris. Touches : f forme, c couleur, ↑ ↓ ← →
//! rotation, Espace pause, q quitter.

use aether_cli::scene::{self, ramp, Args, Canvas, Ctx, Key, Rgb, Scene};
use std::process::ExitCode;

const USAGE: &str = "usage : aedonut [--forme tore|cube|sphere|noeud] [--speed 1-5]";
const SHAPES: [&[&str]; 4] = [&["tore", "donut", "torus"], &["cube"], &["sphere", "sphère"], &["noeud", "nœud", "knot"]];
const LUM: &[char] = &['.', ',', '-', '~', ':', ';', '=', '!', '*', '#', '$', '@'];

type V3 = [f32; 3];

fn norm(v: V3) -> V3 {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-6);
    [v[0] / l, v[1] / l, v[2] / l]
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// Points de la surface (position, normale), tous dans un rayon d'environ 3.
fn surface(shape: usize, nu: usize, nv: usize) -> Vec<(V3, V3)> {
    use std::f32::consts::TAU;
    let mut pts = Vec::with_capacity(nu * nv);
    match shape {
        1 => {
            let n = (nu / 3).max(12);
            let s = 1.7;
            for axis in 0..3 {
                for sign in [-1.0f32, 1.0] {
                    for i in 0..n {
                        for j in 0..n {
                            let a = (i as f32 / (n - 1) as f32 * 2.0 - 1.0) * s;
                            let b = (j as f32 / (n - 1) as f32 * 2.0 - 1.0) * s;
                            let mut p = [0.0; 3];
                            let mut nrm = [0.0; 3];
                            p[axis] = sign * s;
                            p[(axis + 1) % 3] = a;
                            p[(axis + 2) % 3] = b;
                            nrm[axis] = sign;
                            pts.push((p, nrm));
                        }
                    }
                }
            }
        }
        2 => {
            for i in 0..nu {
                for j in 0..nv {
                    let u = i as f32 / nu as f32 * TAU;
                    let v = (j as f32 / nv as f32 - 0.5) * std::f32::consts::PI;
                    let nrm = [v.cos() * u.cos(), v.cos() * u.sin(), v.sin()];
                    pts.push(([nrm[0] * 2.6, nrm[1] * 2.6, nrm[2] * 2.6], nrm));
                }
            }
        }
        3 => {
            let curve = |t: f32| [(t.sin() + 2.0 * (2.0 * t).sin()) * 0.8, (t.cos() - 2.0 * (2.0 * t).cos()) * 0.8, -(3.0 * t).sin() * 0.8];
            let n = nu * 2;
            for i in 0..n {
                let t = i as f32 / n as f32 * TAU;
                let c = curve(t);
                let c2 = curve(t + 0.001);
                let tan = norm([c2[0] - c[0], c2[1] - c[1], c2[2] - c[2]]);
                let up = if tan[2].abs() > 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 0.0, 1.0] };
                let nn = norm(cross(tan, up));
                let bb = cross(tan, nn);
                for j in 0..nv / 2 {
                    let s = j as f32 / (nv / 2) as f32 * TAU;
                    let nrm = [s.cos() * nn[0] + s.sin() * bb[0], s.cos() * nn[1] + s.sin() * bb[1], s.cos() * nn[2] + s.sin() * bb[2]];
                    pts.push(([c[0] + nrm[0] * 0.5, c[1] + nrm[1] * 0.5, c[2] + nrm[2] * 0.5], nrm));
                }
            }
        }
        _ => {
            for i in 0..nu {
                for j in 0..nv {
                    let u = i as f32 / nu as f32 * TAU;
                    let v = j as f32 / nv as f32 * TAU;
                    let ring = 2.0 + v.cos();
                    pts.push(([ring * u.cos(), ring * u.sin(), v.sin()], [v.cos() * u.cos(), v.cos() * u.sin(), v.sin()]));
                }
            }
        }
    }
    pts
}

struct Donut {
    w: usize,
    h: usize,
    shape: usize,
    pts: Vec<(V3, V3)>,
    scale: f32,
    a: f32,
    b: f32,
    da: f32,
    db: f32,
    palette: usize,
    zbuf: Vec<f32>,
}

const K2: f32 = 7.0;

impl Donut {
    fn new(shape: usize) -> Self {
        Donut { w: 0, h: 0, shape, pts: Vec::new(), scale: 1.0, a: 0.0, b: 0.0, da: 0.07, db: 0.035, palette: 0, zbuf: Vec::new() }
    }

    fn rebuild(&mut self) {
        self.scale = (self.h as f32 * 0.46).min(self.w as f32 * 0.23) * K2 / 3.2;
        let nu = ((self.scale * 7.0) as usize).clamp(60, 520);
        let nv = ((self.scale * 2.6) as usize).clamp(24, 200);
        self.pts = surface(self.shape, nu, nv);
    }

    fn stops(&self, cx: &Ctx) -> Vec<Rgb> {
        let c = cx.colors;
        match self.palette {
            1 => vec![c.dim, c.blue, c.cyan, c.white],
            2 => vec![c.dim, c.red, c.orange, c.yellow],
            3 => vec![c.dim, c.green, c.cyan, c.white],
            _ => vec![c.dim, c.accent, c.pink, c.white],
        }
    }
}

impl Scene for Donut {
    fn resize(&mut self, w: usize, h: usize, _cx: &mut Ctx) {
        self.w = w;
        self.h = h;
        self.zbuf = vec![0.0; w * h];
        self.rebuild();
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        self.a += self.da;
        self.b += self.db;
        let (sa, ca, sb, cb) = (self.a.sin(), self.a.cos(), self.b.sin(), self.b.cos());
        // La lumière vient de la souris (en haut à gauche sinon).
        let light = match cx.mouse {
            Some((mx, my)) => norm([(mx as f32 / self.w as f32 - 0.5) * 2.0, -(my as f32 / self.h as f32 - 0.5) * 2.0, -1.0]),
            None => norm([-0.5, 0.7, -1.0]),
        };
        let stops = self.stops(cx);
        self.zbuf.iter_mut().for_each(|z| *z = 0.0);
        let (hw, hh) = (self.w as f32 / 2.0, self.h as f32 / 2.0);
        let rot = |v: V3| {
            // Rotation autour de x (a) puis de z (b).
            let y1 = v[1] * ca - v[2] * sa;
            let z1 = v[1] * sa + v[2] * ca;
            [v[0] * cb - y1 * sb, v[0] * sb + y1 * cb, z1]
        };
        for &(p, n) in &self.pts {
            let p = rot(p);
            let n = rot(n);
            let ooz = 1.0 / (p[2] + K2);
            let x = (hw + self.scale * 2.0 * p[0] * ooz) as i32;
            let y = (hh - self.scale * p[1] * ooz) as i32;
            if !cv.inside(x, y) {
                continue;
            }
            let i = y as usize * self.w + x as usize;
            if ooz <= self.zbuf[i] {
                continue;
            }
            self.zbuf[i] = ooz;
            let l = n[0] * light[0] + n[1] * light[1] + n[2] * light[2];
            if l > 0.0 {
                let k = l.min(0.999);
                cv.set(x, y, LUM[(k * LUM.len() as f32) as usize], ramp(&stops, k));
            } else {
                cv.set(x, y, '.', cx.colors.dim);
            }
        }
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Char('f') => {
                self.shape = (self.shape + 1) % SHAPES.len();
                self.rebuild();
                cx.say(SHAPES[self.shape][0]);
            }
            Key::Char('c') => self.palette = (self.palette + 1) % 4,
            Key::Up => self.da += 0.02,
            Key::Down => self.da -= 0.02,
            Key::Right => self.db += 0.02,
            Key::Left => self.db -= 0.02,
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        50
    }

    fn wants_mouse(&self) -> bool {
        true
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("f", "forme suivante"), ("c", "couleur"), ("flèches", "rotation"), ("souris", "la lumière suit")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aedonut", USAGE);
    let shape = a.choice(&["--forme", "--shape", "-f"], &SHAPES).unwrap_or(0);
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aedonut", speed, Donut::new(shape))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        for s in 0..SHAPES.len() {
            scene::smoke(|| Donut::new(s));
        }
    }

    #[test]
    fn normals_are_unit_and_shapes_fit() {
        for s in 0..SHAPES.len() {
            let pts = surface(s, 60, 24);
            assert!(!pts.is_empty());
            for (p, n) in pts {
                let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
                assert!((l - 1.0).abs() < 0.01, "normale {l}");
                assert!(p.iter().all(|c| c.abs() < 3.6));
            }
        }
    }
}
