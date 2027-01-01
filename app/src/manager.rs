//! Cola de descargas y configuración.
use crate::job::*;
use crate::{history, http, util, ytdlp};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
pub struct Config {
    pub folder: PathBuf,
    pub parallel: usize,
    pub auto_update: bool,
    /// Límite de velocidad por descarga en KB/s; 0 = sin límite.
    pub speed_limit: u64,
    /// Separar en Videos, Audio, Imagenes, Documentos...
    pub by_type: bool,
    /// Conexiones simultáneas por archivo directo (1 a 16).
    pub connections: usize,
    pub auto_connections: bool,
    /// "http://usuario:clave@host:puerto" o "socks5://host:puerto"; vacío = sin proxy.
    pub proxy: String,
    /// Avisar cuando se copie un enlace descargable.
    pub clipboard: bool,
    /// Permitir órdenes de agentes de IA (MCP).
    pub agents: bool,
    /// Guardar cifradas las cookies de lo que falta por terminar.
    pub remember_session: bool,
    /// Cerrar la ventana deja la aplicación en la bandeja.
    pub tray_close: bool,
    /// Control desde el teléfono en la red local.
    pub phone: bool,
    /// "system" | "light" | "dark"
    pub theme: String,
    /// "simple" o "completa": cómo se ve la ventana principal.
    pub view: String,
    /// "es" | "en" | "" (el del sistema)
    pub language: String,
    /// Ya se mostró la bienvenida.
    pub welcomed: bool,
    /// "both" | "bar" | "numbers"
    pub trim_style: String,
    /// Seguir compartiendo los torrents al terminar (y mientras bajan).
    pub torrent_seed: bool,
    pub private_folder: PathBuf,
    /// "sal$huella" del PIN; vacío = las privadas solo se ocultan.
    pub private_pin: String,
    /// Al abrir, seguir lo que se quedó a medias.
    pub auto_resume: bool,
    /// Versión de los valores por defecto ya aplicados.
    pub defaults: u8,
}

impl Default for Config {
    fn default() -> Self {
        let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).unwrap_or_default();
        Config { folder: PathBuf::from(home).join("Downloads").join("Descargalo"), parallel: 3, auto_update: true, speed_limit: 0, by_type: false, connections: 8, auto_connections: true, proxy: String::new(), clipboard: false, agents: false, remember_session: true, tray_close: true, phone: false, theme: "dark".into(), view: "simple".into(), language: String::new(), welcomed: false, trim_style: "both".into(), torrent_seed: false, private_folder: PathBuf::from(std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).unwrap_or_default()).join("Downloads").join("Descargalo Privado"), private_pin: String::new(), auto_resume: true, defaults: 0 }
    }
}

pub fn config_path() -> PathBuf {
    let base = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(|| {
        let home = PathBuf::from(std::env::var_os("HOME").unwrap_or_default());
        if cfg!(target_os = "macos") {
            home.join("Library").join("Application Support")
        } else {
            home.join(".config")
        }
    });
    base.join("Descargalo").join("config.json")
}

/// Trae la configuración y el historial de cuando la aplicación se llamaba Bajador.
fn migrate(new: &std::path::Path) {
    let Some(dir) = new.parent() else { return };
    let old = dir.with_file_name("Bajador");
    for name in ["config.json", "historial.json"] {
        let (from, to) = (old.join(name), dir.join(name));
        if from.is_file() && !to.exists() && std::fs::create_dir_all(dir).is_ok() {
            let _ = std::fs::copy(from, to);
        }
    }
}

/// La carpeta predeterminada anterior pasa a la nueva; una elegida por la persona se respeta.
/// El historial guarda rutas completas, así que lo ya descargado se sigue abriendo.
fn renamed_folder(mut config: Config) -> Config {
    let new = Config::default().folder;
    if config.folder == new.with_file_name("Bajador") {
        config.folder = new;
    }
    config
}

/// Quien venía de "como el sistema" sin elegirlo pasa a oscuro una sola vez.
fn new_defaults(mut config: Config) -> Config {
    if config.defaults < 1 {
        if config.theme == "system" {
            config.theme = "dark".into();
        }
        config.defaults = 1;
    }
    config
}

/// Segundos antes de reintentar, o `None` si repetir no va a arreglar nada.
fn retry_after(error: &str, attempt: u32) -> Option<u64> {
    let network = ["Error de red", "Conexión cortada", "getaddrinfo", "urlopen error", "timed out", "Connection reset"].iter().any(|k| error.contains(k));
    let busy = ["respondió 429", "respondió 500", "respondió 502", "respondió 503", "respondió 504"].iter().any(|k| error.contains(k));
    // La red se espera alrededor de un día; un servidor saturado, unos minutos.
    let limit = if network { 1500 } else if busy { 8 } else { 0 };
    (attempt <= limit).then(|| (5u64 << (attempt - 1).min(4)).min(60))
}

