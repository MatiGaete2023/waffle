//! Apariencia «Cuaderno de Jornada»: papel, verde DP2 e hilo dorado; tarjetas, chips y fuentes incrustadas.

// `super` y no `crate`: el crate `residencia` incluye este archivo dentro de su módulo `ui`.
use super::iconos::{self, Icono};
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
    /// Fondo del riel de navegación (`rail` en el prototipo).
    pub nav: Color32,
    pub nav_text: Color32,
    pub nav_active_bg: Color32,
    pub nav_active_text: Color32,
    /// Hilo dorado: decorativo (3:1 sobre el riel), nunca lleva texto.
    pub hilo: Color32,
    /// Fondo de «Siguiente paso» y de la miga «Paso n de 5».
    pub hilo_soft: Color32,
    pub dark: bool,
}

const fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

pub fn pal(dark: bool) -> Pal {
    if dark {
        Pal {
            bg: hex(0x121513),
            panel: hex(0x1A1E1B),
            card: hex(0x1A1E1B),
            surface_subtle: hex(0x161A17),
            border: hex(0x2B312D),
            text: hex(0xECEEE9),
            muted: hex(0x9BA49E),
            accent: hex(0x45C29A),
            accent_soft: hex(0x173129),
            primary_bg: hex(0x007A5B),
            danger_bg: hex(0xA8402A),
            reviewed_bg: hex(0x007A5B),
            green: hex(0x45C29A),
            amber: hex(0xE4AA4C),
            red: hex(0xEA8064),
            gray: hex(0x8F9792),
            nav: hex(0x0D100E),
            nav_text: hex(0xC3CBC5),
            nav_active_bg: hex(0x1A1E1B),
            nav_active_text: hex(0x45C29A),
            hilo: hex(0xE2B45E),
            hilo_soft: hex(0x2E2716),
            dark: true,
        }
    } else {
        Pal {
            bg: hex(0xF6F4EF),
            panel: hex(0xFFFEFB),
            card: hex(0xFFFEFB),
            surface_subtle: hex(0xF3F0E9),
            border: hex(0xE3DED3),
            text: hex(0x1B1D1A),
            muted: hex(0x64635C),
            accent: hex(0x006B4F),
            accent_soft: hex(0xE5F0EB),
            primary_bg: hex(0x006B4F),
            danger_bg: hex(0xAE4526),
            reviewed_bg: hex(0x006B4F),
            green: hex(0x006B4F),
            amber: hex(0x94600E),
            red: hex(0xAE4526),
            gray: hex(0x6B6963),
            nav: hex(0xEFEBE3),
            nav_text: hex(0x3F433E),
            nav_active_bg: hex(0xFFFEFB),
            nav_active_text: hex(0x006B4F),
            hilo: hex(0xA9781E),
            hilo_soft: hex(0xF4E9D3),
            dark: false,
        }
    }
}

// ── Fuentes ─────────────────────────────────────────────────────────────────
// Instancias estáticas (egui no interpola fuentes variables), licencia OFL en `assets/fonts/`.

const FUENTES: [(&str, &[u8]); 5] = [
    ("instrument", include_bytes!("../assets/fonts/InstrumentSans-Regular.ttf")),
    ("instrument_sb", include_bytes!("../assets/fonts/InstrumentSans-SemiBold.ttf")),
    ("instrument_cond", include_bytes!("../assets/fonts/InstrumentSans-SemiCondensedMedium.ttf")),
    ("fraunces", include_bytes!("../assets/fonts/Fraunces-SemiBold.ttf")),
    ("jetbrains", include_bytes!("../assets/fonts/JetBrainsMono-Medium.ttf")),
];

/// Familias con nombre: títulos de vista (Fraunces 600), énfasis (Instrument Sans 600) y tablas (SemiCondensed 500).
pub const FAMILIAS: [(&str, &str); 3] = [("display", "fraunces"), ("fuerte", "instrument_sb"), ("denso", "instrument_cond")];

