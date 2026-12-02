//! Moteur commun des plugins animés (aefire, aerain, aesnow, aedonut…).
//!
//! Chaque plugin décrit une [`Scene`] : à chaque image, il dessine dans une
//! [`Canvas`] (un caractère et une couleur par case). Le moteur s'occupe du
//! reste : plein écran, couleurs du thème actif, taille de la fenêtre, pause,
//! vitesse, aide `?`, souris, et rendu sans clignotement (seules les lignes
//! qui changent sont réécrites, dans une image synchronisée).
//!
//! Touches communes : q / Échap quitter, Espace pause, + / - vitesse,
//! ? aide. Une scène peut reprendre une touche pour elle.

use crate::tui::{tty_out, Screen};
use crossterm::event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers, MouseButton, MouseEventKind};
use crossterm::execute;
use std::process::ExitCode;
use std::time::{Duration, Instant};

pub use crossterm::event::KeyCode as Key;

/// Couleur 24 bits.
pub type Rgb = (u8, u8, u8);

/// Mélange de deux couleurs : `k` = 0 donne `a`, 1 donne `b`.
pub fn mix(a: Rgb, b: Rgb, k: f32) -> Rgb {
    let k = k.clamp(0.0, 1.0);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * k).round() as u8;
    (l(a.0, b.0), l(a.1, b.1), l(a.2, b.2))
}

/// Dégradé à plusieurs étapes, `k` entre 0 et 1.
pub fn ramp(stops: &[Rgb], k: f32) -> Rgb {
    match stops.len() {
        0 => (255, 255, 255),
        1 => stops[0],
        n => {
            let k = k.clamp(0.0, 1.0) * (n - 1) as f32;
            let i = (k.floor() as usize).min(n - 2);
            mix(stops[i], stops[i + 1], k - i as f32)
        }
    }
}

fn hex(s: &str, fallback: Rgb) -> Rgb {
    aether_prompt::ansi::rgb(s).unwrap_or(fallback)
}

/// Les couleurs du thème actif, prêtes pour les scènes.
#[derive(Debug, Clone, Copy)]
pub struct Colors {
    pub bg: Rgb,
    pub fg: Rgb,
    /// Texte secondaire.
    pub muted: Rgb,
    /// À peine visible sur le fond (décors lointains).
    pub dim: Rgb,
    pub accent: Rgb,
    pub red: Rgb,
    pub green: Rgb,
    pub yellow: Rgb,
    pub blue: Rgb,
    pub magenta: Rgb,
    pub cyan: Rgb,
    pub white: Rgb,
    /// Entre rouge et jaune.
    pub orange: Rgb,
    pub pink: Rgb,
}

impl Colors {
    pub fn from_theme(t: &aether_config::Theme) -> Self {
        let d = Self::fallback();
        let tc = &t.terminal;
        let bg = hex(&tc.background, d.bg);
        let fg = hex(&tc.foreground, d.fg);
        let red = hex(&tc.red, d.red);
        let yellow = hex(&tc.yellow, d.yellow);
        Colors {
            bg,
            fg,
            muted: mix(bg, fg, 0.5),
            dim: mix(bg, fg, 0.2),
            accent: hex(&t.ui.accent, d.accent),
            red,
            green: hex(&tc.green, d.green),
            yellow,
            blue: hex(&tc.blue, d.blue),
            magenta: hex(&tc.magenta, d.magenta),
            cyan: hex(&tc.cyan, d.cyan),
            white: hex(&tc.bright_white, d.white),
            orange: mix(red, yellow, 0.5),
            pink: mix(hex(&tc.bright_magenta, d.pink), red, 0.15),
        }
    }

    /// Couleurs du thème Aether par défaut (tests, thème illisible).
    pub fn fallback() -> Self {
        Colors {
            bg: (30, 30, 46),
            fg: (205, 214, 244),
            muted: (127, 132, 156),
            dim: (69, 71, 90),
            accent: (203, 166, 247),
            red: (243, 139, 168),
            green: (166, 227, 161),
            yellow: (249, 226, 175),
            blue: (137, 180, 250),
            magenta: (245, 194, 231),
            cyan: (148, 226, 213),
            white: (230, 233, 245),
            orange: (250, 179, 135),
            pink: (245, 194, 231),
        }
    }

