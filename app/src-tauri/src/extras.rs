//! Commandes des fonctions « bureau » : session sauvegardée, liens et chemins
//! cliquables, fond d'écran, notifications.
//!
//! L'interface n'a aucun accès aux fichiers ni aux processus : tout passe ici,
//! avec des vérifications (taille, extension, schéma d'URL, fichier existant).

use crate::AppState;
use aether_config::edit;
use std::path::{Path, PathBuf};
use tauri::ipc::Response;
use tauri::{AppHandle, Manager, State};

/// Taille maximale de session.json (la disposition, pas le contenu des terminaux).
const SESSION_MAX: usize = 2 * 1024 * 1024;
/// Taille maximale d'une image de fond.
const WALLPAPER_MAX: u64 = 40 * 1024 * 1024;
const IMAGE_EXTS: &[&str] = &["png", "jpg", "jpeg", "webp", "gif", "bmp"];

fn session_file(state: &AppState) -> PathBuf {
    state.paths.root.join("session.json")
}

/// Enregistre la disposition (espaces, fenêtres, dossiers) : écriture atomique.
#[tauri::command]
pub fn save_session(state: State<'_, AppState>, data: String) -> Result<(), String> {
    if data.len() > SESSION_MAX {
        return Err("session trop volumineuse".into());
    }
    serde_json::from_str::<serde_json::Value>(&data).map_err(|e| format!("session invalide : {e}"))?;
    let path = session_file(&state);
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, data).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn load_session(state: State<'_, AppState>) -> Option<String> {
    let path = session_file(&state);
    let meta = std::fs::metadata(&path).ok()?;
    if meta.len() as usize > SESSION_MAX {
        return None;
    }
    std::fs::read_to_string(path).ok()
}

// ------------------------------------------------------------------ chemins

fn home() -> Option<PathBuf> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from)
}

/// Chemin tapé dans le terminal → chemin absolu, par rapport au dossier du shell.
pub fn absolute(candidate: &str, cwd: Option<&str>) -> Option<PathBuf> {
    let c = candidate.trim();
    if c.is_empty() || c.contains('\0') {
        return None;
    }
    let p = if c == "~" || c.starts_with("~/") || c.starts_with("~\\") {
        home()?.join(c.trim_start_matches('~').trim_start_matches(['/', '\\']))
    } else {
        PathBuf::from(c)
    };
    if p.is_absolute() {
        return Some(p);
    }
    // `/home/x` sous Windows n'est pas absolu (pas de lecteur) : on l'écarte.
    if c.starts_with('/') || c.starts_with('\\') {
        return None;
    }
    Some(PathBuf::from(cwd.filter(|d| !d.is_empty())?).join(p))
}

/// Parmi les chemins repérés à l'écran, ceux qui existent vraiment (fichier
/// ou dossier), en absolu. Sert à ne souligner que de vrais chemins.
#[tauri::command]
pub fn resolve_paths(cwd: Option<String>, candidates: Vec<String>) -> Vec<Option<String>> {
    candidates
        .iter()
        .take(64)
        .map(|c| {
            let p = absolute(c, cwd.as_deref())?;
            p.exists().then(|| p.to_string_lossy().into_owned())
        })
        .collect()
}

fn opener() -> (&'static str, Vec<&'static str>) {
    if cfg!(windows) {
        // Gère les URL contenant & sans passer par cmd.exe.
        ("rundll32", vec!["url.dll,FileProtocolHandler"])
    } else if cfg!(target_os = "macos") {
        ("open", vec![])
    } else {
        ("xdg-open", vec![])
    }
}

fn spawn_detached(program: &Path, args: &[String]) -> Result<(), String> {
    let mut cmd = std::process::Command::new(program);
    cmd.args(args).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW : pas de console pour code.cmd
    }
    cmd.spawn().map(|_| ()).map_err(|e| format!("{} : {e}", program.display()))
}