/// Fuentes del sistema que quedan detrás de las incrustadas: aportan ✓, ●, ↵ y otros símbolos que estas no traen.
fn fuentes_sistema() -> (Vec<(&'static str, Vec<u8>)>, Option<Vec<u8>>) {
    let prop: &[&str] = if cfg!(target_os = "windows") {
        &[r"C:\Windows\Fonts\segoeui.ttf", r"C:\Windows\Fonts\seguisym.ttf"]
    } else if cfg!(target_os = "macos") {
        &["/System/Library/Fonts/SFNS.ttf"]
    } else {
        &["/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"]
    };
    let mono: &[&str] = if cfg!(target_os = "windows") {
        &[r"C:\Windows\Fonts\consola.ttf"]
    } else if cfg!(target_os = "macos") {
        &["/System/Library/Fonts/SFNSMono.ttf"]
    } else {
        &["/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf"]
    };
    let nombres = ["sistema_prop", "sistema_sym"];
    let prop = prop
        .iter()
        .zip(nombres)
        .filter_map(|(ruta, nombre)| std::fs::read(ruta).ok().map(|b| (nombre, b)))
        .collect();
    (prop, mono.iter().find_map(|r| std::fs::read(r).ok()))
}

/// Definiciones completas. Con `sistema` se agregan las fuentes del sistema como respaldo; sin él el resultado
/// no depende del equipo (pruebas). Las fuentes de egui quedan al final: traen los emoji.
pub fn definiciones_fuentes(sistema: bool) -> egui::FontDefinitions {
    use egui::{FontData, FontFamily};
    use std::sync::Arc;
    let mut f = egui::FontDefinitions::default();
    for (nombre, bytes) in FUENTES {
        f.font_data.insert(nombre.into(), Arc::new(FontData::from_static(bytes)));
    }
    let mut resp_prop: Vec<String> = Vec::new();
    let mut resp_mono: Vec<String> = Vec::new();
    if sistema {
        let (prop, mono) = fuentes_sistema();
        for (nombre, bytes) in prop {
            f.font_data.insert(nombre.into(), Arc::new(FontData::from_owned(bytes)));
            resp_prop.push(nombre.into());
        }
        if let Some(bytes) = mono {
            f.font_data.insert("sistema_mono".into(), Arc::new(FontData::from_owned(bytes)));
            resp_mono.push("sistema_mono".into());
        }
    }
    resp_prop.extend(f.families.get(&FontFamily::Proportional).cloned().unwrap_or_default());
    resp_mono.extend(f.families.get(&FontFamily::Monospace).cloned().unwrap_or_default());
    let con = |primera: &str, resto: &[String]| -> Vec<String> {
        std::iter::once(primera.to_string()).chain(resto.iter().cloned()).collect()
    };
    f.families.insert(FontFamily::Proportional, con("instrument", &resp_prop));
    f.families.insert(FontFamily::Monospace, con("jetbrains", &resp_mono));
    for (familia, fuente) in FAMILIAS {
        f.families.insert(FontFamily::Name(familia.into()), con(fuente, &resp_prop));
    }
    f
}

/// Se llama al crear la ventana (`main.rs`). Una familia con nombre recién instalada existe desde el cuadro siguiente.
pub fn instalar_fuentes(ctx: &egui::Context) {
    ctx.set_fonts(definiciones_fuentes(true));
}

fn fuentes_instaladas(ctx: &egui::Context) -> bool {
    ctx.fonts(|f| f.families().contains(&egui::FontFamily::Name("display".into())))
}

/// Fuente de una familia con nombre si ya está activa; si no, la proporcional. Así no falla el primer cuadro
/// ni un arnés de pruebas que no instaló las fuentes (egui entra en pánico ante una familia sin registrar).
fn familia(ui: &Ui, nombre: &str, size: f32) -> egui::FontId {
    let f = egui::FontFamily::Name(nombre.into());
    if ui.fonts(|fx| fx.families().contains(&f)) {
        egui::FontId::new(size, f)
    } else {
        egui::FontId::proportional(size)
    }
}

pub fn display(ui: &Ui, size: f32) -> egui::FontId {
    familia(ui, "display", size)
}

#[allow(dead_code)] // PR 3 y siguientes: estaciones del riel y cabeceras de tabla.
pub fn fuerte(ui: &Ui, size: f32) -> egui::FontId {
    familia(ui, "fuerte", size)
}

#[allow(dead_code)] // PR 4: tabla de Trabajo.
pub fn denso(ui: &Ui, size: f32) -> egui::FontId {
    familia(ui, "denso", size)
}

/// Duración de las transiciones de egui (su valor por defecto); «Reducir movimiento» la deja en cero.
pub const ANIMACION: f32 = 1.0 / 12.0;

pub fn aplicar(ctx: &egui::Context, dark: bool) {
    if !fuentes_instaladas(ctx) {
        ctx.set_fonts(definiciones_fuentes(false));
    }
    let p = pal(dark);
    let mut v = if dark { egui::Visuals::dark() } else { egui::Visuals::light() };
    v.panel_fill = p.bg;
    v.window_fill = p.panel;
    v.extreme_bg_color = if dark { hex(0x0F1210) } else { p.card };
    v.faint_bg_color = p.surface_subtle;
    v.selection.bg_fill = p.accent_soft;
    v.selection.stroke = Stroke::new(1.0_f32, p.accent);
    v.hyperlink_color = p.accent;
    v.window_corner_radius = CornerRadius::same(12);
    v.window_shadow = Shadow {
        offset: [0, 6],
        blur: 20,
        spread: 0,
        color: Color32::from_black_alpha(if dark { 90 } else { 26 }),
    };
    v.popup_shadow = Shadow {
        offset: [0, 4],
        blur: 14,
        spread: 0,
        color: Color32::from_black_alpha(if dark { 80 } else { 20 }),
    };
    v.override_text_color = None;
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, p.text);
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, p.text);
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active, &mut v.widgets.open] {
        w.corner_radius = CornerRadius::same(8);
    }
    v.widgets.inactive.bg_fill = if dark { hex(0x232925) } else { p.card };
    v.widgets.inactive.weak_bg_fill = if dark { hex(0x202622) } else { p.surface_subtle };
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
        s.text_styles.insert(TextStyle::Monospace, FontId::monospace(12.5));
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

