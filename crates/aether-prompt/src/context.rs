//! Ce que le prompt affiche : utilisateur, machine, dossier, branche git…

use aether_config::PathStyle;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default)]
pub struct Context {
    pub user: String,
    pub host: String,
    pub cwd: PathBuf,
    pub home: Option<PathBuf>,
    pub git_branch: Option<String>,
    pub status: i32,
    pub duration_ms: u64,
    /// Heure fournie par le shell (`HH:MM`), pour rester à l'heure locale.
    pub time: Option<String>,
    pub shell: String,
    pub columns: Option<usize>,
}

impl Context {
    /// Contexte d'exemple pour les aperçus (aethemes, Studio).
    pub fn sample() -> Self {
        Self {
            user: "kinako".into(),
            host: "kin".into(),
            cwd: PathBuf::from("/home/kinako/dev/projterm"),
            home: Some(PathBuf::from("/home/kinako")),
            git_branch: Some("main".into()),
            status: 0,
            duration_ms: 0,
            time: Some("14:32".into()),
            shell: "pwsh".into(),
            columns: Some(64),
        }
    }

    /// Valeurs lues dans l'environnement ; le shell complète le reste.
    pub fn from_env(cwd: Option<PathBuf>) -> Self {
        let cwd = cwd.or_else(|| std::env::current_dir().ok()).unwrap_or_else(|| PathBuf::from("."));
        let user = std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_else(|_| "user".into());
        let host = std::env::var("COMPUTERNAME")
            .or_else(|_| std::env::var("HOSTNAME"))
            .ok()
            .filter(|h| !h.is_empty())
            .or_else(|| std::fs::read_to_string("/etc/hostname").ok().map(|s| s.trim().to_string()))
            .unwrap_or_else(|| "localhost".into());
        let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(PathBuf::from);
        let git_branch = git_branch(&cwd);
        Self {
            user,
            host: host.to_lowercase(),
            cwd,
            home,
            git_branch,
            status: 0,
            duration_ms: 0,
            time: None,
            shell: String::new(),
            columns: None,
        }
    }

    /// Dossier courant mis en forme selon le style du thème.
    pub fn path(&self, style: PathStyle) -> String {
        let sep = if self.cwd.to_string_lossy().contains('\\') { '\\' } else { '/' };
        let full = match &self.home {
            Some(home) if self.cwd.starts_with(home) => {
                let rest = self.cwd.strip_prefix(home).unwrap_or(Path::new(""));
                if rest.as_os_str().is_empty() {
                    "~".to_string()
                } else {
                    format!("~{sep}{}", rest.to_string_lossy())
                }
            }
            _ => self.cwd.to_string_lossy().into_owned(),
        };
        match style {
            PathStyle::Full => full,
            PathStyle::Name => {
                if full == "~" {
                    return full;
                }
                self.cwd.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or(full)
            }
            PathStyle::Short => {
                let parts: Vec<&str> = full.split(sep).filter(|p| !p.is_empty()).collect();
                if parts.len() <= 4 {
                    full
                } else {
                    format!("…{sep}{}", parts[parts.len() - 3..].join(&sep.to_string()))
                }
            }
        }
    }

    /// Composants du chemin, pour le fil d'Ariane.
    pub fn path_parts(&self, style: PathStyle) -> Vec<String> {
        let p = self.path(style);
        let sep = if p.contains('\\') { '\\' } else { '/' };
        p.split(sep).filter(|s| !s.is_empty()).map(String::from).collect()
    }

    pub fn duration_text(&self) -> Option<String> {
        if self.duration_ms < 2000 {
            return None;
        }
        let s = self.duration_ms as f64 / 1000.0;
        Some(if s < 60.0 { format!("{s:.1} s").replace('.', ",") } else { format!("{} min {} s", (s / 60.0) as u64, (s % 60.0) as u64) })
    }
}

/// Branche git courante, lue directement dans `.git/HEAD` (sans lancer git).
pub fn git_branch(start: &Path) -> Option<String> {
    let mut dir = Some(start);
    while let Some(d) = dir {
        let dot_git = d.join(".git");
        let git_dir = if dot_git.is_dir() {
            Some(dot_git)
        } else if dot_git.is_file() {
            // Worktree ou sous-module : « gitdir: chemin ».
            std::fs::read_to_string(&dot_git).ok().and_then(|s| {
                s.trim().strip_prefix("gitdir:").map(|p| {
                    let p = PathBuf::from(p.trim());
                    if p.is_absolute() {
                        p
                    } else {
                        d.join(p)
                    }
                })
            })
        } else {
            None
        };
        if let Some(gd) = git_dir {
            let head = std::fs::read_to_string(gd.join("HEAD")).ok()?;
            let head = head.trim();
            return Some(match head.strip_prefix("ref: refs/heads/") {
                Some(branch) => branch.to_string(),
                None => head.chars().take(7).collect(),
            });
        }
        dir = d.parent();
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_styles() {
        let mut c = Context::sample();
        assert_eq!(c.path(PathStyle::Full), "~/dev/projterm");
        assert_eq!(c.path(PathStyle::Name), "projterm");
        c.cwd = PathBuf::from("/home/kinako/a/b/c/d/e");
        assert_eq!(c.path(PathStyle::Short), "…/c/d/e");
        c.cwd = PathBuf::from("/home/kinako");
        assert_eq!(c.path(PathStyle::Name), "~");
        c.cwd = PathBuf::from("/etc/x");
        assert_eq!(c.path(PathStyle::Full), "/etc/x");
        assert_eq!(c.path_parts(PathStyle::Full), vec!["etc", "x"]);
    }

    #[test]
    fn durations() {
        let mut c = Context::sample();
        c.duration_ms = 500;
        assert_eq!(c.duration_text(), None);
        c.duration_ms = 4200;
        assert_eq!(c.duration_text().as_deref(), Some("4,2 s"));
        c.duration_ms = 125_000;
        assert_eq!(c.duration_text().as_deref(), Some("2 min 5 s"));
    }

    #[test]
    fn reads_git_branch() {
        let d = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(d.path().join(".git")).unwrap();
        std::fs::write(d.path().join(".git/HEAD"), "ref: refs/heads/feature/x\n").unwrap();
        let sub = d.path().join("src/deep");
        std::fs::create_dir_all(&sub).unwrap();
        assert_eq!(git_branch(&sub).as_deref(), Some("feature/x"));
        std::fs::write(d.path().join(".git/HEAD"), "4f2c1a9e0000\n").unwrap();
        assert_eq!(git_branch(&sub).as_deref(), Some("4f2c1a9"));
        let other = tempfile::tempdir().unwrap();
        assert_eq!(git_branch(other.path()), None);
    }
}
