//! Descarga directa con varias conexiones, reintentos y reanudación.
use crate::job::{Chunk, Job, Request};
use crate::util::*;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, RwLock};
use std::time::{Duration, Instant};
use url::Url;

/// Conexiones por archivo y proxy: se ajustan desde la configuración.
pub static AUTO: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);
pub static CONNECTIONS: AtomicUsize = AtomicUsize::new(8);
pub static PROXY: RwLock<String> = RwLock::new(String::new());
/// Evita que dos descargas simultáneas elijan el mismo nombre de archivo.
static NAMES: Mutex<()> = Mutex::new(());

fn agent() -> ureq::Agent {
    let mut builder = ureq::AgentBuilder::new();
    let proxy = PROXY.read().unwrap().clone();
    // Con un proxy mal escrito no se sale en directo: se usa uno que falla.
    if !proxy.is_empty() {
        let fallback = || ureq::Proxy::new("127.0.0.1:1").unwrap();
        builder = builder.proxy(ureq::Proxy::new(&proxy).unwrap_or_else(|_| fallback()));
    }
    builder
        .redirects(0) // se siguen a mano para no filtrar cookies a otro dominio
        .timeout_connect(Duration::from_secs(20))
        .timeout_read(Duration::from_secs(30))
        .build()
}

/// Lee una dirección pública y fija (modelos), siguiendo redirecciones y respetando el proxy.
pub fn get_public(url: &str) -> Result<Box<dyn Read + Send + Sync>, String> {
    let mut url = Url::parse(url).map_err(|e| e.to_string())?;
    for _ in 0..8 {
        let response = agent().get(url.as_str()).call().map_err(|e| e.to_string())?;
        if !(300..400).contains(&response.status()) {
            return Ok(response.into_reader());
        }
        url = url.join(response.header("location").ok_or("Redirección sin destino")?).map_err(|e| e.to_string())?;
        if url.scheme() != "https" {
            return Err("Redirección no segura".into());
        }
    }
    Err("Demasiadas redirecciones".into())
}

/// ¿Corresponde esta cookie a este destino? Dominio, ruta (RFC 6265), transporte y vigencia.
pub fn cookie_applies(c: &crate::job::Cookie, url: &Url) -> bool {
    let host = url.host_str().unwrap_or("");
    let d = c.domain.trim_start_matches('.');
    let domain_ok = host == d || (!c.host_only && host.ends_with(&format!(".{d}")));
    let path = url.path();
    let path_ok = path == c.path || (path.starts_with(&c.path) && (c.path.ends_with('/') || path[c.path.len()..].starts_with('/')));
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |t| t.as_secs_f64());
    domain_ok && path_ok && c.expiration_date.is_none_or(|t| t > now) && (!c.secure || url.scheme() == "https")
}

pub fn cookie_header(req: &Request, url: &Url) -> String {
    req.cookies
        .iter()
        .filter(|c| cookie_applies(c, url))
        .map(|c| format!("{}={}", c.name, c.value))
        .collect::<Vec<_>>()
        .join("; ")
}

fn get(agent: &ureq::Agent, req: &Request, start: &str, range: Option<(u64, u64)>) -> Result<(ureq::Response, Url), String> {
    let mut url = Url::parse(start).map_err(|e| format!("URL no válida: {e}"))?;
    for _ in 0..10 {
        if !matches!(url.scheme(), "http" | "https") {
            return Err("Solo se admiten direcciones http y https".into());
        }
        if req.agent || req.public_only {
            crate::security::public_url(&url)?;
        }
        let mut r = agent.get(url.as_str()).set("Accept", "*/*").set("Accept-Encoding", "identity");
        if !req.user_agent.is_empty() {
            r = r.set("User-Agent", &req.user_agent);
        }
        if let Some(referer) = crate::util::referer_for(&req.referer, url.as_str()) {
            r = r.set("Referer", &referer);
        }
        let c = cookie_header(req, &url);
        if !c.is_empty() {
            r = r.set("Cookie", &c);
        }
        if let Some((a, b)) = range {
            r = r.set("Range", &format!("bytes={a}-{b}"));
        }
        let resp = match r.call() {
            Ok(x) => x,
            Err(ureq::Error::Status(code, _)) => return Err(format!("El servidor respondió {code}")),
            Err(e) => return Err(format!("Error de red: {}", e.kind())),
        };
        if (300..400).contains(&resp.status()) {
            let loc = resp.header("Location").ok_or("Redirección sin destino")?;
            url = url.join(loc).map_err(|e| e.to_string())?;
            continue;
        }
        return Ok((resp, url));
    }
    Err("Demasiadas redirecciones".into())
}