/// Fondo de un chip: el color del texto muy diluido. Con 0,10 (claro) y 0,12 (oscuro) el texto del chip pasa AA
/// sobre la tarjeta en los cinco colores de estado (prueba `chips_aa`).
pub fn fondo_chip(color: Color32, dark: bool) -> Color32 {
    color.gamma_multiply(if dark { 0.12 } else { 0.10 })
}

pub fn chip(ui: &mut Ui, text: &str, color: Color32, dark: bool) {
    let fill = fondo_chip(color, dark);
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

pub fn shield_badge(ui: &mut Ui, color: Color32, ico: Icono, text: &str, dark: bool) {
    let fill = if dark { color.gamma_multiply(0.20) } else { color.gamma_multiply(0.10) };
    Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, color.gamma_multiply(0.38)))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(9, 3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                iconos::icono(ui, ico, 14.0, color);
                ui.label(RichText::new(text).size(12.0).color(color).strong());
            });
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

/// Ítem de la leyenda de estados: punto de color, conteo y rótulo; pulsable para filtrar. Su rótulo accesible
/// es `rotulo`.
pub fn leyenda_estado(ui: &mut Ui, p: &Pal, rotulo: &str, n: usize, color: Color32, activo: bool) -> egui::Response {
    let fill = if activo { fondo_chip(color, p.dark) } else { Color32::TRANSPARENT };
    let stroke = if activo { Stroke::new(1.2_f32, color) } else { Stroke::new(1.0_f32, Color32::TRANSPARENT) };
    let resp = Frame::new()
        .fill(fill)
        .stroke(stroke)
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let (r, _) = ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                ui.painter().circle_filled(r.center(), 4.0, color);
                ui.label(RichText::new(n.to_string()).font(fuerte(ui, 13.5)).color(p.text));
                ui.label(RichText::new(rotulo).size(12.5).color(if activo { p.text } else { p.muted }));
            });
        })
        .response;
    let r = ui.interact(resp.rect, egui::Id::new(("leyenda_estado", rotulo)), egui::Sense::click());
    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, rotulo));
    if r.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    r
}