    /// Couleurs du thème actif de l'utilisateur.
    pub fn current() -> Self {
        let (config, _) = crate::load_config();
        Self::from_theme(&crate::active_theme(&config))
    }

    /// `k` entre le fond (0) et la couleur `c` (1) : pour les traînes.
    pub fn fade(&self, c: Rgb, k: f32) -> Rgb {
        mix(self.bg, c, k)
    }
}

/// Petit générateur pseudo-aléatoire (xorshift), sans dépendance.
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn seeded(seed: u64) -> Self {
        // Mélange la graine pour que des graines proches donnent des suites différentes.
        let mut z = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        Rng((z ^ (z >> 31)) | 1)
    }

    /// Graine tirée de l'horloge.
    pub fn from_time() -> Self {
        let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(42);
        Self::seeded(n)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    /// Entre 0 et 1 (exclu).
    pub fn f(&mut self) -> f32 {
        (self.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }

    pub fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.f()
    }

    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n.max(1) as u64) as usize
    }

    pub fn chance(&mut self, p: f32) -> bool {
        self.f() < p
    }

    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

/// Taille des blocs de calcul pour les scènes coûteuses (une image calculée
/// par bloc de `k × k` pixels) : plein détail en version optimisée, rendu
/// plus grossier en version de débogage pour que les tests restent rapides.
pub fn block(w: usize, ph: usize) -> usize {
    let budget = if cfg!(debug_assertions) { 2_500.0 } else { 40_000.0 };
    ((w * ph) as f32 / budget).sqrt().ceil().max(1.0) as usize
}

/// Bruit de valeur lissé en 2D, entre 0 et 1 (relief, nuages, courants).
pub fn noise2(x: f32, y: f32, seed: u32) -> f32 {
    fn h(x: i32, y: i32, seed: u32) -> f32 {
        let mut n = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263) ^ seed.wrapping_mul(2_246_822_519);
        n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
        ((n ^ (n >> 16)) & 0xFFFF) as f32 / 65_535.0
    }
    let (x0, y0) = (x.floor(), y.floor());
    let (fx, fy) = (x - x0, y - y0);
    let (ux, uy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let (xi, yi) = (x0 as i32, y0 as i32);
    let a = h(xi, yi, seed) + (h(xi + 1, yi, seed) - h(xi, yi, seed)) * ux;
    let b = h(xi, yi + 1, seed) + (h(xi + 1, yi + 1, seed) - h(xi, yi + 1, seed)) * ux;
    a + (b - a) * uy
}

/// Plusieurs octaves de [`noise2`] superposées, entre 0 et 1.
pub fn fbm(x: f32, y: f32, octaves: u32, seed: u32) -> f32 {
    let (mut sum, mut amp, mut freq, mut norm) = (0.0, 1.0, 1.0, 0.0);
    for o in 0..octaves {
        sum += noise2(x * freq, y * freq, seed.wrapping_add(o * 101)) * amp;
        norm += amp;
        amp *= 0.5;
        freq *= 2.0;
    }
    sum / norm
}

/// La grille dessinée à chaque image.
#[derive(Debug, Clone)]
pub struct Canvas {
    pub w: usize,
    pub h: usize,
    cells: Vec<(char, Option<Rgb>)>,
    /// Fond de chaque case (rendu « pixel » en demi-blocs).
    bgs: Vec<Option<Rgb>>,
}

impl Canvas {
    pub fn new(w: usize, h: usize) -> Self {
        Canvas { w, h, cells: vec![(' ', None); w * h], bgs: vec![None; w * h] }
    }

    pub fn clear(&mut self) {
        self.cells.iter_mut().for_each(|c| *c = (' ', None));
        self.bgs.iter_mut().for_each(|b| *b = None);
    }

    /// Hauteur en « pixels » : deux par ligne, grâce aux demi-blocs.
    pub fn ph(&self) -> usize {
        self.h * 2
    }

