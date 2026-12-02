//! `aesand` : un sablier. Chaque grain tombe, roule et s'empile ; quand le
//! haut est vide, le sablier se retourne tout seul.
//!
//! ```text
//! aesand               le sable coule à son rythme
//! aesand --minutes 5   un vrai minuteur : vide en 5 minutes
//! ```
//!
//! Touches : r retourner, Espace pause, q quitter.

use aether_cli::scene::{self, mix, Args, Canvas, Ctx, Key, Scene};
use std::process::ExitCode;
use std::time::Instant;

const USAGE: &str = "usage : aesand [--minutes 1-120] [--speed 1-5]";

struct Sand {
    w: usize,
    ph: usize,
    /// 0 vide, sinon une teinte de grain (1 à 4).
    grains: Vec<u8>,
    inside: Vec<bool>,
    wall: Vec<bool>,
    mid: usize,
    minutes: Option<u32>,
    /// Grains autorisés à passer le goulot (minuteur).
    credit: f32,
    total: usize,
    still: u32,
    started: Instant,
    flips: u32,
}

impl Sand {
    fn new(minutes: Option<u32>) -> Self {
        Sand { w: 0, ph: 0, grains: Vec::new(), inside: Vec::new(), wall: Vec::new(), mid: 0, minutes, credit: 0.0, total: 0, still: 0, started: Instant::now(), flips: 0 }
    }

    fn idx(&self, x: usize, y: usize) -> usize {
        y * self.w + x
    }

    fn free(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.ph && {
            let i = self.idx(x as usize, y as usize);
            self.inside[i] && self.grains[i] == 0
        }
    }

    fn shape(&mut self, cx: &mut Ctx) {
        let (w, ph) = (self.w, self.ph);
        self.grains = vec![0; w * ph];
        self.inside = vec![false; w * ph];
        self.wall = vec![false; w * ph];
        let top = 2usize;
        let height = ph.saturating_sub(4).max(4);
        self.mid = top + height / 2;
        let half = height as f32 / 2.0;
        let wmax = (w as f32 * 0.22).min(height as f32 * 0.45).max(3.0);
        let center = w as f32 / 2.0;
        for y in top..(top + height).min(ph) {
            // Distance au goulot, symétrique en haut et en bas.
            let d = ((y as f32 + 0.5 - (top as f32 + half)).abs() / half).min(1.0);
            let hw = 0.7 + (wmax - 0.7) * d.powf(0.75).min(1.0) * if d > 0.92 { 1.0 - (d - 0.92) * 3.0 } else { 1.0 };
            for x in 0..w {
                let dx = (x as f32 + 0.5 - center).abs();
                let i = y * w + x;
                if dx <= hw {
                    self.inside[i] = true;
                } else if dx <= hw + 1.0 {
                    self.wall[i] = true;
                }
            }
        }
        // Remplit le haut (sous le bord) aux deux tiers.
        self.total = 0;
        let fill_from = top + (height as f32 * 0.12) as usize;
        for y in fill_from..self.mid.saturating_sub(1) {
            for x in 0..w {
                let i = y * w + x;
                if self.inside[i] {
                    self.grains[i] = 1 + cx.rng.below(4) as u8;
                    self.total += 1;
                }
            }
        }
        self.started = Instant::now();
    }

    /// Fait tomber chaque grain d'un pixel ; renvoie le nombre de grains qui ont bougé.
    fn step(&mut self, cx: &mut Ctx, limit: bool) -> usize {
        let mut moved = 0;
        let flip = cx.rng.chance(0.5);
        for y in (0..self.ph.saturating_sub(1)).rev() {
            for k in 0..self.w {
                let x = if flip { k } else { self.w - 1 - k };
                let i = self.idx(x, y);
                let g = self.grains[i];
                if g == 0 {
                    continue;
                }
                // Le goulot : au minuteur, un grain ne passe que s'il a du crédit.
                let crossing = y + 1 == self.mid;
                if crossing && limit && self.credit < 1.0 {
                    continue;
                }
                let (xi, yi) = (x as i32, y as i32);
                let side = if cx.rng.chance(0.5) { 1 } else { -1 };
                let to = if self.free(xi, yi + 1) {
                    Some((xi, yi + 1))
                } else if self.free(xi + side, yi + 1) {
                    Some((xi + side, yi + 1))
                } else if self.free(xi - side, yi + 1) {
                    Some((xi - side, yi + 1))
                } else {
                    None
                };
                if let Some((nx, ny)) = to {
                    self.grains[i] = 0;
                    let j = self.idx(nx as usize, ny as usize);
                    self.grains[j] = g;
                    moved += 1;
                    if crossing && limit {
                        self.credit -= 1.0;
                    }
                }
            }
        }
        moved
    }

