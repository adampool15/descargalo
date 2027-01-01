//! Transcribe el audio en este equipo con Whisper, que ya viene dentro de FFmpeg.
//! Nada sale a internet salvo la descarga del modelo, que la persona pide una sola vez.
use crate::job::Job;
use crate::manager::{config_path, Manager};
use crate::ytdlp::{find_tool, hidden};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

pub struct Model {
    pub file: &'static str,
    pub sha256: &'static str,
    pub megabytes: u32,
}

/// Modelos de https://huggingface.co/ggerganov/whisper.cpp, fijados a una revisión y comprobados.
pub const MODELS: [Model; 2] = [
    Model { file: "ggml-base.bin", sha256: "60ed5bc3dd14eea856493d334349b405782ddcaf0028d4b5df4088345fba2efe", megabytes: 148 },
    Model { file: "ggml-small.bin", sha256: "1be3a9b2063867b937e64e2ec7483364a79917e157fa98c5d94b5c1fffea987b", megabytes: 488 },
];
const SOURCE: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/80da2d8bfee42b0e836fc3a9890373e5defc00a6/";

pub fn folder() -> PathBuf {
    config_path().with_file_name("modelos")
}

/// El mejor modelo que ya esté descargado.
pub fn installed() -> Option<&'static Model> {
    MODELS.iter().rev().find(|m| folder().join(m.file).is_file())
}

/// ¿Este FFmpeg trae el filtro de Whisper? Se pregunta una vez.
pub fn supported() -> bool {
    static FILTER: OnceLock<bool> = OnceLock::new();
    *FILTER.get_or_init(|| {
        let Some(ffmpeg) = find_tool("ffmpeg") else { return false };
        let mut cmd = Command::new(ffmpeg);
        cmd.args(["-hide_banner", "-filters"]);
        hidden(&mut cmd).output().is_ok_and(|o| lists_whisper(&String::from_utf8_lossy(&o.stdout)))
    })
}

fn lists_whisper(filters: &str) -> bool {
    filters.lines().any(|l| l.split_whitespace().nth(1) == Some("whisper"))
}

pub fn ready() -> bool {
    installed().is_some() && supported()
}

/// Descarga un modelo mostrando el avance en el mismo mensaje que los componentes.
pub fn install(manager: Arc<Manager>, model: &'static Model) {
    {
        let mut i = manager.installer.lock().unwrap();
        if i.running {
            return;
        }
        i.running = true;
        i.message.clear();
    }
    std::thread::spawn(move || {
        let result = fetch(&manager, model);
        let mut i = manager.installer.lock().unwrap();
        i.running = false;
        i.message = match result {
            Ok(()) => crate::i18n::t("Listo: ya puedes transcribir").into(),
            Err(e) => e,
        };
    });
}

fn fetch(manager: &Manager, model: &Model) -> Result<(), String> {
    use sha2::{Digest, Sha256};
    let fail = |e: &dyn std::fmt::Display| format!("No pude descargar el modelo: {e}");
    let dir = folder();
    std::fs::create_dir_all(&dir).map_err(|e| fail(&e))?;
    let partial = dir.join(format!("{}.part", model.file));
    let mut body = crate::http::get_public(&format!("{SOURCE}{}", model.file)).map_err(|e| fail(&e))?;
    let mut file = std::fs::File::create(&partial).map_err(|e| fail(&e))?;
    let (mut hash, mut got, mut buf) = (Sha256::new(), 0u64, vec![0u8; 1 << 16]);
    loop {
        let n = body.read(&mut buf).map_err(|e| fail(&e))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| fail(&e))?;
        hash.update(&buf[..n]);
        got += n as u64;
        manager.installer.lock().unwrap().message = format!("Descargando el modelo: {} de {} MB", got >> 20, model.megabytes);
    }
    drop(file);
    let digest: String = hash.finalize().iter().map(|b| format!("{b:02x}")).collect();
    if digest != model.sha256 {
        let _ = std::fs::remove_file(&partial);
        return Err("El modelo descargado no coincide con su huella; no se instaló".into());
    }
    std::fs::rename(&partial, dir.join(model.file)).map_err(|e| fail(&e))
}