    /// Un pixel carré : demi-case du haut (`py` pair) ou du bas (impair).
    /// Deux pixels d'une même case gardent chacun leur couleur.
    pub fn pixel(&mut self, x: i32, py: i32, color: Rgb) {
        if py < 0 || !self.inside(x, py / 2) {
            return;
        }
        let i = (py / 2) as usize * self.w + x as usize;
        let (ch, fg) = self.cells[i];
        let top = py % 2 == 0;
        self.cells[i] = match (ch, top) {
            ('▀', true) => ('▀', Some(color)),
            ('▀', false) => {
                self.bgs[i] = Some(color);
                ('▀', fg)
            }
            ('▄', false) => ('▄', Some(color)),
            ('▄', true) => {
                self.bgs[i] = fg;
                ('▀', Some(color))
            }
            ('█', _) if fg.is_some() => {
                self.bgs[i] = if top { fg } else { Some(color) };
                ('▀', if top { Some(color) } else { fg })
            }
            (_, true) => {
                self.bgs[i] = None;
                ('▀', Some(color))
            }
            (_, false) => {
                self.bgs[i] = None;
                ('▄', Some(color))
            }
        };
    }

    /// Trait en pixels entre deux points (coordonnées décimales).
    pub fn pline(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, color: Rgb) {
        if !(x0.is_finite() && y0.is_finite() && x1.is_finite() && y1.is_finite()) {
            return;
        }
        let n = (x1 - x0).abs().max((y1 - y0).abs()).ceil().clamp(1.0, 4000.0) as i32;
        for i in 0..=n {
            let k = i as f32 / n as f32;
            self.pixel((x0 + (x1 - x0) * k).round() as i32, (y0 + (y1 - y0) * k).round() as i32, color);
        }
    }

    /// Disque plein en pixels.
    pub fn pdisk(&mut self, x: f32, y: f32, r: f32, color: Rgb) {
        let r2 = r * r;
        for py in (y - r).floor() as i32..=(y + r).ceil() as i32 {
            for px in (x - r).floor() as i32..=(x + r).ceil() as i32 {
                let (dx, dy) = (px as f32 - x, py as f32 - y);
                if dx * dx + dy * dy <= r2 {
                    self.pixel(px, py, color);
                }
            }
        }
    }

    /// Colore le fond d'une case sans toucher au caractère.
    pub fn back(&mut self, x: i32, y: i32, color: Rgb) {
        if self.inside(x, y) {
            self.bgs[y as usize * self.w + x as usize] = Some(color);
        }
    }

    pub fn inside(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && (x as usize) < self.w && (y as usize) < self.h
    }

    /// Pose un caractère ; ignoré hors de l'écran.
    pub fn set(&mut self, x: i32, y: i32, ch: char, color: Rgb) {
        if self.inside(x, y) {
            self.cells[y as usize * self.w + x as usize] = (ch, Some(color));
        }
    }

    /// Comme [`Canvas::set`], avec des coordonnées décimales arrondies.
    pub fn plot(&mut self, x: f32, y: f32, ch: char, color: Rgb) {
        if x.is_finite() && y.is_finite() {
            self.set(x.round() as i32, y.round() as i32, ch, color);
        }
    }

    /// Écrit un texte à partir de (x, y), un caractère par case.
    pub fn text(&mut self, x: i32, y: i32, s: &str, color: Rgb) {
        for (i, ch) in s.chars().enumerate() {
            self.set(x + i as i32, y, ch, color);
        }
    }

    /// Comme [`Canvas::text`] mais les espaces laissent voir ce qui est dessous.
    pub fn sprite(&mut self, x: i32, y: i32, s: &str, color: Rgb) {
        for (i, ch) in s.chars().enumerate() {
            if ch != ' ' {
                self.set(x + i as i32, y, ch, color);
            }
        }
    }

    pub fn get(&self, x: i32, y: i32) -> char {
        if self.inside(x, y) {
            self.cells[y as usize * self.w + x as usize].0
        } else {
            ' '
        }
    }

    pub fn is_empty(&self, x: i32, y: i32) -> bool {
        self.get(x, y) == ' '
    }

