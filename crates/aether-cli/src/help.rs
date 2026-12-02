//! Contenu de `aehelp` : les commandes d'Aether (à quoi elles servent,
//! comment s'en servir, leurs touches) et des exemples courts pour les
//! commandes courantes (façon tldr).
//!
//! Les textes peuvent contenir des repères remplacés au moment de
//! l'affichage par la configuration de l'utilisateur :
//! `{j}` (nom de la commande de saut), `{find.files}`, `{find.history}`,
//! `{find.folders}` (raccourcis de aefind).

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Move,
    Work,
    Style,
    Info,
}

impl Group {
    pub const ALL: [Group; 4] = [Group::Move, Group::Work, Group::Style, Group::Info];

    pub fn title(self) -> &'static str {
        match self {
            Group::Move => "SE DÉPLACER ET TROUVER",
            Group::Work => "LIRE ET TRAVAILLER",
            Group::Style => "PERSONNALISER",
            Group::Info => "INFOS ET DÉCO",
        }
    }
}

/// Plugin de plugins.toml dont dépend une entrée (désactivable).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Needs {
    Always,
    Jump,
    Find,
    Suggest,
    Files,
    Hist,
    Note,
}

pub struct Entry {
    /// Noms reconnus par `aehelp <nom>` ; le premier est affiché.
    pub names: &'static [&'static str],
    /// Ce qu'on tape (colonne de gauche de la vue d'ensemble).
    pub label: &'static str,
    pub group: Group,
    /// « commande », « fonction du shell », « raccourci du shell »…
    pub kind: &'static str,
    pub needs: Needs,
    /// Une phrase concrète pour la vue d'ensemble.
    pub short: &'static str,
    /// À quoi ça sert, en détail.
    pub what: &'static str,
    /// Exemples : (ce qu'on veut faire, ce qu'on tape).
    pub usage: &'static [(&'static str, &'static str)],
    /// Touches à l'intérieur de l'outil : (touche, effet).
    pub keys: &'static [(&'static str, &'static str)],
    /// Remarque : configuration, limites.
    pub note: &'static str,
}

