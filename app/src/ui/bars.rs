//! Cabecera, avisos y pie de la ventana.
use crate::i18n::{t, tf};
use super::*;

pub(super) fn pick_folder() -> Option<std::path::PathBuf> {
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

impl App {
    pub(super) fn banners(&mut self, ui: &mut egui::Ui) {
        let scheduled = *self.manager.start_at.lock().unwrap();
        if let Some(when) = scheduled {
            ui.horizontal(|ui| {
                ui.colored_label(palette(ui.ctx()).warn, tf("La cola empezará el {}. Deja la aplicación abierta y el equipo encendido.", &[&when.format("%d/%m %H:%M")]));
                if ui.button(t("Empezar ya")).clicked() {
                    self.manager.start_now();
                }
            });
        }
        if let Some(url) = self.copied.lock().unwrap().take() {
            self.offer = Some(url);
        }
        if let Some(url) = self.offer.clone() {
            ui.horizontal(|ui| {
                ui.label(t("Enlace copiado:"));
                let short: String = url.chars().take(70).collect();
                ui.label(RichText::new(short).color(palette(ui.ctx()).muted)).on_hover_text(&url);
                if ui.add(primary(t("Descargar"))).clicked() {
                    let mut req = self.request(url.clone());
                    if crate::batch::is_file(&url) {
                        req.kind = "direct".into();
                        req.quality.clear();
                    } else if req.kind == "direct" {
                        req.kind = "video".into();
                    }
                    if let Err(e) = self.add_here(req) {
                        self.notice = e;
                    }
                    self.offer = None;
                }
                if ui.button(t("Ignorar")).clicked() {
                    self.offer = None;
                }
            });
        }
        if let Some(sum) = self.checksum.lock().unwrap().take() {
            ui.ctx().copy_text(sum.clone());
            self.notice = tf("SHA-256 copiado: {}", &[&sum]);
        }
    }

    pub(super) fn header(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.add(egui::Image::new(&self.logo).fit_to_exact_size(vec2(32.0, 32.0)));
            ui.label(RichText::new("descárgalo").size(21.0).strong());
            ui.add_space(8.0);
            let field_width = (ui.available_width() - 540.0).max(140.0);
            let field = ui.add(
                egui::TextEdit::singleline(&mut self.url)
                    .hint_text(RichText::new(t("Pega uno o varios enlaces")).color(palette(ui.ctx()).muted))
                    .margin(vec2(12.0, 8.0))
                    .desired_width(field_width),
            );
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            egui::ComboBox::from_id_salt("mode").width(160.0).selected_text(t(MODES[self.mode].0)).show_ui(ui, |ui| {
                for (i, m) in MODES.iter().enumerate() {
                    ui.selectable_value(&mut self.mode, i, t(m.0));
                }
            });
            if ui.add_enabled(!self.url.trim().is_empty(), primary(t("Descargar"))).clicked() || (enter && !self.url.trim().is_empty()) {
                self.add();
            }
            if ui.button(t("Lote")).on_hover_text(t("Muchos enlaces a la vez, rangos o un archivo .txt")).clicked() {
                self.batch = Some(std::mem::take(&mut self.url).split_whitespace().collect::<Vec<_>>().join("\n"));
            }
            let full = self.manager.config.lock().unwrap().view == "completa";
            let name = if full { t("Vista: Completa") } else { t("Vista: Simple") };
            if ui.button(name).on_hover_text(t("Cambiar entre la vista completa y la simple")).clicked() {
                self.set_view(if full { "simple" } else { "completa" });
            }
            let dark = ui.visuals().dark_mode;
            let (icon, tip) = if dark { ("☀", t("Cambiar a modo claro")) } else { ("🌙", t("Cambiar a modo oscuro")) };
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

    pub(super) fn footer(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            let (folder, mut parallel) = {
                let c = self.manager.config.lock().unwrap();
                (c.folder.clone(), c.parallel)
            };
            ui.label(RichText::new(t("Guardar en")).color(palette(ui.ctx()).muted));
            if ui.link(folder.display().to_string()).on_hover_text(t("Abrir la carpeta")).clicked() {
                let _ = std::fs::create_dir_all(&folder);
                open_path(&folder, false);
            }
            if ui.button(t("Cambiar")).clicked() {
                if let Some(f) = pick_folder() {
                    self.manager.config.lock().unwrap().folder = f;
                    self.manager.save_config();
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(t("Ajustes")).clicked() {
                    self.settings = !self.settings;
                }
                ui.menu_button(t("Herramientas"), |ui| {
                    if ui.button(t("Editar un archivo")).on_hover_text(t("Recortar, comprimir, convertir, reparar o transcribir")).clicked() {
                        ui.close_menu();
                        if let Some(p) = extra::pick_file() {
                            self.open_tools(p);
                        }
                    }
                    if ui.button(t("Abrir un .torrent")).clicked() {
                        ui.close_menu();
                        if let Some(p) = extra::pick_file() {
                            self.open_torrent(p.display().to_string());
                        }
                    }
                    if ui.button(t("Descargas privadas")).on_hover_text(t("Lo que no quieres en la pantalla principal")).clicked() {
                        self.open_private();
                        ui.close_menu();
                    }
                    if ui.button(t("Vigilar páginas")).on_hover_text(t("Vigilar un hilo de foro y bajar lo nuevo")).clicked() {
                        self.open_watches("");
                        ui.close_menu();
                    }
                });
                // El nombre del menú avisa si hay algo programado.
                let waiting = self.manager.start_at.lock().unwrap().is_some();
                let title = if waiting || self.after != 0 { t("Cola •") } else { t("Cola") };
                ui.menu_button(title, |ui| {
                    ui.set_min_width(230.0);
                    ui.horizontal(|ui| {
                        ui.label(t("Descargas simultáneas"));
                        if ui.add(egui::DragValue::new(&mut parallel).range(1..=8)).changed() {
                            self.manager.config.lock().unwrap().parallel = parallel;
                            self.manager.save_config();
                            self.manager.schedule();
                        }
                    });
                    ui.horizontal(|ui| {
                        ui.label(t("Empezar a las"));
                        ui.add(egui::TextEdit::singleline(&mut self.program).hint_text("23:30").desired_width(56.0));
                        if ui.add_enabled(!self.program.trim().is_empty(), egui::Button::new(t("Programar"))).clicked() {
                            match self.manager.program(&self.program) {
                                Ok(()) => self.notice.clear(),
                                Err(e) => self.notice = e,
                            }
                            ui.close_menu();
                        }
                    });
                    ui.separator();
                    ui.label("Al terminar");
                    for (i, name) in AFTER.iter().enumerate() {
                        ui.radio_value(&mut self.after, i, t(name));
                    }
                });
            });
        });
    }
}
