//! Vista completa: barra de iconos, menú lateral por tipo y tabla de descargas.
use crate::i18n::{t, tf};
use super::*;

const CATEGORIES: [&str; 11] = ["Todas las descargas", "Videos", "Música", "Documentos", "Imágenes", "Comprimidos", "Programas", "Torrents", "Sin terminar", "Terminadas", "Con error"];
const SORTS: [&str; 3] = ["Más recientes", "Nombre", "Tamaño"];

/// Categoría (1 a 7) según lo que se pidió y el nombre del archivo.
fn type_of(kind: &str, name: &str) -> usize {
    match kind {
        "video" => return 1,
        "audio" => return 2,
        "transcript" | "text" => return 3,
        "gallery" => return 4,
        "torrent" => return 7,
        _ => {}
    }
    let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
    match ext.as_str() {
        "mp4" | "mkv" | "webm" | "mov" | "avi" | "m4v" => 1,
        "mp3" | "m4a" | "opus" | "ogg" | "wav" | "flac" | "aac" => 2,
        "jpg" | "jpeg" | "png" | "webp" | "gif" | "avif" | "bmp" | "svg" => 4,
        "zip" | "rar" | "7z" | "gz" | "tar" | "xz" | "iso" => 5,
        "exe" | "msi" | "apk" | "dmg" | "deb" | "appimage" => 6,
        _ => 3,
    }
}

pub(super) fn in_category(category: usize, kind: &str, name: &str, state: u8) -> bool {
    match category {
        0 => true,
        8 => matches!(state, QUEUED | RUNNING | PAUSED),
        9 => state == DONE,
        10 => state == FAILED,
        n => type_of(kind, name) == n,
    }
}

/// La lista llega con lo más reciente primero.
pub(super) fn order(sort: usize, jobs: &mut [&Arc<Job>]) {
    match sort {
        1 => jobs.sort_by_cached_key(|j| j.info.lock().unwrap().name.to_lowercase()),
        2 => jobs.sort_by_key(|j| std::cmp::Reverse(j.total.load(Ordering::Relaxed).max(j.done.load(Ordering::Relaxed)))),
        _ => {}
    }
}

/// Iconos dibujados con líneas en una rejilla de 24, sin fuentes ni imágenes.
type Icon = &'static [&'static [(f32, f32)]];
const ADD: Icon = &[&[(12.0, 4.0), (12.0, 20.0)], &[(4.0, 12.0), (20.0, 12.0)]];
const PLAY: Icon = &[&[(7.0, 5.0), (19.0, 12.0), (7.0, 19.0), (7.0, 5.0)]];
const PAUSE: Icon = &[&[(8.0, 5.0), (8.0, 19.0)], &[(16.0, 5.0), (16.0, 19.0)]];
const TRASH: Icon = &[&[(5.0, 7.0), (19.0, 7.0)], &[(9.0, 7.0), (9.0, 4.0), (15.0, 4.0), (15.0, 7.0)], &[(7.0, 7.0), (8.0, 20.0), (16.0, 20.0), (17.0, 7.0)]];
const EDIT: Icon = &[&[(5.0, 19.0), (9.0, 18.0), (19.0, 8.0), (16.0, 5.0), (6.0, 15.0), (5.0, 19.0)]];
const MAGNET: Icon = &[&[(6.0, 4.0), (6.0, 13.0), (9.0, 18.0), (15.0, 18.0), (18.0, 13.0), (18.0, 4.0)], &[(6.0, 8.0), (10.0, 8.0)], &[(14.0, 8.0), (18.0, 8.0)]];
const EYE: Icon = &[&[(3.0, 12.0), (8.0, 7.0), (16.0, 7.0), (21.0, 12.0), (16.0, 17.0), (8.0, 17.0), (3.0, 12.0)], &[(12.0, 10.0), (14.0, 12.0), (12.0, 14.0), (10.0, 12.0), (12.0, 10.0)]];
const LOCK: Icon = &[&[(6.0, 11.0), (18.0, 11.0), (18.0, 20.0), (6.0, 20.0), (6.0, 11.0)], &[(9.0, 11.0), (9.0, 6.0), (12.0, 4.0), (15.0, 6.0), (15.0, 11.0)]];
const FOLDER: Icon = &[&[(3.0, 6.0), (9.0, 6.0), (11.0, 8.0), (21.0, 8.0), (21.0, 19.0), (3.0, 19.0), (3.0, 6.0)]];
const GEAR: Icon = &[&[(4.0, 7.0), (20.0, 7.0)], &[(4.0, 12.0), (20.0, 12.0)], &[(4.0, 17.0), (20.0, 17.0)], &[(15.0, 5.0), (15.0, 9.0)], &[(8.0, 10.0), (8.0, 14.0)], &[(13.0, 15.0), (13.0, 19.0)]];

