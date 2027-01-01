//! Video y audio de sitios: se delega en yt-dlp + FFmpeg.
use crate::job::{Cookie, Job, Meta, Request};
use crate::util::{clean_title, sanitize, section, unique_path};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;
use std::time::Duration;

/// Busca un programa junto a la app, en PATH y en los enlaces de winget.
pub fn find_tool(name: &str) -> Option<PathBuf> {
    let file = if cfg!(windows) { format!("{name}.exe") } else { name.to_string() };
    search_dirs().into_iter().map(|d| d.join(&file)).find(|p| p.is_file())
}

fn search_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(d) = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)) {
        dirs.push(d);
    }
    if let Some(p) = std::env::var_os("PATH") {
        dirs.extend(std::env::split_paths(&p));
    }
    if let Some(l) = std::env::var_os("LOCALAPPDATA") {
        dirs.push(PathBuf::from(l).join("Microsoft").join("WinGet").join("Links"));
    }
    // En macOS una app abierta desde Finder no hereda el PATH de la terminal.
    if cfg!(unix) {
        dirs.extend(["/opt/homebrew/bin", "/usr/local/bin", "/opt/local/bin"].map(PathBuf::from));
        if let Some(home) = std::env::var_os("HOME") {
            let home = PathBuf::from(home);
            dirs.extend([home.join(".local/bin"), home.join(".deno/bin")]);
        }
    }
    dirs
}

pub fn hidden(cmd: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    }
    #[cfg(unix)]
    std::os::unix::process::CommandExt::process_group(cmd, 0); // para cerrar también a FFmpeg
    cmd
}

pub(crate) fn kill_tree(pid: u32) {
    if cfg!(windows) {
        let _ = hidden(Command::new("taskkill").args(["/T", "/F", "/PID", &pid.to_string()])).output();
    } else {
        let _ = Command::new("kill").args(["-s", "TERM", "--", &format!("-{pid}")]).output();
    }
}

fn netscape(cookies: &[Cookie]) -> String {
    let clean = |s: &str| s.replace(['\t', '\r', '\n'], "");
    let mut out = String::from("# Netscape HTTP Cookie File\n");
    for c in cookies {
        let domain = if c.host_only {
            clean(c.domain.trim_start_matches('.'))
        } else {
            format!(".{}", clean(c.domain.trim_start_matches('.')))
        };
        out.push_str(&format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            domain,
            if c.host_only { "FALSE" } else { "TRUE" },
            clean(&c.path),
            if c.secure { "TRUE" } else { "FALSE" },
            c.expiration_date.unwrap_or(0.0) as u64,
            clean(&c.name),
            clean(&c.value)
        ));
    }
    out
}

