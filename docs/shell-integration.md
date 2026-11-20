# Intégration shell

Le moteur de ligne de commande `aether-prompt` dessine le prompt du thème
actif, colore la ligne tapée, réduit les anciennes lignes (prompt
transitoire) et envoie à la barre d'état le dossier courant et le code de
sortie.

Les commandes d'Aether (`aether-prompt`, `aethemes`, `aefetch`…) sont rangées
à côté de `aether-terminal.exe` ; Aether met ce dossier en tête du `PATH` de
chaque onglet.

## PowerShell : automatique

Les profils PowerShell 7 et Windows PowerShell chargent l'intégration tout
seuls (après votre `$PROFILE`). Aucun fichier n'est modifié : Aether lance
simplement `pwsh -NoExit -Command …`.

Pour la désactiver (oh-my-posh, Starship…) :

```toml
# main.toml : pour tous les profils
[shell]
integration = false

# ou profiles.toml : pour un seul profil
[[profile]]
id = "pwsh"
integration = false
```

## Zsh, Bash, Fish : une ligne à ajouter

À mettre à la **fin** du fichier de démarrage :

```bash
# ~/.zshrc
eval "$(aether-prompt init zsh)"

# ~/.bashrc  (Git Bash compris)
eval "$(aether-prompt init bash)"
```

```fish
# ~/.config/fish/config.fish
aether-prompt init fish | source
```

Hors d'Aether, `aether-prompt` n'est pas dans le PATH : protégez la ligne si
le même fichier sert ailleurs, par exemple
`command -v aether-prompt >/dev/null && eval "$(aether-prompt init zsh)"`.

**Zsh** : pour la coloration de la ligne tapée, installez
zsh-syntax-highlighting (`pacman -S zsh-syntax-highlighting` sous Arch,
`apt install zsh-syntax-highlighting` sous Ubuntu/Debian). Le script le
charge s'il le trouve et lui applique les couleurs du thème.

**WSL** : `aether-prompt.exe` (Windows) fonctionne depuis WSL mais lance un
programme Windows à chaque commande. Plus rapide : compiler la version Linux
dans la distribution (`cargo install --path crates/aether-cli` depuis le
dépôt) puis utiliser la même ligne.

## Changer de thème

Le prompt est recalculé à chaque commande : après `aethemes config` ou un
enregistrement dans le Studio, le nouveau thème s'applique à la commande
suivante, couleurs de saisie comprises.

## Anciens scripts

`scripts/shell-integration/` contient encore des scripts légers qui
n'envoient que le dossier courant et le code de sortie, sans changer votre
prompt (pour ceux qui gardent oh-my-posh ou Starship).
