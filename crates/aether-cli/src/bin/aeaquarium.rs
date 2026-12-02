//! `aeaquarium` : un aquarium vivant. Les poissons nagent entre les algues,
//! viennent manger quand on les nourrit et dorment la nuit.
//!
//! ```text
//! aeaquarium           6 poissons
//! aeaquarium --git     un poisson par commit d'aujourd'hui dans ce dépôt
//! ```
//!
//! Touches : f nourrir, n un poisson de plus, Espace pause, q quitter.

use aether_cli::scene::{self, Args, Canvas, Ctx, Key, Rgb, Scene};
use chrono::Timelike;
use std::process::ExitCode;

const USAGE: &str = "usage : aeaquarium [--git] [--poissons 1-40] [--speed 1-5]";
/// Dessins (vers la droite, vers la gauche).
const KINDS: [(&str, &str); 5] = [("><>", "<><"), ("><(((°>", "<°)))><"), (">=>", "<=<"), ("><((°>", "<°))><"), ("°<", ">°")];

struct Fish {
    x: f32,
    y: f32,
    vx: f32,
    /// Vitesse de promenade.
    cruise: f32,
    kind: usize,
    color: usize,
    phase: f32,
}

struct Food {
    x: f32,
    y: f32,
}

struct Aquarium {
    w: usize,
    h: usize,
    fish: Vec<Fish>,
    count: usize,
    bubbles: Vec<(f32, f32, f32)>,
    weeds: Vec<(i32, i32, f32)>,
    food: Vec<Food>,
    label: Option<String>,
}

/// Nombre de commits d'aujourd'hui dans le dépôt courant.
fn commits_today() -> Option<usize> {
    let out = std::process::Command::new("git").args(["log", "--since=midnight", "--oneline"]).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).lines().count())
}

fn asleep() -> bool {
    let h = chrono::Local::now().hour();
    !(7..23).contains(&h)
}

impl Aquarium {
    fn new(count: usize, label: Option<String>) -> Self {
        Aquarium { w: 0, h: 0, fish: Vec::new(), count, bubbles: Vec::new(), weeds: Vec::new(), food: Vec::new(), label }
    }

    fn fish(&self, cx: &mut Ctx, i: usize) -> Fish {
        let dir = if cx.rng.chance(0.5) { 1.0 } else { -1.0 };
        let cruise = cx.rng.range(0.15, 0.5);
        Fish {
            x: cx.rng.range(0.0, self.w as f32),
            y: cx.rng.range(2.0, (self.h as f32 - 4.0).max(3.0)),
            vx: dir * cruise,
            cruise,
            kind: i % KINDS.len(),
            color: cx.rng.below(6),
            phase: cx.rng.range(0.0, 6.3),
        }
    }
}

