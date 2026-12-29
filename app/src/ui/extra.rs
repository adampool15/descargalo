//! Ventanas de ZIP, hilos vigilados, conversión y control desde el teléfono.
use super::*;
use crate::zip::Listing;
use std::path::PathBuf;

pub(super) struct ZipView {
    req: Request,
    result: Arc<Mutex<Option<Result<Listing, String>>>>,
    listing: Option<Result<Listing, String>>,
    filter: String,
}

pub(super) struct WatchForm {
    url: String,
    name: String,
    minutes: u64,
    only_new: bool,
    error: String,
}

#[derive(Default)]
pub(super) struct Extra {
    pub zip: Option<ZipView>,
    pub watches: Option<WatchForm>,
    pub convert: Option<PathBuf>,
    /// Enlace para el código QR; se calcula al abrir Ajustes.
    pub phone_link: Option<Option<String>>,
}

pub(super) fn is_zip(url: &str) -> bool {
    url.split(['?', '#']).next().unwrap_or("").to_ascii_lowercase().ends_with(".zip")
}

fn window(title: &str) -> egui::Window<'_> {
    egui::Window::new(title).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0))
}

fn qr(ui: &mut egui::Ui, text: &str) {
    let Ok(code) = qrcode::QrCode::new(text.as_bytes()) else { return };
    let width = code.width();
    let cell = 4.0;
    let quiet = 4.0 * cell;
    let (rect, response) = ui.allocate_exact_size(egui::Vec2::splat(width as f32 * cell + 2.0 * quiet), egui::Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Label, true, "Código QR para conectar el teléfono"));
    ui.painter().rect_filled(rect, Rounding::same(8.0), Color32::WHITE);
    for (i, color) in code.to_colors().iter().enumerate() {
        if *color == qrcode::Color::Dark {
            let at = rect.min + vec2(quiet + (i % width) as f32 * cell, quiet + (i / width) as f32 * cell);
            ui.painter().rect_filled(egui::Rect::from_min_size(at, egui::Vec2::splat(cell)), Rounding::ZERO, Color32::BLACK);
        }
    }
}

pub(super) fn pick_file() -> Option<PathBuf> {
    let text = if cfg!(target_os = "macos") {
        Command::new("osascript").args(["-e", "POSIX path of (choose file)"]).output()
    } else if cfg!(windows) {
        let script = "[Console]::OutputEncoding=[Text.Encoding]::UTF8; Add-Type -AssemblyName System.Windows.Forms; \
                      $d = New-Object System.Windows.Forms.OpenFileDialog; if ($d.ShowDialog() -eq 'OK') { $d.FileName }";
        hidden(Command::new("powershell").args(["-NoProfile", "-STA", "-Command", script])).output()
    } else {
        return None;
    };
    let s = String::from_utf8_lossy(&text.ok()?.stdout).trim().to_string();
    (!s.is_empty()).then(|| s.into())
}

impl App {
    pub(super) fn open_zip(&mut self, ctx: &egui::Context, req: Request) {
        let result = Arc::new(Mutex::new(None));
        let (slot, ctx, job) = (result.clone(), ctx.clone(), req.clone());
        std::thread::spawn(move || {
            *slot.lock().unwrap() = Some(crate::zip::list(&job));
            ctx.request_repaint();
        });
        self.extra.zip = Some(ZipView { req, result, listing: None, filter: String::new() });
    }

    pub(super) fn open_watches(&mut self, url: &str) {
        self.extra.watches = Some(WatchForm { url: url.into(), name: String::new(), minutes: 15, only_new: true, error: String::new() });
    }

