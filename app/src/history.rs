//! Historial que se conserva al cerrar la aplicación.
use crate::job::*;
use crate::manager::{config_path, fetch_thumbnail, Manager};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct Saved {
    id: u64,
    req: Request,
    state: u8,
    done: u64,
    total: u64,
    name: String,
    path: Option<PathBuf>,
    message: String,
    meta: Meta,
    chunks: Vec<Chunk>,
    validator: String,
    /// Cookies cifradas de una descarga sin terminar.
    #[serde(skip_serializing_if = "Option::is_none")]
    secret: Option<String>,
}

#[derive(Serialize, Deserialize, Default)]
#[serde(default)]
struct File {
    next: u64,
    jobs: Vec<Saved>,
}

fn path() -> PathBuf {
    config_path().with_file_name("historial.json")
}

/// Lo que quedó a medias vuelve como "Pausado" para que la persona decida reanudarlo.
pub fn load() -> (Vec<Arc<Job>>, u64) {
    load_from(&path())
}

fn load_from(source: &std::path::Path) -> (Vec<Arc<Job>>, u64) {
    let file: File = read_json(source).unwrap_or_default();
    let mut next = file.next.max(1);
    let jobs = file
        .jobs
        .into_iter()
        .map(|s| {
            next = next.max(s.id + 1);
            let mut req = s.req;
            if let Some(plain) = s.secret.as_deref().and_then(crate::vault::open) {
                req.cookies = serde_json::from_slice(&plain).unwrap_or_default();
            }
            let job = Job::new(s.id, req);
            if let Some(secret) = s.secret {
                let _ = job.sealed.set(Some(secret));
            }
            let cut = matches!(s.state, QUEUED | RUNNING);
            job.interrupted.store(cut, Ordering::SeqCst);
            let state = if cut || s.state > CANCELLED { PAUSED } else { s.state };
            job.state.store(state, Ordering::SeqCst);
            job.done.store(s.done, Ordering::SeqCst);
            job.total.store(s.total, Ordering::SeqCst);
            let thumbnail = if job.req.thumbnail.is_empty() { s.meta.thumbnail.clone().unwrap_or_default() } else { job.req.thumbnail.clone() };
            *job.info.lock().unwrap() = Info { name: s.name, path: s.path, message: s.message, meta: s.meta, chunks: s.chunks, validator: s.validator, ..Default::default() };
            // Las miniaturas se vuelven a pedir solo para lo más reciente.
            (job, thumbnail)
        })
        .collect::<Vec<_>>();
    let recent = jobs.len().saturating_sub(30);
    for (job, thumbnail) in jobs.iter().skip(recent) {
        fetch_thumbnail(job.clone(), thumbnail.clone());
    }
    (jobs.into_iter().map(|(j, _)| j).collect(), next)
}

/// Lee un JSON. Si está dañado lo aparta como `.corrupto` para que el autoguardado no lo pise.
pub fn read_json<T: serde::de::DeserializeOwned>(path: &std::path::Path) -> Option<T> {
    let data = std::fs::read(path).ok()?;
    match serde_json::from_slice(&data) {
        Ok(value) => Some(value),
        Err(_) => {
            let _ = std::fs::rename(path, path.with_extension("corrupto"));
            None
        }
    }
}

/// Escribe aparte y renombra: un corte de luz no deja el archivo a medias.
pub fn write_atomic(path: &std::path::Path, data: &[u8]) -> bool {
    let temporary = path.with_extension("tmp");
    if let Some(d) = path.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    write_private(&temporary, data) && std::fs::rename(&temporary, path).is_ok()
}

pub fn save(jobs: &[Arc<Job>], next: u64, remember: bool) {
    save_to(&path(), jobs, next, remember)
}

