//! `aegarden` : un jardin qui ne s'arrête jamais. Les fleurs poussent,
//! s'ouvrent, fanent et laissent la place à d'autres ; les abeilles butinent.
//!
//! ```text
//! aegarden              un jardin aux couleurs du thème
//! aegarden --fleurs 30  de 3 à 80 fleurs à la fois
//! ```
//!
//! Touches : clic planter une fleur, p pluie, Espace pause, q quitter.

use aether_cli::scene::{self, mix, Args, Canvas, Ctx, Key, Rgb, Scene};
use std::process::ExitCode;

const USAGE: &str = "usage : aegarden [--fleurs 3-80] [--speed 1-5]";

/// Têtes de fleur ouvertes (3 colonnes × 2 lignes ; espaces transparents).
const HEADS: [[&str; 2]; 5] = [[" o ", "o@o"], ["\\|/", "-@-"], [" _ ", "(@)"], [".*.", "*o*"], ["(\\/", "\\/)"]];

#[derive(Clone, Copy, PartialEq, Debug)]
enum Stage {
    Sprout,
    Bud,
    Open,
    Wilt,
    Gone,
}

struct Flower {
    x: i32,
    height: f32,
    target: f32,
    stage: Stage,
    timer: u32,
    color: usize,
    head: usize,
    lean: f32,
}

struct Garden {
    w: usize,
    h: usize,
    count: usize,
    flowers: Vec<Flower>,
    bees: Vec<(f32, f32, usize)>,
    rain: Option<u32>,
    drops: Vec<(f32, f32)>,
}

impl Garden {
    fn new(count: usize) -> Self {
        Garden { w: 0, h: 0, count, flowers: Vec::new(), bees: Vec::new(), rain: None, drops: Vec::new() }
    }

    fn ground(&self) -> i32 {
        self.h as i32 - 2
    }

    fn flower(&self, x: i32, cx: &mut Ctx) -> Flower {
        let max = (self.h as f32 * 0.4).max(2.0);
        Flower {
            x,
            height: 0.0,
            target: cx.rng.range(max * 0.3, max),
            stage: Stage::Sprout,
            timer: 0,
            color: cx.rng.below(6),
            head: cx.rng.below(HEADS.len()),
            lean: cx.rng.range(-0.15, 0.15),
        }
    }

    fn free_spot(&self, cx: &mut Ctx) -> Option<i32> {
        for _ in 0..12 {
            let x = 2 + cx.rng.below(self.w.saturating_sub(4).max(1)) as i32;
            if self.flowers.iter().all(|f| (f.x - x).abs() > 3) {
                return Some(x);
            }
        }
        None
    }

    fn color(&self, i: usize, cx: &Ctx) -> Rgb {
        let c = cx.colors;
        [c.red, c.pink, c.yellow, c.accent, c.orange, c.blue][i % 6]
    }
}

