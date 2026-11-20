//! `aefetch` : informations système façon neofetch, aux couleurs du thème.

use aether_cli::{bar, human_bytes, paint, paint_bold, visible_width};
use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};

const LOGO: [&str; 9] = [
    "  ▄▄▄          ",
    "   ▀███▄       ",
    "     ▀███▄     ",
    "       ▀███▄   ",
    "       ▄███▀   ",
    "     ▄███▀     ",
    "   ▄███▀       ",
    "  ▀▀▀    ",
    "               ",
];

fn shell_name() -> String {
    if let Ok(p) = std::env::var("AETHER_PROFILE") {
        return p;
    }
    if let Ok(s) = std::env::var("SHELL") {
        return s.rsplit('/').next().unwrap_or(&s).to_string();
    }
    if std::env::var_os("PSModulePath").is_some() {
        return "PowerShell".into();
    }
    "inconnu".into()
}

fn uptime_text(secs: u64) -> String {
    let (d, h, m) = (secs / 86_400, (secs % 86_400) / 3600, (secs % 3600) / 60);
    match (d, h) {
        (0, 0) => format!("{m} min"),
        (0, _) => format!("{h} h {m:02} min"),
        _ => format!("{d} j {h} h {m:02} min"),
    }
}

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
    let (config, _) = aether_cli::load_config();
    let theme = aether_cli::active_theme(&config);
    let t = &theme.terminal;
    let accent = theme.prompt.colors.symbol.clone().unwrap_or_else(|| theme.ui.accent.clone());
    let label = theme.prompt.colors.path.clone().unwrap_or_else(|| t.blue.clone());
    let muted = theme.syntax.comment.clone().unwrap_or_else(|| t.bright_black.clone());

    let mut sys = System::new_with_specifics(
        RefreshKind::nothing().with_memory(MemoryRefreshKind::everything()).with_cpu(CpuRefreshKind::nothing()),
    );
    sys.refresh_memory();
    let cpu = sys.cpus().first().map(|c| c.brand().trim().to_string()).filter(|b| !b.is_empty()).unwrap_or_else(|| "inconnu".into());
    let cores = sys.cpus().len();
    let user = std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_else(|_| "user".into());
    let host = System::host_name().unwrap_or_else(|| "localhost".into());
    let mem_total = sys.total_memory();
    let mem_used = sys.used_memory();
    let ratio = if mem_total > 0 { mem_used as f64 / mem_total as f64 } else { 0.0 };
    let terminal = match (std::env::var("TERM_PROGRAM"), std::env::var("TERM_PROGRAM_VERSION")) {
        (Ok(p), Ok(v)) => format!("{p} {v}"),
        (Ok(p), _) => p,
        _ => "inconnu".into(),
    };
    let font = config.appearance.font.family.split(',').next().unwrap_or("").trim().trim_matches('"').to_string();

    let title = format!("{}{}{}", paint_bold(&accent, &user), paint(&t.foreground, "@"), paint_bold(&accent, &host.to_lowercase()));
    let rule = paint(&muted, &"─".repeat(visible_width(&title)));
    let row = |k: &str, v: String| format!("{} {}", paint_bold(&label, &format!("{k:<9}")), v);
    let palette_n: String = [&t.black, &t.red, &t.green, &t.yellow, &t.blue, &t.magenta, &t.cyan, &t.white].iter().map(|c| paint(c, "███")).collect();
    let palette_b: String =
        [&t.bright_black, &t.bright_red, &t.bright_green, &t.bright_yellow, &t.bright_blue, &t.bright_magenta, &t.bright_cyan, &t.bright_white]
            .iter()
            .map(|c| paint(c, "███"))
            .collect();

    let info = vec![
        title,
        rule,
        row("OS", System::long_os_version().unwrap_or_else(|| std::env::consts::OS.into())),
        row("Noyau", System::kernel_version().unwrap_or_else(|| "?".into())),
        row("Uptime", uptime_text(System::uptime())),
        row("Shell", shell_name()),
        row("Terminal", terminal),
        row("Thème", format!("{} ({})", theme.name, theme.id)),
        row("Police", format!("{font} {}", config.appearance.font.size)),
        row("CPU", format!("{cpu} ({cores} threads)")),
        row("Mémoire", format!("{}  {} / {}", bar(ratio, 16, &t.green, &t.yellow, &t.red, &t.bright_black), human_bytes(mem_used), human_bytes(mem_total))),
        String::new(),
        palette_n,
        palette_b,
    ];
    println!();
    let n = info.len().max(LOGO.len());
    for i in 0..n {
        let logo = match LOGO.get(i) {
            Some(l) if i == 7 => format!("{}{}", paint_bold(&accent, l), paint_bold(&label, "▀▀▀▀▀▀")),
            Some(l) => paint_bold(&accent, l),
            None => " ".repeat(15),
        };
        println!("  {logo}  {}", info.get(i).cloned().unwrap_or_default());
    }
    println!();
}
