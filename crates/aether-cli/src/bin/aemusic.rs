//! `aemusic` : le morceau en cours et la télécommande.
//!
//! Windows : n'importe quel lecteur qui s'affiche dans le panneau média du
//! système (Spotify, navigateur, lecteur Windows…). macOS : Spotify ou
//! Musique. Linux : tout lecteur MPRIS, par `playerctl`.
//!
//! Espace lecture / pause, `n` ou → suivant, `b` ou ← précédent, `q` quitter.
//! `aemusic --line` : une ligne courte (« ♪ Artiste — Titre »), code 1 si rien ne joue.

use aether_cli::tui::{bold, fg, Palette, Screen};
use aether_cli::widgets::{self, key_within};
use aether_cli::{fit, visible_width};
use crossterm::event::KeyCode;
use std::process::ExitCode;
use std::sync::mpsc;
use std::time::{Duration, Instant};

#[derive(Debug, Clone, PartialEq, Default)]
struct Track {
    player: String,
    title: String,
    artist: String,
    album: String,
    playing: bool,
    /// Secondes.
    position: f64,
    duration: f64,
}

#[derive(Clone, Copy, Debug)]
enum Action {
    Toggle,
    Next,
    Previous,
}

/// « Lecteur⇥état⇥titre⇥artiste⇥album⇥position⇥durée » (macOS et Linux).
#[cfg_attr(windows, allow(dead_code))]
fn parse_fields(line: &str, duration_unit: f64, position_unit: f64) -> Option<Track> {
    let f: Vec<&str> = line.trim_end_matches(['\n', '\r']).split('\t').collect();
    if f.len() < 7 || f[2].trim().is_empty() {
        return None;
    }
    let num = |s: &str| s.trim().replace(',', ".").parse::<f64>().unwrap_or(0.0);
    let state = f[1].to_lowercase();
    if state == "stopped" {
        return None;
    }
    Some(Track {
        player: f[0].to_string(),
        playing: state == "playing",
        title: f[2].to_string(),
        artist: f[3].to_string(),
        album: f[4].to_string(),
        position: num(f[5]) / position_unit,
        duration: num(f[6]) / duration_unit,
    })
}

#[cfg(target_os = "macos")]
mod platform {
    use super::*;

    const SCRIPT: &str = r#"
with timeout of 3 seconds
set out to ""
if application "Spotify" is running then
  tell application "Spotify"
    if player state is not stopped then
      set out to "Spotify" & tab & (player state as string) & tab & (name of current track) & tab & (artist of current track) & tab & (album of current track) & tab & (player position as string) & tab & ((duration of current track) as string)
    end if
  end tell
end if
if out is "" and application "Music" is running then
  tell application "Music"
    if player state is not stopped then
      set out to "Musique" & tab & (player state as string) & tab & (name of current track) & tab & (artist of current track) & tab & (album of current track) & tab & (player position as string) & tab & ((duration of current track) * 1000 as string)
    end if
  end tell
end if
return out
end timeout
"#;

    pub fn now_playing() -> Result<Option<Track>, String> {
        let out = widgets::capture("osascript", &["-e", SCRIPT]).map_err(|e| {
            if e.contains("-1743") {
                "autorisez le terminal à piloter Spotify / Musique (Réglages système → Confidentialité → Automatisation)".to_string()
            } else if e.contains("-1712") {
                "le lecteur ne répond pas (autorisation d'automatisation en attente ?)".to_string()
            } else {
                e
            }
        })?;
        // Spotify donne la durée en millisecondes, la position en secondes.
        Ok(parse_fields(&out, 1000.0, 1.0))
    }

