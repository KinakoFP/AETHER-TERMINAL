//! Application de bureau AETHER TERMINAL (Tauri 2).
//!
//! Ce crate ne contient que la colle entre l'interface et les crates cœur :
//! - `aether-config` : configuration TOML et thèmes ;
//! - `aether-pty`    : sessions ConPTY / PTY ;
//! - `aether-shells` : détection des shells et profils.

mod autostart;
mod logger;
mod watcher;

use aether_config::{edit, ConfigError, ConfigPaths, WindowEffect};
use aether_pty::{SessionId, SessionManager, SpawnSpec};
use aether_shells::Profile;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::RwLock;
use tauri::ipc::{Channel, Response};
use tauri::window::{Effect, EffectsBuilder};
use tauri::{AppHandle, Emitter, Manager, State};

#[derive(Debug, Clone, Serialize)]
pub struct Snapshot {
    pub config: aether_config::Config,
    pub profiles: Vec<Profile>,
    pub default_profile: Option<String>,
}

pub struct AppState {
    pub paths: ConfigPaths,
    pub pty: SessionManager,
    detected: Vec<Profile>,
    windows_build: Option<u32>,
    current: RwLock<Snapshot>,
    errors: RwLock<Vec<ConfigError>>,
    fingerprint: std::sync::Mutex<u64>,
}

/// Empreinte du contenu de tous les fichiers .toml de config/ et themes/.
fn fingerprint(paths: &ConfigPaths) -> u64 {
    use std::hash::{Hash, Hasher};
    fn walk(dir: &std::path::Path, depth: usize, out: &mut Vec<PathBuf>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let p = e.path();
            if p.is_dir() && depth < 4 {
                walk(&p, depth + 1, out);
            } else if p.extension().is_some_and(|x| x == "toml") {
                out.push(p);
            }
        }
    }
    let mut files = Vec::new();
    walk(&paths.config_dir, 0, &mut files);
    walk(&paths.themes_dir, 0, &mut files);
    files.sort();
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for f in files {
        f.hash(&mut h);
        std::fs::read(&f).unwrap_or_default().hash(&mut h);
    }
    h.finish()
}

#[derive(Clone, Serialize)]
struct StatePayload {
    snapshot: Snapshot,
    errors: Vec<ConfigError>,
    config_dir: PathBuf,
    root_dir: PathBuf,
    actions: serde_json::Value,
    platform: &'static str,
    version: &'static str,
    windows_build: Option<u32>,
}

impl AppState {
    fn snapshot_for(&self, config: aether_config::Config) -> Snapshot {
        let profiles =
            aether_shells::resolve(self.detected.clone(), &config.profiles.profile, config.profiles.auto_detect);
        let default_profile =
            aether_shells::pick_default(&profiles, &config.main.general.default_profile).map(|p| p.id.clone());
        Snapshot { config, profiles, default_profile }
    }

    fn payload(&self) -> StatePayload {
        StatePayload {
            snapshot: self.current.read().unwrap().clone(),
            errors: self.errors.read().unwrap().clone(),
            config_dir: self.paths.config_dir.clone(),
            root_dir: self.paths.root.clone(),
            actions: serde_json::from_str(aether_config::defaults::ACTIONS_JSON).unwrap_or_default(),
            platform: std::env::consts::OS,
            version: env!("CARGO_PKG_VERSION"),
            windows_build: self.windows_build,
        }
    }

    /// Recharge depuis le disque. Si la nouvelle configuration est invalide,
    /// la précédente reste active et les erreurs sont mémorisées.
    pub fn reload(&self) -> Result<(), Vec<ConfigError>> {
        *self.fingerprint.lock().unwrap() = fingerprint(&self.paths);
        match aether_config::load(&self.paths) {
            Ok(cfg) => {
                let snap = self.snapshot_for(cfg);
                *self.current.write().unwrap() = snap;
                self.errors.write().unwrap().clear();
                Ok(())
            }
            Err(errs) => {
                for e in &errs {
                    log::warn!("configuration invalide : {e}");
                }
                *self.errors.write().unwrap() = errs.clone();
                Err(errs)
            }
        }
    }
}

