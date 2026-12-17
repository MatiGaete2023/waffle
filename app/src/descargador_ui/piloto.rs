use crate::theme::Pal;
use egui::{RichText, Ui};
use flow_rust::descargador::{lote, multiventana, piloto, PlanLote, Puente};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::Duration;

enum Mensaje {
    Avance(piloto::Evento),
    Termino(Result<piloto::Medidas, String>),
    Comparacion(Result<piloto::Comparacion, String>),
}

#[derive(Default)]
pub struct Piloto {
    adicionales: [Option<Arc<Puente>>; piloto::PESTANAS - 1],
    usar_tres: bool,
    recepcion: Option<mpsc::Receiver<Mensaje>>,
    cancelar: Option<Arc<AtomicBool>>,
    avance: [String; piloto::PESTANAS],
    error: Option<String>,
    carpeta: Option<PathBuf>,
    referencia: Option<PathBuf>,
    medidas: Option<piloto::Medidas>,
    comparacion: Option<piloto::Comparacion>,
}

impl Piloto {
    pub fn activo(&self) -> bool {
        self.recepcion.is_some()
    }

    /// Cancela la medición en curso y cierra los puentes adicionales.
    pub fn detener(&mut self) {
        if let Some(cancelar) = &self.cancelar {
            cancelar.store(true, Ordering::SeqCst);
        }
        for puente in self.adicionales.iter_mut().filter_map(Option::take) {
            puente.cerrar();
        }
    }

