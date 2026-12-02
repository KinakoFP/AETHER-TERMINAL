//! `aeflow` : des centaines de particules suivent un courant invisible et
//! peignent peu à peu un tableau. Le courant change lentement de forme.
//!
//! ```text
//! aeflow              le tableau s'efface doucement
//! aeflow --toile      rien ne s'efface : la toile se remplit
//! ```
//!
//! Touches : r nouvelle toile, c couleurs, f effacement, Espace pause,
//! q quitter.

use aether_cli::scene::{self, noise2, Args, Canvas, Colors, Ctx, Key, Rgb, Scene};
use std::process::ExitCode;

const USAGE: &str = "usage : aeflow [--toile] [--speed 1-5]";

struct Particle {
    x: f32,
    y: f32,
    age: u32,
    tone: usize,
}

struct Flow {
    w: usize,
    ph: usize,
    paint: Vec<[f32; 3]>,
    parts: Vec<Particle>,
    seed: u32,
    palette: usize,
    fade: bool,
}

impl Flow {
    fn new(canvas: bool) -> Self {
        Flow { w: 0, ph: 0, paint: Vec::new(), parts: Vec::new(), seed: 1, palette: 0, fade: !canvas }
    }

    fn tones(&self, c: &Colors) -> Vec<Rgb> {
        match self.palette {
            1 => vec![c.blue, c.cyan, c.white],
            2 => vec![c.red, c.orange, c.yellow],
            _ => vec![c.accent, c.pink, c.cyan, c.yellow, c.blue],
        }
    }

    fn spawn(&self, cx: &mut Ctx) -> Particle {
        let (x, y) = (cx.rng.range(0.0, self.w as f32), cx.rng.range(0.0, self.ph as f32));
        // La couleur dépend de l'endroit où naît la particule : des zones de teinte.
        let tone = ((x / self.w.max(1) as f32 * 1.3 + y / self.ph.max(1) as f32 * 0.7) * 2.5) as usize;
        Particle { x, y, age: cx.rng.below(200) as u32, tone }
    }

    fn fresh(&mut self, cx: &mut Ctx) {
        self.seed = cx.rng.next_u64() as u32;
        self.paint = vec![[0.0; 3]; self.w * self.ph];
        let n = (self.w * self.ph / 12).clamp(200, 3000);
        self.parts = (0..n).map(|_| self.spawn(cx)).collect();
    }
}

impl Scene for Flow {
    fn resize(&mut self, w: usize, h: usize, cx: &mut Ctx) {
        self.w = w;
        self.ph = h * 2;
        self.fresh(cx);
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let t = cx.t as f32 * 0.0015;
        let tones = self.tones(&c);
        // Quelques grands courants par écran, quelle que soit sa taille.
        let scale = 2.5 / (self.w.min(self.ph) as f32).max(8.0);
        if self.fade {
            self.paint.iter_mut().for_each(|p| p.iter_mut().for_each(|v| *v *= 0.985));
        }
        for i in 0..self.parts.len() {
            let p = &self.parts[i];
            // Angle du courant : du bruit qui glisse lentement dans le temps.
            let a = noise2(p.x * scale + t, p.y * scale - t * 0.7, self.seed) * std::f32::consts::TAU * 2.0;
            let (nx, ny) = (p.x + a.cos() * 0.6, p.y + a.sin() * 0.6);
            let age = p.age + 1;
            if nx < 0.0 || ny < 0.0 || nx >= self.w as f32 || ny >= self.ph as f32 || age > 400 {
                self.parts[i] = self.spawn(cx);
                self.parts[i].age = 0;
                continue;
            }
            let col = tones[self.parts[i].tone % tones.len()];
            let id = ny as usize * self.w + nx as usize;
            let k = 0.018;
            let px = &mut self.paint[id];
            px[0] = (px[0] + col.0 as f32 / 255.0 * k).min(2.0);
            px[1] = (px[1] + col.1 as f32 / 255.0 * k).min(2.0);
            px[2] = (px[2] + col.2 as f32 / 255.0 * k).min(2.0);
            let p = &mut self.parts[i];
            (p.x, p.y, p.age) = (nx, ny, age);
        }
        let bg = c.bg;
        for py in 0..self.ph {
            for x in 0..self.w {
                let [r, g, b] = self.paint[py * self.w + x];
                if r + g + b < 0.01 {
                    continue;
                }
                let ch = |base: u8, v: f32| (base as f32 + (255.0 - base as f32) * (1.0 - (-v * 2.5).exp())).min(255.0) as u8;
                cv.pixel(x as i32, py as i32, (ch(bg.0, r), ch(bg.1, g), ch(bg.2, b)));
            }
        }
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Char('r') => self.fresh(cx),
            Key::Char('c') => self.palette = (self.palette + 1) % 3,
            Key::Char('f') => {
                self.fade = !self.fade;
                cx.say(if self.fade { "s'efface" } else { "toile" });
            }
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        40
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("r", "nouvelle toile"), ("c", "couleurs"), ("f", "effacement")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aeflow", USAGE);
    let canvas = a.flag(&["--toile", "--canvas"]);
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aeflow", speed, Flow::new(canvas))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(|| Flow::new(false));
        scene::smoke(|| Flow::new(true));
    }
}
