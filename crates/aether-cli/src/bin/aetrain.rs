//! `aetrain` : un train traverse la campagne, du jour à la nuit. Les poteaux
//! défilent, la fumée s'étire, les fenêtres s'allument au crépuscule.
//!
//! ```text
//! aetrain             le temps passe tout seul
//! aetrain --nuit      départ de nuit
//! aetrain --wagons 3  de 1 à 20 (par défaut : toute la largeur)
//! ```
//!
//! Touches : ← → vitesse du train, n avancer l'heure, Espace pause, q quitter.

use aether_cli::scene::{self, fbm, mix, Args, Canvas, Ctx, Key, Rgb, Scene};
use std::process::ExitCode;

const USAGE: &str = "usage : aetrain [--nuit] [--wagons 1-20] [--speed 1-5]";

const LOCO: [&str; 4] = ["   ▐▌     ┌──┐", " ▄▄██▄▄▄▄▄│▫ │", "█████████████▌", " o-o-o    o-o "];
const WAGON: [&str; 3] = ["┌──────────┐", "│▫ ▫ ▫ ▫ ▫ │", "└o-o────o-o┘"];

struct Train {
    w: usize,
    h: usize,
    /// 0 à 1 : minuit, midi à 0,5.
    clock: f32,
    pos: f32,
    pace: f32,
    wagons: Option<usize>,
    smoke: Vec<(f32, f32, f32)>,
    stars: Vec<(i32, i32)>,
}

impl Train {
    fn new(night: bool, wagons: Option<usize>) -> Self {
        Train { w: 0, h: 0, clock: if night { 0.95 } else { 0.35 }, pos: 0.0, pace: 1.0, wagons, smoke: Vec::new(), stars: Vec::new() }
    }

    /// 0 la nuit, 1 en plein jour.
    fn daylight(&self) -> f32 {
        let a = (self.clock - 0.25) * std::f32::consts::TAU;
        (a.sin() * 1.6 + 0.3).clamp(0.0, 1.0)
    }
}