    pub fn recibir(&mut self) {
        let Some(rx) = &self.recepcion else { return };
        loop {
            match rx.try_recv() {
                Ok(Mensaje::Avance(piloto::Evento::Carpeta(ruta))) => self.carpeta = Some(ruta),
                Ok(Mensaje::Avance(piloto::Evento::Avance { pestana, texto })) => {
                    if let Some(valor) = self.avance.get_mut(pestana) {
                        *valor = texto;
                    }
                }
                Ok(Mensaje::Termino(resultado)) => {
                    match resultado {
                        Ok(m) => {
                            if m.pestanas == 1 {
                                self.referencia = self.carpeta.clone();
                            }
                            self.medidas = Some(m);
                        }
                        Err(error) => self.error = Some(error),
                    }
                    break;
                }
                Ok(Mensaje::Comparacion(resultado)) => {
                    match resultado {
                        Ok(c) => self.comparacion = Some(c),
                        Err(error) => self.error = Some(error),
                    }
                    break;
                }
                Err(mpsc::TryRecvError::Empty) => return,
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.error =
                        Some("Se interrumpió el piloto. Revisa la carpeta de la medición.".into());
                    break;
                }
            }
        }
        self.recepcion = None;
        self.cancelar = None;
    }

    fn iniciar(
        &mut self,
        ui: &Ui,
        puentes: Vec<Arc<Puente>>,
        plan: PlanLote,
        destino: PathBuf,
        pausa: Duration,
    ) {
        let (tx, rx) = mpsc::channel();
        let cancelar = Arc::new(AtomicBool::new(false));
        self.recepcion = Some(rx);
        self.cancelar = Some(cancelar.clone());
        self.avance = Default::default();
        self.error = None;
        self.carpeta = None;
        self.medidas = None;
        self.comparacion = None;
        let ctx = ui.ctx().clone();
        std::thread::spawn(move || {
            let resultado =
                piloto::ejecutar(&puentes, &plan, &destino, pausa, &cancelar, &|evento| {
                    let _ = tx.send(Mensaje::Avance(evento));
                    ctx.request_repaint();
                });
            let _ = tx.send(Mensaje::Termino(resultado));
            ctx.request_repaint();
        });
    }

    fn comparar(&mut self, ui: &Ui, una: PathBuf, tres: PathBuf) {
        let (tx, rx) = mpsc::channel();
        self.recepcion = Some(rx);
        self.error = None;
        self.comparacion = None;
        let ctx = ui.ctx().clone();
        std::thread::spawn(move || {
            let _ = tx.send(Mensaje::Comparacion(piloto::comparar(&una, &tres)));
            ctx.request_repaint();
        });
    }

    pub fn conexion(&self, principal: Arc<Puente>) -> Arc<dyn lote::Conexion + Send + Sync> {
        // Se reparte entre la principal y las adicionales abiertas; las que no respondan se excluyen al iniciar.
        let adicionales: Vec<_> = self.adicionales.iter().flatten().cloned().collect();
        if self.usar_tres && !adicionales.is_empty() {
            Arc::new(multiventana::Conexion { principal, adicionales })
        } else {
            principal
        }
    }

    pub fn mostrar_conexiones(&mut self, ui: &mut Ui, p: &Pal, principal: Option<&Arc<Puente>>) {
        // 17-dic-2026: cada conexión sabe su número (la extensión lo muestra: «Conexión 5 de 6»).
        let total = 1 + self.adicionales.iter().flatten().count();
        if let Some(principal) = principal {
            principal.numerar(1, total);
        }
        for (i, extra) in self.adicionales.iter().enumerate() {
            if let Some(puente) = extra {
                puente.numerar(i + 2, total);
            }
        }
        let actual = self
            .adicionales
            .iter()
            .flatten()
            .filter(|p| p.conectado())
            .count();
        egui::CollapsingHeader::new("Descarga con varias pestañas")
            .default_open(self.usar_tres)
            .show(ui, |ui| {
                ui.checkbox(&mut self.usar_tres, format!("Usar varias pestañas en las descargas (hasta {})", piloto::PESTANAS));
                ui.label(format!("La conexión 1 es la principal. Abre SITFA en hasta {} pestañas más (ideal: una ventana por pestaña) y pega un código distinto en cada una. Extensión Integral {}.", piloto::PESTANAS - 1, flow_rust::descargador::extension::version(flow_rust::descargador::Edicion::Integral)));
                // U10 (D13): el total efectivo con el límite global; más pestañas no suben la carga sobre SITFA.
                let n = 1 + actual;
                let tope = flow_rust::descargador::preferencias::tope_por_pestana(flow_rust::descargador::preferencias::CONCURRENCIA_MAX, n);
                ui.label(RichText::new(format!(
                    "Con {n} pestaña(s): hasta {tope} lecturas simultáneas por pestaña en bitácoras, {} en total (límite global {}).",
                    n * tope, flow_rust::descargador::preferencias::CONCURRENCIA_GLOBAL_DEFECTO
                )).color(p.muted).size(12.0));
                ui.label("Los listados y, en «Consultar y crear paquete», las bitácoras con calendarios, historia e histórico se reparten entre las conexiones (por tribunal, modalidad o pestaña). Con PDF o filtros del formulario se usa la pestaña principal.");
                ui.ctx().request_repaint_after(Duration::from_millis(500));
                for (i, extra) in self.adicionales.iter_mut().enumerate() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("Conexión {}", i + 2));
                        if let Some(puente) = extra {
                            if ui.button(format!("Copiar código {}", i + 2)).clicked() {
                                ui.ctx().copy_text(puente.codigo_conexion());
                            }
                            match puente.motivo_no_conectada() {
                                None => { ui.colored_label(p.green, "Conectada"); }
                                Some(m) => { ui.colored_label(p.amber, format!("No conectada · {m}")); }
                            }
                            if ui.button(format!("Cerrar conexión {}", i + 2)).clicked() {
                                puente.cerrar();
                                *extra = None;
                            }
                        } else if ui.button(format!("Abrir conexión {}", i + 2)).clicked() {
                            match Puente::abrir() {
                                Ok(puente) => { *extra = Some(Arc::new(puente)); self.error = None; }
                                Err(e) => self.error = Some(e),
                            }
                        }
                    });
                }
                if let Some(e) = &self.error { ui.colored_label(p.red, e); }
            });
        if self.usar_tres && actual == 0 {
            ui.colored_label(p.amber, "Conecta al menos una pestaña adicional para repartir la descarga. Mientras tanto se usa la principal.");
        }
    }

    pub fn mostrar(
        &mut self,
        ui: &mut Ui,
        p: &Pal,
        principal: Option<Arc<Puente>>,
        plan: Option<&PlanLote>,
        ocupado: bool,
        destino: &str,
        pausa: Duration,
    ) {
        egui::CollapsingHeader::new("Piloto · varias pestañas de Seguimiento").show(ui, |ui| {
            ui.label("Abre Seguimiento en cada pestaña y conéctalas desde «1. Conexión y Alcance».");
            ui.label("Usa el mismo alcance para ambas mediciones. El piloto usa la pausa indicada, JSON para consultas vacías y los filtros del lote.");
            ui.label(RichText::new("Si las pestañas comparten sesión de SITFA, compara las filas antes de usar el resultado.").color(p.muted));
            let activa = self.activo();
            let principal = principal.filter(|p| p.conectado());
            if principal.is_none() {
                ui.label("Conecta la primera pestaña en «1. Conexión y Alcance».");
            } else {
                ui.label("Pestaña 1 · conexión de Alcance");
            }
            let alcanzable = plan.filter(|p| !p.consultas.is_empty());
            let extras: Vec<_> = self.adicionales.iter().flatten().filter(|p| p.conectado()).cloned().collect();
            let listo = !ocupado && !activa && principal.is_some() && alcanzable.is_some() && !destino.trim().is_empty();
            let n_varias = (1 + extras.len()).min(alcanzable.map_or(0, |p| p.consultas.len()));
            let listo_tres = listo && n_varias >= 2;
            ui.horizontal_wrapped(|ui| {
                let medir = ui.add_enabled(listo, egui::Button::new("Medir con una pestaña")).clicked();
                let probar = ui.add_enabled(listo_tres, egui::Button::new(format!("Ejecutar con {} pestañas", n_varias.max(2)))).clicked();
                if let (Some(primera), Some(plan)) = (principal, alcanzable) {
                    if medir || probar {
                        let mut puentes = vec![primera];
                        if probar { puentes.extend(extras.into_iter().take(n_varias - 1)); }
                        self.iniciar(ui, puentes, plan.clone(), PathBuf::from(destino.trim()), pausa);
                    }
                }
                if let Some(cancelar) = &self.cancelar {
                    let pedido = cancelar.load(Ordering::SeqCst);
                    if ui.add_enabled(!pedido, egui::Button::new("Cancelar piloto")).clicked() {
                        cancelar.store(true, Ordering::SeqCst);
                    }
                }
                if activa { ui.spinner(); }
            });
            if alcanzable.is_some_and(|p| p.consultas.len() < 2) {
                ui.label("La ejecución con varias pestañas requiere al menos dos consultas planificadas.");
            }
            for (i, texto) in self.avance.iter().enumerate().filter(|(_, t)| !t.is_empty()) {
                ui.label(format!("Pestaña {} · {texto}", i + 1));
            }
            if let Some(error) = &self.error { ui.colored_label(p.red, error); }
            if let Some(ruta) = self.carpeta.clone().filter(|_| !activa) {
                if ui.button("Abrir carpeta del piloto").clicked() { crate::ui::abrir_en_sistema(&ruta); }
                if let Some(m) = &self.medidas {
                    ui.label(format!("{:.1} s · {} consultas · {} filas · {} XLS", m.tiempo_ms as f64 / 1000.0, m.consultas, m.registros, m.xls));
                    if m.pestanas > 1 {
                        if let Some(una) = self.referencia.clone() {
                            if ui.button("Comparar con la última medición de una pestaña").clicked() { self.comparar(ui, una, ruta.clone()); }
                        }
                        if ui.button("Elegir otra medición de una pestaña…").clicked() {
                            if let Some(una) = rfd::FileDialog::new().set_title("Medición de una pestaña").pick_folder() {
                                self.comparar(ui, una, ruta);
                            }
                        }
                    }
                }
            }
            if let Some(c) = &self.comparacion {
                let paridad = c.columnas_coinciden && c.filas_nuevas == 0 && c.filas_ausentes == 0;
                let color = if paridad { p.green } else { p.amber };
                ui.colored_label(color, format!(
                    "Una: {:.1} s, {} filas · {}: {:.1} s, {} filas · {} nuevas, {} ausentes · Columnas {}",
                    c.una.tiempo_ms as f64 / 1000.0, c.una.registros, c.tres.pestanas, c.tres.tiempo_ms as f64 / 1000.0, c.tres.registros,
                    c.filas_nuevas, c.filas_ausentes, if c.columnas_coinciden { "iguales" } else { "distintas" }
                ));
            }
        });
    }
}
