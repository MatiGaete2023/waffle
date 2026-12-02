//! Apariencia «Flow Studio»: paleta Windows 11 Fluent (Mica claro / Acrylic oscuro), tarjetas y componentes de estado.

use egui::{Color32, CornerRadius, Frame, Margin, RichText, Shadow, Stroke, Ui};

#[derive(Clone, Copy)]
pub struct Pal {
    pub bg: Color32,
    pub panel: Color32,
    pub card: Color32,
    pub surface_subtle: Color32,
    pub border: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub primary_bg: Color32,
    pub danger_bg: Color32,
    pub reviewed_bg: Color32,
    pub green: Color32,
    pub amber: Color32,
    pub red: Color32,
    pub gray: Color32,
    pub nav: Color32,
    pub nav_text: Color32,
    pub nav_active_bg: Color32,
    pub nav_active_text: Color32,
    pub dark: bool,
}

pub fn pal(dark: bool) -> Pal {
    if dark {
        Pal {
            bg: Color32::from_rgb(15, 19, 27),
            panel: Color32::from_rgb(22, 27, 38),
            card: Color32::from_rgb(28, 34, 47),
            surface_subtle: Color32::from_rgb(21, 26, 37),
            border: Color32::from_rgb(46, 55, 74),
            text: Color32::from_rgb(236, 240, 248),
            muted: Color32::from_rgb(152, 163, 184),
            accent: Color32::from_rgb(96, 165, 250),
            accent_soft: Color32::from_rgb(30, 48, 82),
            primary_bg: Color32::from_rgb(37, 99, 235),
            danger_bg: Color32::from_rgb(185, 28, 28),
            reviewed_bg: Color32::from_rgb(15, 118, 70),
            green: Color32::from_rgb(52, 211, 153),
            amber: Color32::from_rgb(245, 179, 66),
            red: Color32::from_rgb(248, 113, 113),
            gray: Color32::from_rgb(122, 134, 154),
            nav: Color32::from_rgb(18, 22, 31),
            nav_text: Color32::from_rgb(203, 213, 225),
            nav_active_bg: Color32::from_rgb(33, 43, 64),
            nav_active_text: Color32::from_rgb(241, 245, 249),
            dark: true,
        }
    } else {
        Pal {
            bg: Color32::from_rgb(243, 246, 251),
            panel: Color32::from_rgb(250, 252, 255),
            card: Color32::from_rgb(255, 255, 255),
            surface_subtle: Color32::from_rgb(245, 248, 253),
            border: Color32::from_rgb(220, 227, 239),
            text: Color32::from_rgb(23, 30, 44),
            muted: Color32::from_rgb(86, 98, 118),
            accent: Color32::from_rgb(29, 78, 216),
            accent_soft: Color32::from_rgb(226, 236, 254),
            primary_bg: Color32::from_rgb(29, 78, 216),
            danger_bg: Color32::from_rgb(185, 28, 28),
            reviewed_bg: Color32::from_rgb(15, 118, 70),
            green: Color32::from_rgb(15, 118, 70),
            amber: Color32::from_rgb(161, 98, 7),
            red: Color32::from_rgb(185, 28, 28),
            gray: Color32::from_rgb(112, 124, 142),
            nav: Color32::from_rgb(236, 241, 249),
            nav_text: Color32::from_rgb(38, 48, 66),
            nav_active_bg: Color32::from_rgb(255, 255, 255),
            nav_active_text: Color32::from_rgb(29, 78, 216),
            dark: false,
        }
    }
}

