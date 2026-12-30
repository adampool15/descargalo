//! Ajustes, agrupados por tema en pestañas.
use super::*;

const SECTIONS: [&str; 5] = ["General", "Descargas", "Agentes de IA", "Teléfono", "Acerca de"];
pub(super) const REPOSITORY: &str = "https://github.com/adampool15/descargalo";

/// Orden para registrar el servidor MCP en Claude Code.
fn claude_code_command() -> String {
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "descargalo".into());
    format!("claude mcp add --scope user descargalo -- \"{exe}\" mcp")
}

fn note(ui: &mut egui::Ui, text: &str) {
    let color = palette(ui.ctx()).muted;
    ui.label(RichText::new(text).small().color(color));
}

impl App {
    pub(super) fn settings_window(&mut self, ctx: &egui::Context) {
        if !self.settings {
            return;
        }
        let mut open = true;
        let before = self.manager.config.lock().unwrap().clone();
        let mut c = before.clone();
        let mut changed = false;
        egui::Window::new("Ajustes").collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0)).open(&mut open).show(ctx, |ui| {
            ui.set_width(520.0);
            ui.horizontal(|ui| {
                for (i, name) in SECTIONS.iter().enumerate() {
                    ui.selectable_value(&mut self.section, i, *name);
                }
            });
            ui.separator();
            let room = (ui.ctx().screen_rect().height() - 170.0).max(200.0);
            egui::ScrollArea::vertical().max_height(room).auto_shrink([false, true]).show(ui, |ui| match self.section {
                0 => changed |= self.general(ui, &mut c),
                1 => changed |= downloads(ui, &mut c),
                2 => changed |= self.agents(ui, &mut c),
                3 => changed |= self.phone_settings(ui, &mut c),
                _ => self.about(ui),
            });
        });
        if changed {
            if c.agents {
                let _ = crate::security::token();
            }
            if c.theme != before.theme {
                ctx.set_theme(theme::preference(&c.theme));
            }
            *self.manager.config.lock().unwrap() = c;
            self.manager.apply_network();
            self.manager.save_config();
            self.manager.save_history();
        }
        if !open {
            self.extra.phone_link = None;
        }
        self.settings = open;
    }

    fn general(&mut self, ui: &mut egui::Ui, c: &mut crate::manager::Config) -> bool {
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.label("Apariencia");
            for (value, name) in [("system", "Como el sistema"), ("light", "Claro"), ("dark", "Oscuro")] {
                changed |= ui.selectable_value(&mut c.theme, value.to_string(), name).changed();
            }
        });
        if cfg!(any(windows, target_os = "macos")) {
            let text = if cfg!(windows) { "Al cerrar, seguir en la bandeja" } else { "Al cerrar, minimizar (icono en la barra de menús)" };
            changed |= theme::checkbox(ui, self.tray.is_some(), &mut c.tray_close, text).changed();
        }
        changed |= theme::checkbox(ui, true, &mut c.clipboard, "Ofrecer descargar los enlaces que copie").changed();
        changed |= theme::checkbox(ui, true, &mut c.auto_update, "Actualizar yt-dlp automáticamente").changed();
        ui.horizontal(|ui| {
            let (running, message) = {
                let u = self.manager.updater.lock().unwrap();
                (u.running, u.message.clone())
            };
            if ui.add_enabled(!running, egui::Button::new("Actualizar ahora")).clicked() {
                crate::update::start(self.manager.clone());
            }
            note(ui, &message);
        });
        changed
    }

    fn agents(&mut self, ui: &mut egui::Ui, c: &mut crate::manager::Config) -> bool {
        let changed = theme::checkbox(ui, true, &mut c.agents, "Permitir agentes de IA (MCP)").changed();
        note(ui, "Funciona con tu plan de Claude: la app de escritorio de Claude o Claude Code usan Descárgalo como herramienta. No hace falta clave de API.");
        note(ui, "Solo pueden pedir descargas de Internet, ver las suyas, leer sus transcripciones y cancelarlas. No borran ni abren tus archivos.");
        if !c.agents {
            return changed;
        }
        ui.add_space(8.0);
        ui.label(RichText::new("App de escritorio de Claude").strong());
        note(ui, "Ajustes > Desarrollador > Editar configuración. Pega esto, guarda y reinicia Claude.");
        if ui.button("Copiar configuración").clicked() {
            ui.ctx().copy_text(mcp_config());
        }
        ui.add_space(8.0);
        ui.label(RichText::new("Claude Code").strong());
        note(ui, "Ejecuta una vez en la terminal:");
        if ui.button("Copiar orden").clicked() {
            ui.ctx().copy_text(claude_code_command());
        }
        ui.add_space(8.0);
        note(ui, "Después pide, por ejemplo: \"Baja la transcripción de este video y resúmela\".");
        ui.hyperlink_to("Guía completa", format!("{REPOSITORY}/blob/main/docs/MCP.md"));
        changed
    }

    fn about(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new(format!("Descárgalo {}", env!("CARGO_PKG_VERSION"))).strong());
        note(ui, "Hecho por Diego Sánchez (Diesan). Software libre con licencia GPL-3.0.");
        note(ui, "Descarga solo contenido propio o con permiso. No descarga contenido protegido con DRM.");
        ui.hyperlink_to("Código fuente", REPOSITORY);
        ui.hyperlink_to("diesan.pages.dev", "https://diesan.pages.dev");
        if ui.button("Ver la guía de inicio").clicked() {
            self.help = true;
        }
    }
}

fn downloads(ui: &mut egui::Ui, c: &mut crate::manager::Config) -> bool {
    let mut changed = false;
    egui::Grid::new("ajustes").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
        ui.label("Conexiones por archivo");
        changed |= ui.add(egui::DragValue::new(&mut c.connections).range(1..=16)).changed();
        ui.end_row();
        ui.label("Límite por descarga").on_hover_text("0 = sin límite. Se aplica a las que empiecen o se reanuden");
        changed |= ui.add(egui::DragValue::new(&mut c.speed_limit).range(0..=1_000_000).speed(50).suffix(" KB/s")).changed();
        ui.end_row();
        ui.label("Proxy");
        changed |= ui.add(egui::TextEdit::singleline(&mut c.proxy).hint_text("sin proxy").desired_width(260.0)).on_hover_text("http://host:8080 o socks5://host:1080").changed();
        ui.end_row();
    });
    changed |= theme::checkbox(ui, true, &mut c.by_type, "Separar en carpetas por tipo").changed();
    changed |= theme::checkbox(ui, true, &mut c.remember_session, "Recordar cifrada la sesión de lo que falta terminar").changed();
    note(ui, "Permite continuar descargas que piden iniciar sesión después de reiniciar.");
    changed
}
