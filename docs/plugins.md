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

## Plugins d'ambiance

Des animations en plein écran, en caractères seulement, aux couleurs du
thème actif. Elles se redimensionnent avec la fenêtre et vont bien dans une
case d'une disposition de démarrage (`layouts.toml`). Toutes partagent les
mêmes touches de base : **Espace** pause, **+ / -** vitesse, **?** aide,
**q** ou **Échap** pour quitter, et l'option `--speed 1-5`. `aehelp <nom>`
détaille chacune.

| Commande | Ce qu'elle fait | Options | Touches propres |
|---|---|---|---|
| `aefire` | Feu de cheminée en caractères (façon doom fire) | `--palette braise\|glace\|spectre\|foret` | ↑ ↓ intensité, ← → vent, `c` palette |
| `aerain` | Pluie, éclaboussures et orage | `--orage`, `--averse 1-10` | ← → vent, ↑ ↓ averse, `o` orage |
| `aesnow` | Neige qui dérive et s'entasse en bas | `--densite 1-10` | ↑ ↓ densité, ← → vent, `r` déblayer |
| `aelava` | Lampe à lave | `--bulles 2-12` | ↑ ↓ bulles, `c` couleur |
| `aestars` | Voyage dans les étoiles | `--cpu` (vitesse liée au CPU), `--warp` | ↑ ↓ vitesse, `w` hyperespace |
| `aeorbit` | Système solaire, planètes à leur position du jour | `--fixe` | ← → vitesse du temps, `t` aujourd'hui, `n` noms |
| `aemoon` | La Lune dans sa phase réelle, prochaine pleine lune | `--ligne` (une ligne de texte) | ← → jour, `t` aujourd'hui, `m` prochaines phases |
| `aeglobe` | Planète inventée qui tourne, jour et nuit | `--type tellurique\|gazeuse\|glace\|lave`, `--graine N` | ← → rotation, `g` graine, `p` genre |
| `aedonut` | Le donut 3D, et cube, sphère, nœud ; la lumière suit la souris | `--forme tore\|cube\|sphere\|noeud` | `f` forme, `c` couleur, flèches rotation |
| `aeplasma` | Plasma de démo | `--effet 1-3`, `--blocs` | `e` effet, `b` blocs |
| `aetunnel` | Tunnel qui tourne | `--motif damier\|anneaux\|rayures` | ← → torsion, ↑ ↓ avancer, `m` motif |
| `aelorenz` | Attracteurs étranges (Lorenz, Rössler, Aizawa, Thomas) | `--attracteur`, `--traine 100-4000` | `a` attracteur, ← → rotation, `]` `[` traîne |
| `aelife` | Jeu de la vie ; `--graine git` part du dernier commit | `--graine git\|N`, `--densite 5-60` | clic poser, `g` planeur, `r` relancer |
| `aemaze` | Labyrinthe qui se creuse puis se résout, ou à résoudre soi-même | `--algo profondeur\|prim`, `--jouer` | `p` jouer, flèches, `a` algorithme, `r` nouveau |
| `aecity` | Ville qui vit selon l'heure (soleil, fenêtres, étoiles filantes) | `--heure 0-23` | ← → heure, `h` heure réelle, `g` nouvelle ville |
| `aefireworks` | Feu d'artifice ; `--court` : bouquet de quelques secondes puis retour au shell | `--court` | Espace fusée, `f` bouquet |
| `aeaquarium` | Aquarium ; poissons qui mangent, dorment la nuit | `--git` (un poisson par commit du jour), `--poissons 1-40` | `f` nourrir, `n` poisson |
| `aewave` | Houle au coucher du soleil, bateau qui tangue | `--nuit`, `--reseau` (houle liée au trafic) | ↑ ↓ houle, `s` soleil / lune |
| `aecava` | Visualiseur audio du son de la machine (ou du micro) | `--source systeme\|micro`, `--demo` | `s` style, `m` miroir, ↑ ↓ sensibilité |
| `aeboids` | Nuée d'oiseaux qui fuit la souris | `--nuee 10-400` | `+` `-` oiseaux, `t` traînées |
| `aepipes` | Tuyaux qui serpentent (façon pipes.sh) | `--tuyaux 1-30`, `--type fin\|epais\|double\|arrondi\|ascii\|points`, `--droit 2-40`, `--change` | `t` type, `n` tuyau, `c` couleurs, `r` vider |

`aecava` capte le son qui sort de la machine sous Windows et sous macOS 14.6
ou plus récent (macOS demande l'autorisation d'enregistrer la première fois).
Sous Linux, ou si la capture échoue, il passe en démo et l'écrit en bas de
l'écran.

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
`aeweather`, `aepomo` de la maquette. La synchronisation de
l'historique entre machines (comme atuin sync) n'est pas faite.
