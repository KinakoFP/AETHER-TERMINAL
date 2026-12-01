//! Localisation, initialisation et chargement de la configuration.

use crate::defaults;
use crate::keys::normalize_chord;
use crate::schema::*;
use crate::ConfigError;
use serde::de::DeserializeOwned;
use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Emplacements des dossiers de l'utilisateur.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ConfigPaths {
    pub root: PathBuf,
    pub config_dir: PathBuf,
    pub themes_dir: PathBuf,
    pub backups_dir: PathBuf,
    pub logs_dir: PathBuf,
}

impl ConfigPaths {
    pub fn from_root(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        Self {
            config_dir: root.join("config"),
            themes_dir: root.join("themes"),
            backups_dir: root.join("backups"),
            logs_dir: root.join("logs"),
            root,
        }
    }

    /// `AETHER_HOME` si défini, sinon `%APPDATA%\Aether` (Windows),
    /// `~/.config/aether` (Linux) ou `~/Library/Application Support/Aether`.
    pub fn discover() -> Self {
        if let Some(home) = std::env::var_os("AETHER_HOME").filter(|v| !v.is_empty()) {
            return Self::from_root(PathBuf::from(home));
        }
        let base = dirs::config_dir().unwrap_or_else(|| PathBuf::from("."));
        let name = if cfg!(target_os = "linux") { "aether" } else { "Aether" };
        Self::from_root(base.join(name))
    }

    pub fn file(&self, name: &str) -> PathBuf {
        self.config_dir.join(name)
    }

    /// Crée les dossiers et les fichiers manquants à partir des valeurs par
    /// défaut. N'écrase jamais un fichier existant. Renvoie les fichiers créés.
    pub fn bootstrap(&self) -> io::Result<Vec<PathBuf>> {
        let mut created = Vec::new();
        for dir in [&self.config_dir, &self.themes_dir.join("custom"), &self.backups_dir, &self.logs_dir] {
            fs::create_dir_all(dir)?;
        }
        for (name, content) in defaults::CONFIG_FILES {
            let path = self.file(name);
            if !path.exists() {
                write_new(&path, content)?;
                created.push(path);
            }
        }
        let readme = self.themes_dir.join("custom").join("README.md");
        if !readme.exists() {
            write_new(&readme, include_str!("../../../themes/custom/README.md"))?;
            created.push(readme);
        }
        Ok(created)
    }
}

/// Crée un fichier qui ne doit pas exister (échoue sinon : pas d'écrasement).
fn write_new(path: &Path, content: &str) -> io::Result<()> {
    use std::io::Write;
    let mut f = fs::OpenOptions::new().write(true).create_new(true).open(path)?;
    f.write_all(content.as_bytes())
}

fn parse_file<T: DeserializeOwned + Default>(paths: &ConfigPaths, name: &str, errors: &mut Vec<ConfigError>) -> T {
    let path = paths.file(name);
    let text = match fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return T::default(),
        Err(e) => {
            errors.push(ConfigError::new(name, format!("lecture impossible : {e}")));
            return T::default();
        }
    };
    parse_str(name, &text, errors)
}

pub(crate) fn parse_str<T: DeserializeOwned + Default>(name: &str, text: &str, errors: &mut Vec<ConfigError>) -> T {
    match toml::from_str::<T>(text) {
        Ok(v) => v,
        Err(e) => {
            errors.push(ConfigError::new(name, e.to_string().trim_end().to_string()));
            T::default()
        }
    }
}

