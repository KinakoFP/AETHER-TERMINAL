//! # aether-shells
//!
//! Détecte les shells réellement présents sur la machine (rien n'est
//! supposé installé) et fusionne ces détections avec les profils déclarés
//! dans `profiles.toml`.

use aether_config::ProfileDef;
use serde::Serialize;
use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum ShellKind {
    Pwsh,
    WindowsPowershell,
    Cmd,
    GitBash,
    Wsl,
    Bash,
    Zsh,
    Fish,
    Sh,
    Ssh,
    Custom,
}

/// Profil prêt à être lancé.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub kind: ShellKind,
    pub command: String,
    pub args: Vec<String>,
    pub cwd: Option<String>,
    pub env: BTreeMap<String, String>,
    pub theme: Option<String>,
    pub font_size: Option<f32>,
    /// Intégration du moteur de prompt (None = réglage global).
    pub integration: Option<bool>,
    /// Relancer la session si elle se termine en erreur (connexion perdue).
    pub reconnect: bool,
    /// `true` si détecté automatiquement, `false` si déclaré par l'utilisateur.
    pub detected: bool,
}

impl Profile {
    fn detected(id: &str, name: &str, kind: ShellKind, command: impl Into<String>, args: &[&str]) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            kind,
            command: command.into(),
            args: args.iter().map(|s| s.to_string()).collect(),
            cwd: None,
            env: BTreeMap::new(),
            theme: None,
            font_size: None,
            integration: None,
            reconnect: kind == ShellKind::Ssh,
            detected: true,
        }
    }
}

/// Commande qui ressemble à un client SSH (`ssh`, `ssh.exe`, chemin complet).
pub fn is_ssh_command(command: &str) -> bool {
    let name = command.rsplit(['/', '\\']).next().unwrap_or(command).to_ascii_lowercase();
    name == "ssh" || name == "ssh.exe"
}

/// Hôtes nommés d'un fichier ~/.ssh/config (lignes `Host`), sans les motifs
/// (`*`, `?`, `!`), dans l'ordre, sans doublon. `Include` n'est pas suivi.
pub fn parse_ssh_config(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.starts_with('#') {
            continue;
        }
        let mut words = line.split(|c: char| c.is_whitespace() || c == '=').filter(|w| !w.is_empty());
        let Some(key) = words.next() else { continue };
        if !key.eq_ignore_ascii_case("host") {
            continue;
        }
        for host in words {
            let host = host.trim_matches('"');
            if host.is_empty() || host.contains(['*', '?', '!']) || out.iter().any(|h| h == host) {
                continue;
            }
            out.push(host.to_string());
        }
    }
    out
}

