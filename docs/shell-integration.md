# Intégration shell

La barre d'état peut afficher le **dossier courant** et le **code de sortie
de la dernière commande**. Un terminal ne peut pas deviner ces informations :
le shell doit les envoyer avec des séquences standard :

| Séquence | Sens | Utilisée par |
|---|---|---|
| `OSC 7 ; file://hôte/chemin` | dossier courant | Bash, Zsh, Fish |
| `OSC 9 ; 9 ; "C:\chemin"` | dossier courant | PowerShell (convention Windows Terminal) |
| `OSC 133 ; D ; code` | fin de commande + code | tous |

Sans intégration, la barre d'état affiche « dossier : — » et le code de
sortie n'apparaît que quand le shell lui-même se termine.

Les scripts de `scripts/shell-integration/` ne font **rien** hors d'Aether
(ils testent `TERM_PROGRAM=Aether`) et n'exécutent aucune autre commande.
Aether ne modifie jamais vos fichiers de profil : c'est à vous d'ajouter la
ligne.

## PowerShell

```powershell
notepad $PROFILE
# ajoutez :
. "C:\chemin\vers\Aether-Terminal\scripts\shell-integration\aether.ps1"
```

## Bash / Zsh (Git Bash, WSL)

```bash
echo 'source "/chemin/vers/Aether-Terminal/scripts/shell-integration/aether.sh"' >> ~/.bashrc
```

Sous WSL, le dossier Windows est accessible via `/mnt/c/...`. Aether
transmet `TERM_PROGRAM` à WSL via `WSLENV`.

## Fish

```fish
cp /chemin/vers/Aether-Terminal/scripts/shell-integration/aether.fish ~/.config/fish/conf.d/
```

## CMD

CMD ne permet pas d'envoyer ces séquences de façon fiable : pas
d'intégration.

Bonus : quand le dossier courant est connu et que c'est un chemin Windows
(PowerShell avec intégration), un nouveau panneau (division) s'ouvre dans ce dossier.