    /// Une ligne prête à afficher (séquences de couleur comprises).
    pub fn row(&self, y: usize) -> String {
        let mut s = String::with_capacity(self.w * 4);
        let mut last: Option<Rgb> = None;
        let mut last_bg: Option<Rgb> = None;
        for (i, &(ch, color)) in self.cells[y * self.w..(y + 1) * self.w].iter().enumerate() {
            let bg = self.bgs[y * self.w + i];
            if bg != last_bg {
                match bg {
                    Some(b) => s.push_str(&format!("\x1b[48;2;{};{};{}m", b.0, b.1, b.2)),
                    None => s.push_str("\x1b[49m"),
                }
                last_bg = bg;
            }
            if ch != ' ' {
                if let Some(c) = color {
                    if last != Some(c) {
                        s.push_str(&format!("\x1b[38;2;{};{};{}m", c.0, c.1, c.2));
                        last = Some(c);
                    }
                }
            }
            s.push(ch);
        }
        s
    }

    /// La grille en page HTML (captures d'écran des scènes).
    pub fn html(&self, bg: Rgb, fg: Rgb) -> String {
        let css = |c: Rgb| format!("#{:02x}{:02x}{:02x}", c.0, c.1, c.2);
        let mut s = format!(
            "<!doctype html><meta charset=utf-8><body style=\"margin:0;background:{}\"><pre style=\"margin:0;font:14px/1.0 Menlo,monospace;color:{}\">",
            css(bg),
            css(fg)
        );
        for y in 0..self.h {
            for x in 0..self.w {
                let i = y * self.w + x;
                let (ch, col) = self.cells[i];
                let ch = match ch {
                    '<' => "&lt;".to_string(),
                    '>' => "&gt;".to_string(),
                    '&' => "&amp;".to_string(),
                    c => c.to_string(),
                };
                let mut style = String::new();
                if let Some(c) = col {
                    style.push_str(&format!("color:{};", css(c)));
                }
                if let Some(b) = self.bgs[i] {
                    style.push_str(&format!("background:{};", css(b)));
                }
                if style.is_empty() {
                    s.push_str(&ch);
                } else {
                    s.push_str(&format!("<span style=\"{style}\">{ch}</span>"));
                }
            }
            s.push('\n');
        }
        s.push_str("</pre></body>");
        s
    }

    /// Le texte seul de la grille (tests).
    pub fn plain(&self) -> String {
        (0..self.h).map(|y| self.cells[y * self.w..(y + 1) * self.w].iter().map(|c| c.0).collect::<String>()).collect::<Vec<_>>().join("\n")
    }
}

/// Ce que le moteur partage avec la scène à chaque image.
pub struct Ctx {
    /// Numéro de l'image (avance seulement hors pause).
    pub t: u64,
    pub rng: Rng,
    pub colors: Colors,
    /// Vitesse 1 (lente) à 5 (rapide), 3 par défaut.
    pub speed: u32,
    /// Position de la souris (si la scène la demande).
    pub mouse: Option<(i32, i32)>,
    /// Clic gauche de cette image (glisser compris).
    pub click: Option<(i32, i32)>,
    message: Option<(String, Instant)>,
    /// Demande au moteur de s'arrêter (fin d'un spectacle court).
    pub quit: bool,
}

impl Ctx {
    pub fn new(colors: Colors, speed: u32) -> Self {
        Ctx { t: 0, rng: Rng::from_time(), colors, speed: speed.clamp(1, 5), mouse: None, click: None, message: None, quit: false }
    }

    /// Affiche un court message en bas de l'écran.
    pub fn say(&mut self, msg: impl Into<String>) {
        self.message = Some((msg.into(), Instant::now()));
    }
}

/// Un plugin animé.
pub trait Scene {
    /// Appelé au départ et à chaque changement de taille.
    fn resize(&mut self, w: usize, h: usize, cx: &mut Ctx);
    /// Avance d'une image et dessine dans `cv` (vidée avant l'appel).
    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx);
    /// Une touche ; `true` si la scène l'a utilisée.
    fn key(&mut self, _k: KeyCode, _cx: &mut Ctx) -> bool {
        false
    }
    /// Durée d'une image à la vitesse 3, en millisecondes.
    fn frame_ms(&self) -> u64 {
        60
    }
    fn wants_mouse(&self) -> bool {
        false
    }
    /// Touches propres à la scène, pour l'aide `?`.
    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[]
    }
}

