//! `aeneon` : une enseigne au néon sur un mur de briques. Les tubes
//! grésillent, une lettre fatiguée clignote.
//!
//! ```text
//! aeneon                         AETHER
//! aeneon "ouvert"                ton texte
//! aeneon "bar|ouvert la nuit"    plusieurs lignes, séparées par |
//! aeneon --couleur cyan          rose, cyan, vert, jaune, accent, rouge
//! ```
//!
//! Touches : c couleur, m mur, Espace pause, q quitter.

use aether_cli::bigfont;
use aether_cli::scene::{self, mix, Args, Canvas, Colors, Ctx, Key, Rgb, Scene};
use std::process::ExitCode;

const USAGE: &str = "usage : aeneon [TEXTE] [--couleur rose|cyan|vert|jaune|accent|rouge] [--speed 1-5]";
const COLORS: [&[&str]; 6] = [&["rose", "pink"], &["cyan"], &["vert", "green"], &["jaune", "yellow"], &["accent"], &["rouge", "red"]];
const GLOW: i32 = 4;

struct Neon {
    w: usize,
    h: usize,
    lines: Vec<String>,
    color: usize,
    wall: bool,
    /// Pour chaque pixel : n° de lettre allumée (tube), ou halo.
    tube: Vec<Option<(usize, usize)>>,
    halo: Vec<(f32, usize, usize)>,
    core: Vec<bool>,
    /// Lettre éteinte jusqu'à l'image indiquée.
    off: Vec<u64>,
    broken: usize,
    letters: usize,
}

fn tone(c: &Colors, i: usize) -> Rgb {
    [c.pink, c.cyan, c.green, c.yellow, c.accent, c.red][i % 6]
}

impl Neon {
    fn new(text: String, color: usize) -> Self {
        let lines: Vec<String> = text.split('|').map(|l| l.trim().to_string()).filter(|l| !l.is_empty()).collect();
        let lines = if lines.is_empty() { vec!["AETHER".to_string()] } else { lines };
        Neon { w: 0, h: 0, lines, color, wall: true, tube: Vec::new(), halo: Vec::new(), core: Vec::new(), off: Vec::new(), broken: 0, letters: 0 }
    }

    /// Place le texte en pixels, à la plus grande taille qui tient.
    fn layout(&mut self, cx: &mut Ctx) {
        let (w, ph) = (self.w, self.h * 2);
        self.tube = vec![None; w * ph];
        self.halo = vec![(0.0, 0, 0); w * ph];
        let widest = self.lines.iter().map(|l| bigfont::width(l)).max().unwrap_or(1).max(1);
        let rows = self.lines.len();
        let gap = 2;
        let mut scale = 1;
        for s in (1..=6).rev() {
            let need_w = widest * s + 4;
            let need_h = rows * bigfont::HEIGHT * s * 2 + (rows - 1) * gap * s;
            if need_w <= w * 9 / 10 && need_h + 4 <= ph {
                scale = s;
                break;
            }
        }
        // Un pixel de police = `scale` colonnes × `2·scale` pixels (cases presque carrées).
        let (sx, sy) = (scale, scale * 2);
        let total_h = rows * bigfont::HEIGHT * sy + (rows - 1) * gap * scale;
        let mut y0 = (ph.saturating_sub(total_h)) / 2;
        let mut letter = 0;
        for (li, line) in self.lines.iter().enumerate() {
            let lw = bigfont::width(line) * sx;
            let x0 = w.saturating_sub(lw) / 2;
            let mut cx0 = x0;
            for ch in line.chars() {
                let g = bigfont::glyph(ch);
                let gw = g[0].chars().count();
                for (r, row) in g.iter().enumerate() {
                    for (k, on) in row.chars().enumerate() {
                        if on != '#' {
                            continue;
                        }
                        for dy in 0..sy {
                            for dx in 0..sx {
                                let (x, y) = (cx0 + k * sx + dx, y0 + r * sy + dy);
                                if x < w && y < ph {
                                    self.tube[y * w + x] = Some((letter, li));
                                }
                            }
                        }
                    }
                }
                cx0 += (gw + 1) * sx;
                letter += 1;
            }
            y0 += bigfont::HEIGHT * sy + gap * scale;
        }
        self.letters = letter.max(1);
        // Le cœur du tube (entouré de tube) brille plus blanc que ses bords.
        self.core = (0..w * ph)
            .map(|i| {
                let (x, y) = (i % w, i / w);
                self.tube[i].is_some()
                    && x > 0
                    && y > 0
                    && x + 1 < w
                    && y + 1 < ph
                    && [i - 1, i + 1, i - w, i + w].iter().all(|&j| self.tube[j].is_some())
            })
            .collect();
        self.off = vec![0; self.letters];
        self.broken = cx.rng.below(self.letters);
        // Halo : distance au tube le plus proche.
        for y in 0..ph as i32 {
            for x in 0..w as i32 {
                let mut best = (0.0f32, 0, 0);
                for dy in -GLOW..=GLOW {
                    for dx in -GLOW * 2..=GLOW * 2 {
                        let (nx, ny) = (x + dx, y + dy);
                        if nx < 0 || ny < 0 || nx >= w as i32 || ny >= ph as i32 {
                            continue;
                        }
                        if let Some((l, li)) = self.tube[ny as usize * w + nx as usize] {
                            let d = ((dx as f32 / 2.0).powi(2) + (dy as f32).powi(2)).sqrt();
                            let k = (1.0 - d / (GLOW as f32 + 1.0)).max(0.0).powi(2);
                            if k > best.0 {
                                best = (k, l, li);
                            }
                        }
                    }
                }
                self.halo[y as usize * w + x as usize] = best;
            }
        }
    }

