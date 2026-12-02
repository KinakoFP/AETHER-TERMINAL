//! `aerainwin` : une vitre sous la pluie, la ville floue derrière. Les gouttes
//! grossissent, glissent, avalent les autres et laissent une traînée.
//!
//! ```text
//! aerainwin              pluie fine
//! aerainwin --averse 8   de 1 à 10
//! aerainwin --cadre      avec les montants de la fenêtre
//! ```
//!
//! Touches : ↑ ↓ pluie, f cadre, clic essuyer, Espace pause, q quitter.

use aether_cli::scene::{self, mix, Args, Canvas, Colors, Ctx, Key, Rgb, Scene};
use std::process::ExitCode;

const USAGE: &str = "usage : aerainwin [--averse 1-10] [--cadre] [--speed 1-5]";

struct Light {
    x: f32,
    y: f32,
    r: f32,
    color: usize,
    phase: f32,
}

struct Drop {
    x: f32,
    y: f32,
    r: f32,
    vy: f32,
}

struct RainWin {
    w: usize,
    h: usize,
    rain: u32,
    frame: bool,
    lights: Vec<Light>,
    drops: Vec<Drop>,
    trail: Vec<f32>,
    /// Fond pré-calculé (les lumières ne bougent presque pas).
    back: Vec<Rgb>,
}

impl RainWin {
    fn new(rain: u32, frame: bool) -> Self {
        RainWin { w: 0, h: 0, rain, frame, lights: Vec::new(), drops: Vec::new(), trail: Vec::new(), back: Vec::new() }
    }

    fn palette(c: &Colors) -> [Rgb; 6] {
        [c.yellow, c.orange, c.red, c.cyan, c.pink, mix(c.white, c.yellow, 0.4)]
    }

    fn bokeh(&self, x: f32, y: f32, c: &Colors, t: f32) -> Rgb {
        let base = mix(c.bg, c.blue, 0.12 + 0.1 * (y / self.h as f32));
        let pal = Self::palette(c);
        let (mut r, mut g, mut b) = (base.0 as f32, base.1 as f32, base.2 as f32);
        for l in &self.lights {
            let (dx, dy) = ((x - l.x) / 2.0, y - l.y);
            let d = (dx * dx + dy * dy).sqrt() / l.r;
            if d < 1.0 {
                let k = (1.0 - d).powf(0.6) * 0.35 * (0.85 + 0.15 * (t * 0.02 + l.phase).sin());
                let col = pal[l.color];
                r += (col.0 as f32 - r) * k;
                g += (col.1 as f32 - g) * k;
                b += (col.2 as f32 - b) * k;
            }
        }
        (r as u8, g as u8, b as u8)
    }

    fn spawn(&self, cx: &mut Ctx) -> Drop {
        Drop { x: cx.rng.range(0.0, self.w as f32), y: cx.rng.range(0.0, self.h as f32), r: cx.rng.range(0.25, 1.1), vy: 0.0 }
    }
}

