//! `aeproc` : gestionnaire de processus (façon htop, en plus simple).
//!
//! On tape pour filtrer (nom ou ligne de commande), ↑↓ pour choisir,
//! Tab pour changer le tri (processeur, mémoire, nom, pid), Suppr ou
//! Ctrl+K pour arrêter le processus choisi (confirmation o/n), Échap pour
//! effacer le filtre puis quitter.
//!
//! `aeproc --list [N]` affiche les N processus les plus gourmands, sans interface.

use aether_cli::fuzzy;
use aether_cli::tui::{bold, fg, highlight, Palette, Screen};
use aether_cli::{fit, visible_width};
use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use std::io::Write;
use std::process::ExitCode;
use std::time::{Duration, Instant};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

#[derive(Clone)]
struct Row {
    pid: Pid,
    name: String,
    cmd: String,
    /// Pourcentage de toute la machine (0 à 100).
    cpu: f32,
    mem: u64,
}

#[derive(Clone, Copy, PartialEq)]
enum Sort {
    Cpu,
    Mem,
    Name,
    Pid,
}

impl Sort {
    fn next(self) -> Self {
        match self {
            Sort::Cpu => Sort::Mem,
            Sort::Mem => Sort::Name,
            Sort::Name => Sort::Pid,
            Sort::Pid => Sort::Cpu,
        }
    }
    fn label(self) -> &'static str {
        match self {
            Sort::Cpu => "processeur",
            Sort::Mem => "mémoire",
            Sort::Name => "nom",
            Sort::Pid => "pid",
        }
    }
}

fn refresh(sys: &mut System) {
    sys.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_memory().with_cpu().with_cmd(UpdateKind::OnlyIfNotSet),
    );
}

fn rows(sys: &System) -> Vec<Row> {
    let cores = sys.cpus().len().max(1) as f32;
    let me = sysinfo::get_current_pid().ok();
    sys.processes()
        .values()
        .filter(|p| Some(p.pid()) != me)
        .map(|p| Row {
            pid: p.pid(),
            name: p.name().to_string_lossy().into_owned(),
            cmd: p.cmd().iter().map(|s| s.to_string_lossy()).collect::<Vec<_>>().join(" "),
            cpu: p.cpu_usage() / cores,
            mem: p.memory(),
        })
        .collect()
}

fn sort_rows(list: &mut [Row], sort: Sort) {
    match sort {
        Sort::Cpu => list.sort_by(|a, b| b.cpu.total_cmp(&a.cpu).then(b.mem.cmp(&a.mem))),
        Sort::Mem => list.sort_by(|a, b| b.mem.cmp(&a.mem)),
        Sort::Name => list.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase())),
        Sort::Pid => list.sort_by_key(|r| r.pid.as_u32()),
    }
}

fn human(bytes: u64) -> String {
    let mb = bytes as f64 / 1_048_576.0;
    if mb >= 1024.0 {
        format!("{:.1} Go", mb / 1024.0)
    } else {
        format!("{mb:.0} Mo")
    }
}

fn filtered(all: &[Row], query: &str) -> Vec<Row> {
    if query.is_empty() {
        return all.to_vec();
    }
    let texts: Vec<String> = all.iter().map(|r| format!("{} {} {}", r.name, r.pid, r.cmd)).collect();
    let mut idx = fuzzy::filter(query, &texts);
    idx.sort();
    idx.into_iter().map(|i| all[i].clone()).collect()
}

