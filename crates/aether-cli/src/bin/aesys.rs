//! `aesys` : moniteur système façon btop. q ou Échap pour quitter.

use aether_cli::{bar, fit, human_bytes, paint, paint_bold, sparkline, FullScreen};
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use crossterm::{cursor, queue, terminal};
use std::collections::VecDeque;
use std::io::Write;
use std::time::{Duration, Instant};
use sysinfo::{CpuRefreshKind, Disks, MemoryRefreshKind, Networks, RefreshKind, System};

fn main() -> std::io::Result<()> {
    let (config, _) = aether_cli::load_config();
    let theme = aether_cli::active_theme(&config);
    let t = theme.terminal.clone();
    let label = theme.prompt.colors.path.clone().unwrap_or_else(|| t.blue.clone());
    let accent = theme.prompt.colors.symbol.clone().unwrap_or_else(|| theme.ui.accent.clone());
    let muted = theme.syntax.comment.clone().unwrap_or_else(|| t.bright_black.clone());

    let mut sys = System::new_with_specifics(
        RefreshKind::nothing().with_cpu(CpuRefreshKind::nothing().with_cpu_usage()).with_memory(MemoryRefreshKind::everything()),
    );
    let mut disks = Disks::new_with_refreshed_list();
    let mut nets = Networks::new_with_refreshed_list();
    let mut cpu_hist: VecDeque<f64> = VecDeque::new();
    let mut net_hist: VecDeque<f64> = VecDeque::new();
    let _screen = FullScreen::enter()?;
    let mut out = std::io::stdout();
    let mut last = Instant::now();
    std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
    loop {
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        disks.refresh(true);
        nets.refresh(true);
        let dt = last.elapsed().as_secs_f64().max(0.001);
        last = Instant::now();
        let cpu = sys.global_cpu_usage() as f64 / 100.0;
        let (rx, tx) = nets.iter().fold((0u64, 0u64), |(r, s), (_, n)| (r + n.received(), s + n.transmitted()));
        let rx_rate = rx as f64 / dt;
        let tx_rate = tx as f64 / dt;
        let (cols, rows) = terminal::size()?;
        let width = (cols as usize).saturating_sub(4).max(40);
        let graph_w = width.saturating_sub(22).max(10);
        cpu_hist.push_back(cpu);
        net_hist.push_back(rx_rate);
        while cpu_hist.len() > graph_w {
            cpu_hist.pop_front();
        }
        while net_hist.len() > graph_w {
            net_hist.pop_front();
        }
        let net_max = net_hist.iter().cloned().fold(1.0, f64::max);
        let net_norm: Vec<f64> = net_hist.iter().map(|v| v / net_max).collect();
        let cpu_v: Vec<f64> = cpu_hist.iter().cloned().collect();

        let mut lines: Vec<String> = Vec::new();
        lines.push(format!("{}  {}", paint_bold(&accent, "aesys"), paint(&muted, &format!("{} · q pour quitter", System::host_name().unwrap_or_default()))));
        lines.push(String::new());
        let pct = |v: f64| format!("{:>5.1} %", v * 100.0).replace('.', ",");
        lines.push(format!("{} {} {}", paint_bold(&label, "CPU     "), paint(&t.green, &sparkline(&cpu_v)), paint(&t.foreground, &pct(cpu))));
        let mem = if sys.total_memory() > 0 { sys.used_memory() as f64 / sys.total_memory() as f64 } else { 0.0 };
        let bar_w = graph_w.min(40);
        lines.push(format!(
            "{} {} {}",
            paint_bold(&label, "Mémoire "),
            bar(mem, bar_w, &t.green, &t.yellow, &t.red, &t.bright_black),
            paint(&t.foreground, &format!("{} / {}", human_bytes(sys.used_memory()), human_bytes(sys.total_memory())))
        ));
        if sys.total_swap() > 0 {
            let sw = sys.used_swap() as f64 / sys.total_swap() as f64;
            lines.push(format!("{} {} {}", paint_bold(&label, "Swap    "), bar(sw, bar_w, &t.green, &t.yellow, &t.red, &t.bright_black), paint(&t.foreground, &human_bytes(sys.used_swap()))));
        }
        lines.push(format!(
            "{} {} {}",
            paint_bold(&label, "Réseau  "),
            paint(&t.cyan, &sparkline(&net_norm)),
            paint(&t.foreground, &format!("↓ {}/s  ↑ {}/s", human_bytes(rx_rate as u64), human_bytes(tx_rate as u64)))
        ));
        lines.push(String::new());
        lines.push(paint_bold(&label, "Disques"));
        let mut seen = std::collections::HashSet::new();
        for d in disks.list() {
            let total = d.total_space();
            if total == 0 || !seen.insert(d.mount_point().to_path_buf()) {
                continue;
            }
            let used = total - d.available_space();
            let mount = d.mount_point().to_string_lossy();
            lines.push(format!(
                "  {} {} {}",
                fit(&paint(&t.foreground, &mount), 12),
                bar(used as f64 / total as f64, bar_w, &t.green, &t.yellow, &t.red, &t.bright_black),
                paint(&muted, &format!("{} / {}", human_bytes(used), human_bytes(total)))
            ));
            if lines.len() as u16 >= rows.saturating_sub(2) {
                break;
            }
        }
        queue!(out, terminal::Clear(terminal::ClearType::All))?;
        for (i, l) in lines.iter().enumerate() {
            queue!(out, cursor::MoveTo(2, 1 + i as u16))?;
            write!(out, "{l}")?;
        }
        out.flush()?;
        if event::poll(Duration::from_millis(1000))? {
            if let Event::Key(k) = event::read()? {
                if k.kind == KeyEventKind::Press
                    && (matches!(k.code, KeyCode::Char('q') | KeyCode::Esc)
                        || (k.code == KeyCode::Char('c') && k.modifiers.contains(KeyModifiers::CONTROL)))
                {
                    break;
                }
            }
        }
    }
    Ok(())
}