    /// Atiende lo que pidió la extensión o un archivo arrastrado.
    pub(super) fn incoming(&mut self, ctx: &egui::Context) {
        let asked = self.manager.show.lock().unwrap().take();
        if let Some((view, req)) = asked {
            match view.as_str() {
                "zip" => self.open_zip(ctx, req),
                "watch" => self.open_watches(&req.url),
                _ => {}
            }
            crate::tray::show(ctx);
        }
        // Soltar un archivo del equipo sobre la ventana ofrece convertirlo.
        if self.batch.is_none() {
            if let Some(path) = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone())) {
                if crate::convert::targets(&path).is_empty() {
                    self.notice = "Ese tipo de archivo no se puede convertir".into();
                } else {
                    self.extra.convert = Some(path);
                }
            }
        }
    }

    pub(super) fn extra_windows(&mut self, ctx: &egui::Context) {
        self.zip_window(ctx);
        self.watch_window(ctx);
        self.convert_window(ctx);
    }

    fn zip_window(&mut self, ctx: &egui::Context) {
        let Some(mut view) = self.extra.zip.take() else { return };
        if let Some(result) = view.result.lock().unwrap().take() {
            view.listing = Some(result);
        }
        let mut open = true;
        let mut download = false;
        window("Contenido del ZIP").open(&mut open).show(ctx, |ui| {
            ui.set_width(560.0);
            match &view.listing {
                None => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label("Leyendo el índice, sin bajar el archivo...");
                    });
                }
                Some(Err(e)) => {
                    ui.colored_label(DANGER, e);
                }
                Some(Ok(list)) => {
                    let total: u64 = list.entries.iter().map(|e| e.size).sum();
                    ui.label(format!("{} elementos  ·  {} comprimido  ·  {} al extraer", list.entries.len(), human(list.archive as f64), human(total as f64)));
                    ui.add(egui::TextEdit::singleline(&mut view.filter).hint_text("Buscar por nombre").desired_width(f32::INFINITY));
                    let wanted = view.filter.to_lowercase();
                    let shown: Vec<_> = list.entries.iter().filter(|e| wanted.is_empty() || e.name.to_lowercase().contains(&wanted)).collect();
                    egui::ScrollArea::vertical().max_height(300.0).auto_shrink([false, true]).show_rows(ui, 18.0, shown.len(), |ui, range| {
                        for e in &shown[range] {
                            let lock = if e.encrypted { "  ·  con clave" } else { "" };
                            ui.add(egui::Label::new(RichText::new(format!("{}   {}{lock}", e.name, human(e.size as f64))).small()).truncate()).on_hover_text(&e.name);
                        }
                    });
                    download = ui.add(primary("Descargar el ZIP")).clicked();
                }
            }
        });
        if download {
            let mut req = view.req.clone();
            req.kind = "direct".into();
            match self.manager.add(req) {
                Ok(_) => self.tab = 0,
                Err(e) => self.notice = e,
            }
        } else if open {
            self.extra.zip = Some(view);
        }
    }

    fn watch_window(&mut self, ctx: &egui::Context) {
        let Some(mut form) = self.extra.watches.take() else { return };
        let mut open = true;
        let list = self.manager.watches.lock().unwrap().clone();
        window("Hilos vigilados").open(&mut open).show(ctx, |ui| {
            ui.set_width(560.0);
            ui.label(RichText::new("Revisa un hilo de foro o una página y baja las imágenes, videos y archivos que aparezcan. Solo mientras Descárgalo esté abierto.").small().color(MUTED));
            egui::Grid::new("hilo").num_columns(2).spacing([12.0, 8.0]).show(ui, |ui| {
                ui.label("Dirección");
                ui.add(egui::TextEdit::singleline(&mut form.url).hint_text("https://...").desired_width(400.0));
                ui.end_row();
                ui.label("Nombre de carpeta");
                ui.add(egui::TextEdit::singleline(&mut form.name).hint_text("opcional").desired_width(240.0));
                ui.end_row();
                ui.label("Revisar cada");
                ui.add(egui::DragValue::new(&mut form.minutes).range(crate::watch::MIN_MINUTES..=1440).suffix(" min"));
                ui.end_row();
            });
            ui.checkbox(&mut form.only_new, "Solo lo que se publique desde ahora");
            if ui.add_enabled(!form.url.trim().is_empty(), primary("Vigilar")).clicked() {
                match self.manager.add_watch(&form.url, &form.name, form.minutes, form.only_new) {
                    Ok(()) => {
                        form.url.clear();
                        form.name.clear();
                        form.error.clear();
                    }
                    Err(e) => form.error = e,
                }
            }
            if !form.error.is_empty() {
                ui.colored_label(DANGER, &form.error);
            }
            ui.separator();
            if list.is_empty() {
                ui.label(RichText::new("Todavía no vigilas ningún hilo.").color(MUTED));
            }
            egui::ScrollArea::vertical().max_height(220.0).auto_shrink([false, true]).show(ui, |ui| {
                for w in &list {
                    ui.horizontal(|ui| {
                        let state = if w.active { "Activo" } else { "Detenido" };
                        ui.label(RichText::new(&w.name).strong()).on_hover_text(&w.url);
                        ui.label(RichText::new(format!("{state}  ·  cada {} min", w.minutes)).small().color(MUTED));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Quitar").clicked() {
                                self.manager.remove_watch(&w.url);
                            }
                            if ui.button(if w.active { "Detener" } else { "Activar" }).clicked() {
                                self.manager.set_watch_active(&w.url, !w.active);
                            }
                        });
                    });
                    if !w.message.is_empty() {
                        ui.label(RichText::new(&w.message).small().color(MUTED));
                    }
                }
            });
        });
        if open {
            self.extra.watches = Some(form);
        }
    }

    fn convert_window(&mut self, ctx: &egui::Context) {
        let Some(path) = self.extra.convert.clone() else { return };
        let mut open = true;
        let mut chosen = None;
        window("Convertir").open(&mut open).show(ctx, |ui| {
            ui.set_width(440.0);
            let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
            ui.add(egui::Label::new(RichText::new(name).strong()).truncate());
            ui.label(RichText::new("Se crea un archivo nuevo junto al original, que no se toca.").small().color(MUTED));
            let targets = crate::convert::targets(&path);
            for (title, group) in [("Video", &crate::convert::VIDEO[..]), ("Solo audio", &crate::convert::AUDIO[..]), ("Imagen", &crate::convert::IMAGE[..])] {
                if group.iter().any(|f| targets.contains(f)) {
                    ui.label(RichText::new(title).color(MUTED));
                    ui.horizontal_wrapped(|ui| {
                        for format in group.iter().filter(|f| targets.contains(f)) {
                            if ui.button(format.to_uppercase()).clicked() {
                                chosen = Some(*format);
                            }
                        }
                    });
                }
            }
        });
        if let Some(format) = chosen {
            match self.manager.add_convert(&path, format) {
                Ok(_) => self.tab = 0,
                Err(e) => self.notice = e,
            }
        }
        if !open || chosen.is_some() {
            self.extra.convert = None;
        }
    }

    /// Sección de Ajustes. Devuelve true si cambió algo.
    pub(super) fn extra_settings(&mut self, ui: &mut egui::Ui, c: &mut crate::manager::Config) -> bool {
        let mut changed = false;
        if cfg!(any(windows, target_os = "macos")) {
            let text = if cfg!(windows) { "Al cerrar, seguir en la bandeja" } else { "Al cerrar, minimizar (icono en la barra de menús)" };
            changed |= ui.add_enabled(self.tray.is_some(), egui::Checkbox::new(&mut c.tray_close, text)).changed();
        }
        changed |= ui.checkbox(&mut c.remember_session, "Recordar cifrada la sesión de lo que falta terminar").changed();
        ui.label(RichText::new("Permite continuar descargas que piden iniciar sesión después de reiniciar.").small().color(MUTED));
        ui.separator();
        if ui.checkbox(&mut c.phone, "Controlar desde el teléfono (misma red Wi-Fi)").changed() {
            changed = true;
            self.extra.phone_link = None;
        }
        if c.phone {
            let link = self.extra.phone_link.get_or_insert_with(crate::remote::link).clone();
            match link {
                Some(link) => {
                    ui.label(RichText::new("Escanea con la cámara del teléfono. No compartas este código: da control de tus descargas.").small().color(MUTED));
                    qr(ui, &link);
                    ui.horizontal(|ui| {
                        if ui.button("Copiar enlace").clicked() {
                            ui.ctx().copy_text(link.clone());
                        }
                        if ui.button("Generar otro código").on_hover_text("Desconecta los teléfonos anteriores").clicked() {
                            crate::remote::forget();
                            self.extra.phone_link = None;
                        }
                    });
                    let firewall = if cfg!(windows) { " Si Windows pregunta, permite solo redes privadas." } else { "" };
                    ui.label(RichText::new(format!("La conexión no va cifrada: úsala solo en tu red, nunca en una pública.{firewall}")).small().color(WARN));
                }
                None => {
                    ui.colored_label(WARN, "No encuentro una red local en este equipo.");
                    if ui.button("Volver a buscar").clicked() {
                        self.extra.phone_link = None;
                    }
                }
            }
        }
        changed
    }
}
