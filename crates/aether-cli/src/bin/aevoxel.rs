//! `aevoxel` : survol d'un paysage en voxels, à l'ancienne : collines, lacs,
//! neige sur les sommets, brume au loin. Le relief se répète à l'infini.
//!
//! ```text
//! aevoxel             vol automatique
//! aevoxel --manuel    tu pilotes
//! ```
//!
//! Touches : ← → tourner, ↑ ↓ altitude, m pilote auto / manuel,
//! Espace pause, q quitter.

use aether_cli::scene::{self, block, mix, Args, Canvas, Colors, Ctx, Key, Rgb, Scene};
use std::process::ExitCode;

const USAGE: &str = "usage : aevoxel [--manuel] [--speed 1-5]";
const SIZE: usize = 256;

/// Bruit de valeur qui se répète tous les `period` (carte sans couture).
fn tile_noise(x: f32, y: f32, period: i32, seed: u32) -> f32 {
    let h = |x: i32, y: i32| {
        let (x, y) = (x.rem_euclid(period), y.rem_euclid(period));
        let mut n = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263) ^ seed.wrapping_mul(2_246_822_519);
        n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
        ((n ^ (n >> 16)) & 0xFFFF) as f32 / 65_535.0
    };
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let (ux, uy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let (xi, yi) = (x0 as i32, y0 as i32);
    let a = h(xi, yi) + (h(xi + 1, yi) - h(xi, yi)) * ux;
    let b = h(xi, yi + 1) + (h(xi + 1, yi + 1) - h(xi, yi + 1)) * ux;
    a + (b - a) * uy
}

struct Voxel {
    w: usize,
    h: usize,
    height: Vec<f32>,
    shade: Vec<f32>,
    x: f32,
    y: f32,
    angle: f32,
    alt: f32,
    auto: bool,
    turn: f32,
}

impl Voxel {
    fn new(manual: bool) -> Self {
        let mut height = vec![0.0; SIZE * SIZE];
        for y in 0..SIZE {
            for x in 0..SIZE {
                let mut v = 0.0;
                let mut amp = 1.0;
                let mut norm = 0.0;
                for o in 0..5 {
                    let cells = 4 << o;
                    let f = cells as f32 / SIZE as f32;
                    v += tile_noise(x as f32 * f, y as f32 * f, cells, 7 + o as u32) * amp;
                    norm += amp;
                    amp *= 0.5;
                }
                height[y * SIZE + x] = v / norm;
            }
        }
        // Remis entre 0 et 1, puis vallées plates et sommets pointus.
        let (lo, hi) = height.iter().fold((f32::MAX, f32::MIN), |(a, b), &v| (a.min(v), b.max(v)));
        for v in &mut height {
            let n = (*v - lo) / (hi - lo).max(1e-6);
            *v = (n - 0.3).max(0.0).powf(1.5) * 220.0;
        }
        // Ombrage selon la pente (lumière venant de l'ouest).
        let shade = (0..SIZE * SIZE)
            .map(|i| {
                let (x, y) = (i % SIZE, i / SIZE);
                let left = height[y * SIZE + (x + SIZE - 1) % SIZE];
                let up = height[((y + SIZE - 1) % SIZE) * SIZE + x];
                (1.0 + (height[i] - left) * 0.05 + (height[i] - up) * 0.02).clamp(0.55, 1.35)
            })
            .collect();
        Voxel { w: 0, h: 0, height, shade, x: 0.0, y: 0.0, angle: 0.0, alt: 120.0, auto: !manual, turn: 0.0 }
    }

    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        let (xi, yi) = ((x as i32).rem_euclid(SIZE as i32) as usize, (y as i32).rem_euclid(SIZE as i32) as usize);
        let i = yi * SIZE + xi;
        (self.height[i], self.shade[i])
    }

    fn ground(&self, hgt: f32, c: &Colors) -> Rgb {
        if hgt < 1.0 {
            mix(c.blue, c.cyan, 0.2)
        } else if hgt < 6.0 {
            mix(c.yellow, c.orange, 0.3)
        } else if hgt < 85.0 {
            mix(c.green, c.bg, 0.1 + hgt / 300.0)
        } else if hgt < 135.0 {
            mix(c.muted, c.orange, 0.15)
        } else {
            c.white
        }
    }
}