/// Una descarga fallida a medias que este enlace nuevo de la misma página puede continuar.
fn expired_link_of(old: &Job, new: &Request) -> bool {
    let file = |u: &str| u.split(['?', '#']).next().unwrap_or("").rsplit('/').next().unwrap_or("").to_string();
    old.state() == FAILED
        && old.req.kind == "direct"
        && new.kind == "direct"
        && !new.referer.is_empty()
        && old.req.referer == new.referer
        && old.req.agent == new.agent
        && old.private.load(Ordering::SeqCst) == new.private
        && old.req.sha256 == new.sha256
        && file(&old.req.url) == file(&new.url)
        && !old.info.lock().unwrap().chunks.is_empty()
}

pub struct Manager {
    pub jobs: Mutex<Vec<Arc<Job>>>,
    pub config: Mutex<Config>,
    next_id: AtomicU64,
    /// Lo registra la interfaz para redibujarse y venir al frente.
    pub on_new: Mutex<Option<Box<dyn Fn() + Send>>>,
    pub installer: Mutex<crate::components::Installer>,
    pub updater: Mutex<crate::update::Updater>,
    /// Hasta esta hora la cola no arranca. No se guarda al cerrar.
    pub start_at: Mutex<Option<chrono::DateTime<chrono::Local>>>,
    pub watches: Mutex<Vec<crate::watch::Watch>>,
    pub on_show: Mutex<Option<Box<dyn Fn() + Send>>>,
    /// Lo que la extensión pidió mostrar en la ventana: (vista, petición).
    pub show: Mutex<Option<(String, Request)>>,
}

