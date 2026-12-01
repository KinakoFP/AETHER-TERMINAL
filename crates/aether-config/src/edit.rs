//! Modifications des fichiers de l'utilisateur, toujours précédées d'une
//! sauvegarde horodatée et faites en préservant commentaires et mise en forme.

use crate::load::ConfigPaths;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Copie `file` dans `backups/` sous un nom horodaté. Renvoie le chemin créé.
pub fn backup(paths: &ConfigPaths, file: &Path) -> io::Result<PathBuf> {
    fs::create_dir_all(&paths.backups_dir)?;
    let stem = file.file_stem().and_then(|s| s.to_str()).unwrap_or("fichier");
    let ext = file.extension().and_then(|s| s.to_str()).unwrap_or("toml");
    let ts = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    let mut target = paths.backups_dir.join(format!("{stem}-{ts}.{ext}"));
    let mut n = 1;
    while target.exists() {
        target = paths.backups_dir.join(format!("{stem}-{ts}-{n}.{ext}"));
        n += 1;
    }
    fs::copy(file, &target)?;
    Ok(target)
}

/// Écrit via un fichier temporaire puis renommage, pour ne jamais laisser un
/// fichier à moitié écrit.
fn write_atomic(path: &Path, content: &str) -> io::Result<()> {
    let tmp = path.with_extension("toml.tmp");
    fs::write(&tmp, content)?;
    fs::rename(&tmp, path)
}

#[derive(Debug, thiserror::Error)]
pub enum EditError {
    #[error("E/S : {0}")]
    Io(#[from] io::Error),
    #[error("{file} n'est pas un TOML valide, modification refusée : {msg}")]
    Parse { file: String, msg: String },
}

/// Change une clé de premier niveau d'un fichier de `config/`
/// (ex. `theme` de appearance.toml) sans toucher au reste du fichier.
pub fn set_top_level_string(
    paths: &ConfigPaths,
    file_name: &str,
    key: &str,
    value: &str,
) -> Result<Option<PathBuf>, EditError> {
    let path = paths.file(file_name);
    let original = match fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e.into()),
    };
    let mut doc: toml_edit::DocumentMut = original
        .parse()
        .map_err(|e: toml_edit::TomlError| EditError::Parse { file: file_name.into(), msg: e.to_string() })?;
    if doc.get(key).and_then(|v| v.as_str()) == Some(value) {
        return Ok(None);
    }
    // Conserve la décoration (commentaire en fin de ligne) de la valeur existante.
    let decor = doc.get(key).and_then(|i| i.as_value()).map(|v| v.decor().clone());
    let mut new_value = toml_edit::Value::from(value);
    if let Some(d) = decor {
        *new_value.decor_mut() = d;
    }
    doc[key] = toml_edit::Item::Value(new_value);
    let backup_path = if path.exists() { Some(backup(paths, &path)?) } else { None };
    fs::create_dir_all(&paths.config_dir)?;
    write_atomic(&path, &doc.to_string())?;
    Ok(backup_path)
}