/// Borra archivos de sesión que quedaron si la app se cerró de golpe.
pub fn clean_temporary() {
    for e in std::fs::read_dir(std::env::temp_dir()).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with("descargalo-") && name.ends_with(".txt") {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

pub(crate) struct TempFile(pub(crate) PathBuf);
impl Drop for TempFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

pub fn format_args(kind: &str, quality: &str) -> Vec<String> {
    let v: Vec<&str> = if kind == "audio" {
        match quality {
            "mp3" => vec!["-f", "ba/b", "-x", "--audio-format", "mp3", "--audio-quality", "0", "--embed-thumbnail", "--convert-thumbnails", "jpg"],
            "m4a" => vec!["-f", "ba/b", "-x", "--audio-format", "m4a"],
            "opus" => vec!["-f", "ba/b", "-x", "--audio-format", "opus"],
            "flac" => vec!["-f", "ba/b", "-x", "--audio-format", "flac"],
            "wav" => vec!["-f", "ba/b", "-x", "--audio-format", "wav"],
            _ => vec!["-f", "ba/b", "-x"],
        }
    } else {
        vec!["-S", "res,fps,vcodec:h264,acodec:aac", "--merge-output-format", "mp4/mkv"]
    };
    let mut out: Vec<String> = v.into_iter().map(String::from).collect();
    if kind != "audio" {
        let f = match quality.parse::<u32>() {
            Ok(h) => format!("bv*[height<={h}]+ba/b[height<={h}]/bv*+ba/b"),
            Err(_) => "bv*+ba/b".into(),
        };
        out.extend(["-f".into(), f]);
    }
    out
}

/// Carpeta temporal propia de cada trabajo: yt-dlp nunca toca archivos ya descargados.
pub fn staging(dir: &Path, id: u64) -> PathBuf {
    dir.join(".descargalo-parcial").join(id.to_string())
}

pub fn download(job: &Job, dir: &Path, generation: u64) -> Result<bool, String> {
    let tmp = staging(dir, job.id);
    if job.req.kind == "transcript" {
        return transcript(job, &tmp, dir, generation);
    }
    let ok = attempt(job, &tmp, generation)?;
    if ok {
        publish(job, &tmp, dir)?;
        if job.req.quality == "completo" {
            add_transcript(job, generation);
        }
    }
    Ok(ok)
}

/// Baja solo los subtítulos y los convierte en un .txt legible.
fn transcript(job: &Job, tmp: &Path, dir: &Path, generation: u64) -> Result<bool, String> {
    if !run(job, tmp, generation, &job.req.url, false, true)? {
        return Ok(false);
    }
    let source = preferred_srt(tmp, "", &job.req.subs).ok_or("El sitio no tiene subtítulos en esos idiomas, así que no hay transcripción")?;
    let text = crate::transcript::from_srt(&std::fs::read_to_string(&source).map_err(|e| e.to_string())?);
    let stem = source.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "transcripcion".into());
    let path = crate::util::reserve(dir, &format!("{stem}.txt")).map_err(|e| e.to_string())?;
    std::fs::write(&path, &text).map_err(|e| format!("No pude guardar la transcripción: {e}"))?;
    remove_staging(tmp);
    finish(job, path, text.len() as u64, String::new());
    Ok(true)
}

/// El .srt de `dir` que empieza por `prefix`, según el orden de idiomas pedido ("Video.es.srt").
fn preferred_srt(dir: &Path, prefix: &str, langs: &str) -> Option<PathBuf> {
    let wanted: Vec<&str> = langs.split(',').map(str::trim).filter(|l| !l.is_empty()).collect();
    let language = |p: &Path| p.file_stem().and_then(|s| Path::new(s).extension()).and_then(|e| e.to_str()).unwrap_or("").to_string();
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|e| e == "srt") && p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(prefix)))
        .min_by_key(|p| {
            let l = language(p);
            (wanted.iter().position(|w| l == *w || l.starts_with(&format!("{w}-"))).unwrap_or(wanted.len()), l)
        })
}

/// Junto al video, el texto corrido de sus subtítulos. Si no tiene, el video queda igual.
fn add_transcript(job: &Job, generation: u64) {
    let Some(video) = job.info.lock().unwrap().path.clone() else { return };
    let (Some(dir), Some(stem)) = (video.parent(), video.file_stem().map(|s| s.to_string_lossy().into_owned())) else { return };
    let saved = preferred_srt(dir, &format!("{stem}."), &job.req.subs)
        .and_then(|srt| std::fs::read_to_string(srt).ok())
        .and_then(|srt| {
            let path = crate::util::reserve(dir, &format!("{stem}.txt")).ok()?;
            std::fs::write(path, crate::transcript::from_srt(&srt)).ok()
        });
    // Sin subtítulos del sitio, se escucha el audio si la persona instaló el modelo.
    if saved.is_none() && crate::whisper::ready() {
        job.info.lock().unwrap().message = crate::i18n::t("Transcribiendo el audio...").into();
        match crate::whisper::transcribe(job, generation, &video) {
            Ok(_) => job.info.lock().unwrap().message.clear(),
            Err(e) => job.info.lock().unwrap().message = e,
        }
    } else if saved.is_none() {
        job.info.lock().unwrap().message = crate::i18n::t("Este video no tiene subtítulos, así que no hay transcripción").into();
    }
}

