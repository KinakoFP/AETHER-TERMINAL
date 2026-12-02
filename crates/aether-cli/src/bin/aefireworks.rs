//! `aefireworks` : un feu d'artifice aux couleurs du thème. Avec `--court`,
//! un bouquet final de quelques secondes puis retour au shell : parfait
//! après une longue commande qui réussit.
//!
//! ```text
//! aefireworks                     en continu
//! cargo build && aefireworks -c   un bouquet si la compilation réussit
//! ```
//!
//! Touches : Espace fusée, f bouquet final, q quitter.

use aether_cli::scene::{self, Args, Canvas, Ctx, Key, Rgb, Scene};
use std::process::ExitCode;

const USAGE: &str = "usage : aefireworks [--court] [--speed 1-5]";

struct Rocket {
    x: f32,
    y: f32,
    vy: f32,
    colors: (Rgb, Rgb),
    kind: usize,
}

struct Spark {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: f32,
    max: f32,
    colors: (Rgb, Rgb),
}

struct Fireworks {
    w: usize,
    h: usize,
    rockets: Vec<Rocket>,
    sparks: Vec<Spark>,
    /// Mode court : nombre d'images restantes.
    short: Option<u32>,
}

impl Fireworks {
    fn new(short: bool) -> Self {
        Fireworks { w: 0, h: 0, rockets: Vec::new(), sparks: Vec::new(), short: short.then_some(110) }
    }

    fn launch(&mut self, cx: &mut Ctx) {
        let c = cx.colors;
        let pairs = [(c.red, c.pink), (c.yellow, c.orange), (c.blue, c.cyan), (c.green, c.cyan), (c.accent, c.pink), (c.orange, c.yellow)];
        let h = self.h as f32;
        // Vitesse choisie pour éclater entre le quart et la moitié de la hauteur.
        let climb = cx.rng.range(h * 0.45, h * 0.8);
        let g = 0.03;
        self.rockets.push(Rocket {
            x: cx.rng.range(self.w as f32 * 0.1, self.w as f32 * 0.9),
            y: h - 1.0,
            vy: -(2.0 * g * climb).sqrt(),
            colors: *cx.rng.pick(&pairs),
            kind: cx.rng.below(3),
        });
    }

    fn burst(&mut self, r: &Rocket, cx: &mut Ctx) {
        let size = (self.h as f32 / 10.0).clamp(0.8, 3.0);
        let n = 26 + (size * 8.0) as usize;
        for k in 0..n {
            let a = k as f32 / n as f32 * std::f32::consts::TAU + cx.rng.range(-0.05, 0.05);
            let s = match r.kind {
                1 => size * 0.9,
                2 => size * if k % 2 == 0 { 1.0 } else { 0.5 },
                _ => size * cx.rng.range(0.4, 1.0),
            };
            let max = cx.rng.range(22.0, 32.0);
            self.sparks.push(Spark { x: r.x, y: r.y, vx: a.cos() * s * 1.9, vy: a.sin() * s * 0.85, life: max, max, colors: r.colors });
        }
    }
}

impl Scene for Fireworks {
    fn resize(&mut self, w: usize, h: usize, _cx: &mut Ctx) {
        self.w = w;
        self.h = h;
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let rate = match self.short {
            Some(n) if n > 40 => 0.25,
            Some(_) => 0.0,
            None => 0.06,
        };
        if cx.rng.chance(rate) || (self.short.is_none() && self.rockets.is_empty() && self.sparks.is_empty()) {
            self.launch(cx);
        }
        if let Some(n) = &mut self.short {
            *n = n.saturating_sub(1);
            if *n == 0 && self.sparks.is_empty() && self.rockets.is_empty() {
                cx.quit = true;
            }
        }
        let mut burst = Vec::new();
        self.rockets.retain_mut(|r| {
            r.y += r.vy;
            r.vy += 0.03;
            cv.plot(r.x, r.y, '|', c.orange);
            cv.plot(r.x, r.y + 1.0, '\'', c.muted);
            cv.plot(r.x + cx.rng.range(-0.6, 0.6), r.y + 2.0, '.', c.dim);
            if r.vy > -0.15 {
                burst.push(Rocket { x: r.x, y: r.y, vy: 0.0, colors: r.colors, kind: r.kind });
                false
            } else {
                true
            }
        });
        for r in burst {
            self.burst(&r, cx);
        }
        for s in &mut self.sparks {
            s.x += s.vx;
            s.y += s.vy;
            s.vx *= 0.92;
            s.vy = s.vy * 0.92 + 0.035;
            s.life -= 1.0;
            let k = s.life / s.max;
            let (ch, col) = if k > 0.8 {
                ('*', c.white)
            } else if k > 0.5 {
                ('+', s.colors.0)
            } else if k > 0.25 {
                ('·', s.colors.1)
            } else {
                ('.', c.fade(s.colors.1, 0.4))
            };
            cv.plot(s.x, s.y, ch, col);
        }
        self.sparks.retain(|s| s.life > 0.0 && s.y < self.h as f32);
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Char(' ') => self.launch(cx),
            Key::Char('f') => {
                for _ in 0..8 {
                    self.launch(cx);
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
        &[("Espace", "une fusée"), ("f", "bouquet final")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aefireworks", USAGE);
    let short = a.flag(&["--court", "--short", "-c"]);
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aefireworks", speed, Fireworks::new(short))
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_cli::scene::Colors;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(|| Fireworks::new(false));
    }

    #[test]
    fn short_show_ends_by_itself() {
        let mut cx = Ctx::new(Colors::fallback(), 3);
        let mut f = Fireworks::new(true);
        f.resize(80, 24, &mut cx);
        let mut cv = Canvas::new(80, 24);
        let mut frames = 0;
        while !cx.quit && frames < 2000 {
            cv.clear();
            f.tick(&mut cv, &mut cx);
            frames += 1;
        }
        assert!(cx.quit && frames > 100, "{frames} images");
    }
}
