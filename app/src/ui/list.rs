//! La lista de descargas: filas, selección y acciones.
use crate::i18n::{t, tf};
use super::*;

pub(super) fn open_path(path: &std::path::Path, select: bool) {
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
pub(super) fn is_media(path: &std::path::Path) -> bool {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    ["mp4", "mkv", "webm", "mov", "mp3", "m4a", "opus", "ogg", "wav", "flac", "jpg", "jpeg", "png", "webp", "gif", "pdf", "md", "txt"].contains(&ext.as_str())
}

/// Marcador cuando no hay miniatura: un símbolo dibujado según el tipo.
pub(super) fn placeholder(p: &egui::Painter, rect: egui::Rect, kind: &str) {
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

pub(super) fn matches_tab(tab: usize, state: u8) -> bool {
    match tab {
        1 => matches!(state, QUEUED | RUNNING | PAUSED),
        2 => state == DONE,
        3 => state == FAILED,
        4 => state == PAUSED,
        5 => state == CANCELLED,
        _ => true,
    }
}

impl App {
    pub(super) fn bulk_bar(&mut self, ui: &mut egui::Ui, jobs: &[Arc<Job>], visible: &[&Arc<Job>]) {
        ui.horizontal(|ui| {
            if ui.selectable_label(self.selecting, t("Seleccionar")).clicked() {
                self.selecting = !self.selecting;
                self.selected.clear();
            }
            if self.selecting {
                if ui.button(t("Todo")).clicked() {
                    self.selected = visible.iter().map(|j| j.id).collect();
                }
                if ui.button(t("Ninguno")).clicked() {
                    self.selected.clear();
                }
            }
            // Sin selección, las acciones de t("Más") se aplican a todo lo que está a la vista.
            let targets: Vec<&Arc<Job>> = visible.iter().copied().filter(|j| !self.selecting || self.selected.contains(&j.id)).collect();
            let count = targets.len();
            let buttons = |app: &mut App, ui: &mut egui::Ui, suffix: String| {
                if ui.button(tf("Pausar{}", &[&suffix])).clicked() {
                    // Primero las que esperan, para que no arranquen al liberar cupo.
                    for wanted in [QUEUED, RUNNING] {
                        for j in targets.iter().filter(|j| j.state() == wanted) {
                            app.manager.stop(j, PAUSED);
                        }
                    }
                    ui.close_menu();
                }
                if ui.button(tf("Reanudar{}", &[&suffix])).clicked() {
                    for j in targets.iter().filter(|j| matches!(j.state(), PAUSED | FAILED | CANCELLED)) {
                        app.manager.resume(j);
                    }
                    ui.close_menu();
                }
                if ui.button(t("Copiar enlaces")).clicked() {
                    let links: Vec<&str> = targets.iter().map(|j| j.req.url.as_str()).filter(|u| u.starts_with("http")).collect();
                    ui.ctx().copy_text(links.join("\n"));
                    ui.close_menu();
                }
            };
            if self.selecting {
                buttons(self, ui, format!(" ({count})"));
                if ui.button(tf("Quitar ({})", &[&count])).clicked() {
                    for j in &targets {
                        self.textures.remove(&j.id);
                        self.manager.remove(j.id);
                    }
                    self.selected.clear();
                }
            } else {
                ui.menu_button(t("Más"), |ui| {
                    buttons(self, ui, t(" todo").into());
                    ui.separator();
                    let finished = jobs.iter().any(|j| matches!(j.state(), DONE | FAILED | CANCELLED));
                    if ui.add_enabled(finished, egui::Button::new(t("Limpiar historial"))).on_hover_text(t("Vacía la lista; no borra los archivos")).clicked() {
                        self.manager.clear_finished(self.private_view);
                        self.textures.clear();
                        ui.close_menu();
                    }
                });
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add(egui::TextEdit::singleline(&mut self.search).hint_text(t("Buscar en el historial")).desired_width(170.0));
            });
        });
    }

    pub(super) fn row(&mut self, ui: &mut egui::Ui, job: &Arc<Job>, remove: &mut Option<u64>) {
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
            (t("En cola"), palette(ui.ctx()).muted),
            (t("Descargando"), palette(ui.ctx()).accent),
            (t("Pausado"), palette(ui.ctx()).warn),
            (t("Completado"), palette(ui.ctx()).ok),
            (t("Error"), palette(ui.ctx()).danger),
            (t("Cancelado"), palette(ui.ctx()).muted),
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
                        details.push(t("Recorte").into());
                    }
                    if state == DONE && path.as_ref().is_some_and(|p| !p.exists()) {
                        details.push(t("El archivo ya no está en la carpeta").into());
                    }
                    details.extend(meta.uploader.clone());
                    details.extend(meta.duration.map(duration));
                    if let Ok(u) = url::Url::parse(&job.req.url) {
                        details.extend(u.host_str().map(|h| h.trim_start_matches("www.").to_string()));
                    }
                    ui.add(egui::Label::new(RichText::new(details.join("  ·  ")).small().color(palette(ui.ctx()).muted)).truncate());

                    if state != DONE {
                        let fraction = if total > 0 { (done as f32 / total as f32).min(1.0) } else { 0.0 };
                        let bar = ui.add(egui::ProgressBar::new(fraction).desired_height(6.0).fill(color).animate(state == RUNNING && total == 0));
                        // Mapa de partes: se ve qué tramos faltan mientras varias conexiones avanzan.
                        let chunks = job.info.lock().unwrap().chunks.clone();
                        if state == RUNNING && total > 0 && chunks.len() > 1 {
                            let (area, painter) = (bar.rect, ui.painter());
                            let x = |byte: u64| area.left() + area.width() * (byte as f64 / total as f64) as f32;
                            painter.rect_filled(area, 3.0, color);
                            for c in &chunks {
                                let gap = egui::Rect::from_x_y_ranges(x(c.pos)..=x(c.end.min(total)), area.y_range());
                                painter.rect_filled(gap.shrink2(egui::vec2(0.5, 0.0)), 0.0, ui.visuals().extreme_bg_color);
                            }
                        }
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
                            status.push(tf("{} de {}", &[&human(done as f64), &human(total as f64)]));
                        }
                        if state == RUNNING && speed > 0.0 {
                            status.push(format!("{}/s", human(speed)));
                            if total > done {
                                status.push(tf("faltan {}", &[&duration((total - done) as f64 / speed)]));
                            }
                        }
                        ui.label(RichText::new(status.join("  ·  ")).small().color(palette(ui.ctx()).muted));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button(t("Quitar")).on_hover_text(t("Quita de la lista; no borra el archivo terminado")).clicked() {
                                *remove = Some(job.id);
                            }
                            if let Some(p) = path.as_ref().filter(|_| state == DONE) {
                                if ui.button(t("Carpeta")).clicked() {
                                    open_path(p, true);
                                }
                                if is_media(p) && ui.add(primary(t("Abrir"))).clicked() {
                                    open_path(p, false);
                                }
                            }
                            if let Some(p) = path.as_ref().filter(|p| state == DONE && p.is_file()) {
                                if ui.button("SHA-256").on_hover_text(t("Calcula la huella del archivo y la copia")).clicked() {
                                    let (p, slot, ctx) = (p.clone(), self.checksum.clone(), ui.ctx().clone());
                                    std::thread::spawn(move || {
                                        *slot.lock().unwrap() = crate::http::sha256_file(&p).ok();
                                        ctx.request_repaint();
                                    });
                                }
                            }
                            if let Some(p) = path.as_ref().filter(|p| state == DONE && p.is_file()) {
                                if ui.button(t("Editar")).on_hover_text(t("Recortar, comprimir, convertir, reparar o transcribir")).clicked() {
                                    self.open_tools(p.clone());
                                }
                            }
                            // Una galería es una carpeta: lo privado solo mueve archivos.
                            if state == DONE && job.req.kind != "gallery" {
                                let private = job.private.load(Ordering::SeqCst);
                                if ui.button(t(if private { "Sacar de privadas" } else { "Hacer privada" })).clicked() {
                                    if let Err(e) = self.manager.set_private(job, !private) {
                                        self.notice = e;
                                    }
                                }
                            }
                            if job.req.kind == "direct" && state != DONE && extra::is_zip(&job.req.url) && ui.button(t("Ver contenido")).clicked() {
                                self.open_zip(ui.ctx(), job.req.clone());
                            }
                            if job.req.kind == "direct" && matches!(state, PAUSED | FAILED) && ui.button(t("Cambiar enlace")).on_hover_text(t("Si el enlace venció, pega el nuevo y continúa")).clicked() {
                                self.relink = Some((job.id, String::new()));
                            }
                            if state == FAILED && job.req.referer.starts_with("http") && ui.button(t("Página de origen")).on_hover_text(t("Vuelve a la página y descarga de nuevo: se conserva lo ya bajado")).clicked() {
                                ui.ctx().open_url(egui::OpenUrl::new_tab(&job.req.referer));
                            }
                            if matches!(state, RUNNING | QUEUED | PAUSED) && ui.button(t("Cancelar")).clicked() {
                                self.manager.stop(job, CANCELLED);
                            }
                            if matches!(state, RUNNING | QUEUED) && ui.button(t("Pausar")).clicked() {
                                self.manager.stop(job, PAUSED);
                            }
                            if state == PAUSED && ui.add(primary(t("Reanudar"))).clicked() {
                                self.manager.resume(job);
                            }
                            if matches!(state, FAILED | CANCELLED) && ui.add(primary(t("Reintentar"))).clicked() {
                                self.manager.resume(job);
                            }
                        });
                    });
                    if let Some((_, text)) = self.relink.as_mut().filter(|(id, _)| *id == job.id) {
                        let (mut apply, mut close) = (false, false);
                        ui.horizontal(|ui| {
                            ui.add(egui::TextEdit::singleline(text).hint_text(t("Enlace nuevo")).desired_width(360.0));
                            apply = ui.add(primary(t("Continuar"))).clicked();
                            close = ui.button(t("Cerrar")).clicked();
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
