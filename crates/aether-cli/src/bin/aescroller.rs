//! `aescroller` : le défilant des démos d'antan. Un texte en grosses lettres
//! ondule en arc-en-ciel devant des barres de couleur et un champ d'étoiles.
//!
//! ```text
//! aescroller                      message d'accueil
//! aescroller "salut tout le monde"
//! aescroller --barres 0           sans barres de couleur (0 à 6)
//! ```
//!
//! Touches : ↑ ↓ amplitude de la vague, b barres, Espace pause, q quitter.

use aether_cli::bigfont;
use aether_cli::scene::{self, mix, ramp, Args, Canvas, Ctx, Key, Scene};
use std::process::ExitCode;

const USAGE: &str = "usage : aescroller [TEXTE] [--barres 0-6] [--speed 1-5]";
const DEFAULT: &str = "AETHER TERMINAL  *  BONJOUR A TOUS LES CODEURS  *  RESTEZ CURIEUX  *  ";

struct Scroller {
    w: usize,
    h: usize,
    pixels: Vec<Vec<bool>>,
    scroll: f32,
    amp: f32,
    bars: usize,
    stars: Vec<(f32, f32, f32)>,
}

impl Scroller {
    fn new(text: &str, bars: usize) -> Self {
        let text = if text.trim().is_empty() { DEFAULT.to_string() } else { format!("{}   *   ", text.trim()) };
        Scroller { w: 0, h: 0, pixels: bigfont::render(&text), scroll: 0.0, amp: 1.0, bars, stars: Vec::new() }
    }

    fn scale(&self) -> usize {
        (self.h / 12).clamp(1, 4)
    }
}

impl Scene for Scroller {
    fn resize(&mut self, w: usize, h: usize, cx: &mut Ctx) {
        self.w = w;
        self.h = h;
        self.stars = (0..(w / 2).max(8)).map(|_| (cx.rng.range(0.0, w as f32), cx.rng.range(0.0, (h * 2) as f32), 1.0 + cx.rng.below(3) as f32)).collect();
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let t = cx.t as f32;
        let ph = (self.h * 2) as f32;
        let s = self.scale();
        self.scroll += 0.6 * s as f32;
        for st in &mut self.stars {
            st.0 -= st.2 * 0.35;
            if st.0 < 0.0 {
                st.0 += self.w as f32;
            }
            cv.pixel(st.0 as i32, st.1 as i32, mix(c.bg, c.white, st.2 / 3.0));
        }
        // Barres de couleur qui montent et descendent (façon « copper »).
        let tones = [c.red, c.orange, c.yellow, c.green, c.cyan, c.accent];
        for i in 0..self.bars {
            let center = ph / 2.0 + (t * 0.045 + i as f32 * 2.1).sin() * ph * 0.36;
            let half = (ph / 22.0).max(2.0);
            for d in -(half as i32)..=half as i32 {
                let k = 1.0 - d.abs() as f32 / (half + 1.0);
                let col = mix(c.bg, mix(tones[i % tones.len()], c.white, k * k * 0.6), k);
                let y = center as i32 + d;
                for x in 0..self.w as i32 {
                    cv.pixel(x, y, col);
                }
            }
        }
        // Le texte : chaque colonne de police suit la vague.
        let text_w = self.pixels[0].len().max(1);
        let rainbow = [c.red, c.orange, c.yellow, c.green, c.cyan, c.blue, c.accent, c.pink, c.red];
        let glyph_h = (bigfont::HEIGHT * s * 2) as f32;
        let base = ph / 2.0 - glyph_h / 2.0;
        let amp = (ph - glyph_h).max(0.0) / 2.0 * 0.8 * self.amp;
        for sx in 0..self.w {
            let col_index = ((sx as f32 + self.scroll) / s as f32) as usize % text_w;
            let wave = (sx as f32 * 0.045 + t * 0.07).sin() * amp;
            let tone = ramp(&rainbow, ((sx as f32 * 0.008 + t * 0.006) % 1.0 + 1.0) % 1.0);
            for (row, line) in self.pixels.iter().enumerate() {
                if !line[col_index] {
                    continue;
                }
                let y0 = base + wave + (row * s * 2) as f32;
                for dy in 0..s * 2 {
                    // Haut de lettre plus clair, bas plus sombre.
                    let k = (row * s * 2 + dy) as f32 / glyph_h;
                    cv.pixel(sx as i32, (y0 + dy as f32) as i32, mix(mix(tone, c.white, 0.35 * (1.0 - k)), c.bg, k * 0.3));
                }
            }
        }
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Up => self.amp = (self.amp + 0.25).min(1.5),
            Key::Down => self.amp = (self.amp - 0.25).max(0.0),
            Key::Char('b') => {
                self.bars = (self.bars + 1) % 7;
                cx.say(format!("{} barres", self.bars));
            }
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        40
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("↑ ↓", "amplitude de la vague"), ("b", "barres de couleur")]
    }
}

/// Sépare le texte (arguments libres) des options.
fn split_args(raw: Vec<String>) -> (String, Vec<String>) {
    let (mut text, mut opts) = (Vec::new(), Vec::new());
    let mut takes_value = false;
    for arg in raw {
        if takes_value {
            opts.push(arg);
            takes_value = false;
        } else if arg.starts_with('-') && arg.len() > 1 {
            takes_value = ["--barres", "--bars", "-b", "--speed", "-s"].contains(&arg.as_str());
            opts.push(arg);
        } else {
            text.push(arg);
        }
    }
    (text.join(" "), opts)
}

fn main() -> ExitCode {
    let (text, opts) = split_args(std::env::args().skip(1).collect());
    let mut a = Args::from("aescroller", USAGE, opts);
    let bars = a.number(&["--barres", "--bars", "-b"], 0, 6, 3) as usize;
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aescroller", speed, Scroller::new(&text, bars))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(|| Scroller::new("", 3));
        scene::smoke(|| Scroller::new("é", 0));
    }

    #[test]
    fn options_and_text() {
        let (text, opts) = split_args(["--barres", "2", "salut", "toi"].map(String::from).to_vec());
        assert_eq!(text, "salut toi");
        assert_eq!(opts, ["--barres", "2"]);
        assert_eq!(Scroller::new("", 1).pixels[0].len(), bigfont::width(DEFAULT));
    }
}
