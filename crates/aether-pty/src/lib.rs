//! # aether-pty
//!
//! Gestion des processus enfants attachés à un pseudo-terminal.
//!
//! Sous Windows, `portable-pty` (projet WezTerm, licence MIT) utilise
//! **ConPTY** (`CreatePseudoConsole`, Windows 10 1809+). Ailleurs, il utilise
//! `openpty`, ce qui permet de tester ce crate sous Linux.
//!
//! Cycle de vie d'une session :
//! 1. `SessionManager::spawn` crée la PTY, lance le processus, démarre un
//!    thread de lecture (sortie → `on_output`) et un thread d'attente.
//! 2. Quand le processus se termine, le thread d'attente retire la session
//!    du gestionnaire (ce qui ferme la pseudo-console ; sous ConPTY c'est
//!    indispensable pour que le thread de lecture reçoive la fin de flux),
//!    attend que toute la sortie ait été transmise, puis appelle `on_exit`.
//! 3. `kill` termine le processus ; l'étape 2 s'occupe du reste.

use portable_pty::{native_pty_system, ChildKiller, CommandBuilder, MasterPty, PtySize};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

pub type SessionId = u64;

#[derive(Debug, thiserror::Error)]
pub enum PtyError {
    #[error("impossible de créer le pseudo-terminal : {0}")]
    Open(String),
    #[error("impossible de lancer « {program} » : {reason}")]
    Spawn { program: String, reason: String },
    #[error("session {0} introuvable (déjà terminée ?)")]
    NotFound(SessionId),
    #[error("E/S sur la session : {0}")]
    Io(String),
}

/// Ce qu'il faut lancer.
#[derive(Debug, Clone, Default)]
pub struct SpawnSpec {
    pub program: String,
    pub args: Vec<String>,
    pub cwd: Option<PathBuf>,
    pub env: Vec<(String, String)>,
    pub cols: u16,
    pub rows: u16,
}

/// Code de sortie du processus (`None` s'il n'a pas pu être lu).
pub type ExitCode = Option<u32>;

pub type OutputFn = Box<dyn FnMut(&[u8]) + Send + 'static>;
pub type ExitFn = Box<dyn FnOnce(SessionId, ExitCode) + Send + 'static>;

struct Session {
    master: Box<dyn MasterPty + Send>,
    writer: Box<dyn Write + Send>,
    killer: Box<dyn ChildKiller + Send + Sync>,
    pid: Option<u32>,
}

/// Registre des sessions actives, partageable entre threads.
#[derive(Clone, Default)]
pub struct SessionManager {
    sessions: Arc<Mutex<HashMap<SessionId, Session>>>,
    next_id: Arc<AtomicU64>,
}

fn clamp_size(cols: u16, rows: u16) -> PtySize {
    PtySize { cols: cols.clamp(2, 1000), rows: rows.clamp(1, 500), pixel_width: 0, pixel_height: 0 }
}

