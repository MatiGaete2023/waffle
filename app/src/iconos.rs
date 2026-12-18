//! Íconos propios del set «Cuaderno» dibujados con `egui::Painter`: no dependen de la fuente ni de los emoji del
//! sistema. Los datos (`iconos_datos.rs`) los genera `tools/iconos/iconos.py` desde el prototipo.

use egui::{epaint, Color32, Painter, Pos2, Rect, Response, Sense, Shape, Stroke, Ui, Vec2};

#[path = "iconos_datos.rs"]
mod datos;

pub use datos::Icono;

pub struct Trazo {
    pub cerrado: bool,
    pub puntos: &'static [[f32; 2]],
}

/// Una figura en la grilla de 24: trazos (polilíneas) y relleno duotono en triángulos.
pub struct Figura {
    pub trazos: &'static [Trazo],
    pub relleno: &'static [[f32; 2]],
}

/// Opacidad del relleno duotono (16 % en el prototipo).
const DUO: f32 = 0.16;

impl Icono {
    #[allow(dead_code)] // Usado por las pruebas y por la paleta de comandos.
    pub fn todos() -> &'static [Icono] {
        &datos::TODOS
    }

    #[allow(dead_code)]
    pub fn nombre(self) -> &'static str {
        datos::nombre(self)
    }

    fn figura(self) -> &'static Figura {
        datos::figura(self)
    }
}

/// Dibuja `ico` dentro de `rect` (se usa el lado menor, centrado). `grosor` va en unidades de la grilla (1,6 = prototipo).
pub fn pintar(painter: &Painter, rect: Rect, ico: Icono, color: Color32, grosor: f32) {
    let lado = rect.width().min(rect.height());
    let escala = lado / 24.0;
    let origen = rect.center() - Vec2::splat(lado / 2.0);
    let a = |p: &[f32; 2]| Pos2::new(origen.x + p[0] * escala, origen.y + p[1] * escala);
    let fig = ico.figura();
    if !fig.relleno.is_empty() {
        let mut malla = epaint::Mesh::default();
        let c = color.gamma_multiply(DUO);
        for (i, p) in fig.relleno.iter().enumerate() {
            malla.colored_vertex(a(p), c);
            malla.indices.push(i as u32);
        }
        painter.add(Shape::mesh(malla));
    }
    let ancho = (grosor * escala).max(1.0);
    let stroke = Stroke::new(ancho, color);
    for t in fig.trazos {
        let pts: Vec<Pos2> = t.puntos.iter().map(a).collect();
        if t.cerrado {
            painter.add(Shape::closed_line(pts, stroke));
        } else {
            // Remates redondos como en el SVG (stroke-linecap: round): también dibujan los puntos de 0,1.
            let (ini, fin) = (pts[0], pts[pts.len() - 1]);
            painter.add(Shape::line(pts, stroke));
            painter.circle_filled(ini, ancho / 2.0, color);
            painter.circle_filled(fin, ancho / 2.0, color);
        }
    }
}

/// Reserva un cuadrado de `lado` px y dibuja el ícono con el trazo del prototipo.
pub fn icono(ui: &mut Ui, ico: Icono, lado: f32, color: Color32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(lado), Sense::hover());
    if ui.is_rect_visible(rect) {
        pintar(ui.painter(), rect, ico, color, 1.6);
    }
    resp
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn hay_50_iconos_dentro_de_la_grilla() {
        // 44 del prototipo y 6 agregados en la integración (quitar, info, guardar, deshacer, basura, abrir).
        assert_eq!(Icono::todos().len(), 50);
        let mut nombres = std::collections::HashSet::new();
        for &i in Icono::todos() {
            assert!(nombres.insert(i.nombre()), "repetido: {}", i.nombre());
            let f = i.figura();
            assert!(!f.trazos.is_empty(), "{} sin trazos", i.nombre());
            assert_eq!(f.relleno.len() % 3, 0, "{}: relleno no es una lista de triángulos", i.nombre());
            for p in f.trazos.iter().flat_map(|t| t.puntos.iter()).chain(f.relleno.iter()) {
                assert!((0.0..=24.0).contains(&p[0]) && (0.0..=24.0).contains(&p[1]), "{} fuera de la grilla: {p:?}", i.nombre());
            }
        }
    }

    #[test]
    fn pinta_sin_entrar_en_panico() {
        let ctx = egui::Context::default();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                for &i in Icono::todos() {
                    icono(ui, i, 18.0, Color32::BLACK);
                }
            });
        });
    }

    /// Glifos pictográficos que dependían de la fuente del sistema (emoji y símbolos de Segoe UI Symbol).
    /// Las flechas, el visto «✓» y los puntos «●» de texto quedan: son tipografía, no íconos.
    fn es_pictograma(c: char) -> bool {
        let o = c as u32;
        (0x1F300..=0x1FAFF).contains(&o)
            || matches!(c, '⚖' | '⚙' | '⚠' | '☀' | '✉' | '⌂' | '✎' | '➕' | '⏳' | '☑' | '☐' | '✔' | '✗' | '✕' | '↺' | '↻' | '↶' | '↩' | '⌘')
    }

    #[test]
    fn sin_glifos_de_texto() {
        // La carpeta de este archivo (`app/src`), también cuando otro crate lo incluye con `#[path]`.
        let raiz = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(file!()).parent().unwrap().to_path_buf();
        let mut hallados = Vec::new();
        let mut pila = vec![raiz.clone()];
        while let Some(dir) = pila.pop() {
            for e in std::fs::read_dir(&dir).unwrap().flatten() {
                let ruta = e.path();
                if ruta.is_dir() {
                    pila.push(ruta);
                    continue;
                }
                if ruta.extension().is_none_or(|x| x != "rs") || ruta.ends_with("iconos.rs") {
                    continue;
                }
                // En Windows el clon trae CRLF: se normaliza para cortar en el módulo de pruebas.
                let texto = std::fs::read_to_string(&ruta).unwrap().replace("\r\n", "\n");
                // Solo el código de la app: se corta en el primer módulo de pruebas.
                let codigo = texto.split("#[cfg(test)]\nmod ").next().unwrap_or("");
                for (n, linea) in codigo.lines().enumerate() {
                    let sin_comentario = linea.split("//").next().unwrap_or("");
                    if let Some(c) = sin_comentario.chars().find(|&c| es_pictograma(c)) {
                        hallados.push(format!("{}:{} «{c}»", ruta.strip_prefix(&raiz).unwrap().display(), n + 1));
                    }
                }
            }
        }
        assert!(hallados.is_empty(), "glifos de texto como íconos:\n{}", hallados.join("\n"));
    }
}
