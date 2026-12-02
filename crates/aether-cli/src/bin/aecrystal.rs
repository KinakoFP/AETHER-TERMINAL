//! `aecrystal` : un cristal pousse grain par grain. Des particules errent au
//! hasard et se figent dès qu'elles touchent le cristal (agrégation limitée
//! par la diffusion), ce qui dessine des branches de givre.
//!
//! ```text
//! aecrystal           un flocon qui grandit depuis le centre
//! aecrystal --givre   du givre qui monte depuis le bas
//! ```
//!
//! Touches : g centre / givre, r recommencer, Espace pause, q quitter.

use aether_cli::scene::{self, mix, ramp, Args, Canvas, Ctx, Key, Scene};
use std::process::ExitCode;

const USAGE: &str = "usage : aecrystal [--givre] [--speed 1-5]";

struct Crystal {
    w: usize,
    ph: usize,
    frost: bool,
    /// Ordre d'arrivée de chaque grain (0 : vide).
    grid: Vec<u32>,
    count: u32,
    reach: f32,
    top: usize,
    walker: (i32, i32),
    done: u32,
    /// Le flocon a touché un bord de l'écran.
    edge: bool,
}

impl Crystal {
    fn new(frost: bool) -> Self {
        Crystal { w: 0, ph: 0, frost, grid: Vec::new(), count: 0, reach: 1.0, top: 0, walker: (0, 0), done: 0, edge: false }
    }

    fn center(&self) -> (f32, f32) {
        (self.w as f32 / 2.0, self.ph as f32 / 2.0)
    }

    fn reset(&mut self, cx: &mut Ctx) {
        self.grid = vec![0; self.w * self.ph];
        self.count = 0;
        self.done = 0;
        self.reach = 1.0;
        self.edge = false;
        self.top = self.ph.saturating_sub(1);
        if self.frost {
            for x in 0..self.w {
                self.stick(x as i32, self.ph as i32 - 1);
            }
        } else {
            let (x, y) = self.center();
            self.stick(x as i32, y as i32);
        }
        self.walker = self.spawn(cx);
    }

    fn stick(&mut self, x: i32, y: i32) {
        self.count += 1;
        self.grid[y as usize * self.w + x as usize] = self.count;
        if self.frost {
            self.top = self.top.min(y as usize);
        } else {
            let (cx0, cy0) = self.center();
            self.reach = self.reach.max(((x as f32 - cx0).powi(2) + (y as f32 - cy0).powi(2)).sqrt());
            self.edge |= x <= 1 || y <= 1 || x >= self.w as i32 - 2 || y >= self.ph as i32 - 2;
        }
    }

    fn spawn(&self, cx: &mut Ctx) -> (i32, i32) {
        if self.frost {
            (cx.rng.below(self.w) as i32, self.top.saturating_sub(4) as i32)
        } else {
            let a = cx.rng.range(0.0, std::f32::consts::TAU);
            let (cx0, cy0) = self.center();
            let r = self.reach + 3.0;
            (((cx0 + a.cos() * r) as i32).clamp(0, self.w as i32 - 1), ((cy0 + a.sin() * r) as i32).clamp(0, self.ph as i32 - 1))
        }
    }

    fn touches(&self, x: i32, y: i32) -> bool {
        for dy in -1..=1 {
            for dx in -1..=1 {
                let (nx, ny) = (x + dx, y + dy);
                if (dx, dy) != (0, 0) && nx >= 0 && ny >= 0 && (nx as usize) < self.w && (ny as usize) < self.ph && self.grid[ny as usize * self.w + nx as usize] > 0 {
                    return true;
                }
            }
        }
        false
    }

    fn full(&self) -> bool {
        if self.frost {
            self.top < 3
        } else {
            self.edge
        }
    }