/// Trae un trozo de un archivo remoto: los bytes pedidos y el tamaño total.
pub fn range(req: &Request, from: u64, to: u64) -> Result<(Vec<u8>, u64), String> {
    let (resp, _) = get(&agent(), req, &req.url, Some((from, to)))?;
    let total = (resp.status() == 206).then(|| range_total(&resp)).flatten().ok_or("El servidor no permite leer el archivo por partes")?;
    let mut data = Vec::new();
    resp.into_reader().take(to - from + 1).read_to_end(&mut data).map_err(|e| e.to_string())?;
    Ok((data, total))
}

/// Descarga una página HTML. Devuelve el texto y la dirección final; None si ya no existe (404 o 410).
pub fn page(req: &Request) -> Result<Option<(String, Url)>, String> {
    match get(&agent(), req, &req.url, None) {
        Ok((resp, url)) => {
            let mut data = Vec::new();
            resp.into_reader().take(5 << 20).read_to_end(&mut data).map_err(|e| e.to_string())?;
            Ok(Some((String::from_utf8_lossy(&data).into_owned(), url)))
        }
        Err(e) if e.ends_with(" 404") || e.ends_with(" 410") => Ok(None),
        Err(e) => Err(e),
    }
}

fn name_from(req: &Request, resp: &ureq::Response, url: &Url) -> String {
    let disposition = resp.header("Content-Disposition").and_then(|d| {
        let parts: Vec<&str> = d.split(';').map(str::trim).collect();
        parts
            .iter()
            .find_map(|p| p.strip_prefix("filename*=").and_then(|v| v.split("''").nth(1)).map(percent_decode))
            .or_else(|| parts.iter().find_map(|p| p.strip_prefix("filename=")).map(|v| v.trim_matches('"').to_string()))
    });
    let from_url = url
        .path_segments()
        .and_then(|mut s| s.next_back().map(percent_decode))
        .filter(|s| !s.is_empty());
    let mut name = if !req.filename.is_empty() {
        req.filename.clone()
    } else {
        disposition.or(from_url).unwrap_or_else(|| "descarga".into())
    };
    name = sanitize(&name);
    if Path::new(&name).extension().is_none() {
        let ext = match resp.content_type() {
            "image/jpeg" => "jpg",
            "image/png" => "png",
            "image/webp" => "webp",
            "image/gif" => "gif",
            "image/svg+xml" => "svg",
            "image/avif" => "avif",
            "video/mp4" => "mp4",
            "video/webm" => "webm",
            "audio/mpeg" => "mp3",
            "audio/mp4" => "m4a",
            "audio/ogg" => "ogg",
            "application/pdf" => "pdf",
            "text/plain" => "txt",
            _ => "",
        };
        if !ext.is_empty() {
            name = format!("{name}.{ext}");
        }
    }
    name
}

struct Speed {
    at: Instant,
    bytes: u64,
}

fn tick(job: &Job, s: &mut Speed) {
    let dt = s.at.elapsed().as_secs_f64();
    if dt >= 0.5 {
        let now = job.done.load(Ordering::Relaxed);
        job.info.lock().unwrap().speed = now.saturating_sub(s.bytes) as f64 / dt;
        s.at = Instant::now();
        s.bytes = now;
    }
}

/// Sin ETag fuerte ni fecha no se puede saber si es el mismo archivo: se empieza de nuevo.
fn same_version(saved: &str, current: &str) -> bool {
    !saved.is_empty() && !saved.starts_with("W/") && saved == current
}

/// El rango recibido tiene que empezar donde se pidió.
fn starts_at(content_range: Option<&str>, pos: u64) -> bool {
    content_range.and_then(|r| r.strip_prefix("bytes ")?.split('-').next()?.trim().parse::<u64>().ok()) == Some(pos)
}