const PHONE: Icon = &[&[(7.0, 3.0), (17.0, 3.0), (17.0, 21.0), (7.0, 21.0), (7.0, 3.0)], &[(11.0, 18.0), (13.0, 18.0)]];
const AGENT: Icon = &[&[(5.0, 8.0), (19.0, 8.0), (19.0, 19.0), (5.0, 19.0), (5.0, 8.0)], &[(12.0, 8.0), (12.0, 4.0)], &[(9.0, 12.0), (9.0, 14.0)], &[(15.0, 12.0), (15.0, 14.0)]];
const CLOCK: Icon = &[&[(12.0, 3.0), (18.0, 6.0), (21.0, 12.0), (18.0, 18.0), (12.0, 21.0), (6.0, 18.0), (3.0, 12.0), (6.0, 6.0), (12.0, 3.0)], &[(12.0, 7.0), (12.0, 12.0), (16.0, 14.0)]];

/// Espacio libre y total del disco donde se guarda. Solo se consulta en Windows.
#[cfg(windows)]
fn disk(folder: &std::path::Path) -> Option<(u64, u64)> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let path = folder.ancestors().find(|p| p.is_dir())?;
    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    let (mut free, mut total) = (0u64, 0u64);
    let ok = unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, &mut total, std::ptr::null_mut()) };
    (ok != 0 && total > 0).then_some((free, total))
}

#[cfg(not(windows))]
fn disk(_: &std::path::Path) -> Option<(u64, u64)> {
    None
}

fn tool(ui: &mut egui::Ui, icon: Icon, label: &str, color: Color32) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(68.0, 52.0), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    let p = palette(ui.ctx());
    if response.hovered() || response.has_focus() {
        ui.painter().rect_filled(rect, Rounding::same(10.0), p.field);
    }
    let origin = rect.center_top() + vec2(-12.0, 5.0);
    for line in icon {
        let points = line.iter().map(|(x, y)| origin + vec2(*x, *y)).collect();
        ui.painter().add(egui::Shape::line(points, Stroke::new(1.8_f32, color)));
    }
    ui.painter().text(rect.center_bottom() - vec2(0.0, 11.0), egui::Align2::CENTER_CENTER, label, egui::FontId::proportional(12.0), p.text);
    response.clicked()
}

