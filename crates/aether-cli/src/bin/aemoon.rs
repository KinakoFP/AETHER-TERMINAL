//! `aemoon` : la Lune dans sa vraie phase du jour, calculée hors ligne.
//!
//! ```text
//! aemoon            la Lune d'aujourd'hui, en grand
//! aemoon --ligne    une ligne de texte (pour aefetch ou un prompt)
//! ```
//!
//! Touches : ← → jour précédent / suivant, t aujourd'hui, m prochaines
//! phases, Espace pause, q quitter.

use aether_cli::scene::{self, Args, Canvas, Ctx, Key, Scene};
use std::process::ExitCode;

const USAGE: &str = "usage : aemoon [--ligne] [--speed 1-5]";
const SYNODIC: f64 = 29.530_588_853;
/// Nouvelle lune de référence : 6 janvier 2000, 18 h 14 UTC (en secondes Unix).
const NEW_MOON_REF: f64 = 947_182_440.0;
const NAMES: [&str; 8] = [
    "Nouvelle lune",
    "Premier croissant",
    "Premier quartier",
    "Gibbeuse croissante",
    "Pleine lune",
    "Gibbeuse décroissante",
    "Dernier quartier",
    "Dernier croissant",
];

fn now_secs() -> f64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

/// Âge de la lune entre 0 (nouvelle) et 1, à l'instant `secs`.
fn phase_at(secs: f64) -> f64 {
    ((secs - NEW_MOON_REF) / 86_400.0 / SYNODIC).rem_euclid(1.0)
}

fn name(p: f64) -> &'static str {
    NAMES[((p * 8.0 + 0.5) as usize) % 8]
}

/// Part éclairée, de 0 à 1.
fn illumination(p: f64) -> f64 {
    (1.0 - (std::f64::consts::TAU * p).cos()) / 2.0
}

/// Date (jour mois) dans `days` jours.
fn date_in(secs: f64, days: f64) -> String {
    let d = chrono::DateTime::from_timestamp((secs + days * 86_400.0) as i64, 0).unwrap_or_default().with_timezone(&chrono::Local);
    const MONTHS: [&str; 12] = ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."];
    use chrono::Datelike;
    format!("{} {}", d.day(), MONTHS[d.month0() as usize])
}

struct Moon {
    w: usize,
    h: usize,
    day: i64,
    upcoming: bool,
    bg: Vec<(i32, i32, f32)>,
    craters: Vec<(f32, f32, f32)>,
}

impl Moon {
    fn new() -> Self {
        Moon {
            w: 0,
            h: 0,
            day: 0,
            upcoming: false,
            bg: Vec::new(),
            craters: vec![(-0.3, -0.35, 0.18), (0.35, 0.2, 0.22), (-0.1, 0.45, 0.14), (0.15, -0.55, 0.1), (-0.55, 0.15, 0.12), (0.5, -0.3, 0.09)],
        }
    }
}

impl Scene for Moon {
    fn resize(&mut self, w: usize, h: usize, cx: &mut Ctx) {
        self.w = w;
        self.h = h;
        self.bg = (0..(w * h / 50).max(6)).map(|_| (cx.rng.below(w) as i32, cx.rng.below(h) as i32, cx.rng.range(0.0, 6.3))).collect();
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let t = cx.t as f32;
        let secs = now_secs() + self.day as f64 * 86_400.0;
        let p = phase_at(secs);
        for &(x, y, k) in &self.bg {
            if (t * 0.06 + k * 3.0).sin() > -0.2 {
                cv.set(x, y, if k > 5.2 { '+' } else { '.' }, if k > 5.2 { c.muted } else { c.dim });
            }
        }
        // La lune à gauche, le texte à droite (ou dessous si l'écran est étroit).
        let side = self.w >= 50;
        let r = if side { (self.h as f32 / 2.0 - 1.0).min(self.w as f32 / 6.0) } else { (self.h as f32 / 2.0 - 4.0).min(self.w as f32 / 4.4) }.max(2.0);
        let (mx, my) = if side { (self.w as f32 * 0.3, self.h as f32 / 2.0 - 0.5) } else { (self.w as f32 / 2.0, r + 0.5) };
        let k = (std::f64::consts::TAU * p).cos() as f32;
        let waxing = p < 0.5;
        for y in 0..self.h as i32 {
            for x in 0..self.w as i32 {
                let nx = (x as f32 - mx) / (r * 2.05);
                let ny = (y as f32 - my) / r;
                let d = nx * nx + ny * ny;
                if d > 1.0 {
                    continue;
                }
                let half = (1.0 - ny * ny).sqrt();
                let lit = if waxing { nx > k * half } else { nx < -k * half };
                let crater = self.craters.iter().any(|&(cx0, cy0, cr)| (nx - cx0).powi(2) + (ny - cy0).powi(2) < cr * cr);
                if lit {
                    let col = if crater { c.muted } else if d > 0.8 { c.fade(c.yellow, 0.8) } else { c.yellow };
                    cv.set(x, y, if crater { '▓' } else { '█' }, col);
                } else {
                    cv.set(x, y, '░', c.dim);
                }
            }
        }
        let (tx, mut ty) = if side { ((mx + r * 2.05 + 6.0) as i32, (self.h as i32 / 2 - 4).max(0)) } else { (2, (my + r + 2.0) as i32) };
        let mut line = |s: &str, col| {
            cv.text(tx, ty, s, col);
            ty += 1;
        };
        line(name(p), c.yellow);
        line("", c.fg);
        line(&format!("éclairée    {:.0} %", illumination(p) * 100.0), c.fg);
        line(&format!("âge         {:.1} j", p * SYNODIC).replace('.', ","), c.fg);
        if self.day != 0 {
            line(&format!("le {}", date_in(now_secs(), self.day as f64)), c.accent);
        }
        line("", c.fg);
        if self.upcoming {
            for (target, label) in [(0.25, "premier quartier"), (0.5, "pleine lune"), (0.75, "dernier quartier"), (1.0, "nouvelle lune")] {
                let days = (target - p).rem_euclid(1.0) * SYNODIC;
                line(&format!("{:<17}{}", label, date_in(secs, days)), c.fg);
            }
        } else {
            line("pleine lune", c.muted);
            line(&date_in(secs, (0.5 - p).rem_euclid(1.0) * SYNODIC), c.accent);
        }
    }

    fn key(&mut self, k: Key, _cx: &mut Ctx) -> bool {
        match k {
            Key::Left => self.day -= 1,
            Key::Right => self.day += 1,
            Key::Char('t') => self.day = 0,
            Key::Char('m') => self.upcoming = !self.upcoming,
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        120
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("← →", "jour précédent / suivant"), ("t", "aujourd'hui"), ("m", "prochaines phases")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aemoon", USAGE);
    let line = a.flag(&["--ligne", "--line", "-l"]);
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    if line {
        let p = phase_at(now_secs());
        println!("{} · {:.0} %", name(p), illumination(p) * 100.0);
        return ExitCode::SUCCESS;
    }
    scene::run("aemoon", speed, Moon::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(Moon::new);
    }

    #[test]
    fn known_phases() {
        // Pleine lune du 13 janvier 2025 à 22 h 27 UTC.
        let full = 1_736_807_220.0;
        assert_eq!(name(phase_at(full)), "Pleine lune");
        assert!(illumination(phase_at(full)) > 0.98);
        // Nouvelle lune du 29 janvier 2025 à 12 h 36 UTC.
        let new = 1_738_154_160.0;
        assert_eq!(name(phase_at(new)), "Nouvelle lune");
        assert!(illumination(phase_at(new)) < 0.02);
    }
}