/// Ouvre un lien du terminal dans le navigateur. Seuls http, https et mailto.
#[tauri::command]
pub fn open_url(url: String) -> Result<(), String> {
    let lower = url.to_ascii_lowercase();
    let ok = (lower.starts_with("https://") || lower.starts_with("http://") || lower.starts_with("mailto:"))
        && url.len() < 4096
        && !url.chars().any(|c| c.is_control() || c == '"');
    if !ok {
        return Err("lien refusé : seuls http, https et mailto s'ouvrent".into());
    }
    let (prog, mut args) = opener();
    let mut all: Vec<String> = args.drain(..).map(String::from).collect();
    all.push(url);
    spawn_detached(Path::new(prog), &all)
}

/// Arguments connus des éditeurs courants pour aller à une ligne.
fn editor_args(name: &str) -> Option<Vec<&'static str>> {
    let n = name.rsplit(['/', '\\']).next().unwrap_or(name).to_ascii_lowercase();
    let n = n.trim_end_matches(".exe").trim_end_matches(".cmd");
    Some(match n {
        "code" | "code-insiders" | "cursor" | "codium" | "windsurf" => vec!["--goto", "{file}:{line}:{col}"],
        "zed" | "subl" | "sublime_text" => vec!["{file}:{line}:{col}"],
        "notepad++" => vec!["-n{line}", "-c{col}", "{file}"],
        "idea" | "idea64" | "pycharm" | "pycharm64" | "webstorm" | "webstorm64" | "rustrover" | "rustrover64" => {
            vec!["--line", "{line}", "--column", "{col}", "{file}"]
        }
        _ => return None,
    })
}

fn find_exe(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH");
    let direct = PathBuf::from(name);
    if direct.is_absolute() {
        return direct.is_file().then_some(direct);
    }
    let mut names = vec![name.to_string()];
    if cfg!(windows) && !name.contains('.') {
        names.insert(0, format!("{name}.cmd"));
        names.insert(0, format!("{name}.exe"));
    }
    names.iter().find_map(|n| aether_shells::find_in_path(n, path.as_deref()))
}

/// Ouvre un fichier (Ctrl+clic sur `src/app.ts:42`) dans l'éditeur de
/// main.toml, à la ligne donnée ; un dossier s'ouvre dans l'explorateur.
#[tauri::command]
pub fn open_path(state: State<'_, AppState>, path: String, line: Option<u32>, col: Option<u32>) -> Result<(), String> {
    let p = PathBuf::from(&path);
    if !p.is_absolute() || !p.exists() {
        return Err(format!("introuvable : {path}"));
    }
    if p.is_dir() {
        let (prog, mut args) = opener();
        let program = if cfg!(windows) { "explorer" } else { prog };
        if cfg!(windows) {
            args.clear();
        }
        let mut all: Vec<String> = args.into_iter().map(String::from).collect();
        all.push(path);
        return spawn_detached(Path::new(program), &all);
    }
    let editor = state.current.read().unwrap().config.main.editor.clone();
    let (exe, template): (Option<PathBuf>, Vec<String>) = if editor.command == "auto" {
        let code = ["code", "cursor", "codium"].iter().find_map(|n| find_exe(n).map(|p| (p, *n)));
        match code {
            Some((p, n)) => (Some(p), editor_args(n).unwrap_or_default().into_iter().map(String::from).collect()),
            None => (None, Vec::new()),
        }
    } else {
        let exe = find_exe(&editor.command).ok_or_else(|| format!("éditeur introuvable : {} (main.toml › [editor])", editor.command))?;
        let args = if editor.args.is_empty() {
            editor_args(&editor.command).map(|v| v.into_iter().map(String::from).collect()).unwrap_or_else(|| vec!["{file}".into()])
        } else {
            editor.args.clone()
        };
        (Some(exe), args)
    };
    let Some(exe) = exe else {
        // Aucun éditeur : application par défaut du système.
        let (prog, args) = opener();
        let mut all: Vec<String> = args.into_iter().map(String::from).collect();
        all.push(path);
        return spawn_detached(Path::new(prog), &all);
    };
    let (l, c) = (line.unwrap_or(1).max(1).to_string(), col.unwrap_or(1).max(1).to_string());
    let args: Vec<String> =
        template.iter().map(|a| a.replace("{file}", &path).replace("{line}", &l).replace("{col}", &c)).collect();
    spawn_detached(&exe, &args)
}

// ------------------------------------------------------------- fond d'écran

fn is_image(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| IMAGE_EXTS.contains(&e.to_ascii_lowercase().as_str()))
}

