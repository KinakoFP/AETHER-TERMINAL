//! Démarrage : écran, taille et mode de la fenêtre (main.toml › [startup]),
//! liste des écrans pour le panneau Apparence, et enregistrement d'une
//! disposition (les espaces ouverts) dans layouts.toml.

use crate::AppState;
use aether_config::{edit, StartPosition, StartWindow, Startup};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use tauri::{AppHandle, Manager, Monitor, PhysicalPosition, PhysicalSize, State, WebviewWindow};

/// Argument ajouté au lancement automatique avec Windows.
pub const AUTOSTART_ARG: &str = "--autostart";

pub fn launched_at_boot() -> bool {
    std::env::args().any(|a| a == AUTOSTART_ARG)
}

/// Écrans dans l'ordre de la configuration : le principal, puis les autres de gauche à droite.
fn ordered_monitors(w: &WebviewWindow) -> Vec<(Monitor, bool)> {
    let all = w.available_monitors().unwrap_or_default();
    let primary = w.primary_monitor().ok().flatten();
    let is_primary = |m: &Monitor| primary.as_ref().is_some_and(|p| p.position() == m.position() && p.size() == m.size());
    let mut list: Vec<(Monitor, bool)> = all.into_iter().map(|m| {
        let p = is_primary(&m);
        (m, p)
    }).collect();
    list.sort_by_key(|(m, p)| (!*p, m.position().x, m.position().y));
    list
}

#[derive(Serialize)]
pub struct MonitorInfo {
    /// Numéro dans la configuration (1 = principal).
    index: u32,
    name: String,
    x: i32,
    y: i32,
    width: u32,
    height: u32,
    scale: f64,
    primary: bool,
    /// La fenêtre d'Aether est sur cet écran.
    current: bool,
}

#[tauri::command]
pub fn list_monitors(app: AppHandle) -> Vec<MonitorInfo> {
    let Some(w) = app.get_webview_window("main") else { return Vec::new() };
    let current = w.current_monitor().ok().flatten();
    ordered_monitors(&w)
        .into_iter()
        .enumerate()
        .map(|(i, (m, primary))| MonitorInfo {
            index: i as u32 + 1,
            name: m.name().cloned().unwrap_or_else(|| format!("Écran {}", i + 1)),
            x: m.position().x,
            y: m.position().y,
            width: m.size().width,
            height: m.size().height,
            scale: m.scale_factor(),
            primary,
            current: current.as_ref().is_some_and(|c| c.position() == m.position()),
        })
        .collect()
}

/// Position et taille d'une fenêtre « windowed » dans la zone utile d'un écran.
pub fn windowed_rect(area: (i32, i32, u32, u32), st: &Startup) -> (i32, i32, u32, u32) {
    let (ax, ay, aw, ah) = area;
    let w = (aw as u64 * st.width.clamp(20, 100) as u64 / 100) as u32;
    let h = (ah as u64 * st.height.clamp(20, 100) as u64 / 100) as u32;
    let (free_w, free_h) = ((aw - w) as i32, (ah - h) as i32);
    let (fx, fy) = match st.position {
        StartPosition::Center => (free_w / 2, free_h / 2),
        StartPosition::Left => (0, free_h / 2),
        StartPosition::Right => (free_w, free_h / 2),
        StartPosition::Top => (free_w / 2, 0),
        StartPosition::Bottom => (free_w / 2, free_h),
        StartPosition::TopLeft => (0, 0),
        StartPosition::TopRight => (free_w, 0),
        StartPosition::BottomLeft => (0, free_h),
        StartPosition::BottomRight => (free_w, free_h),
    };
    (ax + fx, ay + fy, w, h)
}

/// Place la fenêtre selon [startup]. Ne fait rien en « default ».
pub fn place(w: &WebviewWindow, st: &Startup) {
    if st.window == StartWindow::Default {
        return;
    }
    let monitors = ordered_monitors(w);
    let Some((m, _)) = monitors.get(st.monitor.saturating_sub(1) as usize).or(monitors.first()) else { return };
    let area = m.work_area();
    let area = (area.position.x, area.position.y, area.size.width, area.size.height);
    // On sort d'abord des états agrandi / plein écran pour pouvoir déplacer la fenêtre.
    let _ = w.set_fullscreen(false);
    let _ = w.unmaximize();
    match st.window {
        StartWindow::Windowed => {
            let (x, y, wd, ht) = windowed_rect(area, st);
            let _ = w.set_size(PhysicalSize::new(wd, ht));
            let _ = w.set_position(PhysicalPosition::new(x, y));
        }
        StartWindow::Maximized | StartWindow::Fullscreen => {
            // La fenêtre doit être sur le bon écran avant d'être agrandie.
            let _ = w.set_position(PhysicalPosition::new(area.0 + 40, area.1 + 40));
            if st.window == StartWindow::Maximized {
                let _ = w.maximize();
            } else {
                let _ = w.set_fullscreen(true);
            }
        }
        StartWindow::Default => {}
    }
}

