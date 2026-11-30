//! `aehelp` : l'aide d'Aether, hors ligne.
//!
//! ```text
//! aehelp               tout ce qu'Aether ajoute, par thème, une phrase chacun
//! aehelp <commande>    fiche d'une commande Aether (à quoi elle sert, exemples, touches)
//!                      ou exemples pour une commande courante (git, tar, ssh…)
//! aehelp raccourcis    tous les raccourcis de la fenêtre, lus dans ta configuration
//! aehelp <mot>         commandes qui parlent de ce mot (« aehelp dossier »)
//! aehelp --list        tous les noms connus
//! ```

use aether_cli::help::{self, Entry, Group, Needs, ENTRIES, PAGES, SHORTCUT_GROUPS, SHORTCUT_WORDS};
use aether_cli::tui::{bold, fg, Palette};
use aether_cli::visible_width;
use aether_config::{Config, PluginId};
use std::io::Write;
use std::process::ExitCode;

/// Réglages de l'utilisateur utiles à l'aide.
struct Ctx {
    pal: Palette,
    config: Config,
    j: String,
    files: String,
    history: String,
    folders: String,
}

impl Ctx {
    fn load() -> Self {
        let (config, _) = aether_cli::load_config();
        let pal = Palette::from_theme(&aether_cli::active_theme(&config));
        let p = &config.plugins;
        let key = |k: &str| if k.is_empty() { "(désactivé)".to_string() } else { help::pretty_chord(k) };
        Ctx {
            j: p.aejump.command.clone(),
            files: key(&p.aefind.files),
            history: key(&p.aefind.history),
            folders: key(&p.aefind.folders),
            pal,
            config,
        }
    }

    fn fill(&self, s: &str) -> String {
        help::fill(s, &self.j, &self.files, &self.history, &self.folders)
    }

    fn enabled(&self, needs: Needs) -> bool {
        let p = &self.config.plugins;
        match needs {
            Needs::Always => true,
            Needs::Jump => p.has(PluginId::Aejump),
            Needs::Find => p.has(PluginId::Aefind),
            Needs::Suggest => p.has(PluginId::Aesuggest),
            Needs::Files => p.has(PluginId::Aefiles),
            Needs::Hist => p.has(PluginId::Aehist),
            Needs::Note => p.has(PluginId::Aenote),
        }
    }

    /// Raccourci configuré pour une action de la fenêtre.
    fn chord(&self, action: &str) -> Option<String> {
        self.config.keybindings.iter().find(|b| b.action == action).map(|b| help::pretty_chord(&b.keys))
    }
}

fn pad(s: &str, w: usize) -> String {
    let n = visible_width(s);
    if n >= w {
        format!("{s} ")
    } else {
        format!("{s}{}", " ".repeat(w - n))
    }
}

/// Coupe un paragraphe en lignes de `width` colonnes au plus.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        if !line.is_empty() && visible_width(&line) + 1 + visible_width(word) > width {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

fn width() -> usize {
    crossterm::terminal::size().map(|(c, _)| c as usize).unwrap_or(100).clamp(60, 110)
}

