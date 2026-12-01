//! Validation sémantique (au-delà de ce que vérifie la désérialisation).

use crate::schema::*;
use crate::ConfigError;
use std::collections::HashSet;

pub fn is_hex_color(s: &str) -> bool {
    let Some(h) = s.strip_prefix('#') else { return false };
    matches!(h.len(), 3 | 6 | 8) && h.chars().all(|c| c.is_ascii_hexdigit())
}

fn range<T: PartialOrd + std::fmt::Display + Copy>(
    errors: &mut Vec<ConfigError>,
    file: &str,
    key: &str,
    value: T,
    min: T,
    max: T,
) {
    if value < min || value > max {
        errors.push(ConfigError::new(file, format!("{key} = {value} : doit être entre {min} et {max}")));
    }
}

fn valid_weight(w: &str) -> bool {
    matches!(w, "normal" | "bold" | "lighter" | "bolder")
        || w.parse::<u16>().is_ok_and(|n| (100..=900).contains(&n) && n % 100 == 0)
}

/// Raccourci transmissible aux shells : `ctrl+t`, `alt+c`.
pub fn is_shell_chord(s: &str) -> bool {
    match s.split_once('+') {
        Some(("ctrl" | "alt", k)) => k.len() == 1 && k.chars().all(|c| c.is_ascii_lowercase()),
        _ => false,
    }
}

pub fn valid_profile_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

/// Validation complète d'une configuration (utilisable hors chargement).
pub fn check(c: &Config, errors: &mut Vec<ConfigError>) {
    validate(c, errors)
}