/// Vérifie un chemin d'image de fond : vide (aucune) ou image existante.
pub fn check_wallpaper(path: &str) -> Result<(), String> {
    if path.is_empty() {
        return Ok(());
    }
    let p = aether_shells::expand_home(path);
    if !is_image(&p) {
        return Err(format!("image attendue ({}) : {path}", IMAGE_EXTS.join(", ")));
    }
    let meta = std::fs::metadata(&p).map_err(|_| format!("image introuvable : {path}"))?;
    if meta.len() > WALLPAPER_MAX {
        return Err("image trop lourde (40 Mo maximum)".into());
    }
    Ok(())
}

/// Octets de l'image de fond de appearance.toml (vide s'il n'y en a pas).
#[tauri::command]
pub fn wallpaper(state: State<'_, AppState>) -> Result<Response, String> {
    let path = state.current.read().unwrap().config.appearance.background.image.clone();
    if path.is_empty() {
        return Ok(Response::new(Vec::new()));
    }
    check_wallpaper(&path)?;
    let bytes = std::fs::read(aether_shells::expand_home(&path)).map_err(|e| e.to_string())?;
    Ok(Response::new(bytes))
}

/// Image du fond d'écran du bureau Windows (pour « Adapter au fond d'écran »).
/// Le chemin vient du registre ; s'il est vide ou absent (diaporama, image
/// supprimée), Windows garde une copie dans Themes\TranscodedWallpaper.
#[tauri::command]
pub fn desktop_wallpaper() -> Result<Response, String> {
    let path = desktop_wallpaper_path().ok_or("Fond d'écran du bureau introuvable (couleur unie ?)")?;
    let bytes = std::fs::read(&path).map_err(|e| format!("{} : {e}", path.display()))?;
    if bytes.len() > 64 * 1024 * 1024 {
        return Err("Image du bureau trop lourde (plus de 64 Mo)".into());
    }
    Ok(Response::new(bytes))
}

#[cfg(windows)]
fn desktop_wallpaper_path() -> Option<std::path::PathBuf> {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let from_registry = RegKey::predef(HKEY_CURRENT_USER)
        .open_subkey(r"Control Panel\Desktop")
        .and_then(|k| k.get_value::<String, _>("Wallpaper"))
        .ok()
        .filter(|p| !p.trim().is_empty())
        .map(std::path::PathBuf::from)
        .filter(|p| p.is_file());
    from_registry.or_else(|| {
        let p = std::path::PathBuf::from(std::env::var_os("APPDATA")?).join(r"Microsoft\Windows\Themes\TranscodedWallpaper");
        p.is_file().then_some(p)
    })
}

#[cfg(not(windows))]
fn desktop_wallpaper_path() -> Option<std::path::PathBuf> {
    None
}

/// Fenêtre de choix d'image, puis enregistrement dans appearance.toml.
/// Renvoie le chemin choisi (None si annulé).
#[tauri::command]
pub async fn pick_wallpaper(app: AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let (tx, rx) = std::sync::mpsc::channel();
    app.dialog()
        .file()
        .set_title("Image de fond d'Aether")
        .add_filter("Images", IMAGE_EXTS)
        .pick_file(move |f| {
            let _ = tx.send(f);
        });
    let picked = tauri::async_runtime::spawn_blocking(move || rx.recv().ok().flatten()).await.map_err(|e| e.to_string())?;
    let Some(file) = picked else { return Ok(None) };
    let path = file.into_path().map_err(|e| e.to_string())?.to_string_lossy().into_owned();
    check_wallpaper(&path)?;
    let state = app.state::<AppState>();
    let first = state.backed_up.lock().unwrap().insert("appearance.toml".into());
    edit::set_value(&state.paths, "appearance.toml", &["background", "image"], path.as_str().into(), first).map_err(|e| e.to_string())?;
    crate::reload_and_notify(&app);
    Ok(Some(path))
}

// ----------------------------------------------------------- notifications

