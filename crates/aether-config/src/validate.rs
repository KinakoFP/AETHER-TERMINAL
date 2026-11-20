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
    range(errors, f, "window.opacity", a.window.opacity, 0.3, 1.0);
    range(errors, f, "window.padding", a.window.padding, 0, 64);
    range(errors, f, "window.radius", a.window.radius, 0, 32);
    range(errors, f, "window.border_width", a.window.border_width, 0, 8);
    range(errors, f, "window.gap", a.window.gap, 0, 32);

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
            if !(0.3..=1.0).contains(&o) {
                errors.push(ConfigError::new("themes", format!("{label} : window.opacity = {o} : doit être entre 0.3 et 1")));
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
    fn weights() {
        assert!(valid_weight("normal"));
        assert!(valid_weight("600"));
        assert!(!valid_weight("650"));
        assert!(!valid_weight("heavy"));
    }
}
