//! `aeforest` : une forêt en parallaxe. Les plans lointains défilent
//! lentement dans la brume, les sapins du premier plan passent vite ; la nuit,
//! des lucioles.
//!
//! ```text
//! aeforest            de jour
//! aeforest --nuit     étoiles et lucioles
//! ```
//!
//! Touches : ← → sens et vitesse de la marche, n jour / nuit, b brume,
//! Espace pause, q quitter.

use aether_cli::scene::{self, fbm, mix, Args, Canvas, Ctx, Key, Rgb, Scene};
use std::process::ExitCode;

const USAGE: &str = "usage : aeforest [--nuit] [--speed 1-5]";

/// Plans du plus lointain au plus proche : vitesse relative, hauteur de base
/// (part de l'écran), amplitude du relief, sapins ou collines.
const LAYERS: [(f32, f32, f32, bool); 5] = [
    (0.08, 0.42, 0.22, false),
    (0.18, 0.52, 0.16, false),
    (0.35, 0.60, 0.10, true),
    (0.65, 0.70, 0.08, true),
    (1.10, 0.82, 0.06, true),
];

struct Forest {
    w: usize,
    h: usize,
    night: bool,
    fog: bool,
    pos: f32,
    walk: f32,
    flies: Vec<(f32, f32, f32)>,
    stars: Vec<(i32, i32, f32)>,
}

