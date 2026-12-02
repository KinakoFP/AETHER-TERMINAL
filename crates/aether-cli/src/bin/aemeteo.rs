//! `aemeteo` : la météo dans le terminal (données de wttr.in, par `curl`).
//!
//!   aemeteo              météo du lieu deviné par wttr.in (ou $AETHER_METEO)
//!   aemeteo Lyon         météo d'une ville
//!   aemeteo --line       une ligne courte (barre d'état, invite)
//!   aemeteo --watch      plein écran, actualisé toutes les 15 minutes
//!
//! Les réponses sont gardées 10 minutes dans data/ pour ne pas interroger
//! le service à chaque invite.

use aether_cli::tui::{bold, fg, Palette, Screen};
use aether_cli::widgets::{self, capture, key_within};
use aether_cli::{big_text, fit, visible_width};
use chrono::{Datelike, NaiveDate};
use crossterm::event::KeyCode;
use serde_json::Value;
use std::process::ExitCode;
use std::time::{Duration, Instant, SystemTime};

#[derive(Debug, Clone, Copy, PartialEq)]
enum Sky {
    Sun,
    Partly,
    Cloud,
    Fog,
    Rain,
    Storm,
    Snow,
}

/// Codes météo de WorldWeatherOnline (utilisés par wttr.in).
fn sky(code: u32) -> Sky {
    match code {
        113 => Sky::Sun,
        116 => Sky::Partly,
        119 | 122 => Sky::Cloud,
        143 | 248 | 260 => Sky::Fog,
        200 | 386 | 389 | 392 | 395 => Sky::Storm,
        179 | 182 | 185 | 227 | 230 | 281 | 284 | 311 | 314 | 317 | 320 | 323 | 326 | 329 | 332 | 335 | 338 | 350 | 362 | 365 | 368 | 371 | 374 | 377 => Sky::Snow,
        _ => Sky::Rain,
    }
}

fn icon(s: Sky) -> [&'static str; 5] {
    match s {
        Sky::Sun => ["    \\   /    ", "     .-.     ", "  ― (   ) ―  ", "     `-'     ", "    /   \\    "],
        Sky::Partly => ["   \\  /      ", " _ /\"\".-.    ", "   \\_(   ).  ", "   /(___(__) ", "             "],
        Sky::Cloud => ["             ", "     .--.    ", "  .-(    ).  ", " (___.__)__) ", "             "],
        Sky::Fog => ["             ", " _ - _ - _ - ", "  _ - _ - _  ", " _ - _ - _ - ", "             "],
        Sky::Rain => ["     .-.     ", "    (   ).   ", "   (___(__)  ", "    ʻ ʻ ʻ ʻ  ", "   ʻ ʻ ʻ ʻ   "],
        Sky::Storm => ["     .-.     ", "    (   ).   ", "   (___(__)  ", "    ʻ ϟ ʻ ϟ  ", "   ʻ ʻ ϟ ʻ   "],
        Sky::Snow => ["     .-.     ", "    (   ).   ", "   (___(__)  ", "    *  *  *  ", "   *  *  *   "],
    }
}

fn symbol(s: Sky) -> &'static str {
    match s {
        Sky::Sun => "☀",
        Sky::Partly => "⛅",
        Sky::Cloud => "☁",
        Sky::Fog => "🌫",
        Sky::Rain => "🌧",
        Sky::Storm => "⛈",
        Sky::Snow => "❄",
    }
}

fn icon_color(pal: &Palette, s: Sky, row: usize) -> &str {
    match (s, row) {
        (Sky::Sun, _) => &pal.warn,
        (Sky::Partly, 0 | 1) => &pal.warn,
        (Sky::Rain, 3 | 4) => &pal.info,
        (Sky::Storm, 3 | 4) => &pal.warn,
        (Sky::Snow, 3 | 4) => &pal.text,
        _ => &pal.muted,
    }
}

#[derive(Debug, Clone, PartialEq)]
struct Day {
    date: String,
    min: i32,
    max: i32,
    sky: Sky,
    desc: String,
    rain: u32,
}

#[derive(Debug, Clone, PartialEq)]
struct Weather {
    place: String,
    temp: i32,
    feels: i32,
    desc: String,
    sky: Sky,
    humidity: u32,
    wind: u32,
    wind_dir: String,
    pressure: u32,
    sunrise: String,
    sunset: String,
    days: Vec<Day>,
}

