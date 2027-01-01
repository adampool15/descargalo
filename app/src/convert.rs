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
/// Cambios de proporción: rellenando con el mismo video desenfocado, o recortando los bordes ("r").
pub const PADDED: [&str; 4] = ["9x16", "1x1", "4x5", "16x9"];
pub const CROPPED: [&str; 3] = ["9x16r", "1x1r", "4x5r"];
pub const FRAMES: &str = "fotogramas";
/// Herramientas: no cambian de formato, sino que trabajan sobre el archivo.
pub const TRIM: &str = "recorte";
pub const COMPRESS: [&str; 3] = ["comprimir-alta", "comprimir-media", "comprimir-maxima"];
pub const ZIP: &str = "zip";
pub const REPAIR: &str = "reparar";
pub const TRANSCRIBE: &str = "transcribir";
/// Lo que solo tiene sentido con videos cortos, en segundos.
const MAX_GIF: u64 = 60;
const MAX_SHORT: u64 = 600;

pub fn label(format: &str) -> String {
    match format {
        FRAMES => crate::i18n::t("Fotogramas (JPG)").to_string(),
        TRIM => crate::i18n::t("Recortar").to_string(),
        "comprimir-alta" => crate::i18n::t("Comprimir: buena calidad").to_string(),
        "comprimir-media" => crate::i18n::t("Comprimir: equilibrado").to_string(),
        "comprimir-maxima" => crate::i18n::t("Comprimir: el más liviano").to_string(),
        ZIP => crate::i18n::t("Comprimir en ZIP").to_string(),
        REPAIR => crate::i18n::t("Reparar").to_string(),
        TRANSCRIBE => crate::i18n::t("Transcribir (Whisper)").to_string(),
        f if f.contains('x') => f.trim_end_matches('r').replace('x', ":"),
        f => f.to_uppercase(),
    }
}

/// Formatos a los que tiene sentido convertir este archivo.
pub fn targets(path: &Path) -> Vec<&'static str> {
    let ext = extension(path);
    let pick = |list: &[&'static str]| list.iter().copied().filter(|t| *t != ext).collect::<Vec<_>>();
    match ext.as_str() {
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" | "flv" | "ts" | "gif" => {
            let mut all = pick(&VIDEO);
            if ext != "gif" {
                all.extend(AUDIO);
                all.extend(PADDED);
                all.extend(CROPPED);
            }
            all.push(FRAMES);
            all
        }
        "mp3" | "m4a" | "opus" | "flac" | "wav" | "ogg" | "aac" | "wma" => pick(&AUDIO),
        "jpg" | "jpeg" | "png" | "webp" | "bmp" | "avif" => pick(&IMAGE).into_iter().filter(|t| !(ext == "jpeg" && *t == "jpg")).collect(),
        _ => Vec::new(),
    }
}

#[derive(PartialEq, Clone, Copy)]
enum Media {
    Video,
    Audio,
    Image,
    Other,
}

fn media(path: &Path) -> Media {
    match extension(path).as_str() {
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" | "flv" | "ts" => Media::Video,
        "mp3" | "m4a" | "opus" | "flac" | "wav" | "ogg" | "aac" | "wma" => Media::Audio,
        "jpg" | "jpeg" | "png" | "webp" | "bmp" | "avif" => Media::Image,
        _ => Media::Other,
    }
}

/// Herramientas que tienen sentido con este archivo. En ZIP entra cualquiera.
pub fn tools(path: &Path) -> Vec<&'static str> {
    let mut all = Vec::new();
    match media(path) {
        Media::Video | Media::Audio => {
            all.push(TRIM);
            all.extend(COMPRESS);
            all.extend([REPAIR, TRANSCRIBE]);
        }
        Media::Image => all.extend(COMPRESS),
        Media::Other => {}
    }
    if extension(path) != "zip" {
        all.push(ZIP);
    }
    all
}

pub fn allowed(path: &Path, format: &str) -> bool {
    targets(path).contains(&format) || tools(path).contains(&format)
}

fn extension(path: &Path) -> String {
    path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase()
}

