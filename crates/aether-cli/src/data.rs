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

// ------------------------------------------------------ historique enrichi

/// Une commande retenue par aehist : quand, où, avec quel résultat.
#[derive(Debug, Clone, PartialEq)]
pub struct HistEntry {
    /// Secondes depuis 1970 (0 : importée, date inconnue).
    pub ts: u64,
    /// Code de sortie (None : inconnu, commande importée).
    pub code: Option<i32>,
    pub duration_ms: u64,
    pub shell: String,
    pub cwd: String,
    pub command: String,
}

fn esc_field(s: &str) -> String {
    s.replace('\\', "\\\\").replace('\t', "\\t").replace('\n', "\\n").replace('\r', "")
}

fn unesc_field(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            match chars.next() {
                Some('t') => out.push('\t'),
                Some('n') => out.push('\n'),
                Some(o) => out.push(o),
                None => out.push('\\'),
            }
        } else {
            out.push(c);
        }
    }
    out
}

impl HistEntry {
    pub fn to_line(&self) -> String {
        format!(
            "{}\t{}\t{}\t{}\t{}\t{}\n",
            self.ts,
            self.code.map(|c| c.to_string()).unwrap_or_default(),
            self.duration_ms,
            esc_field(&self.shell),
            esc_field(&self.cwd),
            esc_field(&self.command)
        )
    }

    pub fn parse(line: &str) -> Option<Self> {
        let mut it = line.splitn(6, '\t');
        let ts = it.next()?.parse().ok()?;
        let code = it.next()?;
        let code = if code.is_empty() { None } else { Some(code.parse().ok()?) };
        let duration_ms = it.next()?.parse().ok()?;
        let shell = unesc_field(it.next()?);
        let cwd = unesc_field(it.next()?);
        let command = unesc_field(it.next()?);
        (!command.trim().is_empty()).then_some(Self { ts, code, duration_ms, shell, cwd, command })
    }
}

/// Base d'aehist : `<dossier Aether>/data/history.tsv`, une commande par ligne,
/// ajoutée à la fin (rien n'est réécrit à chaque commande).
pub struct HistDb {
    pub file: PathBuf,
}

/// Au-delà, le fichier est réduit aux dernières commandes.
const HIST_MAX_BYTES: u64 = 8 * 1024 * 1024;
const HIST_KEEP: usize = 50_000;

impl HistDb {
    pub fn default_file() -> PathBuf {
        aether_config::ConfigPaths::discover().root.join("data").join("history.tsv")
    }

    pub fn open(file: PathBuf) -> Self {
        Self { file }
    }

    /// Ajoute une commande. Une commande qui commence par une espace n'est pas
    /// retenue (même convention que `HISTCONTROL=ignorespace`).
    pub fn append(&self, e: &HistEntry) -> std::io::Result<()> {
        use std::io::Write;
        if e.command.trim().is_empty() || e.command.starts_with(' ') {
            return Ok(());
        }
        if let Some(dir) = self.file.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&self.file)?;
        f.write_all(e.to_line().as_bytes())?;
        drop(f);
        if std::fs::metadata(&self.file).map(|m| m.len()).unwrap_or(0) > HIST_MAX_BYTES {
            let all = self.load();
            let keep = &all[all.len().saturating_sub(HIST_KEEP)..];
            let tmp = self.file.with_extension("tsv.tmp");
            std::fs::write(&tmp, keep.iter().map(HistEntry::to_line).collect::<String>())?;
            std::fs::rename(&tmp, &self.file)?;
        }
        Ok(())
    }

    /// Toutes les commandes, de la plus ancienne à la plus récente.
    pub fn load(&self) -> Vec<HistEntry> {
        std::fs::read_to_string(&self.file).unwrap_or_default().lines().filter_map(HistEntry::parse).collect()
    }
}

pub fn now_secs() -> u64 {
    now()
}

/// « 3 min », « 2 h », « 5 j » : ancienneté courte.
pub fn ago(ts: u64, now: u64) -> String {
    if ts == 0 {
        return "—".into();
    }
    let d = now.saturating_sub(ts);
    match d {
        d if d < 60 => format!("{d} s"),
        d if d < 3_600 => format!("{} min", d / 60),
        d if d < 86_400 => format!("{} h", d / 3_600),
        d if d < 86_400 * 60 => format!("{} j", d / 86_400),
        d => format!("{} mois", d / (86_400 * 30)),
    }
}

/// « 850 ms », « 12 s », « 3 min 05 ».
pub fn duration(ms: u64) -> String {
    match ms {
        m if m < 1_000 => format!("{m} ms"),
        m if m < 60_000 => format!("{:.1} s", m as f64 / 1000.0),
        m => format!("{} min {:02}", m / 60_000, (m / 1000) % 60),
    }
}

// ---------------------------------------------------------------- notes

/// Dossier du projet : la racine git la plus proche, sinon le dossier lui-même.
pub fn project_root(cwd: &Path) -> PathBuf {
    let mut p = Some(cwd);
    while let Some(dir) = p {
        if dir.join(".git").exists() {
            return dir.to_path_buf();
        }
        p = dir.parent();
    }
    cwd.to_path_buf()
}

#[derive(Debug, Clone, PartialEq)]
pub struct Note {
    pub done: bool,
    pub text: String,
}

/// Notes d'un projet : `<dossier Aether>/data/notes/<clé>.md`, rien dans le
/// projet lui-même. Format lisible : `- [ ] texte` / `- [x] texte`.
pub struct NoteBook {
    pub file: PathBuf,
    /// Chemin du projet (ou « global »).
    pub project: String,
    pub notes: Vec<Note>,
}

