//! Puerta local para la extensión. Solo escucha en 127.0.0.1 y solo acepta a nuestra extensión.
use crate::manager::Manager;
use crate::ytdlp;
use std::io::Read;
use std::sync::Arc;
use tiny_http::{Header, Method, Request, Response, Server};

pub const PORT: u16 = 47800;
const ORIGIN: &str = "chrome-extension://goepaebblggclofakcahhbonfpafhacm";

#[derive(serde::Deserialize, Default)]
#[serde(default)]
struct Batch {
    items: Vec<crate::job::Request>,
    cookies: Vec<crate::job::Cookie>,
}

pub fn bind() -> Option<Server> {
    Server::http(("127.0.0.1", PORT)).ok()
}

pub fn serve(server: Server, manager: Arc<Manager>) {
    for req in server.incoming_requests() {
        let manager = manager.clone();
        std::thread::spawn(move || handle(req, &manager));
    }
}

#[derive(serde::Deserialize)]
struct AgentAdd {
    enlaces: Vec<String>,
    #[serde(default)]
    calidad: String,
}

fn agent_request(url: &str, quality: &str) -> Result<crate::job::Request, String> {
    let parsed = url::Url::parse(url).map_err(|_| "Enlace no válido".to_string())?;
    crate::security::public_url(&parsed)?;
    let (kind, quality) = match quality {
        "mp3" => ("audio", "mp3"),
        "archivo" => ("direct", ""),
        "1080" | "720" | "480" => ("video", quality),
        "mejor" => ("video", ""),
        _ if crate::batch::is_file(parsed.as_str()) => ("direct", ""),
        _ => ("video", ""),
    };
    Ok(crate::job::Request { kind: kind.into(), url: url.into(), quality: quality.into(), folder: "Agentes".into(), agent: true, ..Default::default() })
}

/// Órdenes de agentes: solo ven y tocan lo que ellos mismos pidieron.
fn agent(route: &str, data: &[u8], manager: &Arc<Manager>) -> (u16, String) {
    let mine = |id: u64| manager.jobs.lock().unwrap().iter().any(|j| j.id == id && j.req.agent);
    match route {
        "/agent/add" => match serde_json::from_slice::<AgentAdd>(data) {
            Ok(a) if !a.enlaces.is_empty() && a.enlaces.len() <= 100 => {
                let results: Vec<_> = a
                    .enlaces
                    .iter()
                    .map(|u| match agent_request(u, &a.calidad).and_then(|r| manager.add(r)) {
                        Ok(id) => serde_json::json!({ "enlace": u, "id": id }),
                        Err(e) => serde_json::json!({ "enlace": u, "error": e }),
                    })
                    .collect();
                (200, serde_json::json!({ "descargas": results }).to_string())
            }
            _ => error(400, "envía entre 1 y 100 enlaces"),
        },
        "/agent/status" => {
            let mut status = manager.status();
            if let Some(list) = status["jobs"].as_array_mut() {
                list.retain(|j| j["id"].as_u64().is_some_and(mine));
            }
            (200, status.to_string())
        }
        "/agent/cancel" => match serde_json::from_slice::<serde_json::Value>(data).ok().and_then(|v| v["id"].as_u64()) {
            Some(id) if mine(id) => {
                manager.cancel(id);
                (200, "{}".into())
            }
            _ => error(404, "no es una descarga pedida por un agente"),
        },
        _ => error(404, "no existe"),
    }
}

fn handle(mut req: Request, manager: &Arc<Manager>) {
    let header = |name: &'static str| {
        req.headers()
            .iter()
            .find(|h| h.field.equiv(name))
            .map(|h| h.value.as_str().to_string())
            .unwrap_or_default()
    };
    // Una página web no puede falsificar Origin; Host evita el "DNS rebinding".
    let local = header("Host") == format!("127.0.0.1:{PORT}");
    let extension = local && header("Origin") == ORIGIN;
    // Los agentes no son un navegador (sin Origin) y presentan el token guardado en este equipo.
    let token = header("X-Descargalo-Token");
    let is_agent = local && header("Origin").is_empty() && !token.is_empty() && req.url().starts_with("/agent/");
    let (code, body) = if is_agent {
        if !manager.config.lock().unwrap().agents {
            error(403, "Activa \"Permitir agentes de IA\" en Ajustes de Descárgalo")
        } else if *req.method() != Method::Post || !crate::security::token().is_some_and(|t| crate::security::same(&t, &token)) {
            error(403, "no autorizado")
        } else {
            let mut data = Vec::new();
            let _ = req.as_reader().take(1 << 20).read_to_end(&mut data);
            agent(req.url(), &data, manager)
        }
    } else if !extension {
        error(403, "no autorizado")
    } else if *req.method() != Method::Post {
        error(405, "usa POST")
    } else {
        let mut data = Vec::new();
        let _ = req.as_reader().take(8 << 20).read_to_end(&mut data);
        match req.url() {
            "/ping" => (200, format!(r#"{{"app":"descargalo","version":"{}"}}"#, env!("CARGO_PKG_VERSION"))),
            "/status" => (200, manager.status().to_string()),
            "/cancel" => match serde_json::from_slice::<serde_json::Value>(&data).ok().and_then(|v| v["id"].as_u64()) {
                Some(id) => {
                    manager.cancel(id);
                    (200, "{}".into())
                }
                None => error(400, "datos no válidos"),
            },
            "/add" => match serde_json::from_slice(&data) {
                Ok(job) => match manager.add(crate::job::Request { agent: false, ..job }) {
                    Ok(id) => (200, format!(r#"{{"id":{id}}}"#)),
                    Err(e) => error(400, &e),
                },
                Err(_) => error(400, "datos no válidos"),
            },
            "/info" => match serde_json::from_slice(&data) {
                Ok(job) => match ytdlp::probe(&job) {
                    Ok(info) => (200, info.to_string()),
                    Err(e) => error(400, &e),
                },
                Err(_) => error(400, "datos no válidos"),
            },
            "/batch" => match serde_json::from_slice::<Batch>(&data) {
                Ok(batch) if !batch.items.is_empty() && batch.items.len() <= 300 => {
                    let mut ids = Vec::new();
                    let mut failed = 0;
                    for mut item in batch.items {
                        // La sesión se envía una sola vez para todo el grupo.
                        if item.cookies.is_empty() {
                            item.cookies = batch.cookies.clone();
                        }
                        item.agent = false;
                        match manager.add(item) {
                            Ok(id) => ids.push(id),
                            Err(_) => failed += 1,
                        }
                    }
                    (200, serde_json::json!({ "ids": ids, "failed": failed }).to_string())
                }
                _ => error(400, "datos no válidos"),
            },
            "/playlist" => match serde_json::from_slice(&data) {
                Ok(job) => match ytdlp::playlist(&job) {
                    Ok(list) => (200, list.to_string()),
                    Err(e) => error(400, &e),
                },
                Err(_) => error(400, "datos no válidos"),
            },
            "/clear" => {
                manager.clear_finished();
                (200, "{}".into())
            }
            _ => error(404, "no existe"),
        }
    };
    let json = Header::from_bytes(&b"Content-Type"[..], &b"application/json"[..]).unwrap();
    let _ = req.respond(Response::from_string(body).with_status_code(code).with_header(json));
}

fn error(code: u16, message: &str) -> (u16, String) {
    (code, serde_json::json!({ "error": message }).to_string())
}
