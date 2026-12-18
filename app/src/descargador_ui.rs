mod piloto;

use crate::iconos::Icono;
use crate::descargador_resultados_ui::Resultados;
use crate::theme::{self, Pal};
use crate::util::parse_date_text;
use egui::{ComboBox, RichText, Ui};
use flow_rust::descargador::bitacoras::{self, LoteBitacoras};
use flow_rust::descargador::flujo_paquete;
use flow_rust::descargador::lote::{self, Evento, Fin, Opciones};
use flow_rust::descargador::paquete;
use serde_json::Value;
use flow_rust::descargador::preferencias::{self, Preferencias, PAUSA_MAXIMA_S, PAUSA_MINIMA_S};
use flow_rust::descargador::{
    Catalogo, Edicion, Pantalla, Perfil, PlanLote, Puente, Seleccion, SeleccionLote, MODALIDADES,
    PESTANAS, TODAS_LAS_MEDIDAS,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum TabDescargador {
    #[default]
    Alcance,
    Ejecucion,
    Resultados,
}

#[derive(Default)]
pub struct Descargador {
    tab: TabDescargador,
    edicion: Edicion,
    catalogo: Option<Catalogo>,
    seleccion: Seleccion,
    desde: String,
    hasta: String,
    perfil: Option<Perfil>,
    error: Option<String>,
    lote: SeleccionLote,
    lote_desde: String,
    lote_hasta: String,
    todas_las_fechas: bool,
    plan_pendiente: Option<PlanLote>,
    plan: Option<Result<PlanLote, String>>,
    conexion: Conexion,
    catalogo_remoto: bool,
    ejecucion: Ejecucion,
    instalacion: Option<Result<String, String>>,
    favorito_nombre: String,
    favorito_elegido: String,
    favoritos: Option<Vec<String>>,
    favorito_mensaje: Option<Result<String, String>>,
    resultados: Resultados,
    conjunta: FlujoConjunto,
    piloto: piloto::Piloto,
    estaba_ejecutando: bool,
    plan_cache_clave: Option<(Edicion, String, String, bool, SeleccionLote)>,
    plan_cache: Option<Result<PlanLote, String>>,
    ultimo_tope_puente: Option<usize>,
}

#[derive(Default)]
struct FlujoConjunto {
    recepcion: Option<mpsc::Receiver<Result<String, String>>>,
    cancelar: Option<Arc<AtomicBool>>,
    mensajes: Vec<String>,
}

fn evento_conjunto(evento: Evento) -> String {
    match evento {
        Evento::Carpeta(r) => format!("Carpeta de trabajo: {}", r.display()),
        Evento::Plan(n) => format!("Consultas planificadas: {n}"),
        Evento::Consulta { indice, total, etiqueta } => format!("Consulta {indice} de {total}: {etiqueta}"),
        Evento::Estado(t) => format!("Estado: {t}"),
        Evento::Total(n) => format!("Registros encontrados: {n}"),
        Evento::Pagina { consulta, pagina, total } => format!("{consulta}: página {pagina} de {total}"),
        Evento::Vacia { consulta } => format!("{consulta}: sin registros"),
        Evento::Evidencia { archivo } => format!("Evidencia guardada: {archivo}"),
        Evento::ConsultaLista { consulta, estado } => format!("Consulta {consulta}: {estado}"),
        Evento::Aviso(t) => format!("Aviso: {t}"),
        Evento::Fin(f) => format!("Fase terminada: {} consultas, {} registros y {} archivos", f.consultas, f.registros, f.archivos),
    }
}

impl FlujoConjunto {
    fn lanzar(&mut self, ctx: &egui::Context, puente: Arc<Puente>, conexion: Arc<dyn lote::Conexion + Send + Sync>, destino: PathBuf, tribunales: Vec<String>, modalidades: Vec<String>, modo: String, fecha: chrono::NaiveDate, dias: u32, recuperar: Option<PathBuf>, pausa: f32) {
        let (envio, recepcion) = mpsc::channel();
        let cancelar = Arc::new(AtomicBool::new(false));
        self.recepcion = Some(recepcion);
        self.cancelar = Some(cancelar.clone());
        self.mensajes.clear();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let opciones = lote::Opciones {
                pausa: Duration::from_secs_f64(preferencias::limitar_pausa(f64::from(pausa))),
                reintentos_red: 2,
                ..Default::default()
            };
            let resultado = puente.verificar(Edicion::Integral).and_then(|_| flow_rust::descargador::flujo_csmp::ejecutar(conexion.as_ref(), &tribunales, &modalidades, &modo, &destino, fecha, dias, recuperar.as_deref(), &opciones, &cancelar, &mut |evento| {
                let _ = envio.send(Ok(evento_conjunto(evento)));
                ctx.request_repaint();
            }));
            let _ = envio.send(resultado.map(|ruta| format!("Conjunto preparado: {}", ruta.display())));
            ctx.request_repaint();
        });
    }

    fn retomar(&mut self, ctx: &egui::Context, puente: Arc<Puente>, conexion: Arc<dyn lote::Conexion + Send + Sync>, carpeta: PathBuf, pausa: f32) -> Result<(), String> {
        let datos: Value = serde_json::from_slice(&std::fs::read(carpeta.join("flujo.json")).map_err(|e| e.to_string())?).map_err(|_| "Resumen JSON inválido.")?;
        let seleccion = &datos["seleccion"];
        let lista = |k: &str| -> Result<Vec<String>, String> { seleccion[k].as_array().ok_or("Resumen JSON inválido.")?.iter().map(|v| v.as_str().map(str::to_owned).ok_or_else(|| "Resumen JSON inválido.".into())).collect() };
        let tribunales = lista("tribunales")?;
        let modalidades = lista("modalidades")?;
        let modo = seleccion["modo"].as_str().ok_or("Resumen JSON inválido.")?.to_string();
        let fecha = chrono::NaiveDate::parse_from_str(seleccion["corte"].as_str().ok_or("Resumen JSON inválido.")?, "%Y-%m-%d").map_err(|_| "Resumen JSON inválido.")?;
        let dias = seleccion["dias_firmas"].as_u64().and_then(|n| u32::try_from(n).ok()).unwrap_or(60);
        self.lanzar(ctx, puente, conexion, carpeta.clone(), tribunales, modalidades, modo, fecha, dias, Some(carpeta), pausa);
        Ok(())
    }

    fn recibir(&mut self) {
        if let Some(recepcion) = &self.recepcion {
            loop {
                match recepcion.try_recv() {
                    Ok(mensaje) => self.mensajes.push(mensaje.unwrap_or_else(|e| format!("Error: {e}"))),
                    Err(mpsc::TryRecvError::Empty) => break,
                    Err(mpsc::TryRecvError::Disconnected) => { self.recepcion = None; self.cancelar = None; break; }
                }
            }
        }
    }
}

enum Mensaje {
    Evento(Evento),
    Termino(Result<usize, String>),
}

#[derive(PartialEq)]
enum EstadoFila {
    EnCurso,
    Lista,
    Vacia,
}

struct Fila {
    etiqueta: String,
    detalle: String,
    estado: EstadoFila,
}

/// Ejecución de un lote Lite en segundo plano (`SitfaLite.worker` y `process_event` de Flow Python).
struct Ejecucion {
    /// «Solo documentos Lite» (Integral).
    formato_lite: bool,
    /// El último lote se descargó con formato Lite: no se le arma paquete.
    salida_lite: bool,
    destino: String,
    evidencia: bool,
    conservar_filtros: bool,
    pausa: f32,
    recepcion: Option<mpsc::Receiver<Mensaje>>,
    cancelar: Option<Arc<AtomicBool>>,
    filas: Vec<Fila>,
    estado: String,
    avisos: Vec<String>,
    error: Option<String>,
    fin: Option<Fin>,
    carpeta: Option<PathBuf>,
    contexto: Contexto,
    flujo: Flujo,
}

impl Default for Ejecucion {
    fn default() -> Self {
        let base = std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map(PathBuf::from)
            .unwrap_or_default();
        // Preferencias persistentes (`preferencias.py`): destino, PDF sin registros y pausa.
        let guardadas = Preferencias::cargar(&Preferencias::ruta());
        let destino = if guardadas.destino.trim().is_empty() {
            base.join("Documents").join("SITFA Lite").display().to_string()
        } else {
            guardadas.destino
        };
        Self {
            destino,
            formato_lite: guardadas.formato_lite,
            salida_lite: false,
            evidencia: guardadas.pdf_sin_registros,
            conservar_filtros: false,
            pausa: guardadas.pausa_consultas as f32,
            recepcion: None,
            cancelar: None,
            filas: Vec::new(),
            estado: String::new(),
            avisos: Vec::new(),
            error: None,
            fin: None,
            carpeta: None,
            contexto: Contexto::desde(&guardadas_contexto()),
            flujo: Flujo::default(),
        }
    }
}

fn texto_valor(v: &Value) -> String {
    v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string())
}

fn guardadas_contexto() -> Preferencias {
    Preferencias::cargar(&Preferencias::ruta())
}

enum MensajeFlujo {
    Evento(flujo_paquete::Evento),
    Termino(Result<flujo_paquete::Resultado, String>),
    /// E-Q10: un paquete por hoja, en el orden de las pestañas.
    TerminoPorHoja(Result<Vec<flujo_paquete::Resultado>, String>),
}

/// E-Q9 · «Consultar y crear paquete»: las fases del flujo en un hilo, con su avance, cancelación y resultado.
#[derive(Default)]
struct Flujo {
    informes: bool,
    /// E-Q10: «Un paquete por hoja».
    por_hoja: bool,
    recepcion: Option<mpsc::Receiver<MensajeFlujo>>,
    cancelar: Option<Arc<AtomicBool>>,
    fase: String,
    avance: Vec<String>,
    avisos: Vec<String>,
    error: Option<String>,
    resultado: Option<Value>,
    /// Un resultado por hoja cuando se pide «Un paquete por hoja».
    resultados: Vec<Value>,
    abrir_en_trabajo: Option<PathBuf>,
    abrir_en_residencia: Option<PathBuf>,
}

impl Flujo {
    fn activa(&self) -> bool {
        self.recepcion.is_some()
    }

    fn limpiar(&mut self) {
        self.fase.clear();
        self.avance.clear();
        self.avisos.clear();
        self.error = None;
        self.resultado = None;
        self.resultados.clear();
    }

    fn recibir(&mut self) {
        let Some(recepcion) = &self.recepcion else { return };
        let mensajes: Vec<MensajeFlujo> = recepcion.try_iter().collect();
        let desconectado = matches!(recepcion.try_recv(), Err(mpsc::TryRecvError::Disconnected));
        for mensaje in mensajes {
            if let MensajeFlujo::Evento(evento) = mensaje {
                match evento {
                    flujo_paquete::Evento::Carpeta(_) => {}
                    flujo_paquete::Evento::Fase(f) => {
                        self.fase = f.clone();
                        self.avance.push(format!("Fase: {f}"));
                    }
                    flujo_paquete::Evento::Origen { .. } => {}
                    flujo_paquete::Evento::Estado(texto) => self.avance.push(texto),
                    flujo_paquete::Evento::Avance(nombre, valor) => {
                        let texto = |k: &str| {
                            valor
                                .get(k)
                                .filter(|v| !v.is_null())
                                .map(texto_valor)
                                .unwrap_or_default()
                        };
                        match nombre.as_str() {
                            "query" => self.avance.push(format!(
                                "Consulta {} de {} · {}",
                                texto("index"),
                                texto("total"),
                                texto("label")
                            )),
                            "diary_progress" => self.avance.push(format!("Bitácora {} · {}", texto("rit"), texto("estado"))),
                            _ => {}
                        }
                    }
                    flujo_paquete::Evento::Aviso(a) => self.avisos.push(a),
                    flujo_paquete::Evento::Paquete(v) => {
                        if self.por_hoja {
                            self.resultados.push(v);
                        } else {
                            self.resultado = Some(v);
                        }
                    }
                }
                if self.avance.len() > 200 {
                    self.avance.drain(..100);
                }
                continue;
            }
            self.recepcion = None;
            self.cancelar = None;
            match mensaje {
                MensajeFlujo::Termino(Err(e)) | MensajeFlujo::TerminoPorHoja(Err(e)) => self.error = Some(e),
                MensajeFlujo::Termino(Ok(_)) | MensajeFlujo::TerminoPorHoja(Ok(_)) => {}
                MensajeFlujo::Evento(_) => {}
            }
        }
        if desconectado && self.recepcion.is_some() {
            self.recepcion = None;
            self.cancelar = None;
            self.error = Some("Se interrumpió el flujo del paquete.".into());
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn lanzar(
        &mut self,
        ctx: &egui::Context,
        conexion: Arc<dyn lote::Conexion + Send + Sync>,
        catalogo: Catalogo,
        plan: PlanLote,
        alcance: LoteBitacoras,
        destino: PathBuf,
        opciones: flujo_paquete::Opciones,
    ) {
        self.limpiar();
        self.por_hoja = false;
        let (envio, recepcion) = mpsc::channel();
        self.recepcion = Some(recepcion);
        let cancelar = Arc::new(AtomicBool::new(false));
        self.cancelar = Some(cancelar.clone());
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let mut emitir = |evento| {
                let _ = envio.send(MensajeFlujo::Evento(evento));
                ctx.request_repaint();
            };
            let resultado = flujo_paquete::ejecutar(
                conexion.as_ref(),
                &catalogo,
                Edicion::Integral,
                &plan,
                &alcance,
                &destino,
                &opciones,
                &cancelar,
                &mut emitir,
            );
            let _ = envio.send(MensajeFlujo::Termino(resultado));
            ctx.request_repaint();
        });
    }

