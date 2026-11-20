# Architecture et choix techniques

## Vue d'ensemble

```text
┌──────────────────────────── Fenêtre Tauri (WebView2) ────────────────────────────┐
│  app/ui (TypeScript, sans framework)                                              │
│  ┌─────────┐ ┌────────────┐ ┌──────────┐ ┌──────────┐ ┌──────────┐ ┌───────────┐ │
│  │ app.ts  │ │ pane.ts    │ │ layout.ts│ │ keys.ts  │ │palette.ts│ │ theme.ts  │ │
│  │ onglets │ │ xterm.js + │ │ arbre de │ │raccourcis│ │ recherche│ │ variables │ │
│  │ barres  │ │ WebGL      │ │ panneaux │ │          │ │ floue    │ │ CSS       │ │
│  └────┬────┘ └─────┬──────┘ └──────────┘ └──────────┘ └──────────┘ └───────────┘ │
│       │ invoke()   │ Channel (octets bruts)                 ▲ événements          │
└───────┼────────────┼────────────────────────────────────────┼─────────────────────┘
        ▼            ▼                                        │
┌──────────────────────── app/src-tauri (Rust) ───────────────┴────────────────────┐
│ commandes IPC · surveillance des fichiers · effets de fenêtre · journal           │
└──────┬─────────────────────────┬─────────────────────────────┬───────────────────┘
       ▼                         ▼                             ▼
 crates/aether-pty        crates/aether-config          crates/aether-shells
 sessions ConPTY          TOML, schéma, validation,     détection PowerShell, CMD,
 (portable-pty)           thèmes, édition sûre          Git Bash, WSL ; profils

 crates/aether-prompt     moteur de ligne de commande (9 formes), scripts d'init
                          pwsh/zsh/bash/fish ; partagé par le Studio (aperçu exact)
 crates/aether-cli        binaires lancés DANS les shells : aether-prompt, aethemes,
                          aefetch, aecolors, aeclock, aesys
```

## Thèmes, prompt et shells

Le prompt et la coloration de la saisie sont dessinés par le **shell**, pas
par le terminal : Aether ne voit que des caractères. D'où le binaire
`aether-prompt`, appelé par le shell à chaque commande (comme Starship), qui
lit le thème actif et renvoie le prompt en couleurs 24 bits. Conséquences :

- un changement de thème (`aethemes`, Studio) s'applique au prompt suivant,
  sans relancer le shell ;
- les couleurs de saisie sont confiées au mécanisme natif de chaque shell
  (PSReadLine, zsh-syntax-highlighting, variables `fish_color_*`), réappliquées
  quand l'empreinte du thème change ;
- le Studio appelle le même moteur (`preview_prompt`) : l'aperçu est le rendu
  réel, pas une imitation.

Chaque responsabilité demandée est séparée :

| Responsabilité | Où |
|---|---|
| Moteur terminal et rendu | xterm.js (+ addon WebGL) dans `app/ui/src/pane.ts` |
| Processus et pseudo-terminaux | `crates/aether-pty` |
| Interface graphique | `app/ui` |
| Configuration | `crates/aether-config` |
| Sessions et profils | `crates/aether-shells` (profils), `aether-pty` (sessions) |
| Intégrations système | `app/src-tauri` (fenêtre, presse-papiers, Explorateur) |
| Plugins | non commencé (voir README) |

## Choix évalués

### Rust pour le cœur — retenu
Gestion mémoire sûre pour du code qui manipule des processus et des E/S en
continu, binaires natifs Windows sans runtime, bon écosystème (portable-pty,
toml, notify). Les crates cœur n'ont aucune dépendance à l'interface : ils
se testent seuls (`cargo test`).

