//! Colores y estilo. Un solo lugar para los temas claro y oscuro.
use eframe::egui::{self, vec2, Color32, FontId, Rounding, Stroke};

pub struct Palette {
    pub bg: Color32,
    pub card: Color32,
    pub field: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub link: Color32,
    pub ok: Color32,
    pub warn: Color32,
    pub danger: Color32,
}

const fn rgb(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

pub const DARK: Palette = Palette {
    bg: rgb(0x0E0F13), card: rgb(0x17181E), field: rgb(0x22242C), border: rgb(0x30323D),
    text: rgb(0xF2F3F7), muted: rgb(0xA0A4B4), accent: rgb(0x5B52EE), link: rgb(0xAAB0FF),
    ok: rgb(0x5FE0AE), warn: rgb(0xF7C55B), danger: rgb(0xFF8A8A),
};

pub const LIGHT: Palette = Palette {
    bg: rgb(0xF6F7F9), card: rgb(0xFFFFFF), field: rgb(0xEBEDF2), border: rgb(0xD9DCE4),
    text: rgb(0x15171C), muted: rgb(0x565B6B), accent: rgb(0x4F46E5), link: rgb(0x3F37C9),
    ok: rgb(0x0B7A53), warn: rgb(0x8A5300), danger: rgb(0xB42318),
};

/// Paleta del tema que se está viendo.
pub fn palette(ctx: &egui::Context) -> &'static Palette {
    if ctx.style().visuals.dark_mode {
        &DARK
    } else {
        &LIGHT
    }
}

pub fn preference(name: &str) -> egui::ThemePreference {
    match name {
        "light" => egui::ThemePreference::Light,
        "dark" => egui::ThemePreference::Dark,
        _ => egui::ThemePreference::System,
    }
}

/// Tipografía y medidas. Se llama una vez; cambiar de tema después es solo `set_theme`.
pub fn install(ctx: &egui::Context) {
    // Usa la tipografía de Windows (Segoe UI) si está disponible.
    let mut fonts = egui::FontDefinitions::default();
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    if let Ok(data) = std::fs::read(format!("{windir}\\Fonts\\segoeui.ttf")) {
        fonts.font_data.insert("segoe".into(), egui::FontData::from_owned(data));
        fonts.families.get_mut(&egui::FontFamily::Proportional).unwrap().insert(0, "segoe".into());
    }
    ctx.set_fonts(fonts);
    for (theme, p) in [(egui::Theme::Dark, &DARK), (egui::Theme::Light, &LIGHT)] {
        ctx.style_mut_of(theme, |s| style(s, p));
    }
}

fn style(s: &mut egui::Style, p: &Palette) {
    use egui::TextStyle::*;
    s.text_styles = [
        (Heading, FontId::proportional(20.0)),
        (Body, FontId::proportional(14.0)),
        (Button, FontId::proportional(14.0)),
        (Small, FontId::proportional(12.5)),
        (Monospace, FontId::monospace(13.0)),
    ]
    .into();
    s.spacing.item_spacing = vec2(8.0, 8.0);
    s.spacing.button_padding = vec2(12.0, 6.0);
    s.spacing.interact_size.y = 32.0;
    let v = &mut s.visuals;
    v.panel_fill = p.bg;
    v.window_fill = p.card;
    v.window_stroke = Stroke::new(1.0_f32, p.border);
    v.window_rounding = Rounding::same(14.0);
    v.extreme_bg_color = p.field;
    v.override_text_color = Some(p.text);
    v.selection.bg_fill = p.accent.gamma_multiply(0.35);
    v.selection.stroke = Stroke::new(1.0_f32, p.text);
    v.hyperlink_color = p.link;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.rounding = Rounding::same(8.0);
    }
    v.widgets.inactive.weak_bg_fill = p.field;
    v.widgets.inactive.bg_fill = p.field;
    v.widgets.hovered.weak_bg_fill = p.border;
    v.widgets.hovered.bg_fill = p.border;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.accent);
    v.widgets.active.weak_bg_fill = p.border;
    v.widgets.active.bg_stroke = Stroke::new(2.0_f32, p.accent);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contrast(a: Color32, b: Color32) -> f32 {
        let light = |c: Color32| {
            let f = |v: u8| {
                let v = v as f32 / 255.0;
                if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
            };
            0.2126 * f(c.r()) + 0.7152 * f(c.g()) + 0.0722 * f(c.b())
        };
        let (a, b) = (light(a), light(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    /// WCAG AA: 4.5 a 1 para texto normal, en los dos temas.
    #[test]
    fn todos_los_textos_se_leen() {
        for (name, p) in [("oscuro", &DARK), ("claro", &LIGHT)] {
            for background in [p.bg, p.card] {
                for (what, color) in [("texto", p.text), ("secundario", p.muted), ("enlace", p.link), ("correcto", p.ok), ("aviso", p.warn), ("error", p.danger)] {
                    assert!(contrast(color, background) >= 4.5, "{name}: {what} = {:.2}", contrast(color, background));
                }
            }
            assert!(contrast(p.muted, p.field) >= 4.5, "{name}: texto de ayuda en campos");
            assert!(contrast(Color32::WHITE, p.accent) >= 4.5, "{name}: botón principal");
        }
    }
}

/// Casilla con borde visible también desmarcada: el estilo base la deja casi invisible.
pub fn checkbox(ui: &mut egui::Ui, enabled: bool, value: &mut bool, text: impl Into<egui::WidgetText>) -> egui::Response {
    let color = palette(ui.ctx()).muted;
    ui.scope(|ui| {
        let widgets = &mut ui.visuals_mut().widgets;
        for state in [&mut widgets.noninteractive, &mut widgets.inactive] {
            state.bg_stroke = egui::Stroke::new(1.5_f32, color);
        }
        ui.add_enabled(enabled, egui::Checkbox::new(value, text))
    })
    .inner
}