    /// E-Q10 · «Un paquete por hoja»: un `run` por pestaña, con su propio ZIP y `proceso.json`.
    #[allow(clippy::too_many_arguments)]
    fn lanzar_por_hoja(
        &mut self,
        ctx: &egui::Context,
        conexion: Arc<dyn lote::Conexion + Send + Sync>,
        catalogo: Catalogo,
        plan: PlanLote,
        alcance: LoteBitacoras,
        destino: PathBuf,
        opciones: flujo_paquete::Opciones,
    ) {
        self.limpiar();
        self.por_hoja = true;
        let (envio, recepcion) = mpsc::channel();
        self.recepcion = Some(recepcion);
        let cancelar = Arc::new(AtomicBool::new(false));
        self.cancelar = Some(cancelar.clone());
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let mut emitir = |evento| {
                let _ = envio.send(MensajeFlujo::Evento(evento));
                ctx.request_repaint();
            };
            let resultados = flujo_paquete::ejecutar_por_hoja(
                conexion.as_ref(),
                &catalogo,
                Edicion::Integral,
                &plan,
                &alcance,
                &destino,
                &opciones,
                &cancelar,
                &mut emitir,
            );
            let _ = envio.send(MensajeFlujo::TerminoPorHoja(resultados));
            ctx.request_repaint();
        });
    }

    fn retomar(
        &mut self,
        ctx: &egui::Context,
        conexion: Arc<dyn lote::Conexion + Send + Sync>,
        catalogo: Catalogo,
        carpeta: PathBuf,
        opciones: flujo_paquete::Opciones,
    ) {
        self.limpiar();
        self.por_hoja = false;
        let (envio, recepcion) = mpsc::channel();
        self.recepcion = Some(recepcion);
        let cancelar = Arc::new(AtomicBool::new(false));
        self.cancelar = Some(cancelar.clone());
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let mut emitir = |evento: flujo_paquete::Evento| {
                let _ = envio.send(MensajeFlujo::Evento(evento));
                ctx.request_repaint();
            };
            let resultado = flujo_paquete::retomar(
                conexion.as_ref(),
                &catalogo,
                Edicion::Integral,
                &carpeta,
                &opciones,
                &cancelar,
                &mut emitir,
            );
            let _ = envio.send(MensajeFlujo::Termino(resultado));
            ctx.request_repaint();
        });
    }

    /// D-04: reconstruye `Captura_CSMP.zip` desde `respaldo/` sin conectar a SITFA ni re-descargar.
    fn reempaquetar(
        &mut self,
        ctx: &egui::Context,
        carpeta: PathBuf,
        historia_en_paquete: bool,
        consolidado: bool,
    ) {
        self.limpiar();
        self.por_hoja = false;
        let (envio, recepcion) = mpsc::channel();
        self.recepcion = Some(recepcion);
        let cancelar = Arc::new(AtomicBool::new(false));
        self.cancelar = Some(cancelar.clone());
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let mut emitir = |evento: flujo_paquete::Evento| {
                let _ = envio.send(MensajeFlujo::Evento(evento));
                ctx.request_repaint();
            };
            let resultado = flujo_paquete::reempaquetar_desde_respaldo(
                &carpeta,
                historia_en_paquete,
                consolidado,
                &cancelar,
                &mut emitir,
            );
            let _ = envio.send(MensajeFlujo::Termino(resultado));
            ctx.request_repaint();
        });
    }

    /// Sección «Paquete en una acción»: la acción principal con Seguimiento, su avance y su resultado.
    #[allow(clippy::too_many_arguments)]
    fn mostrar(
        &mut self,
        ui: &mut Ui,
        p: &Pal,
        conectado: bool,
        ocupado: bool,
        catalogo: Option<&Catalogo>,
        lote: &SeleccionLote,
        plan: Option<&PlanLote>,
        destino: &str,
        pausa: f64,
        opciones: flujo_paquete::Opciones,
        conexion: Option<Arc<dyn lote::Conexion + Send + Sync>>,
    ) {
        self.recibir();
        theme::seccion(ui, p, "2. Ejecución y progreso · Consultar y crear paquete");
        ui.label(
            RichText::new(
                "Consulta SITFA, lee bitácoras, calendarios, historia e histórico y crea el paquete en una sola \
                 carpeta «Paquete CSMP …».",
            )
            .color(p.muted),
        );
        let activa = self.activa();
        let seguimiento = catalogo.is_some_and(|c| c.pantalla == Pantalla::Seguimiento);
        let plan = plan.filter(|_| seguimiento && !lote.pestanas.is_empty());
        let puede = conectado && plan.is_some() && !destino.trim().is_empty() && conexion.is_some();
        if activa {
            ui.horizontal_wrapped(|ui| {
                ui.spinner();
                ui.label(if self.fase.is_empty() { "Preparando el paquete…".to_string() } else { format!("Fase: {}", self.fase) });
                if let Some(c) = &self.cancelar {
                    if ui.add_enabled(!c.load(Ordering::SeqCst), egui::Button::new("Cancelar")).clicked() {
                        c.store(true, Ordering::SeqCst);
                    }
                }
            });
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut self.informes, "Informes por vencer (60 días)");
                ui.checkbox(&mut self.por_hoja, "Un paquete por hoja");
                if self.por_hoja {
                    ui.label(format!("{} hojas / {} paquetes previstos", lote.pestanas.len(), lote.pestanas.len()));
                }
                let boton = ui.add_enabled_ui(puede, |ui| theme::boton(ui, p, Icono::Paquete, "Consultar y crear paquete", theme::Estilo::Primario)).inner;
                if boton.clicked() {
                    if let (Some(conexion), Some(plan), Some(catalogo)) = (conexion.clone(), plan.cloned(), catalogo) {
                        let alcance = LoteBitacoras {
                            tribunales: lote.tribunales.clone(),
                            modalidades: lote.modalidades.clone(),
                            pestanas: lote.pestanas.clone(),
                            fechas: plan.fechas,
                        };
                        let mut opciones = opciones.clone();
                        opciones.informes = self.informes;
                        opciones.pausa = Duration::from_secs_f64(preferencias::limitar_pausa(pausa));
                        if self.por_hoja {
                            self.lanzar_por_hoja(ui.ctx(), conexion, catalogo.clone(), plan, alcance, PathBuf::from(destino.trim()), opciones);
                        } else {
                            self.lanzar(ui.ctx(), conexion, catalogo.clone(), plan, alcance, PathBuf::from(destino.trim()), opciones);
                        }
                    }
                }
                if ui.add_enabled(conectado, egui::Button::new("Retomar paquete…")).clicked() {
                    if let (Some(conexion), Some(catalogo), Some(carpeta)) = (
                        conexion.clone(),
                        catalogo,
                        rfd::FileDialog::new().set_title("Carpeta «Paquete CSMP …» a retomar").pick_folder(),
                    ) {
                        let mut opciones = opciones.clone();
                        opciones.informes = self.informes;
                        opciones.pausa = Duration::from_secs_f64(preferencias::limitar_pausa(pausa));
                        self.retomar(ui.ctx(), conexion, catalogo.clone(), carpeta, opciones);
                    }
                }
                if ui
                    .add_enabled(!ocupado, egui::Button::new("Re-empaquetar desde respaldo…"))
                    .on_hover_text("Reconstruye Captura_CSMP.zip usando el respaldo/ local (sin conectar a SITFA), incluyendo historia si fue descargada")
                    .clicked()
                {
                    if let Some(carpeta) =
                        rfd::FileDialog::new().set_title("Carpeta «Paquete CSMP …» a re-empaquetar").pick_folder()
                    {
                        self.reempaquetar(ui.ctx(), carpeta, opciones.historia_en_paquete, opciones.consolidado);
                    }
                }
                if catalogo.is_some() && !seguimiento {
                    ui.label(
                        RichText::new("Consultar y crear paquete requiere Seguimiento; las otras consultas siguen en Avanzado.")
                            .color(p.muted),
                    );
                } else if catalogo.is_some() && !puede {
                    ui.label(RichText::new("Conecta la extensión Integral, elige el alcance y la carpeta de destino.").color(p.muted));
                }
            });
        }
        if !self.avance.is_empty() {
            egui::ScrollArea::vertical().id_salt("avance del flujo").max_height(140.0).stick_to_bottom(true).show(ui, |ui| {
                for linea in &self.avance {
                    ui.label(RichText::new(linea).color(p.text));
                }
            });
        }
        for aviso in &self.avisos {
            ui.label(RichText::new(aviso).color(p.amber));
        }
        if !self.resultados.is_empty() {
            ui.label(RichText::new(format!("{} paquete(s), uno por hoja:", self.resultados.len())).color(p.green));
            for r in &self.resultados {
                let parcial = r["partial"].as_bool().unwrap_or(false);
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!(
                            "{}: {}",
                            if parcial { "Paquete parcial" } else { "Paquete completo" },
                            r["path"].as_str().unwrap_or("")
                        ))
                        .color(if parcial { p.amber } else { p.green }),
                    );
                    if let Some(ruta) = r["path"].as_str().map(PathBuf::from) {
                        if theme::boton(ui, p, Icono::Revisar, "Abrir en Trabajo", theme::Estilo::Primario).clicked() {
                            self.abrir_en_trabajo = Some(ruta.clone());
                        }
                        if ui.button("Abrir en Residencia").clicked() {
                            self.abrir_en_residencia = Some(ruta.clone());
                        }
                        if let Some(carpeta) = ruta.parent() {
                            if ui.button("Abrir carpeta").clicked() {
                                crate::ui::abrir_en_sistema(carpeta);
                            }
                        }
                    }
                });
                if let Some(aviso) = r["aviso_cobertura"].as_str() {
                    ui.label(RichText::new(aviso).color(p.amber));
                }
                cierre_bitacoras(ui, p, r);
            }
        }
        if let Some(r) = &self.resultado {
            let parcial = r["partial"].as_bool().unwrap_or(false);
            let texto = format!(
                "{}: {}",
                if parcial { "Paquete parcial" } else { "Paquete completo" },
                r["path"].as_str().unwrap_or("")
            );
            ui.label(RichText::new(texto).color(if parcial { p.amber } else { p.green }));
            if let Some(aviso) = r["aviso_cobertura"].as_str() {
                ui.label(RichText::new(aviso).color(p.amber));
            }
            cierre_bitacoras(ui, p, r);
            ui.horizontal_wrapped(|ui| {
                if let Some(ruta) = r["path"].as_str().map(PathBuf::from) {
                    if theme::boton(ui, p, Icono::Revisar, "Abrir en Trabajo", theme::Estilo::Primario).clicked() {
                        self.abrir_en_trabajo = Some(ruta.clone());
                    }
                    if ui.button("Abrir en Residencia").clicked() {
                        self.abrir_en_residencia = Some(ruta.clone());
                    }
                    if let Some(carpeta) = ruta.parent() {
                        if ui.button("Abrir carpeta del paquete").clicked() {
                            crate::ui::abrir_en_sistema(carpeta);
                        }
                    }
                }
            });
        }
        if let Some(e) = &self.error {
            ui.label(RichText::new(e).color(p.red));
        }
    }
}

/// Texto de cierre sobre las bitácoras de un paquete: omitidas, o cuántas se reutilizaron.
fn cierre_bitacoras(ui: &mut Ui, p: &Pal, r: &Value) {
    if let Some(omitidas) = r["reuse"].as_str().filter(|_| r["bitacoras"]["estado"].is_string()) {
        ui.label(RichText::new(omitidas).color(p.amber));
    }
    if let Some(reuso) = r["resumen_reutilizacion"].as_str() {
        ui.label(RichText::new(reuso).color(p.muted));
    }
}

enum Trabajo {
    Bitacoras(Result<Value, String>),
    Paquete(Result<Value, String>),
    /// E-Q7 · `query`, `diary_progress` o `warning` del lote de bitácoras.
    Avance(String, Value),
}

/// D-04: al marcar «Historia de la causa» se marca también «Historia en el paquete»; desmarcarla después es decisión
/// expresa del usuario y se respeta.
fn historia_en_paquete_al_marcar(antes: bool, ahora: bool, en_paquete: bool) -> bool {
    en_paquete || (ahora && !antes)
}

/// D-04: aviso ámbar si la historia se descarga pero no entra al paquete.
fn aviso_historia_fuera_del_paquete(historia: bool, en_paquete: bool) -> Option<&'static str> {
    (historia && !en_paquete).then_some(
        "Las historias se guardarán en respaldo pero NO entrarán en Captura_CSMP.zip: el Asistente y Residencia no las verán.",
    )
}

/// E-Q6 · Lecturas de contexto del lote (Integral, Seguimiento) y paquete del Asistente: `start_diary` y
/// `create_package` de Flow Python. Lee con la sesión del usuario a través de la extensión; nada se escribe en SITFA.
struct Contexto {
    rapido: preferencias::Rapido,
    leer_bitacoras: bool,
    reutilizar: bool,
    reutilizar_horas: u32,
    calendarios: bool,
    historia: bool,
    historia_en_paquete: bool,
    historico: bool,
    meses: u32,
    consolidado: bool,
    recepcion: Option<mpsc::Receiver<Trabajo>>,
    cancelar: Option<Arc<AtomicBool>>,
    estado: String,
    bitacoras: Option<Value>,
    paquete: Option<Value>,
    /// El paquete recién creado que la persona pidió abrir en Trabajo (lo recoge `App`).
    abrir_en_trabajo: Option<PathBuf>,
    abrir_en_residencia: Option<PathBuf>,
    error: Option<String>,
    /// Filas revisadas (`diary_progress`: página, registros, «RIT · estado») y avisos del lote en curso.
    filas: Vec<(String, String)>,
    avisos: Vec<String>,
}

impl Contexto {
    fn desde(p: &Preferencias) -> Self {
        Self {
            rapido: p.rapido.limitado(),
            leer_bitacoras: p.leer_bitacoras,
            reutilizar: p.reutilizar_bitacoras,
            reutilizar_horas: p.reutilizar_horas,
            calendarios: p.leer_calendarios,
            historia: p.leer_historia,
            historia_en_paquete: p.historia_en_paquete,
            historico: p.leer_historico,
            meses: p.meses_atras,
            consolidado: p.paquete_consolidado,
            recepcion: None,
            cancelar: None,
            estado: String::new(),
            bitacoras: None,
            paquete: None,
            abrir_en_trabajo: None,
            abrir_en_residencia: None,
            error: None,
            filas: Vec::new(),
            avisos: Vec::new(),
        }
    }

    fn activa(&self) -> bool {
        self.recepcion.is_some()
    }

    fn guardar_preferencias(&self) -> Option<String> {
        let ruta = Preferencias::ruta();
        let mut p = Preferencias::cargar(&ruta);
        p.leer_bitacoras = self.leer_bitacoras;
        p.reutilizar_bitacoras = self.reutilizar;
        p.reutilizar_horas = self.reutilizar_horas;
        p.rapido = self.rapido.limitado();
        p.leer_calendarios = self.calendarios;
        p.leer_historia = self.historia;
        p.historia_en_paquete = self.historia_en_paquete;
        p.leer_historico = self.historico;
        p.meses_atras = self.meses;
        p.paquete_consolidado = self.consolidado;
        p.guardar(&ruta).err()
    }

    fn recibir(&mut self) {
        let Some(recepcion) = &self.recepcion else { return };
        let mensajes: Vec<Trabajo> = recepcion.try_iter().collect();
        let desconectado = matches!(recepcion.try_recv(), Err(mpsc::TryRecvError::Disconnected));
        for m in mensajes {
            if let Trabajo::Avance(nombre, v) = m {
                self.aplicar_avance(&nombre, &v);
                continue;
            }
            self.recepcion = None;
            self.cancelar = None;
            self.estado.clear();
            match m {
                Trabajo::Bitacoras(Ok(v)) => self.bitacoras = Some(v),
                Trabajo::Paquete(Ok(v)) => self.paquete = Some(v),
                Trabajo::Bitacoras(Err(e)) | Trabajo::Paquete(Err(e)) => self.error = Some(e),
                Trabajo::Avance(..) => {}
            }
        }
        if desconectado && self.recepcion.is_some() {
            self.recepcion = None;
            self.cancelar = None;
            self.error = Some("Se interrumpió la operación.".into());
        }
    }

    /// `process_event` de Python para el lote de bitácoras: una fila por registro revisado y el estado de la consulta.
    fn aplicar_avance(&mut self, nombre: &str, v: &Value) {
        let texto = |k: &str| match &v[k] {
            Value::String(s) => s.clone(),
            Value::Null => String::new(),
            otro => otro.to_string(),
        };
        match nombre {
            "query" => self.estado = format!("Consulta {} de {} · {}", texto("index"), texto("total"), texto("label")),
            "diary_progress" => {
                self.filas.push((texto("pagina"), format!("{} · {}", texto("rit"), texto("estado"))));
                self.estado = format!("Bitácora {} · {}", texto("rit"), texto("estado"));
            }
            "warning" => self.avisos.push(texto_valor(v)),
            _ => {}
        }
    }

