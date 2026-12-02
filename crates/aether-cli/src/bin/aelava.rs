//! `aelava` : une lampe à lave, des bulles qui montent, fusionnent et se
//! séparent, très lentement.
//!
//! ```text
//! aelava               5 bulles
//! aelava --bulles 8    de 2 à 12
//! ```
//!
//! Touches : ↑ ↓ bulles, c couleur, Espace pause, q quitter.

use aether_cli::scene::{self, Args, Canvas, Ctx, Key, Rgb, Scene};
use std::process::ExitCode;

const USAGE: &str = "usage : aelava [--bulles 2-12] [--speed 1-5]";

struct Blob {
    fx: f32,
    fy: f32,
    px: f32,
    py: f32,
    ax: f32,
    r: f32,
}

struct Lava {
    w: usize,
    h: usize,
    blobs: Vec<Blob>,
    count: usize,
    palette: usize,
}

impl Lava {
    fn new(count: usize) -> Self {
        Lava { w: 0, h: 0, blobs: Vec::new(), count, palette: 0 }
    }

    fn blob(&self, cx: &mut Ctx) -> Blob {
        Blob {
            fx: cx.rng.range(0.006, 0.014),
            fy: cx.rng.range(0.004, 0.011),
            px: cx.rng.range(0.0, 6.3),
            py: cx.rng.range(0.0, 6.3),
            ax: cx.rng.range(0.15, 0.4),
            r: cx.rng.range(0.6, 1.0),
        }
    }

    fn rebuild(&mut self, cx: &mut Ctx) {
        self.blobs = (0..self.count).map(|_| self.blob(cx)).collect();
    }
}

impl Scene for Lava {
    fn resize(&mut self, w: usize, h: usize, cx: &mut Ctx) {
        self.w = w;
        self.h = h;
        if self.blobs.len() != self.count {
            self.rebuild(cx);
        }
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let t = cx.t as f32;
        let (w, h) = (self.w as f32, self.h as f32);
        // Rayon des bulles proportionnel à la hauteur (en lignes).
        let unit = (h / 6.0).clamp(2.0, 12.0);
        let pos: Vec<(f32, f32, f32)> = self
            .blobs
            .iter()
            .map(|b| (w / 2.0 + (t * b.fx + b.px).sin() * w * b.ax, h / 2.0 + (t * b.fy + b.py).sin() * (h / 2.0 - unit * 0.5), b.r * unit))
            .collect();
        let stops: [Rgb; 4] = match self.palette {
            1 => [c.fade(c.blue, 0.35), c.blue, c.cyan, c.white],
            2 => [c.fade(c.green, 0.35), c.green, c.yellow, c.white],
            3 => [c.fade(c.accent, 0.35), c.accent, c.pink, c.white],
            _ => [c.fade(c.red, 0.35), c.red, c.orange, c.yellow],
        };
        for y in 0..self.h {
            for x in 0..self.w {
                let mut v = 0.0;
                for &(bx, by, r) in &pos {
                    let dx = (x as f32 - bx) / 2.0;
                    let dy = y as f32 - by;
                    v += r * r / (dx * dx + dy * dy + 0.01);
                }
                let (ch, col) = if v > 2.2 {
                    ('█', stops[3])
                } else if v > 1.4 {
                    ('█', stops[2])
                } else if v > 1.0 {
                    ('▓', stops[1])
                } else if v > 0.8 {
                    ('▒', stops[0])
                } else if v > 0.62 {
                    ('░', c.fade(stops[0], 0.7))
                } else {
                    continue;
                };
                cv.set(x as i32, y as i32, ch, col);
            }
        }
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Up => self.count = (self.count + 1).min(12),
            Key::Down => self.count = (self.count - 1).max(2),
            Key::Char('c') => {
                self.palette = (self.palette + 1) % 4;
                return true;
            }
            _ => return false,
        }
        self.rebuild(cx);
        cx.say(format!("{} bulles", self.count));
        true
    }

    fn frame_ms(&self) -> u64 {
        70
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("↑ ↓", "bulles"), ("c", "couleur")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aelava", USAGE);
    let count = a.number(&["--bulles", "--blobs", "-b"], 2, 12, 5) as usize;
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aelava", speed, Lava::new(count))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(|| Lava::new(5));
    }
}