    /// Fait marcher les particules ; renvoie le nombre de grains ajoutés.
    fn walk(&mut self, steps: u32, cx: &mut Ctx) -> u32 {
        let mut added = 0;
        let (cx0, cy0) = self.center();
        for _ in 0..steps {
            if self.full() {
                break;
            }
            let (mut x, mut y) = self.walker;
            match cx.rng.below(if self.frost { 5 } else { 4 }) {
                0 => x += 1,
                1 => x -= 1,
                2 => y -= 1,
                _ => y += 1,
            }
            let lost = if self.frost {
                y < self.top as i32 - 12 || y >= self.ph as i32
            } else {
                ((x as f32 - cx0).powi(2) + (y as f32 - cy0).powi(2)).sqrt() > self.reach * 2.0 + 12.0
            };
            if lost || x < 0 || y < 0 || x >= self.w as i32 || y >= self.ph as i32 {
                if self.frost {
                    x = x.rem_euclid(self.w as i32);
                    if lost || y < 0 || y >= self.ph as i32 {
                        self.walker = self.spawn(cx);
                        continue;
                    }
                } else {
                    self.walker = self.spawn(cx);
                    continue;
                }
            }
            // Un grain ne colle pas à tous les coups : les branches s'épaississent.
            if self.grid[y as usize * self.w + x as usize] == 0 && self.touches(x, y) && cx.rng.chance(0.35) {
                self.stick(x, y);
                added += 1;
                self.walker = self.spawn(cx);
            } else if self.grid[y as usize * self.w + x as usize] == 0 {
                self.walker = (x, y);
            }
        }
        added
    }
}

impl Scene for Crystal {
    fn resize(&mut self, w: usize, h: usize, cx: &mut Ctx) {
        self.w = w;
        self.ph = h * 2;
        self.reset(cx);
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let steps = if cfg!(debug_assertions) { 6_000 } else { 15_000 };
        self.walk(steps, cx);
        if self.full() {
            self.done += 1;
            if self.done > 300 {
                self.reset(cx);
            }
        }
        let stops = [c.white, c.cyan, c.blue, c.accent, c.fade(c.accent, 0.5)];
        let total = self.count.max(1) as f32;
        let t = cx.t as f32;
        for y in 0..self.ph {
            for x in 0..self.w {
                let n = self.grid[y * self.w + x];
                if n == 0 {
                    continue;
                }
                let k = n as f32 / total;
                // Les derniers grains scintillent.
                let col = if total - (n as f32) < 30.0 { mix(c.white, c.cyan, (t * 0.3 + n as f32).sin() * 0.5 + 0.5) } else { ramp(&stops, k) };
                cv.pixel(x as i32, y as i32, col);
            }
        }
        cv.text(1, cv.h as i32 - 1, &format!("{} grains", self.count), c.muted);
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Char('g') => {
                self.frost = !self.frost;
                self.reset(cx);
                cx.say(if self.frost { "givre" } else { "flocon" });
            }
            Key::Char('r') => self.reset(cx),
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        50
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("g", "flocon / givre"), ("r", "recommencer")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aecrystal", USAGE);
    let frost = a.flag(&["--givre", "--frost", "-g"]);
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aecrystal", speed, Crystal::new(frost))
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_cli::scene::Colors;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(|| Crystal::new(false));
        scene::smoke(|| Crystal::new(true));
    }

    #[test]
    fn the_crystal_stays_connected() {
        let mut cx = Ctx::new(Colors::fallback(), 3);
        let mut c = Crystal::new(false);
        c.resize(60, 20, &mut cx);
        c.walk(200_000, &mut cx);
        assert!(c.count > 20);
        // Chaque grain (sauf le germe) touche un grain plus ancien.
        for y in 0..c.ph as i32 {
            for x in 0..c.w as i32 {
                let n = c.grid[y as usize * c.w + x as usize];
                if n > 1 {
                    let older = (-1..=1).flat_map(|dy| (-1..=1).map(move |dx| (x + dx, y + dy))).any(|(nx, ny)| {
                        nx >= 0 && ny >= 0 && (nx as usize) < c.w && (ny as usize) < c.ph && {
                            let m = c.grid[ny as usize * c.w + nx as usize];
                            m > 0 && m < n
                        }
                    });
                    assert!(older, "grain {n} isolé");
                }
            }
        }
    }
}
