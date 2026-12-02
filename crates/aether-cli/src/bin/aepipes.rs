//! `aepipes` : des tuyaux qui serpentent à travers l'écran, façon pipes.sh,
//! aux couleurs du thème. L'écran se vide quand il est plein.
//!
//! ```text
//! aepipes                     4 tuyaux, traits fins
//! aepipes --tuyaux 10         de 1 à 30
//! aepipes --type arrondi      fin, epais, double, arrondi, ascii, points
//! aepipes --droit 20          plus le nombre est grand, moins ça tourne (2 à 40)
//! aepipes --change            un tuyau change de couleur en sortant de l'écran
//! ```
//!
//! Touches : t type suivant, n un tuyau de plus, c couleurs, r vider,
//! Espace pause, q quitter.

use aether_cli::scene::{self, Args, Canvas, Ctx, Key, Rgb, Scene};
use std::process::ExitCode;

const USAGE: &str = "usage : aepipes [--tuyaux 1-30] [--type fin|epais|double|arrondi|ascii|points] [--droit 2-40] [--change] [--speed 1-5]";
const TYPES: [&[&str]; 6] = [&["fin", "thin"], &["epais", "épais", "heavy"], &["double"], &["arrondi", "round"], &["ascii"], &["points", "dots"]];

/// Pour chaque type : vertical, horizontal, puis les coins reliant
/// bas+droite, bas+gauche, haut+droite, haut+gauche.
const PIECES: [[char; 6]; 6] = [
    ['│', '─', '┌', '┐', '└', '┘'],
    ['┃', '━', '┏', '┓', '┗', '┛'],
    ['║', '═', '╔', '╗', '╚', '╝'],
    ['│', '─', '╭', '╮', '╰', '╯'],
    ['|', '-', '+', '+', '+', '+'],
    ['•', '•', '•', '•', '•', '•'],
];

/// Directions : 0 haut, 1 droite, 2 bas, 3 gauche.
const DX: [i32; 4] = [0, 1, 0, -1];
const DY: [i32; 4] = [-1, 0, 1, 0];

/// La pièce qui relie l'entrée (on venait en allant `old`) et la sortie `new`.
fn piece(kind: usize, old: usize, new: usize) -> char {
    let p = &PIECES[kind];
    if old == new || (old + 2) % 4 == new {
        return if new % 2 == 0 { p[0] } else { p[1] };
    }
    // Côté par lequel on est entré dans la case : l'opposé du mouvement.
    let entry = (old + 2) % 4;
    let sides = |s: usize| (entry == s || new == s) as u8;
    match (sides(2), sides(1), sides(0), sides(3)) {
        (1, 1, _, _) => p[2],
        (1, _, _, 1) => p[3],
        (_, 1, 1, _) => p[4],
        _ => p[5],
    }
}

struct Pipe {
    x: i32,
    y: i32,
    dir: usize,
    color: usize,
}

struct Pipes {
    w: usize,
    h: usize,
    grid: Vec<Option<(char, Rgb)>>,
    pipes: Vec<Pipe>,
    count: usize,
    kind: usize,
    straight: u32,
    recolor: bool,
    /// 0 : couleurs du thème ; 1 : une seule couleur (accent) ; 2 : dégradé gris.
    colors: usize,
    drawn: usize,
}

impl Pipes {
    fn new(count: usize, kind: usize, straight: u32, recolor: bool) -> Self {
        Pipes { w: 0, h: 0, grid: Vec::new(), pipes: Vec::new(), count, kind, straight, recolor, colors: 0, drawn: 0 }
    }

    fn pipe(&self, cx: &mut Ctx, i: usize) -> Pipe {
        Pipe { x: cx.rng.below(self.w) as i32, y: cx.rng.below(self.h) as i32, dir: cx.rng.below(4), color: i }
    }

    fn clear(&mut self) {
        self.grid = vec![None; self.w * self.h];
        self.drawn = 0;
    }

