//! `aecava` : visualiseur audio (spectre en barres) façon cava.
//!
//! ```text
//! aecava                    le son qui sort de la machine
//! aecava --source micro     le micro (entrée par défaut)
//! aecava --demo             sans capture, pour essayer
//! ```
//!
//! Le son de la machine est capté sous Windows (WASAPI) et macOS 14.6 ou
//! plus récent (macOS demande l'autorisation la première fois). Sous Linux,
//! et si aucune capture n'est possible, aecava passe en démo et le dit.
//!
//! Touches : s style, m miroir, ↑ ↓ sensibilité, Espace pause, q quitter.

use aether_cli::scene::{self, ramp, Args, Canvas, Ctx, Key, Scene};
use std::process::ExitCode;

const USAGE: &str = "usage : aecava [--source systeme|micro] [--demo] [--speed 1-5]";
const FFT: usize = 2048;

#[cfg(any(windows, target_os = "macos"))]
mod audio {
    use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
    use std::collections::VecDeque;
    use std::sync::{Arc, Mutex};

    pub struct Capture {
        _stream: cpal::Stream,
        pub buf: Arc<Mutex<VecDeque<f32>>>,
        pub rate: f32,
    }

    fn push(buf: &Arc<Mutex<VecDeque<f32>>>, data: impl Iterator<Item = f32>, channels: usize) {
        let Ok(mut b) = buf.lock() else { return };
        let mut acc = 0.0;
        for (i, s) in data.enumerate() {
            acc += s;
            if (i + 1) % channels == 0 {
                b.push_back(acc / channels as f32);
                acc = 0.0;
            }
        }
        let excess = b.len().saturating_sub(super::FFT * 2);
        b.drain(..excess);
    }

    /// Ouvre la capture : le son de la machine (`system`) ou l'entrée par défaut.
    pub fn open(system: bool) -> Result<Capture, String> {
        let host = cpal::default_host();
        let device = if system { host.default_output_device() } else { host.default_input_device() }.ok_or("aucun périphérique audio")?;
        let supported = if system { device.default_output_config().map_err(|e| e.to_string())? } else { device.default_input_config().map_err(|e| e.to_string())? };
        let channels = supported.channels().max(1) as usize;
        let rate = supported.sample_rate() as f32;
        let format = supported.sample_format();
        let config: cpal::StreamConfig = supported.into();
        let buf = Arc::new(Mutex::new(VecDeque::with_capacity(super::FFT * 2)));
        let b = buf.clone();
        let err = |_e: cpal::StreamError| {};
        // Sur la sortie, une entrée = enregistrement en boucle (loopback).
        let stream = match format {
            cpal::SampleFormat::F32 => device.build_input_stream(&config, move |d: &[f32], _: &_| push(&b, d.iter().copied(), channels), err, None),
            cpal::SampleFormat::I16 => device.build_input_stream(&config, move |d: &[i16], _: &_| push(&b, d.iter().map(|s| *s as f32 / 32768.0), channels), err, None),
            cpal::SampleFormat::U16 => device.build_input_stream(&config, move |d: &[u16], _: &_| push(&b, d.iter().map(|s| (*s as f32 - 32768.0) / 32768.0), channels), err, None),
            cpal::SampleFormat::I32 => device.build_input_stream(&config, move |d: &[i32], _: &_| push(&b, d.iter().map(|s| *s as f32 / 2_147_483_648.0), channels), err, None),
            other => return Err(format!("format audio non pris en charge : {other:?}")),
        }
        .map_err(|e| e.to_string())?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(Capture { _stream: stream, buf, rate })
    }

    impl Capture {
        /// Les derniers échantillons (None s'il n'y en a pas encore assez).
        pub fn window(&self) -> Option<Vec<f32>> {
            let b = self.buf.lock().ok()?;
            (b.len() >= super::FFT).then(|| b.iter().skip(b.len() - super::FFT).copied().collect())
        }
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod audio {
    pub struct Capture {
        pub rate: f32,
    }

    pub fn open(_system: bool) -> Result<Capture, String> {
        Err("capture audio non disponible sous ce système".into())
    }

    impl Capture {
        pub fn window(&self) -> Option<Vec<f32>> {
            None
        }
    }
}

/// Transformée de Fourier rapide en place (taille puissance de 2).
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let a = -std::f32::consts::TAU / len as f32;
        for start in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (s, c) = (a * k as f32).sin_cos();
                let (i, j) = (start + k, start + k + len / 2);
                let tr = re[j] * c - im[j] * s;
                let ti = re[j] * s + im[j] * c;
                re[j] = re[i] - tr;
                im[j] = im[i] - ti;
                re[i] += tr;
                im[i] += ti;
            }
        }
        len <<= 1;
    }
}