const SPEED_FACTOR: [f32; 5] = [2.2, 1.5, 1.0, 0.65, 0.4];

/// Lance la scène en plein écran jusqu'à q / Échap.
pub fn run<S: Scene>(name: &str, speed: u32, scene: S) -> ExitCode {
    // Mode capture pour les développeurs : `AE_SNAPSHOT=120x40:300:image.html`
    // calcule 300 images sans écran et enregistre la dernière en HTML.
    if let Ok(spec) = std::env::var("AE_SNAPSHOT") {
        return match snapshot_to_file(&spec, speed, scene) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("{name} : AE_SNAPSHOT : {e}");
                ExitCode::from(2)
            }
        };
    }
    match run_inner(speed, scene) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{name} : {e}");
            ExitCode::from(1)
        }
    }
}

struct MouseGuard;

impl Drop for MouseGuard {
    fn drop(&mut self) {
        let mut out = tty_out();
        let _ = execute!(out, DisableMouseCapture);
    }
}

fn run_inner<S: Scene>(speed: u32, mut scene: S) -> std::io::Result<()> {
    let mut cx = Ctx::new(Colors::current(), speed);
    let mut screen = Screen::enter()?;
    let _mouse = if scene.wants_mouse() {
        execute!(screen.out, EnableMouseCapture)?;
        Some(MouseGuard)
    } else {
        None
    };
    screen.clear()?;
    let (mut w, mut h) = crate::tui::size();
    scene.resize(w, h, &mut cx);
    let mut cv = Canvas::new(w, h);
    let mut shown: Vec<String> = vec![String::new(); h];
    let mut paused = false;
    let mut help = false;
    loop {
        let started = Instant::now();
        let (nw, nh) = crate::tui::size();
        if (nw, nh) != (w, h) {
            (w, h) = (nw, nh);
            scene.resize(w, h, &mut cx);
            cv = Canvas::new(w, h);
            shown = vec![String::new(); h];
            screen.clear()?;
        }
        if !paused {
            cv.clear();
            cx.t += 1;
            scene.tick(&mut cv, &mut cx);
            cx.click = None;
            if cx.quit {
                return Ok(());
            }
        }
        let mut frame = cv.clone();
        overlay(&mut frame, &scene, &cx, paused, help);
        screen.begin()?;
        for (y, old) in shown.iter_mut().enumerate() {
            let row = frame.row(y);
            if *old != row {
                screen.line(0, y as u16, &row)?;
                *old = row;
            }
        }
        screen.end()?;
        let budget = Duration::from_millis((scene.frame_ms() as f32 * SPEED_FACTOR[(cx.speed - 1) as usize]) as u64);
        // On lit tous les évènements arrivés pendant l'image.
        let mut wait = budget.saturating_sub(started.elapsed());
        while event::poll(wait)? {
            match event::read()? {
                Event::Key(k) if k.kind != KeyEventKind::Release => {
                    if help {
                        help = false;
                    } else if k.code == KeyCode::Char('c') && k.modifiers.contains(KeyModifiers::CONTROL) {
                        return Ok(());
                    } else if !scene.key(k.code, &mut cx) {
                        match k.code {
                            KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
                            KeyCode::Char(' ') => paused = !paused,
                            KeyCode::Char('+') | KeyCode::Char('=') => {
                                cx.speed = (cx.speed + 1).min(5);
                                cx.say(format!("vitesse {}", cx.speed));
                            }
                            KeyCode::Char('-') => {
                                cx.speed = cx.speed.saturating_sub(1).max(1);
                                cx.say(format!("vitesse {}", cx.speed));
                            }
                            KeyCode::Char('?') | KeyCode::Char('h') => help = true,
                            _ => {}
                        }
                    }
                }
                Event::Mouse(m) => {
                    let pos = (m.column as i32, m.row as i32);
                    cx.mouse = Some(pos);
                    if matches!(m.kind, MouseEventKind::Down(MouseButton::Left) | MouseEventKind::Drag(MouseButton::Left)) {
                        cx.click = Some(pos);
                    }
                }
                _ => {}
            }
            wait = budget.saturating_sub(started.elapsed());
            if wait.is_zero() {
                break;
            }
        }
    }
}