/// Recharge seulement si le contenu des fichiers a changé depuis le dernier
/// chargement (appelé par la surveillance des fichiers).
pub fn reload_if_changed(app: &AppHandle) {
    let state = app.state::<AppState>();
    if fingerprint(&state.paths) != *state.fingerprint.lock().unwrap() {
        log::info!("modification de configuration détectée, rechargement");
        reload_and_notify(app);
    }
}

/// Recharge et notifie l'interface.
pub fn reload_and_notify(app: &AppHandle) {
    let state = app.state::<AppState>();
    match state.reload() {
        Ok(()) => {
            apply_window_effect(app);
            apply_autostart(app);
            let _ = app.emit("config-changed", state.payload());
        }
        Err(errs) => {
            let _ = app.emit("config-error", errs);
        }
    }
}

/// Aligne le lancement au démarrage de Windows sur `general.launch_at_startup`.
fn apply_autostart(app: &AppHandle) {
    let want = app.state::<AppState>().current.read().unwrap().config.main.general.launch_at_startup;
    if let Err(e) = autostart::set(want) {
        log::warn!("lancement au démarrage non appliqué : {e}");
    }
}

fn apply_window_effect(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else { return };
    let effect = app.state::<AppState>().current.read().unwrap().config.appearance.window.effect;
    let effects = match effect {
        WindowEffect::None => None,
        WindowEffect::Mica => Some(EffectsBuilder::new().effect(Effect::Mica).build()),
        WindowEffect::Acrylic => Some(EffectsBuilder::new().effect(Effect::Acrylic).build()),
        WindowEffect::Blur => Some(EffectsBuilder::new().effect(Effect::Blur).build()),
    };
    // Sans effet pris en charge par le système (Linux, Windows 10 ancien),
    // l'appel est sans conséquence : l'opacité CSS reste appliquée.
    if let Err(e) = window.set_effects(effects) {
        log::info!("effet de fenêtre non appliqué : {e}");
    }
}

// ------------------------------------------------------------------ commandes

/// Appelé au chargement de l'interface. Si la page a été rechargée, les
/// sessions de l'ancienne page n'ont plus d'affichage : on les termine.
#[tauri::command]
fn get_state(state: State<'_, AppState>) -> StatePayload {
    if state.pty.count() > 0 {
        log::info!("interface rechargée : arrêt de {} session(s) orpheline(s)", state.pty.count());
        state.pty.kill_all();
    }
    state.payload()
}

