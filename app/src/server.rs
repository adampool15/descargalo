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

fn handle(mut req: Request, manager: &Arc<Manager>) {
    let header = |name: &'static str| {
        req.headers()
            .iter()
            .find(|h| h.field.equiv(name))
            .map(|h| h.value.as_str().to_string())
            .unwrap_or_default()
    };
    // Una página web no puede falsificar Origin; Host evita el "DNS rebinding".
    let allowed = header("Origin") == ORIGIN && header("Host") == format!("127.0.0.1:{PORT}");
    let (code, body) = if !allowed {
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
                Ok(job) => match manager.add(job) {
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
