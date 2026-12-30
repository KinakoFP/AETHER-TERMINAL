# AETHER TERMINAL

Terminal modulaire pour Windows : onglets, panneaux divisibles, palette de
commandes, 20 thèmes, 6 styles de fenêtre, plugins de shell, configuration TOML rechargée à chaud. Rust + Tauri 2 +
ConPTY + xterm.js (rendu WebGL).

> Version 0.1 — Phases 1 et 2 du cahier des charges (`docs/prompt_generation.md`),
> plus une partie de la Phase 3. Le tableau ci-dessous dit précisément ce qui
> marche, ce qui est partiel et ce qui n'est pas commencé.

## Prérequis

| Outil | Version | Installation |
|---|---|---|
| Windows | 10 1809+ (ConPTY) — 11 recommandé (Mica) | |
| Rust | 1.82+ | `winget install Rustlang.Rustup` |
| Outils de build C++ MSVC | | `winget install Microsoft.VisualStudio.2022.BuildTools` puis cocher « Développement Desktop en C++ » |
| Node.js | 20+ | `winget install OpenJS.NodeJS.LTS` |
| WebView2 | | déjà présent sur Windows 11 ; installé automatiquement par l'installateur sur Windows 10 |

Facultatif : PowerShell 7 (`winget install Microsoft.PowerShell`), Git pour
Windows (Git Bash), WSL (`wsl --install`). Aether détecte ce qui est
installé ; rien n'est supposé présent.

## Installation rapide (cargo uniquement)

Comme Yozora : pas besoin de Node ni de npm. L'interface est déjà compilée
dans `app/dist` et embarquée dans l'exécutable.

```powershell
git clone <ce dépôt> aether-terminal
cd aether-terminal
cargo build --release
.\target\release\aether-terminal.exe
```

`cargo build --release` compile aussi les commandes (`aether-prompt`,
`aethemes`, `aefetch`, `aecolors`, `aeclock`, `aesys`, `aejump`, `aefind`,
`aefm`, `aegit`, `aepeek`, `aehelp`…) dans le même dossier
`target\release` : Aether les met dans le PATH de chaque onglet. Gardez-les
à côté de `aether-terminal.exe` si vous déplacez l'exécutable.

Ensuite, dans un onglet : `aethemes config` pour choisir un thème,
`Ctrl+Shift+E` pour le Studio, `aefetch` pour la fiche système.

**Lancement avec Windows** : dans `%APPDATA%\aether\main.toml`, mettre
`launch_at_startup = true` (section `[general]`). Aether écrit alors une valeur
dans `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` ; la remettre à
`false` la retire. Appliqué au démarrage et à chaud.

Node n'est nécessaire que pour **modifier l'interface** (`app/ui`) : après
changement, `cd app && npm run build` régénère `app/dist` (à versionner).

## Installation sur macOS

