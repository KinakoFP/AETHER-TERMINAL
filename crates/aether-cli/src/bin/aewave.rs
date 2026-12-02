//! `aewave` : la houle au coucher du soleil, un bateau qui tangue.
//!
//! ```text
//! aewave            coucher de soleil
//! aewave --nuit     sous la lune
//! aewave --reseau   la houle suit le trafic réseau
//! ```
//!
//! Touches : ↑ ↓ houle, s soleil / lune, Espace pause, q quitter.

use aether_cli::scene::{self, ramp, Args, Canvas, Ctx, Key, Rgb, Scene};
use std::process::ExitCode;
use std::time::Instant;
use sysinfo::Networks;

const USAGE: &str = "usage : aewave [--nuit] [--reseau] [--speed 1-5]";

struct Wave {
    w: usize,
    h: usize,
    swell: f32,
    night: bool,
    net: Option<(Networks, Instant, f32)>,
    birds: Vec<(f32, f32, f32)>,
}

impl Wave {
    fn new(night: bool, net: bool) -> Self {
        Wave { w: 0, h: 0, swell: 1.0, night, net: net.then(|| (Networks::new_with_refreshed_list(), Instant::now(), 0.0)), birds: Vec::new() }
    }

    fn horizon(&self) -> f32 {
        self.h as f32 * 0.52
    }

    /// Hauteur de la surface à la colonne `x`.
    fn surface(&self, x: f32, t: f32, swell: f32) -> f32 {
        let a = (self.h as f32 / 16.0).clamp(0.6, 3.0) * swell;
        self.horizon() + 1.0 + (x * 0.16 + t * 0.09).sin() * a * 0.6 + (x * 0.05 - t * 0.05).sin() * a * 0.5 + (x * 0.31 + t * 0.17).sin() * a * 0.15
    }
}

impl Scene for Wave {
    fn resize(&mut self, w: usize, h: usize, cx: &mut Ctx) {
        self.w = w;
        self.h = h;
        self.birds = (0..3).map(|_| (cx.rng.range(0.0, w as f32), cx.rng.range(1.0, h as f32 * 0.3), cx.rng.range(0.0, 6.3))).collect();
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let t = cx.t as f32;
        let mut swell = self.swell;
        if let Some((nets, at, level)) = &mut self.net {
            if at.elapsed().as_millis() > 1000 {
                nets.refresh(true);
                let bytes: u64 = nets.values().map(|n| n.received() + n.transmitted()).sum();
                // 0 à 1 : jusqu'à 5 Mo/s environ.
                let target = (bytes as f32 / at.elapsed().as_secs_f32() / 5_000_000.0).min(1.0);
                *level += (target - *level) * 0.5;
                *at = Instant::now();
            }
            swell *= 0.4 + *level * 2.2;
        }
        let (w, h) = (self.w as f32, self.h as f32);
        let horizon = self.horizon();
        // L'astre, coupé en bandes comme sur les affiches synthwave.
        let (sx, sy) = (w * 0.5, horizon - h * 0.1);
        let r = (h * 0.22).max(2.0);
        let sun: [Rgb; 4] = if self.night { [c.white, c.fg, c.muted, c.muted] } else { [c.yellow, c.orange, c.red, c.pink] };
        for y in (sy - r) as i32..=(horizon as i32) {
            for x in (sx - r * 2.0) as i32..=(sx + r * 2.0) as i32 {
                let (dx, dy) = ((x as f32 - sx) / 2.0, y as f32 - sy);
                if dx * dx + dy * dy > r * r {
                    continue;
                }
                let k = ((y as f32 - (sy - r)) / (r * 2.0)).clamp(0.0, 1.0);
                // Les bandes s'élargissent vers le bas.
                let band = !self.night && k > 0.45 && ((y as f32 - sy) as i32) % 3 == 0;
                if !band {
                    cv.set(x, y, '█', ramp(&sun, k));
                }
            }
        }
        if self.night {
            for i in 0..(self.w * self.h / 70) {
                let (x, y) = ((i * 37) % self.w, (i * 13) % (horizon as usize).max(1));
                if ((t * 0.05) + i as f32).sin() > -0.2 && cv.is_empty(x as i32, y as i32) {
                    cv.set(x as i32, y as i32, '.', c.muted);
                }
            }
        }
        for b in &mut self.birds {
            b.0 = (b.0 + 0.12) % (w + 4.0);
            if !self.night {
                cv.plot(b.0, b.1 + (t * 0.03 + b.2).sin(), if (t as i32 / 6 + b.2 as i32) % 2 == 0 { 'v' } else { '-' }, c.dim);
            }
        }
        let deep = [c.blue, c.fade(c.blue, 0.65), c.fade(c.blue, 0.35)];
        for x in 0..self.w {
            let top = self.surface(x as f32, t, swell).round() as i32;
            for y in top..self.h as i32 {
                let d = y - top;
                let glint = (x as f32 - sx).abs() < r * 1.6 - d as f32 * 0.8 && (x as i32 + y + cx.t as i32 / 2) % 3 == 0;
                let (ch, col) = if d == 0 {
                    ('~', c.fg)
                } else if glint {
                    ('-', if self.night { c.fg } else { c.orange })
                } else if d < 3 {
                    ('≈', deep[0])
                } else if d < 6 {
                    ('~', deep[1])
                } else {
                    ('·', deep[2])
                };
                cv.set(x as i32, y, ch, col);
            }
        }
        // Le bateau suit la vague et penche avec elle.
        let bx = w * 0.72;
        let by = self.surface(bx + 2.0, t, swell).round() - 1.0;
        let tilt = self.surface(bx + 4.0, t, swell) - self.surface(bx, t, swell);
        cv.text(bx as i32, by as i32, "\\___/", c.muted);
        cv.plot(bx + 2.0, by - 1.0, '|', c.fg);
        cv.plot(bx + 2.0, by - 2.0, '|', c.fg);
        cv.plot(bx + if tilt > 0.0 { 3.0 } else { 1.0 }, by - 2.0, if tilt > 0.0 { '\\' } else { '/' }, c.white);
        cv.plot(bx + 2.0, by - 3.0, '>', c.red);
        if let Some((_, _, level)) = &self.net {
            cv.text(1, self.h as i32 - 1, &format!(" réseau {:>3.0} % ", level * 100.0), c.fg);
        }
    }

    fn key(&mut self, k: Key, _cx: &mut Ctx) -> bool {
        match k {
            Key::Up => self.swell = (self.swell + 0.2).min(3.0),
            Key::Down => self.swell = (self.swell - 0.2).max(0.2),
            Key::Char('s') => self.night = !self.night,
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        70
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("↑ ↓", "houle"), ("s", "soleil / lune")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aewave", USAGE);
    let night = a.flag(&["--nuit", "--night", "-n"]);
    let net = a.flag(&["--reseau", "--réseau", "--net"]);
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aewave", speed, Wave::new(night, net))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(|| Wave::new(false, false));
        scene::smoke(|| Wave::new(true, false));
    }
}