pub(crate) fn validate(c: &Config, errors: &mut Vec<ConfigError>) {
    // main.toml
    range(errors, "main.toml", "general.scrollback", c.main.general.scrollback, 0, 1_000_000);

    // appearance.toml
    let a = &c.appearance;
    let f = "appearance.toml";
    if !c.themes.contains_key(&a.theme) {
        let list: Vec<&str> = c.themes.keys().map(String::as_str).collect();
        errors.push(ConfigError::new(
            f,
            format!("theme = \"{}\" : thème introuvable. Disponibles : {}", a.theme, list.join(", ")),
        ));
    }
    if !a.accent.is_empty() && !is_hex_color(&a.accent) {
        errors.push(ConfigError::new(f, format!("accent = \"{}\" : couleur attendue au format #rrggbb", a.accent)));
    }
    if a.font.family.trim().is_empty() {
        errors.push(ConfigError::new(f, "font.family ne peut pas être vide"));
    }
    range(errors, f, "font.size", a.font.size, 6.0, 72.0);
    range(errors, f, "font.line_height", a.font.line_height, 0.8, 3.0);
    for (k, w) in [("font.weight", &a.font.weight), ("font.weight_bold", &a.font.weight_bold)] {
        if !valid_weight(w) {
            errors.push(ConfigError::new(f, format!("{k} = \"{w}\" : attendu normal, bold ou 100…900")));
        }
    }
    if let Some(o) = a.window.opacity {
        range(errors, f, "window.opacity", o, 0.05, 1.0);
    }
    range(errors, f, "window.inactive_dim", a.window.inactive_dim, 0.0, 0.8);
    if let Some(o) = a.window.frame_opacity {
        range(errors, f, "window.frame_opacity", o, 0.0, 1.0);
    }
    range(errors, f, "window.padding", a.window.padding, 0, 64);
    range(errors, f, "window.radius", a.window.radius, 0, 32);
    range(errors, f, "window.border_width", a.window.border_width, 0, 8);
    range(errors, f, "window.gap", a.window.gap, 0, 32);
    range(errors, f, "tiling.master_ratio", a.tiling.master_ratio, 0.2, 0.8);
    range(errors, f, "background.blur", a.background.blur, 0, 40);
    range(errors, f, "background.dim", a.background.dim, 0.0, 0.9);
    if a.background.image.contains('\0') {
        errors.push(ConfigError::new(f, "background.image : chemin invalide"));
    }

    // main.toml › [startup]
    let st = &c.main.startup;
    range(errors, "main.toml", "startup.monitor", st.monitor, 1, 16);
    range(errors, "main.toml", "startup.width", st.width, 20, 100);
    range(errors, "main.toml", "startup.height", st.height, 20, 100);
    if !st.layout.is_empty() && !c.layouts.iter().any(|l| l.id == st.layout) {
        errors.push(ConfigError::new("main.toml", format!("startup.layout = \"{}\" : aucune disposition de ce nom dans layouts.toml", st.layout)));
    }

    // main.toml (suite)
    range(errors, "main.toml", "notifications.long_command", c.main.notifications.long_command, 0, 86_400);
    let ed = &c.main.editor;
    if ed.command.trim().is_empty() {
        errors.push(ConfigError::new("main.toml", "editor.command ne peut pas être vide (\"auto\" pour le choix automatique)"));
    }
    if ed.args.iter().any(|a| a.contains('\0')) {
        errors.push(ConfigError::new("main.toml", "editor.args : argument invalide"));
    }

    // fetch.toml
    let f = "fetch.toml";
    let fe = &c.fetch;
    range(errors, f, "layout.margin", fe.layout.margin, 0, 40);
    range(errors, f, "layout.gap", fe.layout.gap, 0, 20);
    range(errors, f, "layout.padding", fe.layout.padding, 0, 10);
    range(errors, f, "layout.key_width", fe.layout.key_width, 0, 30);
    range(errors, f, "logo.width", fe.logo.width, 4, 120);
    range(errors, f, "logo.height", fe.logo.height, 2, 60);
    if fe.layout.separator.chars().count() > 6 || fe.layout.separator.contains(['\n', '\r']) {
        errors.push(ConfigError::new(f, "layout.separator : 6 caractères au plus, sur une ligne"));
    }
    if fe.layout.title.contains(['\n', '\r']) || fe.layout.title.chars().count() > 80 {
        errors.push(ConfigError::new(f, "layout.title : une ligne de 80 caractères au plus"));
    }
    const LOGOS: &[&str] = &["aether", "auto", "arch", "windows", "linux", "apple", "debian", "ubuntu", "fedora", "small", "file", "image", "none"];
    if !LOGOS.contains(&fe.logo.kind.as_str()) {
        errors.push(ConfigError::new(f, format!("logo.kind = \"{}\" : attendu {}", fe.logo.kind, LOGOS.join(", "))));
    }
    let lc = &fe.logo.color;
    if !(matches!(lc.as_str(), "accent" | "gradient" | "rainbow" | "theme") || is_hex_color(lc)) {
        errors.push(ConfigError::new(f, format!("logo.color = \"{lc}\" : accent, gradient, rainbow, theme ou #rrggbb")));
    }
    for (k, v) in [("colors.title", &fe.colors.title), ("colors.key", &fe.colors.key), ("colors.value", &fe.colors.value), ("colors.separator", &fe.colors.separator)] {
        if !v.is_empty() && !is_hex_color(v) {
            errors.push(ConfigError::new(f, format!("{k} = \"{v}\" : #rrggbb ou \"\" (couleur du thème)")));
        }
    }
    if fe.modules.len() > 60 {
        errors.push(ConfigError::new(f, "modules : 60 lignes au plus"));
    }
    for m in &fe.modules {
        let ok = FETCH_MODULES.contains(&m.as_str()) || m.strip_prefix("text:").is_some_and(|t| t.chars().count() <= 120 && !t.contains(['\n', '\r']));
        if !ok {
            errors.push(ConfigError::new(f, format!("modules : « {m} » inconnu. Disponibles : {}, ou text:… pour une ligne libre", FETCH_MODULES.join(", "))));
        }
    }
    for (k, v) in &fe.labels {
        if !FETCH_MODULES.contains(&k.as_str()) || v.chars().count() > 30 {
            errors.push(ConfigError::new(f, format!("labels.{k} : ligne inconnue ou nom trop long (30 caractères)")));
        }
    }

    // rules.toml
    let f = "rules.toml";
    for (i, r) in c.rules.iter().enumerate() {
        let label = if r.name.is_empty() { format!("règle n°{}", i + 1) } else { format!("règle « {} »", r.name) };
        if !r.has_condition() {
            errors.push(ConfigError::new(f, format!("{label} : au moins une condition (profile, cwd, command, title ou ssh)")));
        }
        for (k, v) in [("border", &r.border), ("tint", &r.tint)] {
            if v.as_deref().is_some_and(|c| !is_hex_color(c)) {
                errors.push(ConfigError::new(f, format!("{label} : {k} doit être une couleur #rrggbb")));
            }
        }
        if let Some(o) = r.opacity {
            range(errors, f, &format!("{label} : opacity"), o, 0.2, 1.0);
        }
        if let Some(s) = r.font_size {
            range(errors, f, &format!("{label} : font_size"), s, 6.0, 72.0);
        }
        if r.label.as_deref().is_some_and(|l| l.chars().count() > 16) {
            errors.push(ConfigError::new(f, format!("{label} : label de 16 caractères au plus")));
        }
        if let Some(t) = &r.theme {
            if !c.themes.contains_key(t) {
                errors.push(ConfigError::new(f, format!("{label} : thème « {t} » introuvable")));
            }
        }
    }

    // layouts.toml
    let f = "layouts.toml";
    let mut layout_ids = HashSet::new();
    for (i, l) in c.layouts.iter().enumerate() {
        let label = if l.id.is_empty() { format!("disposition n°{}", i + 1) } else { format!("disposition « {} »", l.id) };
        if !valid_profile_id(&l.id) {
            errors.push(ConfigError::new(f, format!("{label} : id requis, en minuscules, chiffres, - ou _")));
        } else if !layout_ids.insert(l.id.clone()) {
            errors.push(ConfigError::new(f, format!("{label} : id en double")));
        }
        let has_grid = !l.grid.is_empty();
        if l.workspace.is_empty() && !has_grid && (l.pane.is_empty() || l.pane.len() > 9) {
            errors.push(ConfigError::new(f, format!("{label} : 1 à 9 fenêtres ([[layout.pane]]), une grille (grid) ou des espaces ([[layout.workspace]]) attendus")));
        }
        if l.workspace.len() > 9 {
            errors.push(ConfigError::new(f, format!("{label} : 9 espaces au plus")));
        }
        let check_cells = |grid: &[String], cells: &std::collections::BTreeMap<String, Cell>, where_: &str, errors: &mut Vec<ConfigError>| {
            for k in cells.keys() {
                if !grid.iter().any(|r| r.split_whitespace().any(|n| n == k)) {
                    errors.push(ConfigError::new(f, format!("{label}{where_} : la case « {k} » n'apparaît pas dans la grille")));
                }
            }
            for c in cells.values() {
                if c.command.as_deref().is_some_and(|cmd| cmd.contains(['\n', '\r']) || cmd.len() > 1000) {
                    errors.push(ConfigError::new(f, format!("{label}{where_} : commande sur une seule ligne attendue")));
                }
            }
        };
        check_cells(&l.grid, &l.cells, "", errors);
        for (i, w) in l.workspace.iter().enumerate() {
            let where_ = format!(", espace {}", i + 1);
            if w.grid.is_empty() && (w.pane.is_empty() || w.pane.len() > 9) {
                errors.push(ConfigError::new(f, format!("{label}{where_} : une grille ou 1 à 9 fenêtres attendues")));
            }
            check_cells(&w.grid, &w.cells, &where_, errors);
        }
        for (j, p) in l.pane.iter().enumerate() {
            if let Some(cmd) = &p.command {
                if cmd.contains('\n') || cmd.contains('\r') || cmd.len() > 1000 {
                    errors.push(ConfigError::new(f, format!("{label}, fenêtre {} : commande sur une seule ligne attendue", j + 1)));
                }
            }
        }
    }

    // plugins.toml
    let f = "plugins.toml";
    let o = &c.plugins.aefind;
    for (k, v) in [("aefind.files", &o.files), ("aefind.history", &o.history), ("aefind.folders", &o.folders)] {
        if !v.is_empty() && !is_shell_chord(v) {
            errors.push(ConfigError::new(f, format!("{k} = \"{v}\" : attendu ctrl+lettre ou alt+lettre (ou \"\" pour aucun)")));
        }
    }
    let cmd = &c.plugins.aejump.command;
    if cmd.is_empty() || cmd.len() > 16 || !cmd.chars().all(|ch| ch.is_ascii_alphanumeric() || ch == '_' || ch == '-') {
        errors.push(ConfigError::new(f, format!("aejump.command = \"{cmd}\" : nom de commande simple attendu (lettres, chiffres, - ou _)")));
    }

    // animations.toml
    range(errors, "animations.toml", "duration_ms", c.animations.duration_ms, 0, 1000);

    // profiles.toml
    let f = "profiles.toml";
    let mut ids = HashSet::new();
    for (i, p) in c.profiles.profile.iter().enumerate() {
        let label = if p.id.is_empty() { format!("profil n°{}", i + 1) } else { format!("profil « {} »", p.id) };
        if !valid_profile_id(&p.id) {
            errors.push(ConfigError::new(
                f,
                format!("{label} : id requis, en minuscules, chiffres, - ou _ (64 caractères max)"),
            ));
        } else if !ids.insert(p.id.clone()) {
            errors.push(ConfigError::new(f, format!("{label} : id en double")));
        }
        // Un profil sans commande ne sert qu'à masquer/renommer un profil détecté.
        if p.command.trim().is_empty() && !p.hidden && p.name.is_empty() {
            errors.push(ConfigError::new(f, format!("{label} : « command » est requis")));
        }
        if let Some(t) = &p.theme {
            if !c.themes.contains_key(t) {
                errors.push(ConfigError::new(f, format!("{label} : thème « {t} » introuvable")));
            }
        }
        if let Some(s) = p.font_size {
            range(errors, f, &format!("{label} font_size"), s, 6.0, 72.0);
        }
        for k in p.env.keys() {
            if k.is_empty() || k.contains('=') || k.contains('\0') {
                errors.push(ConfigError::new(f, format!("{label} : nom de variable invalide « {k} »")));
            }
        }
    }

    // thèmes
    for t in c.themes.values() {
        let label =
            if t.builtin { format!("thème intégré « {} »", t.id) } else { format!("thème « {} »", t.id) };
        if !valid_profile_id(&t.id) {
            errors.push(ConfigError::new("themes", format!("{label} : id invalide (minuscules, chiffres, - ou _)")));
        }
        if let Some(sym) = &t.prompt.symbol {
            let n = sym.chars().count();
            if n == 0 || n > 4 {
                errors.push(ConfigError::new("themes", format!("{label} : prompt.symbol doit faire 1 à 4 caractères")));
            }
        }
        if let Some(o) = t.window.opacity {
            if !(0.05..=1.0).contains(&o) {
                errors.push(ConfigError::new("themes", format!("{label} : window.opacity = {o} : doit être entre 0.05 et 1")));
            }
        }
        for (key, value) in t.colors().into_iter().chain(t.extended_colors()) {
            if !is_hex_color(value) {
                errors.push(ConfigError::new(
                    "themes",
                    format!("{label} : {key} = \"{value}\" n'est pas une couleur #rrggbb"),
                ));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_colors() {
        assert!(is_hex_color("#fff"));
        assert!(is_hex_color("#1e1e2e"));
        assert!(is_hex_color("#1e1e2eCC"));
        assert!(!is_hex_color("1e1e2e"));
        assert!(!is_hex_color("#1e1e2"));
        assert!(!is_hex_color("#gggggg"));
    }

    #[test]
    fn shell_chords() {
        assert!(is_shell_chord("ctrl+t"));
        assert!(is_shell_chord("alt+c"));
        assert!(!is_shell_chord("ctrl+shift+t"));
        assert!(!is_shell_chord("ctrl+T"));
        assert!(!is_shell_chord("t"));
    }

    #[test]
    fn weights() {
        assert!(valid_weight("normal"));
        assert!(valid_weight("600"));
        assert!(!valid_weight("650"));
        assert!(!valid_weight("heavy"));
    }
}
