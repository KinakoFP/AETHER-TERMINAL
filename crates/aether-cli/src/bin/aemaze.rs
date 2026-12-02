//! `aemaze` : un labyrinthe se creuse sous nos yeux, puis le chemin de
//! sortie se trace tout seul. Ou on le résout soi-même, chronomètre compris.
//!
//! ```text
//! aemaze                    exploration en profondeur
//! aemaze --algo prim        profondeur, prim
//! aemaze --jouer            à vous de trouver la sortie
//! ```
//!
//! Touches : p jouer / regarder, flèches (en jeu), a algorithme, r nouveau,
//! Espace pause, q quitter.

use aether_cli::scene::{self, Args, Canvas, Ctx, Key, Scene};
use std::collections::VecDeque;
use std::process::ExitCode;
use std::time::Instant;

const USAGE: &str = "usage : aemaze [--algo profondeur|prim] [--jouer] [--speed 1-5]";
const ALGOS: [&[&str]; 2] = [&["profondeur", "dfs"], &["prim"]];

#[derive(PartialEq)]
enum Phase {
    Carve,
    Solve,
    Hold(u32),
}

struct Maze {
    w: usize,
    h: usize,
    /// Grille de murs : `gw` × `gh`, vrai = mur.
    gw: usize,
    gh: usize,
    wall: Vec<bool>,
    seen: Vec<bool>,
    stack: Vec<(usize, usize)>,
    frontier: Vec<(usize, usize, usize, usize)>,
    head: Option<(usize, usize)>,
    algo: usize,
    phase: Phase,
    path: Vec<usize>,
    shown: usize,
    play: bool,
    player: usize,
    trail: Vec<usize>,
    started: Option<Instant>,
    won: Option<f32>,
}

impl Maze {
    fn new(algo: usize, play: bool) -> Self {
        Maze {
            w: 0,
            h: 0,
            gw: 0,
            gh: 0,
            wall: Vec::new(),
            seen: Vec::new(),
            stack: Vec::new(),
            frontier: Vec::new(),
            head: None,
            algo,
            phase: Phase::Carve,
            path: Vec::new(),
            shown: 0,
            play,
            player: 0,
            trail: Vec::new(),
            started: None,
            won: None,
        }
    }

    fn mw(&self) -> usize {
        (self.gw - 1) / 2
    }

    fn mh(&self) -> usize {
        (self.gh - 1) / 2
    }

    fn open(&mut self, cx: usize, cy: usize) {
        self.wall[(2 * cy + 1) * self.gw + 2 * cx + 1] = false;
        let mw = self.mw();
        self.seen[cy * mw + cx] = true;
    }

    fn neighbours(&self, x: usize, y: usize) -> Vec<(usize, usize)> {
        let mut v = Vec::with_capacity(4);
        if x > 0 {
            v.push((x - 1, y));
        }
        if y > 0 {
            v.push((x, y - 1));
        }
        if x + 1 < self.mw() {
            v.push((x + 1, y));
        }
        if y + 1 < self.mh() {
            v.push((x, y + 1));
        }
        v
    }

    fn add_frontier(&mut self, x: usize, y: usize) {
        for (nx, ny) in self.neighbours(x, y) {
            if !self.seen[ny * self.mw() + nx] {
                self.frontier.push((x, y, nx, ny));
            }
        }
    }

    fn reset(&mut self) {
        self.gw = if self.w % 2 == 0 { self.w - 1 } else { self.w }.max(5);
        let usable = self.h.saturating_sub(1).max(5);
        self.gh = if usable % 2 == 0 { usable - 1 } else { usable };
        self.wall = vec![true; self.gw * self.gh];
        self.seen = vec![false; self.mw() * self.mh()];
        self.stack.clear();
        self.frontier.clear();
        self.path.clear();
        self.shown = 0;
        self.trail.clear();
        self.won = None;
        self.started = None;
        self.open(0, 0);
        self.stack.push((0, 0));
        self.add_frontier(0, 0);
        self.head = Some((0, 0));
        self.phase = Phase::Carve;
    }

    /// Un pas de creusement ; faux quand le labyrinthe est fini.
    fn carve(&mut self, cx: &mut Ctx) -> bool {
        if self.algo == 1 {
            while !self.frontier.is_empty() {
                let i = cx.rng.below(self.frontier.len());
                let (x, y, nx, ny) = self.frontier.swap_remove(i);
                if self.seen[ny * self.mw() + nx] {
                    continue;
                }
                self.wall[(y + ny + 1) * self.gw + x + nx + 1] = false;
                self.open(nx, ny);
                self.add_frontier(nx, ny);
                self.head = Some((nx, ny));
                return true;
            }
            return false;
        }
        while let Some(&(x, y)) = self.stack.last() {
            let free: Vec<(usize, usize)> = self.neighbours(x, y).into_iter().filter(|&(nx, ny)| !self.seen[ny * self.mw() + nx]).collect();
            if free.is_empty() {
                self.stack.pop();
                continue;
            }
            let (nx, ny) = free[cx.rng.below(free.len())];
            self.wall[(y + ny + 1) * self.gw + x + nx + 1] = false;
            self.open(nx, ny);
            self.stack.push((nx, ny));
            self.head = Some((nx, ny));
            return true;
        }
        false
    }

    fn start(&self) -> usize {
        self.gw + 1
    }

    fn exit(&self) -> usize {
        (self.gh - 2) * self.gw + self.gw - 2
    }