impl Manager {
    pub fn new() -> Arc<Manager> {
        migrate(&config_path());
        let config = history::read_json(&config_path())
            .map(renamed_folder)
            .map(new_defaults)
            .unwrap_or_else(|| new_defaults(Config::default()));
        let (jobs, next) = history::load();
        let manager = Arc::new(Manager {
            jobs: Mutex::new(jobs),
            config: Mutex::new(config),
            next_id: AtomicU64::new(next),
            on_new: Mutex::new(None),
            updater: Mutex::new(Default::default()),
            installer: Default::default(),
            start_at: Mutex::new(None),
            watches: Mutex::new(crate::watch::load()),
            show: Mutex::new(None),
            on_show: Mutex::new(None),
        });
        manager.apply_network();
        manager.resume_interrupted();
        manager.repair_recordings();
        ytdlp::clean_temporary();
        history::autosave(manager.clone());
        let timer = manager.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
            timer.release_if_due(chrono::Local::now());
        });
        manager
    }

    pub fn apply_network(&self) {
        let c = self.config.lock().unwrap();
        http::CONNECTIONS.store(c.connections, Ordering::Relaxed);
        http::AUTO.store(c.auto_connections, Ordering::Relaxed);
        crate::torrent::SEED.store(c.torrent_seed, Ordering::SeqCst);
        *http::PROXY.write().unwrap() = c.proxy.trim().to_string();
    }

    pub fn save_history(&self) {
        let remember = self.config.lock().unwrap().remember_session;
        history::save(&self.jobs.lock().unwrap(), self.next_id.load(Ordering::SeqCst), remember);
    }

    pub fn job_dir(&self, job: &Job) -> PathBuf {
        let base = {
            let c = self.config.lock().unwrap();
            if job.private.load(Ordering::SeqCst) { c.private_folder.clone() } else { c.folder.clone() }
        };
        if job.req.folder.trim().is_empty() {
            base
        } else {
            base.join(util::sanitize(&job.req.folder))
        }
    }

    /// El historial conserva como máximo 500 entradas; se descartan las terminadas más antiguas.
    fn trim_history(&self) {
        let mut jobs = self.jobs.lock().unwrap();
        while jobs.len() > 500 {
            let Some(i) = jobs.iter().position(|j| matches!(j.state(), DONE | FAILED | CANCELLED)) else { break };
            jobs.remove(i);
        }
    }

    /// Quita del historial lo que ya no está en curso. No borra archivos terminados.
    pub fn clear_finished(self: &Arc<Self>, private: bool) {
        let ids: Vec<u64> = self.jobs.lock().unwrap().iter().filter(|j| matches!(j.state(), DONE | FAILED | CANCELLED) && j.private.load(Ordering::SeqCst) == private).map(|j| j.id).collect();
        for id in ids {
            self.remove(id);
        }
    }

    pub fn save_config(&self) {
        let p = config_path();
        if let Some(d) = p.parent() {
            let _ = std::fs::create_dir_all(d);
        }
        let c = self.config.lock().unwrap().clone();
        history::write_atomic(&p, &serde_json::to_vec_pretty(&c).unwrap_or_default());
    }

    pub fn add(self: &Arc<Self>, mut req: Request) -> Result<u64, String> {
        if req.quality == "completo" && req.subs.is_empty() {
            req.subs = "es,en".into();
        }
        match req.kind.as_str() {
            "text" if !req.text.is_empty() => {}
            // Abre conexiones con desconocidos: solo lo decide la persona.
            "torrent" if crate::torrent::is_torrent(&req.url) && !req.agent && !req.public_only => {}
            // Descarga muchas imágenes de un sitio: tampoco la piden agentes ni la vigilancia.
            "gallery" if !req.agent && !req.public_only && (req.url.starts_with("http://") || req.url.starts_with("https://")) => {}
            "direct" | "video" | "audio" | "transcript" if req.url.starts_with("http://") || req.url.starts_with("https://") => {}
            _ => return Err("Solicitud no válida".into()),
        }
        let mut req = req;
        // Solo la persona decide qué es privado: ni un agente ni la vigilancia.
        req.private &= !req.agent && !req.public_only;
        if !req.sha256.is_empty() && !(req.kind == "direct" && crate::batch::is_sha256(&req.sha256)) {
            return Err("La huella SHA-256 solo se comprueba en archivos directos y tiene 64 caracteres".into());
        }
        if !req.fallback.starts_with("http") {
            req.fallback.clear();
        }
        req.title = util::clean_title(&req.title);
        if util::section(&req.start, &req.end)?.is_some() && req.kind == "direct" {
            // Recortar un archivo suelto también pasa por yt-dlp y FFmpeg.
            let path = req.url.split(['?', '#']).next().unwrap_or("").to_ascii_lowercase();
            if [".mp3", ".m4a", ".ogg", ".opus", ".wav", ".flac"].iter().any(|e| path.ends_with(e)) {
                req.kind = "audio".into();
            } else if [".mp4", ".webm", ".mkv", ".mov"].iter().any(|e| path.ends_with(e)) {
                req.kind = "video".into();
            } else {
                return Err("Solo se pueden recortar videos y audios".into());
            }
        }
        Ok(self.enqueue(req, true))
    }

    /// Convertir, recortar o comprimir solo se pide desde la ventana: ningún origen externo pasa rutas del equipo.
    pub fn add_tool(self: &Arc<Self>, path: &std::path::Path, format: &str, start: &str, end: &str) -> Result<u64, String> {
        util::section(start, end)?;
        if !path.is_file() || !crate::convert::allowed(path, format) {
            return Err("No se puede convertir ese archivo a ese formato".into());
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        Ok(self.enqueue(Request { kind: "convert".into(), url: path.display().to_string(), quality: format.into(), start: start.into(), end: end.into(), title: format!("{name} · {}", crate::convert::label(format)), ..Default::default() }, false))
    }

    pub fn take_id(&self) -> u64 {
        self.next_id.fetch_add(1, Ordering::SeqCst)
    }

    fn enqueue(self: &Arc<Self>, req: Request, unique: bool) -> u64 {
        let job = {
            // Un doble clic o una orden repetida, aunque lleguen a la vez, no crean otra copia.
            let mut jobs = self.jobs.lock().unwrap();
            if let Some(j) = jobs.iter().find(|j| unique && matches!(j.state(), RUNNING | QUEUED) && j.req.same_download(&req) && j.private.load(Ordering::SeqCst) == req.private) {
                return j.id;
            }
            let job = Job::new(self.next_id.fetch_add(1, Ordering::SeqCst), req);
            if let Some(i) = unique.then(|| jobs.iter().position(|old| expired_link_of(old, &job.req))).flatten() {
                // El enlace nuevo continúa lo que el viejo dejó a medias; el motor comprueba que sea el mismo archivo.
                let old = jobs.remove(i);
                *job.info.lock().unwrap() = std::mem::take(&mut *old.info.lock().unwrap());
                job.info.lock().unwrap().message.clear();
                job.total.store(old.total.load(Ordering::SeqCst), Ordering::SeqCst);
            }
            jobs.push(job.clone());
            job
        };
        let id = job.id;
        fetch_thumbnail(job.clone(), job.req.thumbnail.clone());
        self.trim_history();
        self.schedule();
        if let Some(f) = self.on_new.lock().unwrap().as_ref() {
            f();
        }
        id
    }

    /// Retiene la cola hasta la próxima vez que el reloj marque HH:MM.
    pub fn program(&self, text: &str) -> Result<(), String> {
        let when = next_time(text, chrono::Local::now()).ok_or("Escribe la hora como HH:MM, por ejemplo 23:30")?;
        *self.start_at.lock().unwrap() = Some(when);
        Ok(())
    }

    pub fn release_if_due(self: &Arc<Self>, now: chrono::DateTime<chrono::Local>) {
        let due = self.start_at.lock().unwrap().is_some_and(|t| now >= t);
        if due {
            self.start_now();
        }
    }

    pub fn start_now(self: &Arc<Self>) {
        *self.start_at.lock().unwrap() = None;
        self.schedule();
    }

    /// Cambia un enlace vencido conservando lo ya descargado. Si el archivo
    /// del enlace nuevo no es el mismo, el motor empieza desde cero.
    pub fn relink(self: &Arc<Self>, id: u64, url: &str) -> Result<(), String> {
        let url = url.trim();
        if !(url.starts_with("http://") || url.starts_with("https://")) {
            return Err("Pega un enlace http o https".into());
        }
        {
            let mut jobs = self.jobs.lock().unwrap();
            let slot = jobs.iter_mut().find(|j| j.id == id).ok_or("Esa descarga ya no está")?;
            if slot.req.kind != "direct" || !matches!(slot.state(), PAUSED | FAILED | CANCELLED) {
                return Err("Solo se cambia el enlace de un archivo pausado o con error".into());
            }
            let mut req = slot.req.clone();
            req.url = url.to_string();
            // La sesión anterior pertenecía al enlace viejo.
            req.cookies.clear();
            let job = Job::new(id, req);
            job.state.store(PAUSED, Ordering::SeqCst);
            job.done.store(slot.done.load(Ordering::SeqCst), Ordering::SeqCst);
            job.total.store(slot.total.load(Ordering::SeqCst), Ordering::SeqCst);
            {
                let old = slot.info.lock().unwrap();
                let mut new = job.info.lock().unwrap();
                new.name = old.name.clone();
                new.path = old.path.clone();
                new.chunks = old.chunks.clone();
                new.validator = old.validator.clone();
                new.thumb = old.thumb.clone();
                new.meta = old.meta.clone();
            }
            *slot = job;
        }
        let job = self.jobs.lock().unwrap().iter().find(|j| j.id == id).cloned();
        if let Some(job) = job {
            self.resume(&job);
        }
        Ok(())
    }

    /// Arranca trabajos en cola mientras haya cupo.
    pub fn schedule(self: &Arc<Self>) {
        if self.start_at.lock().unwrap().is_some() {
            return;
        }
        let jobs = self.jobs.lock().unwrap();
        let limit = self.config.lock().unwrap().parallel.max(1);
        let mut running = jobs.iter().filter(|j| j.state() == RUNNING).count();
        for job in jobs.iter() {
            if running >= limit {
                break;
            }
            if job.state() == QUEUED {
                job.state.store(RUNNING, Ordering::SeqCst);
                running += 1;
                let (m, job) = (self.clone(), job.clone());
                let generation = job.generation.load(Ordering::SeqCst);
                std::thread::spawn(move || m.run(job, generation));
            }
        }
    }

    fn run(self: Arc<Self>, job: Arc<Job>, generation: u64) {
        let mut dir = self.job_dir(&job);
        let (limit, by_type) = {
            let c = self.config.lock().unwrap();
            (c.speed_limit.saturating_mul(1024), c.by_type)
        };
        job.limit.store(limit, Ordering::SeqCst);
        job.by_type.store(by_type, Ordering::SeqCst);
        // Los archivos directos se clasifican al conocer su nombre real.
        if by_type && job.req.folder.trim().is_empty() {
            match job.req.kind.as_str() {
                "video" => dir = dir.join("Videos"),
                "audio" => dir = dir.join("Audio"),
                "gallery" => dir = dir.join("Imagenes"),
                "text" | "transcript" => dir = dir.join("Documentos"),
                _ => {}
            }
        }
        // Un corte de red no la da por fallida: espera y sigue desde donde iba.
        let mut attempt = 0;
        let result = loop {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match job.req.kind.as_str() {
                "direct" => http::download(&job, &dir, generation),
                "text" => save_text(&job, &dir),
            "torrent" => crate::torrent::download(&job, &dir, generation),
                "convert" => crate::convert::run(&job, generation),
                "gallery" => crate::gallery::download(&job, &dir, generation),
                _ => ytdlp::download(&job, &dir, generation),
            }))
            .unwrap_or_else(|_| Err("Error interno".into()));
            let Err(e) = &result else { break result };
            attempt += 1;
            let Some(wait) = retry_after(e, attempt) else { break result };
            {
                let mut i = job.info.lock().unwrap();
                i.speed = 0.0;
                i.message = format!("Esperando conexión, reintento en {wait} s");
            }
            for _ in 0..wait * 10 {
                if !job.alive(generation) {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            if !job.alive(generation) {
                break Ok(false);
            }
            job.info.lock().unwrap().message.clear();
        };
        if job.alive(generation) {
            let mut i = job.info.lock().unwrap();
            i.speed = 0.0;
            match result {
                Ok(true) => {
                    if job.req.kind == "direct" || job.req.kind == "text" {
                        i.message.clear();
                    }
                    // Si la extensión no dio miniatura, se usa la de yt-dlp o la propia imagen.
                    if i.thumb.is_none() {
                        if let Some(url) = i.meta.thumbnail.clone() {
                            fetch_thumbnail(job.clone(), url);
                        } else if let Some(p) = i.path.clone() {
                            let job = job.clone();
                            std::thread::spawn(move || {
                                let small = p.metadata().is_ok_and(|m| m.len() < 30 << 20);
                                if let Some(t) = small.then(|| std::fs::read(p).ok()).flatten().and_then(|d| http::decode(&d)) {
                                    job.info.lock().unwrap().thumb = Some(t);
                                }
                            });
                        }
                    }
                    job.state.store(DONE, Ordering::SeqCst);
                }
                Ok(false) => {}
                Err(mut e) => {
                    let expired = ["respondió 403", "respondió 404", "respondió 410"].iter().any(|k| e.contains(k));
                    if expired && !i.chunks.is_empty() {
                        e = "El enlace caducó. Vuelve a la página y descárgalo otra vez: seguirá donde quedó".into();
                    }
                    i.message = e;
                    job.state.store(FAILED, Ordering::SeqCst);
                }
            }
        }
        self.schedule();
    }

    /// Resumen para la extensión.
    pub fn status(&self) -> serde_json::Value {
        self.status_where(|j| !j.private.load(Ordering::SeqCst))
    }

    /// Resumen de las descargas recientes que cumplen `wanted`: primero se filtra y después se recorta.
    pub fn status_where(&self, wanted: impl Fn(&Job) -> bool) -> serde_json::Value {
        let jobs = self.jobs.lock().unwrap();
        let list: Vec<_> = jobs
            .iter()
            .rev()
            .filter(|j| j.req.kind != "convert" && wanted(j))
            .take(100)
            .map(|j| {
                let i = j.info.lock().unwrap();
                let state = ["queued", "running", "paused", "done", "failed", "cancelled"][j.state() as usize];
                serde_json::json!({
                    "id": j.id,
                    "name": i.name,
                    "label": util::quality_label(&j.req.kind, &j.req.quality, i.meta.height, &i.name),
                    "state": state,
                    "done": j.done.load(Ordering::Relaxed),
                    "total": j.total.load(Ordering::Relaxed),
                    "speed": i.speed,
                    "message": i.message,
                })
            })
            .collect();
        serde_json::json!({ "jobs": list })
    }

    pub fn pause_all(self: &Arc<Self>) {
        let jobs = self.jobs.lock().unwrap().clone();
        // Primero las que esperan, para que no arranquen al liberar cupo.
        for wanted in [QUEUED, RUNNING] {
            for j in jobs.iter().filter(|j| j.state() == wanted) {
                self.stop(j, PAUSED);
            }
        }
    }

    pub fn resume_all(self: &Arc<Self>) {
        let jobs = self.jobs.lock().unwrap().clone();
        for j in jobs.iter().filter(|j| j.state() == PAUSED) {
            self.resume(j);
        }
    }

    /// Trae la ventana al frente, si hay ventana.
    pub fn show_window(&self) {
        if let Some(f) = self.on_show.lock().unwrap().as_ref() {
            f();
        }
    }

    pub fn cancel(self: &Arc<Self>, id: u64) {
        let job = self.jobs.lock().unwrap().iter().find(|j| j.id == id).cloned();
        if let Some(job) = job.filter(|j| matches!(j.state(), RUNNING | QUEUED | PAUSED)) {
            self.stop(&job, CANCELLED);
        }
    }

    pub fn stop(self: &Arc<Self>, job: &Job, state: u8) {
        job.generation.fetch_add(1, Ordering::SeqCst);
        job.state.store(state, Ordering::SeqCst);
        job.info.lock().unwrap().speed = 0.0;
        self.schedule();
    }

    /// Reanuda lo que un cierre o un apagón dejó a medias; lo pausado a mano se respeta.
    pub fn resume_interrupted(self: &Arc<Self>) {
        if !self.config.lock().unwrap().auto_resume {
            return;
        }
        let jobs = self.jobs.lock().unwrap().clone();
        for j in jobs.iter().filter(|j| j.state() == PAUSED && j.interrupted.swap(false, Ordering::SeqCst)) {
            j.state.store(QUEUED, Ordering::SeqCst);
        }
        self.schedule();
    }

    pub fn resume(self: &Arc<Self>, job: &Job) {
        job.interrupted.store(false, Ordering::SeqCst);
        job.info.lock().unwrap().message.clear();
        job.state.store(QUEUED, Ordering::SeqCst);
        self.schedule();
    }

    /// Quita de la lista y borra el archivo parcial de una descarga sin terminar.
    pub fn remove(self: &Arc<Self>, id: u64) {
        let job = {
            let mut jobs = self.jobs.lock().unwrap();
            jobs.iter().position(|j| j.id == id).map(|i| jobs.remove(i))
        };
        if let Some(job) = job {
            if job.state() != DONE {
                job.generation.fetch_add(1, Ordering::SeqCst);
                let path = job.info.lock().unwrap().path.clone();
                let part = path.filter(|_| job.req.kind == "direct").map(|p| util::part_path(&p));
                let dir = self.job_dir(&job);
                // Con carpetas por tipo, el temporal del video queda dentro de Videos o Audio.
                let temporary = [dir.clone(), dir.join("Videos"), dir.join("Audio")].map(|d| ytdlp::staging(&d, job.id));
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_secs(1));
                    if let Some(p) = part {
                        let _ = std::fs::remove_file(p);
                    }
                    for tmp in temporary {
                        let _ = std::fs::remove_dir_all(tmp);
                    }
                });
            }
        }
        self.schedule();
    }

    pub fn stop_all(self: &Arc<Self>) {
        let jobs = self.jobs.lock().unwrap().clone();
        for j in jobs.iter().filter(|j| matches!(j.state(), RUNNING | QUEUED)) {
            j.generation.fetch_add(1, Ordering::SeqCst);
        }
        // Da tiempo a cerrar los procesos de yt-dlp antes de salir.
        if !jobs.is_empty() {
            std::thread::sleep(std::time::Duration::from_millis(600));
        }
    }
}