pub const ENTRIES: &[Entry] = &[
    // ------------------------------------------------- se déplacer et trouver
    Entry {
        names: &["aejump", "j", "ji", "jump"],
        label: "{j} <mots>",
        group: Group::Move,
        kind: "fonction du shell",
        needs: Needs::Jump,
        short: "Va dans un dossier où tu vas souvent : « {j} proj » → ~/dev/projterm.",
        what: "Aether note chaque dossier où tu passes. « {j} » suivi de quelques lettres t'emmène dans le dossier le plus fréquent et le plus récent qui correspond : plus besoin de taper le chemin complet. « {j}i » affiche la liste pour choisir.",
        usage: &[
            ("Aller dans le dossier le plus probable", "{j} proj"),
            ("Plusieurs mots pour préciser", "{j} dev aether"),
            ("Choisir dans la liste (recherche floue)", "{j}i"),
            ("Choisir parmi ceux qui contiennent « src »", "{j}i src"),
            ("Voir tous les dossiers retenus et leur score", "aejump list"),
            ("Oublier un dossier", "aejump remove C:\\ancien\\dossier"),
        ],
        keys: &[("↑ ↓", "dans « {j}i » : choisir"), ("Entrée", "y aller"), ("Échap", "annuler")],
        note: "Le nom « {j} » se change dans plugins.toml ([aejump] command). Il faut d'abord être passé dans un dossier pour qu'il soit connu.",
    },
    Entry {
        names: &["aefm", "aefiles", "files", "fichiers", "explorateur"],
        label: "aefm",
        group: Group::Move,
        kind: "commande",
        needs: Needs::Always,
        short: "Gestionnaire de fichiers au clavier : copier, couper, coller, renommer, corbeille, aperçu ; « q » te laisse dans le dossier choisi.",
        what: "Parcourt et organise les fichiers comme ranger ou yazi : dossier parent à gauche, dossier courant au milieu, aperçu à droite (texte numéroté, contenu d'un dossier, image dans Aether). On marque plusieurs éléments, on les copie ou les déplace, on renomme, on crée, on met à la corbeille, on filtre et on trie, on pose des signets et on lance une commande dans le dossier. En quittant avec « q », ton shell se retrouve dans le dossier où tu étais arrivé. « aefiles » est son ancien nom et marche toujours.",
        usage: &[("Ouvrir dans le dossier courant", "aefm"), ("Ouvrir ailleurs", "aefm C:\\Users\\moi\\Documents"), ("Toutes les touches", "aefm --help")],
        keys: &[
            ("h j k l / flèches", "se déplacer, entrer, remonter"),
            ("Entrée / o", "entrer, ou ouvrir le fichier avec son application"),
            ("Espace · Ctrl+A", "marquer · tout marquer"),
            ("y · x · p", "copier · couper · coller ici"),
            ("r · a", "renommer · créer (« nom/ » = dossier)"),
            ("d · D", "corbeille · supprimer définitivement (confirmé)"),
            ("/", "filtrer la liste en tapant"),
            ("s · S", "trier (nom, taille, date, type) · inverser"),
            ("m<lettre> · '<lettre>", "poser un signet · y aller"),
            ("e · :", "éditer dans le terminal · lancer une commande ici"),
            (". · ~ · -", "fichiers cachés · dossier personnel · dossier précédent"),
            ("?", "toutes les touches"),
            ("q", "quitter ET aller dans ce dossier"),
            ("Échap", "annuler (marques, filtre), puis quitter sans bouger"),
        ],
        note: "Le changement de dossier en sortant nécessite le plugin aefiles de plugins.toml (activé par défaut), qui installe les fonctions aefm et aefiles.",
    },
    Entry {
        names: &["aefind", "find-files", "fzf"],
        label: "{find.files}",
        group: Group::Move,
        kind: "raccourci du shell",
        needs: Needs::Find,
        short: "Recherche floue d'un fichier, inséré dans la ligne que tu tapes.",
        what: "Pendant que tu tapes une commande, ce raccourci ouvre une recherche floue sur les fichiers du dossier courant (et des sous-dossiers). Le fichier choisi est inséré à l'endroit du curseur : « code » puis {find.files} puis « main » pour ouvrir src/main.rs sans taper le chemin.",
        usage: &[
            ("Ouvrir un fichier sans connaître son chemin", "code <{find.files}>"),
            ("Lancer la recherche directement", "aefind files"),
            ("Avec un début de recherche", "aefind files --query main"),
        ],
        keys: &[
            ("lettres", "filtrer (ordre libre, sans accents)"),
            ("↑ ↓ Tab", "choisir"),
            ("Entrée", "insérer le choix"),
            ("Ctrl+U / Ctrl+W", "effacer la recherche / le dernier mot"),
            ("Échap", "annuler"),
        ],
        note: "Les raccourcis se changent dans plugins.toml ([aefind] files, history, folders).",
    },
    Entry {
        names: &["history", "historique", "ctrl+r"],
        label: "{find.history}",
        group: Group::Move,
        kind: "raccourci du shell",
        needs: Needs::Find,
        short: "Retrouve une ancienne commande par quelques lettres et la remet dans la ligne.",
        what: "Ouvre ton historique de commandes en recherche floue, la plus récente en premier. Tape quelques lettres de ce dont tu te souviens (« cargo rel ») : la commande choisie remplace la ligne en cours, prête à être relancée ou modifiée.",
        usage: &[("Retrouver une commande", "{find.history}  puis « docker run »"), ("Lancer la recherche directement", "aefind history")],
        keys: &[("lettres", "filtrer"), ("↑ ↓", "choisir"), ("Entrée", "mettre dans la ligne"), ("Échap", "annuler")],
        note: "S'appuie sur l'historique du shell lui-même. Avec le plugin aehist, ce raccourci ouvre aehist (historique enrichi) à la place.",
    },
    Entry {
        names: &["folders", "dossiers", "alt+c"],
        label: "{find.folders}",
        group: Group::Move,
        kind: "raccourci du shell",
        needs: Needs::Find,
        short: "Choisit un sous-dossier en recherche floue et y va.",
        what: "Liste tous les sous-dossiers du dossier courant en recherche floue ; le dossier choisi devient le dossier courant. Pratique dans un gros projet : quelques lettres suffisent pour descendre de plusieurs niveaux.",
        usage: &[("Descendre dans un sous-dossier", "{find.folders}  puis « comp but »"), ("Lancer la recherche directement", "aefind dirs")],
        keys: &[("lettres", "filtrer"), ("↑ ↓", "choisir"), ("Entrée", "y aller"), ("Échap", "annuler")],
        note: "",
    },
    Entry {
        names: &["aesuggest", "suggestion", "suggest"],
        label: "→",
        group: Group::Move,
        kind: "raccourci du shell",
        needs: Needs::Suggest,
        short: "Accepte la fin de commande proposée en gris (tirée de ton historique).",
        what: "Pendant que tu tapes, la suite la plus probable d'après ton historique s'affiche en gris. Flèche droite (ou Fin) l'accepte ; continuer à taper l'ignore.",
        usage: &[("Accepter la suggestion entière", "→ ou Fin"), ("Accepter mot par mot", "Ctrl+→ ou Alt+F")],
        keys: &[],
        note: "PowerShell (PSReadLine 2.1+) et Fish nativement ; Zsh avec zsh-autosuggestions, sinon une version intégrée ; Bash : c'est Aether qui l'affiche, d'après l'historique d'aehist (d'abord les commandes lancées dans le même dossier).",
    },
    // --------------------------------------------------- lire et travailler
    Entry {
        names: &["aegit", "git-ui", "lazygit"],
        label: "aegit",
        group: Group::Work,
        kind: "commande",
        needs: Needs::Always,
        short: "État git en un écran : indexer, valider, pousser sans retenir les commandes.",
        what: "Affiche les fichiers modifiés du dépôt (en haut) et la différence du fichier sélectionné (en bas). Tu indexes, valides, pousses et tires au clavier, comme avec lazygit, sans taper « git add », « git commit -m »…",
        usage: &[("Ouvrir dans le dépôt courant", "aegit")],
        keys: &[
            ("↑ ↓ ou j k", "choisir un fichier (son diff s'affiche)"),
            ("Espace / s / Entrée", "indexer ou retirer de l'index"),
            ("a", "tout indexer"),
            ("c", "valider : tape le message puis Entrée"),
            ("p", "pousser (git push)"),
            ("P", "tirer (git pull --ff-only)"),
            ("r", "rafraîchir"),
            ("q / Échap", "quitter"),
        ],
        note: "Lance la commande git installée sur la machine, dans le dossier courant.",
    },
    Entry {
        names: &["aehist", "hist", "atuin"],
        label: "aehist",
        group: Group::Move,
        kind: "commande",
        needs: Needs::Hist,
        short: "Historique enrichi : retrouve une commande par dossier, résultat ou durée.",
        what: "Chaque commande est retenue avec le dossier où elle a été lancée, son code de sortie, sa durée et le shell. {find.history} ouvre la liste : tape quelques lettres, Tab restreint à ce dossier, à ce shell ou aux échecs. « aehist stats » montre tes programmes favoris, ton taux de réussite, tes heures d'activité et tes commandes les plus longues.",
        usage: &[
            ("Chercher dans l'historique", "{find.history}"),
            ("Statistiques", "aehist stats"),
            ("Les 20 dernières commandes", "aehist list"),
            ("Reprendre l'historique existant du shell", "aehist import pwsh"),
        ],
        keys: &[("lettres", "filtrer"), ("Tab", "tout / ce dossier / ce shell / échecs"), ("↑ ↓", "choisir"), ("Entrée", "mettre dans la ligne"), ("Échap", "annuler")],
        note: "Une commande qui commence par une espace n'est pas retenue. Données : data/history.tsv dans le dossier d'Aether.",
    },
    Entry {
        names: &["aenote", "notes", "todo"],
        label: "aenote add <texte>",
        group: Group::Work,
        kind: "commande",
        needs: Needs::Note,
        short: "Notes et tâches par projet, rappelées quand tu entres dans le dossier.",
        what: "Un petit carnet par projet (la racine git du dossier courant). En entrant dans le projet, le prompt rappelle les tâches ouvertes au-dessus de la ligne de commande. Rien n'est écrit dans le projet lui-même.",
        usage: &[
            ("Ajouter une tâche", "aenote add relire la PR de Léa"),
            ("Voir les notes du projet", "aenote"),
            ("Cocher la note 2", "aenote done 2"),
            ("Supprimer la note 1", "aenote rm 1"),
            ("Retirer les notes cochées", "aenote clear"),
            ("Ouvrir le carnet dans l'éditeur", "aenote edit"),
            ("Notes globales (hors projet)", "aenote -g add acheter du café"),
            ("Tous les projets qui ont des notes", "aenote all"),
        ],
        keys: &[],
        note: "Le rappel s'active avec « aenote » dans plugins.toml. Données : data/notes/ dans le dossier d'Aether.",
    },
    Entry {
        names: &["aeproc", "proc", "processus", "taskmgr"],
        label: "aeproc",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Gestionnaire de processus : trier, filtrer, arrêter.",
        what: "La liste des processus avec leur part de processeur et de mémoire, rafraîchie toute seule. Tape pour filtrer par nom ou ligne de commande, Tab pour changer le tri, Suppr pour arrêter le processus choisi (après confirmation).",
        usage: &[("Ouvrir", "aeproc"), ("Les 15 plus gourmands, sans interface", "aeproc --list"), ("Les 5 plus gourmands", "aeproc --list 5")],
        keys: &[
            ("lettres", "filtrer"),
            ("↑ ↓ PgPréc PgSuiv", "choisir"),
            ("Tab", "trier : processeur, mémoire, nom, pid"),
            ("Suppr / Ctrl+K", "arrêter (o pour confirmer)"),
            ("Échap", "effacer le filtre, puis quitter"),
        ],
        note: "Arrêter un processus d'un autre utilisateur demande des droits d'administrateur.",
    },
    Entry {
        names: &["aepeek", "peek", "bat", "cat"],
        label: "aepeek <fichier>",
        group: Group::Work,
        kind: "commande",
        needs: Needs::Always,
        short: "Affiche un fichier en couleurs, avec numéros de ligne et lignes modifiées.",
        what: "Comme « cat », mais lisible : coloration selon le langage, numéros de ligne, et dans la marge les lignes ajoutées (+), modifiées (~) ou supprimées (_) depuis le dernier commit git.",
        usage: &[
            ("Lire un fichier", "aepeek src/main.rs"),
            ("Sans numéros ni marques (pour copier)", "aepeek config.toml --plain"),
            ("Dans un pipe : texte brut", "aepeek notes.md | Select-String TODO"),
        ],
        keys: &[],
        note: "",
    },
    Entry {
        names: &["aehelp", "help", "aide"],
        label: "aehelp <nom>",
        group: Group::Work,
        kind: "commande",
        needs: Needs::Always,
        short: "Cette aide : la fiche d'une commande Aether, ou des exemples pour git, tar, ssh…",
        what: "Sans argument : la vue d'ensemble de tout ce qu'Aether ajoute. Avec un nom : la fiche détaillée (à quoi ça sert, exemples, touches). Pour les commandes courantes (git, tar, ssh, docker…), des exemples prêts à copier, hors ligne. « aehelp raccourcis » liste tous les raccourcis de la fenêtre, lus dans ta configuration.",
        usage: &[
            ("Vue d'ensemble", "aehelp"),
            ("Fiche d'une commande Aether", "aehelp aegit"),
            ("Exemples pour une commande courante", "aehelp tar"),
            ("Tous les raccourcis de la fenêtre", "aehelp raccourcis"),
            ("Chercher par mot-clé", "aehelp dossier"),
            ("Liste des noms connus", "aehelp --list"),
        ],
        keys: &[],
        note: "",
    },
    // ------------------------------------------------------------ personnaliser
    Entry {
        names: &["aethemes", "themes", "theme"],
        label: "aethemes config",
        group: Group::Style,
        kind: "commande",
        needs: Needs::Always,
        short: "Choisit un thème avec aperçu (↑ ↓, Entrée) ; la fenêtre change aussitôt.",
        what: "Ouvre la liste des thèmes avec, à droite, un aperçu réel de chacun (ligne de commande, couleurs, palette). Entrée puis O applique le thème : la fenêtre change tout de suite, le prompt à la commande suivante. L'ancien réglage est sauvegardé dans backups/.",
        usage: &[
            ("Choisir dans la liste", "aethemes config"),
            ("Lister les thèmes", "aethemes list"),
            ("Appliquer directement", "aethemes use nebula"),
            ("Thème actif", "aethemes current"),
            ("Aperçu d'un thème sans l'appliquer", "aethemes preview phosphor"),
        ],
        keys: &[("↑ ↓ ou j k", "choisir"), ("/", "filtrer par nom"), ("Entrée puis O", "appliquer"), ("q / Échap", "quitter")],
        note: "Pour tout modifier couleur par couleur : le Studio de thème (Ctrl+Shift+E).",
    },
    Entry {
        names: &["studio"],
        label: "Ctrl+Shift+E",
        group: Group::Style,
        kind: "fenêtre d'Aether",
        needs: Needs::Always,
        short: "Studio de thème : fond, couleurs de la saisie, forme du prompt, palette.",
        what: "Éditeur graphique de thème : fond et opacité, couleur de chaque partie de la ligne tapée (commande, argument, option, chaîne, commande inconnue), forme et éléments du prompt, curseur, 16 couleurs ANSI, interface. L'aperçu est le rendu réel. « Enregistrer » crée un fichier dans themes/custom/.",
        usage: &[("Ouvrir", "Ctrl+Shift+E (ou clic sur le nom du thème en bas)")],
        keys: &[("Échap", "fermer")],
        note: "",
    },
    Entry {
        names: &["apparence", "appearance", "look"],
        label: "Ctrl+Shift+A",
        group: Group::Style,
        kind: "fenêtre d'Aether",
        needs: Needs::Always,
        short: "Apparence : mode classique ou bureau en tuiles, transparence, style des fenêtres.",
        what: "Règle l'aspect de la fenêtre sans toucher au thème : mode classique (barre d'onglets) ou bureau en tuiles (façon Hyprland), style des panneaux (verre, néon, contour…), transparence, espacement, barres.",
        usage: &[("Ouvrir", "Ctrl+Shift+A"), ("Plus / moins transparent", "Ctrl+Alt+↑ / Ctrl+Alt+↓")],
        keys: &[],
        note: "Onglets Dispositions (éditeur de grilles et démarrage) et Règles (effets automatiques par fenêtre).",
    },
    Entry {
        names: &["regles", "rules", "windowrule"],
        label: "Règles",
        group: Group::Style,
        kind: "fenêtre d'Aether",
        needs: Needs::Always,
        short: "Règles de fenêtres : bordure, étiquette, thème… selon l'hôte SSH, la commande ou le dossier.",
        what: "Comme les windowrule de Hyprland : une fenêtre connectée en SSH à un serveur « prod » peut se border de rouge avec une étiquette PROD et demander avant de fermer ; un « npm run dev » peut devenir plus transparent et notifier à chaque fin de commande ; un dossier client peut changer de thème. Les effets disparaissent dès que la fenêtre ne correspond plus.",
        usage: &[("Ouvrir l'éditeur", "Ctrl+Shift+A, onglet Règles"), ("À la main", "rules.toml dans le dossier de configuration")],
        keys: &[],
        note: "Conditions : profile, cwd, command, title, ssh (texte ou expression régulière). Effets : border, tint, label, theme, opacity, font_size, confirm_close, notify.",
    },
    Entry {
        names: &["hints", "indices", "etiquettes"],
        label: "Ctrl+Shift+H",
        group: Group::Work,
        kind: "raccourci d'Aether",
        needs: Needs::Always,
        short: "Mode hints : des lettres sur chaque lien, chemin, hash, IP visible ; les taper copie l'élément.",
        what: "Comme les hints de kitty : URL, chemins de fichiers (avec ligne), hash git, adresses IP, e-mails, UUID et grands nombres visibles reçoivent une ou deux lettres. Taper les lettres copie l'élément, Maj+lettres l'ouvre (navigateur, éditeur à la bonne ligne), Tab passe en mode « insérer dans la ligne de commande ».",
        usage: &[("Activer", "Ctrl+Shift+H")],
        keys: &[("lettres", "copier"), ("Maj+lettres", "ouvrir"), ("Tab", "copier → insérer → ouvrir"), ("Retour arrière", "effacer une lettre"), ("Échap", "sortir")],
        note: "",
    },
    Entry {
        names: &["aedisk", "disque", "ncdu"],
        label: "aedisk",
        group: Group::Move,
        kind: "commande",
        needs: Needs::Always,
        short: "Ce qui prend de la place sur le disque, trié par taille, avec corbeille.",
        what: "Comme ncdu : le dossier est compté en arrière-plan, puis on descend dans les plus gros sous-dossiers, barres de pourcentage à l'appui. Un élément peut être mis à la corbeille (ou supprimé définitivement) sans quitter, et les totaux se mettent à jour.",
        usage: &[("Le dossier courant", "aedisk"), ("Un autre dossier", "aedisk C:\\Users\\moi\\Downloads"), ("Les 20 plus gros, sans interface", "aedisk --list . 20")],
        keys: &[("→ Entrée · ←", "entrer · remonter"), ("d · D", "corbeille · supprimer définitivement (confirmé)"), ("o · c", "ouvrir · copier le chemin"), ("r · s", "recompter · changer le tri"), ("q", "quitter")],
        note: "Les liens symboliques ne sont pas suivis. Les dossiers illisibles (droits) sont signalés.",
    },
    Entry {
        names: &["apercu-espaces", "overview", "espaces", "vue-d-ensemble"],
        label: "Alt+E",
        group: Group::Move,
        kind: "raccourci d'Aether",
        needs: Needs::Always,
        short: "Vue d'ensemble : tous les espaces en miniatures vivantes ; glisser une fenêtre d'un espace à l'autre.",
        what: "Affiche une carte par espace, avec la disposition de ses fenêtres et leur contenu qui se met à jour. Un clic (ou Entrée) va à l'espace, un clic sur une fenêtre y va directement, et glisser une fenêtre sur une autre carte l'y déplace. La carte « + » crée un espace ; on peut aussi y déposer une fenêtre.",
        usage: &[("Ouvrir ou fermer", "Alt+E")],
        keys: &[("flèches · 1 à 9", "choisir un espace"), ("Entrée · clic", "y aller"), ("glisser une fenêtre", "la déplacer vers un autre espace"), ("Échap", "fermer")],
        note: "Le raccourci se change dans keybindings.toml (action workspace.overview).",
    },
    Entry {
        names: &["aessh", "serveurs", "tunnels"],
        label: "aessh",
        group: Group::Work,
        kind: "commande",
        needs: Needs::Always,
        short: "Tes serveurs de ~/.ssh/config : connexion, tunnels, copie de fichiers, ajout d'un serveur.",
        what: "Liste les serveurs de ~/.ssh/config avec leur adresse, utilisateur, port, clé et rebond. Entrée se connecte ; « t » ouvre un tunnel (« 8080 » ou « 15432:db:5432 ») qui reste actif tant qu'aessh est ouvert ; « c » et « C » envoient ou récupèrent un fichier par scp ; « a » ajoute un serveur au fichier ; « w » l'ouvre dans une nouvelle fenêtre d'Aether.",
        usage: &[("Ouvrir", "aessh"), ("Liste sans interface", "aessh --list")],
        keys: &[("Entrée", "se connecter"), ("w", "nouvelle fenêtre d'Aether"), ("t · x", "ouvrir · fermer un tunnel"), ("c · C", "envoyer · récupérer (scp)"), ("a · e", "ajouter un serveur · éditer la config"), ("y", "copier « ssh hôte »"), ("/", "filtrer")],
        note: "Les tunnels utilisent ssh -N en mode sans mot de passe (BatchMode) : il faut une clé SSH. Ils se ferment en quittant aessh.",
    },
    Entry {
        names: &["aedocker", "podman", "conteneurs"],
        label: "aedocker",
        group: Group::Work,
        kind: "commande",
        needs: Needs::Always,
        short: "Conteneurs et images Docker (ou Podman) : démarrer, arrêter, journaux, shell, supprimer.",
        what: "Montre les conteneurs (état, image, ports) et les images, mis à jour toutes les 2 secondes. Sur un conteneur : démarrer ou arrêter, redémarrer, lire les journaux en direct, ouvrir un shell dedans, supprimer. Sur une image : supprimer.",
        usage: &[("Ouvrir", "aedocker")],
        keys: &[("Tab", "conteneurs ↔ images"), ("s · r", "démarrer/arrêter · redémarrer"), ("l", "journaux (f : suivre)"), ("e", "shell dans le conteneur"), ("d", "supprimer (confirmé)"), ("a", "afficher aussi les arrêtés")],
        note: "Il faut docker (Docker Desktop lancé) ou podman dans le PATH.",
    },
    Entry {
        names: &["aelog", "log", "journaux", "tail"],
        label: "aelog",
        group: Group::Work,
        kind: "commande",
        needs: Needs::Always,
        short: "Suit un journal en couleurs (erreurs en rouge), avec filtre, pause et « erreurs seulement ».",
        what: "Comme tail -f, en mieux : les niveaux ERROR, WARN, INFO, DEBUG sont colorés, on filtre en tapant, « e » ne garde que les avertissements et les erreurs, Espace met en pause pour lire. Un fichier vidé ou remplacé (rotation) est repris depuis le début. Marche aussi derrière un tube.",
        usage: &[("Suivre un fichier", "aelog app.log"), ("La sortie d'une commande", "npm run dev | aelog")],
        keys: &[("/", "filtrer"), ("e", "erreurs seulement"), ("Espace", "pause"), ("w", "replier les lignes longues"), ("↑ ↓ PgPréc", "remonter"), ("G", "revenir au direct"), ("c", "vider")],
        note: "",
    },
    Entry {
        names: &["aejson", "json", "jq"],
        label: "aejson",
        group: Group::Work,
        kind: "commande",
        needs: Needs::Always,
        short: "Explore un JSON en arbre repliable ; copie une valeur ou son chemin (.users[0].name).",
        what: "Ouvre un fichier JSON (ou ce qui arrive par un tube) en arbre : on replie, on déplie, on cherche dans les clés et les valeurs, on copie une valeur ou son chemin façon jq. Redirigé vers un fichier, il réindente simplement ; avec un chemin, il n'affiche que cette valeur.",
        usage: &[("Explorer un fichier", "aejson package.json"), ("La réponse d'une API", "curl -s https://api.github.com | aejson"), ("Une seule valeur", "aejson package.json .scripts.build"), ("Réindenter", "aejson moche.json > joli.json")],
        keys: &[("Entrée · ← →", "replier · fermer · ouvrir"), ("E · C", "tout déplier · tout replier"), ("/ n N", "chercher, suivant, précédent"), ("y · p", "copier la valeur · le chemin")],
        note: "La copie passe par OSC 52 : elle marche dans Aether, Windows Terminal, kitty, WezTerm, iTerm2.",
    },
    Entry {
        names: &["aehttp", "http", "httpie"],
        label: "aehttp",
        group: Group::Work,
        kind: "commande",
        needs: Needs::Always,
        short: "Requêtes HTTP lisibles (façon httpie) : « aehttp POST :3000/users nom=Ana ».",
        what: "Envoie une requête par curl et affiche le statut en couleur, le temps, les en-têtes et le corps (JSON réindenté). « cle:valeur » ajoute un en-tête, « cle=valeur » un champ JSON, « cle:=42 » un champ JSON brut, « cle==valeur » un paramètre d'URL, « :3000 » veut dire localhost. Sans argument, un formulaire avec historique.",
        usage: &[("GET sur une API locale", "aehttp :3000/api/users"), ("POST JSON", "aehttp POST :3000/users nom=Ana age:=31"), ("Avec un en-tête", "aehttp api.exemple.fr/moi Authorization:\"Bearer xxx\""), ("Formulaire et historique", "aehttp")],
        keys: &[("Tab · ↑ ↓", "champ suivant"), ("← →", "méthode"), ("Entrée · F5", "envoyer"), ("F2", "historique"), ("Ctrl+E", "en-têtes de la réponse")],
        note: "Redirigé (aehttp … > fichier), seul le corps est écrit. Code de sortie 4 si le serveur répond une erreur (4xx, 5xx).",
    },
    Entry {
        names: &["aeport", "ports", "netstat", "lsof"],
        label: "aeport",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Qui écoute sur quel port ; « aeport 3000 » répond tout de suite, « k » arrête le programme.",
        what: "Liste les ports TCP (et UDP avec « u ») en écoute, avec le programme et son PID, et dit s'ils sont joignables depuis le réseau (« toutes ») ou seulement depuis la machine (« locale »). On filtre, on arrête le programme qui bloque un port, on ouvre http://localhost:port.",
        usage: &[("Ouvrir", "aeport"), ("Qui tient le port 3000 ?", "aeport 3000"), ("Liste sans interface", "aeport --list")],
        keys: &[("/", "filtrer"), ("k · Suppr", "arrêter le programme (confirmé)"), ("o", "ouvrir dans le navigateur"), ("u", "afficher l'UDP"), ("r", "actualiser")],
        note: "Sous Windows, les programmes des autres comptes (services) n'ont pas de nom sans droits d'administrateur.",
    },
    Entry {
        names: &["aemeteo", "meteo", "weather", "wttr"],
        label: "aemeteo",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "La météo en grand (wttr.in) : maintenant et sur 3 jours, ou en une ligne.",
        what: "Affiche le temps qu'il fait avec une icône, la température en grands chiffres, le ressenti, le vent, l'humidité, le lever et le coucher du soleil, puis les prévisions sur 3 jours. Les réponses sont gardées 10 minutes.",
        usage: &[("Ici (lieu deviné)", "aemeteo"), ("Une ville", "aemeteo Lyon"), ("Une ligne (barre d'état)", "aemeteo --line"), ("En plein écran, actualisé", "aemeteo --watch")],
        keys: &[("r", "dans --watch : actualiser"), ("q", "quitter")],
        note: "Ville par défaut : variable AETHER_METEO. Les données viennent de wttr.in, par curl.",
    },
    Entry {
        names: &["aemusic", "musique", "music", "spotify"],
        label: "aemusic",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Le morceau en cours et la télécommande : lecture/pause, suivant, précédent.",
        what: "Montre le titre, l'artiste, l'album et la progression du morceau en cours, avec un égaliseur décoratif. Sous Windows, tout lecteur visible dans le panneau média du système (Spotify, navigateur…) ; sous macOS, Spotify ou Musique ; sous Linux, tout lecteur MPRIS.",
        usage: &[("Ouvrir", "aemusic"), ("Une ligne (barre d'état)", "aemusic --line")],
        keys: &[("Espace", "lecture / pause"), ("n · →", "suivant"), ("b · ←", "précédent"), ("q", "quitter")],
        note: "macOS : autoriser le terminal à piloter Spotify / Musique (Réglages système › Confidentialité › Automatisation). Linux : installer playerctl.",
    },
    Entry {
        names: &["effets", "crt", "retro", "trainee"],
        label: "Effets visuels",
        group: Group::Style,
        kind: "réglage d'Aether",
        needs: Needs::Always,
        short: "Écran cathodique (lignes de balayage, lueur) et traînée du curseur.",
        what: "Dans Ctrl+Shift+A › Effets visuels, ou appearance.toml › [effects] : « crt » imite un vieil écran (« subtle » : lignes fines et vignette ; « strong » : lignes marquées, lueur des caractères, léger scintillement) ; « cursor_trail » fait laisser au curseur une traînée quand il saute d'un endroit à l'autre.",
        usage: &[("Régler", "Ctrl+Shift+A")],
        keys: &[],
        note: "La traînée ne s'affiche pas pendant la frappe ni quand une commande écrit beaucoup. Les animations désactivées coupent aussi le scintillement.",
    },
    Entry {
        names: &["aecolors", "colors", "couleurs"],
        label: "aecolors",
        group: Group::Style,
        kind: "commande",
        needs: Needs::Always,
        short: "Affiche les 16 couleurs du thème actif (--names pour leurs valeurs).",
        what: "Montre la palette ANSI du thème actif en grands blocs : utile pour vérifier qu'un thème perso est lisible, ou pour copier une couleur.",
        usage: &[("Les couleurs", "aecolors"), ("Avec les noms et codes hexadécimaux", "aecolors --names")],
        keys: &[],
        note: "",
    },
    Entry {
        names: &["aether-prompt", "prompt"],
        label: "aether-prompt",
        group: Group::Style,
        kind: "commande (interne)",
        needs: Needs::Always,
        short: "Le moteur du prompt ; à utiliser à la main seulement pour Bash, Zsh ou Fish.",
        what: "Dessine la ligne de commande du thème à chaque commande. PowerShell le charge tout seul. Pour Bash, Zsh et Fish, une ligne à ajouter au fichier de démarrage branche le prompt, les couleurs de saisie et les plugins.",
        usage: &[
            ("Zsh (~/.zshrc)", "eval \"$(aether-prompt init zsh)\""),
            ("Bash, Git Bash (~/.bashrc)", "eval \"$(aether-prompt init bash)\""),
            ("Fish (config.fish)", "aether-prompt init fish | source"),
            ("Voir le prompt d'un thème", "aether-prompt preview nebula"),
        ],
        keys: &[],
        note: "Désactiver l'intégration PowerShell : [shell] integration = false dans main.toml.",
    },
    // ------------------------------------------------------------ infos et déco
    Entry {
        names: &["aefetch", "fetch", "neofetch", "fastfetch"],
        label: "aefetch [--config]",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Fiche système façon neofetch, entièrement réglable avec aefetch --config.",
        what: "Affiche un logo et les informations de la machine : système, noyau, uptime, shell, terminal, thème, police, processeur, charge, mémoire, swap, disques, IP, langue, processus, date, palette… « aefetch --config » ouvre un éditeur avec aperçu en direct : logo intégré (Aether, Arch, Windows, Tux, Apple, Debian, Ubuntu, Fedora), dessin ASCII à toi ou image, position du logo, marges, cadre, séparateur, symboles, lignes affichées et leur ordre, textes libres, noms des lignes, couleurs, et affichage à l'ouverture du shell.",
        usage: &[
            ("Afficher la fiche", "aefetch"),
            ("Tout régler en voyant le résultat", "aefetch --config"),
            ("Voir les logos intégrés", "aefetch --logos"),
        ],
        keys: &[
            ("Tab / 1-5", "onglet : disposition, logo, lignes, couleurs, démarrage"),
            ("↑ ↓", "choisir un réglage"),
            ("← →", "changer la valeur (Maj : par 5)"),
            ("Entrée", "taper une valeur (texte, chemin, #couleur)"),
            ("Espace", "Lignes : activer ou retirer"),
            ("Maj+↑↓ ou [ ]", "Lignes : déplacer"),
            ("a / r", "Lignes : ajouter un texte / renommer"),
            ("s", "enregistrer (fetch.toml)"),
            ("Échap", "quitter (propose d'enregistrer)"),
        ],
        note: "Réglages dans fetch.toml (commentaires conservés, sauvegarde dans backups/). L'image s'affiche dans Aether, iTerm2 et WezTerm ; ailleurs, le logo d'Aether la remplace.",
    },
    Entry {
        names: &["aematrix", "matrix", "cmatrix"],
        label: "aematrix",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Pluie de caractères façon Matrix, aux couleurs du thème.",
        what: "Le célèbre écran de Matrix : des colonnes de caractères qui tombent, la tête en blanc et la traîne qui s'efface. Parfait dans une case d'une disposition de démarrage (layouts.toml).",
        usage: &[
            ("Lancer", "aematrix"),
            ("En cyan, plus vite", "aematrix --color cyan --speed 5"),
            ("En binaire, moins dense", "aematrix --chars binaire --density 30"),
        ],
        keys: &[("q / Échap", "quitter"), ("Espace", "pause"), ("+ / -", "vitesse"), ("c", "couleur suivante")],
        note: "Couleurs : green, cyan, blue, magenta, red, yellow, accent ou #rrggbb.",
    },
    Entry {
        names: &["aefire", "doomfire", "cacafire"],
        label: "aefire",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Un feu de cheminée en caractères, aux couleurs du thème.",
        what: "Des flammes qui montent du bas de l'écran (l'algorithme du feu de Doom). Joli dans une case de disposition ou pendant une longue compilation.",
        usage: &[("Lancer", "aefire"), ("Feu bleu", "aefire --palette glace"), ("Plus vif", "aefire --speed 5")],
        keys: &[("↑ ↓", "intensité"), ("← →", "vent"), ("c", "palette suivante"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "Palettes : braise, glace, spectre, foret.",
    },
    Entry {
        names: &["aerain", "rain", "pluie"],
        label: "aerain",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "La pluie, ses éclaboussures et, si on veut, l'orage.",
        what: "Des gouttes obliques qui tombent et éclaboussent le sol, avec des éclairs de temps en temps en mode orage.",
        usage: &[("Pluie fine", "aerain"), ("Avec l'orage", "aerain --orage"), ("Grosse averse", "aerain --averse 9")],
        keys: &[("← →", "vent"), ("↑ ↓", "averse"), ("o", "orage"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "Densité de 1 à 10.",
    },
    Entry {
        names: &["aesnow", "snow", "neige"],
        label: "aesnow",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Des flocons qui dérivent et la neige qui s'entasse.",
        what: "La neige tombe en dérivant et s'accumule en bas de l'écran ; quand elle est trop haute, elle fond et tout recommence.",
        usage: &[("Lancer", "aesnow"), ("Tempête", "aesnow --densite 10")],
        keys: &[("↑ ↓", "densité"), ("← →", "vent"), ("r", "déblayer"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "",
    },
    Entry {
        names: &["aelava", "lava", "lampe"],
        label: "aelava",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Une lampe à lave : des bulles qui fusionnent, très lentement.",
        what: "Des bulles qui montent, se rejoignent et se séparent. Fait pour tourner des heures dans un coin sans distraire.",
        usage: &[("Lancer", "aelava"), ("Plus de bulles", "aelava --bulles 9")],
        keys: &[("↑ ↓", "bulles"), ("c", "couleur"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "",
    },
    Entry {
        names: &["aestars", "stars", "starfield", "etoiles"],
        label: "aestars",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Voyage dans les étoiles ; la vitesse peut suivre le CPU.",
        what: "Un champ d'étoiles qui file vers vous. Avec --cpu, plus la machine travaille, plus on va vite ; w passe en hyperespace.",
        usage: &[("Lancer", "aestars"), ("Vitesse liée au CPU", "aestars --cpu"), ("Hyperespace", "aestars --warp")],
        keys: &[("↑ ↓", "vitesse de croisière"), ("w", "hyperespace"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "",
    },
    Entry {
        names: &["aeorbit", "orbit", "orrery", "planetes"],
        label: "aeorbit",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Le système solaire, les planètes à leur place réelle du jour.",
        what: "Les huit planètes tournent autour du Soleil à leur position du jour (distances resserrées pour tenir à l'écran). On avance ou recule dans le temps avec les flèches.",
        usage: &[("Lancer", "aeorbit"), ("Immobile, aujourd'hui", "aeorbit --fixe")],
        keys: &[("← →", "vitesse du temps"), ("t", "aujourd'hui"), ("n", "noms"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "Positions moyennes (orbites circulaires) : justes à quelques degrés près.",
    },
    Entry {
        names: &["aemoon", "moon", "lune", "phoon"],
        label: "aemoon",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "La Lune dans sa vraie phase du jour, calculée hors ligne.",
        what: "La Lune dessinée dans sa phase réelle, avec son nom, la part éclairée et la date de la prochaine pleine lune. --ligne donne une seule ligne, pratique pour aefetch.",
        usage: &[("Lancer", "aemoon"), ("En une ligne", "aemoon --ligne")],
        keys: &[("← →", "jour précédent / suivant"), ("t", "aujourd'hui"), ("m", "prochaines phases"), ("q / Échap", "quitter")],
        note: "",
    },
    Entry {
        names: &["aeglobe", "globe", "planete"],
        label: "aeglobe",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Une planète inventée qui tourne, avec le jour et la nuit.",
        what: "Chaque graine invente une planète (tellurique, gazeuse, de glace ou de lave), éclairée d'un côté, avec les lumières des villes côté nuit.",
        usage: &[("Lancer", "aeglobe"), ("Géante gazeuse", "aeglobe --type gazeuse"), ("Toujours la même", "aeglobe --graine 42")],
        keys: &[("← →", "rotation"), ("g", "nouvelle graine"), ("p", "genre de planète"), ("q / Échap", "quitter")],
        note: "",
    },
    Entry {
        names: &["aedonut", "donut", "donut.c"],
        label: "aedonut",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Le donut 3D en caractères, et d'autres formes.",
        what: "Un tore qui tourne, ombré avec des caractères (comme donut.c), mais aussi un cube, une sphère et un nœud. La lumière suit la souris.",
        usage: &[("Lancer", "aedonut"), ("Un nœud", "aedonut --forme noeud")],
        keys: &[("f", "forme"), ("c", "couleur"), ("flèches", "rotation"), ("souris", "lumière"), ("q / Échap", "quitter")],
        note: "Formes : tore, cube, sphere, noeud.",
    },
    Entry {
        names: &["aeplasma", "plasma", "demoscene"],
        label: "aeplasma",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Le plasma des démos des années 90, aux couleurs du thème.",
        what: "Des ondes de couleur qui ondulent et se mélangent sur tout l'écran ; trois effets, en caractères ou en blocs.",
        usage: &[("Lancer", "aeplasma"), ("En blocs", "aeplasma --blocs"), ("Deuxième effet", "aeplasma --effet 2")],
        keys: &[("e", "effet"), ("b", "blocs / caractères"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "",
    },
    Entry {
        names: &["aetunnel", "tunnel"],
        label: "aetunnel",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "On avance dans un tunnel qui tourne sur lui-même.",
        what: "Un tunnel de démo, en damier, anneaux ou rayures, qui tourne et serpente. Hypnotique en plein écran.",
        usage: &[("Lancer", "aetunnel"), ("En anneaux", "aetunnel --motif anneaux")],
        keys: &[("← →", "torsion"), ("↑ ↓", "avancer / reculer"), ("m", "motif"), ("q / Échap", "quitter")],
        note: "",
    },
    Entry {
        names: &["aelorenz", "lorenz", "attracteur"],
        label: "aelorenz",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Un attracteur étrange trace son chemin en direct.",
        what: "Le papillon de Lorenz (ou Rössler, Aizawa, Thomas) se dessine point par point, avec une traîne qui s'efface, en tournant lentement.",
        usage: &[("Lancer", "aelorenz"), ("Aizawa", "aelorenz --attracteur aizawa"), ("Longue traîne", "aelorenz --traine 3000")],
        keys: &[("a", "attracteur"), ("← →", "rotation"), ("] [", "traîne"), ("q / Échap", "quitter")],
        note: "",
    },
    Entry {
        names: &["aelife", "life", "conway", "jeu-de-la-vie"],
        label: "aelife",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Le jeu de la vie ; le départ peut venir de votre dernier commit.",
        what: "Les cellules naissent, vieillissent (elles changent de couleur) et meurent. Une colonie qui s'éteint ou se fige repart seule. Avec --graine git, chaque dépôt a sa propre colonie.",
        usage: &[("Lancer", "aelife"), ("Graine du dernier commit", "aelife --graine git"), ("Plus peuplé", "aelife --densite 45")],
        keys: &[("clic", "poser des cellules"), ("g", "planeur"), ("r", "relancer"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "",
    },
    Entry {
        names: &["aemaze", "maze", "labyrinthe"],
        label: "aemaze",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Un labyrinthe se creuse, puis se résout ; ou à vous de jouer.",
        what: "Le labyrinthe se creuse sous vos yeux (exploration en profondeur ou Prim), puis le chemin de sortie se trace. Avec p, vous le résolvez vous-même, chronomètre compris.",
        usage: &[("Regarder", "aemaze"), ("Jouer", "aemaze --jouer"), ("Algorithme de Prim", "aemaze --algo prim")],
        keys: &[("p", "jouer / regarder"), ("flèches", "avancer"), ("a", "algorithme"), ("r", "nouveau"), ("q / Échap", "quitter")],
        note: "",
    },
    Entry {
        names: &["aecity", "city", "ville", "skyline"],
        label: "aecity",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Une ville qui vit selon l'heure, du lever du soleil à la nuit.",
        what: "Des immeubles dont les fenêtres s'allument le soir et s'éteignent la nuit, le soleil ou la lune qui traversent le ciel, des étoiles filantes.",
        usage: &[("À l'heure réelle", "aecity"), ("À 21 h", "aecity --heure 21")],
        keys: &[("← →", "une heure de plus / de moins"), ("h", "heure réelle"), ("g", "nouvelle ville"), ("q / Échap", "quitter")],
        note: "",
    },
    Entry {
        names: &["aefireworks", "fireworks", "feu-d-artifice"],
        label: "aefireworks",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Un feu d'artifice ; --court pour fêter une commande réussie.",
        what: "Des fusées qui éclatent en gerbes. Avec --court, un bouquet de quelques secondes puis retour au shell : à mettre après une longue commande.",
        usage: &[("En continu", "aefireworks"), ("Après une compilation", "cargo build && aefireworks --court")],
        keys: &[("Espace", "fusée"), ("f", "bouquet final"), ("q / Échap", "quitter")],
        note: "",
    },
    Entry {
        names: &["aeaquarium", "aquarium", "asciiquarium"],
        label: "aeaquarium",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Un aquarium vivant ; un poisson par commit du jour avec --git.",
        what: "Des poissons nagent entre les algues, des bulles remontent. f lâche de la nourriture et ils viennent manger ; la nuit (23 h à 7 h), ils dorment.",
        usage: &[("Lancer", "aeaquarium"), ("Un poisson par commit du jour", "aeaquarium --git")],
        keys: &[("f", "nourrir"), ("n", "un poisson de plus"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "",
    },
    Entry {
        names: &["aewave", "wave", "ocean", "vagues"],
        label: "aewave",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "La houle au coucher du soleil, un bateau qui tangue.",
        what: "Un océan synthwave avec un bateau qui suit les vagues. Avec --reseau, la houle suit le trafic réseau.",
        usage: &[("Lancer", "aewave"), ("La nuit", "aewave --nuit"), ("Houle du réseau", "aewave --reseau")],
        keys: &[("↑ ↓", "houle"), ("s", "soleil / lune"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "",
    },
    Entry {
        names: &["aecava", "cava", "spectre", "visualiseur"],
        label: "aecava",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Visualiseur audio : le spectre du son de la machine.",
        what: "Des barres qui suivent la musique : le son qui sort de la machine (Windows, macOS 14.6 ou plus) ou le micro. Sans capture possible, aecava passe en démo et l'indique.",
        usage: &[("Son de la machine", "aecava"), ("Le micro", "aecava --source micro"), ("Démo", "aecava --demo")],
        keys: &[("s", "style"), ("m", "miroir"), ("↑ ↓", "sensibilité"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "macOS demande l'autorisation d'enregistrer la première fois. Sous Linux : démo seulement.",
    },
    Entry {
        names: &["aeboids", "boids", "nuee", "etourneaux"],
        label: "aeboids",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Une nuée d'oiseaux qui vole en groupe et fuit la souris.",
        what: "Chaque oiseau suit ses voisins, sans chef de file : la nuée se forme, se divise et se reforme. Le faucon (la souris) la disperse.",
        usage: &[("Lancer", "aeboids"), ("Grande nuée", "aeboids --nuee 200")],
        keys: &[("+ / -", "oiseaux"), ("t", "traînées"), ("souris", "faucon"), ("q / Échap", "quitter")],
        note: "",
    },
    Entry {
        names: &["aepipes", "pipes", "pipes.sh", "tuyaux"],
        label: "aepipes",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Des tuyaux qui serpentent à travers l'écran, façon pipes.sh.",
        what: "Des tuyaux de couleur qui avancent et tournent au hasard jusqu'à remplir l'écran, puis tout se vide. Six styles de traits.",
        usage: &[("Lancer", "aepipes"), ("10 tuyaux arrondis", "aepipes --tuyaux 10 --type arrondi"), ("Couleur qui change", "aepipes --change")],
        keys: &[("t", "type"), ("n", "un tuyau de plus"), ("c", "couleurs"), ("r", "vider"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "Types : fin, epais, double, arrondi, ascii, points. --droit 2-40 : plus c'est grand, moins ça tourne.",
    },
    Entry {
        names: &["aeforest", "foret", "forest"],
        label: "aeforest",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Une forêt en parallaxe, de jour ou de nuit avec des lucioles.",
        what: "Plusieurs plans de collines et de sapins défilent à des vitesses différentes dans la brume. La nuit, des étoiles et des lucioles.",
        usage: &[("Lancer", "aeforest"), ("De nuit", "aeforest --nuit")],
        keys: &[("← →", "marche"), ("n", "jour / nuit"), ("b", "brume"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "",
    },
    Entry {
        names: &["aebonsai", "bonsai", "cbonsai"],
        label: "aebonsai",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Un bonsaï pousse branche par branche, fleurit puis perd ses pétales.",
        what: "L'arbre grandit sous tes yeux, se couvre de feuilles, fleurit, perd ses pétales, puis un autre pousse à sa place. Chaque graine donne un arbre différent.",
        usage: &[("Lancer", "aebonsai"), ("Toujours le même arbre", "aebonsai --graine 42"), ("En automne", "aebonsai --saison automne")],
        keys: &[("r", "un autre arbre"), ("s", "saison"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "Saisons : printemps (fleurs roses), ete, automne.",
    },
    Entry {
        names: &["aegarden", "jardin", "garden", "fleurs"],
        label: "aegarden",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Un jardin où les fleurs poussent, s'ouvrent et fanent sans fin.",
        what: "Des fleurs naissent, grandissent, s'ouvrent puis fanent pour laisser la place à d'autres ; des abeilles passent de l'une à l'autre. Un clic plante une fleur.",
        usage: &[("Lancer", "aegarden"), ("Jardin fourni", "aegarden --fleurs 40")],
        keys: &[("clic", "planter une fleur"), ("p", "pluie"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "",
    },
    Entry {
        names: &["aeaurora", "aurore", "aurora"],
        label: "aeaurora",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Une aurore boréale au-dessus d'un paysage enneigé.",
        what: "Des rideaux de lumière ondulent dans le ciel étoilé, en vert et violet comme les vraies, ou aux couleurs du thème.",
        usage: &[("Lancer", "aeaurora"), ("Couleurs du thème", "aeaurora --couleurs theme"), ("Aurore rouge", "aeaurora --couleurs feu")],
        keys: &[("↑ ↓", "intensité"), ("c", "couleurs"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "",
    },
    Entry {
        names: &["aeocean", "sousmarin", "mer"],
        label: "aeocean",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Sous la mer : rayons de lumière, méduses, algues et bulles.",
        what: "Une vue sous la surface : la lumière danse, les méduses remontent en pulsant, les algues ondulent. --abysses passe dans les profondeurs, avec du plancton lumineux.",
        usage: &[("Lancer", "aeocean"), ("Les abysses", "aeocean --abysses")],
        keys: &[("clic", "bulles"), ("m", "une méduse"), ("a", "abysses"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "",
    },
    Entry {
        names: &["aesand", "sablier", "hourglass"],
        label: "aesand",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Un sablier en vraie physique de sable, qui sert aussi de minuteur.",
        what: "Chaque grain tombe, roule et s'empile ; quand le haut est vide, le sablier se retourne. Avec --minutes, il se vide exactement dans le temps donné.",
        usage: &[("Lancer", "aesand"), ("Minuteur de 5 minutes", "aesand --minutes 5")],
        keys: &[("r", "retourner"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "--minutes de 1 à 120.",
    },
    Entry {
        names: &["aesynth", "synthwave", "outrun"],
        label: "aesynth",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "La route synthwave : grille, montagnes en fil de fer, soleil à bandes.",
        what: "Une grille au néon fuit vers l'horizon sous un soleil couchant à bandes, entre des montagnes en fil de fer.",
        usage: &[("Lancer", "aesynth"), ("Style vapeur", "aesynth --style vapeur")],
        keys: &[("← →", "virer"), ("↑ ↓", "vitesse de la route"), ("c", "style"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "Styles : outrun, vapeur, theme.",
    },
    Entry {
        names: &["aetrain", "train"],
        label: "aetrain",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Un train traverse la campagne du jour à la nuit.",
        what: "Le paysage défile derrière le train, les poteaux passent, la fumée s'étire et les fenêtres s'allument au crépuscule.",
        usage: &[("Lancer", "aetrain"), ("De nuit", "aetrain --nuit"), ("Trois wagons", "aetrain --wagons 3")],
        keys: &[("← →", "vitesse du train"), ("n", "avancer l'heure"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "",
    },
    Entry {
        names: &["aerainwin", "vitre", "fenetrepluie"],
        label: "aerainwin",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Une vitre sous la pluie, la ville floue derrière.",
        what: "Des gouttes se posent sur la vitre, grossissent, glissent en avalant les autres et laissent une traînée ; derrière, les lumières floues de la ville.",
        usage: &[("Lancer", "aerainwin"), ("Averse", "aerainwin --averse 8"), ("Avec le cadre", "aerainwin --cadre")],
        keys: &[("↑ ↓", "pluie"), ("f", "cadre"), ("clic", "essuyer"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "",
    },
    Entry {
        names: &["aeneon", "neon", "enseigne"],
        label: "aeneon",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Une enseigne au néon qui grésille, avec ton texte.",
        what: "Ton texte en gros tubes de néon sur un mur de briques, avec leur halo ; une lettre fatiguée bourdonne et parfois tout saute. Plusieurs lignes avec |.",
        usage: &[("AETHER", "aeneon"), ("Ton texte", "aeneon \"ouvert\""), ("Deux lignes", "aeneon \"bar|ouvert la nuit\""), ("En cyan", "aeneon --couleur cyan")],
        keys: &[("c", "couleur"), ("m", "mur"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "Couleurs : rose, cyan, vert, jaune, accent, rouge.",
    },
    Entry {
        names: &["aevoxel", "voxel", "comanche"],
        label: "aevoxel",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Survol d'un paysage en voxels, à l'ancienne.",
        what: "Un rendu en voxels façon années 90 : collines, lacs, neige sur les sommets et brume au loin. Le pilote automatique suit le relief, ou tu pilotes.",
        usage: &[("Lancer", "aevoxel"), ("Piloter soi-même", "aevoxel --manuel")],
        keys: &[("← →", "tourner"), ("↑ ↓", "altitude"), ("m", "pilote auto / manuel"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "",
    },
    Entry {
        names: &["aemetaball3d", "metaball", "metaballs", "blobs"],
        label: "aemetaball3d",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Des gouttes liquides en 3D qui fusionnent.",
        what: "Des sphères qui se frôlent et se fondent l'une dans l'autre, rendues en 3D avec lumière et reflets, ou en chrome poli.",
        usage: &[("Lancer", "aemetaball3d"), ("8 gouttes", "aemetaball3d --gouttes 8"), ("Chrome", "aemetaball3d --chrome")],
        keys: &[("↑ ↓", "gouttes"), ("c", "couleurs / chrome"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "",
    },
    Entry {
        names: &["aekaleido", "kaleidoscope"],
        label: "aekaleido",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Un kaléidoscope qui tourne aux couleurs du thème.",
        what: "Un motif replié en miroir autour du centre, qui tourne et se transforme lentement.",
        usage: &[("Lancer", "aekaleido"), ("8 miroirs", "aekaleido --miroirs 8")],
        keys: &[("← →", "miroirs"), ("c", "couleurs"), ("z", "zoom"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "De 3 à 16 miroirs.",
    },
    Entry {
        names: &["aescroller", "scroller", "defilant"],
        label: "aescroller",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Le défilant des démos : un texte qui ondule en arc-en-ciel.",
        what: "Un texte en grosses lettres défile en vague, devant des barres de couleur et un champ d'étoiles, comme dans les démos d'antan.",
        usage: &[("Lancer", "aescroller"), ("Ton message", "aescroller \"salut tout le monde\""), ("Sans barres", "aescroller --barres 0")],
        keys: &[("↑ ↓", "vague"), ("b", "barres"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "",
    },
    Entry {
        names: &["aewormhole", "wormhole", "vortex"],
        label: "aewormhole",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Un trou de ver : des particules aspirées en spirale.",
        what: "Des milliers de particules tournent en spirale et accélèrent vers le centre, où la lumière disparaît.",
        usage: &[("Lancer", "aewormhole"), ("Sept bras", "aewormhole --bras 7")],
        keys: &[("← →", "sens de rotation"), ("↑ ↓", "particules"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "",
    },
    Entry {
        names: &["aeblackhole", "trounoir", "blackhole"],
        label: "aeblackhole",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Un trou noir et son disque d'accrétion, la lumière courbée.",
        what: "Le disque tourne autour de l'ombre, son arrière apparaît au-dessus (lentille gravitationnelle) et les étoiles du fond se dédoublent en passant derrière.",
        usage: &[("Lancer", "aeblackhole"), ("Vu de plus haut", "aeblackhole --inclinaison 35")],
        keys: &[("↑ ↓", "inclinaison"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "Une approximation qui donne l'impression juste, pas un calcul de relativité.",
    },
    Entry {
        names: &["aegalaxy", "galaxie", "galaxy"],
        label: "aegalaxy",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Une galaxie spirale de milliers d'étoiles qui tourne.",
        what: "Des milliers d'étoiles sur des orbites elliptiques dessinent deux bras spiraux autour d'un bulbe lumineux.",
        usage: &[("Lancer", "aegalaxy"), ("Plus d'étoiles", "aegalaxy --etoiles 15000")],
        keys: &[("↑ ↓", "inclinaison"), ("z", "zoom"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "",
    },
    Entry {
        names: &["aedna", "adn", "dna", "helice"],
        label: "aedna",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Une double hélice d'ADN qui tourne, avec ses paires de bases.",
        what: "L'hélice tourne avec ses paires A-T et G-C colorées ; la séquence défile en bas, et de temps en temps une mutation s'allume.",
        usage: &[("Lancer", "aedna"), ("Ta séquence", "aedna --sequence GATTACA")],
        keys: &[("↑ ↓", "vitesse de rotation"), ("m", "mutation"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "",
    },
    Entry {
        names: &["aepend", "pendule", "pendulum", "chaos"],
        label: "aepend",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Des doubles pendules lancés presque pareil, que le chaos sépare.",
        what: "Plusieurs doubles pendules partent à un millième de radian d'écart : ils dansent ensemble, puis divergent complètement. L'écart s'affiche en bas.",
        usage: &[("Lancer", "aepend"), ("6 pendules", "aepend --pendules 6")],
        keys: &[("n", "un pendule de plus"), ("r", "relancer"), ("t", "traînées"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "",
    },
    Entry {
        names: &["aefluid", "fluide", "fluid", "encre"],
        label: "aefluid",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "De l'encre dans l'eau : une vraie simulation de fluide.",
        what: "Des jets tournent et mélangent des encres aux couleurs du thème ; glisser avec la souris remue l'eau.",
        usage: &[("Lancer", "aefluid"), ("Seulement à la souris", "aefluid --calme")],
        keys: &[("glisser", "remuer"), ("a", "jets automatiques"), ("r", "vider"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "",
    },
    Entry {
        names: &["aeflow", "flowfield", "courants"],
        label: "aeflow",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Des particules suivent un courant invisible et peignent un tableau.",
        what: "Des centaines de particules suivent un champ de courants qui change lentement et laissent leur trace. Avec --toile, rien ne s'efface.",
        usage: &[("Lancer", "aeflow"), ("La toile se remplit", "aeflow --toile")],
        keys: &[("r", "nouvelle toile"), ("c", "couleurs"), ("f", "effacement"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "",
    },
    Entry {
        names: &["aecrystal", "cristal", "givre", "dla"],
        label: "aecrystal",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Un cristal ou du givre qui pousse grain par grain.",
        what: "Des particules errent au hasard et se figent en touchant le cristal : des branches de givre se dessinent depuis le centre, ou depuis le bas avec --givre.",
        usage: &[("Un flocon", "aecrystal"), ("Du givre", "aecrystal --givre")],
        keys: &[("g", "flocon / givre"), ("r", "recommencer"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "",
    },
    Entry {
        names: &["aetruchet", "truchet", "10print"],
        label: "aetruchet",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Des tuiles de Truchet qui pivotent et redessinent le motif.",
        what: "Des tuiles à quarts de cercle forment des chemins sans fin ; elles pivotent une à une. Le style lignes donne le labyrinthe de diagonales « 10 PRINT ».",
        usage: &[("Lancer", "aetruchet"), ("Diagonales", "aetruchet --style lignes"), ("Grandes tuiles", "aetruchet --taille 14")],
        keys: &[("s", "style"), ("↑ ↓", "taille des tuiles"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "",
    },
    Entry {
        names: &["aeweave", "tissage", "metier", "tartan"],
        label: "aeweave",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Un métier à tisser : un tartan apparaît rang après rang.",
        what: "La navette fait l'aller-retour entre les fils de chaîne, chaque passage ajoute un rang, et le tissu sort avec son motif écossais.",
        usage: &[("Lancer", "aeweave"), ("En satin", "aeweave --armure satin")],
        keys: &[("a", "armure"), ("c", "tartan"), ("Espace", "pause"), ("q / Échap", "quitter")],
        note: "Armures : toile, serge, satin, chevron.",
    },
    Entry {
        names: &["aesys", "sys", "btop", "htop", "top"],
        label: "aesys",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Moniteur en direct : processeur, mémoire, réseau, disques.",
        what: "Tableau de bord rafraîchi chaque seconde : courbe d'utilisation du processeur, mémoire et swap, débit réseau, remplissage de chaque disque. Pour voir d'un coup d'œil ce qui ralentit la machine.",
        usage: &[("Ouvrir", "aesys")],
        keys: &[("q / Échap", "quitter")],
        note: "",
    },
    Entry {
        names: &["aeclock", "clock", "horloge"],
        label: "aeclock",
        group: Group::Info,
        kind: "commande",
        needs: Needs::Always,
        short: "Grande horloge en blocs, à la couleur du thème.",
        what: "Affiche l'heure en très grands chiffres au centre du panneau : sympa dans un panneau à côté de ton travail.",
        usage: &[("Ouvrir", "aeclock")],
        keys: &[("q / Échap", "quitter")],
        note: "",
    },
];

/// Pages d'exemples pour des commandes courantes (façon tldr).
pub struct Page {
    pub names: &'static [&'static str],
    pub about: &'static str,
    pub examples: &'static [(&'static str, &'static str)],
}

pub const PAGES: &[Page] = &[
    Page {
        names: &["git"],
        about: "Gestion de versions.",
        examples: &[
            ("Voir ce qui a changé", "git status"),
            ("Indexer un fichier, puis valider", "git add fichier && git commit -m \"message\""),
            ("Créer une branche et y aller", "git switch -c ma-branche"),
            ("Récupérer et fusionner la branche distante", "git pull"),
            ("Annuler les modifications d'un fichier", "git restore fichier"),
            ("Historique compact", "git log --oneline --graph -20"),
            ("Mettre de côté son travail en cours", "git stash"),
            ("Plus simple : tout ça au clavier", "aegit"),
        ],
    },
    Page {
        names: &["tar"],
        about: "Archives .tar, .tar.gz, .tgz.",
        examples: &[
            ("Extraire une archive", "tar -xf archive.tar.gz"),
            ("Extraire dans un dossier", "tar -xf archive.tar.gz -C dossier"),
            ("Créer une archive compressée", "tar -czf archive.tar.gz dossier"),
            ("Lister le contenu sans extraire", "tar -tf archive.tar.gz"),
        ],
    },
    Page {
        names: &["find"],
        about: "Chercher des fichiers (Unix, Git Bash, WSL).",
        examples: &[
            ("Par nom, sous le dossier courant", "find . -name \"*.toml\""),
            ("Seulement les dossiers", "find . -type d -name src"),
            ("Modifiés depuis moins d'un jour", "find . -mtime -1"),
            ("Supprimer les fichiers trouvés (attention)", "find . -name \"*.tmp\" -delete"),
        ],
    },
    Page {
        names: &["grep", "rg"],
        about: "Chercher du texte dans des fichiers.",
        examples: &[
            ("Dans tous les fichiers, récursivement", "grep -rn \"motif\" ."),
            ("Sans tenir compte de la casse", "grep -ri \"motif\" ."),
            ("Seulement le nom des fichiers", "grep -rl \"motif\" ."),
            ("Avec ripgrep, plus rapide", "rg \"motif\""),
        ],
    },
    Page {
        names: &["curl"],
        about: "Requêtes HTTP.",
        examples: &[
            ("Télécharger dans un fichier", "curl -LO https://exemple.org/fichier.zip"),
            ("Voir seulement les en-têtes", "curl -I https://exemple.org"),
            ("Envoyer du JSON", "curl -X POST -H \"Content-Type: application/json\" -d '{\"a\":1}' https://exemple.org/api"),
        ],
    },
    Page {
        names: &["ssh"],
        about: "Se connecter à une machine distante.",
        examples: &[
            ("Se connecter", "ssh utilisateur@machine"),
            ("Sur un autre port", "ssh -p 2222 utilisateur@machine"),
            ("Créer une clé", "ssh-keygen -t ed25519"),
            ("Rediriger un port local", "ssh -L 8080:localhost:80 utilisateur@machine"),
        ],
    },
    Page {
        names: &["scp"],
        about: "Copier des fichiers par SSH.",
        examples: &[
            ("Envoyer un fichier", "scp fichier utilisateur@machine:~/"),
            ("Récupérer un fichier", "scp utilisateur@machine:~/fichier ."),
            ("Copier un dossier entier", "scp -r dossier utilisateur@machine:~/"),
        ],
    },
    Page {
        names: &["chmod"],
        about: "Droits d'un fichier (Unix).",
        examples: &[
            ("Rendre un script exécutable", "chmod +x script.sh"),
            ("Lecture/écriture pour soi seul", "chmod 600 fichier"),
            ("Récursivement", "chmod -R u+rw dossier"),
        ],
    },
    Page {
        names: &["ps", "kill"],
        about: "Processus (Unix).",
        examples: &[
            ("Tous les processus", "ps aux"),
            ("Trouver un processus par nom", "ps aux | grep nom"),
            ("Arrêter un processus", "kill 1234"),
            ("Forcer l'arrêt", "kill -9 1234"),
        ],
    },
    Page {
        names: &["cargo"],
        about: "Rust : compiler, tester, publier.",
        examples: &[
            ("Compiler en mode optimisé", "cargo build --release"),
            ("Lancer les tests", "cargo test"),
            ("Lancer le programme", "cargo run -- arguments"),
            ("Ajouter une dépendance", "cargo add serde --features derive"),
            ("Vérifier le style et les avertissements", "cargo fmt && cargo clippy"),
        ],
    },
    Page {
        names: &["npm"],
        about: "Node : paquets et scripts.",
        examples: &[
            ("Installer les dépendances du projet", "npm install"),
            ("Ajouter un paquet de développement", "npm install -D vitest"),
            ("Lancer un script de package.json", "npm run build"),
            ("Paquets obsolètes", "npm outdated"),
        ],
    },
    Page {
        names: &["docker"],
        about: "Conteneurs.",
        examples: &[
            ("Conteneurs en cours", "docker ps"),
            ("Lancer une image, port 8080", "docker run --rm -p 8080:80 nginx"),
            ("Ouvrir un shell dans un conteneur", "docker exec -it nom sh"),
            ("Construire une image", "docker build -t mon-image ."),
            ("Faire le ménage", "docker system prune"),
        ],
    },
    Page {
        names: &["winget"],
        about: "Installer des logiciels sous Windows.",
        examples: &[
            ("Chercher un logiciel", "winget search nom"),
            ("Installer", "winget install Git.Git"),
            ("Tout mettre à jour", "winget upgrade --all"),
            ("Logiciels installés", "winget list"),
        ],
    },
    Page {
        names: &["get-childitem", "ls", "dir", "gci"],
        about: "Lister des fichiers (PowerShell : Get-ChildItem).",
        examples: &[
            ("Avec les fichiers cachés", "Get-ChildItem -Force"),
            ("Récursivement, par motif", "Get-ChildItem -Recurse -Filter *.toml"),
            ("Les plus gros fichiers", "Get-ChildItem -Recurse | Sort-Object Length -Descending | Select-Object -First 10"),
            ("Unix : liste détaillée", "ls -lah"),
            ("Plus visuel : gestionnaire de fichiers", "aefm"),
        ],
    },
    Page {
        names: &["select-string", "sls"],
        about: "Chercher du texte (PowerShell, l'équivalent de grep).",
        examples: &[
            ("Dans des fichiers", "Select-String -Path *.rs -Pattern \"motif\""),
            ("Récursivement", "Get-ChildItem -Recurse -File | Select-String \"motif\""),
        ],
    },
    Page {
        names: &["get-process", "stop-process"],
        about: "Processus (PowerShell).",
        examples: &[
            ("Les processus qui consomment le plus", "Get-Process | Sort-Object CPU -Descending | Select-Object -First 10"),
            ("Arrêter par nom", "Stop-Process -Name notepad"),
            ("Quel processus écoute un port", "Get-NetTCPConnection -LocalPort 8080 | Select-Object OwningProcess"),
        ],
    },
    Page {
        names: &["ffmpeg"],
        about: "Convertir de l'audio et de la vidéo.",
        examples: &[
            ("Changer de format", "ffmpeg -i entree.mov sortie.mp4"),
            ("Extraire l'audio", "ffmpeg -i video.mp4 -vn audio.mp3"),
            ("Couper un extrait (de 0:30, 10 s)", "ffmpeg -ss 00:00:30 -t 10 -i entree.mp4 -c copy extrait.mp4"),
        ],
    },
    Page {
        names: &["zip", "unzip", "expand-archive", "compress-archive"],
        about: "Archives .zip.",
        examples: &[
            ("Unix : compresser un dossier", "zip -r archive.zip dossier"),
            ("Unix : extraire", "unzip archive.zip -d dossier"),
            ("PowerShell : compresser", "Compress-Archive dossier archive.zip"),
            ("PowerShell : extraire", "Expand-Archive archive.zip -DestinationPath dossier"),
        ],
    },
    Page {
        names: &["du", "df"],
        about: "Place sur le disque (Unix).",
        examples: &[("Taille de chaque dossier ici", "du -sh *"), ("Espace libre des disques", "df -h"), ("Plus visuel", "aesys")],
    },
    Page {
        names: &["sed"],
        about: "Modifier du texte en flux (Unix).",
        examples: &[
            ("Remplacer dans la sortie", "echo bonjour | sed 's/jour/soir/'"),
            ("Remplacer dans un fichier, sur place", "sed -i 's/ancien/nouveau/g' fichier"),
        ],
    },
];

/// Mots qui ouvrent la liste des raccourcis de la fenêtre.
pub const SHORTCUT_WORDS: &[&str] = &["raccourcis", "touches", "keys", "shortcuts", "clavier", "fenetre", "fenêtre"];

/// Groupes de raccourcis de la fenêtre, par préfixe d'action.
pub const SHORTCUT_GROUPS: &[(&str, &[&str])] = &[
    ("Onglets et espaces", &["tab.", "scratchpad.", "layout."]),
    ("Fenêtres de terminal (panneaux)", &["pane.", "group."]),
    ("Commandes et texte", &["block.", "copy.", "clipboard.", "search.", "font.", "terminal."]),
    ("Fenêtre d'Aether", &["window."]),
    ("Réglages", &["palette.", "profile.", "theme.", "appearance.", "wallpaper.", "studio.", "config."]),
];

/// Remplace les repères `{j}`, `{find.*}` par les réglages de l'utilisateur.
pub fn fill(text: &str, j: &str, files: &str, history: &str, folders: &str) -> String {
    text.replace("{j}", j).replace("{find.files}", files).replace("{find.history}", history).replace("{find.folders}", folders)
}

/// `ctrl+shift+t` → `Ctrl+Shift+T`.
pub fn pretty_chord(chord: &str) -> String {
    if chord.is_empty() {
        return "(aucun)".into();
    }
    chord
        .split('+')
        .map(|part| match part {
            "plus" => "+".to_string(),
            "up" => "↑".into(),
            "down" => "↓".into(),
            "left" => "←".into(),
            "right" => "→".into(),
            "pageup" => "PgPréc".into(),
            "pagedown" => "PgSuiv".into(),
            "escape" => "Échap".into(),
            "enter" => "Entrée".into(),
            "space" => "Espace".into(),
            p if p.chars().count() == 1 => p.to_uppercase(),
            p => {
                let mut c = p.chars();
                c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
            }
        })
        .collect::<Vec<_>>()
        .join("+")
}

/// Minuscules sans accents, pour chercher.
pub fn fold(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'à' | 'â' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'î' | 'ï' => 'i',
            'ô' | 'ö' => 'o',
            'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            c => c,
        })
        .collect()
}

pub fn find_entry(name: &str) -> Option<&'static Entry> {
    let n = fold(name);
    ENTRIES.iter().find(|e| e.names.iter().any(|x| fold(x) == n))
}

pub fn find_page(name: &str) -> Option<&'static Page> {
    let n = fold(name);
    PAGES.iter().find(|p| p.names.iter().any(|x| fold(x) == n))
}

/// Entrées dont le texte contient tous les mots de la recherche.
pub fn search(query: &str) -> Vec<&'static Entry> {
    let words: Vec<String> = fold(query).split_whitespace().map(String::from).collect();
    if words.is_empty() {
        return Vec::new();
    }
    ENTRIES
        .iter()
        .filter(|e| {
            let hay = fold(&format!("{} {} {} {}", e.names.join(" "), e.short, e.what, e.usage.iter().map(|u| u.0).collect::<Vec<_>>().join(" ")));
            words.iter().all(|w| hay.contains(w.as_str()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn names_are_unique_lowercase_and_entries_complete() {
        let mut seen = HashSet::new();
        for e in ENTRIES {
            assert!(!e.short.is_empty() && !e.what.is_empty() && !e.usage.is_empty(), "{}", e.names[0]);
            for n in e.names {
                assert_eq!(*n, n.to_lowercase());
                assert!(seen.insert(fold(n)), "{n} en double");
            }
        }
        for p in PAGES {
            assert!(!p.examples.is_empty());
            for n in p.names {
                assert_eq!(*n, n.to_lowercase());
                assert!(seen.insert(fold(n)), "{n} en double");
            }
        }
        for w in SHORTCUT_WORDS {
            assert!(!seen.contains(&fold(w)), "{w} masquerait une fiche");
        }
    }

    #[test]
    fn every_shipped_command_has_an_entry() {
        // Chaque binaire du crate (sauf l'aide elle-même) est documenté.
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/bin");
        for f in std::fs::read_dir(dir).unwrap() {
            let name = f.unwrap().path().file_stem().unwrap().to_string_lossy().into_owned();
            assert!(find_entry(&name).is_some(), "aucune fiche aehelp pour la commande « {name} »");
        }
    }

    #[test]
    fn lookups_and_search() {
        assert!(find_entry("J").is_some());
        assert!(find_entry("Thème").is_some());
        assert!(find_page("Get-ChildItem").is_some());
        let r = search("dossier");
        assert!(r.iter().any(|e| e.names[0] == "aejump"));
        assert!(r.iter().any(|e| e.names[0] == "aefm"));
        assert!(search("").is_empty());
    }

    #[test]
    fn placeholders_and_chords() {
        assert_eq!(fill("{j}i puis {find.files}", "z", "ctrl+t", "ctrl+r", "alt+c"), "zi puis ctrl+t");
        assert_eq!(pretty_chord("ctrl+shift+t"), "Ctrl+Shift+T");
        assert_eq!(pretty_chord("alt+shift+right"), "Alt+Shift+→");
        assert_eq!(pretty_chord("f11"), "F11");
    }
}
