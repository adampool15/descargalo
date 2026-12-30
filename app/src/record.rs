//! Grabación de pestaña: la extensión manda trozos cada pocos segundos y se van
//! guardando, así un apagón solo pierde el último tramo.

use crate::job::{Job, Request, DONE};
use crate::manager::Manager;
use std::io::Write;
use std::sync::atomic::Ordering;
use std::sync::Arc;

const RECORDING: &str = "Grabando…";

impl Manager {
    pub fn record_start(&self, title: &str, private: bool) -> Result<u64, String> {
        let title = crate::util::clean_title(title);
        let name = crate::util::sanitize(if title.is_empty() { "Grabacion" } else { &title });
        let job = Job::new(self.take_id(), Request { kind: "record".into(), title, private, ..Default::default() });
        let dir = self.job_dir(&job);
        std::fs::create_dir_all(&dir).map_err(|e| format!("No pude crear la carpeta: {e}"))?;
        let stamp = chrono::Local::now().format("%Y-%m-%d %H.%M.%S");
        let path = crate::util::reserve(&dir, &format!("{name} {stamp}.webm")).map_err(|e| e.to_string())?;
        {
            let mut i = job.info.lock().unwrap();
            i.name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            i.path = Some(path);
            i.message = RECORDING.into();
        }
        job.state.store(DONE, Ordering::SeqCst);
        let id = job.id;
        self.jobs.lock().unwrap().push(job);
        Ok(id)
    }

    /// Una grabación que un apagón dejó abierta se cierra y se repara al volver a abrir.
    pub fn repair_recordings(&self) {
        for job in self.jobs.lock().unwrap().iter().filter(|j| j.req.kind == "record") {
            let path = {
                let mut i = job.info.lock().unwrap();
                if i.message != RECORDING {
                    continue;
                }
                i.message.clear();
                i.path.clone()
            };
            if let Some(path) = path {
                fix_index(job.clone(), path);
            }
        }
    }

    fn recording(&self, id: u64) -> Result<Arc<Job>, String> {
        let jobs = self.jobs.lock().unwrap();
        let job = jobs.iter().find(|j| j.id == id && j.req.kind == "record" && j.info.lock().unwrap().message == RECORDING);
        job.cloned().ok_or_else(|| "Esa grabación ya no está abierta".into())
    }

    pub fn record_chunk(&self, id: u64, data: &[u8]) -> Result<(), String> {
        let job = self.recording(id)?;
        let path = job.info.lock().unwrap().path.clone().ok_or("Sin archivo")?;
        let mut file = std::fs::OpenOptions::new().append(true).open(path).map_err(|e| e.to_string())?;
        file.write_all(data).and_then(|()| file.sync_data()).map_err(|e| format!("No pude escribir: {e}"))?;
        job.done.fetch_add(data.len() as u64, Ordering::SeqCst);
        job.total.store(job.done.load(Ordering::SeqCst), Ordering::SeqCst);
        Ok(())
    }

    pub fn record_stop(&self, id: u64) -> Result<(), String> {
        let job = self.recording(id)?;
        job.info.lock().unwrap().message.clear();
        let path = job.info.lock().unwrap().path.clone().ok_or("Sin archivo")?;
        fix_index(job, path);
        Ok(())
    }
}

/// El WebM recién grabado no trae duración ni índice: copiarlo con FFmpeg lo arregla.
fn fix_index(job: Arc<Job>, path: std::path::PathBuf) {
    std::thread::spawn(move || {
        let Some(ffmpeg) = crate::ytdlp::find_tool("ffmpeg") else { return };
        let fixed = path.with_extension("reparado.webm");
        let mut command = std::process::Command::new(ffmpeg);
        command.args(["-y", "-v", "error", "-i"]).arg(&path).args(["-c", "copy"]).arg(&fixed);
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
        let ok = command.status().is_ok_and(|s| s.success()) && fixed.metadata().is_ok_and(|m| m.len() > 0);
        if ok && std::fs::rename(&fixed, &path).is_ok() {
            if let Ok(m) = path.metadata() {
                job.done.store(m.len(), Ordering::SeqCst);
                job.total.store(m.len(), Ordering::SeqCst);
            }
        }
        let _ = std::fs::remove_file(fixed);
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_grabacion_se_guarda_trozo_a_trozo() {
        crate::test_env();
        let dir = std::env::temp_dir().join(format!("dl-grab-{}", std::process::id()));
        let manager = Manager::new();
        manager.config.lock().unwrap().private_folder = dir.clone();
        let id = manager.record_start("../historia", true).unwrap();
        manager.record_chunk(id, b"abc").unwrap();
        manager.record_chunk(id, b"def").unwrap();
        let path = manager.recording(id).unwrap().info.lock().unwrap().path.clone().unwrap();
        assert_eq!(path.parent(), Some(dir.as_path()));
        assert_eq!(std::fs::read(&path).unwrap(), b"abcdef");
        manager.record_stop(id).unwrap();
        assert!(manager.record_chunk(id, b"x").is_err());
        std::thread::sleep(std::time::Duration::from_millis(300));
        std::fs::remove_dir_all(dir).unwrap();
    }
}
