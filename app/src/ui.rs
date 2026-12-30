mod extra;
mod help;
mod options;
mod settings;
mod theme;

use theme::palette;

use crate::job::*;
use crate::manager::Manager;
use crate::util::{duration, human, quality_label};
use crate::ytdlp::{hidden};
use eframe::egui::{self, vec2, Color32, RichText, Rounding, Stroke};
use std::collections::{HashMap, HashSet};
use std::process::Command;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const ICON: &[u8] = include_bytes!("../../extension/icon128.png");

const MODES: [(&str, &str, &str); 14] = [
    ("Video, mejor calidad", "video", ""),
    ("Video 2160p (4K)", "video", "2160"),
    ("Video 1440p", "video", "1440"),
    ("Video 1080p", "video", "1080"),
    ("Video 720p", "video", "720"),
    ("Video 480p", "video", "480"),
    ("Audio MP3", "audio", "mp3"),
    ("Audio M4A", "audio", "m4a"),
    ("Audio Opus", "audio", "opus"),
    ("Audio FLAC", "audio", "flac"),
    ("Audio WAV", "audio", "wav"),
    ("Audio original", "audio", ""),
    ("Transcripción (.txt)", "transcript", ""),
    ("Archivo directo", "direct", ""),
];
const BATCH_FORMATS: [(&str, &str, &str); 5] =
    [("Automático", "", ""), ("Archivo directo", "direct", ""), ("Video, mejor calidad", "video", ""), ("Video 720p", "video", "720"), ("Audio MP3", "audio", "mp3")];
const AFTER: [&str; 3] = ["No hacer nada", "Suspender el equipo", "Apagar el equipo"];
const TABS: [&str; 4] = ["Todas", "En curso", "Completadas", "Con error"];

struct App {
    manager: Arc<Manager>,
    url: String,
    mode: usize,
    tab: usize,
    missing: Vec<&'static str>,
    checked: Instant,
    textures: HashMap<u64, egui::TextureHandle>,
    logo: egui::TextureHandle,
    opts: options::Options,
    /// Pestaña abierta en Ajustes.
    section: usize,
    help: bool,
    search: String,
    notice: String,
    selecting: bool,
    selected: HashSet<u64>,
    playlist: Option<Playlist>,
    batch: Option<String>,
    batch_format: usize,
    settings: bool,
    program: String,
    /// 0 nada, 1 suspender, 2 apagar. No se guarda: se elige cada vez.
    after: usize,
    /// Hubo descargas en marcha desde que se eligió la acción.
    armed: bool,
    /// Descargas que deben terminar bien antes de la acción final.
    watched: std::collections::HashSet<u64>,
    countdown: Option<Instant>,
    relink: Option<(u64, String)>,
    finished: usize,
    copied: Arc<Mutex<Option<String>>>,
    offer: Option<String>,
    checksum: Arc<Mutex<Option<String>>>,
    extra: extra::Extra,
    tray: Option<crate::tray::Handle>,
}

struct Entry {
    url: String,
    title: String,
    duration: Option<f64>,
    chosen: bool,
}

/// Lista de reproducción: se consulta en segundo plano y se elige qué bajar.
struct Playlist {
    result: Arc<Mutex<Option<Result<serde_json::Value, String>>>>,
    title: String,
    entries: Vec<Entry>,
    error: String,
}

/// Avisa cuando se copia un enlace a un archivo o a un video. Nunca descarga solo.
fn watch_clipboard(manager: Arc<Manager>, found: Arc<Mutex<Option<String>>>, ctx: egui::Context) {
    std::thread::spawn(move || {
        let mut clipboard: Option<arboard::Clipboard> = None;
        let mut last: Option<String> = None;
        loop {
            std::thread::sleep(Duration::from_millis(800));
            if !manager.config.lock().unwrap().clipboard {
                // Al reactivar no se ofrece lo que ya estaba copiado.
                last = None;
                clipboard = None;
                continue;
            }
            if clipboard.is_none() {
                clipboard = arboard::Clipboard::new().ok();
            }
            let Some(text) = clipboard.as_mut().and_then(|c| c.get_text().ok()) else { continue };
            let text = text.trim().to_string();
            let first = last.is_none();
            if last.as_deref() == Some(text.as_str()) {
                continue;
            }
            last = Some(text.clone());
            if !first && downloadable(&text) {
                *found.lock().unwrap() = Some(text);
                ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(egui::UserAttentionType::Informational));
                ctx.request_repaint();
            }
        }
    });
}

fn downloadable(text: &str) -> bool {
    const SITES: [&str; 8] = ["youtube.com", "youtu.be", "vimeo.com", "tiktok.com", "instagram.com", "x.com", "twitter.com", "facebook.com"];
    if text.len() > 2000 || text.split_whitespace().count() != 1 || !(text.starts_with("http://") || text.starts_with("https://")) {
        return false;
    }
    let host = url::Url::parse(text).ok().and_then(|u| u.host_str().map(str::to_string)).unwrap_or_default();
    crate::batch::is_file(text) || SITES.iter().any(|s| host == *s || host.ends_with(&format!(".{s}")))
}

