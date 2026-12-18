//! Informe de Residencia integrado al flujo de trabajo local de Flow Studio.

use crate::iconos::Icono;
use crate::theme::{self, Pal};
use crate::ui::{abrir_en_sistema, BackgroundJob};
use flow_residencia::{
    corrida::{self, Corrida, Fuentes, Insumos, Operador},
    duplicados::{self, FilaDuplicado},
    entrada::plantilla::Columna,
    salida::{self, Entrega, PerfilEntrega},
};
use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

#[derive(Clone, Copy, Default, PartialEq)]
enum Paso {
    #[default]
    Importar,
    Revisar,
    Exportar,
}

#[derive(Clone, Copy, Default, PartialEq)]
enum VistaRevision {
    #[default]
    Filas,
    Ordenes,
    Eliminados,
    Duplicados,
}

enum Resultado {
    Insumos(Arc<Insumos>),
    Revision(Arc<Corrida>, Vec<FilaDuplicado>),
    Entrega(Entrega),
}

#[derive(Default)]
pub(crate) struct ResidenciaVista {
    fuentes: Fuentes,
    paso: Paso,
    vista: VistaRevision,
    corte: String,
    confirmado: bool,
    insumos: Option<Arc<Insumos>>,
    revision: Option<Arc<Corrida>>,
    duplicados: Vec<FilaDuplicado>,
    perfil: PerfilEntrega,
    entrega: Option<Entrega>,
    tarea: Option<BackgroundJob<Result<Resultado, String>>>,
    cancelar: Option<Arc<AtomicBool>>,
    error: Option<String>,
}

