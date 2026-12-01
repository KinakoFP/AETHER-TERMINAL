//! `aenote` : notes et tâches par projet.
//!
//! Le projet est la racine git du dossier courant (sinon le dossier lui-même).
//! Les notes sont rangées dans le dossier d'Aether, jamais dans le projet.
//! Avec le plugin activé, elles sont rappelées en entrant dans le projet.
//!
//! ```text
//! aenote                  les notes du projet
//! aenote add <texte…>     ajouter (aussi : aenote a …)
//! aenote done <n>         cocher          aenote undo <n>   décocher
//! aenote rm <n>           supprimer       aenote clear      retirer les notes cochées
//! aenote edit             ouvrir le fichier dans l'éditeur ($VISUAL, $EDITOR, sinon notepad / nano)
//! aenote all              tous les projets qui ont des notes
//! -g                      les notes globales au lieu de celles du projet (ex. aenote -g add …)
//! ```

use aether_cli::data::{tilde, Note, NoteBook};
use aether_cli::tui::{bold, fg, Palette};
use std::io::Write;
use std::process::ExitCode;

fn usage() -> ExitCode {
    eprintln!("usage : aenote [-g] [add <texte…> | done <n> | undo <n> | rm <n> | clear | edit | all]");
    ExitCode::from(2)
}

fn print(book: &NoteBook, out: &mut impl Write) -> std::io::Result<()> {
    let pal = Palette::current();
    let name = if book.project == "global" { "notes globales".to_string() } else { tilde(&book.project) };
    writeln!(out, "{}  {}", bold(&pal.accent, "aenote"), fg(&pal.muted, &name))?;
    if book.notes.is_empty() {
        writeln!(out, "  Aucune note. {}", fg(&pal.muted, "aenote add « texte » pour en ajouter une."))?;
        return Ok(());
    }
    for (i, n) in book.notes.iter().enumerate() {
        let num = fg(&pal.muted, &format!("{:>3}", i + 1));
        if n.done {
            writeln!(out, "{num}  {} {}", fg(&pal.ok, "✓"), fg(&pal.muted, &n.text))?;
        } else {
            writeln!(out, "{num}  {} {}", fg(&pal.accent, "○"), n.text)?;
        }
    }
    let open = book.open_count();
    writeln!(out, "  {}", fg(&pal.muted, &format!("{open} à faire · aenote done <n> pour cocher")))?;
    Ok(())
}

fn index(book: &NoteBook, arg: Option<&String>) -> Option<usize> {
    let n: usize = arg?.parse().ok()?;
    (1..=book.notes.len()).contains(&n).then_some(n - 1)
}

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let global = if let Some(i) = args.iter().position(|a| a == "-g" || a == "--global") {
        args.remove(i);
        true
    } else {
        false
    };
    let dir = NoteBook::dir();
    let cwd = std::env::current_dir().ok();
    let mut book = NoteBook::for_project(&dir, if global { None } else { cwd.as_deref() });
    let mut out = std::io::stdout().lock();
    let cmd = args.first().map(String::as_str).unwrap_or("");
    let save = |b: &NoteBook| -> ExitCode {
        match b.save() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("aenote : {e}");
                ExitCode::from(1)
            }
        }
    };
    match cmd {
        "" | "list" | "ls" => {
            let _ = print(&book, &mut out);
        }
        "add" | "a" => {
            let text = args[1..].join(" ").trim().to_string();
            if text.is_empty() {
                return usage();
            }
            book.notes.push(Note { done: false, text });
            let code = save(&book);
            let _ = print(&book, &mut out);
            return code;
        }
        "done" | "undo" | "rm" => {
            let Some(i) = index(&book, args.get(1)) else {
                eprintln!("aenote : numéro de note attendu (1 à {})", book.notes.len());
                return ExitCode::from(2);
            };
            match cmd {
                "done" => book.notes[i].done = true,
                "undo" => book.notes[i].done = false,
                _ => {
                    book.notes.remove(i);
                }
            }
            let code = save(&book);
            let _ = print(&book, &mut out);
            return code;
        }
        "clear" => {
            book.notes.retain(|n| !n.done);
            let code = save(&book);
            let _ = print(&book, &mut out);
            return code;
        }
        "edit" => {
            if book.notes.is_empty() {
                book.notes.push(Note { done: false, text: "première note".into() });
                let _ = book.save();
            }
            let editor = std::env::var("VISUAL")
                .or_else(|_| std::env::var("EDITOR"))
                .unwrap_or_else(|_| if cfg!(windows) { "notepad".into() } else { "nano".into() });
            let mut parts = editor.split_whitespace();
            let prog = parts.next().unwrap_or("nano");
            let status = std::process::Command::new(prog).args(parts).arg(&book.file).status();
            if let Err(e) = status {
                eprintln!("aenote : impossible de lancer {prog} : {e}");
                return ExitCode::from(1);
            }
        }
        "all" => {
            let pal = Palette::current();
            let books = NoteBook::all(&dir);
            if books.is_empty() {
                let _ = writeln!(out, "Aucune note pour l'instant.");
            }
            for b in books {
                let name = if b.project == "global" { "notes globales".into() } else { tilde(&b.project) };
                let _ = writeln!(out, "{:>3} à faire  {}", b.open_count(), fg(&pal.accent, &name));
            }
        }
        _ => return usage(),
    }
    ExitCode::SUCCESS
}