/// Suspende o apaga el equipo con las herramientas del propio sistema.
fn power(action: usize) {
    let shutdown = action == 2;
    let mut command;
    if cfg!(windows) {
        if shutdown {
            command = Command::new("shutdown");
            command.args(["/s", "/t", "0"]);
        } else {
            command = Command::new("powershell");
            command.args(["-NoProfile", "-Command", "Add-Type -AssemblyName System.Windows.Forms; [System.Windows.Forms.Application]::SetSuspendState('Suspend', $false, $false)"]);
        }
    } else if cfg!(target_os = "macos") {
        command = Command::new("osascript");
        command.args(["-e", if shutdown { "tell application \"System Events\" to shut down" } else { "tell application \"System Events\" to sleep" }]);
    } else {
        command = Command::new("systemctl");
        command.arg(if shutdown { "poweroff" } else { "suspend" });
    }
    let _ = hidden(&mut command).spawn();
}

/// Lo que se pega en la configuración de un cliente MCP (Claude Desktop, Cursor...).
fn mcp_config() -> String {
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "descargalo".into());
    serde_json::to_string_pretty(&serde_json::json!({ "mcpServers": { "descargalo": { "command": exe, "args": ["mcp"] } } })).unwrap_or_default()
}

fn icon_image() -> Option<image::RgbaImage> {
    image::load_from_memory(ICON).ok().map(|i| i.to_rgba8())
}

pub fn run(manager: Arc<Manager>, minimized: bool) -> eframe::Result<()> {
    let mut viewport = egui::ViewportBuilder::default()
        .with_inner_size([980.0, 700.0])
        .with_min_inner_size([780.0, 500.0])
        .with_app_id("descargalo");
    if let Some(i) = icon_image() {
        let (width, height) = i.dimensions();
        viewport = viewport.with_icon(egui::IconData { rgba: i.into_raw(), width, height });
    }
    let options = eframe::NativeOptions { viewport, ..Default::default() };
    eframe::run_native(
        "Descárgalo",
        options,
        Box::new(move |cc| {
            if minimized {
                cc.egui_ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
            theme::install(&cc.egui_ctx);
            cc.egui_ctx.set_theme(theme::preference(&manager.config.lock().unwrap().theme));
            let ctx = cc.egui_ctx.clone();
            let show = cc.egui_ctx.clone();
            *manager.on_show.lock().unwrap() = Some(Box::new(move || crate::tray::show(&show)));
            let tray = icon_image().and_then(|i| crate::tray::create(cc, manager.clone(), i));
            *manager.on_new.lock().unwrap() = Some(Box::new(move || {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
                ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                ctx.request_repaint();
            }));
            let logo = icon_image().map(|i| {
                let size = [i.width() as usize, i.height() as usize];
                egui::ColorImage::from_rgba_unmultiplied(size, i.as_raw())
            });
            let logo = cc.egui_ctx.load_texture("logo", logo.unwrap_or_default(), egui::TextureOptions::LINEAR);
            let welcomed = manager.config.lock().unwrap().welcomed;
            let copied = Arc::new(Mutex::new(None));
            watch_clipboard(manager.clone(), copied.clone(), cc.egui_ctx.clone());
            Ok(Box::new(App {
                manager,
                url: String::new(),
                mode: 0,
                tab: 0,
                missing: crate::components::missing(),
                checked: Instant::now(),
                textures: HashMap::new(),
                logo,
                opts: Default::default(),
                section: 0,
                help: !welcomed && !minimized,
                search: String::new(),
                notice: String::new(),
                selecting: false,
                selected: HashSet::new(),
                playlist: None,
                batch: None,
                batch_format: 0,
                settings: false,
                program: String::new(),
                after: 0,
                armed: false,
                watched: Default::default(),
                countdown: None,
                relink: None,
                finished: 0,
                copied,
                offer: None,
                checksum: Arc::new(Mutex::new(None)),
                extra: Default::default(),
                tray,
            }))
        }),
    )
}

fn primary(text: &str) -> egui::Button<'_> {
    egui::Button::new(RichText::new(text).color(Color32::WHITE).strong()).fill(theme::LIGHT.accent)
}

fn open_path(path: &std::path::Path, select: bool) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let mut c = Command::new("explorer");
        let p = path.display();
        if select {
            c.raw_arg(format!("/select,\"{p}\""));
        } else {
            c.raw_arg(format!("\"{p}\""));
        }
        let _ = c.spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let mut c = Command::new("open");
        if select {
            c.arg("-R");
        }
        let _ = c.arg(path).spawn();
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = (select, Command::new("xdg-open").arg(path).spawn());
    }
}

/// Solo se abren directamente formatos que no ejecutan código.
fn is_media(path: &std::path::Path) -> bool {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    ["mp4", "mkv", "webm", "mov", "mp3", "m4a", "opus", "ogg", "wav", "flac", "jpg", "jpeg", "png", "webp", "gif", "pdf", "md", "txt"].contains(&ext.as_str())
}

