//! # aether-config
//!
//! Configuration d'Aether Terminal : fichiers TOML lisibles et modifiables à
//! la main, validés avant application, avec des messages d'erreur qui
//! nomment le fichier et la clé fautive.

pub mod defaults;
pub mod edit;
pub mod keys;
pub mod load;
pub mod schema;
pub mod theme_ext;
pub mod validate;

pub use load::{builtin, known_actions, load, ConfigPaths};
pub use schema::*;
pub use theme_ext::*;

/// Erreur de configuration rattachée à un fichier.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ConfigError {
    pub file: String,
    pub message: String,
}

impl ConfigError {
    pub fn new(file: impl Into<String>, message: impl Into<String>) -> Self {
        Self { file: file.into(), message: message.into() }
    }
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} : {}", self.file, self.message)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn fresh() -> (tempfile::TempDir, ConfigPaths) {
        let dir = tempfile::tempdir().unwrap();
        let paths = ConfigPaths::from_root(dir.path());
        paths.bootstrap().unwrap();
        (dir, paths)
    }

    fn g(rows: &[&str]) -> Vec<String> {
        rows.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn grids_become_split_trees() {
        // En haut à gauche aefetch, en haut à droite 4 fenêtres égales, en bas deux fenêtres.
        let t = grid_tree(&g(&["f f a b", "f f c d", "s s k k", "s s k k"]), &[], &[]).unwrap();
        let GridNode::Split { dir, ratio, a, b } = &t else { panic!("{t:?}") };
        assert_eq!((*dir, *ratio), ("row", 0.5));
        let GridNode::Split { dir: "column", ratio, a: fa, .. } = a.as_ref() else { panic!("{a:?}") };
        assert_eq!(*ratio, 0.5);
        assert_eq!(fa.as_ref(), &GridNode::Cell { name: "f".into() });
        let GridNode::Split { dir: "column", a: quad, .. } = b.as_ref() else { panic!("{b:?}") };
        let GridNode::Split { dir: "row", ratio, .. } = quad.as_ref() else { panic!("{quad:?}") };
        assert_eq!(*ratio, 0.5);
        // Largeurs relatives.
        let t = grid_tree(&g(&["a b c"]), &[1.0, 1.0, 2.0], &[]).unwrap();
        let GridNode::Split { ratio, .. } = t else { panic!() };
        assert_eq!(ratio, 0.25);
    }

    #[test]
    fn bad_grids_are_explained() {
        assert!(grid_tree(&g(&["a b", "a"]), &[], &[]).unwrap_err().contains("même nombre"));
        assert!(grid_tree(&g(&["a b a"]), &[], &[]).unwrap_err().contains("rectangle"));
        assert!(grid_tree(&g(&["a a b", "c d b", "c e e"]), &[], &[]).unwrap_err().contains("moulinet"));
        assert!(grid_tree(&g(&["a b"]), &[1.0], &[]).unwrap_err().contains("columns"));
    }

    #[test]
    fn appearance_wins_over_theme_for_opacity_and_effect() {
        let mut cfg = builtin();
        cfg.appearance.theme = "arch-classic".into(); // le thème fixe 1.0 et "none"
        cfg.appearance.window.opacity = None;
        cfg.appearance.window.effect = None;
        assert_eq!(cfg.window_opacity(), 1.0);
        assert_eq!(cfg.window_effect(), WindowEffect::None);
        cfg.appearance.window.opacity = Some(0.35);
        cfg.appearance.window.effect = Some(WindowEffect::Acrylic);
        assert_eq!(cfg.window_opacity(), 0.35);
        assert_eq!(cfg.window_effect(), WindowEffect::Acrylic);
        cfg.appearance.theme = "catppuccin-mocha".into(); // le thème ne fixe rien
        cfg.appearance.window.opacity = None;
        assert_eq!(cfg.window_opacity(), DEFAULT_OPACITY);
    }

    #[test]
    fn tiling_mode_ignores_theme_and_mica() {
        let mut cfg = builtin();
        cfg.appearance.theme = "aether".into(); // le thème fixe 0.9 et Mica
        cfg.appearance.window.opacity = None;
        cfg.appearance.window.effect = Some(WindowEffect::Mica);
        cfg.appearance.mode = DisplayMode::Tiling;
        assert_eq!(cfg.window_opacity(), TILING_OPACITY);
        assert_eq!(cfg.window_effect(), WindowEffect::None);
        assert_eq!(cfg.window_style(), WindowStyle::Glass);
        cfg.appearance.window.effect = Some(WindowEffect::Acrylic);
        assert_eq!(cfg.window_effect(), WindowEffect::Acrylic);
        cfg.appearance.mode = DisplayMode::Classic;
        assert_eq!(cfg.window_opacity(), 0.9);
        assert_eq!(cfg.window_style(), WindowStyle::Solid);
    }

    #[test]
    fn defaults_load_cleanly() {
        let (_d, paths) = fresh();
        let cfg = load(&paths).expect("la configuration par défaut doit être valide");
        assert_eq!(cfg.appearance.theme, "aether");
        assert_eq!(cfg.themes.len(), 20);
        assert!(cfg.keybindings.iter().any(|b| b.keys == "ctrl+shift+t" && b.action == "tab.new"));
        assert!(cfg.keybindings.iter().any(|b| b.keys == "alt+d" && b.action == "pane.split.vertical"));
        assert!(cfg.profiles.auto_detect);
    }

    #[test]
    fn builtin_matches_fresh_user_config() {
        let (_d, paths) = fresh();
        assert_eq!(builtin(), load(&paths).unwrap());
    }

    #[test]
    fn every_default_binding_targets_a_known_action() {
        let actions = known_actions();
        let (_d, paths) = fresh();
        for b in load(&paths).unwrap().keybindings {
            assert!(actions.contains(&b.action), "{b:?}");
        }
    }

    #[test]
    fn bootstrap_never_overwrites() {
        let (_d, paths) = fresh();
        let f = paths.file("main.toml");
        fs::write(&f, "# perso\n").unwrap();
        let created = paths.bootstrap().unwrap();
        assert!(created.is_empty());
        assert_eq!(fs::read_to_string(f).unwrap(), "# perso\n");
    }

    #[test]
    fn reports_all_errors_with_file_names() {
        let (_d, paths) = fresh();
        fs::write(paths.file("appearance.toml"), "theme = \"inexistant\"\n[font]\nsize = 200\n").unwrap();
        fs::write(
            paths.file("keybindings.toml"),
            "[bindings]\n\"ctrl+shift+q\" = \"fly.away\"\n\"hyper+x\" = \"tab.new\"\n",
        )
        .unwrap();
        let errs = load(&paths).unwrap_err();
        let text: Vec<String> = errs.iter().map(|e| e.to_string()).collect();
        assert!(text.iter().any(|e| e.contains("appearance.toml") && e.contains("inexistant")), "{text:?}");
        assert!(text.iter().any(|e| e.contains("font.size")), "{text:?}");
        assert!(text.iter().any(|e| e.contains("fly.away")), "{text:?}");
        assert!(text.iter().any(|e| e.contains("hyper")), "{text:?}");
    }

    #[test]
    fn unknown_keys_are_rejected_with_location() {
        let (_d, paths) = fresh();
        fs::write(paths.file("main.toml"), "[general]\nscrolback = 5\n").unwrap();
        let errs = load(&paths).unwrap_err();
        assert_eq!(errs.len(), 1);
        assert_eq!(errs[0].file, "main.toml");
        assert!(errs[0].message.contains("scrolback"), "{}", errs[0].message);
        assert!(errs[0].message.contains("line 2"), "{}", errs[0].message);
    }

    #[test]
    fn user_bindings_override_and_unbind() {
        let (_d, paths) = fresh();
        fs::write(paths.file("keybindings.toml"), "[bindings]\n\"alt+d\" = \"none\"\n\"Shift+Ctrl+N\" = \"tab.new\"\n")
            .unwrap();
        let cfg = load(&paths).unwrap();
        assert!(!cfg.keybindings.iter().any(|b| b.keys == "alt+d"));
        assert!(cfg.keybindings.iter().any(|b| b.keys == "ctrl+shift+n" && b.action == "tab.new"));
        assert!(cfg.keybindings.iter().any(|b| b.keys == "ctrl+shift+t"));
    }

    #[test]
    fn duplicate_chords_are_errors() {
        let (_d, paths) = fresh();
        fs::write(
            paths.file("keybindings.toml"),
            "[bindings]\n\"ctrl+shift+n\" = \"tab.new\"\n\"shift+ctrl+n\" = \"tab.close\"\n",
        )
        .unwrap();
        let errs = load(&paths).unwrap_err();
        assert!(errs[0].message.contains("même combinaison"), "{errs:?}");
    }

    #[test]
    fn custom_theme_is_loaded_and_validated() {
        let (_d, paths) = fresh();
        let mut t = defaults::BUILTIN_THEMES[0].1.replace("id = \"aether\"", "id = \"mon-theme\"");
        fs::write(paths.themes_dir.join("custom/mon-theme.toml"), &t).unwrap();
        fs::write(paths.file("appearance.toml"), "theme = \"mon-theme\"\n").unwrap();
        let cfg = load(&paths).unwrap();
        assert!(!cfg.themes["mon-theme"].builtin);

        t = t.replace("background = \"#1e1e2e\"", "background = \"bleu\"");
        fs::write(paths.themes_dir.join("custom/mon-theme.toml"), &t).unwrap();
        let errs = load(&paths).unwrap_err();
        assert!(errs.iter().any(|e| e.message.contains("bleu")), "{errs:?}");
    }

    #[test]
    fn profiles_are_validated() {
        let (_d, paths) = fresh();
        fs::write(
            paths.file("profiles.toml"),
            "[[profile]]\nid = \"Bad Id\"\ncommand = \"x\"\n\n[[profile]]\nid = \"ok\"\ncommand = \"\"\n\n[[profile]]\nid = \"t\"\ncommand = \"sh\"\ntheme = \"nope\"\n",
        )
        .unwrap();
        let errs = load(&paths).unwrap_err();
        let all = format!("{errs:?}");
        assert!(all.contains("Bad Id"));
        assert!(all.contains("« command » est requis"));
        assert!(all.contains("nope"));
    }
}