fn s(v: &Value, path: &[&str]) -> String {
    let mut cur = v;
    for p in path {
        cur = match p.parse::<usize>() {
            Ok(i) => cur.get(i),
            Err(_) => cur.get(*p),
        }
        .unwrap_or(&Value::Null);
    }
    cur.as_str().map(String::from).unwrap_or_default()
}

fn n<T: std::str::FromStr + Default>(v: &Value, path: &[&str]) -> T {
    s(v, path).trim().parse().unwrap_or_default()
}

/// « 04:56 PM » → « 16:56 ».
fn time24(t: &str) -> String {
    let t = t.trim();
    let (hm, pm) = match t.split_once(' ') {
        Some((hm, ap)) => (hm, ap.eq_ignore_ascii_case("PM")),
        None => (t, false),
    };
    let Some((h, m)) = hm.split_once(':') else { return t.to_string() };
    let mut h: u32 = h.parse().unwrap_or(0);
    if pm && h < 12 {
        h += 12;
    } else if !pm && h == 12 && t.to_uppercase().ends_with("AM") {
        h = 0;
    }
    format!("{h:02}:{m}")
}

/// Rose des vents en français (W → O).
fn wind_fr(d: &str) -> String {
    d.replace('W', "O")
}

fn parse(text: &str) -> Result<Weather, String> {
    let v: Value = serde_json::from_str(text).map_err(|_| "réponse illisible de wttr.in".to_string())?;
    let c = v.get("current_condition").and_then(|c| c.get(0)).ok_or("lieu inconnu de wttr.in")?;
    let desc = |x: &Value| {
        let fr = s(x, &["lang_fr", "0", "value"]);
        if fr.is_empty() { s(x, &["weatherDesc", "0", "value"]) } else { fr }
    };
    let area = v.get("nearest_area").and_then(|a| a.get(0)).cloned().unwrap_or(Value::Null);
    let city = s(&area, &["areaName", "0", "value"]);
    let country = s(&area, &["country", "0", "value"]);
    let place = [city, country].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ");
    let days = v
        .get("weather")
        .and_then(Value::as_array)
        .map(|ws| {
            ws.iter()
                .map(|w| {
                    let mid = w.get("hourly").and_then(|h| h.get(4).or_else(|| h.get(0))).cloned().unwrap_or(Value::Null);
                    let rain = w.get("hourly").and_then(Value::as_array).map(|h| h.iter().map(|x| n::<u32>(x, &["chanceofrain"])).max().unwrap_or(0)).unwrap_or(0);
                    Day { date: s(w, &["date"]), min: n(w, &["mintempC"]), max: n(w, &["maxtempC"]), sky: sky(n(&mid, &["weatherCode"])), desc: desc(&mid), rain }
                })
                .collect()
        })
        .unwrap_or_default();
    let w0 = v.get("weather").and_then(|w| w.get(0)).cloned().unwrap_or(Value::Null);
    Ok(Weather {
        place,
        temp: n(c, &["temp_C"]),
        feels: n(c, &["FeelsLikeC"]),
        desc: desc(c),
        sky: sky(n(c, &["weatherCode"])),
        humidity: n(c, &["humidity"]),
        wind: n(c, &["windspeedKmph"]),
        wind_dir: wind_fr(&s(c, &["winddir16Point"])),
        pressure: n(c, &["pressure"]),
        sunrise: time24(&s(&w0, &["astronomy", "0", "sunrise"])),
        sunset: time24(&s(&w0, &["astronomy", "0", "sunset"])),
        days,
    })
}

/// wttr.in donne souvent un quartier (« Saint-Merri ») : on garde la ville demandée.
fn with_city(mut w: Weather, city: &str) -> Weather {
    let city = city.trim();
    if !city.is_empty() {
        let mut c = city.chars();
        let name: String = c.next().map(|f| f.to_uppercase().chain(c).collect()).unwrap_or_default();
        let country = w.place.rsplit_once(", ").map(|(_, c)| c.to_string()).unwrap_or_default();
        w.place = if country.is_empty() { name } else { format!("{name}, {country}") };
    }
    w
}

fn cache_name(city: &str) -> String {
    let slug: String = city.chars().map(|c| if c.is_alphanumeric() { c.to_ascii_lowercase() } else { '-' }).collect();
    format!("aemeteo-{}.json", if slug.is_empty() { "ici".into() } else { slug })
}