/// Marcador cuando no hay miniatura: un símbolo dibujado según el tipo.
fn placeholder(p: &egui::Painter, rect: egui::Rect, kind: &str) {
    p.rect_filled(rect, Rounding::same(8.0), palette(p.ctx()).field);
    let c = rect.center();
    let stroke = Stroke::new(2.0_f32, palette(p.ctx()).muted);
    match kind {
        "video" => {
            let tri = vec![c + vec2(-8.0, -11.0), c + vec2(12.0, 0.0), c + vec2(-8.0, 11.0)];
            p.add(egui::Shape::convex_polygon(tri, palette(p.ctx()).muted, Stroke::NONE));
        }
        "audio" => {
            p.circle_filled(c + vec2(-6.0, 9.0), 5.0, palette(p.ctx()).muted);
            p.line_segment([c + vec2(-2.0, 9.0), c + vec2(-2.0, -12.0)], stroke);
            p.line_segment([c + vec2(-2.0, -12.0), c + vec2(10.0, -7.0)], stroke);
        }
        _ => {
            p.line_segment([c + vec2(0.0, -12.0), c + vec2(0.0, 7.0)], stroke);
            p.line_segment([c + vec2(-8.0, 0.0), c + vec2(0.0, 8.0)], stroke);
            p.line_segment([c + vec2(8.0, 0.0), c + vec2(0.0, 8.0)], stroke);
            p.line_segment([c + vec2(-11.0, 14.0), c + vec2(11.0, 14.0)], stroke);
        }
    }
}

fn matches_tab(tab: usize, state: u8) -> bool {
    match tab {
        1 => matches!(state, QUEUED | RUNNING | PAUSED),
        2 => state == DONE,
        3 => matches!(state, FAILED | CANCELLED),
        _ => true,
    }
}

impl App {
    fn request(&self, url: String) -> Request {
        let (_, kind, quality) = MODES[self.mode];
        let mut req = Request { kind: kind.into(), url, quality: quality.into(), ..Default::default() };
        self.opts.apply(&mut req);
        req
    }

    /// Admite varios enlaces a la vez, separados por espacios o saltos de línea.
    fn add(&mut self) {
        let urls: Vec<String> = self.url.split_whitespace().map(str::to_string).collect();
        let mut rejected = Vec::new();
        self.notice.clear();
        // Un recorte escrito para un video no se aplica a varios enlaces a la vez.
        let cuts = if urls.len() == 1 { self.opts.cuts() } else { vec![Default::default()] };
        for url in &urls {
            for (start, end) in &cuts {
                let mut req = self.request(url.clone());
                if req.kind != "direct" && req.kind != "transcript" {
                    (req.start, req.end) = (start.clone(), end.clone());
                }
                if let Err(e) = self.manager.add(req) {
                    rejected.push(url.clone());
                    self.notice = e;
                    break;
                }
                if matches!(MODES[self.mode].1, "direct" | "transcript") {
                    break;
                }
            }
        }
        if rejected.len() < urls.len() {
            self.tab = 0;
            self.opts.forget_video();
        }
        self.url = rejected.join(" ");
    }

    fn open_playlist(&mut self, ctx: &egui::Context) {
        let url = self.url.split_whitespace().next().unwrap_or("").to_string();
        let result = Arc::new(Mutex::new(None));
        let (slot, ctx) = (result.clone(), ctx.clone());
        std::thread::spawn(move || {
            let req = Request { url, ..Default::default() };
            *slot.lock().unwrap() = Some(crate::ytdlp::playlist(&req));
            ctx.request_repaint();
        });
        self.playlist = Some(Playlist { result, title: String::new(), entries: Vec::new(), error: String::new() });
    }

