//! Torrents y magnet con librqbit. Compartir está apagado salvo que se active.
//! En un torrent los demás participantes ven la IP del equipo.

use crate::job::{Job, Request};
use librqbit::{AddTorrent, AddTorrentOptions, AddTorrentResponse, Session, SessionOptions};
use std::num::NonZeroU32;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::Duration;

/// Lo cambia Ajustes; se aplica al reiniciar, cuando la sesión aún no existe.
pub static SEED: AtomicBool = AtomicBool::new(false);

pub fn is_torrent(url: &str) -> bool {
    let low = url.trim().to_ascii_lowercase();
    low.starts_with("magnet:?") || low.split(['?', '#']).next().is_some_and(|p| p.ends_with(".torrent"))
}

fn runtime() -> &'static tokio::runtime::Runtime {
    static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    RUNTIME.get_or_init(|| tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("hilos para torrents"))
}

async fn session(dir: &Path) -> Result<Arc<Session>, String> {
    static SESSION: tokio::sync::OnceCell<Arc<Session>> = tokio::sync::OnceCell::const_new();
    SESSION
        .get_or_try_init(|| async {
            let mut options = SessionOptions { disable_upload: !SEED.load(Ordering::SeqCst), ..Default::default() };
            // Las pruebas no salen a la red: sin DHT ni anuncios.
            if cfg!(test) {
                options.dht = None;
                options.disable_local_service_discovery = true;
                options.ipv4_only = true;
            }
            Session::new_with_opts(dir.to_path_buf(), options).await.map_err(|e| format!("No pude iniciar los torrents: {e:#}"))
        })
        .await
        .cloned()
}

/// Un magnet, un enlace a un .torrent o un .torrent del equipo.
fn source(url: &str) -> Result<AddTorrent<'static>, String> {
    let low = url.to_ascii_lowercase();
    if low.starts_with("magnet:?") || low.starts_with("http://") || low.starts_with("https://") {
        return Ok(AddTorrent::from_url(url.to_string()));
    }
    let data = std::fs::read(url).map_err(|e| format!("No pude leer el .torrent: {e}"))?;
    Ok(AddTorrent::from_bytes(data))
}

/// Archivos que trae, para elegir antes de bajar. Un magnet puede tardar en responder.
pub fn list(url: &str, dir: &Path) -> Result<Vec<(String, u64)>, String> {
    runtime().block_on(async {
        let session = session(dir).await?;
        let options = AddTorrentOptions { list_only: true, ..Default::default() };
        let response = tokio::time::timeout(Duration::from_secs(120), session.add_torrent(source(url)?, Some(options)))
            .await
            .map_err(|_| "Nadie respondió con la lista de archivos. Prueba más tarde".to_string())?
            .map_err(|e| format!("No pude abrir el torrent: {e:#}"))?;
        let AddTorrentResponse::ListOnly(found) = response else { return Err("Ese torrent ya se está descargando".into()) };
        let files = found.info.iter_file_details().map(|f| (f.filename.to_string(), f.len)).collect();
        Ok(files)
    })
}

