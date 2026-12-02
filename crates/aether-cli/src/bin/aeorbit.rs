//! `aeorbit` : le système solaire en miniature, les planètes à leur place
//! réelle du jour (distances resserrées pour tenir à l'écran).
//!
//! ```text
//! aeorbit             le temps défile, 2 jours par image
//! aeorbit --fixe      position d'aujourd'hui, immobile
//! ```
//!
//! Touches : ← → vitesse du temps (arrière, arrêt, avant), t aujourd'hui,
//! n noms, Espace pause, q quitter.

use aether_cli::scene::{self, Args, Canvas, Ctx, Key, Rgb, Scene};
use std::process::ExitCode;

const USAGE: &str = "usage : aeorbit [--fixe] [--speed 1-5]";

/// Nom, longitude moyenne à J2000 (degrés), période (jours), symbole.
const PLANETS: [(&str, f64, f64, char); 8] = [
    ("Mercure", 252.25, 87.969, '•'),
    ("Vénus", 181.98, 224.701, '●'),
    ("Terre", 100.46, 365.256, '●'),
    ("Mars", 355.45, 686.980, '●'),
    ("Jupiter", 34.40, 4332.59, '◍'),
    ("Saturne", 49.94, 10759.22, '◍'),
    ("Uranus", 313.23, 30688.5, '●'),
    ("Neptune", 304.88, 60182.0, '●'),
];

const RATES: [f64; 9] = [-30.0, -8.0, -2.0, -0.5, 0.0, 0.5, 2.0, 8.0, 30.0];

struct Orbit {
    w: usize,
    h: usize,
    /// Jours écoulés depuis J2000 au lancement.
    today: f64,
    offset: f64,
    rate: usize,
    names: bool,
    bg: Vec<(i32, i32, f32)>,
}

fn days_since_j2000() -> f64 {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0);
    // 2000-01-01 12:00 UTC = 946 728 000 s.
    (now - 946_728_000.0) / 86_400.0
}

/// Longitude moyenne (radians) d'une planète au jour `d` depuis J2000.
fn longitude(i: usize, d: f64) -> f64 {
    let (_, l0, period, _) = PLANETS[i];
    (l0 + 360.0 / period * d).rem_euclid(360.0).to_radians()
}

impl Orbit {
    fn new(fixed: bool) -> Self {
        Orbit { w: 0, h: 0, today: days_since_j2000(), offset: 0.0, rate: if fixed { 4 } else { 6 }, names: false, bg: Vec::new() }
    }

    fn color(&self, i: usize, cx: &Ctx) -> Rgb {
        let c = cx.colors;
        [c.muted, c.orange, c.blue, c.red, c.yellow, c.fade(c.yellow, 0.8), c.cyan, c.blue][i]
    }
}

impl Scene for Orbit {
    fn resize(&mut self, w: usize, h: usize, cx: &mut Ctx) {
        self.w = w;
        self.h = h;
        self.bg = (0..(w * h / 60).max(8)).map(|_| (cx.rng.below(w) as i32, cx.rng.below(h) as i32, cx.rng.range(0.0, 6.3))).collect();
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        self.offset += RATES[self.rate];
        let d = self.today + self.offset;
        let t = cx.t as f32;
        for &(x, y, k) in &self.bg {
            if (t * 0.04 + k * 3.0).sin() > -0.3 {
                cv.set(x, y, '.', c.dim);
            }
        }
        let (cxp, cyp) = (self.w as f32 / 2.0, self.h as f32 / 2.0 - 0.5);
        let rmax = (self.h as f32 / 2.0 - 1.0).min(self.w as f32 / 4.4 - 1.0).max(2.0);
        let radius = |i: usize| rmax * (i as f32 + 1.4) / (PLANETS.len() as f32 + 0.4);
        for i in 0..PLANETS.len() {
            let r = radius(i);
            let steps = (r * 14.0) as usize + 12;
            for s in 0..steps {
                let a = s as f32 / steps as f32 * std::f32::consts::TAU;
                let (x, y) = (cxp + a.cos() * r * 2.2, cyp - a.sin() * r);
                if cv.is_empty(x.round() as i32, y.round() as i32) {
                    cv.plot(x, y, '·', c.fade(c.dim, 0.7));
                }
            }
        }
        cv.text(cxp as i32 - 1, cyp as i32, "(@)", c.yellow);
        if rmax > 5.0 {
            cv.text(cxp as i32 - 1, cyp as i32 - 1, "\\|/", c.orange);
            cv.text(cxp as i32 - 1, cyp as i32 + 1, "/|\\", c.orange);
        }
        for (i, planet) in PLANETS.iter().enumerate() {
            let a = longitude(i, d) as f32;
            let r = radius(i);
            let (x, y) = (cxp + a.cos() * r * 2.2, cyp - a.sin() * r);
            let col = self.color(i, cx);
            cv.plot(x, y, planet.3, col);
            if i == 5 {
                cv.plot(x - 1.0, y, '(', c.muted);
                cv.plot(x + 1.0, y, ')', c.muted);
            }
            if i == 2 {
                // La Lune fait le tour de la Terre en 27,3 jours.
                let m = (d / 27.32 * std::f64::consts::TAU) as f32;
                cv.plot(x + m.cos() * 2.0, y - m.sin(), '∘', c.fg);
            }
            if self.names {
                cv.text(x.round() as i32 + 2, y.round() as i32, planet.0, c.muted);
            }
        }
        let date = chrono::Local::now() + chrono::Duration::seconds((self.offset * 86_400.0) as i64);
        let rate = RATES[self.rate];
        let pace = if rate == 0.0 { "arrêté".to_string() } else { format!("{:+} j/image", rate).replace('.', ",") };
        cv.text(1, self.h as i32 - 1, &format!("{}  ·  {pace}", date.format("%d/%m/%Y")), c.muted);
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Left => self.rate = self.rate.saturating_sub(1),
            Key::Right => self.rate = (self.rate + 1).min(RATES.len() - 1),
            Key::Char('t') => {
                self.offset = 0.0;
                self.rate = 4;
                cx.say("aujourd'hui");
            }
            Key::Char('n') => self.names = !self.names,
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        60
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("← →", "vitesse du temps"), ("t", "aujourd'hui, arrêté"), ("n", "noms des planètes")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aeorbit", USAGE);
    let fixed = a.flag(&["--fixe", "--fixed"]);
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aeorbit", speed, Orbit::new(fixed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(|| Orbit::new(false));
    }

    #[test]
    fn planets_follow_their_period() {
        // Après une période entière, la planète revient au même endroit.
        for (i, planet) in PLANETS.iter().enumerate() {
            let a = longitude(i, 1000.0);
            let b = longitude(i, 1000.0 + planet.2);
            assert!((a - b).abs() < 1e-6 || (a - b).abs() > std::f64::consts::TAU - 1e-6);
        }
        // La Terre à J2000 : 100,46°.
        assert!((longitude(2, 0.0).to_degrees() - 100.46).abs() < 1e-9);
    }
}
