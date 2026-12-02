//! `aelife` : le jeu de la vie de Conway. Les cellules changent de couleur
//! en vieillissant ; une colonie qui s'éteint ou se fige repart d'elle-même.
//!
//! ```text
//! aelife                 départ au hasard
//! aelife --graine git    départ tiré du dernier commit du dépôt courant
//! aelife --graine 1234   toujours le même départ
//! ```
//!
//! Touches : clic poser des cellules, g planeur au hasard, r relancer,
//! Espace pause, q quitter.

use aether_cli::scene::{self, Args, Canvas, Ctx, Key, Rng, Scene};
use std::process::ExitCode;

const USAGE: &str = "usage : aelife [--graine git|N] [--densite 5-60] [--speed 1-5]";

struct Life {
    w: usize,
    h: usize,
    /// > 0 : âge d'une cellule vivante ; < 0 : cellule morte récemment.
    cells: Vec<i32>,
    gen: u64,
    history: Vec<usize>,
    seed: u64,
    label: String,
    density: f32,
}

/// Graine tirée du hash du dernier commit (None hors d'un dépôt git).
fn git_seed() -> Option<u64> {
    let out = std::process::Command::new("git").args(["rev-parse", "HEAD"]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let hash = String::from_utf8_lossy(&out.stdout);
    u64::from_str_radix(hash.trim().get(..16)?, 16).ok()
}

impl Life {
    fn new(seed: u64, label: String, density: f32) -> Self {
        Life { w: 0, h: 0, cells: Vec::new(), gen: 0, history: Vec::new(), seed, label, density }
    }

    fn reset(&mut self, seed: u64) {
        let mut r = Rng::seeded(seed);
        self.cells = (0..self.w * self.h).map(|_| if r.chance(self.density) { 1 } else { 0 }).collect();
        self.gen = 0;
        self.history.clear();
    }

    fn step(&mut self) -> usize {
        let (w, h) = (self.w, self.h);
        let mut next = vec![0; w * h];
        let mut alive = 0;
        for y in 0..h {
            for x in 0..w {
                let mut n = 0;
                for dy in [h - 1, 0, 1] {
                    for dx in [w - 1, 0, 1] {
                        if (dx, dy) != (0, 0) && self.cells[((y + dy) % h) * w + (x + dx) % w] > 0 {
                            n += 1;
                        }
                    }
                }
                let i = y * w + x;
                let c = self.cells[i];
                next[i] = if c > 0 {
                    if n == 2 || n == 3 {
                        c + 1
                    } else {
                        -6
                    }
                } else if n == 3 {
                    1
                } else if c < 0 {
                    c + 1
                } else {
                    0
                };
                if next[i] > 0 {
                    alive += 1;
                }
            }
        }
        self.cells = next;
        self.gen += 1;
        alive
    }

    fn glider(&mut self, x: usize, y: usize, flip: bool) {
        let shape = [(1, 0), (2, 1), (0, 2), (1, 2), (2, 2)];
        for (dx, dy) in shape {
            let dx = if flip { 2 - dx } else { dx };
            let i = ((y + dy) % self.h) * self.w + (x + dx) % self.w;
            self.cells[i] = 1;
        }
    }
}

impl Scene for Life {
    fn resize(&mut self, w: usize, h: usize, _cx: &mut Ctx) {
        self.w = w;
        self.h = h;
        self.reset(self.seed);
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        if let Some((x, y)) = cx.click {
            if cv.inside(x, y) {
                self.cells[y as usize * self.w + x as usize] = 1;
            }
        }
        // Une génération toutes les deux images : plus lisible.
        if cx.t % 2 == 0 {
            let alive = self.step();
            self.history.push(alive);
            if self.history.len() > 40 {
                self.history.remove(0);
            }
            let stuck = self.history.len() == 40 && self.history.iter().max().unwrap_or(&0) - self.history.iter().min().unwrap_or(&0) < 4;
            if alive == 0 || stuck || self.gen > 1500 {
                self.seed = cx.rng.next_u64();
                self.label = "hasard".into();
                self.reset(self.seed);
            }
        }
        for y in 0..self.h {
            for x in 0..self.w {
                let v = self.cells[y * self.w + x];
                let (ch, col) = match v {
                    1 => ('■', c.yellow),
                    2..=4 => ('█', c.green),
                    5..=14 => ('█', c.cyan),
                    v if v > 14 => ('█', c.blue),
                    v if v < -3 => ('·', c.muted),
                    v if v < 0 => ('·', c.dim),
                    _ => continue,
                };
                cv.set(x as i32, y as i32, ch, col);
            }
        }
        let label = format!(" génération {} · {} ", self.gen, self.label);
        cv.text(1, self.h as i32 - 1, &label, c.muted);
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Char('r') => {
                self.seed = cx.rng.next_u64();
                self.label = "hasard".into();
                self.reset(self.seed);
            }
            Key::Char('g') => {
                let (x, y) = (cx.rng.below(self.w), cx.rng.below(self.h));
                let flip = cx.rng.chance(0.5);
                self.glider(x, y, flip);
            }
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        55
    }

    fn wants_mouse(&self) -> bool {
        true
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("clic", "poser des cellules"), ("g", "lâcher un planeur"), ("r", "relancer")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aelife", USAGE);
    let seed_arg = a.value(&["--graine", "--seed", "-g"]);
    let density = a.number(&["--densite", "--density", "-d"], 5, 60, 28) as f32 / 100.0;
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    let (seed, label) = match seed_arg.as_deref() {
        Some("git") => match git_seed() {
            Some(s) => (s, "graine du dernier commit".to_string()),
            None => {
                eprintln!("aelife : pas de dépôt git ici, départ au hasard");
                (Rng::from_time().next_u64(), "hasard".to_string())
            }
        },
        Some(n) => match n.parse::<u64>() {
            Ok(s) => (s, format!("graine {s}")),
            Err(_) => {
                eprintln!("aelife : --graine attend git ou un nombre\n{USAGE}");
                return ExitCode::from(2);
            }
        },
        None => (Rng::from_time().next_u64(), "hasard".to_string()),
    };
    scene::run("aelife", speed, Life::new(seed, label, density))
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_cli::scene::Colors;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(|| Life::new(3, "test".into(), 0.3));
    }

    #[test]
    fn blinker_oscillates_and_glider_survives() {
        let mut cx = Ctx::new(Colors::fallback(), 3);
        let mut l = Life::new(0, String::new(), 0.0);
        l.resize(10, 10, &mut cx);
        for x in 3..6 {
            l.cells[5 * 10 + x] = 1;
        }
        assert_eq!(l.step(), 3);
        assert!(l.cells[4 * 10 + 4] > 0 && l.cells[6 * 10 + 4] > 0 && l.cells[5 * 10 + 3] <= 0);
        assert_eq!(l.step(), 3);
        let mut g = Life::new(0, String::new(), 0.0);
        g.resize(12, 12, &mut cx);
        g.glider(1, 1, false);
        for _ in 0..40 {
            assert_eq!(g.step(), 5);
        }
    }
}