    pub fn control(player: &str, a: Action) -> Result<(), String> {
        let app = if player == "Musique" { "Music" } else { "Spotify" };
        let verb = match a {
            Action::Toggle => "playpause",
            Action::Next => "next track",
            Action::Previous => "previous track",
        };
        widgets::capture("osascript", &["-e", &format!("tell application \"{app}\" to {verb}")]).map(|_| ())
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod platform {
    use super::*;

    pub fn now_playing() -> Result<Option<Track>, String> {
        let fmt = "{{playerName}}\t{{lc(status)}}\t{{title}}\t{{artist}}\t{{album}}\t{{position}}\t{{mpris:length}}";
        match widgets::capture("playerctl", &["metadata", "--format", fmt]) {
            // Microsecondes pour la position comme pour la durée.
            Ok(out) => Ok(parse_fields(&out, 1_000_000.0, 1_000_000.0)),
            Err(e) if e.contains("introuvable") => Err("playerctl introuvable (paquet playerctl)".into()),
            Err(_) => Ok(None),
        }
    }

    pub fn control(_player: &str, a: Action) -> Result<(), String> {
        let verb = match a {
            Action::Toggle => "play-pause",
            Action::Next => "next",
            Action::Previous => "previous",
        };
        widgets::capture("playerctl", &[verb]).map(|_| ())
    }
}

#[cfg(windows)]
mod platform {
    use super::*;
    use windows::Media::Control::{GlobalSystemMediaTransportControlsSessionManager as Manager, GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status};

    fn err(e: windows::core::Error) -> String {
        e.message().to_string()
    }

    fn session() -> Result<Option<windows::Media::Control::GlobalSystemMediaTransportControlsSession>, String> {
        let mgr = Manager::RequestAsync().map_err(err)?.join().map_err(err)?;
        Ok(mgr.GetCurrentSession().ok())
    }

    /// Maintenant, en unités de 100 ns depuis 1601 (format des DateTime de WinRT).
    fn now_filetime() -> i64 {
        let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as i64 / 100).unwrap_or(0);
        unix + 116_444_736_000_000_000
    }

    pub fn now_playing() -> Result<Option<Track>, String> {
        let Some(s) = session()? else { return Ok(None) };
        let props = s.TryGetMediaPropertiesAsync().map_err(err)?.join().map_err(err)?;
        let title = props.Title().map(|h| h.to_string()).unwrap_or_default();
        if title.is_empty() {
            return Ok(None);
        }
        let playing = s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).map(|st| st == Status::Playing).unwrap_or(false);
        let tl = s.GetTimelineProperties().map_err(err)?;
        let mut position = tl.Position().map(|t| t.Duration as f64 / 1e7).unwrap_or(0.0);
        let duration = tl.EndTime().map(|t| t.Duration as f64 / 1e7).unwrap_or(0.0);
        // La position date de la dernière mise à jour du lecteur : on la rattrape.
        if playing {
            if let Ok(updated) = tl.LastUpdatedTime() {
                let late = (now_filetime() - updated.UniversalTime) as f64 / 1e7;
                if (0.0..36_000.0).contains(&late) {
                    position += late;
                }
            }
        }
        let app = s.SourceAppUserModelId().map(|h| h.to_string()).unwrap_or_default();
        let player = app.rsplit(['\\', '!']).next().unwrap_or(&app).trim_end_matches(".exe").to_string();
        Ok(Some(Track {
            player,
            title,
            artist: props.Artist().map(|h| h.to_string()).unwrap_or_default(),
            album: props.AlbumTitle().map(|h| h.to_string()).unwrap_or_default(),
            playing,
            position: if duration > 0.0 { position.min(duration) } else { position },
            duration,
        }))
    }

    pub fn control(_player: &str, a: Action) -> Result<(), String> {
        let Some(s) = session()? else { return Err("aucun lecteur".into()) };
        let op = match a {
            Action::Toggle => s.TryTogglePlayPauseAsync(),
            Action::Next => s.TrySkipNextAsync(),
            Action::Previous => s.TrySkipPreviousAsync(),
        };
        op.map_err(err)?.join().map_err(err).map(|_| ())
    }
}

fn clock(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    if s >= 3600 {
        format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{}:{:02}", s / 60, s % 60)
    }
}

fn progress(pal: &Palette, pos: f64, dur: f64, width: usize) -> String {
    if dur <= 0.0 || width < 3 {
        return fg(&pal.selection, &"─".repeat(width));
    }
    let done = ((pos / dur).clamp(0.0, 1.0) * (width - 1) as f64).round() as usize;
    format!("{}{}{}", fg(&pal.accent, &"━".repeat(done)), bold(&pal.text, "●"), fg(&pal.selection, &"─".repeat(width - 1 - done)))
}

