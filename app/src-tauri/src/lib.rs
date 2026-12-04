//! Application de bureau AETHER TERMINAL (Tauri 2).
//!
//! Ce crate ne contient que la colle entre l'interface et les crates cœur :
//! - `aether-config` : configuration TOML et thèmes ;
//! - `aether-pty`    : sessions ConPTY / PTY ;
//! - `aether-shells` : détection des shells et profils.

mod autostart;
mod extras;
mod rules;
mod startup;
mod session_env;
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
    detected: RwLock<Vec<Profile>>,
    /// Vrai une fois les distributions WSL détectées (en arrière-plan).
    wsl_ready: (std::sync::Mutex<bool>, std::sync::Condvar),
    /// Instant du lancement, pour mesurer le démarrage dans le journal.
    started: std::time::Instant,
    windows_build: Option<u32>,
    current: RwLock<Snapshot>,
    errors: RwLock<Vec<ConfigError>>,
    fingerprint: std::sync::Mutex<u64>,
    /// Fichiers déjà sauvegardés pendant cette session (réglages d'apparence
    /// changés depuis l'interface : une sauvegarde par fichier, pas à chaque cran).
    backed_up: std::sync::Mutex<std::collections::HashSet<String>>,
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
    /// Lancé par Windows à l'ouverture de session (`--autostart`).
    launched_at_boot: bool,
}