/// Pause, message et aide par-dessus l'image.
fn overlay<S: Scene>(cv: &mut Canvas, scene: &S, cx: &Ctx, paused: bool, help: bool) {
    let c = cx.colors;
    if let Some((msg, at)) = &cx.message {
        if at.elapsed() < Duration::from_millis(1800) {
            let s = format!(" {msg} ");
            let x = cv.w as i32 - s.chars().count() as i32 - 1;
            cv.text(x.max(0), cv.h as i32 - 1, &s, c.fg);
        }
    }
    if paused {
        cv.text(1, 0, " ❚❚ pause · Espace pour reprendre ", c.yellow);
    }
    if help {
        let mut lines: Vec<(String, String)> = scene.keys().iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
        for (k, v) in [("Espace", "pause"), ("+ / -", "vitesse"), ("q / Échap", "quitter")] {
            lines.push((k.into(), v.into()));
        }
        let kw = lines.iter().map(|l| l.0.chars().count()).max().unwrap_or(0);
        let vw = lines.iter().map(|l| l.1.chars().count()).max().unwrap_or(0);
        let bw = (kw + vw + 7) as i32;
        let bh = lines.len() as i32 + 4;
        let x0 = ((cv.w as i32 - bw) / 2).max(0);
        let y0 = ((cv.h as i32 - bh) / 2).max(0);
        for y in 0..bh {
            for x in 0..bw {
                let edge_y = y == 0 || y == bh - 1;
                let edge_x = x == 0 || x == bw - 1;
                let ch = match (edge_y, edge_x) {
                    (true, true) => match (x == 0, y == 0) {
                        (true, true) => '╭',
                        (false, true) => '╮',
                        (true, false) => '╰',
                        (false, false) => '╯',
                    },
                    (true, false) => '─',
                    (false, true) => '│',
                    _ => ' ',
                };
                // Les cases vides du cadre doivent masquer la scène.
                cv.set(x0 + x, y0 + y, if ch == ' ' { '\u{2800}' } else { ch }, c.muted);
            }
        }
        cv.text(x0 + 2, y0 + 1, "Touches", c.accent);
        for (i, (k, v)) in lines.iter().enumerate() {
            cv.text(x0 + 2, y0 + 3 + i as i32, k, c.yellow);
            cv.text(x0 + 4 + kw as i32, y0 + 3 + i as i32, v, c.fg);
        }
    }
}

/// Calcule `frames` images d'une scène sans écran et renvoie la dernière.
pub fn snapshot<S: Scene>(scene: &mut S, w: usize, h: usize, frames: u64, colors: Colors) -> Canvas {
    let mut cx = Ctx::new(colors, 3);
    cx.rng = Rng::seeded(1);
    scene.resize(w, h, &mut cx);
    let mut cv = Canvas::new(w, h);
    for _ in 0..frames.max(1) {
        cv.clear();
        cx.t += 1;
        scene.tick(&mut cv, &mut cx);
        if cx.quit {
            break;
        }
    }
    cv
}

fn snapshot_to_file<S: Scene>(spec: &str, speed: u32, mut scene: S) -> Result<(), String> {
    let mut parts = spec.splitn(3, ':');
    let size = parts.next().unwrap_or("");
    let frames = parts.next().and_then(|f| f.parse::<u64>().ok()).ok_or("forme attendue : LxH:images:fichier.html")?;
    let file = parts.next().ok_or("fichier manquant")?;
    let (w, h) = size.split_once('x').and_then(|(w, h)| Some((w.parse::<usize>().ok()?, h.parse::<usize>().ok()?))).ok_or("taille attendue : 120x40")?;
    let colors = Colors::current();
    let _ = speed;
    let cv = snapshot(&mut scene, w.max(20), h.max(6), frames, colors);
    std::fs::write(file, cv.html(colors.bg, colors.fg)).map_err(|e| e.to_string())
}