fn note_key(project: &str) -> String {
    use std::hash::{Hash, Hasher};
    let norm = if cfg!(windows) { project.to_lowercase() } else { project.to_string() };
    let mut h = std::collections::hash_map::DefaultHasher::new();
    norm.hash(&mut h);
    let name: String = Path::new(project)
        .file_name()
        .map(|n| n.to_string_lossy().chars().filter(|c| c.is_alphanumeric() || *c == '-' || *c == '_').take(32).collect())
        .unwrap_or_else(|| "global".into());
    format!("{name}-{:08x}", h.finish() as u32)
}

impl NoteBook {
    pub fn dir() -> PathBuf {
        aether_config::ConfigPaths::discover().root.join("data").join("notes")
    }

    /// Carnet du projet qui contient `cwd` (ou le carnet global).
    pub fn for_project(dir: &Path, cwd: Option<&Path>) -> Self {
        // Liens symboliques résolus (macOS : /var → /private/var), pas sous Windows (\\?\).
        let real = cwd.map(|c| if cfg!(windows) { c.to_path_buf() } else { std::fs::canonicalize(c).unwrap_or_else(|_| c.to_path_buf()) });
        let project = match real.as_deref() {
            Some(c) => project_root(c).to_string_lossy().into_owned(),
            None => "global".to_string(),
        };
        let file = dir.join(format!("{}.md", if cwd.is_some() { note_key(&project) } else { "global".into() }));
        Self::open(file, project)
    }

    pub fn open(file: PathBuf, project: String) -> Self {
        let text = std::fs::read_to_string(&file).unwrap_or_default();
        let mut notes = Vec::new();
        let mut project = project;
        for l in text.lines() {
            if let Some(p) = l.strip_prefix("# ") {
                project = p.trim().to_string();
            } else if let Some(t) = l.strip_prefix("- [ ] ") {
                notes.push(Note { done: false, text: t.to_string() });
            } else if let Some(t) = l.strip_prefix("- [x] ").or_else(|| l.strip_prefix("- [X] ")) {
                notes.push(Note { done: true, text: t.to_string() });
            } else if let Some(t) = l.strip_prefix("- ") {
                notes.push(Note { done: false, text: t.to_string() });
            }
        }
        Self { file, project, notes }
    }

    pub fn save(&self) -> std::io::Result<()> {
        if let Some(d) = self.file.parent() {
            std::fs::create_dir_all(d)?;
        }
        if self.notes.is_empty() {
            return match std::fs::remove_file(&self.file) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            };
        }
        let mut out = format!("# {}\n\n", self.project);
        for n in &self.notes {
            out.push_str(&format!("- [{}] {}\n", if n.done { "x" } else { " " }, n.text.replace('\n', " ")));
        }
        let tmp = self.file.with_extension("md.tmp");
        std::fs::write(&tmp, out)?;
        std::fs::rename(&tmp, &self.file)
    }

    pub fn open_count(&self) -> usize {
        self.notes.iter().filter(|n| !n.done).count()
    }

    /// Tous les carnets (projet, notes ouvertes), pour `aenote all`.
    pub fn all(dir: &Path) -> Vec<NoteBook> {
        let Ok(rd) = std::fs::read_dir(dir) else { return Vec::new() };
        let mut out: Vec<NoteBook> = rd
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "md"))
            .map(|p| NoteBook::open(p, String::new()))
            .filter(|b| !b.notes.is_empty())
            .collect();
        out.sort_by(|a, b| a.project.cmp(&b.project));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hist_roundtrip_and_ignorespace() {
        let dir = tempfile::tempdir().unwrap();
        let db = HistDb::open(dir.path().join("h.tsv"));
        let e = HistEntry { ts: 10, code: Some(1), duration_ms: 1500, shell: "zsh".into(), cwd: "/a\tb".into(), command: "echo \"x\"\nls\\y".into() };
        db.append(&e).unwrap();
        db.append(&HistEntry { command: " secret".into(), ..e.clone() }).unwrap();
        db.append(&HistEntry { code: None, ..e.clone() }).unwrap();
        let all = db.load();
        assert_eq!(all.len(), 2);
        assert_eq!(all[0], e);
        assert_eq!(all[1].code, None);
        assert_eq!(ago(0, 100), "—");
        assert_eq!(ago(125, 100), "0 s");
        assert_eq!(ago(1, 7_300), "2 h");
        assert_eq!(duration(65_000), "1 min 05");
    }

    #[test]
    fn notebooks_per_project() {
        let dir = tempfile::tempdir().unwrap();
        let root = if cfg!(windows) { dir.path().to_path_buf() } else { std::fs::canonicalize(dir.path()).unwrap() };
        let proj = root.join("proj");
        std::fs::create_dir_all(proj.join(".git")).unwrap();
        std::fs::create_dir_all(proj.join("src/deep")).unwrap();
        let store = dir.path().join("notes");
        let mut b = NoteBook::for_project(&store, Some(&proj.join("src/deep")));
        assert_eq!(b.project, proj.to_string_lossy());
        b.notes.push(Note { done: false, text: "écrire les tests".into() });
        b.notes.push(Note { done: true, text: "fini".into() });
        b.save().unwrap();
        let again = NoteBook::for_project(&store, Some(&proj));
        assert_eq!(again.notes, b.notes);
        assert_eq!(again.open_count(), 1);
        assert_eq!(NoteBook::all(&store).len(), 1);
        let mut empty = again;
        empty.notes.clear();
        empty.save().unwrap();
        assert!(NoteBook::all(&store).is_empty());
    }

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
