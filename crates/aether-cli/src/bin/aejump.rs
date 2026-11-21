//! `aejump` : les dossiers où l'on va souvent, façon zoxide.
//!
//! ```text
//! aejump add <dossier>        noter une visite (fait par le prompt d'Aether)
//! aejump query <mots…>        meilleur dossier pour ces mots (le shell y va avec `j`)
//! aejump pick [mots…]         choisir dans la liste (`ji`)
//! aejump list                 tous les dossiers retenus, avec leur score
//! aejump remove <dossier>     oublier un dossier
//! ```

use aether_cli::data::{tilde, JumpDb};
use aether_cli::picker::Picker;
use aether_cli::tui::{fg, Palette};
use std::io::Write;
use std::path::Path;
use std::process::ExitCode;

fn usage() -> ExitCode {
    eprintln!("usage : aejump add <dossier> | query <mots…> | pick [mots…] | list | remove <dossier>");
    ExitCode::from(2)
}

fn current_dir() -> Option<String> {
    std::env::current_dir().ok().map(|p| p.to_string_lossy().into_owned())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let Some(cmd) = args.first() else { return usage() };
    let rest = &args[1..];
    let mut db = JumpDb::open(JumpDb::default_file());
    let mut out = std::io::stdout().lock();
    match cmd.as_str() {
        "add" => {
            let Some(p) = rest.first() else { return usage() };
            db.add(p);
            if let Err(e) = db.save() {
                eprintln!("aejump : {e}");
                return ExitCode::from(1);
            }
        }
        "query" => {
            // Un chemin existant passé tel quel : on y va directement (comme `cd`).
            if rest.len() == 1 && Path::new(&rest[0]).is_dir() {
                let _ = writeln!(out, "{}", rest[0]);
                return ExitCode::SUCCESS;
            }
            let here = current_dir();
            let best = db.query(rest, here.as_deref()).into_iter().find(|v| Path::new(&v.path).is_dir());
            match best {
                Some(v) => {
                    let _ = writeln!(out, "{}", v.path);
                }
                None => {
                    eprintln!("aejump : aucun dossier connu pour « {} ». Allez-y une fois avec cd, il sera retenu.", rest.join(" "));
                    return ExitCode::from(1);
                }
            }
        }
        "pick" => {
            let here = current_dir();
            let paths: Vec<String> = db.query(&[], here.as_deref()).into_iter().filter(|v| Path::new(&v.path).is_dir()).map(|v| v.path.clone()).collect();
            if paths.is_empty() {
                eprintln!("aejump : aucun dossier retenu pour l'instant.");
                return ExitCode::from(1);
            }
            let pal = Palette::current();
            let preview = |p: &str| -> Vec<String> {
                let mut names: Vec<(bool, String)> = std::fs::read_dir(p)
                    .map(|rd| rd.flatten().map(|e| (e.path().is_dir(), e.file_name().to_string_lossy().into_owned())).collect())
                    .unwrap_or_default();
                names.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.to_lowercase().cmp(&b.1.to_lowercase())));
                names.into_iter().map(|(d, n)| if d { fg(&pal.info, &format!("▸ {n}")) } else { format!("  {n}") }).collect()
            };
            let picked = Picker::new("dossiers fréquents", paths).query(&rest.join(" ")).preview(&preview).run();
            match picked {
                Ok(Some(p)) => {
                    let _ = writeln!(out, "{p}");
                }
                Ok(None) => return ExitCode::from(1),
                Err(e) => {
                    eprintln!("aejump : {e}");
                    return ExitCode::from(1);
                }
            }
        }
        "list" => {
            let pal = Palette::current();
            for v in db.query(&[], None) {
                let _ = writeln!(out, "{}  {}", fg(&pal.muted, &format!("{:>7.1}", v.score)), tilde(&v.path));
            }
        }
        "remove" => {
            let Some(p) = rest.first() else { return usage() };
            if !db.remove(p) {
                eprintln!("aejump : « {p} » n'était pas retenu.");
                return ExitCode::from(1);
            }
            let _ = db.save();
        }
        "--version" | "-V" => {
            let _ = writeln!(out, "aejump {}", env!("CARGO_PKG_VERSION"));
        }
        _ => return usage(),
    }
    ExitCode::SUCCESS
}