/// Au lancement : place la fenêtre (si les réglages s'appliquent), puis l'affiche.
pub fn apply_at_launch(app: &AppHandle) {
    let Some(w) = app.get_webview_window("main") else { return };
    let st = app.state::<AppState>().current.read().unwrap().config.main.startup.clone();
    if !st.only_at_boot || launched_at_boot() {
        place(&w, &st);
    }
    let _ = w.show();
    let _ = w.set_focus();
}

/// « Appliquer maintenant » du panneau Apparence.
#[tauri::command]
pub fn apply_window_now(app: AppHandle) -> Result<(), String> {
    let w = app.get_webview_window("main").ok_or("fenêtre introuvable")?;
    let st = app.state::<AppState>().current.read().unwrap().config.main.startup.clone();
    if st.window == StartWindow::Default {
        return Err("Fenêtre « par défaut » : rien à appliquer. Choisissez fenêtrée, agrandie ou plein écran.".into());
    }
    place(&w, &st);
    Ok(())
}

// ------------------------------------------------------ disposition enregistrée

#[derive(Debug, Deserialize)]
pub struct SavedCell {
    command: Option<String>,
    cwd: Option<String>,
    profile: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SavedWorkspace {
    name: String,
    grid: Vec<String>,
    columns: Vec<f32>,
    rows: Vec<f32>,
    cells: BTreeMap<String, SavedCell>,
}

fn valid_id(id: &str) -> bool {
    aether_config::validate::valid_profile_id(id)
}

fn workspace_table(ws: &SavedWorkspace) -> toml_edit::Table {
    use toml_edit::{value, Array, InlineTable, Value};
    let mut t = toml_edit::Table::new();
    if !ws.name.is_empty() {
        t["name"] = value(ws.name.as_str());
    }
    let mut grid = Array::new();
    for r in &ws.grid {
        grid.push(r.as_str());
    }
    t["grid"] = value(grid);
    let nums = |v: &[f32]| -> Array { v.iter().map(|x| Value::from(((*x as f64) * 100.0).round() / 100.0)).collect() };
    if ws.columns.iter().any(|c| (c - ws.columns[0]).abs() > 0.001) {
        t["columns"] = value(nums(&ws.columns));
    }
    if ws.rows.iter().any(|c| (c - ws.rows[0]).abs() > 0.001) {
        t["rows"] = value(nums(&ws.rows));
    }
    let mut cells = toml_edit::Table::new();
    for (k, c) in &ws.cells {
        let only_cmd = c.cwd.is_none() && c.profile.is_none();
        match (&c.command, only_cmd) {
            (Some(cmd), true) => cells[k.as_str()] = value(cmd.as_str()),
            (None, true) => continue,
            _ => {
                let mut it = InlineTable::new();
                if let Some(v) = &c.command {
                    it.insert("command", v.as_str().into());
                }
                if let Some(v) = &c.cwd {
                    it.insert("cwd", v.as_str().into());
                }
                if let Some(v) = &c.profile {
                    it.insert("profile", v.as_str().into());
                }
                cells[k.as_str()] = value(it);
            }
        }
    }
    if !cells.is_empty() {
        t["cells"] = toml_edit::Item::Table(cells);
    }
    t
}

/// Enregistre les espaces ouverts comme disposition (remplace celle du même
/// id), et en fait celle du démarrage si demandé.
#[tauri::command]
pub fn save_layout(
    app: AppHandle,
    state: State<'_, AppState>,
    id: String,
    name: String,
    workspaces: Vec<SavedWorkspace>,
    startup: bool,
    replace: Option<String>,
) -> Result<(), String> {
    if !valid_id(&id) {
        return Err("Identifiant : minuscules, chiffres, - ou _.".into());
    }
    if workspaces.is_empty() || workspaces.len() > 9 {
        return Err("1 à 9 espaces.".into());
    }
    for ws in &workspaces {
        aether_config::grid_tree(&ws.grid, &ws.columns, &ws.rows).map_err(|e| format!("grille invalide : {e}"))?;
    }
    let path = state.paths.file("layouts.toml");
    let original = std::fs::read_to_string(&path).unwrap_or_else(|_| aether_config::defaults::config_file("layouts.toml").to_string());
    let mut doc: toml_edit::DocumentMut = original.parse().map_err(|e: toml_edit::TomlError| e.to_string())?;
    let mut entry = toml_edit::Table::new();
    entry["id"] = toml_edit::value(id.as_str());
    entry["name"] = toml_edit::value(if name.trim().is_empty() { id.as_str() } else { name.trim() });
    if workspaces.len() == 1 {
        for (k, v) in workspace_table(&workspaces[0]).iter() {
            if k != "name" {
                entry[k] = v.clone();
            }
        }
    } else {
        let mut arr = toml_edit::ArrayOfTables::new();
        for ws in &workspaces {
            arr.push(workspace_table(ws));
        }
        entry["workspace"] = toml_edit::Item::ArrayOfTables(arr);
    }
    if !doc.contains_key("layout") {
        doc.insert("layout", toml_edit::Item::ArrayOfTables(toml_edit::ArrayOfTables::new()));
    }
    let layouts = doc["layout"].as_array_of_tables_mut().ok_or("layouts.toml : « layout » doit être une liste [[layout]]")?;
    // Renommage : l'ancienne entrée est remplacée à sa place.
    let old = replace.as_deref().filter(|o| *o != id);
    if old.is_some() && layouts.iter().any(|t| t.get("id").and_then(|v| v.as_str()) == Some(id.as_str())) {
        return Err(format!("Une disposition « {id} » existe déjà."));
    }
    let target = old.unwrap_or(id.as_str());
    let existing = layouts.iter().position(|t| t.get("id").and_then(|v| v.as_str()) == Some(target));
    match existing {
        Some(i) => *layouts.get_mut(i).unwrap() = entry,
        None => layouts.push(entry),
    }
    if path.exists() {
        edit::backup(&state.paths, &path).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("toml.tmp");
    std::fs::write(&tmp, doc.to_string()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    let current = state.current.read().unwrap().config.main.startup.layout.clone();
    let was_startup = !current.is_empty() && (current == id || old == Some(current.as_str()));
    if startup || was_startup {
        edit::set_value(&state.paths, "main.toml", &["startup", "layout"], id.as_str().into(), true).map_err(|e| e.to_string())?;
    }
    crate::reload_and_notify(&app);
    Ok(())
}

/// Supprime une disposition de layouts.toml (et du démarrage si c'était elle).
#[tauri::command]
pub fn delete_layout(app: AppHandle, state: State<'_, AppState>, id: String) -> Result<(), String> {
    let path = state.paths.file("layouts.toml");
    let original = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let mut doc: toml_edit::DocumentMut = original.parse().map_err(|e: toml_edit::TomlError| e.to_string())?;
    let layouts = doc.get_mut("layout").and_then(|i| i.as_array_of_tables_mut()).ok_or("aucune disposition")?;
    let i = layouts
        .iter()
        .position(|t| t.get("id").and_then(|v| v.as_str()) == Some(id.as_str()))
        .ok_or_else(|| format!("disposition « {id} » introuvable"))?;
    layouts.remove(i);
    edit::backup(&state.paths, &path).map_err(|e| e.to_string())?;
    let tmp = path.with_extension("toml.tmp");
    std::fs::write(&tmp, doc.to_string()).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    if state.current.read().unwrap().config.main.startup.layout == id {
        edit::set_value(&state.paths, "main.toml", &["startup", "layout"], "".into(), true).map_err(|e| e.to_string())?;
    }
    crate::reload_and_notify(&app);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windowed_positions() {
        let st = |p, w, h| Startup { window: StartWindow::Windowed, width: w, height: h, position: p, ..Default::default() };
        let area = (1920, 0, 2560, 1400);
        assert_eq!(windowed_rect(area, &st(StartPosition::Center, 50, 50)), (1920 + 640, 350, 1280, 700));
        assert_eq!(windowed_rect(area, &st(StartPosition::TopRight, 50, 100)), (1920 + 1280, 0, 1280, 1400));
        assert_eq!(windowed_rect(area, &st(StartPosition::BottomLeft, 100, 50)), (1920, 700, 2560, 700));
    }

    #[test]
    fn workspace_to_toml() {
        let ws = SavedWorkspace {
            name: "x".into(),
            grid: vec!["a b".into(), "a c".into()],
            columns: vec![1.0, 1.0],
            rows: vec![0.3, 0.7],
            cells: BTreeMap::from([
                ("a".into(), SavedCell { command: Some("aefetch".into()), cwd: None, profile: None }),
                ("b".into(), SavedCell { command: Some("aeclock".into()), cwd: Some("~".into()), profile: None }),
                ("c".into(), SavedCell { command: None, cwd: None, profile: None }),
            ]),
        };
        let mut doc = toml_edit::DocumentMut::new();
        let mut arr = toml_edit::ArrayOfTables::new();
        arr.push(workspace_table(&ws));
        doc.insert("layout", toml_edit::Item::ArrayOfTables(arr));
        let t = doc.to_string();
        assert!(t.contains("grid = [\"a b\", \"a c\"]"), "{t}");
        assert!(!t.contains("columns"), "{t}");
        assert!(t.contains("rows = [0.3, 0.7]"), "{t}");
        assert!(t.contains("[layout.cells]\na = \"aefetch\""), "{t}");
        assert!(t.contains("b = { command = \"aeclock\", cwd = \"~\" }"), "{t}");
        assert!(!t.contains("c ="), "{t}");
    }
}
