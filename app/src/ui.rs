//! Ventana principal: navegación lateral y las pantallas del Asistente y del Anonimizador.

use crate::iconos::Icono;
use crate::anon;
use crate::config::{self, Config, CC_OBLIGATORIO, UMBRALES};
use crate::motor::Mode;
use crate::productos::{self, Borrador, FormatoWord, Proyecto, MODALIDADES, TIPOS};
use crate::theme::{self, Pal};
use crate::trabajo::{Estado, Trabajo};
use crate::util::*;
use chrono::NaiveDate;
use egui::{Color32, Key, KeyboardShortcut, Modifiers, RichText};
use egui_extras::{Column, TableBuilder};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Vista {
    Inicio,
    Trabajo,
    Correos,
    Resoluciones,
    Resultados,
    Contactos,
    Anonimizador,
    Descargador,
    Meta4,
    Residencia,
    Ajustes,
}

/// Vistas en el orden del riel (decisión del usuario, 17-12-2026): Ctrl+1…9 siguen este orden.
/// Las cinco primeras son las estaciones de la jornada; Anonimizador (10.ª) se abre con Ctrl+K.
pub(crate) const VISTAS: [(Vista, Icono, &str); 10] = [
    (Vista::Descargador, Icono::Descargar, "Descargador"),
    (Vista::Trabajo, Icono::Revisar, "Trabajo"),
    (Vista::Correos, Icono::Comunicar, "Correos"),
    (Vista::Resoluciones, Icono::Resolver, "Resoluciones"),
    (Vista::Resultados, Icono::Cerrar, "Resultados"),
    (Vista::Meta4, Icono::Meta4, "Meta 4"),
    // U11: Residencia junto a Meta 4 (ambas parten de paquetes del Descargador).
    (Vista::Residencia, Icono::Residencia, "Residencia"),
    (Vista::Contactos, Icono::Contactos, "Contactos"),
    (Vista::Ajustes, Icono::Ajustes, "Ajustes"),
    (Vista::Anonimizador, Icono::Anonimizador, "Anonimizador"),
];

pub struct Producto {
    pub ruta: PathBuf,
    pub tipo: String,
    pub hora: String,
}

pub struct Screenshot {
    pub path: PathBuf,
    pub frames: u32,
    pub pedido: bool,
}

/// Conflictos entre la captura abierta y la nueva: el trabajo nuevo espera las respuestas de la persona.
struct DialogoConciliacion {
    nuevo: Trabajo,
    conflictos: Vec<crate::conciliar::Conflicto>,
    conservar: Vec<bool>,
}

/// Conflictos de «Actualizar desde Excel» a la espera de la decisión de la persona.
struct DialogoSincronia {
    conflictos: Vec<crate::sincronizar::Conflicto>,
    usar_excel: Vec<bool>,
    datos: CopiaLeida,
}

/// Encabezados, filas de datos y número de fila Excel de cada una (`sincronizar::leer_copia_numerada`).
type CopiaLeida = (Vec<String>, Vec<Vec<Cell>>, Vec<usize>);

/// T05: archivo que usa «Actualizar desde Excel…»: el elegido por la persona o, si no eligió, la copia vinculada que
/// todavía existe. `None`: hay que preguntar.
fn ruta_copia(vinculada: Option<&std::path::Path>, elegida: Option<PathBuf>) -> Option<PathBuf> {
    elegida.or_else(|| vinculada.filter(|r| r.is_file()).map(std::path::Path::to_path_buf))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum SortCol {
    Estado,
    Rit,
    Nombre,
    Programa,
    Tribunal,
}

struct ViewCache {
    rev_conteos: u64,
    conteos: std::collections::BTreeMap<&'static str, usize>,
    rev_avisos: u64,
    avisos_paquete: Vec<crate::captura_trabajo::AvisoPaquete>,
    exe_actual: Option<Option<PathBuf>>,
    tiene_anterior: Option<bool>,
}

impl Default for ViewCache {
    fn default() -> Self {
        Self {
            rev_conteos: u64::MAX,
            conteos: std::collections::BTreeMap::new(),
            rev_avisos: u64::MAX,
            avisos_paquete: Vec::new(),
            exe_actual: None,
            tiene_anterior: None,
        }
    }
}

// Un canal de resultados y otro de progreso. No se hace join en el hilo de egui.
#[derive(Clone)]
pub(crate) struct Progreso {
    tx: std::sync::mpsc::Sender<String>,
    ctx: egui::Context,
}
impl Progreso {
    pub(crate) fn emitir(&self, estado: impl Into<String>) {
        let _ = self.tx.send(estado.into());
        self.ctx.request_repaint();
    }
}
pub(crate) struct BackgroundJob<T> {
    progreso: std::sync::mpsc::Receiver<String>,
    resultado: std::sync::mpsc::Receiver<Result<T, String>>,
    pub(crate) estado: String,
}
impl<T: Send + 'static> BackgroundJob<T> {
    pub(crate) fn iniciar(ctx: &egui::Context, estado: &str, f: impl FnOnce(Progreso) -> T + Send + 'static) -> Self {
        let (tx, progreso) = std::sync::mpsc::channel();
        let (fin, resultado) = std::sync::mpsc::channel();
        let ctx = ctx.clone();
        let repaint = ctx.clone();
        std::thread::spawn(move || {
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(Progreso { tx, ctx })))
                .map_err(|_| "La operación terminó de manera inesperada; revisa los productos antes de repetir.".to_string());
            let _ = fin.send(r);
            repaint.request_repaint();
        });
        Self { progreso, resultado, estado: estado.into() }
    }
    pub(crate) fn sondear(&mut self) -> Option<Result<T, String>> {
        for estado in self.progreso.try_iter() { self.estado = estado; }
        match self.resultado.try_recv() {
            Ok(r) => Some(r),
            Err(std::sync::mpsc::TryRecvError::Empty) => None,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => Some(Err("El trabajador se desconectó sin resultado.".into())),
        }
    }
}

fn estado_vigencia_borradores(w: Option<&Trabajo>, cfg: &Config, borradores: &[Borrador]) -> Vec<(bool, String)> {
    match w {
        Some(w) => borradores
            .iter()
            .map(|b| (crate::preparados::borrador_obsoleto(w, cfg, b), productos::destinatario_borrador(cfg, b)))
            .collect(),
        None => Vec::new(),
    }
}

fn resellar_borradores_vigentes(w: Option<&Trabajo>, cfg: &Config, borradores: &mut [Borrador], antes: &[(bool, String)]) {
    let Some(w) = w else { return };
    for (b, (estaba_obsoleto, prev_dest)) in borradores.iter_mut().zip(antes) {
        if *estaba_obsoleto || b.dependencia.is_empty() {
            continue;
        }
        if b.guardado.is_some() {
            crate::preparados::sellar_borrador(w, cfg, b);
            continue;
        }
        let nuevo_dest = productos::destinatario_borrador(cfg, b);
        if b.para.trim().is_empty() {
            if !nuevo_dest.is_empty() {
                b.para = nuevo_dest.clone();
                b.para_automatico = Some(nuevo_dest);
            }
            crate::preparados::sellar_borrador(w, cfg, b);
        } else {
            let coincide_nuevo = !nuevo_dest.is_empty()
                && (b.para.trim() == nuevo_dest.trim()
                    || crate::personalizar::correos(&b.para).is_ok_and(|v| v.join("; ") == nuevo_dest));
            if prev_dest == &nuevo_dest || coincide_nuevo {
                crate::preparados::sellar_borrador(w, cfg, b);
            }
        }
    }
}

// La operación de escritura tiene posesión exclusiva de Trabajo y preparados hasta entregar sus recibos.
// Se conserva una referencia al estado para recuperar incluso ante un panic. El trabajador no accede a widgets.
struct OperacionProductos {
    work: Option<Trabajo>,
    cfg: Config,
    borradores_para_aprender: Vec<Borrador>,
    borradores: Vec<Borrador>,
    proyectos: Vec<Proyecto>,
    productos: Vec<(PathBuf, String)>,
    avisos: Vec<(String, bool)>,
    sucio: bool,
    anon_inf: Option<anon::Informe>,
    estado_prueba: Option<Result<crate::outlook::ReciboOutlook, crate::outlook::ErrorOutlook>>,
    manual_estado: Option<Result<String, String>>,
}
impl OperacionProductos {
    fn aviso(&mut self, texto: impl Into<String>, error: bool) { self.avisos.push((texto.into(), error)); }
    fn registrar(&mut self, ruta: PathBuf, tipo: &str) { self.productos.push((ruta, tipo.into())); }
    fn marcar_sucio(&mut self) { self.sucio = true; }
    fn guardar_excel(&mut self, dir: PathBuf, progreso: &Progreso) {
        if self.work.is_none() {
            self.aviso("Primero abre un Excel de RUS o un paquete CSMP.", true);
            return;
        }
        let w = self.work.as_ref().unwrap();
        // Como Flow Python: copia del Excel original (o del consolidado del paquete) con las columnas de revisión.
        // Sin libro que preservar, una tabla nueva de fidelidad reducida, con el aviso visible.
        progreso.emitir("Preparando libro y exportando…");
        let (r, hoja) = match crate::copia_excel::base(w) {
            Ok(base) => (crate::copia_excel::exportar_con_base(w, &dir, &base).map(|p| (p, None)), base.hoja),
            Err(aviso) => (crate::producto_excel::exportar(w, &dir, Some(&aviso)).map(|p| (p, Some(aviso))), w.mode().label().to_uppercase()),
        };
        match r {
            Ok((p, aviso)) => {
                let texto = format!("Excel revisable guardado: {}", p.display());
                self.aviso(aviso.map_or(texto.clone(), |a| format!("{texto} · {a}")), false);
                if let Some(w) = self.work.as_mut() {
                    // Leer las celdas efectivamente guardadas evita volver a reconstruir la base original.
                    match crate::copia_excel::recordar_copia_guardada(w, &hoja, &p) {
                        Ok(()) => w.copia = Some(p.clone()),
                        Err(e) => self.avisos.push((format!("Copia creada, pero no se vinculó para sincronización: {e}"), true)),
                    }
                }
                crate::estadisticas::registrar_exportacion(&crate::estadisticas::directorio_metricas(), self.cfg.metricas_locales);
                self.registrar(p, "Excel de observaciones");
                self.marcar_sucio();
            }
            Err(e) => self.aviso(e, true),
        }
    }

    fn guardar_borradores(&mut self, solo: Option<usize>, dir: PathBuf, progreso: &Progreso) {
        let dir = dir.join(format!("Borradores_{}", chrono::Local::now().format("%Y-%m-%d")));
        let mut ok = 0;
        let mut duplicados = 0;
        let mut errores = Vec::new();
        let idx: Vec<usize> = match solo {
            Some(j) => vec![j],
            None => (0..self.borradores.len()).filter(|j| self.borradores[*j].incluir && self.borradores[*j].guardado.is_none()).collect(),
        };
        let outlook = self.cfg.destino_outlook;
        let mut elegibles: Vec<(usize, String)> = Vec::new();
        for j in idx {
            let huella = crate::preparados::huella_borrador(&self.borradores[j]);
            if let Some(w) = self.work.as_ref() {
                if crate::preparados::borrador_obsoleto(w, &self.cfg, &self.borradores[j]) {
                    errores.push(format!("«{}»: {}", self.borradores[j].titulo, crate::preparados::OBSOLETO));
                    continue;
                }
                // Un borrador con el mismo contenido que otro ya guardado no se crea dos veces.
                if w.preparados.incierto(&huella) {
                    errores.push(format!("«{}»: Outlook pudo haber guardado este borrador sin confirmarlo. Revisa Borradores de Outlook y marca «Ya lo revisé en Outlook» antes de repetir.", self.borradores[j].titulo));
                    continue;
                }
                if let Some(r) = w.preparados.guardado(&huella) {
                    self.borradores[j].guardado = Some(PathBuf::from(&r.ruta));
                    duplicados += 1;
                    self.marcar_sucio();
                    continue;
                }
            }
            elegibles.push((j, huella));
        }
        let total = elegibles.len();
        let resultados_outlook: Vec<Option<Result<crate::outlook::ReciboOutlook, crate::outlook::ErrorOutlook>>> = if outlook && total > 1 {
            progreso.emitir(format!("Guardando {total} borradores en una sesión de Outlook…"));
            let refs: Vec<&Borrador> = elegibles.iter().map(|(j, _)| &self.borradores[*j]).collect();
            crate::outlook::guardar_outlook_lote(&refs, &self.cfg.cuenta_outlook).into_iter().map(Some).collect()
        } else {
            vec![None; total]
        };
        let mut recien_guardados: Vec<Borrador> = Vec::new();
        for (paso, ((j, huella), res_lote)) in elegibles.into_iter().zip(resultados_outlook).enumerate() {
            progreso.emitir(format!("Borrador {} de {total}", paso + 1));
            let mut guardado: Option<(String, bool)> = None;
            if outlook {
                let res = res_lote.unwrap_or_else(|| crate::outlook::guardar_outlook(&self.borradores[j], &self.cfg.cuenta_outlook));
                match res {
                    Ok(_) => {
                        self.borradores[j].guardado = Some(PathBuf::from("Outlook: Borradores"));
                        guardado = Some(("Outlook: Borradores".into(), true));
                        ok += 1;
                    }
                    // Falló antes de guardar: queda una copia .eml de respaldo y se sigue con los demás.
                    Err(crate::outlook::ErrorOutlook::NoGuardado(e)) => errores.push(e),
                    // Pudo haberse guardado: no hay respaldo ni reintento hasta que la persona lo revise.
                    Err(crate::outlook::ErrorOutlook::Incierto(e)) => {
                        errores.push(e);
                        if let Some(w) = self.work.as_mut() {
                            let ids = crate::preparados::ids_registros(w, &self.borradores[j].registros);
                            w.preparados.anotar("borrador", "incierto", ids, &huella, "Outlook: Borradores");
                        }
                        self.marcar_sucio();
                        continue;
                    }
                }
            }
            match productos::guardar_eml(&self.borradores[j], &dir) {
                Ok(pth) => {
                    if !outlook {
                        self.borradores[j].guardado = Some(pth.clone());
                        guardado = Some((pth.display().to_string(), true));
                        ok += 1;
                    }
                    self.registrar(pth, if outlook { "Copia .eml de respaldo" } else { "Borrador de correo" });
                }
                Err(e) => errores.push(e),
            }
            if let Some((ruta, _)) = guardado {
                if let Some(w) = self.work.as_mut() {
                    let ids = crate::preparados::ids_registros(w, &self.borradores[j].registros);
                    w.preparados.anotar("borrador", "creado", ids, &huella, &ruta);
                }
                if self.borradores[j].guardado.is_some() {
                    recien_guardados.push(self.borradores[j].clone());
                }
                self.marcar_sucio();
            }
        }
        self.borradores_para_aprender.extend(recien_guardados);
        let sin_destinatario = (0..self.borradores.len())
            .filter(|j| self.borradores[*j].guardado.is_some() && self.borradores[*j].para.trim().is_empty())
            .count();
        if sin_destinatario > 0 {
            self.aviso(format!("{sin_destinatario} borrador(es) quedaron sin destinatario: complétalo en Outlook antes de enviar."), false);
        }
        if ok > 0 {
            crate::estadisticas::registrar_borrador(&crate::estadisticas::directorio_metricas(), self.cfg.metricas_locales);
        }
        if duplicados > 0 {
            self.aviso(format!("{duplicados} borrador(es) ya estaban guardados con el mismo contenido y no se crearon de nuevo."), false);
        }
        if ok > 0 && outlook {
            self.aviso(format!("{ok} borradores guardados en Borradores de Outlook. Revísalos y envíalos tú."), false);
        } else if ok > 0 {
            self.aviso(format!("{ok} borradores guardados en {}. Ábrelos con Outlook, revísalos y envíalos tú.", dir.display()), false);
        } else if errores.is_empty() && duplicados == 0 {
            self.aviso("No hay borradores pendientes marcados (los ya guardados se omiten).", false);
        }
        for e in errores {
            self.aviso(e, true);
        }
    }

    fn generar_word(&mut self, dir: PathBuf, corte: NaiveDate, formato: FormatoWord) {
        match productos::generar_word_formato(&self.proyectos, &dir, corte, formato) {
            Ok(res) => {
                let n_archivos = res.archivos.len();
                let n_proyectos: usize = res.archivos.iter().map(|(_, ids)| ids.len()).sum();
                if let Some(w) = &mut self.work {
                    for (ruta, indices) in &res.archivos {
                        for &idx in indices {
                            if let Some(pr) = self.proyectos.get(idx) {
                                let ids = crate::preparados::ids_registros(w, &pr.registros);
                                w.preparados.anotar("word", "creado", ids, &pr.dependencia, &ruta.display().to_string());
                            }
                        }
                    }
                }
                self.aviso(format!("Proyectos generados: {n_archivos} archivo(s), {n_proyectos} proyecto(s) en {}", res.carpeta.display()), false);
                for motivo in &res.bloqueados {
                    self.aviso(format!("No se generó {motivo}"), true);
                }
                self.marcar_sucio();
                self.registrar(res.carpeta, "Proyectos de resolución (Word)");
            }
            Err(e) => self.aviso(e, true),
        }
    }
}

pub struct App {
    cfg: Config,
    vista: Vista,
    work: Option<Trabajo>,
    corte_txt: String,
    corte_valido: NaiveDate,
    inspector_tab: usize,
    ajustes_tab: usize,
    desplazar_sel: bool,
    favoritos_cache: Option<std::collections::BTreeMap<String, String>>,
    matriz_cache: Option<(String, Vec<String>)>,
    huellas_cache: Vec<Option<String>>,
    producto_job: Option<(BackgroundJob<()>, std::sync::Arc<std::sync::Mutex<OperacionProductos>>)>,
    pedida: Option<Mode>,
    sel: Option<usize>,
    filtro: String,
    filtro_estado: Option<Estado>,
    filtro_trib: String,
    solo_marcadas: bool,
    ultima_marca: Option<usize>,
    cache_key: String,
    cache: Vec<usize>,
    sort: Option<(SortCol, bool)>,
    view_cache: ViewCache,
    revision: u64,
    /// Qué productos preparados quedaron desactualizados (se recalcula cuando cambia `revision`).
    obsoletos: (u64, Vec<bool>, Vec<bool>),
    trib_cache: (u64, Vec<String>),
    // correos
    modalidades: [bool; 4],
    tribunales_sel: BTreeSet<String>,
    solo_sel_correo: bool,
    borradores: Vec<Borrador>,
    bsel: Option<usize>,
    // resoluciones
    proyectos: Vec<Proyecto>,
    psel: Option<usize>,
    solo_sel_res: bool,
    /// U02: fecha masiva de los proyectos que escribe la persona (dd/mm/aaaa).
    fecha_res_txt: String,
    formato_word: FormatoWord,
    // resultados
    productos: Vec<Producto>,
    // contactos
    nuevo_prog: String,
    nuevo_mail: String,
    nuevo_alias: String,
    /// Órdenes de búsqueda con avisos del paquete abierto (se recalculan al abrir y al cambiar el corte).
    ordenes: Vec<crate::ordenes::OrdenConAvisos>,
    /// Formularios manuales (correo libre y Word libre o con matriz), recuperados al abrir.
    manual: crate::manual::Actual,
    manual_estado: Option<Result<String, String>>,
    nombre_favorito: String,
    favorito_elegido: String,
    valores_favorito: std::collections::BTreeMap<String, String>,
    /// Lo que se está editando en cada fila de contactos (correos y alias) antes de guardarlo.
    contactos_pendientes: BTreeSet<String>,
    cfg_sucia: bool,
    cfg_guardar_en: Option<Instant>,
    contacto_buf: std::collections::BTreeMap<String, (String, String)>,
    /// Anulaciones de columnas de origen en edición para la fila seleccionada: (fila, revisión, mapa clave → texto).
    origen_buf: Option<(usize, u64, std::collections::BTreeMap<String, String>)>,
    /// Plantilla de correo elegida en Ajustes y su copia en edición.
    plantilla_sel: String,
    plantilla_edicion: Option<(String, crate::config::PlantillaCorreo)>,
    plantilla_error: Option<String>,
    /// Plantilla que usa «Gestión particular».
    plantilla_particular: String,
    plantilla_nueva: String,
    plantilla_con_nomina: bool,
    vista_previa_correo: Option<Borrador>,
    borradores_eliminados: Vec<(usize, Borrador)>,
    filtro_contactos: String,
    filtro_umbrales: String,
    // anonimizador
    anon_files: Vec<PathBuf>,
    anon_out: String,
    anon_opts: anon::Opciones,
    anon_inf: Option<anon::Informe>,
    autodiagnostico: Option<crate::autodiagnostico::Informe>,
    /// Versión nueva dejada en la carpeta de actualizaciones, el error de la última búsqueda y si el aviso se ocultó.
    actualizacion: Option<crate::actualizacion::Pendiente>,
    actualizacion_error: Option<String>,
    actualizacion_oculta: bool,
    actualizacion_rx: Option<BackgroundJob<Result<Option<crate::actualizacion::Pendiente>, String>>>,
    actualizacion_inicial: bool,
    estado_borrador_prueba: Option<Result<crate::outlook::ReciboOutlook, crate::outlook::ErrorOutlook>>,
    /// Huella del programa en uso, calculada una sola vez (leer el ejecutable en cada cuadro congelaría la ventana).
    huella_programa: Option<String>,
    descargador: crate::descargador_ui::Descargador,
    meta4: crate::meta4_ui::Meta4Vista,
    residencia: crate::residencia_ui::ResidenciaVista,
    // ajustes
    texto_sel: String,
    // estado
    avisos: Vec<(String, bool, Instant)>,
    pub screenshot: Option<Screenshot>,
    sucio: Option<Instant>,
    sucio_fallos: u32,
    sucio_proximo: Option<Instant>,
    sucio_error: Option<String>,
    confirmar_reinicio: bool,
    revision_bitacoras: Option<crate::revision_ui::Dialogo>,
    sincronia: Option<DialogoSincronia>,
    conciliacion: Option<DialogoConciliacion>,
    ultimo_tema: Option<bool>,
    paleta_abierta: bool,
    paleta_query: String,
    paleta_sel: usize,
    avisos_trabajo_abiertos: bool,
}

impl App {
    pub fn new(screenshot: Option<PathBuf>) -> Self {
        let (cfg, err) = config::load();
        let hoy = chrono::Local::now().date_naive();
        let mut app = App {
            cfg,
            vista: Vista::Inicio,
            work: None,
            corte_txt: hoy.format("%d/%m/%Y").to_string(),
            corte_valido: hoy,
            inspector_tab: 0,
            ajustes_tab: 0,
            desplazar_sel: false,
            favoritos_cache: None,
            matriz_cache: None,
            huellas_cache: Vec::new(),
            producto_job: None,
            pedida: None,
            sel: None,
            filtro: String::new(),
            filtro_estado: None,
            filtro_trib: String::new(),
            solo_marcadas: false,
            ultima_marca: None,
            cache_key: String::new(),
            cache: vec![],
            sort: None,
            view_cache: ViewCache::default(),
            revision: 0,
            obsoletos: (u64::MAX, Vec::new(), Vec::new()),
            trib_cache: (u64::MAX, vec![]),
            modalidades: [true; 4],
            tribunales_sel: BTreeSet::new(),
            solo_sel_correo: false,
            borradores: vec![],
            bsel: None,
            proyectos: vec![],
            psel: None,
            solo_sel_res: false,
            fecha_res_txt: String::new(),
            formato_word: FormatoWord::PorProyecto,
            productos: vec![],
            nuevo_prog: String::new(),
            nuevo_alias: String::new(),
            ordenes: Vec::new(),
            manual: crate::manual::Actual::cargar(),
            manual_estado: None,
            nombre_favorito: String::new(),
            favorito_elegido: String::new(),
            valores_favorito: std::collections::BTreeMap::new(),
            contacto_buf: std::collections::BTreeMap::new(),
            contactos_pendientes: BTreeSet::new(),
            cfg_sucia: false,
            cfg_guardar_en: None,
            origen_buf: None,
            plantilla_sel: "espera".into(),
            plantilla_edicion: None,
            plantilla_error: None,
            plantilla_particular: "especial".into(),
            plantilla_nueva: String::new(),
            plantilla_con_nomina: false,
            vista_previa_correo: None,
            borradores_eliminados: Vec::new(),
            nuevo_mail: String::new(),
            filtro_contactos: String::new(),
            filtro_umbrales: String::new(),
            anon_files: vec![],
            anon_out: String::new(),
            anon_opts: anon::Opciones::default(),
            autodiagnostico: None,
            actualizacion: None,
            actualizacion_error: None,
            actualizacion_oculta: false,
            actualizacion_rx: None,
            actualizacion_inicial: screenshot.is_none(),
            estado_borrador_prueba: None,
            huella_programa: None,
            anon_inf: None,
            descargador: Default::default(),
            meta4: Default::default(),
            residencia: Default::default(),
            texto_sel: "ESPERA.E05_PROYECTO_Y_CORREO".into(),
            avisos: vec![],
            screenshot: screenshot.map(|path| Screenshot { path, frames: 0, pedido: false }),
            sucio: None,
            sucio_fallos: 0,
            sucio_proximo: None,
            sucio_error: None,
            confirmar_reinicio: false,
            revision_bitacoras: None,
            sincronia: None,
            conciliacion: None,
            ultimo_tema: None,
            paleta_abierta: false,
            paleta_query: String::new(),
            paleta_sel: 0,
            avisos_trabajo_abiertos: true,
        };
        if let Some(e) = err {
            app.aviso(e, true);
        }
        if app.screenshot.is_some() {
            // La captura de control muestra un trabajo de ejemplo ficticio, con su configuración base.
            app.cfg = Config::default();
            app.cargar_ejemplo(Mode::Espera);
            app.avisos.clear();
            app.sel = Some(1);
        }
        app
    }

    fn p(&self) -> Pal {
        theme::pal(self.cfg.tema_oscuro)
    }

    /// Busca una versión nueva en la carpeta de actualizaciones; solo avisa, no cambia nada.
    fn revisar_actualizacion(&mut self, ctx: &egui::Context) {
        self.actualizacion_error = None;
        self.actualizacion = None;
        self.actualizacion_oculta = false;
        let dir = crate::actualizacion::carpeta();
        if let Some(aviso) = crate::actualizacion::tomar_aviso(&dir) {
            self.aviso(aviso, false);
        }
        let adicional = (!self.cfg.carpeta_actualizaciones_adicional.trim().is_empty())
            .then(|| PathBuf::from(self.cfg.carpeta_actualizaciones_adicional.trim()));
        let desarrollo = self.cfg.actualizaciones_desarrollo;
        ctx.request_repaint();
        self.actualizacion_rx = Some(BackgroundJob::iniciar(ctx, "Buscando actualizaciones…", move |_| {
            let actual = std::env::current_exe().map_err(|e| e.to_string())?;
            crate::actualizacion::buscar_con_adicional(&dir, adicional.as_deref(), &actual, desarrollo)
        }));
    }

    fn tomar_operacion(&mut self) -> OperacionProductos {
        OperacionProductos {
            work: self.work.take(), cfg: self.cfg.clone(),
            borradores_para_aprender: Vec::new(),
            borradores: std::mem::take(&mut self.borradores), proyectos: std::mem::take(&mut self.proyectos),
            productos: Vec::new(), avisos: Vec::new(), sucio: false,
            anon_inf: None, estado_prueba: None, manual_estado: None,
        }
    }

    fn recuperar_operacion(&mut self, op: OperacionProductos) {
        self.work = op.work;
        self.borradores = op.borradores;
        // El trabajador usa una copia de Config. Incorporar los contactos a la
        // configuración vigente en la UI protege las ediciones hechas durante el trabajo.
        let aprendidos = productos::contactos_aprendidos(&self.cfg, &op.borradores_para_aprender);
        if !aprendidos.is_empty() {
            let antes = estado_vigencia_borradores(self.work.as_ref(), &self.cfg, &self.borradores);
            productos::aplicar_contactos_aprendidos(&mut self.cfg, &aprendidos);
            resellar_borradores_vigentes(self.work.as_ref(), &self.cfg, &mut self.borradores, &antes);
            self.guardar_cfg();
            if !self.cfg_sucia {
                let lista: Vec<String> = aprendidos.iter().map(|(k, v)| format!("{k} → {v}")).collect();
                self.aviso(format!("Contacto guardado para el próximo lote: {}.", lista.join("; ")), false);
            }
        }
        self.proyectos = op.proyectos;
        for (ruta, tipo) in op.productos { self.registrar(ruta, &tipo); }
        for (aviso, error) in op.avisos { self.aviso(aviso, error); }
        if let Some(inf) = op.anon_inf { self.anon_inf = Some(inf); }
        if let Some(estado) = op.estado_prueba { self.estado_borrador_prueba = Some(estado); }
        if let Some(estado) = op.manual_estado { self.manual_estado = Some(estado); }
        if op.sucio { self.marcar_sucio(); }
        self.huellas_cache.clear();
    }

    fn iniciar_producto(&mut self, ctx: &egui::Context, nombre: &str, f: impl FnOnce(&mut OperacionProductos, &Progreso) + Send + 'static) {
        if self.producto_job.is_some() || !self.guardar_pendiente() { return; }
        let estado = std::sync::Arc::new(std::sync::Mutex::new(self.tomar_operacion()));
        let trabajador = estado.clone();
        let job = BackgroundJob::iniciar(ctx, nombre, move |progreso| {
            let mut op = trabajador.lock().unwrap_or_else(|e| e.into_inner());
            f(&mut op, &progreso);
        });
        self.producto_job = Some((job, estado));
        ctx.request_repaint();
    }

    fn sondear_producto(&mut self) {
        let resultado = self.producto_job.as_mut().and_then(|(job, _)| job.sondear());
        if let Some(resultado) = resultado {
            let (_, estado) = self.producto_job.take().expect("job activo");
            // El trabajador liberó el guard antes de publicar el resultado.
            let mut op = estado.lock().unwrap_or_else(|e| e.into_inner());
            let recuperada = OperacionProductos {
                work: op.work.take(), cfg: op.cfg.clone(), borradores: std::mem::take(&mut op.borradores),
                borradores_para_aprender: std::mem::take(&mut op.borradores_para_aprender),
                proyectos: std::mem::take(&mut op.proyectos), productos: std::mem::take(&mut op.productos),
                avisos: std::mem::take(&mut op.avisos), sucio: op.sucio,
                anon_inf: op.anon_inf.take(), estado_prueba: op.estado_prueba.take(), manual_estado: op.manual_estado.take(),
            };
            drop(op);
            self.recuperar_operacion(recuperada);
            if let Err(e) = resultado { self.aviso(e, true); }
            self.guardar_pendiente();
        }
    }

    #[cfg(test)]
    fn ejecutar_producto_en_linea(&mut self, f: impl FnOnce(&mut OperacionProductos, &Progreso)) {
        let mut op = self.tomar_operacion();
        let (tx, _rx) = std::sync::mpsc::channel();
        f(&mut op, &Progreso { tx, ctx: egui::Context::default() });
        self.recuperar_operacion(op);
    }

    fn aplicar_actualizacion(&mut self, ctx: &egui::Context) {
        let Some(p) = self.actualizacion.clone() else { return };
        if let Err(e) = self.guardar_sesion_actual() {
            return self.aviso(format!("No se aplicó la actualización: no se pudo guardar la sesión ({e})."), true);
        }
        let Ok(actual) = std::env::current_exe() else { return self.aviso("No se pudo ubicar el programa en uso.", true) };
        let aplicada = match crate::actualizacion::aplicar(&p, &actual) {
            Ok(a) => a,
            Err(e) => return self.aviso(e, true),
        };
        if let Some(aviso) = aplicada.aviso {
            // El programa nuevo lo muestra al abrir; aquí queda visible si no se pudo reiniciar.
            let _ = crate::actualizacion::guardar_aviso(&crate::actualizacion::carpeta(), &aviso);
            self.aviso(aviso, false);
        }
        self.reiniciar_programa(ctx, &actual);
    }

    /// Guarda la configuración y la sesión y detiene el puente local antes de abrir el programa que quedó en disco.
    fn reiniciar_programa(&mut self, ctx: &egui::Context, actual: &std::path::Path) {
        if !self.guardar_pendiente() {
            return self.aviso("Flow no se reinició: quedan cambios sin guardar. Ciérralo y ábrelo cuando los resuelvas.", true);
        }
        self.descargador.detener_conexiones();
        match crate::actualizacion::reiniciar(actual) {
            Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            Err(e) => self.aviso(e, true),
        }
    }

    fn aviso(&mut self, t: impl Into<String>, error: bool) {
        self.avisos.push((t.into(), error, Instant::now()));
    }

    fn corte(&self) -> NaiveDate {
        parse_date_text(&self.corte_txt).unwrap_or(self.corte_valido)
    }

    fn guardar_cfg(&mut self) {
        self.revision += 1;
        self.cfg_guardar_en = None;
        if self.screenshot.is_some() {
            return;
        }
        self.cfg_sucia = false;
        if let Err(e) = config::save(&self.cfg) {
            self.cfg_sucia = true;
            self.aviso(format!("No se pudo guardar la configuración: {e}"), true);
        }
    }

    fn marcar_cfg_sucia(&mut self) {
        self.revision += 1;
        if self.screenshot.is_some() {
            return;
        }
        self.cfg_sucia = true;
        self.cfg_guardar_en = Some(Instant::now());
    }

    fn marcar_sucio(&mut self) {
        self.revision += 1;
        self.sucio = Some(Instant::now());
        self.sucio_proximo = None;
        self.huellas_cache.clear();
    }

    fn carpeta_productos(&mut self) -> Option<PathBuf> {
        if !self.cfg.carpeta_productos.is_empty() {
            let p = PathBuf::from(&self.cfg.carpeta_productos);
            if std::fs::create_dir_all(&p).is_ok() {
                return Some(p);
            }
        }
        let p = rfd::FileDialog::new().set_title("Carpeta donde dejar los productos").pick_folder()?;
        self.cfg.carpeta_productos = p.display().to_string();
        self.guardar_cfg();
        Some(p)
    }

    fn registrar(&mut self, ruta: PathBuf, tipo: &str) {
        self.productos.push(Producto { ruta, tipo: tipo.into(), hora: chrono::Local::now().format("%H:%M:%S").to_string() });
    }

    // ── abrir ────────────────────────────────────────────────────────────────

    fn abrir_dialogo(&mut self) {
        if let Some(p) = rfd::FileDialog::new()
            .set_title("Abrir Excel de RUS o paquete CSMP")
            .add_filter("Excel de RUS", &["xls", "xlsx", "xlsm", "htm", "html", "xml", "csv"])
            .add_filter("Paquete CSMP", &["zip"])
            .pick_file()
        {
            self.abrir(p);
        }
    }

    fn abrir(&mut self, p: PathBuf) {
        if !self.guardar_pendiente() {
            return;
        }
        // Un paquete nuevo con otro paquete abierto continúa su trabajo en la misma etapa (conciliación entre capturas).
        let previo_paquete = self.work.as_ref().is_some_and(|w| w.paquete.is_some()) && crate::captura_trabajo::es_zip(&p);
        let pedida = if previo_paquete { self.work.as_ref().map(|w| w.mode()) } else { self.pedida };
        match Trabajo::abrir_archivo(p.clone(), pedida, self.corte(), &self.cfg) {
            Ok(w) if previo_paquete && w.paquete.is_some() => self.conciliar_con_anterior(w, Default::default()),
            Ok(mut w) => {
                // D05: un XLSX de Flow abierto como trabajo trae su revisión como ediciones.
                let importada = crate::sincronizar::importar_revision_al_abrir(&mut w, &self.cfg);
                self.work = Some(w);
                self.activar_trabajo();
                match importada {
                    Some(Ok(r)) => {
                        self.aviso(format!("Revisión de la copia de Excel incorporada: {} filas con ediciones.", r.filas_cambiadas), false);
                        self.sucio = Some(Instant::now());
                    }
                    Some(Err(e)) => self.aviso(format!("La revisión de esta copia no se incorporó: {}", e.mensaje()), true),
                    None => {}
                }
            }
            Err(e) if previo_paquete && pedida.is_some() => match Trabajo::abrir_archivo(p, self.pedida, self.corte(), &self.cfg) {
                Ok(w) => self.conciliar_con_anterior(w, Default::default()),
                Err(_) => self.aviso(e, true),
            },
            Err(e) => self.aviso(e, true),
        }
    }

    /// Pasa a `nuevo` las decisiones del trabajo abierto; con conflictos, pide las respuestas antes de cambiar nada.
    fn conciliar_con_anterior(&mut self, mut nuevo: Trabajo, respuestas: crate::conciliar::Respuestas) {
        let Some(mut previo) = self.work.take() else {
            self.work = Some(nuevo);
            self.activar_trabajo();
            return;
        };
        previo.preparados.borradores = self.borradores.clone();
        previo.preparados.proyectos = self.proyectos.clone();
        match crate::conciliar::conciliar(&mut nuevo, &previo, &respuestas, &self.cfg) {
            Ok(r) => {
                let mut texto = String::new();
                if let Some(c) = &nuevo.cambios {
                    let m = c.resumen();
                    texto = format!(
                        " Frente a la captura anterior: {} nuevas, {} con fuente cambiada, {} con reglas cambiadas, {} egresadas.",
                        m["Nuevas"], m["Fuente"], m["Reglas"], m["Egresados"]
                    );
                }
                let n = nuevo.registros.iter().filter(|r| r.editada.is_some() || r.revisada || !r.res.is_empty()).count();
                self.work = Some(nuevo);
                self.activar_trabajo();
                self.conciliacion = None;
                if r.continuada {
                    self.aviso(format!("Paquete conciliado: {} filas continúan y {n} conservan decisiones.{texto}", r.emparejadas.len()), false);
                }
            }
            Err(crate::conciliar::Error::Conflictos(conflictos)) => {
                let conservar = conflictos.iter().map(|c| c.puede_conservar).collect();
                self.work = Some(previo);
                self.conciliacion = Some(DialogoConciliacion { nuevo, conflictos, conservar });
            }
            Err(crate::conciliar::Error::Respuesta(m)) => {
                self.work = Some(previo);
                self.aviso(m, true);
            }
        }
    }

    fn dialogo_conciliacion(&mut self, ctx: &egui::Context, p: &Pal) {
        let Some(d) = self.conciliacion.as_mut() else { return };
        let mut abierto = true;
        let (mut aplicar, mut cancelar) = (false, false);
        egui::Window::new("Conciliar capturas").open(&mut abierto).default_width(680.0).show(ctx, |ui| {
            ui.label(format!("{} filas con decisiones tuyas cambiaron entre las dos capturas. Elige qué hacer con cada una; el trabajo anterior sigue intacto hasta aplicar.", d.conflictos.len()));
            egui::ScrollArea::vertical().max_height(380.0).show(ui, |ui| {
                for (c, conservar) in d.conflictos.iter().zip(&mut d.conservar) {
                    ui.separator();
                    ui.label(RichText::new(&c.motivo).strong());
                    if !c.campos.is_empty() {
                        ui.label(format!("Campos distintos: {}", c.campos.join(", ")));
                        for k in &c.campos {
                            ui.label(RichText::new(format!("{k}: {} → {}", c.antes.get(k).map(texto_json).unwrap_or_default(), c.despues.get(k).map(texto_json).unwrap_or_default())).color(p.muted).size(12.0));
                        }
                    } else {
                        ui.label(RichText::new("No hay una correspondencia única: no se trasladarán decisiones automáticamente.").color(p.muted));
                    }
                    ui.add_enabled_ui(c.puede_conservar, |ui| ui.radio_value(conservar, true, "Conservar mis decisiones"));
                    ui.radio_value(conservar, false, "Usar la nueva evaluación");
                }
            });
            ui.label(RichText::new("Los productos preparados con la captura anterior deben actualizarse.").color(p.muted).size(12.0));
            ui.horizontal(|ui| {
                aplicar = theme::primary(ui, p, "Aplicar elecciones").clicked();
                cancelar = ui.button("Cancelar importación").clicked();
            });
        });
        if cancelar || !abierto {
            self.conciliacion = None;
        } else if aplicar {
            let d = self.conciliacion.take().unwrap();
            let respuestas = d
                .conflictos
                .iter()
                .zip(&d.conservar)
                .map(|(c, conservar)| (c.id.clone(), if *conservar { crate::conciliar::Respuesta::Conservar } else { crate::conciliar::Respuesta::Reiniciar }))
                .collect();
            self.conciliar_con_anterior(d.nuevo, respuestas);
        }
    }

    fn activar_trabajo(&mut self) {
        let w = self.work.as_ref().unwrap();
        if let Some(corte) = w.corte { self.corte_valido = corte; self.corte_txt = corte.format("%d/%m/%Y").to_string(); }
        let n = w.registros.len();
        let ms = w.analisis_ms;
        let modo = w.mode().label();
        if w.registros.iter().all(|r| !r.seleccionada) {
            self.solo_marcadas = false;
        }
        for aviso in w.avisos.clone() {
            self.aviso(aviso, false);
        }
        self.sel = (n > 0).then_some(0);
        let (preparados_b, preparados_p) = self.work.as_ref().map(|w| (w.preparados.borradores.clone(), w.preparados.proyectos.clone())).unwrap_or_default();
        self.borradores = preparados_b;
        self.borradores_eliminados.clear();
        self.vista_previa_correo = None;
        self.huellas_cache.clear();
        self.bsel = (!self.borradores.is_empty()).then_some(0);
        self.proyectos = preparados_p;
        // CA1: proyectos de sesiones anteriores con todas las claves que su plantilla usa.
        self.proyectos.iter_mut().for_each(crate::productos::completar_claves);
        self.psel = (!self.proyectos.is_empty()).then_some(0);
        self.vista = Vista::Trabajo;
        self.revision_bitacoras = None;
        self.revision += 1;
        self.aviso(format!("{n} registros de {modo} analizados en {ms} ms."), false);
        self.recalcular_ordenes();
        if let Some(w) = self.work.as_ref().filter(|w| w.paquete.is_some()) {
            let filas: Vec<(String, bool)> = w.registros.iter().map(|r| (w.id_registro(r).unwrap_or_default(), crate::conciliar::editada(r))).collect();
            crate::estadisticas::registrar_importacion(&crate::estadisticas::directorio_metricas(), self.cfg.metricas_locales, &filas, w.cambios.as_ref());
        }
    }

    fn recalcular_ordenes(&mut self) {
        let corte = self.corte();
        self.ordenes = self.work.as_ref().map(|w| crate::ordenes::ordenes_del_paquete(w, corte)).unwrap_or_default();
    }

    /// Guarda la sesión con los productos preparados de ahora (correos y proyectos).
    fn guardar_sesion_actual(&mut self) -> Result<(), String> {
        let Some(w) = self.work.as_mut() else { return Ok(()) };
        w.preparados.borradores = self.borradores.clone();
        w.preparados.proyectos = self.proyectos.clone();
        w.guardar_sesion()
    }

    /// Sella con su dependencia los productos recién preparados.
    fn sellar_preparados(&mut self) {
        let Some(w) = self.work.as_ref() else { return };
        for b in self.borradores.iter_mut().filter(|b| b.dependencia.is_empty()) {
            crate::preparados::sellar_borrador(w, &self.cfg, b);
        }
        for p in self.proyectos.iter_mut().filter(|p| p.dependencia.is_empty()) {
            crate::preparados::sellar_proyecto(w, &self.cfg, p);
        }
    }

    /// Recalcula, solo cuando algo cambió, qué productos preparados dejaron de estar vigentes.
    fn actualizar_obsoletos(&mut self) {
        let largo = (self.borradores.len(), self.proyectos.len());
        if self.obsoletos.0 == self.revision && (self.obsoletos.1.len(), self.obsoletos.2.len()) == largo {
            return;
        }
        let Some(w) = self.work.as_ref() else { return };
        self.obsoletos = (
            self.revision,
            self.borradores.iter().map(|b| crate::preparados::borrador_obsoleto(w, &self.cfg, b)).collect(),
            self.proyectos.iter().map(|p| crate::preparados::proyecto_obsoleto(w, &self.cfg, p)).collect(),
        );
    }

    pub fn guardar_pendiente(&mut self) -> bool {
        if self.screenshot.is_some() { return true; }
        if self.work.is_some() && parse_date_text(&self.corte_txt).is_some_and(|c| c != self.corte_valido) { self.reanalizar(); }
        let mut cfg = self.cfg.clone();
        for nombre in &self.contactos_pendientes {
            if let Some((correo, alias)) = self.contacto_buf.get(nombre) {
                let alias: Vec<String> = alias.split(',').map(str::to_string).collect();
                match crate::personalizar::guardar_contacto(&cfg, nombre, correo, &alias, Some(nombre)) {
                    Ok(c) => cfg = c,
                    Err(e) => { let msg = format!("Contacto pendiente: {e}"); self.aviso(msg, true); return false; }
                }
            }
        }
        if !self.contactos_pendientes.is_empty() { self.cfg = cfg; self.contactos_pendientes.clear(); self.cfg_sucia = true; }
        if self.cfg_sucia { self.guardar_cfg(); if self.cfg_sucia { return false; } }
        if self.sucio.is_some() && self.screenshot.is_none() {
            if let Err(e) = self.guardar_sesion_actual() {
                self.aviso(format!("No se pudo guardar la sesión: {e}"), true);
                return false;
            }
            self.sucio = None;
        }
        true
    }

    fn elegir_etapa(&mut self, elegida: Option<Mode>) {
        if let Some(w) = self.work.as_ref().filter(|w| w.paquete.is_some()) {
            let modo = elegida.unwrap_or(w.modos_posibles[0]);
            if w.mode() != modo && w.modos_posibles.contains(&modo) {
                if self.guardar_pendiente() {
                    let corte = self.corte();
                    self.work.as_mut().unwrap().cambiar_etapa_paquete(modo, corte, &self.cfg);
                    self.pedida = elegida;
                    self.activar_trabajo();
                }
                return;
            }
        }
        self.pedida = elegida;
        if elegida.is_some() {
            self.reanalizar();
        }
    }

    /// Solo para revisar pantallas con --screenshot: abre otra vista ya preparada con el ejemplo.
    pub fn vista_inicial(&mut self, nombre: &str) {
        match nombre {
            "correos" => {
                self.preparar_correos();
                self.vista = Vista::Correos;
            }
            "resoluciones" => {
                if let Some(w) = &self.work {
                    self.proyectos = productos::preparar_proyectos(w, &self.cfg, false);
                    self.psel = if self.proyectos.is_empty() { None } else { Some(0) };
                }
                self.sellar_preparados();
                self.vista = Vista::Resoluciones;
            }
            "cumplimiento" => self.cargar_ejemplo(Mode::Cumplimiento),
            "informes" => self.cargar_ejemplo(Mode::Informes),
            "trabajo-contexto" if self.screenshot.is_some() => {
                self.inspector_tab = 1;
                let ruta = std::env::var_os("FLOW_E3_PAQUETE").expect("paquete ficticio de contexto");
                self.corte_txt = "19/10/2026".into();
                self.abrir(PathBuf::from(ruta));
                assert!(self.work.as_ref().is_some_and(|w| w.paquete.is_some()), "No abrió el ZIP ficticio de contexto.");
            }
            "inicio" => self.vista = Vista::Inicio,
            "resultados" => {
                self.cargar_ejemplo(Mode::Espera);
                self.vista = Vista::Resultados;
            }
            "contactos" => self.vista = Vista::Contactos,
            "anonimizador" => self.vista = Vista::Anonimizador,
            "descargador" => {
                self.descargador.ejemplo();
                self.vista = Vista::Descargador;
            }
            "descargador-lite-alcance" => {
                self.descargador.ejemplo_lite(0);
                self.vista = Vista::Descargador;
            }
            "descargador-lite-ejecucion" => {
                self.descargador.ejemplo_lite(1);
                self.vista = Vista::Descargador;
            }
            "descargador-lite-resultados" => {
                self.descargador.ejemplo_lite(2);
                self.vista = Vista::Descargador;
            }
            "meta4" => self.vista = Vista::Meta4,
            "residencia" => {
                self.residencia.ejemplo();
                self.vista = Vista::Residencia;
            }
            "ajustes" => self.vista = Vista::Ajustes,
            "oscuro" => self.cfg.tema_oscuro = true,
            _ => {}
        }
        self.avisos.clear();
    }

    /// Archivo pasado al abrir el programa (por ejemplo, «Abrir con…» desde el Explorador).
    pub fn abrir_externo(&mut self, p: PathBuf) {
        if self.screenshot.is_none() {
            self.abrir(p);
        }
    }

    fn cargar_ejemplo(&mut self, m: Mode) {
        match crate::demo::libro(m, self.corte()) {
            Ok(p) => {
                let prev = self.pedida;
                self.pedida = Some(m);
                self.abrir(p);
                self.pedida = prev;
            }
            Err(e) => self.aviso(e, true),
        }
    }

    fn reanalizar(&mut self) {
        let Some(corte) = parse_date_text(&self.corte_txt) else { return };
        self.corte_valido = corte;
        self.revision_bitacoras = None;
        if let Some(w) = &mut self.work {
            w.corte = Some(corte);
            if let Some(m) = self.pedida {
                if w.paquete.is_none() && w.modos_posibles.contains(&m) {
                    w.mode = Some(m);
                }
            }
            w.analizar(&self.cfg);
            self.revision += 1;
            self.sucio = Some(Instant::now());
            let ms = w.analisis_ms;
            let n = w.registros.len();
            self.aviso(format!("Reglas aplicadas de nuevo a {n} registros ({ms} ms). Tus ediciones se conservan."), false);
            self.recalcular_ordenes();
        }
    }

    #[cfg(test)]
    fn guardar_excel(&mut self) {
        let Some(dir) = self.carpeta_productos() else { return };
        self.ejecutar_producto_en_linea(|op, progreso| op.guardar_excel(dir, progreso));
    }

    fn iniciar_excel(&mut self, ctx: &egui::Context) {
        if self.work.is_none() { self.aviso("Primero abre un Excel de RUS o un paquete CSMP.", true); return; }
        let Some(dir) = self.carpeta_productos() else { return };
        self.iniciar_producto(ctx, "Guardando observaciones…", move |op, progreso| op.guardar_excel(dir, progreso));
    }

    /// «Actualizar desde Excel…» con otro archivo que la persona elige (H03).
    fn actualizar_desde_otro_excel(&mut self) {
        if let Some(r) = rfd::FileDialog::new().set_title("Copia de Excel de este trabajo").add_filter("Excel", &["xlsx", "xlsm"]).pick_file() {
            self.actualizar_desde_excel_en(Some(r));
        }
    }

    /// «Actualizar desde Excel»: trae a Trabajo la revisión hecha en la última copia guardada.
    fn actualizar_desde_excel(&mut self, previo: Option<CopiaLeida>, resoluciones: crate::sincronizar::Resoluciones) {
        match previo {
            Some(datos) => self.incorporar_copia(datos, resoluciones),
            None => self.actualizar_desde_excel_en(None),
        }
    }

    /// Lee el archivo elegido (o la copia vinculada; sin ninguna, pregunta) y lo incorpora.
    fn actualizar_desde_excel_en(&mut self, elegida: Option<PathBuf>) {
        let Some(w) = self.work.as_mut() else { return };
        let datos = {
                let ruta = match ruta_copia(w.copia.as_deref(), elegida) {
                    Some(r) => r,
                    None => match rfd::FileDialog::new().set_title("Copia de Excel de este trabajo").add_filter("Excel", &["xlsx", "xlsm"]).pick_file() {
                        Some(r) => r,
                        None => return,
                    },
                };
                let leida = std::fs::read(&ruta).map_err(|e| format!("No se pudo leer la copia: {e}")).and_then(|b| crate::sincronizar::leer_copia_numerada(w, &b));
                match leida {
                    Ok(datos) => {
                        w.copia = Some(ruta);
                        datos
                    }
                    Err(e) => {
                        self.aviso(e, true);
                        return;
                    }
                }
        };
        self.incorporar_copia(datos, Default::default());
    }

    fn incorporar_copia(&mut self, datos: CopiaLeida, resoluciones: crate::sincronizar::Resoluciones) {
        let Some(w) = self.work.as_mut() else { return };
        let (headers, filas, numeros) = &datos;
        let numeros = (numeros.len() == filas.len()).then_some(numeros.as_slice());
        match crate::sincronizar::actualizar_numerada(w, &self.cfg, headers, filas, numeros, &resoluciones) {
            Ok(resumen) => {
                let mut texto = format!("Copia de Excel incorporada: {} filas cambiaron.", resumen.filas_cambiadas);
                if resumen.recalculadas > 0 {
                    texto.push_str(&format!(" {} con datos de origen editados se recalcularon.", resumen.recalculadas));
                }
                for a in &resumen.avisos {
                    texto.push_str(&format!(" {a}"));
                }
                self.sincronia = None;
                self.revision += 1;
                self.sucio = Some(Instant::now());
                self.aviso(texto, false);
            }
            Err(crate::sincronizar::Error::Conflictos(conflictos)) => {
                let usar_excel = vec![false; conflictos.len()];
                self.sincronia = Some(DialogoSincronia { conflictos, usar_excel, datos });
            }
            Err(e) => self.aviso(e.mensaje(), true),
        }
    }

    fn dialogo_sincronia(&mut self, ctx: &egui::Context, p: &Pal) {
        let Some(d) = self.sincronia.as_mut() else { return };
        let mut abierto = true;
        let (mut aplicar, mut cancelar) = (false, false);
        egui::Window::new("Cambios en Trabajo y en Excel").open(&mut abierto).default_width(640.0).show(ctx, |ui| {
            ui.label(format!("{} campos se editaron aquí y en Excel. Elige cuál conservar; no se aplicó nada todavía.", d.conflictos.len()));
            egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
                for (c, usar) in d.conflictos.iter().zip(&mut d.usar_excel) {
                    ui.separator();
                    ui.label(RichText::new(format!("Fila {} · {}", c.fila + 1, c.campo)).strong());
                    ui.horizontal_wrapped(|ui| {
                        ui.radio_value(usar, false, format!("Aquí: {}", c.local));
                    });
                    ui.horizontal_wrapped(|ui| {
                        ui.radio_value(usar, true, format!("Excel: {}", c.entrante));
                    });
                    ui.label(RichText::new(format!("Antes: {}", c.base)).color(p.muted).size(12.0));
                }
            });
            ui.horizontal(|ui| {
                aplicar = theme::primary(ui, p, "Aplicar elecciones").clicked();
                cancelar = ui.button("Cancelar").clicked();
            });
        });
        if cancelar || !abierto {
            self.sincronia = None;
        } else if aplicar {
            let d = self.sincronia.take().unwrap();
            let resoluciones = d
                .conflictos
                .iter()
                .zip(&d.usar_excel)
                .map(|(c, usar)| ((c.fila, c.campo.clone()), if *usar { c.entrante.clone() } else { c.local.clone() }))
                .collect();
            self.actualizar_desde_excel(Some(d.datos), resoluciones);
        }
    }

    // ── frame ────────────────────────────────────────────────────────────────

    pub fn frame(&mut self, ctx: &egui::Context) {
        if self.ultimo_tema != Some(self.cfg.tema_oscuro) {
            theme::aplicar(ctx, self.cfg.tema_oscuro);
            self.ultimo_tema = Some(self.cfg.tema_oscuro);
        }
        let animacion = if self.cfg.reducir_movimiento { 0.0 } else { theme::ANIMACION };
        if ctx.style().animation_time != animacion {
            ctx.style_mut(|s| s.animation_time = animacion);
        }
        if self.actualizacion_inicial {
            self.actualizacion_inicial = false;
            self.revisar_actualizacion(ctx);
        }
        if let Some(res) = self.actualizacion_rx.as_mut().and_then(BackgroundJob::sondear) {
            self.actualizacion_rx = None;
            match res.and_then(|r| r) {
                Ok(act) => { self.actualizacion = act; self.actualizacion_error = None; }
                Err(e) => { self.actualizacion = None; self.actualizacion_error = Some(e); }
            }
        }
        self.sondear_producto();
        self.residencia.sondear();
        let p = self.p();
        if let Some(job_estado) = self.producto_job.as_ref().map(|(job, _)| job.estado.clone()) {
            if ctx.input(|i| i.viewport().close_requested()) {
                ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            }
            self.nav(ctx, &p);
            self.barra_estado_global(ctx, &p);
            egui::CentralPanel::default()
                .frame(egui::Frame::new().fill(p.bg))
                .show(ctx, |_ui| {});
            egui::Area::new(egui::Id::new("progreso_overlay"))
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    egui::Frame::new()
                        .fill(p.panel)
                        .stroke(egui::Stroke::new(1.0_f32, p.border))
                        .corner_radius(10)
                        .inner_margin(20)
                        .shadow(egui::Shadow { offset: [0, 4], blur: 18, spread: 0, color: Color32::from_black_alpha(60) })
                        .show(ui, |ui| {
                            ui.set_max_width(460.0);
                            ui.heading("Operación en curso");
                            ui.add_space(6.0);
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(&job_estado);
                            });
                            ui.add_space(6.0);
                            ui.label(
                                RichText::new("La ventana sigue respondiendo. La edición y el cierre se habilitan al confirmar el resultado, para proteger las decisiones y recibos.")
                                    .color(p.muted)
                                    .size(12.5),
                            );
                        });
                });
            return;
        }
        if ctx.input(|i| i.viewport().close_requested()) && (!self.residencia.solicitar_cierre() || !self.guardar_pendiente()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        }
        let vista_anterior = self.vista;
        // Atajos
        if ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::K))) {
            self.paleta_abierta = !self.paleta_abierta;
            self.paleta_query.clear();
            self.paleta_sel = 0;
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) {
            if self.paleta_abierta {
                self.paleta_abierta = false;
            } else if self.confirmar_reinicio {
                self.confirmar_reinicio = false;
            } else if self.sincronia.is_some() {
                self.sincronia = None;
            } else if self.conciliacion.is_some() {
                self.conciliacion = None;
            } else if self.revision_bitacoras.is_some() {
                self.revision_bitacoras = None;
            }
        }
        if ctx.input(|i| i.key_pressed(Key::F1)) && self.guardar_pendiente() {
            self.vista = Vista::Ajustes;
            self.ajustes_tab = 3;
        }
        if self.vista == Vista::Trabajo
            && !ctx.wants_keyboard_input()
            && ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::Z)))
            && self.work.as_mut().is_some_and(|w| w.deshacer())
        {
            self.aviso("Edición masiva deshecha.", false);
            self.marcar_sucio();
        }
        if !ctx.wants_keyboard_input() {
            const NUM_KEYS: [Key; 9] = [Key::Num1, Key::Num2, Key::Num3, Key::Num4, Key::Num5, Key::Num6, Key::Num7, Key::Num8, Key::Num9];
            for (idx, key) in NUM_KEYS.into_iter().enumerate() {
                if ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, key))) {
                    if self.guardar_pendiente() {
                        self.vista = VISTAS[idx].0;
                    }
                    break;
                }
            }
        }
        if ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::O))) {
            if self.vista == Vista::Descargador {
                self.descargador.abrir_dialogo();
            } else {
                self.abrir_dialogo();
            }
        }
        if matches!(self.vista, Vista::Trabajo | Vista::Correos | Vista::Resoluciones | Vista::Resultados)
            && ctx.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::S)))
        {
            self.iniciar_excel(ctx);
        }
        if self.producto_job.is_some() { return; }
        // Archivos arrastrados a la ventana
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        if !dropped.is_empty() {
            if self.vista == Vista::Anonimizador {
                self.anon_files.extend(dropped);
            } else if self.vista == Vista::Descargador {
                self.descargador.cargar(&dropped[0]);
            } else {
                self.abrir(dropped[0].clone());
            }
        }
        // Guardado automático de configuración (debounce 400 ms)
        if let Some(t) = self.cfg_guardar_en {
            if t.elapsed().as_millis() >= 400 && self.screenshot.is_none() {
                self.guardar_cfg();
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(200));
            }
        }
        // Guardado automático de decisiones (con backoff exponencial ante fallos de disco para evitar tormenta de avisos)
        if let Some(t) = self.sucio {
            let listo = self.sucio_proximo.map_or_else(
                || t.elapsed().as_millis() > 800,
                |prox| Instant::now() >= prox,
            );
            if listo && self.screenshot.is_none() {
                if let Err(e) = self.guardar_sesion_actual() {
                    self.sucio_fallos = self.sucio_fallos.saturating_add(1);
                    let mensaje = format!("No se pudo guardar la sesión: {e}");
                    if self.sucio_fallos == 1 || self.sucio_error.as_deref() != Some(mensaje.as_str()) {
                        self.aviso(mensaje.clone(), true);
                    }
                    const ESPERAS_S: [u64; 4] = [2, 10, 30, 60];
                    let espera = ESPERAS_S[(self.sucio_fallos as usize - 1).min(ESPERAS_S.len() - 1)];
                    self.sucio_proximo = Some(Instant::now() + std::time::Duration::from_secs(espera));
                    self.sucio_error = Some(mensaje);
                } else {
                    self.sucio = None;
                    self.sucio_fallos = 0;
                    self.sucio_proximo = None;
                    self.sucio_error = None;
                }
            } else if self.screenshot.is_none() {
                let esperar_ms = if self.sucio_proximo.is_some() { 1000 } else { 300 };
                ctx.request_repaint_after(std::time::Duration::from_millis(esperar_ms));
            }
        }
        self.aviso_actualizacion(ctx, &p);
        self.nav(ctx, &p);
        self.barra_estado_global(ctx, &p);
        if matches!(self.vista, Vista::Trabajo | Vista::Correos | Vista::Resoluciones | Vista::Resultados) {
            self.barra(ctx, &p);
        }
        if self.producto_job.is_some() { return; }
        self.avisos_panel(ctx, &p);
        self.pildora_descarga_flotante(ctx, &p);
        self.dialogo_sincronia(ctx, &p);
        self.dialogo_conciliacion(ctx, &p);
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(p.bg).inner_margin(egui::Margin::symmetric(18, 12)))
            .show(ctx, |ui| match self.vista {
                Vista::Inicio => self.v_inicio(ui, &p),
                Vista::Trabajo => self.v_trabajo(ui, &p),
                Vista::Correos => self.v_correos(ui, &p),
                Vista::Resoluciones => self.v_resoluciones(ui, &p),
                Vista::Resultados => { egui::ScrollArea::vertical().id_salt("resultados_asistente").show(ui, |ui| self.v_resultados(ui, &p)); }
                Vista::Contactos => self.v_contactos(ui, &p),
                Vista::Anonimizador => self.v_anon(ui, &p),
                // Estas dos vistas son largas y no traen su propio desplazamiento: sin él, lo que queda bajo el borde de la
                // ventana (por ejemplo al abrir «Planificar lote») no se puede alcanzar.
                Vista::Descargador => {
                    egui::ScrollArea::vertical().id_salt("vista descargador").auto_shrink([false, false]).show(ui, |ui| self.descargador.mostrar(ui, &p));
                }
                Vista::Meta4 => {
                    egui::ScrollArea::vertical().id_salt("vista meta4").auto_shrink([false, false]).show(ui, |ui| self.meta4.mostrar(ui, &p));
                }
                Vista::Residencia => {
                    egui::ScrollArea::vertical().id_salt("vista residencia").auto_shrink([false, false])
                        .show(ui, |ui| self.residencia.mostrar(ui, &p));
                }
                Vista::Ajustes => self.v_ajustes(ui, &p),
            });
        if self.paleta_abierta {
            self.paleta_comandos(ctx, &p);
        }
        if self.producto_job.is_some() { return; }
        if self.vista != vista_anterior && !self.guardar_pendiente() { self.vista = vista_anterior; ctx.request_repaint(); }
        if let Some(paquete) = self.descargador.paquete_para_trabajo() {
            self.abrir(paquete);
        }
        if let Some(paquete) = self.descargador.paquete_para_residencia() {
            if self.guardar_pendiente() {
                match self.residencia.agregar_paquete(paquete) {
                    Ok(()) => self.vista = Vista::Residencia,
                    Err(e) => self.aviso(e, true),
                }
            }
        }
        if self.confirmar_reinicio {
            self.dialogo_reinicio(ctx, &p);
        }
    }

    /// «Hay una versión nueva»: se aplica solo con el botón, y la persona puede dejarlo para después.
    fn aviso_actualizacion(&mut self, ctx: &egui::Context, p: &Pal) {
        // D12: una entrega ignorada (anterior, Debug, sin secuencia…) no se anuncia; se ve en Ajustes > Actualizaciones.
        let Some(nueva) = self.actualizacion.clone().filter(|n| !self.actualizacion_oculta && n.ignorada.is_none()) else { return };
        let (mut aplicar, mut despues) = (false, false);
        egui::TopBottomPanel::top("actualizacion")
            .frame(egui::Frame::new().fill(p.panel).inner_margin(egui::Margin::symmetric(18, 8)).stroke(egui::Stroke::new(1.0_f32, p.border)))
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    let commit = if nueva.commit.is_empty() { String::new() } else { format!(" (commit {})", &nueva.commit[..nueva.commit.len().min(7)]) };
                    ui.label(RichText::new(format!("Hay una versión nueva de Flow{commit}.")).strong());
                    if nueva.firma_sin_verificar {
                        ui.label(RichText::new("Firma SHA256.txt.sig presente, sin verificación criptográfica; la integridad se comprueba con SHA-256.").color(p.muted));
                    }
                    ui.label(RichText::new("Se guarda la sesión y Flow se reinicia; la extensión de Chrome y tus datos no cambian.").color(p.muted));
                    if theme::primary(ui, p, "Actualizar ahora").clicked() {
                        aplicar = true;
                    }
                    if ui.button("Más tarde").clicked() {
                        despues = true;
                    }
                });
            });
        if aplicar {
            self.aplicar_actualizacion(ctx);
        }
        if despues {
            self.actualizacion_oculta = true;
        }
    }

    /// Píldora flotante en vivo cuando una descarga corre en segundo plano desde cualquier otra vista.
    fn pildora_descarga_flotante(&mut self, ctx: &egui::Context, p: &Pal) {
        if self.vista == Vista::Descargador {
            return;
        }
        let Some(estado) = self.descargador.activo_barra() else { return };
        let mut ir = false;
        egui::Area::new(egui::Id::new("pildora_descarga_flotante"))
            .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-18.0, -40.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(p.panel)
                    .stroke(egui::Stroke::new(1.2_f32, p.accent))
                    .corner_radius(16)
                    .inner_margin(egui::Margin::symmetric(12, 7))
                    .shadow(egui::Shadow {
                        offset: [0, 4],
                        blur: 16,
                        spread: 0,
                        color: Color32::from_black_alpha(if p.dark { 90 } else { 32 }),
                    })
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(RichText::new(estado).size(12.5).strong().color(p.text));
                            if ui.small_button("Ver →").clicked() {
                                ir = true;
                            }
                        });
                    });
            });
        if ir && self.guardar_pendiente() {
            self.vista = Vista::Descargador;
        }
    }

    /// Paleta de comandos rápida (`Ctrl+K`): salta entre vistas, acciones o causas abiertas por RIT/nombre.
    fn paleta_comandos(&mut self, ctx: &egui::Context, p: &Pal) {
        #[derive(Clone)]
        enum AccionPaleta {
            IrVista(Vista),
            AbrirArchivo,
            GuardarExcel,
            RevisionBitacoras,
            CambiarTema,
            Autodiagnostico,
            AbrirFila(usize),
        }
        let mut items: Vec<(Icono, String, String, AccionPaleta)> = Vec::new();
        for (i, (v, ico, label)) in VISTAS.iter().enumerate() {
            let atajo = if i < 9 { format!("Ctrl+{}", i + 1) } else { "Vista".into() };
            items.push((*ico, format!("Ir a {label}"), atajo, AccionPaleta::IrVista(*v)));
        }
        items.push((Icono::Abrir, "Abrir Excel o ZIP…".into(), "Ctrl+O".into(), AccionPaleta::AbrirArchivo));
        if self.work.is_some() {
            items.push((Icono::Guardar, "Guardar observaciones en Excel".into(), "Ctrl+S".into(), AccionPaleta::GuardarExcel));
        }
        if self.work.as_ref().is_some_and(|w| w.paquete.is_some()) {
            items.push((Icono::Bitacora, "Revisión de bitácoras…".into(), "Paquete".into(), AccionPaleta::RevisionBitacoras));
        }
        items.push((
            if self.cfg.tema_oscuro { Icono::Sol } else { Icono::Luna },
            if self.cfg.tema_oscuro { "Cambiar a tema claro" } else { "Cambiar a tema oscuro" }.into(),
            "Apariencia".into(),
            AccionPaleta::CambiarTema,
        ));
        items.push((Icono::Info, "Ejecutar autodiagnóstico".into(), "Ajustes".into(), AccionPaleta::Autodiagnostico));

        let q = clave(&self.paleta_query);
        let mut filtrados: Vec<(Icono, String, String, AccionPaleta)> = items
            .into_iter()
            .filter(|(_, t, c, _)| q.is_empty() || clave(t).contains(&q) || clave(c).contains(&q))
            .collect();
        if !q.is_empty() {
            if let Some(w) = &self.work {
                for (idx, r) in w.registros.iter().enumerate() {
                    let rit = w.value(r, "rit");
                    let nombre = limpiar_nombre(&w.value(r, "nombre"));
                    if clave(&rit).contains(&q) || clave(&nombre).contains(&q) {
                        filtrados.push((
                            Icono::Tribunal,
                            format!("{rit} · {nombre}"),
                            w.tribunal_clave(r),
                            AccionPaleta::AbrirFila(idx),
                        ));
                        if filtrados.len() >= 14 {
                            break;
                        }
                    }
                }
            }
        }
        if self.paleta_sel >= filtrados.len() {
            self.paleta_sel = 0;
        }
        if ctx.input(|i| i.key_pressed(Key::ArrowDown)) && !filtrados.is_empty() {
            self.paleta_sel = (self.paleta_sel + 1) % filtrados.len();
        }
        if ctx.input(|i| i.key_pressed(Key::ArrowUp)) && !filtrados.is_empty() {
            self.paleta_sel = (self.paleta_sel + filtrados.len() - 1) % filtrados.len();
        }
        let mut ejecutar: Option<AccionPaleta> = None;
        if ctx.input(|i| i.key_pressed(Key::Enter)) {
            if let Some((_, _, _, acc)) = filtrados.get(self.paleta_sel) {
                ejecutar = Some(acc.clone());
            }
        }
        egui::Area::new(egui::Id::new("paleta_comandos"))
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 76.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::new()
                    .fill(p.panel)
                    .stroke(egui::Stroke::new(1.2_f32, p.accent))
                    .corner_radius(12)
                    .inner_margin(14)
                    .shadow(egui::Shadow {
                        offset: [0, 8],
                        blur: 28,
                        spread: 0,
                        color: Color32::from_black_alpha(if p.dark { 140 } else { 55 }),
                    })
                    .show(ui, |ui| {
                        ui.set_width(540.0);
                        ui.horizontal(|ui| {
                            crate::iconos::icono(ui, Icono::Buscar, 18.0, p.accent);
                            let resp = ui.add(
                                egui::TextEdit::singleline(&mut self.paleta_query)
                                    .id_source("paleta_buscador")
                                    .hint_text("Ir a una vista, ejecutar acción o buscar causa por RIT / nombre…")
                                    .desired_width(f32::INFINITY),
                            );
                            resp.request_focus();
                        });
                        ui.add_space(6.0);
                        ui.separator();
                        ui.add_space(4.0);
                        if filtrados.is_empty() {
                            ui.label(RichText::new("Sin coincidencias.").color(p.muted).size(12.5));
                        } else {
                            egui::ScrollArea::vertical().max_height(320.0).show(ui, |ui| {
                                for (i, (ico, titulo, tag, acc)) in filtrados.iter().enumerate() {
                                    let activo = i == self.paleta_sel;
                                    let fill = if activo { p.accent_soft } else { Color32::TRANSPARENT };
                                    let mut lbl_clicked = false;
                                    let mut lbl_hovered = false;
                                    let r = egui::Frame::new()
                                        .fill(fill)
                                        .corner_radius(7)
                                        .inner_margin(egui::Margin::symmetric(10, 6))
                                        .show(ui, |ui| {
                                            ui.set_width(ui.available_width());
                                            ui.horizontal(|ui| {
                                                crate::iconos::icono(ui, *ico, 17.0, if activo { p.accent } else { p.muted });
                                                let lbl = ui.add(
                                                    egui::Label::new(
                                                        RichText::new(titulo)
                                                            .color(if activo { p.accent } else { p.text })
                                                            .size(13.5),
                                                    )
                                                    .sense(egui::Sense::click()),
                                                );
                                                lbl_clicked = lbl.clicked();
                                                lbl_hovered = lbl.hovered();
                                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                    if tag.starts_with("Ctrl+") {
                                                        theme::keycap(ui, p, tag);
                                                    } else {
                                                        ui.label(RichText::new(tag).color(p.muted).size(11.5));
                                                    }
                                                });
                                            });
                                        });
                                    let click = ui.interact(r.response.rect, egui::Id::new(("paleta_item", i)), egui::Sense::click());
                                    if click.hovered() || lbl_hovered {
                                        self.paleta_sel = i;
                                    }
                                    if click.clicked() || lbl_clicked {
                                        ejecutar = Some(acc.clone());
                                    }
                                }
                            });
                        }
                        ui.add_space(4.0);
                        ui.label(RichText::new("↑↓ navegar · Enter ejecutar · Esc cerrar").size(11.0).color(p.muted));
                    });
            });
        if let Some(acc) = ejecutar {
            self.paleta_abierta = false;
            match acc {
                AccionPaleta::IrVista(v) => {
                    if self.guardar_pendiente() {
                        self.vista = v;
                    }
                }
                AccionPaleta::AbrirArchivo => self.abrir_dialogo(),
                AccionPaleta::GuardarExcel => self.iniciar_excel(ctx),
                AccionPaleta::RevisionBitacoras => {
                    if let Some(w) = self.work.as_ref() {
                        self.vista = Vista::Trabajo;
                        self.revision_bitacoras = Some(crate::revision_ui::Dialogo::nuevo(w, self.corte()));
                    }
                }
                AccionPaleta::CambiarTema => {
                    self.cfg.tema_oscuro = !self.cfg.tema_oscuro;
                    self.guardar_cfg();
                }
                AccionPaleta::Autodiagnostico => {
                    if self.guardar_pendiente() {
                        self.vista = Vista::Ajustes;
                        self.ajustes_tab = 3;
                        self.autodiagnostico = Some(crate::autodiagnostico::ejecutar());
                    }
                }
                AccionPaleta::AbrirFila(idx) => {
                    if self.guardar_pendiente() {
                        self.vista = Vista::Trabajo;
                        self.sel = Some(idx);
                        self.desplazar_sel = true;
                        self.filtro.clear();
                        self.filtro_estado = None;
                        self.filtro_trib.clear();
                        self.solo_marcadas = false;
                    }
                }
            }
        }
    }

    /// Lo que el riel necesita de la sesión (conteos en caché por revisión).
    fn hechos(&mut self) -> crate::riel::Hechos {
        if let Some(w) = self.work.as_ref() {
            if self.view_cache.rev_conteos != self.revision {
                self.view_cache.conteos = w.conteos();
                self.view_cache.rev_conteos = self.revision;
            }
        }
        let hay = self.work.is_some();
        let c = &self.view_cache.conteos;
        let n = |e: Estado| if hay { c.get(e.label()).copied().unwrap_or(0) } else { 0 };
        crate::riel::Hechos {
            descarga_activa: self.descargador.activo_barra().is_some(),
            hay_trabajo: hay,
            por_revisar: n(Estado::Propuesta) + n(Estado::Atencion),
            revisadas: n(Estado::Revisada),
            borradores: self.borradores.len(),
            borradores_guardados: self.borradores.iter().filter(|b| b.guardado.is_some()).count(),
            proyectos: self.proyectos.len(),
            productos: self.productos.len(),
        }
    }

    /// Riel de jornada: marca DP2, «Ir rápido», las cinco estaciones cosidas por el hilo, informes del mes,
    /// resguardo y preferencias. Reemplaza el menú lateral de 10 ítems.
    fn nav(&mut self, ctx: &egui::Context, p: &Pal) {
        let mut abrir_paleta = false;
        let mut ir: Option<Vista> = None;
        let hechos = self.hechos();
        let est = crate::riel::estaciones(&hechos, self.vista);
        let hasta = crate::riel::hilo_hasta(&est);
        egui::SidePanel::left("nav")
            .exact_width(252.0)
            .resizable(false)
            .frame(
                egui::Frame::new()
                    .fill(p.nav)
                    .stroke(egui::Stroke::new(1.0_f32, p.border))
                    .inner_margin(egui::Margin::symmetric(14, 14)),
            )
            .show(ctx, |ui| {
                egui::ScrollArea::vertical()
                    .id_salt("riel")
                    .auto_shrink([false, false])
                    .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
                    .show(ui, |ui| {
                let marca = ui
                    .horizontal(|ui| {
                        let (rect, _) = ui.allocate_exact_size(egui::vec2(34.0, 34.0), egui::Sense::hover());
                        pintar_dp2(ui.painter(), rect);
                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 0.0;
                            ui.label(RichText::new("Flow").font(theme::display(ui, 20.0)).color(p.text));
                            ui.label(RichText::new("Cuaderno de jornada · CSMP").size(11.0).color(p.muted));
                        });
                    })
                    .response;
                if ui.interact(marca.rect, egui::Id::new("marca_inicio"), egui::Sense::click()).on_hover_text("Inicio").clicked() {
                    ir = Some(Vista::Inicio);
                }
                ui.add_space(10.0);
                if theme::boton_tam(ui, p, Icono::Buscar, "Ir rápido…   Ctrl+K", theme::Estilo::Secundario, Some(ui.available_width()))
                    .on_hover_text("Vistas, acciones y causas por RIT o nombre")
                    .clicked()
                {
                    abrir_paleta = true;
                }
                ui.add_space(12.0);
                seccion_riel(ui, p, "TU JORNADA");
                ui.add_space(2.0);
                // El hilo va bajo los nodos: se dibuja antes, con las posiciones que tendrán las filas.
                const ALTO: f32 = 50.0;
                let gap = ui.spacing().item_spacing.y;
                let x_nodo = ui.min_rect().left() + 22.0;
                let y0 = ui.cursor().top() + ALTO / 2.0;
                let centro = |i: usize| egui::pos2(x_nodo, y0 + i as f32 * (ALTO + gap));
                for i in 0..4 {
                    let (a, b) = (centro(i), centro(i + 1));
                    if i < hasta {
                        ui.painter().line_segment([a, b], egui::Stroke::new(2.2_f32, p.hilo));
                    } else {
                        ui.painter().extend(egui::Shape::dashed_line(&[a, b], egui::Stroke::new(1.4_f32, p.border.gamma_multiply(1.6)), 3.0, 3.0));
                    }
                }
                for (i, e) in est.iter().enumerate() {
                    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), ALTO), egui::Sense::click());
                    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, e.verbo));
                    let actual = e.estado == crate::riel::EstadoEstacion::Actual;
                    let pintor = ui.painter();
                    if actual {
                        pintor.rect(rect, 10.0, p.nav_active_bg, egui::Stroke::new(1.0_f32, p.border), egui::StrokeKind::Inside);
                    } else if resp.hovered() {
                        pintor.rect_filled(rect, 10.0, if p.dark { Color32::from_white_alpha(10) } else { Color32::from_black_alpha(9) });
                    }
                    let c = egui::pos2(x_nodo, rect.center().y);
                    debug_assert!((c.y - centro(i).y).abs() < 0.5);
                    match e.estado {
                        crate::riel::EstadoEstacion::Hecha => {
                            pintor.circle_filled(c, 13.0, p.accent);
                            crate::iconos::pintar(pintor, egui::Rect::from_center_size(c, egui::vec2(15.0, 15.0)), Icono::Visto, if p.dark { p.nav } else { Color32::WHITE }, 2.2);
                        }
                        crate::riel::EstadoEstacion::Actual => {
                            pintor.circle_filled(c, 13.0, p.hilo);
                            pintor.text(c, egui::Align2::CENTER_CENTER, e.n.to_string(), egui::FontId::monospace(12.0), if p.dark { Color32::from_rgb(26, 19, 6) } else { Color32::WHITE });
                        }
                        crate::riel::EstadoEstacion::Pendiente => {
                            pintor.circle_filled(c, 13.0, p.nav);
                            pintor.circle_stroke(c, 12.5, egui::Stroke::new(1.4_f32, p.border.gamma_multiply(1.6)));
                            pintor.text(c, egui::Align2::CENTER_CENTER, e.n.to_string(), egui::FontId::monospace(11.5), p.muted);
                        }
                    }
                    let x = rect.left() + 44.0;
                    let tinta = if actual { p.text } else { p.nav_text };
                    pintor.text(egui::pos2(x, rect.top() + 9.0), egui::Align2::LEFT_TOP, e.verbo, theme::fuerte(ui, 13.8), tinta);
                    pintor.text(egui::pos2(x, rect.top() + 28.0), egui::Align2::LEFT_TOP, e.sub, egui::FontId::proportional(11.3), p.muted);
                    if !e.pendiente.is_empty() {
                        let color = if actual { if p.dark { p.hilo } else { p.amber } } else { p.muted };
                        pintor.text(egui::pos2(rect.right() - 8.0, rect.top() + 11.0), egui::Align2::RIGHT_TOP, &e.pendiente, egui::FontId::monospace(10.5), color);
                    }
                    if resp.on_hover_text(format!("{} · Ctrl+{}", e.sub, e.n)).clicked() {
                        ir = Some(e.vista);
                    }
                }
                ui.add_space(12.0);
                seccion_riel(ui, p, "INFORMES DEL MES");
                for (v, ico, label, atajo) in [(Vista::Meta4, Icono::Meta4, "Meta 4", "Ctrl+6"), (Vista::Residencia, Icono::Residencia, "Residencia", "Ctrl+7")] {
                    if item_riel(ui, p, ico, label, atajo, self.vista == v).clicked() {
                        ir = Some(v);
                    }
                }
                ui.add_space(8.0);
                seccion_riel(ui, p, "RESGUARDO");
                if item_riel(ui, p, Icono::Anonimizador, "Anonimizador", "Ctrl+K", self.vista == Vista::Anonimizador).clicked() {
                    ir = Some(Vista::Anonimizador);
                }
                // El pie va al fondo solo con el espacio que sobra; en una ventana baja el riel se desplaza en vez de
                // dibujar el pie encima de las secciones (antes `bottom_up` los superponía).
                let id_pie = egui::Id::new("riel_alto_pie");
                let alto_pie = ui.data(|d| d.get_temp::<f32>(id_pie)).unwrap_or(150.0);
                let libre = ui.available_height() - alto_pie;
                ui.add_space(libre.max(8.0));
                let inicio_pie = ui.cursor().top();
                for (v, ico, label, atajo) in [(Vista::Contactos, Icono::Contactos, "Contactos", "Ctrl+8"), (Vista::Ajustes, Icono::Ajustes, "Ajustes", "Ctrl+9")] {
                    if item_riel(ui, p, ico, label, atajo, self.vista == v).clicked() {
                        ir = Some(v);
                    }
                }
                ui.add_space(4.0);
                let (ico, t) = if self.cfg.tema_oscuro { (Icono::Sol, "Tema claro") } else { (Icono::Luna, "Tema oscuro") };
                if theme::boton_tam(ui, p, ico, t, theme::Estilo::Secundario, Some(ui.available_width())).clicked() {
                    self.cfg.tema_oscuro = !self.cfg.tema_oscuro;
                    self.guardar_cfg();
                }
                ui.add_space(6.0);
                theme::shield_badge(ui, p.green, Icono::Escudo, "Modo seguro · Solo lectura · CC fijo", p.dark);
                let medido = ui.min_rect().bottom() - inicio_pie;
                if (medido - alto_pie).abs() > 0.5 {
                    ui.data_mut(|d| d.insert_temp(id_pie, medido));
                    ui.ctx().request_repaint();
                }
                });
            });
        if let Some(v) = ir {
            if self.guardar_pendiente() {
                self.vista = v;
            }
        }
        if abrir_paleta {
            self.paleta_abierta = true;
            self.paleta_query.clear();
            self.paleta_sel = 0;
        }
    }

    /// Inicio: en tres segundos, qué hay pendiente hoy y por dónde seguir.
    fn v_inicio(&mut self, ui: &mut egui::Ui, p: &Pal) {
        use chrono::{Datelike, Timelike};
        let h = self.hechos();
        let est = crate::riel::estaciones(&h, Vista::Inicio);
        let ahora = chrono::Local::now();
        let saludo = match ahora.hour() {
            5..=11 => "Buenos días",
            12..=19 => "Buenas tardes",
            _ => "Buenas noches",
        };
        const DIAS: [&str; 7] = ["lunes", "martes", "miércoles", "jueves", "viernes", "sábado", "domingo"];
        const MESES: [&str; 12] = ["enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre", "noviembre", "diciembre"];
        let fecha = format!("{} {} de {}", DIAS[ahora.weekday().num_days_from_monday() as usize], ahora.day(), MESES[ahora.month0() as usize]);
        let mut ir: Option<Vista> = None;
        egui::ScrollArea::vertical().id_salt("inicio").auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(ui.available_width().min(1180.0));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let ancho_texto = (ui.available_width() - 330.0).max(420.0);
                ui.vertical(|ui| {
                    ui.set_width(ancho_texto);
                    ui.label(RichText::new(fecha.to_uppercase()).monospace().size(11.0).color(if p.dark { p.hilo } else { p.amber }));
                    ui.label(RichText::new(saludo).font(theme::display(ui, 34.0)).color(p.text));
                    ui.add_space(2.0);
                    ui.label(RichText::new(crate::riel::resumen(&h)).size(15.0).color(p.muted));
                    ui.add_space(12.0);
                    ui.horizontal(|ui| {
                        if !h.hay_trabajo {
                            if theme::boton(ui, p, Icono::Abrir, "Abrir Excel o ZIP…", theme::Estilo::Primario).clicked() {
                                self.abrir_dialogo();
                            }
                            if theme::boton(ui, p, Icono::Descargar, "Descargar un paquete", theme::Estilo::Secundario).clicked() {
                                ir = Some(Vista::Descargador);
                            }
                        } else {
                            let sig = est.iter().find(|e| e.estado == crate::riel::EstadoEstacion::Actual).map(|e| (e.vista, e.verbo)).unwrap_or((Vista::Trabajo, "Revisar"));
                            if theme::boton(ui, p, Icono::Siguiente, &format!("Seguir: {}", sig.1), theme::Estilo::Primario).clicked() {
                                ir = Some(sig.0);
                            }
                            if theme::boton(ui, p, Icono::Abrir, "Abrir otro archivo…", theme::Estilo::Secundario).clicked() {
                                self.abrir_dialogo();
                            }
                        }
                    });
                });
                crate::arte::mostrar(ui, p, crate::arte::Arte::Portada, 300.0);
            });
            ui.add_space(18.0);
            theme::seccion(ui, p, "Tu jornada");
            ui.add_space(4.0);
            ui.columns(5, |cols| {
                for (i, e) in est.iter().enumerate() {
                    let ui = &mut cols[i];
                    let actual = e.estado == crate::riel::EstadoEstacion::Actual;
                    let hecha = e.estado == crate::riel::EstadoEstacion::Hecha;
                    let marco = theme::card(p).stroke(egui::Stroke::new(if actual { 1.6_f32 } else { 1.0_f32 }, if actual { p.hilo } else { p.border }));
                    let r = marco
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.set_min_height(112.0);
                            ui.horizontal(|ui| {
                                crate::iconos::icono(ui, e.icono, 24.0, if hecha { p.accent } else if actual { if p.dark { p.hilo } else { p.amber } } else { p.muted });
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if hecha {
                                        crate::iconos::icono(ui, Icono::Visto, 16.0, p.accent);
                                    } else {
                                        theme::keycap(ui, p, &format!("Ctrl+{}", e.n));
                                    }
                                });
                            });
                            ui.add_space(4.0);
                            ui.label(RichText::new(format!("{} · {}", e.n, e.verbo)).font(theme::fuerte(ui, 15.0)).color(p.text));
                            ui.label(RichText::new(e.sub).size(12.0).color(p.muted));
                            ui.add_space(4.0);
                            let pend = if e.pendiente.is_empty() { if hecha { "hecho".to_string() } else { "sin pendientes".into() } } else { e.pendiente.clone() };
                            ui.label(RichText::new(pend).monospace().size(11.5).color(if actual { if p.dark { p.hilo } else { p.amber } } else { p.muted }));
                        })
                        .response;
                    let r = ui.interact(r.rect, egui::Id::new(("inicio_estacion", i)), egui::Sense::click());
                    r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, format!("Ir a {}", e.verbo)));
                    if r.clicked() {
                        ir = Some(e.vista);
                    }
                }
            });
            ui.add_space(18.0);
            ui.columns(2, |cols| {
                {
                    let ui = &mut cols[0];
                    theme::seccion(ui, p, "Informes del mes y resguardo");
                    ui.add_space(4.0);
                    for (v, ico, t, d) in [
                        (Vista::Meta4, Icono::Meta4, "Meta 4", "Informe mensual de metas desde los paquetes del Descargador."),
                        (Vista::Residencia, Icono::Residencia, "Residencia", "Control mensual en tres pasos: importar, revisar y exportar."),
                        (Vista::Anonimizador, Icono::Anonimizador, "Anonimizador", "Copias ficticias verificables, con el original intacto."),
                    ] {
                        let r = theme::card_subtle(p)
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.horizontal(|ui| {
                                    crate::iconos::icono(ui, ico, 22.0, p.accent);
                                    ui.vertical(|ui| {
                                        ui.spacing_mut().item_spacing.y = 1.0;
                                        ui.label(RichText::new(t).font(theme::fuerte(ui, 14.0)).color(p.text));
                                        ui.label(RichText::new(d).size(12.0).color(p.muted));
                                    });
                                });
                            })
                            .response;
                        if ui.interact(r.rect, egui::Id::new(("inicio_informe", t)), egui::Sense::click()).clicked() {
                            ir = Some(v);
                        }
                        ui.add_space(4.0);
                    }
                }
                {
                    let ui = &mut cols[1];
                    theme::seccion(ui, p, "Modo seguro");
                    ui.add_space(4.0);
                    theme::card(p).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        for (ico, t) in [
                            (Icono::Candado, "RUS y SATURNO quedan en solo lectura: Flow no escribe en ellos."),
                            (Icono::Comunicar, "Outlook solo guarda borradores, con CC fijo ucc_concepcion@pjud.cl."),
                            (Icono::Escudo, "Los datos no salen del equipo; las sesiones duran 60 días."),
                            (Icono::Ojo, "Flow propone y explica; tú revisas y decides."),
                        ] {
                            theme::etiqueta(ui, ico, t, p.text, 13.0);
                        }
                    });
                    ui.add_space(10.0);
                    if !h.hay_trabajo {
                        ui.label(RichText::new("¿Solo quieres probar? Usa un libro de ejemplo con datos ficticios:").color(p.muted).size(12.5));
                        ui.horizontal_wrapped(|ui| {
                            for m in Mode::ALL {
                                if ui.button(format!("Ejemplo {}", m.label())).clicked() {
                                    self.cargar_ejemplo(m);
                                }
                            }
                        });
                    }
                }
            });
        });
        if let Some(v) = ir {
            if self.guardar_pendiente() {
                self.vista = v;
            }
        }
    }

    fn barra(&mut self, ctx: &egui::Context, p: &Pal) {
        egui::TopBottomPanel::top("barra")
            .frame(egui::Frame::new().fill(p.panel).inner_margin(egui::Margin::symmetric(18, 10)).stroke(egui::Stroke::new(1.0_f32, p.border)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if theme::boton(ui, p, Icono::Abrir, "Abrir Excel o ZIP…", theme::Estilo::Primario).on_hover_text("Ctrl+O · Excel de RUS o paquete CSMP · también puedes arrastrar el archivo").clicked() {
                        self.abrir_dialogo();
                    }
                    if theme::boton(ui, p, Icono::Excel, "Guardar observaciones", theme::Estilo::Secundario).on_hover_text("Ctrl+S · copia del Excel original con la observación de cada fila (requiere Excel)").clicked() {
                        self.iniciar_excel(ctx);
                    }
                    ui.separator();
                    ui.label(RichText::new("Corte").color(p.muted));
                    let r = ui.add(egui::TextEdit::singleline(&mut self.corte_txt).desired_width(88.0).hint_text("dd/mm/aaaa"));
                    if parse_date_text(&self.corte_txt).is_none() {
                        ui.label(RichText::new("Fecha inválida").color(p.red)).on_hover_text("Usa dd/mm/aaaa. Se conserva el corte y análisis anteriores.");
                    } else if r.lost_focus() || (r.has_focus() && ui.input(|i| i.key_pressed(Key::Enter))) {
                        self.reanalizar();
                    }
                    ui.label(RichText::new("Etapa").color(p.muted));
                    let actual = self.work.as_ref().map(|w| w.mode()).or(self.pedida);
                    let mut elegida = actual;
                    egui::ComboBox::from_id_salt("etapa")
                        .selected_text(actual.map(|m| m.label()).unwrap_or("Automática"))
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut elegida, None, "Automática");
                            for m in Mode::ALL {
                                let ok = self.work.as_ref().is_none_or(|w| w.modos_posibles.contains(&m));
                                ui.add_enabled_ui(ok, |ui| {
                                    ui.selectable_value(&mut elegida, Some(m), m.label());
                                });
                            }
                        });
                    if elegida != actual {
                        self.elegir_etapa(elegida);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if let Some(w) = &self.work {
                            ui.label(RichText::new(format!("{} · {} filas", w.nombre, w.registros.len())).color(p.muted).size(12.5));
                            crate::iconos::icono(ui, Icono::Excel, 16.0, p.muted);
                        } else {
                            ui.label(RichText::new("Sin archivo abierto").color(p.muted).size(12.5));
                        }
                    });
                });
            });
    }

    fn barra_estado_global(&mut self, ctx: &egui::Context, p: &Pal) {
        let dark = self.cfg.tema_oscuro;
        let (chrome_ok, chrome_lbl) = self.descargador.estado_barra();
        let descarga_activa = self.descargador.activo_barra();
        let job_activo = self.producto_job.as_ref().map(|(j, _)| j.estado.clone());
        let buscando_act = self.actualizacion_rx.is_some();
        let sin_guardar = self.sucio.is_some() || self.cfg_sucia;
        let error_guardar = self.sucio_error.clone();
        let mut reintentar_guardar = false;
        let mut ir_ayuda = false;
        egui::TopBottomPanel::bottom("estado_global")
            .exact_height(36.0)
            .frame(
                egui::Frame::new()
                    .fill(p.panel)
                    .inner_margin(egui::Margin::symmetric(14, 4))
                    .stroke(egui::Stroke::new(1.0_f32, p.border)),
            )
            .show(ctx, |ui| {
                ui.horizontal_centered(|ui| {
                    theme::status_pill(ui, if chrome_ok { p.green } else { p.gray }, chrome_lbl, p, dark);
                    ui.separator();
                    if let Some(err) = error_guardar.as_deref() {
                        theme::etiqueta(ui, Icono::Alerta, "Error al guardar", p.red, 12.0).on_hover_text(err);
                        if ui.small_button("Reintentar").clicked() {
                            reintentar_guardar = true;
                        }
                    } else if sin_guardar {
                        ui.label(RichText::new("● Cambios sin guardar").size(12.0).color(p.amber));
                    } else {
                        theme::etiqueta(ui, Icono::Visto, "Guardado", p.green, 12.0);
                    }
                    if let Some(estado) = job_activo.as_deref().or(descarga_activa) {
                        ui.separator();
                        ui.spinner();
                        ui.label(RichText::new(estado).size(12.0).color(p.muted));
                    } else if buscando_act {
                        ui.separator();
                        ui.spinner();
                        ui.label(RichText::new("Buscando actualizaciones…").size(12.0).color(p.muted));
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.small_button("? Ayuda (F1)").clicked() {
                            ir_ayuda = true;
                        }
                    });
                });
            });
        if reintentar_guardar {
            self.sucio_proximo = Some(Instant::now());
            self.sucio = Some(Instant::now());
            ctx.request_repaint();
        }
        if ir_ayuda && self.producto_job.is_none() && self.guardar_pendiente() {
            self.vista = Vista::Ajustes;
            self.ajustes_tab = 3;
        }
    }

    fn avisos_panel(&mut self, ctx: &egui::Context, p: &Pal) {
        self.avisos.retain(|(_, e, t)| t.elapsed().as_secs() < if *e { 14 } else { 7 });
        if self.avisos.is_empty() {
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(500));
        let mut cerrar = None;
        egui::Area::new(egui::Id::new("avisos"))
            .anchor(egui::Align2::RIGHT_BOTTOM, egui::vec2(-16.0, -38.0))
            .show(ctx, |ui| {
                for (i, (t, e, _)) in self.avisos.iter().enumerate().rev().take(4) {
                    let c = if *e { p.red } else { p.accent };
                    egui::Frame::new()
                        .fill(p.panel)
                        .stroke(egui::Stroke::new(1.0_f32, c))
                        .corner_radius(8)
                        .inner_margin(10)
                        .shadow(egui::Shadow { offset: [0, 3], blur: 12, spread: 0, color: Color32::from_black_alpha(40) })
                        .show(ui, |ui| {
                            ui.set_max_width(420.0);
                            ui.horizontal(|ui| {
                                crate::iconos::icono(ui, if *e { Icono::Alerta } else { Icono::Info }, 17.0, c);
                                ui.label(RichText::new(t).color(p.text).size(13.0));
                                if theme::boton_icono(ui, p, Icono::Quitar, "Cerrar aviso").clicked() {
                                    cerrar = Some(i);
                                }
                            });
                        });
                    ui.add_space(6.0);
                }
            });
        if let Some(i) = cerrar {
            self.avisos.remove(i);
        }
    }

    // ── Trabajo ──────────────────────────────────────────────────────────────

    fn color_estado(p: &Pal, e: Estado) -> Color32 {
        match e {
            Estado::Propuesta => p.accent,
            Estado::Atencion => p.amber,
            Estado::Revisada => p.green,
            Estado::Excluido => p.gray,
            Estado::SinObservacion => p.muted,
        }
    }

    fn filtrados(&mut self) -> Vec<usize> {
        let Some(w) = &self.work else { return vec![] };
        let key = format!("{}|{:?}|{}|{}|{:?}|{}", self.filtro, self.filtro_estado, self.filtro_trib, self.solo_marcadas, self.sort, self.revision);
        if key == self.cache_key {
            return self.cache.clone();
        }
        let q = clave(&self.filtro);
        let mut out: Vec<usize> = w
            .registros
            .iter()
            .enumerate()
            .filter(|(_, r)| self.filtro_estado.is_none_or(|e| r.estado() == e))
            .filter(|(_, r)| self.filtro_trib.is_empty() || w.tribunal_clave(r) == self.filtro_trib)
            .filter(|(_, r)| !self.solo_marcadas || r.seleccionada)
            .filter(|(_, r)| {
                q.is_empty()
                    || ["rit", "nombre", "programa", "rut"].iter().any(|k| clave(&w.value(r, k)).contains(&q))
                    || clave(r.observacion()).contains(&q)
            })
            .map(|(i, _)| i)
            .collect();
        if let Some((col, asc)) = self.sort {
            out.sort_by(|&a, &b| {
                let ra = &w.registros[a];
                let rb = &w.registros[b];
                let ord = match col {
                    SortCol::Estado => ra.estado().label().cmp(rb.estado().label()),
                    SortCol::Rit => clave(&w.value(ra, "rit")).cmp(&clave(&w.value(rb, "rit"))),
                    SortCol::Nombre => clave(&limpiar_nombre(&w.value(ra, "nombre"))).cmp(&clave(&limpiar_nombre(&w.value(rb, "nombre")))),
                    SortCol::Programa => clave(&w.value(ra, "programa")).cmp(&clave(&w.value(rb, "programa"))),
                    SortCol::Tribunal => w.tribunal_clave(ra).cmp(&w.tribunal_clave(rb)),
                };
                if asc { ord } else { ord.reverse() }
            });
        }
        self.cache_key = key;
        self.cache = out.clone();
        out
    }

    /// Edición masiva de las filas marcadas (también las que el filtro oculta) y su «Deshacer».
    fn barra_masiva(&mut self, ui: &mut egui::Ui, p: &Pal) {
        use crate::trabajo::AccionMasiva;
        let (marcadas, puede_deshacer) = match self.work.as_ref() {
            Some(w) => {
                let m: Vec<usize> = w.registros.iter().enumerate().filter(|(_, r)| r.seleccionada).map(|(i, _)| i).collect();
                (m, !w.historial.is_empty())
            }
            None => return,
        };
        if marcadas.is_empty() && !puede_deshacer {
            return;
        }
        let visibles: std::collections::BTreeSet<usize> = self.filtrados().into_iter().collect();
        let ocultas = marcadas.iter().filter(|i| !visibles.contains(i)).count();
        let mut accion: Option<AccionMasiva> = None;
        let mut deshacer = false;
        egui::Frame::new()
            .fill(p.accent_soft)
            .stroke(egui::Stroke::new(1.0_f32, p.accent.gamma_multiply(0.45)))
            .corner_radius(8)
            .inner_margin(egui::Margin::symmetric(12, 6))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    ui.label(RichText::new(format!("✓ {} marcadas", marcadas.len())).strong().color(p.accent));
                    if ocultas > 0 {
                        ui.label(RichText::new(format!("({ocultas} ocultas por el filtro: también se editan)")).color(p.amber).size(12.0));
                    }
                    ui.separator();
                    ui.add_enabled_ui(!marcadas.is_empty(), |ui| {
                        if theme::success_button(ui, p, "Revisar marcadas").clicked() {
                            accion = Some(AccionMasiva::Revisada(true));
                        }
                        egui::ComboBox::from_id_salt("res masivo").selected_text("RES de las marcadas…").show_ui(ui, |ui| {
                            if ui.selectable_label(false, "Automático").clicked() {
                                accion = Some(AccionMasiva::Res(String::new()));
                            }
                            for (k, l) in TIPOS {
                                if ui.selectable_label(false, l).clicked() {
                                    accion = Some(AccionMasiva::Res(k.into()));
                                }
                            }
                        });
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        deshacer = ui.add_enabled_ui(puede_deshacer, |ui| theme::boton(ui, p, Icono::Deshacer, "Deshacer", theme::Estilo::Secundario)).inner.on_hover_text("Ctrl+Z · vuelve atrás la última edición masiva").clicked();
                    });
                });
            });
        let mensaje = if let Some(a) = accion {
            self.work.as_mut().map(|w| w.aplicar_masivo(&marcadas, &a).map(|n| format!("{n} filas cambiadas. Puedes deshacerlo.")))
        } else if deshacer {
            self.work.as_mut().map(|w| Ok(if w.deshacer() { "Edición masiva deshecha.".to_string() } else { "No hay nada que deshacer.".to_string() }))
        } else {
            None
        };
        match mensaje {
            Some(Ok(t)) => {
                self.aviso(t, false);
                self.marcar_sucio();
            }
            Some(Err(e)) => self.aviso(e, true),
            None => {}
        }
    }

    fn vacio(&mut self, ui: &mut egui::Ui, p: &Pal) {
        ui.add_space(30.0);
        ui.vertical_centered(|ui| {
            theme::card(p).show(ui, |ui| {
                ui.set_max_width(620.0);
                ui.vertical_centered(|ui| {
                    crate::iconos::icono(ui, Icono::Revisar, 44.0, p.accent);
                    ui.label(RichText::new("Abre un Excel de RUS o un paquete CSMP").size(22.0).strong());
                    ui.label(RichText::new("Puedes abrir los .xls de SITFA (también HTML o XML), .xlsx, .xlsm y paquetes ZIP del Descargador. Flow propone observaciones con las reglas de Laja, Mulchén y Tomé.").color(p.muted));
                    ui.add_space(12.0);
                    if theme::boton(ui, p, Icono::Abrir, "Abrir Excel o ZIP…", theme::Estilo::Primario).clicked() {
                        self.abrir_dialogo();
                    }
                    ui.add_space(14.0);
                    ui.label(RichText::new("¿Solo quieres probar? Usa un libro de ejemplo con datos ficticios:").color(p.muted).size(12.5));
                    ui.horizontal(|ui| {
                        ui.add_space((ui.available_width() / 2.0 - 170.0).max(0.0));
                        for m in Mode::ALL {
                            if ui.button(format!("Ejemplo {}", m.label())).clicked() {
                                self.cargar_ejemplo(m);
                            }
                        }
                    });
                });
            });
        });
    }

    fn seleccionar_desde_bitacoras(&mut self, filas: &[usize]) -> bool {
        let Some(w) = &mut self.work else { return false; };
        let anteriores: Vec<_> = w.registros.iter().map(|r| r.seleccionada).collect();
        let seleccionadas = w.reemplazar_seleccion(filas);
        let Some(&primera) = seleccionadas.first() else { return false; };
        if self.screenshot.is_none() {
            w.preparados.borradores = self.borradores.clone();
            w.preparados.proyectos = self.proyectos.clone();
            if let Err(error) = w.guardar_sesion() {
                for (r, marcada) in w.registros.iter_mut().zip(anteriores) {
                    r.seleccionada = marcada;
                }
                self.aviso(format!("No se pudo guardar la selección: {error}"), true);
                return false;
            }
            self.sucio = None;
        }
        self.sel = Some(primera);
        self.desplazar_sel = true;
        self.filtro.clear();
        self.filtro_estado = None;
        self.filtro_trib.clear();
        self.solo_marcadas = true;
        self.revision += 1;
        self.aviso(format!("{} registros seleccionados en Trabajo.", seleccionadas.len()), false);
        true
    }

    fn v_trabajo(&mut self, ui: &mut egui::Ui, p: &Pal) {
        if self.work.is_none() {
            self.vacio(ui, p);
            return;
        }
        let dark = self.cfg.tema_oscuro;
        if self.view_cache.rev_conteos != self.revision {
            self.view_cache.conteos = self.work.as_ref().unwrap().conteos();
            self.view_cache.rev_conteos = self.revision;
        }
        if self.view_cache.rev_avisos != self.revision {
            self.view_cache.avisos_paquete = self.work.as_ref().and_then(|w| w.paquete.as_ref()).map(|p| p.avisos_agrupados()).unwrap_or_default();
            self.view_cache.rev_avisos = self.revision;
        }
        let (total, ms, modo, cruce) = {
            let w = self.work.as_ref().unwrap();
            (w.registros.len(), w.analisis_ms, w.mode(), w.cruce.clone())
        };
        let n_propuesta = *self.view_cache.conteos.get("Propuesta").unwrap_or(&0);
        let n_revisar = *self.view_cache.conteos.get("Revisar").unwrap_or(&0);
        let n_revisada = *self.view_cache.conteos.get("Revisada").unwrap_or(&0);
        let n_excluido = *self.view_cache.conteos.get("Excluido").unwrap_or(&0);
        let n_sin_obs = *self.view_cache.conteos.get("Sin observación").unwrap_or(&0);
        let estado = self.work.as_ref().unwrap().paquete.as_ref()
            .map(|p| p.fuente.estado("registros").to_owned());
        let copia_vinculada = self.work.as_ref().and_then(|w| w.copia.as_ref()).and_then(|c| c.file_name()).map(|n| n.to_string_lossy().to_string());
        let tiene_cambios = self.work.as_ref().is_some_and(|w| w.cambios.is_some());
        let n_grupos_avisos = usize::from(tiene_cambios)
            + usize::from(!self.ordenes.is_empty())
            + usize::from(!self.view_cache.avisos_paquete.is_empty());
        let mut abrir_revision = false;
        let mut actualizar_excel = false;
        let mut otro_excel = false;
        theme::cabecera(ui, p, Some((2, "Revisar")), &format!("Trabajo · {}", modo.label()), "");
        ui.horizontal_wrapped(|ui| {
            ui.label(RichText::new(format!("{total} filas · análisis en {ms} ms{}", cruce.map(|c| format!(" · cruce «{c}»")).unwrap_or_default())).color(p.muted).size(12.0));
            if let Some(ref est) = estado {
                theme::shield_badge(ui, p.accent, Icono::Paquete, &format!("Paquete CSMP · {est}"), dark);
                if ui.button("Revisión de bitácoras…").clicked() {
                    abrir_revision = true;
                }
            }
            // H03: siempre visible con trabajo abierto; muestra qué archivo se usará y permite elegir otro.
            let ayuda = match &copia_vinculada {
                Some(n) => format!("Trae a Trabajo la revisión hecha en «{n}»: observación, FECHA_OBS, TT, CC y RES"),
                None => "Elige la copia de Excel revisada y trae a Trabajo su observación, FECHA_OBS, TT, CC y RES".to_string(),
            };
            if ui.button("Actualizar desde Excel…").on_hover_text(ayuda).clicked() {
                actualizar_excel = true;
            }
            if let Some(n) = &copia_vinculada {
                ui.label(RichText::new(format!("Copia: {n}")).color(p.muted).size(12.0));
                if ui.small_button("Elegir otro archivo…").clicked() {
                    otro_excel = true;
                }
            }
            if n_grupos_avisos > 0 {
                let lbl = format!("{n_grupos_avisos} panel(es) de avisos");
                let btn = egui::Button::new(RichText::new(lbl).color(p.amber).strong().size(12.0))
                    .fill(if self.avisos_trabajo_abiertos { p.amber.gamma_multiply(0.18) } else { p.card })
                    .stroke(egui::Stroke::new(1.0_f32, p.amber.gamma_multiply(0.5)))
                    .corner_radius(12);
                if ui.add(btn).clicked() {
                    self.avisos_trabajo_abiertos = !self.avisos_trabajo_abiertos;
                }
            }
        });
        if abrir_revision {
            let w = self.work.as_ref().unwrap();
            self.revision_bitacoras = Some(crate::revision_ui::Dialogo::nuevo(w, self.corte()));
        }
        if actualizar_excel {
            self.actualizar_desde_excel(None, Default::default());
        }
        if otro_excel {
            self.actualizar_desde_otro_excel();
        }
        // D04: varias sesiones del mismo archivo con otros cortes: la persona elige cuál retomar.
        let otras = self.work.as_ref().map(|w| w.sesiones_otros_cortes.clone()).unwrap_or_default();
        if !otras.is_empty() {
            let mut elegido = None;
            theme::card_subtle(p).show(ui, |ui| {
                ui.label(RichText::new("Hay trabajo guardado de este archivo con otros cortes. Elige cuál retomar (se abrirá con ese corte):").color(p.amber));
                ui.horizontal_wrapped(|ui| {
                    for (corte, guardada) in &otras {
                        let cuando = chrono::DateTime::parse_from_rfc3339(guardada).map(|d| d.format("%d/%m/%Y %H:%M").to_string()).unwrap_or_default();
                        if ui.button(format!("Corte {} · guardado {cuando}", corte.format("%d/%m/%Y"))).clicked() {
                            elegido = Some(*corte);
                        }
                    }
                });
            });
            if let Some(corte) = elegido {
                let cfg = self.cfg.clone();
                if let Some(w) = self.work.as_mut() { w.retomar_corte(corte, &cfg); }
                self.activar_trabajo();
            }
        }
        if self.avisos_trabajo_abiertos && n_grupos_avisos > 0 {
            ui.add_space(4.0);
            theme::card_subtle(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                if let Some(c) = self.work.as_ref().and_then(|w| w.cambios.as_ref()) {
                    let m = c.resumen();
                    let egresados: Vec<String> = c.egresados.iter().map(|e| format!("{} · {} · {}", e.rit, e.nombre, e.programa)).collect();
                    egui::CollapsingHeader::new(format!(
                        "Frente a la captura anterior · {} nuevas · {} con fuente cambiada · {} con reglas cambiadas · {} egresadas",
                        m["Nuevas"], m["Fuente"], m["Reglas"], m["Egresados"]
                    ))
                    .id_salt("cambios de captura")
                    .show(ui, |ui| {
                        for e in &egresados {
                            ui.label(RichText::new(e).color(p.muted).size(12.5));
                        }
                    });
                }
                if !self.ordenes.is_empty() {
                    egui::CollapsingHeader::new(format!("Órdenes de búsqueda con avisos · {}", self.ordenes.len())).id_salt("ordenes de busqueda").show(ui, |ui| {
                        for o in &self.ordenes {
                            ui.label(RichText::new(format!("{} · {}", o.rit, o.nombre)).strong());
                            for a in &o.avisos {
                                ui.label(RichText::new(a).color(p.muted).size(12.5));
                            }
                        }
                    });
                }
                if !self.view_cache.avisos_paquete.is_empty() {
                    let total_inc: usize = self.view_cache.avisos_paquete.iter().map(|a| a.incidencias).sum();
                    egui::CollapsingHeader::new(format!("Avisos del paquete · {} tipos · {total_inc} incidencias", self.view_cache.avisos_paquete.len()))
                        .id_salt("avisos del paquete")
                        .show(ui, |ui| {
                            for a in &self.view_cache.avisos_paquete {
                                let donde = if a.consultas == 1 { "1 consulta".to_string() } else { format!("{} consultas", a.consultas) };
                                ui.label(RichText::new(format!("{} · {} · {} en {donde}", a.codigo, a.severidad, a.incidencias)).strong());
                                ui.label(RichText::new(&a.mensaje).color(p.muted).size(12.5));
                            }
                        });
                }
            });
        }
        if let (Some(dialogo), Some(w)) = (&mut self.revision_bitacoras, &self.work) {
            let (abierto, accion, productos) = dialogo.mostrar(ui.ctx(), p, w);
            let accion_aplicada = match accion {
                Some(crate::revision_ui::Accion::AbrirFila(i)) => {
                    self.sel = Some(i);
                    self.desplazar_sel = true;
                    true
                }
                Some(crate::revision_ui::Accion::SeleccionarEnTrabajo(filas)) => {
                    self.seleccionar_desde_bitacoras(&filas)
                }
                None => false,
            };
            if !abierto || accion_aplicada {
                self.revision_bitacoras = None;
            }
            if let Some([excel, json]) = productos {
                self.registrar(excel, "Revisión de bitácoras · Excel");
                self.registrar(json, "Revisión de bitácoras · JSON");
            }
        }
        ui.add_space(4.0);
        let revisables = total.saturating_sub(n_excluido);
        let mut nuevo_filtro: Option<Option<Estado>> = None;
        let filtro_actual = self.filtro_estado;
        let estados = [
            (Estado::Revisada, n_revisada, p.green),
            (Estado::Propuesta, n_propuesta, p.accent),
            (Estado::Atencion, n_revisar, p.amber),
            (Estado::SinObservacion, n_sin_obs, p.muted),
            (Estado::Excluido, n_excluido, p.gray),
        ];
        let tramos: Vec<(&str, usize, egui::Color32, bool)> = estados.iter().map(|(e, n, c)| (e.rotulo(), *n, *c, filtro_actual == Some(*e))).collect();
        if let Some(i) = theme::barra_estados(ui, p, &tramos) {
            let e = estados[i].0;
            nuevo_filtro = Some(if filtro_actual == Some(e) { None } else { Some(e) });
        }
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            if theme::leyenda_estado(ui, p, "Todos", total, p.text, filtro_actual.is_none()).clicked() {
                nuevo_filtro = Some(None);
            }
            for (e, n, c) in estados {
                let activo = filtro_actual == Some(e);
                if theme::leyenda_estado(ui, p, e.rotulo(), n, c, activo).clicked() {
                    nuevo_filtro = Some(if activo { None } else { Some(e) });
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(format!("Visadas {n_revisada} de {revisables}")).font(theme::fuerte(ui, 12.5)).color(if n_revisada == revisables && revisables > 0 { p.green } else { p.muted }));
            });
        });
        ui.add_space(4.0);
        let siguiente: Option<(&str, String, &str, Option<Estado>)> = if n_revisar > 0 {
            Some(("decide las filas que piden tu criterio", format!("{n_revisar} filas sin observación automática segura: Flow explica por qué en cada una."), "Ver la primera", Some(Estado::Atencion)))
        } else if n_propuesta > 0 {
            Some(("visa las propuestas", format!("{n_propuesta} observaciones propuestas por las reglas esperan tu lectura."), "Ver la primera", Some(Estado::Propuesta)))
        } else if revisables > 0 {
            Some(("pasa a Comunicar", "Toda la revisión está visada: revisa los borradores de correo.".to_string(), "Ir a Correos", None))
        } else {
            None
        };
        if let Some((que, detalle, accion, filtro)) = siguiente {
            if theme::siguiente_paso(ui, p, Icono::Siguiente, que, &detalle, accion) {
                match filtro {
                    Some(e) => {
                        nuevo_filtro = Some(Some(e));
                        let primera = self.work.as_ref().and_then(|w| w.registros.iter().position(|r| r.estado() == e));
                        if let Some(i) = primera {
                            self.sel = Some(i);
                            self.desplazar_sel = true;
                        }
                    }
                    None => {
                        if self.guardar_pendiente() {
                            self.vista = Vista::Correos;
                        }
                    }
                }
            }
        }
        if let Some(f) = nuevo_filtro {
            self.filtro_estado = f;
        }
        ui.add_space(6.0);
        if self.trib_cache.0 != self.revision {
            let w = self.work.as_ref().unwrap();
            let mut t: Vec<String> = w.registros.iter().map(|r| w.tribunal_clave(r)).collect();
            t.sort();
            t.dedup();
            self.trib_cache = (self.revision, t);
        }
        let tribunales = self.trib_cache.1.clone();
        let mut marcar_visibles = false;
        let mut marcar_seleccion: Option<bool> = None;
        ui.horizontal_wrapped(|ui| {
            let foco = ui.input_mut(|i| i.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::F)));
            let r = ui.add(egui::TextEdit::singleline(&mut self.filtro).id_source("filtro_trabajo").hint_text("Buscar RIT, nombre, RUT, programa u observación (Ctrl+F)").desired_width((ui.available_width() * 0.34).clamp(170.0, 340.0)));
            if foco { r.request_focus(); }
            egui::ComboBox::from_id_salt("ftrib")
                .selected_text(if self.filtro_trib.is_empty() { "Todos los tribunales".to_string() } else { self.filtro_trib.clone() })
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut self.filtro_trib, String::new(), "Todos los tribunales");
                    for t in &tribunales {
                        ui.selectable_value(&mut self.filtro_trib, t.clone(), t);
                    }
                });
            ui.checkbox(&mut self.solo_marcadas, "Solo filas marcadas");
            ui.separator();
            if theme::boton(ui, p, Icono::Visto, "Marcar visibles", theme::Estilo::Secundario).on_hover_text("Marca todas las filas que muestra el filtro actual").clicked() {
                marcar_seleccion = Some(true);
            }
            if theme::boton(ui, p, Icono::Quitar, "Desmarcar todas", theme::Estilo::Secundario).clicked() {
                marcar_seleccion = Some(false);
            }
            if theme::boton(ui, p, Icono::Sello, "Marcar visibles como revisadas", theme::Estilo::Secundario).clicked() {
                marcar_visibles = true;
            }
            if theme::boton(ui, p, Icono::Recargar, "Volver a analizar…", theme::Estilo::Secundario).on_hover_text("Descarta ediciones y marcas y aplica las reglas desde cero").clicked() {
                self.confirmar_reinicio = true;
            }
        });
        if let Some(marcar) = marcar_seleccion {
            let visibles = if marcar { self.filtrados() } else { Vec::new() };
            if let Some(w) = &mut self.work {
                if marcar {
                    for i in visibles {
                        w.registros[i].seleccionada = true;
                    }
                } else {
                    for r in &mut w.registros {
                        r.seleccionada = false;
                    }
                }
            }
            self.ultima_marca = None;
            self.marcar_sucio();
        }
        if marcar_visibles {
            let ids = self.filtrados();
            if let Some(w) = &mut self.work {
                match w.aplicar_masivo(&ids, &crate::trabajo::AccionMasiva::Revisada(true)) {
                    Ok(n) => self.aviso(format!("{n} filas marcadas como revisadas. Puedes deshacerlo."), false),
                    Err(e) => self.aviso(e, true),
                }
            }
            self.marcar_sucio();
        }
        self.barra_masiva(ui, p);
        ui.add_space(4.0);
        let ids = self.filtrados();
        // Navegación con teclado
        if !ui.ctx().wants_keyboard_input() && !ids.is_empty() {
            let pos = self.sel.and_then(|s| ids.iter().position(|i| *i == s));
            if ui.input(|i| i.key_pressed(Key::ArrowDown)) {
                self.sel = Some(ids[pos.map_or(0, |p| (p + 1).min(ids.len() - 1))]);
                self.desplazar_sel = true;
            }
            if ui.input(|i| i.key_pressed(Key::ArrowUp)) {
                self.sel = Some(ids[pos.map_or(0, |p| p.saturating_sub(1))]);
                self.desplazar_sel = true;
            }
            if ui.input(|i| i.key_pressed(Key::Space)) {
                if let (Some(s), Some(w)) = (self.sel, &mut self.work) {
                    w.registros[s].revisada = !w.registros[s].revisada;
                }
                self.marcar_sucio();
            }
        }
        let ancho_det = (ui.available_width() * 0.35).clamp(395.0, 520.0);
        egui::SidePanel::right("panel_detalle")
            .resizable(true)
            .default_width(ancho_det)
            .min_width(340.0)
            .max_width(640.0)
            .show_separator_line(false)
            .frame(egui::Frame::new().inner_margin(egui::Margin { left: 12, right: 0, top: 0, bottom: 0 }))
            .show_inside(ui, |ui| {
                self.detalle(ui, p, dark);
            });
        egui::CentralPanel::default().frame(egui::Frame::new()).show_inside(ui, |ui| {
            let alto = ui.available_height();
            theme::card(p).inner_margin(egui::Margin::same(6)).show(ui, |ui| {
                ui.set_min_height(alto - 14.0);
                self.tabla(ui, p, &ids, dark);
            });
        });
    }

    fn tabla(&mut self, ui: &mut egui::Ui, p: &Pal, ids: &[usize], dark: bool) {
        let modo = self.work.as_ref().map(|w| w.mode()).unwrap_or(Mode::Espera);
        let (metric_key, metric_label) = match modo {
            Mode::Espera => ("espera", "T espera"),
            Mode::Cumplimiento => ("egreso_proy", "Egreso proy."),
            Mode::Informes => ("vencimiento", "Vencimiento"),
        };
        let mut nueva_sel = None;
        let mut cambio = false;
        let mut toggle_all: Option<bool> = None;
        let mut click_sort: Option<SortCol> = None;
        let sort_actual = self.sort;
        let mayus = ui.input(|i| i.modifiers.shift);
        let mut ultima = self.ultima_marca;
        let mut rango: Option<(usize, usize, bool)> = None;
        let sel = self.sel;
        let w = self.work.as_mut().unwrap();
        let todos_marcados = !ids.is_empty() && ids.iter().all(|&i| w.registros[i].seleccionada);
        // Anchos proporcionales al espacio: la tabla nunca se sale de su tarjeta.
        let libre = (ui.available_width() - 26.0 - 104.0 - 74.0 - 80.0 - 70.0).max(300.0);
        let mut tabla = TableBuilder::new(ui);
        if std::mem::take(&mut self.desplazar_sel) {
            if let Some(pos) = sel.and_then(|s| ids.iter().position(|&i| i == s)) { tabla = tabla.scroll_to_row(pos, Some(egui::Align::Center)); }
        }
        tabla.striped(true)
            .resizable(true)
            .auto_shrink(false)
            .sense(egui::Sense::click())
            .cell_layout(egui::Layout::left_to_right(egui::Align::Center))
            .column(Column::exact(26.0))
            .column(Column::exact(104.0))
            .column(Column::initial((libre * 0.17).max(70.0)).at_least(60.0).clip(true))
            .column(Column::initial((libre * 0.25).max(90.0)).at_least(70.0).clip(true))
            .column(Column::initial((libre * 0.20).max(80.0)).at_least(60.0).clip(true))
            .column(Column::initial(74.0).at_least(50.0).clip(true))
            .column(Column::initial(80.0).at_least(50.0).clip(true))
            .column(Column::remainder().at_least(120.0).clip(true))
            .header(26.0, |mut h| {
                h.col(|ui| {
                    let mut m = todos_marcados;
                    if ui.add_enabled(!ids.is_empty(), egui::Checkbox::new(&mut m, "")).on_hover_text("Marcar o desmarcar todas las filas visibles").changed() {
                        toggle_all = Some(m);
                    }
                });
                for (t, sc) in [
                    ("Estado", Some(SortCol::Estado)),
                    ("RIT", Some(SortCol::Rit)),
                    ("Nombre", Some(SortCol::Nombre)),
                    ("Programa", Some(SortCol::Programa)),
                    ("Tribunal", Some(SortCol::Tribunal)),
                    (metric_label, None),
                    ("Observación propuesta", None),
                ] {
                    h.col(|ui| {
                        if let Some(col) = sc {
                            let flecha = match sort_actual {
                                Some((c, true)) if c == col => " ▲",
                                Some((c, false)) if c == col => " ▼",
                                _ => "",
                            };
                            let txt = RichText::new(format!("{t}{flecha}"))
                                .size(12.5)
                                .strong()
                                .color(if flecha.is_empty() { p.muted } else { p.accent });
                            if ui.add(egui::Label::new(txt).sense(egui::Sense::click())).on_hover_text("Clic para ordenar").clicked() {
                                click_sort = Some(col);
                            }
                        } else {
                            ui.label(RichText::new(t).size(12.5).strong().color(p.muted));
                        }
                    });
                }
            })
            .body(|body| {
                body.rows(30.0, ids.len(), |mut row| {
                    let i = ids[row.index()];
                    let pos = row.index();
                    row.set_selected(sel == Some(i));
                    let estado = w.registros[i].estado();
                    let tribunal = w.tribunal_clave(&w.registros[i]);
                    let rit = w.value(&w.registros[i], "rit");
                    let nombre = limpiar_nombre(&w.value(&w.registros[i], "nombre"));
                    let prog = w.value(&w.registros[i], "programa");
                    let metric = w.value(&w.registros[i], metric_key);
                    let obs_full = w.registros[i].observacion().to_string();
                    let obs: String = obs_full.chars().take(220).collect();
                    let editada = w.registros[i].editada.is_some();
                    let n_acc = w.registros[i].acciones.len();
                    row.col(|ui| {
                        let mut m = w.registros[i].seleccionada;
                        if ui.checkbox(&mut m, "").on_hover_text("Mayús+clic marca o desmarca el tramo desde la última casilla").changed() {
                            w.registros[i].seleccionada = m;
                            if let Some(previa) = ultima.filter(|_| mayus) {
                                rango = Some((previa.min(pos), previa.max(pos), m));
                            }
                            ultima = Some(pos);
                            cambio = true;
                        }
                    });
                    row.col(|ui| theme::chip(ui, estado.rotulo(), App::color_estado(p, estado), dark));
                    row.col(|ui| {
                        ui.label(RichText::new(rit).monospace().size(12.5));
                    });
                    row.col(|ui| {
                        ui.label(RichText::new(nombre).font(theme::denso(ui, 13.5)));
                    });
                    row.col(|ui| {
                        ui.label(RichText::new(prog).font(theme::denso(ui, 13.0)).color(p.muted));
                    });
                    row.col(|ui| {
                        ui.label(RichText::new(tribunal).font(theme::denso(ui, 12.5)));
                    });
                    row.col(|ui| {
                        ui.label(metric);
                    });
                    row.col(|ui| {
                        if editada {
                            crate::iconos::icono(ui, Icono::Editar, 14.0, p.amber).on_hover_text("Editada por ti");
                        }
                        if n_acc > 0 {
                            theme::etiqueta(ui, Icono::Comunicar, &n_acc.to_string(), p.accent, 12.0).on_hover_text("Genera correos o proyectos");
                        }
                        let lbl = ui.label(RichText::new(obs).font(theme::denso(ui, 12.5)));
                        if !obs_full.is_empty() {
                            lbl.on_hover_text(obs_full);
                        }
                    });
                    if row.response().clicked() {
                        nueva_sel = Some(i);
                    }
                });
            });
        if let Some(s) = nueva_sel {
            self.sel = Some(s);
        }
        self.ultima_marca = ultima;
        if let (Some(marcar), Some(w)) = (toggle_all, self.work.as_mut()) {
            for &i in ids {
                w.registros[i].seleccionada = marcar;
            }
            cambio = true;
        }
        if let Some(col) = click_sort {
            self.sort = match self.sort {
                Some((c, true)) if c == col => Some((col, false)),
                Some((c, false)) if c == col => None,
                _ => Some((col, true)),
            };
        }
        if let (Some((desde, hasta, marcar)), Some(w)) = (rango, self.work.as_mut()) {
            for &i in &ids[desde..=hasta.min(ids.len().saturating_sub(1))] {
                w.registros[i].seleccionada = marcar;
            }
        }
        if cambio {
            self.marcar_sucio();
        }
    }

    fn detalle(&mut self, ui: &mut egui::Ui, p: &Pal, dark: bool) {
        let Some(i) = self.sel else {
            theme::card(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Elige una fila para ver y editar su observación.").color(p.muted));
            });
            return;
        };
        let mostrar_cronologia = self.screenshot.is_some();
        ui.horizontal_wrapped(|ui| {
            for (j, titulo) in ["Observación", "Contexto SITFA", "Datos RUS", "Bitácora"].into_iter().enumerate() {
                theme::segmented_tab(ui, &mut self.inspector_tab, j, titulo, p);
            }
        });
        ui.add_space(4.0);
        let tab = self.inspector_tab;
        let mut cambio = false;
        let mut consignacion: Option<(String, bool)> = None;
        let mut peticion: Option<Result<Option<chrono::NaiveDate>, String>> = None;
        let es_informes = self.work.as_ref().is_some_and(|w| w.mode() == crate::motor::Mode::Informes);
        let mut aplicar_origen: Option<std::collections::BTreeMap<String, String>> = None;
        let rev = self.revision;
        let mut origen_buf = self.origen_buf.take();
        egui::ScrollArea::vertical().id_salt("detalle").show(ui, |ui| {
            let w = self.work.as_mut().unwrap();
            if i >= w.registros.len() {
                return;
            }
            let rit = w.value(&w.registros[i], "rit");
            let nombre = limpiar_nombre(&w.value(&w.registros[i], "nombre"));
            let prog = w.value(&w.registros[i], "programa");
            let trib = w.value(&w.registros[i], "tribunal");
            let rut = w.value(&w.registros[i], "rut");
            let headers = w.headers.clone();
            let consignados = w.consignados(&w.registros[i]);
            // D07: en modo automático se muestran los tipos que genera la fila («Auto · PC_IE + NOMENCL»).
            let rotulo_auto = {
                let (modo, tipos) = crate::productos::res_efectiva(w, &w.registros[i]);
                if modo == "auto" && !tipos.is_empty() { format!("Auto · {}", tipos.join(" + ")) } else { "Automático".to_string() }
            };
            if tab == 0 { theme::card(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    let e = w.registros[i].estado();
                    theme::chip(ui, e.rotulo(), App::color_estado(p, e), dark);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(RichText::new(format!("Fila {}", w.registros[i].fila_excel)).color(p.muted).size(11.5));
                    });
                });
                ui.add_space(2.0);
                ui.label(RichText::new(if nombre.is_empty() { "(sin nombre)".to_string() } else { nombre }).size(17.5).strong().color(p.text));
                ui.label(RichText::new(format!("{rit}  ·  {rut}")).monospace().size(12.5).color(p.accent));
                if let Some(c) = w.cambios.as_ref().zip(w.id_registro(&w.registros[i])).and_then(|(c, id)| c.filas.get(&id)) {
                    if c.tipo != crate::conciliar::Tipo::SinCambio {
                        let campos = if c.campos.is_empty() { String::new() } else { format!(" · {}", c.campos.join(", ")) };
                        ui.label(RichText::new(format!("Frente a la captura anterior: {}{campos}", c.tipo.etiqueta())).color(p.amber).size(12.0));
                    }
                }
                ui.label(RichText::new(format!("{prog}  ·  {trib}")).color(p.muted).size(12.5));
                ui.add_space(8.0);
                theme::seccion(ui, p, "Observación");
                let r = &mut w.registros[i];
                let mut texto = r.observacion().to_string();
                let resp = ui.add(egui::TextEdit::multiline(&mut texto).id_source(("obs", &w.hash, i)).desired_rows(7).desired_width(f32::INFINITY).font(egui::TextStyle::Body));
                if resp.changed() {
                    r.editada = if texto == r.propuesta { None } else { Some(texto) };
                    cambio = true;
                }
                ui.add_space(4.0);
                let atajo = ui.input_mut(|inp| inp.consume_shortcut(&KeyboardShortcut::new(Modifiers::COMMAND, Key::Enter)));
                ui.horizontal_wrapped(|ui| {
                    let label = if r.revisada { "Revisada" } else { "Marcar revisada" };
                    let b = if r.revisada {
                        theme::boton(ui, p, Icono::Sello, label, theme::Estilo::Exito)
                    } else {
                        theme::boton(ui, p, Icono::Visto, label, theme::Estilo::Primario)
                    };
                    if b.on_hover_text("Ctrl+Enter (o Espacio en la tabla)").clicked() || atajo {
                        r.revisada = !r.revisada;
                        cambio = true;
                    }
                    if r.editada.is_some() && theme::boton(ui, p, Icono::Deshacer, "Restaurar propuesta", theme::Estilo::Secundario).clicked() {
                        r.editada = None;
                        cambio = true;
                    }
                    if theme::boton(ui, p, Icono::Copiar, "Copiar", theme::Estilo::Secundario).on_hover_text("Copia la observación para pegarla en la bitácora de RUS").clicked() {
                        ui.ctx().copy_text(r.observacion().to_string());
                    }
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("RES").color(p.muted).size(12.5));
                    egui::ComboBox::from_id_salt("res")
                        .selected_text(if r.res.is_empty() { rotulo_auto.clone() } else { r.res.clone() })
                        .show_ui(ui, |ui| {
                            // D07: la elección escribe la decisión estructurada y la celda juntas.
                            if ui.selectable_label(r.res.is_empty(), rotulo_auto.as_str()).clicked() {
                                r.res.clear();
                                r.resolucion = "auto".into();
                                r.res_sis_automatica = false;
                                cambio = true;
                            }
                            for (k, l) in TIPOS {
                                if ui.selectable_label(r.res == k, l).clicked() {
                                    r.res = k.into();
                                    r.resolucion = k.into();
                                    r.res_sis_automatica = false;
                                    cambio = true;
                                }
                            }
                        });
                    let mut m = r.seleccionada;
                    if ui.checkbox(&mut m, "Marcada").changed() {
                        r.seleccionada = m;
                        cambio = true;
                    }
                });
                if !r.acciones.is_empty() {
                    ui.add_space(6.0);
                    theme::seccion(ui, p, "Genera");
                    ui.horizontal_wrapped(|ui| {
                        for a in &r.acciones {
                            let (ico, t) = match *a {
                                "programa_espera" => (Icono::Comunicar, "Lista de espera"),
                                "programa_vencido" => (Icono::Comunicar, "Informe pendiente"),
                                "programa_por_vencer" => (Icono::Comunicar, "Informe por vencer"),
                                "medidas" => (Icono::Comunicar, "Nómina de medidas"),
                                "PC_IE" => (Icono::Resolver, "PC_IE"),
                                "PC_INFO" => (Icono::Resolver, "PC_INFO"),
                                _ => (Icono::Resolver, "NOMENCL"),
                            };
                            theme::chip_icono(ui, ico, t, p.accent, dark);
                        }
                    });
                }
                if !r.excluido {
                    ui.add_space(6.0);
                    let n_pers = r.gestiones_correo.len();
                    let titulo_g = if n_pers == 0 {
                        "Gestión de correo de esta fila (Automático)".to_string()
                    } else {
                        format!("Gestión de correo de esta fila ({n_pers} personalizada/s)")
                    };
                    egui::CollapsingHeader::new(RichText::new(titulo_g).size(12.5).color(p.muted))
                        .id_salt(("gestion_correo_fila", i))
                        .default_open(n_pers > 0)
                        .show(ui, |ui| {
                            for (tipo, etiqueta) in [
                                ("programa_espera", "Lista de espera"),
                                ("programa_vencido", "Informe pendiente"),
                                ("programa_por_vencer", "Informe por vencer"),
                                ("medidas", "Nómina de medidas"),
                            ] {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(etiqueta).color(p.muted).size(12.5));
                                    let actual = match r.gestiones_correo.get(tipo).map(String::as_str) {
                                        Some("include") => "Incluir siempre",
                                        Some("omit") => "Omitir",
                                        _ => "Automático",
                                    };
                                    egui::ComboBox::from_id_salt(("gestion correo", tipo)).selected_text(actual).show_ui(ui, |ui| {
                                        if ui.selectable_label(actual == "Automático", "Automático").clicked() {
                                            r.gestiones_correo.remove(tipo);
                                            cambio = true;
                                        }
                                        if ui.selectable_label(actual == "Incluir siempre", "Incluir siempre").clicked() {
                                            r.gestiones_correo.insert(tipo.into(), "include".into());
                                            cambio = true;
                                        }
                                        if ui.selectable_label(actual == "Omitir", "Omitir").clicked() {
                                            r.gestiones_correo.insert(tipo.into(), "omit".into());
                                            cambio = true;
                                        }
                                    });
                                });
                            }
                        });
                }
                if !r.avisos.is_empty() || !r.marcas.is_empty() {
                    ui.add_space(4.0);
                    theme::seccion(ui, p, "Avisos");
                    for a in &r.avisos {
                        theme::etiqueta(ui, Icono::Alerta, a, p.amber, 12.5);
                    }
                    for m in &r.marcas {
                        ui.label(RichText::new(format!("● Nivel {}: {}", m.nivel, m.texto)).color(if m.nivel >= 3 { p.red } else { p.amber }).size(12.5));
                    }
                }
                if !consignados.is_empty() || !r.otros_programas.is_empty() {
                    ui.add_space(4.0);
                    theme::seccion(ui, p, "Otro programa vigente");
                    for prog in &r.otros_programas {
                        if ui.button(format!("Marcar «{prog}» como consignada"))
                            .on_hover_text("Ya consta en la bitácora de RUS: la propuesta deja de repetir esta constancia")
                            .clicked()
                        {
                            consignacion = Some((prog.clone(), true));
                        }
                    }
                    for prog in &consignados {
                        if ui.button(format!("Deshacer consignación de «{prog}»")).clicked() {
                            consignacion = Some((prog.clone(), false));
                        }
                    }
                }
                if !r.eventos.is_empty() {
                    ui.add_space(4.0);
                    theme::seccion(ui, p, "Reglas aplicadas");
                    ui.label(RichText::new(r.eventos.join(" · ")).size(11.5).color(p.muted).monospace());
                }
                // Decisión 62: fundamentos a pedido; no modifican la observación ni el texto editado.
                if !r.eventos.is_empty() || !r.explicaciones.is_empty() {
                    egui::CollapsingHeader::new("Fundamentos de la propuesta").id_salt(("fundamentos", i)).default_open(false).show(ui, |ui| {
                        for e in &r.eventos {
                            ui.label(RichText::new(format!("• {}", crate::motor::fundamento(e))).size(12.0));
                        }
                        for e in &r.explicaciones {
                            ui.label(RichText::new(format!("○ {e}")).size(12.0).color(p.muted));
                        }
                        if r.editada.is_some() {
                            ui.label(RichText::new("La observación tiene texto editado: los fundamentos describen la propuesta del motor, no la edición.").size(11.5).italics());
                        }
                    });
                }
                if es_informes {
                    ui.add_space(4.0);
                    theme::seccion(ui, p, "Petición de cuenta (opcional)");
                    let id = ui.make_persistent_id(("peticion_cuenta", i));
                    let mut buf: String = ui.data_mut(|d| d.get_temp(id)).unwrap_or_else(|| {
                        r.peticion_cuenta.map(|f| f.format("%d/%m/%Y").to_string()).unwrap_or_default()
                    });
                    ui.horizontal(|ui| {
                        ui.label("Fecha en que el Tribunal pidió cuenta de este informe");
                        ui.add(egui::TextEdit::singleline(&mut buf).hint_text("dd/mm/aaaa").desired_width(110.0));
                        if ui.button("Aplicar").on_hover_text("Waffle cuenta el plazo desde esta fecha; sin fecha se mantiene la regla actual.").clicked() {
                            let t = buf.trim();
                            peticion = Some(if t.is_empty() { Ok(None) } else {
                                chrono::NaiveDate::parse_from_str(t, "%d/%m/%Y").map(Some).map_err(|_| "Fecha de petición inválida: usa dd/mm/aaaa.".to_string())
                            });
                        }
                    });
                    ui.data_mut(|d| d.insert_temp(id, buf));
                }
            }); }
            let contexto = w.paquete.as_ref().and_then(|pq| {
                let id = headers.iter().position(|h| h == "ID_REGISTRO_CAPTURA").and_then(|c| w.registros[i].values.get(c))?.display();
                pq.contextos.get(&id).map(|contexto| (id, contexto.clone()))
            });
            if let Some((id, ctx)) = contexto.filter(|_| tab == 1 || tab == 3) {
                ui.add_space(8.0);
                theme::card(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    theme::seccion(ui, p, "Fuentes del paquete");
                    if tab == 1 {
                    if let Some(e) = &ctx.escritos {
                        let estado = match e.cobertura.as_str() {
                            _ if e.discordante => "lecturas simultáneas discordantes".to_string(),
                            "VACIA_COMPROBADA" => "sin escritos".to_string(),
                            "FALLIDA" | "IDENTIDAD_INCIERTA" | "NO_CONSULTADA" => "no verificada".to_string(),
                            _ if e.pendientes.is_empty() => format!("sin pendientes ({} escritos)", e.filas),
                            _ => format!("{} pendiente(s) de {} escritos", e.pendientes.len(), e.filas),
                        };
                        let parcial = if e.cobertura == "PARCIAL" { " · lectura parcial" } else { "" };
                        let color = if e.pendientes.is_empty() && !e.discordante { p.muted } else { p.amber };
                        ui.label(RichText::new(format!("Escritos de la causa: {estado}{parcial} · leído {}", e.leido)).color(color));
                        for pend in &e.pendientes {
                            ui.label(RichText::new(format!("   • {pend}")).size(12.0));
                        }
                    }
                    if let Some(h) = &ctx.historico {
                        let identidad = if h.verificada { "" } else { " · identidad no verificada" };
                        let texto = if h.discordante {
                            format!("Ingreso histórico (Mejor Niñez) · lecturas simultáneas discordantes · {}", h.leido)
                        } else if !matches!(h.cobertura.as_str(), "COMPLETA" | "PARCIAL" | "VACIA_COMPROBADA" | "IDENTIDAD_INCIERTA") {
                            format!("Ingreso histórico (Mejor Niñez) · lectura no verificada · {}", h.leido)
                        } else if h.vigentes.is_empty() && h.cobertura != "PARCIAL" && h.verificada {
                            format!("Ingreso histórico (Mejor Niñez): sin programas vigentes ({} filas){identidad} · leído {}", h.filas, h.leido)
                        } else if h.vigentes.is_empty() {
                            format!("Ingreso histórico (Mejor Niñez) · sin programas vigentes en la lectura disponible{identidad} · leído {}", h.leido)
                        } else {
                            format!("Ingreso histórico (Mejor Niñez): vigentes {}{identidad} · leído {}", h.vigentes.join("; "), h.leido)
                        };
                        ui.label(RichText::new(texto).color(if h.verificada { p.text } else { p.amber }));
                    }
                    for (nombre, lectura) in [
                        ("Historia de la causa", ctx.historia.as_ref()),
                        ("Bitácora del ingreso", ctx.bitacora.as_ref()),
                        ("Calendario del ingreso", ctx.calendario.as_ref().map(|c| &c.lectura)),
                    ] {
                        if let Some(lectura) = lectura {
                            let (estado, color) = match lectura.cobertura.as_str() {
                                "COMPLETA" => (format!("{} registros", lectura.filas), p.text),
                                "VACIA_COMPROBADA" => ("sin registros".into(), p.muted),
                                "PARCIAL" => (format!("{} registros en lectura parcial", lectura.filas), p.amber),
                                _ => ("lectura no verificada".into(), p.amber),
                            };
                            ui.label(RichText::new(format!("{nombre} · {estado} · {}", lectura.leido)).color(color));
                        }
                    }
                    if let Some(primera) = ctx.calendario.as_ref().and_then(|c| c.pendientes.first()) {
                        ui.label(RichText::new(format!("Primera proyección pendiente · {}", primera.format("%d/%m/%Y"))).size(12.0));
                    }
                    }
                    if tab == 3 {
                    if let Some(cronologia) = &ctx.cronologia {
                        egui::CollapsingHeader::new("Cronología de bitácora")
                            .id_salt(&id)
                            .default_open(mostrar_cronologia)
                            .show(ui, |ui| {
                                ui.label(RichText::new(format!(
                                    "{} · {} a {}",
                                    cronologia.estado.etiqueta(),
                                    cronologia.desde.format("%d/%m/%Y"),
                                    cronologia.hasta.format("%d/%m/%Y"),
                                )).color(p.muted));
                                for (nombre, entradas) in [
                                    ("Última del centro", &cronologia.ultimas),
                                    ("Posteriores", &cronologia.posteriores),
                                    ("Orden incierto", &cronologia.orden_incierto),
                                    ("Origen del centro sin acreditar", &cronologia.sin_autoria),
                                ] {
                                    if entradas.is_empty() {
                                        continue;
                                    }
                                    egui::CollapsingHeader::new(format!("{nombre} ({})", entradas.len()))
                                        .id_salt(nombre)
                                        .default_open(nombre == "Última del centro")
                                        .show(ui, |ui| {
                                            for evento in entradas {
                                                let origen = if evento.al_tribunal { "Gestión del Centro con cargo al tribunal · " } else { "" };
                                                ui.label(format!("{} · {origen}{}", evento.fecha.format("%d/%m/%Y"), evento.texto));
                                            }
                                        });
                                }
                                if let Some(fecha) = cronologia.sin_respuesta.last() {
                                    ui.label(RichText::new(format!(
                                        "{} observaciones al tribunal sin respuesta registrada · última {}",
                                        cronologia.sin_respuesta.len(), fecha.format("%d/%m/%Y")
                                    )).color(p.amber));
                                }
                            });
                    } else { ui.label("No hay cronología de bitácora disponible."); }
                    }
                });
            } else if tab == 1 || tab == 3 { ui.label("Sin contexto de paquete disponible para esta fila."); }
            if tab == 2 {
            ui.add_space(8.0);
            theme::card(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                let n_anul = w.registros[i].anulaciones.len();
                let titulo_anul = if n_anul == 0 {
                    "Corregir datos de origen".to_string()
                } else {
                    format!("Corregir datos de origen ({n_anul} activas)")
                };
                if origen_buf.as_ref().is_none_or(|(f, r, _)| *f != i || *r != rev) {
                    origen_buf = Some((i, rev, w.registros[i].anulaciones.clone()));
                }
                let buf = &mut origen_buf.as_mut().unwrap().2;
                let mut campos_origen: Vec<(&'static str, usize, String)> = w
                    .cols
                    .iter()
                    .map(|(&k, &idx)| {
                        let titulo = headers.get(idx).cloned().unwrap_or_else(|| k.to_string());
                        (k, idx, titulo)
                    })
                    .collect();
                campos_origen.sort_by_key(|(_, idx, _)| *idx);
                egui::CollapsingHeader::new(titulo_anul)
                    .id_salt(("corregir_origen", i))
                    .default_open(n_anul > 0)
                    .show(ui, |ui| {
                        ui.label(RichText::new("Sobrescribe localmente celdas de origen para recalcular esta fila y las afectadas de su causa.").size(12.0).color(p.muted));
                        egui::Grid::new(("origen_grid", i)).num_columns(3).spacing([8.0, 4.0]).show(ui, |ui| {
                            for (k, idx, titulo) in &campos_origen {
                                ui.label(RichText::new(titulo).size(12.0).color(p.muted));
                                let entrada = buf.entry((*k).to_string()).or_default();
                                ui.add(egui::TextEdit::singleline(entrada).id_source(("origen", &w.hash, i, k)).desired_width(180.0));
                                let orig = w.registros[i].values.get(*idx).map(|c| c.display()).unwrap_or_default();
                                ui.label(RichText::new(if orig.trim().is_empty() { "vacío".into() } else { format!("Orig: {orig}") }).size(11.5).color(p.muted));
                                ui.end_row();
                            }
                        });
                        let limpias: std::collections::BTreeMap<String, String> = buf
                            .iter()
                            .filter(|(_, v)| !v.trim().is_empty())
                            .map(|(k, v)| (k.clone(), v.trim().to_string()))
                            .collect();
                        ui.horizontal(|ui| {
                            if ui.add_enabled(limpias != w.registros[i].anulaciones, egui::Button::new("Aplicar y recalcular")).clicked() {
                                aplicar_origen = Some(limpias);
                            }
                            if n_anul > 0 && ui.button("Quitar correcciones").clicked() {
                                aplicar_origen = Some(std::collections::BTreeMap::new());
                            }
                        });
                    });
            });
            ui.add_space(8.0);
            theme::card(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                theme::seccion(ui, p, "Datos de RUS");
                egui::Grid::new("datos").num_columns(2).striped(true).spacing([10.0, 4.0]).show(ui, |ui| {
                    for (h, v) in headers.iter().zip(&w.registros[i].values) {
                        let v = v.display();
                        if h.is_empty() && v.is_empty() {
                            continue;
                        }
                        ui.label(RichText::new(h).size(12.0).color(p.muted));
                        ui.label(RichText::new(v).size(12.5));
                        ui.end_row();
                    }
                });
            });
            }
        });
        self.origen_buf = origen_buf;
        if let Some(anulaciones) = aplicar_origen {
            let res = self.work.as_mut().map(|w| w.aplicar_anulaciones(i, anulaciones, &self.cfg));
            match res {
                Some(Ok(peers)) => {
                    self.origen_buf = None;
                    let total = 1 + peers.len();
                    let msg = if peers.is_empty() {
                        "Datos de origen aplicados y fila recalculada.".to_string()
                    } else {
                        format!("Datos de origen aplicados: {total} filas recalculadas (incluidas pares de la causa).")
                    };
                    self.aviso(msg, false);
                    cambio = true;
                }
                Some(Err(e)) => self.aviso(e, true),
                None => {}
            }
        }
        if let Some(p) = peticion {
            let res = p.and_then(|fecha| self.work.as_mut().map_or(Ok(()), |w| w.fijar_peticion_cuenta(i, fecha, &self.cfg)));
            match res {
                Ok(()) => {
                    self.aviso("Fecha de petición de cuenta aplicada y fila recalculada.".to_string(), false);
                    cambio = true;
                }
                Err(e) => self.aviso(e, true),
            }
        }
        if let Some((programa, marcar)) = consignacion {
            let mensaje = self.work.as_mut().and_then(|w| w.consignar(i, &programa, marcar, &self.cfg));
            if let Some(m) = mensaje {
                self.aviso(m, false);
                cambio = true;
            }
        }
        if cambio {
            self.marcar_sucio();
        }
    }

    fn dialogo_reinicio(&mut self, ctx: &egui::Context, p: &Pal) {
        let mut hecho = false;
        let mut cancelar = false;
        egui::Window::new("Volver a analizar")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label("Se descartarán tus ediciones, marcas de revisada y filas marcadas de este archivo, y se aplicarán las reglas desde cero.");
                ui.add_space(8.0);
                ui.horizontal(|ui| {
                    if theme::danger_button(ui, p, "Descartar y analizar").clicked() {
                        hecho = true;
                    }
                    if ui.button("Cancelar").clicked() {
                        cancelar = true;
                    }
                });
            });
        if hecho {
            if let Some(w) = &mut self.work {
                w.reiniciar(&self.cfg);
            }
            self.confirmar_reinicio = false;
            self.marcar_sucio();
            self.aviso("Análisis rehecho desde cero.", false);
        }
        if cancelar {
            self.confirmar_reinicio = false;
        }
    }

    // ── Correos ──────────────────────────────────────────────────────────────

    fn v_correos(&mut self, ui: &mut egui::Ui, p: &Pal) {
        self.actualizar_obsoletos();
        let obsoletos_b = self.obsoletos.1.clone();
        theme::cabecera(ui, p, Some((3, "Comunicar")), "Correos", "Borradores listos para revisar: en Borradores de Outlook o como .eml sin enviar. Nunca se envían.");
        ui.horizontal_wrapped(|ui| {
            theme::shield_badge(ui, p.green, Icono::Candado, "Solo borradores · CC fijo ucc_concepcion@pjud.cl", p.dark);
        });
        ui.add_space(4.0);
        if self.work.is_none() && self.borradores.is_empty() && theme::siguiente_paso(ui, p, Icono::Abrir, "abre el archivo del día", "Los borradores por lote salen de las filas de Trabajo. Un correo suelto o desde plantilla no necesita archivo.", "Abrir un archivo…") {
            self.abrir_dialogo();
        }
        self.correo_manual(ui, p);
        self.correo_desde_plantilla(ui, p);
        let mut accion: Option<&'static str> = None;
        let mut guardar_destino = false;
        let mut particular = false;
        theme::card(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                theme::seccion(ui, p, "Modalidades revisadas");
                for (j, (k, l)) in MODALIDADES.iter().enumerate() {
                    ui.checkbox(&mut self.modalidades[j], *k).on_hover_text(*l);
                }
                ui.separator();
                theme::seccion(ui, p, "Tribunales");
                let mut tribs_vista: Vec<String> = ["LAJA", "MULCHEN", "TOME"].iter().map(|s| s.to_string()).collect();
                if let Some(w) = &self.work {
                    for r in &w.registros {
                        let tk = w.tribunal_clave(r);
                        if !tk.is_empty() && crate::util::perfil_tribunal(&tk).is_some() && !tribs_vista.contains(&tk) {
                            tribs_vista.push(tk);
                        }
                    }
                }
                for t in &tribs_vista {
                    let mut on = self.tribunales_sel.is_empty() || self.tribunales_sel.contains(t);
                    if ui.checkbox(&mut on, t.as_str()).changed() {
                        if self.tribunales_sel.is_empty() {
                            self.tribunales_sel = tribs_vista.iter().cloned().collect();
                        }
                        if on {
                            self.tribunales_sel.insert(t.clone());
                        } else {
                            self.tribunales_sel.remove(t);
                        }
                    }
                }
                ui.separator();
                ui.checkbox(&mut self.solo_sel_correo, "Solo filas marcadas");
                ui.separator();
                theme::seccion(ui, p, "Guardar en");
                let antes = self.cfg.destino_outlook;
                ui.radio_value(&mut self.cfg.destino_outlook, false, "Archivos .eml");
                ui.radio_value(&mut self.cfg.destino_outlook, true, "Borradores de Outlook")
                    .on_hover_text("Outlook clásico de Windows. Solo guarda: nunca envía.");
                if antes != self.cfg.destino_outlook {
                    guardar_destino = true;
                }
            });
            // U07 (D16): saludo por lote; se recuerda la última elección.
            let saludo_antes = self.cfg.saludo;
            ui.horizontal(|ui| {
                ui.label(RichText::new("Saludo").color(p.muted));
                for s in crate::config::Saludo::TODOS {
                    ui.radio_value(&mut self.cfg.saludo, s, s.etiqueta());
                }
            });
            if self.cfg.saludo != saludo_antes {
                self.cambiar_saludo(saludo_antes);
                guardar_destino = true;
            }
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                let hay = self.work.is_some();
                if ui.add_enabled_ui(hay, |ui| theme::boton(ui, p, Icono::Comunicar, "Preparar borradores", theme::Estilo::Primario)).inner.clicked() {
                    accion = Some("preparar");
                }
                let particulares: Vec<(String, String)> = self
                    .cfg
                    .plantillas
                    .iter()
                    .filter(|(k, t)| !t.archivada && (*k == "especial" || k.starts_with("particular_")))
                    .map(|(k, t)| (k.clone(), t.nombre.clone()))
                    .collect();
                if !particulares.iter().any(|(k, _)| *k == self.plantilla_particular) {
                    self.plantilla_particular = "especial".into();
                }
                if ui.add_enabled(hay, egui::Button::new("Gestión particular")).on_hover_text("Correo libre al tribunal con las filas marcadas en Trabajo").clicked() {
                    particular = true;
                }
                if particulares.len() > 1 {
                    egui::ComboBox::from_id_salt("plantilla particular")
                        .selected_text(particulares.iter().find(|(k, _)| *k == self.plantilla_particular).map(|(_, n)| n.clone()).unwrap_or_default())
                        .show_ui(ui, |ui| {
                            for (k, n) in &particulares {
                                ui.selectable_value(&mut self.plantilla_particular, k.clone(), n);
                            }
                        });
                }
                if ui.add_enabled(!self.proyectos.is_empty(), egui::Button::new("Reporte de proyectos")).on_hover_text("Necesita proyectos preparados en Resoluciones").clicked() {
                    accion = Some("proyectos");
                }
                if !self.borradores.is_empty() {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if theme::boton(ui, p, Icono::Guardar, "Guardar borradores marcados", theme::Estilo::Primario).clicked() {
                            accion = Some("guardar");
                        }
                    });
                }
            });
            if !self.modalidades.iter().any(|x| *x) {
                ui.horizontal_wrapped(|ui| {
                    theme::etiqueta(ui, Icono::Alerta, "Marca al menos una modalidad para preparar borradores.", p.amber, 12.5);
                    if theme::boton(ui, p, Icono::Visto, "Marcar todas las modalidades", theme::Estilo::Secundario).clicked() {
                        self.modalidades.iter_mut().for_each(|m| *m = true);
                    }
                });
            }
        });
        if guardar_destino {
            self.guardar_cfg();
        }
        match accion {
            Some("preparar") => self.preparar_correos(),
            Some("guardar") => { self.iniciar_borradores(ui.ctx(), None); return; }
            Some(k) => self.preparar_tipo(k),
            None => {}
        }
        if particular {
            let kind = self.plantilla_particular.clone();
            self.preparar_tipo(&kind);
        }
        ui.add_space(8.0);
        if self.borradores.is_empty() {
            ui.label(
                RichText::new(if self.work.is_none() {
                    "Abre un Excel de RUS en Trabajo y vuelve aquí."
                } else {
                    "Pulsa «Preparar borradores»: se agrupan por programa y tribunal, con su nómina adjunta."
                })
                .color(p.muted),
            );
            return;
        }
        let mut guardar_uno = None;
        let mut guardar_nomina = None;
        let mut conciliar_incierto: Option<String> = None;
        let mut usar_sugerencia: Option<(usize, String, String)> = None;
        let mut correo_editado = false;
        let mut eliminar = None;
        ui.horizontal(|ui| {
            let hay_no_marcados = self.borradores.iter().any(|b| !b.incluir);
            if ui.add_enabled(hay_no_marcados, egui::Button::new("Eliminar no marcados")).clicked() {
                self.eliminar_borradores(|_, b| !b.incluir);
            }
            if ui.add_enabled_ui(!self.borradores_eliminados.is_empty(), |ui| theme::boton(ui, p, Icono::Deshacer, "Deshacer eliminación", theme::Estilo::Secundario)).inner.clicked() {
                self.deshacer_eliminacion_borradores();
            }
        });
        egui::SidePanel::left("correos_lista")
            .resizable(true)
            .default_width(320.0)
            .min_width(240.0)
            .max_width(480.0)
            .show_separator_line(false)
            .frame(egui::Frame::new().inner_margin(egui::Margin { left: 0, right: 10, top: 0, bottom: 0 }))
            .show_inside(ui, |ui| {
                egui::ScrollArea::vertical().id_salt("blist").show(ui, |ui| {
                    for (j, b) in self.borradores.iter_mut().enumerate() {
                        let activo = self.bsel == Some(j);
                        let mut fr = theme::card(p).inner_margin(egui::Margin::same(10));
                        if activo {
                            fr = fr.stroke(egui::Stroke::new(1.5_f32, p.accent));
                        }
                        // El clic de la tarjeta se registra debajo del contenido: el checkbox recibe su propio clic.
                        let r = ui.scope_builder(egui::UiBuilder::new().sense(egui::Sense::click()), |ui| fr.show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                correo_editado |= ui.checkbox(&mut b.incluir, "").changed();
                                // El «×» se ubica primero desde la derecha: un título largo se trunca en el espacio que
                                // queda y no ensancha la tarjeta por sobre el panel de detalle.
                                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                    if ui.small_button("×").on_hover_text("Eliminar borrador").clicked() {
                                        eliminar = Some(j);
                                    }
                                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                                        ui.add(egui::Label::new(RichText::new(&b.titulo).strong().size(13.0)).truncate()).on_hover_text(&b.titulo);
                                    });
                                });
                            });
                            let falta = b.para.trim().is_empty();
                            if falta {
                                theme::etiqueta(ui, Icono::Alerta, "Falta destinatario", p.amber, 12.0);
                            } else {
                                ui.add(egui::Label::new(RichText::new(b.para.clone()).size(12.0).color(p.muted)).truncate());
                            }
                            ui.horizontal(|ui| {
                                if let Some(n) = &b.nomina {
                                    theme::etiqueta(ui, Icono::Adjunto, &format!("{} filas", n.incluir.iter().filter(|x| **x).count()), p.muted, 12.0);
                                }
                                if b.guardado.is_some() {
                                    theme::etiqueta(ui, Icono::Visto, "guardado", p.green, 12.0);
                                }
                                if obsoletos_b.get(j).copied().unwrap_or(false) {
                                    theme::etiqueta(ui, Icono::Alerta, "desactualizado", p.amber, 12.0).on_hover_text(crate::preparados::OBSOLETO);
                                }
                            });
                        }));
                        if r.response.clicked() {
                            self.bsel = Some(j);
                        }
                        ui.add_space(4.0);
                    }
                });
            });
        egui::CentralPanel::default().frame(egui::Frame::new()).show_inside(ui, |ui| {
            let Some(j) = self.bsel.filter(|j| *j < self.borradores.len()) else { return };
            egui::ScrollArea::vertical().id_salt("bedit").show(ui, |ui| {
                    self.huellas_cache.resize(self.borradores.len(), None);
                    if self.huellas_cache[j].is_none() { self.huellas_cache[j] = Some(crate::preparados::huella_borrador(&self.borradores[j])); }
                    let huella = self.huellas_cache[j].clone().unwrap_or_default();
                    let incierto = self.work.as_ref().is_some_and(|w| w.preparados.incierto(&huella));
                    let b = &mut self.borradores[j];
                    theme::card(p).show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        egui::Grid::new("cab").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                            ui.label(RichText::new("Para").color(p.muted));
                            if ui.add(egui::TextEdit::singleline(&mut b.para).id_source(("para", j)).desired_width(f32::INFINITY).hint_text("correo@example.invalid; otro@example.invalid")).changed() { b.para_automatico = None; correo_editado = true; }
                            ui.end_row();
                            theme::etiqueta(ui, Icono::Candado, "CC", p.muted, 12.5).on_hover_text(format!("{CC_OBLIGATORIO} va siempre en copia: Flow lo agrega al guardar y no se puede quitar."));
                            correo_editado |= ui.add(egui::TextEdit::singleline(&mut b.cc).id_source(("cc", j)).desired_width(f32::INFINITY)).changed();
                            ui.end_row();
                            ui.label(RichText::new("Asunto").color(p.muted));
                            correo_editado |= ui.add(egui::TextEdit::singleline(&mut b.asunto).id_source(("asunto", j)).desired_width(f32::INFINITY)).changed();
                            ui.end_row();
                        });
                        let procedencia = if b.para.trim().is_empty() { "Falta destinatario" } else if b.para_automatico.as_deref() == Some(b.para.as_str()) { "Desde Contactos" } else { "Editado aquí" };
                        ui.label(RichText::new(procedencia).color(p.muted));
                        if b.para.trim().is_empty() && !b.programa.trim().is_empty() {
                            let sugerencias = self.cfg.sugerir_contactos(&b.programa, 3);
                            if !sugerencias.is_empty() {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(RichText::new("Sugerencias:").size(12.0).color(p.muted));
                                    for (nombre, correo) in sugerencias {
                                        if ui
                                            .small_button(format!("Usar: {nombre} (guardar alias)"))
                                            .on_hover_text(format!("Asigna {correo} y guarda alias para «{}»", b.programa))
                                            .clicked()
                                        {
                                            usar_sugerencia = Some((j, nombre, correo));
                                        }
                                    }
                                });
                            }
                        }
                        if !b.cc.split([';', ',']).any(|s| s.trim().eq_ignore_ascii_case(CC_OBLIGATORIO)) {
                            ui.label(RichText::new(format!("El CC {CC_OBLIGATORIO} se agrega siempre al guardar.")).color(p.amber).size(12.0));
                        }
                        correo_editado |= ui.add(egui::TextEdit::multiline(&mut b.cuerpo).id_source(("cuerpo", j)).desired_rows(9).desired_width(f32::INFINITY)).changed();
                        ui.horizontal(|ui| {
                            if theme::boton(ui, p, Icono::Guardar, "Guardar este borrador", theme::Estilo::Primario).clicked() {
                                guardar_uno = Some(j);
                            }
                            if theme::boton(ui, p, Icono::Basura, "Eliminar borrador", theme::Estilo::Peligro).clicked() {
                                eliminar = Some(j);
                            }
                            if b.nomina.is_some() && theme::boton(ui, p, Icono::Adjunto, "Guardar solo la nómina", theme::Estilo::Secundario).clicked() {
                                guardar_nomina = Some(j);
                            }
                            if incierto && ui.button("Ya lo revisé en Outlook").on_hover_text("Outlook no confirmó el guardado: revisa Borradores y, si no está, permite guardarlo de nuevo").clicked() {
                                conciliar_incierto = Some(crate::preparados::huella_borrador(b));
                            }
                        });
                    });
                    if let Some(n) = &mut b.nomina {
                        ui.add_space(8.0);
                        theme::card(p).show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            theme::seccion(ui, p, "Nómina adjunta (edita, desmarca o agrega filas antes de guardar)");
                            let col_widths: Vec<f32> = n.headers.iter().map(|h| {
                                let u = h.to_uppercase();
                                if u.contains("NOMBRE") || u.contains("PROGRAMA") || u.contains("OBSERVA") {
                                    180.0
                                } else if u.contains("RIT") || u.contains("RUT") || u.contains("FECHA") || u.contains("TIPO") {
                                    110.0
                                } else {
                                    135.0
                                }
                            }).collect();
                            let mut quitar = None;
                            egui::ScrollArea::horizontal().id_salt("nomina").show(ui, |ui| {
                                egui::Grid::new("nom").striped(true).spacing([8.0, 4.0]).show(ui, |ui| {
                                    ui.label("");
                                    for h in &n.headers {
                                        ui.label(RichText::new(h).strong().size(12.0).color(p.muted));
                                    }
                                    ui.label("");
                                    ui.end_row();
                                    for (k, row) in n.rows.iter_mut().enumerate() {
                                        correo_editado |= ui.checkbox(&mut n.incluir[k], "").changed();
                                        for (c, v) in row.iter_mut().enumerate() {
                                            let ancho = col_widths.get(c).copied().unwrap_or(135.0);
                                            correo_editado |= ui.add(egui::TextEdit::singleline(v).id_source(("nomina", j, k, c)).desired_width(ancho).font(egui::TextStyle::Small)).changed();
                                        }
                                        if ui.small_button("×").on_hover_text("Quitar fila de la nómina").clicked() {
                                            quitar = Some(k);
                                        }
                                        ui.end_row();
                                    }
                                });
                            });
                            if let Some(k) = quitar {
                                correo_editado = true;
                                n.rows.remove(k);
                                n.incluir.remove(k);
                            }
                            if ui.small_button("+ Agregar fila").clicked() {
                                correo_editado = true;
                                n.rows.push(vec![String::new(); n.headers.len()]);
                                n.incluir.push(true);
                            }
                        });
                    }
            });
        });
        if let Some(idx) = eliminar {
            self.eliminar_borradores(|i, _| i == idx);
            return;
        }
        if correo_editado { self.marcar_sucio(); }
        if let Some((idx, nombre_contacto, correo)) = usar_sugerencia {
            self.aplicar_sugerencia_alias(idx, &nombre_contacto, &correo);
        }
        if let Some(huella) = conciliar_incierto {
            if let Some(w) = self.work.as_mut() {
                let n = w.preparados.conciliar_incierto(&huella);
                self.aviso(if n > 0 { "Listo: este borrador se puede guardar de nuevo." } else { "No había nada por conciliar." }, false);
            }
            self.marcar_sucio();
        }
        if let Some(j) = guardar_uno {
            self.iniciar_borradores(ui.ctx(), Some(j));
            return;
        }
        if let Some(j) = guardar_nomina {
            if let Some(dir) = self.carpeta_productos() {
                match productos::guardar_nomina(&self.borradores[j], &dir.join("Nominas")) {
                    Ok(Some(pth)) => {
                        self.aviso(format!("Nómina guardada: {}", pth.display()), false);
                        self.registrar(pth, "Nómina");
                    }
                    Ok(None) => self.aviso("La nómina no tiene filas marcadas.", true),
                    Err(e) => self.aviso(e, true),
                }
            }
        }
    }

    fn aplicar_sugerencia_alias(&mut self, idx: usize, nombre_contacto: &str, correo: &str) {
        let Some(prog) = self
            .borradores
            .get(idx)
            .map(|b| b.programa.trim().to_string())
            .filter(|s| !s.is_empty())
        else {
            return;
        };
        let antes = estado_vigencia_borradores(self.work.as_ref(), &self.cfg, &self.borradores);
        if let Some(b) = self.borradores.get_mut(idx) {
            b.para = correo.to_string();
            b.para_automatico = Some(correo.to_string());
        }
        let k_prog = clave(&prog);
        let tiene_contacto = self.cfg.contactos.keys().any(|k| clave(k) == k_prog);
        let tiene_alias = self.cfg.aliases.keys().any(|a| clave(a) == k_prog);
        let mut alias_guardado = false;
        if k_prog != clave(nombre_contacto) && !tiene_contacto && !tiene_alias {
            self.cfg.aliases.insert(prog.clone(), nombre_contacto.to_string());
            alias_guardado = true;
        }
        resellar_borradores_vigentes(self.work.as_ref(), &self.cfg, &mut self.borradores, &antes);
        self.marcar_sucio();
        if alias_guardado {
            self.guardar_cfg();
            self.aviso(format!("Alias guardado para «{prog}» → «{nombre_contacto}»."), false);
        } else if tiene_alias {
            self.aviso(
                format!("Destinatario aplicado solo a este borrador; se conservó el alias existente para «{prog}»."),
                false,
            );
        }
    }

    fn opciones_modalidades(&self) -> Vec<&'static str> {
        MODALIDADES.iter().zip(self.modalidades).filter(|(_, on)| *on).map(|((k, _), _)| *k).collect()
    }

    /// U07: re-renderiza los borradores no guardados con el saludo nuevo. Uno sin editar se vuelve a redactar desde
    /// su plantilla; uno editado solo cambia su primera línea de saludo. Los ya guardados en Outlook no se tocan.
    fn cambiar_saludo(&mut self, anterior: crate::config::Saludo) {
        let Some(w) = &self.work else { return };
        let mods = self.opciones_modalidades();
        let tribs: Vec<String> = self.tribunales_sel.iter().cloned().collect();
        let o = productos::OpcionesCorreo { modalidades: &mods, tribunales: &tribs, solo_seleccionadas: self.solo_sel_correo };
        let cfg_antes = Config { saludo: anterior, ..self.cfg.clone() };
        let antes = productos::preparar_borradores(w, &cfg_antes, &o);
        let ahora = productos::preparar_borradores(w, &self.cfg, &o);
        let mut cambiados = 0;
        for b in self.borradores.iter_mut().filter(|b| b.guardado.is_none()) {
            let par = |lista: &[crate::productos::Borrador]| lista.iter().find(|x| x.kind == b.kind && x.titulo == b.titulo).map(|x| x.cuerpo.clone());
            let nuevo = match (par(&antes), par(&ahora)) {
                (Some(previo), Some(nuevo)) if previo == b.cuerpo => nuevo,
                _ => productos::aplicar_saludo(&b.cuerpo, self.cfg.saludo),
            };
            if nuevo != b.cuerpo {
                b.cuerpo = nuevo;
                cambiados += 1;
            }
        }
        if cambiados > 0 {
            self.marcar_sucio();
            self.aviso(format!("Saludo «{}» aplicado a {cambiados} borrador(es) sin guardar.", self.cfg.saludo.etiqueta()), false);
        }
    }

    fn preparar_correos(&mut self) {
        let Some(w) = &self.work else { return };
        let mods = self.opciones_modalidades();
        if mods.is_empty() {
            self.aviso("Marca al menos una modalidad.", true);
            return;
        }
        let tribs: Vec<String> = self.tribunales_sel.iter().cloned().collect();
        let o = productos::OpcionesCorreo { modalidades: &mods, tribunales: &tribs, solo_seleccionadas: self.solo_sel_correo };
        let nuevos = productos::preparar_borradores(w, &self.cfg, &o);
        // Volver a preparar conserva lo editado en cada borrador (mismo tipo y título).
        let mut out = Vec::new();
        for mut b in nuevos {
            if let Some(v) = self.borradores.iter().find(|v| !v.personalizado() && v.kind == b.kind && v.titulo == b.titulo && v.guardado.is_none()) {
                if v.para_automatico.as_deref() != Some(v.para.as_str()) {
                    b.para = v.para.clone();
                    b.para_automatico = None;
                }
                b.cc = v.cc.clone();
                b.asunto = v.asunto.clone();
                b.cuerpo = v.cuerpo.clone();
            }
            out.push(b);
        }
        out.extend(self.borradores.iter().filter(|b| b.personalizado()).cloned());
        self.borradores_eliminados.clear();
        let n = out.len();
        let sin = out.iter().filter(|b| b.para.trim().is_empty()).count();
        self.borradores = out;
        self.marcar_sucio();
        self.sellar_preparados();
        self.bsel = if n > 0 { Some(0) } else { None };
        if n == 0 {
            self.aviso("No hay correos para las modalidades y tribunales elegidos.", false);
        } else {
            let extra = if sin > 0 { format!("; {sin} sin destinatario (complétalos o agrega el contacto)") } else { String::new() };
            self.aviso(format!("{n} borradores preparados{extra}."), false);
        }
    }

    fn eliminar_borradores(&mut self, quitar: impl Fn(usize, &Borrador) -> bool) {
        let mut eliminados = Vec::new();
        let mut restantes = Vec::with_capacity(self.borradores.len());
        let mut seleccion = None;
        for (i, b) in self.borradores.drain(..).enumerate() {
            if quitar(i, &b) {
                eliminados.push((i, b));
            } else {
                if Some(i) == self.bsel {
                    seleccion = Some(restantes.len());
                }
                restantes.push(b);
            }
        }
        self.borradores = restantes;
        if !eliminados.is_empty() {
            self.bsel = seleccion.or_else(|| (!self.borradores.is_empty()).then_some(0));
            self.borradores_eliminados = eliminados;
            self.marcar_sucio();
        }
    }

    fn deshacer_eliminacion_borradores(&mut self) {
        if let Some(&(i, _)) = self.borradores_eliminados.first() {
            for (i, b) in self.borradores_eliminados.drain(..) {
                self.borradores.insert(i.min(self.borradores.len()), b);
            }
            self.bsel = Some(i.min(self.borradores.len() - 1));
            self.marcar_sucio();
        }
    }

    fn correo_desde_plantilla(&mut self, ui: &mut egui::Ui, p: &Pal) {
        egui::CollapsingHeader::new("+ Nuevo borrador desde plantilla").show(ui, |ui| {
            let plantillas = &self.cfg.plantillas;
            let titulo = plantillas.get(&self.plantilla_nueva).filter(|t| !t.archivada)
                .map_or("Elige una plantilla", |t| t.nombre.as_str()).to_owned();
            ui.horizontal_wrapped(|ui| {
                egui::ComboBox::from_id_salt("plantilla de borrador nuevo").selected_text(titulo).show_ui(ui, |ui| {
                    for (clave, plantilla) in plantillas.iter().filter(|(_, t)| !t.archivada) {
                        if ui.selectable_value(&mut self.plantilla_nueva, clave.clone(), &plantilla.nombre).changed() {
                            self.vista_previa_correo = None;
                        }
                    }
                });
                let filas: Vec<_> = self.work.iter().flat_map(|w| w.registros.iter())
                    .enumerate().filter(|(_, r)| r.seleccionada && !r.excluido).map(|(i, _)| i).collect();
                ui.add_enabled(!filas.is_empty(), egui::Checkbox::new(&mut self.plantilla_con_nomina, "Adjuntar nómina de filas marcadas"));
                let activa = plantillas.get(&self.plantilla_nueva).is_some_and(|t| !t.archivada);
                if ui.add_enabled(activa, egui::Button::new("Preparar vista previa")).clicked() {
                    let filas = if self.plantilla_con_nomina { filas.as_slice() } else { &[] };
                    self.vista_previa_correo = productos::borrador_plantilla(self.work.as_ref(), &self.cfg, &self.plantilla_nueva, filas);
                    if let Some(b) = &mut self.vista_previa_correo {
                        b.adjunto_obligatorio = false;
                    }
                }
            });
            let Some(b) = &mut self.vista_previa_correo else { return };
            egui::Grid::new("vista previa plantilla de correo").num_columns(2).show(ui, |ui| {
                for (etiqueta, campo) in [("Para", &mut b.para), ("CC", &mut b.cc), ("Asunto", &mut b.asunto)] {
                    ui.label(etiqueta);
                    if ui.add(egui::TextEdit::singleline(campo).desired_width(f32::INFINITY)).changed() && etiqueta == "Para" {
                        b.para_automatico = None;
                    }
                    ui.end_row();
                }
            });
            ui.label(format!("CC obligatorio: {CC_OBLIGATORIO}"));
            ui.add(egui::TextEdit::multiline(&mut b.cuerpo).desired_rows(6).desired_width(f32::INFINITY));
            let mut error = None;
            if ui.button("Adjuntar archivos…").clicked() {
                if let Some(archivos) = rfd::FileDialog::new().pick_files() {
                    for archivo in archivos {
                        let ruta = archivo.to_string_lossy().into_owned();
                        if !b.adjuntos.iter().any(|(a, _)| *a == ruta) {
                            match crate::manual::huella_archivo(&archivo) {
                                Ok(huella) => b.adjuntos.push((ruta, huella)),
                                Err(e) => error = Some(e),
                            }
                        }
                    }
                }
            }
            if let Some(nomina) = &b.nomina {
                ui.label(format!("Nómina adjunta · {} filas", nomina.rows.len()));
            }
            b.adjuntos.retain(|(ruta, _)| ui.horizontal(|ui| {
                let nombre = std::path::Path::new(ruta).file_name().and_then(|n| n.to_str()).unwrap_or(ruta);
                ui.label(nombre);
                !ui.small_button("Quitar").clicked()
            }).inner);
            if theme::primary(ui, p, "+ Agregar al lote de borradores").clicked() {
                b.cc = config::cc_obligatorio(&b.cc);
                let mut borrador = self.vista_previa_correo.take().unwrap();
                if let Some(w) = &self.work {
                    crate::preparados::sellar_borrador(w, &self.cfg, &mut borrador);
                }
                self.borradores.push(borrador);
                self.bsel = Some(self.borradores.len() - 1);
                self.marcar_sucio();
            }
            if let Some(error) = error {
                self.aviso(error, true);
            }
        });
    }

    fn preparar_tipo(&mut self, kind: &str) {
        let filas: Vec<usize> = self
            .work
            .as_ref()
            .map(|w| w.registros.iter().enumerate().filter(|(_, r)| r.seleccionada).map(|(i, _)| i).collect())
            .unwrap_or_default();
        if kind == "proyectos" {
            let Some(dir) = self.carpeta_productos() else { return };
            match productos::reporte_proyectos(&self.proyectos, &dir, &self.cfg.periodo) {
                Ok(pth) => {
                    if let Some(mut b) = productos::borrador_plantilla(self.work.as_ref(), &self.cfg, "proyectos", &[]) {
                        let headers = vec!["TRIBUNAL", "RIT", "TIPO", "NOMBRE", "PROGRAMA"].into_iter().map(String::from).collect();
                        let rows: Vec<Vec<String>> = self
                            .proyectos
                            .iter()
                            .filter(|p| p.incluir)
                            .map(|p| vec![p.tribunal.clone(), p.rit.clone(), p.tipo.clone(), p.vars["NOMBRE"].clone(), p.vars["PROGRAMA"].clone()])
                            .collect();
                        let n = rows.len();
                        b.nomina = Some(productos::Nomina { headers, rows, incluir: vec![true; n] });
                        self.borradores.push(b);
                        self.marcar_sucio();
                        self.bsel = Some(self.borradores.len() - 1);
                    }
                    self.registrar(pth, "Reporte de proyectos");
                }
                Err(e) => self.aviso(e, true),
            }
            return;
        }
        if filas.is_empty() {
            self.aviso("Marca en Trabajo las filas de la gestión particular (primera columna).", true);
            return;
        }
        if let Some(b) = productos::borrador_plantilla(self.work.as_ref(), &self.cfg, kind, &filas) {
            self.borradores.push(b);
                        self.marcar_sucio();
            self.bsel = Some(self.borradores.len() - 1);
            self.sellar_preparados();
        }
    }

    #[cfg(test)]
    fn guardar_borradores(&mut self, solo: Option<usize>) {
        let Some(dir) = self.carpeta_productos() else { return };
        self.ejecutar_producto_en_linea(|op, progreso| op.guardar_borradores(solo, dir, progreso));
    }

    fn iniciar_borradores(&mut self, ctx: &egui::Context, solo: Option<usize>) {
        let Some(dir) = self.carpeta_productos() else { return };
        self.iniciar_producto(ctx, "Guardando borradores…", move |op, progreso| op.guardar_borradores(solo, dir, progreso));
    }

    // ── Resoluciones ─────────────────────────────────────────────────────────

    fn v_resoluciones(&mut self, ui: &mut egui::Ui, p: &Pal) {
        self.actualizar_obsoletos();
        let obsoletos_p = self.obsoletos.2.clone();
        theme::cabecera(ui, p, Some((4, "Resolver")), "Resoluciones", "Un proyecto por tribunal, RIT y tipo con todas las personas de la causa. Lo que falte queda como [COMPLETAR …] en el documento.");
        if self.work.is_none() && self.proyectos.is_empty() && theme::siguiente_paso(ui, p, Icono::Abrir, "abre el archivo del día", "Los proyectos salen de las filas de Trabajo. Un documento suelto se arma abajo sin archivo.", "Abrir un archivo…") {
            self.abrir_dialogo();
        }
        self.word_manual(ui, p);
        if self.producto_job.is_some() { return; }
        let mut preparar = false;
        let mut generar = false;
        theme::card(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let hay = self.work.is_some();
                if ui.add_enabled_ui(hay, |ui| theme::boton(ui, p, Icono::Resolver, "Preparar proyectos", theme::Estilo::Primario)).inner.clicked() {
                    preparar = true;
                }
                ui.checkbox(&mut self.solo_sel_res, "Solo filas marcadas");
                if !self.proyectos.is_empty() {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if theme::boton(ui, p, Icono::Documento, "Generar Word", theme::Estilo::Primario).clicked() {
                            generar = true;
                        }
                        ui.label(RichText::new(format!("{} de {} marcados", self.proyectos.iter().filter(|x| x.incluir).count(), self.proyectos.len())).color(p.muted));
                    });
                }
            });
            ui.horizontal(|ui| {
                ui.label(RichText::new("Formato:").color(p.muted));
                ui.radio_value(&mut self.formato_word, FormatoWord::PorProyecto, "Un .docx por proyecto");
                ui.radio_value(&mut self.formato_word, FormatoWord::PorTribunal, "Un .docx por tribunal");
            });
            // U02: una fecha para todos los proyectos incluidos; la edición individual sigue disponible.
            if self.fecha_res_txt.is_empty() {
                if let Some(d) = self.work.as_ref().and_then(|w| w.preparados.fecha_resoluciones) {
                    self.fecha_res_txt = d.format("%d/%m/%Y").to_string();
                }
            }
            let mut aplicar_fecha = None;
            ui.horizontal(|ui| {
                ui.label(RichText::new("Fecha de los proyectos:").color(p.muted));
                ui.add(egui::TextEdit::singleline(&mut self.fecha_res_txt).desired_width(88.0).hint_text("dd/mm/aaaa"));
                let fecha = parse_date_text(&self.fecha_res_txt);
                let n = self.proyectos.iter().filter(|x| x.incluir).count();
                if ui.add_enabled(fecha.is_some() && n > 0, egui::Button::new(format!("Aplicar a los proyectos incluidos ({n})"))).clicked() {
                    aplicar_fecha = fecha;
                }
            });
            if let Some(d) = aplicar_fecha {
                if let Some(w) = self.work.as_mut() {
                    w.preparados.fecha_resoluciones = Some(d);
                }
                let (n, laja) = productos::aplicar_fecha_masiva(&mut self.proyectos, d);
                self.marcar_sucio();
                self.aviso(format!("Fecha {} aplicada a {n} proyecto(s).", d.format("%d/%m/%Y")), false);
                if laja > 0 {
                    self.aviso(format!("{laja} proyecto(s) de Laja no usan {{{{FECHA}}}}: su fecha va en el pie de firma."), false);
                }
            }
            ui.label(
                RichText::new("Plantillas propias: deja TRIBUNAL_TIPO.docx (por ejemplo TOME_PC_IE.docx) en la carpeta de plantillas (Ajustes), con {{RIT}}, {{NOMBRE}}, {{RUT}}, {{PROGRAMA}}, {{FECHA}}, {{FECHA_RESOLUCION}}, {{DURACION}} y {{NOMENCLATURA}}.")
                    .size(12.0)
                    .color(p.muted),
            );
        });
        if preparar {
            if let Some(w) = &self.work {
                self.proyectos = productos::preparar_proyectos(w, &self.cfg, self.solo_sel_res);
                self.psel = if self.proyectos.is_empty() { None } else { Some(0) };
                self.sellar_preparados();
                self.marcar_sucio();
                let n = self.proyectos.len();
                self.aviso(if n == 0 { "No hay registros que pidan proyecto (PC_IE, PC_INFO o NOMENCL).".to_string() } else { format!("{n} proyectos preparados.") }, false);
            }
        }
        if generar {
            let desactualizados: Vec<String> = match self.work.as_ref() {
                Some(w) => self.proyectos.iter().filter(|p| p.incluir && crate::preparados::proyecto_obsoleto(w, &self.cfg, p)).map(|p| format!("{} · {}", p.tipo, p.rit)).collect(),
                None => Vec::new(),
            };
            if !desactualizados.is_empty() {
                self.aviso(format!("{} Proyectos: {}.", crate::preparados::OBSOLETO, desactualizados.join(", ")), true);
            } else if let Some(dir) = self.carpeta_productos() {
                let corte = self.corte(); let formato = self.formato_word;
                self.iniciar_producto(ui.ctx(), "Generando proyectos Word…", move |op, _| op.generar_word(dir, corte, formato));
                return;
            }
        }
        ui.add_space(8.0);
        if self.proyectos.is_empty() {
            return;
        }
        let mut proyecto_editado = false;
        egui::SidePanel::left("proyectos_lista")
            .resizable(true)
            .default_width(320.0)
            .min_width(240.0)
            .max_width(480.0)
            .show_separator_line(false)
            .frame(egui::Frame::new().inner_margin(egui::Margin { left: 0, right: 10, top: 0, bottom: 0 }))
            .show_inside(ui, |ui| {
                egui::ScrollArea::vertical().id_salt("plist").show(ui, |ui| {
                    for (j, pr) in self.proyectos.iter_mut().enumerate() {
                        let activo = self.psel == Some(j);
                        let mut fr = theme::card(p).inner_margin(egui::Margin::same(10));
                        if activo {
                            fr = fr.stroke(egui::Stroke::new(1.5_f32, p.accent));
                        }
                        // El clic de la tarjeta se registra debajo del contenido: el checkbox recibe su propio clic.
                        let r = ui.scope_builder(egui::UiBuilder::new().sense(egui::Sense::click()), |ui| fr.show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            ui.horizontal(|ui| {
                                proyecto_editado |= ui.checkbox(&mut pr.incluir, "").changed();
                                ui.label(RichText::new(format!("{} · {}", pr.tipo, pr.rit)).strong().monospace());
                            });
                            ui.add(egui::Label::new(RichText::new(&pr.vars["NOMBRE"]).size(12.5)).truncate());
                            ui.label(RichText::new(&pr.tribunal).size(12.0).color(p.muted));
                            if obsoletos_p.get(j).copied().unwrap_or(false) {
                                theme::etiqueta(ui, Icono::Alerta, "desactualizado", p.amber, 12.0).on_hover_text(crate::preparados::OBSOLETO);
                            }
                            let faltan: Vec<&str> = pr
                                .vars
                                .iter()
                                .filter(|(k, v)| v.trim().is_empty() && plantilla_usa(&pr.tribunal_clave, &pr.tipo, k))
                                .map(|(k, _)| k.as_str())
                                .collect();
                            if !faltan.is_empty() {
                                ui.label(RichText::new(format!("Falta: {}", faltan.join(", "))).size(11.5).color(p.amber));
                            }
                            if !crate::productos::tiene_matriz(&pr.tribunal_clave, &pr.tipo) {
                                ui.label(
                                    RichText::new("Sin matriz Word configurada para este tribunal (importa la matriz en Ajustes o revisa el formato genérico).")
                                        .size(11.5)
                                        .color(p.amber),
                                );
                            }
                        }));
                        if r.response.clicked() {
                            self.psel = Some(j);
                        }
                        ui.add_space(4.0);
                    }
                });
            });
        egui::CentralPanel::default().frame(egui::Frame::new()).show_inside(ui, |ui| {
            let Some(j) = self.psel.filter(|j| *j < self.proyectos.len()) else { return };
            theme::card(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    let pr = &mut self.proyectos[j];
                    let tipo_anterior = pr.tipo.clone();
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Tipo").color(p.muted));
                        egui::ComboBox::from_id_salt("ptipo").selected_text(pr.tipo.clone()).show_ui(ui, |ui| {
                            for (k, l) in TIPOS {
                                proyecto_editado |= ui.selectable_value(&mut pr.tipo, k.to_string(), l).changed();
                            }
                        });
                        ui.label(RichText::new(&pr.tribunal).color(p.muted));
                    });
                    // B3: otro tipo recalcula sus variables (p. ej., la NOMENCLATURA) y conserva lo que la persona editó.
                    if pr.tipo != tipo_anterior {
                        if let Some(w) = self.work.as_ref() {
                            crate::productos::recalcular_por_tipo(w, pr, &tipo_anterior);
                        }
                    }
                    // 17-dic-2026: la observación de cada fila del proyecto (la que se registraría), para elegir la nomenclatura.
                    if let Some(w) = self.work.as_ref() {
                        let filas: Vec<(String, String)> = pr.registros.iter().filter_map(|&i| w.registros.get(i)).map(|r| {
                            (format!("Fila {} · {}", r.fila_excel, w.value(r, "nombre")), r.observacion().to_string())
                        }).collect();
                        if !filas.is_empty() {
                            egui::CollapsingHeader::new(RichText::new(format!("Observación de las filas ({})", filas.len())).color(p.muted).size(12.5))
                                .id_salt(("pobs", j)).default_open(true).show(ui, |ui| {
                                    for (titulo, obs) in filas {
                                        ui.label(RichText::new(titulo).size(12.0).color(p.muted));
                                        let texto = if obs.trim().is_empty() { "(sin observación)".to_string() } else { obs };
                                        ui.add(egui::Label::new(RichText::new(texto).size(12.5)).wrap());
                                        ui.add_space(4.0);
                                    }
                                });
                        }
                    }
                    egui::Grid::new("pvars").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                        let (tc, tp) = (pr.tribunal_clave.clone(), pr.tipo.clone());
                        for (k, v) in pr.vars.iter_mut() {
                            if !plantilla_usa(&tc, &tp, k) {
                                continue;
                            }
                            ui.label(RichText::new(k).color(p.muted).size(12.5));
                            if k == "NOMENCLATURA" {
                                // 17-dic-2026: se elige de la lista o se escribe otra.
                                ui.horizontal(|ui| {
                                    let elegida = if v.trim().is_empty() { "Elegir…".to_string() } else { v.clone() };
                                    egui::ComboBox::from_id_salt(("pnom", j)).selected_text(elegida).width(320.0).show_ui(ui, |ui| {
                                        for n in crate::productos::NOMENCLATURAS {
                                            if ui.selectable_label(v.as_str() == n, n).clicked() {
                                                *v = n.to_string();
                                                proyecto_editado = true;
                                            }
                                        }
                                    });
                                    proyecto_editado |= ui.add(egui::TextEdit::singleline(v).id_source(("pvar", j, k)).desired_width(f32::INFINITY).hint_text("u otra nomenclatura")).changed();
                                });
                            } else {
                                proyecto_editado |= ui.add(egui::TextEdit::singleline(v).id_source(("pvar", j, k)).desired_width(f32::INFINITY).hint_text(format!("[COMPLETAR {k}]"))).changed();
                            }
                            ui.end_row();
                        }
                    });
                    ui.add_space(6.0);
                    theme::seccion(ui, p, "Vista previa del documento");
                    let alto_prev = (ui.available_height() - 10.0).max(140.0);
                    egui::ScrollArea::vertical().id_salt("prev").max_height(alto_prev).show(ui, |ui| {
                        egui::Frame::new()
                            .fill(Color32::from_rgb(254, 254, 252))
                            .stroke(egui::Stroke::new(1.0_f32, p.border))
                            .corner_radius(8)
                            .inner_margin(22)
                            .shadow(egui::Shadow {
                                offset: [0, 2],
                                blur: 10,
                                spread: 0,
                                color: Color32::from_black_alpha(if p.dark { 70 } else { 18 }),
                            })
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                for t in productos::texto_proyecto(pr) {
                                    ui.label(RichText::new(t).color(Color32::from_rgb(28, 32, 42)).size(13.5));
                                    ui.add_space(5.0);
                                }
                            });
                    });
            });
        });
        if proyecto_editado { self.marcar_sucio(); }
    }

    // ── Resultados ───────────────────────────────────────────────────────────

    fn v_resultados(&mut self, ui: &mut egui::Ui, p: &Pal) {
        crate::arte::con_ilustracion(ui, p, crate::arte::Arte::Cierre, 190.0, |ui| {
            theme::cabecera(ui, p, Some((5, "Cerrar")), "Resultados", "Lo creado en esta sesión. Nada se envía ni se registra en RUS: tú revisas y actúas.");
            ui.add_space(4.0);
            theme::card_subtle(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(RichText::new("Lo que Flow no hizo hoy").font(theme::fuerte(ui, 13.5)).color(p.text));
                ui.horizontal_wrapped(|ui| {
                    for (ico, t) in [
                        (Icono::Comunicar, "No envió correos: solo borradores"),
                        (Icono::Candado, "No escribió en RUS ni en SATURNO"),
                        (Icono::Escudo, "No sacó datos del equipo"),
                    ] {
                        theme::etiqueta(ui, ico, t, p.green, 12.5);
                        ui.add_space(8.0);
                    }
                });
            });
        });
        ui.add_space(4.0);
        let mut cambiar = false;
        theme::card(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new("Carpeta de productos:").color(p.muted));
                ui.label(if self.cfg.carpeta_productos.is_empty() { "(se pide la primera vez que guardas)".to_string() } else { self.cfg.carpeta_productos.clone() });
                if !self.cfg.carpeta_productos.is_empty() && theme::boton(ui, p, Icono::Carpeta, "Abrir carpeta", theme::Estilo::Secundario).clicked() {
                    abrir_en_sistema(&PathBuf::from(&self.cfg.carpeta_productos));
                }
                if ui.button("Cambiar…").clicked() {
                    cambiar = true;
                }
            });
        });
        if cambiar {
            if let Some(d) = rfd::FileDialog::new().pick_folder() {
                self.cfg.carpeta_productos = d.display().to_string();
                self.guardar_cfg();
            }
        }
        ui.add_space(8.0);
        let mut exportar_resumen = false;
        if let Some(w) = &self.work {
            let filas = crate::estadisticas::filas_de(w);
            let r = crate::estadisticas::resumir(&filas, &w.preparados.recibos.values().cloned().collect::<Vec<_>>());
            theme::card(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal(|ui| {
                    theme::seccion(ui, p, "Estadísticas de constancias");
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if theme::boton(ui, p, Icono::Grafico, "Exportar resumen (Excel)", theme::Estilo::Primario).clicked() {
                            exportar_resumen = true;
                        }
                    });
                });
                ui.add_space(6.0);
                ui.horizontal_wrapped(|ui| {
                    for (titulo_m, valor_m, color_m) in [
                        ("Constancias", r["constancias"].to_string(), p.green),
                        ("Con carga", r["con_carga"].to_string(), p.accent),
                        ("Borradores", r["borradores_creados"].to_string(), p.accent),
                        ("Proyectos Word", r["proyectos_generados"].to_string(), p.text),
                        ("Incompletas", r["datos_incompletos"].to_string(), p.amber),
                    ] {
                        theme::card_subtle(p).show(ui, |ui| {
                            ui.set_min_width(118.0);
                            ui.label(RichText::new(valor_m).size(22.0).strong().color(color_m));
                            ui.label(RichText::new(titulo_m).size(12.0).color(p.muted));
                        });
                    }
                });
                ui.add_space(6.0);
                ui.label(format!(
                    "• {} constancias completas ({} con carga y {} sin carga) · {} filas con datos incompletos · {} propuestas ({} excluidas).",
                    r["constancias"], r["con_carga"], r["sin_carga"], r["datos_incompletos"], r["propuestas"], r["excluidos"]
                ));
                ui.label(format!("• {} correos guardados · {} proyectos Word en {} archivos.", r["borradores_creados"], r["proyectos_generados"], r["word_generados"]));
                ui.label(RichText::new("Una propuesta o un borrador no es una gestión: solo cuenta la fila con fecha, TT = 1 y CC 0 o 1.").size(12.0).color(p.muted));
            });
            ui.add_space(8.0);
        }
        if exportar_resumen {
            if let Some(dir) = self.carpeta_productos() {
                let (filas, recibos) = match self.work.as_ref() {
                    Some(w) => (crate::estadisticas::filas_de(w), w.preparados.recibos.values().cloned().collect::<Vec<_>>()),
                    None => (Vec::new(), Vec::new()),
                };
                match crate::estadisticas::exportar_resumen(&filas, &recibos, &crate::estadisticas::ruta_resumen(&dir)) {
                    Ok(p) => {
                        self.aviso(format!("Resumen guardado: {}", p.display()), false);
                        self.registrar(p, "Resumen de constancias");
                    }
                    Err(e) => self.aviso(e, true),
                }
            }
        }
        if let Some(w) = &self.work {
            let revisadas = w.registros.iter().filter(|r| r.revisada).count();
            let pend = w.registros.iter().filter(|r| !r.revisada && !r.excluido).count();
            let guardados = self.borradores.iter().filter(|b| b.guardado.is_some()).count();
            theme::card(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                theme::seccion(ui, p, "Lo que falta para terminar");
                ui.label(format!("• {revisadas} filas revisadas; {pend} pendientes de revisar."));
                ui.label(format!("• {} borradores preparados; {guardados} guardados.", self.borradores.len()));
                ui.label(format!("• {} proyectos de resolución preparados.", self.proyectos.len()));
            });
            ui.add_space(8.0);
        }
        if self.productos.is_empty() {
            ui.label(RichText::new("Aún no se ha creado nada en esta sesión.").color(p.muted));
            return;
        }
        theme::card(p).show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::Grid::new("prods").striped(true).num_columns(4).spacing([14.0, 6.0]).show(ui, |ui| {
                for t in ["Hora", "Tipo", "Archivo", ""] {
                    ui.label(RichText::new(t).strong().color(p.muted));
                }
                ui.end_row();
                for pr in self.productos.iter().rev() {
                    ui.label(&pr.hora);
                    ui.label(&pr.tipo);
                    ui.label(pr.ruta.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default());
                    ui.horizontal(|ui| {
                        if ui.small_button("Abrir").clicked() {
                            abrir_en_sistema(&pr.ruta);
                        }
                        if ui.small_button("Carpeta").clicked() {
                            if let Some(d) = pr.ruta.parent() {
                                abrir_en_sistema(d);
                            }
                        }
                    });
                    ui.end_row();
                }
            });
        });
    }

    // ── Contactos ────────────────────────────────────────────────────────────

    fn v_contactos(&mut self, ui: &mut egui::Ui, p: &Pal) {
        theme::titulo(ui, p, "Contactos", "Correos de programas y tribunales, CC adicional y firma. Se guardan solo en este equipo.");
        let mut guardar = false;
        let mut importar = false;
        let mut exportar = false;
        let mut reimportar = false;
        let faltan: Vec<String> = match &self.work {
            Some(w) => {
                let mut f: Vec<String> = w.registros.iter().map(|r| w.value(r, "programa")).filter(|pr| !pr.is_empty() && self.cfg.contacto_programa(pr).is_empty()).collect();
                f.sort();
                f.dedup();
                f
            }
            None => vec![],
        };
        egui::ScrollArea::vertical().id_salt("cont").show(ui, |ui| {
            theme::card(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                theme::seccion(ui, p, "Tribunales (destinatarios de los informativos y nóminas)");
                egui::Grid::new("tribs").num_columns(3).spacing([10.0, 6.0]).show(ui, |ui| {
                    for (k, t) in self.cfg.tribunales.iter_mut() {
                        ui.label(RichText::new(k).strong());
                        guardar |= ui.add(egui::TextEdit::singleline(&mut t.nombre).desired_width(240.0)).changed();
                        guardar |= ui.add(egui::TextEdit::singleline(&mut t.para).desired_width(360.0).hint_text("correo@example.invalid; otro@example.invalid")).changed();
                        ui.end_row();
                    }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(RichText::new("CC fijo").color(p.muted));
                    ui.label(RichText::new(CC_OBLIGATORIO).strong());
                    ui.label(RichText::new("CC adicional").color(p.muted));
                    guardar |= ui.add(egui::TextEdit::singleline(&mut self.cfg.cc_adicional).desired_width(300.0)).changed();
                });
                ui.label(RichText::new("Firma (se agrega al final de cada borrador)").color(p.muted));
                guardar |= ui.add(egui::TextEdit::multiline(&mut self.cfg.firma).desired_rows(3).desired_width(f32::INFINITY)).changed();
            });
            ui.add_space(8.0);
            theme::card(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    theme::seccion(ui, p, &format!("Programas ({})", self.cfg.contactos.len()));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if ui.button("Importar CSV/Excel…").on_hover_text("Columnas Nombre y Mail (como el original)").clicked() {
                            importar = true;
                        }
                        if ui.button("Exportar…").clicked() {
                            exportar = true;
                        }
                        if ui
                            .button("Reimportar contactos desde Flow Python")
                            .on_hover_text("Vuelve a leer contactos.json y configuracion.json de Flow Python sin sobrescribir contactos locales")
                            .clicked()
                        {
                            reimportar = true;
                        }
                        ui.add(egui::TextEdit::singleline(&mut self.filtro_contactos).hint_text("Buscar").desired_width(180.0));
                    });
                });
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.nuevo_prog).hint_text("Nombre del programa (como en DERIVACION)").desired_width(260.0));
                    ui.add(egui::TextEdit::singleline(&mut self.nuevo_mail).hint_text("correo@example.invalid").desired_width(220.0));
                    ui.add(egui::TextEdit::singleline(&mut self.nuevo_alias).hint_text("Alias (separados por coma)").desired_width(180.0));
                    if theme::boton(ui, p, Icono::Mas, "Agregar", theme::Estilo::Secundario).clicked() && !self.nuevo_prog.trim().is_empty() {
                        let alias: Vec<String> = self.nuevo_alias.split(',').map(str::to_string).collect();
                        match crate::personalizar::guardar_contacto(&self.cfg, &self.nuevo_prog, &self.nuevo_mail, &alias, None) {
                            Ok(c) => {
                                self.cfg = c;
                                self.nuevo_prog.clear();
                                self.nuevo_mail.clear();
                                self.nuevo_alias.clear();
                                self.contacto_buf.clear();
                                self.contactos_pendientes.clear();
                                guardar = true;
                            }
                            Err(e) => self.aviso(e, true),
                        }
                    }
                });
                if !faltan.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("Sin contacto en el trabajo abierto:").color(p.amber).size(12.5));
                        for f in faltan.iter().take(12) {
                            if ui.small_button(f).on_hover_text("Usar este nombre").clicked() {
                                self.nuevo_prog = f.clone();
                            }
                        }
                    });
                }
                ui.add_space(4.0);
                let q = clave(&self.filtro_contactos);
                let mut borrar = None;
                let mut cambio: Option<(String, String, String)> = None;
                let filas: Vec<(String, String)> = self.cfg.contactos.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
                ui.label(RichText::new("Los alias son otros nombres con los que aparece el programa en DERIVACION; usan los mismos correos.").size(12.0).color(p.muted));
                egui::Grid::new("progs").striped(true).num_columns(4).spacing([10.0, 4.0]).show(ui, |ui| {
                    for (k, v) in filas {
                        if !q.is_empty() && !clave(&k).contains(&q) && !clave(&v).contains(&q) {
                            continue;
                        }
                        let alias_actuales = crate::personalizar::alias_de(&self.cfg, &k).join(", ");
                        let buf = self.contacto_buf.entry(k.clone()).or_insert_with(|| (v.clone(), alias_actuales));
                        ui.label(k.as_str());
                        let a = ui.add(egui::TextEdit::singleline(&mut buf.0).id_source(("contacto", &k)).desired_width(300.0));
                        let b = ui.add(egui::TextEdit::singleline(&mut buf.1).id_source(("alias", &k)).hint_text("alias, separados por coma").desired_width(200.0));
                        if a.changed() || b.changed() { self.contactos_pendientes.insert(k.clone()); }
                        if (a.lost_focus() || b.lost_focus()) && self.contactos_pendientes.contains(&k) {
                            cambio = Some((k.clone(), buf.0.clone(), buf.1.clone()));
                        }
                        if theme::boton_icono(ui, p, Icono::Basura, "Eliminar contacto").clicked() {
                            borrar = Some(k.clone());
                        }
                        ui.end_row();
                    }
                });
                if let Some((nombre, correo, alias)) = cambio {
                    let alias: Vec<String> = alias.split(',').map(str::to_string).collect();
                    match crate::personalizar::guardar_contacto(&self.cfg, &nombre, &correo, &alias, Some(&nombre)) {
                        Ok(c) => {
                            self.contactos_pendientes.remove(&nombre);
                            if c.contactos != self.cfg.contactos || c.aliases != self.cfg.aliases {
                                self.cfg = c;
                                guardar = true;
                            }
                        }
                        Err(e) => {
                            self.aviso(e, true);
                        }
                    }
                }
                if let Some(k) = borrar {
                    self.cfg.contactos.remove(&k);
                    self.cfg.aliases.retain(|_, d| *d != k);
                    self.contacto_buf.remove(&k);
                    self.contactos_pendientes.remove(&k);
                    guardar = true;
                }
            });
        });
        if importar {
            self.importar_contactos();
        }
        if exportar {
            self.exportar_contactos();
        }
        if reimportar {
            let n = self.cfg.reimportar_contactos_python();
            self.contacto_buf.clear();
            self.contactos_pendientes.clear();
            self.guardar_cfg();
            self.aviso(
                if n > 0 {
                    format!("Se incorporaron {n} contactos o alias desde Flow Python (sin sobrescribir los locales).")
                } else {
                    "No se encontraron contactos nuevos para incorporar desde Flow Python.".to_string()
                },
                false,
            );
        }
        if guardar {
            self.marcar_cfg_sucia();
        }
    }

    fn guardar_manual(&mut self) {
        if let Err(e) = self.manual.guardar() {
            self.manual_estado = Some(Err(format!("No se pudo guardar lo que escribiste: {e}")));
        }
    }

    /// Bloques favoritos: guardar el texto actual o insertar uno completando sus variables.
    fn favoritos_manual(&mut self, ui: &mut egui::Ui, p: &Pal, cuerpo_word: bool) {
        if ui.small_button("Recargar favoritos").clicked() { self.favoritos_cache = None; }
        let favoritos = self.favoritos_cache.get_or_insert_with(crate::manual::favoritos).clone();
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.nombre_favorito).hint_text("Nombre del bloque").desired_width(160.0));
            if ui.button("Guardar texto como favorito").clicked() {
                let texto = if cuerpo_word { self.manual.cuerpo_word.clone() } else { self.manual.cuerpo.clone() };
                self.manual_estado = Some(crate::manual::guardar_favorito(&self.nombre_favorito, &texto).map(|()| "Bloque favorito guardado.".to_string()));
                self.favoritos_cache = None;
            }
            if !favoritos.is_empty() {
                egui::ComboBox::from_id_salt(("favorito", cuerpo_word)).selected_text(if self.favorito_elegido.is_empty() { "Insertar favorito…" } else { self.favorito_elegido.as_str() }).show_ui(ui, |ui| {
                    for k in favoritos.keys() {
                        ui.selectable_value(&mut self.favorito_elegido, k.clone(), k);
                    }
                });
            }
        });
        if let Some(bloque) = favoritos.get(&self.favorito_elegido) {
            let variables = crate::manual::variables_bloque(bloque).unwrap_or_default();
            ui.horizontal_wrapped(|ui| {
                for v in &variables {
                    ui.label(RichText::new(v).color(p.muted));
                    ui.add(egui::TextEdit::singleline(self.valores_favorito.entry(v.clone()).or_default()).desired_width(120.0));
                }
                if ui.button("Insertar").clicked() {
                    match crate::manual::render_bloque(bloque, &self.valores_favorito) {
                        Ok(t) => {
                            let destino = if cuerpo_word { &mut self.manual.cuerpo_word } else { &mut self.manual.cuerpo };
                            destino.push_str(&t);
                            self.guardar_manual();
                        }
                        Err(e) => self.manual_estado = Some(Err(e)),
                    }
                }
            });
        }
    }

    fn estado_manual(&self, ui: &mut egui::Ui, p: &Pal) {
        match &self.manual_estado {
            Some(Ok(t)) => {
                ui.label(RichText::new(t).color(p.green));
            }
            Some(Err(e)) => {
                ui.label(RichText::new(e).color(p.red));
            }
            None => {}
        }
    }

    /// Correo libre sin Excel: destinatarios, texto y adjuntos; pasa por el mismo camino de guardado que los demás borradores.
    fn correo_manual(&mut self, ui: &mut egui::Ui, p: &Pal) {
        egui::CollapsingHeader::new("Correo manual (no necesita un Excel)").id_salt("correo manual").show(ui, |ui| {
            let mut cambio = false;
            egui::Grid::new("correo manual grid").num_columns(2).spacing([10.0, 4.0]).show(ui, |ui| {
                for (etiqueta, campo) in [("Para", &mut self.manual.para), ("CC", &mut self.manual.cc), ("Asunto", &mut self.manual.asunto)] {
                    ui.label(etiqueta);
                    cambio |= ui.add(egui::TextEdit::singleline(campo).desired_width(f32::INFINITY)).changed();
                    ui.end_row();
                }
            });
            cambio |= ui.add(egui::TextEdit::multiline(&mut self.manual.cuerpo).desired_rows(6).desired_width(f32::INFINITY)).changed();
            ui.horizontal_wrapped(|ui| {
                if ui.button("Adjuntar…").clicked() {
                    if let Some(archivos) = rfd::FileDialog::new().pick_files() {
                        for a in archivos {
                            let a = a.display().to_string();
                            if !self.manual.adjuntos.contains(&a) {
                                self.manual.adjuntos.push(a);
                                cambio = true;
                            }
                        }
                    }
                }
                if !self.manual.adjuntos.is_empty() && ui.button("Quitar adjuntos").clicked() {
                    self.manual.adjuntos.clear();
                    cambio = true;
                }
                for a in &self.manual.adjuntos {
                    ui.label(RichText::new(std::path::Path::new(a).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default()).color(p.muted).size(12.0));
                }
            });
            self.favoritos_manual(ui, p, false);
            if theme::primary(ui, p, "Preparar borrador").on_hover_text("Agrega el correo a la lista de borradores; se guarda con «Guardar borradores» (CC fijo, sin enviar)").clicked() {
                match crate::manual::borrador_manual(&self.manual) {
                    Ok(b) => {
                        self.borradores.push(b);
                        self.marcar_sucio();
                        self.bsel = Some(self.borradores.len() - 1);
                        self.manual_estado = Some(Ok("Borrador preparado: revísalo abajo y guárdalo.".into()));
                    }
                    Err(e) => self.manual_estado = Some(Err(e)),
                }
            }
            self.estado_manual(ui, p);
            if cambio {
                self.guardar_manual();
            }
        });
    }

    /// Word libre o con una matriz `{{CAMPO}}`, sin Excel.
    fn word_manual(&mut self, ui: &mut egui::Ui, p: &Pal) {
        egui::CollapsingHeader::new("Word manual · libre o con matriz").id_salt("word manual").show(ui, |ui| {
            let mut cambio = false;
            let matriz = self.manual.matriz.clone();
            if !matriz.is_empty() && ui.small_button("Recargar campos de la matriz").clicked() { self.matriz_cache = None; }
            if self.matriz_cache.as_ref().is_none_or(|(ruta, _)| ruta != &matriz) {
                let campos = if matriz.is_empty() { Vec::new() } else {
                    std::fs::read(&matriz).map_err(|e| e.to_string()).and_then(|b| crate::manual::variables_matriz(&b)).map(|v| v.into_iter().collect()).unwrap_or_default()
                };
                self.matriz_cache = Some((matriz.clone(), campos));
            }
            let campos = self.matriz_cache.as_ref().map(|(_, campos)| campos.clone()).unwrap_or_default();
            ui.horizontal(|ui| {
                ui.label("Título");
                cambio |= ui.add(egui::TextEdit::singleline(&mut self.manual.titulo_word).desired_width(f32::INFINITY)).changed();
            });
            ui.add_enabled_ui(matriz.is_empty(), |ui| {
                cambio |= ui.add(egui::TextEdit::multiline(&mut self.manual.cuerpo_word).desired_rows(6).desired_width(f32::INFINITY)).changed();
            });
            ui.horizontal_wrapped(|ui| {
                if ui.button("Elegir matriz…").clicked() {
                    if let Some(m) = rfd::FileDialog::new().add_filter("Matriz Word", &["docx"]).pick_file() {
                        self.manual.matriz = m.display().to_string();
                        self.matriz_cache = None;
                        cambio = true;
                    }
                }
                if !matriz.is_empty() && ui.button("Usar texto libre").clicked() {
                    self.manual.matriz.clear();
                    self.matriz_cache = None;
                    self.manual.valores.clear();
                    cambio = true;
                }
                if !matriz.is_empty() {
                    ui.label(RichText::new(format!("Matriz: {} · {} campos. El texto libre solo se usa sin matriz.", std::path::Path::new(&matriz).file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(), campos.len())).color(p.muted).size(12.0));
                }
            });
            for k in &campos {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(k).monospace());
                    cambio |= ui.add(egui::TextEdit::singleline(self.manual.valores.entry(k.clone()).or_default()).desired_width(320.0)).changed();
                });
            }
            if matriz.is_empty() {
                self.favoritos_manual(ui, p, true);
            }
            if theme::primary(ui, p, "Generar Word").clicked() {
                if let Some(dir) = self.carpeta_productos() {
                    let destino = crate::manual::ruta_word(&dir);
                    let m = (!matriz.is_empty()).then(|| std::path::PathBuf::from(&matriz));
                    let titulo = self.manual.titulo_word.clone(); let cuerpo = self.manual.cuerpo_word.clone(); let valores = self.manual.valores.clone();
                    self.iniciar_producto(ui.ctx(), "Generando Word manual…", move |op, _| {
                        match crate::manual::generar_word(&destino, &titulo, &cuerpo, m.as_deref(), &valores) {
                            Ok(r) => { op.manual_estado = Some(Ok(format!("Word generado: {}", r.display()))); op.registrar(r, "Word manual"); }
                            Err(e) => op.manual_estado = Some(Err(e)),
                        }
                    });
                }
            }
            self.estado_manual(ui, p);
            if cambio {
                self.guardar_manual();
            }
        });
    }

    /// Plantillas de correo: elegir, editar con el selector de variables, duplicar, archivar y restaurar.
    fn editor_plantillas(&mut self, ui: &mut egui::Ui, p: &Pal) {
        if !self.cfg.plantillas.contains_key(&self.plantilla_sel) {
            self.plantilla_sel = self.cfg.plantillas.keys().next().cloned().unwrap_or_default();
            self.plantilla_edicion = None;
        }
        if self.plantilla_edicion.as_ref().is_none_or(|(k, _)| *k != self.plantilla_sel) {
            self.plantilla_edicion = self.cfg.plantillas.get(&self.plantilla_sel).map(|t| (self.plantilla_sel.clone(), t.clone()));
        }
        let etiqueta = |k: &String, t: &config::PlantillaCorreo| format!("{}{}", t.nombre, if t.archivada { " (archivada)" } else { "" }) + &format!("  [{k}]");
        let actual = self.cfg.plantillas.get(&self.plantilla_sel).map(|t| etiqueta(&self.plantilla_sel, t)).unwrap_or_default();
        let mut elegida = None;
        egui::ComboBox::from_id_salt("plantilla correo").width(420.0).selected_text(actual).show_ui(ui, |ui| {
            for (k, t) in &self.cfg.plantillas {
                if ui.selectable_label(*k == self.plantilla_sel, etiqueta(k, t)).clicked() {
                    elegida = Some(k.clone());
                }
            }
        });
        if let Some(k) = elegida {
            self.plantilla_sel = k;
            self.plantilla_error = None;
            return;
        }
        let Some((clave, edicion)) = self.plantilla_edicion.as_mut() else { return };
        ui.horizontal(|ui| {
            ui.label("Nombre");
            ui.add(egui::TextEdit::singleline(&mut edicion.nombre).desired_width(360.0));
        });
        ui.horizontal(|ui| {
            ui.label("Asunto");
            ui.add(egui::TextEdit::singleline(&mut edicion.asunto).desired_width(f32::INFINITY));
        });
        ui.add(egui::TextEdit::multiline(&mut edicion.cuerpo).desired_rows(6).desired_width(f32::INFINITY));
        let (mut guardar_p, mut duplicar, mut archivar, mut restaurar) = (false, false, false, false);
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("variable correo").selected_text("Insertar variable…").show_ui(ui, |ui| {
                for v in crate::personalizar::VARIABLES {
                    if ui.selectable_label(false, format!("{{{v}}}")).clicked() {
                        edicion.cuerpo.push_str(&format!("{{{v}}}"));
                    }
                }
            });
            guardar_p = theme::primary(ui, p, "Guardar plantilla").clicked();
            duplicar = ui.button("Duplicar").clicked();
            archivar = ui.button(if edicion.archivada { "Desarchivar" } else { "Archivar" }).clicked();
            restaurar = theme::boton(ui, p, Icono::Deshacer, "Restaurar versión anterior", theme::Estilo::Secundario).clicked();
        });
        ui.label(RichText::new("Variables: solo las del selector, sin formatos. Una copia sirve para «Gestión particular».").size(12.0).color(p.muted));
        let (clave, edicion) = (clave.clone(), edicion.clone());
        let resultado = if guardar_p {
            Some(crate::personalizar::guardar_plantilla(&self.cfg, &clave, edicion).map(|c| (c, clave.clone(), "Plantilla guardada.")))
        } else if duplicar {
            Some(crate::personalizar::duplicar_plantilla(&self.cfg, &clave, &format!("{} · copia", edicion.nombre)).map(|(c, k)| (c, k, "Plantilla duplicada.")))
        } else if archivar {
            Some(crate::personalizar::archivar_plantilla(&self.cfg, &clave, !edicion.archivada).map(|c| (c, clave.clone(), "Plantilla actualizada.")))
        } else if restaurar {
            Some(crate::personalizar::restaurar_plantilla(&self.cfg, &clave).map(|c| (c, clave.clone(), "Plantilla restaurada.")))
        } else {
            None
        };
        match resultado {
            Some(Ok((c, k, mensaje))) => {
                self.cfg = c;
                self.plantilla_sel = k;
                self.plantilla_edicion = None;
                self.plantilla_error = None;
                self.guardar_cfg();
                self.aviso(mensaje, false);
            }
            Some(Err(e)) => self.plantilla_error = Some(e),
            None => {}
        }
        if let Some(e) = &self.plantilla_error {
            ui.label(RichText::new(e).color(p.red));
        }
    }

    fn importar_contactos(&mut self) {
        let Some(pth) = rfd::FileDialog::new().add_filter("Contactos", &["xlsx", "xls", "csv", "txt", "json"]).pick_file() else { return };
        let bytes = match std::fs::read(&pth) {
            Ok(b) => b,
            Err(e) => return self.aviso(format!("No se pudo leer el archivo: {e}"), true),
        };
        let extension = pth.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
        match crate::personalizar::importar_contactos_archivo(&self.cfg, &extension, &bytes) {
            Err(e) => self.aviso(e, true),
            Ok(r) => {
                self.cfg = r.cfg;
                self.guardar_cfg();
                let mut mensaje = format!("Catastro incorporado: {} contactos disponibles.", self.cfg.contactos.len());
                if !r.conflictos.is_empty() {
                    mensaje += &format!(" No se sustituyeron coincidencias conflictivas: {}.", r.conflictos.join(", "));
                }
                self.aviso(mensaje, !r.conflictos.is_empty());
            }
        }
    }

    fn exportar_contactos(&mut self) {
        let Some(pth) = rfd::FileDialog::new().set_file_name("contactos.csv").save_file() else { return };
        let mut s = String::from("Nombre;Mail\n");
        for (k, t) in &self.cfg.tribunales {
            s += &format!("Tribunal: {k};{}\n", t.para);
        }
        for (k, v) in &self.cfg.contactos {
            s += &format!("{k};{v}\n");
        }
        match std::fs::write(&pth, s) {
            Ok(_) => self.aviso(format!("Contactos exportados: {}", pth.display()), false),
            Err(e) => self.aviso(e.to_string(), true),
        }
    }

    // ── Anonimizador ─────────────────────────────────────────────────────────

    fn v_anon(&mut self, ui: &mut egui::Ui, p: &Pal) {
        crate::arte::con_ilustracion(ui, p, crate::arte::Arte::Sello, 160.0, |ui| {
            theme::cabecera(ui, p, None, "Anonimizador", "Copias con identidades ficticias de los archivos del Descargador o del Asistente.");
            ui.horizontal_wrapped(|ui| {
                theme::shield_badge(ui, p.green, Icono::Escudo, "100% local · Original intacto · Nada sale del equipo", p.dark);
            });
        });
        ui.add_space(6.0);
        let mut ejecutar = false;
        let mut agregar = false;
        let mut elegir_salida = false;
        egui::ScrollArea::vertical().id_salt("anon").show(ui, |ui| {
            theme::card(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    if theme::boton(ui, p, Icono::Mas, "Agregar archivos…", theme::Estilo::Primario).clicked() {
                        agregar = true;
                    }
                    if !self.anon_files.is_empty() && ui.button("Quitar todos").clicked() {
                        self.anon_files.clear();
                    }
                    ui.label(RichText::new("o arrastra archivos a la ventana · Excel, CSV, HTML/XML de SITFA, TXT, JSON, DOCX, ZIP").color(p.muted).size(12.5));
                });
                let mut quitar = None;
                for (i, f) in self.anon_files.iter().enumerate() {
                    ui.horizontal(|ui| {
                        crate::iconos::icono(ui, Icono::Documento, 16.0, p.muted);
                        ui.label(f.display().to_string());
                        if theme::boton_icono(ui, p, Icono::Quitar, "Quitar archivo").clicked() {
                            quitar = Some(i);
                        }
                    });
                }
                if let Some(i) = quitar {
                    self.anon_files.remove(i);
                }
            });
            ui.add_space(8.0);
            theme::card(p).show(ui, |ui| {
                ui.set_width(ui.available_width());
                theme::seccion(ui, p, "Opciones");
                ui.horizontal(|ui| {
                    ui.radio_value(&mut self.anon_opts.modo, anon::Modo::Estricto, "Estricto")
                        .on_hover_text("Todo texto libre y toda columna desconocida se reemplazan por [texto omitido]");
                    ui.radio_value(&mut self.anon_opts.modo, anon::Modo::Conservador, "Conservador")
                        .on_hover_text("Conserva observaciones sustituyendo identidades conocidas; revisa cada texto");
                });
                egui::Grid::new("aop").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                    ui.label("Semilla (opcional)");
                    ui.add(egui::TextEdit::singleline(&mut self.anon_opts.semilla).hint_text("misma frase = mismas personas ficticias entre ejecuciones").desired_width(360.0));
                    ui.end_row();
                    ui.label("Desplazar fechas (días)");
                    ui.add(egui::DragValue::new(&mut self.anon_opts.desplazar_dias).range(-3650..=3650));
                    ui.end_row();
                    ui.label("Nacimientos al 1 de enero");
                    ui.checkbox(&mut self.anon_opts.generalizar_nacimiento, "");
                    ui.end_row();
                    ui.label("Carpeta de salida");
                    ui.horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.anon_out).hint_text("nueva carpeta junto al primer archivo").desired_width(300.0));
                        if ui.button("Elegir…").clicked() {
                            elegir_salida = true;
                        }
                    });
                    ui.end_row();
                });
                ui.add_space(6.0);
                if ui.add_enabled_ui(!self.anon_files.is_empty(), |ui| theme::boton(ui, p, Icono::Anonimizador, "Crear copias anonimizadas", theme::Estilo::Primario)).inner.clicked() {
                    ejecutar = true;
                }
            });
            if let Some(inf) = &self.anon_inf {
                ui.add_space(8.0);
                theme::card(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    theme::seccion(ui, p, "Resultado");
                    for c in &inf.creados {
                        ui.horizontal(|ui| {
                            crate::iconos::icono(ui, Icono::Visto, 16.0, p.green);
                            ui.label(c.display().to_string());
                            if ui.small_button("Abrir carpeta").clicked() {
                                if let Some(d) = c.parent() {
                                    abrir_en_sistema(d);
                                }
                            }
                        });
                    }
                    for e in &inf.errores {
                        theme::etiqueta(ui, Icono::Quitar, e, p.red, 13.0);
                    }
                    for a in &inf.advertencias {
                        theme::etiqueta(ui, Icono::Alerta, a, p.amber, 13.0);
                    }
                });
            }
        });
        if agregar {
            if let Some(f) = rfd::FileDialog::new()
                .add_filter("Admitidos", &["xlsx", "xlsm", "xls", "csv", "tsv", "html", "htm", "xml", "txt", "md", "log", "json", "jsonl", "ics", "docx", "zip"])
                .pick_files()
            {
                self.anon_files.extend(f);
            }
        }
        if elegir_salida {
            if let Some(d) = rfd::FileDialog::new().pick_folder() {
                self.anon_out = d.display().to_string();
            }
        }
        if ejecutar {
            let out = if self.anon_out.trim().is_empty() {
                let base = self.anon_files[0].parent().map(|d| d.to_path_buf()).unwrap_or_else(|| PathBuf::from("."));
                base.join(format!("anonimizado_{}", chrono::Local::now().format("%Y%m%d_%H%M%S")))
            } else {
                PathBuf::from(self.anon_out.trim())
            };
            let archivos = self.anon_files.clone(); let opciones = self.anon_opts.clone();
            self.iniciar_producto(ui.ctx(), "Creando copias anonimizadas…", move |op, _| {
                let t0 = Instant::now();
                let inf = anon::ejecutar(&archivos, &out, &opciones);
                for c in inf.creados.clone() { op.registrar(c, "Copia anonimizada"); }
                op.aviso(format!("{} copias creadas en {} ms.", inf.creados.len(), t0.elapsed().as_millis()), !inf.errores.is_empty());
                op.anon_inf = Some(inf);
            });
        }
    }

    // ── Ajustes ──────────────────────────────────────────────────────────────

    fn v_ajustes(&mut self, ui: &mut egui::Ui, p: &Pal) {
        theme::titulo(ui, p, "Ajustes", "Umbrales y textos de las reglas. Los cambios se aplican al volver a analizar; los valores base son los del original.");
        let mut guardar = false;
        let mut reanalizar = false;
        ui.horizontal_wrapped(|ui| {
            for (i, titulo) in ["Reglas y Umbrales", "Textos y Plantillas", "Outlook y Carpetas", "Actualizaciones y Diagnóstico"].iter().enumerate() {
                theme::segmented_tab(ui, &mut self.ajustes_tab, i, titulo, p);
            }
        });
        ui.add_space(6.0);
        egui::ScrollArea::vertical().id_salt(("aj", self.ajustes_tab)).show(ui, |ui| {
            if self.ajustes_tab == 0 {
                theme::card(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    theme::seccion(ui, p, "Apariencia");
                    ui.horizontal_wrapped(|ui| {
                        if ui.checkbox(&mut self.cfg.tema_oscuro, "Tema oscuro").changed() {
                            guardar = true;
                        }
                        if ui.checkbox(&mut self.cfg.reducir_movimiento, "Reducir movimiento").on_hover_text("Sin transiciones al abrir paneles, desplegables y resaltados").changed() {
                            guardar = true;
                        }
                    });
                });
                ui.add_space(8.0);
                theme::card(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    theme::seccion(ui, p, "Redacción");
                    if ui
                        .checkbox(&mut self.cfg.redaccion_registro, "Redacción del registro mensual")
                        .on_hover_text("Decisiones del 20-nov-2026: sin el próximo informe cuando la medida está por vencer y nombres de programa como en el registro. Desmarcado: textos de Flow Python.")
                        .changed()
                    {
                        guardar = true;
                        reanalizar = true;
                    }
                    ui.add_enabled_ui(self.cfg.redaccion_registro, |ui| {
                        if ui
                            .checkbox(&mut self.cfg.reglas_obs_dic2026, "Reglas OBS del 18-dic-2026 (64 decisiones)")
                            .on_hover_text("Proyección de ingreso con correo, constancia SIS de ingreso efectivo, prórroga con término, último ciclo de búsqueda, una sola «Se hace presente que» y demás decisiones del 18-dic-2026. Desmarcado: redacción del 20-nov.")
                            .changed()
                        {
                            guardar = true;
                            reanalizar = true;
                        }
                    });
                });
                ui.add_space(8.0);
                theme::card(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    theme::seccion(ui, p, "Umbrales (días)");
                    ui.add(egui::TextEdit::singleline(&mut self.filtro_umbrales).hint_text("Buscar parámetro…").desired_width(f32::INFINITY));
                    // `_filter_config_parameters`: coincidencia normalizada con la etiqueta o la clave.
                    let consulta = normalizar(&self.filtro_umbrales);
                    egui::Grid::new("umb").num_columns(3).spacing([10.0, 5.0]).striped(true).show(ui, |ui| {
                        for (k, base, label) in UMBRALES.into_iter().chain(config::UMBRALES_REGISTRO) {
                            if !consulta.is_empty() && !normalizar(&format!("{label} {k}")).contains(&consulta) {
                                continue;
                            }
                            let v = self.cfg.umbrales.entry(k.to_string()).or_insert(base);
                            ui.label(label);
                            if ui.add(egui::DragValue::new(v).range(0..=999)).changed() {
                                guardar = true;
                            }
                            if *v != base {
                                if theme::boton(ui, p, Icono::Deshacer, &base.to_string(), theme::Estilo::Secundario).on_hover_text("Volver al valor base").clicked() {
                                    *v = base;
                                    guardar = true;
                                }
                            } else {
                                ui.label("");
                            }
                            ui.end_row();
                        }
                    });
                    if self.cfg.umbral("proyecto_tome") < self.cfg.umbral("espera_tome") {
                        ui.label(RichText::new("El proyecto de Tomé no puede ir antes que su correo.").color(p.amber));
                    }
                    ui.add_space(6.0);
                    if ui.button("Aplicar a la nómina abierta").clicked() {
                        reanalizar = true;
                    }
                });
            }
            if self.ajustes_tab == 1 {
                theme::card(p).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    theme::seccion(ui, p, "Textos de las observaciones");
                    egui::ComboBox::from_id_salt("txt").width(380.0).selected_text(self.texto_sel.clone()).show_ui(ui, |ui| {
                        for &(k, _) in config::TEXTOS.iter().chain(&config::TEXTOS_CORREO).chain(&config::TEXTOS_REGISTRO) {
                            let marca = if self.cfg.textos.contains_key(k) { " (editado)" } else { "" };
                            ui.selectable_value(&mut self.texto_sel, k.to_string(), format!("{k}{marca}"));
                        }
                    });
                    let k = self.texto_sel.clone();
                    let mut t = self.cfg.texto(&k);
                    if ui.add(egui::TextEdit::multiline(&mut t).desired_rows(5).desired_width(f32::INFINITY)).changed() {
                        if t == config::texto_base(&k) {
                            self.cfg.textos.remove(&k);
                        } else {
                            self.cfg.textos.insert(k.clone(), t);
                        }
                        guardar = true;
                    }
                    ui.horizontal(|ui| {
                        let mut activa = !self.cfg.desactivadas.contains(&k);
                        if ui.checkbox(&mut activa, "Regla activa").changed() {
                            if activa {
                                self.cfg.desactivadas.remove(&k);
                            } else {
                                self.cfg.desactivadas.insert(k.clone());
                            }
                            guardar = true;
                        }
                        if self.cfg.textos.contains_key(&k) && theme::boton(ui, p, Icono::Deshacer, "Texto base", theme::Estilo::Secundario).clicked() {
                            self.cfg.textos.remove(&k);
                            guardar = true;
                        }
                    });
                    ui.label(RichText::new("Las variables entre llaves ({PROGRAMA}, {FECHA_VENCIMIENTO}…) se completan solas.").size(12.0).color(p.muted));
                    let previa = crate::motor::vista_previa_ficticia(&self.cfg.texto(&k));
                    if !previa.is_empty() {
                        ui.label(RichText::new(format!("Vista previa con datos ficticios: {previa}")).size(12.0).italics());
                    }
                    self.editor_plantillas(ui, p);
                });
            }
            if self.ajustes_tab == 2 {
                // U12 (D14): las carpetas donde Flow deja lo que produce, visibles y persistentes en un solo lugar.
                theme::card(p).show(ui, |ui| {
                    theme::seccion(ui, p, "Carpetas");
                    let destino = self.descargador.destino();
                    let productos = self.cfg.carpeta_productos.clone();
                    let mut cambiar_destino = false;
                    let mut cambiar_productos = false;
                    egui::Grid::new("carpetas").num_columns(4).spacing([10.0, 6.0]).show(ui, |ui| {
                        for (etiqueta, ruta, cambiar) in [
                            ("Descargador (descargas y paquetes)", &destino, &mut cambiar_destino),
                            ("Productos (Excel, Word, correos)", &productos, &mut cambiar_productos),
                        ] {
                            ui.label(RichText::new(etiqueta).color(p.muted));
                            ui.label(RichText::new(if ruta.trim().is_empty() { "(sin elegir)" } else { ruta.as_str() }).monospace());
                            if ui.add_enabled(!ruta.trim().is_empty(), egui::Button::new("Abrir")).clicked() {
                                abrir_en_sistema(std::path::Path::new(ruta.trim()));
                            }
                            *cambiar = ui.button("Cambiar…").clicked();
                            ui.end_row();
                        }
                    });
                    ui.label(RichText::new("Se guardan al elegirlas. No se mueven archivos: un lote anterior se retoma en su propia carpeta.").color(p.muted).size(12.0));
                    if cambiar_destino {
                        if let Some(d) = rfd::FileDialog::new().set_title("Carpeta de destino de descargas y paquetes").pick_folder() {
                            match self.descargador.cambiar_destino(d.display().to_string()) {
                                Some(e) => self.aviso(e, true),
                                None => self.aviso(format!("Carpeta del Descargador: {}", d.display()), false),
                            }
                        }
                    }
                    if cambiar_productos {
                        if let Some(d) = rfd::FileDialog::new().set_title("Carpeta donde dejar los productos").pick_folder() {
                            match flow_rust::descargador::preferencias::comprobar_escritura(&d) {
                                Ok(()) => {
                                    self.cfg.carpeta_productos = d.display().to_string();
                                    self.guardar_cfg();
                                    self.aviso(format!("Carpeta de productos: {}", d.display()), false);
                                }
                                Err(e) => self.aviso(e, true),
                            }
                        }
                    }
                });
                ui.add_space(8.0);
                theme::card(p).show(ui, |ui| {
                    theme::seccion(ui, p, "Correos");
                    ui.horizontal(|ui| {
                        ui.label("Período (reporte de proyectos)");
                        guardar |= ui.add(egui::TextEdit::singleline(&mut self.cfg.periodo).desired_width(220.0)).changed();
                    });
                    guardar |= ui.checkbox(&mut self.cfg.metricas_locales, "Guardar métricas locales (solo conteos y fechas de cada ciclo, nunca datos de casos)").changed();
                    ui.horizontal(|ui| {
                        ui.label("Cuenta de Outlook");
                        guardar |= ui
                            .add(egui::TextEdit::singleline(&mut self.cfg.cuenta_outlook).hint_text("dirección o nombre exactos; vacío: la predeterminada").desired_width(340.0))
                            .changed();
                    });
                    ui.horizontal(|ui| {
                        if ui.button("Guardar un borrador de prueba en Outlook").on_hover_text("Crea un borrador sintético sin datos de causas con CC fijo en la carpeta Borradores de Outlook (usa Save(), nunca se envía).").clicked() {
                            let cuenta = self.cfg.cuenta_outlook.trim().to_string();
                            self.iniciar_producto(ui.ctx(), "Guardando borrador de prueba…", move |op, _| {
                                op.estado_prueba = Some(crate::outlook::borrador_prueba((!cuenta.is_empty()).then_some(cuenta.as_str())));
                            });
                        }
                    });
                    if let Some(resultado) = &self.estado_borrador_prueba {
                        match resultado {
                            Ok(recibo) => {
                                ui.label(RichText::new(format!(
                                    "✓ Borrador guardado («Flow Rust · borrador de prueba») con CC ucc_concepcion@pjud.cl (ID {}…). Revisa en Borradores de Outlook y elimínalo manualmente.",
                                    &recibo.entry_id[..recibo.entry_id.len().min(12)]
                                )).color(p.green).size(12.5));
                            }
                            Err(crate::outlook::ErrorOutlook::Incierto(msg)) => {
                                ui.label(RichText::new(format!(
                                    "Estado incierto: {msg}. El borrador pudo haberse guardado sin confirmación suficiente; revisa en Borradores de Outlook antes de intentar de nuevo.",
                                )).color(p.amber).size(12.5));
                            }
                            Err(e) => {
                                theme::etiqueta(ui, Icono::Quitar, &format!("Error al guardar el borrador de prueba: {}", e.mensaje()), p.red, 12.5);
                            }
                        }
                    }
                });
            }
            if self.ajustes_tab == 3 {
                theme::card(p).show(ui, |ui| {
                    theme::seccion(ui, p, "Actualizaciones");
                    let carpeta_act = crate::actualizacion::carpeta();
                    let actual_exe = self.view_cache.exe_actual.get_or_insert_with(|| std::env::current_exe().ok()).clone();
                    let tiene_anterior = *self.view_cache.tiene_anterior.get_or_insert_with(|| {
                        actual_exe.as_deref().and_then(crate::actualizacion::anterior).is_some()
                    });
                    ui.label(RichText::new(format!(
                        "Para actualizar sin reinstalar, deja el flow_rust.exe nuevo (y su SHA256.txt) en {}. Flow lo detecta y se actualiza con un botón; la extensión de Chrome solo cambia si cambia su código.",
                        carpeta_act.display()
                    )).color(p.muted));
                    ui.add_space(6.0);
                    ui.label(RichText::new("Carpeta adicional (por ejemplo, OneDrive)").color(p.text));
                    ui.horizontal(|ui| {
                        let texto_carpeta = if self.cfg.carpeta_actualizaciones_adicional.trim().is_empty() {
                            "(ninguna configurada)".to_string()
                        } else {
                            self.cfg.carpeta_actualizaciones_adicional.trim().to_string()
                        };
                        ui.label(RichText::new(texto_carpeta).color(p.muted));
                        if ui.button("Elegir…").on_hover_text("Elige una carpeta donde dejar flow_rust.exe y SHA256.txt, por ejemplo en OneDrive.").clicked() {
                            if let Some(d) = rfd::FileDialog::new().set_title("Carpeta adicional de actualizaciones (por ejemplo, OneDrive)").pick_folder() {
                                self.cfg.carpeta_actualizaciones_adicional = d.display().to_string();
                                self.guardar_cfg();
                                self.revisar_actualizacion(ui.ctx());
                            }
                        }
                        if !self.cfg.carpeta_actualizaciones_adicional.trim().is_empty()
                            && ui.button("Quitar").on_hover_text("Quita la carpeta adicional de actualizaciones.").clicked()
                        {
                            self.cfg.carpeta_actualizaciones_adicional.clear();
                            self.guardar_cfg();
                            self.revisar_actualizacion(ui.ctx());
                        }
                    });
                    ui.add_space(4.0);
                    if ui.button("Mostrar la huella del programa en uso").on_hover_text("Lee el ejecutable una vez para calcular su SHA-256; sirve para comparar con SHA256.txt de la entrega.").clicked() {
                        self.huella_programa = actual_exe.as_deref().and_then(|e| crate::actualizacion::huella(e).ok());
                    }
                    if let Some(huella) = &self.huella_programa {
                        ui.label(RichText::new(format!("Programa en uso: huella {}", &huella[..huella.len().min(16)])).color(p.muted).size(12.5));
                    }
                    // D12: identidad ordenable del programa en uso y entregas que no se anuncian.
                    let propia = crate::actualizacion::identidad_propia();
                    ui.label(RichText::new(if propia.secuencia > 0 {
                        format!("Compilación {} · canal {} · commit {}{}", propia.secuencia, propia.canal, &propia.commit[..propia.commit.len().min(7)], if propia.release { "" } else { " · Debug" })
                    } else {
                        "Compilación local (sin secuencia): no ordena entregas.".to_string()
                    }).color(p.muted).size(12.5));
                    let mut aplicar_ignorada = false;
                    if let Some(ign) = self.actualizacion.as_ref().and_then(|n| n.ignorada.clone().map(|m| (m, n.commit.clone(), n.firma_sin_verificar))) {
                        ui.label(RichText::new(format!(
                            "En la carpeta hay una entrega que no se ofrece: {}{}{}",
                            ign.0,
                            if ign.1.is_empty() { String::new() } else { format!(" Commit {}.", &ign.1[..ign.1.len().min(7)]) },
                            if ign.2 { " Firma presente, sin verificación criptográfica." } else { "" }
                        )).color(p.amber).size(12.5));
                        aplicar_ignorada = ui.button("Aplicar esta entrega de todos modos…").on_hover_text("Reemplaza el programa por esa entrega (se conserva el anterior para volver atrás).").clicked();
                    }
                    let mut desarrollo = self.cfg.actualizaciones_desarrollo;
                    if ui.checkbox(&mut desarrollo, "Ofrecer también entregas de desarrollo (Debug, sin secuencia o de otro canal)").changed() {
                        self.cfg.actualizaciones_desarrollo = desarrollo;
                        self.guardar_cfg();
                        self.revisar_actualizacion(ui.ctx());
                    }
                    if aplicar_ignorada {
                        if let Some(n) = self.actualizacion.as_mut() {
                            n.ignorada = None;
                        }
                        self.actualizacion_oculta = false;
                    }
                    ui.label(RichText::new(format!(
                        "Extensiones incluidas: integral {} · lite {}.",
                        flow_rust::descargador::extension::version(flow_rust::descargador::Edicion::Integral),
                        flow_rust::descargador::extension::version(flow_rust::descargador::Edicion::Lite)
                    )).color(p.muted).size(12.5));
                    ui.horizontal(|ui| {
                        if ui.button("Buscar actualización").clicked() {
                            self.view_cache.tiene_anterior = None;
                            self.revisar_actualizacion(ui.ctx());
                        }
                        if ui.button("Abrir la carpeta de actualizaciones").clicked() {
                            let _ = std::fs::create_dir_all(&carpeta_act);
                            abrir_en_sistema(&carpeta_act);
                        }
                        if tiene_anterior
                            && ui.button("Volver a la versión anterior").on_hover_text("Intercambia este programa con la copia anterior y se reinicia.").clicked()
                        {
                            let ctx = ui.ctx().clone();
                            if let Some(e) = actual_exe.as_deref() {
                                match crate::actualizacion::volver(e) {
                                    Ok(()) => self.reiniciar_programa(&ctx, e),
                                    Err(error) => self.aviso(error, true),
                                }
                            }
                        }
                    });
                    if self.actualizacion_rx.is_some() { ui.horizontal(|ui| { ui.spinner(); ui.label("Buscando actualizaciones…"); }); }
                    else if let Some(err) = &self.actualizacion_error {
                        ui.label(RichText::new(format!("Estado de la última búsqueda: {err}")).color(p.red).size(12.5));
                    } else if let Some(p_act) = &self.actualizacion {
                        let commit_txt = if p_act.commit.is_empty() { String::new() } else { format!(" (commit {})", &p_act.commit[..p_act.commit.len().min(7)]) };
                        ui.label(RichText::new(format!("Estado de la última búsqueda: versión nueva lista para aplicar{commit_txt}.")).color(p.green).size(12.5));
                    } else {
                        ui.label(RichText::new("Estado de la última búsqueda: al día (no hay actualizaciones pendientes).").color(p.muted).size(12.5));
                    }
                    ui.add_space(10.0);
                    theme::seccion(ui, p, "Ayuda y autodiagnóstico");
                    for (nombre, texto) in crate::ayuda::SECCIONES {
                        egui::CollapsingHeader::new(nombre).id_salt(("ayuda", nombre)).show(ui, |ui| {
                            ui.label(texto);
                        });
                    }
                    ui.add_space(6.0);
                    if ui.button("Ejecutar autodiagnóstico").on_hover_text("Comprueba con datos sintéticos, en una carpeta temporal y sin red, que el paquete trae lo necesario.").clicked() {
                        self.autodiagnostico = Some(crate::autodiagnostico::ejecutar());
                    }
                    if let Some(inf) = &self.autodiagnostico {
                        for c in &inf.comprobaciones {
                            let color = if c.ok { p.green } else if c.requerida { p.red } else { p.muted };
                            ui.label(RichText::new(format!("{} · {} — {}", c.estado, c.nombre, c.detalle)).color(color));
                        }
                    }
                });
            }
            if self.ajustes_tab == 2 || self.ajustes_tab == 1 {
                theme::card(p).show(ui, |ui| {
                    theme::seccion(ui, p, "Carpetas");
                    ui.horizontal(|ui| {
                        if ui.button("Importar matrices Word (ZIP)…").on_hover_text("Un ZIP con una matriz por tribunal y tipo (por ejemplo LAJA_PC_IE.docx). Las que ya existían se respaldan.").clicked() {
                            if let Some(zip) = rfd::FileDialog::new().set_title("ZIP de matrices Word").add_filter("ZIP", &["zip"]).pick_file() {
                                match crate::personalizar::importar_matrices(&zip, &config::data_dir().join("plantillas")) {
                                    Ok(r) => {
                                        let sin = if r.sin_clasificar.is_empty() { String::new() } else { format!(" Sin clasificar: {}.", r.sin_clasificar.join(", ")) };
                                        self.aviso(format!("{} matrices importadas.{sin}", r.importadas.len()), r.importadas.is_empty());
                                    }
                                    Err(e) => self.aviso(e, true),
                                }
                            }
                        }
                        if theme::boton(ui, p, Icono::Carpeta, "Plantillas Word propias", theme::Estilo::Secundario).clicked() {
                            let d = config::data_dir().join("plantillas");
                            let _ = std::fs::create_dir_all(&d);
                            abrir_en_sistema(&d);
                        }
                        if theme::boton(ui, p, Icono::Carpeta, "Datos de Flow", theme::Estilo::Secundario).on_hover_text("Configuración y sesiones (60 días, hasta 10 anteriores)").clicked() {
                            let d = config::data_dir();
                            let _ = std::fs::create_dir_all(&d);
                            abrir_en_sistema(&d);
                        }
                    });
                });
            }
        });
        if guardar {
            self.marcar_cfg_sucia();
        }
        if reanalizar {
            self.reanalizar();
        }
    }
}

use crate::productos::plantilla_usa;

/// Marca DP2: cuadrado verde redondeado con la «F» y la onda blanca (mismo dibujo que el ícono del .exe).
fn pintar_dp2(pintor: &egui::Painter, rect: egui::Rect) {
    let k = rect.width() / 128.0;
    let a = |x: f32, y: f32| egui::pos2(rect.left() + x * k, rect.top() + y * k);
    let r = |x0: f32, y0: f32, x1: f32, y1: f32| egui::Rect::from_min_max(a(x0, y0), a(x1, y1));
    pintor.rect_filled(r(4.0, 4.0, 124.0, 124.0), 26.0 * k, Color32::from_rgb(0x00, 0x6B, 0x4F));
    for b in [r(38.0, 28.0, 56.0, 100.0), r(38.0, 28.0, 88.0, 44.0), r(56.0, 58.0, 84.0, 73.0)] {
        pintor.rect_filled(b, 0.0, Color32::WHITE);
    }
    let onda = [a(70.0, 92.0), a(76.0, 83.0), a(81.0, 83.0), a(86.0, 89.0), a(91.0, 95.0), a(96.0, 95.0), a(101.0, 86.0)];
    pintor.add(egui::Shape::line(onda.to_vec(), egui::Stroke::new(7.0 * k, Color32::WHITE)));
}

fn seccion_riel(ui: &mut egui::Ui, p: &Pal, t: &str) {
    ui.label(RichText::new(t).monospace().size(10.5).color(p.muted));
}

/// Ítem secundario del riel (informes, resguardo, preferencias) con su atajo.
fn item_riel(ui: &mut egui::Ui, p: &Pal, ico: Icono, label: &str, atajo: &str, activo: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 32.0), egui::Sense::click());
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, true, label));
    let pintor = ui.painter();
    if activo {
        pintor.rect(rect, 8.0, p.nav_active_bg, egui::Stroke::new(1.0_f32, p.border), egui::StrokeKind::Inside);
        pintor.rect_filled(egui::Rect::from_min_max(rect.left_top() + egui::vec2(1.5, 7.0), rect.left_bottom() + egui::vec2(4.0, -7.0)), 2.0, p.accent);
    } else if resp.hovered() {
        pintor.rect_filled(rect, 8.0, if p.dark { Color32::from_white_alpha(10) } else { Color32::from_black_alpha(9) });
    }
    let tinta = if activo { p.nav_active_text } else { p.nav_text };
    crate::iconos::pintar(pintor, egui::Rect::from_center_size(egui::pos2(rect.left() + 22.0, rect.center().y), egui::vec2(18.0, 18.0)), ico, tinta, 1.6);
    pintor.text(egui::pos2(rect.left() + 44.0, rect.center().y), egui::Align2::LEFT_CENTER, label, egui::FontId::proportional(13.5), tinta);
    pintor.text(egui::pos2(rect.right() - 8.0, rect.center().y), egui::Align2::RIGHT_CENTER, atajo, egui::FontId::monospace(10.0), p.muted);
    resp.on_hover_text(atajo)
}

fn texto_json(v: &serde_json::Value) -> String {
    v.as_str().map(str::to_string).unwrap_or_else(|| v.to_string())
}

pub fn abrir_en_sistema(p: &std::path::Path) {
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("explorer").arg(p).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(p).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(p).spawn();
}

#[cfg(test)]
mod pruebas_paquete {
    use super::*;

    #[test]
    fn trabajo_abre_paquete_cambia_etapa_y_conserva_el_activo_ante_error() {
        let raiz = crate::prueba_entorno::requerida("FLOW_REFERENCIA");
        let raiz = PathBuf::from(raiz);
        let mut app = App::new(None);
        app.cfg = Config::default();
        app.corte_txt = "20/11/2026".into();
        app.abrir(raiz.join("rust/crates/flow-trabajo/tests/datos/paquete_integracion.zip"));
        let trabajo = app.work.as_mut().expect("paquete de integración");
        assert_eq!(trabajo.mode(), Mode::Espera);
        assert_eq!(trabajo.registros.len(), 2);
        assert!(trabajo.headers.iter().any(|h| h == "ID_REGISTRO_CAPTURA"));
        trabajo.registros[0].editada = Some("Edición ficticia".into());
        app.abrir(raiz.join("paquete_ficticio_inexistente.zip"));
        assert_eq!(app.work.as_ref().unwrap().registros[0].observacion(), "Edición ficticia");
        app.elegir_etapa(Some(Mode::Informes));
        let trabajo = app.work.as_ref().unwrap();
        assert_eq!(trabajo.mode(), Mode::Informes);
        assert_eq!(trabajo.registros.len(), 2);
        assert_ne!(trabajo.registros[0].observacion(), "Edición ficticia");
        app.elegir_etapa(None);
        assert_eq!(app.work.as_ref().unwrap().mode(), Mode::Espera);
    }
}

/// E-S1/Propuestas del 24-nov: un paquete del Descargador sin consolidado conserva todas las columnas de sus
/// registros en Trabajo y se exporta con la estructura de `FAE_RES`.
#[cfg(test)]
mod pruebas_producto {
    use super::*;
    use base64::Engine;
    use flow_rust::descargador::paquete::{self, Opciones};
    use serde_json::Value;

    fn reconstruir(destino: &std::path::Path, archivos: &Value) {
        for (ruta, b64) in archivos.as_object().unwrap() {
            let ruta = destino.join(ruta);
            std::fs::create_dir_all(ruta.parent().unwrap()).unwrap();
            std::fs::write(ruta, base64::engine::general_purpose::STANDARD.decode(b64.as_str().unwrap()).unwrap()).unwrap();
        }
    }

    #[test]
    fn paquete_sin_consolidado_exporta_la_estructura_de_flow_python() {
        let (_candado, perfil) = crate::prueba_entorno::perfil_aislado();
        let oraculo: Value = serde_json::from_str(include_str!("../tests/datos/paquete.json")).unwrap();
        let e = oraculo["escenarios"].as_array().unwrap().iter().find(|e| e["escenario"] == "listados_dos_pestanas").unwrap();
        let base = perfil.join("producto-excel");
        let _ = std::fs::remove_dir_all(&base);
        let lote = base.join("lote").join(e["lote"]["carpeta"].as_str().unwrap());
        reconstruir(&lote, &e["lote"]["archivos"]);
        let zip = base.join("Captura.zip");
        let resultado = paquete::exportar_con(&[lote], &zip, &Opciones { consolidado: false, ..Default::default() }).unwrap();
        assert!(resultado.nota.is_empty() || !resultado.nota.contains("Incluye"), "{}", resultado.nota);
        let mut app = App::new(None);
        app.cfg = Config::default();
        app.corte_txt = "20/11/2026".into();
        app.abrir(zip.clone());
        let w = app.work.as_ref().expect("paquete abierto");
        assert!(w.paquete.is_some());
        // Punto 1: nada del registro normalizado se pierde en Trabajo.
        let captura = flow_rust::captura::leer_captura(&std::fs::read(&zip).unwrap()).unwrap();
        let normalizado: serde_json::Map<String, Value> = captura
            .filas("registros")
            .find(|r| r.get("record_type") == w.mode().label().to_uppercase())
            .map(|r| serde_json::from_str(r.get("normalized_json")).unwrap())
            .unwrap();
        for clave in ["SITFA_TRIBUNAL_CODIGO", "SITFA_CAUSA_RUS", "SITFA_INGRESO_RUS", "SITFA_ETAPA_RUS"] {
            assert!(normalizado.contains_key(clave), "el paquete sintético no trae {clave}");
            assert!(w.headers.iter().any(|h| h == clave), "Trabajo perdió {clave}: {:?}", w.headers);
        }
        assert!(w.headers.len() >= normalizado.len(), "Trabajo conserva {} de {} columnas", w.headers.len(), normalizado.len());
        // Puntos 2 y 3: libro nuevo con el orden del usuario y la clave de ingreso.
        let carpeta = base.join("productos");
        let ruta = crate::producto_excel::exportar(w, &carpeta, Some("motivo de prueba")).unwrap();
        let hojas = crate::lectura::read_sheets(&std::fs::read(&ruta).unwrap()).unwrap();
        let nombres: Vec<&str> = hojas.iter().map(|h| h.name.as_str()).collect();
        assert_eq!(nombres, ["NURUS_LISTAS", "NURUS_TRAZABILIDAD", "Resumen", "SITFA_ARCHIVOS", w.mode().label().to_uppercase().as_str(), "Vencimientos"]);
        let datos = hojas.iter().find(|h| h.name == w.mode().label().to_uppercase()).expect("hoja de datos");
        let cab: Vec<String> = datos.rows[0].iter().map(|c| c.display()).collect();
        let desde = cab.iter().position(|h| h == "NURUS_ID_REGISTRO").expect("NURUS_ID_REGISTRO");
        let orden: Vec<&str> = cab[desde..desde + 10].iter().map(String::as_str).collect();
        assert_eq!(orden, crate::producto_excel::COLUMNAS_NURUS);
        assert_eq!(datos.rows.len(), w.registros.len() + 1);
        let col = |n: &str| cab.iter().position(|h| h == n).unwrap_or_else(|| panic!("falta {n}"));
        let (rit, clave, id) = (col("RIT"), col("NURUS_CLAVE_INGRESO"), col("NURUS_ID_REGISTRO"));
        for fila in &datos.rows[1..] {
            assert!(!fila[rit].display().is_empty(), "RIT vacío");
            assert!(!fila[id].display().is_empty());
            let k = fila[clave].display();
            assert_eq!(k.split('-').count(), 3, "clave de ingreso {k}");
        }
        let trazabilidad = hojas.iter().find(|h| h.name == "NURUS_TRAZABILIDAD").unwrap();
        assert!(trazabilidad.rows.iter().any(|f| f.first().map(|c| c.display()) == Some("FIDELIDAD".into())
            && f.get(1).map(|c| c.display()) == Some("motivo de prueba".into())));
        // Los avisos repetidos del paquete se muestran agrupados, con su cantidad.
        let avisos = w.paquete.as_ref().unwrap().avisos_agrupados();
        let incidencias = captura.filas("incidencias").count();
        assert_eq!(avisos.iter().map(|a| a.incidencias).sum::<usize>(), incidencias);
        assert!(avisos.len() <= incidencias);
        assert!(avisos.windows(2).all(|p| p[0].incidencias >= p[1].incidencias));
        // Con calendario de informes sin ingreso verificable, las incidencias iguales de varios registros salen juntas.
        let cal = oraculo["escenarios"].as_array().unwrap().iter().find(|e| e["escenario"] == "calendario_informes").unwrap();
        let lotes: Vec<std::path::PathBuf> = std::iter::once(&cal["lote"]).chain(cal["otros_lotes"].as_array().unwrap())
            .map(|l| {
                let c = base.join("cal").join(l["carpeta"].as_str().unwrap());
                reconstruir(&c, &l["archivos"]);
                c
            })
            .collect();
        let zip_cal = base.join("Calendario.zip");
        paquete::exportar_con(&lotes, &zip_cal, &Opciones::default()).unwrap();
        let captura_cal = flow_rust::captura::leer_captura(&std::fs::read(&zip_cal).unwrap()).unwrap();
        let n_incidencias = captura_cal.filas("incidencias").count();
        let mut app_cal = App::new(None);
        app_cal.cfg = Config::default();
        app_cal.corte_txt = "20/11/2026".into();
        app_cal.abrir(zip_cal);
        let agrupados = app_cal.work.as_ref().unwrap().paquete.as_ref().unwrap().avisos_agrupados();
        assert_eq!(agrupados.iter().map(|a| a.incidencias).sum::<usize>(), n_incidencias);
        assert!(n_incidencias >= 2 && agrupados.len() < n_incidencias, "{n_incidencias} incidencias en {} grupos", agrupados.len());
        assert!(agrupados[0].incidencias >= 2);
        // Un paquete al que le falte una columna normalizada debe hacer fallar esta prueba: sin la clave, no hay producto.
        let mut sin = App::new(None);
        sin.cfg = Config::default();
        sin.corte_txt = "20/11/2026".into();
        sin.abrir(zip);
        let mut w2 = sin.work.take().unwrap();
        w2.headers.retain(|h| h != "SITFA_INGRESO_RUS");
        assert!(crate::producto_excel::encabezados(&w2).iter().all(|h| h != "NURUS_CLAVE_INGRESO"));
        let _ = std::fs::remove_dir_all(&base);
    }
}

/// E-A1: el flujo guardar la copia, revisarla en Excel y traerla de vuelta con «Actualizar desde Excel».
#[cfg(test)]
mod pruebas_sincronia {
    use super::*;
    use base64::Engine;
    use flow_rust::descargador::paquete::{self, Opciones};
    use serde_json::Value;

    #[test]
    fn guardar_la_copia_y_actualizar_desde_excel_trae_la_revision() {
        let (_candado, perfil) = crate::prueba_entorno::perfil_aislado();
        let oraculo: Value = serde_json::from_str(include_str!("../tests/datos/paquete.json")).unwrap();
        let e = oraculo["escenarios"].as_array().unwrap().iter().find(|e| e["escenario"] == "listados_dos_pestanas").unwrap();
        let base = perfil.join("sincronia");
        let _ = std::fs::remove_dir_all(&base);
        let lote = base.join("lote").join(e["lote"]["carpeta"].as_str().unwrap());
        for (ruta, b64) in e["lote"]["archivos"].as_object().unwrap() {
            let ruta = lote.join(ruta);
            std::fs::create_dir_all(ruta.parent().unwrap()).unwrap();
            std::fs::write(ruta, base64::engine::general_purpose::STANDARD.decode(b64.as_str().unwrap()).unwrap()).unwrap();
        }
        let zip = base.join("Captura.zip");
        paquete::exportar_con(&[lote], &zip, &Opciones::default()).unwrap();
        let mut app = App::new(None);
        app.cfg = Config::default();
        app.cfg.carpeta_productos = base.join("productos").display().to_string();
        app.corte_txt = "20/11/2026".into();
        app.abrir(zip);
        app.guardar_excel();
        let copia = app.work.as_ref().unwrap().copia.clone().expect("copia guardada");
        assert!(copia.is_file());
        assert!(app.work.as_ref().unwrap().registros.iter().all(|r| !r.id_excel.is_empty() && r.sync_base.is_some()));
        // La persona completa FECHA_OBS, TT y CC en Excel (aquí: se guarda otra copia con esos campos y se la señala).
        let w = app.work.as_mut().unwrap();
        w.registros[0].campos.insert("FECHA_OBS".into(), "2026-11-24".into());
        w.registros[0].campos.insert("TT".into(), "1".into());
        w.registros[0].campos.insert("CC".into(), "0".into());
        let revisada = crate::producto_excel::exportar(w, &base.join("revisada"), None).unwrap();
        w.registros[0].campos.clear();
        w.copia = Some(revisada);
        app.actualizar_desde_excel(None, Default::default());
        let w = app.work.as_ref().unwrap();
        assert!(app.sincronia.is_none());
        assert_eq!(w.registros[0].campos.get("FECHA_OBS").map(String::as_str), Some("2026-11-24"));
        assert_eq!((w.registros[0].campos.get("TT").map(String::as_str), w.registros[0].campos.get("CC").map(String::as_str)), (Some("1"), Some("0")));
        assert!(w.registros[1].campos.is_empty());
        // Una copia que no es de este trabajo se rechaza sin aplicar nada.
        let mut otro = App::new(None);
        otro.cfg = Config::default();
        otro.corte_txt = "20/11/2026".into();
        otro.abrir(base.join("Captura.zip"));
        let w2 = otro.work.as_mut().unwrap();
        w2.registros.truncate(1);
        let truncada = crate::producto_excel::exportar(w2, &base.join("truncada"), None).unwrap();
        let w = app.work.as_mut().unwrap();
        w.copia = Some(truncada);
        app.actualizar_desde_excel(None, Default::default());
        assert!(app.avisos.iter().any(|(t, error, _)| *error && t.contains("Faltan registros en la copia")), "{:?}", app.avisos);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Paquete sintético `listados_dos_pestanas` en `base`, con o sin consolidado.
    fn paquete_sintetico(base: &std::path::Path, consolidado: bool) -> PathBuf {
        let oraculo: Value = serde_json::from_str(include_str!("../tests/datos/paquete.json")).unwrap();
        let e = oraculo["escenarios"].as_array().unwrap().iter().find(|e| e["escenario"] == "listados_dos_pestanas").unwrap();
        let lote = base.join("lote").join(e["lote"]["carpeta"].as_str().unwrap());
        for (ruta, b64) in e["lote"]["archivos"].as_object().unwrap() {
            let ruta = lote.join(ruta);
            std::fs::create_dir_all(ruta.parent().unwrap()).unwrap();
            std::fs::write(ruta, base64::engine::general_purpose::STANDARD.decode(b64.as_str().unwrap()).unwrap()).unwrap();
        }
        let zip = base.join("Captura.zip");
        paquete::exportar_con(&[lote], &zip, &Opciones { consolidado, ..Opciones::default() }).unwrap();
        zip
    }

    /// T05 (H03): «Actualizar desde Excel…» usa el archivo elegido; sin elección, la copia vinculada si existe.
    #[test]
    fn t05_la_copia_elegida_prevalece_sobre_la_vinculada() {
        let (_candado, perfil) = crate::prueba_entorno::perfil_aislado();
        let vinculada = perfil.join("vinculada.xlsx");
        std::fs::write(&vinculada, b"x").unwrap();
        let otra = perfil.join("otra.xlsx");
        assert_eq!(ruta_copia(Some(&vinculada), Some(otra.clone())), Some(otra.clone()));
        assert_eq!(ruta_copia(Some(&vinculada), None), Some(vinculada.clone()));
        assert_eq!(ruta_copia(Some(&perfil.join("borrada.xlsx")), None), None, "una copia que ya no existe obliga a elegir");
        assert_eq!(ruta_copia(None, None), None);
    }

    /// T01 (R13, U14): la copia guardada por Flow se vuelve a cargar sin cambios en la misma sesión y otro día, sin
    /// sesión guardada (identidad y base recalculadas desde la propia copia). Tabla nueva: corre sin Excel.
    #[test]
    fn t01_la_copia_del_paquete_vuelve_a_cargarse_otro_dia() {
        reimportar_otro_dia("t01", false);
    }

    /// T02 (H05, CA2): la copia preservada por Excel COM sobre el consolidado del paquete vuelve a cargarse sin cambios el
    /// mismo día y otro día. Requiere Windows con Excel de escritorio: `cargo test -- --ignored t02_`.
    #[test]
    #[ignore = "requiere Excel de escritorio (COM)"]
    #[cfg(windows)]
    fn t02_la_copia_com_sobre_el_consolidado_vuelve_a_cargarse() {
        reimportar_otro_dia("t02", true);
    }

    /// Agrega al paquete un `consolidado/consolidado.xlsx` sintético con las filas de la etapa y su procedencia SITFA
    /// (estructura mínima que exige la copia preservada; el escenario sintético sale «No apto para CSMP» sin él).
    fn agregar_consolidado(zip: &std::path::Path) {
        use sha2::Digest;
        let w = Trabajo::abrir_archivo(zip.to_path_buf(), None, NaiveDate::from_ymd_opt(2026, 11, 20).unwrap(), &Config::default()).unwrap();
        let mut libro = rust_xlsxwriter::Workbook::new();
        let hoja = libro.add_worksheet();
        hoja.set_name(w.mode().label().to_uppercase()).unwrap();
        for (c, h) in w.headers.iter().enumerate() {
            hoja.write_string(0, c as u16, h).unwrap();
        }
        for (i, r) in w.registros.iter().enumerate() {
            for (c, v) in r.values.iter().enumerate() {
                match v {
                    Cell::Number(n) => { hoja.write_number(1 + i as u32, c as u16, *n).unwrap(); }
                    Cell::Empty => {}
                    otro => { hoja.write_string(1 + i as u32, c as u16, otro.display()).unwrap(); }
                }
            }
        }
        let xlsx = libro.save_to_buffer().unwrap();
        let original = std::fs::read(zip).unwrap();
        let mut lector = zip::ZipArchive::new(std::io::Cursor::new(original)).unwrap();
        let mut salida = Vec::new();
        {
            let mut escritor = zip::ZipWriter::new(std::io::Cursor::new(&mut salida));
            let mut manifiesto = String::new();
            std::io::Read::read_to_string(&mut lector.by_name("manifest.json").unwrap(), &mut manifiesto).unwrap();
            let mut manifiesto: Value = serde_json::from_str(&manifiesto).unwrap();
            let huella: String = sha2::Sha256::digest(&xlsx).iter().map(|b| format!("{b:02x}")).collect();
            if manifiesto["schema_version"] == flow_rust::descargador::paquete::VERSION {
                manifiesto["schema_version"] = serde_json::json!(flow_rust::descargador::paquete::VERSION_CONSOLIDADA);
            }
            manifiesto["files"].as_array_mut().unwrap().push(serde_json::json!({"path": "consolidado/consolidado.xlsx", "type": "consolidated_workbook", "bytes": xlsx.len(), "sha256": huella}));
            for i in 0..lector.len() {
                let entrada = lector.by_index(i).unwrap();
                if entrada.name() != "manifest.json" {
                    escritor.raw_copy_file(entrada).unwrap();
                }
            }
            escritor.start_file("manifest.json", zip::write::SimpleFileOptions::default()).unwrap();
            std::io::Write::write_all(&mut escritor, serde_json::to_string(&manifiesto).unwrap().as_bytes()).unwrap();
            escritor.start_file("consolidado/consolidado.xlsx", zip::write::SimpleFileOptions::default()).unwrap();
            std::io::Write::write_all(&mut escritor, &xlsx).unwrap();
            escritor.finish().unwrap();
        }
        std::fs::write(zip, salida).unwrap();
    }

    fn reimportar_otro_dia(nombre: &str, consolidado: bool) {
        let (_candado, perfil) = crate::prueba_entorno::perfil_aislado();
        let base = perfil.join(nombre);
        let _ = std::fs::remove_dir_all(&base);
        let zip = paquete_sintetico(&base, consolidado);
        if consolidado {
            agregar_consolidado(&zip);
        }
        let mut app = App::new(None);
        app.cfg = Config::default();
        app.cfg.carpeta_productos = base.join("productos").display().to_string();
        app.corte_txt = "20/11/2026".into();
        app.abrir(zip.clone());
        assert!(app.work.is_some(), "{:?}", app.avisos);
        if consolidado {
            let b = crate::copia_excel::base(app.work.as_ref().unwrap());
            assert!(b.is_ok(), "el escenario debe ser apto para la copia preservada: {:?}", b.err());
        }
        app.guardar_excel();
        assert!(!app.avisos.iter().any(|(_, e, _)| *e), "{:?}", app.avisos);
        let copia = app.work.as_ref().unwrap().copia.clone().expect("copia vinculada");
        let n = app.work.as_ref().unwrap().registros.len();
        assert!(n > 0);
        // A) Misma sesión.
        app.avisos.clear();
        app.actualizar_desde_excel(None, Default::default());
        assert!(app.avisos.iter().any(|(t, e, _)| !*e && t.contains("0 filas cambiaron")), "A: {:?}", app.avisos);
        // B) Otro día, sin sesión guardada: se reabre el paquete con otro corte y se elige la copia.
        let mut otro = App::new(None);
        otro.cfg = Config::default();
        otro.corte_txt = "21/11/2026".into();
        otro.abrir(zip.clone());
        otro.avisos.clear();
        let datos = crate::sincronizar::leer_copia_numerada(otro.work.as_ref().unwrap(), &std::fs::read(&copia).unwrap()).unwrap();
        otro.actualizar_desde_excel(Some(datos), Default::default());
        assert!(otro.sincronia.is_none(), "B: no debe abrir conflictos");
        assert!(otro.avisos.iter().any(|(t, e, _)| !*e && t.contains("0 filas cambiaron")), "B: {:?}", otro.avisos);
        let w = otro.work.as_ref().unwrap();
        assert_eq!(w.registros.iter().filter(|r| !r.id_excel.is_empty() && r.sync_base.is_some()).count(), n);
        assert!(w.registros.iter().all(|r| r.editada.is_none() && !r.revisada && r.campos.is_empty()));
        let _ = std::fs::remove_dir_all(&base);
    }
}

/// E-A2: abrir un paquete nuevo con otro abierto conserva las decisiones y pide respuesta ante un conflicto.
#[cfg(test)]
mod pruebas_conciliacion {
    use super::*;
    use base64::Engine;
    use flow_rust::descargador::paquete::{self, Opciones};
    use serde_json::Value;

    fn lote_a_zip(base: &std::path::Path, nombre: &str, lote: &Value) -> PathBuf {
        let carpeta = base.join(nombre).join(lote["carpeta"].as_str().unwrap());
        for (ruta, b64) in lote["archivos"].as_object().unwrap() {
            let ruta = carpeta.join(ruta);
            std::fs::create_dir_all(ruta.parent().unwrap()).unwrap();
            std::fs::write(ruta, base64::engine::general_purpose::STANDARD.decode(b64.as_str().unwrap()).unwrap()).unwrap();
        }
        let zip = base.join(nombre).join("captura.zip");
        paquete::exportar_con(&[carpeta], &zip, &Opciones::default()).unwrap();
        zip
    }

    #[test]
    fn un_paquete_nuevo_conserva_decisiones_y_pide_respuesta_ante_un_conflicto() {
        let (_candado, perfil) = crate::prueba_entorno::perfil_aislado();
        let paquetes: Value = serde_json::from_str(include_str!("../tests/datos/paquete.json")).unwrap();
        let conciliacion: Value = serde_json::from_str(include_str!("../tests/datos/conciliacion.json")).unwrap();
        let listados = paquetes["escenarios"].as_array().unwrap().iter().find(|e| e["escenario"] == "listados").unwrap()["lote"].clone();
        let base = perfil.join("conciliacion-ui");
        let _ = std::fs::remove_dir_all(&base);
        let anterior = lote_a_zip(&base, "anterior", &listados);
        let nuevo = lote_a_zip(&base, "nuevo", &conciliacion["lote_programa_cambiado"]);
        let mut app = App::new(None);
        app.cfg = Config::default();
        app.corte_txt = "08/10/2026".into();
        app.abrir(anterior);
        let w = app.work.as_mut().unwrap();
        assert_eq!(w.registros.len(), 2);
        w.registros[0].editada = Some("Edición de la primera".into());
        w.registros[1].editada = Some("Edición de la segunda".into());
        w.registros[1].revisada = true;
        w.registros.iter_mut().for_each(|r| r.seleccionada = true);
        app.preparar_tipo("cumplimiento");
        assert_eq!(app.borradores.len(), 1);
        // La segunda persona cambió de programa: conflicto; el trabajo abierto sigue intacto y nada se aplicó.
        app.abrir(nuevo);
        let d = app.conciliacion.as_ref().expect("diálogo de conciliación");
        assert_eq!(d.conflictos.len(), 1);
        assert_eq!((d.conflictos[0].motivo.as_str(), d.conflictos[0].puede_conservar), ("Datos fuente modificados.", true));
        assert_eq!(d.conflictos[0].campos, ["Derivación"]);
        let w = app.work.as_ref().unwrap();
        assert_eq!(w.registros[1].editada.as_deref(), Some("Edición de la segunda"));
        assert!(w.cambios.is_none());
        // Conservar mis decisiones: las dos ediciones pasan al trabajo nuevo, con la fuente nueva y su comparación.
        let d = app.conciliacion.take().unwrap();
        let respuestas = d.conflictos.iter().map(|c| (c.id.clone(), crate::conciliar::Respuesta::Conservar)).collect();
        app.conciliar_con_anterior(d.nuevo, respuestas);
        assert!(app.conciliacion.is_none());
        let w = app.work.as_ref().unwrap();
        assert_eq!(w.registros[0].editada.as_deref(), Some("Edición de la primera"));
        assert_eq!(w.registros[1].editada.as_deref(), Some("Edición de la segunda"));
        assert!(w.registros[1].revisada && !w.registros[0].revisada);
        assert!(w.value(&w.registros[1], "programa").contains("Cambiado"), "la fuente nueva debe verse");
        // El correo preparado con la captura anterior sigue ahí, pero hay que prepararlo de nuevo.
        assert_eq!(app.borradores.len(), 1);
        assert_eq!(app.borradores[0].dependencia, "REVISAR_CAPTURA_ANTERIOR");
        assert!(crate::preparados::borrador_obsoleto(w, &app.cfg, &app.borradores[0]));
        let resumen = w.cambios.as_ref().unwrap().resumen();
        assert_eq!((resumen["Fuente"], resumen["Sin cambio"], resumen["Egresados"]), (1, 1, 0));
        let _ = std::fs::remove_dir_all(&base);
    }
}

/// E-A3: huella, vigencia, recibos y recuperación de los correos y proyectos preparados.
#[cfg(test)]
mod pruebas_vigencia {
    use super::*;
    use base64::Engine;
    use flow_rust::descargador::paquete::{self, Opciones};
    use serde_json::Value;

    fn abrir_listados(base: &std::path::Path) -> App {
        let paquetes: Value = serde_json::from_str(include_str!("../tests/datos/paquete.json")).unwrap();
        let lote = paquetes["escenarios"].as_array().unwrap().iter().find(|e| e["escenario"] == "listados").unwrap()["lote"].clone();
        let carpeta = base.join("lote").join(lote["carpeta"].as_str().unwrap());
        if !carpeta.exists() {
            for (ruta, b64) in lote["archivos"].as_object().unwrap() {
                let ruta = carpeta.join(ruta);
                std::fs::create_dir_all(ruta.parent().unwrap()).unwrap();
                std::fs::write(ruta, base64::engine::general_purpose::STANDARD.decode(b64.as_str().unwrap()).unwrap()).unwrap();
            }
        }
        let zip = base.join("captura.zip");
        if !zip.exists() {
            paquete::exportar_con(&[carpeta], &zip, &Opciones::default()).unwrap();
        }
        let mut app = App::new(None);
        app.cfg = Config::default();
        app.cfg.carpeta_productos = base.join("productos").display().to_string();
        app.corte_txt = "08/10/2026".into();
        app.abrir(zip);
        app
    }

    fn emls(base: &std::path::Path) -> usize {
        let Ok(dirs) = std::fs::read_dir(base.join("productos")) else { return 0 };
        dirs.flatten()
            .filter(|d| d.file_name().to_string_lossy().starts_with("Borradores_"))
            .flat_map(|d| std::fs::read_dir(d.path()).into_iter().flatten().flatten())
            .filter(|f| f.path().extension().is_some_and(|e| e == "eml"))
            .count()
    }

    #[test]
    fn volver_a_preparar_completa_destinatarios_vacios_y_conserva_el_editado() {
        let (_candado, perfil) = crate::prueba_entorno::perfil_aislado();
        let mut app = abrir_listados(&perfil.join("destinatarios-al-repreparar"));
        let etapa = app.work.as_ref().unwrap().mode().key();
        app.preparar_correos();
        let informativo = |app: &App| app.borradores.iter().position(|b| b.kind == etapa).unwrap();
        assert!(app.borradores[informativo(&app)].para.is_empty());
        for tribunal in app.cfg.tribunales.values_mut() {
            tribunal.para = "directorio@example.invalid".into();
        }
        app.preparar_correos();
        let i = informativo(&app);
        assert_eq!(app.borradores[i].para, "directorio@example.invalid");
        for tribunal in app.cfg.tribunales.values_mut() { tribunal.para = "actualizado@example.test".into(); }
        app.preparar_correos();
        assert_eq!(app.borradores[informativo(&app)].para, "actualizado@example.test");
        let i = informativo(&app);
        app.borradores[i].para = "elegido@example.invalid".into();
        for tribunal in app.cfg.tribunales.values_mut() { tribunal.para = "nuevo@example.test".into(); }
        app.preparar_correos();
        assert_eq!(app.borradores[informativo(&app)].para, "elegido@example.invalid");
    }

    #[test]
    fn un_guardado_incierto_de_outlook_bloquea_el_reintento_hasta_conciliarlo() {
        let (_candado, perfil) = crate::prueba_entorno::perfil_aislado();
        let base = perfil.join("incierto");
        let _ = std::fs::remove_dir_all(&base);
        let mut app = abrir_listados(&base);
        app.work.as_mut().unwrap().registros.iter_mut().for_each(|r| r.seleccionada = true);
        app.preparar_tipo("cumplimiento");
        let huella = crate::preparados::huella_borrador(&app.borradores[0]);
        // Outlook no confirmó un guardado anterior de este mismo borrador.
        let w = app.work.as_mut().unwrap();
        let ids = crate::preparados::ids_registros(w, &app.borradores[0].registros);
        w.preparados.anotar("borrador", "incierto", ids, &huella, "Outlook: Borradores");
        app.guardar_borradores(None);
        assert_eq!(emls(&base), 0, "con un guardado incierto no se vuelve a guardar");
        assert!(app.avisos.iter().any(|(t, error, _)| *error && t.contains("pudo haber guardado")), "{:?}", app.avisos);
        // Tras revisar Borradores de Outlook, la persona lo libera.
        assert_eq!(app.work.as_mut().unwrap().preparados.conciliar_incierto(&huella), 1);
        app.guardar_borradores(None);
        assert_eq!(emls(&base), 1);
        // Sin Outlook (Linux) el guardado en Outlook falla antes de guardar y queda la copia .eml de respaldo.
        #[cfg(not(target_os = "windows"))]
        {
            app.cfg.destino_outlook = true;
            app.borradores.clear();
            app.preparar_tipo("cumplimiento");
            app.borradores[0].cuerpo.push_str("\nOtro texto.");
            app.guardar_borradores(None);
            assert_eq!(emls(&base), 2, "falló antes de guardar: queda el respaldo");
            assert!(!app.work.as_ref().unwrap().preparados.incierto(&crate::preparados::huella_borrador(&app.borradores[0])));
        }
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn una_copia_de_plantilla_sirve_para_gestion_particular_y_una_archivada_no() {
        let (_candado, perfil) = crate::prueba_entorno::perfil_aislado();
        let base = perfil.join("plantillas-particulares");
        let _ = std::fs::remove_dir_all(&base);
        let mut app = abrir_listados(&base);
        app.work.as_mut().unwrap().registros.iter_mut().for_each(|r| r.seleccionada = true);
        let (cfg, copia) = crate::personalizar::duplicar_plantilla(&app.cfg, "especial", "Mi gestión").unwrap();
        app.cfg = cfg;
        app.preparar_tipo(&copia);
        assert_eq!(app.borradores.len(), 1);
        assert_eq!(app.borradores[0].kind, copia);
        // Archivada, la plantilla ya no prepara correos.
        app.cfg = crate::personalizar::archivar_plantilla(&app.cfg, &copia, true).unwrap();
        app.preparar_tipo(&copia);
        assert_eq!(app.borradores.len(), 1, "una plantilla archivada no prepara borradores");
        app.cfg = crate::personalizar::archivar_plantilla(&app.cfg, "cumplimiento", true).unwrap();
        app.preparar_tipo("cumplimiento");
        assert_eq!(app.borradores.len(), 1);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn un_producto_desactualizado_no_se_guarda_y_uno_repetido_tampoco() {
        let (_candado, perfil) = crate::prueba_entorno::perfil_aislado();
        let base = perfil.join("vigencia");
        let _ = std::fs::remove_dir_all(&base);
        let mut app = abrir_listados(&base);
        app.work.as_mut().unwrap().registros.iter_mut().for_each(|r| r.seleccionada = true);
        app.preparar_tipo("cumplimiento");
        assert_eq!(app.borradores.len(), 1);
        assert!(!app.borradores[0].dependencia.is_empty(), "el borrador preparado queda sellado");
        let w = app.work.as_ref().unwrap();
        assert!(!crate::preparados::borrador_obsoleto(w, &app.cfg, &app.borradores[0]));
        // Cambiar un registro del que depende lo deja desactualizado; editar su propio texto no.
        app.borradores[0].cuerpo.push_str(" (editado)");
        assert!(!crate::preparados::borrador_obsoleto(app.work.as_ref().unwrap(), &app.cfg, &app.borradores[0]));
        app.work.as_mut().unwrap().registros[0].editada = Some("Observación cambiada después de preparar".into());
        app.marcar_sucio();
        app.actualizar_obsoletos();
        assert_eq!(app.obsoletos.1, [true]);
        app.guardar_borradores(None);
        assert_eq!(emls(&base), 0, "un borrador desactualizado no se guarda");
        assert!(app.borradores[0].guardado.is_none());
        assert!(app.avisos.iter().any(|(t, error, _)| *error && t.contains("necesita actualizarse")), "{:?}", app.avisos);
        // Prepararlo de nuevo lo deja vigente y se guarda con su recibo.
        app.borradores.clear();
        app.preparar_tipo("cumplimiento");
        app.guardar_borradores(None);
        assert_eq!(emls(&base), 1);
        let ruta = app.borradores[0].guardado.clone().expect("guardado");
        let recibos = &app.work.as_ref().unwrap().preparados.recibos;
        assert_eq!(recibos.len(), 1);
        let r = recibos.values().next().unwrap();
        assert_eq!((r.tipo.as_str(), r.estado.as_str(), r.ruta.as_str()), ("borrador", "creado", ruta.display().to_string().as_str()));
        assert_eq!(r.registros.len(), 2);
        // El mismo contenido no se crea dos veces aunque el borrador se haya vuelto a preparar.
        app.borradores.clear();
        app.preparar_tipo("cumplimiento");
        app.guardar_borradores(None);
        assert_eq!(emls(&base), 1, "no debe haber un segundo .eml idéntico");
        assert_eq!(app.work.as_ref().unwrap().preparados.recibos.len(), 1);
        assert!(app.avisos.iter().any(|(t, _, _)| t.contains("ya estaban guardados")), "{:?}", app.avisos);
        // Con otro texto es otro borrador y sí se guarda.
        app.borradores.clear();
        app.preparar_tipo("cumplimiento");
        app.borradores[0].cuerpo.push_str("\nPárrafo nuevo.");
        app.guardar_borradores(None);
        assert_eq!(emls(&base), 2);
        // La sesión conserva los productos y sus recibos.
        app.guardar_sesion_actual().unwrap();
        let reabierta = abrir_listados(&base);
        assert_eq!(reabierta.borradores.len(), 1);
        assert!(reabierta.borradores[0].guardado.is_some());
        assert_eq!(reabierta.work.as_ref().unwrap().preparados.recibos.len(), 2);
        assert!(!crate::preparados::borrador_obsoleto(reabierta.work.as_ref().unwrap(), &reabierta.cfg, &reabierta.borradores[0]));
        let _ = std::fs::remove_dir_all(&base);
    }
}

/// E-T2: un correo manual sin Excel se guarda como cualquier borrador, con su adjunto y el CC fijo.
#[cfg(test)]
mod pruebas_manual {
    use super::*;

    #[test]
    fn un_correo_manual_se_guarda_sin_excel_con_su_adjunto_y_el_cc_fijo() {
        let (_candado, perfil) = crate::prueba_entorno::perfil_aislado();
        let base = perfil.join("manual-ui");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let adjunto = base.join("Informe ficticio.txt");
        std::fs::write(&adjunto, b"contenido del informe").unwrap();
        let mut app = App::new(None);
        app.cfg = Config::default();
        app.cfg.carpeta_productos = base.join("productos").display().to_string();
        assert!(app.work.is_none(), "el correo manual no necesita un Excel");
        app.manual = crate::manual::Actual {
            para: "destino@ejemplo.invalid".into(),
            asunto: "Asunto manual".into(),
            cuerpo: "Cuerpo manual".into(),
            adjuntos: vec![adjunto.display().to_string()],
            ..Default::default()
        };
        app.guardar_manual();
        assert_eq!(crate::manual::Actual::cargar().asunto, "Asunto manual", "lo escrito se recupera");
        let borrador = crate::manual::borrador_manual(&app.manual).unwrap();
        app.borradores.push(borrador);
        app.guardar_borradores(None);
        let eml = std::fs::read_dir(base.join("productos")).unwrap().flatten().flat_map(|d| std::fs::read_dir(d.path()).unwrap().flatten()).find(|f| f.path().extension().is_some_and(|e| e == "eml")).expect(".eml guardado");
        let texto = std::fs::read_to_string(eml.path()).unwrap();
        assert!(texto.starts_with("X-Unsent: 1"), "es un borrador, no un envío");
        assert!(texto.contains("Cc: ucc_concepcion@pjud.cl"), "{texto}");
        assert!(texto.contains("Informe ficticio.txt"), "el adjunto viaja en el .eml");
        // Un adjunto que cambió después de revisarlo no se guarda.
        std::fs::write(&adjunto, b"otro contenido").unwrap();
        app.borradores[0].guardado = None;
        app.guardar_borradores(None);
        assert!(app.avisos.iter().any(|(t, error, _)| *error && t.contains("El adjunto cambió")), "{:?}", app.avisos);
        let _ = std::fs::remove_dir_all(&base);
    }
}

/// E-D · Paquete D2 automatizado con `egui_kittest`: la interfaz real (`App::frame`) en un perfil aislado.
#[cfg(test)]
mod pruebas_interfaz {
    use super::*;
    use egui_kittest::kittest::{Key, Queryable};
    use egui_kittest::Harness;

    fn interfaz(app: App) -> Harness<'static, App> {
        Harness::builder()
            .with_size(egui::Vec2::new(1440.0, 900.0))
            .build_state(|ctx, app: &mut App| app.frame(ctx), app)
    }

    fn umbrales_visibles(harness: &Harness<'_, App>) -> usize {
        UMBRALES.iter().map(|(_, _, label)| harness.query_all_by_label(label).count()).sum()
    }

    /// El buscador de umbrales: egui 0.31 no expone `hint_text` a AccessKit, así que se elige el campo de texto
    /// inmediatamente bajo el título «UMBRALES (DÍAS)» de su tarjeta (`theme::seccion` lo muestra en mayúsculas).
    fn buscador_umbrales<'t>(harness: &'t Harness<'_, App>) -> egui_kittest::kittest::Node<'t> {
        let titulo = harness.get_by_label("UMBRALES (DÍAS)").bounding_box().expect("título con posición").y1;
        harness
            .get_all_by_role(egui::accesskit::Role::TextInput)
            .filter_map(|n| n.bounding_box().map(|b| (b.y0 - titulo, n)))
            .filter(|(dy, _)| *dy >= 0.0)
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, n)| n)
            .expect("buscador de umbrales")
    }

    fn esperados(texto: &str) -> usize {
        let consulta = normalizar(texto);
        UMBRALES
            .iter()
            .filter(|(clave, _, label)| normalizar(&format!("{label} {clave}")).contains(&consulta))
            .count()
    }

    #[test]
    fn ui_ajustes_muestra_16_umbrales_y_filtra() {
        let (_candado, perfil) = crate::prueba_entorno::perfil_aislado();
        assert!(config::data_dir().starts_with(&perfil), "el perfil de la prueba no está aislado");
        let mut app = App::new(None);
        app.vista = Vista::Ajustes;
        let mut harness = interfaz(app);
        harness.run();
        assert_eq!(UMBRALES.len(), 16);
        assert_eq!(umbrales_visibles(&harness), 16, "Ajustes debe listar 16 umbrales");
        let mut filtrados = Vec::new();
        // Cifras literales (config::UMBRALES): «prórroga» → prorroga_reciente; «búsqueda» y «ventana_busqueda» →
        // ventana_busqueda. `esperados` replica el filtro solo como control cruzado.
        for (texto, literal) in [("prórroga", 1usize), ("búsqueda", 1), ("ventana_busqueda", 1)] {
            buscador_umbrales(&harness).type_text(texto);
            harness.run();
            let visibles = umbrales_visibles(&harness);
            assert!(visibles > 0 && visibles < 16, "«{texto}» debe filtrar la lista: {visibles}");
            assert_eq!(visibles, literal, "filtro «{texto}»");
            assert_eq!(visibles, esperados(texto), "filtro «{texto}» (control cruzado)");
            filtrados.push(format!("{texto}={visibles}"));
            for _ in 0..texto.chars().count() {
                buscador_umbrales(&harness).key_press(Key::Backspace);
            }
            harness.run();
            assert_eq!(umbrales_visibles(&harness), 16, "vaciar el buscador tras «{texto}» devuelve 16");
        }
        println!("D2_AJUSTES: umbrales 16, filtros {}, vacio 16", filtrados.join(" "));
    }

    #[test]
    fn t17_residencia_va_junto_a_meta4() {
        let orden: Vec<Vista> = VISTAS.iter().map(|v| v.0).collect();
        let meta4 = orden.iter().position(|v| *v == Vista::Meta4).unwrap();
        assert_eq!(orden[meta4 + 1], Vista::Residencia);
        assert_eq!(orden.iter().filter(|v| **v == Vista::Residencia).count(), 1);
        assert_eq!(orden.len(), 10, "todas las vistas siguen en la barra");
    }

    #[test]
    fn ui_paleta_comandos_abre_filtra_y_navega() {
        let (_candado, _perfil) = crate::prueba_entorno::perfil_aislado();
        let mut app = App::new(None);
        app.cargar_ejemplo(Mode::Espera);
        app.paleta_abierta = true;
        app.paleta_query = "Descargador".into();
        let mut harness = interfaz(app);
        harness.run();
        assert!(harness.query_by_label("Ir a Descargador").is_some(), "la paleta debe ofrecer el salto a Descargador");
        harness.get_by_label("Ir a Descargador").click();
        harness.run();
        assert_eq!(harness.state().vista, Vista::Descargador);
        assert!(!harness.state().paleta_abierta);
    }

    #[test]
    fn ui_riel_cuenta_pendientes_y_navega() {
        let (_candado, _perfil) = crate::prueba_entorno::perfil_aislado();
        let mut app = App::new(None);
        assert_eq!(app.vista, Vista::Inicio, "Flow abre en Inicio");
        app.cargar_ejemplo(Mode::Cumplimiento);
        let h = app.hechos();
        assert!(h.hay_trabajo && h.por_revisar > 0, "el ejemplo deja casos por revisar: {}", h.por_revisar);
        app.vista = Vista::Inicio;
        let mut harness = interfaz(app);
        harness.run();
        let pendiente = format!("{} por revisar", h.por_revisar);
        assert!(harness.query_all_by_label(&pendiente).count() >= 1, "Inicio muestra «{pendiente}»");
        assert_eq!(harness.query_all_by_label_contains("Ir a ").filter(|n| ["Descargar", "Revisar", "Comunicar", "Resolver", "Cerrar"].iter().any(|v| n.label().as_deref() == Some(&format!("Ir a {v}")))).count(), 5);
        harness.get_by_label("Comunicar").click();
        harness.run();
        assert_eq!(harness.state().vista, Vista::Correos);
        harness.state_mut().vista = Vista::Inicio;
        harness.run();
        harness.get_by_label("Ir a Resolver").click();
        harness.run();
        assert_eq!(harness.state().vista, Vista::Resoluciones);
        harness.press_key_modifiers(egui::Modifiers::COMMAND, egui::Key::Num1);
        harness.run();
        assert_eq!(harness.state().vista, Vista::Descargador, "Ctrl+1 sigue el orden del riel");
    }

    #[test]
    fn ui_trabajo_leyenda_filtra_y_siguiente_paso_lleva_a_la_primera() {
        let (_candado, _perfil) = crate::prueba_entorno::perfil_aislado();
        let mut app = App::new(None);
        app.cargar_ejemplo(Mode::Cumplimiento);
        let conteos = app.work.as_ref().unwrap().conteos();
        let n_criterio = *conteos.get(Estado::Atencion.label()).unwrap_or(&0);
        assert!(n_criterio > 0, "el ejemplo trae filas que piden criterio");
        let primera = app.work.as_ref().unwrap().registros.iter().position(|r| r.estado() == Estado::Atencion);
        let mut harness = interfaz(app);
        harness.run();
        assert_eq!(harness.query_all_by_label("PASO 2 DE 5 · REVISAR").count(), 1);
        harness.get_by_role_and_label(egui::accesskit::Role::Button, Estado::Atencion.rotulo()).click();
        harness.run();
        assert_eq!(harness.state().filtro_estado, Some(Estado::Atencion));
        assert_eq!(harness.state_mut().filtrados().len(), n_criterio, "la leyenda deja solo las filas de su estado");
        harness.get_by_role_and_label(egui::accesskit::Role::Button, "Todos").click();
        harness.run();
        assert_eq!(harness.state().filtro_estado, None);
        harness.get_by_label("Ver la primera").click();
        harness.run();
        assert_eq!(harness.state().filtro_estado, Some(Estado::Atencion));
        assert_eq!(harness.state().sel, primera);
    }

    #[test]
    fn ui_correos_sin_modalidades_ofrece_salida() {
        let (_candado, _perfil) = crate::prueba_entorno::perfil_aislado();
        let mut app = App::new(None);
        app.cargar_ejemplo(Mode::Espera);
        app.modalidades.iter_mut().for_each(|m| *m = false);
        app.vista = Vista::Correos;
        let mut harness = interfaz(app);
        harness.run();
        assert_eq!(harness.query_all_by_label("PASO 3 DE 5 · COMUNICAR").count(), 1);
        harness.get_by_label("Marcar todas las modalidades").click();
        harness.run();
        assert_eq!(harness.state().modalidades.iter().filter(|m| **m).count(), MODALIDADES.len());
        assert!(harness.query_by_label("Marcar todas las modalidades").is_none(), "el aviso desaparece al salir del bloqueo");
    }

    /// En una ventana baja (1357×713, la del reporte del 18-dic) el pie del riel no se dibuja encima de sus secciones,
    /// y un título de borrador largo se trunca sin empujar su «×» sobre el panel de detalle.
    #[test]
    fn ui_ventana_baja_no_superpone_riel_ni_tarjetas_de_correo() {
        let (_candado, _perfil) = crate::prueba_entorno::perfil_aislado();
        let mut app = App::new(None);
        app.cargar_ejemplo(Mode::Informes);
        app.preparar_correos();
        assert!(!app.borradores.is_empty(), "el ejemplo de Informes prepara borradores");
        app.borradores[0].titulo = "AFT - PROGRAMA FICTICIO DE NOMBRE MUY LARGO - SEDE FICTICIA · Juzgado de Letras y Garantía Ficticio".into();
        app.bsel = Some(0);
        app.vista = Vista::Correos;
        let mut harness = Harness::builder()
            .with_size(egui::Vec2::new(1357.0, 713.0))
            .build_state(|ctx, app: &mut App| app.frame(ctx), app);
        harness.run();
        let caja = |label: &str| {
            harness
                .get_all_by_role_and_label(egui::accesskit::Role::Button, label)
                .filter_map(|n| n.bounding_box())
                .find(|b| b.x0 < 252.0)
                .unwrap_or_else(|| panic!("«{label}» en el riel"))
        };
        let (anon, contactos, ajustes) = (caja("Anonimizador"), caja("Contactos"), caja("Ajustes"));
        assert!(contactos.y0 >= anon.y1 && ajustes.y0 >= contactos.y1, "riel superpuesto: {anon:?} {contactos:?} {ajustes:?}");
        let quitar = harness.get_all_by_label("×").filter_map(|n| n.bounding_box()).min_by(|a, b| a.y0.total_cmp(&b.y0)).expect("«×» del primer borrador");
        let para = harness.get_all_by_label("Para").filter_map(|n| n.bounding_box()).find(|b| b.x0 > 252.0).expect("«Para» del detalle");
        assert!(quitar.x1 <= para.x0, "la tarjeta invade el detalle: «×» {quitar:?}, «Para» {para:?}");
        // Sin la corrección, el título truncado ocupaba todo el ancho y el «×» ensanchaba la lista hasta su máximo
        // (480): la tarjeta quedaba recortada y el detalle desplazado. La lista conserva su ancho inicial (320).
        let lista = harness.get_by_label("Eliminar no marcados").bounding_box().expect("botón de la lista").x0;
        assert!(quitar.x1 - lista <= 320.0, "la lista se ensanchó: «×» en {} desde {lista}", quitar.x1);
    }

    #[test]
    fn ui_reducir_movimiento_apaga_las_transiciones() {
        let (_candado, _perfil) = crate::prueba_entorno::perfil_aislado();
        let mut app = App::new(None);
        app.vista = Vista::Ajustes;
        let mut harness = interfaz(app);
        harness.run();
        assert_eq!(harness.ctx.style().animation_time, theme::ANIMACION);
        harness.get_by_label("Reducir movimiento").click();
        // El guardado de la configuración espera 400 ms y repinta mientras tanto: se avanzan pasos fijos.
        harness.run_steps(3);
        assert!(harness.state().cfg.reducir_movimiento);
        assert_eq!(harness.ctx.style().animation_time, 0.0);
    }

    #[test]
    #[ignore = "requiere FLOW_E3_PAQUETE"]
    fn ui_trabajo_consigna_otro_programa_y_conserva() {
        let ruta = PathBuf::from(crate::prueba_entorno::requerida("FLOW_E3_PAQUETE"));
        let (_candado, perfil) = crate::prueba_entorno::perfil_aislado();
        assert!(config::data_dir().starts_with(&perfil), "el perfil de la prueba no está aislado");
        let mut app = App::new(None);
        app.corte_txt = "19/10/2026".into();
        app.abrir(ruta.clone());
        let fila = app
            .work
            .as_ref()
            .expect("abre el ZIP ficticio")
            .registros
            .iter()
            .position(|r| !r.otros_programas.is_empty())
            .expect("fila con otro programa vigente");
        let programa = app.work.as_ref().unwrap().registros[fila].otros_programas[0].clone();
        app.sel = Some(fila);
        let mut harness = interfaz(app);
        harness.run();
        assert!(harness.query_by_label("OTRO PROGRAMA VIGENTE").is_some(), "falta la sección");
        assert!(harness.state().work.as_ref().unwrap().registros[fila].propuesta.contains(&programa));
        harness.get_by_label(&format!("Marcar «{programa}» como consignada")).click();
        harness.run();
        assert!(!harness.state().work.as_ref().unwrap().registros[fila].propuesta.contains(&programa), "consignar retira la frase");
        assert!(harness.query_by_label(&format!("Deshacer consignación de «{programa}»")).is_some(), "falta «Deshacer»");
        // Guardado automático de la interfaz (800 ms después del cambio).
        std::thread::sleep(std::time::Duration::from_millis(900));
        harness.run();
        assert!(harness.state().sucio.is_none(), "la interfaz no guardó la sesión");
        drop(harness);

        let mut reabierta = App::new(None);
        reabierta.corte_txt = "19/10/2026".into();
        reabierta.abrir(ruta);
        reabierta.sel = Some(fila);
        let mut harness = interfaz(reabierta);
        harness.run();
        assert!(!harness.state().work.as_ref().unwrap().registros[fila].propuesta.contains(&programa), "la consignación no se conservó");
        assert!(harness.query_by_label(&format!("Deshacer consignación de «{programa}»")).is_some(), "tras reabrir falta «Deshacer»");
        println!("D2_TRABAJO: fila {fila}, programa «{programa}», consignada, deshacer visible, conservada al reabrir");
    }
}

#[cfg(test)]
mod pruebas_worker_a2 {
    use super::*;
    #[test]
    fn progreso_y_resultado_sin_esperar_al_trabajador() {
        use std::sync::mpsc;
        use std::time::Duration;
        let (inicio, iniciado) = mpsc::channel();
        let (liberar, espera) = mpsc::channel();
        let mut job = BackgroundJob::iniciar(&egui::Context::default(), "inicio", move |p| {
            p.emitir("procesando"); inicio.send(()).unwrap();
            espera.recv_timeout(Duration::from_secs(5)).unwrap(); 42
        });
        iniciado.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(job.sondear().is_none());
        assert_eq!(job.estado, "procesando");
        liberar.send(()).unwrap();
        assert_eq!(job.resultado.recv_timeout(Duration::from_secs(5)).unwrap().unwrap(), 42);
    }
    #[test]
    fn corte_invalido_conserva_corte_previo() {
        let mut app = App::new(None);
        let previo = NaiveDate::from_ymd_opt(2026, 11, 20).unwrap();
        app.corte_valido = previo;
        app.work = Some(Trabajo { corte: Some(previo), analisis_ms: 123, registros: vec![crate::trabajo::Registro { propuesta: "propuesta sintética".into(), ..Default::default() }], ..Default::default() });
        app.corte_txt = "fecha no válida".into();
        app.reanalizar();
        assert_eq!(app.corte(), previo);
        assert_eq!(app.corte_txt, "fecha no válida");
        let w = app.work.as_ref().unwrap();
        assert_eq!(w.corte, Some(previo));
        assert_eq!(w.analisis_ms, 123);
        assert_eq!(w.registros[0].propuesta, "propuesta sintética");
    }
}

#[cfg(test)]
mod pruebas_correos_d2a {
    #[test]
    fn plantilla_sin_trabajo_y_borradores_eliminados_se_pueden_recuperar() {
        use super::*;
        use egui_kittest::{kittest::Queryable, Harness};

        let (_candado, _) = crate::prueba_entorno::perfil_aislado();
        let mut app = App::new(None);
        app.cfg = Config::default();
        app.plantilla_nueva = "programa_espera".into();
        app.work = None;
        let pal = app.p();
        let mut h = Harness::builder().with_size(egui::vec2(1200.0, 750.0))
            .build_ui_state(move |ui, app: &mut App| app.correo_desde_plantilla(ui, &pal), app);
        h.run();
        h.get_by_label("+ Nuevo borrador desde plantilla").click();
        h.run();
        assert!(h.get_by_label("Adjuntar nómina de filas marcadas").is_disabled());
        h.get_by_label("Preparar vista previa").click();
        h.run();
        h.state_mut().vista_previa_correo.as_mut().unwrap().cc = "copia@example.test".into();
        h.get_by_label("+ Agregar al lote de borradores").click();
        h.run();
        let app = h.state_mut();
        assert!(app.work.is_none());
        assert_eq!(app.borradores.len(), 1);
        assert!(app.borradores[0].origen_personalizado);
        assert!(app.borradores[0].nomina.is_none());
        assert!(app.borradores[0].cc.contains(CC_OBLIGATORIO));
        app.work = Some(Trabajo::default());
        app.preparar_correos();
        assert_eq!(app.borradores.len(), 1);
        app.borradores[0].incluir = false;
        app.huellas_cache = vec![Some("huella anterior".into())];
        app.eliminar_borradores(|_, b| !b.incluir);
        assert!(app.borradores.is_empty());
        assert!(app.huellas_cache.is_empty());
        app.deshacer_eliminacion_borradores();
        assert_eq!(app.borradores.len(), 1);
        assert!(!app.borradores[0].incluir);
        assert_eq!(app.bsel, Some(0));
        assert!(app.borradores[0].cc.contains("copia@example.test"));
    }

    use super::*;

    fn crear_trabajo_prueba(programa: &str, tribunal: &str) -> Trabajo {
        let mut cfg = Config::default();
        cfg.umbrales.insert("espera_tome".into(), 50);
        cfg.umbrales.insert("espera_laja".into(), 30);
        let corte = NaiveDate::from_ymd_opt(2026, 10, 9).unwrap();
        let mut libro = rust_xlsxwriter::Workbook::new();
        let hoja = libro.add_worksheet();
        let _ = hoja.set_name("Espera");
        for (c, h) in ["RIT", "TRIBUNAL", "NOMBRE", "RUT", "NOMBRE CENTRO", "T ESPERA"].iter().enumerate() {
            hoja.write_string(0, c as u16, *h).unwrap();
        }
        hoja.write_string(1, 0, "X-88-2099").unwrap();
        hoja.write_string(1, 1, tribunal).unwrap();
        hoja.write_string(1, 2, "Uno Ejemplo").unwrap();
        hoja.write_string(1, 3, "11111111-1").unwrap();
        hoja.write_string(1, 4, programa).unwrap();
        hoja.write_number(1, 5, 80.0).unwrap();
        Trabajo::abrir(PathBuf::from("d2a.xlsx"), libro.save_to_buffer().unwrap(), Some(Mode::Espera), corte, &cfg).unwrap()
    }

    fn crear_trabajo_lote_prueba(filas: &[(&str, &str, &str)]) -> Trabajo {
        let mut cfg = Config::default();
        cfg.umbrales.insert("espera_tome".into(), 50);
        cfg.umbrales.insert("espera_laja".into(), 30);
        let corte = NaiveDate::from_ymd_opt(2026, 10, 9).unwrap();
        let mut libro = rust_xlsxwriter::Workbook::new();
        let hoja = libro.add_worksheet();
        let _ = hoja.set_name("Espera");
        for (c, h) in ["RIT", "TRIBUNAL", "NOMBRE", "RUT", "NOMBRE CENTRO", "T ESPERA"].iter().enumerate() {
            hoja.write_string(0, c as u16, *h).unwrap();
        }
        for (i, (rit, tribunal, programa)) in filas.iter().enumerate() {
            let r = i as u32 + 1;
            hoja.write_string(r, 0, *rit).unwrap();
            hoja.write_string(r, 1, *tribunal).unwrap();
            hoja.write_string(r, 2, "Uno Ejemplo").unwrap();
            hoja.write_string(r, 3, "11111111-1").unwrap();
            hoja.write_string(r, 4, *programa).unwrap();
            hoja.write_number(r, 5, 80.0).unwrap();
        }
        Trabajo::abrir(PathBuf::from("d2a_lote.xlsx"), libro.save_to_buffer().unwrap(), Some(Mode::Espera), corte, &cfg).unwrap()
    }

    #[test]
    fn guardar_borrador_aprende_contacto_sincroniza_cfg_y_sugerencia_guarda_alias() {
        let (_candado, perfil) = crate::prueba_entorno::perfil_aislado();
        let base = perfil.join("d2a-ui");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();

        let mut app = App::new(None);
        app.cfg = Config::default();
        app.cfg.carpeta_productos = base.join("productos").display().to_string();
        app.work = Some(crear_trabajo_prueba("PRM Nuevo D2A", "LAJA"));
        app.preparar_correos();

        let idx_prog = app.borradores.iter().position(|b| b.kind == "programa_espera").unwrap();
        assert!(app.borradores[idx_prog].para.is_empty());
        app.borradores[idx_prog].para = "nuevo.d2a@example.test".into();
        app.guardar_borradores(Some(idx_prog));

        assert_eq!(app.cfg.contacto_programa("PRM Nuevo D2A"), "nuevo.d2a@example.test");
        assert!(
            app.avisos.iter().any(|(t, err, _)| !*err && t.contains("Contacto guardado para el próximo lote:")),
            "{:?}",
            app.avisos
        );
        let (cargada, _) = config::load();
        assert_eq!(cargada.contacto_programa("PRM Nuevo D2A"), "nuevo.d2a@example.test");

        // En el siguiente lote, el destinatario aparece completado automáticamente.
        app.borradores.clear();
        app.preparar_correos();
        let idx_prog2 = app.borradores.iter().position(|b| b.kind == "programa_espera").unwrap();
        assert_eq!(app.borradores[idx_prog2].para, "nuevo.d2a@example.test");

        // Sugerencia en 1 clic: aplica el correo, guarda el alias y mantiene vigente el borrador para guardarlo.
        app.cfg.contactos.insert("PRM Coronel Centro".into(), "coronel@example.test".into());
        app.work = Some(crear_trabajo_prueba("PRM Coronel Norte", "LAJA"));
        app.borradores.clear();
        app.preparar_correos();
        let idx_sug = app.borradores.iter().position(|b| b.kind == "programa_espera").unwrap();
        assert!(app.borradores[idx_sug].para.is_empty());
        let sugerencias = app.cfg.sugerir_contactos(&app.borradores[idx_sug].programa, 3);
        assert_eq!(sugerencias[0], ("PRM Coronel Centro".into(), "coronel@example.test".into()));

        app.aplicar_sugerencia_alias(idx_sug, &sugerencias[0].0, &sugerencias[0].1);
        assert_eq!(app.borradores[idx_sug].para, "coronel@example.test");
        assert_eq!(app.cfg.aliases.get("PRM Coronel Norte").map(String::as_str), Some("PRM Coronel Centro"));
        assert!(!crate::preparados::borrador_obsoleto(app.work.as_ref().unwrap(), &app.cfg, &app.borradores[idx_sug]));

        app.guardar_borradores(Some(idx_sug));
        assert!(app.borradores[idx_sug].guardado.is_some());
        let (cargada2, _) = config::load();
        assert_eq!(cargada2.contacto_programa("PRM Coronel Norte"), "coronel@example.test");

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn guardar_borrador_no_obsoleta_hermano_vacio_y_respeta_alias_existente() {
        let (_candado, perfil) = crate::prueba_entorno::perfil_aislado();
        let base = perfil.join("d2a-ui-hermanos");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();

        let mut app = App::new(None);
        app.cfg = Config::default();
        app.cfg.carpeta_productos = base.join("productos").display().to_string();
        app.work = Some(crear_trabajo_lote_prueba(&[
            ("C-101-2099", "LAJA", "PRM Alpha Prueba"),
            ("C-102-2099", "LAJA", "PRM Beta Prueba"),
            ("C-103-2099", "LAJA", "PRM Gamma Prueba"),
        ]));
        app.preparar_correos();

        let idx_alpha = app.borradores.iter().position(|b| b.kind == "programa_espera" && b.programa == "PRM Alpha Prueba").unwrap();
        let idx_beta = app.borradores.iter().position(|b| b.kind == "programa_espera" && b.programa == "PRM Beta Prueba").unwrap();
        let idx_gamma = app.borradores.iter().position(|b| b.kind == "programa_espera" && b.programa == "PRM Gamma Prueba").unwrap();
        assert!(app.borradores[idx_beta].para.is_empty());

        // Simula obsolescencia genuina previa en Gamma por cambio de un registro en work.
        let reg_gamma = app.borradores[idx_gamma].registros[0];
        app.work.as_mut().unwrap().registros[reg_gamma].editada = Some("Observación modificada con correo".into());
        assert!(crate::preparados::borrador_obsoleto(app.work.as_ref().unwrap(), &app.cfg, &app.borradores[idx_gamma]));

        // Guardar Alpha individualmente aprende su contacto sin marcar OBSOLETO a Beta (hermano sin `para`),
        // mientras Gamma conserva su obsolescencia genuina previa.
        app.borradores[idx_alpha].para = "alpha@example.test".into();
        let dir = app.carpeta_productos().unwrap();
        let mut op = app.tomar_operacion();
        let (tx, _rx) = std::sync::mpsc::channel();
        op.guardar_borradores(Some(idx_alpha), dir, &Progreso { tx, ctx: egui::Context::default() });
        let tema_editado = !app.cfg.tema_oscuro;
        app.cfg.tema_oscuro = tema_editado;
        app.contacto_buf.insert("PRM Edición Concurrente".into(), ("concurrente@example.test".into(), String::new()));
        app.contactos_pendientes.insert("PRM Edición Concurrente".into());
        app.recuperar_operacion(op);
        assert_eq!(app.cfg.tema_oscuro, tema_editado);
        assert_eq!(app.contacto_buf["PRM Edición Concurrente"].0, "concurrente@example.test");
        assert!(app.contactos_pendientes.contains("PRM Edición Concurrente"));
        assert!(app.borradores[idx_alpha].guardado.is_some());
        assert_eq!(app.cfg.contacto_programa("PRM Alpha Prueba"), "alpha@example.test");
        assert!(!crate::preparados::borrador_obsoleto(app.work.as_ref().unwrap(), &app.cfg, &app.borradores[idx_beta]));
        assert!(crate::preparados::borrador_obsoleto(app.work.as_ref().unwrap(), &app.cfg, &app.borradores[idx_gamma]));

        // Beta se completa después y se guarda sin aviso OBSOLETO.
        app.borradores[idx_beta].para = "beta@example.test".into();
        app.guardar_borradores(Some(idx_beta));
        assert!(app.borradores[idx_beta].guardado.is_some());
        assert_eq!(app.cfg.contacto_programa("PRM Beta Prueba"), "beta@example.test");
        assert!(!app.avisos.iter().any(|(t, _, _)| t.contains("PRM Beta Prueba") && t.contains("actualizarse")));

        // `aplicar_sugerencia_alias` no sobrescribe un alias previo distinto para el mismo programa,
        // pero completa `b.para` y mantiene vigentes los borradores hermanos sin `para`.
        app.cfg.contactos.insert("PRM Antiguo Vacio".into(), String::new());
        app.cfg.aliases.insert("PRM Coronel Norte".into(), "PRM Antiguo Vacio".into());
        app.cfg.contactos.insert("PRM Coronel Centro".into(), "coronel.centro@example.test".into());
        config::save(&app.cfg).unwrap();

        app.work = Some(crear_trabajo_lote_prueba(&[
            ("C-201-2099", "LAJA", "PRM Coronel Norte"),
            ("C-202-2099", "LAJA", "PRM Delta Vacio"),
        ]));
        app.borradores.clear();
        app.preparar_correos();
        let idx_norte = app.borradores.iter().position(|b| b.kind == "programa_espera" && b.programa == "PRM Coronel Norte").unwrap();
        let idx_delta = app.borradores.iter().position(|b| b.kind == "programa_espera" && b.programa == "PRM Delta Vacio").unwrap();
        assert!(app.borradores[idx_norte].para.is_empty());
        assert!(app.borradores[idx_delta].para.is_empty());

        app.aplicar_sugerencia_alias(idx_norte, "PRM Coronel Centro", "coronel.centro@example.test");
        assert_eq!(app.borradores[idx_norte].para, "coronel.centro@example.test");
        assert_eq!(app.cfg.aliases.get("PRM Coronel Norte").map(String::as_str), Some("PRM Antiguo Vacio"));
        let (cargada, _) = config::load();
        assert_eq!(cargada.aliases.get("PRM Coronel Norte").map(String::as_str), Some("PRM Antiguo Vacio"));
        assert!(!crate::preparados::borrador_obsoleto(app.work.as_ref().unwrap(), &app.cfg, &app.borradores[idx_norte]));
        assert!(!crate::preparados::borrador_obsoleto(app.work.as_ref().unwrap(), &app.cfg, &app.borradores[idx_delta]));

        // También cuando `aplicar_sugerencia_alias` sí guarda un alias nuevo, un hermano sin `para` no queda OBSOLETO.
        app.work = Some(crear_trabajo_lote_prueba(&[
            ("C-301-2099", "LAJA", "PRM Coronel Sur"),
            ("C-302-2099", "LAJA", "PRM Epsilon Vacio"),
        ]));
        app.borradores.clear();
        app.preparar_correos();
        let idx_sur = app.borradores.iter().position(|b| b.kind == "programa_espera" && b.programa == "PRM Coronel Sur").unwrap();
        let idx_eps = app.borradores.iter().position(|b| b.kind == "programa_espera" && b.programa == "PRM Epsilon Vacio").unwrap();
        app.aplicar_sugerencia_alias(idx_sur, "PRM Coronel Centro", "coronel.centro@example.test");
        assert_eq!(app.cfg.aliases.get("PRM Coronel Sur").map(String::as_str), Some("PRM Coronel Centro"));
        assert!(!crate::preparados::borrador_obsoleto(app.work.as_ref().unwrap(), &app.cfg, &app.borradores[idx_eps]));

        let _ = std::fs::remove_dir_all(&base);
    }
}