    /// `start_diary`: bitácoras del alcance del lote (más calendario, historia e histórico si se eligieron) en una
    /// subcarpeta nueva del destino.
    /// Con `retomar`, el alcance es el guardado en esa carpeta (`resume_diary`): lo propio tiene prioridad y la historia
    /// ya leída se toma de su `historias.json`. Las lecturas de otros lotes solo se usan si se pidió reutilizarlas.
    #[allow(clippy::too_many_arguments)]
    fn leer(
        &mut self,
        ctx: &egui::Context,
        puente: Arc<Puente>,
        catalogo: Catalogo,
        alcance: LoteBitacoras,
        destino: PathBuf,
        pausa: f64,
        retomar: Option<PathBuf>,
    ) {
        self.error = self.guardar_preferencias().map(|e| format!("No se guardaron las preferencias del Descargador: {e}"));
        self.bitacoras = None;
        self.paquete = None;
        self.filas.clear();
        self.avisos.clear();
        puente.configurar_concurrencia(self.rapido.tope());
        let historia_anterior = retomar.as_ref().map(|r| r.join("historia").join("historias.json")).filter(|h| self.historia && h.is_file());
        let opciones = bitacoras::Opciones {
            pausa: Duration::from_secs_f64(pausa),
            reutilizar_base: self.reutilizar.then(|| destino.clone()),
            reutilizar_horas: self.reutilizar_horas,
            rapido: self.rapido.limitado(),
            retomar,
            calendarios: self.calendarios,
            historico: self.historico,
            historia: self.historia.then_some(self.meses),
            historia_anterior,
            ..Default::default()
        };
        let cancelar = Arc::new(AtomicBool::new(false));
        let (envio, recepcion) = mpsc::channel();
        self.recepcion = Some(recepcion);
        self.cancelar = Some(cancelar.clone());
        self.estado = "Leyendo y copiando bitácoras. Las fallas quedan en el control del lote.".into();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let avisar = |nombre: &str, v: Value| {
                let _ = envio.send(Trabajo::Avance(nombre.to_string(), v));
                ctx.request_repaint();
            };
            let resultado = puente.verificar(Edicion::Integral).and_then(|()| {
                bitacoras::ejecutar_con_avance(puente.as_ref(), &catalogo, &alcance, &destino, &opciones, &cancelar, &avisar)
            });
            let _ = envio.send(Trabajo::Bitacoras(resultado));
            ctx.request_repaint();
        });
    }

    /// `create_package`: paquete del Asistente con el lote de listados y, si se leyeron, sus bitácoras (y el
    /// histórico e historia del mismo lote de bitácoras). El destino debe ser nuevo.
    fn crear_paquete(&mut self, ctx: &egui::Context, listados: PathBuf, destino: PathBuf) {
        self.error = None;
        self.paquete = None;
        if destino.exists() {
            self.error = Some("Ese archivo ya existe. Elige un nombre nuevo para no reemplazar otro paquete.".into());
            return;
        }
        let manifiesto = self.bitacoras.as_ref().and_then(|b| b["manifest"].as_str()).map(PathBuf::from);
        let historia = manifiesto.as_ref().and_then(|m| m.parent()).map(|c| c.join("historia").join("historias.json"))
            .filter(|h| self.historia_en_paquete && h.is_file());
        let historico = manifiesto.as_ref().and_then(|m| m.parent()).map(Path::to_path_buf)
            .filter(|c| c.join("historico.json").is_file());
        let meses = self.meses;
        let consolidado = self.consolidado;
        let (envio, recepcion) = mpsc::channel();
        self.recepcion = Some(recepcion);
        self.estado = "Creando el paquete…".into();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let resultado = match &manifiesto {
                Some(m) => paquete::empaquetar_lote(&listados, m, &destino, historia.as_deref(), historico.as_deref(), meses, &[], consolidado),
                None => {
                    let opciones = paquete::Opciones { consolidado, meses, ..Default::default() };
                    paquete::exportar_con(&[listados], &destino, &opciones).map(paquete::Exportado::respuesta_interfaz)
                }
            };
            let _ = envio.send(Trabajo::Paquete(resultado));
            ctx.request_repaint();
        });
    }

    #[allow(clippy::too_many_arguments)]
    fn mostrar(
        &mut self,
        ui: &mut Ui,
        p: &Pal,
        catalogo: &Catalogo,
        lote: &SeleccionLote,
        puente: Option<Arc<Puente>>,
        listados: Option<PathBuf>,
        destino: &str,
        pausa: f64,
        ocupado: bool,
        rango_valido: bool,
    ) {
        self.recibir();
        ui.add_space(8.0);
        theme::seccion(ui, p, "Bitácoras y paquete");
        let activa = self.activa();
        ui.add_enabled_ui(!activa && !ocupado, |ui| {
            ui.horizontal_wrapped(|ui| {
                const REQUIEREN: &str = "Requieren leer bitácoras";
                ui.checkbox(&mut self.leer_bitacoras, "Leer bitácoras")
                    .on_hover_text("Desmarcada, «Consultar y crear paquete» solo descarga los listados y el paquete queda sin bitácoras");
                let leer = self.leer_bitacoras;
                ui.add_enabled_ui(leer, |ui| {
                    ui.checkbox(&mut self.reutilizar, "Reutilizar bitácoras ya leídas")
                        .on_hover_text("Usa lecturas correctas de otros lotes de la carpeta de destino, si conservan su huella y no superan la antigüedad elegida")
                        .on_disabled_hover_text(REQUIEREN);
                    ui.label(RichText::new("hasta").color(p.muted));
                    ui.add_enabled_ui(self.reutilizar, |ui| {
                        ComboBox::from_id_salt("antigüedad de reutilización")
                            .selected_text(format!("{} h", self.reutilizar_horas))
                            .width(56.0)
                            .show_ui(ui, |ui| {
                                for h in bitacoras::VENTANAS_REUTILIZACION {
                                    ui.selectable_value(&mut self.reutilizar_horas, h, format!("{h} h"));
                                }
                            });
                    });
                    ui.checkbox(&mut self.calendarios, "Calendario de informes")
                        .on_hover_text("Calendario de cada ingreso de Cumplimiento e Informes; cuenta en el máximo de lecturas del lote")
                        .on_disabled_hover_text(REQUIEREN);
                    let historia_antes = self.historia;
                    ui.checkbox(&mut self.historia, "Historia de la causa (prueba)").on_disabled_hover_text(REQUIEREN);
                    // D-04: al pedir la historia, por omisión también entra al paquete.
                    self.historia_en_paquete = historia_en_paquete_al_marcar(historia_antes, self.historia, self.historia_en_paquete);
                    if self.historia {
                        ui.checkbox(&mut self.historia_en_paquete, "Historia en el paquete").on_disabled_hover_text(REQUIEREN);
                    }
                    ui.checkbox(&mut self.historico, "Ingreso Histórico (Mejor Niñez)").on_disabled_hover_text(REQUIEREN);
                    ui.label(RichText::new("Meses de bitácora").color(p.muted));
                    ComboBox::from_id_salt("meses de bitácora")
                        .selected_text(self.meses.to_string())
                        .width(40.0)
                        .show_ui(ui, |ui| {
                            for m in 1..=4 {
                                ui.selectable_value(&mut self.meses, m, m.to_string());
                            }
                        })
                        .response
                        .on_disabled_hover_text(REQUIEREN);
                });
                // D-04: aviso visible también cuando la combinación viene guardada de una sesión anterior.
                if let Some(aviso) = aviso_historia_fuera_del_paquete(self.leer_bitacoras && self.historia, self.historia_en_paquete) {
                    ui.colored_label(p.amber, aviso);
                }
                ui.checkbox(&mut self.consolidado, "XLSX consolidado")
                    .on_hover_text("El paquete lleva solo el XLSX «Para CSMP» (nunca HTML ni PDF); si el lote no es apto, se informa");
            });
        });
        let conectado = puente.as_ref().is_some_and(|b| b.conectado());
        let alcance = LoteBitacoras {
            tribunales: lote.tribunales.clone(),
            modalidades: lote.modalidades.clone(),
            pestanas: lote.pestanas.clone(),
            fechas: lote.fechas,
        };
        let impedimento_lectura = if !rango_valido {
            Some("Completa y valida el alcance de ingresos del lote.")
        } else if !conectado {
            Some("Conecta la extensión Integral desde la pestaña SITFA.")
        } else if alcance.tribunales.is_empty() || alcance.modalidades.is_empty() || alcance.pestanas.is_empty() {
            Some("Selecciona tribunales, modalidades y pestañas.")
        } else if destino.trim().is_empty() {
            Some("Elige la carpeta de destino.")
        } else {
            None
        };
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if activa {
                if let Some(c) = &self.cancelar {
                    let pedido = c.load(Ordering::SeqCst);
                    if ui.add_enabled(!pedido, egui::Button::new("Cancelar lectura")).clicked() {
                        c.store(true, Ordering::SeqCst);
                    }
                }
                ui.spinner();
                ui.label(&self.estado);
                return;
            }
            let libre = !ocupado;
            if ui.add_enabled(libre && impedimento_lectura.is_none(), egui::Button::new("Leer bitácoras del lote")).clicked() {
                if let Some(puente) = puente.clone() {
                    self.leer(ui.ctx(), puente, catalogo.clone(), alcance.clone(), PathBuf::from(destino.trim()), pausa, None);
                }
            }
            if ui.add_enabled(libre && conectado, egui::Button::new("Reintentar lecturas fallidas…")).clicked() {
                if let (Some(puente), Some(carpeta)) = (
                    puente.clone(),
                    rfd::FileDialog::new().set_title("Carpeta del lote de bitácoras a reintentar").pick_folder(),
                ) {
                    match LoteBitacoras::guardado(&carpeta) {
                        Ok(guardado) => self.leer(ui.ctx(), puente, catalogo.clone(), guardado, PathBuf::from(destino.trim()), pausa, Some(carpeta)),
                        Err(e) => self.error = Some(e),
                    }
                }
            }
            let boton = ui.add_enabled(libre && listados.is_some(), egui::Button::new("Crear paquete de este lote…"));
            if boton.clicked() {
                if let Some(carpeta) = listados.clone() {
                    let nombre = format!("Captura_CSMP_{}.zip", chrono::Local::now().format("%Y-%m-%d_%H%M"));
                    if let Some(destino) = rfd::FileDialog::new()
                        .set_title("Guardar paquete para el Asistente")
                        .add_filter("Paquete CSMP", &["zip"])
                        .set_file_name(&nombre)
                        .save_file()
                    {
                        self.crear_paquete(ui.ctx(), carpeta, destino);
                    }
                }
            }
            if let Some(texto) = impedimento_lectura {
                ui.label(RichText::new(texto).color(p.muted));
            }
            if listados.is_none() {
                ui.label(RichText::new("Descarga el lote para crear su paquete.").color(p.muted));
            }
        });
        if !self.filas.is_empty() {
            ui.label(RichText::new(format!("{} filas revisadas en el lote", self.filas.len())).color(p.muted));
            let row_h = ui.text_style_height(&egui::TextStyle::Body) + 4.0;
            egui::ScrollArea::vertical()
                .id_salt("avance de bitácoras")
                .max_height(160.0)
                .stick_to_bottom(true)
                .show_rows(ui, row_h, self.filas.len(), |ui, rango| {
                    for (pagina, detalle) in &self.filas[rango] {
                        ui.label(RichText::new(format!("Página {pagina} · {detalle}")).color(p.text));
                    }
                });
        }
        for aviso in &self.avisos {
            ui.label(RichText::new(aviso).color(p.amber));
        }
        if let Some(b) = &self.bitacoras {
            let n = |k: &str| b[k].as_u64().unwrap_or(0);
            let mut texto = format!("Bitácoras: {} leídas · {} fallidas", n("leidas"), n("fallidas"));
            if self.calendarios {
                texto.push_str(&format!(" · calendarios {} leídos, {} fallidos", n("calendarios_leidos"), n("calendarios_fallidos")));
            }
            let color = if n("fallidas") == 0 && n("consultas_fallidas") == 0 { p.green } else { p.amber };
            ui.label(RichText::new(texto).color(color));
            if b["reutilizacion"].is_object() {
                let r = |k: &str| b["reutilizacion"][k].as_u64().unwrap_or(0);
                ui.label(
                    RichText::new(format!(
                        "{} reutilizadas, {} leídas ahora (ventana {} h)",
                        r("reutilizadas"),
                        r("leidas_ahora"),
                        r("ventana_horas")
                    ))
                    .color(p.muted),
                );
            }
            if let Some(d) = b["detalle"].as_str().filter(|d| !d.is_empty()) {
                ui.label(RichText::new(d).color(p.amber));
            }
        }
        if let Some(r) = &self.paquete {
            ui.label(RichText::new(format!("Paquete creado: {}", r["path"].as_str().unwrap_or(""))).color(p.green));
            if let Some(reuse) = r["reuse"].as_str() {
                ui.label(RichText::new(reuse).color(p.muted));
            }
            if let Some(aviso) = r["aviso_cobertura"].as_str() {
                ui.label(RichText::new(aviso).color(p.amber));
            }
            ui.horizontal_wrapped(|ui| {
                if let Some(ruta) = r["path"].as_str().map(PathBuf::from) {
                    if theme::boton(ui, p, Icono::Revisar, "Abrir en Trabajo", theme::Estilo::Primario).on_hover_text("Abre este paquete en Trabajo para analizarlo y exportar su Excel").clicked() {
                        self.abrir_en_trabajo = Some(ruta.clone());
                    }
                    if ui.button("Abrir en Residencia").clicked() {
                        self.abrir_en_residencia = Some(ruta.clone());
                    }
                    if let Some(carpeta) = ruta.parent() {
                        if ui.button("Abrir carpeta del paquete").clicked() {
                            crate::ui::abrir_en_sistema(carpeta);
                        }
                    }
                }
            });
        }
        if let Some(e) = &self.error {
            ui.label(RichText::new(e).color(p.red));
        }
    }
}

impl Ejecucion {
    fn activa(&self) -> bool {
        self.recepcion.is_some()
    }

    /// La carpeta del lote cuya descarga terminó, lista para abrirla en Resultados.
    fn terminada(&self) -> Option<PathBuf> {
        self.carpeta.clone().filter(|_| !self.activa() && self.fin.is_some())
    }

    fn recibir(&mut self) {
        let Some(recepcion) = &self.recepcion else {
            return;
        };
        let mensajes: Vec<Mensaje> = recepcion.try_iter().collect();
        let desconectado = matches!(recepcion.try_recv(), Err(mpsc::TryRecvError::Disconnected));
        for mensaje in mensajes {
            match mensaje {
                Mensaje::Evento(evento) => self.aplicar(evento),
                Mensaje::Termino(resultado) => {
                    self.recepcion = None;
                    self.cancelar = None;
                    self.estado.clear();
                    if let Err(e) = resultado {
                        self.error = Some(e);
                        if let Some(fila) = self.filas.last_mut().filter(|f| f.estado == EstadoFila::EnCurso) {
                            fila.detalle = "detenida".into();
                        }
                    }
                }
            }
        }
        if desconectado && self.recepcion.is_some() {
            self.recepcion = None;
            self.cancelar = None;
            self.error = Some("Se interrumpió la ejecución del lote.".into());
        }
    }

    fn aplicar(&mut self, evento: Evento) {
        match evento {
            Evento::Carpeta(carpeta) => self.carpeta = Some(carpeta),
            Evento::Plan(total) => self.estado = format!("{total} consultas en el lote"),
            Evento::Consulta { indice, total, etiqueta } => {
                self.estado = format!("Consultando {indice} de {total}");
                self.filas.push(Fila { etiqueta, detalle: "consultando".into(), estado: EstadoFila::EnCurso });
            }
            Evento::Estado(texto) => self.estado = texto,
            Evento::Total(paginas) => {
                if let Some(f) = self.filas.last_mut() {
                    f.detalle = format!("{paginas} página{}", if paginas == 1 { "" } else { "s" });
                }
            }
            Evento::Pagina { pagina, total, .. } => {
                if let Some(f) = self.filas.last_mut() {
                    f.detalle = format!("página {pagina} de {total} verificada");
                }
            }
            Evento::Vacia { .. } => {
                if let Some(f) = self.filas.last_mut() {
                    f.detalle = "sin registros · sin PDF".into();
                }
            }
            Evento::Evidencia { .. } => {
                if let Some(f) = self.filas.last_mut() {
                    f.detalle = "sin registros · PDF".into();
                }
            }
            Evento::ConsultaLista { estado, .. } => {
                if let Some(f) = self.filas.last_mut() {
                    if estado == "SIN_RESULTADOS" {
                        f.estado = EstadoFila::Vacia;
                    } else {
                        f.estado = EstadoFila::Lista;
                        f.detalle = f.detalle.replace(" verificada", "");
                    }
                }
            }
            Evento::Aviso(texto) => self.avisos.push(texto),
            Evento::Fin(fin) => self.fin = Some(fin),
        }
    }

    /// U12 (D14): el destino elegido se guarda en el momento, tras comprobar que se puede escribir.
    fn fijar_destino(&mut self, destino: String) {
        self.destino = destino;
        self.error = Preferencias::guardar_destino(&Preferencias::ruta(), &self.destino).err();
    }

