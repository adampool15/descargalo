use super::theme::{self, palette};
use super::App;
use crate::i18n::t;
use crate::job::Request;
use crate::util::human;
use eframe::egui::{self, vec2, RichText};
use std::sync::mpsc::{channel, Receiver};

type Files = Result<Vec<(String, u64)>, String>;

pub(super) struct Picker {
    url: String,
    loading: Receiver<Files>,
    files: Option<Files>,
    chosen: Vec<bool>,
}

impl App {
    /// Pide la lista de archivos en segundo plano y deja elegir cuáles bajar.
    pub(super) fn open_torrent(&mut self, url: String) {
        let (send, loading) = channel();
        let (source, dir) = (url.clone(), self.manager.config.lock().unwrap().folder.clone());
        std::thread::spawn(move || send.send(crate::torrent::list(&source, &dir)));
        self.torrent = Some(Picker { url, loading, files: None, chosen: Vec::new() });
    }

    pub(super) fn torrent_window(&mut self, ctx: &egui::Context) {
        let Some(mut picker) = self.torrent.take() else { return };
        if picker.files.is_none() {
            if let Ok(found) = picker.loading.try_recv() {
                picker.chosen = vec![true; found.as_ref().map_or(0, Vec::len)];
                picker.files = Some(found);
            }
            ctx.request_repaint_after(std::time::Duration::from_millis(300));
        }
        let (mut open, mut go) = (true, false);
        egui::Window::new("Torrent").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0)).open(&mut open).show(ctx, |ui| {
            ui.set_width(480.0);
            match &picker.files {
                None => {
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(t("Buscando los archivos..."));
                    });
                }
                Some(Err(e)) => {
                    ui.colored_label(palette(ui.ctx()).warn, e);
                }
                Some(Ok(files)) => {
                    egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                        for ((name, size), on) in files.iter().zip(picker.chosen.iter_mut()) {
                            theme::checkbox(ui, true, on, format!("{name}  ·  {}", human(*size as f64)));
                        }
                    });
                    ui.label(RichText::new(t("Las demás personas del torrent ven tu dirección IP")).small().color(palette(ui.ctx()).muted));
                    go = ui.add_enabled(picker.chosen.iter().any(|c| *c), egui::Button::new(t("Descargar"))).clicked();
                }
            }
        });
        if go {
            let all = picker.chosen.iter().all(|c| *c);
            let files = picker.chosen.iter().enumerate().filter(|(_, on)| **on && !all).map(|(i, _)| i).collect();
            if let Err(e) = self.add_here(Request { kind: "torrent".into(), url: picker.url, files, ..Default::default() }) {
                self.notice = e;
            }
        } else if open {
            self.torrent = Some(picker);
        }
    }
}