fn overview(c: &Ctx, out: &mut impl Write) {
    let p = &c.pal;
    let w = width();
    let _ = writeln!(out, "\n  {}  {}", bold(&p.accent, "AETHER · aide"), fg(&p.muted, "tout ce qu'Aether ajoute à ton terminal"));
    let _ = writeln!(out, "  {}", fg(&p.muted, "« aehelp <nom> » pour la fiche détaillée : aehelp aegit, aehelp j, aehelp raccourcis…"));
    let col = 20;
    for g in Group::ALL {
        let _ = writeln!(out, "\n  {}", bold(&p.info, g.title()));
        for e in ENTRIES.iter().filter(|e| e.group == g) {
            let mut label = c.fill(e.label);
            if e.names[0] == "studio" {
                label = c.chord("studio.open").unwrap_or(label);
            }
            if e.names[0] == "apparence" {
                label = c.chord("appearance.menu").unwrap_or(label);
            }
            let off = !c.enabled(e.needs);
            let text = if off { format!("{} (désactivé dans plugins.toml)", c.fill(e.short)) } else { c.fill(e.short) };
            let lines = wrap(&text, w.saturating_sub(col + 4).max(30));
            for (i, l) in lines.iter().enumerate() {
                let left = if i == 0 { bold(if off { &p.muted } else { &p.accent }, &label) } else { String::new() };
                let _ = writeln!(out, "    {}{}", pad(&left, col), fg(if off { &p.muted } else { &p.text }, l));
            }
        }
    }
    // Principaux raccourcis de la fenêtre, lus dans la configuration.
    let _ = writeln!(out, "\n  {}  {}", bold(&p.info, "DANS LA FENÊTRE"), fg(&p.muted, "(aehelp raccourcis pour la liste complète)"));
    let main = [
        ("tab.new", "nouvel onglet"),
        ("pane.split.vertical", "nouvelle fenêtre à droite"),
        ("pane.split.horizontal", "nouvelle fenêtre en dessous"),
        ("pane.close", "fermer la fenêtre"),
        ("pane.float.toggle", "détacher toutes les fenêtres pour les placer librement / les regrouper"),
        ("pane.moveto.1", "mettre la fenêtre active en position 1 (Alt+Shift+2…9 : autres positions)"),
        ("pane.zoom", "agrandir la fenêtre (et revenir)"),
        ("pane.switcher", "aller à une fenêtre par son nom"),
        ("window.toggle-maximize", "agrandir / réduire la fenêtre d'Aether"),
        ("palette.toggle", "toutes les commandes"),
        ("search.toggle", "chercher dans la sortie"),
    ];
    for (action, what) in main {
        if let Some(k) = c.chord(action) {
            let _ = writeln!(out, "    {}{}", pad(&bold(&p.accent, &k), col), fg(&p.text, what));
        }
    }
    let mut names: Vec<&str> = PAGES.iter().map(|p| p.names[0]).collect();
    names.sort();
    let _ = writeln!(out, "\n  {}", bold(&p.info, "EXEMPLES POUR D'AUTRES COMMANDES"));
    for l in wrap(&format!("aehelp {}", names.join(" · ")), w.saturating_sub(6)) {
        let _ = writeln!(out, "    {}", fg(&p.text, &l));
    }
    let _ = writeln!(out);
}

fn entry_page(c: &Ctx, e: &Entry, out: &mut impl Write) {
    let p = &c.pal;
    let w = width();
    let mut label = c.fill(e.label);
    if e.names[0] == "studio" {
        label = c.chord("studio.open").unwrap_or(label);
    }
    let _ = writeln!(out, "\n  {}  {}", bold(&p.accent, &label), fg(&p.muted, e.kind));
    if !c.enabled(e.needs) {
        let _ = writeln!(out, "  {}", fg(&p.warn, "Désactivé : ajoute-le à « enabled » dans plugins.toml, puis ouvre un nouvel onglet."));
    }
    let _ = writeln!(out, "\n  {}", bold(&p.info, "À QUOI ÇA SERT"));
    for l in wrap(&c.fill(e.what), w.saturating_sub(6)) {
        let _ = writeln!(out, "    {}", fg(&p.text, &l));
    }
    let _ = writeln!(out, "\n  {}", bold(&p.info, "COMMENT"));
    for (what, cmd) in e.usage {
        let _ = writeln!(out, "    {}", fg(&p.muted, &format!("{} :", c.fill(what))));
        let _ = writeln!(out, "      {}", bold(&p.text, &c.fill(cmd)));
    }
    if !e.keys.is_empty() {
        let _ = writeln!(out, "\n  {}", bold(&p.info, "TOUCHES"));
        let kw = e.keys.iter().map(|(k, _)| visible_width(&c.fill(k))).max().unwrap_or(8) + 3;
        for (k, what) in e.keys {
            let _ = writeln!(out, "    {}{}", pad(&bold(&p.accent, &c.fill(k)), kw), fg(&p.text, &c.fill(what)));
        }
    }
    if !e.note.is_empty() {
        let _ = writeln!(out, "\n  {}", bold(&p.info, "BON À SAVOIR"));
        for l in wrap(&c.fill(e.note), w.saturating_sub(6)) {
            let _ = writeln!(out, "    {}", fg(&p.muted, &l));
        }
    }
    let _ = writeln!(out);
}