pub fn download(job: &Job, dir: &Path, generation: u64) -> Result<bool, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("No pude crear la carpeta: {e}"))?;
    let Request { url, files, .. } = &job.req;
    runtime().block_on(async {
        let session = session(dir).await?;
        let options = AddTorrentOptions {
            output_folder: Some(dir.to_string_lossy().into_owned()),
            only_files: (!files.is_empty()).then(|| files.clone()),
            // Reanudar: comprueba lo que ya hay en disco y baja solo lo que falta.
            overwrite: true,
            #[cfg(test)]
            initial_peers: tests::PEERS.lock().unwrap().clone(),
            ratelimits: librqbit::limits::LimitsConfig {
                download_bps: NonZeroU32::new(job.limit.load(Ordering::Relaxed).min(u32::MAX as u64) as u32),
                upload_bps: None,
            },
            ..Default::default()
        };
        job.info.lock().unwrap().message = "Buscando el torrent...".into();
        let adding = session.add_torrent(source(url)?, Some(options));
        tokio::pin!(adding);
        let response = loop {
            tokio::select! {
                r = &mut adding => break r.map_err(|e| format!("No pude abrir el torrent: {e:#}"))?,
                _ = tokio::time::sleep(Duration::from_millis(300)) => if !job.alive(generation) { return Ok(false) },
            }
        };
        let (id, handle) = match response {
            AddTorrentResponse::Added(id, h) => (id, h),
            AddTorrentResponse::AlreadyManaged(..) => return Err("Ese torrent ya está en la lista".into()),
            AddTorrentResponse::ListOnly(_) => return Err("Error interno".into()),
        };
        if let Some(name) = handle.name() {
            let mut i = job.info.lock().unwrap();
            i.path = Some(dir.join(&name));
            i.name = name;
        }
        let result = loop {
            tokio::time::sleep(Duration::from_millis(500)).await;
            if !job.alive(generation) {
                break Ok(false);
            }
            let stats = handle.stats();
            job.total.store(stats.total_bytes, Ordering::SeqCst);
            job.done.store(stats.progress_bytes, Ordering::SeqCst);
            {
                let mut i = job.info.lock().unwrap();
                i.speed = stats.live.as_ref().map_or(0.0, |l| l.download_speed.mbps * 1_048_576.0);
                i.message = if i.speed > 0.0 || stats.finished { String::new() } else { "Buscando pares...".into() };
            }
            if let Some(e) = stats.error {
                break Err(e);
            }
            if stats.finished {
                break Ok(true);
            }
        };
        // Con compartir apagado no queda nada activo al terminar. Los archivos se conservan.
        if !matches!(result, Ok(true)) || !SEED.load(Ordering::SeqCst) {
            let _ = session.delete(id.into(), false).await;
        }
        result
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    pub static PEERS: std::sync::Mutex<Option<Vec<std::net::SocketAddr>>> = std::sync::Mutex::new(None);

    #[test]
    fn baja_de_un_par_local_y_llega_identico() {
        if std::net::UdpSocket::bind("[::]:0").is_err() {
            return eprintln!("Sin IPv6 en esta máquina: la biblioteca de torrents lo necesita");
        }
        let base = std::env::temp_dir().join(format!("dl-torrent-{}", std::process::id()));
        std::fs::create_dir_all(base.join("origen")).unwrap();
        let body: Vec<u8> = (0..600_000u32).map(|i| (i.wrapping_mul(2654435761) >> 11) as u8).collect();
        std::fs::write(base.join("origen/dato.bin"), &body).unwrap();
        // Quien comparte vive en esta misma máquina.
        let (_seeder, address, bytes) = runtime().block_on(async {
            let spawner = librqbit::spawn_utils::BlockingSpawner::new(2);
            let torrent = librqbit::create_torrent(&base.join("origen/dato.bin"), Default::default(), &spawner).await.unwrap();
            let bytes = torrent.as_bytes().unwrap();
            let options = SessionOptions {
                dht: None,
                listen: Some(librqbit::ListenerOptions { listen_addr: "127.0.0.1:0".parse().unwrap(), ipv4_only: true, ..Default::default() }),
                disable_local_service_discovery: true,
                ipv4_only: true,
                ..Default::default()
            };
            let seeder = Session::new_with_opts(base.join("origen"), options).await.unwrap();
            let add = AddTorrentOptions { overwrite: true, ..Default::default() };
            let handle = seeder.add_torrent(AddTorrent::from_bytes(bytes.clone()), Some(add)).await.unwrap().into_handle().unwrap();
            handle.wait_until_completed().await.unwrap();
            let port = seeder.listen_addr().unwrap().port();
            (seeder, std::net::SocketAddr::from(([127, 0, 0, 1], port)), bytes)
        });
        *PEERS.lock().unwrap() = Some(vec![address]);
        let file = base.join("x.torrent");
        std::fs::write(&file, &bytes).unwrap();
        let job = Job::new(1, Request { kind: "torrent".into(), url: file.display().to_string(), ..Default::default() });
        assert_eq!(download(&job, &base.join("destino"), 0), Ok(true));
        assert!(std::fs::read(base.join("destino/dato.bin")).unwrap() == body);
        // Tras un apagón queda medio archivo con basura: se completa y se corrige.
        let mut half = body[..body.len() / 2].to_vec();
        half[10] ^= 0xff;
        std::fs::write(base.join("destino/dato.bin"), &half).unwrap();
        let again = Job::new(2, job.req.clone());
        assert_eq!(download(&again, &base.join("destino"), 0), Ok(true));
        assert!(std::fs::read(base.join("destino/dato.bin")).unwrap() == body);
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn reconoce_magnet_y_torrent() {
        assert!(is_torrent("magnet:?xt=urn:btih:abc"));
        assert!(is_torrent("https://a.example/x.torrent?id=1"));
        assert!(!is_torrent("https://a.example/x.zip"));
        assert!(!is_torrent("https://a.example/?f=.torrent"));
    }
}