    fn flip(&mut self) {
        let (w, ph) = (self.w, self.ph);
        let top = 2;
        let bottom = top + ph.saturating_sub(4).max(4) - 1;
        let mut out = vec![0u8; w * ph];
        for y in top..=bottom.min(ph - 1) {
            let my = bottom + top - y;
            for x in 0..w {
                if my < ph && self.inside[y * w + x] && self.inside[my * w + x] {
                    out[my * w + x] = self.grains[y * w + x];
                }
            }
        }
        self.grains = out;
        self.started = Instant::now();
        self.flips += 1;
        self.still = 0;
    }

    fn above(&self) -> usize {
        self.grains[..self.mid * self.w].iter().filter(|&&g| g > 0).count()
    }
}

impl Scene for Sand {
    fn resize(&mut self, w: usize, h: usize, cx: &mut Ctx) {
        self.w = w;
        self.ph = h * 2;
        self.shape(cx);
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        if let Some(m) = self.minutes {
            // Débit réglé pour vider le haut en `m` minutes.
            let frames = m as f32 * 60_000.0 / self.frame_ms() as f32;
            self.credit = (self.credit + self.total as f32 / frames).min(3.0);
        }
        let mut moved = 0;
        for _ in 0..2 {
            moved += self.step(cx, self.minutes.is_some());
        }
        if moved == 0 && self.above() == 0 {
            self.still += 1;
            if self.still > 40 {
                self.flip();
                cx.say("retourné");
            }
        } else {
            self.still = 0;
        }
        let tints = [c.yellow, mix(c.yellow, c.orange, 0.5), c.orange, mix(c.yellow, c.white, 0.4)];
        let glass = mix(c.cyan, c.bg, 0.45);
        for y in 0..self.ph {
            for x in 0..self.w {
                let i = self.idx(x, y);
                if self.grains[i] > 0 {
                    cv.pixel(x as i32, y as i32, tints[(self.grains[i] - 1) as usize % 4]);
                } else if self.wall[i] {
                    cv.pixel(x as i32, y as i32, glass);
                }
            }
        }
        // Les montants en bois.
        let wood = mix(c.orange, c.bg, 0.4);
        let span = ((self.w as f32 * 0.22).min(self.ph as f32 * 0.45) * 2.0 + 6.0) as i32;
        let x0 = self.w as i32 / 2 - span / 2;
        let bottom_row = (self.ph as i32 - 2) / 2;
        for x in x0..x0 + span {
            cv.set(x, 0, '▄', wood);
            cv.set(x, bottom_row, '▀', wood);
        }
        if let Some(m) = self.minutes {
            let left = (m as u64 * 60).saturating_sub(self.started.elapsed().as_secs());
            let txt = if self.above() == 0 { "terminé".to_string() } else { format!("{:02}:{:02}", left / 60, left % 60) };
            cv.text(1, cv.h as i32 - 1, &txt, c.fg);
        }
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Char('r') => {
                self.flip();
                cx.say("retourné");
            }
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        40
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("r", "retourner")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aesand", USAGE);
    let minutes = a.value(&["--minutes", "-m"]).map(|v| v.parse::<u32>().ok().filter(|m| (1..=120).contains(m)));
    let speed = a.speed();
    if let Some(None) = minutes {
        eprintln!("aesand : --minutes : un nombre de 1 à 120");
        return ExitCode::from(2);
    }
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aesand", speed, Sand::new(minutes.flatten()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_cli::scene::Colors;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(|| Sand::new(None));
        scene::smoke(|| Sand::new(Some(1)));
    }

    #[test]
    fn sand_is_conserved_and_falls_through() {
        let mut cx = Ctx::new(Colors::fallback(), 3);
        let mut s = Sand::new(None);
        s.resize(40, 16, &mut cx);
        let count = |s: &Sand| s.grains.iter().filter(|&&g| g > 0).count();
        let before = count(&s);
        let above = s.above();
        assert!(before > 0 && above == before);
        for _ in 0..200 {
            s.step(&mut cx, false);
        }
        assert_eq!(count(&s), before);
        assert!(s.above() < above);
        s.flip();
        assert_eq!(count(&s), before);
    }
}