fn remove_staging(tmp: &Path) {
    let _ = std::fs::remove_dir_all(tmp);
    if let Some(parent) = tmp.parent() {
        let _ = std::fs::remove_dir(parent); // solo si quedó vacía
    }
}

fn finish(job: &Job, path: PathBuf, size: u64, message: String) {
    job.done.store(size, Ordering::SeqCst);
    job.total.store(size, Ordering::SeqCst);
    let mut i = job.info.lock().unwrap();
    i.name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
    i.path = Some(path);
    i.message = message;
}

const SUB_EXTENSIONS: [&str; 4] = ["srt", "vtt", "ass", "lrc"];

fn is_subtitle(name: &str) -> bool {
    Path::new(name).extension().and_then(|e| e.to_str()).is_some_and(|e| SUB_EXTENSIONS.contains(&e))
}

/// Mueve los archivos terminados a la carpeta final sin sobrescribir nada.
/// Los subtítulos se renombran igual que su video para que el reproductor los cargue.
fn publish(job: &Job, tmp: &Path, dir: &Path) -> Result<(), String> {
    let mut files: Vec<(String, u64)> = std::fs::read_dir(tmp)
        .map_err(|e| e.to_string())?
        .flatten()
        .filter(|e| e.path().is_file())
        .map(|e| (e.file_name().to_string_lossy().into_owned(), e.metadata().map(|m| m.len()).unwrap_or(0)))
        .filter(|(n, _)| !n.ends_with(".part") && !n.ends_with(".ytdl"))
        .collect();
    files.sort_by_key(|(n, len)| (is_subtitle(n) || n.ends_with(".jpg"), std::cmp::Reverse(*len)));
    let (main, size) = files.first().filter(|(n, _)| !is_subtitle(n)).cloned().ok_or("yt-dlp no generó ningún archivo")?;
    let stem = |p: &Path| p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let old_stem = stem(Path::new(&main));
    let path = crate::util::reserve(dir, &main).map_err(|e| e.to_string())?;
    let new_stem = stem(&path);
    let mut subtitles = 0;
    for (i, (name, _)) in files.iter().enumerate() {
        let to = if i == 0 {
            path.clone()
        } else if is_subtitle(name) || (job.req.save_thumbnail && name.ends_with(".jpg")) {
            subtitles += usize::from(is_subtitle(name));
            let suffix = name.strip_prefix(&old_stem).map(str::to_string).unwrap_or_else(|| format!(".{name}"));
            unique_path(dir, &format!("{new_stem}{suffix}"))
        } else {
            continue;
        };
        std::fs::rename(tmp.join(name), &to).map_err(|e| format!("No pude mover el archivo: {e}"))?;
    }
    let message = match (job.req.subs.is_empty() || job.req.embed_subs, subtitles) {
        (true, _) => String::new(),
        (false, 0) => "El sitio no entregó subtítulos en esos idiomas".into(),
        (false, n) => format!("Subtítulos guardados: {n}"),
    };
    remove_staging(tmp);
    finish(job, path, size, message);
    Ok(())
}

fn attempt(job: &Job, dir: &Path, generation: u64) -> Result<bool, String> {
    let with_fallback = |subs: bool| match run(job, dir, generation, &job.req.url, false, subs) {
        Err(e) if !job.req.fallback.is_empty() && job.alive(generation) => {
            job.info.lock().unwrap().message = "Probando con el video detectado...".into();
            run(job, dir, generation, &job.req.fallback, true, subs).map_err(|_| e)
        }
        r => r,
    };
    match with_fallback(true) {
        // Si lo único que falla son los subtítulos, el video se descarga igual.
        Err(e) if !job.req.subs.is_empty() && e.to_ascii_lowercase().contains("subtitle") && job.alive(generation) => with_fallback(false),
        r => r,
    }
}

