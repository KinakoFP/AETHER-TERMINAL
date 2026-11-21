//! Données des plugins : dossiers fréquents (aejump), parcours de fichiers
//! (aefind), historique des shells.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

// ------------------------------------------------------------ dossiers fréquents

/// Un dossier visité : nombre de visites (pondéré) et date de la dernière.
#[derive(Debug, Clone, PartialEq)]
pub struct Visit {
    pub path: String,
    pub score: f64,
    pub last: u64,
}

/// Base de aejump : `<dossier Aether>/data/jump.tsv`, une ligne par dossier.
pub struct JumpDb {
    file: PathBuf,
    pub visits: Vec<Visit>,
}

const MAX_TOTAL: f64 = 10_000.0;

fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Comparaison de chemins insensible à la casse sous Windows.
fn same_path(a: &str, b: &str) -> bool {
    if cfg!(windows) {
        a.eq_ignore_ascii_case(b)
    } else {
        a == b
    }
}

impl JumpDb {
    pub fn default_file() -> PathBuf {
        aether_config::ConfigPaths::discover().root.join("data").join("jump.tsv")
    }

    pub fn open(file: PathBuf) -> Self {
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let visits = text
            .lines()
            .filter_map(|l| {
                let mut it = l.splitn(3, '\t');
                let score = it.next()?.parse().ok()?;
                let last = it.next()?.parse().ok()?;
                let path = it.next()?.to_string();
                (!path.is_empty()).then_some(Visit { path, score, last })
            })
            .collect();
        Self { file, visits }
    }

    pub fn save(&self) -> std::io::Result<()> {
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut out = String::new();
        for v in &self.visits {
            out.push_str(&format!("{:.2}\t{}\t{}\n", v.score, v.last, v.path));
        }
        // Écriture atomique : un shell qui lit en même temps ne voit jamais un fichier à moitié écrit.
        let tmp = self.file.with_extension("tsv.tmp");
        std::fs::write(&tmp, out)?;
        std::fs::rename(&tmp, &self.file)
    }

    /// Note une visite. Le dossier personnel n'est pas retenu (on y revient avec `cd`).
    pub fn add(&mut self, path: &str) {
        let path = path.trim_end_matches(['/', '\\']);
        if path.is_empty() || home().is_some_and(|h| same_path(&h, path)) {
            return;
        }
        let t = now();
        match self.visits.iter_mut().find(|v| same_path(&v.path, path)) {
            Some(v) => {
                v.score += 1.0;
                v.last = t;
            }
            None => self.visits.push(Visit { path: path.to_string(), score: 1.0, last: t }),
        }
        // Vieillissement : au-delà d'un total, tout diminue et les dossiers oubliés partent.
        let total: f64 = self.visits.iter().map(|v| v.score).sum();
        if total > MAX_TOTAL {
            for v in &mut self.visits {
                v.score *= 0.9;
            }
            self.visits.retain(|v| v.score >= 1.0);
        }
    }

    pub fn remove(&mut self, path: &str) -> bool {
        let before = self.visits.len();
        self.visits.retain(|v| !same_path(&v.path, path));
        before != self.visits.len()
    }

    /// Dossiers qui correspondent aux mots, du plus fréquent/récent au moins.
    /// Règle façon zoxide : tous les mots apparaissent dans l'ordre, et le
    /// dernier dans le nom du dossier final.
    pub fn query(&self, terms: &[String], exclude: Option<&str>) -> Vec<&Visit> {
        let t = now();
        let terms: Vec<String> = terms.iter().map(|s| s.to_lowercase()).filter(|s| !s.is_empty()).collect();
        let mut hits: Vec<(f64, &Visit)> = self
            .visits
            .iter()
            .filter(|v| exclude.is_none_or(|e| !same_path(&v.path, e)))
            .filter(|v| matches_terms(&v.path, &terms))
            .map(|v| (frecency(v, t), v))
            .collect();
        hits.sort_by(|a, b| b.0.total_cmp(&a.0));
        hits.into_iter().map(|(_, v)| v).collect()
    }
}