impl SessionManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn spawn(
        &self,
        spec: SpawnSpec,
        mut on_output: OutputFn,
        on_exit: ExitFn,
    ) -> Result<(SessionId, Option<u32>), PtyError> {
        let pty = native_pty_system();
        let pair = pty.openpty(clamp_size(spec.cols, spec.rows)).map_err(|e| PtyError::Open(e.to_string()))?;

        let mut cmd = CommandBuilder::new(&spec.program);
        cmd.args(&spec.args);
        if let Some(cwd) = &spec.cwd {
            cmd.cwd(cwd);
        }
        // Annonce le terminal aux programmes (couleurs 24 bits, etc.).
        cmd.env("TERM", "xterm-256color");
        cmd.env("COLORTERM", "truecolor");
        cmd.env("TERM_PROGRAM", "Aether");
        cmd.env("TERM_PROGRAM_VERSION", env!("CARGO_PKG_VERSION"));
        // Une application macOS ouverte depuis le Finder n'hérite d'aucune
        // locale : sans cela, le shell afficherait mal les accents.
        if cfg!(target_os = "macos") && ["LC_ALL", "LC_CTYPE", "LANG"].iter().all(|v| std::env::var_os(v).is_none()) {
            cmd.env("LC_CTYPE", "UTF-8");
        }
        // Transmet ces variables aux distributions WSL (sans écraser WSLENV).
        if cfg!(windows) {
            let existing = std::env::var("WSLENV").unwrap_or_default();
            let mut parts: Vec<&str> = existing.split(':').filter(|s| !s.is_empty()).collect();
            for v in ["TERM_PROGRAM", "TERM_PROGRAM_VERSION", "COLORTERM"] {
                if !parts.iter().any(|p| p.split('/').next() == Some(v)) {
                    parts.push(v);
                }
            }
            cmd.env("WSLENV", parts.join(":"));
        }
        for (k, v) in &spec.env {
            cmd.env(k, v);
        }

        let mut child = pair
            .slave
            .spawn_command(cmd)
            .map_err(|e| PtyError::Spawn { program: spec.program.clone(), reason: e.to_string() })?;
        // Le côté esclave n'est plus utile au parent ; le garder ouvert
        // empêcherait la détection de fin de flux sous Unix.
        drop(pair.slave);

        let pid = child.process_id();
        let killer = child.clone_killer();
        let mut reader = pair.master.try_clone_reader().map_err(|e| PtyError::Io(e.to_string()))?;
        let writer = pair.master.take_writer().map_err(|e| PtyError::Io(e.to_string()))?;

        let id = self.next_id.fetch_add(1, Ordering::Relaxed) + 1;
        self.sessions
            .lock()
            .expect("verrou des sessions empoisonné")
            .insert(id, Session { master: pair.master, writer, killer, pid });

        // Thread de lecture : transmet la sortie brute (l'interface décode
        // l'UTF-8 en gérant les caractères coupés entre deux blocs).
        let (done_tx, done_rx) = mpsc::channel::<()>();
        thread::Builder::new()
            .name(format!("aether-pty-read-{id}"))
            .spawn(move || {
                let mut buf = vec![0u8; 64 * 1024];
                loop {
                    match reader.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => on_output(&buf[..n]),
                        Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                        Err(_) => break, // EIO sous Linux / tube cassé sous ConPTY = fin
                    }
                }
                let _ = done_tx.send(());
            })
            .map_err(|e| PtyError::Io(e.to_string()))?;

        // Thread d'attente : fin du processus → nettoyage → notification.
        let sessions = Arc::clone(&self.sessions);
        thread::Builder::new()
            .name(format!("aether-pty-wait-{id}"))
            .spawn(move || {
                let code = child.wait().ok().map(|s| s.exit_code());
                // Fermer la PTY libère le lecteur (ConPTY ne signale pas la fin
                // tant que la pseudo-console est ouverte).
                let session = sessions.lock().ok().and_then(|mut s| s.remove(&id));
                drop(session);
                if done_rx.recv_timeout(Duration::from_secs(3)).is_err() {
                    log::warn!("session {id} : le lecteur ne s'est pas arrêté à temps");
                }
                on_exit(id, code);
            })
            .map_err(|e| PtyError::Io(e.to_string()))?;

        Ok((id, pid))
    }

    fn with<R>(&self, id: SessionId, f: impl FnOnce(&mut Session) -> Result<R, PtyError>) -> Result<R, PtyError> {
        let mut map = self.sessions.lock().expect("verrou des sessions empoisonné");
        let s = map.get_mut(&id).ok_or(PtyError::NotFound(id))?;
        f(s)
    }

    pub fn write(&self, id: SessionId, data: &[u8]) -> Result<(), PtyError> {
        self.with(id, |s| {
            s.writer.write_all(data).and_then(|_| s.writer.flush()).map_err(|e| PtyError::Io(e.to_string()))
        })
    }

    pub fn resize(&self, id: SessionId, cols: u16, rows: u16) -> Result<(), PtyError> {
        self.with(id, |s| s.master.resize(clamp_size(cols, rows)).map_err(|e| PtyError::Io(e.to_string())))
    }

    pub fn kill(&self, id: SessionId) -> Result<(), PtyError> {
        self.with(id, |s| s.killer.kill().map_err(|e| PtyError::Io(e.to_string())))
    }

    pub fn pid(&self, id: SessionId) -> Option<u32> {
        self.sessions.lock().ok()?.get(&id)?.pid
    }

    pub fn is_alive(&self, id: SessionId) -> bool {
        self.sessions.lock().map(|s| s.contains_key(&id)).unwrap_or(false)
    }

    pub fn count(&self) -> usize {
        self.sessions.lock().map(|s| s.len()).unwrap_or(0)
    }

    /// Termine tous les processus (fermeture de l'application).
    pub fn kill_all(&self) {
        if let Ok(mut map) = self.sessions.lock() {
            for s in map.values_mut() {
                let _ = s.killer.kill();
            }
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::time::Instant;

    struct Capture {
        out: Arc<Mutex<Vec<u8>>>,
        exit: mpsc::Receiver<ExitCode>,
    }

    fn run(mgr: &SessionManager, program: &str, args: &[&str]) -> (SessionId, Capture) {
        let out = Arc::new(Mutex::new(Vec::new()));
        let o = Arc::clone(&out);
        let (tx, rx) = mpsc::channel();
        let (id, _) = mgr
            .spawn(
                SpawnSpec {
                    program: program.into(),
                    args: args.iter().map(|s| s.to_string()).collect(),
                    cols: 80,
                    rows: 24,
                    ..Default::default()
                },
                Box::new(move |b| o.lock().unwrap().extend_from_slice(b)),
                Box::new(move |_, c| {
                    let _ = tx.send(c);
                }),
            )
            .unwrap();
        (id, Capture { out, exit: rx })
    }

    fn text(c: &Capture) -> String {
        String::from_utf8_lossy(&c.out.lock().unwrap()).into_owned()
    }

    fn wait_for(c: &Capture, needle: &str) -> bool {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(5) {
            if text(c).contains(needle) {
                return true;
            }
            thread::sleep(Duration::from_millis(20));
        }
        false
    }

    #[test]
    fn captures_output_and_exit_code() {
        let mgr = SessionManager::new();
        let (id, c) = run(&mgr, "sh", &["-c", "printf 'bonjour é→✓'; exit 3"]);
        let code = c.exit.recv_timeout(Duration::from_secs(5)).unwrap();
        assert_eq!(code, Some(3));
        assert!(text(&c).contains("bonjour é→✓"), "{:?}", text(&c));
        assert!(!mgr.is_alive(id));
        assert_eq!(mgr.count(), 0);
    }

    #[test]
    fn exposes_terminal_env() {
        let mgr = SessionManager::new();
        let (_, c) = run(&mgr, "sh", &["-c", "echo \"$TERM/$COLORTERM/$TERM_PROGRAM\""]);
        c.exit.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(text(&c).contains("xterm-256color/truecolor/Aether"));
    }

    #[test]
    fn input_is_forwarded() {
        let mgr = SessionManager::new();
        let (id, c) = run(&mgr, "sh", &["-c", "read l; echo \"reçu:$l\""]);
        mgr.write(id, b"ping\r").unwrap();
        assert!(wait_for(&c, "reçu:ping"), "{:?}", text(&c));
        assert_eq!(c.exit.recv_timeout(Duration::from_secs(5)).unwrap(), Some(0));
    }

    #[test]
    fn resize_is_seen_by_child() {
        let mgr = SessionManager::new();
        let (id, c) = run(&mgr, "sh", &["-c", "read _; stty size"]);
        mgr.resize(id, 132, 43).unwrap();
        mgr.write(id, b"\r").unwrap();
        assert!(wait_for(&c, "43 132"), "{:?}", text(&c));
    }

    #[test]
    fn kill_terminates_and_cleans_up() {
        let mgr = SessionManager::new();
        let (id, c) = run(&mgr, "sh", &["-c", "sleep 30"]);
        assert!(mgr.is_alive(id));
        assert!(mgr.pid(id).is_some());
        mgr.kill(id).unwrap();
        c.exit.recv_timeout(Duration::from_secs(5)).expect("le processus aurait dû se terminer");
        assert!(!mgr.is_alive(id));
        assert!(matches!(mgr.write(id, b"x"), Err(PtyError::NotFound(_))));
    }

    #[test]
    fn spawn_error_is_reported() {
        let mgr = SessionManager::new();
        let r = mgr.spawn(
            SpawnSpec { program: "/nexiste/pas".into(), cols: 80, rows: 24, ..Default::default() },
            Box::new(|_| {}),
            Box::new(|_, _| {}),
        );
        assert!(matches!(r, Err(PtyError::Spawn { .. })));
        assert_eq!(mgr.count(), 0);
    }
}
