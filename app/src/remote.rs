//! Control desde el teléfono en la red local. Cada orden va firmada.

use crate::manager::Manager;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::net::{IpAddr, Ipv4Addr, UdpSocket};
use std::sync::Arc;
use std::time::Duration;
use tiny_http::{Header, Method, Response, Server};

pub const PORT: u16 = 47801;
const PAGE: &str = include_str!("remote.html");
const SECRET: &str = "telefono.clave";

/// La dirección de este equipo en la red local; solo si es privada.
pub fn lan_ip() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    // connect en UDP no envía nada: solo elige la interfaz de salida.
    socket.connect("192.0.2.1:9").ok()?;
    match socket.local_addr().ok()?.ip() {
        IpAddr::V4(ip) if ip.is_private() => Some(ip),
        _ => None,
    }
}

/// Dirección para el código QR. La clave va tras "#": el navegador no la envía.
pub fn link() -> Option<String> {
    Some(format!("http://{}:{PORT}/#{}", lan_ip()?, crate::security::secret(SECRET)?))
}

/// Desvincula los teléfonos anteriores.
pub fn forget() {
    let _ = std::fs::remove_file(crate::manager::config_path().with_file_name(SECRET));
}

/// Todo lo que un teléfono puede pedir. No abre, borra ni lee archivos.
pub fn action(manager: &Arc<Manager>, v: &serde_json::Value) -> (u16, String) {
    let error = |code, text: &str| (code, serde_json::json!({ "error": text }).to_string());
    let job = v["id"].as_u64().and_then(|id| manager.jobs.lock().unwrap().iter().find(|j| j.id == id && j.req.kind != "convert" && !j.private.load(std::sync::atomic::Ordering::SeqCst)).cloned());
    use crate::job::{CANCELLED, FAILED, PAUSED, QUEUED, RUNNING};
    match v["action"].as_str().unwrap_or("") {
        "status" => {
            let jobs = manager.jobs.lock().unwrap();
            let list: Vec<_> = jobs
                .iter()
                .rev()
                .filter(|j| j.req.kind != "convert" && !j.private.load(std::sync::atomic::Ordering::SeqCst))
                .take(50)
                .map(|j| {
                    let i = j.info.lock().unwrap();
                    // Sin direcciones ni rutas: el nombre puede ser una URL mientras no se conoce.
                    let name = if i.name.contains("://") { "Descarga sin nombre" } else { i.name.as_str() };
                    let total = j.total.load(std::sync::atomic::Ordering::Relaxed);
                    let done = j.done.load(std::sync::atomic::Ordering::Relaxed);
                    let state = ["queued", "running", "paused", "done", "failed", "cancelled"][j.state() as usize];
                    serde_json::json!({
                        "id": j.id,
                        "name": name,
                        "state": state,
                        "percent": if total > 0 { (done.min(total) * 100 / total) as u8 } else { 0 },
                    })
                })
                .collect();
            (200, serde_json::json!({ "jobs": list }).to_string())
        }
        "add" => {
            let added = crate::server::agent_request(v["url"].as_str().unwrap_or(""), "").and_then(|mut r| {
                r.agent = false;
                r.public_only = true;
                r.private = false;
                r.folder = "Teléfono".into();
                manager.add(r)
            });
            match added {
                Ok(id) => (200, serde_json::json!({ "id": id }).to_string()),
                Err(e) => error(400, &e),
            }
        }
        "pauseAll" => {
            manager.pause_all();
            (200, "{}".into())
        }
        "resumeAll" => {
            manager.resume_all();
            (200, "{}".into())
        }
        name @ ("pause" | "resume" | "cancel") => {
            let Some(job) = job else { return error(404, "Esa descarga ya no está") };
            match name {
                "pause" if matches!(job.state(), QUEUED | RUNNING) => manager.stop(&job, PAUSED),
                "resume" if matches!(job.state(), PAUSED | FAILED | CANCELLED) => manager.resume(&job),
                "cancel" => manager.cancel(job.id),
                _ => {}
            }
            (200, "{}".into())
        }
        _ => error(404, "No existe"),
    }
}

fn reply(code: u16, kind: &str, body: String) -> Response<std::io::Cursor<Vec<u8>>> {
    let header = |k: &str, v: &str| Header::from_bytes(k.as_bytes(), v.as_bytes()).unwrap();
    Response::from_string(body)
        .with_status_code(code)
        .with_header(header("Content-Type", kind))
        .with_header(header("Cache-Control", "no-store"))
        .with_header(header("Referrer-Policy", "no-referrer"))
        .with_header(header("X-Frame-Options", "DENY"))
        .with_header(header("Content-Security-Policy", "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; connect-src 'self'"))
}

