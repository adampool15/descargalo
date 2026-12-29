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
    let file: File = std::fs::read(path()).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
    let mut next = file.next.max(1);
    let jobs = file
        .jobs
        .into_iter()
        .map(|s| {
            next = next.max(s.id + 1);
            let job = Job::new(s.id, s.req);
            let state = if matches!(s.state, QUEUED | RUNNING) || s.state > CANCELLED { PAUSED } else { s.state };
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

pub fn save(jobs: &[Arc<Job>], next: u64) {
    static LAST: Mutex<Vec<u8>> = Mutex::new(Vec::new());
    let file = File {
        next,
        jobs: jobs
            .iter()
            .map(|j| {
                let i = j.info.lock().unwrap();
                Saved {
                    id: j.id,
                    req: j.req.clone(),
                    state: j.state(),
                    done: j.done.load(Ordering::Relaxed),
                    total: j.total.load(Ordering::Relaxed),
                    name: i.name.clone(),
                    path: i.path.clone(),
                    message: i.message.clone(),
                    meta: i.meta.clone(),
                    chunks: i.chunks.clone(),
                    validator: i.validator.clone(),
                }
            })
            .collect(),
    };
    let Ok(data) = serde_json::to_vec(&file) else { return };
    let mut last = LAST.lock().unwrap();
    if *last == data {
        return;
    }
    let target = path();
    let temporary = target.with_extension("tmp");
    if let Some(d) = target.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    // Escribir aparte y renombrar evita un historial cortado si se apaga el equipo.
    if std::fs::write(&temporary, &data).is_ok() && std::fs::rename(&temporary, &target).is_ok() {
        *last = data;
    }
}

pub fn autosave(manager: Arc<Manager>) {
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(1));
        manager.save_history();
    });
}