/// Énergie de `bands` bandes de fréquences espacées en logarithme.
fn spectrum(samples: &[f32], rate: f32, bands: usize) -> Vec<f32> {
    let n = samples.len();
    let mut re: Vec<f32> = samples.iter().enumerate().map(|(i, s)| s * (0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / n as f32).cos())).collect();
    let mut im = vec![0.0; n];
    fft(&mut re, &mut im);
    let (lo, hi) = (50.0f32, (rate / 2.0).min(14_000.0));
    (0..bands)
        .map(|b| {
            let f0 = lo * (hi / lo).powf(b as f32 / bands as f32);
            let f1 = lo * (hi / lo).powf((b + 1) as f32 / bands as f32);
            let k0 = ((f0 / rate * n as f32) as usize).clamp(1, n / 2 - 1);
            let k1 = ((f1 / rate * n as f32) as usize).clamp(k0 + 1, n / 2);
            (k0..k1).map(|k| (re[k] * re[k] + im[k] * im[k]).sqrt()).fold(0.0, f32::max)
        })
        .collect()
}

struct Cava {
    w: usize,
    h: usize,
    capture: Option<audio::Capture>,
    note: Option<String>,
    levels: Vec<f32>,
    peaks: Vec<f32>,
    gain: f32,
    sensitivity: f32,
    style: usize,
    mirror: bool,
}

impl Cava {
    fn new(capture: Result<audio::Capture, String>) -> Self {
        let (capture, note) = match capture {
            Ok(c) => (Some(c), None),
            Err(e) => (None, Some(format!(" démo · {e} "))),
        };
        Cava { w: 0, h: 0, capture, note, levels: Vec::new(), peaks: Vec::new(), gain: 1.0, sensitivity: 1.0, style: 0, mirror: false }
    }

    fn bars(&self) -> (usize, usize) {
        let (width, gap) = if self.style == 1 { (2, 1) } else { (1, 1) };
        (((self.w.saturating_sub(2)) / (width + gap)).clamp(4, 128), width)
    }

    /// Hauteurs voulues (0 à 1) pour cette image.
    fn targets(&mut self, n: usize, t: f32, cx: &mut Ctx) -> Vec<f32> {
        if let Some(cap) = &self.capture {
            let Some(win) = cap.window() else { return vec![0.0; n] };
            let raw = spectrum(&win, cap.rate, n);
            // Les aigus portent moins d'énergie : on les relève un peu.
            let raw: Vec<f32> = raw.iter().enumerate().map(|(i, v)| v.sqrt() * (1.0 + i as f32 / n as f32 * 1.5)).collect();
            let top = raw.iter().cloned().fold(0.0, f32::max);
            // Gain automatique : suit les pics, ne monte pas sur le silence.
            self.gain = (self.gain * 0.995).max(top).max(0.5);
            return raw.iter().map(|v| (v / self.gain * self.sensitivity).min(1.0)).collect();
        }
        let beat = (t * 0.21).sin().max(0.0).powi(6);
        (0..n)
            .map(|i| {
                let f = i as f32 / n as f32;
                ((t * 0.13 + i as f32 * 0.5).sin() * 0.25 + 0.45 + cx.rng.f() * 0.2) * (1.0 - f * 0.55) * self.sensitivity + beat * (1.0 - f) * 0.4
            })
            .map(|v| v.clamp(0.0, 1.0))
            .collect()
    }
}

impl Scene for Cava {
    fn resize(&mut self, w: usize, h: usize, _cx: &mut Ctx) {
        self.w = w;
        self.h = h;
        let (n, _) = self.bars();
        self.levels = vec![0.0; n];
        self.peaks = vec![0.0; n];
    }

