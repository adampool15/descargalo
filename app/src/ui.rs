use crate::job::*;
use crate::manager::Manager;
use crate::util::{duration, human, quality_label};
use crate::ytdlp::{find_tool, hidden};
use eframe::egui::{self, vec2, Color32, FontId, RichText, Rounding, Stroke};
use std::collections::{HashMap, HashSet};
use std::process::Command;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

// Paleta: fondo azul noche, un solo color de acción y colores de estado.
const BG: Color32 = Color32::from_rgb(11, 17, 32);
const PANEL: Color32 = Color32::from_rgb(15, 23, 42);
const CARD: Color32 = Color32::from_rgb(22, 32, 54);
const FIELD: Color32 = Color32::from_rgb(30, 41, 66);
const BORDER: Color32 = Color32::from_rgb(45, 58, 86);
const TEXT: Color32 = Color32::from_rgb(241, 245, 249);
const MUTED: Color32 = Color32::from_rgb(148, 163, 184);
const ACCENT: Color32 = Color32::from_rgb(59, 130, 246);
const OK: Color32 = Color32::from_rgb(52, 211, 153);
const WARN: Color32 = Color32::from_rgb(251, 191, 36);
const DANGER: Color32 = Color32::from_rgb(248, 113, 113);

const ICON: &[u8] = include_bytes!("../../extension/icon128.png");

const MODES: [(&str, &str, &str); 8] = [
    ("Video, mejor calidad", "video", ""),
    ("Video 2160p (4K)", "video", "2160"),
    ("Video 1080p", "video", "1080"),
    ("Video 720p", "video", "720"),
    ("Video 480p", "video", "480"),
    ("Audio MP3", "audio", "mp3"),
    ("Audio original", "audio", ""),
    ("Archivo directo", "direct", ""),
];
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
    subs: bool,
    languages: String,
    start: String,
    end: String,
    search: String,
    notice: String,
    selecting: bool,
    selected: HashSet<u64>,
    playlist: Option<Playlist>,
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

fn missing_tools() -> Vec<&'static str> {
    ["yt-dlp", "ffmpeg", "deno"].into_iter().filter(|t| find_tool(t).is_none()).collect()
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
            theme(&cc.egui_ctx);
            let ctx = cc.egui_ctx.clone();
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
            Ok(Box::new(App {
                manager,
                url: String::new(),
                mode: 0,
                tab: 0,
                missing: missing_tools(),
                checked: Instant::now(),
                textures: HashMap::new(),
                logo,
                subs: false,
                languages: "es,en".into(),
                start: String::new(),
                end: String::new(),
                search: String::new(),
                notice: String::new(),
                selecting: false,
                selected: HashSet::new(),
                playlist: None,
            }))
        }),
    )
}

/// Usa la tipografía de Windows (Segoe UI) si está disponible.
fn theme(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    if let Ok(data) = std::fs::read(format!("{windir}\\Fonts\\segoeui.ttf")) {
        fonts.font_data.insert("segoe".into(), egui::FontData::from_owned(data));
        fonts.families.get_mut(&egui::FontFamily::Proportional).unwrap().insert(0, "segoe".into());
    }
    ctx.set_fonts(fonts);
    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|s| {
        use egui::TextStyle::*;
        s.text_styles = [
            (Heading, FontId::proportional(20.0)),
            (Body, FontId::proportional(14.0)),
            (Button, FontId::proportional(14.0)),
            (Small, FontId::proportional(12.0)),
            (Monospace, FontId::monospace(13.0)),
        ]
        .into();
        s.spacing.item_spacing = vec2(8.0, 8.0);
        s.spacing.button_padding = vec2(12.0, 6.0);
        s.spacing.interact_size.y = 32.0;
        let v = &mut s.visuals;
        v.panel_fill = BG;
        v.window_fill = CARD;
        v.extreme_bg_color = FIELD;
        v.override_text_color = Some(TEXT);
        v.selection.bg_fill = ACCENT.gamma_multiply(0.55);
        v.selection.stroke = Stroke::new(1.0_f32, TEXT);
        v.hyperlink_color = Color32::from_rgb(147, 197, 253);
        for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
            w.rounding = Rounding::same(8.0);
        }
        v.widgets.inactive.weak_bg_fill = FIELD;
        v.widgets.inactive.bg_fill = FIELD;
        v.widgets.hovered.weak_bg_fill = BORDER;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT);
        v.widgets.active.weak_bg_fill = ACCENT;
    });
}