pub fn aplicar(ctx: &egui::Context, dark: bool) {
    let p = pal(dark);
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = p.bg;
    v.window_fill = p.panel;
    v.extreme_bg_color = if dark { Color32::from_rgb(18, 22, 31) } else { Color32::from_rgb(255, 255, 255) };
    v.faint_bg_color = p.surface_subtle;
    v.selection.bg_fill = p.accent_soft;
    v.selection.stroke = Stroke::new(1.0_f32, p.accent);
    v.hyperlink_color = p.accent;
    v.window_corner_radius = CornerRadius::same(12);
    v.window_shadow = Shadow {
        offset: [0, 6],
        blur: 20,
        spread: 0,
        color: Color32::from_black_alpha(if dark { 90 } else { 28 }),
    };
    v.popup_shadow = Shadow {
        offset: [0, 4],
        blur: 14,
        spread: 0,
        color: Color32::from_black_alpha(if dark { 80 } else { 22 }),
    };
    v.override_text_color = None;
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.text);
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = CornerRadius::same(7);
    }
    v.widgets.inactive.bg_fill = if dark { Color32::from_rgb(36, 43, 58) } else { Color32::from_rgb(255, 255, 255) };
    v.widgets.inactive.weak_bg_fill = if dark { Color32::from_rgb(34, 40, 54) } else { Color32::from_rgb(248, 250, 253) };
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, p.border);
    v.widgets.hovered.bg_fill = p.accent_soft;
    v.widgets.hovered.weak_bg_fill = p.accent_soft;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, p.accent);
    v.widgets.active.bg_fill = p.accent_soft;
    v.widgets.active.bg_stroke = Stroke::new(1.2_f32, p.accent);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, p.border);
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
        s.spacing.button_padding = egui::vec2(11.0, 5.5);
        s.spacing.interact_size.y = 27.0;
        use egui::{FontId, TextStyle};
        s.text_styles.insert(TextStyle::Body, FontId::proportional(13.8));
        s.text_styles.insert(TextStyle::Button, FontId::proportional(13.5));
        s.text_styles.insert(TextStyle::Small, FontId::proportional(12.0));
        s.text_styles.insert(TextStyle::Heading, FontId::proportional(20.5));
        s.text_styles.insert(TextStyle::Monospace, FontId::monospace(12.8));
    });
}

pub fn card(p: &Pal) -> Frame {
    Frame::new()
        .fill(p.card)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(14))
        .shadow(Shadow {
            offset: [0, 1],
            blur: 5,
            spread: 0,
            color: Color32::from_black_alpha(if p.dark { 36 } else { 10 }),
        })
}

pub fn card_subtle(p: &Pal) -> Frame {
    Frame::new()
        .fill(p.surface_subtle)
        .stroke(Stroke::new(1.0_f32, p.border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(12, 8))
}

pub fn chip(ui: &mut Ui, text: &str, color: Color32, dark: bool) {
    let fill = if dark { color.gamma_multiply(0.24) } else { color.gamma_multiply(0.12) };
    Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, color.gamma_multiply(if dark { 0.38 } else { 0.24 })))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.8).color(color).strong());
        });
}

pub fn primary(ui: &mut Ui, p: &Pal, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).color(Color32::WHITE).strong())
            .fill(p.primary_bg)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(7)),
    )
}

pub fn success_button(ui: &mut Ui, p: &Pal, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).color(Color32::WHITE).strong())
            .fill(p.reviewed_bg)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(7)),
    )
}

pub fn danger_button(ui: &mut Ui, p: &Pal, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).color(Color32::WHITE).strong())
            .fill(p.danger_bg)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(7)),
    )
}

pub fn shield_badge(ui: &mut Ui, color: Color32, text: &str, dark: bool) {
    let fill = if dark { color.gamma_multiply(0.20) } else { color.gamma_multiply(0.10) };
    Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, color.gamma_multiply(0.38)))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(10, 3))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(12.0).color(color).strong());
        });
}

pub fn status_pill(ui: &mut Ui, dot_color: Color32, text: &str, p: &Pal, dark: bool) {
    let fill = if dark { dot_color.gamma_multiply(0.18) } else { dot_color.gamma_multiply(0.10) };
    Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, dot_color.gamma_multiply(0.35)))
        .corner_radius(CornerRadius::same(11))
        .inner_margin(Margin::symmetric(9, 2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                ui.label(RichText::new("●").size(9.5).color(dot_color));
                ui.label(RichText::new(text).size(12.0).color(p.text));
            });
        });
}