pub fn fetch_thumbnail(job: Arc<Job>, url: String) {
    if !url.starts_with("http") {
        return;
    }
    std::thread::spawn(move || {
        if let Some(t) = http::thumbnail(&job.req, &url) {
            job.info.lock().unwrap().thumb = Some(t);
        }
    });
}

/// La próxima vez que sean las HH:MM: hoy o mañana.
fn next_time(text: &str, now: chrono::DateTime<chrono::Local>) -> Option<chrono::DateTime<chrono::Local>> {
    let time = chrono::NaiveTime::parse_from_str(text.trim(), "%H:%M").ok()?;
    let mut day = now.date_naive();
    for _ in 0..3 {
        if let Some(when) = day.and_time(time).and_local_timezone(chrono::Local).earliest() {
            if when > now {
                return Some(when);
            }
        }
        day = day.succ_opt()?;
    }
    None
}

/// ¿Se puede ejecutar la acción final? Solo si cada descarga vigilada terminó bien.
pub fn all_done(states: &[u8]) -> bool {
    !states.is_empty() && states.iter().all(|s| *s == DONE)
}

fn save_text(job: &Job, dir: &std::path::Path) -> Result<bool, String> {
    // El texto no se guarda en el historial (puede ser privado): tras reiniciar hay que volver a capturarlo.
    if job.req.text.is_empty() {
        return Err("Vuelve a capturar la página: el texto no se conserva al cerrar la aplicación".into());
    }
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let title = if job.req.title.is_empty() { "pagina" } else { &job.req.title };
    let path = util::reserve(dir, &format!("{}.md", util::sanitize(title))).map_err(|e| e.to_string())?;
    std::fs::write(&path, job.req.text.as_bytes()).map_err(|e| e.to_string())?;
    let n = job.req.text.len() as u64;
    job.done.store(n, Ordering::SeqCst);
    job.total.store(n, Ordering::SeqCst);
    let mut i = job.info.lock().unwrap();
    i.name = path.file_name().unwrap().to_string_lossy().into_owned();
    i.path = Some(path);
    Ok(true)
}

