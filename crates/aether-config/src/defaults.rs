//! Fichiers par défaut embarqués dans le binaire.
//!
//! Ce sont exactement les fichiers de `config/` et `themes/` du dépôt : ils
//! servent à initialiser le dossier utilisateur au premier lancement et de
//! base pour les raccourcis clavier.

/// (nom de fichier, contenu) des fichiers de `config/`.
pub const CONFIG_FILES: &[(&str, &str)] = &[
    ("main.toml", include_str!("../../../config/main.toml")),
    ("appearance.toml", include_str!("../../../config/appearance.toml")),
    ("animations.toml", include_str!("../../../config/animations.toml")),
    ("keybindings.toml", include_str!("../../../config/keybindings.toml")),
    ("profiles.toml", include_str!("../../../config/profiles.toml")),
    ("plugins.toml", include_str!("../../../config/plugins.toml")),
    ("layouts.toml", include_str!("../../../config/layouts.toml")),
    ("fetch.toml", include_str!("../../../config/fetch.toml")),
    ("rules.toml", include_str!("../../../config/rules.toml")),
];

/// (chemin relatif dans `themes/`, contenu) des thèmes intégrés.
pub const BUILTIN_THEMES: &[(&str, &str)] = &[
    ("aether/aether.toml", include_str!("../../../themes/aether/aether.toml")),
    ("aether/dusk.toml", include_str!("../../../themes/aether/dusk.toml")),
    ("aether/ember.toml", include_str!("../../../themes/aether/ember.toml")),
    ("aether/nebula.toml", include_str!("../../../themes/aether/nebula.toml")),
    ("aether/minimal.toml", include_str!("../../../themes/aether/minimal.toml")),
    ("aether/arch-classic.toml", include_str!("../../../themes/aether/arch-classic.toml")),
    ("aether/hyprdots.toml", include_str!("../../../themes/aether/hyprdots.toml")),
    ("aether/nordic.toml", include_str!("../../../themes/aether/nordic.toml")),
    ("aether/neon-city.toml", include_str!("../../../themes/aether/neon-city.toml")),
    ("aether/vampire-box.toml", include_str!("../../../themes/aether/vampire-box.toml")),
    ("aether/paper.toml", include_str!("../../../themes/aether/paper.toml")),
    ("aether/phosphor.toml", include_str!("../../../themes/aether/phosphor.toml")),
    ("catppuccin/catppuccin-mocha.toml", include_str!("../../../themes/catppuccin/catppuccin-mocha.toml")),
    ("catppuccin/catppuccin-latte.toml", include_str!("../../../themes/catppuccin/catppuccin-latte.toml")),
    ("tokyo-night/tokyo-night.toml", include_str!("../../../themes/tokyo-night/tokyo-night.toml")),
    ("nord/nord.toml", include_str!("../../../themes/nord/nord.toml")),
    ("gruvbox/gruvbox-dark.toml", include_str!("../../../themes/gruvbox/gruvbox-dark.toml")),
    ("dracula/dracula.toml", include_str!("../../../themes/dracula/dracula.toml")),
    ("rose-pine/rose-pine.toml", include_str!("../../../themes/rose-pine/rose-pine.toml")),
    ("one-dark/one-dark.toml", include_str!("../../../themes/one-dark/one-dark.toml")),
];

/// Liste des actions connues (partagée avec l'interface).
pub const ACTIONS_JSON: &str = include_str!("../../../app/shared/actions.json");

pub fn config_file(name: &str) -> &'static str {
    CONFIG_FILES.iter().find(|(n, _)| *n == name).map(|(_, c)| *c).unwrap_or("")
}
