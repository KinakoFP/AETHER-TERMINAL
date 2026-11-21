//! `aefind` : recherche floue façon fzf, branchée sur les raccourcis du shell.
//!
//! ```text
//! aefind files   [--query Q]                       un fichier sous le dossier courant
//! aefind dirs    [--query Q]                       un dossier sous le dossier courant
//! aefind history [--shell S] [--stdin [--reverse]] [--query Q] une commande de l'historique
//!                (--reverse : l'entrée standard va de la plus ancienne à la plus récente)
//! ```
//!
//! Le choix est écrit sur la sortie standard ; rien si l'on annule (code 1).

use aether_cli::data::{head, history_file, parse_history, walk};
use aether_cli::picker::Picker;
use aether_cli::tui::{fg, Palette};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn usage() -> ExitCode {
    eprintln!("usage : aefind files|dirs [--query Q]\n       aefind history [--shell pwsh|bash|zsh|fish] [--stdin [--reverse]] [--query Q]");
    ExitCode::from(2)
}

const LIMIT: usize = 50_000;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(mode) = args.first().cloned() else { return usage() };
    let mut query = String::new();
    let mut shell = String::from(if cfg!(windows) { "pwsh" } else { "bash" });
    let mut from_stdin = false;
    let mut reverse = false;
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--query" => {
                query = args.get(i + 1).cloned().unwrap_or_default();
                i += 1;
            }
            "--shell" => {
                shell = args.get(i + 1).cloned().unwrap_or_default();
                i += 1;
            }
            "--stdin" => from_stdin = true,
            "--reverse" => reverse = true,
            other => {
                eprintln!("option inconnue : {other}");
                return usage();
            }
        }
        i += 1;
    }

    let root: PathBuf = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let pal = Palette::current();
    let result = match mode.as_str() {
        "files" | "dirs" => {
            let dirs = mode == "dirs";
            let items = walk(&root, dirs, LIMIT);
            if items.is_empty() {
                eprintln!("aefind : rien à proposer ici.");
                return ExitCode::from(1);
            }
            let base = root.clone();
            let pal2 = pal.clone();
            let preview = move |rel: &str| -> Vec<String> {
                let p = base.join(rel);
                if p.is_dir() {
                    let mut names: Vec<String> = std::fs::read_dir(&p)
                        .map(|rd| rd.flatten().map(|e| e.file_name().to_string_lossy().into_owned()).filter(|n| !n.starts_with('.')).collect())
                        .unwrap_or_default();
                    names.sort_by_key(|n| n.to_lowercase());
                    names
                } else {
                    head(&p, 200).unwrap_or_else(|| vec![fg(&pal2.muted, "(fichier binaire)")])
                }
            };
            let title = if dirs { "dossiers" } else { "fichiers" };
            Picker::new(title, items).query(&query).preview(&preview).run().map(|r| r.map(|rel| relative_or_abs(&root, &rel)))
        }
        "history" => {
            let text = if from_stdin {
                let mut s = String::new();
                let _ = std::io::stdin().read_to_string(&mut s);
                s
            } else {
                history_file(&shell).and_then(|f| std::fs::read_to_string(f).ok()).unwrap_or_default()
            };
            // Sur l'entrée standard, les commandes arrivent déjà de la plus récente à la plus ancienne.
            let items = if from_stdin {
                let mut seen = std::collections::HashSet::new();
                let lines: Vec<&str> = if reverse { text.lines().rev().collect() } else { text.lines().collect() };
                lines.into_iter().map(|l| l.trim().to_string()).filter(|l| !l.is_empty() && seen.insert(l.clone())).collect()
            } else {
                parse_history(&text, &shell)
            };
            if items.is_empty() {
                eprintln!("aefind : historique vide.");
                return ExitCode::from(1);
            }
            Picker::new("historique", items).query(&query).run()
        }
        _ => return usage(),
    };

    match result {
        Ok(Some(choice)) => {
            let _ = write!(std::io::stdout(), "{choice}");
            ExitCode::SUCCESS
        }
        Ok(None) => ExitCode::from(1),
        Err(e) => {
            eprintln!("aefind : {e}");
            ExitCode::from(1)
        }
    }
}

/// Chemin relatif au dossier courant (ce que l'on tape d'habitude).
fn relative_or_abs(root: &Path, rel: &str) -> String {
    let p = Path::new(rel);
    if p.is_absolute() {
        return rel.to_string();
    }
    if root.join(p).exists() {
        rel.to_string()
    } else {
        root.join(p).to_string_lossy().into_owned()
    }
}
