use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Cookie {
    pub domain: String,
    pub host_only: bool,
    pub path: String,
    pub secure: bool,
    pub expiration_date: Option<f64>,
    pub name: String,
    pub value: String,
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Request {
    /// "direct" | "video" | "audio" | "text" | "transcript"
    pub kind: String,
    pub url: String,
    pub title: String,
    pub filename: String,
    pub referer: String,
    pub user_agent: String,
    pub quality: String,
    #[serde(skip_serializing)]
    pub text: String,
    /// Miniatura que vio la extensión (og:image o póster).
    pub thumbnail: String,
    /// Manifiesto detectado, por si yt-dlp no entiende la página.
    pub fallback: String,
    /// Idiomas de subtítulos separados por comas; vacío = sin subtítulos.
    pub subs: String,
    /// Recorte: "1:30", "90" o "1:02:03". Vacíos = video completo.
    pub start: String,
    pub end: String,
    /// Idioma de la pista de audio ("es", "en"); vacío = la original.
    pub audio_lang: String,
    /// Meter los subtítulos dentro del video en vez de archivos .srt.
    pub embed_subs: bool,
    /// Quitar tramos patrocinados (SponsorBlock, solo YouTube).
    pub sponsorblock: bool,
    /// Guardar aparte la miniatura.
    pub save_thumbnail: bool,
    /// Subcarpeta y número de orden (listas y grupos).
    pub folder: String,
    pub number: u32,
    /// Huella esperada del archivo; vacía = no se comprueba.
    pub sha256: String,
    /// Lo pidió un agente de IA: solo direcciones públicas. Lo fija la aplicación.
    pub agent: bool,
    /// Viene de un hilo o del teléfono: solo direcciones públicas. Lo fija la aplicación.
    pub public_only: bool,
    /// Nunca se escriben en claro: el historial solo guarda una copia cifrada.
    #[serde(skip_serializing)]
    pub cookies: Vec<Cookie>,
    /// Va a la carpeta privada y no se muestra en la pantalla principal.
    #[serde(default)]
    pub private: bool,
    /// Archivos elegidos de un torrent; vacío = todos.
    #[serde(default)]
    pub files: Vec<usize>,
}

impl Request {
    /// Pide lo mismo: mismo origen y mismo resultado. La sesión y la miniatura no cuentan.
    pub fn same_download(&self, o: &Request) -> bool {
        let key = |r: &Request| (r.kind.clone(), r.url.clone(), r.quality.clone(), r.filename.clone(), r.folder.clone(), r.text.clone(), r.start.clone(), r.end.clone());
        let extras = |r: &Request| (r.subs.clone(), r.audio_lang.clone(), r.embed_subs, r.sponsorblock, r.save_thumbnail, r.sha256.clone(), r.agent, r.public_only);
        key(self) == key(o) && extras(self) == extras(o)
    }
}

pub const QUEUED: u8 = 0;
pub const RUNNING: u8 = 1;
pub const PAUSED: u8 = 2;
pub const DONE: u8 = 3;
pub const FAILED: u8 = 4;
pub const CANCELLED: u8 = 5;

#[derive(Serialize, Deserialize, Clone, Copy)]
pub struct Chunk {
    pub pos: u64,
    pub end: u64,
}

#[derive(Serialize, Deserialize, Clone, Default)]
#[serde(default)]
pub struct Meta {
    pub title: Option<String>,
    pub uploader: Option<String>,
    pub duration: Option<f64>,
    pub height: Option<u32>,
    pub thumbnail: Option<String>,
}

/// Miniatura ya decodificada: ancho, alto y píxeles RGBA.
pub type Thumb = std::sync::Arc<(usize, usize, Vec<u8>)>;

#[derive(Default)]
pub struct Info {
    pub meta: Meta,
    pub thumb: Option<Thumb>,
    pub name: String,
    pub path: Option<PathBuf>,
    pub message: String,
    pub speed: f64,
    /// Estado de la descarga por segmentos, para poder reanudar.
    pub chunks: Vec<Chunk>,
    /// ETag o fecha del archivo en el servidor.
    pub validator: String,
}

pub struct Job {
    pub id: u64,
    pub req: Request,
    pub state: AtomicU8,
    /// Cambia en cada pausa o cancelación: los hilos viejos se retiran.
    pub generation: AtomicU64,
    pub done: AtomicU64,
    pub total: AtomicU64,
    pub info: Mutex<Info>,
    /// Cookies ya cifradas, para no volver a cifrarlas en cada guardado.
    pub sealed: std::sync::OnceLock<Option<String>>,
    /// Bytes por segundo permitidos; 0 = sin límite.
    pub limit: AtomicU64,
    /// Guardar en una subcarpeta según el tipo de archivo.
    pub by_type: AtomicBool,
    /// Momento en que se puede seguir leyendo sin pasar el límite.
    slot: Mutex<Option<Instant>>,
    /// Estaba en marcha o en cola cuando se cerró la aplicación.
    pub interrupted: AtomicBool,
    /// Empieza como lo pidió la solicitud y puede cambiar después.
    pub private: AtomicBool,
}

impl Job {
    pub fn new(id: u64, req: Request) -> Arc<Job> {
        let name = if !req.filename.is_empty() {
            req.filename.clone()
        } else if !req.title.is_empty() {
            req.title.clone()
        } else {
            req.url.clone()
        };
        let private = req.private;
        Arc::new(Job {
            id,
            req,
            state: AtomicU8::new(QUEUED),
            generation: AtomicU64::new(0),
            done: AtomicU64::new(0),
            total: AtomicU64::new(0),
            info: Mutex::new(Info { name, ..Default::default() }),
            sealed: Default::default(),
            limit: AtomicU64::new(0),
            by_type: AtomicBool::new(false),
            slot: Mutex::new(None),
            interrupted: AtomicBool::new(false),
            private: AtomicBool::new(private),
        })
    }
    /// Frena a los hilos de una descarga para que, sumados, respeten el límite.
    pub fn throttle(&self, bytes: usize) {
        let limit = self.limit.load(Ordering::Relaxed);
        if limit == 0 {
            return;
        }
        let now = Instant::now();
        let until = {
            let mut slot = self.slot.lock().unwrap();
            let next = slot.map_or(now, |s| s.max(now)) + Duration::from_secs_f64(bytes as f64 / limit as f64);
            *slot = Some(next);
            next
        };
        std::thread::sleep(until.saturating_duration_since(now));
    }
    pub fn state(&self) -> u8 {
        self.state.load(Ordering::SeqCst)
    }
    pub fn alive(&self, generation: u64) -> bool {
        self.generation.load(Ordering::SeqCst) == generation
    }
}
