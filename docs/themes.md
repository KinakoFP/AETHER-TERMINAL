# Thèmes

Un thème décrit **tout** l'aspect du terminal : fond, couleurs du texte,
coloration de la ligne tapée, dessin de la ligne de commande et fenêtre.

Trois façons de le changer :

| Où | Comment |
|---|---|
| Dans n'importe quel shell d'Aether | `aethemes config` : liste, aperçu, ↑ ↓, Entrée, confirmation `[O/n]` |
| Studio de thème | `Ctrl+Shift+E`, ou clic sur le nom du thème dans la barre d'état |
| À la main | `theme = "…"` dans `config/appearance.toml` |

Autres commandes : `aethemes list`, `aethemes use <id>`, `aethemes current`,
`aethemes preview <id>`.

## Thèmes fournis

Complets (palette + ligne de commande) : `aether`, `nebula`, `minimal`,
`arch-classic`, `hyprdots`, `nordic`, `neon-city`, `vampire-box`, `paper`
(clair), `phosphor`.

Palettes simples (ligne de commande « deux lignes » par défaut) :
`catppuccin-mocha`, `catppuccin-latte`, `tokyo-night`, `nord`,
`gruvbox-dark`, `dracula`, `rose-pine`, `one-dark`.

## Format d'un fichier de thème

Les fichiers vont dans `themes/custom/` (le Studio les y enregistre). Un thème
qui reprend l'`id` d'un thème fourni le remplace. Seuls `id`, `name`,
`variant`, `[ui]` et `[terminal]` sont obligatoires : le reste est déduit de
la palette.

```toml
id = "mon-theme"
name = "Mon thème"
variant = "dark"            # ou "light"

[ui]                        # barres, onglets, menus
background = "#1e1e2e"
surface = "#181825"
surface_alt = "#313244"
border = "#45475a"
text = "#cdd6f4"
muted = "#7f849c"
accent = "#cba6f7"
danger = "#f38ba8"
success = "#a6e3a1"
warning = "#f9e2af"

[terminal]                  # fond, texte, curseur, sélection + 16 couleurs ANSI
foreground = "#cdd6f4"
background = "#1e1e2e"
cursor = "#f5e0dc"
cursor_text = "#1e1e2e"
selection = "#585b70"
black = "#45475a"
# red, green, yellow, blue, magenta, cyan, white
# bright_black … bright_white

[syntax]                    # couleurs de la ligne en cours de saisie
command = "#a6e3a1"         # open, git, cargo
argument = "#f9e2af"        # ou "command" : même couleur que la commande
flag = "#fab387"            # -m, --release
string = "#94e2d5"          # "texte"
unknown = "#f38ba8"         # commande introuvable (zsh, fish) / erreur (PowerShell)
variable = "#f5c2e7"
comment = "#6c7086"
operator = "#cdd6f4"
number = "#f9e2af"

[prompt]
style = "twoline"           # twoline, powerline, pills, minimal, brackets,
                            # breadcrumb, box, badge, classic
symbol = "❯"                # 1 à 4 caractères
segments = ["user", "path", "git", "duration"]
                            # user, host, path, git, time, duration, shell, status
path_style = "short"        # full, short, name
transient = true            # les commandes validées se réduisent au symbole

[prompt.colors]
user = "#f5c2e7"
host = "#94e2d5"
path = "#89b4fa"
git = "#a6e3a1"
time = "#6c7086"
shell = "#cba6f7"
symbol = "#cba6f7"
symbol_error = "#f38ba8"    # symbole après une commande en échec
connector = "#6c7086"       # ╭─, in, on, crochets
segment_text = "#1e1e2e"    # texte posé sur un segment coloré

[window]                    # facultatif : remplace appearance.toml
opacity = 0.9
effect = "mica"             # none, mica, acrylic, blur
```

Toutes les couleurs sont vérifiées au chargement ; une erreur garde le thème
précédent et s'affiche dans la barre d'état.

## Ce que chaque shell prend en charge

| | Prompt du thème | Prompt transitoire | Couleurs de saisie | Commande inconnue |
|---|---|---|---|---|
| PowerShell 7 / 5.1 | ✅ automatique | ✅ | ✅ (PSReadLine) | erreurs de syntaxe seulement |
| Zsh | ✅ (1 ligne à ajouter) | ✅ | ✅ si zsh-syntax-highlighting est installé | ✅ |
| Fish | ✅ (1 ligne) | — | ✅ natif | ✅ |
| Bash / Git Bash | ✅ (1 ligne) | — | — (Readline ne le permet pas) | — |
| CMD | — | — | — | — |

Voir [shell-integration.md](shell-integration.md).

La forme Powerline et les pastilles utilisent des glyphes (U+E0B0, U+E0B4,
U+E0B6) qu'Aether dessine lui-même : aucune police spéciale n'est nécessaire.