/// Barra segmentada: un tramo por estado, proporcional a su conteo. Cada tramo filtra al pulsarlo; devuelve el
/// índice pulsado. Los tramos en cero no se dibujan.
pub fn barra_estados(ui: &mut Ui, p: &Pal, tramos: &[(&str, usize, Color32, bool)]) -> Option<usize> {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 10.0), egui::Sense::hover());
    let pintor = ui.painter().clone();
    pintor.rect_filled(rect, CornerRadius::same(5), p.border.gamma_multiply(0.6));
    let suma: usize = tramos.iter().map(|t| t.1).sum();
    if suma == 0 {
        return None;
    }
    let primero = tramos.iter().position(|t| t.1 > 0);
    let ultimo = tramos.iter().rposition(|t| t.1 > 0);
    let hay_activo = tramos.iter().any(|t| t.3);
    let mut x = rect.left();
    let mut pulsado = None;
    for (i, (rotulo, n, color, activo)) in tramos.iter().enumerate() {
        if *n == 0 {
            continue;
        }
        let w = rect.width() * *n as f32 / suma as f32;
        let r = egui::Rect::from_min_size(egui::pos2(x, rect.top()), egui::vec2(w, rect.height()));
        x += w;
        let resp = ui.interact(r, egui::Id::new(("barra_estados", i)), egui::Sense::click()).on_hover_text(format!("{n} · {rotulo}"));
        let izq = if Some(i) == primero { 5 } else { 0 };
        let der = if Some(i) == ultimo { 5 } else { 0 };
        let radio = CornerRadius { nw: izq, sw: izq, ne: der, se: der };
        let c = if hay_activo && !activo && !resp.hovered() { color.gamma_multiply(0.35) } else { *color };
        pintor.rect_filled(r, radio, c);
        if Some(i) != ultimo {
            pintor.vline(r.right(), r.y_range(), Stroke::new(1.5_f32, p.bg));
        }
        if resp.clicked() {
            pulsado = Some(i);
        }
    }
    pulsado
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
    ui.label(RichText::new(t).font(display(ui, 24.0)).color(p.text));
    if !sub.is_empty() {
        ui.label(RichText::new(sub).size(12.8).color(p.muted));
    }
    ui.add_space(6.0);
}

pub fn seccion(ui: &mut Ui, p: &Pal, t: &str) {
    ui.label(RichText::new(t.to_uppercase()).size(11.0).strong().color(p.muted));
}

// ── Componentes con ícono (PR 2) ────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Estilo {
    Primario,
    Secundario,
    Exito,
    Peligro,
}

/// Botón con ícono propio a la izquierda. El rótulo accesible es solo el texto, así que `egui_kittest` lo
/// encuentra igual que a un `Button` con ese texto.
pub fn boton(ui: &mut Ui, p: &Pal, ico: Icono, texto: &str, estilo: Estilo) -> egui::Response {
    boton_tam(ui, p, ico, texto, estilo, None)
}

