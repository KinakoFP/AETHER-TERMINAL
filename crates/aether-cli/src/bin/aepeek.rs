//! `aepeek` : afficher un fichier avec couleurs, numéros de ligne et marques
//! des lignes modifiées depuis le dernier commit (façon bat).
//!
//! ```text
//! aepeek <fichier> [--plain]     --plain : sans numéros ni marques
//! ```

use aether_cli::tui::{fg, Palette};
use std::collections::HashMap;
use std::io::{IsTerminal, Write};
use std::path::Path;
use std::process::{Command, ExitCode};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Mark {
    Added,
    Modified,
    Removed,
}

/// Lignes modifiées d'après `git diff -U0` (numéros dans la version actuelle).
fn git_marks(path: &Path) -> HashMap<usize, Mark> {
    let dir = path.parent().filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let out = Command::new("git").arg("-C").arg(dir).args(["diff", "-U0", "--no-color", "--"]).arg(path.file_name().unwrap_or_default()).output();
    match out {
        Ok(o) if o.status.success() => parse_hunks(&String::from_utf8_lossy(&o.stdout)),
        _ => HashMap::new(),
    }
}

fn parse_hunks(diff: &str) -> HashMap<usize, Mark> {
    let mut marks = HashMap::new();
    for line in diff.lines() {
        let Some(rest) = line.strip_prefix("@@ -") else { continue };
        let mut parts = rest.split(' ');
        let (Some(old), Some(new)) = (parts.next(), parts.next()) else { continue };
        let count = |s: &str| -> (usize, usize) {
            let s = s.trim_start_matches(['-', '+']);
            match s.split_once(',') {
                Some((a, b)) => (a.parse().unwrap_or(0), b.parse().unwrap_or(0)),
                None => (s.parse().unwrap_or(0), 1),
            }
        };
        let (_, old_n) = count(old);
        let (start, new_n) = count(new);
        if new_n == 0 {
            marks.insert(start.max(1), Mark::Removed);
        } else {
            let kind = if old_n == 0 { Mark::Added } else { Mark::Modified };
            for l in start..start + new_n {
                marks.insert(l, kind);
            }
        }
    }
    marks
}

struct Lang {
    comment: &'static [&'static str],
    keywords: &'static [&'static str],
}

fn lang_for(path: &Path) -> Lang {
    const C_LIKE: &[&str] = &[
        "fn", "let", "mut", "const", "if", "else", "for", "while", "loop", "return", "match", "pub", "use", "mod", "struct", "enum", "impl",
        "trait", "import", "export", "from", "class", "function", "interface", "type", "new", "this", "self", "async", "await", "true",
        "false", "null", "undefined", "void", "static", "public", "private", "package", "func", "var", "in", "of", "break", "continue",
    ];
    const HASH: &[&str] = &[
        "def", "class", "import", "from", "return", "if", "elif", "else", "for", "while", "in", "and", "or", "not", "True", "False", "None",
        "function", "param", "foreach", "then", "fi", "do", "done", "esac", "case", "true", "false", "with", "as", "lambda", "yield",
    ];
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    match ext.as_str() {
        "rs" | "ts" | "tsx" | "js" | "jsx" | "mjs" | "c" | "h" | "cpp" | "hpp" | "cs" | "java" | "go" | "kt" | "swift" | "css" | "scss" | "json" => {
            Lang { comment: &["//"], keywords: C_LIKE }
        }
        "py" | "sh" | "bash" | "zsh" | "fish" | "ps1" | "psm1" | "toml" | "yaml" | "yml" | "rb" | "conf" | "ini" | "env" => Lang { comment: &["#"], keywords: HASH },
        "sql" | "lua" | "hs" => Lang { comment: &["--"], keywords: &[] },
        _ => Lang { comment: &[], keywords: &[] },
    }
}