fn frecency(v: &Visit, now: u64) -> f64 {
    let age = now.saturating_sub(v.last);
    let factor = match age {
        a if a < 3_600 => 4.0,
        a if a < 86_400 => 2.0,
        a if a < 604_800 => 0.5,
        _ => 0.25,
    };
    v.score * factor
}

fn matches_terms(path: &str, terms: &[String]) -> bool {
    if terms.is_empty() {
        return true;
    }
    let lower = path.to_lowercase();
    let mut from = 0;
    for t in terms {
        match lower[from..].find(t.as_str()) {
            Some(i) => from += i + t.len(),
            None => return false,
        }
    }
    let last_component = lower.rsplit(['/', '\\']).next().unwrap_or("");
    last_component.contains(terms.last().unwrap().as_str())
}

pub fn home() -> Option<String> {
    std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).map(|h| h.to_string_lossy().trim_end_matches(['/', '\\']).to_string())
}

/// `C:\Users\moi\dev` → `~\dev` pour l'affichage.
pub fn tilde(path: &str) -> String {
    match home() {
        Some(h) if path.len() >= h.len() && same_path(&path[..h.len()], &h) => format!("~{}", &path[h.len()..]),
        _ => path.to_string(),
    }
}

// ------------------------------------------------------------ fichiers

/// Dossiers jamais parcourus : lourds et rarement voulus.
const SKIP_DIRS: &[&str] = &["node_modules", "target", "dist", "build", "__pycache__", ".venv", "venv", "bin", "obj"];

/// Fichiers (ou dossiers) sous `root`, chemins relatifs, sans les dossiers
/// cachés ni les dossiers de build. S'arrête à `limit` entrées.
pub fn walk(root: &Path, dirs_only: bool, limit: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    while let Some((dir, depth)) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        let mut entries: Vec<_> = rd.flatten().collect();
        entries.sort_by_key(|e| e.file_name());
        let mut subdirs = Vec::new();
        for e in entries {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') {
                continue;
            }
            let Ok(ft) = e.file_type() else { continue };
            let path = e.path();
            let rel = path.strip_prefix(root).unwrap_or(&path).to_string_lossy().into_owned();
            if ft.is_dir() {
                if SKIP_DIRS.contains(&name.as_str()) {
                    continue;
                }
                if dirs_only {
                    out.push(rel);
                }
                if depth < 12 {
                    subdirs.push((path, depth + 1));
                }
            } else if !dirs_only {
                out.push(rel);
            }
            if out.len() >= limit {
                return out;
            }
        }
        // Parcours en largeur approximatif : les dossiers proches d'abord.
        for d in subdirs {
            stack.insert(0, d);
        }
    }
    out
}

/// Premières lignes d'un fichier texte, pour les aperçus (`None` si binaire).
pub fn head(path: &Path, n: usize) -> Option<Vec<String>> {
    use std::io::Read;
    let mut f = std::fs::File::open(path).ok()?;
    let mut buf = vec![0u8; 16 * 1024];
    let len = f.read(&mut buf).ok()?;
    buf.truncate(len);
    if buf.contains(&0) {
        return None;
    }
    let text = String::from_utf8_lossy(&buf);
    Some(text.lines().take(n).map(|l| l.replace('\t', "    ")).collect())
}

// ------------------------------------------------------------ historique

/// Fichier d'historique du shell (`pwsh`, `bash`, `zsh`, `fish`).
pub fn history_file(shell: &str) -> Option<PathBuf> {
    let home = PathBuf::from(home()?);
    match shell {
        "pwsh" | "powershell" => {
            if cfg!(windows) {
                let appdata = std::env::var_os("APPDATA")?;
                Some(PathBuf::from(appdata).join("Microsoft/Windows/PowerShell/PSReadLine/ConsoleHost_history.txt"))
            } else {
                Some(home.join(".local/share/powershell/PSReadLine/ConsoleHost_history.txt"))
            }
        }
        "bash" => Some(std::env::var_os("HISTFILE").map(PathBuf::from).unwrap_or_else(|| home.join(".bash_history"))),
        "zsh" => Some(std::env::var_os("HISTFILE").map(PathBuf::from).unwrap_or_else(|| home.join(".zsh_history"))),
        "fish" => Some(home.join(".local/share/fish/fish_history")),
        _ => None,
    }
}