impl Scene for Garden {
    fn resize(&mut self, w: usize, h: usize, cx: &mut Ctx) {
        self.w = w;
        self.h = h;
        self.flowers.clear();
        let n = self.count.min(w / 4).max(1);
        for _ in 0..n {
            if let Some(x) = self.free_spot(cx) {
                let mut f = self.flower(x, cx);
                // Au départ, le jardin est déjà à moitié en fleurs.
                f.height = f.target * cx.rng.range(0.2, 1.0);
                self.flowers.push(f);
            }
        }
        self.bees = (0..(w / 40).clamp(1, 4)).map(|i| (cx.rng.range(0.0, w as f32), cx.rng.range(0.0, h as f32 * 0.5), i)).collect();
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let t = cx.t as f32;
        let ground = self.ground();
        let growth = if self.rain.is_some() { 2.0 } else { 1.0 };
        for f in &mut self.flowers {
            f.timer += 1;
            match f.stage {
                Stage::Sprout => {
                    f.height += 0.05 * growth;
                    if f.height >= f.target {
                        f.stage = Stage::Bud;
                        f.timer = 0;
                    }
                }
                Stage::Bud if f.timer > 60 => (f.stage, f.timer) = (Stage::Open, 0),
                Stage::Open if f.timer > 400 + (f.x as u32 * 37) % 300 => (f.stage, f.timer) = (Stage::Wilt, 0),
                Stage::Wilt => {
                    f.height -= 0.04;
                    if f.height <= 0.0 {
                        f.stage = Stage::Gone;
                    }
                }
                _ => {}
            }
        }
        self.flowers.retain(|f| f.stage != Stage::Gone);
        let wanted = self.count.min(self.w / 4).max(1);
        if self.flowers.len() < wanted && cx.rng.chance(0.03) {
            if let Some(x) = self.free_spot(cx) {
                let f = self.flower(x, cx);
                self.flowers.push(f);
            }
        }
        if let Some((x, _)) = cx.click {
            if self.flowers.iter().all(|f| (f.x - x).abs() > 2) && x > 0 && x < self.w as i32 - 1 {
                let f = self.flower(x, cx);
                self.flowers.push(f);
            }
        }
        // Le sol et l'herbe qui ondule.
        for x in 0..self.w as i32 {
            let sway = ((t * 0.05 + x as f32 * 0.3).sin() * 1.5) as i32;
            let blade = ['"', '\'', ',', '"', '.'][((x * 7 + sway).rem_euclid(5)) as usize];
            cv.set(x, ground, blade, mix(c.green, c.bg, 0.2));
            cv.set(x, ground + 1, if x % 3 == 0 { '▓' } else { '▒' }, c.fade(c.orange, 0.35));
        }
        for f in &self.flowers {
            let col = self.color(f.color, cx);
            let wilt = if f.stage == Stage::Wilt { (f.timer as f32 / 60.0).min(1.0) } else { 0.0 };
            let stem = mix(c.green, c.muted, wilt);
            let wind = (t * 0.04 + f.x as f32 * 0.7).sin() * 0.4 + f.lean;
            let top = f.height.round() as i32;
            let mut hx = f.x;
            for k in 1..=top {
                let x = f.x + (wind * k as f32 / f.target.max(1.0) * 2.0).round() as i32;
                hx = x;
                let ch = if k % 4 == 2 { if k % 8 == 2 { '}' } else { '{' } } else { '|' };
                cv.set(x, ground - k, ch, stem);
            }
            let hy = ground - top - 1;
            match f.stage {
                Stage::Sprout => {
                    cv.set(hx, hy, if top < 2 { ',' } else { 'v' }, c.green);
                }
                Stage::Bud => {
                    cv.set(hx, hy, if f.timer > 30 { 'O' } else { 'o' }, mix(c.green, col, f.timer as f32 / 60.0));
                }
                Stage::Open | Stage::Wilt => {
                    let head = HEADS[f.head];
                    let col = mix(col, c.muted, wilt);
                    let open = if f.stage == Stage::Open { (f.timer as f32 / 40.0).min(1.0) } else { 1.0 };
                    if open < 0.5 {
                        cv.sprite(hx - 1, hy, head[1], mix(c.green, col, open * 2.0));
                    } else {
                        let droop = if wilt > 0.5 { 1 } else { 0 };
                        cv.sprite(hx - 1, hy - 1 + droop, head[0], col);
                        cv.sprite(hx - 1, hy + droop, head[1], col);
                        cv.set(hx, hy + droop, head[1].chars().nth(1).unwrap_or('@'), mix(c.yellow, c.muted, wilt));
                    }
                }
                Stage::Gone => {}
            }
        }
        // Les abeilles visitent les fleurs ouvertes.
        let open: Vec<(f32, f32)> = self.flowers.iter().filter(|f| f.stage == Stage::Open).map(|f| (f.x as f32, (ground as f32 - f.height - 2.0).max(0.0))).collect();
        for b in &mut self.bees {
            let target = if open.is_empty() { (self.w as f32 / 2.0 + (t * 0.01 + b.2 as f32).sin() * self.w as f32 * 0.4, self.h as f32 * 0.3) } else { open[(b.2 + cx.t as usize / 200) % open.len()] };
            b.0 += ((target.0 - b.0) * 0.03).clamp(-0.8, 0.8) + (t * 0.3 + b.2 as f32).sin() * 0.3;
            b.1 += ((target.1 - b.1) * 0.03).clamp(-0.4, 0.4) + (t * 0.23 + b.2 as f32 * 2.0).cos() * 0.15;
            cv.plot(b.0, b.1, if cx.t % 4 < 2 { '*' } else { '•' }, c.yellow);
        }
        if let Some(left) = self.rain {
            if cx.rng.chance(0.9) {
                for _ in 0..(self.w / 12).max(1) {
                    self.drops.push((cx.rng.range(0.0, self.w as f32), 0.0));
                }
            }
            for d in &mut self.drops {
                d.1 += 0.9;
                cv.plot(d.0, d.1, '\'', c.blue);
            }
            self.drops.retain(|d| (d.1 as i32) < ground);
            self.rain = if left > 0 { Some(left - 1) } else { None };
        } else {
            self.drops.clear();
        }
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Char('p') => {
                self.rain = if self.rain.is_some() { None } else { Some(300) };
                cx.say(if self.rain.is_some() { "pluie" } else { "beau temps" });
            }
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        70
    }

    fn wants_mouse(&self) -> bool {
        true
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("clic", "planter une fleur"), ("p", "pluie (les fleurs poussent plus vite)")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aegarden", USAGE);
    let count = a.number(&["--fleurs", "--flowers", "-f"], 3, 80, 14) as usize;
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aegarden", speed, Garden::new(count))
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_cli::scene::Colors;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(|| Garden::new(14));
    }

    #[test]
    fn flowers_go_through_their_whole_life() {
        let mut cx = Ctx::new(Colors::fallback(), 3);
        let mut g = Garden::new(5);
        g.resize(80, 24, &mut cx);
        let mut f = g.flower(10, &mut cx);
        f.target = 2.0;
        g.flowers = vec![f];
        g.count = 1;
        let mut seen = vec![];
        let mut cv = Canvas::new(80, 24);
        for _ in 0..3000 {
            cv.clear();
            g.tick(&mut cv, &mut cx);
            if let Some(f) = g.flowers.iter().find(|f| f.x == 10) {
                if seen.last() != Some(&f.stage) {
                    seen.push(f.stage);
                }
            }
        }
        assert_eq!(&seen[..4], &[Stage::Sprout, Stage::Bud, Stage::Open, Stage::Wilt]);
    }
}