/// Lecture des options en ligne de commande.
pub struct Args {
    items: Vec<String>,
    used: Vec<bool>,
    errors: Vec<String>,
    name: &'static str,
    usage: &'static str,
}

impl Args {
    pub fn new(name: &'static str, usage: &'static str) -> Self {
        Self::from(name, usage, std::env::args().skip(1).collect())
    }

    pub fn from(name: &'static str, usage: &'static str, items: Vec<String>) -> Self {
        let used = vec![false; items.len()];
        Args { items, used, errors: Vec::new(), name, usage }
    }

    /// Valeur d'une option (`--palette braise`).
    pub fn value(&mut self, names: &[&str]) -> Option<String> {
        let i = self.items.iter().position(|a| names.contains(&a.as_str()))?;
        self.used[i] = true;
        match self.items.get(i + 1) {
            Some(v) => {
                self.used[i + 1] = true;
                Some(v.clone())
            }
            None => {
                self.errors.push(format!("{} attend une valeur", self.items[i]));
                None
            }
        }
    }

    /// Valeur entière bornée.
    pub fn number(&mut self, names: &[&str], min: i64, max: i64, default: i64) -> i64 {
        match self.value(names) {
            None => default,
            Some(v) => match v.parse::<i64>() {
                Ok(n) if (min..=max).contains(&n) => n,
                _ => {
                    self.errors.push(format!("{} : un nombre de {min} à {max}", names[0]));
                    default
                }
            },
        }
    }

    /// Valeur parmi une liste de choix ; renvoie l'indice.
    pub fn choice(&mut self, names: &[&str], choices: &[&[&str]]) -> Option<usize> {
        let v = self.value(names)?;
        let found = choices.iter().position(|alts| alts.iter().any(|a| a.eq_ignore_ascii_case(&v)));
        if found.is_none() {
            let list: Vec<&str> = choices.iter().map(|c| c[0]).collect();
            self.errors.push(format!("{} : {}", names[0], list.join(", ")));
        }
        found
    }

    pub fn flag(&mut self, names: &[&str]) -> bool {
        match self.items.iter().position(|a| names.contains(&a.as_str())) {
            Some(i) => {
                self.used[i] = true;
                true
            }
            None => false,
        }
    }

    /// `--speed 1-5`, commun à toutes les scènes.
    pub fn speed(&mut self) -> u32 {
        self.number(&["--speed", "-s"], 1, 5, 3) as u32
    }

    /// Vérifie qu'il ne reste rien d'inconnu ; affiche l'aide si demandé.
    pub fn finish(&mut self) -> Result<(), ExitCode> {
        if self.flag(&["-h", "--help"]) {
            println!("{}", self.usage);
            return Err(ExitCode::SUCCESS);
        }
        for (i, used) in self.used.iter().enumerate() {
            if !used {
                self.errors.push(format!("option inconnue : {}", self.items[i]));
            }
        }
        if self.errors.is_empty() {
            return Ok(());
        }
        for e in &self.errors {
            eprintln!("{} : {e}", self.name);
        }
        eprintln!("{}", self.usage);
        Err(ExitCode::from(2))
    }
}

