//! # aether-prompt
//!
//! Le moteur de ligne de commande d'Aether, partagé par :
//! - le binaire `aether-prompt` appelé par les shells à chaque commande ;
//! - `aethemes` et le Studio de thème, pour les aperçus (même rendu exact).

pub mod ansi;
pub mod context;
pub mod init;
pub mod render;

pub use ansi::{strip_ansi, Shell};
pub use context::Context;
pub use render::{render, transient};

use aether_config::{Config, ConfigPaths, Theme};

/// Configuration courante ; la configuration intégrée si celle de
/// l'utilisateur est invalide (le prompt ne doit jamais disparaître).
pub fn load_config() -> (Config, ConfigPaths) {
    let paths = ConfigPaths::discover();
    let config = aether_config::load(&paths).unwrap_or_else(|_| aether_config::builtin());
    (config, paths)
}

/// Thème actif : `AETHER_THEME` (posé par Aether pour un profil qui a son
/// propre thème), sinon celui d'appearance.toml. La forme de prompt choisie
/// dans appearance.toml (`[prompt] style`) remplace celle du thème.
pub fn active_theme(config: &Config) -> Theme {
    let wanted = std::env::var("AETHER_THEME").ok().filter(|t| config.themes.contains_key(t));
    let id = wanted.unwrap_or_else(|| config.appearance.theme.clone());
    let mut theme = config
        .themes
        .get(&id)
        .or_else(|| config.themes.values().next())
        .cloned()
        .expect("au moins un thème intégré");
    if let Some(style) = config.appearance.prompt.style {
        theme.prompt.style = Some(style);
    }
    // Couleur d'accent choisie dans appearance.toml : elle remplace celle du
    // thème partout où le thème s'en servait (prompt, commandes ae*).
    let accent = config.appearance.accent.trim();
    if !accent.is_empty() && !accent.eq_ignore_ascii_case(&theme.ui.accent) {
        let old = std::mem::replace(&mut theme.ui.accent, accent.to_string());
        let c = &mut theme.prompt.colors;
        for slot in [&mut c.shell, &mut c.symbol] {
            if slot.as_deref().is_none_or(|v| v.eq_ignore_ascii_case(&old)) {
                *slot = Some(accent.to_string());
            }
        }
    }
    theme
}