/// Devuelve Ok(true) si terminó, Ok(false) si se pausó o canceló.
pub fn download(job: &Job, dir: &Path, generation: u64) -> Result<bool, String> {
    let agent = agent();
    let req = &job.req;

    // ¿Reanudación? Solo si el archivo del servidor sigue siendo el mismo.
    let (saved_path, saved_chunks, saved_validator) = {
        let i = job.info.lock().unwrap();
        (i.path.clone(), i.chunks.clone(), i.validator.clone())
    };
    let resumable = match &saved_path {
        Some(p) if !saved_chunks.is_empty() && part_path(p).exists() => {
            let (resp, _) = get(&agent, req, &req.url, Some((0, 0)))?;
            let same_size = range_total(&resp) == Some(job.total.load(Ordering::SeqCst));
            same_size && same_version(&saved_validator, &validator(&resp))
        }
        _ => false,
    };
    let (path, chunks, final_url) = match saved_path {
        Some(p) if resumable => (p, saved_chunks, req.url.clone()),
        old => {
            let changed = old.is_some() && !saved_chunks.is_empty();
            if let Some(p) = old {
                let _ = std::fs::remove_file(part_path(&p));
            }
            // Algunos servidores rechazan Range: se reintenta sin él.
            let (resp, url) = get(&agent, req, &req.url, Some((0, 0))).or_else(|_| get(&agent, req, &req.url, None))?;
            let name = name_from(req, &resp, &url);
            // Los grupos con carpeta propia se dejan juntos.
            let dir = if job.by_type.load(Ordering::SeqCst) && req.folder.trim().is_empty() {
                dir.join(crate::util::category(&name))
            } else {
                dir.to_path_buf()
            };
            std::fs::create_dir_all(&dir).map_err(|e| format!("No pude crear la carpeta: {e}"))?;
            let path = {
                let _names = NAMES.lock().unwrap();
                let path = unique_path(&dir, &name);
                File::create(part_path(&path)).map_err(|e| format!("No pude crear el archivo: {e}"))?;
                path
            };
            {
                let mut i = job.info.lock().unwrap();
                i.name = path.file_name().unwrap().to_string_lossy().into_owned();
                i.path = Some(path.clone());
                i.chunks.clear();
                i.validator = validator(&resp);
                if changed {
                    i.message = "El archivo cambió en el servidor: se empezó de nuevo".into();
                }
            }
            job.done.store(0, Ordering::SeqCst);
            let total = (resp.status() == 206)
                .then(|| range_total(&resp))
                .flatten()
                .filter(|t| *t > 0);
            match total {
                Some(total) => {
                    job.total.store(total, Ordering::SeqCst);
                    let size = (total / 64).max(1 << 20);
                    let chunks: Vec<Chunk> = (0..total.div_ceil(size))
                        .map(|i| Chunk { pos: i * size, end: ((i + 1) * size).min(total) })
                        .collect();
                    let f = File::create(part_path(&path)).map_err(|e| e.to_string())?;
                    f.set_len(total).map_err(|e| format!("Sin espacio en disco: {e}"))?;
                    job.info.lock().unwrap().chunks = chunks.clone();
                    (path, chunks, url.to_string())
                }
                None => {
                    // Sin soporte de rangos (o archivo vacío): una sola conexión.
                    let resp = if resp.status() == 206 { get(&agent, req, &req.url, None)?.0 } else { resp };
                    return single(job, resp, &path, generation);
                }
            }
        }
    };

    let total = job.total.load(Ordering::SeqCst);
    let remaining: u64 = chunks.iter().map(|c| c.end - c.pos).sum();
    job.done.store(total - remaining, Ordering::SeqCst);

    // Cola que puede crecer: quien se queda sin trabajo parte en dos el tramo más atrasado.
    let queue = Mutex::new((0usize, chunks.into_iter().map(|c| Arc::new(Mutex::new(c))).collect::<Vec<_>>()));
    let error = Mutex::new(String::new());
    let part = part_path(&path);
    let finished = AtomicUsize::new(0);
    // En automático se empieza con 4 y se suman mientras la velocidad siga subiendo.
    let auto = AUTO.load(Ordering::Relaxed);
    let wanted = if auto { 4 } else { CONNECTIONS.load(Ordering::Relaxed).clamp(1, 16) };
    let mut workers = wanted.min(remaining.div_ceil(MIN_SPLIT).max(1) as usize);
    let pending = |queue: &Mutex<(usize, Vec<Arc<Mutex<Chunk>>>)>| -> Vec<Chunk> {
        queue.lock().unwrap().1.iter().map(|c| *c.lock().unwrap()).filter(|c| c.pos < c.end).collect()
    };
    // Sin forzar los datos al disco, un apagón dejaría anotado algo que nunca se escribió.
    let sync = OpenOptions::new().write(true).open(&part).map_err(|e| e.to_string())?;
    sync.sync_all().map_err(|e| e.to_string())?;

    std::thread::scope(|s| {
        let worker = || {
            let run = || -> Result<(), String> {
                let mut file = OpenOptions::new().write(true).open(&part).map_err(|e| e.to_string())?;
                while let Some(cell) = take_work(&queue) {
                    let mut tries = 0;
                    loop {
                        let c = *cell.lock().unwrap();
                        if c.pos >= c.end || !job.alive(generation) {
                            break;
                        }
                        if let Err(e) = fetch_chunk(job, &agent, &final_url, &cell, &mut file, generation) {
                            tries += 1;
                            if tries > 5 {
                                return Err(e);
                            }
                            std::thread::sleep(Duration::from_millis(500 * tries));
                        }
                    }
                    if !job.alive(generation) {
                        break;
                    }
                }
                Ok(())
            };
            if let Err(e) = run() {
                // Si el servidor limita conexiones, los demás hilos siguen.
                *error.lock().unwrap() = e;
            }
            finished.fetch_add(1, Ordering::SeqCst);
        };
        for _ in 0..workers {
            s.spawn(worker);
        }
        let mut speed = Speed { at: Instant::now(), bytes: job.done.load(Ordering::Relaxed) };
        let mut saved = Instant::now();
        let (mut probe, mut mark, mut best) = (Instant::now(), job.done.load(Ordering::Relaxed), 0u64);
        while finished.load(Ordering::SeqCst) < workers {
            std::thread::sleep(Duration::from_millis(100));
            tick(job, &mut speed);
            if auto && workers < 16 && probe.elapsed() >= Duration::from_secs(2) {
                let now = job.done.load(Ordering::Relaxed);
                let rate = now.saturating_sub(mark) / 2;
                (probe, mark) = (Instant::now(), now);
                // Si el servidor ya rechazó alguna, no se insiste.
                if rate > best + best / 10 && error.lock().unwrap().is_empty() {
                    best = rate;
                    for _ in 0..2.min(16 - workers) {
                        s.spawn(worker);
                        workers += 1;
                    }
                }
            }
            // El historial solo recibe avance que ya está en el disco.
            if job.alive(generation) && saved.elapsed() >= Duration::from_secs(1) {
                saved = Instant::now();
                let now = pending(&queue);
                if sync.sync_data().is_ok() {
                    job.info.lock().unwrap().chunks = now;
                }
            }
        }
    });

    let mut left = pending(&queue);
    // Segunda pasada secuencial para lo que quedó sin hacer.
    if !left.is_empty() && job.alive(generation) {
        let mut file = OpenOptions::new().write(true).open(&part).map_err(|e| e.to_string())?;
        for c in left.iter_mut() {
            let cell = Mutex::new(*c);
            let mut tries = 0;
            while cell.lock().unwrap().pos < c.end && job.alive(generation) {
                if let Err(e) = fetch_chunk(job, &agent, &final_url, &cell, &mut file, generation) {
                    tries += 1;
                    if tries > 3 {
                        job.info.lock().unwrap().chunks = left.clone();
                        return Err(e);
                    }
                    std::thread::sleep(Duration::from_secs(tries));
                }
            }
            *c = *cell.lock().unwrap();
        }
        left.retain(|c| c.pos < c.end);
    }
    sync.sync_all().map_err(|e| format!("No pude guardar en el disco: {e}"))?;
    job.info.lock().unwrap().chunks = left.clone();
    if !job.alive(generation) {
        return Ok(false);
    }
    if !left.is_empty() {
        return Err(error.into_inner().unwrap());
    }
    finish(job, &part, &path)?;
    Ok(true)
}