impl App {
    pub(super) fn toolbar(&mut self, ui: &mut egui::Ui) {
        let p = palette(ui.ctx());
        let jobs: Vec<_> = self.manager.jobs.lock().unwrap().iter().filter(|j| j.private.load(Ordering::SeqCst) == self.private_view).cloned().collect();
        self.menus(ui);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if tool(ui, ADD, t("Agregar"), p.link) {
                self.batch = Some(String::new());
            }
            if tool(ui, PLAY, t("Reanudar"), p.ok) {
                self.resume_all(&jobs);
            }
            if tool(ui, PAUSE, t("Pausar"), p.warn) {
                self.pause_all(&jobs);
            }
            if tool(ui, TRASH, t("Limpiar"), p.muted) {
                self.manager.clear_finished(self.private_view);
                self.textures.clear();
            }
            if tool(ui, CLOCK, t("Cola"), p.link) {
                self.open_settings(1);
            }
            if tool(ui, EDIT, t("Editar"), p.link) {
                self.edit_file();
            }
            if tool(ui, MAGNET, t("Torrent"), p.link) {
                self.pick_torrent();
            }
            if tool(ui, EYE, t("Vigilar"), p.link) {
                self.open_watches("");
            }
            if tool(ui, LOCK, t("Privadas"), p.link) {
                self.open_private();
            }
            if tool(ui, PHONE, t("Teléfono"), p.link) {
                self.open_settings(3);
            }
            if tool(ui, AGENT, t("Agentes IA"), p.link) {
                self.open_settings(2);
            }
            if tool(ui, FOLDER, t("Carpeta"), p.warn) {
                self.open_folder();
            }
            if tool(ui, GEAR, t("Ajustes"), p.muted) {
                self.open_settings(0);
            }
        });
    }

    fn menus(&mut self, ui: &mut egui::Ui) {
        let jobs: Vec<_> = self.manager.jobs.lock().unwrap().iter().filter(|j| j.private.load(Ordering::SeqCst) == self.private_view).cloned().collect();
        let item = |ui: &mut egui::Ui, text: &str| {
            let hit = ui.button(t(text)).clicked();
            if hit {
                ui.close_menu();
            }
            hit
        };
        egui::menu::bar(ui, |ui| {
            ui.menu_button(t("Tareas"), |ui| {
                if item(ui, "Agregar varios enlaces") {
                    self.batch = Some(String::new());
                }
                if item(ui, "Vigilar páginas") {
                    self.open_watches("");
                }
            });
            ui.menu_button(t("Archivo"), |ui| {
                if item(ui, "Abrir la carpeta") {
                    self.open_folder();
                }
                if item(ui, "Editar un archivo") {
                    self.edit_file();
                }
                if item(ui, "Abrir un .torrent") {
                    self.pick_torrent();
                }
            });
            ui.menu_button(t("Descargas"), |ui| {
                if item(ui, "Reanudar todas") {
                    self.resume_all(&jobs);
                }
                if item(ui, "Pausar todas") {
                    self.pause_all(&jobs);
                }
                if item(ui, "Descargas privadas") {
                    self.open_private();
                }
            });
            ui.menu_button(t("Ver"), |ui| {
                if item(ui, "Vista simple") {
                    self.set_view("simple");
                }
                for (i, name) in SORTS.iter().enumerate() {
                    if ui.radio_value(&mut self.sort, i, t(name)).clicked() {
                        ui.close_menu();
                    }
                }
            });
            ui.menu_button(t("Ayuda"), |ui| {
                if item(ui, "Cómo usar Descárgalo") {
                    self.help = true;
                }
                if item(ui, "Acerca de") {
                    self.open_settings(4);
                }
            });
        });
    }

    pub(super) fn set_view(&mut self, view: &str) {
        self.manager.config.lock().unwrap().view = view.into();
        self.category = 0;
        self.manager.save_config();
    }

    fn open_settings(&mut self, section: usize) {
        self.section = section;
        self.settings = true;
    }

    fn open_folder(&self) {
        let folder = self.manager.config.lock().unwrap().folder.clone();
        let _ = std::fs::create_dir_all(&folder);
        open_path(&folder, false);
    }

    fn edit_file(&mut self) {
        if let Some(path) = extra::pick_file() {
            self.open_tools(path);
        }
    }

    fn pick_torrent(&mut self) {
        if let Some(path) = extra::pick_file() {
            self.open_torrent(path.display().to_string());
        }
    }

    fn resume_all(&self, jobs: &[Arc<Job>]) {
        for j in jobs.iter().filter(|j| matches!(j.state(), PAUSED | FAILED)) {
            self.manager.resume(j);
        }
    }

    fn pause_all(&self, jobs: &[Arc<Job>]) {
        // Primero la cola, para que no entre otra al liberar un hueco.
        for wanted in [QUEUED, RUNNING] {
            for j in jobs.iter().filter(|j| j.state() == wanted) {
                self.manager.stop(j, PAUSED);
            }
        }
    }

    /// Un archivo soltado sobre la ventana: el torrent se descarga, el resto se puede editar.
    pub(super) fn dropped(&mut self, ctx: &egui::Context) {
        let Some(path) = ctx.input(|i| i.raw.dropped_files.first().and_then(|f| f.path.clone())) else { return };
        if !path.is_file() {
            return;
        }
        if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("torrent")) {
            self.open_torrent(path.display().to_string());
        } else {
            self.open_tools(path);
        }
    }

    pub(super) fn drop_hint(&self, ui: &mut egui::Ui) {
        let p = palette(ui.ctx());
        let hovering = ui.ctx().input(|i| !i.raw.hovered_files.is_empty());
        let stroke = if hovering { p.link } else { p.border };
        egui::Frame::none().rounding(10.0).stroke(Stroke::new(1.0_f32, stroke)).inner_margin(10.0).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.vertical_centered(|ui| {
                ui.label(RichText::new(t("Arrastra aquí un archivo para editarlo o un .torrent para descargarlo")).small().color(p.muted));
            });
        });
    }

    pub(super) fn sidebar(&mut self, ui: &mut egui::Ui) {
        let p = palette(ui.ctx());
        let jobs: Vec<_> = self.manager.jobs.lock().unwrap().iter().filter(|j| j.private.load(Ordering::SeqCst) == self.private_view).cloned().collect();
        ui.spacing_mut().item_spacing.y = 2.0;
        egui::ScrollArea::vertical().show(ui, |ui| ui.with_layout(egui::Layout::top_down_justified(egui::Align::LEFT), |ui| {
            for (i, name) in CATEGORIES.iter().enumerate() {
                if i == 8 {
                    ui.separator();
                }
                let count = jobs.iter().filter(|j| in_category(i, &j.req.kind, &j.info.lock().unwrap().name, j.state())).count();
                let on = self.category == i;
                let color = if on { Color32::WHITE } else { p.text };
                let fill = if on { theme::LIGHT.accent } else { Color32::TRANSPARENT };
                let button = egui::Button::new(RichText::new(format!("{}  {count}", t(name))).color(color)).fill(fill).min_size(vec2(ui.available_width(), 30.0));
                if ui.add(button).clicked() {
                    self.category = i;
                }
            }
            let folder = self.manager.config.lock().unwrap().folder.clone();
            if let Some((free, total)) = disk(&folder) {
                ui.add_space(10.0);
                ui.label(RichText::new(tf("{} libres de {}", &[&human(free as f64), &human(total as f64)])).small().color(p.muted));
                ui.add(egui::ProgressBar::new(1.0 - free as f32 / total as f32).desired_height(5.0).fill(theme::LIGHT.accent));
            }
        }));
    }

    pub(super) fn table(&mut self, ui: &mut egui::Ui, jobs: &[&Arc<Job>], remove: &mut Option<u64>) {
        ui.horizontal(|ui| {
            egui::ComboBox::from_id_salt("sort").selected_text(t(SORTS[self.sort])).show_ui(ui, |ui| {
                for (i, name) in SORTS.iter().enumerate() {
                    ui.selectable_value(&mut self.sort, i, t(name));
                }
            });
            let limit = self.manager.config.lock().unwrap().speed_limit;
            let parallel = self.manager.config.lock().unwrap().parallel;
            let speed = if limit == 0 { t("Sin límite de velocidad").to_string() } else { tf("Límite {}/s", &[&human(limit as f64 * 1024.0)]) };
            ui.label(RichText::new(format!("{speed} · {}", tf("{} a la vez", &[&parallel]))).small().color(palette(ui.ctx()).muted));
        });
        // Velocidad y tiempo restante solo ocupan sitio mientras algo se descarga.
        let active = jobs.iter().any(|j| j.state() == RUNNING);
        if jobs.is_empty() {
            ui.label(RichText::new(t("Nada coincide con este filtro")).color(palette(ui.ctx()).muted));
        }
        for job in jobs {
            let p = palette(ui.ctx());
            let state = job.state();
            let done = job.done.load(Ordering::Relaxed);
            let total = job.total.load(Ordering::Relaxed);
            let (name, path, speed, message) = {
                let i = job.info.lock().unwrap();
                (i.name.clone(), i.path.clone(), i.speed, i.message.clone())
            };
            let (label, color) = [
                (t("En cola"), p.muted), (t("Descargando"), p.link), (t("Pausado"), p.warn),
                (t("Completado"), p.ok), (t("Error"), p.danger), (t("Cancelado"), p.muted),
            ][state as usize];
            egui::Frame::none().fill(p.card).rounding(8.0).stroke(Stroke::new(1.0_f32, p.border)).inner_margin(egui::Margin::symmetric(10.0, 6.0)).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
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
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.menu_button(t("Más"), |ui| {
                            ui.set_min_width(150.0);
                            self.actions(ui, job, remove);
                            if ui.input(|i| i.pointer.any_click()) {
                                ui.close_menu();
                            }
                        });
                        match (state, path.as_ref()) {
                            (DONE, Some(f)) if is_media(f) => {
                                if action(ui, t("Abrir")) {
                                    open_path(f, false);
                                }
                            }
                            (DONE, Some(f)) => {
                                if action(ui, t("Carpeta")) {
                                    open_path(f, true);
                                }
                            }
                            (DONE, None) => {
                                if action(ui, t("Quitar")) {
                                    *remove = Some(job.id);
                                }
                            }
                            (RUNNING | QUEUED, _) => {
                                if action(ui, t("Pausar")) {
                                    self.manager.stop(job, PAUSED);
                                }
                            }
                            _ => {
                                if action(ui, t("Reanudar")) {
                                    self.manager.resume(job);
                                }
                            }
                        }
                        let mut status = label.to_string();
                        if state != DONE && total > 0 {
                            status = format!("{status} {:.0}%", done as f64 / total as f64 * 100.0);
                        }
                        let rate = if state == RUNNING && speed > 0.0 { format!("{}/s", human(speed)) } else { String::new() };
                        let left = if state == RUNNING && speed > 0.0 && total > done { duration((total - done) as f64 / speed) } else { String::new() };
                        let size = if total.max(done) > 0 { human(total.max(done) as f64) } else { String::new() };
                        // De derecha a izquierda: velocidad, restante, estado, tamaño y tipo.
                        if active {
                            cell(ui, 78.0, &rate, p.text);
                            cell(ui, 56.0, &left, p.text);
                        }
                        cell(ui, 104.0, &status, color).on_hover_text(if message.is_empty() { &status } else { &message });
                        cell(ui, 64.0, &size, p.text);
                        cell(ui, 82.0, t(CATEGORIES[type_of(&job.req.kind, &name)]), p.muted);
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            ui.add(egui::Label::new(&name).truncate()).on_hover_text(&name);
                        });
                    });
                });
                self.relink_field(ui, job);
                if state != DONE && total > 0 {
                    ui.add(egui::ProgressBar::new((done as f32 / total as f32).min(1.0)).desired_height(3.0).fill(color));
                }
            });
        }
    }
}

fn action(ui: &mut egui::Ui, text: &str) -> bool {
    ui.add(egui::Button::new(text).min_size(vec2(86.0, 0.0))).clicked()
}

fn cell(ui: &mut egui::Ui, width: f32, text: &str, color: Color32) -> egui::Response {
    ui.allocate_ui_with_layout(vec2(width, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_width(width);
        ui.add(egui::Label::new(RichText::new(text).small().color(color)).truncate());
    })
    .response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cada_descarga_cae_en_su_categoria() {
        assert_eq!(type_of("video", "x"), 1);
        assert_eq!(type_of("direct", "Foto.JPG"), 4);
        assert_eq!(type_of("direct", "copia.7z"), 5);
        assert_eq!(type_of("direct", "instalar.exe"), 6);
        assert_eq!(type_of("direct", "sin-extension"), 3);
        assert!(in_category(8, "video", "a", PAUSED) && !in_category(8, "video", "a", DONE));
        assert!(in_category(2, "convert", "a.mp3", DONE) && in_category(0, "direct", "a", FAILED));
    }
}
