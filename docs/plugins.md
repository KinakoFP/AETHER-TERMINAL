# Plugins

Des commandes fournies avec Aether, utilisables dans n'importe quel shell
d'un onglet Aether. Elles prennent automatiquement les couleurs du thème
actif.

| Commande | Ce qu'elle fait | Accès |
|---|---|---|
| `aefetch` | Infos système façon neofetch / fastfetch. **`aefetch --config`** règle tout avec aperçu en direct : logo (9 intégrés, dessin ASCII, image), position, marges, cadre, séparateur, symboles, lignes (24 au choix + textes libres) et leur ordre, noms, couleurs, affichage à l'ouverture. Réglages dans `fetch.toml` | lecture système, écrit `fetch.toml` et `plugins.toml` avec sauvegarde |
| `aecolors` | Les 16 couleurs du thème (`--names` pour les valeurs) | aucun |
| `aeclock` | Grande horloge en blocs, `q` pour quitter | aucun |
| `aesys` | Moniteur CPU, mémoire, swap, réseau, disques, `q` pour quitter | lecture système |
| `aethemes` | Choisir un thème (`aethemes config`) | écrit `appearance.toml` (avec sauvegarde) |
| `aegit` | État git : Espace indexe, `a` tout, `c` valide, `p` pousse, `P` tire (façon lazygit) | lance `git` dans le dossier courant |
| `aepeek fichier` | Fichier en couleurs, numéros de ligne, lignes modifiées marquées `+ ~ _` (façon bat) | lecture du fichier, `git diff` |
| `aematrix` | Pluie de caractères façon Matrix aux couleurs du thème (`--color cyan`, `--speed 1-5`, `--density`, `--chars binaire`) ; Espace pause, `c` couleur, `q` quitte | aucun |
| `aeproc` | Gestionnaire de processus : tri (Tab), filtre (tapez), arrêt (Suppr, confirmation). `aeproc --list` sans interface | lecture système, arrêt de processus sur demande |
| `aenote` | Notes et tâches par projet : `aenote add …`, `aenote`, `aenote done 2`, `aenote rm 1`, `aenote clear`, `aenote edit`, `aenote all`, `-g` pour les notes globales | écrit `data/notes/` |
| `aehelp` | Guide de tout Aether : chaque commande et à quoi elle sert, avec vos raccourcis réels. `aehelp aejump` détaille une commande, `aehelp raccourcis` liste tous les raccourcis, `aehelp git` (tar, ssh, docker…) donne des exemples hors ligne façon tldr, `aehelp mot` cherche partout | lecture de la configuration |

## Plugins branchés dans le shell

Activés par la liste `enabled` de `plugins.toml` (tous par défaut). Ils sont
installés par `aether-prompt init`, donc dans PowerShell automatiquement et
dans Bash, Zsh et Fish avec la ligne d'[intégration](shell-integration.md).

| Plugin | Ce qu'il fait | PowerShell | Bash | Zsh | Fish |
|---|---|---|---|---|---|
| `aejump` | `j motif` va dans le dossier fréquent qui correspond, `ji` pour choisir dans la liste (façon zoxide). Les dossiers sont notés à chaque prompt dans `data/jump.tsv`. `aejump list`, `aejump remove` | ✅ | ✅ | ✅ | ✅ |
| `aefind` | Ctrl+T insère un fichier, Ctrl+R remplace la ligne par une commande de l'historique, Alt+C va dans un dossier (façon fzf) | ✅ | ✅ | ✅ | ✅ |
| `aesuggest` | Fin de commande proposée en gris d'après l'historique, → pour accepter | ✅ PSReadLine 2.1+ | ⬜ impossible en Bash | ✅ si zsh-autosuggestions est installé | ✅ natif |
| `aefiles` | Explorateur en 3 colonnes (h j k l, `.` fichiers cachés) ; `q` quitte **et le shell va dans le dossier** ; Échap quitte sans bouger | ✅ | ✅ | ✅ | ✅ |
| `aehist` | Historique enrichi façon atuin : chaque commande est retenue avec son dossier, son code de sortie, sa durée et le shell (`data/history.tsv`). **Ctrl+R** ouvre `aehist` à la place de l'historique simple : Tab restreint à ce dossier, ce shell ou aux échecs. `aehist stats`, `aehist list`, `aehist import pwsh` reprend l'historique existant. Une commande qui commence par une espace n'est pas retenue | ✅ | ✅ (sans durée) | ✅ | ✅ |
| `aenote` | En entrant dans un projet qui a des notes ouvertes, un rappel s'affiche au-dessus du prompt | ✅ | ✅ | ✅ | ✅ |

Les raccourcis et le nom de `j` se changent dans `plugins.toml` :

```toml
enabled = ["aejump", "aefind", "aesuggest", "aefiles", "aehist", "aenote"]

[aefind]
files = "ctrl+t"     # ctrl+lettre ou alt+lettre, "" pour aucun
history = "ctrl+r"
folders = "alt+c"

[aejump]
command = "j"
```

## Au démarrage

Dans `plugins.toml` :

```toml
[startup]
fetch = true   # aefetch à l'ouverture de chaque shell intégré
```

Seuls des plugins fournis avec Aether peuvent être lancés ainsi : le fichier
n'accepte aucune commande libre.

## Pas encore fait

Plugins tiers (installation, permissions déclarées, isolation), `aebonsai`,
`aepipes`, `aeweather`, `aepomo` de la maquette. La synchronisation de
l'historique entre machines (comme atuin sync) n'est pas faite.