impl Scene for Aquarium {
    fn resize(&mut self, w: usize, h: usize, cx: &mut Ctx) {
        self.w = w;
        self.h = h;
        self.fish = (0..self.count).map(|i| self.fish(cx, i)).collect();
        self.weeds = (0..(w / 7).max(2)).map(|_| (cx.rng.below(w) as i32, 2 + cx.rng.below((h / 3).max(2)) as i32, cx.rng.range(0.0, 6.3))).collect();
        self.food.clear();
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let t = cx.t as f32;
        let (w, h) = (self.w as f32, self.h as i32);
        let sleeping = asleep();
        let palette: [Rgb; 6] = [c.orange, c.yellow, c.red, c.blue, c.accent, c.green];
        for x in 0..self.w as i32 {
            cv.set(x, 0, if (x + cx.t as i32 / 3) % 4 == 0 { '~' } else { '-' }, c.fade(c.blue, 0.7));
            cv.set(x, h - 1, ['_', '.', '_', 'o', '_', '_', ','][(x as usize * 7) % 7], c.fade(c.yellow, 0.45));
        }
        // Un coffre au fond, d'où partent les bulles.
        let chest = (self.w as i32 / 3, h - 3);
        cv.sprite(chest.0, chest.1, " _n_ ", c.muted);
        cv.sprite(chest.0, chest.1 + 1, "|_|_|", c.muted);
        for &(x, len, ph) in &self.weeds {
            for k in 0..len {
                let ch = if (t * 0.1 + ph + k as f32 * 0.6).sin() > 0.0 { '(' } else { ')' };
                cv.set(x, h - 2 - k, ch, if k % 2 == 0 { c.green } else { c.fade(c.green, 0.7) });
            }
        }
        if cx.rng.chance(0.15) {
            self.bubbles.push((chest.0 as f32 + 2.0, chest.1 as f32 - 1.0, cx.rng.range(0.2, 0.5)));
        }
        for b in &mut self.bubbles {
            b.1 -= b.2;
            b.0 += (b.1 * 0.8).sin() * 0.15;
            let ch = if b.1 < h as f32 * 0.3 { 'O' } else if b.1 < h as f32 * 0.6 { 'o' } else { '.' };
            cv.plot(b.0, b.1, ch, c.cyan);
        }
        self.bubbles.retain(|b| b.1 > 1.0);
        for f in &mut self.food {
            if f.y < h as f32 - 2.0 {
                f.y += 0.12;
                f.x += (f.y * 2.0).sin() * 0.05;
            }
            cv.plot(f.x, f.y, '·', c.yellow);
        }
        for i in 0..self.fish.len() {
            let f = &mut self.fish[i];
            let art = if f.vx >= 0.0 { KINDS[f.kind].0 } else { KINDS[f.kind].1 };
            let len = art.chars().count() as f32;
            // Le poisson le plus proche de la nourriture y va.
            let target = self.food.iter().enumerate().min_by(|a, b| {
                let da = (a.1.x - f.x).abs() + (a.1.y - f.y).abs() * 2.0;
                let db = (b.1.x - f.x).abs() + (b.1.y - f.y).abs() * 2.0;
                da.total_cmp(&db)
            });
            if let Some((fi, food)) = target {
                let mouth = if f.vx >= 0.0 { f.x + len } else { f.x };
                let dx = food.x - mouth;
                f.vx = (f.vx + dx.signum() * 0.03).clamp(-0.7, 0.7);
                f.y += (food.y - f.y).clamp(-0.25, 0.25);
                if dx.abs() < 1.5 && (food.y - f.y).abs() < 1.0 {
                    self.food.remove(fi);
                }
            } else {
                // Retour à l'allure de promenade (très lente la nuit).
                let speed = if sleeping { 0.05 } else { f.cruise };
                f.vx = f.vx.signum() * (f.vx.abs() + (speed - f.vx.abs()) * 0.05);
            }
            f.x += f.vx;
            if f.x > w + 2.0 {
                f.x = -len;
            } else if f.x < -len - 2.0 {
                f.x = w;
            }
            let y = f.y + if sleeping { 0.0 } else { (t * 0.08 + f.phase).sin() * 0.5 };
            cv.sprite(f.x.round() as i32, y.round() as i32, art, palette[f.color]);
            if sleeping && (t * 0.05 + f.phase).sin() > 0.6 {
                cv.plot(f.x + len / 2.0, y - 1.0, 'z', c.muted);
            }
        }
        if let Some(l) = &self.label {
            cv.text(1, h - 1, l, c.muted);
        }
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Char('f') => {
                let x = cx.rng.range(self.w as f32 * 0.2, self.w as f32 * 0.8);
                for _ in 0..5 {
                    self.food.push(Food { x: x + cx.rng.range(-3.0, 3.0), y: 1.0 + cx.rng.range(0.0, 1.5) });
                }
            }
            Key::Char('n') if self.fish.len() < 60 => {
                let n = self.fish.len();
                let f = self.fish(cx, n);
                self.fish.push(f);
            }
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        80
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("f", "nourrir"), ("n", "un poisson de plus")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aeaquarium", USAGE);
    let git = a.flag(&["--git", "-g"]);
    let count = a.number(&["--poissons", "--fish", "-n"], 1, 40, 6) as usize;
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    let (count, label) = if git {
        match commits_today() {
            Some(n) => (n.clamp(1, 40), Some(format!(" {n} commit{} aujourd'hui ", if n > 1 { "s" } else { "" }))),
            None => {
                eprintln!("aeaquarium : pas de dépôt git ici, {count} poissons");
                (count, None)
            }
        }
    } else {
        (count, None)
    };
    scene::run("aeaquarium", speed, Aquarium::new(count, label))
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_cli::scene::Colors;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(|| Aquarium::new(8, Some("test".into())));
    }

    #[test]
    fn fish_eat_the_food() {
        let mut cx = Ctx::new(Colors::fallback(), 3);
        let mut a = Aquarium::new(6, None);
        a.resize(60, 20, &mut cx);
        a.key(Key::Char('f'), &mut cx);
        assert_eq!(a.food.len(), 5);
        let mut cv = Canvas::new(60, 20);
        for _ in 0..1500 {
            cv.clear();
            a.tick(&mut cv, &mut cx);
        }
        assert!(a.food.len() < 5, "les poissons ont mangé");
    }
}
