//! Panel de opciones: analizar el enlace, recortar con la barra, idiomas y extras.
use crate::i18n::{t, tf};
use super::*;
use crate::util::parse_time;
use serde_json::Value;

type Slot = Arc<Mutex<Option<Result<Value, String>>>>;

pub(super) struct Analysis {
    url: String,
    result: Slot,
    info: Option<Result<Value, String>>,
}

pub(super) struct Options {
    pub open: bool,
    pub subs: bool,
    pub languages: String,
    pub embed_subs: bool,
    pub sponsorblock: bool,
    pub thumbnail: bool,
    pub audio_lang: String,
    pub start: String,
    pub end: String,
    /// Fragmentos adicionales ya apartados: cada uno se baja como archivo propio.
    pub fragments: Vec<(String, String)>,
    pub analysis: Option<Analysis>,
}

impl Default for Options {
    fn default() -> Self {
        Options { open: false, subs: false, languages: "es,en".into(), embed_subs: false, sponsorblock: false, thumbnail: false, audio_lang: String::new(), start: String::new(), end: String::new(), fragments: Vec::new(), analysis: None }
    }
}

impl Options {
    pub fn apply(&self, req: &mut Request) {
        if req.kind == "direct" || req.kind == "gallery" {
            return;
        }
        if self.subs || req.kind == "transcript" {
            req.subs = self.languages.clone();
        }
        req.embed_subs = self.subs && self.embed_subs && req.kind == "video";
        if req.kind != "transcript" {
            req.sponsorblock = self.sponsorblock;
            req.save_thumbnail = self.thumbnail;
            req.audio_lang = self.audio_lang.clone();
            req.start = self.start.clone();
            req.end = self.end.clone();
        }
    }

    /// Los recortes pedidos: los apartados más el que está escrito.
    pub fn cuts(&self) -> Vec<(String, String)> {
        let mut out = self.fragments.clone();
        let current = (self.start.clone(), self.end.clone());
        if out.is_empty() || !(current.0.is_empty() && current.1.is_empty()) {
            out.push(current);
        }
        out.dedup();
        out
    }

    /// El recorte y el idioma pertenecen a un enlace concreto: si cambia, se olvidan.
    pub fn follow(&mut self, url: &str) {
        if self.analysis.as_ref().is_some_and(|a| a.url != url) {
            self.analysis = None;
            self.forget_video();
        }
    }

    pub fn forget_video(&mut self) {
        self.audio_lang.clear();
        self.start.clear();
        self.end.clear();
        self.fragments.clear();
    }
}

/// Barra con dos manijas. Devuelve true si se movió alguna.
fn range_slider(ui: &mut egui::Ui, from: &mut f64, to: &mut f64, max: f64) -> bool {
    let p = palette(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), egui::Sense::hover());
    let track = rect.shrink2(vec2(10.0, 0.0));
    let x = |v: f64| track.left() + (v / max).clamp(0.0, 1.0) as f32 * track.width();
    let line = |a: f32, b: f32| egui::Rect::from_min_max(egui::pos2(a, rect.center().y - 3.0), egui::pos2(b, rect.center().y + 3.0));
    ui.painter().rect_filled(line(track.left(), track.right()), 3.0, p.field);
    ui.painter().rect_filled(line(x(*from), x(*to)), 3.0, p.accent);
    let mut changed = false;
    for (i, label) in [t("Inicio del recorte"), t("Final del recorte")].into_iter().enumerate() {
        let value = if i == 0 { *from } else { *to };
        let center = egui::pos2(x(value), rect.center().y);
        let response = ui.interact(egui::Rect::from_center_size(center, vec2(22.0, 26.0)), ui.id().with(("cut", i)), egui::Sense::click_and_drag());
        response.widget_info(|| egui::WidgetInfo::slider(true, value, label));
        let mut next = value;
        if let Some(pos) = response.interact_pointer_pos().filter(|_| response.dragged()) {
            next = ((pos.x - track.left()) / track.width()).clamp(0.0, 1.0) as f64 * max;
        }
        if response.clicked() {
            response.request_focus();
        }
        if response.has_focus() {
            let step: f64 = ui.input(|i| f64::from(i.key_pressed(egui::Key::ArrowRight) as i8 - i.key_pressed(egui::Key::ArrowLeft) as i8));
            next += step;
        }
        let next = if i == 0 { next.clamp(0.0, (*to - 1.0).max(0.0)) } else { next.clamp((*from + 1.0).min(max), max) }.round();
        if next != value {
            if i == 0 {
                *from = next;
            } else {
                *to = next;
            }
            changed = true;
        }
        let ring: f32 = if response.has_focus() || response.hovered() { 3.0 } else { 2.0 };
        ui.painter().circle(center, 9.0, egui::Color32::WHITE, Stroke::new(ring, p.accent));
    }
    changed
}