/// `mon.serveur` → `ssh-mon-serveur`.
pub fn ssh_profile_id(host: &str) -> String {
    let mut id = String::from("ssh-");
    let mut last_dash = true;
    for c in host.chars() {
        if c.is_ascii_alphanumeric() {
            id.push(c.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash {
            id.push('-');
            last_dash = true;
        }
    }
    let id = id.trim_end_matches('-').to_string();
    id.chars().take(64).collect()
}

pub fn ssh_profiles(ssh: &str, hosts: &[String]) -> Vec<Profile> {
    hosts
        .iter()
        .map(|h| {
            let mut p = Profile::detected(&ssh_profile_id(h), &format!("SSH — {h}"), ShellKind::Ssh, ssh, &[]);
            p.args = vec![h.clone()];
            p
        })
        .collect()
}

/// Un profil par hôte de ~/.ssh/config, si un client SSH est installé.
/// Rapide : lecture d'un fichier, aucun processus lancé.
pub fn detect_ssh() -> Vec<Profile> {
    let Some(home) = dirs::home_dir() else { return Vec::new() };
    let Ok(text) = std::fs::read_to_string(home.join(".ssh").join("config")) else { return Vec::new() };
    let path = std::env::var_os("PATH");
    let exe = if cfg!(windows) { "ssh.exe" } else { "ssh" };
    let mut found = find_in_path(exe, path.as_deref());
    if found.is_none() && cfg!(windows) {
        found = std::env::var_os("SystemRoot")
            .map(|r| PathBuf::from(r).join("System32").join("OpenSSH").join("ssh.exe"))
            .filter(|p| p.is_file());
    }
    match found {
        Some(ssh) => ssh_profiles(&ssh.to_string_lossy(), &parse_ssh_config(&text)),
        None => Vec::new(),
    }
}

/// Cherche un exécutable dans les dossiers donnés (format de `PATH`).
pub fn find_in_path(exe: &str, path_var: Option<&OsStr>) -> Option<PathBuf> {
    let path_var = path_var?;
    std::env::split_paths(path_var).map(|d| d.join(exe)).find(|p| p.is_file())
}

/// Décode la sortie de `wsl.exe --list --quiet` (UTF-16LE, parfois avec BOM)
/// et renvoie les distributions utilisables (hors distributions techniques
/// de Docker Desktop).
pub fn parse_wsl_list(raw: &[u8]) -> Vec<String> {
    let has_bom = raw.starts_with(&[0xFF, 0xFE]);
    let odd_zeros = raw.iter().skip(1).step_by(2).filter(|b| **b == 0).count();
    let looks_utf16 = raw.len() >= 2 && raw.len() % 2 == 0 && (has_bom || odd_zeros * 2 >= raw.len() / 2);
    let text = if looks_utf16 {
        let units: Vec<u16> = raw.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        String::from_utf16_lossy(&units)
    } else {
        String::from_utf8_lossy(raw).into_owned()
    };
    text.lines()
        .map(|l| l.trim_matches(|c: char| c.is_whitespace() || c == '\u{feff}' || c == '\0').to_string())
        .filter(|l| !l.is_empty())
        .filter(|l| !l.to_ascii_lowercase().starts_with("docker-desktop"))
        .collect()
}

/// Transforme un nom de distribution en id de profil (`Ubuntu-22.04` → `wsl-ubuntu-22-04`).
pub fn wsl_profile_id(distro: &str) -> String {
    let mut id = String::from("wsl-");
    let mut last_dash = true;
    for c in distro.chars() {
        if c.is_ascii_alphanumeric() {
            id.push(c.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash {
            id.push('-');
            last_dash = true;
        }
    }
    id.trim_end_matches('-').to_string()
}

pub fn wsl_profiles(distros: &[String]) -> Vec<Profile> {
    distros
        .iter()
        .map(|d| {
            let mut p = Profile::detected(&wsl_profile_id(d), &format!("WSL — {d}"), ShellKind::Wsl, "wsl.exe", &[]);
            p.args = vec!["-d".into(), d.clone(), "--cd".into(), "~".into()];
            p
        })
        .collect()
}

/// Extrait le numéro de build de la sortie de
/// `reg query "HKLM\SOFTWARE\Microsoft\Windows NT\CurrentVersion" /v CurrentBuildNumber`.
pub fn parse_reg_build(output: &str) -> Option<u32> {
    output
        .lines()
        .find(|l| l.contains("CurrentBuildNumber"))
        .and_then(|l| l.split_whitespace().last())
        .and_then(|v| v.parse().ok())
}

/// Numéro de build de Windows (ex. 22631), utile au moteur de rendu pour
/// savoir si ConPTY gère le reflow. `None` hors Windows.
pub fn windows_build() -> Option<u32> {
    // Lecture directe du registre : aucun processus lancé (démarrage rapide).
    #[cfg(windows)]
    {
        use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};
        let key = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion").ok()?;
        let value: String = key.get_value("CurrentBuildNumber").ok()?;
        value.trim().parse().ok()
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Distributions WSL installées. Lance `wsl.exe --list`, qui peut prendre
/// plusieurs secondes (démarrage du service WSL) : à appeler hors du chemin
/// de démarrage. Vide hors Windows.
pub fn detect_wsl() -> Vec<Profile> {
    #[cfg(windows)]
    {
        windows::detect_wsl()
    }
    #[cfg(not(windows))]
    {
        Vec::new()
    }
}

/// Shells installés sur cette machine, dans l'ordre de préférence.
/// Rapide : simples vérifications de fichiers, aucun processus lancé
/// (les distributions WSL viennent de [`detect_wsl`]).
pub fn detect() -> Vec<Profile> {
    #[cfg(windows)]
    {
        windows::detect()
    }
    #[cfg(not(windows))]
    {
        unix::detect(std::env::var_os("PATH").as_deref(), std::env::var("SHELL").ok().as_deref())
    }
}

#[cfg(windows)]
mod windows {
    use super::*;
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    fn env_path(var: &str, rest: &[&str]) -> Option<PathBuf> {
        let mut p = PathBuf::from(std::env::var_os(var)?);
        for r in rest {
            p.push(r);
        }
        p.is_file().then_some(p)
    }

    pub fn detect() -> Vec<Profile> {
        let path = std::env::var_os("PATH");
        let mut out = Vec::new();

        let pwsh = find_in_path("pwsh.exe", path.as_deref())
            .or_else(|| env_path("ProgramFiles", &["PowerShell", "7", "pwsh.exe"]))
            .or_else(|| env_path("LOCALAPPDATA", &["Microsoft", "WindowsApps", "pwsh.exe"]));
        if let Some(p) = pwsh {
            out.push(Profile::detected("pwsh", "PowerShell 7", ShellKind::Pwsh, p.to_string_lossy(), &["-NoLogo"]));
        }

        let winps = env_path("SystemRoot", &["System32", "WindowsPowerShell", "v1.0", "powershell.exe"])
            .or_else(|| find_in_path("powershell.exe", path.as_deref()));
        if let Some(p) = winps {
            out.push(Profile::detected(
                "windows-powershell",
                "Windows PowerShell",
                ShellKind::WindowsPowershell,
                p.to_string_lossy(),
                &["-NoLogo"],
            ));
        }

        let cmd = std::env::var_os("ComSpec")
            .map(PathBuf::from)
            .filter(|p| p.is_file())
            .or_else(|| env_path("SystemRoot", &["System32", "cmd.exe"]));
        if let Some(p) = cmd {
            out.push(Profile::detected("cmd", "Invite de commandes", ShellKind::Cmd, p.to_string_lossy(), &[]));
        }

        let git_bash = env_path("ProgramFiles", &["Git", "bin", "bash.exe"])
            .or_else(|| env_path("ProgramFiles(x86)", &["Git", "bin", "bash.exe"]))
            .or_else(|| env_path("LOCALAPPDATA", &["Programs", "Git", "bin", "bash.exe"]));
        if let Some(p) = git_bash {
            out.push(Profile::detected(
                "git-bash",
                "Git Bash",
                ShellKind::GitBash,
                p.to_string_lossy(),
                &["--login", "-i"],
            ));
        }

        out
    }

    pub fn detect_wsl() -> Vec<Profile> {
        let Some(wsl) = env_path("SystemRoot", &["System32", "wsl.exe"]) else { return Vec::new() };
        let output = Command::new(wsl)
            .args(["--list", "--quiet"])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        match output {
            Ok(o) if o.status.success() => wsl_profiles(&parse_wsl_list(&o.stdout)),
            _ => Vec::new(),
        }
    }
}

#[cfg(not(windows))]
pub mod unix {
    use super::*;
    use std::path::Path;

    pub fn detect(path: Option<&OsStr>, login_shell: Option<&str>) -> Vec<Profile> {
        let mut out: Vec<Profile> = Vec::new();
        let candidates = [
            ("bash", "Bash", ShellKind::Bash),
            ("zsh", "Zsh", ShellKind::Zsh),
            ("fish", "Fish", ShellKind::Fish),
            ("pwsh", "PowerShell 7", ShellKind::Pwsh),
            ("sh", "sh", ShellKind::Sh),
        ];
        // Le shell de connexion passe en premier.
        let login_name = login_shell.and_then(|s| Path::new(s).file_name()?.to_str().map(String::from));
        let mut ordered: Vec<_> = candidates.iter().collect();
        if let Some(n) = &login_name {
            ordered.sort_by_key(|(exe, _, _)| if exe == n { 0 } else { 1 });
        }
        for (exe, name, kind) in ordered {
            let found = match (login_name.as_deref(), login_shell) {
                (Some(n), Some(full)) if n == *exe && Path::new(full).is_file() => Some(PathBuf::from(full)),
                _ => find_in_path(exe, path),
            };
            if let Some(p) = found {
                let args: &[&str] = if matches!(kind, ShellKind::Bash | ShellKind::Zsh) { &["-l"] } else { &[] };
                out.push(Profile::detected(exe, name, *kind, p.to_string_lossy(), args));
            }
        }
        out
    }
}

/// Fusionne profils détectés et profils déclarés. Un profil déclaré avec
/// un id existant remplace les champs renseignés ; `hidden = true` le masque.
pub fn resolve(detected: Vec<Profile>, user: &[ProfileDef], auto_detect: bool) -> Vec<Profile> {
    let mut list: Vec<Profile> = if auto_detect { detected } else { Vec::new() };
    for def in user {
        if let Some(existing) = list.iter_mut().find(|p| p.id == def.id) {
            if !def.name.is_empty() {
                existing.name = def.name.clone();
            }
            if !def.command.is_empty() {
                existing.command = def.command.clone();
                existing.args = def.args.clone();
                existing.kind = ShellKind::Custom;
            } else if !def.args.is_empty() {
                existing.args = def.args.clone();
            }
            if def.cwd.is_some() {
                existing.cwd = def.cwd.clone();
            }
            existing.env.extend(def.env.clone());
            if def.theme.is_some() {
                existing.theme = def.theme.clone();
            }
            if def.font_size.is_some() {
                existing.font_size = def.font_size;
            }
            if def.integration.is_some() {
                existing.integration = def.integration;
            }
            if let Some(r) = def.reconnect {
                existing.reconnect = r;
            }
            existing.detected = false;
        } else if !def.command.is_empty() {
            list.push(Profile {
                id: def.id.clone(),
                name: if def.name.is_empty() { def.id.clone() } else { def.name.clone() },
                kind: ShellKind::Custom,
                command: def.command.clone(),
                args: def.args.clone(),
                cwd: def.cwd.clone(),
                env: def.env.clone(),
                theme: def.theme.clone(),
                font_size: def.font_size,
                integration: def.integration,
                reconnect: def.reconnect.unwrap_or_else(|| is_ssh_command(&def.command)),
                detected: false,
            });
        }
    }
    let hidden: Vec<&str> = user.iter().filter(|d| d.hidden).map(|d| d.id.as_str()).collect();
    list.retain(|p| !hidden.contains(&p.id.as_str()));
    list
}

/// Profil par défaut : celui demandé s'il existe, sinon le premier.
pub fn pick_default<'a>(profiles: &'a [Profile], wanted: &str) -> Option<&'a Profile> {
    if wanted != "auto" {
        if let Some(p) = profiles.iter().find(|p| p.id == wanted) {
            return Some(p);
        }
    }
    profiles.first()
}

/// Développe `~` et `~/…` en dossier personnel. Les autres chemins sont
/// renvoyés tels quels.
pub fn expand_home(path: &str) -> PathBuf {
    if path == "~" {
        return dirs::home_dir().unwrap_or_else(|| PathBuf::from(path));
    }
    if let Some(rest) = path.strip_prefix("~/").or_else(|| path.strip_prefix("~\\")) {
        if let Some(h) = dirs::home_dir() {
            return h.join(rest);
        }
    }
    PathBuf::from(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn utf16(s: &str) -> Vec<u8> {
        let mut v = vec![0xFF, 0xFE];
        for u in s.encode_utf16() {
            v.extend_from_slice(&u.to_le_bytes());
        }
        v
    }

    #[test]
    fn ssh_config_hosts() {
        let text = "# commentaire\nHost perso\n  HostName 10.0.0.2\nHost *.interne bastion \"vps\"\nHost *\n  User x\nhost=perso\nMatch host foo\n";
        assert_eq!(parse_ssh_config(text), vec!["perso", "bastion", "vps"]);
        assert_eq!(ssh_profile_id("Mon.Serveur_01"), "ssh-mon-serveur-01");
        let p = &ssh_profiles("/usr/bin/ssh", &["vps".into()])[0];
        assert_eq!(p.kind, ShellKind::Ssh);
        assert!(p.reconnect);
        assert_eq!(p.args, vec!["vps"]);
        assert!(is_ssh_command("C:\\Windows\\System32\\OpenSSH\\ssh.exe"));
        assert!(is_ssh_command("ssh"));
        assert!(!is_ssh_command("sshfs"));
    }

    #[test]
    fn parses_wsl_utf16_output() {
        let raw = utf16("Ubuntu\r\nDebian\r\ndocker-desktop\r\narchlinux\r\n\r\n");
        assert_eq!(parse_wsl_list(&raw), vec!["Ubuntu", "Debian", "archlinux"]);
    }

    #[test]
    fn parses_wsl_utf8_output() {
        assert_eq!(parse_wsl_list(b"Ubuntu-22.04\nArch\n"), vec!["Ubuntu-22.04", "Arch"]);
        assert!(parse_wsl_list(b"").is_empty());
    }

    #[test]
    fn parses_windows_build() {
        let out = "\r\nHKEY_LOCAL_MACHINE\\SOFTWARE\\Microsoft\\Windows NT\\CurrentVersion\r\n    CurrentBuildNumber    REG_SZ    22631\r\n\r\n";
        assert_eq!(parse_reg_build(out), Some(22631));
        assert_eq!(parse_reg_build("ERREUR"), None);
    }

    #[test]
    fn wsl_ids() {
        assert_eq!(wsl_profile_id("Ubuntu-22.04"), "wsl-ubuntu-22-04");
        assert_eq!(wsl_profile_id("Arch Linux"), "wsl-arch-linux");
        let p = &wsl_profiles(&["Debian".into()])[0];
        assert_eq!(p.command, "wsl.exe");
        assert_eq!(p.args, vec!["-d", "Debian", "--cd", "~"]);
    }

    #[test]
    fn finds_executables_in_path() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        std::fs::write(b.path().join("fakesh"), "").unwrap();
        let joined = std::env::join_paths([a.path(), b.path()]).unwrap();
        assert_eq!(find_in_path("fakesh", Some(&joined)), Some(b.path().join("fakesh")));
        assert_eq!(find_in_path("absent", Some(&joined)), None);
        assert_eq!(find_in_path("fakesh", None), None);
    }

    fn sample() -> Vec<Profile> {
        vec![
            Profile::detected("pwsh", "PowerShell 7", ShellKind::Pwsh, "pwsh.exe", &["-NoLogo"]),
            Profile::detected("cmd", "Invite de commandes", ShellKind::Cmd, "cmd.exe", &[]),
        ]
    }

    #[test]
    fn user_profiles_override_hide_and_add() {
        let user = vec![
            ProfileDef {
                id: "pwsh".into(),
                cwd: Some("~/dev".into()),
                theme: Some("nord".into()),
                ..Default::default()
            },
            ProfileDef { id: "cmd".into(), hidden: true, ..Default::default() },
            ProfileDef {
                id: "srv".into(),
                name: "SSH".into(),
                command: "ssh.exe".into(),
                args: vec!["me@host".into()],
                ..Default::default()
            },
        ];
        let r = resolve(sample(), &user, true);
        assert_eq!(r.len(), 2);
        assert_eq!(r[0].id, "pwsh");
        assert_eq!(r[0].command, "pwsh.exe");
        assert_eq!(r[0].cwd.as_deref(), Some("~/dev"));
        assert_eq!(r[0].theme.as_deref(), Some("nord"));
        assert_eq!(r[1].id, "srv");
        assert_eq!(r[1].kind, ShellKind::Custom);
    }

    #[test]
    fn auto_detect_off_keeps_only_user_profiles() {
        let user = vec![ProfileDef { id: "x".into(), command: "x.exe".into(), ..Default::default() }];
        let r = resolve(sample(), &user, false);
        assert_eq!(r.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), vec!["x"]);
    }

    #[test]
    fn default_profile_selection() {
        let s = sample();
        assert_eq!(pick_default(&s, "auto").unwrap().id, "pwsh");
        assert_eq!(pick_default(&s, "cmd").unwrap().id, "cmd");
        assert_eq!(pick_default(&s, "inconnu").unwrap().id, "pwsh");
        assert!(pick_default(&[], "auto").is_none());
    }

    #[cfg(not(windows))]
    #[test]
    fn unix_detection_prefers_login_shell() {
        let d = tempfile::tempdir().unwrap();
        for exe in ["bash", "zsh"] {
            std::fs::write(d.path().join(exe), "").unwrap();
        }
        let path = std::env::join_paths([d.path()]).unwrap();
        let zsh = d.path().join("zsh");
        let found = unix::detect(Some(&path), zsh.to_str());
        assert_eq!(found.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), vec!["zsh", "bash"]);
    }
}
