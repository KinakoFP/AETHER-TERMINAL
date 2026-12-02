//! `aedna` : une double hélice d'ADN qui tourne, avec ses paires de bases
//! colorées (A-T, G-C). De temps en temps, une mutation s'allume.
//!
//! ```text
//! aedna               la séquence défile
//! aedna --sequence GATTACA   ta propre séquence (A, C, G, T)
//! ```
//!
//! Touches : ↑ ↓ vitesse de rotation, m mutation, Espace pause, q quitter.

use aether_cli::scene::{self, mix, Args, Canvas, Colors, Ctx, Key, Rgb, Scene};
use std::collections::HashMap;
use std::f32::consts::TAU;
use std::process::ExitCode;

const USAGE: &str = "usage : aedna [--sequence ACGT…] [--speed 1-5]";
/// Colonnes entre deux barreaux.
const STEP: i64 = 4;

fn complement(b: char) -> char {
    match b {
        'A' => 'T',
        'T' => 'A',
        'G' => 'C',
        _ => 'G',
    }
}

fn base_color(b: char, c: &Colors) -> Rgb {
    match b {
        'A' => c.red,
        'T' => c.yellow,
        'G' => c.green,
        _ => c.blue,
    }
}

struct Dna {
    w: usize,
    h: usize,
    seq: Vec<char>,
    shift: f32,
    spin: f32,
    mutations: HashMap<i64, (char, u64)>,
}

impl Dna {
    fn new(seq: Option<String>) -> Self {
        let seq: Vec<char> = seq.map(|s| s.to_ascii_uppercase().chars().filter(|c| "ACGT".contains(*c)).collect()).unwrap_or_default();
        Dna { w: 0, h: 0, seq, shift: 0.0, spin: 1.0, mutations: HashMap::new() }
    }

    /// Base du brin du haut au barreau `i` (séquence donnée ou pseudo-aléatoire).
    fn base(&self, i: i64) -> char {
        if let Some(&(b, _)) = self.mutations.get(&i) {
            return b;
        }
        if !self.seq.is_empty() {
            return self.seq[i.rem_euclid(self.seq.len() as i64) as usize];
        }
        let mut x = (i as u64).wrapping_add(0x9E37_79B9_7F4A_7C15);
        x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ['A', 'C', 'G', 'T'][((x ^ (x >> 31)) >> 40) as usize % 4]
    }
}