fn shortcuts(c: &Ctx, out: &mut impl Write) {
    let p = &c.pal;
    #[derive(serde::Deserialize)]
    struct Action {
        id: String,
        title: String,
    }
    let actions: Vec<Action> = serde_json::from_str(aether_config::defaults::ACTIONS_JSON).unwrap_or_default();
    let _ = writeln!(out, "\n  {}  {}", bold(&p.accent, "Raccourcis de la fenêtre"), fg(&p.muted, "lus dans keybindings.toml"));
    let mut shown = std::collections::HashSet::new();
    for (title, prefixes) in SHORTCUT_GROUPS {
        let rows: Vec<(String, &str)> = actions
            .iter()
            .filter(|a| prefixes.iter().any(|pre| a.id.starts_with(pre)))
            .filter_map(|a| {
                let keys: Vec<String> = c.config.keybindings.iter().filter(|b| b.action == a.id).map(|b| help::pretty_chord(&b.keys)).collect();
                (!keys.is_empty()).then(|| (keys.join(" ou "), a.title.as_str()))
            })
            .collect();
        if rows.is_empty() {
            continue;
        }
        let _ = writeln!(out, "\n  {}", bold(&p.info, &title.to_uppercase()));
        let kw = rows.iter().map(|(k, _)| visible_width(k)).max().unwrap_or(10).min(28) + 3;
        for (k, t) in rows {
            shown.insert(t.to_string());
            let _ = writeln!(out, "    {}{}", pad(&bold(&p.accent, &k), kw), fg(&p.text, t));
        }
    }
    let unbound: Vec<&str> = actions
        .iter()
        .filter(|a| !c.config.keybindings.iter().any(|b| b.action == a.id))
        .map(|a| a.title.as_str())
        .collect();
    if !unbound.is_empty() {
        let _ = writeln!(out, "\n  {}  {}", bold(&p.info, "SANS RACCOURCI"), fg(&p.muted, "(palette de commandes, ou ajoute-les dans keybindings.toml)"));
        for t in unbound {
            let _ = writeln!(out, "    {}", fg(&p.muted, t));
        }
    }
    let _ = writeln!(out, "\n  {}", fg(&p.muted, "Dans le shell : aehelp aefind (fichiers, historique, dossiers), aehelp j, aehelp aesuggest."));
    let _ = writeln!(out);
}

fn tldr_page(c: &Ctx, page: &help::Page, out: &mut impl Write) {
    let p = &c.pal;
    let _ = writeln!(out, "\n  {}  {}", bold(&p.accent, page.names[0]), fg(&p.muted, page.about));
    for (what, cmd) in page.examples {
        let _ = writeln!(out, "\n    {}", fg(&p.muted, &format!("{what} :")));
        let _ = writeln!(out, "      {}", bold(&p.text, cmd));
    }
    let _ = writeln!(out);
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut out = std::io::stdout().lock();
    let query = args.join(" ");
    if query == "--version" || query == "-V" {
        let _ = writeln!(out, "aehelp {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    let c = Ctx::load();
    if query.is_empty() || query == "--help" || query == "-h" {
        overview(&c, &mut out);
        return ExitCode::SUCCESS;
    }
    if query == "--list" || query == "-l" {
        for e in ENTRIES {
            let _ = writeln!(out, "{}", e.names.join(", "));
        }
        for p in PAGES {
            let _ = writeln!(out, "{}", p.names.join(", "));
        }
        return ExitCode::SUCCESS;
    }
    if SHORTCUT_WORDS.contains(&help::fold(&query).as_str()) {
        shortcuts(&c, &mut out);
        return ExitCode::SUCCESS;
    }
    // Le nom de saut peut avoir été changé dans plugins.toml (« z » au lieu de « j »).
    let jump_alias = query == c.j || query == format!("{}i", c.j);
    if let Some(e) = help::find_entry(&query).or_else(|| jump_alias.then(|| help::find_entry("aejump")).flatten()) {
        entry_page(&c, e, &mut out);
        return ExitCode::SUCCESS;
    }
    if let Some(page) = help::find_page(&query) {
        tldr_page(&c, page, &mut out);
        return ExitCode::SUCCESS;
    }
    let found = help::search(&query);
    if !found.is_empty() {
        let p = &c.pal;
        let _ = writeln!(out, "\n  {}", bold(&p.accent, &format!("Commandes qui parlent de « {query} »")));
        for e in found {
            let _ = writeln!(out, "    {}{}", pad(&bold(&p.accent, &c.fill(e.label)), 20), fg(&p.text, &c.fill(e.short)));
        }
        let _ = writeln!(out);
        return ExitCode::SUCCESS;
    }
    let all: Vec<String> = ENTRIES.iter().flat_map(|e| e.names.iter()).chain(PAGES.iter().flat_map(|p| p.names.iter())).map(|n| n.to_string()).collect();
    let close: Vec<&str> = aether_cli::fuzzy::filter(&query, &all).into_iter().take(3).map(|i| all[i].as_str()).collect();
    eprintln!("aehelp : rien sur « {query} ». Essaie « {query} --help », ou « aehelp » pour tout voir.");
    if !close.is_empty() {
        eprintln!("Proches : {}", close.join(", "));
    }
    ExitCode::from(1)
}