#[tauri::command]
fn reload_config(app: AppHandle) -> Result<(), Vec<ConfigError>> {
    reload_and_notify(&app);
    let errors = app.state::<AppState>().errors.read().unwrap().clone();
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

#[derive(Serialize)]
struct SpawnResult {
    id: SessionId,
    pid: Option<u32>,
    profile: Profile,
}

#[derive(Clone, Serialize)]
struct ExitPayload {
    id: SessionId,
    code: Option<u32>,
}

fn resolve_cwd(requested: Option<String>, profile: &Profile) -> Option<PathBuf> {
    let candidate = requested
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .or_else(|| profile.cwd.as_deref().map(aether_shells::expand_home))
        .or_else(dirs_home);
    candidate.filter(|p| p.is_dir()).or_else(dirs_home)
}

fn dirs_home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

#[tauri::command]
fn spawn_session(
    app: AppHandle,
    state: State<'_, AppState>,
    profile_id: Option<String>,
    cols: u16,
    rows: u16,
    cwd: Option<String>,
    on_output: Channel<Response>,
) -> Result<SpawnResult, String> {
    let profile = {
        let snap = state.current.read().unwrap();
        let wanted = profile_id.or_else(|| snap.default_profile.clone());
        let found = wanted.as_ref().and_then(|id| snap.profiles.iter().find(|p| &p.id == id));
        match found.or(snap.profiles.first()) {
            Some(p) => p.clone(),
            None => return Err("Aucun shell détecté et aucun profil défini dans profiles.toml.".into()),
        }
    };
    let spec = SpawnSpec {
        program: profile.command.clone(),
        args: profile.args.clone(),
        cwd: resolve_cwd(cwd, &profile),
        env: profile.env.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
        cols,
        rows,
    };
    let exit_app = app.clone();
    let (id, pid) = state
        .pty
        .spawn(
            spec,
            Box::new(move |bytes: &[u8]| {
                let _ = on_output.send(Response::new(bytes.to_vec()));
            }),
            Box::new(move |id, code| {
                let _ = exit_app.emit("session-exit", ExitPayload { id, code });
            }),
        )
        .map_err(|e| e.to_string())?;
    log::info!("session {id} : profil « {} » (pid {:?})", profile.id, pid);
    Ok(SpawnResult { id, pid, profile })
}

#[tauri::command]
fn write_session(state: State<'_, AppState>, id: SessionId, data: String) -> Result<(), String> {
    state.pty.write(id, data.as_bytes()).map_err(|e| e.to_string())
}

/// Données binaires (certains encodages souris historiques) : octets bruts.
#[tauri::command]
fn write_session_binary(state: State<'_, AppState>, id: SessionId, data: Vec<u8>) -> Result<(), String> {
    state.pty.write(id, &data).map_err(|e| e.to_string())
}

#[tauri::command]
fn resize_session(state: State<'_, AppState>, id: SessionId, cols: u16, rows: u16) -> Result<(), String> {
    state.pty.resize(id, cols, rows).map_err(|e| e.to_string())
}

#[tauri::command]
fn kill_session(state: State<'_, AppState>, id: SessionId) -> Result<(), String> {
    match state.pty.kill(id) {
        Ok(()) | Err(aether_pty::PtyError::NotFound(_)) => Ok(()),
        Err(e) => Err(e.to_string()),
    }
}

/// Change le thème dans appearance.toml (sauvegarde horodatée préalable,
/// commentaires conservés). La surveillance des fichiers applique ensuite.
#[tauri::command]
fn set_theme(app: AppHandle, state: State<'_, AppState>, theme: String) -> Result<Option<String>, String> {
    if !state.current.read().unwrap().config.themes.contains_key(&theme) {
        return Err(format!("thème inconnu : {theme}"));
    }
    let backup =
        edit::set_top_level_string(&state.paths, "appearance.toml", "theme", &theme).map_err(|e| e.to_string())?;
    reload_and_notify(&app);
    Ok(backup.map(|p| p.display().to_string()))
}

#[tauri::command]
fn open_config_dir(state: State<'_, AppState>) -> Result<(), String> {
    let dir = &state.paths.root;
    let program = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    std::process::Command::new(program).arg(dir).spawn().map(|_| ()).map_err(|e| format!("{program} : {e}"))
}

// ---------------------------------------------------------------- démarrage

pub fn run() {
    let paths = ConfigPaths::discover();
    if let Err(e) = paths.bootstrap() {
        eprintln!("Impossible de préparer {} : {e}", paths.root.display());
    }
    logger::init(&paths.logs_dir);
    log::info!("Aether {} — configuration : {}", env!("CARGO_PKG_VERSION"), paths.root.display());

    let detected = aether_shells::detect();
    log::info!("shells détectés : {:?}", detected.iter().map(|p| &p.id).collect::<Vec<_>>());

    let (config, errors) = match aether_config::load(&paths) {
        Ok(c) => (c, Vec::new()),
        Err(errs) => {
            for e in &errs {
                log::warn!("configuration invalide au démarrage : {e}");
            }
            (aether_config::builtin(), errs)
        }
    };
    let state = AppState {
        paths,
        pty: SessionManager::new(),
        detected,
        windows_build: aether_shells::windows_build(),
        current: RwLock::new(Snapshot { config: aether_config::builtin(), profiles: vec![], default_profile: None }),
        errors: RwLock::new(errors),
        fingerprint: std::sync::Mutex::new(0),
    };
    *state.fingerprint.lock().unwrap() = fingerprint(&state.paths);
    *state.current.write().unwrap() = state.snapshot_for(config);

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_clipboard_manager::init())
        .manage(state)
        .setup(|app| {
            apply_window_effect(app.handle());
            apply_autostart(app.handle());
            watcher::start(app.handle().clone());
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_state,
            reload_config,
            spawn_session,
            write_session,
            write_session_binary,
            resize_session,
            kill_session,
            set_theme,
            open_config_dir,
        ])
        .build(tauri::generate_context!())
        .expect("échec du démarrage de l'application");

    app.run(|handle, event| {
        if let tauri::RunEvent::Exit = event {
            handle.state::<AppState>().pty.kill_all();
            log::info!("fermeture : sessions terminées");
        }
    });
}
