# AETHER TERMINAL
## Prompt de génération — terminal Windows nouvelle génération

Tu es un ingénieur logiciel senior spécialisé dans les systèmes Windows, les interfaces graphiques modernes, les terminaux, les shells et l'architecture logicielle modulaire.

Ta mission est de concevoir et développer **AETHER TERMINAL**, un terminal nouvelle génération pour Windows. Il doit être esthétique, rapide, pratique, extrêmement personnalisable et extensible, avec une philosophie inspirée d'Arch Linux et de son écosystème de personnalisation.

L'objectif n'est pas de créer un simple terminal avec un thème sombre. AETHER doit devenir un véritable environnement de travail modulaire pour Windows.

## 1. Vision et principes

- Modularité maximale et personnalisation poussée.
- Interface minimaliste, soignée et agréable à utiliser.
- Performances élevées et faible consommation de ressources.
- Expérience clavier-first.
- Configuration accessible, lisible et modifiable à la main.
- Architecture extensible par plugins.
- Compatibilité native avec Windows et intégration poussée de WSL.
- Aucune fonctionnalité ne doit être présentée comme opérationnelle si elle est seulement simulée.

Inspirations : Arch Linux, Hyprland, Kitty, Alacritty, WezTerm, Catppuccin, Tokyo Night, Nord, Gruvbox, Dracula et Windows 11 Fluent Design. S'en inspirer sans copier leur identité ou leur interface.

## 2. Direction artistique et interface

Créer une interface sombre par défaut, élégante et lisible :
- Transparence et flou subtils, désactivables.
- Coins arrondis maîtrisés.
- Animations discrètes et fluides.
- Typographie monospace de qualité.
- Icônes cohérentes et minimalistes.
- Accent colors entièrement configurables.
- Mode clair et mode sombre.
- Mise à l'échelle correcte sur écrans haute densité et multi-écrans.

Prévoir des thèmes et presets : Catppuccin Mocha, Tokyo Night, Nord, Gruvbox, Dracula, Rosé Pine, One Dark et thèmes personnalisés.

Les effets visuels ne doivent jamais nuire à la lisibilité ou aux performances.

## 3. Moteur de terminal et sessions

Fonctionnalités essentielles :
- Onglets multiples.
- Panneaux divisibles horizontalement et verticalement.
- Redimensionnement et réorganisation des panneaux.
- Sessions persistantes et restauration après redémarrage.
- Historique et recherche dans les sorties.
- Copier-coller fiable.
- Support Unicode, couleurs True Color 24 bits et séquences ANSI.
- Gestion correcte des applications terminal interactives (TUI).
- Rendu fluide, avec accélération matérielle si pertinente.
- Gestion correcte des signaux, redimensionnements et fermetures de processus.

Chaque panneau peut utiliser un shell et un profil différents.

## 4. Shells et environnements

Prendre en charge :
- PowerShell 7 et Windows PowerShell.
- CMD.
- Git Bash.
- WSL2.
- Ubuntu, Debian et Arch Linux sous WSL.
- Bash, Zsh et Fish.
- Connexions SSH.

Détecter les environnements disponibles sans supposer qu'ils sont tous installés. Permettre de définir un shell par défaut et des profils spécifiques.

Chaque profil peut définir son exécutable, ses arguments, son répertoire de démarrage, ses variables d'environnement, sa police, son thème, ses raccourcis et ses options.

## 5. Configuration façon Arch Linux

C'est une priorité du projet. L'utilisateur doit pouvoir personnaliser indépendamment :
- Couleurs, thèmes et polices.
- Dimensions, espacements et bordures.
- Transparence, flou et animations.
- Barre supérieure, barre latérale et barre de statut.
- Onglets et disposition des panneaux.
- Raccourcis et commandes.
- Profils, shells et variables d'environnement.
- Plugins et permissions.

Utiliser TOML comme format principal de configuration, avec validation de schéma et messages d'erreur utiles.

Organisation souhaitée :

```text
Aether-Terminal/
├── config/
│   ├── main.toml
│   ├── appearance.toml
│   ├── keybindings.toml
│   ├── profiles.toml
│   ├── animations.toml
│   └── plugins.toml
├── themes/
│   ├── catppuccin/
│   ├── tokyo-night/
│   ├── nord/
│   └── custom/
├── plugins/
├── profiles/
├── scripts/
├── assets/
├── docs/
└── logs/
```

Prévoir le rechargement à chaud de la configuration lorsque c'est possible, avec validation avant application et retour à la dernière configuration valide en cas d'erreur.

Proposer import/export de configurations et de dotfiles. Ne jamais écraser les fichiers de l'utilisateur sans sauvegarde ou confirmation.

## 6. Rice Manager

Créer un gestionnaire de presets complet, inspiré de la culture du « rice » Linux.

Il doit permettre :
- D'installer et prévisualiser des configurations.
- De changer de preset en un clic.
- De créer ses propres presets.
- D'exporter et partager un environnement complet.
- De sauvegarder et restaurer la configuration précédente.
- De gérer séparément thème, disposition, raccourcis et profils.

Exemples de presets : Catppuccin Mocha, Tokyo Night, Nord, Gruvbox, Cyberpunk et Minimal.

Un preset ne doit jamais exécuter de script arbitraire à l'installation sans consentement explicite.

## 7. Plugins

Développer une architecture de plugins documentée et versionnée.

Exemples :
- Explorateur de fichiers.
- Moniteur CPU/RAM/disque/réseau.
- Intégration Git.
- Gestionnaire SSH.
- Outils Docker.
- Snippets et macros.
- Recherche dans l'historique.
- Widgets système.
- Notifications.
- Commandes personnalisées.

