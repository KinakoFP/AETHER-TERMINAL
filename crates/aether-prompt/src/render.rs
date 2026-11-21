//! Dessin des formes de ligne de commande.

use crate::ansi::{block, fg, fg_bold, PromptBuilder, Shell, Style};
use crate::context::Context;
use aether_config::{PathStyle, PromptStyle, Segment, Theme};
use unicode_width::UnicodeWidthStr;

struct Colors<'a> {
    user: &'a str,
    host: &'a str,
    path: &'a str,
    git: &'a str,
    time: &'a str,
    shell: &'a str,
    symbol: &'a str,
    /// Couleur du symbole quand tout va bien (sert d'accent fixe).
    symbol_ok: &'a str,
    conn: &'a str,
    on_seg: &'a str,
    fg: &'a str,
    error: &'a str,
}

fn colors(theme: &Theme, status: i32) -> Colors<'_> {
    let c = &theme.prompt.colors;
    fn s(o: &Option<String>) -> Option<&str> {
        o.as_deref()
    }
    let fgc = theme.terminal.foreground.as_str();
    let symbol = if status != 0 { s(&c.symbol_error) } else { s(&c.symbol) };
    Colors {
        user: s(&c.user).unwrap_or(fgc),
        host: s(&c.host).unwrap_or(fgc),
        path: s(&c.path).unwrap_or(fgc),
        git: s(&c.git).unwrap_or(fgc),
        time: s(&c.time).unwrap_or(fgc),
        shell: s(&c.shell).unwrap_or(fgc),
        symbol: symbol.unwrap_or(fgc),
        symbol_ok: s(&c.symbol).unwrap_or(fgc),
        conn: s(&c.connector).unwrap_or(fgc),
        on_seg: s(&c.segment_text).unwrap_or(&theme.terminal.background),
        fg: fgc,
        error: s(&c.symbol_error).unwrap_or(&theme.terminal.red),
    }
}

