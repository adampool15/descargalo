//! Instala yt-dlp, FFmpeg y Deno desde la propia ventana, sin consolas.
use crate::manager::Manager;
use crate::ytdlp::{find_tool, hidden};
use std::process::{Command, Stdio};
use std::sync::Arc;

/// Programa, identificador en winget y fórmula en Homebrew.
const COMPONENTS: [(&str, &str, &str); 3] = [("yt-dlp", "yt-dlp.yt-dlp", "yt-dlp"), ("ffmpeg", "Gyan.FFmpeg", "ffmpeg"), ("deno", "DenoLand.Deno", "deno")];

/// Extras que nadie necesita para empezar: se instalan solo si se piden.
const EXTRAS: [(&str, &str, &str); 1] = [("gallery-dl", "mikf.gallery-dl", "gallery-dl")];

pub fn missing() -> Vec<&'static str> {
    COMPONENTS.iter().map(|c| c.0).filter(|t| find_tool(t).is_none()).collect()
}

#[derive(Default)]
pub struct Installer {
    pub running: bool,
    pub message: String,
}

fn winget_args(id: &str) -> [&str; 10] {
    ["install", "--id", id, "-e", "--source", "winget", "--silent", "--disable-interactivity", "--accept-package-agreements", "--accept-source-agreements"]
}

fn command(name: &str) -> Option<Command> {
    let (_, winget, brew) = COMPONENTS.iter().chain(&EXTRAS).find(|c| c.0 == name)?;
    let mut cmd;
    if cfg!(windows) {
        cmd = Command::new("winget");
        cmd.args(winget_args(winget));
    } else if cfg!(target_os = "macos") {
        cmd = Command::new(find_tool("brew")?);
        cmd.args(["install", brew]);
    } else {
        return None;
    }
    Some(cmd)
}

/// Solo se llama cuando la persona pulsa el botón. Llamarlo dos veces no instala dos veces.
pub fn install(manager: Arc<Manager>) {
    install_these(manager, missing());
}

/// Instala los programas indicados, que deben estar en una de las dos listas.
pub fn install_these(manager: Arc<Manager>, wanted: Vec<&'static str>) {
    {
        let mut i = manager.installer.lock().unwrap();
        if i.running {
            return;
        }
        i.running = true;
        i.message.clear();
    }
    std::thread::spawn(move || {
        let mut failed = Vec::new();
        for (n, name) in wanted.iter().enumerate() {
            manager.installer.lock().unwrap().message = format!("Instalando {name} ({} de {})...", n + 1, wanted.len());
            let ok = command(name).is_some_and(|mut c| hidden(&mut c).stdin(Stdio::null()).output().is_ok_and(|o| o.status.success()));
            if !ok && find_tool(name).is_none() {
                failed.push(*name);
            }
        }
        let mut i = manager.installer.lock().unwrap();
        i.running = false;
        i.message = if failed.is_empty() {
            "Componentes instalados".into()
        } else if cfg!(windows) {
            format!("No pude instalar: {}. Comprueba tu conexión y que \"Instalador de aplicación\" de Microsoft Store esté al día", failed.join(", "))
        } else {
            format!("No pude instalar: {}. Instálalo con Homebrew (brew.sh)", failed.join(", "))
        };
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn winget_se_ejecuta_sin_preguntas_y_solo_para_lo_conocido() {
        assert!(winget_args("x").contains(&"--disable-interactivity"));
        assert!(command("calc").is_none());
    }

    /// El instalador no debe abrir consolas ni el Bloc de notas.
    #[test]
    fn el_instalador_no_abre_scripts_ni_textos() {
        let nsi = include_str!("../../installer/setup.nsi");
        for line in nsi.lines().filter(|l| l.contains("ExecShell") || l.trim_start().starts_with("Exec ")) {
            assert!(!line.contains(".cmd") && !line.contains(".txt") && !line.contains(".bat"), "{line}");
        }
    }
}
