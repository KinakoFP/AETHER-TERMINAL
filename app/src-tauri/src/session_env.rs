//! Préparation d'une session : variables d'environnement et intégration du
//! moteur de prompt.
//!
//! - Les commandes d'Aether (`aethemes`, `aefetch`…) sont rangées à côté de
//!   l'exécutable ; leur dossier est placé en tête du PATH de la session.
//! - Pour PowerShell, si l'intégration est active, le shell est lancé avec
//!   `-NoExit -Command` pour charger le script d'`aether-prompt init pwsh`
//!   après le profil de l'utilisateur. Aucun fichier de l'utilisateur n'est
//!   modifié.

use aether_shells::{Profile, ShellKind};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

pub struct Prepared {
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    /// Intégration effectivement chargée (pour le journal).
    pub integrated: bool,
}

/// Dossier des commandes d'Aether : celui de l'exécutable.
pub fn tools_dir() -> Option<PathBuf> {
    std::env::current_exe().ok()?.parent().map(Path::to_path_buf)
}

fn tool(dir: &Path, name: &str) -> Option<PathBuf> {
    let p = dir.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    p.is_file().then_some(p)
}

fn is_powershell(profile: &Profile) -> bool {
    if matches!(profile.kind, ShellKind::Pwsh | ShellKind::WindowsPowershell) {
        return true;
    }
    // Nom de fichier, séparateurs Windows et Unix acceptés.
    let file = profile.command.rsplit(['\\', '/']).next().unwrap_or("").to_lowercase();
    let name = file.strip_suffix(".exe").unwrap_or(&file);
    name == "pwsh" || name == "powershell"
}

/// Le profil lance-t-il déjà une commande ? Dans ce cas on n'ajoute rien.
fn runs_own_command(args: &[String]) -> bool {
    args.iter().any(|a| {
        let a = a.to_lowercase();
        ["-command", "-c", "-file", "-f", "-encodedcommand", "-ec"].contains(&a.as_str())
    })
}

/// Variable d'environnement portant la commande de démarrage d'une fenêtre
/// (disposition nommée) : le shell l'exécute lui-même, une seule fois.
pub const STARTUP_VAR: &str = "AETHER_RUN";

/// Fin du script `-Command` de PowerShell : lance la commande de démarrage
/// puis efface la variable, pour que les programmes lancés ensuite ne la voient
/// pas. Taper la commande dans le shell au premier prompt la perdait parfois :
/// PSReadLine ignore ce qui arrive pendant son initialisation, surtout quand
/// plusieurs PowerShell démarrent ensemble.
const STARTUP_PWSH: &str = "if ($env:AETHER_RUN) { $__aetherRun = $env:AETHER_RUN; Remove-Item Env:AETHER_RUN; Invoke-Expression $__aetherRun; Remove-Variable __aetherRun }";

