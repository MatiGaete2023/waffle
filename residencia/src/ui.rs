//! Interfaz de tres pasos (plan §6.2): Importar, Revisar y Exportar.

mod exportar;
mod importar;
mod revisar;

#[path = "../../app/src/theme.rs"]
#[allow(dead_code)]
mod theme;

use crate::corrida::{self, Corrida, Fuentes, Insumos, Operador};
use crate::decision::Accion;
use crate::entrada::plantilla::Estado;
use crate::salida::Entrega;
use chrono::NaiveDate;
use egui::{Context, Key, RichText};
use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Paso {
    #[default]
    Importar,
    Revisar,
    Exportar,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Filtro {
    #[default]
    Todas,
    Altas,
    Traslados,
    ConCambios,
    ConAlertas,
    OrdenVigente,
    CierrePorRevisar,
    SinAntecedentes,
    SoloInforme,
}

impl Filtro {
    pub const TODOS: [Filtro; 9] = [
        Filtro::Todas, Filtro::Altas, Filtro::Traslados, Filtro::ConCambios, Filtro::ConAlertas, Filtro::OrdenVigente,
        Filtro::CierrePorRevisar, Filtro::SinAntecedentes, Filtro::SoloInforme,
    ];

    pub fn titulo(self) -> &'static str {
        match self {
            Filtro::Todas => "Todas",
            Filtro::Altas => "Altas",
            Filtro::Traslados => "Traslados",
            Filtro::ConCambios => "Con cambios",
            Filtro::ConAlertas => "Con alertas",
            Filtro::OrdenVigente => "Orden vigente",
            Filtro::CierrePorRevisar => "Orden por revisar",
            Filtro::SinAntecedentes => "Consulta incompleta",
            Filtro::SoloInforme => "Solo en informe",
        }
    }
}

enum Resultado {
    Cargado(Box<Result<Insumos, String>>),
    Exportado(Result<Entrega, String>),
    Consolidado(Result<String, String>),
}

struct Tarea {
    texto: String,
    canal: Receiver<Mensaje>,
    cancelar: Arc<AtomicBool>,
}

type Avisar = Box<dyn Fn(String) + Send>;

enum Mensaje {
    Avance(String),
    Fin(Resultado),
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct FilaIndice {
    pub cambia: bool,
    pub con_alerta: bool,
    pub q_revisar: bool,
    pub incompleta: bool,
}

#[derive(Default)]
struct Revision {
    filtro: Filtro,
    hoja: Option<crate::entrada::plantilla::Estado>,
    texto: String,
    seleccion: usize,
    desplazar: bool,
    autor: String,
    antecedente: String,
    candidata: Option<(String, usize)>,
    indice: BTreeMap<(Estado, u32), FilaIndice>,
}

fn indexar_revision(c: &Corrida) -> BTreeMap<(Estado, u32), FilaIndice> {
    let mut indice: BTreeMap<(Estado, u32), FilaIndice> = BTreeMap::new();
    for d in &c.decisiones {
        let e = indice.entry(d.destino).or_default();
        e.cambia |= d.resultado.cambia();
        e.q_revisar |= d.campo == "Q" && d.resultado.accion == Accion::Revisar;
        if matches!(d.campo.as_str(), "Q" | "V" | "W")
            && (d.resultado.cobertura.contains("insuficiente")
                || d.resultado.motivo.contains("Ninguna fuente")
                || d.resultado.motivo.contains("no está completa")
                || d.resultado.alertas.iter().any(|a| a.contains("cobertura")))
        {
            e.incompleta = true;
        }
    }
    for a in &c.alertas {
        if let Some(destino) = a.destino {
            indice.entry(destino).or_default().con_alerta = true;
        }
    }
    indice
}

#[derive(Default)]
pub struct App {
    paso: Paso,
    fuentes: Fuentes,
    insumos: Option<Box<Insumos>>,
    corte: String,
    confirmado: bool,
    operador: Operador,
    corrida: Option<Box<Corrida>>,
    error: Option<String>,
    aviso: Option<String>,
    tarea: Option<Tarea>,
    revision: Revision,
    destino: Option<PathBuf>,
    entrega: Option<Entrega>,
    oscuro: bool,
}

fn nombre(ruta: &std::path::Path) -> String {
    ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| ruta.display().to_string())
}

fn dmy(d: NaiveDate) -> String {
    d.format("%d-%m-%Y").to_string()
}