/// Notification système (longue commande terminée) et clignotement de la
/// fenêtre dans la barre des tâches.
#[tauri::command]
pub fn notify(app: AppHandle, title: String, body: String) -> Result<(), String> {
    use tauri_plugin_notification::NotificationExt;
    let clip = |s: &str, n: usize| s.chars().filter(|c| !c.is_control()).take(n).collect::<String>();
    app.notification().builder().title(clip(&title, 120)).body(clip(&body, 300)).show().map_err(|e| e.to_string())?;
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.request_user_attention(Some(tauri::UserAttentionType::Informational));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_paths_need_a_cwd() {
        let base = if cfg!(windows) { "C:\\proj" } else { "/proj" };
        assert_eq!(absolute("src/a.rs", Some(base)), Some(PathBuf::from(base).join("src/a.rs")));
        assert_eq!(absolute("src/a.rs", None), None);
        assert_eq!(absolute("", Some(base)), None);
        assert!(absolute("~/x", None).is_some());
    }

    #[test]
    fn known_editors() {
        assert_eq!(editor_args("C:\\x\\Code.exe").unwrap()[0], "--goto");
        assert_eq!(editor_args("zed").unwrap(), vec!["{file}:{line}:{col}"]);
        assert!(editor_args("vim").is_none());
    }

    #[test]
    fn wallpaper_checks() {
        assert!(check_wallpaper("").is_ok());
        assert!(check_wallpaper("/nope/x.txt").unwrap_err().contains("image attendue"));
        assert!(check_wallpaper("/nope/x.png").unwrap_err().contains("introuvable"));
    }
}

// ------------------------------------------------------------- suggestions

/// Une commande de l'historique d'aehist, pour les suggestions grisées.
#[derive(serde::Serialize, Debug, PartialEq)]
pub struct HistItem {
    pub command: String,
    pub cwd: String,
}

fn unescape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars();
    while let Some(c) = it.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match it.next() {
            Some('t') => out.push('\t'),
            Some('n') => out.push('\n'),
            Some(o) => out.push(o),
            None => out.push('\\'),
        }
    }
    out
}

/// Commandes de data/history.tsv (format d'aehist), de la plus récente à la
/// plus ancienne, sans doublon (même commande dans le même dossier).
pub fn parse_history(text: &str, limit: usize) -> Vec<HistItem> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for line in text.lines().rev() {
        let f: Vec<&str> = line.splitn(6, '\t').collect();
        if f.len() < 6 {
            continue;
        }
        let command = unescape(f[5]);
        // Les commandes sur plusieurs lignes ne se suggèrent pas.
        if command.trim().is_empty() || command.contains('\n') || command.len() > 500 {
            continue;
        }
        let cwd = unescape(f[4]);
        if seen.insert((command.clone(), cwd.clone())) {
            out.push(HistItem { command, cwd });
            if out.len() >= limit {
                break;
            }
        }
    }
    out
}

/// Historique pour les suggestions grisées de l'interface (Bash n'en a pas).
#[tauri::command]
pub fn history_commands(state: State<'_, AppState>) -> Vec<HistItem> {
    let file = state.paths.root.join("data").join("history.tsv");
    // Seule la fin du fichier compte : on évite de lire 8 Mo à chaque fois.
    let text = match std::fs::read(&file) {
        Ok(b) => {
            let start = b.len().saturating_sub(1024 * 1024);
            let s = String::from_utf8_lossy(&b[start..]).into_owned();
            if start > 0 { s.split_once('\n').map(|(_, r)| r.to_string()).unwrap_or_default() } else { s }
        }
        Err(_) => return Vec::new(),
    };
    parse_history(&text, 5000)
}

#[cfg(test)]
mod history_tests {
    use super::*;

    #[test]
    fn history_newest_first_without_duplicates() {
        let t = "1\t0\t5\tbash\t/a\tls -la\n2\t0\t5\tbash\t/a\tgit status\n3\t1\t5\tbash\t/a\tls -la\n4\t\t0\tzsh\t/b\techo a\\tb\n5\tx\n";
        let h = parse_history(t, 10);
        let got: Vec<(&str, &str)> = h.iter().map(|i| (i.command.as_str(), i.cwd.as_str())).collect();
        assert_eq!(got, [("echo a\tb", "/b"), ("ls -la", "/a"), ("git status", "/a")]);
        assert_eq!(parse_history(t, 1).len(), 1);
    }
}
