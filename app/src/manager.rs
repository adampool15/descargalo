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
    /// "http://usuario:clave@host:puerto" o "socks5://host:puerto"; vacío = sin proxy.
    pub proxy: String,
}

impl Default for Config {
    fn default() -> Self {
        let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).unwrap_or_default();
        Config { folder: PathBuf::from(home).join("Downloads").join("Descargalo"), parallel: 3, auto_update: true, speed_limit: 0, by_type: false, connections: 8, proxy: String::new() }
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

pub struct Manager {
    pub jobs: Mutex<Vec<Arc<Job>>>,
    pub config: Mutex<Config>,
    next_id: AtomicU64,
    /// Lo registra la interfaz para redibujarse y venir al frente.
    pub on_new: Mutex<Option<Box<dyn Fn() + Send>>>,
    pub updater: Mutex<crate::update::Updater>,
}

impl Manager {
    pub fn new() -> Arc<Manager> {
        migrate(&config_path());
        let config = std::fs::read(config_path())
            .ok()
            .and_then(|b| serde_json::from_slice(&b).ok())
            .map(renamed_folder)
            .unwrap_or_default();
        let (jobs, next) = history::load();
        let manager = Arc::new(Manager {
            jobs: Mutex::new(jobs),
            config: Mutex::new(config),
            next_id: AtomicU64::new(next),
            on_new: Mutex::new(None),
            updater: Mutex::new(Default::default()),
        });
        manager.apply_network();
        ytdlp::clean_temporary();
        history::autosave(manager.clone());
        manager
    }

    pub fn apply_network(&self) {
        let c = self.config.lock().unwrap();
        http::CONNECTIONS.store(c.connections, Ordering::Relaxed);
        *http::PROXY.write().unwrap() = c.proxy.trim().to_string();
    }

    pub fn save_history(&self) {
        history::save(&self.jobs.lock().unwrap(), self.next_id.load(Ordering::SeqCst));
    }

    pub fn job_dir(&self, job: &Job) -> PathBuf {
        let base = self.config.lock().unwrap().folder.clone();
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
    pub fn clear_finished(self: &Arc<Self>) {
        let ids: Vec<u64> = self.jobs.lock().unwrap().iter().filter(|j| matches!(j.state(), DONE | FAILED | CANCELLED)).map(|j| j.id).collect();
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
        let _ = std::fs::write(p, serde_json::to_vec_pretty(&c).unwrap_or_default());
    }

    pub fn add(self: &Arc<Self>, req: Request) -> Result<u64, String> {
        match req.kind.as_str() {
            "text" if !req.text.is_empty() => {}
            "direct" | "video" | "audio" if req.url.starts_with("http://") || req.url.starts_with("https://") => {}
            _ => return Err("Solicitud no válida".into()),
        }
        let mut req = req;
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
        let id = self.next_id.fetch_add(1, Ordering::SeqCst);
        let job = Job::new(id, req);
        fetch_thumbnail(job.clone(), job.req.thumbnail.clone());
        self.jobs.lock().unwrap().push(job);
        self.trim_history();
        self.schedule();
        if let Some(f) = self.on_new.lock().unwrap().as_ref() {
            f();
        }
        Ok(id)
    }

    /// Arranca trabajos en cola mientras haya cupo.
    pub fn schedule(self: &Arc<Self>) {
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
                "text" => dir = dir.join("Documentos"),
                _ => {}
            }
        }
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| match job.req.kind.as_str() {
            "direct" => http::download(&job, &dir, generation),
            "text" => save_text(&job, &dir),
            _ => ytdlp::download(&job, &dir, generation),
        }))
        .unwrap_or_else(|_| Err("Error interno".into()));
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
                Err(e) => {
                    i.message = e;
                    job.state.store(FAILED, Ordering::SeqCst);
                }
            }
        }
        self.schedule();
    }

    /// Resumen para la extensión.
    pub fn status(&self) -> serde_json::Value {
        let jobs = self.jobs.lock().unwrap();
        let list: Vec<_> = jobs
            .iter()
            .rev()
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

    pub fn resume(self: &Arc<Self>, job: &Job) {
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

fn save_text(job: &Job, dir: &std::path::Path) -> Result<bool, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let title = if job.req.title.is_empty() { "pagina" } else { &job.req.title };
    let path = util::unique_path(dir, &format!("{}.md", util::sanitize(title)));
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
    use super::*;
    use std::time::Duration;

    /// Requiere el servidor de pruebas en 127.0.0.1:8765.
    #[test]
    #[ignore]
    fn pausar_y_reanudar() {
        std::env::set_var("APPDATA", std::env::temp_dir().join(format!("bj-conf-{}", std::process::id())));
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
}