    fn playlist_window(&mut self, ctx: &egui::Context) {
        let Some(mut list) = self.playlist.take() else { return };
        if let Some(result) = list.result.lock().unwrap().take() {
            match result {
                Ok(v) => {
                    list.title = v["title"].as_str().unwrap_or("Lista").to_string();
                    list.entries = v["entries"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .map(|e| Entry {
                            url: e["url"].as_str().unwrap_or("").into(),
                            title: e["title"].as_str().unwrap_or("").into(),
                            duration: e["duration"].as_f64(),
                            chosen: true,
                        })
                        .collect();
                }
                Err(e) => list.error = e,
            }
        }
        let mut open = true;
        let mut download = false;
        egui::Window::new("Lista de reproducción")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
            .open(&mut open)
            .show(ctx, |ui| {
                ui.set_width(520.0);
                if !list.error.is_empty() {
                    ui.colored_label(palette(ui.ctx()).danger, &list.error);
                } else if list.entries.is_empty() {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Leyendo la lista...");
                    });
                } else {
                    ui.label(RichText::new(&list.title).strong());
                    let chosen = list.entries.iter().filter(|e| e.chosen).count();
                    ui.horizontal(|ui| {
                        if ui.button("Marcar todo").clicked() {
                            list.entries.iter_mut().for_each(|e| e.chosen = true);
                        }
                        if ui.button("Desmarcar todo").clicked() {
                            list.entries.iter_mut().for_each(|e| e.chosen = false);
                        }
                        ui.label(RichText::new(format!("{chosen} de {}", list.entries.len())).color(palette(ui.ctx()).muted));
                    });
                    egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                        for (i, e) in list.entries.iter_mut().enumerate() {
                            let name = if e.title.is_empty() { &e.url } else { &e.title };
                            let time = e.duration.map(|d| format!("  ·  {}", duration(d))).unwrap_or_default();
                            theme::checkbox(ui, true, &mut e.chosen, format!("{}. {name}{time}", i + 1));
                        }
                    });
                    ui.label(RichText::new(format!("Formato: {}. Se guardan en una carpeta con el nombre de la lista.", MODES[self.mode].0)).small().color(palette(ui.ctx()).muted));
                    download = ui.add_enabled(chosen > 0, primary(&format!("Descargar {chosen}"))).clicked();
                }
            });
        if download {
            for (i, e) in list.entries.iter().enumerate().filter(|(_, e)| e.chosen) {
                let mut req = self.request(e.url.clone());
                if req.kind == "direct" {
                    req.kind = "video".into();
                }
                (req.start, req.end) = Default::default();
                req.title = e.title.clone();
                req.folder = list.title.clone();
                req.number = i as u32 + 1;
                if let Err(e) = self.manager.add(req) {
                    self.notice = e;
                }
            }
            self.url.clear();
            self.tab = 0;
        } else if open {
            self.playlist = Some(list);
        }
    }

    fn batch_window(&mut self, ctx: &egui::Context) {
        let Some(mut text) = self.batch.take() else { return };
        // Arrastrar un .txt sobre la ventana añade sus enlaces.
        for file in ctx.input(|i| i.raw.dropped_files.clone()) {
            if let Some(path) = file.path.filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("txt"))) {
                if path.metadata().is_ok_and(|m| m.len() < 2 << 20) {
                    text.push('\n');
                    text.push_str(&std::fs::read_to_string(path).unwrap_or_default());
                }
            }
        }
        let items = crate::batch::parse(&text);
        let mut open = true;
        let mut go = false;
        egui::Window::new("Descarga por lote").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0)).open(&mut open).show(ctx, |ui| {
            ui.set_width(560.0);
            ui.label(RichText::new("Un enlace por línea, o arrastra aquí un archivo .txt.").color(palette(ui.ctx()).muted));
            ui.label(RichText::new("Rangos: https://sitio/foto[01-20].jpg. Para verificar un archivo, escribe su SHA-256 después del enlace.").small().color(palette(ui.ctx()).muted));
            egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                ui.add(egui::TextEdit::multiline(&mut text).desired_rows(10).desired_width(f32::INFINITY));
            });
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("batch-format").width(180.0).selected_text(BATCH_FORMATS[self.batch_format].0).show_ui(ui, |ui| {
                    for (i, m) in BATCH_FORMATS.iter().enumerate() {
                        ui.selectable_value(&mut self.batch_format, i, m.0);
                    }
                });
                go = ui.add_enabled(!items.is_empty(), primary(&format!("Descargar {}", items.len()))).clicked();
                if items.len() == crate::batch::MAX {
                    ui.colored_label(palette(ui.ctx()).warn, format!("Máximo {} por lote", crate::batch::MAX));
                }
            });
        });
        if go {
            let (_, kind, quality) = BATCH_FORMATS[self.batch_format];
            self.notice.clear();
            for item in items {
                let mut req = self.request(item.url.clone());
                (req.kind, req.quality) = match kind {
                    "" if crate::batch::is_file(&item.url) || !item.sha256.is_empty() => ("direct".into(), String::new()),
                    "" => ("video".into(), String::new()),
                    _ => (kind.into(), quality.into()),
                };
                if req.kind == "direct" {
                    req.sha256 = item.sha256;
                }
                // Un recorte escrito arriba no se aplica a todo un lote.
                req.start.clear();
                req.end.clear();
                if let Err(e) = self.manager.add(req) {
                    self.notice = e;
                }
            }
            self.tab = 0;
        } else if open {
            self.batch = Some(text);
        }
    }

    /// Avisos al terminar y suspensión o apagado con cuenta atrás.
    fn when_finished(&mut self, ctx: &egui::Context) {
        let (done, busy, running) = {
            let jobs = self.manager.jobs.lock().unwrap();
            (
                jobs.iter().filter(|j| j.state() == DONE).count(),
                jobs.iter().any(|j| matches!(j.state(), QUEUED | RUNNING)),
                jobs.iter().any(|j| j.state() == RUNNING),
            )
        };
        if done > self.finished && !ctx.input(|i| i.focused) {
            ctx.send_viewport_cmd(egui::ViewportCommand::RequestUserAttention(egui::UserAttentionType::Informational));
        }
        self.finished = done;
        if self.after == 0 {
            self.armed = false;
            self.countdown = None;
            self.watched.clear();
            return;
        }
        self.armed |= running;
        {
            let jobs = self.manager.jobs.lock().unwrap();
            self.watched.extend(jobs.iter().filter(|j| matches!(j.state(), RUNNING | QUEUED)).map(|j| j.id));
            if self.armed && !busy {
                let states: Vec<u8> = jobs.iter().filter(|j| self.watched.contains(&j.id)).map(|j| j.state()).collect();
                if !crate::manager::all_done(&states) {
                    // Algo quedó pausado, fallido o cancelado: no se apaga y se desarma.
                    self.after = 0;
                    self.armed = false;
                    self.countdown = None;
                    self.watched.clear();
                    self.notice = "No se hará la acción final: hubo descargas pausadas, fallidas o canceladas".into();
                    return;
                }
            }
        }
        if self.armed && !busy && self.countdown.is_none() {
            self.countdown = Some(Instant::now() + Duration::from_secs(60));
            ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        if busy {
            self.countdown = None;
        }
        let Some(end) = self.countdown else { return };
        let left = end.saturating_duration_since(Instant::now()).as_secs();
        let mut cancel = false;
        egui::Window::new("Descargas terminadas").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0)).show(ctx, |ui| {
            ui.label(format!("{} en {left} s", AFTER[self.after]));
            cancel = ui.add(primary("Cancelar")).clicked();
        });
        if cancel || Instant::now() >= end {
            if !cancel {
                self.manager.save_history();
                power(self.after);
            }
            self.after = 0;
            self.armed = false;
            self.countdown = None;
        }
    }

    fn banners(&mut self, ui: &mut egui::Ui) {
        let scheduled = *self.manager.start_at.lock().unwrap();
        if let Some(when) = scheduled {
            ui.horizontal(|ui| {
                ui.colored_label(palette(ui.ctx()).warn, format!("La cola empezará el {}. Deja la aplicación abierta y el equipo encendido.", when.format("%d/%m a las %H:%M")));
                if ui.button("Empezar ya").clicked() {
                    self.manager.start_now();
                }
            });
        }
        if let Some(url) = self.copied.lock().unwrap().take() {
            self.offer = Some(url);
        }
        if let Some(url) = self.offer.clone() {
            ui.horizontal(|ui| {
                ui.label("Enlace copiado:");
                let short: String = url.chars().take(70).collect();
                ui.label(RichText::new(short).color(palette(ui.ctx()).muted)).on_hover_text(&url);
                if ui.add(primary("Descargar")).clicked() {
                    let mut req = self.request(url.clone());
                    if crate::batch::is_file(&url) {
                        req.kind = "direct".into();
                        req.quality.clear();
                    } else if req.kind == "direct" {
                        req.kind = "video".into();
                    }
                    if let Err(e) = self.manager.add(req) {
                        self.notice = e;
                    }
                    self.offer = None;
                }
                if ui.button("Ignorar").clicked() {
                    self.offer = None;
                }
            });
        }
        if let Some(sum) = self.checksum.lock().unwrap().take() {
            ui.ctx().copy_text(sum.clone());
            self.notice = format!("SHA-256 copiado: {sum}");
        }
    }

    fn bulk_bar(&mut self, ui: &mut egui::Ui, jobs: &[Arc<Job>], visible: &[&Arc<Job>]) {
        ui.horizontal(|ui| {
            if ui.selectable_label(self.selecting, "Seleccionar").clicked() {
                self.selecting = !self.selecting;
                self.selected.clear();
            }
            if self.selecting {
                if ui.button("Todo").clicked() {
                    self.selected = visible.iter().map(|j| j.id).collect();
                }
                if ui.button("Ninguno").clicked() {
                    self.selected.clear();
                }
            }
            // Sin selección, las acciones se aplican a todo lo que está a la vista.
            let targets: Vec<&Arc<Job>> = visible.iter().copied().filter(|j| !self.selecting || self.selected.contains(&j.id)).collect();
            let suffix = if self.selecting { format!(" ({})", targets.len()) } else { " todo".into() };
            if ui.button(format!("Pausar{suffix}")).clicked() {
                // Primero las que esperan, para que no arranquen al liberar cupo.
                for wanted in [QUEUED, RUNNING] {
                    for j in targets.iter().filter(|j| j.state() == wanted) {
                        self.manager.stop(j, PAUSED);
                    }
                }
            }
            if ui.button(format!("Reanudar{suffix}")).clicked() {
                for j in targets.iter().filter(|j| matches!(j.state(), PAUSED | FAILED | CANCELLED)) {
                    self.manager.resume(j);
                }
            }
            if ui.button("Copiar enlaces").clicked() {
                let links: Vec<&str> = targets.iter().map(|j| j.req.url.as_str()).filter(|u| u.starts_with("http")).collect();
                ui.ctx().copy_text(links.join("\n"));
            }
            if self.selecting && ui.button(format!("Quitar{suffix}")).clicked() {
                for j in &targets {
                    self.textures.remove(&j.id);
                    self.manager.remove(j.id);
                }
                self.selected.clear();
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let finished = jobs.iter().any(|j| matches!(j.state(), DONE | FAILED | CANCELLED));
                if ui.add_enabled(finished, egui::Button::new("Limpiar historial")).on_hover_text("Vacía la lista; no borra los archivos").clicked() {
                    self.manager.clear_finished();
                    self.textures.clear();
                }
                ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Buscar en el historial").desired_width(170.0));
            });
        });
    }

    fn header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add(egui::Image::new(&self.logo).fit_to_exact_size(vec2(32.0, 32.0)));
            ui.label(RichText::new("descárgalo").size(21.0).strong());
            ui.add_space(8.0);
            let field_width = (ui.available_width() - 420.0).max(140.0);
            let field = ui.add(
                egui::TextEdit::singleline(&mut self.url)
                    .hint_text(RichText::new("Pega uno o varios enlaces").color(palette(ui.ctx()).muted))
                    .margin(vec2(12.0, 8.0))
                    .desired_width(field_width),
            );
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            egui::ComboBox::from_id_salt("mode").width(160.0).selected_text(MODES[self.mode].0).show_ui(ui, |ui| {
                for (i, m) in MODES.iter().enumerate() {
                    ui.selectable_value(&mut self.mode, i, m.0);
                }
            });
            if ui.add_enabled(!self.url.trim().is_empty(), primary("Descargar")).clicked() || (enter && !self.url.trim().is_empty()) {
                self.add();
            }
            if ui.button("Lote").on_hover_text("Muchos enlaces a la vez, rangos o un archivo .txt").clicked() {
                self.batch = Some(std::mem::take(&mut self.url).split_whitespace().collect::<Vec<_>>().join("\n"));
            }
            let dark = ui.visuals().dark_mode;
            let (icon, tip) = if dark { ("☀", "Cambiar a modo claro") } else { ("🌙", "Cambiar a modo oscuro") };
            let toggle = ui.button(icon).on_hover_text(tip);
            toggle.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, tip));
            if toggle.clicked() {
                let next = if dark { "light" } else { "dark" };
                self.manager.config.lock().unwrap().theme = next.into();
                ui.ctx().set_theme(theme::preference(next));
                self.manager.save_config();
            }
        });
    }

    fn footer(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let (folder, mut parallel) = {
                let c = self.manager.config.lock().unwrap();
                (c.folder.clone(), c.parallel)
            };
            ui.label(RichText::new("Guardar en").color(palette(ui.ctx()).muted));
            if ui.link(folder.display().to_string()).on_hover_text("Abrir la carpeta").clicked() {
                let _ = std::fs::create_dir_all(&folder);
                open_path(&folder, false);
            }
            if ui.button("Cambiar").clicked() {
                if let Some(f) = pick_folder() {
                    self.manager.config.lock().unwrap().folder = f;
                    self.manager.save_config();
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(egui::DragValue::new(&mut parallel).range(1..=8)).changed() {
                    self.manager.config.lock().unwrap().parallel = parallel;
                    self.manager.save_config();
                    self.manager.schedule();
                }
                ui.label(RichText::new("Descargas simultáneas").color(palette(ui.ctx()).muted)).on_hover_text("Con 1 se descargan una por una");
            });
        });
        ui.horizontal(|ui| {
            if ui.button("Ajustes").clicked() {
                self.settings = !self.settings;
            }
            if ui.button("Hilos").on_hover_text("Vigilar un hilo de foro y bajar lo nuevo").clicked() {
                self.open_watches("");
            }
            if ui.button("Convertir").on_hover_text("Elegir un video, audio o imagen y cambiarle el formato").clicked() {
                if let Some(p) = extra::pick_file() {
                    if crate::convert::targets(&p).is_empty() {
                        self.notice = "Ese tipo de archivo no se puede convertir".into();
                    } else {
                        self.extra.convert = Some(p);
                    }
                }
            }
            ui.add_space(8.0);
            ui.label(RichText::new("Empezar la cola a las").color(palette(ui.ctx()).muted));
            ui.add(egui::TextEdit::singleline(&mut self.program).hint_text("23:30").desired_width(56.0));
            if ui.add_enabled(!self.program.trim().is_empty(), egui::Button::new("Programar")).clicked() {
                match self.manager.program(&self.program) {
                    Ok(()) => self.notice.clear(),
                    Err(e) => self.notice = e,
                }
            }
            ui.add_space(16.0);
            ui.label(RichText::new("Al terminar").color(palette(ui.ctx()).muted));
            egui::ComboBox::from_id_salt("after").width(170.0).selected_text(AFTER[self.after]).show_ui(ui, |ui| {
                for (i, name) in AFTER.iter().enumerate() {
                    ui.selectable_value(&mut self.after, i, *name);
                }
            });
        });
    }

    fn row(&mut self, ui: &mut egui::Ui, job: &Arc<Job>, remove: &mut Option<u64>) {
        let state = job.state();
        let done = job.done.load(Ordering::Relaxed);
        let total = job.total.load(Ordering::Relaxed);
        let (name, path, message, speed, meta, thumb) = {
            let i = job.info.lock().unwrap();
            (i.name.clone(), i.path.clone(), i.message.clone(), i.speed, i.meta.clone(), i.thumb.clone())
        };
        if let Some(t) = thumb.filter(|_| !self.textures.contains_key(&job.id)) {
            let image = egui::ColorImage::from_rgba_unmultiplied([t.0, t.1], &t.2);
            self.textures.insert(job.id, ui.ctx().load_texture(format!("t{}", job.id), image, egui::TextureOptions::LINEAR));
        }
        let (label, color) = [
            ("En cola", palette(ui.ctx()).muted),
            ("Descargando", palette(ui.ctx()).accent),
            ("Pausado", palette(ui.ctx()).warn),
            ("Completado", palette(ui.ctx()).ok),
            ("Error", palette(ui.ctx()).danger),
            ("Cancelado", palette(ui.ctx()).muted),
        ][state as usize];

        egui::Frame::none().fill(palette(ui.ctx()).card).rounding(12.0).stroke(Stroke::new(1.0_f32, palette(ui.ctx()).border)).inner_margin(12.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                if self.selecting {
                    let mut on = self.selected.contains(&job.id);
                    if theme::checkbox(ui, true, &mut on, "").changed() {
                        if on {
                            self.selected.insert(job.id);
                        } else {
                            self.selected.remove(&job.id);
                        }
                    }
                }
                let size = vec2(128.0, 72.0);
                match self.textures.get(&job.id) {
                    Some(t) => {
                        ui.add(egui::Image::new(t).fit_to_exact_size(size).rounding(8.0));
                    }
                    None => {
                        let (rect, _) = ui.allocate_exact_size(size, egui::Sense::hover());
                        placeholder(ui.painter(), rect, &job.req.kind);
                    }
                }
                ui.add_space(4.0);
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    ui.add(egui::Label::new(RichText::new(&name).size(15.0).strong()).truncate()).on_hover_text(&name);
                    let mut details = vec![quality_label(&job.req.kind, &job.req.quality, meta.height, &name)];
                    if !job.req.start.is_empty() || !job.req.end.is_empty() {
                        details.push("Recorte".into());
                    }
                    if state == DONE && path.as_ref().is_some_and(|p| !p.exists()) {
                        details.push("El archivo ya no está en la carpeta".into());
                    }
                    details.extend(meta.uploader.clone());
                    details.extend(meta.duration.map(duration));
                    if let Ok(u) = url::Url::parse(&job.req.url) {
                        details.extend(u.host_str().map(|h| h.trim_start_matches("www.").to_string()));
                    }
                    ui.add(egui::Label::new(RichText::new(details.join("  ·  ")).small().color(palette(ui.ctx()).muted)).truncate());

                    if state != DONE {
                        let fraction = if total > 0 { (done as f32 / total as f32).min(1.0) } else { 0.0 };
                        ui.add(egui::ProgressBar::new(fraction).desired_height(6.0).fill(color).animate(state == RUNNING && total == 0));
                    }
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(label).color(color).strong().small());
                        let mut status = Vec::new();
                        let converting = job.req.kind == "convert";
                        if state == DONE {
                            status.push(human(total.max(done) as f64));
                        } else if converting && total > 0 {
                            // En una conversión el avance son milisegundos, no bytes.
                            status.push(format!("{:.0}%", done as f64 / total as f64 * 100.0));
                        } else if total > 0 {
                            status.push(format!("{:.0}%", done as f64 / total as f64 * 100.0));
                            status.push(format!("{} de {}", human(done as f64), human(total as f64)));
                        }
                        if state == RUNNING && speed > 0.0 {
                            status.push(format!("{}/s", human(speed)));
                            if total > done {
                                status.push(format!("faltan {}", duration((total - done) as f64 / speed)));
                            }
                        }
                        ui.label(RichText::new(status.join("  ·  ")).small().color(palette(ui.ctx()).muted));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Quitar").on_hover_text("Quita de la lista; no borra el archivo terminado").clicked() {
                                *remove = Some(job.id);
                            }
                            if let Some(p) = path.as_ref().filter(|_| state == DONE) {
                                if ui.button("Carpeta").clicked() {
                                    open_path(p, true);
                                }
                                if is_media(p) && ui.add(primary("Abrir")).clicked() {
                                    open_path(p, false);
                                }
                            }
                            if let Some(p) = path.as_ref().filter(|p| state == DONE && p.is_file()) {
                                if ui.button("SHA-256").on_hover_text("Calcula la huella del archivo y la copia").clicked() {
                                    let (p, slot, ctx) = (p.clone(), self.checksum.clone(), ui.ctx().clone());
                                    std::thread::spawn(move || {
                                        *slot.lock().unwrap() = crate::http::sha256_file(&p).ok();
                                        ctx.request_repaint();
                                    });
                                }
                            }
                            if let Some(p) = path.as_ref().filter(|p| state == DONE && p.is_file() && !crate::convert::targets(p).is_empty()) {
                                if ui.button("Convertir").clicked() {
                                    self.extra.convert = Some(p.clone());
                                }
                            }
                            if job.req.kind == "direct" && state != DONE && extra::is_zip(&job.req.url) && ui.button("Ver contenido").clicked() {
                                self.open_zip(ui.ctx(), job.req.clone());
                            }
                            if job.req.kind == "direct" && matches!(state, PAUSED | FAILED) && ui.button("Cambiar enlace").on_hover_text("Si el enlace venció, pega el nuevo y continúa").clicked() {
                                self.relink = Some((job.id, String::new()));
                            }
                            if matches!(state, RUNNING | QUEUED | PAUSED) && ui.button("Cancelar").clicked() {
                                self.manager.stop(job, CANCELLED);
                            }
                            if matches!(state, RUNNING | QUEUED) && ui.button("Pausar").clicked() {
                                self.manager.stop(job, PAUSED);
                            }
                            if state == PAUSED && ui.add(primary("Reanudar")).clicked() {
                                self.manager.resume(job);
                            }
                            if matches!(state, FAILED | CANCELLED) && ui.add(primary("Reintentar")).clicked() {
                                self.manager.resume(job);
                            }
                        });
                    });
                    if let Some((_, text)) = self.relink.as_mut().filter(|(id, _)| *id == job.id) {
                        let (mut apply, mut close) = (false, false);
                        ui.horizontal(|ui| {
                            ui.add(egui::TextEdit::singleline(text).hint_text("Enlace nuevo").desired_width(360.0));
                            apply = ui.add(primary("Continuar")).clicked();
                            close = ui.button("Cerrar").clicked();
                        });
                        if apply {
                            match self.manager.relink(job.id, text) {
                                Ok(()) => close = true,
                                Err(e) => self.notice = e,
                            }
                        }
                        if close {
                            self.relink = None;
                        }
                    }
                    if !message.is_empty() {
                        let color = if state == FAILED { palette(ui.ctx()).danger } else { palette(ui.ctx()).muted };
                        ui.add(egui::Label::new(RichText::new(message).small().color(color)).wrap());
                    }
                });
            });
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if !self.missing.is_empty() && self.checked.elapsed() > Duration::from_secs(5) {
            self.missing = crate::components::missing();
            self.checked = Instant::now();
        }
        let bar = egui::Frame::none().fill(palette(ctx).bg).inner_margin(egui::Margin::symmetric(16.0, 12.0));
        egui::TopBottomPanel::top("top").frame(bar).show(ctx, |ui| {
            self.header(ui);
            self.options(ui);
            self.banners(ui);
        });
        egui::TopBottomPanel::bottom("bottom").frame(bar).show(ctx, |ui| self.footer(ui));
        let body = egui::Frame::none().fill(palette(ctx).bg).inner_margin(16.0);
        egui::CentralPanel::default().frame(body).show(ctx, |ui| {
            let jobs = self.manager.jobs.lock().unwrap().clone();
            ui.horizontal(|ui| {
                for (i, name) in TABS.iter().enumerate() {
                    let count = jobs.iter().filter(|j| matches_tab(i, j.state())).count();
                    let selected = self.tab == i;
                    let text = RichText::new(format!("{name}  {count}")).color(if selected { palette(ui.ctx()).text } else { palette(ui.ctx()).muted });
                    let fill = if selected { palette(ui.ctx()).field } else { Color32::TRANSPARENT };
                    if ui.add(egui::Button::new(text).fill(fill).rounding(16.0)).clicked() {
                        self.tab = i;
                    }
                }
            });
            if !self.missing.is_empty() {
                let p = palette(ui.ctx());
                egui::Frame::none().fill(p.card).rounding(10.0).stroke(Stroke::new(1.0_f32, p.warn)).inner_margin(12.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    self.components(ui);
                });
            }
            ui.add_space(4.0);
            let wanted = self.search.trim().to_lowercase();
            let visible: Vec<_> = jobs
                .iter()
                .rev()
                .filter(|j| matches_tab(self.tab, j.state()))
                .filter(|j| wanted.is_empty() || j.info.lock().unwrap().name.to_lowercase().contains(&wanted) || j.req.url.to_lowercase().contains(&wanted))
                .collect();
            self.bulk_bar(ui, &jobs, &visible);
            if visible.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space((ui.available_height() / 2.0 - 70.0).max(0.0));
                    ui.add(egui::Image::new(&self.logo).fit_to_exact_size(vec2(56.0, 56.0)).tint(Color32::from_white_alpha(150)));
                    ui.label(RichText::new(if jobs.is_empty() { "Todavía no hay descargas" } else { "Nada en esta pestaña" }).size(16.0).strong());
                    ui.label(RichText::new("Pega un enlace arriba o usa el botón \"Descargar\" sobre cualquier video.").color(palette(ui.ctx()).muted));
                });
                return;
            }
            let mut remove = None;
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                for job in visible {
                    self.row(ui, job, &mut remove);
                }
            });
            if let Some(id) = remove {
                self.textures.remove(&id);
                self.manager.remove(id);
            }
        });
        self.playlist_window(ctx);
        self.batch_window(ctx);
        self.settings_window(ctx);
        self.help_window(ctx);
        self.incoming(ctx);
        self.extra_windows(ctx);
        if ctx.input(|i| i.viewport().close_requested()) && self.tray.is_some() && self.manager.config.lock().unwrap().tray_close {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            // Con apagado o suspensión pendientes la ventana debe seguir viva.
            if self.after == 0 {
                crate::tray::hide(ctx);
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
            }
        }
        self.when_finished(ctx);
        ctx.request_repaint_after(Duration::from_millis(300));
    }

    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        self.manager.stop_all();
        self.manager.save_history();
    }
}

fn pick_folder() -> Option<std::path::PathBuf> {
    if cfg!(target_os = "macos") {
        let out = Command::new("osascript").args(["-e", "POSIX path of (choose folder)"]).output().ok()?;
        let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
        return (!s.is_empty()).then(|| s.into());
    }
    if !cfg!(windows) {
        return None;
    }
    let script = crate::util::dialog_script(true);
    let out = hidden(Command::new("powershell").args(["-NoProfile", "-STA", "-Command", script.as_str()])).output().ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!s.is_empty()).then(|| s.into())
}
