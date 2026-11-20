//! Rechargement à chaud : surveille `config/` et `themes/`.
//!
//! - Seules les créations, modifications et suppressions de fichiers `.toml`
//!   comptent (les simples lectures, signalées par certains systèmes, sont
//!   ignorées : sinon le rechargement, qui lit les fichiers, se déclencherait
//!   lui-même en boucle).
//! - Les événements sont regroupés pendant 250 ms (les éditeurs écrivent
//!   souvent en plusieurs fois).
//! - Le rechargement n'a lieu que si le contenu a réellement changé
//!   (empreinte des fichiers), voir `AppState::reload_if_changed`.

use notify::{EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use std::sync::mpsc;
use std::time::Duration;
use tauri::{AppHandle, Manager};

fn relevant(event: &notify::Event) -> bool {
    let kind_ok = matches!(event.kind, EventKind::Create(_) | EventKind::Remove(_))
        || matches!(event.kind, EventKind::Modify(m) if !matches!(m, notify::event::ModifyKind::Metadata(_)));
    kind_ok && event.paths.iter().any(|p| p.extension().is_some_and(|x| x == "toml"))
}

pub fn start(app: AppHandle) {
    let state = app.state::<crate::AppState>();
    let dirs = [state.paths.config_dir.clone(), state.paths.themes_dir.clone()];
    let (tx, rx) = mpsc::channel::<notify::Result<notify::Event>>();
    let mut watcher: RecommendedWatcher = match notify::recommended_watcher(tx) {
        Ok(w) => w,
        Err(e) => {
            log::warn!("rechargement à chaud indisponible : {e}");
            return;
        }
    };
    for dir in &dirs {
        if let Err(e) = watcher.watch(dir, RecursiveMode::Recursive) {
            log::warn!("impossible de surveiller {} : {e}", dir.display());
        }
    }
    let handle = app.clone();
    std::thread::Builder::new()
        .name("aether-config-watch".into())
        .spawn(move || {
            while let Ok(first) = rx.recv() {
                if !first.as_ref().is_ok_and(relevant) {
                    continue;
                }
                // Regroupe la rafale d'événements qui suit.
                while rx.recv_timeout(Duration::from_millis(250)).is_ok() {}
                crate::reload_if_changed(&handle);
            }
        })
        .ok();
    // Le surveillant doit vivre aussi longtemps que l'application.
    app.manage(WatcherGuard(std::sync::Mutex::new(watcher)));
}

struct WatcherGuard(#[allow(dead_code)] std::sync::Mutex<RecommendedWatcher>);