/// Égaliseur décoratif : des barres qui dansent pendant la lecture.
fn equalizer(t: f64, bars: usize, height: usize, playing: bool) -> Vec<String> {
    const LEVELS: [char; 9] = [' ', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let vals: Vec<f64> = (0..bars)
        .map(|i| {
            if !playing {
                return 0.08;
            }
            let i = i as f64;
            let a = (t * (2.1 + (i * 0.37) % 1.7) + i * 1.3).sin();
            let b = (t * (3.3 + (i * 0.53) % 2.1) + i * 0.7).sin();
            // Plus de graves à gauche, comme un vrai spectre.
            let tilt = 1.0 - i / bars as f64 * 0.45;
            ((a * 0.6 + b * 0.4 + 1.0) / 2.0 * tilt).clamp(0.05, 1.0)
        })
        .collect();
    (0..height)
        .map(|row| {
            let from_bottom = (height - 1 - row) as f64;
            vals.iter()
                .map(|v| {
                    let fill = (v * height as f64 - from_bottom).clamp(0.0, 1.0);
                    let c = LEVELS[(fill * 8.0).round() as usize];
                    format!("{c}{c} ")
                })
                .collect()
        })
        .collect()
}

fn line(t: &Track) -> String {
    let who = if t.artist.is_empty() { t.title.clone() } else { format!("{} — {}", t.artist, t.title) };
    format!("{} {who}", if t.playing { "♪" } else { "⏸" })
}

fn run() -> std::io::Result<()> {
    let pal = Palette::current();
    let (tx, rx) = mpsc::channel::<Result<Option<Track>, String>>();
    let (wake_tx, wake_rx) = mpsc::channel::<()>();
    std::thread::spawn(move || loop {
        if tx.send(platform::now_playing()).is_err() {
            break;
        }
        let _ = wake_rx.recv_timeout(Duration::from_millis(1000));
    });
    let mut state: Result<Option<Track>, String> = Ok(None);
    let mut got_at = Instant::now();
    let mut loaded = false;
    let mut message = String::new();
    let start = Instant::now();
    let mut screen = Screen::enter()?;
    screen.clear()?;
    loop {
        while let Ok(s) = rx.try_recv() {
            state = s;
            got_at = Instant::now();
            loaded = true;
        }
        let (cols, rows) = aether_cli::tui::size();
        let w = cols.clamp(20, 72);
        let x = ((cols - w) / 2) as u16;
        let mut lines: Vec<String> = Vec::new();
        let mut player = String::new();
        match &state {
            _ if !loaded => lines.push(fg(&pal.muted, "Recherche d'un lecteur…")),
            Err(e) => lines.push(fg(&pal.bad, e)),
            Ok(None) => {
                lines.push(bold(&pal.text, "Rien ne joue."));
                lines.push(fg(&pal.muted, if cfg!(target_os = "macos") { "Lancez Spotify ou Musique." } else { "Lancez un lecteur (Spotify, navigateur…)." }));
            }
            Ok(Some(t)) => {
                player = t.player.clone();
                let pos = if t.playing { t.position + got_at.elapsed().as_secs_f64() } else { t.position };
                let pos = if t.duration > 0.0 { pos.min(t.duration) } else { pos };
                lines.push(format!("{} {}", fg(&pal.accent, if t.playing { "♪" } else { "⏸" }), bold(&pal.text, fit(&t.title, w - 2).trim_end())));
                let sub = [t.artist.as_str(), t.album.as_str()].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" — ");
                lines.push(format!("  {}", fg(&pal.muted, fit(&sub, w - 2).trim_end())));
                lines.push(String::new());
                let times = format!(" {} / {}", clock(pos), clock(t.duration));
                lines.push(format!("{}{}", progress(&pal, pos, t.duration, w.saturating_sub(times.len() + 1)), fg(&pal.muted, &times)));
                lines.push(String::new());
                let bars = (w / 3).min(24);
                for (i, l) in equalizer(start.elapsed().as_secs_f64(), bars, 4, t.playing).into_iter().enumerate() {
                    let c = [&pal.bad, &pal.warn, &pal.accent, &pal.accent][i];
                    lines.push(fg(c, &l));
                }
            }
        }
        lines.push(String::new());
        lines.push(format!("{} précédent   {} lecture/pause   {} suivant   {} quitter", bold(&pal.text, "b"), bold(&pal.text, "espace"), bold(&pal.text, "n"), bold(&pal.text, "q")));
        let y0 = rows.saturating_sub(lines.len() + 2) / 2;
        screen.begin()?;
        screen.clear()?;
        if !player.is_empty() {
            let p = fg(&pal.muted, &player);
            screen.line((cols.saturating_sub(visible_width(&p)) / 2) as u16, y0.saturating_sub(2) as u16, &p)?;
        }
        for (i, l) in lines.iter().enumerate() {
            screen.line(x, (y0 + i) as u16, l)?;
        }
        if !message.is_empty() {
            screen.line(x, (rows - 1) as u16, &fg(&pal.warn, &message))?;
        }
        screen.end()?;

        let Some(k) = key_within(Duration::from_millis(80))? else { continue };
        let action = match k.code {
            KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
            _ if widgets::is_ctrl_c(&k) => return Ok(()),
            KeyCode::Char(' ') | KeyCode::Char('p') => Action::Toggle,
            KeyCode::Char('n') | KeyCode::Right => Action::Next,
            KeyCode::Char('b') | KeyCode::Left => Action::Previous,
            _ => continue,
        };
        message = match platform::control(&player, action) {
            Ok(()) => String::new(),
            Err(e) => format!("Commande refusée : {e}"),
        };
        // État à jour sans attendre la prochaine seconde.
        if let Ok(Some(t)) = &mut state {
            if matches!(action, Action::Toggle) {
                t.position += got_at.elapsed().as_secs_f64() * t.playing as u8 as f64;
                got_at = Instant::now();
                t.playing = !t.playing;
            }
        }
        std::thread::sleep(Duration::from_millis(150));
        let _ = wake_tx.send(());
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("-h" | "--help") => {
            println!("usage : aemusic           morceau en cours et télécommande");
            println!("        aemusic --line    une ligne courte (code 1 si rien ne joue)");
            ExitCode::SUCCESS
        }
        Some("--line") => match platform::now_playing() {
            Ok(Some(t)) => {
                println!("{}", line(&t));
                ExitCode::SUCCESS
            }
            Ok(None) => ExitCode::from(1),
            Err(e) => {
                eprintln!("aemusic : {e}");
                ExitCode::from(1)
            }
        },
        Some(_) => {
            eprintln!("usage : aemusic [--line]");
            ExitCode::from(2)
        }
        None => match run() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("aemusic : {e}");
                ExitCode::from(1)
            }
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_players() {
        let t = parse_fields("Spotify\tplaying\tTitre\tArtiste\tAlbum\t83,5\t225000\n", 1000.0, 1.0).unwrap();
        assert_eq!((t.title.as_str(), t.playing, t.position, t.duration), ("Titre", true, 83.5, 225.0));
        assert_eq!(line(&t), "♪ Artiste — Titre");
        let l = parse_fields("spotify\tpaused\tT\t\t\t1500000\t3000000", 1e6, 1e6).unwrap();
        assert_eq!((l.playing, l.position, l.duration), (false, 1.5, 3.0));
        assert_eq!(line(&l), "⏸ T");
        assert!(parse_fields("Spotify\tstopped\tT\ta\tb\t0\t0", 1.0, 1.0).is_none());
        assert!(parse_fields("", 1.0, 1.0).is_none());
    }

    #[test]
    fn clock_and_bars() {
        assert_eq!(clock(65.4), "1:05");
        assert_eq!(clock(3725.0), "1:02:05");
        let eq = equalizer(1.0, 5, 3, true);
        assert_eq!(eq.len(), 3);
        assert!(eq.iter().all(|r| r.chars().count() == 15));
        let still = equalizer(1.0, 4, 2, false);
        assert!(still[0].trim().is_empty());
    }
}