/// Charge et valide toute la configuration. En cas d'erreur, renvoie la
/// liste complète des problèmes (pas seulement le premier).
pub fn load(paths: &ConfigPaths) -> Result<Config, Vec<ConfigError>> {
    let mut errors = Vec::new();
    let main: MainConfig = parse_file(paths, "main.toml", &mut errors);
    let appearance: Appearance = parse_file(paths, "appearance.toml", &mut errors);
    let animations: Animations = parse_file(paths, "animations.toml", &mut errors);
    let user_keys: KeybindingsFile = parse_file(paths, "keybindings.toml", &mut errors);
    let profiles: ProfilesFile = parse_file(paths, "profiles.toml", &mut errors);
    let plugins: PluginsFile = parse_file(paths, "plugins.toml", &mut errors);
    let mut layouts: LayoutsFile = parse_file(paths, "layouts.toml", &mut errors);
    build_grids(&mut layouts.layout, &mut errors);
    let fetch: FetchFile = parse_file(paths, "fetch.toml", &mut errors);
    let rules: RulesFile = parse_file(paths, "rules.toml", &mut errors);
    let themes = load_themes(&paths.themes_dir, &mut errors);
    let keybindings = resolve_keybindings(&user_keys, &mut errors);

    let config = Config { main, appearance, animations, keybindings, profiles, plugins, fetch, layouts: layouts.layout, rules: rules.rule, themes };
    crate::validate::validate(&config, &mut errors);
    if errors.is_empty() {
        Ok(config)
    } else {
        Err(errors)
    }
}

/// Configuration intégrée (valeurs par défaut + thèmes intégrés), utilisée
/// quand la configuration de l'utilisateur est invalide dès le démarrage.
pub fn builtin() -> Config {
    let mut errors = Vec::new();
    let main = parse_str("main.toml", defaults::config_file("main.toml"), &mut errors);
    let appearance = parse_str("appearance.toml", defaults::config_file("appearance.toml"), &mut errors);
    let animations = parse_str("animations.toml", defaults::config_file("animations.toml"), &mut errors);
    let profiles = parse_str("profiles.toml", defaults::config_file("profiles.toml"), &mut errors);
    let plugins = parse_str("plugins.toml", defaults::config_file("plugins.toml"), &mut errors);
    let mut layouts: LayoutsFile = parse_str("layouts.toml", defaults::config_file("layouts.toml"), &mut errors);
    build_grids(&mut layouts.layout, &mut errors);
    let fetch: FetchFile = parse_str("fetch.toml", defaults::config_file("fetch.toml"), &mut errors);
    let rules: RulesFile = parse_str("rules.toml", defaults::config_file("rules.toml"), &mut errors);
    let keybindings = resolve_keybindings(&KeybindingsFile::default(), &mut errors);
    let themes = load_themes(Path::new("\0inexistant"), &mut errors);
    debug_assert!(errors.is_empty(), "{errors:?}");
    Config { main, appearance, animations, keybindings, profiles, plugins, fetch, layouts: layouts.layout, rules: rules.rule, themes }
}

/// Calcule l'arbre de chaque grille de layouts.toml (erreurs nommées).
fn build_grids(layouts: &mut [LayoutDef], errors: &mut Vec<ConfigError>) {
    for l in layouts.iter_mut() {
        if !l.grid.is_empty() {
            match grid_tree(&l.grid, &l.columns, &l.rows) {
                Ok(t) => l.tree = Some(t),
                Err(e) => errors.push(ConfigError::new("layouts.toml", format!("disposition « {} » : {e}", l.id))),
            }
        }
        for (i, w) in l.workspace.iter_mut().enumerate() {
            if !w.grid.is_empty() {
                match grid_tree(&w.grid, &w.columns, &w.rows) {
                    Ok(t) => w.tree = Some(t),
                    Err(e) => errors.push(ConfigError::new("layouts.toml", format!("disposition « {} », espace {} : {e}", l.id, i + 1))),
                }
            }
        }
    }
}

pub fn known_actions() -> Vec<String> {
    #[derive(serde::Deserialize)]
    struct A {
        id: String,
    }
    let list: Vec<A> = serde_json::from_str(defaults::ACTIONS_JSON).expect("actions.json invalide");
    list.into_iter().map(|a| a.id).collect()
}