fn fetch(city: &str, fresh: bool) -> Result<Weather, String> {
    let cache = widgets::data_file(&cache_name(city));
    if !fresh {
        let young = std::fs::metadata(&cache).and_then(|m| m.modified()).ok().and_then(|t| SystemTime::now().duration_since(t).ok()).is_some_and(|d| d < Duration::from_secs(600));
        if young {
            if let Ok(w) = std::fs::read_to_string(&cache).map_err(|e| e.to_string()).and_then(|t| parse(&t)) {
                return Ok(with_city(w, city));
            }
        }
    }
    let place: String = city.trim().replace(' ', "+");
    let url = format!("https://wttr.in/{place}?format=j1&lang=fr");
    let text = capture("curl", &["-sS", "--max-time", "12", "-H", "Accept-Language: fr", &url]).map_err(|e| format!("pas de réponse de wttr.in ({e})"))?;
    let w = with_city(parse(&text)?, city);
    if let Some(d) = cache.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(&cache, &text);
    Ok(w)
}

fn temp_color(pal: &Palette, t: i32) -> &str {
    match t {
        i32::MIN..=0 => &pal.info,
        1..=14 => &pal.text,
        15..=26 => &pal.ok,
        27..=32 => &pal.warn,
        _ => &pal.bad,
    }
}

fn day_name(date: &str, i: usize) -> String {
    match i {
        0 => "Aujourd'hui".into(),
        1 => "Demain".into(),
        _ => NaiveDate::parse_from_str(date, "%Y-%m-%d")
            .map(|d| {
                let names = ["lundi", "mardi", "mercredi", "jeudi", "vendredi", "samedi", "dimanche"];
                format!("{} {}", names[d.weekday().num_days_from_monday() as usize], d.day())
            })
            .unwrap_or_else(|_| date.to_string()),
    }
}

/// Fiche complète (lignes colorées).
fn card(pal: &Palette, w: &Weather) -> Vec<String> {
    let ic = icon(w.sky);
    let big = big_text(&format!("{}°C", w.temp));
    let mut out = Vec::new();
    out.push(format!("  {}", bold(&pal.accent, if w.place.is_empty() { "Météo" } else { &w.place })));
    out.push(format!("  {}", fg(&pal.muted, &w.desc)));
    out.push(String::new());
    for i in 0..5 {
        out.push(format!("  {}   {}", fg(icon_color(pal, w.sky, i), ic[i]), fg(temp_color(pal, w.temp), &big[i])));
    }
    out.push(String::new());
    let kv = |k: &str, v: String| format!("  {}{v}", fg(&pal.muted, &fit(k, 12)));
    out.push(kv("Ressenti", fg(temp_color(pal, w.feels), &format!("{} °C", w.feels))));
    out.push(kv("Vent", format!("{} km/h {}", w.wind, w.wind_dir)));
    out.push(kv("Humidité", format!("{} %", w.humidity)));
    out.push(kv("Pression", format!("{} hPa", w.pressure)));
    if !w.sunrise.is_empty() {
        out.push(kv("Soleil", format!("{} → {}", w.sunrise, w.sunset)));
    }
    if !w.days.is_empty() {
        out.push(String::new());
        for (i, d) in w.days.iter().enumerate() {
            let rain = if d.rain >= 30 { fg(&pal.info, &format!("  pluie {} %", d.rain)) } else { String::new() };
            out.push(format!(
                "  {} {} {} {}{}",
                bold(&pal.text, &fit(&day_name(&d.date, i), 13)),
                fit(symbol(d.sky), 2),
                fit(&format!("{} / {}", fg(temp_color(pal, d.min), &format!("{:>3}°", d.min)), fg(temp_color(pal, d.max), &format!("{:>3}°", d.max))), 11),
                fg(&pal.muted, &d.desc),
                rain
            ));
        }
    }
    out
}

fn line(w: &Weather) -> String {
    format!("{} {}°C {}", symbol(w.sky), w.temp, w.desc)
}

