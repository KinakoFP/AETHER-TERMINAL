//! `aehelp` : quelques exemples concrets pour une commande, au lieu de la
//! page de manuel entière (façon tldr). Hors ligne : les exemples sont
//! fournis avec Aether.
//!
//! ```text
//! aehelp            liste des commandes connues
//! aehelp <commande> ses exemples
//! ```

use aether_cli::fuzzy;
use aether_cli::tui::{bold, fg, Palette};
use std::io::Write;
use std::process::ExitCode;

struct Page {
    names: &'static [&'static str],
    about: &'static str,
    examples: &'static [(&'static str, &'static str)],
}

const PAGES: &[Page] = &[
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
        examples: &[
            ("Taille de chaque dossier ici", "du -sh *"),
            ("Espace libre des disques", "df -h"),
        ],
    },
    Page {
        names: &["sed"],
        about: "Modifier du texte en flux (Unix).",
        examples: &[
            ("Remplacer dans la sortie", "echo bonjour | sed 's/jour/soir/'"),
            ("Remplacer dans un fichier, sur place", "sed -i 's/ancien/nouveau/g' fichier"),
        ],
    },
    Page {
        names: &["aether", "ae"],
        about: "Les commandes d'Aether.",
        examples: &[
            ("Aller dans un dossier fréquent", "j projet"),
            ("Choisir parmi les dossiers fréquents", "ji"),
            ("Explorer et changer de dossier", "aefiles"),
            ("État git, indexer, valider", "aegit"),
            ("Afficher un fichier en couleurs", "aepeek fichier"),
            ("Changer de thème", "aethemes config"),
            ("Fiche système", "aefetch"),
        ],
    },
];

fn find(name: &str) -> Option<&'static Page> {
    let n = name.to_lowercase();
    PAGES.iter().find(|p| p.names.contains(&n.as_str()))
}

fn main() -> ExitCode {
    let pal = Palette::current();
    let mut out = std::io::stdout().lock();
    let Some(name) = std::env::args().nth(1) else {
        let _ = writeln!(out, "{}", bold(&pal.accent, "aehelp <commande>"));
        let mut names: Vec<&str> = PAGES.iter().map(|p| p.names[0]).collect();
        names.sort();
        let _ = writeln!(out, "{}", fg(&pal.muted, &format!("Exemples disponibles : {}", names.join(", "))));
        return ExitCode::SUCCESS;
    };
    if name == "--version" || name == "-V" {
        let _ = writeln!(out, "aehelp {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    let Some(page) = find(&name) else {
        let all: Vec<String> = PAGES.iter().flat_map(|p| p.names.iter().map(|n| n.to_string())).collect();
        let close: Vec<&str> = fuzzy::filter(&name, &all).into_iter().take(3).map(|i| all[i].as_str()).collect();
        eprintln!("aehelp : pas d'exemples pour « {name} ». Essayez « {name} --help ».");
        if !close.is_empty() {
            eprintln!("Proches : {}", close.join(", "));
        }
        return ExitCode::from(1);
    };
    let _ = writeln!(out, "{}  {}", bold(&pal.accent, page.names[0]), fg(&pal.muted, page.about));
    for (what, cmd) in page.examples {
        let _ = writeln!(out, "\n{}", fg(&pal.muted, &format!("{what} :")));
        let _ = writeln!(out, "  {}", fg(&pal.text, cmd));
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_unique_and_lowercase() {
        let mut seen = std::collections::HashSet::new();
        for p in PAGES {
            assert!(!p.examples.is_empty());
            for n in p.names {
                assert_eq!(*n, n.to_lowercase());
                assert!(seen.insert(*n), "{n} en double");
            }
        }
        assert!(find("Git").is_some());
        assert!(find("Get-ChildItem").is_some());
    }
}