    fn iniciar(
        &mut self,
        ctx: &egui::Context,
        puente: Arc<Puente>,
        conexion: Arc<dyn lote::Conexion + Send + Sync>,
        edicion: Edicion,
        catalogo: Catalogo,
        plan: PlanLote,
    ) {
        let destino = PathBuf::from(self.destino.trim());
        if self.destino.trim().is_empty() {
            self.error = Some("Elige la carpeta de destino.".into());
            return;
        }
        let conservar = lote::conservar_filtros(self.conservar_filtros, catalogo.pantalla);
        let pausa = preferencias::limitar_pausa(f64::from(self.pausa));
        self.pausa = pausa as f32;
        let pausa_base = Duration::from_secs_f64(pausa);
        // «Solo documentos Lite»: la salida es la de Lite sobre la conexión Integral, que se sigue verificando como
        // Integral para no apagar el Modo Rápido ni las lecturas del puente principal.
        let edicion_conexion = edicion;
        let salida_lite = self.salida_solo_lite(edicion, catalogo.pantalla);
        let (edicion, plan) = if salida_lite {
            match plan.para_lite() {
                Ok(plan) => (Edicion::Lite, plan),
                Err(e) => {
                    self.error = Some(e);
                    return;
                }
            }
        } else {
            (edicion, plan)
        };
        self.salida_lite = salida_lite;
        let opciones = Opciones {
            conservar_filtros: conservar,
            evidencia: self.evidencia,
            pausa: if edicion == Edicion::Integral { self.contexto.rapido.pausa_lote(pausa_base) } else { pausa_base },
            reintentos_red: 2,
        };
        let mut guardar = Preferencias::cargar(&Preferencias::ruta());
        guardar.destino = self.destino.trim().to_owned();
        guardar.pdf_sin_registros = self.evidencia;
        guardar.formato_lite = self.formato_lite;
        guardar.pausa_consultas = pausa;
        let error_preferencias = guardar.guardar(&Preferencias::ruta()).err();
        let cancelar = Arc::new(AtomicBool::new(false));
        let (envio, recepcion) = mpsc::channel();
        self.filas.clear();
        self.avisos.clear();
        if let Some(e) = error_preferencias {
            self.avisos.push(format!("No se guardaron las preferencias del Descargador: {e}"));
        }
        self.error = None;
        self.fin = None;
        self.carpeta = None;
        self.estado = "Comprobando la extensión…".into();
        self.recepcion = Some(recepcion);
        self.cancelar = Some(cancelar.clone());
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let mut emitir = |e: Evento| {
                let _ = envio.send(Mensaje::Evento(e));
                ctx.request_repaint();
            };
            let resultado = puente.verificar(edicion_conexion).and_then(|()| {
                lote::ejecutar(
                    conexion.as_ref(),
                    &catalogo,
                    edicion,
                    &plan,
                    &destino,
                    &opciones,
                    &cancelar,
                    &mut emitir,
                )
            });
            let _ = envio.send(Mensaje::Termino(resultado.map(|c| c.len())));
            ctx.request_repaint();
        });
    }

    /// La casilla solo vale en Integral y con pantallas que Lite tiene.
    fn salida_solo_lite(&self, edicion: Edicion, pantalla: Pantalla) -> bool {
        edicion == Edicion::Integral && self.formato_lite && Pantalla::LITE.contains(&pantalla)
    }

    fn casilla_solo_lite(&mut self, ui: &mut Ui, p: &Pal, pantalla: Pantalla) {
        const NO_DISPONIBLE: &str = "La pantalla elegida no existe en Lite: Carga se descarga con el formato Integral";
        let disponible = Pantalla::LITE.contains(&pantalla);
        let casilla = ui
            .add_enabled(
                disponible,
                egui::Checkbox::new(
                    &mut self.formato_lite,
                    "Solo documentos Lite (XLS por consulta y PDF de vacías, con los nombres de Lite)",
                ),
            )
            .on_hover_text("«Descargar lote» entrega la misma carpeta que SITFA Lite. No cambia «Consultar y crear paquete»")
            .on_disabled_hover_text(NO_DISPONIBLE);
        if casilla.changed() {
            let ruta = Preferencias::ruta();
            let mut preferencias = Preferencias::cargar(&ruta);
            preferencias.formato_lite = self.formato_lite;
            if let Err(e) = preferencias.guardar(&ruta) {
                ui.label(RichText::new(format!("No se guardó la preferencia: {e}")).color(p.amber));
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn mostrar(
        &mut self,
        ui: &mut Ui,
        p: &Pal,
        edicion: Edicion,
        catalogo: &Catalogo,
        plan: Option<&PlanLote>,
        plan_visible: Option<&PlanLote>,
        puente: Option<Arc<Puente>>,
        conexion: Option<Arc<dyn lote::Conexion + Send + Sync>>,
        remoto: bool,
        lote: &SeleccionLote,
        opciones_paquete: flujo_paquete::Opciones,
    ) {
        let solo_lite = self.salida_solo_lite(edicion, catalogo.pantalla);
        let conectado = puente.as_ref().is_some_and(|b| b.conectado());
        let ocupado = self.activa() || self.contexto.activa();
        let disponible_flujo = conectado && edicion == Edicion::Integral && remoto && !ocupado;
        // U12: la carpeta de destino (descargas y paquetes) a la vista en la tarjeta principal, no solo en Avanzado.
        ui.add_enabled_ui(!ocupado, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(RichText::new("Carpeta de destino:").color(p.muted));
                ui.label(RichText::new(if self.destino.trim().is_empty() { "(sin elegir)" } else { self.destino.trim() }).monospace());
                if ui.button("Cambiar…").on_hover_text("Se guarda al elegirla; los lotes anteriores se retoman en su propia carpeta.").clicked() {
                    if let Some(carpeta) = rfd::FileDialog::new().set_title("Carpeta de destino de descargas y paquetes").pick_folder() {
                        self.fijar_destino(carpeta.display().to_string());
                    }
                }
                if !self.destino.trim().is_empty() && ui.button("Abrir").clicked() {
                    crate::ui::abrir_en_sistema(std::path::Path::new(self.destino.trim()));
                }
            });
            if let Some(e) = &self.error {
                ui.label(RichText::new(e).color(p.amber).size(12.0));
            }
        });
        self.flujo.mostrar(ui, p, disponible_flujo, ocupado, Some(catalogo), lote, plan_visible, &self.destino, f64::from(self.pausa), opciones_paquete, conexion.clone());
        ui.add_space(8.0);
        theme::seccion(ui, p, "Avanzado · pasos sueltos");
        let activa = self.activa();
        ui.add_enabled_ui(!activa, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Carpeta de destino");
                let escrito = ui.add(egui::TextEdit::singleline(&mut self.destino).desired_width(320.0));
                if escrito.lost_focus() {
                    // Escrita a mano debe existir: una ruta a medio escribir no crea carpetas.
                    let d = self.destino.clone();
                    if std::path::Path::new(d.trim()).is_dir() {
                        self.fijar_destino(d);
                    } else if !d.trim().is_empty() {
                        self.error = Some("La carpeta escrita no existe; créala o usa «Elegir…». No se guardó.".into());
                    }
                }
                if ui.button("Elegir…").clicked() {
                    if let Some(carpeta) = rfd::FileDialog::new()
                        .set_title("Carpeta de destino del lote")
                        .pick_folder()
                    {
                        self.fijar_destino(carpeta.display().to_string());
                    }
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.checkbox(&mut self.evidencia, "PDF de las consultas sin registros");
                if matches!(catalogo.pantalla, Pantalla::Seguimiento | Pantalla::Litigantes) {
                    ui.checkbox(
                        &mut self.conservar_filtros,
                        "Conservar los otros filtros preparados en SITFA",
                    );
                }
                ui.label("Pausa entre consultas (s)");
                ui.add(
                    egui::DragValue::new(&mut self.pausa)
                        .range(PAUSA_MINIMA_S as f32..=PAUSA_MAXIMA_S as f32)
                        .speed(0.1),
                )
                .on_hover_text("Nunca menos de 0,5 s entre consultas a SITFA");
            });
            if edicion == Edicion::Integral {
                self.casilla_solo_lite(ui, p, catalogo.pantalla);
                if solo_lite && self.evidencia {
                    ui.label(RichText::new("Con el PDF de consultas sin registros se descarga en una sola pestaña.").color(p.muted));
                }
            }
        });
        let conectado = puente.as_ref().is_some_and(|b| b.conectado());
        let impedimento = if self.flujo.activa() || self.contexto.activa() {
            Some("Termina la operación en curso antes de descargar otro lote.")
        } else if catalogo.pantalla == Pantalla::Carga && edicion != Edicion::Integral {
            Some("Carga está disponible en Integral.")
        } else if !remoto {
            Some("Carga las opciones desde Chrome para ejecutar el lote.")
        } else if !conectado {
            Some(if edicion == Edicion::Lite {
                "Conecta la extensión Lite o la Integral desde la pestaña SITFA."
            } else {
                "Conecta la extensión Integral desde la pestaña SITFA."
            })
        } else if plan.is_none() {
            Some("Completa el alcance y las fechas del lote antes de descargar.")
        } else {
            None
        };
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            if activa {
                let pedido = self.cancelar.as_ref().is_some_and(|c| c.load(Ordering::SeqCst));
                if ui.add_enabled(!pedido, egui::Button::new("Cancelar")).clicked() {
                    if let Some(c) = &self.cancelar {
                        c.store(true, Ordering::SeqCst);
                    }
                }
                ui.spinner();
                ui.label(&self.estado);
            } else {
                let listo = impedimento.is_none();
                let boton = ui.add_enabled_ui(listo, |ui| theme::boton(ui, p, Icono::Descargar, "Descargar lote", theme::Estilo::Primario)).inner;
                if boton.clicked() {
                    if let (Some(puente), Some(conexion), Some(plan)) = (puente.clone(), conexion.clone(), plan) {
                        self.iniciar(ui.ctx(), puente, conexion, edicion, catalogo.clone(), plan.clone());
                    }
                }
                if let Some(texto) = impedimento {
                    ui.label(RichText::new(texto).color(p.muted));
                }
            }
        });
        if !self.filas.is_empty() {
            let n_ok = self.filas.iter().filter(|f| f.estado == EstadoFila::Lista).count();
            let n_vacia = self.filas.iter().filter(|f| f.estado == EstadoFila::Vacia).count();
            let n_curso = self.filas.iter().filter(|f| f.estado == EstadoFila::EnCurso).count();
            theme::card_subtle(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    theme::seccion(ui, p, "Mapa de avance por consulta");
                    ui.label(RichText::new(format!("● {n_ok} listas")).size(11.5).color(p.green));
                    if n_curso > 0 {
                        ui.label(RichText::new(format!("● {n_curso} en curso")).size(11.5).color(p.accent));
                    }
                    if n_vacia > 0 {
                        ui.label(RichText::new(format!("● {n_vacia} sin registros")).size(11.5).color(p.muted));
                    }
                });
                ui.add_space(4.0);
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = egui::vec2(4.0, 4.0);
                    for fila in &self.filas {
                        let color = match fila.estado {
                            EstadoFila::Lista => p.green,
                            EstadoFila::EnCurso => p.accent,
                            EstadoFila::Vacia => p.gray,
                        };
                        let (rect, resp) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
                        ui.painter().rect_filled(rect, 3.0, color);
                        resp.on_hover_text(format!("{}\n{}", fila.etiqueta, fila.detalle));
                    }
                });
            });
            ui.add_space(4.0);
            let row_h = ui.text_style_height(&egui::TextStyle::Body) + 4.0;
            egui::ScrollArea::vertical()
                .id_salt("avance del lote")
                .max_height(180.0)
                .show_rows(ui, row_h, self.filas.len(), |ui, rango| {
                    for fila in &self.filas[rango] {
                        let color = match fila.estado {
                            EstadoFila::EnCurso => p.text,
                            EstadoFila::Lista => p.green,
                            EstadoFila::Vacia => p.muted,
                        };
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(&fila.etiqueta).color(color));
                            ui.label(RichText::new(format!("· {}", fila.detalle)).color(p.muted));
                        });
                    }
                });
        }
        for aviso in &self.avisos {
            ui.label(RichText::new(aviso).color(p.amber));
        }
        if let Some(e) = &self.error {
            ui.label(RichText::new(e).color(p.red));
        }
        if let Some(fin) = &self.fin {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!(
                        "Descarga terminada · {} consultas · {} registros · {} XLS · {} PDF · {} sin registros",
                        fin.consultas, fin.registros, fin.archivos, fin.pdfs, fin.vacias
                    ))
                    .color(p.green),
                );
            });
        }
        if let Some(carpeta) = self.carpeta.clone().filter(|_| !activa) {
            if ui.button("Abrir carpeta del lote").clicked() {
                crate::ui::abrir_en_sistema(&carpeta);
            }
        }
        if edicion == Edicion::Integral && catalogo.pantalla == Pantalla::Seguimiento && remoto {
            // El paquete se arma desde un lote terminado: sin `fin`, una carpeta a medias no se ofrece.
            let listados = self.carpeta.clone().filter(|_| !activa && self.fin.is_some() && !self.salida_lite);
            let pausa = preferencias::limitar_pausa(f64::from(self.pausa));
            self.contexto.mostrar(ui, p, catalogo, lote, puente, listados, &self.destino, pausa, activa || self.flujo.activa(), plan_visible.is_some());
        }
    }
}

#[derive(Default)]
struct Conexion {
    puente: Option<Arc<Puente>>,
    pantalla: Pantalla,
    carga: Option<mpsc::Receiver<Result<Catalogo, String>>>,
    error: Option<String>,
}

impl Conexion {
    fn cerrar(&mut self) {
        self.carga = None;
        self.error = None;
        if let Some(puente) = self.puente.take() {
            puente.cerrar();
        }
    }

    fn catalogo(&mut self) -> Option<Catalogo> {
        match self.carga.as_ref()?.try_recv() {
            Ok(Ok(catalogo)) => {
                self.carga = None;
                Some(catalogo)
            }
            Ok(Err(e)) => {
                self.carga = None;
                self.error = Some(e);
                None
            }
            Err(mpsc::TryRecvError::Disconnected) => {
                self.carga = None;
                self.error = Some("Se interrumpió la carga del catálogo.".into());
                None
            }
            Err(mpsc::TryRecvError::Empty) => None,
        }
    }

    fn mostrar(&mut self, ui: &mut Ui, p: &Pal, edicion: Edicion, catalogo_remoto: bool) {
        let conectado_actual = self.puente.as_ref().is_some_and(|b| b.conectado());
        egui::CollapsingHeader::new("Conexión con Chrome")
            .default_open(!conectado_actual)
            .show(ui, |ui| {
                let paso1 = self.puente.is_some();
                let paso2 = conectado_actual;
                let paso3 = catalogo_remoto;
                ui.horizontal_wrapped(|ui| {
                    for (ok, texto) in [
                        (paso1, "1. Abrir conexión"),
                        (paso2, "2. Pegar código en Chrome"),
                        (paso3, "3. Cargar opciones"),
                    ] {
                        let color = if ok { p.green } else { p.muted };
                        let marca = if ok { "✓" } else { "○" };
                        ui.label(RichText::new(format!("{marca} {texto}")).size(12.0).color(color));
                    }
                });
                ui.add_space(4.0);
                let Some(puente) = self.puente.clone() else {
                    if ui.button("Abrir conexión local").clicked() {
                        match Puente::abrir() {
                            Ok(puente) => {
                                self.puente = Some(Arc::new(puente));
                                self.error = None;
                            }
                            Err(e) => self.error = Some(e),
                        }
                    }
                    if let Some(e) = &self.error {
                        ui.label(RichText::new(e).color(p.red));
                    }
                    return;
                };
                let conectado = puente.conectado();
                ui.ctx().request_repaint_after(Duration::from_millis(500));
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Copiar código").clicked() {
                        ui.ctx().copy_text(puente.codigo_conexion());
                    }
                    if ui.button("Cerrar conexión").clicked() {
                        self.cerrar();
                    }
                    if conectado {
                        ui.label(RichText::new("Chrome conectado").color(p.green));
                    } else {
                        ui.label("Pega el código en la extensión Integral o Lite de Flow Python.");
                    }
                });
                if self.puente.is_none() {
                    return;
                }
                ui.add_enabled_ui(conectado && self.carga.is_none(), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        let pantallas: &[Pantalla] = match edicion {
                            Edicion::Integral => &Pantalla::INTEGRAL,
                            Edicion::Lite => &Pantalla::LITE,
                        };
                        ComboBox::from_id_salt("pantalla de Chrome")
                            .selected_text(self.pantalla.etiqueta())
                            .show_ui(ui, |ui| {
                                for p in pantallas {
                                    ui.selectable_value(&mut self.pantalla, *p, p.etiqueta());
                                }
                            });
                        if ui.button("Cargar opciones de Chrome").clicked() {
                            let (envio, recepcion) = mpsc::channel();
                            let pantalla = self.pantalla;
                            let ctx = ui.ctx().clone();
                            std::thread::spawn(move || {
                                let _ = envio.send(puente.catalogo(edicion, pantalla));
                                ctx.request_repaint();
                            });
                            self.error = None;
                            self.carga = Some(recepcion);
                        }
                    });
                });
                if self.carga.is_some() {
                    ui.label("Cargando catálogo…");
                }
                if let Some(e) = &self.error {
                    ui.label(RichText::new(e).color(p.red));
                }
            });
    }
}

impl Descargador {
    pub fn abrir_dialogo(&mut self) {
        if let Some(path) = rfd::FileDialog::new()
            .set_title("Abrir catálogo de consultas")
            .add_filter("Catálogo JSON", &["json"])
            .pick_file()
        {
            self.cargar(&path);
        }
    }

    /// `Descargador.setup` de Flow Python: carpeta propia, ruta al portapapeles, Chrome en chrome://extensions.
    fn instalar_extension(&self, ctx: &egui::Context) -> Result<String, String> {
        use flow_rust::descargador::extension;
        let instalacion = extension::instalar_en_el_lugar(self.edicion, &extension::carpeta_base())?;
        let carpeta = &instalacion.carpeta;
        let edicion = if self.edicion == Edicion::Lite { "Lite" } else { "Integral" };
        let version = extension::version(self.edicion);
        let nota = if self.edicion == Edicion::Lite {
            " Si ya usas la extensión Integral, también sirve."
        } else {
            ""
        };
        let mensaje = match instalacion.cambio {
            // Nada cambió: no hay que tocar Chrome.
            extension::Cambio::SinCambios => Ok(format!(
                "La extensión {edicion} ya estaba al día (versión {version}) en {}. No hace falta hacer nada en Chrome.",
                carpeta.display()
            )),
            // La misma carpeta con archivos nuevos: Chrome solo necesita recargarla.
            extension::Cambio::Actualizada { de, a } => {
                // Abrir la página evita buscarla; el aviso explica qué pulsar.
                let _ = extension::abrir_extensiones_chrome();
                Ok(format!(
                    "La extensión {edicion} se actualizó de {de} a {a} en la misma carpeta ({}). No hace falta cargarla de nuevo: en chrome://extensions pulsa «Recargar» (↻) en su tarjeta y vuelve a pegar el código de «Conexión con Chrome».",
                    carpeta.display()
                ))
            }
            extension::Cambio::Nueva => {
                ctx.copy_text(carpeta.display().to_string());
                let chrome = if extension::abrir_extensiones_chrome() {
                    "Se abrió chrome://extensions."
                } else {
                    "Abre Chrome y escribe chrome://extensions en la barra de dirección."
                };
                let anteriores = if instalacion.anteriores.is_empty() {
                    String::new()
                } else {
                    " Las carpetas anteriores con la versión en el nombre siguen funcionando, pero ya no se actualizan: carga esta una sola vez y quita la antigua.".to_string()
                };
                Ok(format!(
                    "Extensión {edicion} {version} lista en {} (ruta copiada al portapapeles; es fija, las correcciones se aplican en ella). {chrome} Activa «Modo de desarrollador», pulsa «Cargar extensión sin empaquetar» y elige esa carpeta. Después entra a Seguimiento en SITFA, pulsa el icono de la extensión y pega el código de «Conexión con Chrome».{anteriores}",
                    carpeta.display()
                ))
            }
        };
        mensaje.map(|m: String| m + nota)
    }

    /// Antes de reiniciar Flow: detiene los puentes locales del Descargador.
    /// U12: carpeta de destino de descargas y paquetes (para Ajustes > Carpetas).
    pub fn destino(&self) -> String {
        self.ejecucion.destino.clone()
    }

    /// U12: cambia y guarda el destino; `Some(error)` si no se puede escribir en la carpeta.
    pub fn cambiar_destino(&mut self, destino: String) -> Option<String> {
        self.ejecucion.fijar_destino(destino);
        self.ejecucion.error.clone()
    }

    pub fn detener_conexiones(&mut self) {
        self.piloto.detener();
        self.conexion.cerrar();
    }

    pub fn cargar(&mut self, ruta: &Path) {
        let catalogo = std::fs::File::open(ruta)
            .map_err(|e| e.to_string())
            .and_then(|archivo| {
                serde_json::from_reader(std::io::BufReader::new(archivo)).map_err(|e| e.to_string())
            });
        match catalogo {
            Ok(catalogo) => {
                if self.conexion.carga.is_some() {
                    self.conexion.cerrar();
                }
                self.usar_catalogo(Some(catalogo), false);
            }
            Err(e) => self.error = Some(format!("No se pudo abrir el catálogo: {e}")),
        }
    }

    fn usar_catalogo(&mut self, catalogo: Option<Catalogo>, remoto: bool) {
        self.catalogo = catalogo;
        self.catalogo_remoto = remoto;
        self.seleccion = Seleccion::default();
        self.desde.clear();
        self.hasta.clear();
        self.perfil = None;
        self.error = None;
        self.lote = SeleccionLote::default();
        self.lote_desde.clear();
        self.lote_hasta.clear();
        self.todas_las_fechas = false;
        self.plan_pendiente = None;
        self.ejecucion.flujo.por_hoja = false;
        self.plan = None;
        self.plan_cache_clave = None;
        self.plan_cache = None;
        self.ultimo_tope_puente = None;
    }

