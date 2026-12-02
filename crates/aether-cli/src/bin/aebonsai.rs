//! `aebonsai` : un bonsaï pousse sous tes yeux, branche par branche, fleurit,
//! perd ses pétales, puis un autre prend sa place. Chaque graine donne un
//! arbre différent.
//!
//! ```text
//! aebonsai              un arbre au hasard
//! aebonsai --graine 42  toujours le même arbre
//! aebonsai --saison automne   printemps (fleurs), ete, automne
//! ```
//!
//! Touches : r un autre arbre, s saison suivante, Espace pause, q quitter.

use aether_cli::scene::{self, mix, Args, Canvas, Ctx, Key, Rgb, Rng, Scene};
use std::process::ExitCode;

const USAGE: &str = "usage : aebonsai [--graine N] [--saison printemps|ete|automne] [--speed 1-5]";
const SEASONS: [&[&str]; 3] = [&["printemps", "spring"], &["ete", "été", "summer"], &["automne", "autumn", "fall"]];

/// Une pointe de branche qui pousse.
struct Tip {
    x: f32,
    y: f32,
    dir: f32,
    life: f32,
    depth: u32,
    thick: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Phase {
    Growing,
    Blooming(u32),
    Falling(u32),
}

struct Leaf {
    x: f32,
    y: f32,
    ch: char,
    kind: u8,
    vy: f32,
    sway: f32,
}

struct Bonsai {
    w: usize,
    h: usize,
    seed: Option<u64>,
    rng: Rng,
    season: usize,
    wood: Vec<Option<(char, bool)>>,
    tips: Vec<Tip>,
    leaves: Vec<Leaf>,
    phase: Phase,
}

impl Bonsai {
    fn new(seed: Option<u64>, season: usize) -> Self {
        Bonsai { w: 0, h: 0, seed, rng: Rng::seeded(seed.unwrap_or(1)), season, wood: Vec::new(), tips: Vec::new(), leaves: Vec::new(), phase: Phase::Growing }
    }

    fn pot_top(&self) -> i32 {
        self.h as i32 - 3
    }

    fn restart(&mut self, cx: &mut Ctx) {
        self.rng = match self.seed {
            Some(s) => Rng::seeded(s),
            None => Rng::seeded(cx.rng.next_u64()),
        };
        self.wood = vec![None; self.w * self.h];
        self.leaves.clear();
        let len = (self.h as f32 * 0.2).max(2.0);
        let lean = self.rng.range(-0.5, 0.5);
        self.tips = vec![Tip { x: self.w as f32 / 2.0, y: self.pot_top() as f32 - 0.5, dir: -std::f32::consts::FRAC_PI_2 + lean * 0.4, life: len, depth: 0, thick: true }];
        self.phase = Phase::Growing;
    }

    fn put_wood(&mut self, x: i32, y: i32, ch: char, thick: bool) {
        if x >= 0 && y >= 0 && (x as usize) < self.w && y < self.pot_top() {
            self.wood[y as usize * self.w + x as usize] = Some((ch, thick));
        }
    }

    fn grow(&mut self) {
        let max_depth = 3 + (self.h / 25) as u32;
        let mut born = Vec::new();
        let mut done = Vec::new();
        for (i, t) in self.tips.iter_mut().enumerate() {
            // Les branches serpentent un peu, attirées vers le haut.
            t.dir += self.rng.range(-0.25, 0.25) + (-std::f32::consts::FRAC_PI_2 - t.dir) * 0.04;
            let (dx, dy) = (t.dir.cos(), t.dir.sin());
            t.x += dx * 0.8;
            t.y += dy * 0.45;
            t.life -= 0.5;
            let ch = if dy.abs() < 0.3 {
                if t.thick { '=' } else { '~' }
            } else if dx.abs() < 0.35 {
                if t.thick { '║' } else { '|' }
            } else if (dx > 0.0) == (dy < 0.0) {
                '/'
            } else {
                '\\'
            };
            born.push((t.x.round() as i32, t.y.round() as i32, ch, t.thick));
            if t.thick && t.depth == 0 {
                born.push((t.x.round() as i32 + 1, t.y.round() as i32, ch, true));
            }
            if t.life <= 0.0 || t.y < self.h as f32 * 0.12 + 1.0 || t.x < 1.0 || t.x > self.w as f32 - 2.0 {
                done.push(i);
            }
        }
        for (x, y, ch, thick) in born {
            self.put_wood(x, y, ch, thick);
        }
        for &i in done.iter().rev() {
            let t = self.tips.remove(i);
            if t.depth < max_depth && t.y > 2.0 {
                let n = if t.depth == 0 { 3 } else { 2 + self.rng.below(2) };
                for k in 0..n {
                    let spread = self.rng.range(0.35, 0.9);
                    let side = if n == 1 { 0.0 } else { k as f32 / (n - 1) as f32 * 2.0 - 1.0 };
                    let len = (self.h as f32 * 0.16 * 0.7f32.powi(t.depth as i32 + 1) + self.rng.range(1.0, 3.0)).max(1.5);
                    self.tips.push(Tip { x: t.x, y: t.y, dir: t.dir + side * spread, life: len, depth: t.depth + 1, thick: t.depth < 1 });
                }
            } else {
                self.cluster(t.x, t.y);
            }
        }
        if self.tips.is_empty() {
            self.phase = Phase::Blooming(0);
        }
    }