impl Scene for RainWin {
    fn resize(&mut self, w: usize, h: usize, cx: &mut Ctx) {
        self.w = w;
        self.h = h;
        let n = (w * h / 90).clamp(8, 70);
        self.lights = (0..n)
            .map(|_| Light {
                x: cx.rng.range(0.0, w as f32),
                y: cx.rng.range(h as f32 * 0.25, h as f32 * 1.05),
                r: cx.rng.range(1.5, (h as f32 / 5.0).max(2.0)),
                color: cx.rng.below(6),
                phase: cx.rng.range(0.0, 6.3),
            })
            .collect();
        self.drops = (0..(w * h / 30)).map(|_| self.spawn(cx)).collect();
        self.trail = vec![0.0; w * h];
        self.back.clear();
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let t = cx.t as f32;
        // Le fond scintille un peu : recalculé toutes les 8 images.
        if self.back.len() != self.w * self.h || cx.t % 8 == 0 {
            self.back = (0..self.w * self.h).map(|i| self.bokeh((i % self.w) as f32, (i / self.w) as f32, &c, t)).collect();
        }
        for _ in 0..self.rain {
            if cx.rng.chance(0.35) {
                let d = self.spawn(cx);
                self.drops.push(d);
            }
        }
        if let Some((x, y)) = cx.click {
            self.drops.retain(|d| ((d.x - x as f32) / 2.0).powi(2) + (d.y - y as f32).powi(2) > 16.0);
        }
        // Les gouttes lourdes glissent et avalent celles qu'elles croisent.
        let h = self.h as f32;
        for i in 0..self.drops.len() {
            let r = self.drops[i].r;
            if self.drops[i].vy == 0.0 && r > 1.35 && cx.rng.chance(0.04) {
                self.drops[i].vy = 0.15;
            }
            if self.drops[i].vy > 0.0 {
                let d = &mut self.drops[i];
                d.vy = (d.vy + cx.rng.range(-0.05, 0.08)).clamp(0.05, 0.9);
                d.y += d.vy;
                d.x += cx.rng.range(-0.25, 0.25);
                d.r -= 0.004;
                if d.r < 1.0 {
                    d.vy = 0.0;
                }
                let (x, y) = (d.x.round() as i32, d.y.round() as i32);
                if x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h {
                    self.trail[y as usize * self.w + x as usize] = 1.0;
                }
            }
        }
        let mut absorbed = vec![false; self.drops.len()];
        for i in 0..self.drops.len() {
            if self.drops[i].vy == 0.0 || absorbed[i] {
                continue;
            }
            let (ax, ay) = (self.drops[i].x, self.drops[i].y);
            let mut r = self.drops[i].r;
            for (j, b) in self.drops.iter().enumerate() {
                if i == j || absorbed[j] {
                    continue;
                }
                let reach = r + b.r * 0.5;
                if ((ax - b.x) / 2.0).abs() < reach && (ay - b.y).abs() < reach * 0.6 {
                    absorbed[j] = true;
                    r = (r * r + b.r * b.r).sqrt().min(3.2);
                }
            }
            self.drops[i].r = r;
        }
        let mut k = 0;
        self.drops.retain(|d| {
            k += 1;
            !absorbed[k - 1] && d.y < h + 2.0
        });
        if self.drops.len() > self.w * self.h / 4 {
            self.drops.drain(..self.drops.len() / 10);
        }
        // Dessin : fond flou, traînées humides, puis les gouttes en lentille.
        for y in 0..self.h {
            for x in 0..self.w {
                let i = y * self.w + x;
                let mut col = self.back[i];
                let tr = self.trail[i];
                if tr > 0.02 {
                    col = mix(col, mix(col, c.white, 0.25), tr * 0.6);
                    self.trail[i] = tr * 0.985;
                }
                cv.back(x as i32, y as i32, col);
            }
        }
        for d in &self.drops {
            if d.r < 0.8 {
                let col = mix(self.back.get(d.y as usize * self.w + d.x as usize).copied().unwrap_or(c.bg), c.white, 0.5);
                cv.plot(d.x, d.y, if d.r < 0.5 { '·' } else { '.' }, col);
                continue;
            }
            // La goutte montre la ville à l'envers, plus nette et plus claire.
            let (rx, ry) = (d.r * 1.4, d.r * 0.6);
            for yy in (d.y - ry).floor() as i32..=(d.y + ry).ceil() as i32 {
                for xx in (d.x - rx).floor() as i32..=(d.x + rx).ceil() as i32 {
                    let (u, v) = ((xx as f32 - d.x) / rx, (yy as f32 - d.y) / ry.max(0.5));
                    if u * u + v * v <= 1.0 && cv.inside(xx, yy) {
                        let sx = (d.x - u * rx * 3.0).clamp(0.0, self.w as f32 - 1.0) as usize;
                        let sy = (d.y - v * ry * 6.0).clamp(0.0, self.h as f32 - 1.0) as usize;
                        let col = mix(self.back[sy * self.w + sx], c.white, 0.18);
                        cv.back(xx, yy, col);
                        let edge = u * u + v * v > 0.55;
                        if edge && v > 0.0 {
                            cv.set(xx, yy, if u < 0.0 { '(' } else if u > 0.0 { ')' } else { '_' }, mix(col, c.bg, 0.4));
                        }
                    }
                }
            }
            cv.plot(d.x - rx * 0.35, d.y - ry * 0.4, '\'', c.white);
        }
        if self.frame {
            let wood = mix(c.bg, c.orange, 0.25);
            let (mx, my) = (self.w as i32 / 2, self.h as i32 * 2 / 5);
            for y in 0..self.h as i32 {
                cv.set(mx, y, '█', wood);
                cv.set(mx + 1, y, '▌', wood);
            }
            for x in 0..self.w as i32 {
                cv.set(x, my, '▀', wood);
            }
        }
        let _ = t;
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Up => {
                self.rain = (self.rain + 1).min(10);
                cx.say(format!("pluie {}", self.rain));
            }
            Key::Down => {
                self.rain = self.rain.saturating_sub(1);
                cx.say(format!("pluie {}", self.rain));
            }
            Key::Char('f') => self.frame = !self.frame,
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        60
    }

    fn wants_mouse(&self) -> bool {
        true
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("↑ ↓", "pluie"), ("f", "cadre de la fenêtre"), ("clic", "essuyer")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aerainwin", USAGE);
    let rain = a.number(&["--averse", "--rain", "-a"], 1, 10, 3) as u32;
    let frame = a.flag(&["--cadre", "--frame", "-f"]);
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aerainwin", speed, RainWin::new(rain, frame))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(|| RainWin::new(3, false));
        scene::smoke(|| RainWin::new(10, true));
    }
}