    /// El paquete que la persona pidió abrir en Trabajo desde «Crear paquete de este lote…».
    pub fn paquete_para_trabajo(&mut self) -> Option<PathBuf> {
        self.ejecucion.contexto.abrir_en_trabajo.take().or_else(|| self.ejecucion.flujo.abrir_en_trabajo.take())
    }

    pub fn paquete_para_residencia(&mut self) -> Option<PathBuf> {
        self.ejecucion.contexto.abrir_en_residencia.take().or_else(|| self.ejecucion.flujo.abrir_en_residencia.take())
    }

    /// Estado resumido de la conexión con Chrome para la barra de estado global.
    pub fn estado_barra(&self) -> (bool, &'static str) {
        let conectado = self.conexion.puente.as_ref().is_some_and(|b| b.conectado());
        let etiqueta = match (conectado, self.edicion) {
            (true, Edicion::Integral) => "Chrome Integral",
            (true, Edicion::Lite) => "Chrome Lite",
            (false, Edicion::Integral) => "Chrome Integral · desconectado",
            (false, Edicion::Lite) => "Chrome Lite · desconectado",
        };
        (conectado, etiqueta)
    }

    pub fn activo_barra(&self) -> Option<&'static str> {
        if self.ejecucion.flujo.activa() {
            Some("Creando paquete CSMP…")
        } else if self.piloto.activo() {
            Some("Piloto de pestañas en curso…")
        } else if self.ejecucion.activa() {
            Some("Descargando lote…")
        } else if self.ejecucion.contexto.activa() {
            Some("Leyendo bitácoras…")
        } else if self.conjunta.recepcion.is_some() {
            Some("Descarga conjunta en curso…")
        } else {
            None
        }
    }

    pub fn mostrar(&mut self, ui: &mut Ui, p: &Pal) {
        self.ejecucion.recibir();
        self.conjunta.recibir();
        self.piloto.recibir();
        if let Some(carpeta) = flow_rust::descargador::flujo_csmp::tomar_solicitud() {
            if let Some(puente) = self.conexion.puente.clone().filter(|p| p.conectado() && self.conjunta.recepcion.is_none() && !self.piloto.activo() && !self.ejecucion.activa() && !self.ejecucion.contexto.activa() && !self.ejecucion.flujo.activa()) {
                if let Err(error) = self.conjunta.retomar(ui.ctx(), puente.clone(), self.piloto.conexion(puente), carpeta, self.ejecucion.pausa) { self.conjunta.mensajes.push(error); }
            } else {
                self.conjunta.mensajes.push("Conecta Chrome y termina la operación actual antes de retomar un flujo.".into());
            }
        }
        if let Some(catalogo) = self.conexion.catalogo() {
            self.usar_catalogo(Some(catalogo), true);
        }
        let ejecutando = self.ejecucion.activa() || self.ejecucion.contexto.activa() || self.ejecucion.flujo.activa() || self.conjunta.recepcion.is_some() || self.piloto.activo();
        if self.estaba_ejecutando && !ejecutando { self.resultados.invalidar_indice(); }
        self.estaba_ejecutando = ejecutando;
        self.resultados.solo_originales = self.edicion == Edicion::Lite;
        let terminada = self.ejecucion.terminada();
        self.resultados.ofrecer(ui.ctx(), terminada);

        let (chrome_ok, chrome_lbl) = self.estado_barra();
        let activo = self.activo_barra();
        crate::arte::con_ilustracion(ui, p, crate::arte::Arte::Paquete, 190.0, |ui| {
            theme::cabecera(ui, p, Some((1, "Descargar")), "Descargador", "Centro de misión · perfiles de consulta desde Chrome o catálogo JSON · cola dinámica y recuperación de lotes grandes.");
            ui.horizontal_wrapped(|ui| {
                theme::status_pill(ui, if chrome_ok { p.green } else { p.gray }, chrome_lbl, p, p.dark);
                if let Some(act) = activo {
                    theme::shield_badge(ui, p.accent, Icono::Reloj, act, p.dark);
                }
                theme::shield_badge(ui, p.green, Icono::Candado, "Lee con tu sesión · SITFA en solo lectura", p.dark);
            });
        });
        ui.add_space(6.0);
        ui.horizontal_wrapped(|ui| {
            theme::segmented_tab(ui, &mut self.tab, TabDescargador::Alcance, "1. Conexión y Alcance", p);
            theme::segmented_tab(ui, &mut self.tab, TabDescargador::Ejecucion, "2. Ejecución y Paquete", p);
            theme::segmented_tab(ui, &mut self.tab, TabDescargador::Resultados, "3. Historial y Resultados", p);
        });
        ui.add_space(8.0);

        let conectado = self.edicion == Edicion::Integral && self.conexion.puente.as_ref().is_some_and(|p| p.conectado());
        let seguimiento = self.catalogo.as_ref().is_some_and(|c| c.pantalla == Pantalla::Seguimiento) && self.catalogo_remoto;

        match self.tab {
            TabDescargador::Alcance => {
                theme::seccion(ui, p, "1. Alcance y filtros");
                theme::card(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.add_enabled_ui(!ejecutando, |ui| {
                        self.mostrar_perfiles(ui, p);
                        if self.edicion == Edicion::Integral {
                            let principal = self.conexion.puente.clone();
                            self.piloto.mostrar_conexiones(ui, p, principal.as_ref());
                            let pantalla = self.catalogo.as_ref().map_or(Pantalla::Seguimiento, |c| c.pantalla);
                            self.ejecucion.casilla_solo_lite(ui, p, pantalla);
                        }
                    });
                });
                if let Some(catalogo) = &self.catalogo {
                    if catalogo.pantalla != Pantalla::Carga || self.edicion == Edicion::Integral {
                        ui.add_space(8.0);
                        theme::card(p).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            egui::CollapsingHeader::new("Planificar lote")
                                .default_open(true)
                                .show(ui, |ui| {
                                    ui.add_enabled_ui(!ejecutando, |ui| {
                                        if mostrar_lote(
                                            ui,
                                            p,
                                            catalogo,
                                            self.edicion,
                                            &mut self.lote,
                                            (&mut self.lote_desde, &mut self.lote_hasta),
                                            &mut self.todas_las_fechas,
                                            &mut self.plan,
                                        ) {
                                            self.plan_pendiente = None;
                                        }
                                        let hoy = chrono::Local::now().date_naive();
                                        let favoritos = self.favoritos.get_or_insert_with(|| {
                                            Preferencias::cargar(&Preferencias::ruta()).favoritos.into_keys().collect()
                                        });
                                        ui.horizontal_wrapped(|ui| {
                                            ui.add(egui::TextEdit::singleline(&mut self.favorito_nombre).hint_text("Nombre del favorito").desired_width(180.0));
                                            if ui.button("Guardar favorito").on_hover_text("Guarda el alcance; las fechas se recalculan al aplicarlo").clicked() {
                                                let ruta = Preferencias::ruta();
                                                let mut prefs = Preferencias::cargar(&ruta);
                                                let resultado = plan_desde_campos(catalogo, self.edicion, &mut self.lote, &self.lote_desde, &self.lote_hasta, self.todas_las_fechas)
                                                    .and_then(|_| prefs.guardar_favorito(&self.favorito_nombre, catalogo.pantalla, &self.lote, self.ejecucion.conservar_filtros, hoy))
                                                    .and_then(|()| prefs.guardar(&ruta));
                                                self.favorito_mensaje = Some(resultado.map(|()| "Perfil guardado; recalcula el período al aplicarlo.".into()));
                                                *favoritos = prefs.favoritos.into_keys().collect();
                                            }
                                            if !favoritos.is_empty() {
                                                ComboBox::from_id_salt("favoritos")
                                                    .selected_text(if self.favorito_elegido.is_empty() { "Elegir favorito" } else { self.favorito_elegido.as_str() })
                                                    .show_ui(ui, |ui| {
                                                        for f in favoritos.iter() {
                                                            ui.selectable_value(&mut self.favorito_elegido, f.clone(), f);
                                                        }
                                                    });
                                                if ui.button("Aplicar").clicked() {
                                                    match Preferencias::cargar(&Preferencias::ruta()).aplicar_favorito(&self.favorito_elegido, catalogo, hoy) {
                                                        Ok((lote, retirados)) => {
                                                            if let Some((a, b)) = lote.fechas {
                                                                self.lote_desde = a.format("%d/%m/%Y").to_string();
                                                                self.lote_hasta = b.format("%d/%m/%Y").to_string();
                                                            } else {
                                                                self.lote_desde.clear();
                                                                self.lote_hasta.clear();
                                                            }
                                                            self.lote = lote;
                                                            // Un favorito sin fechas no sustituye la confirmación explícita.
                                                            self.todas_las_fechas = false;
                                                            self.plan_pendiente = None;
                                                            self.plan = None;
                                                            let mut texto = String::from("Favorito aplicado; revisa el alcance y las fechas.");
                                                            if !retirados.is_empty() {
                                                                texto.push_str(&format!(" Opciones retiradas: {}", retirados.join(", ")));
                                                            }
                                                            self.favorito_mensaje = Some(Ok(texto));
                                                        }
                                                        Err(e) => self.favorito_mensaje = Some(Err(e)),
                                                    }
                                                }
                                            }
                                        });
                                        match &self.favorito_mensaje {
                                            Some(Ok(t)) => { ui.label(RichText::new(t).color(p.green)); }
                                            Some(Err(e)) => { ui.label(RichText::new(e).color(p.red)); }
                                            None => {}
                                        }
                                        if ui
                                            .button("Recuperar pendientes de un lote…")
                                            .on_hover_text("Elige la carpeta de un lote incompleto: sus consultas faltantes se descargan desde la página 1 en un lote nuevo")
                                            .clicked()
                                        {
                                            if let Some(carpeta) = rfd::FileDialog::new().set_title("Carpeta del lote incompleto").pick_folder() {
                                                let edicion = self.edicion;
                                                match lote::pendientes(&carpeta).and_then(|p| catalogo.planificar_pendientes(edicion, &p)) {
                                                    Ok(plan) => {
                                                        if let Some((a, b)) = plan.fechas {
                                                            self.lote_desde = a.format("%d/%m/%Y").to_string();
                                                            self.lote_hasta = b.format("%d/%m/%Y").to_string();
                                                        } else {
                                                            self.lote_desde.clear();
                                                            self.lote_hasta.clear();
                                                        }
                                                        self.todas_las_fechas = false;
                                                        self.plan = None;
                                                        self.plan_pendiente = Some(plan);
                                                    }
                                                    Err(e) => { self.plan_pendiente = None; self.plan = Some(Err(e)); }
                                                }
                                            }
                                        }
                                    });
                                });
                        });
                    }
                }
            }
            TabDescargador::Ejecucion => {
                theme::card(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    theme::seccion(ui, p, "Modo de ejecución");
                    let modo_rapido = !self.ejecucion.evidencia;
                    ui.add_enabled_ui(!ejecutando, |ui| {
                        ui.horizontal_wrapped(|ui| {
                            if ui.selectable_label(modo_rapido, "Modo Rápido (2do plano, JSON sin PDF)").clicked() {
                                self.ejecucion.evidencia = false;
                                if self.edicion == Edicion::Integral {
                                    self.ejecucion.contexto.rapido.activado = true;
                                    self.ejecucion.contexto.rapido = self.ejecucion.contexto.rapido.limitado();
                                }
                                let ruta = Preferencias::ruta();
                                let mut prefs = Preferencias::cargar(&ruta);
                                prefs.pdf_sin_registros = false;
                                if self.edicion == Edicion::Integral {
                                    prefs.rapido = self.ejecucion.contexto.rapido;
                                }
                                let _ = prefs.guardar(&ruta);
                            }
                            if ui.selectable_label(!modo_rapido, "Modo Registro (respaldo completo con PDF)").clicked() {
                                self.ejecucion.evidencia = true;
                                self.ejecucion.contexto.rapido.activado = false;
                                let ruta = Preferencias::ruta();
                                let mut prefs = Preferencias::cargar(&ruta);
                                prefs.pdf_sin_registros = true;
                                prefs.rapido.activado = false;
                                let _ = prefs.guardar(&ruta);
                            }
                        });
                    });
                    ui.label(
                        RichText::new(if modo_rapido {
                            "2do plano estable: consultas sin registros acreditadas en JSON (SHA-256) sin capturar PDF ni traer Chrome al frente."
                        } else {
                            "Respaldo completo: captura pantallazo PDF en Chrome para cada consulta sin registros."
                        })
                        .color(p.muted),
                    );
                });
                ui.add_space(8.0);
                if let Some(catalogo) = &self.catalogo {
                    if catalogo.pantalla != Pantalla::Carga || self.edicion == Edicion::Integral {
                        theme::card(p).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            let clave_plan = (
                                self.edicion,
                                self.lote_desde.clone(),
                                self.lote_hasta.clone(),
                                self.todas_las_fechas,
                                self.lote.clone(),
                            );
                            if self.plan_cache_clave.as_ref() != Some(&clave_plan) || self.plan_cache.is_none() {
                                let calculado = plan_desde_campos(
                                    catalogo,
                                    self.edicion,
                                    &mut self.lote,
                                    &self.lote_desde,
                                    &self.lote_hasta,
                                    self.todas_las_fechas,
                                );
                                self.plan_cache = Some(calculado);
                                self.plan_cache_clave = Some((
                                    self.edicion,
                                    self.lote_desde.clone(),
                                    self.lote_hasta.clone(),
                                    self.todas_las_fechas,
                                    self.lote.clone(),
                                ));
                            }
                            let actual = self.plan_cache.as_ref().unwrap();
                            let plan_visible = actual.as_ref().ok();
                            if let Err(e) = actual {
                                ui.label(RichText::new(e).color(p.amber));
                            }
                            let rango = rango_visible(catalogo.pantalla, &self.lote_desde, &self.lote_hasta, self.todas_las_fechas);
                            if let Some(pendiente) = &self.plan_pendiente {
                                ui.label(format!("Descarga avanzada: {} consultas pendientes recuperadas.", pendiente.consultas.len()));
                                if ui.button("Descartar pendientes").clicked() { self.plan_pendiente = None; }
                            }
                            let plan = match &self.plan_pendiente {
                                Some(pendiente) if rango.as_ref().ok() == Some(&pendiente.fechas) => Some(pendiente),
                                Some(_) => None,
                                None => plan_visible,
                            };
                            let previo = self.ejecucion.contexto.rapido;
                            let ext_rapida = self.conexion.puente.as_ref().is_some_and(|p| p.soporta_rapido());
                            ui.add_enabled_ui(!ejecutando && self.edicion == Edicion::Integral, |ui| {
                                let rapido = &mut self.ejecucion.contexto.rapido;
                                ui.checkbox(&mut rapido.activado, "Modo Rápido Seguro (pausa adaptativa + tope 2–4)");
                                if rapido.activado {
                                    ui.horizontal_wrapped(|ui| {
                                        ui.label("Pausa sana (ms)");
                                        ui.add(egui::DragValue::new(&mut rapido.pausa_ms).range(preferencias::PAUSA_SANA_MIN_MS..=350));
                                        ui.label("Máximo de lecturas simultáneas");
                                        for n in 1..=preferencias::CONCURRENCIA_MAX { ui.selectable_value(&mut rapido.concurrencia, n, n.to_string()); }
                                    });
                                    if conectado && !ext_rapida {
                                        ui.label(
                                            RichText::new(format!("Aviso: Chrome sigue usando una extensión anterior y el Modo Rápido quedará desactivado. Pulsa «Instalar extensión…» y recárgala ({}) en chrome://extensions.", flow_rust::descargador::extension::version(Edicion::Integral)))
                                                .color(p.amber)
                                                .strong(),
                                        );
                                    } else if conectado && ext_rapida {
                                        ui.label(
                                            RichText::new("Extensión Integral con modo rápido activa · Modo Rápido listo.")
                                                .color(p.green),
                                        );
                                    }
                                }
                                ui.label("Protección de sesión SITFA: aumenta la pausa ante lentitud real y reduce a una lectura ante fallas. Usa la extensión Integral actualizada en Chrome.");
                            });
                            if previo != self.ejecucion.contexto.rapido {
                                self.ejecucion.contexto.rapido = self.ejecucion.contexto.rapido.limitado();
                                if let Some(e) = self.ejecucion.contexto.guardar_preferencias() { ui.label(e); }
                            }
                            // D13: el reparto baja el tope de la principal al límite global; al terminar se vuelve al elegido.
                            if ejecutando {
                                self.ultimo_tope_puente = None;
                            }
                            if !ejecutando {
                                if let Some(puente) = &self.conexion.puente {
                                    let tope = self.ejecucion.contexto.rapido.tope();
                                    if self.ultimo_tope_puente != Some(tope) {
                                        puente.configurar_concurrencia(tope);
                                        self.ultimo_tope_puente = Some(tope);
                                    }
                                } else {
                                    self.ultimo_tope_puente = None;
                                }
                            }
                            let opciones_paquete = flujo_paquete::Opciones {
                                consolidado: self.ejecucion.contexto.consolidado,
                                calendarios: self.ejecucion.contexto.calendarios,
                                historia: self.ejecucion.contexto.historia,
                                historico: self.ejecucion.contexto.historico,
                                historia_en_paquete: self.ejecucion.contexto.historia_en_paquete,
                                meses: self.ejecucion.contexto.meses,
                                informes: false,
                                fecha_informes: chrono::Local::now().date_naive(),
                                pdf_vacias: self.ejecucion.evidencia,
                                pausa: Duration::from_secs_f64(preferencias::limitar_pausa(f64::from(self.ejecucion.pausa))),
                                bitacoras: self.ejecucion.contexto.leer_bitacoras,
                                reutilizar: self.ejecucion.contexto.reutilizar,
                                reutilizar_horas: self.ejecucion.contexto.reutilizar_horas,
                                rapido: self.ejecucion.contexto.rapido,
                                solo_ingresos: None,
                            };
                            ui.add_enabled_ui(!self.piloto.activo() && self.conjunta.recepcion.is_none(), |ui| {
                                self.ejecucion.mostrar(
                                    ui,
                                    p,
                                    self.edicion,
                                    catalogo,
                                    plan,
                                    plan_visible,
                                    self.conexion.puente.clone(),
                                    self.conexion.puente.clone().map(|puente| self.piloto.conexion(puente)),
                                    self.catalogo_remoto,
                                    &self.lote,
                                    opciones_paquete,
                                );
                            });
                            if self.edicion == Edicion::Integral && seguimiento {
                                let ocupado = self.ejecucion.activa() || self.ejecucion.contexto.activa()
                                    || self.ejecucion.flujo.activa() || self.conjunta.recepcion.is_some();
                                let pausa = Duration::from_secs_f64(preferencias::limitar_pausa(f64::from(self.ejecucion.pausa)));
                                self.piloto.mostrar(ui, p, self.conexion.puente.clone(), plan_visible, ocupado,
                                    &self.ejecucion.destino, pausa);
                            }
                        });
                        ui.add_space(8.0);
                    }
                } else {
                    theme::card(p).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(RichText::new("Carga un catálogo desde Chrome o un JSON en «1. Conexión y Alcance» para ejecutar lotes o crear paquetes.").color(p.muted));
                        if self.edicion == Edicion::Integral {
                            let opciones = flujo_paquete::Opciones {
                                historia_en_paquete: self.ejecucion.contexto.historia_en_paquete,
                                consolidado: self.ejecucion.contexto.consolidado,
                                ..Default::default()
                            };
                            self.ejecucion.flujo.mostrar(ui, p, false, ejecutando, None, &self.lote, None, "", 0.0, opciones, None);
                        }
                    });
                    ui.add_space(8.0);
                }
                theme::card(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    theme::seccion(ui, p, "Descarga conjunta · todas las fechas");
                    ui.horizontal_wrapped(|ui| {
                        if ui.add_enabled(!ejecutando && conectado && seguimiento && !self.lote.tribunales.is_empty(), egui::Button::new("Descarga conjunta CSMP")).clicked() {
                            if self.lote.pestanas.len() != 1 || !matches!(self.lote.pestanas[0].as_str(), "Espera" | "Cumplimiento") {
                                self.conjunta.mensajes.push("Selecciona Espera o Cumplimiento para la descarga conjunta.".into());
                            } else if !matches!(rango_visible(Pantalla::Seguimiento, &self.lote_desde, &self.lote_hasta, self.todas_las_fechas), Ok(None)) {
                                self.conjunta.mensajes.push("La descarga conjunta CSMP usa todas las fechas. Marca esa opción expresamente o utiliza Consultar y crear paquete para un rango de ingresos.".into());
                            } else if let Some(puente) = self.conexion.puente.clone() {
                                self.conjunta.lanzar(ui.ctx(), puente.clone(), self.piloto.conexion(puente), PathBuf::from(&self.ejecucion.destino), self.lote.tribunales.clone(), self.lote.modalidades.clone(), self.lote.pestanas[0].clone(), chrono::Local::now().date_naive(), 60, None, self.ejecucion.pausa);
                            }
                        }
                        if ui.add_enabled(!ejecutando && conectado, egui::Button::new("Retomar flujo…")).clicked() {
                            if let (Some(carpeta), Some(puente)) = (rfd::FileDialog::new().set_title("Elegir carpeta de descarga conjunta").pick_folder(), self.conexion.puente.clone()) {
                                if let Err(error) = self.conjunta.retomar(ui.ctx(), puente.clone(), self.piloto.conexion(puente), carpeta, self.ejecucion.pausa) { self.conjunta.mensajes.push(error); }
                            }
                        }
                        if let Some(cancelar) = &self.conjunta.cancelar {
                            if ui.button("Cancelar descarga conjunta").clicked() { cancelar.store(true, Ordering::Relaxed); }
                        }
                    });
                    for mensaje in self.conjunta.mensajes.iter().rev().take(5).rev() { ui.label(mensaje); }
                });
            }
            TabDescargador::Resultados => {
                theme::seccion(ui, p, "3. Paquete y resultados");
                theme::card(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    self.resultados.mostrar(ui, p);
                });
            }
        }
        self.estaba_ejecutando |= self.ejecucion.activa() || self.ejecucion.contexto.activa() || self.ejecucion.flujo.activa() || self.conjunta.recepcion.is_some() || self.piloto.activo();
    }

    fn mostrar_perfiles(&mut self, ui: &mut Ui, p: &Pal) {
        {
            let edicion_anterior = self.edicion;
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.edicion, Edicion::Integral, "Integral");
                ui.selectable_value(&mut self.edicion, Edicion::Lite, "Lite");
                ui.separator();
                if ui.button("Abrir catálogo JSON…").clicked() {
                    self.abrir_dialogo();
                }
                if ui
                    .button("Instalar extensión…")
                    .on_hover_text("Copia la extensión de Chrome de esta edición en tu equipo y abre chrome://extensions")
                    .clicked()
                {
                    self.instalacion = Some(self.instalar_extension(ui.ctx()));
                }
            });
            match &self.instalacion {
                Some(Ok(texto)) => {
                    ui.label(RichText::new(texto).color(p.green));
                }
                Some(Err(e)) => {
                    ui.label(RichText::new(e).color(p.red));
                }
                None => {}
            }
            if edicion_anterior != self.edicion {
                self.conexion.cerrar();
                self.instalacion = None;
                self.conexion.pantalla = Pantalla::default();
                if self.catalogo_remoto {
                    self.usar_catalogo(None, false);
                }
                self.perfil = None;
                self.error = None;
                self.plan = None;
                self.plan_pendiente = None;
            }
            self.conexion.mostrar(ui, p, self.edicion, self.catalogo_remoto);
            if let Some(catalogo) = &self.catalogo {
                ui.add_space(10.0);
                theme::seccion(ui, p, catalogo.pantalla.etiqueta());
                let anterior = self.seleccion.clone();
                let habilitado =
                    self.edicion == Edicion::Integral || catalogo.pantalla != Pantalla::Carga;
                ui.add_enabled_ui(habilitado, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        mapa(
                            ui,
                            "Tribunal",
                            &catalogo.tribunales,
                            &mut self.seleccion.tribunal,
                        );
                        match catalogo.pantalla {
                            Pantalla::Seguimiento => {
                                opciones(
                                    ui,
                                    "Pestaña",
                                    catalogo.pestanas.iter().map(|s| (s.as_str(), s.as_str())),
                                    &mut self.seleccion.pestana,
                                );
                                if anterior.pestana != self.seleccion.pestana {
                                    self.seleccion.reporte.clear();
                                }
                                mapa(
                                    ui,
                                    "Modalidad",
                                    &catalogo.modalidades,
                                    &mut self.seleccion.modalidad,
                                );
                                match self.seleccion.pestana.as_str() {
                                    "Informes" => mapa(
                                        ui,
                                        "Tipo de informe",
                                        &catalogo.informes,
                                        &mut self.seleccion.reporte,
                                    ),
                                    "Cumplimiento" => opciones(
                                        ui,
                                        "Medidas",
                                        medidas(catalogo),
                                        &mut self.seleccion.reporte,
                                    ),
                                    _ => {}
                                }
                            }
                            Pantalla::Litigantes => {
                                mapa(ui, "Estado", &catalogo.estados, &mut self.seleccion.estado)
                            }
                            Pantalla::CalendarioInformes | Pantalla::CalendarioMedidas => {
                                mapa(ui, "Mes", &catalogo.meses, &mut self.seleccion.mes);
                                mapa(ui, "Año", &catalogo.anios, &mut self.seleccion.anio);
                            }
                            Pantalla::Carga => {
                                fecha(ui, "Desde", &mut self.desde);
                                fecha(ui, "Hasta", &mut self.hasta);
                                self.seleccion.desde = parse_date_text(&self.desde);
                                self.seleccion.hasta = parse_date_text(&self.hasta);
                            }
                        }
                    });
                    if anterior != self.seleccion {
                        self.perfil = None;
                        self.error = None;
                    }
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new("Consulta única: un tribunal, una pestaña y una modalidad. «Validar perfil» solo comprueba que SITFA acepta esa combinación. Para descargar varios a la vez, usa «Planificar lote» más abajo.")
                            .color(p.muted)
                            .size(12.5),
                    );
                    if theme::boton(ui, p, Icono::Usuario, "Validar perfil", theme::Estilo::Primario).clicked() {
                        match catalogo.preparar(self.edicion, &self.seleccion) {
                            Ok(perfil) => {
                                self.perfil = Some(perfil);
                                self.error = None;
                            }
                            Err(e) => {
                                self.perfil = None;
                                self.error = Some(e);
                            }
                        }
                    }
                });
                if !habilitado {
                    ui.label(RichText::new("Carga está disponible en Integral.").color(p.muted));
                }
            }
            if let Some(perfil) = &self.perfil {
                ui.label(RichText::new(&perfil.etiqueta).color(p.green));
            }
            if let Some(e) = &self.error {
                ui.label(RichText::new(e).color(p.red));
            }
        }
    }

    pub fn ejemplo_lite(&mut self, tab_idx: usize) {
        self.edicion = Edicion::Lite;
        self.ejemplo();
        self.tab = match tab_idx {
            1 => TabDescargador::Ejecucion,
            2 => TabDescargador::Resultados,
            _ => TabDescargador::Alcance,
        };
        self.resultados.solo_originales = true;
    }

    pub fn ejemplo(&mut self) {
        self.catalogo = serde_json::from_value(serde_json::json!({
            "pantalla": "seguimiento",
            "tribunales": {"ficticio": "Tribunal ficticio norte", "ficticio-sur": "Tribunal ficticio sur"},
            "pestanas": ["Cumplimiento", "Informes"], "modalidades": {"1": "Residencia", "2": "Ambulatorio"},
            "informes": {"i": "Por vencer"}, "medidas": {"m": "Vigentes"},
        }))
        .ok();
        self.seleccion = Seleccion {
            tribunal: "ficticio".into(),
            pestana: "Informes".into(),
            modalidad: "2".into(),
            reporte: "i".into(),
            ..Default::default()
        };
        self.perfil = self
            .catalogo
            .as_ref()
            .and_then(|c| c.preparar(self.edicion, &self.seleccion).ok());
        self.lote = SeleccionLote {
            tribunales: vec!["ficticio".into(), "ficticio-sur".into()],
            pestanas: vec!["Cumplimiento".into(), "Informes".into()],
            modalidades: vec!["2".into()],
            informes: vec!["i".into()],
            medidas: vec![TODAS_LAS_MEDIDAS.into()],
            ..Default::default()
        };
        self.lote_desde.clear();
        self.lote_hasta.clear();
        self.todas_las_fechas = true;
        self.plan_pendiente = None;
        self.plan = self.catalogo.as_ref().map(|c| c.planificar(self.edicion, &self.lote));
    }
}

