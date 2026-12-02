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
| `aedisk` | Ce qui prend de la place, façon ncdu : comptage en arrière-plan, tri par taille avec barres, `→`/`←` pour descendre et remonter, `d` corbeille, `D` suppression définitive (confirmées), `o` ouvrir, `r` recompter. `aedisk --list . 20` sans interface | lecture du disque, corbeille ou suppression sur demande |
| `aeport` | Ports en écoute avec le programme et son PID (« toutes » = joignable depuis le réseau, « locale » = cette machine). `aeport 3000` dit qui tient le port ; `k` arrête le programme (confirmation), `o` ouvre `http://localhost:port`, `u` montre l'UDP | lance `netstat` (Windows), `lsof` (macOS), `ss` (Linux) ; arrêt de processus sur demande |
| `aessh` | Serveurs de `~/.ssh/config` (adresse, utilisateur, port, clé, rebond) : Entrée connecte, `t` ouvre un tunnel `ssh -N -L` gardé tant qu'aessh est ouvert, `c`/`C` envoient ou récupèrent un fichier (scp), `a` ajoute un serveur, `e` édite la config, `w` ouvre le serveur dans une nouvelle fenêtre d'Aether | lit et complète `~/.ssh/config`, lance `ssh` / `scp` |
| `aedocker` | Conteneurs et images Docker ou Podman, rafraîchis toutes les 2 s : `s` démarrer/arrêter, `r` redémarrer, `l` journaux en direct, `e` shell dans le conteneur, `d` supprimer (confirmation), Tab pour les images | lance `docker` (ou `podman`) |
| `aelog` | Suit un journal en couleurs (`aelog app.log` ou `cmd \| aelog`) : niveaux colorés, `/` filtre, `e` erreurs seulement, Espace pause, `w` repli des lignes, reprise après rotation | lecture du fichier ou de l'entrée |
| `aejson` | JSON en arbre repliable (`aejson f.json`, `cmd \| aejson`) : recherche, `y` copie la valeur, `p` le chemin (`.users[0].name`), `E`/`C` tout ouvrir ou fermer. `aejson f.json .chemin` affiche une valeur ; redirigé, il réindente | lecture ; copie par OSC 52 |
| `aehttp` | Requêtes HTTP façon httpie par `curl` : `aehttp POST :3000/users nom=Ana age:=31 X-Id:7 q==chat`. Statut coloré, temps, en-têtes, corps JSON réindenté. Sans argument : formulaire (F5 envoie, F2 historique dans `data/aehttp.tsv`) | lance `curl`, écrit `data/aehttp.tsv` |
| `aemeteo` | Météo de [wttr.in](https://wttr.in) : icône, température en grand, ressenti, vent, soleil, 3 jours. `aemeteo Lyon`, `--line` pour une ligne, `--watch` en plein écran. Ville par défaut : `$AETHER_METEO`. Réponses gardées 10 min dans `data/` | lance `curl` vers wttr.in |
| `aemusic` | Morceau en cours et télécommande (Espace, `n`, `b`) avec égaliseur décoratif ; `--line` pour une barre d'état. Windows : tout lecteur du panneau média ; macOS : Spotify ou Musique ; Linux : `playerctl` | pilote le lecteur de musique |

## Plugins branchés dans le shell

Activés par la liste `enabled` de `plugins.toml` (tous par défaut). Ils sont
installés par `aether-prompt init`, donc dans PowerShell automatiquement et
dans Bash, Zsh et Fish avec la ligne d'[intégration](shell-integration.md).

| Plugin | Ce qu'il fait | PowerShell | Bash | Zsh | Fish |
|---|---|---|---|---|---|
| `aejump` | `j motif` va dans le dossier fréquent qui correspond, `ji` pour choisir dans la liste (façon zoxide). Les dossiers sont notés à chaque prompt dans `data/jump.tsv`. `aejump list`, `aejump remove` | ✅ | ✅ | ✅ | ✅ |
| `aefind` | Ctrl+T insère un fichier, Ctrl+R remplace la ligne par une commande de l'historique, Alt+C va dans un dossier (façon fzf) | ✅ | ✅ | ✅ | ✅ |
| `aesuggest` | Fin de commande proposée en gris d'après l'historique (d'abord celles lancées dans ce dossier) ; → ou Fin l'accepte, Ctrl+→ / Alt+F mot par mot | ✅ PSReadLine 2.1+ | ✅ dessinée par Aether (historique aehist + commandes de la session) | ✅ zsh-autosuggestions s'il est installé, sinon intégrée | ✅ natif |
| `aefiles` | Installe **`aefm`** (et son ancien nom `aefiles`) : `q` quitte **et le shell va dans le dossier** ; Échap quitte sans bouger. Voir [aefm](#aefm--gestionnaire-de-fichiers) | ✅ | ✅ | ✅ | ✅ |
| `aehist` | Historique enrichi façon atuin : chaque commande est retenue avec son dossier, son code de sortie, sa durée et le shell (`data/history.tsv`). **Ctrl+R** ouvre `aehist` à la place de l'historique simple : Tab restreint à ce dossier, ce shell ou aux échecs. `aehist stats`, `aehist list`, `aehist import pwsh` reprend l'historique existant. Une commande qui commence par une espace n'est pas retenue | ✅ | ✅ (sans durée) | ✅ | ✅ |
| `aenote` | En entrant dans un projet qui a des notes ouvertes, un rappel s'affiche au-dessus du prompt | ✅ | ✅ | ✅ | ✅ |

Les raccourcis et le nom de `j` se changent dans `plugins.toml` :

```toml
enabled = ["aejump", "aefind", "aesuggest", "aefiles", "aehist", "aenote"]   # aefiles = fonctions aefm et aefiles

[aefind]
files = "ctrl+t"     # ctrl+lettre ou alt+lettre, "" pour aucun
history = "ctrl+r"
folders = "alt+c"

[aejump]
command = "j"
```

## aefm — gestionnaire de fichiers

Trois colonnes façon yazi / ranger : dossier parent, dossier courant, aperçu
(texte numéroté, contenu d'un dossier, **image** dans Aether). `?` affiche
toutes les touches, `aefm --help` aussi.

| Touches | Effet |
|---|---|
| h j k l, flèches | se déplacer, entrer, remonter |
| Entrée, o | entrer dans un dossier / ouvrir un fichier avec son application |
| g G, PgPréc PgSuiv | début, fin, page |
| ~ − | dossier personnel, dossier précédent |
| Espace, Ctrl+A | marquer un élément / tout marquer (les commandes agissent sur les éléments marqués, sinon sur celui sous le curseur) |
| y x p | copier, couper, coller ici (jamais d'écrasement : `rapport (2).txt`) |
| r | renommer (le curseur se place avant l'extension) |
| a | créer un fichier ; `nom/` crée un dossier, `a/b/c.txt` crée les dossiers intermédiaires |
| d | mettre à la **corbeille** (confirmation o / n) |
| D | supprimer **définitivement** (confirmation) |
| / | filtrer en tapant ; Entrée garde le filtre, Échap l'enlève |
| s S | trier par nom, taille, date, type ; inverser |
| . | fichiers cachés |
| m + lettre, ' + lettre | poser un signet sur ce dossier, y aller (gardés dans `data/aefm-marks.tsv`) |
| e | éditer dans le terminal (`$VISUAL`, `$EDITOR`, sinon nano / Notepad) |
| : | lancer une commande dans ce dossier, puis revenir |
| R | relire le dossier |
| q | quitter et aller dans ce dossier |
| Échap | enlever les marques, puis le filtre, vider le presse-papiers, puis quitter sans bouger |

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
