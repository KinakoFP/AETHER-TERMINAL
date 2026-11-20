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

#[cfg(test)]
mod tests {
    use super::*;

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
