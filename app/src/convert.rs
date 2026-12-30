//! Convierte archivos a otros formatos con FFmpeg, sin tocar el original.
use crate::job::Job;
use crate::ytdlp::{find_tool, hidden};
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Duration;

pub const VIDEO: [&str; 5] = ["mp4", "mkv", "webm", "mov", "gif"];
pub const AUDIO: [&str; 6] = ["mp3", "m4a", "opus", "flac", "wav", "ogg"];
pub const IMAGE: [&str; 3] = ["jpg", "png", "webp"];

/// Formatos a los que tiene sentido convertir este archivo.
pub fn targets(path: &Path) -> Vec<&'static str> {
    let ext = extension(path);
    let pick = |list: &[&'static str]| list.iter().copied().filter(|t| *t != ext).collect::<Vec<_>>();
    match ext.as_str() {
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" | "flv" | "ts" | "gif" => {
            let mut all = pick(&VIDEO);
            if ext != "gif" {
                all.extend(AUDIO);
            }
            all
        }
        "mp3" | "m4a" | "opus" | "flac" | "wav" | "ogg" | "aac" | "wma" => pick(&AUDIO),
        "jpg" | "jpeg" | "png" | "webp" | "bmp" | "avif" => pick(&IMAGE).into_iter().filter(|t| !(ext == "jpeg" && *t == "jpg")).collect(),
        _ => Vec::new(),
    }
}

fn extension(path: &Path) -> String {
    path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase()
}

fn codec_args(format: &str) -> &'static [&'static str] {
    const EVEN: &str = "scale=trunc(iw/2)*2:trunc(ih/2)*2";
    match format {
        "mp4" | "mov" => &["-c:v", "libx264", "-crf", "20", "-pix_fmt", "yuv420p", "-vf", EVEN, "-c:a", "aac", "-b:a", "192k", "-movflags", "+faststart"],
        "mkv" => &["-c:v", "libx264", "-crf", "20", "-pix_fmt", "yuv420p", "-vf", EVEN, "-c:a", "aac", "-b:a", "192k"],
        "webm" => &["-c:v", "libvpx-vp9", "-crf", "32", "-b:v", "0", "-row-mt", "1", "-c:a", "libopus"],
        "gif" => &["-vf", "fps=12,scale='min(640,iw)':-2:flags=lanczos", "-loop", "0"],
        "mp3" => &["-vn", "-c:a", "libmp3lame", "-q:a", "2"],
        "m4a" => &["-vn", "-c:a", "aac", "-b:a", "192k"],
        "opus" => &["-vn", "-c:a", "libopus", "-b:a", "160k"],
        "ogg" => &["-vn", "-c:a", "libvorbis", "-q:a", "5"],
        "flac" => &["-vn", "-c:a", "flac"],
        "wav" => &["-vn", "-c:a", "pcm_s16le"],
        "jpg" => &["-frames:v", "1", "-q:v", "2"],
        _ => &["-frames:v", "1"],
    }
}

/// "00:01:02.50" en milisegundos.
fn clock(text: &str) -> Option<u64> {
    let mut parts = text.trim().split(':');
    let (h, m, s): (u64, u64, f64) = (parts.next()?.parse().ok()?, parts.next()?.parse().ok()?, parts.next()?.parse().ok()?);
    Some((h * 3600 + m * 60) * 1000 + (s * 1000.0) as u64)
}

