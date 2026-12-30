//! Bienvenida y guía: lo que antes se leía en un archivo de texto.
use crate::i18n::{t, tf};
use super::*;

/// La carpeta de la extensión que dejó el instalador.
fn extension_folder() -> Option<std::path::PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.join("extension");
    dir.is_dir().then_some(dir)
}

impl App {
    pub(super) fn help_window(&mut self, ctx: &egui::Context) {
        if !self.help {
            return;
        }
        let mut open = true;
        let mut done = false;
        egui::Window::new(t("Bienvenido a Descárgalo")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0)).open(&mut open).show(ctx, |ui| {
            ui.set_width(520.0);
            let p = palette(ui.ctx());
            let room = (ui.ctx().screen_rect().height() - 120.0).max(220.0);
            egui::ScrollArea::vertical().max_height(room).auto_shrink([false, true]).show(ui, |ui| {
                ui.label(RichText::new(t("1. Componentes")).strong());
                if self.missing.is_empty() {
                    ui.colored_label(p.ok, t("Todo listo: yt-dlp, FFmpeg y Deno están instalados."));
                } else {
                    self.components(ui);
                }
                ui.add_space(10.0);
                ui.label(RichText::new(t("2. Extensión para Brave o Chrome (una sola vez)")).strong());
                ui.label(t("Abre brave://extensions o chrome://extensions, activa \"Modo de desarrollador\", pulsa \"Cargar descomprimida\" y elige la carpeta de la extensión."));
                match extension_folder() {
                    Some(dir) => {
                        ui.horizontal(|ui| {
                            if ui.button(t("Copiar ruta de la carpeta")).clicked() {
                                ui.ctx().copy_text(dir.display().to_string());
                            }
                            if ui.button(t("Abrir carpeta")).clicked() {
                                open_path(&dir, false);
                            }
                        });
                    }
                    None => {
                        ui.hyperlink_to(t("Descargar la extensión"), format!("{}/releases/latest", settings::REPOSITORY));
                    }
                }
                ui.add_space(10.0);
                ui.label(RichText::new("3. A descargar").strong());
                ui.label(t("Pega un enlace arriba, o usa el botón \"Descargar\" que aparece sobre los videos. Los archivos quedan en Descargas/Descargalo."));
                ui.add_space(10.0);
                done = ui.add(primary(t("Empezar"))).clicked();
            });
        });
        if done || !open {
            self.help = false;
            let mut c = self.manager.config.lock().unwrap();
            if !c.welcomed {
                c.welcomed = true;
                drop(c);
                self.manager.save_config();
            }
        }
    }

    /// Qué falta y el botón para instalarlo sin salir de la ventana.
    pub(super) fn components(&mut self, ui: &mut egui::Ui) {
        let p = palette(ui.ctx());
        let (running, message) = {
            let i = self.manager.installer.lock().unwrap();
            (i.running, i.message.clone())
        };
        ui.label(tf("Faltan componentes para videos y audio: {}.", &[&self.missing.join(", ")]));
        ui.horizontal(|ui| {
            if running {
                ui.spinner();
            } else if ui.add(primary(t("Instalar ahora"))).clicked() {
                crate::components::install(self.manager.clone());
            }
            ui.label(RichText::new(&message).small().color(p.muted));
        });
        let how = if cfg!(windows) { t("Se instalan con winget, de Microsoft. Al pulsar el botón aceptas las licencias de cada componente.") } else { t("En macOS se usa Homebrew (brew.sh).") };
        ui.label(RichText::new(how).small().color(p.muted));
    }
}