fn language_name(code: &str) -> String {
    let base = code.split('-').next().unwrap_or(code);
    let name = match base {
        "es" => t("Español"),
        "en" => t("Inglés"),
        "pt" => t("Portugués"),
        "fr" => t("Francés"),
        "de" => t("Alemán"),
        "it" => t("Italiano"),
        "ja" => t("Japonés"),
        "ko" => t("Coreano"),
        "zh" => t("Chino"),
        "ru" => t("Ruso"),
        _ => return code.to_string(),
    };
    if base == code {
        name.into()
    } else {
        format!("{name} ({code})")
    }
}

fn texts(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(str::to_string)).collect()
}

impl App {
    fn analyze(&mut self, ctx: &egui::Context) {
        let url = self.url.split_whitespace().next().unwrap_or("").to_string();
        self.opts.forget_video();
        let result: Slot = Default::default();
        let (slot, ctx, req) = (result.clone(), ctx.clone(), Request { url: url.clone(), ..Default::default() });
        std::thread::spawn(move || {
            *slot.lock().unwrap() = Some(crate::ytdlp::probe(&req));
            ctx.request_repaint();
        });
        self.opts.analysis = Some(Analysis { url, result, info: None });
    }

    pub(super) fn options(&mut self, ui: &mut egui::Ui) {
        let first = self.url.split_whitespace().next().unwrap_or("").to_string();
        self.opts.follow(&first);
        let p = palette(ui.ctx());
        ui.horizontal(|ui| {
            let title = if self.opts.open { t("Opciones ⏶") } else { t("Opciones ⏷") };
            if ui.button(title).on_hover_text(t("Calidad, recorte, subtítulos, idioma y más")).clicked() {
                self.opts.open = !self.opts.open;
            }
            let summary = self.summary();
            if !summary.is_empty() {
                ui.label(RichText::new(summary).small().color(p.muted));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add_enabled(!first.is_empty(), egui::Button::new(t("Ver lista de reproducción"))).clicked() {
                    self.open_playlist(ui.ctx());
                }
                if extra::is_zip(&first) && ui.button(t("Ver contenido del ZIP")).clicked() {
                    self.open_zip(ui.ctx(), Request { url: first.clone(), ..Default::default() });
                }
            });
        });
        if self.opts.open {
            egui::Frame::none().fill(p.card).rounding(12.0).stroke(Stroke::new(1.0_f32, p.border)).inner_margin(12.0).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let room = (ui.ctx().screen_rect().height() * 0.42).max(160.0);
                egui::ScrollArea::vertical().max_height(room).min_scrolled_height(room).auto_shrink([false, true]).show(ui, |ui| self.options_body(ui, &first));
            });
        }
        if !self.notice.is_empty() {
            ui.colored_label(p.danger, &self.notice);
        }
    }

    /// Lo que está activado, visible aunque el panel esté cerrado.
    fn summary(&self) -> String {
        let o = &self.opts;
        let mut on = Vec::new();
        let cuts = o.cuts().into_iter().filter(|(a, b)| !a.is_empty() || !b.is_empty()).count();
        match cuts {
            0 => {}
            1 => on.push("recorte".to_string()),
            n => on.push(format!("{n} fragmentos")),
        }
        if o.subs {
            on.push(tf("subtítulos {}", &[&o.languages]));
        }
        if !o.audio_lang.is_empty() {
            on.push(format!("audio {}", o.audio_lang));
        }
        if o.sponsorblock {
            on.push(t("sin patrocinios").into());
        }
        if o.thumbnail {
            on.push("miniatura".into());
        }
        on.join("  ·  ")
    }

    fn options_body(&mut self, ui: &mut egui::Ui, first: &str) {
        let p = palette(ui.ctx());
        if let Some(a) = self.opts.analysis.as_mut() {
            if let Some(result) = a.result.lock().unwrap().take() {
                a.info = Some(result);
            }
        }
        let mut analyze = false;
        let mut duration_secs = None;
        let (mut audio, mut subtitles) = (Vec::new(), Vec::new());
        ui.horizontal(|ui| {
            analyze = ui.add_enabled(!first.is_empty(), primary(t("Analizar enlace"))).on_hover_text(t("Lee duración e idiomas sin descargar")).clicked();
            match self.opts.analysis.as_ref().map(|a| &a.info) {
                None => {
                    ui.label(RichText::new(t("Pega un enlace de video y analízalo para recortar con la barra y elegir idiomas.")).small().color(p.muted));
                }
                Some(None) => {
                    ui.spinner();
                    ui.label(t("Leyendo el video..."));
                }
                Some(Some(Err(e))) => {
                    ui.colored_label(p.danger, e);
                }
                Some(Some(Ok(info))) => {
                    duration_secs = info["duration"].as_f64().filter(|d| *d >= 2.0);
                    audio = texts(&info["audioLanguages"]);
                    subtitles = texts(&info["subtitles"]);
                    for auto in texts(&info["automaticSubtitles"]) {
                        let base = auto.trim_end_matches("-orig").to_string();
                        if !subtitles.contains(&base) {
                            subtitles.push(base);
                        }
                    }
                    let title = info["title"].as_str().unwrap_or("Video");
                    let time = duration_secs.map(|d| format!("  ·  {}", duration(d))).unwrap_or_default();
                    ui.add(egui::Label::new(RichText::new(format!("{title}{time}")).strong()).truncate());
                }
            }
        });
        if analyze {
            self.analyze(ui.ctx());
        }
        let trim_style = self.manager.config.lock().unwrap().trim_style.clone();
        let o = &mut self.opts;

        ui.separator();
        ui.label(RichText::new(t("Recorte")).strong());
        if let Some(max) = duration_secs.filter(|_| trim_style != "numbers") {
            let mut from = parse_time(&o.start).unwrap_or(0.0).min(max);
            let mut to = parse_time(&o.end).unwrap_or(max).min(max);
            if range_slider(ui, &mut from, &mut to, max) {
                o.start = if from <= 0.0 { String::new() } else { duration(from) };
                o.end = if to >= max.round() { String::new() } else { duration(to) };
            }
        }
        ui.horizontal(|ui| {
            // Sin duración conocida no hay barra: los números se muestran siempre.
            if trim_style != "bar" || duration_secs.is_none() {
                ui.label(RichText::new(t("Desde")).color(p.muted));
                ui.add(egui::TextEdit::singleline(&mut o.start).hint_text("0:00").desired_width(70.0));
                ui.label(RichText::new("hasta").color(p.muted));
                ui.add(egui::TextEdit::singleline(&mut o.end).hint_text("final").desired_width(70.0));
            }
            let written = !o.start.is_empty() || !o.end.is_empty();
            if ui.add_enabled(written, egui::Button::new(t("Apartar y marcar otro"))).on_hover_text(t("Cada fragmento se descarga como un archivo")).clicked() && crate::util::section(&o.start, &o.end).is_ok() {
                o.fragments.push((std::mem::take(&mut o.start), std::mem::take(&mut o.end)));
            }
        });
        if !o.fragments.is_empty() {
            let mut remove = None;
            ui.horizontal_wrapped(|ui| {
                for (i, (a, b)) in o.fragments.iter().enumerate() {
                    let a = if a.is_empty() { "0:00" } else { a };
                    let b = if b.is_empty() { "final" } else { b };
                    if ui.button(format!("{a} a {b}  ✕")).on_hover_text(t("Quitar este fragmento")).clicked() {
                        remove = Some(i);
                    }
                }
            });
            if let Some(i) = remove {
                o.fragments.remove(i);
            }
        }

        ui.separator();
        ui.horizontal(|ui| {
            theme::checkbox(ui, true, &mut o.subs, t("Subtítulos"));
            ui.add(egui::TextEdit::singleline(&mut o.languages).desired_width(90.0)).on_hover_text(t("Idiomas separados por comas, en orden de preferencia. También se usan para la transcripción"));
            theme::checkbox(ui, o.subs, &mut o.embed_subs, t("Dentro del video"));
        });
        if !subtitles.is_empty() {
            let mut chosen: Vec<String> = o.languages.split(',').map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect();
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new(t("Disponibles")).small().color(p.muted));
                for code in subtitles.iter().take(30) {
                    let on = chosen.contains(code);
                    if ui.selectable_label(on, language_name(code)).clicked() {
                        if on {
                            chosen.retain(|c| c != code);
                        } else {
                            chosen.push(code.clone());
                            o.subs = true;
                        }
                        o.languages = chosen.join(",");
                    }
                }
            });
        }
        if audio.len() > 1 {
            ui.horizontal(|ui| {
                ui.label(t("Idioma del audio"));
                let shown = if o.audio_lang.is_empty() { "El original".to_string() } else { language_name(&o.audio_lang) };
                egui::ComboBox::from_id_salt("audio-lang").selected_text(shown).show_ui(ui, |ui| {
                    ui.selectable_value(&mut o.audio_lang, String::new(), "El original");
                    for code in &audio {
                        ui.selectable_value(&mut o.audio_lang, code.clone(), language_name(code));
                    }
                });
            });
        }
        ui.horizontal(|ui| {
            theme::checkbox(ui, true, &mut o.thumbnail, t("Guardar miniatura"));
            theme::checkbox(ui, true, &mut o.sponsorblock, t("Quitar patrocinios (YouTube)")).on_hover_text(t("Usa la base comunitaria SponsorBlock: se le consulta por el video"));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cada_fragmento_es_una_descarga_y_el_recorte_no_pasa_a_otro_enlace() {
        let mut o = Options::default();
        assert_eq!(o.cuts(), vec![(String::new(), String::new())]);
        o.fragments.push(("1:00".into(), "2:00".into()));
        assert_eq!(o.cuts().len(), 1);
        o.start = "3:00".into();
        assert_eq!(o.cuts().len(), 2);
        o.analysis = Some(Analysis { url: "https://a.example/1".into(), result: Default::default(), info: None });
        o.follow("https://a.example/1");
        assert_eq!(o.cuts().len(), 2);
        o.follow("https://a.example/2");
        assert_eq!(o.cuts(), vec![(String::new(), String::new())]);
    }

    #[test]
    fn las_opciones_de_video_no_tocan_archivos_directos() {
        let o = Options { subs: true, sponsorblock: true, start: "1:00".into(), ..Default::default() };
        let mut file = Request { kind: "direct".into(), ..Default::default() };
        o.apply(&mut file);
        assert!(file.subs.is_empty() && file.start.is_empty() && !file.sponsorblock);
        let mut text = Request { kind: "transcript".into(), ..Default::default() };
        o.apply(&mut text);
        assert_eq!((text.subs.as_str(), text.start.as_str()), ("es,en", ""));
    }
}