pub fn prepare(profile: &Profile, global_integration: bool, root: &Path, tools: Option<&Path>, inherited_path: Option<OsString>) -> Prepared {
    let mut env: Vec<(String, String)> = Vec::new();
    if let Some(dir) = tools {
        let mut paths = vec![dir.to_path_buf()];
        if let Some(p) = &inherited_path {
            paths.extend(std::env::split_paths(p));
        }
        if let Ok(joined) = std::env::join_paths(paths) {
            env.push(("PATH".into(), joined.to_string_lossy().into_owned()));
        }
    }
    env.push(("AETHER_HOME".into(), root.to_string_lossy().into_owned()));
    env.push(("AETHER_PROFILE".into(), profile.name.clone()));
    // Les outils savent ainsi qu'ils tournent dans Aether (images, aefetch).
    env.push(("TERM_PROGRAM".into(), "Aether".into()));
    env.push(("TERM_PROGRAM_VERSION".into(), env!("CARGO_PKG_VERSION").into()));
    if let Some(theme) = &profile.theme {
        env.push(("AETHER_THEME".into(), theme.clone()));
    }
    // Les variables du profil passent en dernier : elles l'emportent.
    env.extend(profile.env.iter().map(|(k, v)| (k.clone(), v.clone())));

    let mut args = profile.args.clone();
    let mut integrated = false;
    let wanted = profile.integration.unwrap_or(global_integration);
    if wanted && is_powershell(profile) && !runs_own_command(&args) {
        if let Some(bin) = tools.and_then(|d| tool(d, "aether-prompt")) {
            let bin = bin.to_string_lossy().replace('\'', "''");
            args.push("-NoExit".into());
            args.push("-Command".into());
            // UTF-8 d'abord : Windows PowerShell 5.1 décode sinon la sortie
            // des programmes avec la page de code OEM (accents, symboles).
            args.push(format!(
                "[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; Invoke-Expression ((& '{bin}' init pwsh) -join [Environment]::NewLine); {STARTUP_PWSH}"
            ));
            integrated = true;
        }
    }
    Prepared { args, env, integrated }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn profile(kind: ShellKind, command: &str, args: &[&str]) -> Profile {
        Profile {
            id: "p".into(),
            name: "Profil".into(),
            kind,
            command: command.into(),
            args: args.iter().map(|s| s.to_string()).collect(),
            cwd: None,
            env: BTreeMap::from([("PERSO".to_string(), "1".to_string())]),
            theme: Some("nebula".into()),
            font_size: None,
            integration: None,
            reconnect: false,
            detected: true,
        }
    }

    fn fake_tools() -> tempfile::TempDir {
        let d = tempfile::tempdir().unwrap();
        std::fs::write(d.path().join(format!("aether-prompt{}", std::env::consts::EXE_SUFFIX)), "").unwrap();
        d
    }

    #[test]
    fn powershell_gets_integration_and_env() {
        let tools = fake_tools();
        let p = profile(ShellKind::Pwsh, "pwsh.exe", &["-NoLogo"]);
        let r = prepare(&p, true, Path::new("/cfg"), Some(tools.path()), Some(OsString::from("/usr/bin")));
        assert!(r.integrated);
        assert_eq!(&r.args[..3], &["-NoLogo", "-NoExit", "-Command"]);
        assert!(r.args[3].contains("init pwsh"));
        let env: BTreeMap<_, _> = r.env.into_iter().collect();
        assert!(env["PATH"].starts_with(&tools.path().to_string_lossy().into_owned()));
        assert_eq!(env["AETHER_HOME"], "/cfg");
        assert_eq!(env["AETHER_THEME"], "nebula");
        assert_eq!(env["PERSO"], "1");
    }

    #[test]
    fn integration_can_be_disabled_globally_or_per_profile() {
        let tools = fake_tools();
        let mut p = profile(ShellKind::Pwsh, "pwsh.exe", &[]);
        assert!(!prepare(&p, false, Path::new("/c"), Some(tools.path()), None).integrated);
        p.integration = Some(false);
        assert!(!prepare(&p, true, Path::new("/c"), Some(tools.path()), None).integrated);
        p.integration = Some(true);
        assert!(prepare(&p, false, Path::new("/c"), Some(tools.path()), None).integrated);
    }

    #[test]
    fn leaves_other_shells_and_explicit_commands_alone() {
        let tools = fake_tools();
        let cmd = profile(ShellKind::Cmd, "cmd.exe", &[]);
        assert!(!prepare(&cmd, true, Path::new("/c"), Some(tools.path()), None).integrated);
        let own = profile(ShellKind::Pwsh, "pwsh.exe", &["-File", "x.ps1"]);
        assert!(!prepare(&own, true, Path::new("/c"), Some(tools.path()), None).integrated);
        let custom = profile(ShellKind::Custom, "C:\\x\\pwsh.exe", &[]);
        assert!(prepare(&custom, true, Path::new("/c"), Some(tools.path()), None).integrated);
    }

    #[test]
    fn no_integration_without_the_tool() {
        let empty = tempfile::tempdir().unwrap();
        let p = profile(ShellKind::Pwsh, "pwsh.exe", &[]);
        assert!(!prepare(&p, true, Path::new("/c"), Some(empty.path()), None).integrated);
    }
}
