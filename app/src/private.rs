//! Descargas privadas: se guardan en otra carpeta y no salen en la pantalla principal,
//! la extensión, el teléfono ni los agentes. Es discreción: los archivos no se cifran.

use crate::job::{Job, DONE};
use crate::manager::Manager;
use crate::util::{part_path, unique_path};
use sha2::{Digest, Sha256};
use std::path::Path;
use std::sync::atomic::Ordering;

fn digest(salt: &str, pin: &str) -> String {
    Sha256::digest(format!("{salt}:{pin}")).iter().map(|b| format!("{b:02x}")).collect()
}

/// "sal$huella", o vacío si no se quiere PIN.
pub fn seal_pin(pin: &str) -> String {
    let pin = pin.trim();
    if pin.is_empty() {
        return String::new();
    }
    let salt = format!("{:x}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0));
    format!("{salt}${}", digest(&salt, pin))
}

pub fn pin_matches(sealed: &str, pin: &str) -> bool {
    sealed.split_once('$').map_or(sealed.is_empty(), |(salt, hash)| digest(salt, pin.trim()) == hash)
}

/// Mueve un archivo sin pisar otro; si la carpeta está en otro disco, lo copia.
fn move_file(from: &Path, dir: &Path) -> std::io::Result<std::path::PathBuf> {
    std::fs::create_dir_all(dir)?;
    let name = from.file_name().unwrap_or_default().to_string_lossy();
    let to = unique_path(dir, &name);
    if std::fs::rename(from, &to).is_err() {
        std::fs::copy(from, &to)?;
        std::fs::remove_file(from)?;
    }
    Ok(to)
}

impl Manager {
    /// Pasa una descarga terminada a privadas, o la devuelve, junto con su archivo.
    pub fn set_private(&self, job: &Job, private: bool) -> Result<(), String> {
        if job.state() != DONE {
            return Err("Espera a que termine la descarga".into());
        }
        let path = job.info.lock().unwrap().path.clone();
        if let Some(path) = path.filter(|p| p.is_file() && !part_path(p).exists()) {
            let dir = {
                let c = self.config.lock().unwrap();
                if private { c.private_folder.clone() } else { c.folder.clone() }
            };
            let to = move_file(&path, &dir).map_err(|e| format!("No pude mover el archivo: {e}"))?;
            job.info.lock().unwrap().path = Some(to);
        }
        job.private.store(private, Ordering::SeqCst);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::job::Request;

    #[test]
    fn el_pin_no_se_guarda_en_claro() {
        let sealed = seal_pin("4821");
        assert!(!sealed.contains("4821"));
        assert!(pin_matches(&sealed, "4821"));
        assert!(!pin_matches(&sealed, "4822"));
        assert!(pin_matches("", ""));
    }

    #[test]
    fn lo_privado_cambia_de_carpeta_y_no_se_lista() {
        crate::test_env();
        let base = std::env::temp_dir().join(format!("dl-priv-{}", std::process::id()));
        std::fs::create_dir_all(base.join("normal")).unwrap();
        std::fs::write(base.join("normal/a.txt"), "x").unwrap();
        let manager = Manager::new();
        {
            let mut c = manager.config.lock().unwrap();
            c.folder = base.join("normal");
            c.private_folder = base.join("privada");
        }
        let job = Job::new(990_001, Request { kind: "direct".into(), url: "https://a.example/a.txt".into(), ..Default::default() });
        job.state.store(DONE, Ordering::SeqCst);
        job.info.lock().unwrap().path = Some(base.join("normal/a.txt"));
        manager.jobs.lock().unwrap().push(job.clone());
        manager.set_private(&job, true).unwrap();
        assert!(base.join("privada/a.txt").is_file() && !base.join("normal/a.txt").exists());
        assert!(!manager.status().to_string().contains("990001"));
        assert!(manager.status_where(|j| j.id == 990_001).to_string().contains("990001"));
        assert_eq!(manager.job_dir(&job), base.join("privada"));
        std::fs::remove_dir_all(base).unwrap();
    }
}