/// Idiomas pedidos, con las variantes habituales de los sitios.
fn sub_languages(list: &str) -> String {
    let mut out = Vec::new();
    for lang in list.split(',').map(str::trim).filter(|l| is_language(l)) {
        out.push(lang.to_string());
        out.push(format!("{lang}-orig"));
        match lang {
            "es" => out.extend(["es-419".to_string(), "es-ES".to_string()]),
            "en" => out.push("en-US".to_string()),
            _ => {}
        }
    }
    out.join(",")
}

fn is_language(l: &str) -> bool {
    !l.is_empty() && l.len() <= 8 && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
}

/// Prefiere la pista de audio en el idioma pedido; si no existe, usa la de siempre.
fn prefer_audio(args: &mut [String], lang: &str) {
    if !is_language(lang) {
        return;
    }
    let Some(i) = args.iter().position(|a| a == "-f").map(|i| i + 1) else { return };
    let wanted = format!("ba[language^={lang}]");
    let video = args[i].split('/').next().unwrap_or("").strip_suffix("+ba").map(str::to_string);
    args[i] = match video {
        Some(v) => format!("{v}+{wanted}/{}", args[i]),
        None => format!("{wanted}/{}", args[i]),
    };
}

/// Ajustes de la petición que se traducen directamente en opciones de yt-dlp.
fn extra_args(req: &Request) -> Vec<&'static str> {
    let mut out = Vec::new();
    if req.sponsorblock {
        out.extend(["--sponsorblock-remove", "sponsor,selfpromo,interaction"]);
    }
    if req.save_thumbnail {
        out.extend(["--write-thumbnail", "--convert-thumbnails", "jpg"]);
    }
    if req.kind == "video" {
        out.push("--embed-chapters");
        if req.embed_subs && !req.subs.is_empty() {
            out.push("--embed-subs");
        }
    }
    out
}

fn base_command(ytdlp: &Path) -> Command {
    let mut cmd = tool_command(ytdlp);
    cmd.args(["--no-playlist", "--playlist-items", "1"]);
    cmd
}

fn tool_command(ytdlp: &Path) -> Command {
    let mut cmd = Command::new(ytdlp);
    cmd.args(["--ignore-config", "--encoding", "utf-8"]);
    if let Some(ff) = find_tool("ffmpeg").and_then(|p| p.parent().map(Path::to_path_buf)) {
        cmd.arg("--ffmpeg-location").arg(ff);
    }
    let proxy = crate::http::PROXY.read().unwrap().clone();
    if !proxy.is_empty() {
        cmd.args(["--proxy", &proxy]);
    }
    if let Ok(path) = std::env::join_paths(search_dirs()) {
        cmd.env("PATH", path);
    }
    cmd
}

/// Agrega referer, navegador y cookies. El archivo de cookies se borra al soltar el resultado.
fn add_session(cmd: &mut Command, req: &Request, tag: &str) -> Result<Option<TempFile>, String> {
    if let Some(referer) = crate::util::referer_for(&req.referer, &req.url) {
        cmd.args(["--referer", &referer]);
    }
    if !req.user_agent.is_empty() {
        cmd.args(["--user-agent", &req.user_agent]);
    }
    let file = cookie_file(req, tag)?;
    if let Some(file) = &file {
        cmd.arg("--cookies").arg(&file.0);
    }
    Ok(file)
}

/// La sesión del navegador en un archivo temporal que solo puede leer esta cuenta.
pub(crate) fn cookie_file(req: &Request, tag: &str) -> Result<Option<TempFile>, String> {
    if req.cookies.is_empty() {
        return Ok(None);
    }
    let p = std::env::temp_dir().join(format!("descargalo-{}-{tag}.txt", std::process::id()));
    let _ = std::fs::remove_file(&p);
    let mut opts = std::fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o600);
    opts.open(&p)
        .and_then(|mut f| f.write_all(netscape(&req.cookies).as_bytes()))
        .map_err(|e| e.to_string())?;
    Ok(Some(TempFile(p)))
}

