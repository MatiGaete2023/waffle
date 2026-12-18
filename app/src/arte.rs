//! Ilustraciones «Cuaderno» (papel, verde DP2 e hilo dorado) en PNG 2×, una variante por tema. Las genera
//! `tools/arte/renderizar.cjs` desde `tools/arte/ilustraciones.js`; aquí se decodifican una vez y quedan como
//! textura en la memoria de egui.

use crate::theme::Pal;
use egui::{ColorImage, TextureHandle, TextureOptions, Ui};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Arte {
    Portada,
    Paquete,
    Residencia,
    Cierre,
    Sello,
}

impl Arte {
    #[cfg(test)]
    pub const TODAS: [Arte; 5] = [Arte::Portada, Arte::Paquete, Arte::Residencia, Arte::Cierre, Arte::Sello];

    fn bytes(self, oscuro: bool) -> &'static [u8] {
        match (self, oscuro) {
            (Arte::Portada, false) => include_bytes!("../recursos/arte/portada_claro.png"),
            (Arte::Portada, true) => include_bytes!("../recursos/arte/portada_oscuro.png"),
            (Arte::Paquete, false) => include_bytes!("../recursos/arte/paquete_claro.png"),
            (Arte::Paquete, true) => include_bytes!("../recursos/arte/paquete_oscuro.png"),
            (Arte::Residencia, false) => include_bytes!("../recursos/arte/residencia_claro.png"),
            (Arte::Residencia, true) => include_bytes!("../recursos/arte/residencia_oscuro.png"),
            (Arte::Cierre, false) => include_bytes!("../recursos/arte/cierre_claro.png"),
            (Arte::Cierre, true) => include_bytes!("../recursos/arte/cierre_oscuro.png"),
            (Arte::Sello, false) => include_bytes!("../recursos/arte/sello_claro.png"),
            (Arte::Sello, true) => include_bytes!("../recursos/arte/sello_oscuro.png"),
        }
    }
}

fn decodificar(bytes: &[u8]) -> Option<ColorImage> {
    let img = image::load_from_memory_with_format(bytes, image::ImageFormat::Png).ok()?.to_rgba8();
    let tam = [img.width() as usize, img.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(tam, img.as_raw()))
}

fn textura(ui: &Ui, arte: Arte, oscuro: bool) -> Option<TextureHandle> {
    let id = egui::Id::new(("arte", arte, oscuro));
    if let Some(t) = ui.ctx().data(|d| d.get_temp::<TextureHandle>(id)) {
        return Some(t);
    }
    let img = decodificar(arte.bytes(oscuro))?;
    let t = ui.ctx().load_texture(format!("arte_{arte:?}_{oscuro}"), img, TextureOptions::LINEAR);
    ui.ctx().data_mut(|d| d.insert_temp(id, t.clone()));
    Some(t)
}

/// Muestra la ilustración con `ancho` px lógicos (el PNG está a 2×). Si la ventana es angosta no ocupa espacio.
pub fn mostrar(ui: &mut Ui, p: &Pal, arte: Arte, ancho: f32) {
    if ui.available_width() < ancho * 0.6 {
        return;
    }
    if let Some(t) = textura(ui, arte, p.dark) {
        let [w, h] = t.size();
        let alto = ancho * h as f32 / w as f32;
        ui.add(egui::Image::new((t.id(), egui::vec2(ancho, alto))));
    }
}

/// Cabecera con la ilustración a la derecha: `contenido` ocupa el ancho que queda. En ventanas angostas la
/// ilustración se omite y el contenido usa todo el ancho.
pub fn con_ilustracion(ui: &mut Ui, p: &Pal, arte: Arte, ancho: f32, contenido: impl FnOnce(&mut Ui)) {
    let espacio = ui.available_width();
    if espacio < ancho * 3.2 {
        contenido(ui);
        return;
    }
    ui.horizontal_top(|ui| {
        ui.vertical(|ui| {
            ui.set_width(espacio - ancho - 16.0);
            contenido(ui);
        });
        mostrar(ui, p, arte, ancho);
    });
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn las_diez_ilustraciones_se_decodifican() {
        for a in Arte::TODAS {
            for oscuro in [false, true] {
                let img = decodificar(a.bytes(oscuro)).unwrap_or_else(|| panic!("{a:?} oscuro={oscuro}"));
                assert!(img.size[0] >= 300 && img.size[1] >= 200, "{a:?}: {:?}", img.size);
            }
        }
    }
}