#[cfg(test)]
mod tests {
    #[test]
    fn el_enlace_renovado_continua_solo_el_mismo_archivo() {
        use super::{expired_link_of, Job, Request, FAILED};
        let req = |url: &str, referer: &str| Request { kind: "direct".into(), url: url.into(), referer: referer.into(), ..Default::default() };
        let old = Job::new(1, req("https://cdn.example/v/a.zip?token=1", "https://s.example/p"));
        old.info.lock().unwrap().chunks = vec![crate::job::Chunk { pos: 5, end: 10 }];
        old.state.store(FAILED, std::sync::atomic::Ordering::SeqCst);
        assert!(expired_link_of(&old, &req("https://cdn2.example/v/a.zip?token=2", "https://s.example/p")));
        assert!(!expired_link_of(&old, &req("https://cdn.example/v/b.zip", "https://s.example/p")));
        assert!(!expired_link_of(&old, &req("https://cdn.example/v/a.zip", "https://otro.example/p")));
    }

    #[test]
    fn solo_se_reintenta_lo_que_puede_arreglarse() {
        use super::retry_after;
        assert_eq!(retry_after("Error de red: dns", 1), Some(5));
        assert_eq!(retry_after("Conexión cortada", 9), Some(60));
        assert_eq!(retry_after("El servidor respondió 404", 1), None);
        assert_eq!(retry_after("El servidor respondió 503", 9), None);
        assert_eq!(retry_after("Sin espacio en disco: x", 1), None);
    }