impl App {
    // ── Estado observable (interfaz y pruebas) ──────────────────────────────
    pub fn paso(&self) -> Paso {
        self.paso
    }
    pub fn ocupado(&self) -> bool {
        self.tarea.is_some()
    }
    pub fn cargado(&self) -> bool {
        self.insumos.is_some()
    }
    pub fn error(&self) -> Option<&str> {
        self.error.as_deref()
    }
    pub fn corte_texto(&self) -> &str {
        &self.corte
    }
    pub fn confirmado(&self) -> bool {
        self.confirmado
    }
    pub fn corrida(&self) -> Option<&Corrida> {
        self.corrida.as_deref()
    }
    pub fn seleccion(&self) -> usize {
        self.revision.seleccion
    }
    pub fn entrega(&self) -> Option<&Entrega> {
        self.entrega.as_ref()
    }

    pub fn fecha_corte(&self) -> Option<NaiveDate> {
        crate::texto::fecha(&self.corte)
    }

    /// Salta a un paso (capturas de pantalla y automatización).
    pub fn ir(&mut self, paso: Paso) {
        self.paso = paso;
    }

    /// Confirma el corte mostrado y calcula la vista previa.
    pub fn confirmar_y_calcular(&mut self) {
        self.confirmado = self.fecha_corte().is_some();
        self.evaluar();
    }

    // ── Cambios que invalidan resultados ────────────────────────────────────
    fn invalidar_vista(&mut self) {
        self.corrida = None;
        self.entrega = None;
        self.revision.indice.clear();
    }

    fn invalidar_fuentes(&mut self) {
        self.insumos = None;
        self.confirmado = false;
        self.corte.clear();
        self.operador = Operador::default();
        self.revision = Revision::default();
        self.error = None;
        self.invalidar_vista();
    }

    /// Solo sin paquetes: con ellos la fecha de corte no se edita.
    pub fn cambiar_corte(&mut self, texto: &str) {
        let de_paquete = self.insumos.as_ref().is_some_and(|i| i.importacion.fecha_paquete().is_some());
        if !de_paquete && self.corte != texto {
            self.corte = texto.into();
            self.confirmado = false;
            self.invalidar_vista();
        }
    }

    pub fn retirar_captura(&mut self, i: usize) {
        if i < self.fuentes.capturas.len() {
            self.fuentes.capturas.remove(i);
            self.invalidar_fuentes();
        }
    }

    pub fn filtrar_texto(&mut self, texto: &str) {
        self.revision.texto = texto.into();
        self.revision.seleccion = 0;
    }

    pub fn usar_fuentes(&mut self, fuentes: Fuentes) {
        self.fuentes = fuentes;
        self.invalidar_fuentes();
    }