Les plugins doivent être isolés autant que possible, disposer de permissions explicites et ne pas accéder aux secrets sans autorisation.

## 8. Interface et ergonomie

Prévoir des zones indépendantes et configurables :

**Barre supérieure**
- Onglets.
- Nouveau terminal.
- Profil actif.
- Contrôles de fenêtre.

**Barre latérale optionnelle**
- Explorateur de fichiers.
- Sessions.
- Favoris.
- Historique.
- Plugins.

**Zone principale**
- Terminal et panneaux divisibles.
- Réorganisation des panneaux.
- Sessions multiples.

**Barre de statut**
- Répertoire courant.
- Branche Git et état du dépôt.
- Shell actif.
- Code de sortie de la dernière commande.
- CPU/RAM si activés.
- État SSH si applicable.

Tous ces éléments doivent être activables, désactivables et personnalisables.

Créer une Command Palette inspirée de VS Code et Rofi, permettant de rechercher toutes les commandes, fonctionnalités, profils et paramètres.

## 9. Raccourcis clavier

Tout doit être configurable. Fournir des valeurs par défaut cohérentes, par exemple :
- Ctrl+Shift+T : nouvel onglet.
- Ctrl+Shift+W : fermer l'onglet.
- Alt+Shift+D : diviser horizontalement.
- Alt+D : diviser verticalement.
- Ctrl+Shift+P : palette de commandes.
- Ctrl+Shift+F : recherche.
- Ctrl+Tab : changer d'onglet.

Éviter les conflits avec les raccourcis des shells et applications terminal.

## 10. Intégration Windows

Cibler Windows 11 en priorité, avec compatibilité Windows 10 si possible.

Prévoir :
- ConPTY pour les pseudo-consoles Windows.
- Intégration WSL2.
- Git et OpenSSH.
- Gestion des chemins Windows et Linux.
- Variables d'environnement.
- Presse-papiers Windows.
- Menu contextuel « Ouvrir dans Aether ».
- Ouverture de dossiers dans l'Explorateur.
- Gestion DPI et multi-écrans.
- Installation et désinstallation propres.

Ne pas réimplémenter inutilement les fonctionnalités du système. Détecter les dépendances absentes et expliquer comment les installer.

## 11. Stack technique à évaluer

Évaluer sérieusement :
- Rust pour le cœur du logiciel.
- Tauri pour l'application desktop.
- ConPTY pour les pseudo-terminaux Windows.
- Un moteur de rendu terminal éprouvé ou une implémentation compatible avec les standards VT.
- WebGPU ou une autre solution GPU uniquement si elle apporte un bénéfice réel.

Ne pas choisir une technologie uniquement parce qu'elle est populaire. Vérifier les licences, la maturité, la compatibilité Windows et les contraintes de maintenance.

Séparer clairement :
- Moteur terminal et rendu.
- Gestion des processus et pseudo-terminaux.
- Interface graphique.
- Configuration.
- Sessions et profils.
- Plugins.
- Intégrations système.

## 12. Sécurité et fiabilité

- Ne jamais exécuter automatiquement une commande issue d'un plugin ou d'un preset.
- Demander confirmation avant toute action destructive.
- Ne pas stocker les mots de passe en clair.
- Utiliser le gestionnaire d'identifiants adapté du système pour les secrets si nécessaire.
- Protéger les fichiers de configuration.
- Journaliser les erreurs sans enregistrer les secrets ou entrées sensibles.
- Prévoir des permissions explicites pour les plugins.
- Gérer proprement les processus enfants et leur arrêt.
- Prévoir des sauvegardes avant les migrations de configuration.

## 13. Méthode de développement

Ne pas tenter de tout développer en une seule étape.

**Phase 1 — Fondation**
- Architecture et choix techniques documentés.
- Application Windows compilable.
- Moteur terminal réellement fonctionnel.
- Support PowerShell et CMD.
- Gestion correcte de ConPTY.
- Première interface graphique.

**Phase 2 — Ergonomie**
- Onglets et split panes.
- Raccourcis.
- Command Palette.
- Thèmes.
- Profils.

**Phase 3 — Personnalisation**
- Configuration TOML.
- Validation et hot reload.
- Import/export.
- Rice Manager.

**Phase 4 — Écosystème**
- WSL, Bash, Zsh et Fish.
- Git et SSH.
- Plugins.
- Monitoring et outils complémentaires.

**Phase 5 — Qualité**
- Tests automatisés.
- Optimisation mémoire et rendu.
- Accessibilité.
- Documentation.
- Installateur et désinstallateur Windows.

## 14. Exigences de livraison

1. Commencer par présenter l'architecture et les choix techniques.
2. Créer un dépôt structuré et documenté.
3. Fournir du code compilable et réellement fonctionnel.
4. Ne jamais remplacer une fonctionnalité manquante par une fausse démo.
5. Ne laisser aucun bouton sans action.
6. Ajouter des tests aux fonctionnalités importantes.
7. Documenter les commandes pour lancer, tester et compiler le projet.
8. Maintenir un fichier README avec les prérequis.
9. Signaler clairement les fonctionnalités terminées, partielles et non commencées.
10. Avancer par petites étapes vérifiables.

À chaque phase, lancer les tests et corriger les régressions avant de poursuivre. Si un choix technique bloque le projet, expliquer le problème et proposer une alternative au lieu de masquer la difficulté.

## Objectif final

Créer le terminal Windows ultime pour les utilisateurs avancés : la puissance et la flexibilité de l'écosystème Linux, la liberté de personnalisation d'Arch, l'élégance d'un environnement Hyprland et la compatibilité de Windows.

**AETHER TERMINAL doit donner à l'utilisateur l'impression de posséder son propre environnement informatique, et non simplement d'utiliser un terminal.**