    fn lit(&self, letter: usize, t: u64) -> f32 {
        if self.off.get(letter).is_some_and(|&o| o > t) {
            return 0.08;
        }
        if letter == self.broken {
            // La lettre fatiguée bourdonne.
            let k = ((t as f32 * 0.9).sin() * (t as f32 * 0.37).sin()).abs();
            return 0.55 + 0.45 * k;
        }
        1.0
    }
}

impl Scene for Neon {
    fn resize(&mut self, w: usize, h: usize, cx: &mut Ctx) {
        self.w = w;
        self.h = h;
        self.layout(cx);
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let t = cx.t;
        // De temps en temps une lettre saute, parfois tout s'éteint un instant.
        if cx.rng.chance(0.02) {
            let l = cx.rng.below(self.letters);
            self.off[l] = t + 1 + cx.rng.below(6) as u64;
        }
        if cx.rng.chance(0.002) {
            self.off.iter_mut().for_each(|o| *o = t + 4);
        }
        let (w, ph) = (self.w, self.h * 2);
        let brick = mix(c.bg, c.red, 0.12);
        let mortar = mix(c.bg, c.fg, 0.06);
        for y in 0..ph {
            for x in 0..w {
                // Mur de briques : rangées décalées d'une demi-brique.
                let row = y / 3;
                let off = if row % 2 == 0 { 0 } else { 4 };
                let mut col = if !self.wall { c.bg } else if y % 3 == 2 || (x + off) % 8 == 7 { mortar } else { brick };
                let i = y * w + x;
                let line_tone = |li: usize| tone(&c, self.color + li);
                if let Some((l, li)) = self.tube[i] {
                    let k = self.lit(l, t);
                    let core = mix(line_tone(li), c.white, if self.core[i] { 0.7 } else { 0.2 });
                    col = mix(mix(col, line_tone(li), 0.25), core, k);
                } else {
                    let (g, l, li) = self.halo[i];
                    if g > 0.0 {
                        col = mix(col, line_tone(li), g * 0.65 * self.lit(l, t));
                    }
                }
                cv.pixel(x as i32, y as i32, col);
            }
        }
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Char('c') => {
                self.color = (self.color + 1) % COLORS.len();
                cx.say(COLORS[self.color][0]);
            }
            Key::Char('m') => self.wall = !self.wall,
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        70
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("c", "couleur"), ("m", "mur de briques")]
    }
}

/// Sépare le texte (arguments libres) des options.
fn split_args(raw: Vec<String>) -> (String, Vec<String>) {
    let mut text = Vec::new();
    let mut opts = Vec::new();
    let mut takes_value = false;
    for arg in raw {
        if takes_value {
            opts.push(arg);
            takes_value = false;
        } else if arg.starts_with('-') && arg.len() > 1 {
            takes_value = ["--couleur", "--color", "-c", "--speed", "-s"].contains(&arg.as_str());
            opts.push(arg);
        } else {
            text.push(arg);
        }
    }
    (text.join(" "), opts)
}

fn main() -> ExitCode {
    let (text, opts) = split_args(std::env::args().skip(1).collect());
    let mut a = Args::from("aeneon", USAGE, opts);
    let color = a.choice(&["--couleur", "--color", "-c"], &COLORS).unwrap_or(0);
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aeneon", speed, Neon::new(text, color))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        scene::smoke(|| Neon::new("AETHER".into(), 0));
        scene::smoke(|| Neon::new("bar|ouvert la nuit, très tard !".into(), 3));
    }

    #[test]
    fn text_fits_and_lights_up() {
        let mut cx = Ctx::new(Colors::fallback(), 3);
        let mut n = Neon::new("hello".into(), 0);
        n.resize(80, 24, &mut cx);
        assert!(n.tube.iter().filter(|t| t.is_some()).count() > 50);
        assert_eq!(n.letters, 5);
        // Un texte trop long ne panique pas et reste à la taille minimale.
        let mut long = Neon::new("x".repeat(200), 0);
        long.resize(40, 10, &mut cx);
    }

    #[test]
    fn text_and_options_are_split() {
        let (text, opts) = split_args(["bar", "--couleur", "cyan", "ouvert", "-s", "4"].map(String::from).to_vec());
        assert_eq!(text, "bar ouvert");
        assert_eq!(opts, ["--couleur", "cyan", "-s", "4"]);
    }
}
