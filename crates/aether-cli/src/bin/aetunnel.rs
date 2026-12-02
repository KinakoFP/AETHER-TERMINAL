//! `aetunnel` : on avance dans un tunnel qui tourne sur lui-même.
//!
//! ```text
//! aetunnel                 damier
//! aetunnel --motif anneaux damier, anneaux, rayures
//! ```
//!
//! Touches : ← → torsion, ↑ ↓ vitesse d'avance, m motif, Espace pause,
//! q quitter.

use aether_cli::scene::{self, Args, Canvas, Ctx, Key, Scene};
use std::process::ExitCode;

const USAGE: &str = "usage : aetunnel [--motif damier|anneaux|rayures] [--speed 1-5]";
const MOTIFS: [&[&str]; 3] = [&["damier", "checker"], &["anneaux", "rings"], &["rayures", "stripes"]];

struct Tunnel {
    w: usize,
    h: usize,
    motif: usize,
    twist: f32,
    advance: f32,
    depth: f32,
    turn: f32,
}

impl Tunnel {
    fn new(motif: usize) -> Self {
        Tunnel { w: 0, h: 0, motif, twist: 0.4, advance: 1.6, depth: 0.0, turn: 0.0 }
    }
}

impl Scene for Tunnel {
    fn resize(&mut self, w: usize, h: usize, _cx: &mut Ctx) {
        self.w = w;
        self.h = h;
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let t = cx.t as f32 * 0.06;
        self.depth += self.advance * 0.06;
        self.turn += self.twist * 0.06;
        // Le centre se balade pour donner l'impression de virages.
        let ox = (t * 0.7).sin() * self.w as f32 * 0.1;
        let oy = (t * 0.5).cos() * self.h as f32 * 0.1;
        let scale = self.h as f32 * 0.6;
        let near = [c.fade(c.blue, 0.4), c.blue, c.accent, c.pink];
        let far = [c.bg, c.dim, c.fade(c.muted, 0.7), c.muted];
        for y in 0..self.h {
            for x in 0..self.w {
                let dx = (x as f32 - self.w as f32 / 2.0 - ox) / 2.0;
                let dy = y as f32 - self.h as f32 / 2.0 - oy;
                let d = (dx * dx + dy * dy).sqrt() + 0.001;
                if d < 1.2 {
                    continue;
                }
                let a = dy.atan2(dx);
                let u = scale / d + self.depth;
                let v = a / std::f32::consts::PI * 6.0 + self.turn + 2.0 / d;
                let on = match self.motif {
                    1 => (u.floor() as i64).rem_euclid(2) == 0,
                    2 => (v.floor() as i64).rem_euclid(2) == 0,
                    _ => (u.floor() as i64 + v.floor() as i64).rem_euclid(2) == 0,
                };
                let k = (d / (self.h as f32 * 0.55)).min(1.0);
                let level = ((k * 4.0) as usize).min(3);
                let (ch, col) = if on { (['░', '▒', '▓', '█'][level], near[level]) } else { ('·', far[level]) };
                cv.set(x as i32, y as i32, ch, col);
            }
        }
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Left => self.twist -= 0.2,
            Key::Right => self.twist += 0.2,
            Key::Up => self.advance = (self.advance + 0.4).min(6.0),
            Key::Down => self.advance = (self.advance - 0.4).max(-6.0),
            Key::Char('m') => {
                self.motif = (self.motif + 1) % MOTIFS.len();
                cx.say(MOTIFS[self.motif][0]);
            }
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        50
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("← →", "torsion"), ("↑ ↓", "avancer / reculer"), ("m", "motif")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aetunnel", USAGE);
    let motif = a.choice(&["--motif", "-m"], &MOTIFS).unwrap_or(0);
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aetunnel", speed, Tunnel::new(motif))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        for m in 0..3 {
            scene::smoke(|| Tunnel::new(m));
        }
    }
}