/// Una sola fuente para preparar, descargar o empaquetar. No reutiliza el rango de una preparación anterior.
fn rango_visible(pantalla: Pantalla, desde: &str, hasta: &str, todas: bool) -> Result<Option<(chrono::NaiveDate, chrono::NaiveDate)>, String> {
    if matches!(pantalla, Pantalla::CalendarioInformes | Pantalla::CalendarioMedidas) {
        return Ok(None); // calendario: mes y año, no filtro de ingresos
    }
    if todas {
        if !desde.trim().is_empty() || !hasta.trim().is_empty() {
            return Err("Borra ambas fechas antes de elegir Todas las fechas.".into());
        }
        if pantalla == Pantalla::Carga { return Err("Carga requiere un rango de fechas.".into()); }
        return Ok(None);
    }
    let (a, b) = parse_date_text(desde).zip(parse_date_text(hasta))
        .ok_or("Completa Desde y Hasta con fechas válidas o marca Todas las fechas.")?;
    use chrono::Datelike;
    if a > b || [a, b].iter().any(|d| !(1900..=2100).contains(&d.year())) {
        return Err("Usa fechas entre 1900 y 2100, con Desde anterior o igual a Hasta.".into());
    }
    Ok(Some((a, b)))
}

fn plan_desde_campos(catalogo: &Catalogo, edicion: Edicion, lote: &mut SeleccionLote, desde: &str, hasta: &str, todas: bool) -> Result<PlanLote, String> {
    lote.fechas = None;
    lote.fechas = rango_visible(catalogo.pantalla, desde, hasta, todas)?;
    catalogo.planificar(edicion, lote)
}

fn mostrar_lote(
    ui: &mut Ui,
    p: &Pal,
    catalogo: &Catalogo,
    edicion: Edicion,
    lote: &mut SeleccionLote,
    (desde, hasta): (&mut String, &mut String),
    todas: &mut bool,
    plan: &mut Option<Result<PlanLote, String>>,
) -> bool {
    let mut cambio = marcas(
        ui,
        "Tribunales",
        pares(&catalogo.tribunales),
        &mut lote.tribunales,
    );
    match catalogo.pantalla {
        Pantalla::Seguimiento => {
            cambio |= marcas(
                ui,
                "Pestañas",
                PESTANAS
                    .into_iter()
                    .filter(|p| catalogo.pestanas.iter().any(|s| s == p))
                    .map(|p| (p, p)),
                &mut lote.pestanas,
            );
            cambio |= marcas(
                ui,
                "Modalidades",
                pares(&catalogo.modalidades).filter(|(k, _)| MODALIDADES.contains(k)),
                &mut lote.modalidades,
            );
            if lote.pestanas.iter().any(|s| s == "Informes") {
                cambio |= marcas(
                    ui,
                    "Tipos de informe",
                    pares(&catalogo.informes),
                    &mut lote.informes,
                );
            }
            if lote.pestanas.iter().any(|s| s == "Cumplimiento") {
                cambio |= marcas(ui, "Medidas", medidas(catalogo), &mut lote.medidas);
            }
        }
        Pantalla::Litigantes => {
            cambio |= marcas(ui, "Estados", pares(&catalogo.estados), &mut lote.estados);
        }
        Pantalla::CalendarioInformes | Pantalla::CalendarioMedidas => {
            cambio |= marcas(ui, "Meses", pares(&catalogo.meses), &mut lote.meses);
            let anterior = lote.anio.clone();
            ui.horizontal_wrapped(|ui| mapa(ui, "Año", &catalogo.anios, &mut lote.anio));
            cambio |= anterior != lote.anio;
        }
        Pantalla::Carga => {}
    }
    let mut descartar_pendientes = cambio;
    if !matches!(catalogo.pantalla, Pantalla::CalendarioInformes | Pantalla::CalendarioMedidas) {
        ui.label(RichText::new("Alcance de ingresos del lote").strong());
        let edito = ui.horizontal_wrapped(|ui| fecha(ui, "Desde", desde) | fecha(ui, "Hasta", hasta)).inner;
        if edito { *todas = false; }
        descartar_pendientes |= edito;
        cambio |= edito;
        if catalogo.pantalla != Pantalla::Carga {
            // No se borran fechas escritas automáticamente: la opción es excluyente.
            cambio |= ui.add_enabled(desde.trim().is_empty() && hasta.trim().is_empty(), egui::Checkbox::new(todas, "Todas las fechas")).changed();
        }
    }
    if cambio { *plan = None; }
    ui.add_space(6.0);
    if theme::boton(ui, p, Icono::Paquete, "Preparar lote", theme::Estilo::Primario).clicked() {
        *plan = Some(plan_desde_campos(catalogo, edicion, lote, desde, hasta, *todas));
        descartar_pendientes = true;
    }
    match plan.as_ref() {
        Some(Ok(plan)) => {
            ui.label(
                RichText::new(format!("Consultas preparadas ({})", plan.consultas.len()))
                    .color(p.green),
            );
            egui::ScrollArea::vertical()
                .max_height(150.0)
                .show(ui, |ui| {
                    for consulta in &plan.consultas {
                        ui.label(&consulta.etiqueta);
                    }
                });
        }
        Some(Err(e)) => {
            ui.label(RichText::new(e).color(p.red));
        }
        None => {}
    }
    descartar_pendientes
}

fn fecha(ui: &mut Ui, titulo: &str, texto: &mut String) -> bool {
    ui.label(titulo);
    ui.add(
        egui::TextEdit::singleline(texto)
            .desired_width(94.0)
            .hint_text("dd/mm/aaaa"),
    )
    .changed()
}

fn marcas<'a>(
    ui: &mut Ui,
    titulo: &str,
    lista: impl Iterator<Item = (&'a str, &'a str)>,
    elegidas: &mut Vec<String>,
) -> bool {
    let items: Vec<(&'a str, &'a str)> = lista.collect();
    ui.horizontal_wrapped(|ui| {
        ui.label(RichText::new(titulo).strong());
        let mut cambio = false;
        if items.len() > 1 {
            if ui.push_id((titulo, "todos"), |ui| ui.small_button("Todos")).inner.clicked() {
                let todas: Vec<String> = items.iter().map(|(k, _)| (*k).to_owned()).collect();
                if *elegidas != todas {
                    *elegidas = todas;
                    cambio = true;
                }
            }
            if ui.push_id((titulo, "ninguno"), |ui| ui.small_button("Ninguno")).inner.clicked() && !elegidas.is_empty() {
                elegidas.clear();
                cambio = true;
            }
        }
        for (clave, etiqueta) in items {
            let elegida = elegidas.iter().position(|s| s == clave);
            let mut marcada = elegida.is_some();
            if ui.checkbox(&mut marcada, etiqueta).changed() {
                if let Some(pos) = elegida {
                    elegidas.remove(pos);
                } else {
                    elegidas.push(clave.to_owned());
                }
                cambio = true;
            }
        }
        cambio
    })
    .inner
}

