# Configuration

## Emplacement

| Système | Dossier |
|---|---|
| Windows | `%APPDATA%\Aether\` |
| Linux | `~/.config/aether/` |
| Tous | ou le dossier indiqué par la variable `AETHER_HOME` |

`Ctrl+,` (ou la palette → « Ouvrir le dossier de configuration ») l'ouvre
dans l'Explorateur.

```text
Aether/
├── config/
│   ├── main.toml          général, barre du haut, barre d'état
│   ├── appearance.toml    thème, police, curseur, fenêtre
│   ├── animations.toml    animations de l'interface
│   ├── keybindings.toml   raccourcis
│   ├── profiles.toml      profils de shell
│   ├── plugins.toml       plugins lancés au démarrage
│   ├── layouts.toml       dispositions (grilles, commandes, démarrage)
│   ├── fetch.toml         aefetch
│   └── rules.toml         règles de fenêtres
├── themes/custom/         vos thèmes (.toml)
├── backups/               sauvegardes automatiques avant modification
└── logs/aether.log        journal (sans saisie ni sortie de terminal)
```

Au premier lancement, les fichiers sont créés avec des valeurs par défaut
commentées. Un fichier existant n'est **jamais** écrasé. Supprimer un fichier
le fait recréer au prochain lancement.

## Rechargement à chaud

Enregistrez un fichier : Aether le valide puis l'applique (thème, police,
raccourcis, barres, profils…). S'il y a une erreur, la configuration
précédente reste active, une notification s'affiche et la barre d'état
indique « ⚠ N erreurs de config » ; cliquez dessus pour voir le détail
(fichier, ligne, colonne, message). `Ctrl+Shift+R` force un rechargement.

Ce qui n'est pas rechargé à chaud : les shells **détectés** (au démarrage
seulement) et les processus déjà lancés (un changement de profil s'applique
aux nouveaux panneaux).

## main.toml

| Clé | Valeur | Défaut |
|---|---|---|
| `general.default_profile` | id de profil ou `"auto"` | `"auto"` |
| `general.scrollback` | 0 – 1 000 000 lignes | 10000 |
| `general.confirm_close` | demander avant de fermer un onglet ou la fenêtre si des shells tournent (fermer **un** panneau, Alt+Q, ne demande jamais) | true |
| `general.copy_on_select` | copier ce qui est surligné à la souris | true |
| `general.launch_at_startup` | lancer Aether à l'ouverture de session Windows (clé `HKCU\...\Run`) | false |
| `topbar.enabled` / `topbar.show_profile` | afficher la barre / le profil actif | true |
| `topbar.style` | `tabs` (barre d'onglets) ou `pills` (capsules flottantes, onglets numérotés, heure) | `tabs` |
| `statusbar.enabled` | afficher la barre d'état | true |
| `shell.integration` | charger le moteur de prompt dans PowerShell | true |
| `statusbar.items` | parmi `profile`, `cwd`, `exit`, `size`, `pid` | 4 premiers |

## appearance.toml

| Clé | Valeur |
|---|---|
| `mode` | `classic` (barre d'onglets) ou `tiling` (bureau en tuiles façon Arch, tous thèmes) |
| `theme` | id d'un thème (intégré ou `themes/custom`) |
| `accent` | `#rrggbb` ou `""` (accent du thème) |
| `font.family` | liste CSS de polices |
| `font.size` | 6 – 72 |
| `font.line_height` | 0.8 – 3.0 |
| `font.weight`, `font.weight_bold` | `normal`, `bold`, `100`…`900` |
| `cursor.style` | `block`, `bar`, `underline` |
| `cursor.blink` | true / false |
| `window.style` | `solid` (défaut), `glass`, `brackets`, `neon`, `frost`, `outline` |
| `window.focus` | repère du panneau actif : `accent`, `glow`, `none` |
| `window.inactive_dim` | 0 – 0.8 : assombrit les panneaux inactifs |
| `window.corner_marks` | crochets aux coins du panneau actif |
| `window.opacity` | 0.05 – 1.0 : fond des panneaux. Fixée ici, elle passe avant celle du thème ; absente, c'est celle du thème (sinon 0.92) |
| `window.frame_opacity` | 0 – 1 : fond entre les panneaux (absent : 0 sauf en `solid`) |
| `window.effect` | `none` (fond d'écran net), `mica`, `acrylic`, `blur` (Windows). Fixé ici, il passe avant celui du thème ; absent, celui du thème (sinon `mica`) |
| `window.padding`, `radius`, `border_width`, `gap` | pixels ; `gap` = écart entre panneaux et avec le bord |
| `prompt.style` | forme de la ligne de commande, quel que soit le thème (absent : celle du thème) |

### Bureau en tuiles

Le plus simple : dans appearance.toml, `mode = "tiling"` (ou **Ctrl+Shift+A ›
Mode bureau en tuiles**). Valable pour **tous les thèmes**, comme sous Arch avec
Hyprland :

- **rien autour des fenêtres** : ni barre d'onglets, ni barre d'état, ni
  boutons ; pas de cadre Windows, fenêtre agrandie ;
- fenêtres transparentes (35 % par défaut, `window.opacity` pour changer) ; le
  thème garde ses couleurs mais n'impose plus ni opacité ni effet ; Mica
  (opaque) est remplacé par « aucun » ;
- chaque fenêtre a son **en-tête** `[ ▒ Λ ⌂ dossier ●○ ▒  ⠿  ▒ ✓ ▒ ✕ ]` :
  dossier, place dans le groupe, **zone vide pour la tenir**, statut de la
  dernière commande, fermer ;
- **groupées à la création** : Alt+D / Alt+Shift+D ajoutent une fenêtre au
  groupe de l'espace ; **indépendantes ensuite** : tirer l'en-tête par la zone
  vide (ou **Alt+V**) la détache, elle flotte au-dessus, se déplace et se
  redimensionne par son coin ; la reposer sur l'en-tête d'une fenêtre du groupe
  (ou Alt+V) l'y fait rentrer. Double-clic sur la zone vide : zoom ;
- **Ctrl+Q** ferme la fenêtre active (et Aether si c'était la dernière),
  `exit` aussi ; **Ctrl+1…9** va à l'espace n et le crée s'il n'existe pas,
  son numéro s'affiche au centre une demi-seconde ; Alt+flèches changent de
  fenêtre. L'heure et le système : `aeclock`, `aesys`.

`mode = "classic"` (ou Ctrl+Shift+A › Fenêtre classique) remet la barre
d'onglets et les boutons. `[topbar] enabled = false` dans main.toml retire
toute barre.

Réglage à la main, sans le mode :

Fenêtres presque transparentes, bord fin et espace entre elles :

```toml
[window]
style = "glass"      # ou brackets, neon, frost, outline
opacity = 0.35
gap = 10
radius = 10
border_width = 1
effect = "acrylic"

[prompt]
style = "capsule"
```

et dans main.toml `[topbar] style = "pills"`. Le thème `dusk` va avec ;
`arch-classic` aussi (sa barre `capsule` vient alors de `[prompt]`).

Dans les styles translucides,
Aether retire aussi la bordure de 1 px et l'ombre que Windows dessine autour
de la fenêtre : les panneaux flottent directement sur le fond d'écran.

Sans éditer de fichier : **Ctrl+Shift+A** ouvre le panneau Apparence (aussi
par clic droit sur l'en-tête d'une fenêtre, ou le bouton ◐ de la barre
d'état) : des vignettes pour le mode, le style des fenêtres et l'effet, des
curseurs pour l'opacité, les coins et l'écart, la ligne de commande, un aperçu
et le résumé des choix. Chaque choix s'applique tout de suite ; « Revenir à
l'ouverture » annule les changements faits depuis l'ouverture du panneau.
**Ctrl+Alt+↑ / ↓** rend aussi les fenêtres plus opaques / plus transparentes
sans ouvrir le panneau. Ces réglages sont écrits dans appearance.toml et
main.toml.

Avec `effect = "mica"`, Windows dessine un fond **opaque** teinté derrière
les fenêtres : aucune transparence ne se voit. Régler l'opacité depuis Aether
(Ctrl+Alt+↓ ou le menu Apparence) quitte donc Mica pour « aucun » et le dit.
Acrylique et flou demandent « Effets de transparence » activé dans
Paramètres Windows › Personnalisation › Couleurs. Pour le voir comme sur une
capture de bureau en tuiles, mettez `effect = "none"`.

Mica nécessite Windows 11 ; Acrylic/Blur fonctionnent aussi sous Windows 10.
Sur un système qui ne les gère pas, seul le fond semi-transparent s'applique.

## Thèmes

Tout le détail : [themes.md](themes.md).

Intégrés : `catppuccin-mocha`, `catppuccin-latte` (clair), `tokyo-night`,
`nord`, `gruvbox-dark`, `dracula`, `rose-pine`, `one-dark`.

Thème personnalisé : copiez un fichier de `themes/` du dépôt dans
`themes/custom/`, changez `id` et les couleurs. Un thème personnalisé qui
reprend l'`id` d'un thème intégré le remplace. Toutes les couleurs sont
vérifiées (`#rgb`, `#rrggbb` ou `#rrggbbaa`).

Changer de thème depuis la palette (`Ctrl+Shift+P`, « Thème ») modifie
`appearance.toml` : sauvegarde dans `backups/` d'abord, commentaires
conservés.

## profiles.toml

`ssh_detect = true` (par défaut) ajoute un profil « SSH — hôte » pour chaque
entrée `Host` de `~/.ssh/config` (sans les motifs `*`, `?`, `!` ; les
`Include` ne sont pas suivis). Un profil SSH se **reconnecte tout seul** si
la connexion tombe (2 s, puis 4, 8… jusqu'à 30 s ; Échap annule, Entrée
reconnecte tout de suite). `reconnect = true/false` le règle pour n'importe
quel profil. Les distributions WSL sont détectées toutes seules.

```toml
auto_detect = true   # PowerShell 7, Windows PowerShell, CMD, Git Bash, WSL

[[profile]]
id = "dev"                 # minuscules, chiffres, - ou _
name = "PowerShell — dev"
command = "pwsh.exe"
args = ["-NoLogo"]
cwd = "~/Projets"          # ~ = dossier personnel
env = { RUST_LOG = "debug" }
theme = "tokyo-night"      # facultatif
font_size = 13             # facultatif
```

Ids des profils détectés : `pwsh`, `windows-powershell`, `cmd`, `git-bash`,
`wsl-<distribution>` (ex. `wsl-ubuntu`, `wsl-archlinux`).

- Même `id` qu'un profil détecté : vos champs remplacent les siens.
- `hidden = true` : masque le profil.
- `integration = false` : pas de moteur de prompt pour ce profil.
- SSH : `command = "ssh.exe"`, `args = ["utilisateur@hôte"]` (OpenSSH de
  Windows). Les mots de passe ne sont jamais stockés par Aether : utilisez
  des clés et `ssh-agent`.

## Session, notifications, éditeur (main.toml)

```toml
[general]
images = true          # images dans le terminal (Sixel, protocole iTerm) : aepeek photo.png

[session]
restore = true         # rouvrir espaces, fenêtres, groupes, dispositions et dossiers

[notifications]
long_command = 10      # notification si une commande d'au moins 10 s finit hors de vue (0 = jamais)
when_focused = true    # message dans Aether si vous êtes dans une autre fenêtre d'Aether

[editor]
command = "auto"       # Ctrl+clic sur un chemin : "auto" = VS Code (ou Cursor, Codium), sinon l'appli par défaut
args = []              # ex. ["--goto", "{file}:{line}:{col}"] ; connu pour code, cursor, zed, subl, notepad++, JetBrains
```

La session est enregistrée dans `session.json` (dossier d'Aether) : la
disposition et le dossier de chaque fenêtre, jamais le contenu des
terminaux. Les commandes en cours ne sont pas relancées.

## Disposition, fond d'écran, effets (appearance.toml)

```toml
[tiling]
layout = "dwindle"     # "dwindle", "master" ou "columns" (Alt+A change l'espace en cours)
master_ratio = 0.55    # part de la grande fenêtre en "master" (0.2 à 0.8)

[background]
image = ""             # chemin d'une image ; Ctrl+Shift+A › Fond d'écran › Choisir…
blur = 0               # 0 à 40 px
dim = 0.25             # 0 à 0.9
fit = "cover"          # "cover", "contain", "center", "tile"

[effects]
crt = "off"            # écran cathodique : "off", "subtle", "strong"
cursor_trail = false   # traînée du curseur quand il saute (façon Neovide)
```

`[effects]` se règle aussi dans Ctrl+Shift+A › Effets visuels. « subtle »
ajoute des lignes de balayage fines et une vignette légère ; « strong » les
marque davantage, fait luire les caractères et scintiller l'écran (coupé si
les animations sont désactivées ou si le système demande moins de mouvement).

Le panneau Apparence crée aussi un thème « Fond d'écran »
(`themes/custom/fond-ecran.toml`) aux couleurs de l'image : fond sombre
teinté par l'image, accent tiré de sa couleur vive dominante, 16 couleurs
prises dans l'image quand elle en a de proches (façon pywal).

## animations.toml

```toml
enabled = true
duration_ms = 140
windows = "pop"        # ouverture/fermeture : "pop", "slide", "fade", "none"
workspaces = "slide"   # changement d'espace : "slide", "fade", "none"
```

## fetch.toml

Réglages d'`aefetch`. Le plus simple : `aefetch --config` (aperçu en direct,
`s` enregistre). Le fichier est commenté ; les principaux réglages :

```toml
modules = ["title", "rule", "os", "kernel", "uptime", "shell", "terminal", "theme", "font", "cpu", "memory", "blank", "palette"]

[layout]
logo_position = "left"   # left, right, top, none
frame = "none"           # none, rounded, sharp, double, heavy
keys = "text"            # text, icons, both
separator = " "
title = "{user}@{host}"

[logo]
kind = "aether"          # aether, auto, arch, windows, linux, apple, debian, ubuntu, fedora, small, file, image, none
image = ""               # kind = "image" : png, jpg, gif
color = "theme"          # theme, accent, gradient, rainbow, #rrggbb

[labels]
memory = "RAM"
```

Lignes disponibles : title, rule, os, host, kernel, uptime, shell, terminal,
profile, theme, font, cpu, cpu_usage, memory, swap, disk, disks, ip, locale,
processes, date, time, palette, blank, et `"text:…"` pour une ligne libre.
Dans un dessin ASCII (`kind = "file"`), `{1}` à `{6}` changent de couleur
(accent, seconde couleur, rouge, vert, bleu, jaune).

## Démarrage (main.toml › [startup])

Comment s'ouvre Aether, sur quel écran, et avec quoi dedans. Le plus simple :
Ctrl+Shift+A › **Démarrage** (carte des écrans, place de la fenêtre,
disposition à ouvrir, « Essayer la fenêtre maintenant »).

```toml
[general]
launch_at_startup = true   # lancer Aether avec Windows

[startup]
window = "fullscreen"      # "default", "windowed", "maximized", "fullscreen"
monitor = 2                # 1 = écran principal, 2, 3… = les autres de gauche à droite
width = 70                 # "windowed" : taille en % de l'écran
height = 75
position = "center"        # center, left, right, top, bottom, top-left, top-right, bottom-left, bottom-right
layout = "accueil"         # disposition de layouts.toml ouverte au lancement ("" = session précédente)
only_at_boot = false       # true : seulement quand Aether démarre avec Windows
```

## layouts.toml

Des espaces prêts à l'emploi : ouverts par Alt+L, la palette, ou au
lancement (`[startup] layout`).

**Éditeur visuel** : Ctrl+Shift+A › onglet **Dispositions** (ou palette ›
« Éditeur de dispositions »). À gauche la liste (nouvelle, dupliquer,
supprimer) ; au centre le plan de l'espace : cliquez une case, coupez-la
(« ⇆ à droite », « ⇅ en dessous »), supprimez-la, tirez les séparateurs
(double-clic : moitié-moitié), ou partez d'une grille 2×2, 3×2… ; à droite,
la commande de la case (suggestions aefetch, aematrix, aeclock…), son
dossier et son profil. Plusieurs espaces par disposition, renommage,
« Au lancement d'Aether », « Essayer » avant d'enregistrer. Rien n'est écrit
avant « Enregistrer » (sauvegarde de l'ancien fichier dans `backups/`).

Autre façon, par capture :
arrangez vos fenêtres (divisions, groupes, plusieurs espaces), lancez dans
chacune ce que vous voulez, puis palette › **« Enregistrer les espaces comme
disposition… »** : chaque fenêtre est enregistrée à sa place et à sa taille,
avec son dossier et sa dernière commande (modifiable avant d'enregistrer).

À la main, avec une **grille** : chaque chaîne est une rangée, chaque mot une
case ; un même nom sur plusieurs cases forme une seule fenêtre (rectangle).

```toml
[[layout]]
id = "accueil"
name = "Accueil"
grid = [
  "fetch fetch m1 m2",     # en haut à droite : 4 fenêtres égales
  "fetch fetch m3 m4",
  "sys   sys   clock clock",
  "sys   sys   clock clock",
]
columns = [1, 1, 1, 1]     # largeurs relatives (facultatif)
rows = [1, 1, 1, 1]        # hauteurs relatives (facultatif)

[layout.cells]             # ce qui tourne dans chaque case (sinon un shell)
fetch = "aefetch"
m1 = "aematrix"
m2 = "aematrix --color cyan"
clock = "aeclock"
sys = { command = "aesys", cwd = "~", profile = "pwsh" }
```

Plusieurs espaces d'un coup (Ctrl+1, Ctrl+2…) :

```toml
[[layout]]
id = "travail"
[[layout.workspace]]
grid = ["edit edit term", "edit edit logs"]
cells = { edit = "nvim .", logs = "npm run dev" }
[[layout.workspace]]
grid = ["a b"]
cells = { a = "aesys", b = "aeproc" }
```

La forme d'origine (liste de fenêtres + `arrangement`) reste valable :

```toml
[[layout]]
id = "dev"
arrangement = "master"
cwd = "~/projets/mon-app"
[[layout.pane]]
command = "nvim ."
[[layout.pane]]
command = "npm run dev"
```

Une grille doit pouvoir se découper en divisions successives (comme avec
Alt+D) : quatre fenêtres imbriquées « en moulinet » sont refusées, avec un
message qui le dit.

## rules.toml

Règles de fenêtres, façon `windowrule` de Hyprland : quand une fenêtre
correspond aux conditions, les effets s'appliquent tout seuls, et
disparaissent quand elle ne correspond plus (fin de la commande, `cd`…).

**Éditeur** : Ctrl+Shift+A › onglet **Règles** (ou palette › « Règles de
fenêtres »). Liste à gauche (l'ordre est la priorité : la dernière règle
l'emporte), modèles prêts (Production SSH, Conteneurs, Serveur de dev,
Éditeur), conditions et effets, aperçu, et la liste des fenêtres ouvertes qui
correspondent **en ce moment**. Rien n'est écrit avant « Enregistrer ».

```toml
[[rule]]
name = "Production"
ssh = "prod"              # hôte SSH : profil SSH ou commande « ssh … » en cours
border = "#f38ba8"        # bordure
tint = "#f38ba8"          # voile coloré sur le fond
label = "PROD"            # étiquette dans l'en-tête
confirm_close = true      # demander avant de fermer

[[rule]]
name = "Serveur de dev"
command = "npm (run )?dev|vite"   # commande en cours
opacity = 0.85
notify = true             # notifier à la fin de chaque commande, même courte

[[rule]]
cwd = "projets[\\/]client"   # dossier courant
theme = "catppuccin-latte"     # thème du terminal
font_size = 15
```

Conditions : `profile`, `cwd`, `command`, `title`, `ssh` — expressions
régulières sans distinction de casse (un texte simple marche aussi ; une
expression invalide est cherchée telle quelle). Toutes celles indiquées
doivent correspondre, et il en faut au moins une. `enabled = false` désactive
une règle sans la supprimer.

## keybindings.toml

Voir [keybindings.md](keybindings.md).
