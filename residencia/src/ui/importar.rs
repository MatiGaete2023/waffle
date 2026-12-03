//! Paso 1: elegir fuentes, ver su alcance y confirmar el corte.

use super::theme::Pal;
use super::{dmy, nombre, App, Resultado};
use crate::corrida::Origen;
use crate::entrada::legado;
use crate::entrada::plantilla::Columna;
use egui::{Context, RichText, Ui};
use std::collections::BTreeMap;

const EXCEL: [&str; 3] = ["xlsx", "xlsm", "xls"];

fn elegir_libro(titulo: &str) -> Option<std::path::PathBuf> {
    rfd::FileDialog::new().set_title(titulo).add_filter("Excel", &EXCEL).pick_file()
}

impl App {
    pub(super) fn vista_importar(&mut self, ctx: &Context, p: &Pal) {
        // Los botones de avance quedan siempre a la vista, aunque la lista de lo cargado sea larga.
        egui::TopBottomPanel::bottom("acciones_importar").show(ctx, |ui| {
            ui.add_space(4.0);
            ui.add_enabled_ui(!self.ocupado(), |ui| {
                ui.horizontal(|ui| {
                    let listo = !self.fuentes.base.as_os_str().is_empty() && (!self.fuentes.capturas.is_empty() || self.fuentes.legado.is_some());
                    if ui.add_enabled(listo, egui::Button::new("Cargar y comprobar")).clicked() {
                        self.cargar(ctx);
                    }
                    if ui.add_enabled(self.insumos.is_some(), egui::Button::new("Calcular vista previa")).clicked() {
                        self.evaluar();
                    }
                });
            });
            ui.add_space(4.0);
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                ui.add_enabled_ui(!self.ocupado(), |ui| {
                    self.fuentes_elegidas(ui, ctx, p);
                    if self.insumos.is_some() {
                        self.confirmar_corte(ui, p);
                        self.alcance(ui, p);
                    }
                });
            });
        });
    }

    fn fuentes_elegidas(&mut self, ui: &mut Ui, ctx: &Context, p: &Pal) {
        ui.horizontal(|ui| {
            if ui.button("Cargar demostración ficticia").clicked() {
                match crate::demo::preparar(&crate::demo::carpeta_temporal()) {
                    Ok(f) => {
                        self.usar_fuentes(f);
                        self.cargar(ctx);
                    }
                    Err(e) => self.error = Some(e),
                }
            }
            ui.label(RichText::new("Prueba el recorrido completo sin datos reales.").color(p.muted));
        });
        ui.separator();
        let mut cambio = false;
        ui.heading("Planilla base");
        ui.horizontal(|ui| {
            if ui.button("Elegir planilla base…").clicked() {
                if let Some(r) = elegir_libro("Planilla de Residencia (base)") {
                    self.fuentes.base = r;
                    cambio = true;
                }
            }
            ui.label(if self.fuentes.base.as_os_str().is_empty() { "Sin elegir".into() } else { nombre(&self.fuentes.base) });
        });
        ui.horizontal(|ui| {
            if ui.button("Elegir control del mes anterior…").clicked() {
                if let Some(r) = elegir_libro("Control de la entrega anterior") {
                    self.fuentes.control_previo = Some(r);
                    cambio = true;
                }
            }
            match &self.fuentes.control_previo {
                Some(r) => {
                    ui.label(nombre(r));
                    if ui.button("Retirar control").clicked() {
                        self.fuentes.control_previo = None;
                        cambio = true;
                    }
                }
                None => {
                    ui.label(RichText::new("Opcional el primer mes; necesario desde el segundo.").color(p.muted));
                }
            }
        });
        ui.add_space(8.0);
        ui.heading("Paquetes de Waffle (entrada principal)");
        if ui.button("Agregar paquetes…").clicked() {
            if let Some(rutas) = rfd::FileDialog::new().set_title("Paquetes Captura_CSMP").add_filter("ZIP", &["zip"]).pick_files() {
                for r in rutas {
                    if !self.fuentes.capturas.contains(&r) {
                        self.fuentes.capturas.push(r);
                        cambio = true;
                    }
                }
            }
        }
        let mut retirar = None;
        for (i, r) in self.fuentes.capturas.iter().enumerate() {
            ui.horizontal(|ui| {
                if ui.button("Retirar").on_hover_text(r.display().to_string()).clicked() {
                    retirar = Some(i);
                }
                ui.label(nombre(r));
            });
        }
        ui.add_space(8.0);
        ui.heading("O bien: exportaciones Excel (circuito anterior)");
        ui.horizontal(|ui| {
            if ui.button("Carpeta de exportaciones META4…").clicked() {
                if let Some(r) = rfd::FileDialog::new().set_title("Carpeta con las exportaciones").pick_folder() {
                    self.fuentes.legado = Some(r);
                    cambio = true;
                }
            }
            if ui.button("Consolidado ya generado…").clicked() {
                if let Some(r) = elegir_libro("Registros consolidados") {
                    self.fuentes.legado = Some(r);
                    cambio = true;
                }
            }
            if let Some(r) = self.fuentes.legado.clone() {
                ui.label(nombre(&r));
                if ui.button("Retirar Excel").clicked() {
                    self.fuentes.legado = None;
                    cambio = true;
                }
            }
        });
        ui.collapsing("Solo consolidar archivos Excel", |ui| {
            ui.label("Recorre una carpeta y genera «Registros consolidados.xlsx» sin tocar la planilla.");
            ui.horizontal(|ui| {
                for (boton, guardar) in [("Simular consolidación…", false), ("Consolidar y guardar…", true)] {
                    if ui.button(boton).clicked() {
                        if let Some(dir) = rfd::FileDialog::new().set_title("Carpeta de exportaciones").pick_folder() {
                            self.consolidar(ctx, dir, guardar);
                        }
                    }
                }
            });
        });
        if let Some(i) = retirar {
            self.retirar_captura(i);
        }
        if cambio {
            self.invalidar_fuentes();
        }
    }

    fn consolidar(&mut self, ctx: &Context, dir: std::path::PathBuf, guardar: bool) {
        self.lanzar(ctx, "Consolidando exportaciones", move |_, _| {
            Resultado::Consolidado(legado::consolidar(&dir).map_err(|e| e.join("\n")).and_then(|c| {
                let resumen = format!(
                    "{} archivos · Espera {} · Cumplimiento {} · pares duplicados {}",
                    c.archivos.len(),
                    c.espera.len(),
                    c.cumplimiento.len(),
                    c.grupos_duplicados
                );
                if guardar {
                    legado::guardar(&c, &dir).map(|r| format!("{resumen} · guardado en {}", r.display()))
                } else {
                    Ok(format!("Simulación (no se escribió nada): {resumen}"))
                }
            }))
        });
    }

    fn alcance(&mut self, ui: &mut Ui, p: &Pal) {
        let Some(insumos) = &self.insumos else { return };
        ui.separator();
        ui.heading("Lo que se cargó");
        for h in &insumos.base.hojas {
            ui.label(format!("{}: {} registros (encabezado en la fila {})", h.nombre, h.filas.len(), h.fila_encabezado));
            let columnas = [Columna::Nacimiento, Columna::Edad, Columna::Orden, Columna::FichaIndividual, Columna::Ambulatoria, Columna::Revision];
            let mapa = columnas.iter().map(|&c| format!("{}: columna {}", c.titulo(), h.letra(c).unwrap_or_else(|| "NO ENCONTRADA".into()))).collect::<Vec<_>>();
            ui.label(RichText::new(format!("   {}", mapa.join(" · "))).color(p.muted));
            if !h.faltantes().is_empty() {
                let faltan = h.faltantes().iter().map(|c| c.titulo()).collect::<Vec<_>>().join(", ");
                ui.label(RichText::new(format!("   Atención: no se reconocen {faltan}; esas columnas no se escribirán.")).color(p.amber));
            }
            if !h.desconocidas.is_empty() {
                ui.label(RichText::new(format!("   Se conservan sin cambios: {}", h.desconocidas.join(", "))).color(p.muted));
            }
        }
        if let Some(l) = &insumos.legado {
            for a in &l.archivos {
                ui.label(a);
            }
        }
        for fuente in &insumos.importacion.fuentes {
            // Contar cada registro una sola vez antes de agrupar las consultas.
            let mut filas_por_consulta = BTreeMap::new();
            for tabla in ["registros", "bitacoras", "historia_tramites", "historico_proteccion"] {
                for fila in fuente.captura.filas(tabla) {
                    *filas_por_consulta.entry(fila.get("query_id")).or_insert(0) += 1;
                }
            }
            let mut grupos: BTreeMap<(String, String, String, String), (usize, usize)> = BTreeMap::new();
            let mut por_pantalla: BTreeMap<String, usize> = BTreeMap::new();
            for q in fuente.captura.filas("consultas") {
                let id = q.get("query_id");
                let filas = filas_por_consulta.get(id).copied().unwrap_or_default();
                let e = grupos
                    .entry((q.get("screen").into(), q.get("tab").into(), q.get("court_name").into(), q.get("coverage").into()))
                    .or_default();
                e.0 += 1;
                e.1 += filas;
                *por_pantalla.entry(q.get("screen").into()).or_default() += 1;
            }
            let resumen = por_pantalla.iter().map(|(p, n)| format!("{p}: {n} consultas")).collect::<Vec<_>>().join(" · ");
            ui.label(format!("{} · contrato {} · {resumen}", fuente.nombre, fuente.captura.manifiesto.schema_version));
            egui::CollapsingHeader::new(format!("Ver detalle de {}", fuente.nombre)).id_salt(&fuente.nombre).default_open(false).show(ui, |ui| {
                egui::Grid::new(&fuente.nombre).striped(true).num_columns(6).show(ui, |ui| {
                    for t in ["Pantalla", "Estado", "Tribunal", "Cobertura", "Consultas", "Filas"] {
                        ui.strong(t);
                    }
                    ui.end_row();
                    for ((pantalla, estado, tribunal, cobertura), (n, filas)) in &grupos {
                        for v in [pantalla, estado, tribunal, cobertura, &n.to_string(), &filas.to_string()] {
                            ui.label(v);
                        }
                        ui.end_row();
                    }
                });
            });
            let mut incidencias: BTreeMap<(&str, &str), usize> = BTreeMap::new();
            for i in fuente.captura.filas("incidencias") {
                *incidencias.entry((i.get("code"), i.get("message"))).or_default() += 1;
            }
            if !incidencias.is_empty() {
                let cantidad: usize = incidencias.values().sum();
                egui::CollapsingHeader::new(format!("{cantidad} advertencias en {}", fuente.nombre))
                    .id_salt(("incidencias", &fuente.nombre))
                    .show(ui, |ui| {
                        for ((codigo, mensaje), n) in incidencias {
                            ui.label(RichText::new(format!("{codigo} ({n}): {mensaje}")).color(p.amber));
                        }
                    });
            }
        }
        for (repetido, conservado) in &insumos.importacion.repetidas {
            ui.label(RichText::new(format!("{repetido} es una copia de {conservado}: se cuenta una vez.")).color(p.amber));
        }
    }

    fn confirmar_corte(&mut self, ui: &mut Ui, p: &Pal) {
        let Some(insumos) = &self.insumos else { return };
        let paquete = insumos.importacion.fecha_paquete();
        let hay_previo = insumos.previo.is_some();
        ui.separator();
        ui.heading("Fecha de corte");
        match paquete {
            Some(f) => {
                ui.label(RichText::new(format!("Corte: {} (fecha del paquete).", dmy(f.corte))).strong());
                if f.distintas {
                    ui.label(RichText::new(format!(
                        "Atención: hay capturas de fechas distintas; se usa la más reciente. Lo capturado antes puede quedar como cobertura incompleta (se conserva el valor y se avisa).
{}",
                        f.detalle.join("
")
                    )).color(p.amber));
                }
            }
            None => {
                ui.label("Las exportaciones Excel no declaran una fecha: escríbela y confírmala.");
                let mut texto = self.corte.clone();
                ui.horizontal(|ui| {
                    ui.label("Corte (DD-MM-AAAA):");
                    ui.add(egui::TextEdit::singleline(&mut texto).desired_width(110.0));
                });
                self.cambiar_corte(&texto);
                let valida = self.fecha_corte().is_some();
                let mut marcado = self.confirmado;
                if ui.add_enabled(valida, egui::Checkbox::new(&mut marcado, "Confirmo el corte")).changed() {
                    self.confirmado = marcado;
                    self.invalidar_vista();
                }
            }
        }
        if hay_previo {
            ui.horizontal(|ui| {
                ui.label("Si las hojas auxiliares difieren entre base y control, conservar:");
                let antes = self.operador.auxiliares;
                ui.selectable_value(&mut self.operador.auxiliares, Some(Origen::Base), "Las de la base");
                ui.selectable_value(&mut self.operador.auxiliares, Some(Origen::Control), "Las del control");
                if antes != self.operador.auxiliares {
                    self.invalidar_vista();
                }
            });
        }
        ui.separator();
        self.barra_salud_paquetes(ui, p);
    }
}
