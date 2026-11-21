//! `aether-prompt` : appelé par les shells à chaque commande.
//!
//! ```text
//! aether-prompt init <pwsh|bash|zsh|fish>   script d'intégration à évaluer
//! aether-prompt prompt [options]            le prompt du thème actif
//! aether-prompt colors <shell>              couleurs de la ligne tapée
//! aether-prompt preview [thème]             aperçu sur un exemple
//! ```

use aether_cli::data::JumpDb;
use aether_config::PluginId;
use aether_prompt::{active_theme, init, load_config, render, transient, Context, Shell};
use std::io::Write;
use std::path::PathBuf;
use std::process::ExitCode;

fn usage() -> ExitCode {
    eprintln!(
        "usage : aether-prompt init <pwsh|bash|zsh|fish>\n       aether-prompt prompt [--shell S] [--status N] [--duration MS] [--width N] [--time HH:MM] [--cwd DOSSIER] [--transient] [--stamp]\n       aether-prompt colors <pwsh|zsh|fish>\n       aether-prompt preview [thème]"
    );
    ExitCode::from(2)
}

fn sibling(name: &str) -> Option<String> {
    let exe = std::env::current_exe().ok()?;
    let p = exe.parent()?.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    p.is_file().then(|| p.to_string_lossy().into_owned())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first() else { return usage() };
    let shell_arg = |i: usize| args.get(i).and_then(|s| Shell::parse(s));
    let mut out = std::io::stdout().lock();

    match cmd.as_str() {
        "--version" | "-V" => {
            let _ = writeln!(out, "aether-prompt {}", env!("CARGO_PKG_VERSION"));
        }
        "init" => {
            let Some(shell) = shell_arg(1) else { return usage() };
            let (config, _) = load_config();
            let bin = std::env::current_exe().map(|p| p.to_string_lossy().into_owned()).unwrap_or_else(|_| "aether-prompt".into());
            let fetch = if config.plugins.startup.fetch { sibling("aefetch") } else { None };
            let pl = &config.plugins;
            let theme = active_theme(&config);
            let plugins = init::PluginInit {
                jump: pl.has(PluginId::Aejump).then(|| sibling("aejump")).flatten().map(|b| (b, pl.aejump.command.clone())),
                find: pl
                    .has(PluginId::Aefind)
                    .then(|| sibling("aefind"))
                    .flatten()
                    .map(|b| (b, [pl.aefind.files.clone(), pl.aefind.history.clone(), pl.aefind.folders.clone()])),
                files: pl.has(PluginId::Aefiles).then(|| sibling("aefiles")).flatten(),
                suggest: pl
                    .has(PluginId::Aesuggest)
                    .then(|| theme.syntax.comment.clone().unwrap_or_else(|| theme.terminal.bright_black.clone())),
            };
            let _ = out.write_all(init::init(shell, &init::InitOptions { bin, fetch, plugins }).as_bytes());
        }
        "colors" => {
            let Some(shell) = shell_arg(1) else { return usage() };
            let (config, _) = load_config();
            let _ = out.write_all(init::colors(&active_theme(&config), shell).as_bytes());
        }
        "preview" => {
            let (config, _) = load_config();
            let theme = match args.get(1) {
                Some(id) => match config.themes.get(id) {
                    Some(t) => t.clone(),
                    None => {
                        eprintln!("thème inconnu : {id}");
                        return ExitCode::from(1);
                    }
                },
                None => active_theme(&config),
            };
            let _ = writeln!(out, "{}", render(&theme, &Context::sample(), Shell::Plain));
        }
        "prompt" => {
            let mut shell = Shell::Plain;
            let mut cwd: Option<PathBuf> = None;
            let mut status = 0;
            let mut duration = 0u64;
            let mut width: Option<usize> = None;
            let mut time = None;
            let mut is_transient = false;
            let mut with_stamp = false;
            let mut i = 1;
            while i < args.len() {
                let val = args.get(i + 1).cloned().unwrap_or_default();
                match args[i].as_str() {
                    "--shell" => {
                        shell = Shell::parse(&val).unwrap_or(Shell::Plain);
                        i += 1;
                    }
                    "--status" => {
                        status = val.parse().unwrap_or(1);
                        i += 1;
                    }
                    "--duration" => {
                        duration = val.parse::<f64>().map(|v| v.max(0.0) as u64).unwrap_or(0);
                        i += 1;
                    }
                    "--width" => {
                        width = val.parse().ok().filter(|w: &usize| *w > 0);
                        i += 1;
                    }
                    "--time" => {
                        time = Some(val).filter(|t| !t.is_empty());
                        i += 1;
                    }
                    "--cwd" => {
                        cwd = Some(PathBuf::from(val)).filter(|p| !p.as_os_str().is_empty());
                        i += 1;
                    }
                    "--transient" => is_transient = true,
                    "--stamp" => with_stamp = true,
                    other => {
                        eprintln!("option inconnue : {other}");
                        return usage();
                    }
                }
                i += 1;
            }
            let (config, _) = load_config();
            let theme = active_theme(&config);
            // aejump : chaque dossier où s'affiche un prompt est une visite.
            if !is_transient && config.plugins.has(PluginId::Aejump) {
                if let Some(dir) = &cwd {
                    let mut db = JumpDb::open(JumpDb::default_file());
                    db.add(&dir.to_string_lossy());
                    let _ = db.save();
                }
            }
            if with_stamp {
                let _ = writeln!(out, "{}", init::stamp(&theme));
            }
            if is_transient && theme.prompt.transient.unwrap_or(true) {
                let _ = write!(out, "{}", transient(&theme, status, shell));
            } else {
                let mut ctx = Context::from_env(cwd);
                ctx.status = status;
                ctx.duration_ms = duration;
                ctx.columns = width;
                ctx.time = time;
                ctx.shell = match shell {
                    Shell::Pwsh => "pwsh",
                    Shell::Bash => "bash",
                    Shell::Zsh => "zsh",
                    Shell::Fish => "fish",
                    Shell::Plain => "",
                }
                .into();
                let _ = write!(out, "{}", render(&theme, &ctx, shell));
            }
        }
        _ => return usage(),
    }
    ExitCode::SUCCESS
}
