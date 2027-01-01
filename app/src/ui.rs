mod bars;
mod extra;
mod full;
mod finish;
mod help;
mod list;
mod options;
mod private;
mod settings;
mod theme;
mod torrent;
mod windows;

use crate::i18n::t;
use theme::palette;
use list::*;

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

const MODES: [(&str, &str, &str); 16] = [
    ("Video, mejor calidad", "video", ""),
    ("Video + subtítulos + transcripción", "video", "completo"),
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
    ("Galería de imágenes", "gallery", ""),
];
const BATCH_FORMATS: [(&str, &str, &str); 5] =
    [("Automático", "", ""), ("Archivo directo", "direct", ""), ("Video, mejor calidad", "video", ""), ("Video 720p", "video", "720"), ("Audio MP3", "audio", "mp3")];
const AFTER: [&str; 3] = ["No hacer nada", "Suspender el equipo", "Apagar el equipo"];
const TABS: [&str; 6] = ["Todas", "En curso", "Completadas", "Con error", "Pausadas", "Canceladas"];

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
    /// Vista completa: categoría elegida y orden de la lista.
    category: usize,
    sort: usize,
    notice: String,
    selecting: bool,
    selected: HashSet<u64>,
    playlist: Option<Playlist>,
    batch: Option<String>,
    batch_format: usize,
    settings: bool,
    private_view: bool,
    pin_prompt: Option<String>,
    torrent: Option<torrent::Picker>,
    new_pin: String,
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
                private_view: false,
                pin_prompt: None,
                torrent: None,
                new_pin: String::new(),
                missing: crate::components::missing(),
                checked: Instant::now(),
                textures: HashMap::new(),
                logo,
                opts: Default::default(),
                section: 0,
                help: !welcomed && !minimized,
                search: String::new(),
                category: 0,
                sort: 0,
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
            if crate::torrent::is_torrent(url) {
                self.open_torrent(url.clone());
                continue;
            }
            for (start, end) in &cuts {
                let mut req = self.request(url.clone());
                if !matches!(req.kind.as_str(), "direct" | "transcript" | "gallery") {
                    (req.start, req.end) = (start.clone(), end.clone());
                }
                if let Err(e) = self.add_here(req) {
                    rejected.push(url.clone());
                    self.notice = e;
                    break;
                }
                if matches!(MODES[self.mode].1, "direct" | "transcript" | "gallery") {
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









}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if !self.missing.is_empty() && self.checked.elapsed() > Duration::from_secs(5) {
            self.missing = crate::components::missing();
            self.checked = Instant::now();
        }
        let bar = egui::Frame::none().fill(palette(ctx).bg).inner_margin(egui::Margin::symmetric(16.0, 12.0));
        let full = self.manager.config.lock().unwrap().view == "completa";
        if full {
            egui::TopBottomPanel::top("toolbar").frame(bar).show(ctx, |ui| self.toolbar(ui));
        }
        egui::TopBottomPanel::top("top").frame(bar).show(ctx, |ui| {
            self.header(ui);
            self.options(ui);
            self.banners(ui);
        });
        egui::TopBottomPanel::bottom("bottom").frame(bar).show(ctx, |ui| self.footer(ui));
        if full {
            egui::SidePanel::left("side").frame(bar).exact_width(196.0).resizable(false).show(ctx, |ui| self.sidebar(ui));
        }
        let body = egui::Frame::none().fill(palette(ctx).bg).inner_margin(16.0);
        egui::CentralPanel::default().frame(body).show(ctx, |ui| {
            let mut jobs = self.manager.jobs.lock().unwrap().clone();
            jobs.retain(|j| j.private.load(Ordering::SeqCst) == self.private_view);
            if self.private_view {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(t("Descargas privadas")).strong());
                    if ui.button(t("Salir")).clicked() {
                        self.show_private(false);
                    }
                    ui.label(RichText::new(t("Lo que agregues aquí se guarda en privado")).small().color(palette(ui.ctx()).muted));
                });
            }
            // En la vista completa el menú lateral hace de filtro.
            if full {
                self.tab = 0;
            } else {
                ui.horizontal_wrapped(|ui| {
                    for (i, name) in TABS.iter().enumerate() {
                        let count = jobs.iter().filter(|j| matches_tab(i, j.state())).count();
                        let selected = self.tab == i;
                        let text = RichText::new(format!("{}  {count}", t(name))).color(if selected { palette(ui.ctx()).text } else { palette(ui.ctx()).muted });
                        let fill = if selected { palette(ui.ctx()).field } else { Color32::TRANSPARENT };
                        if ui.add(egui::Button::new(text).fill(fill).rounding(16.0)).clicked() {
                            self.tab = i;
                        }
                    }
                });
            }
            if !self.missing.is_empty() {
                let p = palette(ui.ctx());
                egui::Frame::none().fill(p.card).rounding(10.0).stroke(Stroke::new(1.0_f32, p.warn)).inner_margin(12.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    self.components(ui);
                });
            }
            ui.add_space(4.0);
            let wanted = self.search.trim().to_lowercase();
            let mut visible: Vec<_> = jobs
                .iter()
                .rev()
                .filter(|j| matches_tab(self.tab, j.state()))
                .filter(|j| wanted.is_empty() || j.info.lock().unwrap().name.to_lowercase().contains(&wanted) || j.req.url.to_lowercase().contains(&wanted))
                .collect();
            if full {
                visible.retain(|j| full::in_category(self.category, &j.req.kind, &j.info.lock().unwrap().name, j.state()));
                full::order(self.sort, &mut visible);
            }
            if !jobs.is_empty() {
                self.bulk_bar(ui, &jobs, &visible);
            }
            if visible.is_empty() {
                ui.vertical_centered(|ui| {
                    ui.add_space((ui.available_height() / 2.0 - 70.0).max(0.0));
                    ui.add(egui::Image::new(&self.logo).fit_to_exact_size(vec2(56.0, 56.0)).tint(Color32::from_white_alpha(150)));
                    ui.label(RichText::new(if jobs.is_empty() { t("Todavía no hay descargas") } else { t("Nada coincide con este filtro") }).size(16.0).strong());
                    ui.label(RichText::new(t("Pega un enlace arriba o usa el botón \"Descargar\" sobre cualquier video.")).color(palette(ui.ctx()).muted));
                });
                return;
            }
            let mut remove = None;
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                if full {
                    self.table(ui, &visible, &mut remove);
                    ui.add_space(6.0);
                    self.drop_hint(ui);
                } else {
                    for job in visible {
                        self.row(ui, job, &mut remove);
                    }
                }
            });
            if let Some(id) = remove {
                self.textures.remove(&id);
                self.manager.remove(id);
            }
        });
        self.dropped(ctx);
        self.playlist_window(ctx);
        self.batch_window(ctx);
        self.settings_window(ctx);
        self.pin_window(ctx);
        self.torrent_window(ctx);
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


impl App {
    /// Todo lo que se agrega desde la ventana hereda la vista en la que se está.
    fn add_here(&self, mut req: Request) -> Result<u64, String> {
        req.private = self.private_view;
        self.manager.add(req)
    }
}