/// Change une clé dans une table (ex. `["window", "opacity"]` de
/// appearance.toml), en créant la table si besoin et sans toucher au reste.
/// `with_backup` : copie l'ancien fichier dans backups/ avant d'écrire.
pub fn set_value(
    paths: &ConfigPaths,
    file_name: &str,
    key_path: &[&str],
    value: toml_edit::Value,
    with_backup: bool,
) -> Result<Option<PathBuf>, EditError> {
    let Some((last, tables)) = key_path.split_last() else { return Ok(None) };
    let path = paths.file(file_name);
    let original = match fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(e.into()),
    };
    let mut doc: toml_edit::DocumentMut = original
        .parse()
        .map_err(|e: toml_edit::TomlError| EditError::Parse { file: file_name.into(), msg: e.to_string() })?;
    let mut table = doc.as_table_mut();
    for t in tables {
        if !table.contains_key(t) {
            table.insert(t, toml_edit::Item::Table(toml_edit::Table::new()));
        }
        table = table
            .get_mut(t)
            .and_then(|i| i.as_table_mut())
            .ok_or_else(|| EditError::Parse { file: file_name.into(), msg: format!("« {t} » n'est pas une table") })?;
    }
    if table.get(last).and_then(|i| i.as_value()).map(|v| v.to_string().trim().to_string()) == Some(value.to_string().trim().to_string()) {
        return Ok(None);
    }
    let decor = table.get(last).and_then(|i| i.as_value()).map(|v| v.decor().clone());
    let mut new_value = value;
    if let Some(d) = decor {
        *new_value.decor_mut() = d;
    }
    // L'index garde la clé existante et son commentaire au-dessus.
    table[*last] = toml_edit::Item::Value(new_value);
    let backup_path = if with_backup && path.exists() { Some(backup(paths, &path)?) } else { None };
    fs::create_dir_all(&paths.config_dir)?;
    write_atomic(&path, &doc.to_string())?;
    Ok(backup_path)
}

