//! Mantiene yt-dlp al día: los sitios cambian y las versiones viejas dejan de funcionar.
use crate::job::RUNNING;
use crate::manager::Manager;
use crate::ytdlp::{find_tool, hidden};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Default)]
pub struct Updater {
    pub running: bool,
    pub message: String,
}

fn succeeds(cmd: &mut Command) -> bool {
    hidden(cmd).stdin(Stdio::null()).output().is_ok_and(|o| o.status.success())
}

fn version() -> String {
    find_tool("yt-dlp")
        .and_then(|p| hidden(Command::new(p).arg("--version")).output().ok())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

/// Actualiza en segundo plano. No lo hace con descargas en curso para no reemplazar el programa en uso.
pub fn start(manager: Arc<Manager>) -> bool {
    let busy = manager.jobs.lock().unwrap().iter().any(|j| j.state() == RUNNING);
    let Some(tool) = find_tool("yt-dlp") else { return false };
    {
        let mut u = manager.updater.lock().unwrap();
        if u.running || busy {
            if busy {
                u.message = "Se actualizará cuando no haya descargas en curso".into();
            }
            return false;
        }
        u.running = true;
        u.message = "Actualizando yt-dlp...".into();
    }
    std::thread::spawn(move || {
        let before = version();
        let ok = succeeds(Command::new(tool).arg("-U"))
            || (cfg!(windows)
                && succeeds(Command::new("winget").args([
                    "upgrade", "--id", "yt-dlp.yt-dlp", "-e", "--source", "winget", "--silent", "--disable-interactivity",
                ])));
        let ok = ok || (cfg!(target_os = "macos") && find_tool("brew").is_some_and(|brew| succeeds(Command::new(brew).args(["upgrade", "yt-dlp"]))));
        let after = version();
        let mut u = manager.updater.lock().unwrap();
        u.running = false;
        u.message = if after != before {
            format!("yt-dlp actualizado a {after}")
        } else if ok {
            format!("yt-dlp {after} al día")
        } else {
            format!("yt-dlp {after}: no pude comprobar actualizaciones")
        };
    });
    true
}

/// Una comprobación al abrir y otra cada 24 horas.
pub fn daily(manager: Arc<Manager>) {
    std::thread::spawn(move || {
        let mut last: Option<Instant> = None;
        loop {
            let due = last.is_none_or(|t| t.elapsed() > Duration::from_secs(24 * 3600));
            if due && manager.config.lock().unwrap().auto_update && start(manager.clone()) {
                last = Some(Instant::now());
            }
            std::thread::sleep(Duration::from_secs(60));
        }
    });
}