fn pares(lista: &BTreeMap<String, String>) -> impl Iterator<Item = (&str, &str)> {
    lista.iter().map(|(k, v)| (k.as_str(), v.as_str()))
}

fn medidas(catalogo: &Catalogo) -> impl Iterator<Item = (&str, &str)> {
    std::iter::once((TODAS_LAS_MEDIDAS, "Todas las medidas"))
        .chain(pares(&catalogo.medidas).filter(|(k, _)| *k != TODAS_LAS_MEDIDAS))
}

fn mapa(ui: &mut Ui, titulo: &str, lista: &BTreeMap<String, String>, valor: &mut String) {
    opciones(ui, titulo, pares(lista), valor);
}

fn opciones<'a>(
    ui: &mut Ui,
    titulo: &str,
    lista: impl Iterator<Item = (&'a str, &'a str)>,
    valor: &mut String,
) {
    let lista: Vec<_> = lista.collect();
    let texto = lista
        .iter()
        .find(|(k, _)| *k == valor.as_str())
        .map_or("Seleccionar…", |(_, v)| *v);
    ui.label(titulo);
    ComboBox::from_id_salt(titulo)
        .selected_text(texto)
        .show_ui(ui, |ui| {
            for (k, v) in lista {
                ui.selectable_value(valor, k.to_owned(), v);
            }
        });
}

/// E-D · D2 del Descargador: la pausa se limita a 0,5–10 s y destino, PDF sin registros y pausa se recuperan del perfil
/// al reconstruir la vista (simulación de reinicio), en un perfil aislado.
#[cfg(test)]
mod pruebas_interfaz {
    use super::*;

    /// C5 · D-04: marcar la historia la lleva al paquete; desmarcar el paquete después se respeta con aviso ámbar,
    /// también cuando la combinación viene guardada de una sesión anterior.
    #[test]
    fn historia_marcada_entra_al_paquete_y_avisa_si_queda_fuera() {
        assert!(historia_en_paquete_al_marcar(false, true, false), "al marcar la historia");
        assert!(!historia_en_paquete_al_marcar(true, true, false), "el usuario la desmarcó después");
        assert!(historia_en_paquete_al_marcar(true, true, true));
        assert!(!historia_en_paquete_al_marcar(false, false, false));
        assert!(aviso_historia_fuera_del_paquete(true, false).is_some_and(|t| t.contains("NO entrarán en Captura_CSMP.zip")));
        assert!(aviso_historia_fuera_del_paquete(true, true).is_none());
        assert!(aviso_historia_fuera_del_paquete(false, false).is_none());
    }

    #[test]
    fn ui_flujo_csmp_ofrece_accion_sin_conexion() {
        use egui_kittest::{kittest::Queryable, Harness};
        let (_candado, _) = crate::prueba_entorno::perfil_aislado();
        let pal = theme::pal(false);
        let mut h = Harness::builder().with_size(egui::Vec2::new(1200.0, 800.0))
            .build_ui_state(move |ui, vista: &mut Descargador| vista.mostrar(ui, &pal), Descargador::default());
        h.run();
        h.get_by_label("2. Ejecución y Paquete").click();
        h.run();
        assert!(h.state().catalogo.is_none());
        assert!(!h.get_by_label("Re-empaquetar desde respaldo…").is_disabled());
        assert!(h.get_by_label("Descarga conjunta CSMP").is_disabled());
        assert!(h.get_by_label("Retomar flujo…").is_disabled());
    }

