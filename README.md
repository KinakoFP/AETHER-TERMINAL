# AETHER TERMINAL

Terminal modulaire pour Windows : onglets, panneaux divisibles, palette de
commandes, 8 thèmes, configuration TOML rechargée à chaud. Rust + Tauri 2 +
ConPTY + xterm.js (rendu WebGL).

> Version 0.1 — Phases 1 et 2 du cahier des charges (`docs/prompt_generation.md`),
> plus une partie de la Phase 3. Le tableau ci-dessous dit précisément ce qui
> marche, ce qui est partiel et ce qui n'est pas commencé.

## Prérequis

| Outil | Version | Installation |
|---|---|---|
| Windows | 10 1809+ (ConPTY) — 11 recommandé (Mica) | |
| Rust | 1.80+ | `winget install Rustlang.Rustup` |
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

**Lancement avec Windows** : dans `%APPDATA%\aether\main.toml`, mettre
`launch_at_startup = true` (section `[general]`). Aether écrit alors une valeur
dans `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` ; la remettre à
`false` la retire. Appliqué au démarrage et à chaud.

Node n'est nécessaire que pour **modifier l'interface** (`app/ui`) : après
changement, `cd app && npm run build` régénère `app/dist` (à versionner).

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
| ✅ | Panneaux divisibles | horizontal/vertical, redimensionnement à la souris, échange, navigation |
| ✅ | Raccourcis configurables | validation, détection des doublons, AZERTY géré |
| ✅ | Palette de commandes | recherche floue : commandes, profils, thèmes |
| ✅ | Thèmes | Catppuccin Mocha/Latte, Tokyo Night, Nord, Gruvbox, Dracula, Rosé Pine, One Dark, + perso |
| ✅ | Profils | détectés + personnalisés (commande, args, dossier, env, thème, police) |
| ✅ | Recherche dans la sortie | casse, regex, précédent/suivant |
| ✅ | Copier-coller | presse-papiers Windows, clic droit, copie à la sélection (option) |
| ✅ | Barre d'état | profil, dossier, code de sortie, taille, pid, thème, erreurs de config |
| 🟡 | Dossier courant / code de sortie | nécessite l'[intégration shell](docs/shell-integration.md) (scripts fournis) |
| 🟡 | Réorganisation | onglets au clavier, panneaux par échange ; pas encore de glisser-déposer |
| ⬜ | Barre latérale | (explorateur, sessions, favoris, historique) |

### Phase 3 — Personnalisation
| | Fonctionnalité | Notes |
|---|---|---|
| ✅ | Configuration TOML | 6 fichiers, commentés, [référence](docs/configuration.md) |
| ✅ | Validation | toutes les erreurs listées avec fichier/ligne/colonne |
| ✅ | Rechargement à chaud | garde la dernière config valide en cas d'erreur |
| ✅ | Sauvegardes | avant toute modification par Aether (`backups/`) |
| ⬜ | Import/export de configurations et dotfiles | |
| ⬜ | Rice Manager (presets complets) | |
| ⬜ | Mode clair automatique selon Windows | un thème clair existe (Catppuccin Latte) |

### Phase 4 — Écosystème
| | Fonctionnalité | Notes |
|---|---|---|
| ✅ | WSL | chaque distribution installée devient un profil (Ubuntu, Debian, Arch…) |
| ✅ | Git Bash | détecté |
| 🟡 | Bash, Zsh, Fish | via WSL/Git Bash ou profil perso ; scripts d'intégration fournis |
| 🟡 | SSH | via un profil `ssh.exe` ; pas de gestionnaire SSH dédié |
| ⬜ | Plugins | `plugins.toml` est réservé et ignoré |
| ⬜ | Git dans la barre d'état, monitoring CPU/RAM | |

### Phase 5 — Qualité
| | Fonctionnalité | Notes |
|---|---|---|
| 🟡 | Tests | 32 tests Rust + 18 tests TypeScript ; pas encore de tests de bout en bout automatisés |
| 🟡 | Installateur | NSIS et MSI générés par `tauri build` ; menu contextuel « Ouvrir dans Aether » non fait |
| ⬜ | Sessions persistantes (restauration après redémarrage) | |
| ⬜ | Accessibilité poussée (lecteur d'écran) | navigation clavier complète, focus visibles |

## Structure

```text
Aether-Terminal/
├── config/                  configuration par défaut (copiée au 1er lancement)
├── themes/                  thèmes intégrés (+ custom/)
├── crates/
│   ├── aether-config/       schéma TOML, validation, thèmes, édition sûre
│   ├── aether-pty/          sessions ConPTY / PTY
│   └── aether-shells/       détection des shells, profils
├── app/
│   ├── src-tauri/           application Tauri (commandes IPC, surveillance)
│   ├── ui/                  interface TypeScript (xterm.js)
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
- Ce code a été compilé et testé sous Linux (tests + application lancée et
  utilisée dans un affichage virtuel). La partie propre à Windows (ConPTY,
  détection PowerShell/CMD/WSL, Mica) n'a pas encore été compilée sur une
  machine Windows : le premier `npx tauri dev` ou la CI Windows le
  confirmeront.

Licence : MIT.