    // ── Tareas en segundo plano ─────────────────────────────────────────────
    fn lanzar(
        &mut self,
        ctx: &Context,
        texto: &str,
        trabajo: impl FnOnce(Avisar, Arc<AtomicBool>) -> Resultado + Send + 'static,
    ) {
        let (emisor, canal) = std::sync::mpsc::channel();
        let cancelar = Arc::new(AtomicBool::new(false));
        let marca = cancelar.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let (avisos, repintar) = (emisor.clone(), ctx.clone());
            let avance: Avisar = Box::new(move |s| {
                let _ = avisos.send(Mensaje::Avance(s));
                repintar.request_repaint();
            });
            let fin = trabajo(avance, marca);
            let _ = emisor.send(Mensaje::Fin(fin));
            ctx.request_repaint();
        });
        self.error = None;
        self.aviso = None;
        self.tarea = Some(Tarea { texto: texto.into(), canal, cancelar });
    }

    pub fn cargar(&mut self, ctx: &Context) {
        self.invalidar_fuentes();
        let fuentes = self.fuentes.clone();
        self.lanzar(ctx, "Leyendo y comprobando las fuentes", move |_, _| Resultado::Cargado(Box::new(corrida::cargar(&fuentes))));
    }

    fn recibir(&mut self) {
        loop {
            let Some(tarea) = &mut self.tarea else { return };
            match tarea.canal.try_recv() {
                Ok(Mensaje::Avance(s)) => tarea.texto = s,
                Ok(Mensaje::Fin(r)) => {
                    self.tarea = None;
                    match r {
                        Resultado::Cargado(r) => match *r {
                            Ok(insumos) => {
                                // Con paquetes el corte es su fecha; sin ellos se escribe y se confirma.
                                match insumos.importacion.fecha_paquete() {
                                    Some(f) => {
                                        self.corte = dmy(f.corte);
                                        self.confirmado = true;
                                    }
                                    None => self.corte.clear(),
                                }
                                self.insumos = Some(Box::new(insumos));
                            }
                            Err(e) => self.error = Some(e),
                        },
                        Resultado::Exportado(r) => match r {
                            Ok(e) => self.entrega = Some(e),
                            Err(e) => self.error = Some(e),
                        },
                        Resultado::Consolidado(r) => match r {
                            Ok(s) => self.aviso = Some(s),
                            Err(e) => self.error = Some(e),
                        },
                    }
                }
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    self.tarea = None;
                    self.error = Some("La tarea terminó de forma inesperada. No se publicó ningún archivo parcial.".into());
                }
            }
        }
    }

    fn evaluar(&mut self) {
        self.invalidar_vista();
        self.error = None;
        let Some(insumos) = &self.insumos else { return };
        let Some(corte) = crate::texto::fecha(&self.corte) else {
            self.error = Some("Escribe la fecha de corte como DD-MM-AAAA.".into());
            return;
        };
        if !self.confirmado {
            self.error = Some("Marca «Confirmo el corte» para calcular la vista previa.".into());
            return;
        }
        match corrida::evaluar(insumos, corte, &self.operador) {
            Ok(c) => {
                self.revision.seleccion = self.revision.seleccion.min(c.filas.len().saturating_sub(1));
                self.revision.indice = indexar_revision(&c);
                self.corrida = Some(Box::new(c));
                self.paso = Paso::Revisar;
            }
            Err(e) => self.error = Some(e),
        }
    }

    pub fn mostrar(&mut self, ctx: &Context) {
        self.recibir();
        theme::aplicar(ctx, self.oscuro);
        let p = theme::pal(self.oscuro);
        egui::TopBottomPanel::top("pasos").show(ctx, |ui| {
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Informe de Residencia").strong().size(18.0));
                ui.add_space(16.0);
                for (paso, titulo) in [(Paso::Importar, "1 · Importar"), (Paso::Revisar, "2 · Revisar"), (Paso::Exportar, "3 · Exportar")] {
                    if ui.selectable_label(self.paso == paso, titulo).clicked() {
                        self.paso = paso;
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.checkbox(&mut self.oscuro, "Tema oscuro");
                    ui.label(RichText::new("Prototipo para pruebas").color(p.amber));
                });
            });
            ui.add_space(4.0);
        });
        egui::TopBottomPanel::bottom("estado").show(ctx, |ui| {
            ui.add_space(4.0);
            if let Some(tarea) = &self.tarea {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(&tarea.texto);
                    if ui.button("Cancelar").clicked() {
                        tarea.cancelar.store(true, Ordering::SeqCst);
                    }
                });
            }
            if let Some(e) = &self.error {
                egui::ScrollArea::vertical().id_salt("error").max_height(110.0).show(ui, |ui| {
                    ui.label(RichText::new(format!("Error: {e}")).color(p.red));
                });
            }
            if let Some(a) = &self.aviso {
                ui.label(RichText::new(a).color(p.green));
            }
            if self.tarea.is_none() && self.error.is_none() && self.aviso.is_none() {
                ui.label(RichText::new("Todo el proceso es local. Los originales no se modifican.").color(p.muted));
            }
            ui.add_space(4.0);
        });
        if self.paso == Paso::Revisar && !ctx.wants_keyboard_input() {
            let delta = ctx.input(|i| i64::from(i.key_pressed(Key::ArrowDown)) - i64::from(i.key_pressed(Key::ArrowUp)));
            if delta != 0 {
                let total = self.filas_visibles().len();
                if total > 0 {
                    self.revision.seleccion = (self.revision.seleccion as i64 + delta).clamp(0, total as i64 - 1) as usize;
                    self.revision.desplazar = true;
                }
            }
        }
        match self.paso {
            Paso::Importar => self.vista_importar(ctx, &p),
            Paso::Revisar => self.vista_revisar(ctx, &p),
            Paso::Exportar => self.vista_exportar(ctx, &p),
        }
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        // Cerrar durante una exportación pide la cancelación y espera a que Excel quede cerrado.
        if ctx.input(|i| i.viewport().close_requested()) {
            if let Some(tarea) = &self.tarea {
                tarea.cancelar.store(true, Ordering::SeqCst);
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
                self.aviso = Some("Cancelando… cierra de nuevo cuando termine.".into());
            }
        }
        self.mostrar(ctx);
    }
}