/// Devuelve Ok(true) si terminó, Ok(false) si se canceló. En estos trabajos el avance son milisegundos.
pub fn run(job: &Job, generation: u64) -> Result<bool, String> {
    let input = std::path::PathBuf::from(&job.req.url);
    let format = job.req.quality.as_str();
    if !targets(&input).contains(&format) {
        return Err("No se puede convertir a ese formato".into());
    }
    if !input.is_file() {
        return Err("El archivo original ya no está".into());
    }
    let ffmpeg = find_tool("ffmpeg").ok_or("Falta FFmpeg")?;
    let dir = input.parent().ok_or("Ruta no válida")?;
    let stem = input.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let partial = dir.join(format!("{stem}.descargalo-{}.{format}", job.id));
    let file_arg = |p: &Path| {
        let mut a = std::ffi::OsString::from("file:");
        a.push(p);
        a
    };
    let mut command = Command::new(ffmpeg);
    // Solo archivos locales: un archivo preparado no puede hacer que FFmpeg use la red.
    command.args(["-hide_banner", "-nostdin", "-y", "-protocol_whitelist", "file,pipe", "-i"]).arg(file_arg(&input));
    command.args(codec_args(format)).args(["-progress", "pipe:1", "-nostats"]).arg(file_arg(&partial));
    let mut child = hidden(&mut command).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
    job.done.store(0, Ordering::SeqCst);
    let total = Arc::new(AtomicU64::new(0));
    let errors = {
        let (stderr, total) = (child.stderr.take().unwrap(), total.clone());
        std::thread::spawn(move || {
            let mut last = String::new();
            for line in BufReader::new(stderr).split(b'\n').map_while(Result::ok) {
                let line = String::from_utf8_lossy(&line).into_owned();
                if let Some(d) = line.trim().strip_prefix("Duration: ").and_then(|d| clock(d.split(',').next()?)) {
                    total.store(d, Ordering::SeqCst);
                }
                last = line;
            }
            last
        })
    };
    let progress = {
        let stdout = child.stdout.take().unwrap();
        let (tx, rx) = std::sync::mpsc::channel::<u64>();
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                if let Some(t) = line.strip_prefix("out_time=").and_then(clock) {
                    let _ = tx.send(t);
                }
            }
        });
        rx
    };
    let status = loop {
        if !job.alive(generation) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_file(&partial);
            return Ok(false);
        }
        if let Some(t) = progress.try_iter().last() {
            let all = total.load(Ordering::SeqCst);
            job.total.store(all, Ordering::SeqCst);
            job.done.store(t.min(all.max(t)), Ordering::SeqCst);
        }
        match child.try_wait().map_err(|e| e.to_string())? {
            Some(s) => break s,
            None => std::thread::sleep(Duration::from_millis(150)),
        }
    };
    let last = errors.join().unwrap_or_default();
    if !status.success() {
        let _ = std::fs::remove_file(&partial);
        return Err(format!("FFmpeg no pudo convertir: {last}"));
    }
    let out = {
        let out = crate::util::reserve(dir, &format!("{stem}.{format}")).map_err(|e| e.to_string())?;
        std::fs::rename(&partial, &out).map_err(|e| e.to_string())?;
        out
    };
    let size = out.metadata().map(|m| m.len()).unwrap_or(0);
    job.total.store(size, Ordering::SeqCst);
    job.done.store(size, Ordering::SeqCst);
    let mut i = job.info.lock().unwrap();
    i.name = out.file_name().unwrap_or_default().to_string_lossy().into_owned();
    i.path = Some(out);
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::job::{Job, Request};

    #[test]
    fn ofrece_solo_formatos_con_sentido() {
        let t = |n: &str| targets(Path::new(n));
        assert!(t("a.mkv").contains(&"mp4") && t("a.mkv").contains(&"mp3") && !t("a.mkv").contains(&"mkv"));
        assert!(t("a.wav").contains(&"flac") && !t("a.wav").contains(&"mp4"));
        assert_eq!(t("a.PNG"), ["jpg", "webp"]);
        // Las listas de reproducción podrían hacer que FFmpeg lea otras cosas.
        assert!(t("a.m3u8").is_empty() && t("a.txt").is_empty() && t("a").is_empty());
    }

    #[test]
    fn convierte_de_verdad_sin_sobrescribir() {
        let Some(ffmpeg) = crate::ytdlp::find_tool("ffmpeg") else { return };
        let dir = std::env::temp_dir().join(format!("dl-conv-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("tono.wav");
        let ok = std::process::Command::new(ffmpeg)
            .args(["-y", "-loglevel", "error", "-f", "lavfi", "-i", "sine=duration=1"])
            .arg(&source)
            .status()
            .unwrap();
        assert!(ok.success());
        std::fs::write(dir.join("tono.mp3"), b"ya existia").unwrap();
        let job = Job::new(1, Request { kind: "convert".into(), url: source.display().to_string(), quality: "mp3".into(), ..Default::default() });
        assert!(run(&job, 0).unwrap());
        let out = job.info.lock().unwrap().path.clone().unwrap();
        assert_ne!(out, dir.join("tono.mp3"));
        assert!(out.metadata().unwrap().len() > 1000);
        assert_eq!(std::fs::read(dir.join("tono.mp3")).unwrap(), b"ya existia");
        std::fs::remove_dir_all(dir).unwrap();
    }
}