/// Píldora KPI interactiva en línea para filtros compactos de Trabajo (reemplaza tarjetas altas).
pub fn kpi_pill(
    ui: &mut Ui,
    p: &Pal,
    label: &str,
    count: usize,
    color: Color32,
    active: bool,
) -> egui::Response {
    let fill = if active {
        if p.dark { color.gamma_multiply(0.26) } else { color.gamma_multiply(0.13) }
    } else {
        p.card
    };
    let stroke = if active {
        Stroke::new(1.5_f32, color)
    } else {
        Stroke::new(1.0_f32, p.border)
    };
    let resp = Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(15))
        .inner_margin(Margin::symmetric(11, 5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                ui.label(RichText::new("●").size(8.5).color(color));
                ui.label(RichText::new(count.to_string()).size(13.5).strong().color(if active { color } else { p.text }));
                ui.label(RichText::new(label).size(12.5).color(if active { p.text } else { p.muted }));
            });
        })
        .response;
    ui.interact(resp.rect, egui::Id::new(("kpi_pill", label)), egui::Sense::click())
}

pub fn segmented_tab<V: PartialEq>(ui: &mut Ui, current: &mut V, value: V, label: &str, p: &Pal) -> egui::Response {
    let active = *current == value;
    let btn = if active {
        egui::Button::new(RichText::new(label).color(Color32::WHITE).strong())
            .fill(p.primary_bg)
            .stroke(Stroke::NONE)
            .corner_radius(CornerRadius::same(7))
    } else {
        egui::Button::new(RichText::new(label).color(p.text))
            .fill(p.card)
            .stroke(Stroke::new(1.0_f32, p.border))
            .corner_radius(CornerRadius::same(7))
    };
    let resp = ui.add(btn);
    if resp.clicked() {
        *current = value;
    }
    resp
}

pub fn titulo(ui: &mut Ui, p: &Pal, t: &str, sub: &str) {
    ui.label(RichText::new(t).size(22.0).strong().color(p.text));
    if !sub.is_empty() {
        ui.label(RichText::new(sub).size(12.8).color(p.muted));
    }
    ui.add_space(6.0);
}

pub fn seccion(ui: &mut Ui, p: &Pal, t: &str) {
    ui.label(RichText::new(t.to_uppercase()).size(11.0).strong().color(p.muted));
}

#[cfg(test)]
mod pruebas_contraste {
    use super::*;

    fn luminancia(c: Color32) -> f64 {
        let lineal = |v: u8| {
            let v = f64::from(v) / 255.0;
            if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) }
        };
        0.2126 * lineal(c.r()) + 0.7152 * lineal(c.g()) + 0.0722 * lineal(c.b())
    }

    fn contraste(a: Color32, b: Color32) -> f64 {
        let (la, lb) = (luminancia(a), luminancia(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    #[test]
    fn cinco_pares_aa_sin_redondear() {
        let claro = pal(false);
        let oscuro = pal(true);
        for color in [
            claro.amber,
            claro.green,
            claro.muted,
            claro.red,
            claro.primary_bg,
            claro.danger_bg,
            claro.reviewed_bg,
            oscuro.primary_bg,
            oscuro.danger_bg,
            oscuro.reviewed_bg,
        ] {
            let ratio = contraste(Color32::WHITE, color);
            assert!(ratio >= 4.5, "{color:?}: {ratio}");
        }
        // Contraste AA del riel de navegación Fluent (claro y oscuro) y sus elementos activos.
        assert!(contraste(claro.nav, claro.nav_text) >= 4.5);
        assert!(contraste(claro.nav_active_bg, claro.nav_active_text) >= 4.5);
        assert!(contraste(oscuro.nav, oscuro.nav_text) >= 4.5);
        assert!(contraste(oscuro.nav_active_bg, oscuro.nav_active_text) >= 4.5);
    }
}

