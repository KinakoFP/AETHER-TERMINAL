//! Règles de fenêtres (rules.toml) modifiées depuis Apparence › Règles.
//!
//! Le fichier est réécrit en gardant son en-tête (les explications en
//! commentaire, jusqu'au premier `[[rule]]`) ; une sauvegarde est faite avant.

use crate::AppState;
use aether_config::validate::is_hex_color;
use aether_config::{edit, WindowRule};
use tauri::{AppHandle, State};

/// En-tête du fichier : tout ce qui précède la première règle active, sans le
/// commentaire collé à cette règle (il la décrit, elle).
fn header(original: &str) -> String {
    let mut lines: Vec<&str> = Vec::new();
    for line in original.lines() {
        if line.trim_start().starts_with("[[rule]]") {
            while lines.last().is_some_and(|l| l.trim_start().starts_with('#')) {
                lines.pop();
            }
            break;
        }
        lines.push(line);
    }
    lines.join("\n").trim_end().to_string()
}

fn check(r: &WindowRule, i: usize) -> Result<(), String> {
    let label = if r.name.trim().is_empty() { format!("Règle n°{}", i + 1) } else { format!("Règle « {} »", r.name.trim()) };
    if !r.has_condition() {
        return Err(format!("{label} : indiquez au moins une condition."));
    }
    for c in [&r.border, &r.tint].into_iter().flatten() {
        if !is_hex_color(c) {
            return Err(format!("{label} : couleur invalide « {c} »."));
        }
    }
    if r.opacity.is_some_and(|o| !(0.2..=1.0).contains(&o)) {
        return Err(format!("{label} : opacité entre 0.2 et 1."));
    }
    if r.font_size.is_some_and(|s| !(6.0..=72.0).contains(&s)) {
        return Err(format!("{label} : taille du texte entre 6 et 72."));
    }
    if r.label.as_deref().is_some_and(|l| l.chars().count() > 16) {
        return Err(format!("{label} : étiquette de 16 caractères au plus."));
    }
    Ok(())
}

/// Nouveau contenu de rules.toml.
pub fn rules_text(original: &str, rules: &[WindowRule]) -> String {
    let mut doc = toml_edit::DocumentMut::new();
    let mut arr = toml_edit::ArrayOfTables::new();
    for r in rules {
        let mut t = toml_edit::Table::new();
        let mut s = |k: &str, v: &Option<String>| {
            if let Some(v) = v.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
                t[k] = toml_edit::value(v);
            }
        };
        if !r.name.trim().is_empty() {
            s("name", &Some(r.name.clone()));
        }
        for (k, v) in [("profile", &r.profile), ("cwd", &r.cwd), ("command", &r.command), ("title", &r.title), ("ssh", &r.ssh)] {
            s(k, v);
        }
        for (k, v) in [("border", &r.border), ("tint", &r.tint), ("label", &r.label), ("theme", &r.theme)] {
            s(k, v);
        }
        if let Some(o) = r.opacity {
            t["opacity"] = toml_edit::value(((o as f64) * 100.0).round() / 100.0);
        }
        if let Some(f) = r.font_size {
            t["font_size"] = toml_edit::value(((f as f64) * 2.0).round() / 2.0);
        }
        if let Some(b) = r.confirm_close {
            t["confirm_close"] = toml_edit::value(b);
        }
        if let Some(b) = r.notify {
            t["notify"] = toml_edit::value(b);
        }
        if !r.enabled {
            t["enabled"] = toml_edit::value(false);
        }
        arr.push(t);
    }
    doc.insert("rule", toml_edit::Item::ArrayOfTables(arr));
    let mut head = header(original);
    if !head.is_empty() {
        head.push_str("\n\n");
    }
    // Une ligne vide entre deux règles.
    let body = doc.to_string().replace("\n[[rule]]", "\n\n[[rule]]");
    format!("{head}{body}")
}

/// Remplace toutes les règles de rules.toml.
#[tauri::command]
pub fn save_rules(app: AppHandle, state: State<'_, AppState>, rules: Vec<WindowRule>) -> Result<(), String> {
    if rules.len() > 64 {
        return Err("64 règles au plus.".into());
    }
    for (i, r) in rules.iter().enumerate() {
        check(r, i)?;
    }
    let path = state.paths.file("rules.toml");
    let original = std::fs::read_to_string(&path).unwrap_or_else(|_| aether_config::defaults::config_file("rules.toml").to_string());
    if path.exists() {
        edit::backup(&state.paths, &path).map_err(|e| e.to_string())?;
    }
    let tmp = path.with_extension("toml.tmp");
    std::fs::write(&tmp, rules_text(&original, &rules)).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, &path).map_err(|e| e.to_string())?;
    crate::reload_and_notify(&app);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use aether_config::RulesFile;

    #[test]
    fn rewrite_keeps_header_and_round_trips() {
        let original = aether_config::defaults::config_file("rules.toml");
        let rules = vec![
            WindowRule { name: "Prod".into(), ssh: Some("prod".into()), border: Some("#ff0000".into()), confirm_close: Some(true), ..Default::default() },
            WindowRule { name: "Dev".into(), command: Some("npm (run )?dev".into()), opacity: Some(0.851), enabled: false, ..Default::default() },
        ];
        let text = rules_text(original, &rules);
        assert!(text.starts_with("# AETHER — règles de fenêtres"));
        assert!(text.contains("# Effets :"));
        assert!(!text.contains("impossible de les confondre"));
        assert_eq!(text.lines().filter(|l| l.starts_with("[[rule]]")).count(), 2);
        let back: RulesFile = toml::from_str(&text).unwrap();
        assert_eq!(back.rule.len(), 2);
        assert_eq!(back.rule[0].ssh.as_deref(), Some("prod"));
        assert_eq!(back.rule[1].opacity, Some(0.85));
        assert!(!back.rule[1].enabled);
        // Réécrire le résultat ne change rien.
        assert_eq!(rules_text(&text, &back.rule), text);
    }

    #[test]
    fn rules_need_a_condition() {
        assert!(check(&WindowRule { border: Some("#fff".into()), ..Default::default() }, 0).is_err());
        assert!(check(&WindowRule { cwd: Some("x".into()), border: Some("rouge".into()), ..Default::default() }, 0).is_err());
        assert!(check(&WindowRule { cwd: Some("x".into()), opacity: Some(0.5), ..Default::default() }, 0).is_ok());
    }
}