fn codec_args(format: &str) -> Vec<String> {
    const EVEN: &str = "scale=trunc(iw/2)*2:trunc(ih/2)*2";
    const H264: [&str; 10] = ["-c:v", "libx264", "-crf", "20", "-pix_fmt", "yuv420p", "-c:a", "aac", "-b:a", "192k"];
    let own = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    if PADDED.contains(&format) || CROPPED.contains(&format) {
        let (w, h) = match format.trim_end_matches('r') {
            "9x16" => (1080, 1920),
            "4x5" => (1080, 1350),
            "16x9" => (1920, 1080),
            _ => (1080, 1080),
        };
        let fill = format!("scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h}");
        let filter = if format.ends_with('r') {
            format!("{fill},setsar=1")
        } else {
            format!("split[a][b];[a]{fill},boxblur=20:2[bg];[b]scale={w}:{h}:force_original_aspect_ratio=decrease:force_divisible_by=2[fg];[bg][fg]overlay=(W-w)/2:(H-h)/2,setsar=1")
        };
        let mut out = own(&H264);
        out.extend(["-vf".into(), filter, "-movflags".into(), "+faststart".into()]);
        return out;
    }
    let mut out = own(match format {
        "mp4" | "mov" => &["-vf", EVEN, "-movflags", "+faststart"],
        "mkv" => &["-vf", EVEN],
        "webm" => &["-c:v", "libvpx-vp9", "-crf", "32", "-b:v", "0", "-row-mt", "1", "-c:a", "libopus"],
        // Paleta propia del video: el GIF se ve mucho mejor con el mismo peso.
        "gif" => &["-vf", "fps=12,scale='min(640,iw)':-2:flags=lanczos,split[a][b];[a]palettegen[p];[b][p]paletteuse", "-loop", "0"],
        // Uno por segundo, con un tope para no llenar el disco.
        FRAMES => &["-vf", "fps=1", "-q:v", "2", "-frames:v", "600"],
        "mp3" => &["-vn", "-c:a", "libmp3lame", "-q:a", "2"],
        "m4a" => &["-vn", "-c:a", "aac", "-b:a", "192k"],
        "opus" => &["-vn", "-c:a", "libopus", "-b:a", "160k"],
        "ogg" => &["-vn", "-c:a", "libvorbis", "-q:a", "5"],
        "flac" => &["-vn", "-c:a", "flac"],
        "wav" => &["-vn", "-c:a", "pcm_s16le"],
        "jpg" => &["-frames:v", "1", "-q:v", "2"],
        _ => &["-frames:v", "1"],
    });
    if matches!(format, "mp4" | "mov" | "mkv") {
        out.splice(0..0, own(&H264));
    }
    out
}

/// Extensión de salida y argumentos para comprimir, recortar o reparar.
fn tool_args(input: &Path, format: &str) -> (String, Vec<String>) {
    let ext = extension(input);
    let own = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    if format == REPAIR {
        // Rehace el índice sin recodificar: arregla archivos cortados o que no dejan adelantar.
        return (ext, own(&["-map", "0:v?", "-map", "0:a?", "-c", "copy"]));
    }
    let level = COMPRESS.iter().position(|c| *c == format);
    let Some(level) = level else {
        // Recorte: se recodifica para que empiece justo donde se pidió.
        return match media(input) {
            Media::Audio => {
                let (out, codec) = match ext.as_str() {
                    "aac" => ("m4a", "m4a"),
                    "wma" => ("mp3", "mp3"),
                    other => (other, other),
                };
                (out.to_string(), codec_args(codec))
            }
            _ if ext == "webm" => (ext, codec_args("webm")),
            _ if ext == "mp4" || ext == "mov" || ext == "mkv" => {
                let codec = codec_args(&ext);
                (ext, codec)
            }
            _ => ("mp4".into(), codec_args("mp4")),
        };
    };
    match media(input) {
        Media::Video => {
            let (crf, height, audio) = [("24", 1080, "160k"), ("28", 720, "128k"), ("32", 480, "96k")][level];
            let scale = format!("scale=-2:'trunc(min({height},ih)/2)*2'");
            ("mp4".into(), own(&["-c:v", "libx264", "-preset", "medium", "-crf", crf, "-pix_fmt", "yuv420p", "-vf", &scale, "-c:a", "aac", "-b:a", audio, "-movflags", "+faststart"]))
        }
        Media::Audio => {
            let rate = ["160k", "128k", "96k"][level];
            match ext.as_str() {
                "mp3" => (ext, own(&["-vn", "-c:a", "libmp3lame", "-b:a", rate])),
                "opus" => (ext, own(&["-vn", "-c:a", "libopus", "-b:a", ["128k", "96k", "64k"][level]])),
                _ => ("m4a".into(), own(&["-vn", "-c:a", "aac", "-b:a", rate])),
            }
        }
        _ if ext == "jpg" || ext == "jpeg" => ("jpg".into(), own(&["-frames:v", "1", "-q:v", ["4", "7", "12"][level]])),
        // WebP conserva la transparencia de los PNG.
        _ => ("webp".into(), own(&["-frames:v", "1", "-c:v", "libwebp", "-quality", ["90", "75", "55"][level]])),
    }
}