impl Scene for Train {
    fn resize(&mut self, w: usize, h: usize, cx: &mut Ctx) {
        self.w = w;
        self.h = h;
        self.stars = (0..(w * h / 40).max(5)).map(|_| (cx.rng.below(w) as i32, cx.rng.below(h * 2 / 2 + 1) as i32)).collect();
        self.smoke.clear();
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let t = cx.t as f32;
        self.clock = (self.clock + 0.0004).fract();
        self.pos += self.pace;
        let day = self.daylight();
        let dusk = 1.0 - (day * 2.0 - 1.0).abs();
        let (w, h) = (self.w as f32, self.h as i32);
        let ph = h * 2;
        let rail = h - 2;
        let sky_top = mix(c.bg, mix(c.blue, c.white, 0.1), day * 0.8);
        let sky_low = mix(mix(c.bg, c.blue, 0.25), mix(c.cyan, c.white, 0.5), day);
        let sky_low = mix(sky_low, c.orange, dusk * 0.6);
        for py in 0..ph {
            let col = mix(sky_top, sky_low, py as f32 / ph as f32);
            for x in 0..self.w as i32 {
                cv.pixel(x, py, col);
            }
        }
        if day < 0.4 {
            for &(x, y) in &self.stars {
                cv.pixel(x, y, mix(sky_top, c.white, (0.4 - day) * 2.0));
            }
        }
        // Le soleil (ou la lune) traverse le ciel.
        let a = self.clock * std::f32::consts::TAU;
        let (bx, by) = (w * 0.5 - a.sin() * w * 0.42, ph as f32 * 0.55 + a.cos() * ph as f32 * 0.45);
        let night_body = (bx, ph as f32 * 0.55 - a.cos() * ph as f32 * 0.45);
        cv.pdisk(bx, by, (h as f32 * 0.12).max(1.5), mix(c.yellow, c.orange, dusk));
        cv.pdisk(w - night_body.0, night_body.1, (h as f32 * 0.09).max(1.2), mix(c.white, c.bg, 0.1));
        // Montagnes lointaines puis collines.
        let shade = |near: f32| -> Rgb { mix(mix(sky_low, c.bg, 0.2), mix(c.green, c.bg, 0.55 + (1.0 - day) * 0.35), near) };
        for x in 0..self.w as i32 {
            let fx = x as f32;
            let far = ph as f32 * 0.55 - fbm((fx + self.pos * 0.05) * 0.02, 1.0, 4, 3) * ph as f32 * 0.35;
            let mid = ph as f32 * 0.7 - fbm((fx + self.pos * 0.2) * 0.03, 5.0, 3, 4) * ph as f32 * 0.25;
            for py in far.max(0.0) as i32..ph {
                cv.pixel(x, py, if (py as f32) < mid { shade(0.35) } else { shade(0.7) });
            }
        }
        // Le talus et les rails.
        for x in 0..self.w as i32 {
            for py in (rail * 2 - 1)..ph {
                cv.pixel(x, py, mix(c.fade(c.orange, 0.35), c.bg, 1.0 - day * 0.6));
            }
            cv.set(x, rail, '═', c.muted);
            let sleeper = ((x as f32 + self.pos * 1.5) as i32).rem_euclid(3) == 0;
            cv.set(x, rail + 1, if sleeper { '╨' } else { '▀' }, mix(c.orange, c.bg, 0.5));
        }
        // Le train, la locomotive à droite.
        let lit = day < 0.45;
        let window = if lit { c.yellow } else { mix(c.blue, c.white, 0.3) };
        let lx = (w * 0.66) as i32;
        let top = rail - 4;
        let wheel = if (self.pos as i32 / 2) % 2 == 0 { 'o' } else { 'O' };
        for (i, row) in LOCO.iter().enumerate() {
            for (k, ch) in row.chars().enumerate() {
                if ch == ' ' {
                    continue;
                }
                let (x, y) = (lx + k as i32, top + i as i32);
                let col = match ch {
                    '▫' => window,
                    'o' => c.muted,
                    '▐' | '▌' if i == 0 => c.muted,
                    _ => if i == 0 || (i == 1 && k > 9) { c.fg } else { c.red },
                };
                cv.set(x, y, if ch == 'o' { wheel } else { ch }, col);
            }
        }
        // Phare.
        if lit {
            for d in 1..8 {
                cv.set(lx + 13 + d, top + 2, '·', c.fade(c.yellow, 1.0 - d as f32 / 8.0));
            }
        }
        let bodies = [c.blue, c.green, c.accent, c.cyan];
        let count = self.wagons.unwrap_or(usize::MAX);
        let mut x = lx - 13;
        let mut n = 0;
        while x > -13 && n < count {
            let col = bodies[n % bodies.len()];
            for (i, row) in WAGON.iter().enumerate() {
                for (k, ch) in row.chars().enumerate() {
                    let (cxp, cyp) = (x + k as i32, top + 1 + i as i32);
                    cv.back(cxp, cyp, mix(c.bg, col, 0.18));
                    if ch == ' ' {
                        continue;
                    }
                    let (ch, cc) = match ch {
                        '▫' => ('▪', window),
                        'o' => (wheel, c.muted),
                        _ => (ch, col),
                    };
                    cv.set(cxp, cyp, ch, cc);
                }
            }
            cv.set(x + 12, top + 3, '-', c.muted);
            x -= 13;
            n += 1;
        }
        // Poteaux télégraphiques et fils qui défilent vite.
        let spacing = 34.0;
        let off = (self.pos * 2.2) % spacing;
        let pole_top = (rail - 7).max(1);
        let mut k = -1.0;
        while k * spacing - off < w + spacing {
            let px = k * spacing - off;
            for y in pole_top..rail {
                cv.set(px as i32, y, '│', mix(c.orange, c.bg, 0.45));
            }
            cv.set(px as i32 - 1, pole_top, '─', mix(c.orange, c.bg, 0.45));
            cv.set(px as i32 + 1, pole_top, '─', mix(c.orange, c.bg, 0.45));
            for j in 0..spacing as i32 {
                let u = j as f32 / spacing;
                let sag = 4.0 * u * (1.0 - u) * 1.6;
                cv.pixel(px as i32 + j, pole_top * 2 + 1 + sag as i32, c.dim);
            }
            k += 1.0;
        }
        // La fumée.
        if cx.t % 3 == 0 && self.pace > 0.0 {
            self.smoke.push(((lx + 4) as f32, (top - 1) as f32, 0.0));
        }
        for s in &mut self.smoke {
            s.0 -= 0.35 * self.pace + 0.1;
            s.1 -= 0.12 + (t * 0.1 + s.2).sin() * 0.03;
            s.2 += 1.0;
        }
        self.smoke.retain(|s| s.2 < 70.0 && s.0 > -2.0 && s.1 > -1.0);
        for s in &self.smoke {
            let age = s.2 / 70.0;
            let ch = if age < 0.2 { '°' } else if age < 0.5 { 'o' } else { 'O' };
            cv.plot(s.0, s.1, ch, mix(c.white, sky_low, age));
        }
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Left => self.pace = (self.pace - 0.25).max(0.0),
            Key::Right => self.pace = (self.pace + 0.25).min(4.0),
            Key::Char('n') => {
                self.clock = (self.clock + 0.125).fract();
                let hour = (self.clock * 24.0) as u32;
                cx.say(format!("{hour} h"));
            }
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        60
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("← →", "vitesse du train"), ("n", "avancer l'heure")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aetrain", USAGE);
    let night = a.flag(&["--nuit", "--night", "-n"]);
    let wagons = a.value(&["--wagons", "-w"]).map(|v| v.parse::<usize>().ok().filter(|n| (1..=20).contains(n)));
    let speed = a.speed();
    if let Some(None) = wagons {
        eprintln!("aetrain : --wagons : un nombre de 1 à 20");
        return ExitCode::from(2);
    }
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aetrain", speed, Train::new(night, wagons.flatten()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(|| Train::new(false, None));
        scene::smoke(|| Train::new(true, Some(2)));
    }

    #[test]
    fn sprites_are_aligned() {
        assert!(LOCO.iter().all(|r| r.chars().count() == 14));
        assert!(WAGON.iter().all(|r| r.chars().count() == 12));
    }

    #[test]
    fn day_and_night() {
        assert!(Train::new(false, None).daylight() > 0.8);
        assert!(Train::new(true, None).daylight() < 0.1);
    }
}