/// Le prompt complet du thème.
pub fn render(theme: &Theme, ctx: &Context, shell: Shell) -> String {
    let p = &theme.prompt;
    let style = p.style.unwrap_or(PromptStyle::Twoline);
    let sym = p.symbol.clone().unwrap_or_else(|| "❯".into());
    let segs = p.segments.clone().unwrap_or_default();
    let has = |s: Segment| segs.contains(&s);
    let path_style = p.path_style.unwrap_or(PathStyle::Short);
    let path = ctx.path(path_style);
    let c = colors(theme, ctx.status);
    let git = if has(Segment::Git) { ctx.git_branch.clone() } else { None };
    let time = if has(Segment::Time) { ctx.time.clone() } else { None };
    let dur = if has(Segment::Duration) { ctx.duration_text() } else { None };
    let failed = ctx.status != 0 && has(Segment::Status);
    let mut b = PromptBuilder::new(shell);

    // Petits blocs réutilisés en fin de première ligne.
    let tail = |b: &mut PromptBuilder| {
        if has(Segment::Shell) && !ctx.shell.is_empty() {
            b.push(" via ", fg(c.conn)).push(&ctx.shell, fg(c.shell));
        }
        if let Some(d) = &dur {
            b.push("  ", Style::default()).push(&format!("⏱ {d}"), fg(c.time));
        }
        if failed {
            b.push("  ", Style::default()).push(&format!("✗ {}", ctx.status), fg(c.error));
        }
    };

    match style {
        PromptStyle::Twoline => {
            b.push("╭─ ", fg(c.conn));
            if has(Segment::User) {
                b.push(&ctx.user, fg_bold(c.user));
                if has(Segment::Host) {
                    b.push("@", fg(c.conn)).push(&ctx.host, fg(c.host));
                }
                b.push(" in ", fg(c.conn));
            } else if has(Segment::Host) {
                b.push(&ctx.host, fg(c.host)).push(" in ", fg(c.conn));
            }
            b.push(&path, fg_bold(c.path));
            if let Some(g) = &git {
                b.push(" on ", fg(c.conn)).push(g, fg(c.git));
            }
            tail(&mut b);
            if let Some(t) = &time {
                b.right(t, fg(c.time));
            }
            b.newline().push("╰─", fg(c.conn)).push(&format!("{sym} "), fg_bold(c.symbol));
        }
        PromptStyle::Powerline => {
            let mut blocks: Vec<(String, &str)> = Vec::new();
            if has(Segment::User) {
                blocks.push((ctx.user.to_uppercase(), c.user));
            }
            if has(Segment::Host) {
                blocks.push((ctx.host.clone(), c.host));
            }
            blocks.push((path.clone(), c.path));
            if let Some(g) = &git {
                blocks.push((g.clone(), c.git));
            }
            for (i, (text, color)) in blocks.iter().enumerate() {
                // Le segment du dossier peut être sombre : texte clair dessus.
                let text_color = if *color == c.path && is_dark(color) { c.fg } else { c.on_seg };
                b.push(&format!(" {text} "), block(color, text_color, i == 0));
                match blocks.get(i + 1) {
                    Some((_, next)) => b.push("\u{e0b0}", Style { fg: Some(color), bg: Some(next), bold: false }),
                    None => b.push("\u{e0b0}", fg(color)),
                };
            }
            tail(&mut b);
            if let Some(t) = &time {
                b.right(t, fg(c.time));
            }
            b.newline().push(&format!("{sym} "), fg_bold(c.symbol));
        }
        PromptStyle::Pills => {
            let mut pills: Vec<(String, &str)> = Vec::new();
            if has(Segment::User) {
                pills.push((ctx.user.clone(), c.user));
            }
            if has(Segment::Host) {
                pills.push((ctx.host.clone(), c.host));
            }
            pills.push((path.clone(), c.path));
            if let Some(g) = &git {
                pills.push((g.clone(), c.git));
            }
            if let Some(t) = &time {
                pills.push((t.clone(), c.time));
            }
            for (i, (text, color)) in pills.iter().enumerate() {
                if i > 0 {
                    b.plain(" ");
                }
                let text_color = if is_dark(color) { c.fg } else { c.on_seg };
                b.push("\u{e0b6}", fg(color)).push(text, block(color, text_color, i == 0)).push("\u{e0b4}", fg(color));
            }
            tail(&mut b);
            b.newline().push(&format!("  {sym} "), fg_bold(c.symbol));
        }
        PromptStyle::Minimal => {
            b.push(&path, fg_bold(c.path));
            if let Some(g) = &git {
                b.push(" ", Style::default()).push(g, fg(c.git));
            }
            tail(&mut b);
            b.push(&format!(" {sym} "), fg_bold(c.symbol));
        }
        PromptStyle::Brackets => {
            b.push("[", fg(c.conn));
            if has(Segment::User) {
                b.push(&ctx.user, fg_bold(c.user));
                if has(Segment::Host) {
                    b.push("@", fg(c.fg));
                }
            }
            if has(Segment::Host) {
                b.push(&ctx.host, fg_bold(c.host));
            }
            if has(Segment::User) || has(Segment::Host) {
                b.plain(" ");
            }
            b.push(&path, fg(c.path)).push("]", fg(c.conn));
            if let Some(g) = &git {
                b.push(&format!("({g})"), fg(c.git));
            }
            tail(&mut b);
            b.push(&format!("{sym} "), fg_bold(c.symbol));
        }
        PromptStyle::Breadcrumb => {
            let parts = ctx.path_parts(path_style);
            let n = parts.len();
            for (i, part) in parts.iter().enumerate() {
                if i > 0 {
                    b.push(" / ", fg(c.conn));
                }
                if i + 1 == n {
                    b.push(part, fg_bold(c.path));
                } else {
                    b.push(part, fg(c.user));
                }
            }
            // Branche à droite si la largeur est connue, sinon à la suite.
            let right_git = git.is_some() && ctx.columns.is_some();
            if let (Some(g), false) = (&git, right_git) {
                b.push(" ", Style::default()).push(g, fg(c.git));
            }
            tail(&mut b);
            b.push(&format!("  {sym} "), fg_bold(c.symbol));
            if let (Some(g), true) = (&git, right_git) {
                b.right(g, fg(c.git));
            }
        }
        PromptStyle::Box => {
            b.push("┌─", fg(c.conn));
            let mut first = true;
            let mut cell = |b: &mut PromptBuilder, text: &str, style: Style| {
                b.push(if first { "[" } else { "─[" }, fg(c.conn)).push(text, style).push("]", fg(c.conn));
                first = false;
            };
            if let Some(t) = &time {
                cell(&mut b, t, fg(c.time));
            }
            if has(Segment::User) {
                cell(&mut b, &ctx.user, fg_bold(c.user));
            }
            if has(Segment::Host) {
                cell(&mut b, &ctx.host, fg(c.host));
            }
            cell(&mut b, &path, fg_bold(c.path));
            if let Some(g) = &git {
                cell(&mut b, g, fg(c.git));
            }
            tail(&mut b);
            b.newline().push("└──╼ ", fg(c.conn)).push(&format!("{sym} "), fg_bold(c.symbol));
        }
        PromptStyle::Badge => {
            if has(Segment::User) {
                b.push(&format!(" {} ", ctx.user.to_uppercase()), block(c.user, c.on_seg, true));
                b.push(" ▸ ", fg_bold(c.conn));
            }
            b.push(&path, fg_bold(c.path));
            if let Some(g) = &git {
                b.push(" ▸ ", fg_bold(c.conn)).push(g, fg(c.git));
            }
            tail(&mut b);
            if let Some(t) = &time {
                b.right(t, fg(c.time));
            }
            b.newline().push(&format!("{sym} "), fg_bold(c.symbol));
        }
        PromptStyle::Classic => {
            if has(Segment::User) {
                b.push(&ctx.user, fg(c.user));
                if has(Segment::Host) {
                    b.push("@", fg(c.conn)).push(&ctx.host, fg(c.host));
                }
                b.push(":", fg(c.conn));
            }
            b.push(&path, fg_bold(c.path));
            if let Some(g) = &git {
                b.push(&format!(" ({g})"), fg(c.git));
            }
            tail(&mut b);
            b.push(&format!(" {sym} "), fg_bold(c.symbol));
        }
        PromptStyle::Capsule => {
            // [░ Λ ~/dossier · main ░          ✓ ]
            let accent = c.symbol_ok;
            let on = text_on(accent, &c);
            b.push("[ ", fg(c.conn)).push("░▒", fg(accent));
            let mut inner = String::from(" Λ  ");
            if has(Segment::User) {
                inner.push_str(&ctx.user);
                inner.push_str("  ");
            }
            inner.push_str(&path);
            if let Some(g) = &git {
                inner.push_str(" · ");
                inner.push_str(g);
            }
            inner.push(' ');
            b.push(&inner, block(accent, on, true)).push("▒░", fg(accent));
            tail(&mut b);
            let status = if ctx.status == 0 { " ✓ ".to_string() } else { format!(" ✗ {} ", ctx.status) };
            let status_color = if ctx.status == 0 { c.git } else { c.error };
            match &time {
                Some(t) => b.right(&format!("{t} ]"), fg(c.conn)),
                None => b.right(&format!("{status}]"), fg(status_color)),
            };
            b.newline().push(&format!("  {sym} "), fg_bold(c.symbol));
        }
        PromptStyle::Slant => {
            // Segments séparés par ◤ : le bord de chaque bloc est coupé en biais.
            let mut blocks: Vec<(String, &str)> = Vec::new();
            if has(Segment::User) {
                blocks.push((ctx.user.clone(), c.user));
            }
            if has(Segment::Host) {
                blocks.push((ctx.host.clone(), c.host));
            }
            blocks.push((path.clone(), c.path));
            if let Some(g) = &git {
                blocks.push((g.clone(), c.git));
            }
            if let Some(t) = &time {
                blocks.push((t.clone(), c.time));
            }
            for (i, (text, color)) in blocks.iter().enumerate() {
                b.push(&format!(" {text} "), block(color, text_on(color, &c), i == 0));
                match blocks.get(i + 1) {
                    Some((_, next)) => b.push("◤", Style { fg: Some(color), bg: Some(next), bold: false }),
                    None => b.push("◤", fg(color)),
                };
            }
            tail(&mut b);
            b.push(&format!(" {sym} "), fg_bold(c.symbol));
        }
        PromptStyle::Hairline => {
            // ~/dossier  main ─────────────────── ✓ 0.4s 14:32
            b.push(&path, fg_bold(c.path));
            if let Some(g) = &git {
                b.push("  ", Style::default()).push(g, fg(c.git));
            }
            if has(Segment::Shell) && !ctx.shell.is_empty() {
                b.push("  ", Style::default()).push(&ctx.shell, fg(c.shell));
            }
            let mut right = String::new();
            right.push_str(if ctx.status == 0 { "✓" } else { "✗" });
            if ctx.status != 0 {
                right.push_str(&format!(" {}", ctx.status));
            }
            if let Some(d) = &dur {
                right.push_str(&format!(" {d}"));
            }
            if let Some(t) = &time {
                right.push_str(&format!(" {t}"));
            }
            let right_w = UnicodeWidthStr::width(right.as_str());
            match ctx.columns {
                Some(cols) if cols > b.current_width() + right_w + 4 => {
                    let n = cols - b.current_width() - right_w - 3;
                    b.push(&format!(" {} ", "─".repeat(n)), fg(c.conn));
                    b.push(&right, fg(if ctx.status == 0 { c.git } else { c.error }));
                }
                _ => {
                    b.push(&format!("  {right}"), fg(if ctx.status == 0 { c.git } else { c.error }));
                }
            }
            b.newline().push(&format!("{sym} "), fg_bold(c.symbol));
        }
        PromptStyle::Ghost => {
            // ❯ …………………………………… ~/dossier · main · 14:32
            let mut right = path.clone();
            if let Some(g) = &git {
                right.push_str(" · ");
                right.push_str(g);
            }
            if failed {
                right.push_str(&format!(" · ✗ {}", ctx.status));
            }
            if let Some(t) = &time {
                right.push_str(" · ");
                right.push_str(t);
            }
            if ctx.columns.is_some() {
                b.right(&right, fg(c.conn));
            } else {
                b.push(&format!("{right} "), fg(c.conn));
            }
            b.push(&format!("{sym} "), fg_bold(c.symbol));
        }
        PromptStyle::Rail => {
            // ┃ ~/dossier on main via pwsh
            // ┃ ❯
            b.push("┃ ", fg(c.symbol_ok));
            if has(Segment::User) {
                b.push(&ctx.user, fg(c.user)).push(" in ", fg(c.conn));
            }
            b.push(&path, fg_bold(c.path));
            if let Some(g) = &git {
                b.push(" on ", fg(c.conn)).push(g, fg(c.git));
            }
            tail(&mut b);
            if let Some(t) = &time {
                b.right(t, fg(c.time));
            }
            b.newline().push("┃ ", fg(c.symbol_ok)).push(&format!("{sym} "), fg_bold(c.symbol));
        }
        PromptStyle::Tags => {
            // ▌~/dossier▐ ▌main▐ ▌✓ 0▐ → 
            let status = if ctx.status == 0 { "✓ 0".to_string() } else { format!("✗ {}", ctx.status) };
            let status_color = if ctx.status == 0 { c.git } else { c.error };
            let mut tags: Vec<(String, &str)> = Vec::new();
            if has(Segment::User) {
                tags.push((ctx.user.clone(), c.user));
            }
            tags.push((path.clone(), c.path));
            if let Some(g) = &git {
                tags.push((g.clone(), c.git));
            }
            if let Some(t) = &time {
                tags.push((t.clone(), c.time));
            }
            for (text, color) in &tags {
                b.push(&format!(" {text} "), block(color, text_on(color, &c), false)).plain(" ");
            }
            b.push(&format!(" {status} "), Style { fg: Some(status_color), bg: None, bold: true });
            if let Some(d) = &dur {
                b.push(&format!("⏱ {d} "), fg(c.time));
            }
            b.push(&format!("{sym} "), fg_bold(c.symbol));
        }
    }
    b.finish(ctx.columns)
}