/// Comprime un archivo cualquiera en un ZIP junto al original.
fn zip_file(job: &Job, generation: u64, input: &Path, partial: &Path) -> Result<bool, String> {
    use std::io::{Read, Write};
    let fail = |e: &dyn std::fmt::Display| format!("No pude crear el ZIP: {e}");
    let mut source = std::fs::File::open(input).map_err(|e| fail(&e))?;
    job.total.store(source.metadata().map(|m| m.len()).unwrap_or(0), Ordering::SeqCst);
    let mut out = zip::ZipWriter::new(std::fs::File::create(partial).map_err(|e| fail(&e))?);
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated).large_file(true);
    out.start_file(input.file_name().unwrap_or_default().to_string_lossy(), options).map_err(|e| fail(&e))?;
    let mut buffer = vec![0u8; 1 << 16];
    loop {
        if !job.alive(generation) {
            return Ok(false);
        }
        let n = source.read(&mut buffer).map_err(|e| fail(&e))?;
        if n == 0 {
            break;
        }
        out.write_all(&buffer[..n]).map_err(|e| fail(&e))?;
        job.done.fetch_add(n as u64, Ordering::SeqCst);
    }
    out.finish().map_err(|e| fail(&e))?;
    Ok(true)
}

/// Deja el resultado en su nombre final sin pisar nada.
fn publish(job: &Job, partial: &Path, dir: &Path, name: &str) -> Result<(), String> {
    let out = crate::util::reserve(dir, name).map_err(|e| e.to_string())?;
    std::fs::rename(partial, &out).map_err(|e| e.to_string())?;
    deliver(job, out);
    Ok(())
}

fn deliver(job: &Job, out: std::path::PathBuf) {
    let size = out.metadata().map(|m| m.len()).unwrap_or(0);
    job.total.store(size, Ordering::SeqCst);
    job.done.store(size, Ordering::SeqCst);
    let mut i = job.info.lock().unwrap();
    i.name = out.file_name().unwrap_or_default().to_string_lossy().into_owned();
    i.path = Some(out);
}

/// Duración en segundos según FFmpeg.
pub(crate) fn duration(ffmpeg: &Path, input: &Path) -> u64 {
    let mut command = Command::new(ffmpeg);
    command.args(["-hide_banner", "-nostdin", "-protocol_whitelist", "file,pipe", "-i"]).arg(file_arg(input));
    let Ok(out) = hidden(&mut command).output() else { return 0 };
    String::from_utf8_lossy(&out.stderr).lines().find_map(|l| clock(l.trim().strip_prefix("Duration: ")?.split(',').next()?)).unwrap_or(0) / 1000
}

