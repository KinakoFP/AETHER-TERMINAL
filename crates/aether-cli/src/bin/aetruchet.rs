//! `aetruchet` : des tuiles de Truchet. Chaque tuile porte deux quarts de
//! cercle ; mises côte à côte, elles tracent des chemins sans fin. Les tuiles
//! pivotent une à une et le motif se transforme.
//!
//! ```text
//! aetruchet                  arcs et deux teintes
//! aetruchet --style lignes   diagonales ╱ ╲ (le labyrinthe « 10 PRINT »)
//! ```
//!
//! Touches : s style, ↑ ↓ taille des tuiles, Espace pause, q quitter.

use aether_cli::scene::{self, mix, ramp, Args, Canvas, Ctx, Key, Scene};
use std::process::ExitCode;

const USAGE: &str = "usage : aetruchet [--style arcs|lignes] [--taille 4-16] [--speed 1-5]";
const STYLES: [&[&str]; 2] = [&["arcs"], &["lignes", "lines", "10print"]];

struct Truchet {
    w: usize,
    h: usize,
    style: usize,
    size: usize,
    cols: usize,
    rows: usize,
    /// Orientation de chaque tuile, et progression de sa rotation (0 : immobile).
    tiles: Vec<(bool, f32)>,
}

impl Truchet {
    fn new(style: usize, size: usize) -> Self {
        Truchet { w: 0, h: 0, style, size, cols: 0, rows: 0, tiles: Vec::new() }
    }

    fn layout(&mut self, cx: &mut Ctx) {
        let (cell_w, cell_h) = if self.style == 0 { (self.size, self.size) } else { (1, 1) };
        let ph = if self.style == 0 { self.h * 2 } else { self.h };
        self.cols = self.w.div_ceil(cell_w);
        self.rows = ph.div_ceil(cell_h);
        self.tiles = (0..self.cols * self.rows).map(|_| (cx.rng.chance(0.5), 0.0)).collect();
    }
}

/// Dans une tuile, distance aux deux coins qui portent les arcs.
fn arcs(u: f32, v: f32, flip: bool) -> (f32, f32) {
    if flip {
        ((u - 1.0).hypot(v), u.hypot(v - 1.0))
    } else {
        (u.hypot(v), (u - 1.0).hypot(v - 1.0))
    }
}

impl Scene for Truchet {
    fn resize(&mut self, w: usize, h: usize, cx: &mut Ctx) {
        self.w = w;
        self.h = h;
        self.layout(cx);
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let t = cx.t as f32;
        // Quelques tuiles se mettent à tourner.
        let starts = (self.tiles.len() / 400).max(1);
        for _ in 0..starts {
            if cx.rng.chance(0.7) {
                let i = cx.rng.below(self.tiles.len());
                if self.tiles[i].1 == 0.0 {
                    self.tiles[i].1 = 0.001;
                }
            }
        }
        for tile in &mut self.tiles {
            if tile.1 > 0.0 {
                tile.1 += 0.08;
                if tile.1 >= 1.0 {
                    *tile = (!tile.0, 0.0);
                }
            }
        }
        let hue = [c.accent, c.pink, c.cyan, c.blue, c.accent];
        if self.style == 1 {
            for y in 0..self.h {
                for x in 0..self.w {
                    let (flip, turn) = self.tiles[y * self.cols + x];
                    let ch = if turn > 0.0 && turn < 0.5 { '─' } else if turn >= 0.5 { if flip { '╲' } else { '╱' } } else if flip { '╱' } else { '╲' };
                    let k = ((x as f32 * 0.02 + y as f32 * 0.04 - t * 0.004).rem_euclid(1.0)).min(1.0);
                    let col = if turn > 0.0 { c.white } else { ramp(&hue, k) };
                    cv.set(x as i32, y as i32, ch, col);
                }
            }
            return;
        }
        let s = self.size as f32;
        let fill = [mix(c.bg, c.blue, 0.25), mix(c.bg, c.accent, 0.12)];
        let width = 0.16;
        for py in 0..self.h * 2 {
            for x in 0..self.w {
                let (i, j) = (x / self.size, py / self.size);
                let (flip, turn) = self.tiles[j * self.cols + i];
                let (mut u, mut v) = ((x as f32 + 0.5) / s - i as f32, (py as f32 + 0.5) / s - j as f32);
                if turn > 0.0 {
                    // Rotation d'un quart de tour autour du centre de la tuile.
                    let a = -turn * std::f32::consts::FRAC_PI_2;
                    let (du, dv) = (u - 0.5, v - 0.5);
                    (u, v) = (du * a.cos() - dv * a.sin() + 0.5, du * a.sin() + dv * a.cos() + 0.5);
                }
                let (d1, d2) = arcs(u, v, flip);
                let on_line = (d1 - 0.5).abs() < width || (d2 - 0.5).abs() < width;
                let col = if on_line {
                    let k = ((i as f32 * 0.05 + j as f32 * 0.08 + t * 0.003).rem_euclid(1.0)).min(1.0);
                    let tone = ramp(&hue, k);
                    if turn > 0.0 { mix(tone, c.white, 0.5) } else { tone }
                } else {
                    let inside = d1 < 0.5 || d2 < 0.5;
                    fill[(i + j + flip as usize + inside as usize) % 2]
                };
                cv.pixel(x as i32, py as i32, col);
            }
        }
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Char('s') => {
                self.style = (self.style + 1) % STYLES.len();
                cx.say(STYLES[self.style][0]);
            }
            Key::Up => self.size = (self.size + 2).min(16),
            Key::Down => self.size = self.size.saturating_sub(2).max(4),
            _ => return false,
        }
        self.layout(cx);
        true
    }

    fn frame_ms(&self) -> u64 {
        50
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("s", "arcs / lignes"), ("↑ ↓", "taille des tuiles")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aetruchet", USAGE);
    let style = a.choice(&["--style", "-t"], &STYLES).unwrap_or(0);
    let size = a.number(&["--taille", "--size"], 4, 16, 8) as usize;
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aetruchet", speed, Truchet::new(style, size))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(|| Truchet::new(0, 8));
        scene::smoke(|| Truchet::new(1, 8));
        scene::smoke(|| Truchet::new(0, 4));
    }

    #[test]
    fn arcs_meet_at_edge_midpoints() {
        // Les arcs coupent chaque bord en son milieu : les tuiles se raccordent.
        for flip in [false, true] {
            for (u, v) in [(0.5, 0.0), (0.5, 1.0), (0.0, 0.5), (1.0, 0.5)] {
                let (a, b) = arcs(u, v, flip);
                assert!((a - 0.5).abs() < 1e-6 || (b - 0.5).abs() < 1e-6);
            }
        }
    }
}