/// Ejecuta `yt-dlp -J` con límite de tiempo y devuelve su JSON.
fn read_json(req: &Request, list: bool) -> Result<serde_json::Value, String> {
    let ytdlp = find_tool("yt-dlp").ok_or("Falta yt-dlp")?;
    if !(req.url.starts_with("http://") || req.url.starts_with("https://")) {
        return Err("Dirección no válida".into());
    }
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let tag = format!("info{}", NEXT.fetch_add(1, Ordering::SeqCst));
    let mut cmd = if list {
        let mut c = tool_command(&ytdlp);
        c.args(["--yes-playlist", "--flat-playlist", "--playlist-end", "300"]);
        c
    } else {
        base_command(&ytdlp)
    };
    cmd.args(["-J", "--socket-timeout", "15"]);
    let _cookie_file = add_session(&mut cmd, req, &tag)?;
    cmd.arg("--").arg(&req.url).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = hidden(&mut cmd).spawn().map_err(|e| e.to_string())?;
    let mut stdout = child.stdout.take().unwrap();
    let reader = std::thread::spawn(move || {
        let mut data = Vec::new();
        let _ = stdout.by_ref().take(32 << 20).read_to_end(&mut data);
        data
    });
    let start = std::time::Instant::now();
    while child.try_wait().map_err(|e| e.to_string())?.is_none() {
        if start.elapsed() > Duration::from_secs(45) {
            kill_tree(child.id());
            let _ = child.kill();
            return Err("El sitio tardó demasiado".into());
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let data = reader.join().map_err(|_| "Error interno")?;
    let json: serde_json::Value = serde_json::from_slice(&data).map_err(|_| "No pude leer los datos de este video")?;
    // Cuando falla, `-J` escribe "null".
    if !json.is_object() {
        return Err("No pude leer los datos de este video".into());
    }
    Ok(json)
}

/// Consulta título, duración y calidades disponibles sin descargar.
pub fn probe(req: &Request) -> Result<serde_json::Value, String> {
    Ok(summarize(&read_json(req, false)?))
}

/// Elementos de una lista de reproducción (máximo 300).
pub fn playlist(req: &Request) -> Result<serde_json::Value, String> {
    let json = read_json(req, true)?;
    let entries: Vec<_> = json["entries"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| {
            let url = [&e["url"], &e["webpage_url"]].into_iter().filter_map(|u| u.as_str()).find(|u| u.starts_with("http"))?;
            Some(serde_json::json!({ "url": url, "title": e["title"], "duration": e["duration"] }))
        })
        .collect();
    if entries.is_empty() {
        return Err("Esa dirección no es una lista de reproducción".into());
    }
    Ok(serde_json::json!({ "title": json["title"], "entries": entries }))
}

fn summarize(json: &serde_json::Value) -> serde_json::Value {
    let v = json["entries"].get(0).unwrap_or(json);
    let duration = v["duration"].as_f64();
    let size = |f: &serde_json::Value| -> f64 {
        f["filesize"]
            .as_f64()
            .or_else(|| f["filesize_approx"].as_f64())
            .or_else(|| Some(f["tbr"].as_f64()? * 125.0 * duration?))
            .unwrap_or(0.0)
    };
    let formats = v["formats"].as_array().cloned().unwrap_or_default();
    let audio = formats
        .iter()
        .filter(|f| f["vcodec"] == "none" && f["acodec"] != "none")
        .map(size)
        .fold(0.0, f64::max);
    let mut heights = std::collections::BTreeMap::<u64, f64>::new();
    for f in formats.iter().filter(|f| f["vcodec"] != "none") {
        if let Some(h) = f["height"].as_u64().filter(|h| *h >= 144) {
            let extra = if f["acodec"] == "none" { audio } else { 0.0 };
            let total = size(f);
            let best = heights.entry(h).or_default();
            *best = best.max(if total > 0.0 { total + extra } else { 0.0 });
        }
    }
    let mut audio_languages: Vec<&str> = formats.iter().filter(|f| f["acodec"] != "none").filter_map(|f| f["language"].as_str()).filter(|l| is_language(l)).collect();
    audio_languages.sort_unstable();
    audio_languages.dedup();
    let names = |key: &str| v[key].as_object().map(|m| m.keys().filter(|k| is_language(k) && *k != "live_chat").cloned().collect::<Vec<_>>()).unwrap_or_default();
    // Las traducciones automáticas son cientos: solo se ofrecen las habituales.
    let automatic: Vec<String> = names("automatic_captions").into_iter().filter(|l| ["es", "en", "pt", "fr"].contains(&l.as_str()) || l.ends_with("-orig")).collect();

    serde_json::json!({
        "audioLanguages": audio_languages,
        "subtitles": names("subtitles"),
        "automaticSubtitles": automatic,
        "title": v["title"],
        "uploader": v["uploader"],
        "duration": duration,
        "thumbnail": v["thumbnail"],
        "qualities": heights.iter().rev().map(|(h, s)| serde_json::json!({ "height": h, "size": s })).collect::<Vec<_>>(),
    })
}

fn run(job: &Job, dir: &Path, generation: u64, url: &str, is_fallback: bool, subs: bool) -> Result<bool, String> {
    let ytdlp = find_tool("yt-dlp").ok_or(if cfg!(windows) { "Falta yt-dlp. Ejecuta 'Instalar componentes' desde el menú Inicio" } else { "Falta yt-dlp. Instálalo con: brew install yt-dlp ffmpeg deno" })?;
    if !(url.starts_with("http://") || url.starts_with("https://")) {
        return Err("Solo se admiten direcciones http y https".into());
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("No pude crear la carpeta: {e}"))?;
    let req = &job.req;
    // Con manifiestos y archivos sueltos el nombre útil es el de la página, no "master" o un código.
    let path = url.split(['?', '#']).next().unwrap_or("").to_ascii_lowercase();
    let raw = [".m3u8", ".mpd", ".mp4", ".webm", ".mkv", ".mov", ".m4a", ".mp3"].iter().any(|e| path.ends_with(e));
    let title = clean_title(&req.title);
    let mut base = if (raw || is_fallback) && !title.is_empty() {
        sanitize(&title).replace('%', "%%")
    } else {
        "%(title).150B".to_string()
    };
    if req.number > 0 {
        base = format!("{:02} - {base}", req.number);
    }
    // El video lleva la calidad en el nombre: "Título [1080p].mp4".
    let quality = if req.kind == "audio" { "" } else { "%(height& [{}p]|)s" };
    let cut = section(&req.start, &req.end)?;
    let clock = |s: f64| format!("{}m{:02}s", s as u64 / 60, s as u64 % 60);
    let trimmed = cut.map(|(a, b)| format!(" (recorte {}-{})", clock(a), b.map(clock).unwrap_or_else(|| "final".into()))).unwrap_or_default();
    let template = format!("{base}{quality}{trimmed}.%(ext)s");

    let mut cmd = base_command(&ytdlp);
    cmd.args(["--newline", "--progress", "--no-simulate", "--windows-filenames", "--embed-metadata", "--no-mtime"])
        .args(["-N", &crate::http::CONNECTIONS.load(Ordering::Relaxed).clamp(1, 16).to_string(), "--retries", "10", "--fragment-retries", "10"])
        .args(["--progress-template", "download:BJP|%(progress.downloaded_bytes)s|%(progress.total_bytes)s|%(progress.total_bytes_estimate)s|%(progress.speed)s"])
        .args(["--print", "before_dl:BJM|%(.{title,uploader,duration,height,thumbnail})j"])
        .args({
            let mut args = format_args(&req.kind, &req.quality);
            prefer_audio(&mut args, &req.audio_lang);
            args
        })
        .args(extra_args(req))
        .arg("-P")
        .arg(dir)
        .args(["-o", &template]);
    let limit = job.limit.load(Ordering::SeqCst);
    if limit > 0 {
        cmd.args(["--limit-rate", &limit.to_string()]);
    }
    if let Some((a, b)) = cut {
        let end = b.map(|b| b.to_string()).unwrap_or_else(|| "inf".into());
        cmd.args(["--download-sections", &format!("*{a}-{end}")]);
        job.info.lock().unwrap().message = "Recortando el fragmento...".into();
    }
    if req.kind == "transcript" {
        cmd.arg("--skip-download");
    }
    let langs = sub_languages(&req.subs);
    if subs && !langs.is_empty() {
        cmd.args(["--write-subs", "--write-auto-subs", "--sub-langs", &langs, "--convert-subs", "srt"]);
    }
    let _cookie_file = add_session(&mut cmd, req, &format!("{}", job.id))?;
    cmd.arg("--").arg(url).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());

    let mut child = hidden(&mut cmd).spawn().map_err(|e| format!("No pude iniciar yt-dlp: {e}"))?;
    let stdout = child.stdout.take().unwrap();
    let stderr = child.stderr.take().unwrap();

    std::thread::scope(|s| {
        let out = s.spawn(move || each_line(stdout, |l| parse_line(job, l, generation)));
        let err = s.spawn(move || {
            let mut last = String::new();
            each_line(stderr, |l| {
                if l.starts_with("ERROR") {
                    last = l.to_string();
                }
            });
            last
        });
        let status = loop {
            if !job.alive(generation) {
                kill_tree(child.id());
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            match child.try_wait() {
                Ok(Some(st)) => break Some(st),
                Ok(None) => std::thread::sleep(Duration::from_millis(150)),
                Err(_) => break None,
            }
        };
        let _ = out.join();
        let last = err.join().unwrap_or_default();
        match status {
            None => Ok(false),
            Some(st) if st.success() => Ok(true),
            Some(_) if last.is_empty() => Err("yt-dlp falló sin explicar por qué".into()),
            Some(_) => Err(explain(url, last)),
        }
    })
}

/// Mensajes de yt-dlp que despistan, cambiados por lo que la persona puede hacer.
fn explain(url: &str, error: String) -> String {
    let story = url::Url::parse(url).is_ok_and(|u| {
        u.host_str().is_some_and(|h| h.trim_start_matches("www.") == "instagram.com") && u.path().starts_with("/stories/")
    });
    if story && (error.contains("log in") || error.contains("unreachable")) {
        return crate::i18n::t("Instagram no deja leer historias desde la aplicación. Ábrela en tu navegador y usa «Guardar historia».").into();
    }
    error
}

fn each_line(r: impl Read, mut f: impl FnMut(&str)) {
    let mut reader = BufReader::new(r);
    let mut buf = Vec::new();
    loop {
        buf.clear();
        match reader.read_until(b'\n', &mut buf) {
            Ok(0) | Err(_) => break,
            Ok(_) => f(String::from_utf8_lossy(&buf).trim_end()),
        }
    }
}

fn parse_line(job: &Job, line: &str, generation: u64) {
    if !job.alive(generation) {
        return;
    }
    if let Some(rest) = line.strip_prefix("BJP|") {
        let v: Vec<f64> = rest.split('|').map(|x| x.parse().unwrap_or(0.0)).collect();
        if v.len() == 4 {
            job.done.store(v[0] as u64, Ordering::SeqCst);
            job.total.store(if v[1] > 0.0 { v[1] } else { v[2] } as u64, Ordering::SeqCst);
            let mut i = job.info.lock().unwrap();
            i.speed = v[3];
            i.message.clear();
        }
    } else if let Some(json) = line.strip_prefix("BJM|") {
        if let Ok(meta) = serde_json::from_str::<Meta>(json) {
            let mut i = job.info.lock().unwrap();
            if let Some(t) = &meta.title {
                i.name = t.clone();
            }
            i.meta = meta;
        }
    } else if line.starts_with("[download] Destination") && !job.req.start.is_empty() {
        job.info.lock().unwrap().message = "Recortando el fragmento...".into();
    } else if line.starts_with("[Merger]") || line.starts_with("[ExtractAudio]") {
        job.info.lock().unwrap().message = "Uniendo y convirtiendo...".into();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn el_error_de_una_historia_de_instagram_dice_que_hacer() {
        let e = "ERROR: [instagram:story] 1: You need to log in to access this content.".to_string();
        assert!(super::explain("https://www.instagram.com/stories/highlights/1/", e.clone()).contains("Guardar historia"));
        assert_eq!(super::explain("https://www.instagram.com/reels/abc/", e.clone()), e);
        assert_eq!(super::explain("https://instagram.com.malo.example/stories/a/1/", e.clone()), e);
    }

    use super::*;

    #[test]
    fn el_video_completo_lleva_su_transcripcion() {
        let dir = std::env::temp_dir().join(format!("dl-completo-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let video = dir.join("Charla [720p].mp4");
        std::fs::write(&video, b"x").unwrap();
        for (lang, text) in [("en", "hello"), ("es", "hola")] {
            std::fs::write(dir.join(format!("Charla [720p].{lang}.srt")), format!("1\n00:00:00,000 --> 00:00:01,000\n{text}\n")).unwrap();
        }
        let job = Job::new(1, Request { kind: "video".into(), quality: "completo".into(), subs: "es,en".into(), ..Default::default() });
        job.info.lock().unwrap().path = Some(video);
        add_transcript(&job, 0);
        assert_eq!(std::fs::read_to_string(dir.join("Charla [720p].txt")).unwrap(), "hola");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn audio_en_otro_idioma_con_respaldo() {
        let mut video = format_args("video", "720");
        prefer_audio(&mut video, "es");
        let f = video.iter().position(|a| a == "-f").unwrap() + 1;
        assert_eq!(video[f], "bv*[height<=720]+ba[language^=es]/bv*[height<=720]+ba/b[height<=720]/bv*+ba/b");
        let mut audio = format_args("audio", "flac");
        prefer_audio(&mut audio, "en");
        assert!(audio.contains(&"ba[language^=en]/ba/b".to_string()) && audio.contains(&"flac".to_string()));
        let mut same = format_args("video", "");
        prefer_audio(&mut same, "es]; rm");
        assert_eq!(same, format_args("video", ""));
    }

    #[test]
    fn opciones_extra_solo_cuando_se_piden() {
        let mut req = Request { kind: "audio".into(), ..Default::default() };
        assert!(extra_args(&req).is_empty());
        req.kind = "video".into();
        req.sponsorblock = true;
        req.embed_subs = true;
        assert!(!extra_args(&req).contains(&"--embed-subs"), "sin idiomas no hay nada que meter");
        req.subs = "es".into();
        assert!(extra_args(&req).contains(&"--embed-subs") && extra_args(&req).contains(&"--sponsorblock-remove"));
    }

    #[test]
    fn el_sondeo_informa_los_idiomas() {
        let json = serde_json::json!({ "title": "t", "duration": 10.0,
            "formats": [{ "acodec": "opus", "vcodec": "none", "language": "es" }, { "acodec": "opus", "vcodec": "none", "language": "en" }],
            "subtitles": { "es": [], "live_chat": [] }, "automatic_captions": { "en-orig": [], "zu": [] } });
        let info = summarize(&json);
        assert_eq!(info["audioLanguages"], serde_json::json!(["en", "es"]));
        assert_eq!(info["subtitles"], serde_json::json!(["es"]));
        assert_eq!(info["automaticSubtitles"], serde_json::json!(["en-orig"]));
    }
}