    fn color(&self, i: usize, cx: &Ctx) -> Rgb {
        let c = cx.colors;
        match self.colors {
            1 => c.accent,
            2 => [c.fg, c.muted, c.white, c.fade(c.fg, 0.75)][i % 4],
            _ => [c.red, c.green, c.yellow, c.blue, c.magenta, c.cyan, c.accent, c.orange][i % 8],
        }
    }
}

impl Scene for Pipes {
    fn resize(&mut self, w: usize, h: usize, cx: &mut Ctx) {
        self.w = w;
        self.h = h;
        self.clear();
        self.pipes = (0..self.count).map(|i| self.pipe(cx, i)).collect();
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let (w, h) = (self.w as i32, self.h as i32);
        // L'écran se vide une fois bien rempli.
        if self.drawn > self.w * self.h * 2 {
            self.clear();
        }
        for _ in 0..2 {
            for i in 0..self.pipes.len() {
                let old = self.pipes[i].dir;
                let mut new = old;
                if cx.rng.below(self.straight as usize) == 0 {
                    new = if cx.rng.chance(0.5) { (old + 1) % 4 } else { (old + 3) % 4 };
                }
                let col = self.color(self.pipes[i].color, cx);
                let p = &mut self.pipes[i];
                self.grid[(p.y * w + p.x) as usize] = Some((piece(self.kind, old, new), col));
                self.drawn += 1;
                p.dir = new;
                p.x += DX[new];
                p.y += DY[new];
                // On ressort de l'autre côté, comme dans pipes.sh.
                if p.x < 0 || p.x >= w || p.y < 0 || p.y >= h {
                    p.x = p.x.rem_euclid(w);
                    p.y = p.y.rem_euclid(h);
                    if self.recolor {
                        p.color = cx.rng.below(8);
                    }
                }
            }
        }
        for y in 0..self.h {
            for x in 0..self.w {
                if let Some((ch, col)) = self.grid[y * self.w + x] {
                    cv.set(x as i32, y as i32, ch, col);
                }
            }
        }
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Char('t') => {
                self.kind = (self.kind + 1) % TYPES.len();
                cx.say(TYPES[self.kind][0]);
            }
            Key::Char('n') if self.pipes.len() < 30 => {
                let n = self.pipes.len();
                let p = self.pipe(cx, n);
                self.pipes.push(p);
                self.count = self.pipes.len();
                cx.say(format!("{} tuyaux", self.count));
            }
            Key::Char('c') => {
                self.colors = (self.colors + 1) % 3;
                cx.say(["couleurs du thème", "une couleur", "gris"][self.colors]);
            }
            Key::Char('r') => self.clear(),
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        35
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("t", "type de tuyau"), ("n", "un tuyau de plus"), ("c", "couleurs"), ("r", "vider l'écran")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aepipes", USAGE);
    let count = a.number(&["--tuyaux", "--pipes", "-p"], 1, 30, 4) as usize;
    let kind = a.choice(&["--type", "-t"], &TYPES).unwrap_or(0);
    let straight = a.number(&["--droit", "--straight", "-r"], 2, 40, 13) as u32;
    let recolor = a.flag(&["--change", "-c"]);
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    scene::run("aepipes", speed, Pipes::new(count, kind, straight, recolor))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        for k in 0..TYPES.len() {
            scene::smoke(|| Pipes::new(6, k, 8, k % 2 == 0));
        }
    }

    #[test]
    fn pieces_join_the_right_sides() {
        // Monter puis tourner à droite : on entre par le bas, on sort à droite.
        assert_eq!(piece(0, 0, 1), '┌');
        assert_eq!(piece(0, 0, 3), '┐');
        assert_eq!(piece(0, 2, 1), '└');
        assert_eq!(piece(0, 2, 3), '┘');
        assert_eq!(piece(0, 1, 0), '┘');
        assert_eq!(piece(0, 1, 2), '┐');
        assert_eq!(piece(0, 3, 0), '└');
        assert_eq!(piece(0, 3, 2), '┌');
        assert_eq!(piece(3, 0, 1), '╭');
        assert_eq!(piece(2, 1, 1), '═');
        assert_eq!(piece(1, 2, 2), '┃');
    }
}