fn save_to(target: &std::path::Path, jobs: &[Arc<Job>], next: u64, remember: bool) {
    static LAST: Mutex<(PathBuf, Vec<u8>)> = Mutex::new((PathBuf::new(), Vec::new()));
    let file = File {
        next,
        jobs: jobs
            .iter()
            .map(|j| {
                let i = j.info.lock().unwrap();
                Saved {
                    id: j.id,
                    req: crate::job::Request { private: j.private.load(Ordering::SeqCst), ..j.req.clone() },
                    state: if j.state() == PAUSED && j.interrupted.load(Ordering::SeqCst) { QUEUED } else { j.state() },
                    done: j.done.load(Ordering::Relaxed),
                    total: j.total.load(Ordering::Relaxed),
                    name: i.name.clone(),
                    path: i.path.clone(),
                    message: i.message.clone(),
                    meta: i.meta.clone(),
                    chunks: i.chunks.clone(),
                    validator: i.validator.clone(),
                    secret: (remember && !matches!(j.state(), DONE | CANCELLED) && !j.req.cookies.is_empty())
                        .then(|| j.sealed.get_or_init(|| serde_json::to_vec(&j.req.cookies).ok().and_then(|c| crate::vault::seal(&c))).clone())
                        .flatten(),
                }
            })
            .collect(),
    };
    let Ok(data) = serde_json::to_vec(&file) else { return };
    let mut last = LAST.lock().unwrap();
    if last.0 == target && last.1 == data && target.exists() {
        return;
    }
    if write_atomic(target, &data) {
        *last = (target.to_path_buf(), data);
    }
}

/// El historial lleva enlaces y rutas: en Mac y Linux solo lo lee su dueño.
pub fn write_private(path: &std::path::Path, data: &[u8]) -> bool {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    options.open(path).and_then(|mut f| std::io::Write::write_all(&mut f, data).and_then(|()| f.sync_all())).is_ok()
}

pub fn autosave(manager: Arc<Manager>) {
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(1));
        manager.save_history();
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::job::Cookie;

    #[test]
    fn lo_que_estaba_en_marcha_queda_marcado_para_reanudar() {
        crate::test_env();
        let file = std::env::temp_dir().join(format!("dl-corte-{}.json", std::process::id()));
        let jobs: Vec<_> = [(1, RUNNING), (2, PAUSED), (3, QUEUED)]
            .map(|(id, state)| {
                let j = Job::new(id, Request { kind: "direct".into(), url: "https://a.example/f".into(), ..Default::default() });
                j.state.store(state, Ordering::SeqCst);
                j
            })
            .into();
        save_to(&file, &jobs, 4, false);
        let (loaded, _) = load_from(&file);
        let marks: Vec<bool> = loaded.iter().map(|j| j.interrupted.load(Ordering::SeqCst)).collect();
        assert_eq!(marks, [true, false, true]);
        // Cerrar otra vez antes de reanudar no pierde la marca.
        save_to(&file, &loaded, 4, false);
        assert!(load_from(&file).0[0].interrupted.load(Ordering::SeqCst));
        std::fs::remove_file(file).unwrap();
    }

    #[test]
    fn las_cookies_vuelven_tras_reiniciar_y_nunca_en_claro() {
        crate::test_env();
        let file = std::env::temp_dir().join(format!("dl-hist-{}.json", std::process::id()));
        let job = |id, state| {
            let cookie = Cookie { name: "sid".into(), value: "SECRETO-987".into(), domain: "a.example".into(), ..Default::default() };
            let j = Job::new(id, Request { kind: "direct".into(), url: "https://a.example/f.zip".into(), cookies: vec![cookie], ..Default::default() });
            j.state.store(state, Ordering::SeqCst);
            j
        };
        let jobs = [job(1, PAUSED), job(2, DONE), job(3, CANCELLED)];
        save_to(&file, &jobs, 4, true);
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(!text.contains("SECRETO"));
        assert_eq!(text.matches("\"secret\":\"").count(), 1, "solo lo que falta por terminar");
        let (loaded, _) = load_from(&file);
        assert_eq!(loaded[0].req.cookies[0].value, "SECRETO-987");
        assert!(loaded[1].req.cookies.is_empty());
        save_to(&file, &jobs, 4, false);
        assert!(!std::fs::read_to_string(&file).unwrap().contains("\"secret\":\""));
        std::fs::remove_file(file).unwrap();
    }
}