### Tauri 2 pour l'application — retenu
- **Pour** : WebView2 est déjà présent sur Windows 11 (et installé par
  l'installateur sur Windows 10), d'où un binaire léger comparé à Electron ;
  le modèle de permissions (capabilities) permet de n'accorder à
  l'interface **aucun** accès fichiers/shell : tout passe par nos commandes.
  Effets Mica/Acrylic natifs (`set_effects`). Licence MIT/Apache-2.0.
- **Contre** : le rendu passe par une WebView (un peu plus de mémoire qu'un
  terminal 100 % natif comme Alacritty). Accepté : la personnalisation
  visuelle (CSS) est au cœur du projet.
- **Alternative écartée** : interface native wgpu + `alacritty_terminal`.
  Plus rapide en théorie, mais il faudrait réécrire toute l'interface
  (onglets, palette, menus, accessibilité, saisie IME) — coût élevé pour un
  gain qui n'est pas mesurable dans un usage normal.

### ConPTY via portable-pty — retenu
`portable-pty` (projet WezTerm, MIT) encapsule `CreatePseudoConsole`
(Windows 10 1809+) et `openpty` sous Unix. Même API sur les deux systèmes,
donc les tests de sessions tournent sous Linux en CI. Point délicat géré :
sous ConPTY le flux de sortie ne se ferme que quand la pseudo-console est
fermée ; `aether-pty` ferme donc la PTY à la fin du processus puis attend la
fin du lecteur avant de signaler la sortie (aucune sortie perdue).

### Moteur de rendu : xterm.js — retenu
Implémentation VT éprouvée (VS Code, Hyper, Tabby), MIT. True Color, Unicode
11 (largeurs CJK/emoji), applications TUI, souris, « bracketed paste »,
recherche. L'option `windowsPty` informe xterm.js du comportement de ConPTY
(reflow selon le build de Windows, détecté au démarrage).

### GPU : addon WebGL de xterm.js — retenu, avec repli
Le rendu WebGL réduit nettement le coût CPU des sorties volumineuses. En cas
d'échec (pilote, bureau à distance) ou de perte de contexte, le panneau
repasse automatiquement au rendu DOM ; la barre d'état indique le rendu
utilisé (survol de la taille). WebGPU n'apporterait rien de plus ici.

### TOML — retenu (demandé)
`serde` + `deny_unknown_fields` : une faute de frappe dans une clé est
signalée avec fichier, ligne et colonne. Une validation sémantique
complète (plages, couleurs, thèmes et actions existants, doublons de
raccourcis) suit, et **toutes** les erreurs sont listées, pas seulement la
première.

## Flux de données

1. **Démarrage** : `ConfigPaths::bootstrap` crée les fichiers manquants (sans
   jamais en écraser), `aether_shells::detect` trouve les shells, la
   configuration est chargée. Si elle est invalide, la configuration intégrée
   est utilisée et les erreurs sont affichées.
2. **Ouverture d'un panneau** : l'interface appelle `spawn_session` avec un
   `Channel` ; le backend lance le processus dans une PTY et pousse la sortie
   brute (octets) dans le canal ; xterm.js décode l'UTF-8 en gérant les
   caractères coupés entre deux blocs.
3. **Saisie** : `term.onData` → `write_session`. Le collage passe par
   `term.paste` pour respecter le mode « bracketed paste ».
4. **Fin du processus** : événement `session-exit` avec le code de sortie ; le
   panneau propose Entrée (fermer) ou R (relancer).
5. **Rechargement à chaud** : la surveillance ne réagit qu'aux créations,
   modifications et suppressions de `.toml`, regroupe les événements
   (250 ms) et ne recharge que si l'empreinte du contenu a changé. Si la
   nouvelle configuration est invalide, l'ancienne reste active.

## Sécurité

- L'interface n'a aucune permission de fichiers ni de shell (voir
  `app/src-tauri/capabilities/default.json`) ; la CSP n'autorise que l'IPC.
- Aucune commande n'est jamais exécutée automatiquement : un profil ne fait
  que lancer le shell indiqué, à l'ouverture d'un onglet par l'utilisateur.
- Modification d'un fichier utilisateur (changement de thème) : sauvegarde
  horodatée dans `backups/`, écriture atomique, commentaires conservés ;
  refus de modifier un fichier qui ne se lit pas.
- Le journal (`logs/aether.log`) ne contient jamais la saisie ni la sortie
  des terminaux.
- Fermeture : tous les processus enfants sont arrêtés ; un rechargement de
  l'interface arrête les sessions devenues orphelines.