pub fn sha256_file(path: &Path) -> std::io::Result<String> {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    let mut file = File::open(path)?;
    let mut buf = vec![0u8; 256 * 1024];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
    }
    Ok(hash.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

const NO_RESUME: &str = "Este servidor no permite reanudar: si se corta, empezará de nuevo";

/// Tamaño mínimo de cada mitad al repartir de nuevo un tramo.
const MIN_SPLIT: u64 = 1 << 20;

/// El siguiente tramo pendiente; si no quedan, la segunda mitad del que más le falta.
fn take_work(queue: &Mutex<(usize, Vec<Arc<Mutex<Chunk>>>)>) -> Option<Arc<Mutex<Chunk>>> {
    let mut q = queue.lock().unwrap();
    if let Some(cell) = q.1.get(q.0).cloned() {
        q.0 += 1;
        return Some(cell);
    }
    let slowest = q.1.iter().max_by_key(|c| { let c = c.lock().unwrap(); c.end - c.pos })?.clone();
    let half = {
        let mut c = slowest.lock().unwrap();
        let left = c.end - c.pos;
        if left < 2 * MIN_SPLIT {
            return None;
        }
        let middle = c.pos + left / 2;
        let half = Arc::new(Mutex::new(Chunk { pos: middle, end: c.end }));
        c.end = middle;
        half
    };
    q.1.push(half.clone());
    q.0 = q.1.len();
    Some(half)
}

/// Comprueba la huella antes de dar el archivo por bueno.
fn finish(job: &Job, part: &Path, path: &Path) -> Result<(), String> {
    let expected = job.req.sha256.trim();
    if !expected.is_empty() {
        job.info.lock().unwrap().message = "Verificando SHA-256...".into();
        let real = sha256_file(part).map_err(|e| e.to_string())?;
        if !real.eq_ignore_ascii_case(expected) {
            let _ = std::fs::remove_file(part);
            job.info.lock().unwrap().chunks.clear();
            return Err("El SHA-256 no coincide: el archivo está dañado o no es el esperado. Se descartó".into());
        }
    }
    std::fs::rename(part, path).map_err(|e| e.to_string())?;
    mark_downloaded(path);
    Ok(())
}

fn range_total(resp: &ureq::Response) -> Option<u64> {
    resp.header("Content-Range").and_then(|r| r.rsplit('/').next()?.parse().ok())
}

/// Huella del archivo en el servidor, para no mezclar dos versiones al reanudar.
fn validator(resp: &ureq::Response) -> String {
    resp.header("ETag").or_else(|| resp.header("Last-Modified")).unwrap_or("").to_string()
}

/// Igual que el navegador: el sistema sabe que vino de Internet y avisa antes de ejecutarlo.
fn mark_downloaded(path: &Path) {
    #[cfg(windows)]
    {
        let mut stream = path.as_os_str().to_owned();
        stream.push(":Zone.Identifier");
        let _ = std::fs::write(stream, "[ZoneTransfer]\r\nZoneId=3\r\n");
    }
    #[cfg(target_os = "macos")]
    {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let value = format!("0081;{now:x};Descargalo;");
        let _ = std::process::Command::new("/usr/bin/xattr").args(["-w", "com.apple.quarantine", &value]).arg(path).output();
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    let _ = path;
}

fn fetch_chunk(job: &Job, agent: &ureq::Agent, url: &str, cell: &Mutex<Chunk>, file: &mut File, generation: u64) -> Result<(), String> {
    let c = *cell.lock().unwrap();
    let (resp, _) = get(agent, &job.req, url, Some((c.pos, c.end - 1)))?;
    if resp.status() != 206 {
        return Err("El servidor dejó de aceptar descargas por partes".into());
    }
    if !starts_at(resp.header("Content-Range"), c.pos) {
        return Err("El servidor devolvió una parte distinta de la pedida".into());
    }
    let expected = job.info.lock().unwrap().validator.clone();
    if !expected.is_empty() && !validator(&resp).is_empty() && validator(&resp) != expected {
        return Err("El archivo cambió en el servidor mientras se descargaba".into());
    }
    file.seek(SeekFrom::Start(c.pos)).map_err(|e| e.to_string())?;
    let mut body = resp.into_reader().take(c.end - c.pos);
    let mut buf = vec![0u8; 64 * 1024];
    while job.alive(generation) {
        let n = body.read(&mut buf).map_err(|e| format!("Conexión cortada: {e}"))?;
        if n == 0 {
            if cell.lock().unwrap().pos < c.end {
                return Err("Conexión cortada".into());
            }
            break;
        }
        // El final puede haberse acortado porque otra conexión tomó la segunda mitad.
        let (n, complete) = {
            let mut c = cell.lock().unwrap();
            let n = n.min((c.end - c.pos) as usize);
            file.write_all(&buf[..n]).map_err(|e| format!("No pude escribir: {e}"))?;
            c.pos += n as u64;
            (n, c.pos >= c.end)
        };
        job.done.fetch_add(n as u64, Ordering::Relaxed);
        job.throttle(n);
        if complete {
            break;
        }
    }
    Ok(())
}

fn single(job: &Job, resp: ureq::Response, path: &Path, generation: u64) -> Result<bool, String> {
    let expected = resp.header("Content-Length").and_then(|v| v.parse::<u64>().ok());
    job.total.store(expected.unwrap_or(0), Ordering::SeqCst);
    let part = part_path(path);
    let mut file = File::create(&part).map_err(|e| e.to_string())?;
    let mut body = resp.into_reader();
    let mut buf = vec![0u8; 64 * 1024];
    let mut speed = Speed { at: Instant::now(), bytes: 0 };
    job.info.lock().unwrap().message = NO_RESUME.into();
    loop {
        if !job.alive(generation) {
            drop(file);
            let _ = std::fs::remove_file(&part);
            return Ok(false);
        }
        let n = body.read(&mut buf).map_err(|e| format!("Conexión cortada: {e}"))?;
        if n == 0 {
            break;
        }
        file.write_all(&buf[..n]).map_err(|e| format!("No pude escribir: {e}"))?;
        job.done.fetch_add(n as u64, Ordering::Relaxed);
        job.throttle(n);
        tick(job, &mut speed);
    }
    if expected.is_some_and(|e| e != job.done.load(Ordering::SeqCst)) {
        return Err("La descarga quedó incompleta".into());
    }
    job.info.lock().unwrap().message.clear();
    file.sync_all().map_err(|e| format!("No pude guardar en el disco: {e}"))?;
    drop(file);
    finish(job, &part, path)?;
    Ok(true)
}

/// Descarga una imagen pequeña y la reduce para mostrarla en la lista.
pub fn thumbnail(req: &Request, url: &str) -> Option<crate::job::Thumb> {
    let (resp, _) = get(&agent(), req, url, None).ok()?;
    let mut data = Vec::new();
    resp.into_reader().take(6 << 20).read_to_end(&mut data).ok()?;
    decode(&data)
}

pub fn decode(data: &[u8]) -> Option<crate::job::Thumb> {
    let mut reader = image::ImageReader::new(std::io::Cursor::new(data)).with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(128 << 20);
    reader.limits(limits);
    let img = reader.decode().ok()?.resize_to_fill(224, 126, image::imageops::FilterType::Triangle).to_rgba8();
    Some(std::sync::Arc::new((224, 126, img.into_raw())))
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    #[test]
    fn no_se_mezclan_versiones() {
        assert!(same_version("\"a1\"", "\"a1\""));
        assert!(!same_version("", "") && !same_version("W/\"a\"", "W/\"a\"") && !same_version("\"a\"", "\"b\""));
        assert!(starts_at(Some("bytes 10-19/100"), 10) && !starts_at(Some("bytes 0-9/100"), 10) && !starts_at(None, 0));
    }

    #[test]
    fn la_cookie_respeta_ruta_y_vigencia() {
        let mut c = crate::job::Cookie { domain: "a.pe".into(), path: "/curso".into(), name: "s".into(), value: "1".into(), ..Default::default() };
        let url = |u| Url::parse(u).unwrap();
        assert!(cookie_applies(&c, &url("https://a.pe/curso/1")));
        assert!(!cookie_applies(&c, &url("https://a.pe/cursos")));
        c.expiration_date = Some(1.0);
        assert!(!cookie_applies(&c, &url("https://a.pe/curso")));
    }
    use crate::job::Job;
    use std::sync::Arc;

    /// Servidor local con soporte de rangos; su contenido se puede cambiar.
    pub(crate) fn serve(data: Arc<Mutex<(Vec<u8>, &'static str)>>) -> String {
        let server = tiny_http::Server::http("127.0.0.1:0").unwrap();
        let url = format!("http://{}/dato.bin", server.server_addr().to_ip().unwrap());
        std::thread::spawn(move || {
            for req in server.incoming_requests() {
                let (body, tag) = data.lock().unwrap().clone();
                let range = req.headers().iter().find(|h| h.field.equiv("Range")).map(|h| h.value.as_str().to_string());
                let header = |k: &str, v: &str| tiny_http::Header::from_bytes(k.as_bytes(), v.as_bytes()).unwrap();
                let (a, b) = range
                    .and_then(|r| {
                        let (a, b) = r.strip_prefix("bytes=")?.split_once('-')?;
                        Some((a.parse::<usize>().ok()?, b.parse::<usize>().ok()?.min(body.len() - 1)))
                    })
                    .unwrap_or((0, body.len() - 1));
                let response = tiny_http::Response::from_data(body[a..=b].to_vec())
                    .with_status_code(206)
                    .with_header(header("Content-Range", &format!("bytes {a}-{b}/{}", body.len())))
                    .with_header(header("ETag", tag));
                let _ = req.respond(response);
            }
        });
        url
    }

    fn folder(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("dl-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn si_el_archivo_cambio_empieza_de_nuevo() {
        let data = Arc::new(Mutex::new((vec![1u8; 3_000_000], "\"a\"")));
        let url = serve(data.clone());
        let dir = folder("cambio");
        std::fs::create_dir_all(&dir).unwrap();
        let job = Job::new(1, Request { kind: "direct".into(), url, ..Default::default() });
        // Simula una descarga a medias de la versión anterior.
        let path = dir.join("dato.bin");
        std::fs::write(part_path(&path), vec![1u8; 3_000_000]).unwrap();
        job.total.store(3_000_000, Ordering::SeqCst);
        {
            let mut i = job.info.lock().unwrap();
            i.path = Some(path.clone());
            i.validator = "\"a\"".into();
            i.chunks = vec![Chunk { pos: 2_000_000, end: 3_000_000 }];
        }
        *data.lock().unwrap() = (vec![2u8; 3_000_000], "\"b\"");
        assert!(download(&job, &dir, 0).unwrap());
        assert!(std::fs::read(&path).unwrap() == vec![2u8; 3_000_000]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn repartir_de_nuevo_no_pierde_ni_repite_bytes() {
        let queue = Mutex::new((0, vec![Arc::new(Mutex::new(Chunk { pos: 0, end: 10 << 20 }))]));
        let mut taken = Vec::new();
        while let Some(c) = take_work(&queue) {
            taken.push(c);
        }
        let mut ranges: Vec<(u64, u64)> = taken.iter().map(|c| { let c = c.lock().unwrap(); (c.pos, c.end) }).collect();
        ranges.sort();
        assert!(ranges.len() > 4);
        assert_eq!((ranges[0].0, ranges.last().unwrap().1), (0, 10 << 20));
        assert!(ranges.windows(2).all(|w| w[0].1 == w[1].0));
        assert!(ranges.iter().all(|r| r.1 - r.0 >= MIN_SPLIT));
    }

    #[test]
    fn con_reparto_el_archivo_llega_identico() {
        let body: Vec<u8> = (0..9_500_000u32).map(|i| (i.wrapping_mul(2654435761) >> 13) as u8).collect();
        let url = serve(Arc::new(Mutex::new((body.clone(), "\"r\""))));
        let dir = folder("reparto");
        let job = Job::new(1, Request { kind: "direct".into(), url, ..Default::default() });
        assert_eq!(download(&job, &dir, 0), Ok(true));
        let path = job.info.lock().unwrap().path.clone().unwrap();
        assert!(std::fs::read(path).unwrap() == body);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn huella_correcta_e_incorrecta() {
        let url = serve(Arc::new(Mutex::new((b"abc".to_vec(), "\"h\""))));
        let dir = folder("huella");
        let good = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        let job = Job::new(1, Request { kind: "direct".into(), url: url.clone(), sha256: good.to_uppercase(), ..Default::default() });
        assert!(download(&job, &dir, 0).unwrap());
        let job = Job::new(2, Request { kind: "direct".into(), url, sha256: "0".repeat(64), ..Default::default() });
        assert!(download(&job, &dir, 0).unwrap_err().contains("no coincide"));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn dos_descargas_con_el_mismo_nombre_no_se_pisan() {
        let url = serve(Arc::new(Mutex::new((vec![7u8; 2_500_000], "\"c\""))));
        let dir = folder("nombres");
        std::thread::scope(|s| {
            for id in 0..6 {
                let (url, dir) = (url.clone(), &dir);
                s.spawn(move || {
                    let job = Job::new(id, Request { kind: "direct".into(), url, ..Default::default() });
                    assert!(download(&job, dir, 0).unwrap());
                });
            }
        });
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 6);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