fn nombre(ruta: &Path) -> String {
    ruta.file_name().map_or_else(
        || ruta.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}

fn elegir_libro(ui: &mut egui::Ui, etiqueta: &str, ruta: &mut Option<PathBuf>) -> bool {
    ui.horizontal_wrapped(|ui| {
        if ui.button(etiqueta).clicked() {
            if let Some(elegida) = rfd::FileDialog::new()
                .add_filter("Excel", &["xlsx", "xlsm", "xls"])
                .pick_file()
            {
                *ruta = Some(elegida);
                return true;
            }
        }
        if let Some(actual) = ruta {
            ui.label(nombre(actual))
                .on_hover_text(actual.display().to_string());
            if ui.small_button("Quitar").clicked() {
                *ruta = None;
                return true;
            }
        }
        false
    })
    .inner
}

#[derive(Default)]
struct Cobertura {
    verificadas: usize,
    parciales: usize,
    fallidas: usize,
    sin_lectura: usize,
}

impl Cobertura {
    fn contar(&mut self, estado: &str) {
        match estado {
            "COMPLETA" | "VACIA_COMPROBADA" => self.verificadas += 1,
            "PARCIAL" => self.parciales += 1,
            "FALLIDA" => self.fallidas += 1,
            _ => self.sin_lectura += 1,
        }
    }

    fn color(&self, p: &Pal) -> egui::Color32 {
        if self.fallidas > 0 {
            p.red
        } else if self.parciales > 0 || self.sin_lectura > 0 || self.verificadas == 0 {
            p.amber
        } else {
            p.green
        }
    }
}

impl ResidenciaVista {
    pub(crate) fn ejemplo(&mut self) {
        let resultado = (|| {
            let fuentes =
                flow_residencia::demo::preparar(&flow_residencia::demo::carpeta_temporal())?;
            let insumos = corrida::cargar(&fuentes)?;
            let fecha = insumos
                .importacion
                .fecha_paquete()
                .ok_or("Los paquetes de ejemplo no traen fecha de corte.")?;
            let revision = corrida::evaluar(&insumos, fecha.corte, &Operador::default())?;
            Ok::<_, String>((fuentes, insumos, revision))
        })();
        match resultado {
            Ok((fuentes, insumos, revision)) => {
                self.fuentes = fuentes;
                self.duplicados = duplicados::detectar(&revision);
                self.corte = revision.corte.format("%d-%m-%Y").to_string();
                self.insumos = Some(Arc::new(insumos));
                self.revision = Some(Arc::new(revision));
                self.confirmado = true;
                self.paso = Paso::Revisar;
                self.vista = VistaRevision::Duplicados;
            }
            Err(e) => self.error = Some(e),
        }
    }

    pub(crate) fn agregar_paquete(&mut self, ruta: PathBuf) -> Result<(), String> {
        if self.tarea.is_some() {
            return Err(
                "Espera a que termine la operación de Residencia antes de incorporar otro paquete."
                    .into(),
            );
        }
        if !self.fuentes.capturas.contains(&ruta) {
            self.fuentes.capturas.push(ruta);
            self.invalidar_fuentes();
        }
        self.paso = Paso::Importar;
        Ok(())
    }

    pub(crate) fn solicitar_cierre(&self) -> bool {
        if let Some(cancelar) = &self.cancelar {
            cancelar.store(true, Ordering::SeqCst);
            return false;
        }
        true
    }

    pub(crate) fn sondear(&mut self) {
        let Some(resultado) = self.tarea.as_mut().and_then(BackgroundJob::sondear) else {
            return;
        };
        self.tarea = None;
        self.cancelar = None;
        match resultado.and_then(|r| r) {
            Ok(Resultado::Insumos(insumos)) => {
                if let Some(fecha) = insumos.importacion.fecha_paquete() {
                    let propuesto = flow_residencia::entrada::waffle::Importacion::corte_propuesto(fecha.corte);
                    self.corte = propuesto.format("%d-%m-%Y").to_string();
                }
                self.insumos = Some(insumos);
            }
            Ok(Resultado::Revision(corrida, duplicados)) => {
                self.revision = Some(corrida);
                self.duplicados = duplicados;
                self.paso = Paso::Revisar;
            }
            Ok(Resultado::Entrega(entrega)) => self.entrega = Some(entrega),
            Err(e) => self.error = Some(e),
        }
    }

    fn invalidar_revision(&mut self) {
        self.revision = None;
        self.duplicados.clear();
        self.entrega = None;
        self.error = None;
    }

    fn invalidar_fuentes(&mut self) {
        self.insumos = None;
        self.confirmado = false;
        self.invalidar_revision();
    }

    pub(crate) fn mostrar(&mut self, ui: &mut egui::Ui, p: &Pal) {
        let paso_actual = &mut self.paso;
        crate::arte::con_ilustracion(ui, p, crate::arte::Arte::Residencia, 170.0, |ui| {
            theme::cabecera(ui, p, None, "Informe de Residencia", "Control mensual en tres pasos: importar, revisar y exportar. Todo queda en este equipo.");
            ui.horizontal_wrapped(|ui| {
                for (paso, etiqueta) in [
                    (Paso::Importar, "1 · Importar"),
                    (Paso::Revisar, "2 · Revisar"),
                    (Paso::Exportar, "3 · Exportar"),
                ] {
                    theme::segmented_tab(ui, paso_actual, paso, etiqueta, p);
                }
            });
        });
        if let Some(tarea) = &self.tarea {
            ui.horizontal_wrapped(|ui| {
                ui.spinner();
                ui.label(&tarea.estado);
                if let Some(cancelar) = &self.cancelar {
                    if ui
                        .add_enabled(
                            !cancelar.load(Ordering::SeqCst),
                            egui::Button::new("Cancelar exportación"),
                        )
                        .clicked()
                    {
                        cancelar.store(true, Ordering::SeqCst);
                    }
                }
            });
        }
        if let Some(error) = &self.error {
            ui.colored_label(p.red, error);
        }
        theme::card(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.add_enabled_ui(self.tarea.is_none(), |ui| match self.paso {
                Paso::Importar => self.importar(ui, p),
                Paso::Revisar => self.revisar(ui, p),
                Paso::Exportar => self.exportar(ui, p),
            });
        });
    }

    fn importar(&mut self, ui: &mut egui::Ui, p: &Pal) {
        let mut base =
            (!self.fuentes.base.as_os_str().is_empty()).then(|| self.fuentes.base.clone());
        if elegir_libro(ui, "Elegir base de Residencia…", &mut base) {
            self.fuentes.base = base.unwrap_or_default();
            self.invalidar_fuentes();
        }
        if ui.button("Añadir paquetes CSMP…").clicked() {
            if let Some(rutas) = rfd::FileDialog::new()
                .add_filter("Paquete CSMP", &["zip"])
                .pick_files()
            {
                for ruta in rutas {
                    let _ = self.agregar_paquete(ruta);
                }
            }
        }
        let mut quitar = None;
        for (i, ruta) in self.fuentes.capturas.iter().enumerate() {
            ui.push_id(i, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(nombre(ruta))
                        .on_hover_text(ruta.display().to_string());
                    if ui.small_button("Quitar paquete").clicked() {
                        quitar = Some(i);
                    }
                })
            });
        }
        if let Some(i) = quitar {
            self.fuentes.capturas.remove(i);
            self.invalidar_fuentes();
        }
        if elegir_libro(
            ui,
            "Elegir Control Residencia anterior (opcional)…",
            &mut self.fuentes.control_previo,
        ) {
            self.invalidar_fuentes();
        }
        ui.label(
            egui::RichText::new("Opcional: el Excel que exportó Residencia en el informe anterior (trae la hoja «Resumen»). No es la planilla base; si no lo tienes, déjalo vacío.")
                .small()
                .color(p.muted),
        );
        if !self.fuentes.base.as_os_str().is_empty()
            && theme::boton(ui, p, Icono::Visto, "Comprobar fuentes", theme::Estilo::Primario).clicked()
        {
            self.invalidar_fuentes();
            let fuentes = self.fuentes.clone();
            self.tarea = Some(BackgroundJob::iniciar(
                ui.ctx(),
                "Comprobando fuentes",
                move |_| {
                    corrida::cargar(&fuentes).map(|insumos| Resultado::Insumos(Arc::new(insumos)))
                },
            ));
        }
        let Some(insumos) = self.insumos.clone() else {
            return;
        };
        self.salud(ui, p, &insumos);
        for rechazado in &insumos.importacion.rechazadas {
            ui.colored_label(
                p.red,
                format!("{} · {}", rechazado.nombre, rechazado.motivo),
            );
        }
        if let Some(fecha) = insumos.importacion.fecha_paquete().filter(|f| f.distintas) {
            ui.colored_label(
                p.amber,
                format!(
                    "Los paquetes tienen fechas distintas. {}",
                    fecha.detalle.join(" · ")
                ),
            );
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("Fecha de corte");
            if ui
                .add(
                    egui::TextEdit::singleline(&mut self.corte)
                        .hint_text("DD-MM-AAAA")
                        .desired_width(115.0),
                )
                .changed()
            {
                self.confirmado = false;
                self.invalidar_revision();
            }
            if let Some(fecha) = insumos.importacion.fecha_paquete() {
                let propuesto = flow_residencia::entrada::waffle::Importacion::corte_propuesto(fecha.corte);
                if propuesto != fecha.corte {
                    ui.label(
                        egui::RichText::new(format!(
                            "Propuesto: último día del mes informado (captura del {}).",
                            fecha.corte.format("%d-%m-%Y")
                        ))
                        .small()
                        .color(p.muted),
                    );
                }
            }
            if ui
                .checkbox(&mut self.confirmado, "Confirmo el corte")
                .changed()
            {
                self.invalidar_revision();
            }
        });
        if let Some(corte) = flow_residencia::texto::fecha(&self.corte).filter(|_| self.confirmado)
        {
            if theme::boton(ui, p, Icono::Ojo, "Calcular vista previa", theme::Estilo::Primario).clicked() {
                self.invalidar_revision();
                self.tarea = Some(BackgroundJob::iniciar(
                    ui.ctx(),
                    "Calculando vista previa",
                    move |_| {
                        corrida::evaluar(&insumos, corte, &Operador::default()).map(|c| {
                            let duplicados = duplicados::detectar(&c);
                            Resultado::Revision(Arc::new(c), duplicados)
                        })
                    },
                ));
            }
        }
    }

    fn salud(&self, ui: &mut egui::Ui, p: &Pal, insumos: &Insumos) {
        theme::seccion(ui, p, "Cobertura de fuentes");
        for fuente in &insumos.importacion.fuentes {
            ui.label(egui::RichText::new(&fuente.nombre).strong());
            for (etiqueta, tabla, pantallas) in [
                ("Bitácoras", "bitacoras", &["bitacoras"][..]),
                (
                    "Historia de causa",
                    "historia_tramites",
                    &["historia_tramites"][..],
                ),
                (
                    "Histórico de protección",
                    "historico_proteccion",
                    &["historico_proteccion"][..],
                ),
                (
                    "Calendarios",
                    "calendarios",
                    &[
                        "calendario_ingreso",
                        "calendario_informes",
                        "calendario_medidas",
                    ][..],
                ),
            ] {
                let mut c = Cobertura::default();
                for consulta in fuente
                    .captura
                    .filas("consultas")
                    .filter(|q| pantallas.contains(&q.get("screen")))
                {
                    c.contar(consulta.get("coverage"));
                }
                let estado = fuente.captura.estado(tabla);
                let color = match estado {
                    "FALLIDA" => p.red,
                    "PARCIAL" | "NO_SOLICITADA" if c.fallidas == 0 => p.amber,
                    _ => c.color(p),
                };
                ui.colored_label(color, format!(
                    "{etiqueta} · {estado} · {} verificadas, {} parciales, {} fallidas, {} sin lectura",
                    c.verificadas, c.parciales, c.fallidas, c.sin_lectura,
                ));
            }
        }
    }

    fn revisar(&mut self, ui: &mut egui::Ui, p: &Pal) {
        let Some(c) = &self.revision else {
            ui.label("Importa las fuentes y calcula una vista previa.");
            return;
        };
        ui.horizontal_wrapped(|ui| {
            for (vista, etiqueta) in [
                (VistaRevision::Filas, "Filas"),
                (VistaRevision::Ordenes, "Órdenes"),
                (VistaRevision::Eliminados, "Eliminados"),
                (VistaRevision::Duplicados, "Duplicados"),
            ] {
                theme::segmented_tab(ui, &mut self.vista, vista, etiqueta, p);
            }
        });
        match self.vista {
            VistaRevision::Filas => {
                ui.label(format!(
                    "{} filas · {} alertas · {} registros pendientes de vínculo",
                    c.filas.len(),
                    c.alertas.len(),
                    c.pendientes.len()
                ));
                egui::CollapsingHeader::new("Alertas y pendientes").show(ui, |ui| {
                    for alerta in &c.alertas {
                        ui.colored_label(p.amber, &alerta.mensaje);
                    }
                    for pendiente in &c.pendientes {
                        ui.label(format!("{} · {}", pendiente.etiqueta, pendiente.motivo));
                    }
                    for gestion in &c.gestion {
                        ui.label(format!("{} · {}", gestion.categoria, gestion.detalle));
                    }
                });
                egui::ScrollArea::vertical()
                    .id_salt("filas residencia")
                    .max_height(450.0)
                    .show_rows(ui, 22.0, c.filas.len(), |ui, rango| {
                        for f in &c.filas[rango] {
                            let rit = f
                                .valores
                                .get(&Columna::Rit)
                                .map_or_else(String::new, |v| v.texto());
                            ui.label(format!(
                                "{} · fila {} · {rit} · {}",
                                f.estado.titulo(),
                                f.fila,
                                f.etiqueta
                            ));
                        }
                    });
            }
            VistaRevision::Ordenes => {
                if let Some((ordenes, _)) = &c.ordenes {
                    egui::ScrollArea::vertical()
                        .id_salt("órdenes residencia")
                        .max_height(450.0)
                        .show_rows(ui, 22.0, ordenes.filas.len(), |ui, rango| {
                            for fila in &ordenes.filas[rango] {
                                ui.label(
                                    fila.iter()
                                        .map(|v| v.texto())
                                        .collect::<Vec<_>>()
                                        .join(" · "),
                                );
                            }
                        });
                } else {
                    ui.label("Las fuentes no incluyen un listado de órdenes.");
                }
            }
            VistaRevision::Eliminados => {
                ui.label(format!(
                    "{} filas excluidas del informe",
                    c.eliminados.len()
                ));
                for f in &c.eliminados {
                    ui.label(format!(
                        "{} · fila {} · {}",
                        f.hoja_origen, f.fila_base, f.motivo
                    ));
                }
            }
            VistaRevision::Duplicados => {
                let (grupos, filas) = duplicados::resumen(&self.duplicados);
                ui.label(format!("{grupos} grupos · {filas} filas"));
                egui::ScrollArea::vertical()
                    .id_salt("duplicados residencia")
                    .max_height(450.0)
                    .show_rows(ui, 22.0, filas, |ui, rango| {
                        for f in &self.duplicados[rango] {
                            ui.add(
                                egui::Label::new(format!(
                                    "{} · {} · {} · {} fila {} · {} · {} · {}",
                                    f.grupo_id,
                                    f.criterio,
                                    f.alcance,
                                    f.hoja,
                                    f.fila,
                                    f.rit,
                                    f.rut,
                                    f.nombre
                                ))
                                .truncate(),
                            )
                            .on_hover_text(&f.observacion);
                        }
                    });
            }
        }
    }

    fn exportar(&mut self, ui: &mut egui::Ui, p: &Pal) {
        let (Some(insumos), Some(corrida)) = (self.insumos.clone(), self.revision.clone()) else {
            ui.label("Calcula y revisa la vista previa antes de exportar.");
            return;
        };
        ui.label(format!(
            "Fecha de corte confirmada · {}",
            corrida.corte.format("%d-%m-%Y")
        ));
        ui.radio_value(
            &mut self.perfil,
            PerfilEntrega::RevisionInterna,
            "Revisión interna",
        );
        ui.radio_value(
            &mut self.perfil,
            PerfilEntrega::EnvioLimpio,
            "Envío institucional limpio",
        );
        ui.label(match self.perfil {
            PerfilEntrega::RevisionInterna => "El Informe y el Control incluyen la hoja Duplicados.",
            PerfilEntrega::EnvioLimpio => "El Informe conserva sus tres hojas institucionales. Duplicados queda en el Control.",
        });
        let tiene_auxiliares = corrida.ordenes.is_some() && corrida.catalogo.is_some();
        if !tiene_auxiliares {
            ui.colored_label(
                p.amber,
                "Agrega una base o un control anterior que incluya órdenes y el catálogo de cupos.",
            );
        }
        if !cfg!(windows) {
            ui.colored_label(
                p.amber,
                "La exportación preservada requiere Excel de escritorio en Windows.",
            );
        }
        if ui
            .add_enabled(
                cfg!(windows) && tiene_auxiliares,
                egui::Button::new("Exportar Informe y Control…"),
            )
            .clicked()
        {
            if let Some(destino) = rfd::FileDialog::new().pick_folder() {
                let perfil = self.perfil;
                let cancelar = Arc::new(AtomicBool::new(false));
                self.cancelar = Some(Arc::clone(&cancelar));
                self.error = None;
                self.entrega = None;
                self.tarea = Some(BackgroundJob::iniciar(
                    ui.ctx(),
                    "Preparando exportación",
                    move |avance| {
                        let opciones = salida::Opciones {
                            cancelar,
                            perfil,
                            progreso: Some(Box::new(move |etapa| avance.emitir(etapa.titulo()))),
                        };
                        salida::exportar(
                            &insumos,
                            &corrida,
                            Some(corrida.corte),
                            &destino,
                            &opciones,
                        )
                        .map(Resultado::Entrega)
                    },
                ));
            }
        }
        if let Some(entrega) = &self.entrega {
            ui.colored_label(p.green, "Informe y Control exportados");
            if ui.button("Abrir carpeta de entrega").clicked() {
                abrir_en_sistema(&entrega.carpeta);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{kittest::Queryable, Harness};
    use flow_residencia::valor::Valor;

    #[test]
    fn residencia_muestra_duplicados_y_distingue_lecturas_fallidas() {
        let p = theme::pal(false);
        let mut c = Cobertura::default();
        c.contar("VACIA_COMPROBADA");
        assert_eq!(c.color(&p), p.green);
        c.contar("PARCIAL");
        assert_eq!(c.color(&p), p.amber);
        c.contar("FALLIDA");
        assert_eq!(c.color(&p), p.red);
        assert_eq!((c.verificadas, c.parciales, c.fallidas), (1, 1, 1));

        let mut vista = ResidenciaVista::default();
        vista.ejemplo();
        let c = Arc::get_mut(
            vista
                .revision
                .as_mut()
                .expect("carga y evaluación del ejemplo"),
        )
        .unwrap();
        let mut a = c.filas[0].clone();
        a.valores.insert(
            Columna::Nombre,
            Valor::Texto("Nombre Duplicado Ficticio".into()),
        );
        a.valores
            .insert(Columna::Rut, Valor::Texto("11111111-1".into()));
        let mut b = a.clone();
        b.fila += 1;
        c.filas = vec![a, b];
        vista.duplicados = duplicados::detectar(c);
        assert_eq!(duplicados::resumen(&vista.duplicados), (1, 2));
        let mut h = Harness::builder()
            .with_size(egui::vec2(1200.0, 800.0))
            .build_ui_state(
                move |ui, vista: &mut ResidenciaVista| vista.mostrar(ui, &p),
                vista,
            );
        h.run();
        assert!(h.query_by_label("1 grupos · 2 filas").is_some());
        h.get_by_label("3 · Exportar").click();
        h.run();
        h.get_by_label("Envío institucional limpio").click();
        h.run();
        assert!(h.query_by_label("El Informe conserva sus tres hojas institucionales. Duplicados queda en el Control.").is_some());
    }
}