fn hash(n: i64) -> f32 {
    let mut x = (n as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    x ^= x >> 29;
    x = x.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    ((x >> 40) & 0xFFFF) as f32 / 65_535.0
}

impl Forest {
    fn new(night: bool) -> Self {
        Forest { w: 0, h: 0, night, fog: true, pos: 0.0, walk: 1.0, flies: Vec::new(), stars: Vec::new() }
    }

    /// Hauteur (en pixels depuis le haut) du plan `i` à la colonne monde `wx`.
    fn ridge(&self, i: usize, wx: f32) -> f32 {
        let (_, base, amp, trees) = LAYERS[i];
        let ph = (self.h * 2) as f32;
        let hill = fbm(wx * 0.012 * (1.0 + i as f32 * 0.4), i as f32 * 9.7, 4, 11 + i as u32);
        let mut top = ph * base - (hill - 0.5) * ph * amp * 2.0;
        if trees {
            // Sapins : une dent de scie par arbre, hauteur et largeur variables.
            let spacing = 4.0 + i as f32 * 2.5;
            let cell = (wx / spacing).floor();
            let f = wx / spacing - cell;
            let tall = ph * (0.05 + 0.07 * i as f32) * (0.5 + hash(cell as i64 * 7 + i as i64));
            let d = (f - 0.5).abs() * 2.0;
            if hash(cell as i64 * 13 + i as i64 * 3) > 0.25 {
                top -= tall * (1.0 - d).max(0.0).powf(0.9);
            }
        }
        top
    }
}

impl Scene for Forest {
    fn resize(&mut self, w: usize, h: usize, cx: &mut Ctx) {
        self.w = w;
        self.h = h;
        self.flies = (0..(w / 6).max(4)).map(|_| (cx.rng.range(0.0, w as f32), cx.rng.range(h as f32 * 1.2, h as f32 * 1.9), cx.rng.range(0.0, 6.3))).collect();
        self.stars = (0..(w * h / 40).max(6)).map(|_| (cx.rng.below(w) as i32, cx.rng.below(h * 2 / 3) as i32, cx.rng.range(0.0, 6.3))).collect();
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let t = cx.t as f32;
        self.pos += self.walk;
        let ph = self.h * 2;
        let (sky_top, sky_low): (Rgb, Rgb) = if self.night { (c.bg, mix(c.bg, c.blue, 0.25)) } else { (mix(c.bg, c.blue, 0.55), mix(c.blue, c.white, 0.55)) };
        let fog = if self.night { mix(c.bg, c.blue, 0.3) } else { mix(c.blue, c.white, 0.7) };
        let green = mix(c.green, c.bg, 0.25);
        // Couleur de chaque plan : plus il est loin, plus il se fond dans la brume.
        let layer_col = |i: usize| -> Rgb {
            let near = mix(green, c.bg, if self.night { 0.8 } else { 0.55 });
            let k = 1.0 - i as f32 / (LAYERS.len() - 1) as f32;
            mix(near, fog, k * if self.fog { 0.85 } else { 0.5 })
        };
        let tops: Vec<Vec<f32>> = (0..LAYERS.len()).map(|i| (0..self.w).map(|x| self.ridge(i, x as f32 + self.pos * LAYERS[i].0)).collect()).collect();
        for x in 0..self.w {
            for py in 0..ph {
                let fy = py as f32;
                let mut col = mix(sky_top, sky_low, fy / ph as f32);
                for (i, top) in tops.iter().enumerate() {
                    if fy >= top[x] {
                        col = layer_col(i);
                        // Brume au pied de chaque plan.
                        if self.fog && i < LAYERS.len() - 1 {
                            let depth = ((fy - top[x]) / (ph as f32 * 0.25)).min(1.0);
                            col = mix(col, fog, depth * 0.45 * (1.0 - i as f32 / LAYERS.len() as f32));
                        }
                    }
                }
                cv.pixel(x as i32, py as i32, col);
            }
        }
        if self.night {
            for &(x, y, k) in &self.stars {
                if (y * 2) as f32 + 1.0 < tops[0][x as usize] && (t * 0.05 + k * 5.0).sin() > -0.4 {
                    cv.set(x, y, if k > 5.0 { '+' } else { '.' }, c.fg);
                }
            }
            let (mx, my) = (self.w as f32 * 0.8, self.h as f32 * 0.18);
            cv.set(mx as i32, my as i32, '●', c.white);
            for f in &mut self.flies {
                f.0 += (t * 0.03 + f.2).sin() * 0.25 - self.walk * 0.6;
                f.1 += (t * 0.05 + f.2 * 2.0).cos() * 0.08;
                f.0 = f.0.rem_euclid(self.w as f32);
                f.1 = f.1.clamp(self.h as f32 * 0.55, self.h as f32 - 1.0);
                let glow = (t * 0.12 + f.2 * 3.0).sin();
                if glow > -0.2 {
                    cv.set(f.0 as i32, f.1 as i32, if glow > 0.6 { '•' } else { '·' }, mix(c.yellow, c.green, 0.3));
                }
            }
        } else {
            let (sx, sy) = (self.w as f32 * 0.78, self.h as f32 * 0.16);
            cv.pdisk(sx, sy * 2.0, (self.h as f32 * 0.12).max(1.5), mix(c.yellow, c.white, 0.5));
            // Quelques oiseaux au loin.
            for i in 0..3 {
                let bx = ((t * 0.15 + i as f32 * 23.0) % (self.w as f32 + 10.0)) - 5.0;
                let by = self.h as f32 * 0.15 + i as f32 * 1.3 + (t * 0.04 + i as f32).sin();
                cv.set(bx as i32, by as i32, if (cx.t / 8 + i) % 2 == 0 { 'v' } else { '-' }, c.fade(c.fg, 0.4));
            }
        }
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Left => self.walk = (self.walk - 0.5).max(-3.0),
            Key::Right => self.walk = (self.walk + 0.5).min(3.0),
            Key::Char('n') => self.night = !self.night,
            Key::Char('b') => {
                self.fog = !self.fog;
                cx.say(if self.fog { "brume" } else { "temps clair" });
            }
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        70
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("← →", "marche"), ("n", "jour / nuit"), ("b", "brume")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aeforest", USAGE);
    let night = a.flag(&["--nuit", "--night", "-n"]);
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aeforest", speed, Forest::new(night))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(|| Forest::new(false));
        scene::smoke(|| Forest::new(true));
    }

    #[test]
    fn near_layers_scroll_faster() {
        assert!(LAYERS.windows(2).all(|p| p[0].0 < p[1].0));
    }
}
