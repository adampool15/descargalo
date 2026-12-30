use super::App;
use crate::i18n::t;
use eframe::egui::{self, vec2};

impl App {
    /// Entra en las privadas; si hay PIN, lo pide primero.
    pub(super) fn open_private(&mut self) {
        if self.manager.config.lock().unwrap().private_pin.is_empty() {
            self.show_private(true);
        } else {
            self.pin_prompt = Some(String::new());
        }
    }

    pub(super) fn show_private(&mut self, on: bool) {
        self.private_view = on;
        self.selecting = false;
        self.selected.clear();
        self.search.clear();
        self.tab = 0;
    }

    pub(super) fn pin_window(&mut self, ctx: &egui::Context) {
        let Some(mut pin) = self.pin_prompt.take() else { return };
        let (mut open, mut enter) = (true, false);
        egui::Window::new(t("Descargas privadas")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0)).open(&mut open).show(ctx, |ui| {
            ui.label(t("Escribe tu PIN"));
            let field = ui.add(egui::TextEdit::singleline(&mut pin).password(true).desired_width(160.0));
            if !field.has_focus() && !field.lost_focus() {
                field.request_focus();
            }
            enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            enter |= ui.button(t("Entrar")).clicked();
        });
        if enter {
            if crate::private::pin_matches(&self.manager.config.lock().unwrap().private_pin, &pin) {
                self.show_private(true);
                return;
            }
            self.notice = t("PIN incorrecto").into();
            pin.clear();
        }
        if open {
            self.pin_prompt = Some(pin);
        }
    }

    /// Ajustes de las privadas. Para cambiar un PIN hay que estar dentro de ellas.
    pub(super) fn private_settings(&mut self, ui: &mut egui::Ui, c: &mut crate::manager::Config) -> bool {
        let mut changed = false;
        ui.separator();
        ui.label(egui::RichText::new(t("Descargas privadas")).strong());
        ui.label(egui::RichText::new(c.private_folder.display().to_string()).small());
        if let Some(folder) = (ui.button(t("Cambiar carpeta privada")).clicked()).then(super::bars::pick_folder).flatten() {
            c.private_folder = folder;
            changed = true;
        }
        if c.private_pin.is_empty() || self.private_view {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.new_pin).password(true).hint_text(t("PIN nuevo")).desired_width(110.0));
                if ui.button(t("Guardar PIN")).clicked() && !self.new_pin.trim().is_empty() {
                    c.private_pin = crate::private::seal_pin(&std::mem::take(&mut self.new_pin));
                    changed = true;
                }
                if !c.private_pin.is_empty() && ui.button(t("Quitar PIN (solo ocultar)")).clicked() {
                    c.private_pin.clear();
                    changed = true;
                }
            });
        } else {
            ui.label(t("Entra en las privadas para cambiar el PIN"));
        }
        super::settings::note(ui, t("Es para que no se vean a simple vista: los archivos no se cifran"));
        changed
    }
}
