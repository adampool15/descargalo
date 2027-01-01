//! Ajustes, agrupados por tema en pestañas.
use crate::i18n::{t, tf};
use super::*;

const SECTIONS: [&str; 5] = ["General", "Descargas", "Agentes de IA", "Teléfono", "Acerca de"];
pub(super) const REPOSITORY: &str = "https://github.com/adampool15/descargalo";

/// Orden para registrar el servidor MCP en Claude Code.
fn codex_command() -> String {
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "descargalo".into());
    format!("codex mcp add descargalo -- \"{exe}\" mcp")
}

fn claude_code_command() -> String {
    let exe = std::env::current_exe().map(|p| p.display().to_string()).unwrap_or_else(|_| "descargalo".into());
    format!("claude mcp add --scope user descargalo -- \"{exe}\" mcp")
}

pub(super) fn note(ui: &mut egui::Ui, text: &str) {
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
        egui::Window::new(t("Ajustes")).collapsible(false).resizable(false).anchor(egui::Align2::CENTER_CENTER, vec2(0.0, 0.0)).open(&mut open).show(ctx, |ui| {
            ui.set_width(520.0);
            ui.horizontal(|ui| {
                for (i, name) in SECTIONS.iter().enumerate() {
                    ui.selectable_value(&mut self.section, i, t(name));
                }
            });
            ui.separator();
            let room = (ui.ctx().screen_rect().height() - 170.0).max(200.0);
            egui::ScrollArea::vertical().max_height(room).auto_shrink([false, true]).show(ui, |ui| match self.section {
                0 => changed |= self.general(ui, &mut c),
                1 => {
                    changed |= downloads(ui, &mut c);
                    self.optional_tools(ui);
                }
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

    /// Extras que no vienen en el instalador para que siga pesando poco.
    fn optional_tools(&mut self, ui: &mut egui::Ui) {
        ui.add_space(8.0);
        ui.separator();
        ui.label(RichText::new(t("Extras opcionales")).strong());
        note(ui, t("No vienen en el instalador: se descargan solo si los pides."));
        let (busy, message) = {
            let i = self.manager.installer.lock().unwrap();
            (i.running, i.message.clone())
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(t("Transcribir sin subtítulos (Whisper):"));
            match crate::whisper::installed() {
                _ if !crate::whisper::supported() => {
                    ui.label(t("necesita FFmpeg 8 o posterior"));
                }
                installed => {
                    for model in &crate::whisper::MODELS {
                        if installed.is_some_and(|m| m.file == model.file) {
                            ui.label(tf("modelo de {} MB instalado", &[&model.megabytes]));
                        } else if !crate::whisper::folder().join(model.file).is_file() {
                            let hint = if model.megabytes > 200 { t("Entiende mejor el español; tarda más") } else { t("Más rápido; se equivoca más") };
                            if ui.add_enabled(!busy, egui::Button::new(tf("Descargar modelo de {} MB", &[&model.megabytes]))).on_hover_text(hint).clicked() {
                                crate::whisper::install(self.manager.clone(), model);
                            }
                        }
                    }
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label(t("Galerías de imágenes (gallery-dl):"));
            if crate::ytdlp::find_tool("gallery-dl").is_some() {
                ui.label(t("instalado"));
            } else if cfg!(target_os = "linux") {
                ui.label(t("instálalo con el gestor de paquetes"));
            } else if ui.add_enabled(!busy, egui::Button::new(t("Instalar"))).clicked() {
                crate::components::install_these(self.manager.clone(), vec!["gallery-dl"]);
            }
        });
        if !message.is_empty() {
            note(ui, &message);
        }
        if busy {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(400));
        }
    }

    fn general(&mut self, ui: &mut egui::Ui, c: &mut crate::manager::Config) -> bool {
        let mut changed = false;
        ui.horizontal(|ui| {
            ui.label(t("Apariencia"));
            for (value, name) in [("system", t("Como el sistema")), ("light", t("Claro")), ("dark", t("Oscuro"))] {
                changed |= ui.selectable_value(&mut c.theme, value.to_string(), name).changed();
            }
        });
        ui.horizontal(|ui| {
            ui.label(t("Recorte"));
            for (value, name) in [("both", t("Barra y números")), ("bar", t("Solo barra")), ("numbers", t("Solo números"))] {
                changed |= ui.selectable_value(&mut c.trim_style, value.to_string(), name).changed();
            }
        });
        ui.horizontal(|ui| {
            ui.label(t("Idioma"));
            for (value, name) in [("", t("Automático")), ("es", "Español"), ("en", "English")] {
                if ui.selectable_value(&mut c.language, value.to_string(), name).changed() {
                    crate::i18n::set(value);
                    changed = true;
                }
            }
        });
        if cfg!(any(windows, target_os = "macos")) {
            let text = if cfg!(windows) { t("Al cerrar, seguir en la bandeja") } else { t("Al cerrar, minimizar (icono en la barra de menús)") };
            changed |= theme::checkbox(ui, self.tray.is_some(), &mut c.tray_close, text).changed();
        }
        changed |= theme::checkbox(ui, true, &mut c.auto_resume, t("Al abrir, seguir lo que se quedó a medias")).changed();
        changed |= self.private_settings(ui, c);
        ui.separator();
        changed |= theme::checkbox(ui, true, &mut c.torrent_seed, t("Compartir los torrents con otros (vale al reiniciar)")).changed();
        changed |= theme::checkbox(ui, true, &mut c.clipboard, t("Ofrecer descargar los enlaces que copie")).changed();
        changed |= theme::checkbox(ui, true, &mut c.auto_update, t("Actualizar yt-dlp automáticamente")).changed();
        ui.horizontal(|ui| {
            let (running, message) = {
                let u = self.manager.updater.lock().unwrap();
                (u.running, u.message.clone())
            };
            if ui.add_enabled(!running, egui::Button::new(t("Actualizar ahora"))).clicked() {
                crate::update::start(self.manager.clone());
            }
            note(ui, &message);
        });
        changed
    }

    fn agents(&mut self, ui: &mut egui::Ui, c: &mut crate::manager::Config) -> bool {
        let changed = theme::checkbox(ui, true, &mut c.agents, t("Permitir agentes de IA (MCP)")).changed();
        note(ui, t("Funciona con cualquier agente que admita MCP: Claude, Codex, OpenCode, Cursor, Gemini CLI y otros. Descárgalo no pide claves de API."));
        note(ui, t("Solo pueden pedir descargas de Internet, ver las suyas, leer sus transcripciones y cancelarlas. No borran ni abren tus archivos."));
        if !c.agents {
            return changed;
        }
        ui.add_space(8.0);
        ui.label(RichText::new(t("Claude, Cursor, Gemini CLI y otros")).strong());
        note(ui, t("Pega esto en el archivo de servidores MCP del programa (mcpServers) y reinícialo."));
        if ui.button(t("Copiar configuración")).clicked() {
            ui.ctx().copy_text(mcp_config());
        }
        for (name, command) in [("Claude Code", claude_code_command()), ("Codex", codex_command())] {
            ui.add_space(8.0);
            ui.label(RichText::new(name).strong());
            note(ui, t("Ejecuta una vez en la terminal:"));
            if ui.button(format!("{} ({name})", t("Copiar orden"))).clicked() {
                ui.ctx().copy_text(command);
            }
        }
        ui.add_space(8.0);
        ui.label(RichText::new("OpenCode").strong());
        note(ui, t("El formato cambia según la versión: está en la guía."));
        ui.add_space(8.0);
        note(ui, t("Después pide, por ejemplo: \"Baja la transcripción de este video y resúmela\"."));
        ui.hyperlink_to(t("Guía completa"), format!("{REPOSITORY}/blob/main/docs/MCP.md"));
        changed
    }

    fn about(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new(format!("Descárgalo {}", env!("CARGO_PKG_VERSION"))).strong());
        note(ui, t("Hecho por Diego Sánchez (Diesan). Software libre con licencia GPL-3.0."));
        note(ui, t("Descarga solo contenido propio o con permiso. No descarga contenido protegido con DRM."));
        ui.hyperlink_to(t("Código fuente"), REPOSITORY);
        ui.hyperlink_to("diesan.pages.dev", "https://diesan.pages.dev");
        if ui.button(t("Ver la guía de inicio")).clicked() {
            self.help = true;
        }
    }
}

fn downloads(ui: &mut egui::Ui, c: &mut crate::manager::Config) -> bool {
    let mut changed = false;
    egui::Grid::new("ajustes").num_columns(2).spacing([16.0, 10.0]).show(ui, |ui| {
        ui.label(t("Conexiones por archivo"));
        ui.horizontal(|ui| {
            changed |= theme::checkbox(ui, true, &mut c.auto_connections, t("Automáticas")).changed();
            changed |= ui.add_enabled(!c.auto_connections, egui::DragValue::new(&mut c.connections).range(1..=16)).changed();
        });
        ui.end_row();
        ui.label(t("Límite por descarga")).on_hover_text("0 = sin límite. Se aplica a las que empiecen o se reanuden");
        changed |= ui.add(egui::DragValue::new(&mut c.speed_limit).range(0..=1_000_000).speed(50).suffix(" KB/s")).changed();
        ui.end_row();
        ui.label("Proxy");
        changed |= ui.add(egui::TextEdit::singleline(&mut c.proxy).hint_text(t("sin proxy")).desired_width(260.0)).on_hover_text("http://host:8080 o socks5://host:1080").changed();
        ui.end_row();
    });
    changed |= theme::checkbox(ui, true, &mut c.by_type, t("Separar en carpetas por tipo")).changed();
    changed |= theme::checkbox(ui, true, &mut c.remember_session, t("Recordar cifrada la sesión de lo que falta terminar")).changed();
    note(ui, t("Permite continuar descargas que piden iniciar sesión después de reiniciar."));
    changed
}