/// Igual que `boton`, con ancho mínimo (para botones que llenan una columna).
pub fn boton_tam(ui: &mut Ui, p: &Pal, ico: Icono, texto: &str, estilo: Estilo, ancho_min: Option<f32>) -> egui::Response {
    let lado = 16.0;
    let pad = ui.spacing().button_padding;
    let habilitado = ui.is_enabled();
    // Sin `.strong()`: fijaría el color al diseñar el texto y taparía la tinta blanca del botón lleno.
    let tam_texto = ui.style().text_styles.get(&egui::TextStyle::Button).map_or(13.0, |f| f.size);
    let rt = match estilo {
        Estilo::Secundario => RichText::new(texto),
        _ => RichText::new(texto).font(fuerte(ui, tam_texto)),
    };
    let galley = egui::WidgetText::from(rt).into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Button);
    let alto = (galley.size().y.max(lado) + 2.0 * pad.y).max(ui.spacing().interact_size.y);
    let ancho = (2.0 * pad.x + lado + 6.0 + galley.size().x).max(ancho_min.unwrap_or(0.0));
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ancho, alto), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, habilitado, texto));
    if ui.is_rect_visible(rect) {
        let v = ui.style().interact(&resp);
        let (fondo, borde, tinta) = match estilo {
            Estilo::Primario => (p.primary_bg, Stroke::NONE, Color32::WHITE),
            Estilo::Exito => (p.reviewed_bg, Stroke::NONE, Color32::WHITE),
            Estilo::Peligro => (p.danger_bg, Stroke::NONE, Color32::WHITE),
            Estilo::Secundario => (v.weak_bg_fill, v.bg_stroke, p.text),
        };
        let fondo = if estilo != Estilo::Secundario && resp.hovered() { fondo.gamma_multiply(0.88) } else { fondo };
        let (fondo, tinta) = if habilitado { (fondo, tinta) } else { (fondo.gamma_multiply(0.55), tinta.gamma_multiply(0.6)) };
        let pintor = ui.painter();
        pintor.rect(rect, CornerRadius::same(8), fondo, borde, egui::StrokeKind::Inside);
        let contenido = lado + 6.0 + galley.size().x;
        let x0 = rect.center().x - contenido / 2.0;
        let r_ico = egui::Rect::from_min_size(egui::pos2(x0, rect.center().y - lado / 2.0), egui::vec2(lado, lado));
        iconos::pintar(pintor, r_ico, ico, tinta, 1.7);
        pintor.galley(egui::pos2(r_ico.right() + 6.0, rect.center().y - galley.size().y / 2.0), galley, tinta);
    }
    resp
}

/// Botón cuadrado de solo ícono; `ayuda` es su rótulo accesible y el texto al pasar el puntero.
pub fn boton_icono(ui: &mut Ui, p: &Pal, ico: Icono, ayuda: &str) -> egui::Response {
    let lado = 24.0;
    let habilitado = ui.is_enabled();
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(lado, lado), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, habilitado, ayuda));
    if ui.is_rect_visible(rect) {
        if resp.hovered() {
            ui.painter().rect_filled(rect, CornerRadius::same(6), p.accent_soft);
        }
        let c = if habilitado { if resp.hovered() { p.accent } else { p.muted } } else { p.muted.gamma_multiply(0.5) };
        iconos::pintar(ui.painter(), rect.shrink(4.0), ico, c, 1.7);
    }
    resp.on_hover_text(ayuda)
}

/// Ícono y texto en una línea, del mismo color.
pub fn etiqueta(ui: &mut Ui, ico: Icono, texto: &str, color: Color32, size: f32) -> egui::Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        iconos::icono(ui, ico, size + 2.0, color);
        ui.label(RichText::new(texto).size(size).color(color));
    })
    .response
}

/// Chip con ícono (estado, producto que genera una fila).
pub fn chip_icono(ui: &mut Ui, ico: Icono, text: &str, color: Color32, dark: bool) {
    Frame::new()
        .fill(fondo_chip(color, dark))
        .stroke(Stroke::new(1.0_f32, color.gamma_multiply(if dark { 0.38 } else { 0.24 })))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(7, 2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                iconos::icono(ui, ico, 13.0, color);
                ui.label(RichText::new(text).size(11.8).color(color).strong());
            });
        });
}

/// Tecla en relieve: borde inferior de 2 px y monoespaciada pequeña.
pub fn keycap(ui: &mut Ui, p: &Pal, tecla: &str) {
    let galley = egui::WidgetText::from(RichText::new(tecla).monospace().size(10.5).color(p.muted))
        .into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Monospace);
    let tam = galley.size() + egui::vec2(10.0, 6.0);
    let (rect, _) = ui.allocate_exact_size(tam, egui::Sense::hover());
    let pintor = ui.painter();
    pintor.rect(rect, CornerRadius::same(4), p.card, Stroke::new(1.0_f32, p.border), egui::StrokeKind::Inside);
    pintor.line_segment([rect.left_bottom() + egui::vec2(2.0, -0.5), rect.right_bottom() + egui::vec2(-2.0, -0.5)], Stroke::new(2.0_f32, p.border));
    pintor.galley(rect.min + egui::vec2(5.0, 2.5), galley, p.muted);
}