impl AppState {
    fn snapshot_for(&self, config: aether_config::Config) -> Snapshot {
        let mut detected = self.detected.read().unwrap().clone();
        if config.profiles.ssh_detect {
            detected.extend(aether_shells::detect_ssh());
        }
        let profiles = aether_shells::resolve(detected, &config.profiles.profile, config.profiles.auto_detect);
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
            launched_at_boot: startup::launched_at_boot(),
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
    let (effect, solid) = {
        let state = app.state::<AppState>();
        let snap = state.current.read().unwrap();
        let cfg = &snap.config;
        (cfg.window_effect(), cfg.window_style() == aether_config::WindowStyle::Solid)
    };
    // La taille de la fenêtre n'est jamais imposée, quel que soit le mode :
    // Alt+M (ou double-clic en haut) l'agrandit ou la remet en petit, et ses
    // bords se tirent pour la redimensionner.
    // Bordure de 1 px et ombre de Windows : elles encadrent la fenêtre. Les
    // styles translucides les retirent pour que les panneaux flottent sur le
    // fond d'écran, comme sur un bureau en tuiles.
    if let Err(e) = window.set_shadow(solid) {
        log::info!("ombre de fenêtre non appliquée : {e}");
    }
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
    log::info!("interface prête ({} ms depuis le lancement)", state.started.elapsed().as_millis());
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
    /// L'intégration (marques de prompt) est chargée : l'interface sait alors
    /// exactement quand le shell est prêt à recevoir une commande.
    integrated: bool,
    /// Le shell exécute lui-même la commande de démarrage demandée.
    ran_command: bool,
}

#[derive(Clone, Serialize)]
struct ExitPayload {
    id: SessionId,
    code: Option<u32>,
}

fn resolve_cwd(requested: Option<String>, profile: &Profile) -> Option<PathBuf> {
    let candidate = requested
        .filter(|s| !s.is_empty())
        .map(|s| aether_shells::expand_home(&s))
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
    command: Option<String>,
    on_output: Channel<Response>,
) -> Result<SpawnResult, String> {
    // Un profil WSL demandé avant la fin de la détection : on l'attend un peu.
    let wanted_wsl = profile_id
        .clone()
        .or_else(|| Some(state.current.read().unwrap().config.main.general.default_profile.clone()))
        .is_some_and(|id| id.starts_with("wsl-"));
    if wanted_wsl {
        let (lock, cvar) = &state.wsl_ready;
        let guard = lock.lock().unwrap();
        let _ = cvar.wait_timeout_while(guard, std::time::Duration::from_secs(10), |ready| !*ready);
    }
    let profile = {
        let snap = state.current.read().unwrap();
        let wanted = profile_id.or_else(|| snap.default_profile.clone());
        let found = wanted.as_ref().and_then(|id| snap.profiles.iter().find(|p| &p.id == id));
        match found.or(snap.profiles.first()) {
            Some(p) => p.clone(),
            None => return Err("Aucun shell détecté et aucun profil défini dans profiles.toml.".into()),
        }
    };
    let integration = state.current.read().unwrap().config.main.shell.integration;
    let tools = session_env::tools_dir();
    let prepared = session_env::prepare(&profile, integration, &state.paths.root, tools.as_deref(), std::env::var_os("PATH"));
    let integrated = prepared.integrated;
    let mut env = prepared.env;
    // Commande de démarrage : l'intégration PowerShell l'exécute elle-même.
    // Sinon l'interface la tape au premier prompt (ran_command = false).
    let command = command.filter(|c| !c.trim().is_empty());
    let ran_command = integrated && command.is_some();
    if let (true, Some(c)) = (ran_command, &command) {
        env.push((session_env::STARTUP_VAR.into(), c.clone()));
    }
    let spec = SpawnSpec {
        program: profile.command.clone(),
        args: prepared.args,
        cwd: resolve_cwd(cwd, &profile),
        env,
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
    log::info!(
        "session {id} : profil « {} » (pid {:?}, intégration : {integrated}, {} ms depuis le lancement)",
        profile.id,
        pid,
        state.started.elapsed().as_millis()
    );
    Ok(SpawnResult { id, pid, profile, integrated, ran_command })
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

/// Une clé modifiable depuis l'interface : fichier, chemin et valeur vérifiée.
type AppearanceEdit = (&'static str, &'static [&'static str], toml_edit::Value);

/// Vérifie un réglage d'apparence. Seules les clés listées ici sont acceptées.
fn appearance_edit(key: &str, value: &serde_json::Value) -> Result<AppearanceEdit, String> {
    const WINDOW_STYLES: &[&str] = &["solid", "glass", "brackets", "neon", "frost", "outline"];
    const EFFECTS: &[&str] = &["none", "mica", "acrylic", "blur"];
    let text = |allowed: &[&str]| -> Result<toml_edit::Value, String> {
        match value.as_str() {
            Some(v) if allowed.contains(&v) => Ok(v.into()),
            _ => Err(format!("{key} : valeur refusée ({value})")),
        }
    };
    let pixels = || -> Result<toml_edit::Value, String> {
        value.as_i64().filter(|n| (0..=32).contains(n)).map(toml_edit::Value::from).ok_or_else(|| format!("{key} : 0 à 32 attendu"))
    };
    let boolean = || value.as_bool().map(toml_edit::Value::from).ok_or_else(|| format!("{key} : booléen attendu"));
    let prompt_styles: Vec<String> = aether_config::PromptStyle::ALL
        .iter()
        .filter_map(|s| serde_json::to_value(s).ok().and_then(|v| v.as_str().map(String::from)))
        .collect();
    let prompt_refs: Vec<&str> = prompt_styles.iter().map(String::as_str).collect();
    Ok(match key {
        "window.opacity" => {
            let o = value.as_f64().filter(|o| (0.05..=1.0).contains(o)).ok_or("opacité attendue entre 0.05 et 1")?;
            ("appearance.toml", &["window", "opacity"], ((o * 100.0).round() / 100.0).into())
        }
        "window.style" => ("appearance.toml", &["window", "style"], text(WINDOW_STYLES)?),
        "accent" => {
            // "" : la couleur du thème ; sinon #rrggbb.
            let c = value.as_str().ok_or("couleur attendue")?;
            let ok = c.is_empty() || (c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit()));
            if !ok {
                return Err("couleur d'accent attendue au format #rrggbb".into());
            }
            ("appearance.toml", &["accent"], c.to_lowercase().into())
        }
        "window.effect" => ("appearance.toml", &["window", "effect"], text(EFFECTS)?),
        "window.gap" => ("appearance.toml", &["window", "gap"], pixels()?),
        "window.padding" => ("appearance.toml", &["window", "padding"], pixels()?),
        "window.border_width" => (
            "appearance.toml",
            &["window", "border_width"],
            value.as_i64().filter(|n| (0..=8).contains(n)).map(toml_edit::Value::from).ok_or("bord de 0 à 8 px attendu")?,
        ),
        "font.family" => {
            let f = value.as_str().map(str::trim).filter(|f| !f.is_empty() && f.len() <= 200 && !f.contains(['"', '\n'])).ok_or("police attendue")?;
            ("appearance.toml", &["font", "family"], f.into())
        }
        "font.size" => {
            let n = value.as_f64().filter(|n| (6.0..=72.0).contains(n)).ok_or("taille de 6 à 72 attendue")?;
            ("appearance.toml", &["font", "size"], ((n * 2.0).round() / 2.0).into())
        }
        "font.line_height" => {
            let n = value.as_f64().filter(|n| (0.8..=3.0).contains(n)).ok_or("interligne de 0.8 à 3 attendu")?;
            ("appearance.toml", &["font", "line_height"], ((n * 100.0).round() / 100.0).into())
        }
        "font.weight" => ("appearance.toml", &["font", "weight"], text(&["normal", "bold", "100", "200", "300", "400", "500", "600", "700", "800", "900"])?),
        "cursor.style" => ("appearance.toml", &["cursor", "style"], text(&["block", "bar", "underline"])?),
        "cursor.blink" => ("appearance.toml", &["cursor", "blink"], boolean()?),
        "window.radius" => ("appearance.toml", &["window", "radius"], pixels()?),
        "prompt.style" => ("appearance.toml", &["prompt", "style"], text(&prompt_refs)?),
        "mode" => ("appearance.toml", &["mode"], text(&["classic", "tiling"])?),
        "topbar.style" => ("main.toml", &["topbar", "style"], text(&["tabs", "pills"])?),
        "topbar.enabled" => ("main.toml", &["topbar", "enabled"], boolean()?),
        "statusbar.enabled" => ("main.toml", &["statusbar", "enabled"], boolean()?),
        "session.restore" => ("main.toml", &["session", "restore"], boolean()?),
        "notifications.long_command" => (
            "main.toml",
            &["notifications", "long_command"],
            value.as_i64().filter(|n| (0..=86_400).contains(n)).map(toml_edit::Value::from).ok_or("0 à 86400 secondes attendu")?,
        ),
        "tiling.layout" => ("appearance.toml", &["tiling", "layout"], text(&["dwindle", "master", "columns"])?),
        "tiling.master_ratio" => {
            let r = value.as_f64().filter(|r| (0.2..=0.8).contains(r)).ok_or("part entre 0.2 et 0.8 attendue")?;
            ("appearance.toml", &["tiling", "master_ratio"], ((r * 100.0).round() / 100.0).into())
        }
        "background.image" => {
            // Seul l'effacement passe par ici ; le choix d'une image passe par pick_wallpaper.
            match value.as_str() {
                Some("") => ("appearance.toml", &["background", "image"], "".into()),
                _ => return Err("background.image : utilisez « Choisir… » dans le panneau Apparence".into()),
            }
        }
        "background.blur" => ("appearance.toml", &["background", "blur"], value.as_i64().filter(|n| (0..=40).contains(n)).map(toml_edit::Value::from).ok_or("flou de 0 à 40 attendu")?),
        "background.dim" => {
            let d = value.as_f64().filter(|d| (0.0..=0.9).contains(d)).ok_or("assombrissement entre 0 et 0.9 attendu")?;
            ("appearance.toml", &["background", "dim"], ((d * 100.0).round() / 100.0).into())
        }
        "background.fit" => ("appearance.toml", &["background", "fit"], text(&["cover", "contain", "center", "tile"])?),
        "effects.crt" => ("appearance.toml", &["effects", "crt"], text(&["off", "subtle", "strong"])?),
        "effects.cursor_trail" => ("appearance.toml", &["effects", "cursor_trail"], boolean()?),
        "animations.enabled" => ("animations.toml", &["enabled"], boolean()?),
        "general.gpu" => ("main.toml", &["general", "gpu"], boolean()?),
        "general.launch_at_startup" => ("main.toml", &["general", "launch_at_startup"], boolean()?),
        "startup.window" => ("main.toml", &["startup", "window"], text(&["default", "windowed", "maximized", "fullscreen"])?),
        "startup.monitor" => ("main.toml", &["startup", "monitor"], value.as_i64().filter(|n| (1..=16).contains(n)).map(toml_edit::Value::from).ok_or("écran 1 à 16 attendu")?),
        "startup.width" => ("main.toml", &["startup", "width"], value.as_i64().filter(|n| (20..=100).contains(n)).map(toml_edit::Value::from).ok_or("20 à 100 % attendu")?),
        "startup.height" => ("main.toml", &["startup", "height"], value.as_i64().filter(|n| (20..=100).contains(n)).map(toml_edit::Value::from).ok_or("20 à 100 % attendu")?),
        "startup.position" => (
            "main.toml",
            &["startup", "position"],
            text(&["center", "left", "right", "top", "bottom", "top-left", "top-right", "bottom-left", "bottom-right"])?,
        ),
        "startup.layout" => {
            let id = value.as_str().ok_or("identifiant de disposition attendu")?;
            if !id.is_empty() && !aether_config::validate::valid_profile_id(id) {
                return Err("identifiant de disposition invalide".into());
            }
            ("main.toml", &["startup", "layout"], id.into())
        }
        "startup.only_at_boot" => ("main.toml", &["startup", "only_at_boot"], boolean()?),
        "animations.windows" => ("animations.toml", &["windows"], text(&["pop", "slide", "fade", "none"])?),
        "animations.workspaces" => ("animations.toml", &["workspaces"], text(&["slide", "fade", "none"])?),
        _ => return Err(format!("réglage inconnu : {key}")),
    })
}

/// Réglages d'apparence changés depuis l'interface (menu Apparence,
/// Ctrl+Alt+↑/↓). Tout est vérifié avant d'écrire quoi que ce soit, puis la
/// configuration est rechargée une seule fois.
#[tauri::command]
fn set_appearance(app: AppHandle, state: State<'_, AppState>, entries: Vec<(String, serde_json::Value)>) -> Result<(), String> {
    let edits = entries.iter().map(|(k, v)| appearance_edit(k, v)).collect::<Result<Vec<_>, _>>()?;
    for (file, path, value) in edits {
        let first = state.backed_up.lock().unwrap().insert(file.to_string());
        edit::set_value(&state.paths, file, path, value, first).map_err(|e| e.to_string())?;
    }
    reload_and_notify(&app);
    Ok(())
}

/// Aperçu exact du prompt d'un thème (brouillon du Studio), en séquences ANSI.
#[tauri::command]
fn preview_prompt(theme: aether_config::Theme, columns: Option<usize>, failed: Option<bool>) -> String {
    let mut theme = theme;
    theme.fill_defaults();
    let mut ctx = aether_prompt::Context::sample();
    ctx.columns = columns;
    ctx.status = if failed.unwrap_or(false) { 127 } else { 0 };
    let full = aether_prompt::render(&theme, &ctx, aether_prompt::Shell::Plain);
    let short = aether_prompt::transient(&theme, 0, aether_prompt::Shell::Plain);
    format!("{short}\u{0}{full}")
}

/// Enregistre un thème du Studio dans themes/custom/<id>.toml (sauvegarde de
/// l'ancien fichier s'il existe) et l'applique si demandé.
#[tauri::command]
fn save_theme(app: AppHandle, state: State<'_, AppState>, theme: aether_config::Theme, apply: bool) -> Result<String, String> {
    let mut theme = theme;
    if !aether_config::validate::valid_profile_id(&theme.id) {
        return Err("Identifiant invalide : minuscules, chiffres, - ou _.".into());
    }
    if theme.name.trim().is_empty() {
        return Err("Donnez un nom au thème.".into());
    }
    theme.builtin = false;
    theme.fill_defaults();
    let mut errors = Vec::new();
    let mut probe = state.current.read().unwrap().config.clone();
    probe.themes.insert(theme.id.clone(), theme.clone());
    probe.appearance.theme = theme.id.clone();
    aether_config::validate::check(&probe, &mut errors);
    if let Some(e) = errors.first() {
        return Err(e.message.clone());
    }
    let dir = state.paths.themes_dir.join("custom");
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let path = dir.join(format!("{}.toml", theme.id));
    if path.exists() {
        edit::backup(&state.paths, &path).map_err(|e| e.to_string())?;
    }
    let text = theme.to_toml()?;
    let tmp = path.with_extension("toml.tmp");
    std::fs::write(&tmp, text).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    if apply {
        edit::set_top_level_string(&state.paths, "appearance.toml", "theme", &theme.id).map_err(|e| e.to_string())?;
    }
    reload_and_notify(&app);
    Ok(path.display().to_string())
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

/// Détecte les distributions WSL sans bloquer l'ouverture de la fenêtre,
/// puis met à jour la liste des profils.
fn detect_wsl_in_background(app: AppHandle) {
    std::thread::Builder::new()
        .name("aether-wsl-detect".into())
        .spawn(move || {
            let start = std::time::Instant::now();
            let found = aether_shells::detect_wsl();
            log::info!("distributions WSL : {:?} ({} ms)", found.iter().map(|p| &p.id).collect::<Vec<_>>(), start.elapsed().as_millis());
            let state = app.state::<AppState>();
            if !found.is_empty() {
                state.detected.write().unwrap().extend(found);
                let config = state.current.read().unwrap().config.clone();
                let snap = state.snapshot_for(config);
                *state.current.write().unwrap() = snap;
                let _ = app.emit("profiles-changed", state.payload());
            }
            let (lock, cvar) = &state.wsl_ready;
            *lock.lock().unwrap() = true;
            cvar.notify_all();
        })
        .ok();
}

pub fn run() {
    let started = std::time::Instant::now();
    let paths = ConfigPaths::discover();
    if let Err(e) = paths.bootstrap() {
        eprintln!("Impossible de préparer {} : {e}", paths.root.display());
    }
    logger::init(&paths.logs_dir);
    log::info!("Aether {} — configuration : {}", env!("CARGO_PKG_VERSION"), paths.root.display());

    let detected = aether_shells::detect();
    log::info!(
        "shells détectés : {:?} ({} ms depuis le lancement)",
        detected.iter().map(|p| &p.id).collect::<Vec<_>>(),
        started.elapsed().as_millis()
    );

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
        detected: RwLock::new(detected),
        wsl_ready: (std::sync::Mutex::new(false), std::sync::Condvar::new()),
        started,
        windows_build: aether_shells::windows_build(),
        current: RwLock::new(Snapshot { config: aether_config::builtin(), profiles: vec![], default_profile: None }),
        errors: RwLock::new(errors),
        fingerprint: std::sync::Mutex::new(0),
        backed_up: std::sync::Mutex::new(std::collections::HashSet::new()),
    };
    *state.fingerprint.lock().unwrap() = fingerprint(&state.paths);
    *state.current.write().unwrap() = state.snapshot_for(config);
    log::info!("configuration chargée ({} ms)", started.elapsed().as_millis());

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .manage(state)
        .setup(move |app| {
            log::info!("fenêtre en préparation ({} ms)", started.elapsed().as_millis());
            detect_wsl_in_background(app.handle().clone());
            apply_window_effect(app.handle());
            apply_autostart(app.handle());
            startup::apply_at_launch(app.handle());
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
            set_appearance,
            preview_prompt,
            save_theme,
            extras::desktop_wallpaper,
            open_config_dir,
            extras::save_session,
            extras::load_session,
            extras::resolve_paths,
            extras::open_url,
            extras::open_path,
            extras::wallpaper,
            extras::pick_wallpaper,
            extras::notify,
            startup::list_monitors,
            startup::apply_window_now,
            startup::save_layout,
            startup::delete_layout,
            rules::save_rules,
            extras::history_commands,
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