/// Deja junto al video "Nombre.srt" y "Nombre.txt". Devuelve el texto, o None si se canceló.
pub fn transcribe(job: &Job, generation: u64, input: &Path) -> Result<Option<PathBuf>, String> {
    if !supported() {
        return Err("Tu FFmpeg no trae Whisper: actualízalo a la versión 8 o posterior".into());
    }
    let model = installed().ok_or("Falta el modelo de voz: descárgalo en Ajustes, sección Descargas")?;
    let ffmpeg = find_tool("ffmpeg").ok_or("Falta FFmpeg")?;
    // Solo cuando la transcripción es el trabajo entero hay barra de avance (en milisegundos).
    let progress = job.req.kind == "convert";
    if progress {
        job.total.store(crate::convert::duration(&ffmpeg, input) * 1000, Ordering::SeqCst);
    }
    let (Some(dir), Some(stem)) = (input.parent(), input.file_stem().map(|s| s.to_string_lossy().into_owned())) else { return Err("Ruta no válida".into()) };
    // FFmpeg corre dentro de la carpeta del modelo: así el filtro solo recibe nombres simples,
    // sin rutas de Windows que habría que escapar.
    let srt = format!("t-{}-{}.srt", std::process::id(), job.id);
    let mut source = std::ffi::OsString::from("file:");
    source.push(input);
    let mut cmd = Command::new(ffmpeg);
    cmd.current_dir(folder())
        .args(["-hide_banner", "-nostdin", "-y", "-loglevel", "error", "-protocol_whitelist", "file,pipe", "-i"])
        .arg(source)
        .args(["-vn", "-af", &format!("whisper=model={}:language=auto:queue=20:destination={srt}:format=srt", model.file)])
        .args(["-progress", "pipe:1", "-nostats", "-f", "null", "-"]);
    let mut child = hidden(&mut cmd).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
    let out = child.stdout.take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel::<u64>();
    std::thread::spawn(move || {
        for line in BufReader::new(out).lines().map_while(Result::ok) {
            if let Some(us) = line.strip_prefix("out_time_us=").and_then(|v| v.parse::<u64>().ok()) {
                let _ = tx.send(us / 1000);
            }
        }
    });
    let produced = folder().join(&srt);
    let status = loop {
        if !job.alive(generation) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_file(&produced);
            return Ok(None);
        }
        if let Some(t) = rx.try_iter().last().filter(|_| progress) {
            job.done.store(t, Ordering::SeqCst);
        }
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(s) => break s,
            None => std::thread::sleep(Duration::from_millis(200)),
        }
    };
    let text = std::fs::read_to_string(&produced).unwrap_or_default();
    let _ = std::fs::remove_file(&produced);
    if !status.success() || text.trim().is_empty() {
        return Err("Whisper no encontró voz que transcribir o no pudo leer el audio".into());
    }
    let save = |name: String, content: &str| -> Result<PathBuf, String> {
        let path = crate::util::reserve(dir, &name).map_err(|e| e.to_string())?;
        std::fs::write(&path, content).map_err(|e| format!("No pude guardar la transcripción: {e}"))?;
        Ok(path)
    };
    save(format!("{stem}.srt"), &text)?;
    save(format!("{stem}.txt"), &crate::transcript::from_srt(&text)).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reconoce_el_filtro_y_los_modelos_van_fijados() {
        assert!(lists_whisper(" .. volume            A->A       Change volume.\n .. whisper           A->A       Transcribe audio using whisper.cpp.\n"));
        assert!(!lists_whisper(" .. anullsink         A->N       whisper quietly\n"));
        assert!(MODELS.iter().all(|m| crate::batch::is_sha256(m.sha256)));
    }
}