Télécharger le `.dmg` de la [dernière release](https://github.com/KinakoFP/AETHER-TERMINAL/releases/latest)
(Apple Silicon ou Intel), l'ouvrir et glisser l'application dans
« Applications ». Elle n'est pas notariée par Apple : au premier lancement,
macOS la bloque ; passer par Réglages Système › Confidentialité et sécurité ›
« Ouvrir quand même ».

Pour publier une version : mettre à jour le numéro dans `Cargo.toml`,
`app/package.json` et `app/src-tauri/tauri.conf.json`, puis pousser un tag
`vX.Y.Z`. `.github/workflows/release-macos.yml` construit les `.dmg` et crée
la release.

## Lancer, tester, compiler

```powershell
cd app
npm install

# Développement (rechargement de l'interface à la volée)
npx tauri dev

# Tests
npm test                      # interface : raccourcis, disposition, palette, OSC…
cd ..
cargo test --workspace        # config, profils, détection, sessions PTY (*)

# Build release + installateurs NSIS (.exe) et MSI
cd app
npx tauri build
# → target\release\aether-terminal.exe
# → target\release\bundle\nsis\Aether Terminal_0.1.0_x64-setup.exe
# → target\release\bundle\msi\Aether Terminal_0.1.0_x64_en-US.msi
```

(*) Les tests de sessions PTY s'exécutent sous Linux/macOS (openpty) ; sous
Windows le même code passe par ConPTY via la même bibliothèque.

Pour tester sans toucher à votre configuration : `$env:AETHER_HOME = "C:\temp\aether-test"`.

La CI GitHub Actions (`.github/workflows/ci.yml`) compile et teste sous
Windows et Linux et publie l'exécutable et les installateurs en artefacts.

## État des fonctionnalités

✅ terminé · 🟡 partiel · ⬜ non commencé

### Phase 1 — Fondation
| | Fonctionnalité | Notes |
|---|---|---|
| ✅ | Architecture documentée | [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md) |
| ✅ | Moteur terminal réel | xterm.js, True Color, Unicode 11, TUI, souris, bracketed paste |
| ✅ | ConPTY | `portable-pty` ; redimensionnement, fin de processus, code de sortie, arrêt propre |
| ✅ | PowerShell 7, Windows PowerShell, CMD | détectés automatiquement |
| ✅ | Interface | barre de titre personnalisée, contrôles de fenêtre, Mica/Acrylic |
| ✅ | Rendu GPU | WebGL avec repli DOM automatique |

### Phase 2 — Ergonomie
| | Fonctionnalité | Notes |
|---|---|---|
| ✅ | Onglets | nouveau, fermer, suivant/précédent, réordonner (raccourcis), clic molette |
| ✅ | Panneaux divisibles | horizontal/vertical, redimensionnement à la souris, échange ; Alt+flèches, Alt+1…9, Alt+O, sélecteur Alt+S, zoom Alt+Z, fermer Alt+Q / les autres Alt+Shift+Q |
| ✅ | Raccourcis configurables | validation, détection des doublons, AZERTY géré |
| ✅ | Palette de commandes | recherche floue : commandes, profils, thèmes |
| ✅ | Thèmes | 12 thèmes complets (palette + ligne de commande) + 8 palettes, + perso — [docs/themes.md](docs/themes.md) |
| ✅ | Bureau en tuiles | `mode = "tiling"` pour tous les thèmes, façon Arch/Hyprland : aucune barre, en-tête par fenêtre avec zone de prise, fenêtres groupées à la création et détachables (glisser ou Alt+V), Ctrl+Q / `exit` ferment, Ctrl+1…9 espaces |
| ✅ | Styles de fenêtre | solid, glass, brackets, neon, frost, outline ; opacité jusqu'à 5 % (Ctrl+Alt+↑/↓), gap, assombrissement des panneaux inactifs ; barre du haut `pills` ; menu Apparence Ctrl+Shift+A — [configuration](docs/configuration.md#bureau-en-tuiles) |
| ✅ | `aethemes config` | sélecteur plein écran dans le shell : aperçu, ↑ ↓, confirmation `[O/n]` |
| ✅ | Studio de thème | `Ctrl+Shift+E` : fond, opacité, effet, syntaxe, ligne de commande, curseur, 16 couleurs, interface ; aperçu exact ; enregistrement dans `themes/custom/` |
| ✅ | Ligne de commande | 15 formes (deux lignes, powerline, pastilles, minimal, crochets, fil d'Ariane, cadre, badge, classique, capsule, biseau, trait fin, fantôme, rail, étiquettes), symbole, segments, couleurs ; forme imposable dans appearance.toml |
| ✅ | Coloration de la saisie | commande, argument (ou « même couleur que la commande »), option, chaîne, commande inconnue… — PowerShell, zsh, fish |
| ✅ | Prompt transitoire | PowerShell, zsh |
| ✅ | Profils | détectés + personnalisés (commande, args, dossier, env, thème, police) |
| ✅ | Recherche dans la sortie | casse, regex, précédent/suivant |
| ✅ | Copier-coller | copie à la sélection (par défaut), Ctrl+C avec sélection, Ctrl+V, clic droit |
| ✅ | Barre d'état | profil, dossier, code de sortie, taille, pid, thème, erreurs de config |
| ✅ | Dossier courant / code de sortie | automatique dans PowerShell ; une ligne pour zsh, bash, fish — [intégration](docs/shell-integration.md) |
| 🟡 | Réorganisation | onglets au clavier, panneaux par échange ; pas encore de glisser-déposer |
| ✅ | Dispositions et groupes | dwindle / master / colonnes (Alt+A), groupes à onglets (Alt+G), dispositions nommées dans `layouts.toml` (Alt+L), fenêtre spéciale (Alt+²), envoi à toutes les fenêtres (Alt+Shift+B), animations d'ouverture et de changement d'espace |
| ✅ | Blocs de commandes | barre verte/rouge par commande, Ctrl+↑/↓ pour naviguer, copier la sortie (Ctrl+Shift+O), notification quand une longue commande finit hors de vue |
| ✅ | Liens et chemins | Ctrl+clic : URL dans le navigateur, `fichier:ligne:col` dans l'éditeur ; liens OSC 8 |
| ✅ | Mode copie au clavier | Ctrl+Shift+Espace, déplacements façon vi |
| ✅ | Mode hints | Ctrl+Shift+H : lettres sur les URL, chemins, hash, IP… visibles ; copier, ouvrir ou insérer sans souris |
| ✅ | Vue d'ensemble des espaces | Alt+E : tous les espaces en miniatures vivantes ; clic pour y aller, glisser une fenêtre d'un espace à l'autre |
| ✅ | Effets visuels | écran cathodique (lignes de balayage, vignette, lueur, scintillement) et traînée du curseur, dans Ctrl+Shift+A › Effets visuels |
| ✅ | Suggestions grisées | fin de commande d'après l'historique, → pour accepter : PowerShell, Fish, Zsh (intégrée si zsh-autosuggestions manque) et Bash (dessinée par Aether) |
| ✅ | Règles de fenêtres | `rules.toml` façon windowrule : bordure, voile, étiquette, thème, opacité, confirmation, notification selon l'hôte SSH, la commande, le dossier, le profil ; éditeur dans Apparence › Règles |
| ✅ | Images dans le terminal | Sixel et protocole iTerm (addon image de xterm.js) |
| ✅ | Démarrage | avec Windows, sur l'écran choisi, fenêtré (taille, place) / agrandi / plein écran ; disposition ouverte au lancement : grille de fenêtres et commandes (aefetch, aematrix, aeclock…), plusieurs espaces ; éditeur visuel (couper, redimensionner, commandes, dossiers, profils) et capture des espaces actuels |
| ✅ | Fond d'écran | image derrière les fenêtres (flou, assombrissement) et thème généré depuis ses couleurs |
| ⬜ | Barre latérale | (explorateur, sessions, favoris, historique) |

### Phase 3 — Personnalisation
| | Fonctionnalité | Notes |
|---|---|---|
| ✅ | Configuration TOML | 8 fichiers, commentés, [référence](docs/configuration.md) |
| ✅ | Validation | toutes les erreurs listées avec fichier/ligne/colonne |
| ✅ | Rechargement à chaud | garde la dernière config valide en cas d'erreur |
| ✅ | Sauvegardes | avant toute modification par Aether (`backups/`) |
| ⬜ | Import/export de configurations et dotfiles | |
| ⬜ | Rice Manager (presets complets) | |
| ⬜ | Mode clair automatique selon Windows | deux thèmes clairs existent (Paper, Catppuccin Latte) |

### Phase 4 — Écosystème
| | Fonctionnalité | Notes |
|---|---|---|
| ✅ | WSL | chaque distribution installée devient un profil (Ubuntu, Debian, Arch…) |
| ✅ | Git Bash | détecté |
| ✅ | Bash, Zsh, Fish | via WSL/Git Bash ou profil perso ; `aether-prompt init <shell>` |
| ✅ | SSH | un profil par hôte de `~/.ssh/config`, reconnexion automatique |
| 🟡 | Plugins | fournis : `aefetch`, `aecolors`, `aeclock`, `aesys`, `aegit`, `aepeek`, `aehelp`, `aeproc`, `aenote`, `aematrix`, `aedisk`, `aeport`, `aessh`, `aedocker`, `aelog`, `aejson`, `aehttp`, `aemeteo`, `aemusic` ; 45 plugins d'ambiance (`aefire`, `aepipes`, `aecava`, `aedonut`, `aesynth`, `aeblackhole`, `aefluid`…) ; gestionnaire de fichiers `aefm` ; dans le shell : `aejump`, `aefind`, `aesuggest`, `aefiles` (fonctions `aefm`/`aefiles`), `aehist`, `aenote` ([docs/plugins.md](docs/plugins.md)) ; plugins tiers avec permissions : non commencé |
| 🟡 | Git, monitoring | branche git dans le prompt ; `aesys` en commande ; pas encore dans la barre d'état |

### Phase 5 — Qualité
| | Fonctionnalité | Notes |
|---|---|---|
| 🟡 | Tests | 59 tests Rust + 22 tests TypeScript ; pas encore de tests de bout en bout automatisés |
| 🟡 | Installateur | NSIS et MSI générés par `tauri build`, mais sans les commandes (`aethemes`, `aefetch`…) ; menu contextuel « Ouvrir dans Aether » non fait |
| ✅ | Sessions persistantes (restauration après redémarrage) | espaces, fenêtres, groupes, dispositions, dossiers (`[session] restore`) ; pas le contenu des terminaux |
| ⬜ | Accessibilité poussée (lecteur d'écran) | navigation clavier complète, focus visibles |

## Structure

```text
Aether-Terminal/
├── config/                  configuration par défaut (copiée au 1er lancement)
├── themes/                  thèmes intégrés (aether/ = les 10 thèmes complets, + custom/)
├── crates/
│   ├── aether-config/       schéma TOML, validation, thèmes, édition sûre
│   ├── aether-pty/          sessions ConPTY / PTY
│   ├── aether-shells/       détection des shells, profils
│   ├── aether-prompt/       moteur de ligne de commande + scripts d'init des shells
│   └── aether-cli/          commandes : aether-prompt, aethemes, aefetch, aecolors, aeclock, aesys
├── app/
│   ├── src-tauri/           application Tauri (commandes IPC, surveillance)
│   ├── ui/                  interface TypeScript (xterm.js, Studio de thème)
│   ├── dist/                interface compilée, embarquée dans l'exécutable
│   └── shared/actions.json  liste des actions (partagée Rust ↔ interface)
├── scripts/shell-integration/   PowerShell, Bash/Zsh, Fish
├── assets/                  logo
└── docs/                    architecture, configuration, raccourcis, intégration
```

## Points connus

- `Alt+D` (division) masque « supprimer le mot suivant » de Bash/Readline.
  C'est le raccourci demandé ; `"alt+d" = "none"` dans `keybindings.toml`
  le rend au shell.
- Les shells détectés le sont au démarrage ; installer un shell nécessite de
  relancer Aether.
- Testé sous Linux dans un affichage virtuel : thèmes, Studio,
  `aethemes config`, plugins, intégration zsh/bash/fish. **L'intégration
  PowerShell n'a pas pu être exécutée ici** (pas de PowerShell disponible) :
  c'est le premier point à vérifier sous Windows. Si le prompt ne s'affiche
  pas, `integration = false` dans `[shell]` (main.toml) revient au prompt
  normal, et le message d'erreur de PowerShell m'aidera à corriger.
- PowerShell ne sait pas colorer une commande inconnue pendant la frappe
  (PSReadLine ne vérifie pas les commandes) : seules les erreurs de syntaxe
  prennent la couleur `unknown`. Zsh (avec zsh-syntax-highlighting) et fish le
  font.

Licence : MIT.
