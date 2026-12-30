//! Ventanas de lista de reproducción y de varios enlaces.
use crate::i18n::{t, tf};
use super::*;

impl App {
    pub(super) fn open_playlist(&mut self, ctx: &egui::Context) {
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

    pub(super) fn playlist_window(&mut self, ctx: &egui::Context) {
        let Some(mut list) = self.playlist.take() else { return };
        if let Some(result) = list.result.lock().unwrap().take() {
            match result {
                Ok(v) => {
                    list.title = v["title"].as_str().unwrap_or(t("Lista")).to_string();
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
        egui::Window::new(t("Lista de reproducción"))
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
                        ui.label(t("Leyendo la lista..."));
                    });
                } else {
                    ui.label(RichText::new(&list.title).strong());
                    let chosen = list.entries.iter().filter(|e| e.chosen).count();
                    ui.horizontal(|ui| {
                        if ui.button(t("Marcar todo")).clicked() {
                            list.entries.iter_mut().for_each(|e| e.chosen = true);
                        }
                        if ui.button(t("Desmarcar todo")).clicked() {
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
                    ui.label(RichText::new(tf("Formato: {}. Se guardan en una carpeta con el nombre de la lista.", &[&t(MODES[self.mode].0)])).small().color(palette(ui.ctx()).muted));
                    download = ui.add_enabled(chosen > 0, primary(&tf("Descargar {}", &[&chosen]))).clicked();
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

    pub(super) fn batch_window(&mut self, ctx: &egui::Context) {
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
        egui::Window::new(t("Descarga por lote")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0)).open(&mut open).show(ctx, |ui| {
            ui.set_width(560.0);
            ui.label(RichText::new(t("Un enlace por línea, o arrastra aquí un archivo .txt.")).color(palette(ui.ctx()).muted));
            ui.label(RichText::new(t("Rangos: https://sitio/foto[01-20].jpg. Para verificar un archivo, escribe su SHA-256 después del enlace.")).small().color(palette(ui.ctx()).muted));
            egui::ScrollArea::vertical().max_height(220.0).show(ui, |ui| {
                ui.add(egui::TextEdit::multiline(&mut text).desired_rows(10).desired_width(f32::INFINITY));
            });
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("batch-format").width(180.0).selected_text(t(BATCH_FORMATS[self.batch_format].0)).show_ui(ui, |ui| {
                    for (i, m) in BATCH_FORMATS.iter().enumerate() {
                        ui.selectable_value(&mut self.batch_format, i, t(m.0));
                    }
                });
                go = ui.add_enabled(!items.is_empty(), primary(&tf("Descargar {}", &[&items.len()]))).clicked();
                if items.len() == crate::batch::MAX {
                    ui.colored_label(palette(ui.ctx()).warn, tf("Máximo {} por lote", &[&crate::batch::MAX]));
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
}