/// Fait tourner une scène sans écran à plusieurs tailles, touches comprises :
/// aucune image ne doit paniquer (tests des plugins).
pub fn smoke<S: Scene>(mut make: impl FnMut() -> S) {
    let keys = [
        KeyCode::Up,
        KeyCode::Down,
        KeyCode::Left,
        KeyCode::Right,
        KeyCode::Enter,
        KeyCode::Tab,
        KeyCode::Backspace,
    ];
    for &(w, h) in &[(20usize, 6usize), (80, 24), (233, 67), (41, 9)] {
        let mut cx = Ctx::new(Colors::fallback(), 3);
        cx.rng = Rng::seeded((w * 31 + h) as u64);
        let mut s = make();
        s.resize(w, h, &mut cx);
        let mut cv = Canvas::new(w, h);
        for i in 0..400u64 {
            if i == 200 {
                s.resize(h * 2, w / 2 + 3, &mut cx);
                cv = Canvas::new(h * 2, w / 2 + 3);
            }
            if i % 23 == 0 {
                let k = if i % 2 == 0 {
                    keys[(i / 23) as usize % keys.len()]
                } else {
                    KeyCode::Char("abcdefgijklmnoprstuvwxyz0123456789"[(i / 23) as usize % 34..].chars().next().unwrap())
                };
                s.key(k, &mut cx);
            }
            if i % 41 == 0 {
                cx.mouse = Some(((i * 7) as i32 % cv.w as i32, (i * 3) as i32 % cv.h as i32));
                cx.click = cx.mouse;
            }
            cv.clear();
            cx.t += 1;
            s.tick(&mut cv, &mut cx);
            cx.click = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_mix_and_ramp() {
        assert_eq!(mix((0, 0, 0), (200, 100, 50), 0.5), (100, 50, 25));
        assert_eq!(mix((0, 0, 0), (200, 100, 50), 3.0), (200, 100, 50));
        assert_eq!(ramp(&[(0, 0, 0), (100, 100, 100), (200, 0, 0)], 1.0), (200, 0, 0));
        assert_eq!(ramp(&[(0, 0, 0), (100, 100, 100), (200, 0, 0)], 0.25), (50, 50, 50));
        assert_eq!(ramp(&[(9, 9, 9)], 0.7), (9, 9, 9));
    }

    #[test]
    fn rng_stays_in_range_and_depends_on_seed() {
        let mut r = Rng::seeded(1);
        assert!((0..1000).all(|_| (0.0..1.0).contains(&r.f())));
        assert!((0..1000).all(|_| r.below(7) < 7));
        assert_ne!(Rng::seeded(1).next_u64(), Rng::seeded(2).next_u64());
    }

    #[test]
    fn canvas_clips_and_renders_colors_once_per_run() {
        let mut c = Canvas::new(5, 2);
        c.set(-1, 0, 'x', (1, 2, 3));
        c.set(9, 9, 'x', (1, 2, 3));
        c.text(3, 1, "abc", (1, 2, 3));
        assert_eq!(c.plain(), "     \n   ab");
        assert_eq!(c.row(1), "   \x1b[38;2;1;2;3mab");
        c.sprite(0, 0, "a b", (9, 9, 9));
        assert_eq!(c.get(1, 0), ' ');
        c.plot(f32::NAN, 0.0, 'z', (0, 0, 0));
    }

    #[test]
    fn pixels_keep_both_halves() {
        let mut c = Canvas::new(2, 1);
        c.pixel(0, 0, (1, 1, 1));
        c.pixel(0, 1, (2, 2, 2));
        assert_eq!(c.get(0, 0), '▀');
        assert_eq!(c.row(0), "\x1b[48;2;2;2;2m\x1b[38;2;1;1;1m▀\x1b[49m ");
        c.pixel(1, 1, (3, 3, 3));
        c.pixel(1, 0, (4, 4, 4));
        assert_eq!(c.get(1, 0), '▀');
        c.pixel(5, 0, (0, 0, 0));
        c.pixel(0, -1, (0, 0, 0));
    }

    #[test]
    fn noise_is_smooth_and_bounded() {
        for i in 0..500 {
            let (x, y) = (i as f32 * 0.37, i as f32 * 0.11);
            let n = fbm(x, y, 4, 7);
            assert!((0.0..=1.0).contains(&n));
            assert!((noise2(x, y, 3) - noise2(x + 0.01, y, 3)).abs() < 0.05);
        }
    }

    #[test]
    fn args_values_flags_and_errors() {
        let mut a = Args::from("t", "usage", ["--speed", "5", "--cpu", "--palette", "glace"].map(String::from).to_vec());
        assert_eq!(a.speed(), 5);
        assert!(a.flag(&["--cpu"]));
        assert_eq!(a.choice(&["--palette"], &[&["braise"], &["glace", "ice"]]), Some(1));
        assert!(a.finish().is_ok());
        let mut b = Args::from("t", "usage", ["--speed", "9", "--zut"].map(String::from).to_vec());
        assert_eq!(b.speed(), 3);
        assert!(b.finish().is_err());
    }
}
