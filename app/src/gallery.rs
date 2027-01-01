//! Baja las galerías de imágenes de un sitio con gallery-dl, un programa aparte que se instala solo si se pide.
use crate::job::Job;
use crate::ytdlp::{find_tool, hidden};
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;
use std::time::Duration;

/// Tope por descarga: evita llenar el disco con un perfil enorme.
const MAX_FILES: u32 = 1000;

fn args(dir: &Path, cookies: Option<&Path>, proxy: &str, user_agent: &str, url: &str) -> Vec<std::ffi::OsString> {
    // Sin la configuración del usuario: podría ejecutar programas después de cada archivo.
    let mut out: Vec<std::ffi::OsString> = ["--config-ignore", "--no-input", "--range"].map(Into::into).into();
    out.push(format!("1-{MAX_FILES}").into());
    out.push("--directory".into());
    out.push(dir.into());
    if let Some(file) = cookies {
        out.push("--cookies".into());
        out.push(file.into());
    }
    for (flag, value) in [("--proxy", proxy), ("--user-agent", user_agent)] {
        if !value.is_empty() {
            out.push(flag.into());
            out.push(value.into());
        }
    }
    out.push("--".into());
    out.push(url.into());
    out
}

/// gallery-dl escribe la ruta de cada archivo; con "# " delante si ya lo tenía.
fn saved_file(line: &str) -> Option<PathBuf> {
    let path = PathBuf::from(line.strip_prefix("# ").unwrap_or(line).trim());
    path.is_file().then_some(path)
}

pub fn download(job: &Job, dir: &Path, generation: u64) -> Result<bool, String> {
    let tool = find_tool("gallery-dl").ok_or("Falta gallery-dl: instálalo en Ajustes, sección Descargas")?;
    let host = url::Url::parse(&job.req.url).ok().and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_string())).ok_or("Dirección no válida")?;
    let base = dir.join(crate::util::clean_title(&host).replace([':', '/', '\\'], "_"));
    std::fs::create_dir_all(&base).map_err(|e| format!("No pude crear la carpeta: {e}"))?;
    let cookies = crate::ytdlp::cookie_file(&job.req, &format!("g{}", job.id))?;
    let proxy = crate::http::PROXY.read().unwrap().clone();
    let mut cmd = Command::new(tool);
    cmd.args(args(&base, cookies.as_ref().map(|f| f.0.as_path()), &proxy, &job.req.user_agent, &job.req.url));
    let mut child = hidden(&mut cmd).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| format!("No pude iniciar gallery-dl: {e}"))?;
    let (stdout, stderr) = (child.stdout.take().unwrap(), child.stderr.take().unwrap());
    job.done.store(0, Ordering::SeqCst);
    job.total.store(0, Ordering::SeqCst);
    let mut count = 0u32;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).split(b'\n').map_while(Result::ok) {
            let _ = tx.send(String::from_utf8_lossy(&line).trim_end().to_string());
        }
    });
    let errors = std::thread::spawn(move || {
        BufReader::new(stderr).split(b'\n').map_while(Result::ok).map(|l| String::from_utf8_lossy(&l).trim_end().to_string()).filter(|l| l.contains("[error]")).last().unwrap_or_default()
    });
    let mut status = None;
    loop {
        if !job.alive(generation) {
            crate::ytdlp::kill_tree(child.id());
            let _ = child.kill();
            let _ = child.wait();
            return Ok(false);
        }
        while let Ok(line) = rx.try_recv() {
            if let Some(file) = saved_file(&line) {
                count += 1;
                job.done.fetch_add(file.metadata().map(|m| m.len()).unwrap_or(0), Ordering::SeqCst);
                let mut i = job.info.lock().unwrap();
                i.name = format!("{host} · {count} archivos");
                i.path = Some(base.clone());
            }
        }
        if status.is_some() {
            break;
        }
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(s) => {
                status = Some(s);
                std::thread::sleep(Duration::from_millis(100));
            }
            None => std::thread::sleep(Duration::from_millis(150)),
        }
    }
    let last = errors.join().unwrap_or_default();
    if count == 0 {
        let _ = std::fs::remove_dir(&base);
        return Err(if last.is_empty() { "No encontré imágenes que gallery-dl sepa bajar en esa dirección".into() } else { last });
    }
    job.total.store(job.done.load(Ordering::SeqCst), Ordering::SeqCst);
    if !status.is_some_and(|s| s.success()) {
        job.info.lock().unwrap().message = "Algunos archivos no se pudieron bajar".into();
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ignora_la_configuracion_y_la_direccion_no_se_vuelve_opcion() {
        let a = args(Path::new("/tmp/x"), None, "", "", "--exec=calc");
        let a: Vec<_> = a.iter().map(|s| s.to_string_lossy().into_owned()).collect();
        assert_eq!(a[0], "--config-ignore");
        assert_eq!(a[a.len() - 2..], ["--", "--exec=calc"]);
        assert!(!a.contains(&"--cookies".to_string()));
    }
}