/// Plusieurs modifications d'un même fichier en une écriture : `values`
/// remplacent (ou créent) des clés en gardant leurs commentaires, `tables`
/// remplacent le contenu d'une table (ex. `[labels]`). Si le fichier n'existe
/// pas, on part de `default_text` (le fichier commenté d'origine).
pub fn set_many(
    paths: &ConfigPaths,
    file_name: &str,
    default_text: &str,
    values: &[(&[&str], toml_edit::Value)],
    tables: &[(&str, Vec<(String, toml_edit::Value)>)],
    with_backup: bool,
) -> Result<Option<PathBuf>, EditError> {
    let path = paths.file(file_name);
    let original = match fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) if e.kind() == io::ErrorKind::NotFound => default_text.to_string(),
        Err(e) => return Err(e.into()),
    };
    let parse_err = |msg: String| EditError::Parse { file: file_name.into(), msg };
    let mut doc: toml_edit::DocumentMut = original.parse().map_err(|e: toml_edit::TomlError| parse_err(e.to_string()))?;
    for (key_path, value) in values {
        let Some((last, parents)) = key_path.split_last() else { continue };
        let mut table = doc.as_table_mut();
        for t in parents {
            if !table.contains_key(t) {
                table.insert(t, toml_edit::Item::Table(toml_edit::Table::new()));
            }
            table = table.get_mut(t).and_then(|i| i.as_table_mut()).ok_or_else(|| parse_err(format!("« {t} » n'est pas une table")))?;
        }
        let decor = table.get(last).and_then(|i| i.as_value()).map(|v| v.decor().clone());
        let mut new_value = value.clone();
        if let Some(d) = decor {
            *new_value.decor_mut() = d;
        }
        table[*last] = toml_edit::Item::Value(new_value);
    }
    for (name, entries) in tables {
        if !doc.contains_key(name) {
            doc.insert(name, toml_edit::Item::Table(toml_edit::Table::new()));
        }
        let table = doc.get_mut(name).and_then(|i| i.as_table_mut()).ok_or_else(|| parse_err(format!("« {name} » n'est pas une table")))?;
        let keep: Vec<&str> = entries.iter().map(|(k, _)| k.as_str()).collect();
        let stale: Vec<String> = table.iter().map(|(k, _)| k.to_string()).filter(|k| !keep.contains(&k.as_str())).collect();
        for k in stale {
            table.remove(&k);
        }
        for (k, v) in entries {
            table[k.as_str()] = toml_edit::Item::Value(v.clone());
        }
    }
    let new_text = doc.to_string();
    if new_text == original && path.exists() {
        return Ok(None);
    }
    let backup_path = if with_backup && path.exists() { Some(backup(paths, &path)?) } else { None };
    fs::create_dir_all(&paths.config_dir)?;
    write_atomic(&path, &new_text)?;
    Ok(backup_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn set_many_keeps_comments_and_replaces_tables() {
        let dir = tempfile::tempdir().unwrap();
        let paths = ConfigPaths::from_root(dir.path());
        let default = "# tête\nmodules = [\"os\"]\n\n[layout]\nmargin = 2   # marge\n\n[labels]\nos = \"Système\"\n";
        let arr: toml_edit::Array = ["os", "cpu"].into_iter().collect();
        set_many(
            &paths,
            "fetch.toml",
            default,
            &[(&["modules"], toml_edit::Value::Array(arr)), (&["layout", "margin"], 4i64.into()), (&["logo", "kind"], "arch".into())],
            &[("labels", vec![("cpu".into(), "Processeur".into())])],
            true,
        )
        .unwrap();
        let text = fs::read_to_string(paths.file("fetch.toml")).unwrap();
        assert!(text.starts_with("# tête\nmodules = [\"os\", \"cpu\"]"), "{text}");
        assert!(text.contains("margin = 4   # marge"), "{text}");
        assert!(text.contains("[logo]\nkind = \"arch\""), "{text}");
        assert!(text.contains("cpu = \"Processeur\"") && !text.contains("Système"), "{text}");
    }

    #[test]
    fn edits_preserve_comments_and_backup() {
        let dir = tempfile::tempdir().unwrap();
        let paths = ConfigPaths::from_root(dir.path());
        fs::create_dir_all(&paths.config_dir).unwrap();
        let file = paths.file("appearance.toml");
        let original = "# mon commentaire\ntheme = \"nord\" # choisi à la main\n\n[font]\nsize = 15\n";
        fs::write(&file, original).unwrap();

        let backup = set_top_level_string(&paths, "appearance.toml", "theme", "dracula").unwrap().unwrap();
        let after = fs::read_to_string(&file).unwrap();
        assert!(after.contains("# mon commentaire"));
        assert!(after.contains("theme = \"dracula\" # choisi à la main"));
        assert!(after.contains("size = 15"));
        assert_eq!(fs::read_to_string(backup).unwrap(), original);

        // Même valeur : aucune écriture, aucune sauvegarde.
        assert!(set_top_level_string(&paths, "appearance.toml", "theme", "dracula").unwrap().is_none());
    }

    #[test]
    fn sets_nested_values_and_creates_tables() {
        let dir = tempfile::tempdir().unwrap();
        let paths = ConfigPaths::from_root(dir.path());
        fs::create_dir_all(&paths.config_dir).unwrap();
        let file = paths.file("appearance.toml");
        fs::write(&file, "theme = \"nord\"\n\n[window]\n# fond\nopacity = 0.9 # réglé\ngap = 6\n").unwrap();
        set_value(&paths, "appearance.toml", &["window", "opacity"], 0.35.into(), false).unwrap();
        set_value(&paths, "appearance.toml", &["prompt", "style"], "capsule".into(), false).unwrap();
        let after = fs::read_to_string(&file).unwrap();
        assert!(after.contains("opacity = 0.35 # réglé"), "{after}");
        assert!(after.contains("# fond") && after.contains("gap = 6"));
        assert!(after.contains("[prompt]\nstyle = \"capsule\""), "{after}");
        let parsed: crate::Appearance = toml::from_str(&after).unwrap();
        assert_eq!(parsed.window.opacity, Some(0.35));
    }

    #[test]
    fn refuses_to_edit_broken_file() {
        let dir = tempfile::tempdir().unwrap();
        let paths = ConfigPaths::from_root(dir.path());
        fs::create_dir_all(&paths.config_dir).unwrap();
        fs::write(paths.file("appearance.toml"), "theme = \n").unwrap();
        assert!(matches!(
            set_top_level_string(&paths, "appearance.toml", "theme", "nord"),
            Err(EditError::Parse { .. })
        ));
        assert_eq!(fs::read_to_string(paths.file("appearance.toml")).unwrap(), "theme = \n");
    }
}