impl Scene for Dna {
    fn resize(&mut self, w: usize, h: usize, _cx: &mut Ctx) {
        self.w = w;
        self.h = h;
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let t = cx.t;
        // Tourner une hélice, c'est la faire avancer le long de son axe.
        self.shift += 0.25 * self.spin;
        let ph = (self.h * 2) as f32;
        let cy = ph / 2.0 - 1.0;
        let amp = (ph * 0.3).max(2.0);
        let wave = (self.w as f32 / 2.5).clamp(24.0, 48.0);
        let k = TAU / wave;
        let at = |x: f32| -> (f32, f32) {
            let phi = (x + self.shift) * k;
            (cy + amp * phi.sin(), phi.cos())
        };
        let backbone = [mix(c.accent, c.bg, 0.2), mix(c.cyan, c.bg, 0.2)];
        // Deux passes : ce qui est derrière, puis ce qui est devant.
        for front in [false, true] {
            for x in 0..self.w as i32 {
                let (ya, za) = at(x as f32);
                let (yb, zb) = (2.0 * cy - ya, -za);
                // Barreau entre les deux brins.
                let idx = (x as f32 + self.shift).floor() as i64;
                if idx.rem_euclid(STEP) == 0 && (za > 0.0) == front {
                    let i = idx.div_euclid(STEP);
                    let b = self.base(i);
                    let fresh = self.mutations.get(&i).is_some_and(|&(_, at)| t < at + 40);
                    let (ca, cb) = (base_color(b, &c), base_color(complement(b), &c));
                    let dim = 0.55 + 0.45 * za.abs();
                    let n = (yb - ya).abs().ceil() as i32;
                    for s in 0..=n {
                        let y = ya + (yb - ya) * s as f32 / n.max(1) as f32;
                        let col = if s * 2 < n { ca } else { cb };
                        let col = if fresh { mix(col, c.white, 0.5 + 0.5 * ((t as f32) * 0.5).sin()) } else { mix(c.bg, col, dim) };
                        cv.pixel(x, y.round() as i32, col);
                    }
                }
                for (y, z, col) in [(ya, za, backbone[0]), (yb, zb, backbone[1])] {
                    if (z > 0.0) != front {
                        continue;
                    }
                    let col = mix(c.bg, mix(col, c.white, z.max(0.0) * 0.4), 0.35 + 0.65 * (z * 0.5 + 0.5));
                    let thick = 1.0 + (z * 0.5 + 0.5) * 1.5;
                    for d in 0..thick.round() as i32 {
                        cv.pixel(x, (y - thick / 2.0).round() as i32 + d, col);
                    }
                }
            }
        }
        // Lettres des bases au premier plan.
        for x in 0..self.w as i32 {
            let idx = (x as f32 + self.shift).floor() as i64;
            if idx.rem_euclid(STEP * 2) == 0 {
                let (ya, za) = at(x as f32);
                if za > 0.6 {
                    let b = self.base(idx.div_euclid(STEP));
                    cv.set(x, ((ya - 3.0) / 2.0).round() as i32, b, base_color(b, &c));
                }
            }
        }
        // Mutation spontanée de temps en temps.
        if cx.rng.chance(0.004) {
            self.mutate(cx);
        }
        // La séquence du brin visible, en bas.
        let first = ((self.shift).floor() as i64).div_euclid(STEP);
        let n = (self.w as i64 - 2) / 2;
        for j in 0..n {
            let b = self.base(first + j);
            cv.set(1 + j as i32 * 2, self.h as i32 - 1, b, mix(c.bg, base_color(b, &c), 0.7));
        }
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Up => self.spin = (self.spin + 0.5).min(4.0),
            Key::Down => self.spin = (self.spin - 0.5).max(-4.0),
            Key::Char('m') => self.mutate(cx),
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        50
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("↑ ↓", "vitesse de rotation"), ("m", "mutation")]
    }
}

impl Dna {
    fn mutate(&mut self, cx: &mut Ctx) {
        // Une base visible au premier plan change.
        let first = (self.shift.floor() as i64).div_euclid(STEP);
        let i = first + 2 + cx.rng.below((self.w / STEP as usize).max(3) - 2) as i64;
        let old = self.base(i);
        let new = *cx.rng.pick(&['A', 'C', 'G', 'T'].iter().filter(|&&b| b != old).copied().collect::<Vec<_>>());
        self.mutations.insert(i, (new, cx.t));
        cx.say(format!("mutation : {old} → {new}"));
        if self.mutations.len() > 500 {
            let min = *self.mutations.keys().min().unwrap_or(&0);
            self.mutations.remove(&min);
        }
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aedna", USAGE);
    let seq = a.value(&["--sequence", "--séquence", "--seq"]);
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    if seq.as_ref().is_some_and(|s| !s.chars().any(|c| "ACGTacgt".contains(c))) {
        eprintln!("aedna : --sequence : des lettres A, C, G, T");
        return ExitCode::from(2);
    }
    scene::run("aedna", speed, Dna::new(seq))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(|| Dna::new(None));
        scene::smoke(|| Dna::new(Some("gattaca".into())));
    }

    #[test]
    fn bases_pair_up() {
        for b in ['A', 'C', 'G', 'T'] {
            assert_eq!(complement(complement(b)), b);
        }
        let d = Dna::new(Some("GATTACA".into()));
        assert_eq!((0..7).map(|i| d.base(i)).collect::<String>(), "GATTACA");
        assert_eq!(d.base(7), 'G');
        assert_eq!(d.base(-1), 'A');
        // Sans séquence, les quatre bases apparaissent à peu près autant.
        let r = Dna::new(None);
        let mut n = [0; 4];
        for i in 0..400 {
            n["ACGT".find(r.base(i)).unwrap()] += 1;
        }
        assert!(n.iter().all(|&k| k > 60), "{n:?}");
    }
}