/// Prompt réduit affiché à la place des lignes déjà validées.
pub fn transient(theme: &Theme, status: i32, shell: Shell) -> String {
    let c = colors(theme, status);
    let sym = theme.prompt.symbol.clone().unwrap_or_else(|| "❯".into());
    let mut b = PromptBuilder::new(shell);
    b.push(&format!("{sym} "), fg_bold(c.symbol));
    b.finish(None)
}

/// Texte lisible posé sur un bloc de cette couleur.
fn text_on<'a>(color: &str, c: &Colors<'a>) -> &'a str {
    if is_dark(color) {
        c.fg
    } else {
        c.on_seg
    }
}

/// Luminance approximative : sert à choisir un texte lisible sur un segment.
fn is_dark(hex: &str) -> bool {
    match crate::ansi::rgb(hex) {
        Some((r, g, b)) => (0.299 * r as f32 + 0.587 * g as f32 + 0.114 * b as f32) < 110.0,
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ansi::strip_ansi;
    use aether_config::defaults::BUILTIN_THEMES;

    fn theme(id: &str) -> Theme {
        let text = BUILTIN_THEMES.iter().find(|(p, _)| p.ends_with(&format!("/{id}.toml"))).unwrap().1;
        let mut t: Theme = toml::from_str(text).unwrap();
        t.fill_defaults();
        t
    }

    fn plain(id: &str, ctx: &Context) -> String {
        strip_ansi(&render(&theme(id), ctx, Shell::Plain))
    }

    #[test]
    fn every_builtin_theme_renders() {
        let ctx = Context::sample();
        for (path, text) in BUILTIN_THEMES {
            let mut t: Theme = toml::from_str(text).unwrap();
            t.fill_defaults();
            let out = strip_ansi(&render(&t, &ctx, Shell::Plain));
            assert!(out.contains("projterm"), "{path} : {out:?}");
            assert!(out.ends_with(' '), "{path} : le curseur doit suivre un espace");
        }
    }

    #[test]
    fn shapes_match_the_design() {
        let ctx = Context::sample();
        assert_eq!(plain("aether", &ctx), "╭─ kinako in ~/dev/projterm on main\n╰─❯ ");
        assert_eq!(plain("minimal", &ctx), "projterm ❯ ");
        assert_eq!(plain("arch-classic", &ctx), "[kinako@kin projterm]$ ");
        assert_eq!(plain("vampire-box", &ctx), "┌─[14:32]─[kinako]─[~/dev/projterm]─[main]\n└──╼ $ ");
        assert_eq!(plain("phosphor", &ctx), "kinako:~/dev/projterm λ ");
        assert_eq!(plain("neon-city", &ctx).lines().next().unwrap().trim_end(), " KINAKO  ▸ ~/dev/projterm ▸ main");
        let nordic = plain("nordic", &ctx);
        assert!(nordic.starts_with("main~ / dev / projterm  › "), "{nordic:?}");
        let mut narrow = ctx.clone();
        narrow.columns = None;
        assert_eq!(plain("nordic", &narrow), "~ / dev / projterm main  › ");
        assert!(plain("paper", &ctx).starts_with("projterm main → "));
    }

    #[test]
    fn failure_changes_symbol_color_and_shows_status() {
        let mut ctx = Context::sample();
        let t = theme("aether");
        let ok = render(&t, &ctx, Shell::Plain);
        ctx.status = 127;
        let ko = render(&t, &ctx, Shell::Plain);
        assert_ne!(ok, ko);
        let mut t2 = t.clone();
        t2.prompt.segments = Some(vec![Segment::Path, Segment::Status]);
        assert!(strip_ansi(&render(&t2, &ctx, Shell::Plain)).contains("✗ 127"));
    }

    #[test]
    fn time_is_right_aligned_when_width_known() {
        let ctx = Context::sample();
        let out = render(&theme("nebula"), &ctx, Shell::Plain);
        assert!(out.contains("\x1b7\x1b["), "{out:?}");
        assert!(strip_ansi(&out).contains("14:32"));
    }

    #[test]
    fn every_style_renders_path_and_ends_with_space() {
        let mut ctx = Context::sample();
        for style in PromptStyle::ALL {
            let mut t = theme("aether");
            t.prompt.style = Some(style);
            t.prompt.segments = Some(vec![Segment::User, Segment::Path, Segment::Git, Segment::Time, Segment::Status]);
            for status in [0, 2] {
                ctx.status = status;
                for cols in [Some(80), None] {
                    ctx.columns = cols;
                    let out = strip_ansi(&render(&t, &ctx, Shell::Plain));
                    assert!(out.contains("projterm"), "{style:?} : {out:?}");
                    assert!(out.ends_with(' '), "{style:?} : {out:?}");
                }
            }
        }
    }

    #[test]
    fn new_shapes() {
        let ctx = Context::sample();
        let mut t = theme("aether");
        let mut shape = |s: PromptStyle| {
            t.prompt.style = Some(s);
            strip_ansi(&render(&t, &ctx, Shell::Plain))
        };
        assert_eq!(shape(PromptStyle::Capsule).lines().last(), Some("  ❯ "));
        assert!(shape(PromptStyle::Capsule).contains("[ ░▒ Λ  kinako  ~/dev/projterm · main ▒░"));
        assert_eq!(shape(PromptStyle::Slant), " kinako ◤ ~/dev/projterm ◤ main ◤ ❯ ");
        let hair = shape(PromptStyle::Hairline);
        assert!(hair.starts_with("~/dev/projterm  main ─"), "{hair:?}");
        assert_eq!(hair.lines().next().unwrap().chars().count(), 63, "{hair:?}");
        assert_eq!(shape(PromptStyle::Rail), "┃ kinako in ~/dev/projterm on main\n┃ ❯ ");
        assert_eq!(shape(PromptStyle::Tags), " kinako   ~/dev/projterm   main   ✓ 0 ❯ ");
        assert!(shape(PromptStyle::Ghost).ends_with("~/dev/projterm · main❯ "));
    }

    #[test]
    fn transient_is_just_the_symbol() {
        assert_eq!(strip_ansi(&transient(&theme("phosphor"), 0, Shell::Plain)), "λ ");
    }
}
