//! `aecity` : une ville qui vit selon l'heure. Soleil le jour, coucher de
//! soleil, fenêtres allumées le soir, ville endormie au milieu de la nuit.
//!
//! ```text
//! aecity              à l'heure réelle
//! aecity --heure 21   à une heure donnée (0 à 23)
//! ```
//!
//! Touches : ← → avancer / reculer d'une heure, h heure réelle, g nouvelle
//! ville, Espace pause, q quitter.

use aether_cli::scene::{self, Args, Canvas, Ctx, Key, Rgb, Scene};
use chrono::Timelike;
use std::process::ExitCode;

const USAGE: &str = "usage : aecity [--heure 0-23] [--speed 1-5]";

struct Building {
    x: i32,
    w: i32,
    h: i32,
    antenna: bool,
}

struct City {
    w: usize,
    h: usize,
    buildings: Vec<Building>,
    /// Fenêtres : (x, y, allumée).
    windows: Vec<(i32, i32, bool)>,
    stars: Vec<(i32, i32, f32)>,
    clouds: Vec<(f32, i32, usize)>,
    shoot: Option<(f32, f32, u32)>,
    fixed: Option<f32>,
    shift: i32,
}

const CLOUDS: [&str; 3] = ["  .--.  ", " (    ). ", "(___.__)"];

impl City {
    fn new(fixed: Option<f32>) -> Self {
        City { w: 0, h: 0, buildings: Vec::new(), windows: Vec::new(), stars: Vec::new(), clouds: Vec::new(), shoot: None, fixed, shift: 0 }
    }

    fn hour(&self) -> f32 {
        let base = self.fixed.unwrap_or_else(|| {
            let n = chrono::Local::now();
            n.hour() as f32 + n.minute() as f32 / 60.0
        });
        (base + self.shift as f32).rem_euclid(24.0)
    }

    fn build(&mut self, cx: &mut Ctx) {
        let (w, h) = (self.w as i32, self.h as i32);
        let max_h = (h * 2 / 3).max(4);
        self.buildings.clear();
        self.windows.clear();
        let mut x = 0;
        while x < w {
            let bw = 4 + cx.rng.below(6) as i32;
            let bh = (3 + cx.rng.below(max_h as usize) as i32).min(max_h);
            self.buildings.push(Building { x, w: bw, h: bh, antenna: cx.rng.chance(0.2) && bh > max_h / 2 });
            for wy in ((h - bh + 1)..(h - 1)).step_by(2) {
                for wx in ((x + 1)..(x + bw - 1)).step_by(2) {
                    self.windows.push((wx, wy, cx.rng.chance(0.4)));
                }
            }
            x += bw + if cx.rng.chance(0.3) { 1 } else { 0 };
        }
        self.stars = (0..(self.w * self.h / 40).max(5)).map(|_| (cx.rng.below(self.w) as i32, cx.rng.below((self.h / 2).max(1)) as i32, cx.rng.range(0.0, 6.3))).collect();
        self.clouds = (0..(self.w / 30).max(1)).map(|i| (cx.rng.range(0.0, self.w as f32), 1 + (i as i32 * 3) % (h / 3).max(1), i % 2)).collect();
    }

    /// Part des fenêtres allumées selon l'heure.
    fn lit_share(hour: f32) -> f32 {
        match hour {
            h if h < 1.0 => 0.35,
            h if h < 5.0 => 0.08,
            h if h < 7.0 => 0.25,
            h if h < 17.0 => 0.05,
            h if h < 19.0 => 0.35,
            _ => 0.65,
        }
    }
}