fn serve(server: Server, host: String, manager: &Arc<Manager>, secret: String) {
    let mut guard = Guard::new(secret.clone());
    // Termina si se apaga la opción o se genera otra clave.
    while manager.config.lock().unwrap().phone && crate::security::secret(SECRET).as_deref() == Some(&secret) {
        let Ok(Some(mut req)) = server.recv_timeout(Duration::from_millis(500)) else { continue };
        let header = |name: &'static str| req.headers().iter().find(|h| h.field.equiv(name)).map(|h| h.value.as_str().to_string()).unwrap_or_default();
        // Comprobar Host evita que una web externa apunte su dominio a este equipo.
        let ours = header("Host") == host;
        let signature = header("X-Firma");
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let response = match (req.method(), req.url()) {
            (Method::Get, "/") if ours => reply(200, "text/html; charset=utf-8", PAGE.replace("__AHORA__", &now.to_string())),
            (Method::Post, "/api") if ours => {
                let mut body = Vec::new();
                let _ = req.as_reader().take(8 << 10).read_to_end(&mut body);
                if guard.check(&body, &signature, now) {
                    let (code, text) = action(manager, &serde_json::from_slice(&body).unwrap_or_default());
                    reply(code, "application/json; charset=utf-8", text)
                } else {
                    reply(403, "application/json", r#"{"error":"Vuelve a escanear el código"}"#.into())
                }
            }
            _ => reply(404, "text/plain", String::new()),
        };
        let _ = req.respond(response);
    }
}

/// Abre el puerto solo mientras la opción está activada.
pub fn start(manager: Arc<Manager>) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(1));
        if !manager.config.lock().unwrap().phone {
            continue;
        }
        let (Some(ip), Some(secret)) = (lan_ip(), crate::security::secret(SECRET)) else { continue };
        if let Ok(server) = Server::http((IpAddr::V4(ip), PORT)) {
            serve(server, format!("{ip}:{PORT}"), &manager, secret);
        }
    });
}

/// Comprueba firma, hora y que la orden no sea repetida.
pub struct Guard {
    secret: String,
    used: std::collections::HashMap<String, u64>,
}

/// HMAC-SHA256 en hexadecimal.
pub fn sign(secret: &str, body: &[u8]) -> String {
    let mut key = [0u8; 64];
    if secret.len() > 64 {
        key[..32].copy_from_slice(&Sha256::digest(secret));
    } else {
        key[..secret.len()].copy_from_slice(secret.as_bytes());
    }
    let pad = |x: u8| key.map(|k| k ^ x);
    let inner = Sha256::new().chain_update(pad(0x36)).chain_update(body).finalize();
    crate::vault::hex(&Sha256::new().chain_update(pad(0x5c)).chain_update(inner).finalize())
}

const WINDOW: u64 = 120;

impl Guard {
    pub fn new(secret: String) -> Self {
        Guard { secret, used: Default::default() }
    }
    pub fn check(&mut self, body: &[u8], signature: &str, now: u64) -> bool {
        if !crate::security::same(&sign(&self.secret, body), signature) {
            return false;
        }
        let Ok(v) = serde_json::from_slice::<serde_json::Value>(body) else { return false };
        let (Some(ts), Some(nonce)) = (v["ts"].as_u64(), v["nonce"].as_str()) else { return false };
        if ts.abs_diff(now) > WINDOW || !(8..=64).contains(&nonce.len()) {
            return false;
        }
        self.used.retain(|_, t| t.abs_diff(now) <= WINDOW);
        self.used.insert(nonce.to_string(), ts).is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hmac_estandar() {
        // RFC 4231, caso 2.
        assert_eq!(sign("Jefe", b"what do ya want for nothing?"), "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843");
    }

    #[test]
    fn solo_ordenes_firmadas_recientes_y_una_vez() {
        let mut g = Guard::new("clave".into());
        let body = br#"{"ts":1000,"nonce":"abc12345","action":"status"}"#;
        let good = sign("clave", body);
        assert!(!g.check(body, &sign("otra", body), 1000));
        assert!(!g.check(body, "", 1000));
        assert!(!g.check(body, &good, 2000), "demasiado vieja");
        assert!(g.check(body, &good, 1010));
        assert!(!g.check(body, &good, 1011), "repetida");
    }

    #[test]
    fn el_telefono_no_ve_rutas_ni_llega_a_la_red_interna() {
        crate::test_env();
        let m = crate::manager::Manager::new();
        *m.start_at.lock().unwrap() = Some(chrono::Local::now() + chrono::Duration::hours(1));
        let call = |v: serde_json::Value| action(&m, &v);
        assert_eq!(call(serde_json::json!({"action":"add","url":"http://192.168.1.1/a.zip"})).0, 400);
        assert_eq!(call(serde_json::json!({"action":"add","url":"file:///etc/passwd"})).0, 400);
        assert_eq!(call(serde_json::json!({"action":"add","url":"http://93.184.216.34/privado/a.zip?token=XYZ"})).0, 200);
        let (code, body) = call(serde_json::json!({"action":"status"}));
        assert_eq!(code, 200);
        assert!(!body.contains("token=XYZ") && !body.contains("/privado/") && !body.contains("path"), "{body}");
        let id = m.jobs.lock().unwrap().iter().find(|j| j.req.url.contains("93.184")).unwrap().clone();
        assert!(id.req.public_only && !id.req.agent);
        assert_eq!(call(serde_json::json!({"action":"pause","id":id.id})).0, 200);
        assert_eq!(id.state(), crate::job::PAUSED);
        assert_eq!(call(serde_json::json!({"action":"cancel","id":id.id})).0, 200);
        assert_eq!(call(serde_json::json!({"action":"open","id":id.id})).0, 404);
    }
}
