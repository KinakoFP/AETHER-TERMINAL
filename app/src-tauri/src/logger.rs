//! Journal minimal dans `logs/aether.log`.
//!
//! Règle : on ne journalise jamais ce que l'utilisateur tape ni la sortie
//! des terminaux, seulement les événements de l'application.

use std::fs::{File, OpenOptions};
use std::io::Write;
use std::path::Path;
use std::sync::Mutex;

struct FileLogger(Mutex<File>);

impl log::Log for FileLogger {
    fn enabled(&self, m: &log::Metadata) -> bool {
        m.level() <= log::Level::Info && m.target().starts_with("aether")
    }
    fn log(&self, r: &log::Record) {
        if !self.enabled(r.metadata()) {
            return;
        }
        let ts = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        if let Ok(mut f) = self.0.lock() {
            let _ = writeln!(f, "{ts} {:<5} {}", r.level(), r.args());
        }
        if cfg!(debug_assertions) {
            eprintln!("[{}] {}", r.level(), r.args());
        }
    }
    fn flush(&self) {
        if let Ok(mut f) = self.0.lock() {
            let _ = f.flush();
        }
    }
}

pub fn init(dir: &Path) {
    let _ = std::fs::create_dir_all(dir);
    let path = dir.join("aether.log");
    // Rotation simple : au-delà de 1 Mo, l'ancien journal devient aether.log.old.
    if std::fs::metadata(&path).map(|m| m.len() > 1_000_000).unwrap_or(false) {
        let _ = std::fs::rename(&path, dir.join("aether.log.old"));
    }
    if let Ok(f) = OpenOptions::new().create(true).append(true).open(&path) {
        if log::set_boxed_logger(Box::new(FileLogger(Mutex::new(f)))).is_ok() {
            log::set_max_level(log::LevelFilter::Info);
        }
    }
}