fn file_arg(p: &Path) -> std::ffi::OsString {
    let mut a = std::ffi::OsString::from("file:");
    a.push(p);
    a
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
    if !allowed(&input, format) {
        return Err("No se puede convertir a ese formato".into());
    }
    if !input.is_file() {
        return Err("El archivo original ya no está".into());
    }
    job.done.store(0, Ordering::SeqCst);
    if format == ZIP {
        let dir = input.parent().ok_or("Ruta no válida")?;
        let name = format!("{}.zip", input.file_name().unwrap_or_default().to_string_lossy());
        let partial = dir.join(format!(".descargalo-{}.zip", job.id));
        let done = zip_file(job, generation, &input, &partial);
        if !matches!(done, Ok(true)) {
            let _ = std::fs::remove_file(&partial);
            return done;
        }
        publish(job, &partial, dir, &name)?;
        return Ok(true);
    }
    if format == TRANSCRIBE {
        return crate::whisper::transcribe(job, generation, &input).map(|out| out.map(|o| deliver(job, o)).is_some());
    }
    let tool = format == REPAIR || format == TRIM || COMPRESS.contains(&format);
    let cut = if format == TRIM { Some(crate::util::section(&job.req.start, &job.req.end)?.ok_or("Indica desde dónde o hasta dónde recortar")?) } else { None };
    let ffmpeg = find_tool("ffmpeg").ok_or("Falta FFmpeg")?;
    let dir = input.parent().ok_or("Ruta no válida")?;
    let stem = input.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let limit = match format {
        "gif" => Some(MAX_GIF),
        f if f == FRAMES || f.contains('x') => Some(MAX_SHORT),
        _ => None,
    };
    if let Some(max) = limit.filter(|max| duration(&ffmpeg, &input) > *max) {
        return Err(format!("Es para videos cortos: hasta {max} segundos. Recorta primero el fragmento."));
    }
    let frames = format == FRAMES;
    let ratio = format.contains('x');
    let (tool_ext, tool_codec) = if tool { tool_args(&input, format) } else { Default::default() };
    let partial = if frames {
        dir.join(format!(".descargalo-fotogramas-{}", job.id))
    } else {
        let ext = if tool { tool_ext.as_str() } else if ratio { "mp4" } else { format };
        dir.join(format!("{stem}.descargalo-{}.{ext}", job.id))
    };
    if frames {
        std::fs::create_dir_all(&partial).map_err(|e| e.to_string())?;
    }
    let target = if frames { partial.join("%04d.jpg") } else { partial.clone() };
    let discard = |p: &Path| {
        let _ = if frames { std::fs::remove_dir_all(p) } else { std::fs::remove_file(p) };
    };
    let mut command = Command::new(&ffmpeg);
    // Solo archivos locales: un archivo preparado no puede hacer que FFmpeg use la red.
    command.args(["-hide_banner", "-nostdin", "-y", "-protocol_whitelist", "file,pipe"]);
    if format == REPAIR {
        command.args(["-err_detect", "ignore_err", "-fflags", "+genpts"]);
    }
    if let Some((a, b)) = cut {
        command.args(["-ss", &a.to_string()]);
        if let Some(b) = b {
            command.args(["-t", &(b - a).to_string()]);
        }
    }
    command.arg("-i").arg(file_arg(&input));
    command.args(if tool { tool_codec } else { codec_args(format) }).args(["-progress", "pipe:1", "-nostats"]).arg(file_arg(&target));
    let mut child = hidden(&mut command).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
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
            discard(&partial);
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
        discard(&partial);
        return Err(format!("FFmpeg no pudo convertir: {last}"));
    }
    if frames {
        let out = (1..).map(|n| dir.join(if n == 1 { format!("{stem} fotogramas") } else { format!("{stem} fotogramas ({n})") })).find(|p| !p.exists()).unwrap();
        std::fs::rename(&partial, &out).map_err(|e| e.to_string())?;
        deliver(job, out);
        return Ok(true);
    }
    let size = |p: &Path| p.metadata().map(|m| m.len()).unwrap_or(0);
    if COMPRESS.contains(&format) && size(&partial) >= size(&input) {
        discard(&partial);
        return Err("No se pudo reducir: el archivo ya está bien comprimido".into());
    }
    let mark = |s: f64| format!("{}m{:02}s", s as u64 / 60, s as u64 % 60);
    let name = match (cut, format) {
        (Some((a, b)), _) => format!("{stem} recorte {}-{}.{tool_ext}", mark(a), b.map(mark).unwrap_or_else(|| "final".into())),
        (_, REPAIR) => format!("{stem} reparado.{tool_ext}"),
        _ if tool => format!("{stem} comprimido.{tool_ext}"),
        _ if ratio => format!("{stem} {}.mp4", format.trim_end_matches('r')),
        _ => format!("{stem}.{format}"),
    };
    publish(job, &partial, dir, &name)?;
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
    fn un_video_corto_se_vuelve_gif_fotogramas_o_cambia_de_proporcion() {
        let Some(ffmpeg) = crate::ytdlp::find_tool("ffmpeg") else { return };
        let dir = std::env::temp_dir().join(format!("dl-ratio-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let clip = |name: &str, secs: &str| {
            let p = dir.join(name);
            let ok = std::process::Command::new(&ffmpeg)
                .args(["-y", "-loglevel", "error", "-f", "lavfi", "-i", &format!("testsrc=size=320x180:rate=10:duration={secs}")])
                .arg(&p)
                .status()
                .unwrap();
            assert!(ok.success());
            p
        };
        let convert = |source: &Path, format: &str| {
            let job = Job::new(1, Request { kind: "convert".into(), url: source.display().to_string(), quality: format.into(), ..Default::default() });
            run(&job, 0).map(|_| job.info.lock().unwrap().path.clone().unwrap())
        };
        let source = clip("corto.mp4", "3");
        for (format, size) in [("9x16", "1080x1920"), ("1x1r", "1080x1080")] {
            let out = convert(&source, format).unwrap();
            let info = std::process::Command::new(&ffmpeg).arg("-i").arg(&out).output().unwrap().stderr;
            assert!(String::from_utf8_lossy(&info).contains(size), "{format}");
        }
        assert!(convert(&source, "gif").unwrap().metadata().unwrap().len() > 1000);
        let frames = convert(&source, "fotogramas").unwrap();
        assert!(frames.is_dir() && std::fs::read_dir(&frames).unwrap().count() >= 3);
        // Un video largo no se vuelve GIF: saldría enorme.
        assert!(convert(&clip("largo.mp4", "75"), "gif").unwrap_err().contains("60"));
        std::fs::remove_dir_all(dir).unwrap();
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

    #[test]
    fn recorta_comprime_repara_y_zipea_sin_tocar_el_original() {
        let Some(ffmpeg) = crate::ytdlp::find_tool("ffmpeg") else { return };
        let dir = std::env::temp_dir().join(format!("dl-tools-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let source = dir.join("clip.mp4");
        let ok = std::process::Command::new(&ffmpeg)
            .args(["-y", "-loglevel", "error", "-f", "lavfi", "-i", "testsrc=size=1280x720:rate=25:duration=6", "-f", "lavfi", "-i", "sine=duration=6", "-c:v", "libx264", "-crf", "10", "-shortest"])
            .arg(&source)
            .status()
            .unwrap();
        assert!(ok.success());
        let original = std::fs::read(&source).unwrap();
        let run_tool = |format: &str, start: &str, end: &str| {
            let job = Job::new(1, Request { kind: "convert".into(), url: source.display().to_string(), quality: format.into(), start: start.into(), end: end.into(), ..Default::default() });
            run(&job, 0).map(|_| job.info.lock().unwrap().path.clone().unwrap())
        };
        let cut = run_tool(TRIM, "0:02", "0:04").unwrap();
        assert!(cut.file_name().unwrap().to_string_lossy().contains("recorte 0m02s-0m04s"));
        assert_eq!(duration(&ffmpeg, &cut), 2);
        assert!(run_tool(TRIM, "", "").is_err(), "recortar sin tiempos no hace nada útil");
        let small = run_tool("comprimir-maxima", "", "").unwrap();
        assert!(small.metadata().unwrap().len() < original.len() as u64);
        assert_eq!(duration(&ffmpeg, &run_tool(REPAIR, "", "").unwrap()), 6);
        let zipped = run_tool(ZIP, "", "").unwrap();
        assert_eq!(zipped.file_name().unwrap(), "clip.mp4.zip");
        assert!(std::fs::read(zipped).unwrap().starts_with(b"PK"));
        assert_eq!(std::fs::read(&source).unwrap(), original);
        assert!(tools(Path::new("a.pdf")) == [ZIP] && tools(Path::new("a.zip")).is_empty());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