fn run() -> std::io::Result<()> {
    let pal = Palette::current();
    let mut sys = System::new();
    refresh(&mut sys);
    std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
    refresh(&mut sys);
    sys.refresh_cpu_list(sysinfo::CpuRefreshKind::nothing());
    let mut all = rows(&sys);
    let mut sort = Sort::Cpu;
    let mut query = String::new();
    let mut sel = 0usize;
    let mut top = 0usize;
    let mut confirm: Option<Row> = None;
    let mut message = String::new();
    let mut last = Instant::now();
    let mut screen = Screen::enter()?;
    screen.clear()?;
    loop {
        if last.elapsed() >= Duration::from_millis(1500) {
            refresh(&mut sys);
            all = rows(&sys);
            last = Instant::now();
        }
        let mut list = filtered(&all, &query);
        sort_rows(&mut list, sort);
        let (cols, rws) = aether_cli::tui::size();
        let list_h = rws.saturating_sub(5).max(1);
        sel = sel.min(list.len().saturating_sub(1));
        if sel < top {
            top = sel;
        } else if sel >= top + list_h {
            top = sel + 1 - list_h;
        }
        let total_cpu: f32 = all.iter().map(|r| r.cpu).sum();
        screen.begin()?;
        let filter = if query.is_empty() { fg(&pal.muted, "tapez pour filtrer") } else { query.clone() };
        screen.line(0, 0, &format!("{} {}  {}", bold(&pal.accent, "aeproc"), fg(&pal.muted, "❯"), filter))?;
        let info = format!("  {} processus · processeur {:.0} % · tri : {}", list.len(), total_cpu.min(100.0), sort.label());
        screen.line(0, 1, &fg(&pal.muted, &fit(&info, cols.saturating_sub(1))))?;
        let head = format!("  {:>7}  {:>6}  {:>9}  {:<22} {}", "PID", "CPU %", "MÉMOIRE", "NOM", "COMMANDE");
        screen.line(0, 2, &bold(&pal.text, &fit(&head, cols.saturating_sub(1))))?;
        for row in 0..list_h {
            let y = (row + 3) as u16;
            let Some(r) = list.get(top + row) else {
                screen.line(0, y, "")?;
                continue;
            };
            let cpu_col = if r.cpu >= 50.0 { &pal.bad } else if r.cpu >= 10.0 { &pal.warn } else { &pal.text };
            let line = format!(
                "{:>7}  {}  {:>9}  {:<22} {}",
                r.pid.as_u32(),
                fg(cpu_col, &format!("{:>6.1}", r.cpu)),
                human(r.mem),
                fit(&r.name, 22),
                fg(&pal.muted, &r.cmd)
            );
            if top + row == sel {
                screen.line(0, y, &highlight(&pal.selection, &format!("{}{}", bold(&pal.accent, "▌ "), fit(&line, cols.saturating_sub(4))), cols.saturating_sub(1)))?;
            } else {
                screen.line(0, y, &format!("  {}", fit(&line, cols.saturating_sub(3))))?;
            }
        }
        let foot = match &confirm {
            Some(r) => bold(&pal.bad, &format!("Arrêter {} (pid {}) ? o / n", r.name, r.pid.as_u32())),
            None if !message.is_empty() => fg(&pal.warn, &message),
            None => fg(&pal.muted, "↑↓ choisir · Tab tri · Suppr / Ctrl+K arrêter · Échap quitter"),
        };
        screen.line(0, (rws - 1) as u16, &fit(&foot, cols.saturating_sub(1)))?;
        let cx = 10 + visible_width(&query);
        screen.show_cursor_at(cx.min(cols.saturating_sub(1)) as u16, 0)?;
        screen.end()?;

        if !event::poll(Duration::from_millis(500))? {
            continue;
        }
        let Event::Key(KeyEvent { code, modifiers, kind, .. }) = event::read()? else { continue };
        if kind == KeyEventKind::Release {
            continue;
        }
        let ctrl = modifiers.contains(KeyModifiers::CONTROL);
        if let Some(r) = confirm.take() {
            if matches!(code, KeyCode::Char('o' | 'O' | 'y' | 'Y')) {
                let killed = sys.process(r.pid).map(|p| p.kill_with(sysinfo::Signal::Term).unwrap_or_else(|| p.kill())).unwrap_or(false);
                message = if killed { format!("{} (pid {}) arrêté.", r.name, r.pid.as_u32()) } else { format!("Impossible d'arrêter {} (droits insuffisants ?).", r.name) };
                refresh(&mut sys);
                all = rows(&sys);
            } else {
                message = "Annulé.".into();
            }
            continue;
        }
        message.clear();
        match code {
            KeyCode::Esc if !query.is_empty() => query.clear(),
            KeyCode::Esc => return Ok(()),
            KeyCode::Char('c' | 'q') if ctrl => return Ok(()),
            KeyCode::Tab => sort = sort.next(),
            KeyCode::Up => sel = sel.saturating_sub(1),
            KeyCode::Down => sel += 1,
            KeyCode::PageUp => sel = sel.saturating_sub(list_h),
            KeyCode::PageDown => sel += list_h,
            KeyCode::Home => sel = 0,
            KeyCode::End => sel = list.len().saturating_sub(1),
            KeyCode::Delete => confirm = list.get(sel).cloned(),
            KeyCode::Char('k') if ctrl => confirm = list.get(sel).cloned(),
            KeyCode::Backspace => {
                query.pop();
                sel = 0;
            }
            KeyCode::Char('u') if ctrl => query.clear(),
            KeyCode::Char(c) if !ctrl => {
                query.push(c);
                sel = 0;
                top = 0;
            }
            _ => {}
        }
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) == Some("--list") {
        let n: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(15);
        let mut sys = System::new();
        refresh(&mut sys);
        std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
        refresh(&mut sys);
        sys.refresh_cpu_list(sysinfo::CpuRefreshKind::nothing());
        let mut list = rows(&sys);
        sort_rows(&mut list, Sort::Cpu);
        let mut out = std::io::stdout().lock();
        let _ = writeln!(out, "{:>7}  {:>6}  {:>9}  NOM", "PID", "CPU %", "MÉMOIRE");
        for r in list.iter().take(n) {
            let _ = writeln!(out, "{:>7}  {:>6.1}  {:>9}  {}", r.pid.as_u32(), r.cpu, human(r.mem), r.name);
        }
        return ExitCode::SUCCESS;
    }
    if !args.is_empty() {
        eprintln!("usage : aeproc [--list [N]]");
        return ExitCode::from(2);
    }
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("aeproc : {e}");
            ExitCode::from(1)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(pid: u32, name: &str, cpu: f32, mem: u64) -> Row {
        Row { pid: Pid::from_u32(pid), name: name.into(), cmd: format!("/usr/bin/{name} --x"), cpu, mem }
    }

    #[test]
    fn sorting_and_filtering() {
        let mut list = vec![r(3, "zsh", 1.0, 10), r(1, "cargo", 50.0, 5), r(2, "Code", 2.0, 900)];
        sort_rows(&mut list, Sort::Cpu);
        assert_eq!(list[0].name, "cargo");
        sort_rows(&mut list, Sort::Mem);
        assert_eq!(list[0].name, "Code");
        sort_rows(&mut list, Sort::Name);
        assert_eq!(list.iter().map(|r| r.name.as_str()).collect::<Vec<_>>(), vec!["cargo", "Code", "zsh"]);
        assert_eq!(filtered(&list, "carg").len(), 1);
        assert_eq!(human(3 * 1_048_576), "3 Mo");
        assert_eq!(human(2_147_483_648), "2.0 Go");
    }
}