/// Raccourcis par défaut + surcharges de l'utilisateur. `"none"` supprime.
pub(crate) fn resolve_keybindings(user: &KeybindingsFile, errors: &mut Vec<ConfigError>) -> Vec<Binding> {
    let actions: HashSet<String> = known_actions().into_iter().collect();
    let mut builtin_errors = Vec::new();
    let defaults: KeybindingsFile =
        parse_str("keybindings.toml (défaut)", defaults::config_file("keybindings.toml"), &mut builtin_errors);
    debug_assert!(builtin_errors.is_empty(), "raccourcis par défaut invalides : {builtin_errors:?}");

    let mut map: BTreeMap<String, String> = BTreeMap::new();
    for (k, a) in &defaults.bindings {
        if let Ok(k) = normalize_chord(k) {
            map.insert(k, a.clone());
        }
    }
    let mut seen_user: BTreeMap<String, String> = BTreeMap::new();
    for (raw, action) in &user.bindings {
        let keys = match normalize_chord(raw) {
            Ok(k) => k,
            Err(e) => {
                errors.push(ConfigError::new("keybindings.toml", e));
                continue;
            }
        };
        if let Some(prev) = seen_user.insert(keys.clone(), raw.clone()) {
            errors.push(ConfigError::new(
                "keybindings.toml",
                format!("« {raw} » et « {prev} » désignent la même combinaison ({keys})"),
            ));
            continue;
        }
        if action == "none" {
            map.remove(&keys);
        } else if actions.contains(action) {
            map.insert(keys, action.clone());
        } else {
            errors.push(ConfigError::new("keybindings.toml", format!("« {raw} » : action inconnue « {action} »")));
        }
    }
    map.into_iter().map(|(keys, action)| Binding { keys, action }).collect()
}

/// Thèmes intégrés, puis thèmes de l'utilisateur (`themes/**.toml`, 3
/// niveaux max). Un thème utilisateur de même `id` remplace l'intégré.
pub(crate) fn load_themes(dir: &Path, errors: &mut Vec<ConfigError>) -> BTreeMap<String, Theme> {
    let mut themes = BTreeMap::new();
    for (path, text) in defaults::BUILTIN_THEMES {
        match toml::from_str::<Theme>(text) {
            Ok(mut t) => {
                t.builtin = true;
                t.fill_defaults();
                themes.insert(t.id.clone(), t);
            }
            Err(e) => errors.push(ConfigError::new(format!("themes/{path} (intégré)"), e.to_string())),
        }
    }
    let mut files = Vec::new();
    collect_toml(dir, 0, &mut files);
    files.sort();
    let mut user_ids: BTreeMap<String, PathBuf> = BTreeMap::new();
    for file in files {
        let label = file
            .strip_prefix(dir)
            .map(|p| format!("themes/{}", p.to_string_lossy().replace('\\', "/")))
            .unwrap_or_else(|_| file.display().to_string());
        let text = match fs::read_to_string(&file) {
            Ok(t) => t,
            Err(e) => {
                errors.push(ConfigError::new(label, format!("lecture impossible : {e}")));
                continue;
            }
        };
        match toml::from_str::<Theme>(&text) {
            Ok(mut t) => {
                t.fill_defaults();
                if let Some(prev) = user_ids.insert(t.id.clone(), file.clone()) {
                    errors.push(ConfigError::new(
                        label,
                        format!("l'id « {} » est déjà utilisé par {}", t.id, prev.display()),
                    ));
                    continue;
                }
                themes.insert(t.id.clone(), t);
            }
            Err(e) => errors.push(ConfigError::new(label, e.to_string().trim_end().to_string())),
        }
    }
    themes
}

fn collect_toml(dir: &Path, depth: usize, out: &mut Vec<PathBuf>) {
    if depth > 3 {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_toml(&path, depth + 1, out);
        } else if path.extension().is_some_and(|e| e == "toml") {
            out.push(path);
        }
    }
}
