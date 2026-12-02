//! `aerain` : la pluie, ses éclaboussures et, si on veut, l'orage.
//!
//! ```text
//! aerain                pluie fine
//! aerain --orage        avec des éclairs de temps en temps
//! aerain --averse 8     densité de 1 à 10
//! ```
//!
//! Touches : ← → vent, ↑ ↓ averse, o orage, Espace pause, q quitter.

use aether_cli::scene::{self, Args, Canvas, Ctx, Key, Scene};
use std::process::ExitCode;

const USAGE: &str = "usage : aerain [--orage] [--averse 1-10] [--speed 1-5]";

struct DropOf {
    x: f32,
    y: f32,
    v: f32,
}

struct Rain {
    w: usize,
    h: usize,
    drops: Vec<DropOf>,
    splashes: Vec<(f32, u8)>,
    bolt: Vec<(i32, i32, char)>,
    flash: u32,
    storm: bool,
    density: u32,
    wind: f32,
}

impl Rain {
    fn new(storm: bool, density: u32) -> Self {
        Rain { w: 0, h: 0, drops: Vec::new(), splashes: Vec::new(), bolt: Vec::new(), flash: 0, storm, density, wind: -0.35 }
    }

    fn target(&self) -> usize {
        (self.w * self.h) * self.density as usize / 160 + 4
    }

    fn spawn(&self, cx: &mut Ctx, anywhere: bool) -> DropOf {
        let y = if anywhere { cx.rng.range(0.0, self.h as f32) } else { -cx.rng.range(0.0, 3.0) };
        DropOf { x: cx.rng.range(-(self.w as f32) * 0.3, self.w as f32 * 1.3), y, v: cx.rng.range(0.45, 1.3) }
    }

    fn strike(&mut self, cx: &mut Ctx) {
        self.bolt.clear();
        let mut x = cx.rng.range(self.w as f32 * 0.15, self.w as f32 * 0.85) as i32;
        let bottom = self.h as i32 - 2;
        for y in 0..bottom {
            let dx = cx.rng.below(3) as i32 - 1;
            x += dx;
            self.bolt.push((x, y, ['/', '|', '\\'][(dx + 1) as usize]));
            // Une branche de temps en temps.
            if cx.rng.chance(0.08) && y < bottom - 4 {
                let dir = if cx.rng.chance(0.5) { -1 } else { 1 };
                for k in 1..cx.rng.below(5) as i32 + 2 {
                    self.bolt.push((x + dir * k, y + k, if dir < 0 { '/' } else { '\\' }));
                }
            }
        }
        self.flash = 5;
    }
}

impl Scene for Rain {
    fn resize(&mut self, w: usize, h: usize, cx: &mut Ctx) {
        self.w = w;
        self.h = h;
        self.drops.clear();
        for _ in 0..self.target() {
            let d = self.spawn(cx, true);
            self.drops.push(d);
        }
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let floor = self.h as f32 - 1.0;
        if self.storm && self.flash == 0 && cx.rng.chance(0.012) {
            self.strike(cx);
        }
        let lit = self.flash > 2;
        // Le sol : flaques qui frémissent.
        for x in 0..self.w as i32 {
            let ch = if (x + cx.t as i32 / 3) % 4 == 0 { '~' } else { '_' };
            cv.set(x, self.h as i32 - 1, ch, if lit { c.muted } else { c.dim });
        }
        while self.drops.len() < self.target() {
            let d = self.spawn(cx, false);
            self.drops.push(d);
        }
        self.drops.truncate(self.target());
        let glyph = if self.wind < -0.15 { '/' } else if self.wind > 0.15 { '\\' } else { '|' };
        for i in 0..self.drops.len() {
            let d = &mut self.drops[i];
            d.y += d.v;
            d.x += self.wind * d.v;
            if d.y >= floor {
                self.splashes.push((d.x, 3));
                self.drops[i] = self.spawn(cx, false);
                continue;
            }
            let near = d.v > 0.95;
            let color = if lit { c.white } else if near { c.cyan } else { c.fade(c.blue, 0.55) };
            cv.plot(d.x, d.y, glyph, color);
            if near {
                cv.plot(d.x - self.wind, d.y - 1.0, glyph, c.fade(c.blue, 0.3));
            }
        }
        for s in &mut self.splashes {
            let art = if s.1 > 1 { ".'." } else { ". ." };
            cv.sprite(s.0.round() as i32 - 1, self.h as i32 - 2, art, c.blue);
            s.1 -= 1;
        }
        self.splashes.retain(|s| s.1 > 0);
        if self.flash > 0 {
            if self.flash != 3 {
                for &(x, y, ch) in &self.bolt {
                    cv.set(x, y, ch, c.yellow);
                }
            }
            self.flash -= 1;
        }
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Left => self.wind = (self.wind - 0.15).max(-0.9),
            Key::Right => self.wind = (self.wind + 0.15).min(0.9),
            Key::Up => self.density = (self.density + 1).min(10),
            Key::Down => self.density = self.density.saturating_sub(1).max(1),
            Key::Char('o') => {
                self.storm = !self.storm;
                cx.say(if self.storm { "orage" } else { "pluie calme" });
                if self.storm {
                    self.strike(cx);
                }
            }
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        50
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("← →", "vent"), ("↑ ↓", "averse"), ("o", "orage")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aerain", USAGE);
    let storm = a.flag(&["--orage", "--storm"]);
    let density = a.number(&["--averse", "-a"], 1, 10, 5) as u32;
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aerain", speed, Rain::new(storm, density))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(|| Rain::new(true, 10));
        scene::smoke(|| Rain::new(false, 1));
    }
}