impl Scene for Voxel {
    fn resize(&mut self, w: usize, h: usize, _cx: &mut Ctx) {
        self.w = w;
        self.h = h;
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let t = cx.t as f32;
        if self.auto {
            self.turn = (t * 0.011).sin() * 0.012 + (t * 0.0037).sin() * 0.008;
        }
        self.angle += self.turn;
        if !self.auto {
            self.turn *= 0.9;
        }
        self.x += self.angle.cos() * 0.9;
        self.y += self.angle.sin() * 0.9;
        // L'altitude suit le relief devant l'appareil.
        if self.auto {
            let ahead = (0..6).map(|k| self.at(self.x + self.angle.cos() * k as f32 * 8.0, self.y + self.angle.sin() * k as f32 * 8.0).0).fold(0.0, f32::max);
            self.alt += (ahead + 28.0 - self.alt) * 0.04;
        }
        let ph = self.h * 2;
        let k = block(self.w, ph);
        let horizon = ph as f32 * 0.3;
        let sky_top = mix(c.bg, c.blue, 0.35);
        let sky_low = mix(c.blue, c.white, 0.55);
        let fog = sky_low;
        let scale = ph as f32 * 2.4;
        let far = 220.0;
        let cols = self.w.div_ceil(k);
        for col in 0..cols {
            let sx = (col * k) as f32 / self.w as f32 - 0.5;
            let ang = self.angle + sx * 1.1;
            let (dx, dy) = (ang.cos(), ang.sin());
            let mut ybuf = ph as f32;
            let mut z = 1.0;
            while z < far && ybuf > 0.0 {
                let (hgt, sh) = self.at(self.x + dx * z, self.y + dy * z);
                let top = ((self.alt - hgt) / z * scale * 0.5 + horizon).max(0.0);
                if top < ybuf {
                    let fogk = (z / far).powf(2.2) * 0.9;
                    let col_rgb = mix(self.ground(hgt, &c), c.bg, (1.0 - sh).max(0.0));
                    let col_rgb = mix(scene::mix(col_rgb, c.white, (sh - 1.0).max(0.0) * 0.6), fog, fogk);
                    for py in top as usize..ybuf as usize {
                        for dxp in 0..k {
                            cv.pixel((col * k + dxp) as i32, py as i32, col_rgb);
                        }
                    }
                    ybuf = top;
                }
                z += 0.6 + z * 0.012;
            }
            for py in 0..ybuf as usize {
                let sky = mix(sky_top, sky_low, py as f32 / horizon.max(1.0));
                for dxp in 0..k {
                    cv.pixel((col * k + dxp) as i32, py as i32, sky);
                }
            }
        }
        if !self.auto {
            cv.text(1, self.h as i32 - 1, &format!("altitude {:.0}", self.alt), c.fg);
        }
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Left => self.turn = -0.03,
            Key::Right => self.turn = 0.03,
            Key::Up => self.alt = (self.alt + 8.0).min(400.0),
            Key::Down => self.alt = (self.alt - 8.0).max(10.0),
            Key::Char('m') => {
                self.auto = !self.auto;
                cx.say(if self.auto { "pilote automatique" } else { "pilotage manuel" });
            }
            _ => return false,
        }
        if matches!(k, Key::Left | Key::Right | Key::Up | Key::Down) && self.auto {
            self.auto = false;
            cx.say("pilotage manuel");
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        50
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("← →", "tourner"), ("↑ ↓", "altitude"), ("m", "pilote auto / manuel")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aevoxel", USAGE);
    let manual = a.flag(&["--manuel", "--manual", "-m"]);
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aevoxel", speed, Voxel::new(manual))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(|| Voxel::new(false));
    }

    #[test]
    fn the_map_wraps_without_seams() {
        let v = Voxel::new(true);
        assert_eq!(v.at(-1.0, 5.0), v.at(SIZE as f32 - 1.0, 5.0));
        assert!((tile_noise(0.3, 0.7, 8, 1) - tile_noise(8.3, 0.7, 8, 1)).abs() < 1e-6);
        assert!(v.height.iter().any(|&h| h > 60.0) && v.height.iter().any(|&h| h < 1.0));
    }
}
