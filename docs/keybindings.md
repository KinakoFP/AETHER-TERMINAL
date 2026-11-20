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

Les raccourcis d'Aether sont interceptés avant le shell. `Ctrl+Shift+C`
sans sélection est laissé au shell.

## Actions et raccourcis par défaut

| Action | Défaut | Description |
|---|---|---|
| `tab.new` | Ctrl+Shift+T | Nouvel onglet (profil par défaut) |
| `tab.close` | Ctrl+Shift+W | Fermer l'onglet |
| `tab.next` / `tab.prev` | Ctrl+Tab / Ctrl+Shift+Tab | Changer d'onglet |
| `tab.move.left` / `tab.move.right` | — | Réordonner les onglets |
| `pane.split.horizontal` | Alt+Shift+D | Nouveau panneau **en dessous** |
| `pane.split.vertical` | Alt+D | Nouveau panneau **à droite** |
| `pane.close` | Ctrl+Shift+X | Fermer le panneau |
| `pane.focus.next` / `pane.focus.prev` | Alt+→ / Alt+← | Panneau suivant / précédent |
| `pane.swap.next` | — | Échanger avec le panneau suivant |
| `palette.toggle` | Ctrl+Shift+P | Palette de commandes |
| `search.toggle` | Ctrl+Shift+F | Rechercher dans la sortie |
| `clipboard.copy` / `clipboard.paste` | Ctrl+Shift+C / Ctrl+Shift+V | Copier / coller |
| `font.increase` / `font.decrease` / `font.reset` | Ctrl+= / Ctrl+- / Ctrl+0 | Zoom du panneau |
| `terminal.clear` | Ctrl+Shift+K | Effacer le défilement |
| `config.open` | Ctrl+, | Ouvrir le dossier de configuration |
| `studio.open` | Ctrl+Shift+E | Studio de thème |
| `config.reload` | Ctrl+Shift+R | Recharger la configuration |
| `window.toggle-fullscreen` | F11 | Plein écran |
| `profile.menu` | — | Choisir un profil pour un nouvel onglet |
| `theme.menu` | — | Choisir un thème |
| `config.errors` | — | Afficher les erreurs de configuration |

Souris : clic droit = copier la sélection, ou coller s'il n'y en a pas ;
clic molette sur un onglet = le fermer ; double-clic sur un séparateur de
panneaux = 50/50 ; glisser un séparateur = redimensionner.