    #[test]
    fn oscuro_por_defecto_sin_pisar_lo_elegido() {
        use super::{new_defaults, Config};
        assert_eq!(new_defaults(Config::default()).theme, "dark");
        let old: Config = serde_json::from_str(r#"{"theme":"system"}"#).unwrap();
        assert_eq!(new_defaults(Config { defaults: 0, ..old }).theme, "dark");
        let chosen = Config { theme: "system".into(), defaults: 1, ..Config::default() };
        assert_eq!(new_defaults(chosen).theme, "system");
        assert_eq!(new_defaults(Config { theme: "light".into(), ..Config::default() }).theme, "light");
    }

    use super::*;

    #[test]
    fn solo_un_exito_completo_permite_apagar() {
        assert!(all_done(&[DONE, DONE]));
        for other in [PAUSED, FAILED, CANCELLED, QUEUED, RUNNING] {
            assert!(!all_done(&[DONE, other]));
        }
        assert!(!all_done(&[]));
    }

    #[test]
    fn dos_altas_simultaneas_crean_una_sola_descarga() {
        crate::test_env();
        let m = Manager::new();
        let barrier = Arc::new(std::sync::Barrier::new(8));
        let threads: Vec<_> = (0..8)
            .map(|_| {
                let (m, barrier) = (m.clone(), barrier.clone());
                std::thread::spawn(move || {
                    barrier.wait();
                    m.add(Request { kind: "direct".into(), url: "http://10.255.255.1/a".into(), ..Default::default() }).unwrap()
                })
            })
            .collect();
        let ids: std::collections::HashSet<u64> = threads.into_iter().map(|t| t.join().unwrap()).collect();
        assert_eq!(ids.len(), 1);
    }
    use std::time::Duration;

    #[test]
    fn pedir_dos_veces_lo_mismo_no_duplica_la_descarga() {
        crate::test_env();
        let m = Manager::new();
        // Puerto cerrado: la descarga queda en la cola o reintentando mientras se prueba.
        let req = Request { kind: "direct".into(), url: "http://10.255.255.1/igual.bin".into(), ..Default::default() };
        let first = m.add(req.clone()).unwrap();
        assert_eq!(m.add(req.clone()).unwrap(), first);
        assert_ne!(m.add(Request { folder: "otra".into(), ..req.clone() }).unwrap(), first);
        m.cancel(first);
        assert_ne!(m.add(req).unwrap(), first, "lo cancelado se puede volver a pedir");
    }

    #[test]
    fn hora_programada() {
        let now = chrono::Local::now();
        let t = next_time("00:00", now).unwrap();
        assert!(t > now && t - now <= chrono::Duration::hours(25));
        assert!(next_time("25:00", now).is_none());
    }

    #[test]
    fn programar_retiene_y_un_enlace_nuevo_continua() {
        crate::test_env();
        let dir = std::env::temp_dir().join(format!("dl-relink-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let url = crate::http::tests::serve(Arc::new(Mutex::new((vec![5u8; 3_000_000], "\"v\""))));
        let m = Manager::new();
        m.config.lock().unwrap().folder = dir.clone();
        *m.start_at.lock().unwrap() = Some(chrono::Local::now() + chrono::Duration::hours(1));
        let id = m.add(Request { kind: "direct".into(), url: url.clone(), ..Default::default() }).unwrap();
        let job = m.jobs.lock().unwrap().iter().find(|j| j.id == id).cloned().unwrap();
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(job.state(), QUEUED);
        // Simula un enlace vencido con un tercio ya descargado.
        m.stop(&job, FAILED);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("dato.bin");
        let mut part = vec![5u8; 1_000_000];
        part.resize(3_000_000, 0);
        std::fs::write(crate::util::part_path(&path), part).unwrap();
        job.total.store(3_000_000, Ordering::SeqCst);
        {
            let mut i = job.info.lock().unwrap();
            i.path = Some(path.clone());
            i.validator = "\"v\"".into();
            i.chunks = vec![Chunk { pos: 1_000_000, end: 3_000_000 }];
        }
        m.relink(id, &url).unwrap();
        m.release_if_due(chrono::Local::now() + chrono::Duration::hours(2));
        let job = m.jobs.lock().unwrap().iter().find(|j| j.id == id).cloned().unwrap();
        for _ in 0..100 {
            if job.state() == DONE {
                break;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        assert_eq!(job.state(), DONE, "{}", job.info.lock().unwrap().message);
        assert!(std::fs::read(&path).unwrap() == vec![5u8; 3_000_000]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    /// Requiere el servidor de pruebas en 127.0.0.1:8765.
    #[test]
    #[ignore]
    fn pausar_y_reanudar() {
        crate::test_env();
        let m = Manager::new();
        let dir = std::env::temp_dir().join(format!("bj-test-{}", std::process::id()));
        m.config.lock().unwrap().folder = dir.clone();
        let url = "http://127.0.0.1:8765/lento.bin".to_string();
        m.add(Request { kind: "direct".into(), url, ..Default::default() }).unwrap();
        let job = m.jobs.lock().unwrap()[0].clone();
        std::thread::sleep(Duration::from_millis(1500));
        m.stop(&job, PAUSED);
        std::thread::sleep(Duration::from_millis(800));
        let at_pause = job.done.load(Ordering::SeqCst);
        assert!(at_pause > 0 && at_pause < 40_000_000, "{at_pause}");
        // Cerrar y volver a abrir: el historial recuerda dónde iba.
        m.save_history();
        let m = Manager::new();
        m.config.lock().unwrap().folder = dir.clone();
        let job = m.jobs.lock().unwrap()[0].clone();
        assert_eq!(job.state(), PAUSED);
        m.resume(&job);
        while matches!(job.state(), QUEUED | RUNNING) {
            std::thread::sleep(Duration::from_millis(200));
        }
        assert_eq!(job.state(), DONE, "{}", job.info.lock().unwrap().message);
        let got = std::fs::read(dir.join("lento.bin")).unwrap();
        assert!(got == std::fs::read("/tmp/e2e/site/grande.bin").unwrap());
        println!("pausado en {at_pause} bytes, reanudado y verificado");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn convertir_es_local_y_pausar_todo_funciona() {
        crate::test_env();
        let dir = std::env::temp_dir().join(format!("dl-bulk-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.wav"), b"x").unwrap();
        let m = Manager::new();
        *m.start_at.lock().unwrap() = Some(chrono::Local::now() + chrono::Duration::hours(1));
        assert!(m.add(Request { kind: "convert".into(), url: dir.join("a.wav").display().to_string(), quality: "mp3".into(), ..Default::default() }).is_err());
        let id = m.add_tool(&dir.join("a.wav"), "mp3", "", "").unwrap();
        assert!(!m.status()["jobs"].as_array().unwrap().iter().any(|j| j["id"] == id), "la extensión no ve conversiones");
        let job = m.jobs.lock().unwrap().iter().find(|j| j.id == id).cloned().unwrap();
        m.pause_all();
        assert_eq!(job.state(), PAUSED);
        m.resume_all();
        assert_eq!(job.state(), QUEUED);
        m.remove(id);
        assert!(dir.join("a.wav").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
