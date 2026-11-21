//! Parties d'un thème au-delà des couleurs du terminal : coloration de la
//! ligne tapée (`[syntax]`), dessin de la ligne de commande (`[prompt]`) et
//! surcharges de fenêtre (`[window]`).
//!
//! Tout est facultatif dans le fichier : ce qui manque est déduit de la
//! palette du thème par [`Theme::fill_defaults`], appelé au chargement.

use crate::schema::{Theme, WindowEffect};
use serde::{Deserialize, Serialize};

/// Valeur spéciale de `syntax.argument` : reprendre la couleur de la commande.
pub const SAME_AS_COMMAND: &str = "command";

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct SyntaxColors {
    /// Commande exécutable (`open`, `git`, `cargo`).
    pub command: Option<String>,
    /// Argument (`.` dans `open .`). `"command"` = même couleur que la commande.
    pub argument: Option<String>,
    /// Option (`-m`, `--release`).
    pub flag: Option<String>,
    /// Chaîne entre guillemets.
    pub string: Option<String>,
    /// Commande introuvable (zsh, fish) ou erreur de syntaxe (PowerShell).
    pub unknown: Option<String>,
    pub variable: Option<String>,
    pub comment: Option<String>,
    pub operator: Option<String>,
    pub number: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PromptStyle {
    /// Deux lignes reliées par `╭─` / `╰─`.
    Twoline,
    /// Segments colorés séparés par des flèches.
    Powerline,
    /// Pastilles arrondies.
    Pills,
    /// Une ligne : dossier, symbole.
    Minimal,
    /// `[utilisateur@machine dossier]$`.
    Brackets,
    /// Fil d'Ariane `dev / projet ›`, branche à droite.
    Breadcrumb,
    /// Cadre `┌─[heure]─[utilisateur]─[dossier]` / `└──╼ $`.
    Box,
    /// Badge inversé `▌UTILISATEUR▐ ▸ dossier ▸ branche`.
    Badge,
    /// `utilisateur:dossier λ`.
    Classic,
    /// Pastille aux bords tramés `[░ Λ ~/dossier ░ … ✓ ]`.
    Capsule,
    /// Segments coupés en biais, sans police spéciale.
    Slant,
    /// Infos sur un trait fin pleine largeur, statut à droite.
    Hairline,
    /// Seulement le symbole ; dossier et branche discrets à droite.
    Ghost,
    /// Filet vertical `┃` reliant infos et commande.
    Rail,
    /// Étiquettes `⟨dossier⟩ ⟨branche⟩ ⟨✓ 0⟩ → `.
    Tags,
}

impl PromptStyle {
    pub const ALL: [PromptStyle; 15] = [
        PromptStyle::Twoline,
        PromptStyle::Powerline,
        PromptStyle::Pills,
        PromptStyle::Minimal,
        PromptStyle::Brackets,
        PromptStyle::Breadcrumb,
        PromptStyle::Box,
        PromptStyle::Badge,
        PromptStyle::Classic,
        PromptStyle::Capsule,
        PromptStyle::Slant,
        PromptStyle::Hairline,
        PromptStyle::Ghost,
        PromptStyle::Rail,
        PromptStyle::Tags,
    ];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Segment {
    User,
    Host,
    Path,
    Git,
    Time,
    Duration,
    Shell,
    Status,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PathStyle {
    /// Chemin complet, dossier personnel abrégé en `~`.
    Full,
    /// Comme `full`, limité aux 3 derniers dossiers.
    Short,
    /// Nom du dossier courant seulement.
    Name,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PromptColors {
    pub user: Option<String>,
    pub host: Option<String>,
    pub path: Option<String>,
    pub git: Option<String>,
    pub time: Option<String>,
    pub shell: Option<String>,
    pub symbol: Option<String>,
    /// Symbole quand la dernière commande a échoué.
    pub symbol_error: Option<String>,
    /// Connecteurs et texte secondaire (`╭─`, `in`, `on`, crochets).
    pub connector: Option<String>,
    /// Texte posé sur un segment coloré (powerline, pastilles, badge).
    pub segment_text: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct PromptDef {
    pub style: Option<PromptStyle>,
    pub symbol: Option<String>,
    pub segments: Option<Vec<Segment>>,
    /// Réduit les anciennes lignes de commande au seul symbole.
    pub transient: Option<bool>,
    pub path_style: Option<PathStyle>,
    pub colors: PromptColors,
}

/// Surcharges de `appearance.toml` propres au thème.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct WindowOverride {
    pub opacity: Option<f32>,
    pub effect: Option<WindowEffect>,
}

fn fill(slot: &mut Option<String>, value: &str) {
    if slot.as_deref().is_none_or(str::is_empty) {
        *slot = Some(value.to_string());
    }
}

impl Theme {
    /// Complète `[syntax]` et `[prompt]` à partir de la palette.
    pub fn fill_defaults(&mut self) {
        let t = self.terminal.clone();
        let ui = self.ui.clone();
        let s = &mut self.syntax;
        fill(&mut s.command, &t.green);
        fill(&mut s.argument, &t.foreground);
        fill(&mut s.flag, &t.yellow);
        fill(&mut s.string, &t.cyan);
        fill(&mut s.unknown, &t.red);
        fill(&mut s.variable, &t.magenta);
        fill(&mut s.comment, &t.bright_black);
        fill(&mut s.operator, &t.foreground);
        fill(&mut s.number, &t.bright_yellow);

        let p = &mut self.prompt;
        p.style.get_or_insert(PromptStyle::Twoline);
        if p.symbol.as_deref().is_none_or(str::is_empty) {
            p.symbol = Some("❯".into());
        }
        p.segments.get_or_insert_with(|| vec![Segment::User, Segment::Path, Segment::Git]);
        p.transient.get_or_insert(true);
        p.path_style.get_or_insert(PathStyle::Short);
        let c = &mut p.colors;
        fill(&mut c.user, &t.magenta);
        fill(&mut c.host, &t.cyan);
        fill(&mut c.path, &t.blue);
        fill(&mut c.git, &t.green);
        fill(&mut c.time, &t.bright_black);
        fill(&mut c.shell, &ui.accent);
        fill(&mut c.symbol, &ui.accent);
        fill(&mut c.symbol_error, &t.red);
        fill(&mut c.connector, &t.bright_black);
        fill(&mut c.segment_text, &t.background);
    }

    /// Couleur effective de l'argument (résout `"command"`).
    pub fn argument_color(&self) -> &str {
        match self.syntax.argument.as_deref() {
            Some(SAME_AS_COMMAND) | None => self.syntax.command.as_deref().unwrap_or(&self.terminal.green),
            Some(c) => c,
        }
    }

    /// Couleurs de `[syntax]` et `[prompt.colors]` à valider (hors `"command"`).
    pub fn extended_colors(&self) -> Vec<(&'static str, &str)> {
        let s = &self.syntax;
        let c = &self.prompt.colors;
        let mut out: Vec<(&'static str, &str)> = Vec::new();
        fn push<'a>(out: &mut Vec<(&'static str, &'a str)>, k: &'static str, v: &'a Option<String>) {
            if let Some(v) = v.as_deref() {
                out.push((k, v));
            }
        }
        push(&mut out, "syntax.command", &s.command);
        if s.argument.as_deref() != Some(SAME_AS_COMMAND) {
            push(&mut out, "syntax.argument", &s.argument);
        }
        push(&mut out, "syntax.flag", &s.flag);
        push(&mut out, "syntax.string", &s.string);
        push(&mut out, "syntax.unknown", &s.unknown);
        push(&mut out, "syntax.variable", &s.variable);
        push(&mut out, "syntax.comment", &s.comment);
        push(&mut out, "syntax.operator", &s.operator);
        push(&mut out, "syntax.number", &s.number);
        push(&mut out, "prompt.colors.user", &c.user);
        push(&mut out, "prompt.colors.host", &c.host);
        push(&mut out, "prompt.colors.path", &c.path);
        push(&mut out, "prompt.colors.git", &c.git);
        push(&mut out, "prompt.colors.time", &c.time);
        push(&mut out, "prompt.colors.shell", &c.shell);
        push(&mut out, "prompt.colors.symbol", &c.symbol);
        push(&mut out, "prompt.colors.symbol_error", &c.symbol_error);
        push(&mut out, "prompt.colors.connector", &c.connector);
        push(&mut out, "prompt.colors.segment_text", &c.segment_text);
        out
    }
}

impl Theme {
    /// Sérialise le thème en TOML, prêt à écrire dans `themes/custom/`.
    pub fn to_toml(&self) -> Result<String, String> {
        // Ordre de lecture naturel, sans le champ calculé `builtin`.
        #[derive(Serialize)]
        struct Out<'a> {
            id: &'a str,
            name: &'a str,
            variant: crate::schema::Variant,
            ui: &'a crate::schema::UiColors,
            terminal: &'a crate::schema::TerminalColors,
            syntax: &'a SyntaxColors,
            prompt: &'a PromptDef,
            window: &'a WindowOverride,
        }
        let out = Out {
            id: &self.id,
            name: &self.name,
            variant: self.variant,
            ui: &self.ui,
            terminal: &self.terminal,
            syntax: &self.syntax,
            prompt: &self.prompt,
            window: &self.window,
        };
        let body = toml::to_string_pretty(&out).map_err(|e| e.to_string())?;
        Ok(format!("# Thème AETHER — {} (créé avec le Studio de thème)\n{body}", self.name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::defaults::BUILTIN_THEMES;

    fn load(text: &str) -> Theme {
        let mut t: Theme = toml::from_str(text).unwrap();
        t.fill_defaults();
        t
    }

    #[test]
    fn minimal_theme_gets_derived_defaults() {
        let base = BUILTIN_THEMES.iter().find(|(p, _)| p.contains("nord/nord")).unwrap().1;
        let t = load(base);
        assert_eq!(t.syntax.command.as_deref(), Some(t.terminal.green.as_str()));
        assert_eq!(t.prompt.style, Some(PromptStyle::Twoline));
        assert_eq!(t.prompt.symbol.as_deref(), Some("❯"));
        assert_eq!(t.prompt.colors.path.as_deref(), Some(t.terminal.blue.as_str()));
    }

    #[test]
    fn argument_can_follow_command() {
        let base = BUILTIN_THEMES.iter().find(|(p, _)| p.contains("aether/minimal")).unwrap().1;
        let t = load(base);
        assert_eq!(t.syntax.argument.as_deref(), Some(SAME_AS_COMMAND));
        assert_eq!(t.argument_color(), t.syntax.command.as_deref().unwrap());
        assert!(!t.extended_colors().iter().any(|(k, _)| *k == "syntax.argument"));
    }

    #[test]
    fn round_trips_through_toml() {
        for (path, text) in BUILTIN_THEMES {
            let mut t = load(text);
            t.builtin = true;
            let written = t.to_toml().unwrap();
            let back = load(&written);
            let mut expected = t.clone();
            expected.builtin = false;
            assert_eq!(back, expected, "{path}");
        }
    }
}