    #[test]
    fn ui_flujo_csmp_retomar_desde_resultados() {
        use egui_kittest::{kittest::Queryable, Harness};
        let (_candado, perfil) = crate::prueba_entorno::perfil_aislado();
        let _ = flow_rust::descargador::flujo_csmp::tomar_solicitud();
        let carpeta = perfil.join("conjunto-ficticio");
        std::fs::create_dir_all(&carpeta).unwrap();
        std::fs::write(carpeta.join("flujo.json"), br#"{"estado":"INCOMPLETO","seleccion":{"modo":"Espera","corte":"2026-10-02"},"fases":{}}"#).unwrap();
        let mut estado = Resultados::default();
        estado.carpeta = carpeta.display().to_string();
        let pal = theme::pal(false);
        let mut h = Harness::builder().with_size(egui::Vec2::new(1200.0, 800.0))
            .build_ui_state(move |ui, vista: &mut Resultados| vista.mostrar(ui, &pal), estado);
        h.run();
        h.get_by_label("Ver descarga conjunta").click();
        h.run();
        h.get_by_label("Retomar pendientes").click();
        h.run();
        assert_eq!(flow_rust::descargador::flujo_csmp::tomar_solicitud(), Some(carpeta));
    }

    #[test]
    fn ui_descargador_limita_pausa_y_conserva_preferencias() {
        let (_candado, perfil) = crate::prueba_entorno::perfil_aislado();
        let ruta = Preferencias::ruta();
        assert!(ruta.starts_with(&perfil), "las preferencias de la prueba no están aisladas: {}", ruta.display());
        assert_eq!((PAUSA_MINIMA_S, PAUSA_MAXIMA_S), (0.5, 10.0));
        let destino = perfil.join("Destino ficticio").display().to_string();
        let mut resultados = Vec::new();
        for (pedida, esperada) in [(0.0, 0.5), (0.2, 0.5), (3.0, 3.0), (25.0, 10.0)] {
            Preferencias {
                destino: destino.clone(),
                pdf_sin_registros: true,
                pausa_consultas: pedida,
                ..Default::default()
            }
            .guardar(&ruta)
            .unwrap();
            let vista = Descargador::default();
            assert_eq!(vista.ejecucion.destino, destino);
            assert!(vista.ejecucion.evidencia, "PDF sin registros no se conservó");
            assert_eq!(f64::from(vista.ejecucion.pausa), esperada, "pausa pedida {pedida}");
            resultados.push(format!("{pedida}->{}", vista.ejecucion.pausa));
        }
        println!("D2_DESCARGADOR: pausas {}, destino y PDF conservados", resultados.join(" "));
    }

    struct Vista {
        contexto: Contexto,
        catalogo: Catalogo,
        lote: SeleccionLote,
        listados: Option<PathBuf>,
        destino: String,
    }

    fn reconstruir(destino: &Path, archivos: &Value) {
        use base64::Engine;
        for (ruta, b64) in archivos.as_object().unwrap() {
            let ruta = destino.join(ruta);
            std::fs::create_dir_all(ruta.parent().unwrap()).unwrap();
            std::fs::write(ruta, base64::engine::general_purpose::STANDARD.decode(b64.as_str().unwrap()).unwrap()).unwrap();
        }
    }

    /// E-Q6: la sección «Bitácoras y paquete» del Descargador (Integral, Seguimiento). Opciones con los valores por
    /// omisión de Python y persistentes; sin extensión no se puede leer; «Crear paquete» arma el paquete del lote con
    /// sus bitácoras, historia e histórico (carpetas del oráculo `paquete.json`, escenario «contexto») y lo informa.
    #[test]
    fn ui_descargador_bitacoras_y_paquete() {
        use egui_kittest::kittest::Queryable;
        use egui_kittest::Harness;
        let (_candado, perfil) = crate::prueba_entorno::perfil_aislado();
        let datos: Value = serde_json::from_str(include_str!("../tests/datos/paquete.json")).unwrap();
        let e = datos["escenarios"].as_array().unwrap().iter().find(|e| e["escenario"] == "contexto").unwrap();
        let base = perfil.join("eq6");
        let _ = std::fs::remove_dir_all(&base);
        let listados = base.join("lotes").join(e["lote"]["carpeta"].as_str().unwrap());
        let bitacoras = base.join("bitacoras").join(e["bitacoras"]["carpeta"].as_str().unwrap());
        reconstruir(&listados, &e["lote"]["archivos"]);
        reconstruir(&bitacoras, &e["bitacoras"]["archivos"]);
        let catalogo: Catalogo = serde_json::from_value(serde_json::json!({
            "pantalla": "seguimiento", "tribunales": {"49": "Juzgado de Familia Tomé"}, "pestanas": ["Cumplimiento"],
            "modalidades": {"2": "Ambulatorio"}, "informes": {"1": "Por vencer"}, "medidas": {"4": "Medidas por vencer"},
        }))
        .unwrap();
        let vista = Vista {
            contexto: Contexto::desde(&Preferencias::cargar(&Preferencias::ruta())),
            catalogo,
            lote: SeleccionLote {
                tribunales: vec!["49".into()],
                pestanas: vec!["Cumplimiento".into()],
                modalidades: vec!["2".into()],
                ..Default::default()
            },
            listados: None,
            destino: base.display().to_string(),
        };
        let pal = theme::pal(false);
        let mut h = Harness::builder().with_size(egui::Vec2::new(1200.0, 700.0)).build_ui_state(
            move |ui, v: &mut Vista| {
                let Vista { contexto, catalogo, lote, listados, destino } = v;
                contexto.mostrar(ui, &pal, catalogo, lote, None, listados.clone(), destino, 1.0, false, true);
            },
            vista,
        );
        h.run();
        // Flow Rust exige lecturas frescas por lote; calendario, historia e histórico no; 4 meses.
        let c = &h.state().contexto;
        assert_eq!((c.rapido.activado, c.calendarios, c.historia, c.historico, c.historia_en_paquete, c.meses, c.consolidado),
                   (false, false, false, false, true, 4, true));
        assert!(h.query_by_label("Historia en el paquete").is_none(), "«Historia en el paquete» solo con la historia elegida");
        h.get_by_label("Historia de la causa (prueba)").click();
        h.run();
        assert!(h.query_by_label("Historia en el paquete").is_some());
        assert!(h.query_by_label("Conecta la extensión Integral desde la pestaña SITFA.").is_some());
        assert!(h.query_by_label("Descarga el lote para crear su paquete.").is_some());
        // «Leer bitácoras» marcada por omisión; desmarcada, bloquea lo que depende de ella.
        const DEPENDIENTES: [&str; 5] = ["Reutilizar bitácoras ya leídas", "Calendario de informes",
            "Historia de la causa (prueba)", "Historia en el paquete", "Ingreso Histórico (Mejor Niñez)"];
        assert!(h.state().contexto.leer_bitacoras && !h.state().contexto.reutilizar);
        assert_eq!(h.state().contexto.reutilizar_horas, 12);
        h.get_by_label("Leer bitácoras").click();
        h.run();
        for etiqueta in DEPENDIENTES {
            assert!(h.get_by_label(etiqueta).is_disabled(), "{etiqueta}");
        }
        h.get_by_label("Leer bitácoras").click();
        h.run();
        for etiqueta in DEPENDIENTES {
            assert!(!h.get_by_label(etiqueta).is_disabled(), "{etiqueta}");
        }
        let leer = h.get_by_label("Leer bitácoras del lote");
        assert!(leer.is_disabled(), "sin extensión no se leen bitácoras");
        assert!(h.get_by_label("Reintentar lecturas fallidas…").is_disabled(), "sin extensión no se retoma");
        // `saved_batch`: el alcance para retomar sale del manifiesto del lote de bitácoras.
        let guardado = LoteBitacoras::guardado(&bitacoras).unwrap();
        assert_eq!((guardado.tribunales, guardado.modalidades, guardado.pestanas),
                   (vec!["49".to_string()], vec!["2".to_string()], vec!["Cumplimiento".to_string()]));
        assert!(LoteBitacoras::guardado(&listados).is_err(), "una carpeta de listados no es un lote de bitácoras");
        // E-Q7: los eventos del lote se ven como filas revisadas, estado y avisos.
        {
            let c = &mut h.state_mut().contexto;
            c.aplicar_avance("query", &serde_json::json!({"index": 1, "total": 2, "label": "Tribunal ficticio · Cumplimiento"}));
            c.aplicar_avance("diary_progress", &serde_json::json!({"pagina": 1, "registros": 1, "archivo": "b.html", "rit": "X-1-2099", "estado": "LEIDA"}));
            c.aplicar_avance("diary_progress", &serde_json::json!({"pagina": 2, "registros": 1, "archivo": "FALLIDA", "rit": "X-2-2099", "estado": "FALLIDA"}));
            c.aplicar_avance("warning", &serde_json::json!("Aviso ficticio del lote"));
        }
        h.run();
        for etiqueta in ["2 filas revisadas en el lote", "Página 1 · X-1-2099 · LEIDA", "Página 2 · X-2-2099 · FALLIDA", "Aviso ficticio del lote"] {
            assert!(h.query_by_label(etiqueta).is_some(), "falta «{etiqueta}»");
        }
        assert_eq!(h.state().contexto.estado, "Bitácora X-2-2099 · FALLIDA");
        // Preferencias: se guardan con las claves de Python y se recuperan al reconstruir la vista.
        h.state_mut().contexto.historico = true;
        h.state_mut().contexto.meses = 2;
        assert!(h.state().contexto.guardar_preferencias().is_none());
        let guardadas = Preferencias::cargar(&Preferencias::ruta());
        assert!(guardadas.leer_historia && guardadas.leer_historico && guardadas.meses_atras == 2);
        let crudo: Value = serde_json::from_slice(&std::fs::read(Preferencias::ruta()).unwrap()).unwrap();
        for clave in ["reutilizar_bitacoras", "leer_calendarios", "leer_historia", "leer_historico", "historia_en_paquete", "meses_atras"] {
            assert!(crudo.get(clave).is_some(), "falta la preferencia {clave}");
        }
        // Paquete del lote con las bitácoras recién leídas (el mismo `package_current_lot` que Python, 4 meses).
        h.state_mut().contexto.meses = 4;
        h.state_mut().contexto.consolidado = false; // el oráculo de Python se generó sin consolidado
        h.state_mut().listados = Some(listados.clone());
        h.state_mut().contexto.bitacoras = Some(serde_json::json!({
            "manifest": bitacoras.join("bitacoras.json").display().to_string(), "leidas": 2, "fallidas": 0, "consultas_fallidas": 0,
        }));
        h.run();
        assert!(!h.get_by_label("Crear paquete de este lote…").is_disabled());
        let destino = base.join("Captura_CSMP_prueba.zip");
        let ctx = h.ctx.clone();
        h.state_mut().contexto.crear_paquete(&ctx, listados.clone(), destino.clone());
        let inicio = std::time::Instant::now();
        while h.state().contexto.paquete.is_none() && h.state().contexto.error.is_none() {
            assert!(inicio.elapsed() < Duration::from_secs(30), "el paquete no terminó");
            std::thread::sleep(Duration::from_millis(20));
            h.step(); // el spinner repinta sin parar mientras trabaja el hilo
        }
        h.run();
        assert_eq!(h.state().contexto.error, None);
        let mut esperado = e["resultado"].clone();
        esperado["path"] = serde_json::json!(destino.to_string_lossy());
        let mut resultado = h.state().contexto.paquete.clone().unwrap();
        let aviso = resultado.as_object_mut().unwrap().remove("aviso_cobertura").unwrap();
        assert_eq!(resultado, esperado, "resultado distinto de package_current_lot");
        let mut zip = zip::ZipArchive::new(std::fs::File::open(&destino).unwrap()).unwrap();
        let manifiesto: Value = serde_json::from_reader(zip.by_name("manifest.json").unwrap()).unwrap();
        let mut consultas = String::new();
        std::io::Read::read_to_string(&mut zip.by_name("data/consultas.csv").unwrap(), &mut consultas).unwrap();
        // Diferencia declarada (D11): columnas opcionales de la última observación del Centro.
        let mut partes = std::collections::BTreeMap::from([("manifest.json".to_string(), manifiesto), ("data/consultas.csv".to_string(), Value::String(consultas))]);
        flow_rust::descargador::paquete::sin_ultima_observacion(&mut partes);
        let mut manifiesto = partes.remove("manifest.json").unwrap();
        assert_eq!(manifiesto["downloader"]["version"], flow_rust::descargador::extension::version(Edicion::Integral));
        manifiesto["downloader"]["version"] = e["paquete"]["manifest.json"]["downloader"]["version"].clone();
        assert_eq!(manifiesto, e["paquete"]["manifest.json"], "el paquete de la interfaz difiere del de Flow Python");
        assert!(h.query_by_label(&format!("Paquete creado: {}", destino.display())).is_some());
        assert!(h.query_by_label(e["resultado"]["reuse"].as_str().unwrap()).is_some());
        let aviso = aviso.as_str().unwrap();
        assert!(aviso.contains("HISTORICO_"), "{aviso}");
        assert!(h.query_by_label(aviso).is_some());
        assert!(h.query_by_label("Abrir carpeta del paquete").is_some());
        // «Abrir en Trabajo» deja el paquete listo para que `App` lo abra, una sola vez.
        assert!(h.state().contexto.abrir_en_trabajo.is_none());
        h.get_by_label("Abrir en Trabajo").click();
        h.run();
        assert_eq!(h.state().contexto.abrir_en_trabajo.as_deref(), Some(destino.as_path()));
        assert_eq!(h.state_mut().contexto.abrir_en_trabajo.take().as_deref(), Some(destino.as_path()));
        assert!(h.state().contexto.abrir_en_trabajo.is_none());
        // Con «XLSX consolidado», el lote de contexto no es apto para CSMP: el paquete sale sin libro y lo dice.
        h.state_mut().contexto.consolidado = true;
        let con_libro = base.join("Captura_CSMP_consolidado.zip");
        h.state_mut().contexto.crear_paquete(&ctx, listados.clone(), con_libro.clone());
        let inicio = std::time::Instant::now();
        while h.state().contexto.activa() {
            assert!(inicio.elapsed() < Duration::from_secs(30), "el paquete no terminó");
            std::thread::sleep(Duration::from_millis(20));
            h.step();
        }
        h.run();
        let reuse = h.state().contexto.paquete.as_ref().unwrap()["reuse"].as_str().unwrap().to_string();
        assert!(reuse.contains(" Sin XLSX consolidado: No apto para CSMP"), "{reuse}");
        assert!(h.query_by_label(&reuse).is_some());
        // Un destino existente nunca se reemplaza.
        h.state_mut().contexto.crear_paquete(&ctx, listados, destino.clone());
        h.run();
        assert_eq!(
            h.state().contexto.error.as_deref(),
            Some("Ese archivo ya existe. Elige un nombre nuevo para no reemplazar otro paquete.")
        );
        let _ = std::fs::remove_dir_all(&base);
        println!("E-Q6_DESCARGADOR: opciones, preferencias, impedimentos y paquete del lote verificados");
    }

    /// E-Q9 · Con Seguimiento, «Paquete en una acción» es la acción principal: ofrece «Consultar y crear paquete» y
    /// «Retomar paquete…», muestra el error de la extensión y no deja hilos colgados.
    /// E-Q10 · Con «Un paquete por hoja» la sección lista cada ZIP con «Abrir carpeta» y «Abrir en Trabajo».
    #[test]
    fn plan_vigente_sin_preparar_y_despues_de_editar() {
        let catalogo: Catalogo = serde_json::from_value(serde_json::json!({
            "pantalla": "seguimiento", "tribunales": {"901": "Tribunal Ficticio"},
            "pestanas": ["Cumplimiento", "Espera"], "modalidades": {"2": "Ambulatorio"},
            "informes": {"1": "Por vencer"}, "medidas": {"4": "Medidas por vencer"},
        })).unwrap();
        let mut lote = SeleccionLote {
            tribunales: vec!["901".into()], pestanas: vec!["Cumplimiento".into()],
            modalidades: vec!["2".into()], informes: vec!["1".into()],
            medidas: vec![TODAS_LAS_MEDIDAS.into()], ..Default::default()
        };
        let primero = plan_desde_campos(&catalogo, Edicion::Integral, &mut lote, "01/11/2026", "26/11/2026", false).unwrap();
        assert_eq!(primero.fechas, Some(("2026-11-01".parse().unwrap(), "2026-11-26".parse().unwrap())));
        let segundo = plan_desde_campos(&catalogo, Edicion::Integral, &mut lote, "03/11/2026", "20/11/2026", false).unwrap();
        assert_eq!(segundo.fechas, Some(("2026-11-03".parse().unwrap(), "2026-11-20".parse().unwrap())));
        assert_ne!(primero.fechas, segundo.fechas);
        for (a, b, todas) in [("", "", false), ("03/11/2026", "", false), ("31/11/2026", "20/11/2026", false), ("26/11/2026", "01/11/2026", false), ("01/11/2026", "", true)] {
            assert!(plan_desde_campos(&catalogo, Edicion::Integral, &mut lote, a, b, todas).is_err());
            assert!(lote.fechas.is_none());
        }
        assert!(plan_desde_campos(&catalogo, Edicion::Integral, &mut lote, "", "", true).unwrap().fechas.is_none());
    }

    #[test]
    fn ui_flujo_un_paquete_por_hoja() {
        use egui_kittest::kittest::Queryable;
        use egui_kittest::Harness;

        let catalogo: Catalogo = serde_json::from_value(serde_json::json!({
            "pantalla": "seguimiento", "tribunales": {"901": "Juzgado de Familia Ficticio Norte"},
            "pestanas": ["Cumplimiento", "Espera"], "modalidades": {"2": "Ambulatorio"},
            "informes": {"1": "Por vencer"}, "medidas": {"4": "Medidas por vencer"},
        }))
        .unwrap();
        let lote = SeleccionLote {
            tribunales: vec!["901".into()],
            pestanas: vec!["Cumplimiento".into(), "Espera".into()],
            modalidades: vec!["2".into()],
            informes: vec!["1".into()],
            medidas: vec![flow_rust::descargador::TODAS_LAS_MEDIDAS.into()],
            ..Default::default()
        };
        let flujo = Flujo {
            por_hoja: true,
            resultados: vec![
                serde_json::json!({"path": "C:/destino/Paquete CSMP A/Captura_CSMP.zip", "partial": false}),
                serde_json::json!({"path": "C:/destino/Paquete CSMP B/Captura_CSMP.zip", "partial": true}),
            ],
            ..Default::default()
        };
        let pal = theme::pal(false);
        let catalogo_pantalla = catalogo.clone();
        let lote_pantalla = SeleccionLote {
            tribunales: lote.tribunales.clone(),
            pestanas: lote.pestanas.clone(),
            modalidades: lote.modalidades.clone(),
            informes: lote.informes.clone(),
            medidas: lote.medidas.clone(),
            ..Default::default()
        };
        let mut h = Harness::builder().with_size(egui::Vec2::new(1200.0, 700.0)).build_ui_state(
            move |ui, f: &mut Flujo| {
                f.mostrar(
                    ui, &pal, true, false, Some(&catalogo_pantalla), &lote_pantalla, None, "C:/destino", 0.0,
                    flujo_paquete::Opciones::default(), None,
                );
            },
            flujo,
        );
        h.run();
        assert!(h.query_by_label("2 paquete(s), uno por hoja:").is_some(), "falta la lista");
        assert_eq!(h.get_all_by_label("Abrir carpeta").count(), 2);
        assert_eq!(h.get_all_by_label("Abrir en Trabajo").count(), 2);
        h.get_by_label("Un paquete por hoja").click();
        h.run();
        assert!(!h.state().por_hoja);
        h.get_by_label("Un paquete por hoja").click();
        h.run();
        assert!(h.state().por_hoja);
        assert!(h.query_by_label("2 hojas / 2 paquetes previstos").is_some());
    }

    #[test]
    fn ui_flujo_consultar_y_crear_paquete() {
        use egui_kittest::kittest::Queryable;
        use egui_kittest::Harness;

        struct SinExtension;
        impl lote::Conexion for SinExtension {
            fn llamar(&self, _comando: &str, _payload: Value, _plazo: Duration) -> Result<Value, String> {
                Err("Carga en Chrome la extensión Flow Python de la edición elegida (2.9.0) y vuelve a conectar.".into())
            }
        }

        let (_candado, perfil) = crate::prueba_entorno::perfil_aislado();
        let catalogo: Catalogo = serde_json::from_value(serde_json::json!({
            "pantalla": "seguimiento", "tribunales": {"901": "Juzgado de Familia Ficticio Norte"},
            "pestanas": ["Cumplimiento"], "modalidades": {"2": "Ambulatorio"},
            "informes": {"1": "Por vencer"}, "medidas": {"4": "Medidas por vencer"},
        }))
        .unwrap();
        let lote = SeleccionLote {
            tribunales: vec!["901".into()],
            pestanas: vec!["Cumplimiento".into()],
            modalidades: vec!["2".into()],
            informes: vec!["1".into()],
            medidas: vec![flow_rust::descargador::TODAS_LAS_MEDIDAS.into()],
            ..Default::default()
        };
        let plan = catalogo.planificar(Edicion::Integral, &lote).unwrap();
        let alcance = LoteBitacoras {
            tribunales: vec!["901".into()],
            modalidades: vec!["2".into()],
            pestanas: vec!["Cumplimiento".into()],
            fechas: None,
        };
        let destino = perfil.join("paquete-en-una-accion");
        let mut flujo = Flujo::default();
        let ctx = egui::Context::default();
        flujo.lanzar(
            &ctx,
            Arc::new(SinExtension),
            catalogo.clone(),
            plan,
            alcance,
            destino.clone(),
            flujo_paquete::Opciones { pausa: Duration::ZERO, ..Default::default() },
        );
        let inicio = std::time::Instant::now();
        while flujo.error.is_none() && flujo.activa() {
            assert!(inicio.elapsed() < Duration::from_secs(30), "el flujo no terminó");
            flujo.recibir();
            std::thread::sleep(Duration::from_millis(20));
        }
        assert!(flujo.error.as_deref().unwrap().contains("extensión"), "{:?}", flujo.error);
        let pal = theme::pal(false);
        let catalogo_pantalla = catalogo.clone();
        let lote_pantalla = SeleccionLote {
            tribunales: lote.tribunales.clone(),
            pestanas: lote.pestanas.clone(),
            modalidades: lote.modalidades.clone(),
            ..Default::default()
        };
        let mut h = Harness::builder().with_size(egui::Vec2::new(1200.0, 700.0)).build_ui_state(
            move |ui, f: &mut Flujo| {
                f.mostrar(ui, &pal, true, false, Some(&catalogo_pantalla), &lote_pantalla, None, "", 0.0, flujo_paquete::Opciones::default(), None);
            },
            flujo,
        );
        h.run();
        assert!(h.query_by_label("Consultar y crear paquete").is_some(), "falta la acción principal");
        assert!(h.query_by_label("Retomar paquete…").is_some(), "falta retomar");
        assert!(h.state().resultado.is_none());
        let _ = std::fs::remove_dir_all(&destino);
    }

    /// Petición HTTP mínima al puente local, como la haría la ventana de conexión de la extensión.
    fn pedir_al_puente(puente: &Puente, metodo: &str, ruta: &str, cuerpo: &str) -> Value {
        use std::io::{Read, Write};
        let codigo = puente.codigo_conexion();
        let (puerto, clave) = codigo.split_once('-').unwrap();
        let mut red = std::net::TcpStream::connect(format!("127.0.0.1:{puerto}")).unwrap();
        red.set_read_timeout(Some(Duration::from_secs(40))).unwrap();
        let entidad = if metodo == "POST" {
            format!("Content-Type: application/json\r\nContent-Length: {}\r\n", cuerpo.len())
        } else {
            String::new()
        };
        write!(
            red,
            "{metodo} {ruta} HTTP/1.1\r\nHost: 127.0.0.1:{puerto}\r\nX-Sitfa-Code: {clave}\r\nX-Sitfa-Extension: {}\r\nConnection: close\r\n{entidad}\r\n{cuerpo}",
            "a".repeat(32)
        )
        .unwrap();
        let mut respuesta = String::new();
        red.read_to_string(&mut respuesta).unwrap();
        serde_json::from_str(respuesta.split_once("\r\n\r\n").unwrap().1).unwrap()
    }

    /// B6.3: Lite conectado con la extensión Integral deja habilitada la descarga.
    #[test]
    fn ui_lite_con_extension_integral_habilita_la_descarga() {
        use egui_kittest::{kittest::Queryable, Harness};
        let (_candado, perfil) = crate::prueba_entorno::perfil_aislado();
        let puente = Arc::new(Puente::abrir().unwrap());
        assert_eq!(pedir_al_puente(&puente, "POST", "/connect", "{}")["ok"], true);
        let verificacion = {
            let puente = puente.clone();
            std::thread::spawn(move || puente.verificar(Edicion::Lite))
        };
        let tarea = loop {
            let tarea = pedir_al_puente(&puente, "GET", "/next", "");
            if tarea["idle"] != true {
                break tarea;
            }
        };
        assert_eq!(tarea["command"], "capabilities");
        let incluida = flow_rust::descargador::extension::version(Edicion::Integral);
        let respuesta = serde_json::json!({"id": tarea["id"], "ok": true, "result": {
            "tipo": "CSMP_RUS_CAPACIDADES", "version": "2.9.0", "escritura_rus": false, "flow_rust_rapido": 2,
            "version_manifiesto": incluida,
            "protocolos": {"bitacoras_lectura": 1, "descarga_conjunta": 1, "pdf_seleccion": 1, "pdf_copia_fija": 1,
                "calendario_lectura": 1, "historia_lectura": 1, "historico_lectura": 2, "search_and_download": 1},
        }});
        assert_eq!(pedir_al_puente(&puente, "POST", "/complete", &respuesta.to_string())["ok"], true);
        verificacion.join().unwrap().unwrap();
        assert_eq!(puente.extension_detectada(), Some(flow_rust::descargador::ExtensionDetectada::Integral));
        assert!(puente.soporta_search_and_download() && !puente.soporta_rapido());

        let catalogo: Catalogo = serde_json::from_value(serde_json::json!({
            "pantalla": "seguimiento", "tribunales": {"901": "Juzgado de Familia Ficticio Norte"},
            "pestanas": ["Espera"], "modalidades": {"1": "Residencia"},
            "informes": {"1": "Por vencer"}, "medidas": {"4": "Medidas por vencer"},
        }))
        .unwrap();
        let mut vista = Descargador::default();
        vista.edicion = Edicion::Lite;
        vista.lote = SeleccionLote {
            tribunales: vec!["901".into()],
            pestanas: vec!["Espera".into()],
            modalidades: vec!["1".into()],
            ..Default::default()
        };
        vista.todas_las_fechas = true;
        vista.plan = Some(catalogo.planificar(Edicion::Lite, &vista.lote));
        vista.catalogo = Some(catalogo);
        vista.catalogo_remoto = true;
        vista.conexion.puente = Some(puente.clone());
        vista.ejecucion.destino = perfil.join("lite-integral").display().to_string();
        let pal = theme::pal(false);
        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(1200.0, 900.0))
            .build_ui_state(move |ui, vista: &mut Descargador| vista.mostrar(ui, &pal), vista);
        h.step();
        h.get_by_label("2. Ejecución y Paquete").click();
        h.step();
        h.step();
        assert!(!h.get_by_label("Descargar lote").is_disabled());
        puente.cerrar();
        h.step();
        assert!(h.get_by_label("Descargar lote").is_disabled(), "sin conexión se deshabilita");
        assert!(h.query_by_label("Conecta la extensión Lite o la Integral desde la pestaña SITFA.").is_some());
    }

    /// C1: la casilla «Solo documentos Lite» está en Integral, persiste y se deshabilita en Carga.
    #[test]
    fn ui_solo_documentos_lite_persiste_y_no_vale_en_carga() {
        use egui_kittest::{kittest::Queryable, Harness};
        const CASILLA: &str = "Solo documentos Lite (XLS por consulta y PDF de vacías, con los nombres de Lite)";
        let (_candado, _) = crate::prueba_entorno::perfil_aislado();
        let _ = std::fs::remove_file(Preferencias::ruta());
        let pal = theme::pal(false);
        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(1200.0, 900.0))
            .build_ui_state(move |ui, vista: &mut Descargador| vista.mostrar(ui, &pal), Descargador::default());
        h.run();
        assert!(!h.state().ejecucion.formato_lite);
        h.get_by_label(CASILLA).click();
        h.run();
        assert!(h.state().ejecucion.formato_lite);
        assert!(Preferencias::cargar(&Preferencias::ruta()).formato_lite);
        let ejecucion = &h.state().ejecucion;
        assert!(ejecucion.salida_solo_lite(Edicion::Integral, Pantalla::Seguimiento));
        assert!(!ejecucion.salida_solo_lite(Edicion::Integral, Pantalla::Carga));
        assert!(!ejecucion.salida_solo_lite(Edicion::Lite, Pantalla::Seguimiento));
        h.state_mut().catalogo = Some(
            serde_json::from_value(serde_json::json!({"pantalla": "carga", "tribunales": {"901": "Tribunal Ficticio"}})).unwrap(),
        );
        h.run();
        assert!(h.get_by_label(CASILLA).is_disabled());
        let _ = std::fs::remove_file(Preferencias::ruta());
    }

    #[test]
    fn ui_selector_modo_rapido_vs_modo_registro_sincroniza_preferencias() {
        use egui_kittest::{kittest::Queryable, Harness};
        let (_candado, _) = crate::prueba_entorno::perfil_aislado();
        let pal = theme::pal(false);
        let mut h = Harness::builder()
            .with_size(egui::Vec2::new(1200.0, 800.0))
            .build_ui_state(move |ui, vista: &mut Descargador| vista.mostrar(ui, &pal), Descargador::default());
        h.run();
        h.get_by_label("2. Ejecución y Paquete").click();
        h.run();
        // Por omisión: JSON sin PDF (evidencia = false).
        assert!(!h.state().ejecucion.evidencia);
        h.get_by_label("Modo Registro (respaldo completo con PDF)").click();
        h.run();
        assert!(h.state().ejecucion.evidencia);
        assert!(!h.state().ejecucion.contexto.rapido.activado);
        assert!(Preferencias::cargar(&Preferencias::ruta()).pdf_sin_registros);
        h.get_by_label("Modo Rápido (2do plano, JSON sin PDF)").click();
        h.run();
        assert!(!h.state().ejecucion.evidencia);
        assert!(h.state().ejecucion.contexto.rapido.activado);
        let prefs = Preferencias::cargar(&Preferencias::ruta());
        assert!(!prefs.pdf_sin_registros);
        assert!(prefs.rapido.activado);
    }
}

#[cfg(test)]
#[test]
fn evento_conjunto_legible() {
    assert_eq!(evento_conjunto(Evento::Plan(3)), "Consultas planificadas: 3");
    assert_eq!(evento_conjunto(Evento::Pagina { consulta: "Sintética".into(), pagina: 2, total: 4 }), "Sintética: página 2 de 4");
}