/// Colore une ligne : commentaires, chaînes, nombres, mots-clés, sections TOML.
fn highlight(line: &str, lang: &Lang, pal: &Palette) -> String {
    let trimmed = line.trim_start();
    if trimmed.starts_with('[') && trimmed.ends_with(']') && lang.comment == ["#"] {
        return fg(&pal.accent, line);
    }
    let chars: Vec<char> = line.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let rest: String = chars[i..].iter().collect();
        if lang.comment.iter().any(|c| rest.starts_with(c)) {
            out.push_str(&fg(&pal.muted, &rest));
            break;
        }
        let c = chars[i];
        if c == '"' || c == '\'' || c == '`' {
            let mut j = i + 1;
            while j < chars.len() && chars[j] != c {
                if chars[j] == '\\' {
                    j += 1;
                }
                j += 1;
            }
            let end = (j + 1).min(chars.len());
            out.push_str(&fg(&pal.ok, &chars[i..end].iter().collect::<String>()));
            i = end;
            continue;
        }
        if c.is_ascii_digit() && (i == 0 || !(chars[i - 1].is_alphanumeric() || chars[i - 1] == '_')) {
            let mut j = i;
            while j < chars.len() && (chars[j].is_ascii_alphanumeric() || chars[j] == '.' || chars[j] == '_') {
                j += 1;
            }
            out.push_str(&fg(&pal.warn, &chars[i..j].iter().collect::<String>()));
            i = j;
            continue;
        }
        if c.is_alphabetic() || c == '_' {
            let mut j = i;
            while j < chars.len() && (chars[j].is_alphanumeric() || chars[j] == '_') {
                j += 1;
            }
            let word: String = chars[i..j].iter().collect();
            if lang.keywords.contains(&word.as_str()) {
                out.push_str(&fg(&pal.accent, &word));
            } else {
                out.push_str(&word);
            }
            i = j;
            continue;
        }
        out.push(c);
        i += 1;
    }
    out
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let plain = args.iter().any(|a| a == "--plain" || a == "-p");
    let files: Vec<&String> = args.iter().filter(|a| !a.starts_with('-')).collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("aepeek {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    if files.is_empty() {
        eprintln!("usage : aepeek <fichier> [--plain]");
        return ExitCode::from(2);
    }
    let pal = Palette::current();
    let color = std::io::stdout().is_terminal();
    let mut out = std::io::stdout().lock();
    let mut code = ExitCode::SUCCESS;
    for (n, f) in files.iter().enumerate() {
        let path = Path::new(f.as_str());
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("aepeek : {f} : {e}");
                code = ExitCode::from(1);
                continue;
            }
        };
        if bytes.iter().take(8192).any(|&b| b == 0) {
            eprintln!("aepeek : {f} est un fichier binaire ({} octets).", bytes.len());
            continue;
        }
        let text = String::from_utf8_lossy(&bytes);
        if files.len() > 1 {
            if n > 0 {
                let _ = writeln!(out);
            }
            let _ = writeln!(out, "{}", if color { fg(&pal.accent, f) } else { f.to_string() });
        }
        let lang = lang_for(path);
        let marks = if plain { HashMap::new() } else { git_marks(path) };
        let width = text.lines().count().to_string().len().max(3);
        for (i, line) in text.lines().enumerate() {
            let line = line.replace('\t', "    ");
            let body = if color { highlight(&line, &lang, &pal) } else { line.clone() };
            if plain {
                let _ = writeln!(out, "{body}");
                continue;
            }
            let (sym, c) = match marks.get(&(i + 1)) {
                Some(Mark::Added) => ("+", &pal.ok),
                Some(Mark::Modified) => ("~", &pal.warn),
                Some(Mark::Removed) => ("_", &pal.bad),
                None => (" ", &pal.muted),
            };
            let num = format!("{:>width$}", i + 1);
            let gutter = if color { format!("{}{} {}", fg(c, sym), fg(&pal.muted, &num), fg(&pal.muted, "│")) } else { format!("{sym}{num} │") };
            let _ = writeln!(out, "{gutter} {body}");
        }
    }
    code
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hunks_mark_added_modified_removed() {
        let d = "@@ -0,0 +1,2 @@\n+a\n+b\n@@ -5 +7 @@\n-x\n+y\n@@ -10,2 +11,0 @@\n";
        let m = parse_hunks(d);
        assert_eq!(m.get(&1), Some(&Mark::Added));
        assert_eq!(m.get(&2), Some(&Mark::Added));
        assert_eq!(m.get(&7), Some(&Mark::Modified));
        assert_eq!(m.get(&11), Some(&Mark::Removed));
    }

    #[test]
    fn highlights_without_losing_text() {
        let pal = Palette::from_theme(&aether_cli::active_theme(&aether_config::builtin()));
        let lang = lang_for(Path::new("a.rs"));
        let line = r#"let x = "a\"b" + 42; // fin"#;
        assert_eq!(aether_cli::strip_ansi(&highlight(line, &lang, &pal)), line);
    }
}