    /// Un bouquet de feuilles au bout d'une branche.
    fn cluster(&mut self, x: f32, y: f32) {
        let r = 2.0 + self.rng.range(0.0, 2.5);
        for _ in 0..(r * r * 2.2) as usize {
            let a = self.rng.range(0.0, std::f32::consts::TAU);
            let d = self.rng.range(0.0, r);
            let (lx, ly) = (x + a.cos() * d * 1.7, y + a.sin() * d * 0.75);
            if ly < self.pot_top() as f32 - 1.0 && ly > 0.0 {
                let ch = *self.rng.pick(&['&', '%', '@', '*', '&']);
                self.leaves.push(Leaf { x: lx, y: ly, ch, kind: 0, vy: 0.0, sway: self.rng.range(0.0, 6.3) });
            }
        }
    }

    fn leaf_color(&self, l: &Leaf, cx: &Ctx, bloom: f32) -> Rgb {
        let c = cx.colors;
        let green = if l.kind % 2 == 0 { c.green } else { mix(c.green, c.yellow, 0.3) };
        let flower = match self.season {
            0 => if l.sway > 3.0 { c.pink } else { mix(c.pink, c.white, 0.5) },
            1 => mix(c.green, c.cyan, 0.3),
            _ => if l.sway > 3.0 { c.orange } else { c.red },
        };
        mix(green, flower, bloom)
    }
}

impl Scene for Bonsai {
    fn resize(&mut self, w: usize, h: usize, cx: &mut Ctx) {
        self.w = w;
        self.h = h;
        self.restart(cx);
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let t = cx.t as f32;
        let bark = mix(c.orange, c.bg, 0.35);
        match self.phase {
            Phase::Growing => {
                self.grow();
                self.grow();
            }
            Phase::Blooming(n) => self.phase = if n > 160 { Phase::Falling(0) } else { Phase::Blooming(n + 1) },
            Phase::Falling(n) => {
                // Les feuilles tombent une à une en se balançant.
                let ground = self.pot_top() as f32 + 1.0;
                for (i, l) in self.leaves.iter_mut().enumerate() {
                    if l.vy == 0.0 && cx.rng.chance(0.015) && (i + n as usize) % 2 == 0 {
                        l.vy = cx.rng.range(0.08, 0.2);
                    }
                    if l.vy > 0.0 {
                        l.y += l.vy;
                        l.x += (t * 0.1 + l.sway).sin() * 0.3;
                    }
                }
                self.leaves.retain(|l| l.y < ground + 2.0);
                if self.leaves.is_empty() || n > 900 {
                    self.restart(cx);
                } else {
                    self.phase = Phase::Falling(n + 1);
                }
            }
        }
        for y in 0..self.h {
            for x in 0..self.w {
                if let Some((ch, thick)) = self.wood[y * self.w + x] {
                    cv.set(x as i32, y as i32, ch, if thick { bark } else { mix(bark, c.yellow, 0.2) });
                }
            }
        }
        let bloom = match self.phase {
            Phase::Growing => 0.0,
            Phase::Blooming(n) => (n as f32 / 80.0).min(1.0),
            Phase::Falling(_) => 1.0,
        };
        for l in &self.leaves {
            let col = self.leaf_color(l, cx, bloom);
            let ch = if bloom > 0.5 && self.season != 1 { if l.vy > 0.0 { '.' } else { '*' } } else { l.ch };
            cv.plot(l.x, l.y, ch, col);
        }
        // Le pot.
        let pw = (self.w as i32 / 4).clamp(10, 40);
        let px = self.w as i32 / 2 - pw / 2;
        let y = self.pot_top();
        let rim = format!(":{}:", "_".repeat(pw as usize - 2));
        cv.text(px, y, &rim, c.muted);
        let body = format!("\\{}/", " ".repeat(pw as usize - 2));
        cv.sprite(px, y + 1, &body, c.muted);
        cv.text(px + 1, y + 1, &"░".repeat(pw as usize - 2), c.fade(c.orange, 0.4));
        let foot = format!(" (_{}_) ", "_".repeat((pw as usize).saturating_sub(8)));
        cv.text(px, y + 2, &foot, c.muted);
        if let Some(s) = self.seed {
            cv.text(1, 0, &format!("graine {s}"), c.dim);
        }
        let _ = t;
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Char('r') => {
                self.seed = None;
                self.restart(cx);
            }
            Key::Char('s') => {
                self.season = (self.season + 1) % SEASONS.len();
                cx.say(SEASONS[self.season][0]);
            }
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        60
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("r", "un autre arbre"), ("s", "saison")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aebonsai", USAGE);
    let seed = a.value(&["--graine", "--seed", "-g"]).and_then(|v| v.parse::<u64>().ok());
    let season = a.choice(&["--saison", "--season"], &SEASONS).unwrap_or(0);
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aebonsai", speed, Bonsai::new(seed, season))
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_cli::scene::Colors;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(|| Bonsai::new(None, 0));
        scene::smoke(|| Bonsai::new(Some(7), 2));
    }

    #[test]
    fn a_tree_finishes_growing_and_the_seed_repeats() {
        let grow = |seed| {
            let mut cx = Ctx::new(Colors::fallback(), 3);
            let mut b = Bonsai::new(Some(seed), 0);
            b.resize(100, 40, &mut cx);
            let mut cv = Canvas::new(100, 40);
            for _ in 0..600 {
                if b.phase != Phase::Growing {
                    break;
                }
                cv.clear();
                b.tick(&mut cv, &mut cx);
            }
            assert!(b.phase != Phase::Growing);
            assert!(!b.leaves.is_empty());
            cv.plain()
        };
        assert_eq!(grow(3), grow(3));
        assert_ne!(grow(3), grow(4));
    }
}
