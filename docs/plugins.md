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
`aepipes`, `aeweather`, `aegit`, `aepomo` de la maquette.
