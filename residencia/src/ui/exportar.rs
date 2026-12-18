//! Paso 3: resumen confirmado, destino y publicación del par.

use super::theme::Pal;
use super::{dmy, App, Paso, Resultado};
use crate::entrada::plantilla::Columna;
use crate::salida::{self, Opciones};
use egui::{Context, RichText};

impl App {
    pub(super) fn vista_exportar(&mut self, ctx: &Context, p: &Pal) {
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                let Some(c) = &self.corrida else {
                    ui.label("No hay vista previa calculada. Confirma el corte en «1 · Importar».");
                    ui.add_enabled(false, egui::Button::new("Exportar los dos libros"));
                    return;
                };
                ui.heading(format!("Corte: {}", dmy(c.corte)));
                ui.add_space(6.0);
                egui::Grid::new("conteos").striped(true).show(ui, |ui| {
                    for t in ["Hoja", "Base", "Altas", "Entran", "Salen", "Elim.", "Final"] {
                        ui.strong(t);
                    }
                    ui.end_row();
                    for r in &c.recuentos {
                        ui.label(r.estado.titulo());
                        for n in [r.base, r.altas, r.entrantes, r.salientes, r.eliminadas, r.finales] {
                            ui.label(n.to_string());
                        }
                        ui.end_row();
                    }
                });
                ui.add_space(6.0);
                let campos: Vec<String> = ["H", "I", "N", "R", "Q", "V", "W"]
                    .iter()
                    .map(|campo| format!("{campo}: {}", c.decisiones.iter().filter(|d| d.campo == *campo && d.resultado.cambia()).count()))
                    .collect();
                ui.label(format!("Celdas modificadas · {}", campos.join(" · ")));
                let con_si = c.filas.iter().filter(|f| f.valores.get(&Columna::Orden).is_some_and(|v| crate::texto::normalizar(&v.texto()) == "SI")).count();
                let n_ordenes = c.ordenes.as_ref().map_or(0, |(a, _)| a.filas.len().saturating_sub(1));
                ui.label(format!(
                    "Filas con SI en orden de búsqueda: {con_si} · NNA con Orden de Busqueda: {n_ordenes} · Registros Eliminados: {} · Alertas gestión: {} · Ajustes manuales: {}",
                    c.eliminados.len(),
                    c.gestion.len(),
                    self.operador.ajustes.len()
                ));
                ui.label(
                    RichText::new(format!(
                        "Pendientes: {} alertas y {} registros sin vincular. Exportar no resuelve ninguna: quedan en el control.",
                        c.alertas.len(),
                        c.pendientes.len()
                    ))
                    .color(p.amber),
                );
                ui.add_space(6.0);
                ui.strong("Perfil del libro operativo");
                ui.radio_value(
                    &mut self.perfil,
                    crate::salida::PerfilEntrega::RevisionInterna,
                    "Revisión interna (incluye Registros Eliminados, Resumen y columna REGLA ALERTA COLOR)",
                );
                ui.radio_value(
                    &mut self.perfil,
                    crate::salida::PerfilEntrega::EnvioLimpio,
                    "Envío institucional limpio (solo CUMPLIMIENTO, ESPERA y NNA con Orden de Busqueda)",
                );
                ui.separator();
                ui.add_enabled_ui(!self.ocupado(), |ui| {
                    ui.horizontal(|ui| {
                        if ui.button("Elegir carpeta de destino…").clicked() {
                            if let Some(d) = rfd::FileDialog::new().set_title("Carpeta donde publicar la entrega").pick_folder() {
                                self.destino = Some(d);
                            }
                        }
                        ui.label(self.destino.as_ref().map_or_else(
                            || "Sin elegir: se usará la carpeta de la base.".to_owned(),
                            |d| d.display().to_string(),
                        ));
                    });
                    ui.label("Se crean «Informe Residencia AAAAMMDD» (CUMPLIMIENTO, ESPERA, NNA con Orden de Busqueda y Resumen) y «Control Residencia AAAAMMDD» en una carpeta nueva. Requiere Excel de escritorio.");
                    if ui.add_enabled(self.confirmado, egui::Button::new("Exportar los dos libros")).clicked() {
                        self.exportar(ctx);
                    }
                });
                if let Some(e) = &self.entrega {
                    ui.separator();
                    ui.label(RichText::new("Entrega publicada").strong().color(p.green));
                    ui.label(format!("Operativo: {}", e.operativo.display()));
                    ui.label(format!("Control: {}", e.control.display()));
                    ui.label(RichText::new(&e.detalle).color(p.muted));
                    if ui.button("Abrir carpeta").clicked() {
                        let _ = std::process::Command::new("explorer.exe").arg(&e.carpeta).spawn();
                    }
                }
                if ui.button("Volver a Revisar").clicked() {
                    self.paso = Paso::Revisar;
                }
            });
        });
    }

    fn exportar(&mut self, ctx: &Context) {
        self.entrega = None;
        let (Some(insumos), Some(corrida)) = (&self.insumos, &self.corrida) else { return };
        let destino = self
            .destino
            .clone()
            .or_else(|| insumos.base.ruta.parent().map(|p| p.to_path_buf()))
            .unwrap_or_default();
        let fuentes = insumos.fuentes.clone();
        let huella = insumos.huella_base.clone();
        let corte = corrida.corte;
        let operador = self.operador.clone();
        let confirmado = self.fecha_corte().filter(|_| self.confirmado);
        let perfil = self.perfil;
        self.lanzar(ctx, "Exportando", move |avance, cancelar| {
            Resultado::Exportado((|| {
                // Se vuelve a leer: lo exportado corresponde a los archivos tal como están ahora.
                let insumos = crate::corrida::cargar(&fuentes)?;
                if insumos.huella_base != huella {
                    return Err("La base cambió después de la vista previa. Vuelve a Importar.".into());
                }
                let c = crate::corrida::evaluar(&insumos, corte, &operador)?;
                let opciones = Opciones {
                    cancelar,
                    progreso: Some(Box::new(move |etapa| avance(etapa.titulo().to_owned()))),
                    perfil,
                };
                salida::exportar(&insumos, &c, confirmado, &destino, &opciones)
            })())
        });
    }
}