    fn tick(&mut self, cv: &mut Canvas, cx: &mut Ctx) {
        let c = cx.colors;
        let (n, bw) = self.bars();
        if self.levels.len() != n {
            self.levels = vec![0.0; n];
            self.peaks = vec![0.0; n];
        }
        let targets = self.targets(n, cx.t as f32, cx);
        let stops = [c.green, c.cyan, c.blue, c.accent, c.pink, c.red];
        let rows = self.h.saturating_sub(2) as f32;
        let total = n * (bw + 1) - 1;
        let x0 = (self.w.saturating_sub(total) / 2) as i32;
        let base = if self.mirror { self.h as i32 / 2 } else { self.h as i32 - 2 };
        let span = if self.mirror { rows / 2.0 } else { rows };
        for (i, &t) in targets.iter().enumerate().take(n) {
            // Monte vite, retombe doucement.
            self.levels[i] = if t > self.levels[i] { t } else { self.levels[i] * 0.82 + t * 0.18 };
            self.peaks[i] = if self.levels[i] > self.peaks[i] { self.levels[i] } else { (self.peaks[i] - 0.012).max(0.0) };
            let hgt = self.levels[i] * span;
            let full = hgt.floor() as i32;
            let frac = hgt - hgt.floor();
            let x = x0 + (i * (bw + 1)) as i32;
            for dx in 0..bw as i32 {
                for j in 0..full {
                    let col = ramp(&stops, j as f32 / span.max(1.0));
                    let ch = if self.style == 2 { if j == full - 1 { '•' } else { '·' } } else { '█' };
                    let ch_col = if self.style == 2 && j != full - 1 { c.fade(col, 0.4) } else { col };
                    cv.set(x + dx, base - j, ch, ch_col);
                    if self.mirror {
                        cv.set(x + dx, base + 1 + j, if self.style == 2 { ch } else { '▓' }, c.fade(col, 0.45));
                    }
                }
                if frac > 0.25 && self.style != 2 {
                    cv.set(x + dx, base - full, if frac > 0.66 { '▆' } else if frac > 0.45 { '▄' } else { '▂' }, ramp(&stops, full as f32 / span.max(1.0)));
                }
                let py = base - (self.peaks[i] * span).round() as i32;
                if py < base - full && self.style != 2 {
                    cv.set(x + dx, py, '▔', c.fg);
                }
                if !self.mirror && hgt > 1.5 {
                    cv.set(x + dx, base + 1, '▀', c.dim);
                }
            }
        }
        if let Some(note) = &self.note {
            cv.text(1, self.h as i32 - 1, note, c.muted);
        }
    }

    fn key(&mut self, k: Key, cx: &mut Ctx) -> bool {
        match k {
            Key::Char('s') => {
                self.style = (self.style + 1) % 3;
                cx.say(["barres fines", "barres larges", "points"][self.style]);
            }
            Key::Char('m') => self.mirror = !self.mirror,
            Key::Up => self.sensitivity = (self.sensitivity * 1.2).min(5.0),
            Key::Down => self.sensitivity = (self.sensitivity / 1.2).max(0.2),
            _ => return false,
        }
        true
    }

    fn frame_ms(&self) -> u64 {
        33
    }

    fn keys(&self) -> &'static [(&'static str, &'static str)] {
        &[("s", "style"), ("m", "miroir"), ("↑ ↓", "sensibilité")]
    }
}

fn main() -> ExitCode {
    let mut a = Args::new("aecava", USAGE);
    let source = a.choice(&["--source"], &[&["systeme", "système", "system", "sortie"], &["micro", "mic", "entree", "entrée"]]).unwrap_or(0);
    let demo = a.flag(&["--demo", "--démo"]);
    let speed = a.speed();
    if let Err(code) = a.finish() {
        return code;
    }
    let capture = if demo { Err("mode démo demandé".to_string()) } else { audio::open(source == 0) };
    scene::run("aecava", speed, Cava::new(capture))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runs_at_every_size() {
        for style in 0..3 {
            scene::smoke(|| {
                let mut c = Cava::new(Err("test".into()));
                c.style = style;
                c.mirror = style == 1;
                c
            });
        }
    }

    #[test]
    fn a_pure_tone_lights_its_own_band() {
        let rate = 48_000.0;
        let tone: Vec<f32> = (0..FFT).map(|i| (std::f32::consts::TAU * 1000.0 * i as f32 / rate).sin()).collect();
        let s = spectrum(&tone, rate, 24);
        let best = s.iter().enumerate().max_by(|a, b| a.1.total_cmp(b.1)).unwrap().0;
        // 1 kHz tombe dans la bande dont les bornes l'encadrent.
        let (lo, hi) = (50.0f32, 14_000.0f32);
        let f0 = lo * (hi / lo).powf(best as f32 / 24.0);
        let f1 = lo * (hi / lo).powf((best + 1) as f32 / 24.0);
        assert!(f0 <= 1000.0 && 1000.0 <= f1 * 1.05, "bande {best} : {f0}–{f1}");
    }
}