/// Commandes d'un historique, la plus récente d'abord, sans doublons.
pub fn parse_history(text: &str, shell: &str) -> Vec<String> {
    let mut cmds: Vec<String> = Vec::new();
    match shell {
        "fish" => {
            for l in text.lines() {
                if let Some(c) = l.strip_prefix("- cmd: ") {
                    cmds.push(c.replace("\\n", "\n").replace("\\\\", "\\"));
                }
            }
        }
        "zsh" => {
            for l in text.lines() {
                // Format étendu « : 1700000000:0;commande ».
                let c = match l.strip_prefix(": ") {
                    Some(rest) => rest.split_once(';').map(|(_, c)| c).unwrap_or(rest),
                    None => l,
                };
                cmds.push(c.to_string());
            }
        }
        _ => {
            // PowerShell : une commande sur plusieurs lignes finit ses lignes par « ` ».
            let mut pending = String::new();
            for l in text.lines() {
                if let Some(part) = l.strip_suffix('`') {
                    pending.push_str(part);
                    pending.push('\n');
                    continue;
                }
                pending.push_str(l);
                cmds.push(std::mem::take(&mut pending));
            }
        }
    }
    let mut seen = HashSet::new();
    cmds.into_iter()
        .rev()
        .map(|c| c.trim().to_string())
        .filter(|c| !c.is_empty() && !c.starts_with('#') && seen.insert(c.clone()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jump_ranks_and_matches_like_zoxide() {
        let dir = tempfile::tempdir().unwrap();
        let mut db = JumpDb::open(dir.path().join("jump.tsv"));
        for _ in 0..3 {
            db.add("/home/u/dev/aether-terminal");
        }
        db.add("/home/u/Documents");
        db.add("/home/u/dev/aether-terminal/app");
        db.save().unwrap();
        let db = JumpDb::open(dir.path().join("jump.tsv"));
        assert_eq!(db.visits.len(), 3);
        let q = |t: &[&str]| db.query(&t.iter().map(|s| s.to_string()).collect::<Vec<_>>(), None).iter().map(|v| v.path.clone()).collect::<Vec<_>>();
        assert_eq!(q(&["aeth"])[0], "/home/u/dev/aether-terminal");
        assert_eq!(q(&["doc"]), vec!["/home/u/Documents"]);
        // Le dernier mot doit être dans le dossier final.
        assert_eq!(q(&["aeth", "app"]), vec!["/home/u/dev/aether-terminal/app"]);
        assert!(q(&["dev"]).is_empty());
        let ex = db.query(&["aeth".to_string()], Some("/home/u/dev/aether-terminal"));
        assert!(ex.is_empty());
    }

    #[test]
    fn histories() {
        let pwsh = "git status\ncargo build `\n  --release\ngit status\n";
        assert_eq!(parse_history(pwsh, "pwsh"), vec!["git status", "cargo build \n  --release"]);
        let zsh = ": 1700000000:0;ls -la\n: 1700000001:0;git push\n";
        assert_eq!(parse_history(zsh, "zsh"), vec!["git push", "ls -la"]);
        let fish = "- cmd: echo hi\n  when: 1\n- cmd: ls\n  when: 2\n";
        assert_eq!(parse_history(fish, "fish"), vec!["ls", "echo hi"]);
    }

    #[test]
    fn walk_skips_hidden_and_build_dirs() {
        let dir = tempfile::tempdir().unwrap();
        let r = dir.path();
        std::fs::create_dir_all(r.join("src/ui")).unwrap();
        std::fs::create_dir_all(r.join("node_modules/x")).unwrap();
        std::fs::create_dir_all(r.join(".git")).unwrap();
        std::fs::write(r.join("src/ui/a.ts"), "").unwrap();
        std::fs::write(r.join("node_modules/x/b.js"), "").unwrap();
        std::fs::write(r.join("readme.md"), "").unwrap();
        let sep = std::path::MAIN_SEPARATOR;
        let files = walk(r, false, 100);
        assert_eq!(files, vec!["readme.md".to_string(), format!("src{sep}ui{sep}a.ts")]);
        let dirs = walk(r, true, 100);
        assert_eq!(dirs, vec!["src".to_string(), format!("src{sep}ui")]);
    }
}