impl Scene for City {
    fn resize(&mut self, w: usize, h: usize, cx: &mut Ctx) {
        self.w = w;
        self.h = h;
        self.build(cx);
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let hour = self.hour();
        let t = cx.t as f32;
        let (w, h) = (self.w as f32, self.h as f32);
        let night = !(6.5..19.5).contains(&hour);
        let golden = (6.0..8.0).contains(&hour) || (17.5..20.0).contains(&hour);
        // Le soleil (ou la lune) parcourt le ciel en arc.
        let day_k = ((hour - 6.0) / 14.0).clamp(0.0, 1.0);
        let night_k = ((hour + 24.0 - 19.5) % 24.0 / 11.0).clamp(0.0, 1.0);
        let k = if night { night_k } else { day_k };
        let (sx, sy) = (w * (0.08 + 0.84 * k), h * 0.55 - (k * std::f32::consts::PI).sin() * h * 0.45);
        if night {
            for &(x, y, ph) in &self.stars {
                if (t * 0.05 + ph * 3.0).sin() > -0.3 {
                    cv.set(x, y, if ph > 5.5 { '+' } else { '.' }, if ph > 5.5 { c.fg } else { c.muted });
                }
            }
            cv.plot(sx, sy, '(', c.yellow);
            cv.plot(sx - 1.0, sy, '(', c.fade(c.yellow, 0.6));
            if self.shoot.is_none() && cx.rng.chance(0.015) {
                self.shoot = Some((cx.rng.range(0.0, w * 0.7), cx.rng.range(0.0, h * 0.2), 0));
            }
        } else {
            let sun: Rgb = if golden { c.orange } else { c.yellow };
            let r = (h / 12.0).clamp(1.0, 3.0);
            for dy in -(r as i32)..=(r as i32) {
                for dx in -(r as i32 * 2)..=(r as i32 * 2) {
                    if (dx as f32 / 2.0).powi(2) + (dy as f32).powi(2) <= r * r {
                        cv.plot(sx + dx as f32, sy + dy as f32, '█', sun);
                    }
                }
            }
            for cl in &mut self.clouds {
                cl.0 = (cl.0 + 0.05) % (w + 10.0);
                for (i, line) in CLOUDS.iter().enumerate().skip(cl.2) {
                    cv.sprite(cl.0 as i32 - 9, cl.1 + i as i32, line, if golden { c.pink } else { c.fg });
                }
            }
        }
        if let Some((x, y, n)) = &mut self.shoot {
            *x += 1.6;
            *y += 0.4;
            *n += 1;
            cv.plot(*x, *y, '*', c.white);
            cv.plot(*x - 1.6, *y - 0.4, '-', c.muted);
            cv.plot(*x - 3.2, *y - 0.8, '-', c.dim);
            if *n > 14 {
                self.shoot = None;
            }
        }
        // Les fenêtres s'allument et s'éteignent peu à peu vers la part voulue.
        let target = Self::lit_share(hour);
        if !self.windows.is_empty() {
            for _ in 0..(self.windows.len() / 60).max(1) {
                let i = cx.rng.below(self.windows.len());
                self.windows[i].2 = cx.rng.chance(target);
            }
        }
        let body = if night { c.fade(c.dim, 0.75) } else { c.fade(c.muted, 0.55) };
        let top = if night { c.dim } else { c.muted };
        for b in &self.buildings {
            for y in (self.h as i32 - b.h)..self.h as i32 {
                for x in b.x..(b.x + b.w) {
                    cv.set(x, y, if y == self.h as i32 - b.h { '▄' } else { '█' }, if y == self.h as i32 - b.h { top } else { body });
                }
            }
            if b.antenna {
                let ax = b.x + b.w / 2;
                let ay = self.h as i32 - b.h;
                cv.set(ax, ay - 1, '|', c.muted);
                cv.set(ax, ay - 2, '•', if cx.t % 20 < 10 { c.red } else { c.dim });
            }
        }
        for &(x, y, on) in &self.windows {
            let lit = on && (night || golden || hour < 9.0);
            cv.set(x, y, '▪', if lit { c.yellow } else if night { c.bg } else { c.fade(c.blue, 0.5) });
        }
        let label = format!(" {:02}:{:02} ", hour as u32, ((hour.fract()) * 60.0) as u32);
        cv.text(self.w as i32 - label.chars().count() as i32 - 1, 0, &label, c.muted);
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Left => self.shift -= 1,
            Key::Right => self.shift += 1,
            Key::Char('h') => {
                self.shift = 0;
                self.fixed = None;
                cx.say("heure réelle");
            }
            Key::Char('g') => self.build(cx),
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        80
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("← →", "une heure de moins / de plus"), ("h", "heure réelle"), ("g", "nouvelle ville")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aecity", USAGE);
    let hour = a.number(&["--heure", "--hour"], -1, 23, -1);
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aecity", speed, City::new((hour >= 0).then_some(hour as f32)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        for h in [None, Some(3.0), Some(7.0), Some(13.0), Some(18.5), Some(22.0)] {
            scene::smoke(|| City::new(h));
        }
    }

    #[test]
    fn evenings_are_brighter_than_late_nights() {
        assert!(City::lit_share(21.0) > City::lit_share(3.0));
        assert!(City::lit_share(12.0) < City::lit_share(21.0));
    }
}