fn watch(city: &str) -> std::io::Result<()> {
    let pal = Palette::current();
    let mut data = fetch(city, false);
    let mut fetched = Instant::now();
    let mut screen = Screen::enter()?;
    screen.clear()?;
    loop {
        if fetched.elapsed() > Duration::from_secs(900) {
            data = fetch(city, true);
            fetched = Instant::now();
        }
        let (cols, rows) = aether_cli::tui::size();
        let lines = match &data {
            Ok(w) => card(&pal, w),
            Err(e) => vec![fg(&pal.bad, &format!("  {e}"))],
        };
        let width = lines.iter().map(|l| visible_width(l)).max().unwrap_or(0);
        let x = cols.saturating_sub(width) / 2;
        let y = rows.saturating_sub(lines.len() + 2) / 2;
        screen.begin()?;
        screen.clear()?;
        for (i, l) in lines.iter().enumerate() {
            screen.line(x as u16, (y + i) as u16, l)?;
        }
        let mins = fetched.elapsed().as_secs() / 60;
        let foot = fg(&pal.muted, &format!("mis à jour il y a {mins} min · r actualiser · q quitter"));
        screen.line(((cols.saturating_sub(visible_width(&foot))) / 2) as u16, (rows - 1) as u16, &foot)?;
        screen.end()?;
        if let Some(k) = key_within(Duration::from_secs(30))? {
            match k.code {
                KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
                KeyCode::Char('r') => {
                    data = fetch(city, true);
                    fetched = Instant::now();
                }
                _ if widgets::is_ctrl_c(&k) => return Ok(()),
                _ => {}
            }
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("usage : aemeteo [ville] [--line | --watch] [--fresh]");
        println!("Sans ville : $AETHER_METEO, sinon le lieu deviné par wttr.in.");
        return ExitCode::SUCCESS;
    }
    let flag = |f: &str| args.iter().any(|a| a == f);
    let words: Vec<&str> = args.iter().filter(|a| !a.starts_with("--")).map(String::as_str).collect();
    let city = if words.is_empty() { std::env::var("AETHER_METEO").unwrap_or_default() } else { words.join(" ") };
    if flag("--watch") {
        return match watch(&city) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("aemeteo : {e}");
                ExitCode::from(1)
            }
        };
    }
    match fetch(&city, flag("--fresh")) {
        Ok(w) if flag("--line") => {
            println!("{}", line(&w));
            ExitCode::SUCCESS
        }
        Ok(w) => {
            let pal = Palette::current();
            println!();
            for l in card(&pal, &w) {
                println!("{l}");
            }
            println!();
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("aemeteo : {e}");
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"{"current_condition":[{"FeelsLikeC":"7","humidity":"81","lang_fr":[{"value":"Pluie éparse à proximité"}],"pressure":"1028","temp_C":"8","weatherCode":"176","winddir16Point":"WSW","windspeedKmph":"10"}],
    "nearest_area":[{"areaName":[{"value":"Paris"}],"country":[{"value":"France"}]}],
    "weather":[{"date":"2026-12-02","maxtempC":"9","mintempC":"5","astronomy":[{"sunrise":"08:24 AM","sunset":"04:56 PM"}],"hourly":[{"chanceofrain":"10","weatherCode":"113"},{},{},{},{"chanceofrain":"80","weatherCode":"116","lang_fr":[{"value":"Partiellement nuageux"}]}]},
    {"date":"2026-12-05","maxtempC":"-1","mintempC":"-4","hourly":[{"weatherCode":"338"}]}]}"#;

    #[test]
    fn parses_wttr() {
        let w = parse(SAMPLE).unwrap();
        assert_eq!((w.place.as_str(), w.temp, w.feels, w.sky), ("Paris, France", 8, 7, Sky::Rain));
        assert_eq!((w.sunrise.as_str(), w.sunset.as_str(), w.wind_dir.as_str()), ("08:24", "16:56", "OSO"));
        assert_eq!(w.days.len(), 2);
        assert_eq!((w.days[0].sky, w.days[0].rain), (Sky::Partly, 80));
        assert_eq!((w.days[1].min, w.days[1].sky), (-4, Sky::Snow));
        assert_eq!(day_name("2026-12-05", 2), "samedi 5");
        assert_eq!(line(&w), "🌧 8°C Pluie éparse à proximité");
        assert!(parse("{}").is_err());
        assert_eq!(time24("12:05 AM"), "00:05");
        assert_eq!(cache_name("Le Mans"), "aemeteo-le-mans.json");
        assert_eq!(with_city(w.clone(), "lyon").place, "Lyon, France");
    }

    #[test]
    fn card_has_big_temperature() {
        let pal = Palette::current();
        let c = card(&pal, &parse(SAMPLE).unwrap());
        assert!(c.iter().any(|l| aether_cli::strip_ansi(l).contains("██")));
        assert_eq!(icon(Sky::Sun).iter().map(|l| l.chars().count()).max(), Some(13));
    }
}
