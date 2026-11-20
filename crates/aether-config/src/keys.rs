//! Analyse et normalisation des combinaisons de touches.
//!
//! Forme normalisée : modificateurs dans l'ordre `ctrl+alt+shift+meta`,
//! puis la touche, le tout en minuscules. L'interface produit exactement la
//! même forme à partir des événements clavier (voir `ui/src/keys.ts`).

const NAMED_KEYS: &[&str] = &[
    "tab",
    "enter",
    "escape",
    "space",
    "backspace",
    "delete",
    "insert",
    "home",
    "end",
    "pageup",
    "pagedown",
    "up",
    "down",
    "left",
    "right",
    "plus",
];

const ALIASES: &[(&str, &str)] = &[
    ("control", "ctrl"),
    ("option", "alt"),
    ("win", "meta"),
    ("super", "meta"),
    ("cmd", "meta"),
    ("esc", "escape"),
    ("return", "enter"),
    ("del", "delete"),
    ("ins", "insert"),
    ("pgup", "pageup"),
    ("pgdn", "pagedown"),
    ("arrowup", "up"),
    ("arrowdown", "down"),
    ("arrowleft", "left"),
    ("arrowright", "right"),
];

fn alias(s: &str) -> &str {
    ALIASES.iter().find(|(a, _)| *a == s).map(|(_, b)| *b).unwrap_or(s)
}

fn is_valid_key(k: &str) -> bool {
    if NAMED_KEYS.contains(&k) {
        return true;
    }
    if let Some(n) = k.strip_prefix('f') {
        if let Ok(n) = n.parse::<u8>() {
            return (1..=24).contains(&n);
        }
    }
    k.chars().count() == 1
}

/// Normalise une combinaison (`"Shift+Ctrl+T"` → `"ctrl+shift+t"`).
pub fn normalize_chord(input: &str) -> Result<String, String> {
    let s = input.trim().to_lowercase();
    if s.is_empty() {
        return Err("combinaison vide".into());
    }
    // `+` en fin de chaîne désigne la touche plus ("ctrl++").
    let (body, trailing_plus) = match s.strip_suffix("++") {
        Some(b) => (b.to_string(), true),
        None if s == "+" => (String::new(), true),
        None => (s.clone(), false),
    };
    let mut parts: Vec<String> =
        if body.is_empty() { Vec::new() } else { body.split('+').map(|p| alias(p.trim()).to_string()).collect() };
    if trailing_plus {
        parts.push("plus".into());
    }
    if parts.iter().any(|p| p.is_empty()) {
        return Err(format!("« {input} » : segment vide (utilisez \"plus\" pour la touche +)"));
    }
    let key = parts.pop().ok_or_else(|| "combinaison vide".to_string())?;
    let mods = ["ctrl", "alt", "shift", "meta"];
    if mods.contains(&key.as_str()) {
        return Err(format!("« {input} » : il manque la touche après les modificateurs"));
    }
    let mut seen = [false; 4];
    for m in &parts {
        match mods.iter().position(|x| x == m) {
            Some(i) if seen[i] => return Err(format!("« {input} » : modificateur « {m} » répété")),
            Some(i) => seen[i] = true,
            None => return Err(format!("« {input} » : modificateur inconnu « {m} »")),
        }
    }
    let key = if key == "+" { "plus".to_string() } else { key };
    if !is_valid_key(&key) {
        return Err(format!("« {input} » : touche inconnue « {key} »"));
    }
    let mut out: Vec<&str> = mods.iter().zip(seen).filter(|(_, s)| *s).map(|(m, _)| *m).collect();
    out.push(&key);
    Ok(out.join("+"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_order_and_case() {
        assert_eq!(normalize_chord("Shift+Ctrl+T").unwrap(), "ctrl+shift+t");
        assert_eq!(normalize_chord("alt+shift+d").unwrap(), "alt+shift+d");
        assert_eq!(normalize_chord("Control+Esc").unwrap(), "ctrl+escape");
        assert_eq!(normalize_chord("F11").unwrap(), "f11");
        assert_eq!(normalize_chord("ctrl+=").unwrap(), "ctrl+=");
        assert_eq!(normalize_chord("ctrl+,").unwrap(), "ctrl+,");
    }

    #[test]
    fn handles_plus_key() {
        assert_eq!(normalize_chord("ctrl++").unwrap(), "ctrl+plus");
        assert_eq!(normalize_chord("ctrl+plus").unwrap(), "ctrl+plus");
    }

    #[test]
    fn rejects_invalid() {
        assert!(normalize_chord("").is_err());
        assert!(normalize_chord("ctrl+shift").is_err());
        assert!(normalize_chord("hyper+t").is_err());
        assert!(normalize_chord("ctrl+ctrl+t").is_err());
        assert!(normalize_chord("ctrl+f99").is_err());
        assert!(normalize_chord("ctrl+abc").is_err());
    }
}