    fn solve(&mut self) {
        let (s, e) = (self.start(), self.exit());
        let mut prev = vec![usize::MAX; self.wall.len()];
        prev[s] = s;
        let mut q = VecDeque::from([s]);
        while let Some(c) = q.pop_front() {
            if c == e {
                break;
            }
            for n in [c + 1, c - 1, c + self.gw, c - self.gw] {
                if n < self.wall.len() && !self.wall[n] && prev[n] == usize::MAX {
                    prev[n] = c;
                    q.push_back(n);
                }
            }
        }
        let mut path = vec![e];
        let mut c = e;
        while c != s && prev[c] != usize::MAX {
            c = prev[c];
            path.push(c);
        }
        path.reverse();
        self.path = path;
    }

    fn try_move(&mut self, d: isize) {
        let n = self.player as isize + d;
        if n < 0 || n as usize >= self.wall.len() || self.wall[n as usize] || self.won.is_some() {
            return;
        }
        self.started.get_or_insert_with(Instant::now);
        self.player = n as usize;
        self.trail.push(self.player);
        if self.player == self.exit() {
            self.won = Some(self.started.map(|s| s.elapsed().as_secs_f32()).unwrap_or(0.0));
        }
    }
}

impl Scene for Maze {
    fn resize(&mut self, w: usize, h: usize, _cx: &mut Ctx) {
        self.w = w;
        self.h = h;
        self.reset();
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        match self.phase {
            Phase::Carve => {
                // Environ six secondes de creusement, quelle que soit la taille.
                let per = (self.seen.len() / 140).max(1);
                for _ in 0..per {
                    if !self.carve(cx) {
                        self.solve();
                        self.head = None;
                        self.player = self.start();
                        self.phase = Phase::Solve;
                        break;
                    }
                }
            }
            Phase::Solve if !self.play => {
                self.shown = (self.shown + (self.path.len() / 90).max(2)).min(self.path.len());
                if self.shown == self.path.len() {
                    self.phase = Phase::Hold(0);
                }
            }
            Phase::Hold(n) => {
                if n > 70 {
                    self.reset();
                } else {
                    self.phase = Phase::Hold(n + 1);
                }
            }
            _ => {}
        }
        for y in 0..self.gh {
            for x in 0..self.gw {
                if self.wall[y * self.gw + x] {
                    cv.set(x as i32, y as i32, '█', c.dim);
                }
            }
        }
        let at = |cv: &mut Canvas, i: usize, ch: char, col| cv.set((i % self.gw) as i32, (i / self.gw) as i32, ch, col);
        at(cv, self.exit(), '▓', c.green);
        if let Some((x, y)) = self.head {
            cv.set(2 * x as i32 + 1, 2 * y as i32 + 1, '@', c.orange);
        }
        if self.play && self.phase != Phase::Carve {
            for &i in &self.trail {
                at(cv, i, '·', c.accent);
            }
            at(cv, self.player, '@', c.yellow);
            let status = match (self.won, self.started) {
                (Some(t), _) => format!(" sorti en {:.1} s · r pour un autre ", t).replace('.', ","),
                (None, Some(s)) => format!(" {:.1} s ", s.elapsed().as_secs_f32()).replace('.', ","),
                (None, None) => " flèches pour avancer, sortie en bas à droite ".to_string(),
            };
            cv.text(1, self.h as i32 - 1, &status, c.fg);
        } else {
            for (j, &i) in self.path.iter().take(self.shown).enumerate() {
                let last = j + 1 == self.shown && self.phase == Phase::Solve;
                at(cv, i, if last { '@' } else { '•' }, if last { c.yellow } else { c.green });
            }
        }
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        let gw = self.gw as isize;
        match k {
            Key::Char('p') => {
                self.play = !self.play;
                self.player = self.start();
                self.trail.clear();
                self.started = None;
                self.won = None;
                if self.play && matches!(self.phase, Phase::Hold(_)) {
                    self.phase = Phase::Solve;
                }
                cx.say(if self.play { "à vous de jouer" } else { "résolution automatique" });
            }
            Key::Char('a') => {
                self.algo = (self.algo + 1) % ALGOS.len();
                self.reset();
                cx.say(ALGOS[self.algo][0]);
            }
            Key::Char('r') => self.reset(),
            Key::Up if self.play => self.try_move(-gw),
            Key::Down if self.play => self.try_move(gw),
            Key::Left if self.play => self.try_move(-1),
            Key::Right if self.play => self.try_move(1),
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        40
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("p", "jouer / regarder"), ("flèches", "avancer (en jeu)"), ("a", "algorithme"), ("r", "nouveau labyrinthe")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aemaze", USAGE);
    let algo = a.choice(&["--algo", "-a"], &ALGOS).unwrap_or(0);
    let play = a.flag(&["--jouer", "--play", "-p"]);
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aemaze", speed, Maze::new(algo, play))
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_cli::scene::Colors;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(|| Maze::new(0, false));
        scene::smoke(|| Maze::new(1, true));
    }

    #[test]
    fn every_maze_has_a_way_out() {
        for algo in 0..2 {
            let mut cx = Ctx::new(Colors::fallback(), 3);
            let mut m = Maze::new(algo, false);
            m.resize(41, 21, &mut cx);
            while m.carve(&mut cx) {}
            assert!(m.seen.iter().all(|s| *s), "toutes les cases sont creusées");
            m.solve();
            assert_eq!(m.path.first(), Some(&m.start()));
            assert_eq!(m.path.last(), Some(&m.exit()));
        }
    }
}