fn primary(text: &str) -> egui::Button<'_> {
    egui::Button::new(RichText::new(text).color(Color32::WHITE).strong()).fill(ACCENT)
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
    p.rect_filled(rect, Rounding::same(8.0), FIELD);
    let c = rect.center();
    let stroke = Stroke::new(2.0_f32, MUTED);
    match kind {
        "video" => {
            let tri = vec![c + vec2(-8.0, -11.0), c + vec2(12.0, 0.0), c + vec2(-8.0, 11.0)];
            p.add(egui::Shape::convex_polygon(tri, MUTED, Stroke::NONE));
        }
        "audio" => {
            p.circle_filled(c + vec2(-6.0, 9.0), 5.0, MUTED);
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
        Request {
            kind: kind.into(),
            url,
            quality: quality.into(),
            subs: if self.subs && kind != "direct" { self.languages.clone() } else { String::new() },
            start: self.start.clone(),
            end: self.end.clone(),
            ..Default::default()
        }
    }

    /// Admite varios enlaces a la vez, separados por espacios o saltos de línea.
    fn add(&mut self) {
        let urls: Vec<String> = self.url.split_whitespace().map(str::to_string).collect();
        let mut rejected = Vec::new();
        self.notice.clear();
        for url in &urls {
            if let Err(e) = self.manager.add(self.request(url.clone())) {
                rejected.push(url.clone());
                self.notice = e;
            }
        }
        if rejected.len() < urls.len() {
            self.tab = 0;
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
                    ui.colored_label(DANGER, &list.error);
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
                        ui.label(RichText::new(format!("{chosen} de {}", list.entries.len())).color(MUTED));
                    });
                    egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                        for (i, e) in list.entries.iter_mut().enumerate() {
                            let name = if e.title.is_empty() { &e.url } else { &e.title };
                            let time = e.duration.map(|d| format!("  ·  {}", duration(d))).unwrap_or_default();
                            ui.checkbox(&mut e.chosen, format!("{}. {name}{time}", i + 1));
                        }
                    });
                    ui.label(RichText::new(format!("Formato: {}. Se guardan en una carpeta con el nombre de la lista.", MODES[self.mode].0)).small().color(MUTED));
                    download = ui.add_enabled(chosen > 0, primary(&format!("Descargar {chosen}"))).clicked();
                }
            });
        if download {
            for (i, e) in list.entries.iter().enumerate().filter(|(_, e)| e.chosen) {
                let mut req = self.request(e.url.clone());
                if req.kind == "direct" {
                    req.kind = "video".into();
                }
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

    fn options(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.checkbox(&mut self.subs, "Subtítulos");
            ui.add_enabled(self.subs, egui::TextEdit::singleline(&mut self.languages).desired_width(70.0))
                .on_hover_text("Idiomas separados por comas, por ejemplo es,en");
            ui.add_space(12.0);
            ui.label(RichText::new("Recortar desde").color(MUTED));
            ui.add(egui::TextEdit::singleline(&mut self.start).hint_text("0:00").desired_width(60.0));
            ui.label(RichText::new("hasta").color(MUTED));
            ui.add(egui::TextEdit::singleline(&mut self.end).hint_text("final").desired_width(60.0));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let ready = !self.url.trim().is_empty();
                if ui.add_enabled(ready, egui::Button::new("Ver lista de reproducción")).clicked() {
                    self.open_playlist(ui.ctx());
                }
            });
        });
        if !self.notice.is_empty() {
            ui.colored_label(DANGER, &self.notice);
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
            ui.label(RichText::new("Descárgalo").heading().strong());
            ui.add_space(12.0);
            let field_width = (ui.available_width() - 300.0).max(140.0);
            let field = ui.add(
                egui::TextEdit::singleline(&mut self.url)
                    .hint_text(RichText::new("Pega uno o varios enlaces").color(MUTED))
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
        });
    }

    fn footer(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let (folder, mut parallel) = {
                let c = self.manager.config.lock().unwrap();
                (c.folder.clone(), c.parallel)
            };
            ui.label(RichText::new("Guardar en").color(MUTED));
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
                ui.label(RichText::new("Descargas simultáneas").color(MUTED)).on_hover_text("Con 1 se descargan una por una");
            });
        });
        ui.horizontal(|ui| {
            let mut auto = self.manager.config.lock().unwrap().auto_update;
            if ui.checkbox(&mut auto, "Actualizar yt-dlp automáticamente").changed() {
                self.manager.config.lock().unwrap().auto_update = auto;
                self.manager.save_config();
            }
            let (running, message) = {
                let u = self.manager.updater.lock().unwrap();
                (u.running, u.message.clone())
            };
            if ui.add_enabled(!running, egui::Button::new("Actualizar ahora")).clicked() {
                crate::update::start(self.manager.clone());
            }
            ui.label(RichText::new(message).small().color(MUTED));
        });
        ui.horizontal(|ui| {
            let (mut limit, mut by_type) = {
                let c = self.manager.config.lock().unwrap();
                (c.speed_limit, c.by_type)
            };
            let sorted = ui.checkbox(&mut by_type, "Separar en carpetas por tipo").changed();
            ui.add_space(16.0);
            ui.label(RichText::new("Límite por descarga").color(MUTED)).on_hover_text("0 = sin límite. Se aplica a las descargas que empiecen o se reanuden");
            let limited = ui.add(egui::DragValue::new(&mut limit).range(0..=1_000_000).speed(50).suffix(" KB/s")).changed();
            if sorted || limited {
                let mut c = self.manager.config.lock().unwrap();
                c.speed_limit = limit;
                c.by_type = by_type;
                drop(c);
                self.manager.save_config();
            }
            ui.add_space(16.0);
            let (mut connections, mut proxy) = {
                let c = self.manager.config.lock().unwrap();
                (c.connections, c.proxy.clone())
            };
            ui.label(RichText::new("Conexiones").color(MUTED)).on_hover_text("Conexiones simultáneas por archivo");
            let changed = ui.add(egui::DragValue::new(&mut connections).range(1..=16)).changed();
            ui.add_space(16.0);
            ui.label(RichText::new("Proxy").color(MUTED));
            let typed = ui
                .add(egui::TextEdit::singleline(&mut proxy).hint_text("sin proxy").desired_width(150.0))
                .on_hover_text("Ejemplos: http://host:8080 o socks5://host:1080")
                .changed();
            if changed || typed {
                {
                    let mut c = self.manager.config.lock().unwrap();
                    c.connections = connections;
                    c.proxy = proxy;
                }
                self.manager.apply_network();
                self.manager.save_config();
            }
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
            ("En cola", MUTED),
            ("Descargando", ACCENT),
            ("Pausado", WARN),
            ("Completado", OK),
            ("Error", DANGER),
            ("Cancelado", MUTED),
        ][state as usize];

        egui::Frame::none().fill(CARD).rounding(12.0).stroke(Stroke::new(1.0_f32, BORDER)).inner_margin(12.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                if self.selecting {
                    let mut on = self.selected.contains(&job.id);
                    if ui.checkbox(&mut on, "").changed() {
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
                    ui.add(egui::Label::new(RichText::new(details.join("  ·  ")).small().color(MUTED)).truncate());

                    if state != DONE {
                        let fraction = if total > 0 { (done as f32 / total as f32).min(1.0) } else { 0.0 };
                        ui.add(egui::ProgressBar::new(fraction).desired_height(6.0).fill(color).animate(state == RUNNING && total == 0));
                    }
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(label).color(color).strong().small());
                        let mut status = Vec::new();
                        if state == DONE {
                            status.push(human(total.max(done) as f64));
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
                        ui.label(RichText::new(status.join("  ·  ")).small().color(MUTED));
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
                    if !message.is_empty() {
                        let color = if state == FAILED { DANGER } else { MUTED };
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
            self.missing = missing_tools();
            self.checked = Instant::now();
        }
        let bar = egui::Frame::none().fill(PANEL).inner_margin(egui::Margin::symmetric(16.0, 12.0));
        egui::TopBottomPanel::top("top").frame(bar).show(ctx, |ui| {
            self.header(ui);
            self.options(ui);
        });
        egui::TopBottomPanel::bottom("bottom").frame(bar).show(ctx, |ui| self.footer(ui));
        let body = egui::Frame::none().fill(BG).inner_margin(16.0);
        egui::CentralPanel::default().frame(body).show(ctx, |ui| {
            let jobs = self.manager.jobs.lock().unwrap().clone();
            ui.horizontal(|ui| {
                for (i, name) in TABS.iter().enumerate() {
                    let count = jobs.iter().filter(|j| matches_tab(i, j.state())).count();
                    let selected = self.tab == i;
                    let text = RichText::new(format!("{name}  {count}")).color(if selected { TEXT } else { MUTED });
                    let fill = if selected { FIELD } else { Color32::TRANSPARENT };
                    if ui.add(egui::Button::new(text).fill(fill).rounding(16.0)).clicked() {
                        self.tab = i;
                    }
                }
            });
            if !self.missing.is_empty() {
                egui::Frame::none().fill(FIELD).rounding(8.0).stroke(Stroke::new(1.0_f32, WARN)).inner_margin(10.0).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let how = if cfg!(windows) { "Abre \"Instalar componentes\" en el menú Inicio." } else { "En Terminal: brew install yt-dlp ffmpeg deno" };
                    ui.label(format!("Faltan componentes: {}. {how}", self.missing.join(", ")));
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
                    ui.label(RichText::new("Pega un enlace arriba o usa el botón \"Descargar\" sobre cualquier video.").color(MUTED));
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
    let script = "[Console]::OutputEncoding=[Text.Encoding]::UTF8; Add-Type -AssemblyName System.Windows.Forms; \
                  $d = New-Object System.Windows.Forms.FolderBrowserDialog; if ($d.ShowDialog() -eq 'OK') { $d.SelectedPath }";
    let out = hidden(Command::new("powershell").args(["-NoProfile", "-STA", "-Command", script])).output().ok()?;
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    (!s.is_empty()).then(|| s.into())
}
