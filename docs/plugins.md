# Plugins

Des commandes fournies avec Aether, utilisables dans n'importe quel shell
d'un onglet Aether. Elles prennent automatiquement les couleurs du thème
actif.

| Commande | Ce qu'elle fait | Accès |
|---|---|---|
| `aefetch` | Infos système façon neofetch : OS, noyau, uptime, shell, terminal, thème, police, CPU, mémoire, palette | lecture système |
| `aecolors` | Les 16 couleurs du thème (`--names` pour les valeurs) | aucun |
| `aeclock` | Grande horloge en blocs, `q` pour quitter | aucun |
| `aesys` | Moniteur CPU, mémoire, swap, réseau, disques, `q` pour quitter | lecture système |
| `aethemes` | Choisir un thème (`aethemes config`) | écrit `appearance.toml` (avec sauvegarde) |
| `aegit` | État git : Espace indexe, `a` tout, `c` valide, `p` pousse, `P` tire (façon lazygit) | lance `git` dans le dossier courant |
| `aepeek fichier` | Fichier en couleurs, numéros de ligne, lignes modifiées marquées `+ ~ _` (façon bat) | lecture du fichier, `git diff` |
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

Les raccourcis et le nom de `j` se changent dans `plugins.toml` :

```toml
enabled = ["aejump", "aefind", "aesuggest", "aefiles"]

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
`aepipes`, `aeweather`, `aepomo` de la maquette. Un historique enrichi
(dossier, durée, code de sortie de chaque commande, façon atuin) n'est pas
fait : Ctrl+R s'appuie sur l'historique du shell.
