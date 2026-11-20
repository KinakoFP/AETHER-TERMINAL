//! `aecolors` : les 16 couleurs du thème actif.
//! `aecolors --names` ajoute le nom et la valeur de chaque couleur.

use aether_cli::{paint, paint_bold};

/// Sortie dans un tube fermé (`| head`) : on s'arrête sans erreur.
fn quiet_pipe() {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg = info.to_string();
        if msg.contains("Broken pipe") || msg.contains("os error 232") {
            std::process::exit(0);
        }
        default(info);
    }));
}

fn main() {
    quiet_pipe();
    let names = std::env::args().any(|a| a == "--names" || a == "-n");
    let (config, _) = aether_cli::load_config();
    let theme = aether_cli::active_theme(&config);
    let t = &theme.terminal;
    let normal = [("black", &t.black), ("red", &t.red), ("green", &t.green), ("yellow", &t.yellow), ("blue", &t.blue), ("magenta", &t.magenta), ("cyan", &t.cyan), ("white", &t.white)];
    let bright = [
        ("bright_black", &t.bright_black),
        ("bright_red", &t.bright_red),
        ("bright_green", &t.bright_green),
        ("bright_yellow", &t.bright_yellow),
        ("bright_blue", &t.bright_blue),
        ("bright_magenta", &t.bright_magenta),
        ("bright_cyan", &t.bright_cyan),
        ("bright_white", &t.bright_white),
    ];
    println!();
    println!("  {}  {}", paint_bold(&t.foreground, &theme.name), paint(&t.bright_black, &theme.id));
    println!();
    for row in [&normal, &bright] {
        for _ in 0..2 {
            let line: String = row.iter().map(|(_, c)| format!("{} ", paint(c, "██████"))).collect();
            println!("  {line}");
        }
        println!();
    }
    if names {
        for (n, c) in normal.iter().chain(bright.iter()) {
            println!("  {}  {:<15} {}", paint(c, "██"), n, paint(&t.bright_black, c));
        }
        println!();
    }
}