/// Cabecera de vista: miga «PASO n DE 5 · estación» en dorado si la vista es una estación del riel, título en
/// Fraunces y subtítulo.
pub fn cabecera(ui: &mut Ui, p: &Pal, paso: Option<(u8, &str)>, t: &str, sub: &str) {
    if let Some((n, estacion)) = paso {
        ui.horizontal(|ui| {
            Frame::new()
                .fill(p.hilo_soft)
                .stroke(Stroke::new(1.0_f32, p.hilo.gamma_multiply(0.45)))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::symmetric(8, 1))
                .show(ui, |ui| {
                    ui.label(RichText::new(format!("PASO {n} DE 5 · {}", estacion.to_uppercase())).monospace().size(10.5).color(if p.dark { p.hilo } else { p.amber }));
                });
        });
        ui.add_space(2.0);
    }
    titulo(ui, p, t, sub);
}

/// Recuadro «Siguiente paso»: una sola acción concreta. Devuelve `true` si se pulsó su botón.
pub fn siguiente_paso(ui: &mut Ui, p: &Pal, ico: Icono, que: &str, detalle: &str, accion: &str) -> bool {
    let mut pulsado = false;
    Frame::new()
        .fill(p.hilo_soft)
        .stroke(Stroke::new(1.0_f32, p.hilo.gamma_multiply(0.35)))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(12, 8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                iconos::icono(ui, ico, 20.0, if p.dark { p.hilo } else { p.amber });
                ui.vertical(|ui| {
                    ui.spacing_mut().item_spacing.y = 1.0;
                    ui.label(RichText::new(format!("Siguiente paso: {que}")).color(p.text).strong());
                    if !detalle.is_empty() {
                        ui.label(RichText::new(detalle).size(12.3).color(p.muted));
                    }
                });
                if !accion.is_empty() {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        pulsado = boton(ui, p, Icono::Siguiente, accion, Estilo::Secundario).clicked();
                    });
                }
            });
        });
    pulsado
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

    /// Los 13 pares del informe «Cuaderno de Jornada», en claro y en oscuro: 26 contrastes AA (≥ 4,5).
    #[test]
    fn pares_de_la_paleta_aa() {
        let mut n = 0;
        for dark in [false, true] {
            let p = pal(dark);
            let pares = [
                ("text/bg", p.text, p.bg),
                ("text/card", p.text, p.card),
                ("muted/card", p.muted, p.card),
                ("muted/rail", p.muted, p.nav),
                ("accent/card", p.accent, p.card),
                ("accent/accent_soft", p.accent, p.accent_soft),
                ("amber/card", p.amber, p.card),
                ("red/card", p.red, p.card),
                ("gray/card", p.gray, p.card),
                ("text/rail", p.text, p.nav),
                ("blanco/primary", Color32::WHITE, p.primary_bg),
                ("accent/rail", p.accent, p.nav),
                ("muted/bg", p.muted, p.bg),
            ];
            for (nombre, a, b) in pares {
                let r = contraste(a, b);
                assert!(r >= 4.5, "{nombre} (oscuro: {dark}): {r:.2}");
                n += 1;
            }
        }
        assert_eq!(n, 26);
    }

    /// Botones con texto blanco, riel y elemento activo; el hilo, decorativo, exige 3:1 sobre el riel.
    #[test]
    fn botones_riel_e_hilo() {
        let (claro, oscuro) = (pal(false), pal(true));
        for color in [claro.amber, claro.green, claro.muted, claro.red] {
            assert!(contraste(Color32::WHITE, color) >= 4.5, "{color:?}");
        }
        for p in [claro, oscuro] {
            for fondo in [p.primary_bg, p.danger_bg, p.reviewed_bg] {
                assert!(contraste(Color32::WHITE, fondo) >= 4.5, "{fondo:?}");
            }
            assert!(contraste(p.nav, p.nav_text) >= 4.5);
            assert!(contraste(p.nav_active_bg, p.nav_active_text) >= 4.5);
            assert!(contraste(p.hilo, p.nav) >= 3.0, "hilo: {:.2}", contraste(p.hilo, p.nav));
            assert!(contraste(p.hilo_soft, p.text) >= 4.5);
        }
    }

    /// Mezcla en espacio gamma, como egui: `Color32` es premultiplicado, así que fondo = chip + tarjeta·(1 − α).
    fn sobre(chip: Color32, fondo: Color32) -> Color32 {
        let a = f32::from(chip.a()) / 255.0;
        let m = |c: u8, f: u8| (f32::from(c) + f32::from(f) * (1.0 - a)).round().min(255.0) as u8;
        Color32::from_rgb(m(chip.r(), fondo.r()), m(chip.g(), fondo.g()), m(chip.b(), fondo.b()))
    }

    /// Texto de chip sobre su propio fondo diluido, para los cinco colores de estado en ambos temas: 10 contrastes AA.
    #[test]
    fn chips_aa() {
        let mut n = 0;
        for dark in [false, true] {
            let p = pal(dark);
            for (nombre, color) in [("accent", p.accent), ("green", p.green), ("amber", p.amber), ("red", p.red), ("gray", p.gray)] {
                let r = contraste(color, sobre(fondo_chip(color, dark), p.card));
                assert!(r >= 4.5, "chip {nombre} (oscuro: {dark}): {r:.2}");
                n += 1;
            }
        }
        assert_eq!(n, 10);
    }

    /// La marca es el verde DP2 (decisión del usuario, 17-12-2026).
    #[test]
    fn marca_verde_dp2() {
        assert_eq!(pal(false).accent, Color32::from_rgb(0x00, 0x6B, 0x4F));
        assert_eq!(pal(false).primary_bg, pal(false).accent);
    }

    #[test]
    fn fuentes_incrustadas_y_familias() {
        let defs = definiciones_fuentes(false);
        for (nombre, _) in FUENTES {
            assert!(defs.font_data.contains_key(nombre), "{nombre}");
        }
        assert_eq!(defs.families[&egui::FontFamily::Proportional][0], "instrument");
        assert_eq!(defs.families[&egui::FontFamily::Monospace][0], "jetbrains");
        for (familia, fuente) in FAMILIAS {
            let v = &defs.families[&egui::FontFamily::Name(familia.into())];
            assert_eq!(v[0], fuente);
            assert!(v.len() > 1, "{familia} sin respaldo");
        }
    }

    /// El «·» de Instrument Sans se ensanchó a 0,30 em (traía 0,10 y pegaba «Trabajo · Espera»). Ver assets/fonts/LEEME.md.
    #[test]
    fn punto_medio_legible() {
        let ctx = egui::Context::default();
        ctx.set_fonts(definiciones_fuentes(false));
        let _ = ctx.run(egui::RawInput::default(), |_| {});
        let id = egui::FontId::proportional(20.0);
        let (punto, espacio) = ctx.fonts(|f| (f.glyph_width(&id, '·'), f.glyph_width(&id, ' ')));
        assert!(punto >= 0.29 * 20.0, "·: {punto}");
        assert!(espacio >= 0.19 * 20.0, "espacio: {espacio}");
    }

    /// Sin fuentes instaladas, `display` cae a la proporcional en vez de entrar en pánico; después de `aplicar`
    /// (cuadro siguiente) usa la familia con nombre.
    #[test]
    fn familia_con_respaldo_seguro() {
        let ctx = egui::Context::default();
        let mut antes = None;
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| antes = Some(display(ui, 20.0).family));
        });
        assert_eq!(antes, Some(egui::FontFamily::Proportional));
        aplicar(&ctx, false);
        let mut despues = None;
        for _ in 0..2 {
            let _ = ctx.run(egui::RawInput::default(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    despues = Some(display(ui, 20.0).family);
                    ui.label(RichText::new("Trabajo · Espera").font(display(ui, 20.0)));
                });
            });
        }
        assert_eq!(despues, Some(egui::FontFamily::Name("display".into())));
    }
}

