# Raccourcis clavier

Format : `"combinaison" = "action"` dans la table `[bindings]` de
`keybindings.toml`. Modificateurs : `ctrl`, `alt`, `shift`, `meta`, dans
n'importe quel ordre et casse. Touches nommées : `tab`, `enter`, `escape`,
`space`, `backspace`, `delete`, `insert`, `home`, `end`, `pageup`,
`pagedown`, `up`, `down`, `left`, `right`, `plus`, `f1`…`f24`.

Vos raccourcis s'ajoutent aux raccourcis par défaut et les remplacent pour
la même combinaison. `"none"` désactive une combinaison par défaut :

```toml
[bindings]
"alt+d" = "none"                       # rend Alt+D à Bash (supprimer le mot)
"ctrl+shift+d" = "pane.split.vertical"
```

Les lettres suivent la disposition du clavier (Ctrl+Maj+T fonctionne en
AZERTY) ; les chiffres et la ponctuation sont aussi reconnus par touche
physique (Ctrl+0 fonctionne en AZERTY bien que la touche produise « à »).

Les raccourcis d'Aether sont interceptés avant le shell. `Ctrl+C` et
`Ctrl+Shift+C` copient s'il y a une sélection ; sans sélection, ils sont
laissés au shell (Ctrl+C interrompt la commande comme d'habitude). Avec
`copy_on_select` (activé par défaut), surligner à la souris suffit à copier ;
`Ctrl+V` colle.

Alt+1…9 est aussi l'argument numérique de Readline et PSReadLine, et Alt+D
« supprimer le mot suivant » : `"alt+1" = "none"` les rend au shell.

## Actions et raccourcis par défaut

| Action | Défaut | Description |
|---|---|---|
| `tab.new` | Ctrl+Shift+T | Nouvel onglet (profil par défaut) |
| `tab.close` | Ctrl+Shift+W | Fermer l'onglet |
| `tab.next` / `tab.prev` | Ctrl+Tab / Ctrl+Shift+Tab | Changer d'onglet |
| `tab.move.left` / `tab.move.right` | — | Réordonner les onglets |
| `tab.goto.1` … `tab.goto.9` | Ctrl+1 … Ctrl+9 | Aller à l'onglet (espace) n, créé s'il n'existe pas |
| `workspace.overview` | Alt+E | **Vue d'ensemble des espaces** : une carte par espace avec ses fenêtres en miniatures vivantes. Clic ou Entrée : aller à l'espace ; clic sur une fenêtre : y aller ; **glisser une fenêtre sur une autre carte** : l'y déplacer (sur « + » : nouvel espace) ; flèches, 1 à 9, Échap |
| `pane.split.horizontal` | Alt+Shift+D | Nouveau panneau **en dessous** |
| `pane.split.vertical` | Alt+D | Nouveau panneau **à droite** |
| `pane.close` | Ctrl+Q, Alt+Q, Ctrl+Shift+X | Fermer le panneau courant (son shell est arrêté, sans question) |
| `pane.close.others` | Alt+Shift+Q | Fermer tous les autres panneaux de l'onglet |
| `pane.focus.left` / `right` / `up` / `down` | Alt+flèches | Panneau voisin dans cette direction |
| `pane.focus.1` … `pane.focus.9` | Alt+1 … Alt+9 | Aller au panneau n (numéro affiché dans son coin) |
| `pane.focus.last` | Alt+O | Revenir au panneau précédent |
| `pane.switcher` | Alt+S | Sélecteur : tous les panneaux de tous les onglets, recherche floue |
| `pane.float.toggle` | Alt+V | **Détacher toutes les fenêtres** de l'onglet : chacune se déplace (tenir son en-tête) et se redimensionne (coin en bas à droite) librement ; double-clic sur l'en-tête = remplir l'onglet. Alt+V à nouveau les regroupe, dans leur ordre |
| `pane.float.one` | Alt+Shift+V | Détacher seulement la fenêtre active (ou la remettre dans le groupe) |
| `pane.moveto.1` … `pane.moveto.9` | Alt+Shift+1 … Alt+Shift+9 | Mettre la fenêtre active à la position n (ex. la 1re en 5e avec Alt+Shift+5). Aussi : tenir l'en-tête d'une fenêtre et le lâcher sur celui d'une autre pour prendre sa place |
| `pane.zoom` | Alt+Z | Afficher le panneau seul dans l'onglet (Alt+Z pour revenir) |
| `pane.focus.next` / `pane.focus.prev` | Alt+PageDown / Alt+PageUp | Panneau suivant / précédent dans l'ordre |
| `pane.swap.next` / `pane.swap.prev` | Alt+Shift+→ / Alt+Shift+← | Échanger avec le panneau suivant / précédent |
| `scratchpad.toggle` | Alt+² (Alt+\` en QWERTY) | **Fenêtre spéciale** : un terminal par-dessus tout, qui se cache aussitôt (comme le *special workspace* de Hyprland). Son shell continue de tourner quand elle est cachée |
| `layout.cycle` | Alt+A | Disposition de l'espace : dwindle (arbre) → master (une grande + pile) → colonnes |
| `layout.menu` | Alt+L | Ouvrir une disposition nommée de `layouts.toml` (fenêtres, dossiers, commandes) |
| `layout.editor` | — | Éditeur visuel des dispositions (panneau Apparence › Dispositions) |
| `layout.save` | — | Enregistrer les espaces ouverts comme disposition (place et taille de chaque fenêtre, dossier, commande), et en option l'ouvrir au lancement |
| `group.toggle` | Alt+G | **Groupe à onglets** : la fenêtre suivante rejoint la case de la fenêtre active, en onglets ; Alt+G à nouveau défait le groupe. Aussi : tenir un en-tête et le lâcher sur un autre **avec Maj** |
| `group.next` / `group.prev` | Alt+W / Alt+Shift+W | Onglet suivant / précédent du groupe |
| `pane.broadcast.toggle` | Alt+Shift+B | Taper dans **toutes les fenêtres** de l'espace en même temps (bord orange tant que c'est actif) |
| `block.prev` / `block.next` | Ctrl+↑ / Ctrl+↓ | Remonter à la commande précédente / suivante (blocs de commandes) |
| `block.copy.output` | Ctrl+Shift+O | Copier la sortie de la dernière commande |
| `block.select.output` | — | Sélectionner la sortie de la dernière commande |
| `hints.mode` | Ctrl+Shift+H | **Mode hints** façon kitty : chaque URL, chemin, hash git, IP, e-mail, UUID ou grand nombre visible reçoit une ou deux lettres. Les taper **copie** l'élément ; Maj+lettres **ouvre** (navigateur, éditeur à la ligne) ; Tab change l'action (copier → insérer dans la ligne → ouvrir) ; Retour arrière efface une lettre ; Échap sort |
| `rules.editor` | — | Règles de fenêtres (panneau Apparence › Règles) |
| `copy.mode` | Ctrl+Shift+Espace | **Mode copie au clavier** façon vi : ←↓↑→ ou hjkl, w b e, 0 ^ $, g G, H M L, Ctrl+U/D, `v` sélection, `V` lignes, `y` ou Entrée copie, `/` cherche, Échap sort |
| `wallpaper.pick` / `wallpaper.theme` | — | Choisir une image de fond / créer un thème à ses couleurs |
| `palette.toggle` | Ctrl+Shift+P | Palette de commandes |
| `appearance.menu` | Ctrl+Shift+A | Panneau Apparence : mode, style des fenêtres, opacité, effet, coins, écart, ligne de commande, avec aperçu |
| `window.opacity.increase` / `decrease` | Ctrl+Alt+↑ / Ctrl+Alt+↓ | Fenêtres plus opaques / plus transparentes (5 % par cran) |
| `search.toggle` | Ctrl+Shift+F | Rechercher dans la sortie |
| `clipboard.copy` / `clipboard.paste` | Ctrl+C ou Ctrl+Shift+C / Ctrl+V ou Ctrl+Shift+V | Copier (si sélection) / coller |
| `font.increase` / `font.decrease` / `font.reset` | Ctrl+= / Ctrl+- / Ctrl+0 | Zoom du panneau |
| `terminal.clear` | Ctrl+Shift+K | Effacer le défilement |
| `config.open` | Ctrl+, | Ouvrir le dossier de configuration |
| `studio.open` | Ctrl+Shift+E | Studio de thème |
| `config.reload` | Ctrl+Shift+R | Recharger la configuration |
| `window.toggle-fullscreen` | F11 | Plein écran |
| `window.toggle-maximize` | Alt+M | Agrandir la fenêtre d'Aether, ou la remettre en petit (marche aussi en bureau en tuiles, où la bande du haut apparaît quand la souris touche le bord) |
| `window.minimize` | — | Réduire Aether dans la barre des tâches |
| `profile.menu` | — | Choisir un profil pour un nouvel onglet |
| `theme.menu` | — | Choisir un thème |
| `config.errors` | — | Afficher les erreurs de configuration |

Souris : clic droit = copier la sélection, ou coller s'il n'y en a pas ;
clic molette sur un onglet = le fermer ; double-clic sur un séparateur de
panneaux = 50/50 ; glisser un séparateur = redimensionner.

**Ctrl+clic** sur un lien (`https://…`) l'ouvre dans le navigateur ; sur un
chemin (`src/app.ts:42:7`, `main.c(12,5)`, `~/notes.md`, `C:\x\y.txt`) il
l'ouvre dans l'éditeur de `main.toml › [editor]`, à la bonne ligne. Seuls
les chemins qui existent sont soulignés. Dans un shell WSL, les chemins
Linux sont ouverts par `\\wsl.localhost\<distribution>`.

**Blocs de commandes** : avec l'intégration du shell, chaque commande
terminée reçoit une barre dans la marge (verte si elle a réussi, rouge
sinon) et un repère dans la barre de défilement. Un clic sur la barre :
copier la sortie, copier la commande, sélectionner la sortie, relancer.
