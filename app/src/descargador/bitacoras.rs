//! E-Q4a · Lote de bitácoras: el comportamiento de `descargador/lectura_bitacoras.py::DiaryRunner` (Flow Python) para
//! la ruta principal. Enumera cada consulta de Seguimiento, lee la bitácora de cada fila con vínculo comprobado por el
//! puente (solo con la extensión Integral) y escribe `bitacoras.json` y las instantáneas `bitacora-*.html` con el mismo
//! formato que Python. Solo lectura de SITFA: no hay operaciones de escritura en RUS.
//!
//! Pendiente en E-Q4b/c/d: retomar y reutilizar lecturas, calendario, historia e histórico, el diagnóstico anónimo y el
//! Excel consolidado.

use super::lote::{self, Conexion};
use super::preferencias::{self, PausaAdaptativa, Rapido};
use std::cell::Cell;
use super::sitfa::{self, Consulta, Pares, Respuesta};
use super::{lecturas, vinculos, Alcance, Catalogo, Edicion, Pantalla, Perfil};
use chrono::NaiveDate;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

pub const MANIFIESTO: &str = "bitacoras.json";
/// `PAUSA_SITFA_S`, `CHECKPOINT_CADA`, `MAX_LECTURAS_POR_LOTE` y `MAX_FALLAS_SEGUIDAS` de `lectura_bitacoras.py`.
pub const PAUSA_SITFA: Duration = Duration::from_secs(1);
const CHECKPOINT_CADA: usize = 25;
pub const MAX_LECTURAS_POR_LOTE: usize = 5000;
pub const MAX_FALLAS_SEGUIDAS: usize = 5;
const ESPERA_MS: u64 = 60_000;
const MODALIDADES: [(&str, &str); 4] = [("1", "Residencia"), ("2", "Ambulatorio"), ("3", "FAE"), ("4", "DCE")];

/// Opciones de `DiaryRunner`: pausa, carpeta a retomar, destino donde buscar lecturas recientes y reloj (pruebas).
#[derive(Clone, Debug)]
pub struct Opciones {
    pub pausa: Duration,
    pub rapido: Rapido,
    /// `resume`: carpeta de un lote anterior; lo ya leído con su huella intacta no se vuelve a pedir.
    pub retomar: Option<PathBuf>,
    /// Carpeta de destino del usuario donde buscar lecturas de otros lotes para reutilizarlas; `None` lee todo.
    pub reutilizar_base: Option<PathBuf>,
    /// Antigüedad máxima, en horas, de una lectura reutilizada.
    pub reutilizar_horas: u32,
    /// Reloj fijo para las pruebas; `None` usa la hora local.
    pub ahora: Option<chrono::DateTime<chrono::FixedOffset>>,
    /// `calendars`: calendario de informes de cada ingreso de Cumplimiento e Informes (cuenta en el tope de lecturas).
    pub calendarios: bool,
    /// `historico`: Ingreso Histórico Protección de cada persona del listado, una vez por persona y lote (P3c).
    pub historico: bool,
    /// `historia`: historia de la causa en la misma pasada (`LectorHistoria`), con su ventana de 1 a 4 meses.
    pub historia: Option<u32>,
    /// `LectorHistoria(anterior=…)`: `historias.json` de un lote anterior para reutilizar lo ya leído.
    pub historia_anterior: Option<PathBuf>,
    /// Varias pestañas: historias de esta parte que pueden tomar las pestañas libres (y el número de la parte).
    pub ayuda_historia: Option<(std::sync::Arc<super::historia::AyudaHistoria>, usize)>,
    /// Ingresos (tribunal, causa, ingreso) con vínculo verificado en la consulta inicial del paquete. Las filas del
    /// listado ajenas a ellos no se leen (bitácora, calendario, histórico ni historia): el paquete las descartaría.
    /// `None` lee todas las filas.
    pub solo_ingresos: Option<std::sync::Arc<BTreeSet<Ingreso>>>,
}

/// Identidad remota de un ingreso: (tribunal, causa, ingreso).
pub type Ingreso = (String, String, String);

impl Default for Opciones {
    fn default() -> Self {
        Self {
            pausa: Duration::ZERO,
            rapido: Rapido::default(),
            retomar: None,
            reutilizar_base: None,
            reutilizar_horas: REUTILIZAR_HORAS,
            ahora: None,
            calendarios: false,
            historico: false,
            historia: None,
            historia_anterior: None,
            ayuda_historia: None,
            solo_ingresos: None,
        }
    }
}

/// `MAX_HISTORICOS_FALLIDOS_SEGUIDOS`: tras tantas ventanas fallidas seguidas se suspende el histórico.
pub const MAX_HISTORICOS_FALLIDOS_SEGUIDOS: usize = 5;

/// `PESTANAS_CALENDARIO`.
const PESTANAS_CALENDARIO: [&str; 2] = ["Cumplimiento", "Informes"];

/// Ventana por omisión y ventanas que se ofrecen para reutilizar lecturas de otros lotes.
pub const REUTILIZAR_HORAS: u32 = 12;
pub const VENTANAS_REUTILIZACION: [u32; 4] = [6, 12, 24, 48];
/// Lotes de bitácoras revisados: un paquete repartido en pestañas deja una carpeta por consulta o tramo (D-01).
const REUTILIZAR_CARPETAS: usize = 160;

/// `lotes.Batch` de Seguimiento para bitácoras (informe por omisión «1», sin otros filtros conservados).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LoteBitacoras {
    pub tribunales: Vec<String>,
    pub modalidades: Vec<String>,
    pub pestanas: Vec<String>,
    pub fechas: Option<(NaiveDate, NaiveDate)>,
}

impl LoteBitacoras {
    /// `saved_batch(load(carpeta / 'bitacoras.json'))`: el alcance guardado de un lote de bitácoras, para retomarlo.
    pub fn guardado(carpeta: &Path) -> Result<Self, String> {
        let datos = cargar(&carpeta.join(MANIFIESTO))?;
        let s = &datos["seleccion"];
        if s["screen"] != "seguimiento" {
            return Err("Selecciona Seguimiento para leer bitácoras.".into());
        }
        let lista = |k: &str| -> Result<Vec<String>, String> {
            s[k].as_array().ok_or("El lote recuperado no trae su alcance.")?.iter()
                .map(|v| v.as_str().map(str::to_string).ok_or_else(|| "El lote recuperado no trae su alcance.".to_string()))
                .collect()
        };
        let fechas = match s.get("dates") {
            Some(Value::Null) => None,
            Some(rango) => Some(leer_rango(rango, "start", "end")?),
            None => return Err("El lote recuperado no trae su alcance de ingresos.".into()),
        };
        Ok(Self { tribunales: lista("tribunals")?, modalidades: lista("modalities")?, pestanas: lista("tabs")?, fechas })
    }

    /// `asdict(batch)`.
    fn seleccion(&self) -> Value {
        json!({"tribunals": self.tribunales, "modalities": self.modalidades, "tabs": self.pestanas, "report": "1",
            "dates": fechas_sitfa(self.fechas), "keep_filters": false, "screen": "seguimiento", "state": "1", "month": null, "year": null})
    }

    /// `Batch.plan`: tribunal × pestaña × modalidad, con informe solo en Informes.
    fn plan(&self, catalogo: &Catalogo) -> Result<Vec<Perfil>, String> {
        if self.fechas.is_some_and(|(a, b)| a > b || !fecha_admitida(a) || !fecha_admitida(b)) {
            return Err("El rango de ingresos del lote no es válido.".into());
        }
        if self.tribunales.is_empty() || self.modalidades.is_empty() || self.pestanas.is_empty() {
            return Err("Seleccione tribunales, modalidades y pestañas.".into());
        }
        for valores in [&self.tribunales, &self.modalidades, &self.pestanas] {
            if valores.iter().collect::<BTreeSet<_>>().len() != valores.len() {
                return Err("El lote tiene opciones repetidas.".into());
            }
        }
        if self.modalidades.iter().any(|m| !MODALIDADES.iter().any(|(c, _)| c == m)) {
            return Err("Modalidad no auditada.".into());
        }
        let mut plan = Vec::new();
        for t in &self.tribunales {
            let Some(tribunal_nombre) = catalogo.tribunales.get(t) else {
                return Err("Tribunal fuera del catálogo.".into());
            };
            for tab in &self.pestanas {
                for m in &self.modalidades {
                    let mod_nombre = MODALIDADES.iter().find(|(c, _)| c == m).map_or(m.as_str(), |(_, n)| *n);
                    plan.push(Perfil {
                        pantalla: Pantalla::Seguimiento,
                        tribunal: t.clone(),
                        alcance: Alcance::Seguimiento {
                            pestana: tab.clone(),
                            modalidad: m.clone(),
                            reporte: (tab == "Informes").then(|| "1".to_string()),
                        },
                        etiqueta: format!("{tribunal_nombre} / {tab} / {mod_nombre}"),
                    });
                }
            }
        }
        Ok(plan)
    }
}

/// D-01: tramo de páginas de UNA consulta de Seguimiento (1..=total, inclusivo) para repartir un listado grande entre
/// pestañas. `total` son las páginas que acreditó la Fase 1: si el listado cambió, el tramo no se lee.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TramoPaginas {
    pub desde: usize,
    pub hasta: usize,
    pub total: usize,
}

impl TramoPaginas {
    pub fn a_json(&self) -> Value {
        json!({"desde": self.desde, "hasta": self.hasta, "total": self.total})
    }

    pub fn desde_json(v: &Value) -> Option<Self> {
        let n = |k: &str| v[k].as_u64().and_then(|x| usize::try_from(x).ok());
        let t = TramoPaginas { desde: n("desde")?, hasta: n("hasta")?, total: n("total")? };
        (1 <= t.desde && t.desde <= t.hasta && t.hasta <= t.total).then_some(t)
    }
}

/// `asdict(batch)` y, en un tramo, sus páginas: dos tramos de la misma consulta no se confunden al retomar.
fn seleccion_con(lote: &LoteBitacoras, tramo: Option<TramoPaginas>) -> Value {
    let mut s = lote.seleccion();
    if let Some(t) = tramo {
        s["paginas"] = t.a_json();
    }
    s
}

/// Formato de fechas del puente SITFA y de los comprobantes de descarga.
fn fechas_sitfa(fechas: Option<(NaiveDate, NaiveDate)>) -> Value {
    json!(fechas.map(|(a, b)| json!({"start": a.format("%d/%m/%Y").to_string(), "end": b.format("%d/%m/%Y").to_string()})))
}

fn fecha_admitida(fecha: NaiveDate) -> bool {
    use chrono::Datelike;
    (1900..=2100).contains(&fecha.year())
}

pub(super) fn leer_rango(rango: &Value, desde: &str, hasta: &str) -> Result<(NaiveDate, NaiveDate), String> {
    let leer = |k: &str| rango[k].as_str().and_then(|t| {
        NaiveDate::parse_from_str(t, "%d/%m/%Y").or_else(|_| NaiveDate::parse_from_str(t, "%Y-%m-%d")).ok()
    });
    leer(desde).zip(leer(hasta)).filter(|(a, b)| a <= b && fecha_admitida(*a) && fecha_admitida(*b))
        .ok_or_else(|| "El rango de ingresos guardado no es válido.".into())
}

enum Detencion {
    /// `LoteDetenido` / `LimiteLecturas`: detiene todo el lote.
    Lote(String),
    /// Error de una consulta: queda FALLIDA y el lote sigue.
    Consulta(String),
}

impl From<String> for Detencion {
    fn from(e: String) -> Self {
        Detencion::Consulta(e)
    }
}

struct Sesion<'a> {
    conexion: &'a dyn Conexion,
    carpeta: PathBuf,
    estado: Value,
    pendiente: usize,
    ultimo_guardado: std::time::Instant,
    aperturas: usize,
    fallas_seguidas: usize,
    cancelar: &'a AtomicBool,
    control_pausa: Cell<PausaAdaptativa>,
    rapido: bool,
    prefetched: VecDeque<(Value, Result<Value, String>)>,
    /// Registros del lote retomado (`registros` + `anteriores_no_reenumeradas`) y sus LEIDA por clave.
    previos: Vec<Value>,
    antiguos: BTreeMap<String, Value>,
    /// Lecturas vigentes de otros lotes por clave, y la carpeta de destino que las contiene.
    ajenas: BTreeMap<String, (PathBuf, Value)>,
    base_ajenas: PathBuf,
    calendarios: bool,
    historico: bool,
    /// Históricos ya resueltos en este lote por huella de persona (`_historicos`), fallas seguidas y suspensión.
    historicos: Option<BTreeMap<String, Value>>,
    historicos_fallidos: usize,
    historico_suspendido: bool,
    /// Tribunal de la última fila con histórico: al cambiar se reinician las fallas seguidas y la suspensión (D-02).
    historico_tribunal: String,
    ahora: chrono::DateTime<chrono::FixedOffset>,
    historia: Option<super::historia::LectorHistoria>,
    /// Ingresos de la consulta inicial que se leen (`Opciones::solo_ingresos`); `None`: todas las filas.
    solo_ingresos: Option<std::sync::Arc<BTreeSet<Ingreso>>>,
    /// `emit` de `DiaryRunner`: `query`, `diary_progress` y `warning` para la interfaz (E-Q7).
    avance: Avance<'a>,
}

/// Canal de avance del lote de bitácoras: nombre del evento de Python y su valor.
pub type Avance<'a> = &'a dyn Fn(&str, Value);

/// Intervalo mínimo entre guardados perezosos de `bitacoras.json` para evitar reescrituras O(N²) en lotes masivos.
const INTERVALO_CHECKPOINT: Duration = Duration::from_secs(4);

impl Sesion<'_> {
    /// `_Lectura.persistir`: escritura atómica (`bitacoras.tmp` y reemplazo con reintento); con `perezosa`,
    /// exige al menos `CHECKPOINT_CADA` filas y `INTERVALO_CHECKPOINT` entre escrituras intermedias.
    fn persistir(&mut self, perezosa: bool) -> Result<(), String> {
        if perezosa {
            self.pendiente += 1;
            if self.pendiente < CHECKPOINT_CADA || self.ultimo_guardado.elapsed() < INTERVALO_CHECKPOINT {
                return Ok(());
            }
            self.pendiente = 0;
        }
        if !self.previos.is_empty() {
            // Al retomar, se conserva lo ya leído que aún no se volvió a enumerar (`anteriores_no_reenumeradas`).
            let actuales: BTreeSet<String> = self.estado["registros"]
                .as_array()
                .map(|r| r.iter().filter_map(|x| x["clave"].as_str().map(str::to_string)).collect())
                .unwrap_or_default();
            let (mut orden, mut ultimo): (Vec<String>, BTreeMap<String, Value>) = (Vec::new(), BTreeMap::new());
            for r in &self.previos {
                let clave = r["clave"].as_str().unwrap_or("").to_string();
                if actuales.contains(&clave) {
                    continue;
                }
                if !ultimo.contains_key(&clave) {
                    orden.push(clave.clone());
                }
                ultimo.insert(clave, r.clone());
            }
            self.estado["anteriores_no_reenumeradas"] = json!(orden.iter().map(|c| ultimo[c].clone()).collect::<Vec<_>>());
        }
        let datos = serde_json::to_vec_pretty(&self.estado).map_err(|e| e.to_string())?;
        let temporal = self.carpeta.join("bitacoras.tmp");
        std::fs::write(&temporal, datos)
            .and_then(|_| lote::renombrar_con_reintento(&temporal, &self.carpeta.join(MANIFIESTO)))
            .map_err(|e| format!("No se pudo guardar el manifiesto de bitácoras: {e}"))?;
        self.ultimo_guardado = std::time::Instant::now();
        Ok(())
    }

    fn detener_si_cancelada(&self) -> Result<(), Detencion> {
        if self.cancelar.load(Ordering::SeqCst) {
            return Err(Detencion::Lote("Lectura cancelada. Se conserva lo ya comprobado.".into()));
        }
        Ok(())
    }

    fn pedir(&self, comando: &str, payload: Value) -> Result<Value, String> {
        let inicio = std::time::Instant::now();
        let respuesta = self.conexion.llamar(comando, payload, lote::PLAZO);
        if matches!(comando, "search" | "diary_open" | "calendar_open" | "historico_open") {
            let mut p = self.control_pausa.get(); p.observar(inicio.elapsed(), respuesta.is_ok()); self.control_pausa.set(p);
        }
        respuesta
    }

    fn pausa(&self) -> Duration { self.control_pausa.get().pausa() }

    fn preparar_siguientes(&mut self, siguientes: &[Value]) {
        if !self.rapido || !self.prefetched.is_empty() || siguientes.is_empty() || self.fallas_seguidas + 1 >= MAX_FALLAS_SEGUIDAS { return; }
        let n = siguientes.len().min(self.control_pausa.get().tope()).min(MAX_LECTURAS_POR_LOTE.saturating_sub(self.aperturas));
        if n == 0 || !preferencias::esperar(self.pausa(), self.cancelar) { return; }
        let cargas: Vec<_> = siguientes[..n].iter().map(|p| json!({"params": p, "timeout": ESPERA_MS})).collect();
        self.aperturas += n;
        let inicio = std::time::Instant::now();
        let respuestas = preferencias::pedir_grupo(self.conexion, "diary_open", &cargas, lote::PLAZO);
        let mut p = self.control_pausa.get();
        p.observar(inicio.elapsed(), respuestas.iter().all(Result::is_ok));
        self.control_pausa.set(p);
        self.prefetched.extend(siguientes[..n].iter().cloned().zip(respuestas));
    }
}

/// `json.dumps([...], ensure_ascii=False)` de Python: separadores «, » y cadenas sin escapar lo no ASCII.
fn json_python(v: &Value) -> String {
    match v {
        Value::Array(a) => format!("[{}]", a.iter().map(json_python).collect::<Vec<_>>().join(", ")),
        otro => serde_json::to_string(otro).unwrap_or_default(),
    }
}

fn sha256(datos: &[u8]) -> String {
    format!("{:x}", Sha256::digest(datos))
}

/// `bitacora_html.visible_identity_warnings`.
pub(crate) fn advertencias(leida: &Value, rit: &str, nombre: &str) -> Vec<String> {
    let mut a = Vec::new();
    if lecturas::normalizar(leida["rit"].as_str().unwrap_or("")) != lecturas::normalizar(rit) {
        a.push("Advertencia: RIT visible de bitácora distinto al listado; revisar el ingreso.".to_string());
    }
    if lecturas::normalizar(leida["persona"].as_str().unwrap_or("")) != lecturas::normalizar(nombre) {
        a.push("Advertencia: nombre visible de bitácora distinto al listado; revisar el ingreso.".to_string());
    }
    a
}

/// `faltantes_por_tribunal`: bitácoras que no quedaron LEIDA, por tribunal y estado.
pub fn faltantes_por_tribunal(registros: &[Value]) -> Value {
    let mut salida: BTreeMap<String, Map<String, Value>> = BTreeMap::new();
    for r in registros.iter().filter(|r| r["estado"] != "LEIDA") {
        let codigo = r["tribunal_codigo"].as_str().unwrap_or("").to_string();
        let item = salida.entry(codigo).or_insert_with(|| {
            Map::from_iter([("nombre".to_string(), json!(r["tribunal_nombre"].as_str().unwrap_or("")))])
        });
        let estado = r["estado"].as_str().unwrap_or("FALLIDA").to_string();
        let n = item.get(&estado).and_then(Value::as_u64).unwrap_or(0) + 1;
        item.insert(estado, json!(n));
    }
    json!(salida)
}

fn ahora_local() -> chrono::DateTime<chrono::Local> {
    chrono::Local::now()
}

/// `DiaryRunner.run` (ruta principal). Devuelve el resultado de `_resultado` sin el Excel ni el diagnóstico (E-Q4d).
pub fn ejecutar(
    conexion: &dyn Conexion,
    catalogo: &Catalogo,
    lote_bitacoras: &LoteBitacoras,
    destino: &Path,
    opciones: &Opciones,
    cancelar: &AtomicBool,
) -> Result<Value, String> {
    ejecutar_con_avance(conexion, catalogo, lote_bitacoras, destino, opciones, cancelar, &|_, _| {})
}

/// `DiaryRunner.run` con su `emit`: una consulta por perfil (`query`), una fila por registro (`diary_progress`) y los
/// avisos (`warning`).
pub fn ejecutar_con_avance(
    conexion: &dyn Conexion,
    catalogo: &Catalogo,
    lote_bitacoras: &LoteBitacoras,
    destino: &Path,
    opciones: &Opciones,
    cancelar: &AtomicBool,
    avance: Avance<'_>,
) -> Result<Value, String> {
    ejecutar_tramo(conexion, catalogo, lote_bitacoras, None, destino, opciones, cancelar, avance)
}

/// `ejecutar_con_avance` de un tramo de páginas de una sola consulta (D-01): recorre las páginas anteriores sin leer
/// sus filas y lee solo las filas, la historia y el histórico de las páginas del tramo.
#[allow(clippy::too_many_arguments)]
pub fn ejecutar_tramo(
    conexion: &dyn Conexion,
    catalogo: &Catalogo,
    lote_bitacoras: &LoteBitacoras,
    tramo: Option<TramoPaginas>,
    destino: &Path,
    opciones: &Opciones,
    cancelar: &AtomicBool,
    avance: Avance<'_>,
) -> Result<Value, String> {
    let reloj = std::time::Instant::now();
    let plan = lote_bitacoras.plan(catalogo)?;
    if tramo.is_some() && plan.len() != 1 {
        return Err("Un tramo de páginas corresponde a una sola consulta.".into());
    }
    let inicio = opciones.ahora.unwrap_or_else(|| ahora_local().fixed_offset());
    let (mut previos, mut antiguos) = (Vec::new(), BTreeMap::new());
    let carpeta = if let Some(retomar) = &opciones.retomar {
        let carpeta = retomar.canonicalize().map_err(|e| format!("No se pudo abrir el lote recuperado: {e}"))?;
        let anterior = cargar(&carpeta.join(MANIFIESTO))?;
        if anterior["seleccion"] != seleccion_con(lote_bitacoras, tramo) {
            return Err("El alcance no coincide con el lote recuperado.".into());
        }
        for clave in ["registros", "anteriores_no_reenumeradas"] {
            previos.extend(anterior[clave].as_array().cloned().unwrap_or_default());
        }
        for r in previos.iter().rev() {
            if r["estado"] == "LEIDA" {
                antiguos.insert(r["clave"].as_str().unwrap_or("").to_string(), r.clone());
            }
        }
        carpeta
    } else {
        let carpeta = destino.join(format!("Bitacoras {}", inicio.format("%Y-%m-%d %H-%M-%S-%6f")));
        std::fs::create_dir_all(destino).map_err(|e| format!("No se pudo crear la carpeta de destino: {e}"))?;
        std::fs::create_dir(&carpeta).map_err(|e| format!("No se pudo crear la carpeta del lote de bitácoras: {e}"))?;
        carpeta
    };
    let base_ajenas = opciones.reutilizar_base.as_ref().and_then(|b| b.canonicalize().ok());
    let ajenas = base_ajenas
        .as_ref()
        .map(|b| lecturas_reutilizables(&carpetas_previas(b, Some(&carpeta)), inicio, opciones.reutilizar_horas))
        .unwrap_or_default();
    // La historia solo reutiliza las ventanas ya verificadas del propio lote retomado.
    let historia_anterior = opciones.retomar.as_ref().map(|r| r.join("historia").join("historias.json")).filter(|r| r.is_file());
    let mut s = Sesion {
        conexion,
        carpeta: carpeta.clone(),
        estado: json!({
            "version": 1, "tipo": "BITACORAS_LECTURA", "estado": "EN_CURSO", "seleccion": seleccion_con(lote_bitacoras, tramo),
            "fecha": inicio.format("%Y-%m-%dT%H:%M:%S%.6f%:z").to_string(), "consultas": [], "registros": [],
            "origen": {"version": "2.9.0", "commit": "desarrollo"},
        }),
        pendiente: 0,
        ultimo_guardado: std::time::Instant::now(),
        aperturas: 0,
        fallas_seguidas: 0,
        cancelar,
        control_pausa: Cell::new(PausaAdaptativa::nueva(opciones.pausa, Rapido::default())),
        rapido: false,
        prefetched: VecDeque::new(),
        previos,
        antiguos,
        ajenas,
        base_ajenas: base_ajenas.unwrap_or_default(),
        calendarios: opciones.calendarios,
        historico: opciones.historico,
        historicos: None,
        historicos_fallidos: 0,
        historico_suspendido: false,
        historico_tribunal: String::new(),
        ahora: inicio,
        historia: match opciones.historia {
            Some(meses) => Some(super::historia::LectorHistoria::nuevo(
                meses,
                opciones.pausa,
                historia_anterior,
                *inicio.offset(),
            )?),
            None => None,
        },
        solo_ingresos: opciones.solo_ingresos.clone(),
        avance,
    };
    if let (Some(h), Some(solo)) = (s.historia.as_mut(), opciones.solo_ingresos.as_deref()) {
        h.solo_causas(solo);
    }
    s.persistir(false)?;
    let mut bloqueado = false;
    let corrida = (|| -> Result<(), Detencion> {
        let version = s.pedir("capabilities", json!({}))?;
        super::comprobar_extension(Edicion::Integral, &version)?;
        // Una extensión antigua usa el contrato conservador, incluso si quedó marcada la preferencia rápida.
        let version_ext = super::texto_version_flow(&version).unwrap_or("");
        let propia = super::version_flow(&version).is_some_and(|v| v >= super::VERSION_RAPIDO)
            && version["flow_rust_rapido"].as_u64().is_some_and(|v| v >= 1);
        let config = if propia { opciones.rapido.limitado() } else { Rapido::default() };
        if opciones.rapido.activado && !propia {
            (s.avance)("warning", json!(format!(
                "Modo Rápido desactivado: Chrome aún usa una extensión anterior. Pulsa «Instalar extensión…» y recárgala ({}) en chrome://extensions.",
                super::extension::version(Edicion::Integral)
            )));
        }
        s.control_pausa.set(PausaAdaptativa::nueva(opciones.pausa, config));
        // La lectura anticipada pediría a SITFA filas que se van a reutilizar.
        s.rapido = config.activado && opciones.retomar.is_none() && s.ajenas.is_empty();
        if propia { s.estado["origen"]["version"] = json!(version_ext); }
        if let Some(h) = s.historia.as_mut() {
            h.configurar_rapido(config, if propia { version_ext } else { "" });
            if let Some((ayuda, parte)) = &opciones.ayuda_historia { h.compartir(ayuda.clone(), *parte); }
        }
        conexion.habilitar_lecturas(true);
        s.estado["extension"] = json!({"version": version["version"], "protocolos": version["protocolos"]});
        if propia { s.estado["extension"]["distribucion"] = json!(version_ext); }
        s.persistir(false)?;
        s.pedir("lock", json!({}))?;
        bloqueado = true;
        // `_historia('abrir', …)`: la historia es opcional; su falla no afecta las bitácoras.
        let carpeta_lote = s.carpeta.clone();
        if let Some(h) = s.historia.as_mut() {
            if h.abrir(&carpeta_lote).is_err() {
                h.estado["estado"] = json!("INCOMPLETA");
            }
        }
        for (indice, perfil) in plan.iter().enumerate() {
            (s.avance)("query", json!({"index": indice + 1, "total": plan.len(), "label": perfil.etiqueta}));
            if !enumerar(&mut s, catalogo, perfil, lote_bitacoras.fechas, tramo)? {
                break;
            }
        }
        Ok(())
    })();
    let completa = |e: &Value| {
        e["consultas"].as_array().is_some_and(|c| {
            c.len() == plan.len() && c.iter().all(|q| matches!(q["estado"].as_str(), Some("ENUMERADA" | "SIN_REGISTROS")))
        }) && e["registros"].as_array().is_some_and(|r| r.iter().all(|r| r["estado"] == "LEIDA"))
    };
    let cancelada = cancelar.load(Ordering::SeqCst);
    match corrida {
        Ok(()) => {
            s.estado["estado"] =
                json!(if cancelada { "CANCELADA" } else if completa(&s.estado) { "COMPLETA" } else { "INCOMPLETA" });
        }
        Err(Detencion::Lote(e)) | Err(Detencion::Consulta(e)) => {
            s.estado["estado"] = json!(if cancelada { "CANCELADA" } else { "INCOMPLETA" });
            s.estado["error"] = json!(e);
        }
    }
    let estado_lote = s.estado["estado"].as_str().unwrap_or("").to_string();
    if let Some(h) = s.historia.as_mut() {
        h.cerrar(&estado_lote, cancelar.load(Ordering::SeqCst));
    }
    escribir_telemetria(&s, &estado_lote, reloj.elapsed(), opciones);
    // `_cerrar`
    if s.estado["estado"] == "EN_CURSO" {
        s.estado["estado"] = json!("INCOMPLETA");
    }
    if s.estado.get("anteriores_no_reenumeradas").is_none() {
        s.estado["anteriores_no_reenumeradas"] = json!([]);
    }
    let reutilizacion = opciones.reutilizar_base.is_some().then(|| {
        let registros = s.estado["registros"].as_array().map(Vec::as_slice).unwrap_or(&[]);
        let leidas = registros.iter().filter(|r| r["estado"] == "LEIDA");
        let reutilizadas = leidas.clone().filter(|r| r["reutilizada"] == true).count();
        json!({"activada": true, "ventana_horas": opciones.reutilizar_horas, "reutilizadas": reutilizadas,
            "leidas_ahora": leidas.count() - reutilizadas})
    });
    if let Some(r) = &reutilizacion {
        s.estado["reutilizacion"] = r.clone();
    }
    let guardado = s.persistir(false).and_then(|()| {
        // Archivo independiente para soporte técnico, sin datos judiciales de NNA.
        let ruta = s.carpeta.join("diagnostico_bitacoras.json");
        let temporal = s.carpeta.join("diagnostico_bitacoras.tmp");
        serde_json::to_vec_pretty(&diagnostico_anonimo(&s.estado))
            .map_err(|e| e.to_string())
            .and_then(|b| std::fs::write(&temporal, b).map_err(|e| e.to_string()))
            .and_then(|()| lote::renombrar_con_reintento(&temporal, &ruta).map_err(|e| e.to_string()))
            .and_then(|()| {
                let ruta = s.carpeta.join("diagnostico_calendarios.json");
                let temporal = s.carpeta.join("diagnostico_calendarios.tmp");
                serde_json::to_vec_pretty(&diagnostico_calendarios(&s.estado))
                    .map_err(|e| e.to_string())
                    .and_then(|b| std::fs::write(&temporal, b).map_err(|e| e.to_string()))
                    .and_then(|()| lote::renombrar_con_reintento(&temporal, &ruta).map_err(|e| e.to_string()))
            })
    });
    if bloqueado {
        let _ = conexion.llamar("unlock", json!({}), Duration::from_secs(8));
    }
    conexion.habilitar_lecturas(false);
    guardado?;
    let registros = s.estado["registros"].as_array().cloned().unwrap_or_default();
    let consultas = s.estado["consultas"].as_array().cloned().unwrap_or_default();
    let manifiesto = carpeta.join(MANIFIESTO);
    let detalle = consultas
        .iter()
        .find(|q| q["estado"] == "FALLIDA")
        .map(|q| q["error"].as_str().unwrap_or("").to_string())
        .unwrap_or_else(|| s.estado["error"].as_str().unwrap_or("").to_string());
    let mut resultado = json!({
        "folder": carpeta.display().to_string(),
        "manifest": manifiesto.display().to_string(),
        "sha256": sha256(&std::fs::read(&manifiesto).map_err(|e| e.to_string())?),
        "estado": s.estado["estado"],
        "leidas": registros.iter().filter(|r| r["estado"] == "LEIDA").count(),
        "fallidas": registros.iter().filter(|r| r["estado"] != "LEIDA").count(),
        "consultas_fallidas": consultas.iter().filter(|q| q["estado"] == "FALLIDA").count(),
        "calendarios_leidos": registros.iter().filter(|r| r["calendario_lectura"]["estado"] == "LEIDA").count(),
        "calendarios_fallidos": registros
            .iter()
            .filter(|r| matches!(r["calendario_lectura"]["estado"].as_str(), Some("FALLIDA" | "PENDIENTE")))
            .count(),
        "detalle": detalle,
        "faltantes_por_tribunal": faltantes_por_tribunal(&registros),
        "historicos": conteo_historicos(&registros),
        "historias": s.historia.as_ref().map_or_else(|| json!({}), super::historia::LectorHistoria::conteo_estados),
        "diagnostico_anonimo": carpeta.join("diagnostico_bitacoras.json").display().to_string(),
    });
    if let Some(r) = reutilizacion {
        resultado["reutilizacion"] = r;
    }
    // `export_diaries`: copia íntegra en `Bitacoras_RUS.xlsx` (o con sufijo si existe); un fallo no anula la lectura.
    let destino = super::excel::nombre_libre(&carpeta, "Bitacoras_RUS");
    match super::excel::exportar_bitacoras(&[manifiesto], &destino) {
        Ok(r) => resultado["excel"] = json!(r.display().to_string()),
        Err(e) => resultado["excel_error"] = json!(e),
    }
    Ok(resultado)
}

/// `enumerar_listado`: formulario, páginas del listado y lectura de cada fila. `Ok(false)` detiene el lote.
fn enumerar(
    s: &mut Sesion<'_>,
    catalogo: &Catalogo,
    perfil: &Perfil,
    fechas: Option<(NaiveDate, NaiveDate)>,
    tramo: Option<TramoPaginas>,
) -> Result<bool, Detencion> {
    s.detener_si_cancelada()?;
    let Alcance::Seguimiento { pestana, modalidad, reporte } = &perfil.alcance else {
        return Err(Detencion::Lote("Las bitácoras se consultan desde Seguimiento.".into()));
    };
    let mut consulta_json = lote::seleccion_edicion(perfil, Edicion::Integral);
    consulta_json["tribunal_nombre"] = json!(catalogo.tribunales.get(&perfil.tribunal).cloned().unwrap_or_default());
    consulta_json["modalidad_nombre"] =
        json!(MODALIDADES.iter().find(|(c, _)| c == modalidad).map_or("", |(_, n)| n));
    consulta_json["estado"] = json!("EN_CURSO");
    consulta_json["paginas"] = json!(0);
    consulta_json["registros"] = json!(0);
    s.estado["consultas"].as_array_mut().unwrap().push(consulta_json);
    let q = s.estado["consultas"].as_array().unwrap().len() - 1;
    s.persistir(false)?;
    let _ = reporte;
    let resultado = (|| -> Result<(), Detencion> {
        let consulta = Consulta::desde(perfil)?;
        let preparado = s.pedir(
            "prepare",
            json!({"selection": lote::seleccion_edicion(perfil, Edicion::Integral), "dates": fechas_sitfa(fechas), "keep_filters": false}),
        )?;
        let pares: Pares = preparado["pairs"]
            .as_array()
            .filter(|a| a.len() <= 100)
            .and_then(|a| {
                a.iter()
                    .map(|par| match par.as_array().map(Vec::as_slice) {
                        Some([Value::String(k), Value::String(v)]) => Some((k.clone(), v.clone())),
                        _ => None,
                    })
                    .collect()
            })
            .ok_or("El formulario no entregó parámetros válidos.".to_string())?;
        consulta.validar_consulta(&pares)?;
        lote::validar_fechas_formulario(&pares, fechas).map_err(Detencion::Consulta)?;
        let html = lote::cuerpo(&s.pedir("search", json!({"pairs": pares, "timeout": ESPERA_MS}))?, false)?;
        let primera = match sitfa::validar_respuesta(&html, &pares, &consulta, None)? {
            Respuesta::SinRegistros if tramo.is_some() => return Err(Detencion::Consulta(LISTADO_CAMBIO.into())),
            Respuesta::SinRegistros => {
                s.estado["consultas"][q]["estado"] = json!("SIN_REGISTROS");
                s.persistir(false)?;
                return Ok(());
            }
            Respuesta::ConRegistros(p) => p,
        };
        if primera.actual != 1 {
            return Err(Detencion::Consulta("La consulta no comenzó en la primera página.".into()));
        }
        // D-01: el tramo se planificó con las páginas de la Fase 1; con otro total las filas cambiaron de página.
        if let Some(t) = tramo {
            if primera.total != t.total {
                return Err(Detencion::Consulta(format!("{LISTADO_CAMBIO} (tenía {} páginas y ahora {}).", t.total, primera.total)));
            }
            s.estado["consultas"][q]["tramo"] = t.a_json();
        }
        let (leer_desde, leer_hasta) = tramo.map_or((1, primera.total), |t| (t.desde, t.hasta));
        let mut vistos = BTreeSet::new();
        let (mut actuales, mut pagina, mut cuerpo_html) = (pares.clone(), primera.clone(), html);
        for numero in 1..=leer_hasta {
            s.detener_si_cancelada()?;
            if numero > 1 {
                actuales = sitfa::siguiente_consulta(&actuales, &consulta, &pagina, numero)?;
                cuerpo_html = lote::cuerpo(&s.pedir("search", json!({"pairs": actuales, "timeout": ESPERA_MS}))?, false)?;
                pagina = match sitfa::validar_respuesta(&cuerpo_html, &actuales, &consulta, Some((numero, &primera)))? {
                    Respuesta::ConRegistros(p) => p,
                    Respuesta::SinRegistros => {
                        return Err(Detencion::Consulta(
                            "No se pudieron identificar todos los registros de la pagina.".into(),
                        ))
                    }
                };
            }
            if numero < leer_desde {
                // Página de otro tramo: solo se recorre para llegar a las propias.
                continue;
            }
            let seleccion = vinculos::Seleccion {
                tribunal: perfil.tribunal.clone(),
                screen: "seguimiento".into(),
                tab: pestana.clone(),
            };
            let filas = vinculos::extraer_filas(&cuerpo_html, &seleccion)?;
            // `listing_rows`: el control de filas debe coincidir con el listado validado.
            let mut control = sitfa::Registros::new();
            for v in &filas {
                let clave = super::sitfa::registros::clave(&v.rit, &v.nombre)?;
                *control.entry(clave).or_insert(0) += 1;
            }
            if control != pagina.registros {
                return Err(Detencion::Consulta("El control de filas no coincide con el listado validado.".into()));
            }
            // Filas de ingresos de la consulta inicial; las de otro ingreso verificado no se leen y quedan contadas en la
            // consulta. Una fila sin vínculo verificado sigue su camino (SIN_VINCULO, sin lectura): su ingreso no se sabe.
            let propias: Vec<bool> = filas.iter().map(|v| s.solo_ingresos.as_ref().is_none_or(|solo| {
                !v.bitacora_verificada || v.causa.is_empty() || v.ingreso.is_empty()
                    || solo.contains(&(perfil.tribunal.clone(), v.causa.clone(), v.ingreso.clone()))
            })).collect();
            let ajenas = propias.iter().filter(|p| !**p).count() as u64;
            if ajenas > 0 {
                let previas = s.estado["consultas"][q]["fuera_de_seleccion"].as_u64().unwrap_or(0);
                s.estado["consultas"][q]["fuera_de_seleccion"] = json!(previas + ajenas);
            }
            for (pos, v) in filas.iter().enumerate() {
                if !propias[pos] {
                    continue;
                }
                let mut siguientes = Vec::new();
                if s.rapido {
                    let mut comprobadas = BTreeSet::new();
                    comprobadas.insert((perfil.tribunal.clone(), v.causa.clone(), v.ingreso.clone()));
                    // No cruzar páginas, vínculos dudosos ni duplicados; el contexto DOM sigue siendo el mismo.
                    let proximas = filas[pos + 1..].iter().zip(&propias[pos + 1..]).filter(|(_, p)| **p).map(|(f, _)| f);
                    for proxima in proximas.take(3) {
                        if proxima.tribunal != perfil.tribunal || !proxima.bitacora_verificada || proxima.causa.is_empty() || proxima.ingreso.is_empty()
                            || vistos.contains(&(perfil.tribunal.clone(), proxima.causa.clone(), proxima.ingreso.clone()))
                            || !comprobadas.insert((perfil.tribunal.clone(), proxima.causa.clone(), proxima.ingreso.clone())) { break; }
                        let Ok(p) = proxima.params_bitacora(modalidad) else { break; };
                        siguientes.push(json!(p));
                    }
                }
                leer_fila(s, perfil, pestana, modalidad, q, numero, v, &mut vistos, &siguientes)?;
            }
            s.prefetched.clear();
            let (conexion, cancelar) = (s.conexion, s.cancelar);
            let tribunal_nombre = s.estado["consultas"][q]["tribunal_nombre"].as_str().unwrap_or("").to_string();
            if let Some(h) = s.historia.as_mut() {
                h.pagina(conexion, cancelar, &perfil.tribunal, pestana, modalidad, &tribunal_nombre, numero, &cuerpo_html, &json!(actuales));
            }
            s.estado["consultas"][q]["paginas"] = json!(numero);
            s.persistir(false)?;
        }
        s.estado["consultas"][q]["estado"] = json!("ENUMERADA");
        s.persistir(false)?;
        Ok(())
    })();
    s.prefetched.clear();
    match resultado {
        Ok(()) => Ok(true),
        Err(Detencion::Lote(e)) => {
            s.estado["consultas"][q]["estado"] = json!("INCOMPLETA");
            Err(Detencion::Lote(e))
        }
        Err(Detencion::Consulta(e)) => {
            s.estado["consultas"][q]["estado"] = json!("FALLIDA");
            s.estado["consultas"][q]["error"] = json!(e);
            s.persistir(false)?;
            Ok(!s.cancelar.load(Ordering::SeqCst))
        }
    }
}

/// D-01: el listado de un tramo ya no tiene las páginas con que se planificó el reparto.
pub const LISTADO_CAMBIO: &str =
    "El listado cambió desde la consulta inicial del paquete; este tramo no se leyó para no perder ni repetir filas. Crea un paquete nuevo";

/// `leer_bitacora`: identidad, lectura de la bitácora de la fila y pausa.
#[allow(clippy::too_many_arguments)]
fn leer_fila(
    s: &mut Sesion<'_>,
    perfil: &Perfil,
    pestana: &str,
    modalidad: &str,
    q: usize,
    numero: usize,
    v: &vinculos::Vinculo,
    vistos: &mut BTreeSet<(String, String, String)>,
    siguientes: &[Value],
) -> Result<(), Detencion> {
    s.detener_si_cancelada()?;
    let consulta = &s.estado["consultas"][q];
    let (tribunal_nombre, modalidad_nombre) = (consulta["tribunal_nombre"].clone(), consulta["modalidad_nombre"].clone());
    let mut calendario_abierto = false;
    let mut r = if v.bitacora_verificada {
        v.bitacora_python()
    } else {
        json!({"rit": v.rit, "nombre": v.nombre, "programa": v.programa, "rut": v.rut,
            "vinculo_diagnostico": v.diagnostico_bitacora})
    };
    r["fila"] = json!(v.fila);
    r["tribunal_codigo"] = json!(perfil.tribunal);
    r["tribunal_nombre"] = tribunal_nombre;
    r["modalidad"] = json!(modalidad);
    r["modalidad_nombre"] = modalidad_nombre;
    r["pestana"] = json!(pestana);
    r["pagina"] = json!(numero);
    r["estado"] = json!("PENDIENTE");
    r["error"] = json!("");
    let campo = |r: &Value, k: &str| r[k].as_str().unwrap_or("").to_string();
    let identidad = (perfil.tribunal.clone(), campo(&r, "causa_id"), campo(&r, "ingreso_id"));
    let completa = !identidad.0.is_empty() && !identidad.1.is_empty() && !identidad.2.is_empty();
    if completa && !vistos.insert(identidad.clone()) {
        return Err(Detencion::Consulta("Un ingreso está repetido en el listado; se detuvo esta consulta.".into()));
    }
    let base = json!([pestana, modalidad, [identidad.0, identidad.1, identidad.2], r["rit"], r["nombre"], r["programa"],
        r["rut"], if completa { json!("") } else { r["fila"].clone() }]);
    r["clave"] = json!(sha256(json_python(&base).as_bytes()));
    s.estado["registros"].as_array_mut().unwrap().push(r);
    let i = s.estado["registros"].as_array().unwrap().len() - 1;
    let registros = s.estado["consultas"][q]["registros"].as_u64().unwrap_or(0) + 1;
    s.estado["consultas"][q]["registros"] = json!(registros);
    if !completa {
        s.estado["registros"][i]["estado"] = json!("SIN_VINCULO");
        s.estado["registros"][i]["error"] = json!(format!(
            "La fila no tiene un enlace de bitácora inequívoco. No se construyó una consulta por RIT. Diagnóstico: {}",
            s.estado["registros"][i]["vinculo_diagnostico"].as_str().unwrap_or("NO_VERIFICADO")
        ));
    } else {
        let params = json!({"tipo_popUp": campo(&s.estado["registros"][i], "tipo_popup"), "CRR_IdCausa": identidad.1,
            "COD_Tribunal": perfil.tribunal, "TIP_Consulta": modalidad, "ID_Ingreso": identidad.2,
            "COD_Etapa": campo(&s.estado["registros"][i], "etapa"), "FLG_MejorNinez": campo(&s.estado["registros"][i], "antiguo")});
        s.estado["registros"][i]["params"] = params.clone();
        // La lectura del propio lote retomado tiene prioridad sobre la de otros lotes.
        let reutilizada = match reutilizar_retomada(s, i, &params) {
            Ok(false) => reutilizar_de_otro_lote(s, i, &params),
            otro => otro,
        };
        let apertura = match reutilizada {
            Ok(true) => Ok(false),
            Ok(false) => abrir(s, i, &params, siguientes).map(|()| true),
            Err(e) => Err(e),
        }
        .and_then(|abierta| {
            let con_calendario = s.calendarios
                && PESTANAS_CALENDARIO.contains(&pestana)
                && s.estado["registros"][i]["calendario"].is_array();
            if con_calendario {
                calendario_abierto = leer_calendario(s, i, abierta)?;
            }
            if s.historico {
                calendario_abierto = leer_historico(s, i)? || calendario_abierto;
            }
            Ok(())
        });
        match apertura {
            Ok(()) => {}
            Err(Detencion::Lote(e)) => {
                if s.historico && s.estado["registros"][i].get("historico_lectura").is_none() {
                    s.estado["registros"][i]["historico_lectura"] = json!({"estado": "PENDIENTE", "error": "HISTORICO_TOPE"});
                }
                if s.estado["registros"][i]["estado"] != "LEIDA" {
                    s.estado["registros"][i]["estado"] = json!("PENDIENTE");
                    s.estado["registros"][i]["error"] = json!("Pendiente: se alcanzó el máximo de lecturas del lote.");
                }
                return Err(Detencion::Lote(e));
            }
            Err(Detencion::Consulta(e)) => {
                s.estado["registros"][i]["estado"] = json!("FALLIDA");
                s.estado["registros"][i]["error"] = json!(e);
            }
        }
    }
    if s.historico && s.estado["registros"][i].get("historico_lectura").is_none() {
        s.estado["registros"][i]["historico_lectura"] = json!({"estado": "OMITIDA", "error": "HISTORICO_SIN_VINCULO"});
    }
    let estado = s.estado["registros"][i]["estado"].as_str().unwrap_or("").to_string();
    if estado == "FALLIDA" {
        s.fallas_seguidas += 1;
    } else if estado == "LEIDA" {
        s.fallas_seguidas = 0;
    }
    s.persistir(true)?;
    let r = &s.estado["registros"][i];
    let archivo = r["archivo"].as_str().filter(|a| !a.is_empty()).map(str::to_string).unwrap_or_else(|| estado.clone());
    (s.avance)("diary_progress", json!({"pagina": r["pagina"], "registros": 1, "archivo": archivo, "rit": r["rit"], "estado": estado}));
    if s.fallas_seguidas >= MAX_FALLAS_SEGUIDAS {
        return Err(Detencion::Lote(format!(
            "{MAX_FALLAS_SEGUIDAS} bitácoras seguidas fallaron ({}). Se detuvo el lote para no esperar en cada causa. \
             Revisa la sesión SITFA y usa «Retomar paquete…»: no se vuelve a leer lo ya leído.",
            s.estado["registros"][i]["error"].as_str().unwrap_or("")
        )));
    }
    let reutilizada = s.estado["registros"][i]["reutilizada"] == true;
    let espera = if !s.prefetched.is_empty() { Duration::ZERO }
        else if estado != "SIN_VINCULO" && (!reutilizada || calendario_abierto) { s.pausa() } else { Duration::from_millis(50) };
    let fin = std::time::Instant::now() + espera;
    while std::time::Instant::now() < fin {
        if s.cancelar.load(Ordering::SeqCst) {
            break;
        }
        std::thread::sleep((fin - std::time::Instant::now()).min(Duration::from_millis(20)));
    }
    s.detener_si_cancelada()
}

/// `lectura_bitacoras.load`: manifiesto de un lote de lectura de bitácoras.
fn cargar(ruta: &Path) -> Result<Value, String> {
    let tamano = std::fs::metadata(ruta).map_err(|_| "El archivo no es un lote de lectura de bitácoras.".to_string())?.len();
    if tamano > 32 * 1024 * 1024 {
        return Err("El lote excede el tamaño permitido.".into());
    }
    let datos: Value = serde_json::from_slice(&std::fs::read(ruta).map_err(|e| e.to_string())?)
        .map_err(|_| "El archivo no es un lote de lectura de bitácoras.".to_string())?;
    if datos["version"] != 1 || datos["tipo"] != "BITACORAS_LECTURA" {
        return Err("El archivo no es un lote de lectura de bitácoras.".into());
    }
    Ok(datos)
}

/// `_estructura_reutilizable`: ante cualquier duda sobre los tipos, se relee en SITFA.
fn estructura_reutilizable(r: &Value) -> bool {
    let nombre = r["archivo"].as_str().unwrap_or("");
    let huella = r["sha256"].as_str().unwrap_or("");
    nombre.ends_with(".html")
        && !nombre.contains(['/', '\\'])
        && huella.len() == 64
        && huella.chars().all(|c| "0123456789abcdef".contains(c))
        && r["entradas"].is_u64()
        && r["params"].is_object()
        && r["capturada"].is_string()
}

/// `carpetas_previas`: carpetas «Bitacoras *» (y «*/respaldo/Bitacoras *») del destino, más recientes primero.
/// Telemetría anónima de una sesión (una parte del reparto): duración, conteos por estado y contadores de lectura
/// de la pausa adaptativa. Sin RIT, RUT ni nombres. Nunca detiene el lote: si no se puede escribir, se omite.
pub const TELEMETRIA_LECTURAS: &str = "telemetria_lecturas.json";

fn escribir_telemetria(s: &Sesion<'_>, estado: &str, duracion: Duration, opciones: &Opciones) {
    let registros = s.estado["registros"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let contar = |f: &dyn Fn(&Value) -> &Value| {
        let mut m = BTreeMap::<String, u64>::new();
        for r in registros {
            if let Some(e) = f(r).as_str() {
                *m.entry(e.to_string()).or_default() += 1;
            }
        }
        json!(m)
    };
    let rapido = opciones.rapido.limitado();
    let datos = json!({
        "version": 1,
        "estado": estado,
        "duracion_s": (duracion.as_secs_f64() * 10.0).round() / 10.0,
        "consultas": s.estado["consultas"].as_array().map_or(0, Vec::len),
        "registros": registros.len(),
        "filas_fuera_de_seleccion": s.estado["consultas"].as_array().into_iter().flatten()
            .filter_map(|c| c["fuera_de_seleccion"].as_u64()).sum::<u64>(),
        "registros_por_estado": contar(&|r| &r["estado"]),
        "calendarios_por_estado": contar(&|r| &r["calendario_lectura"]["estado"]),
        "historicos_por_estado": contar(&|r| &r["historico_lectura"]["estado"]),
        "reutilizadas": registros.iter().filter(|r| r["reutilizada"] == true).count(),
        "modo_rapido": {"activado": rapido.activado, "en_uso": s.rapido, "pausa_ms": rapido.pausa_ms, "concurrencia": rapido.concurrencia},
        "lecturas_bitacoras_calendario_historico": s.control_pausa.get().estadistica().a_json(),
        "lecturas_historia": s.historia.as_ref().map(super::historia::LectorHistoria::estadistica_lecturas),
    });
    if let Ok(texto) = serde_json::to_vec_pretty(&datos) {
        let _ = std::fs::write(s.carpeta.join(TELEMETRIA_LECTURAS), texto);
    }
}

pub fn carpetas_previas(base: &Path, actual: Option<&Path>) -> Vec<PathBuf> {
    let Ok(raiz) = base.canonicalize() else { return Vec::new() };
    let actual = actual.and_then(|a| a.canonicalize().ok());
    let mut candidatas: Vec<PathBuf> = Vec::new();
    let es_lote = |p: &Path| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("Bitacoras "));
    if let Ok(entradas) = std::fs::read_dir(&raiz) {
        for e in entradas.flatten() {
            let p = e.path();
            if es_lote(&p) {
                candidatas.push(p.clone());
            }
            if let Ok(respaldo) = std::fs::read_dir(p.join("respaldo")) {
                for r in respaldo.flatten().map(|r| r.path()) {
                    if es_lote(&r) {
                        candidatas.push(r);
                    } else if r.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with("bitacoras-parte-")) {
                        // Bitácoras repartidas entre pestañas: cada parte guarda su lote.
                        candidatas.extend(std::fs::read_dir(&r).into_iter().flatten().flatten().map(|x| x.path()).filter(|x| es_lote(x)));
                    }
                }
            }
        }
    }
    let mut halladas: Vec<(PathBuf, std::time::SystemTime)> = Vec::new();
    for c in candidatas {
        let manifiesto = c.join(MANIFIESTO);
        let enlace = std::fs::symlink_metadata(&c).map(|m| m.file_type().is_symlink()).unwrap_or(true);
        if enlace || !c.is_dir() || !manifiesto.is_file() {
            continue;
        }
        let Ok(resuelta) = c.canonicalize() else { continue };
        if !resuelta.starts_with(&raiz) || actual.as_ref() == Some(&resuelta) {
            continue;
        }
        if let Ok(fecha) = std::fs::metadata(&manifiesto).and_then(|m| m.modified()) {
            if !halladas.iter().any(|(p, _)| p == &resuelta) {
                halladas.push((resuelta, fecha));
            }
        }
    }
    halladas.sort_by_key(|h| std::cmp::Reverse(h.1));
    halladas.into_iter().take(REUTILIZAR_CARPETAS).map(|(p, _)| p).collect()
}

/// `lecturas_reutilizables`: lecturas LEIDA de a lo más `horas` de antigüedad (sin exigir el mismo día); gana la
/// captura más reciente.
pub fn lecturas_reutilizables(
    carpetas: &[PathBuf],
    ahora: chrono::DateTime<chrono::FixedOffset>,
    horas: u32,
) -> BTreeMap<String, (PathBuf, Value)> {
    let mut mejor: BTreeMap<String, (PathBuf, Value, chrono::DateTime<chrono::FixedOffset>)> = BTreeMap::new();
    for carpeta in carpetas {
        let Ok(datos) = cargar(&carpeta.join(MANIFIESTO)) else { continue };
        let registros = ["registros", "anteriores_no_reenumeradas"]
            .iter()
            .flat_map(|k| datos[*k].as_array().cloned().unwrap_or_default());
        for r in registros {
            if r["estado"] != "LEIDA" || !estructura_reutilizable(&r) {
                continue;
            }
            let clave = r["clave"].as_str().unwrap_or("").to_string();
            if clave.is_empty() {
                continue;
            }
            let Ok(capturada) = chrono::DateTime::parse_from_rfc3339(&r["capturada"].as_str().unwrap_or("").replace('Z', "+00:00"))
            else {
                continue;
            };
            let edad = ahora.signed_duration_since(capturada);
            if edad < chrono::Duration::zero() || edad > chrono::Duration::hours(i64::from(horas)) {
                continue;
            }
            if mejor.get(&clave).is_none_or(|(_, _, previa)| capturada > *previa) {
                mejor.insert(clave, (carpeta.clone(), r, capturada));
            }
        }
    }
    mejor.into_iter().map(|(k, (c, r, _))| (k, (c, r))).collect()
}

/// Instantánea local de una lectura anterior: archivo regular, ≤ 8 MiB y con su huella.
fn instantanea(ruta: &Path, huella: &str) -> Option<Vec<u8>> {
    let meta = std::fs::symlink_metadata(ruta).ok()?;
    if !meta.is_file() || meta.len() > 8 * 1024 * 1024 {
        return None;
    }
    let datos = std::fs::read(ruta).ok()?;
    (sha256(&datos) == huella).then_some(datos)
}

fn copiar_lectura(s: &mut Sesion<'_>, i: usize, anterior: &Value, leida: &Value) {
    let r = &s.estado["registros"][i];
    let avisos = advertencias(leida, r["rit"].as_str().unwrap_or(""), r["nombre"].as_str().unwrap_or(""));
    let r = &mut s.estado["registros"][i];
    r["advertencias"] = json!(avisos);
    r["error"] = json!(avisos.join(" "));
    for k in ["archivo", "sha256", "capturada", "entradas"] {
        r[k] = anterior[k].clone();
    }
    r["estado"] = json!("LEIDA");
    r["reutilizada"] = json!(true);
}

/// `_reutilizar_retomada`: la lectura del lote retomado, si su archivo conserva la huella.
fn reutilizar_retomada(s: &mut Sesion<'_>, i: usize, params: &Value) -> Result<bool, Detencion> {
    let clave = s.estado["registros"][i]["clave"].as_str().unwrap_or("").to_string();
    let Some(anterior) = s.antiguos.get(&clave).cloned() else { return Ok(false) };
    if &anterior["params"] != params || !estructura_reutilizable(&anterior) {
        return Ok(false);
    }
    let ruta = s.carpeta.join(anterior["archivo"].as_str().unwrap_or(""));
    let Some(datos) = instantanea(&ruta, anterior["sha256"].as_str().unwrap_or("")) else { return Ok(false) };
    let parametros: BTreeMap<String, String> = serde_json::from_value(params.clone()).map_err(|e| e.to_string())?;
    let leida = lecturas::leer_bitacora(&datos, &parametros, "", "")?;
    copiar_lectura(s, i, &anterior, &leida);
    Ok(true)
}

/// `_reutilizar_de_otro_lote`: copia al lote actual una lectura vigente de otro, comprobando parámetros y huella.
/// Cualquier duda sobre la fuente anterior se resuelve leyendo en SITFA.
fn reutilizar_de_otro_lote(s: &mut Sesion<'_>, i: usize, params: &Value) -> Result<bool, Detencion> {
    let clave = s.estado["registros"][i]["clave"].as_str().unwrap_or("").to_string();
    let Some((carpeta, anterior)) = s.ajenas.get(&clave).cloned() else { return Ok(false) };
    if &anterior["params"] != params || !estructura_reutilizable(&anterior) {
        return Ok(false);
    }
    let nombre = anterior["archivo"].as_str().unwrap_or("").to_string();
    let Some(datos) = instantanea(&carpeta.join(&nombre), anterior["sha256"].as_str().unwrap_or("")) else {
        return Ok(false);
    };
    let parametros: BTreeMap<String, String> = serde_json::from_value(params.clone()).map_err(|e| e.to_string())?;
    let Ok(leida) = lecturas::leer_bitacora(&datos, &parametros, "", "") else { return Ok(false) };
    let destino = s.carpeta.join(&nombre);
    if destino.exists() {
        if std::fs::read(&destino).ok().as_deref() != Some(datos.as_slice()) {
            return Err(Detencion::Consulta("El archivo local de bitácora cambió.".into()));
        }
    } else {
        lote::guardar_exclusivo(&destino, &datos)?;
    }
    copiar_lectura(s, i, &anterior, &leida);
    let origen = carpeta.strip_prefix(&s.base_ajenas).unwrap_or(&carpeta);
    let origen = origen.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
    s.estado["registros"][i]["reutilizada_de"] = json!({"carpeta": origen, "capturada": anterior["capturada"]});
    Ok(true)
}

/// `Counter` de los estados del histórico de los registros que lo tienen.
fn conteo_historicos(registros: &[Value]) -> Value {
    let mut c: BTreeMap<String, usize> = BTreeMap::new();
    for r in registros.iter().filter_map(|r| r["historico_lectura"]["estado"].as_str()) {
        *c.entry(r.to_string()).or_default() += 1;
    }
    json!(c)
}

/// `anonymous_diagnostic`: resumen apto para compartir; nunca reproduce filas, identificadores ni HTML.
pub fn diagnostico_anonimo(datos: &Value) -> Value {
    const ESTADOS: [&str; 4] = ["LEIDA", "FALLIDA", "SIN_VINCULO", "PENDIENTE"];
    const VINCULOS: [&str; 3] =
        ["SIN_ACCION_OBSERVACIONES", "MULTIPLES_ACCIONES_OBSERVACIONES", "ACCION_OBSERVACIONES_NO_VERIFICADA"];
    const EXTENSION: [&str; 6] = ["DIARY_CONTEXT", "DIARY_LINK", "DIARY_IDENTITY", "DIARY_NETWORK", "DIARY_TIMEOUT", "DIARY_RESPONSE"];
    static VERSION: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"^[0-9]{1,3}(?:\.[0-9]{1,3}){2}(?:\.dev[0-9]{1,5})?$").unwrap());
    static COMMIT: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"^[0-9a-fA-F]{40}$").unwrap());
    let version = |v: &Value| {
        let t = v.as_str().unwrap_or("");
        if VERSION.is_match(t) { t.to_string() } else { "NO_VERIFICADA".into() }
    };
    let commit = |v: &Value| {
        let t = v.as_str().unwrap_or("");
        if COMMIT.is_match(t) { t.to_lowercase() } else { "NO_VERIFICADO".into() }
    };
    let estado = |v: &Value| v.as_str().filter(|e| ESTADOS.contains(e)).unwrap_or("OTRO").to_string();
    let contar = |it: &mut dyn Iterator<Item = String>| {
        let mut c: BTreeMap<String, u64> = BTreeMap::new();
        for k in it {
            *c.entry(k).or_default() += 1;
        }
        json!(c)
    };
    let registros = datos["registros"].as_array().cloned().unwrap_or_default();
    let estados = contar(&mut registros.iter().map(|r| estado(&r["estado"])));
    let vinculos = contar(&mut registros.iter().filter(|r| r["estado"] == "SIN_VINCULO").map(|r| {
        r["vinculo_diagnostico"].as_str().filter(|v| VINCULOS.contains(v)).unwrap_or("NO_ESPECIFICADO").to_string()
    }));
    let extension = contar(&mut registros.iter().filter(|r| r["estado"] == "FALLIDA").map(|r| {
        r["diagnostico"]["codigo_extension"].as_str().filter(|c| EXTENSION.contains(c)).unwrap_or("OTRA_FALLA").to_string()
    }));
    let consultas: Vec<Value> = datos["consultas"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|q| {
            let (t, m, p) = (q["tribunal"].as_str().unwrap_or(""), q["modality"].as_str().unwrap_or(""), q["tab"].as_str().unwrap_or(""));
            let subconjunto: Vec<&Value> = registros
                .iter()
                .filter(|r| r["tribunal_codigo"] == t && r["modalidad"] == m && r["pestana"] == p)
                .collect();
            let estado_consulta = q["estado"].as_str().unwrap_or("");
            json!({
                "tribunal_codigo": if !t.is_empty() && t.chars().all(|c| c.is_ascii_digit()) { t } else { "NO_VERIFICADO" },
                "modalidad_codigo": if ["1", "2", "3", "4"].contains(&m) { m } else { "NO_VERIFICADA" },
                "pestana": if ["Espera", "Cumplimiento", "Informes", "Egresados"].contains(&p) { p } else { "NO_VERIFICADA" },
                "estado_consulta": if ["ENUMERADA", "SIN_REGISTROS", "FALLIDA", "EN_CURSO"].contains(&estado_consulta) {
                    estado_consulta
                } else {
                    "OTRO"
                },
                "paginas": q["paginas"].as_u64().unwrap_or(0),
                "registros": subconjunto.len(),
                "estados": contar(&mut subconjunto.iter().map(|r| estado(&r["estado"]))),
            })
        })
        .collect();
    let lote = datos["estado"].as_str().filter(|e| ["COMPLETA", "INCOMPLETA", "CANCELADA", "EN_CURSO"].contains(e));
    json!({
        "tipo": "BITACORAS_DIAGNOSTICO_ANONIMO", "version": 1, "estado_lote": lote.unwrap_or("OTRO"),
        "descargador_version": version(&datos["origen"]["version"]), "descargador_commit": commit(&datos["origen"]["commit"]),
        "extension_version": version(&datos["extension"]["version"]), "registros": registros.len(), "estados": estados,
        "diagnosticos_sin_vinculo": vinculos, "errores_extension": extension, "consultas": consultas,
        "anteriores_no_reenumeradas": datos["anteriores_no_reenumeradas"].as_array().map_or(0, Vec::len),
        "contiene_identificadores_personales": false,
    })
}

/// Clasifica el detalle de lectura, incluidos los controles guardados con versiones anteriores.
pub(super) fn codigo_calendario(error: &str) -> &'static str {
    const CODIGOS_CALENDARIO: &[(&str, &str)] = &[
        ("Fecha Proyección", "CAL_FECHA_PROYECCION"),
        ("fecha ilegible", "CAL_FECHA_ILEGIBLE"),
        ("no concuerdan", "CAL_ESTADO_FECHA"),
        ("Estado de calendario no reconocido", "CAL_ESTADO"),
        ("estructura del calendario", "CAL_ESTRUCTURA"),
        ("Fila de calendario incompleta", "CAL_FILA"),
        ("máximo de lecturas", "CAL_TOPE"),
        ("no corresponde al ingreso", "CAL_OTRO_INGRESO"),
        ("incompleta", "CAL_INCOMPLETA"),
        ("ingreso de SITFA", "CAL_SESION"),
        ("no coincide con la solicitud", "CAL_RESPUESTA"),
        ("formulario del calendario", "CAL_FORMULARIO"),
        ("Campo ausente o repetido", "CAL_CAMPO"),
        ("enlace del calendario", "CAL_ENLACE"),
    ];
    CODIGOS_CALENDARIO.iter().find(|(fragmento, _)| error.contains(fragmento)).map_or("CAL_OTRA", |(_, codigo)| *codigo)
}

/// Extensión de Flow Rust: estados y códigos fijos de error, para compartir sin identificadores ni texto libre.
pub fn diagnostico_calendarios(datos: &Value) -> Value {
    let registros = datos["registros"].as_array().cloned().unwrap_or_default();
    let contar = |it: &mut dyn Iterator<Item = String>| {
        let mut c: BTreeMap<String, u64> = BTreeMap::new();
        for k in it {
            *c.entry(k).or_default() += 1;
        }
        json!(c)
    };
    let estado_lectura = |v: &Value| ["LEIDA", "FALLIDA", "PENDIENTE"].iter().find(|e| v == **e).map_or("OTRO", |e| *e).to_string();
    let calendarios = contar(&mut registros.iter().filter(|r| r["calendario"].is_array()).map(|r| {
        if r["calendario_lectura"].is_object() { estado_lectura(&r["calendario_lectura"]["estado"]) } else { "NO_INTENTADO".into() }
    }));
    let errores_calendario = contar(&mut registros.iter().filter(|r| matches!(r["calendario_lectura"]["estado"].as_str(), Some("FALLIDA" | "PENDIENTE"))).map(|r| {
        let texto = r["calendario_lectura"]["error"].as_str().unwrap_or("");
        codigo_calendario(texto).to_string()
    }));
    let historicos = contar(&mut registros.iter().filter(|r| r["historico_lectura"].is_object()).map(|r| estado_lectura(&r["historico_lectura"]["estado"])));
    // Decisión 3A: filas apartadas de calendarios leídos (solo el código cerrado, nunca la fila ni sus fechas).
    let filas_apartadas = contar(&mut registros.iter().flat_map(|r| r["calendario_lectura"]["advertencias"].as_array().cloned().unwrap_or_default())
        .map(|a| if a["codigo"] == lecturas::CAL_FILA_ESTADO_FECHA { lecturas::CAL_FILA_ESTADO_FECHA } else { "CAL_OTRA" }.to_string()));
    json!({
        "tipo": "CALENDARIOS_DIAGNOSTICO_ANONIMO", "version": 1, "registros": registros.len(), "calendarios": calendarios,
        "errores_calendario": errores_calendario, "filas_apartadas": filas_apartadas, "historicos": historicos,
        "contiene_identificadores_personales": false,
    })
}

/// D-02: esperas antes del primer y segundo reintento de una lectura de histórico o calendario con falla transitoria.
pub(super) const ESPERAS_REINTENTO: [Duration; 2] = [Duration::from_millis(600), Duration::from_millis(1800)];

/// Código cerrado de la extensión o del puente: desde su texto fijo (puente real) o el código literal.
fn codigo_extension(error: &str) -> Option<&'static str> {
    super::codigo_de_error(error).or_else(|| {
        let literal = error.trim();
        super::mensaje_codigo(literal).and_then(super::codigo_de_error)
    })
}

/// D-02: falla de red, plazo o pestaña que vale la pena reintentar en la misma ventana de lectura.
fn transitoria(error: &str) -> bool {
    matches!(
        codigo_extension(error),
        Some("HISTORICO_TIMEOUT" | "HISTORICO_NETWORK" | "CALENDAR_TIMEOUT" | "CALENDAR_NETWORK" | "LOCAL_TIMEOUT"
            | "LOCAL_SIN_RESPUESTA" | "SITFA_TIMEOUT" | "SITFA_HTTP" | "TAB_DISCARDED")
    ) || lote::es_error_transitorio(error)
}

/// D-02: código real de una falla del Ingreso Histórico. Lo que no viene de la extensión (respaldo local, respuesta
/// que no coincide) conserva los códigos de Flow Python.
pub(super) fn codigo_historico(error: &str) -> &'static str {
    match codigo_extension(error) {
        Some(c @ ("HISTORICO_RESPONSE" | "HISTORICO_LINK" | "HISTORICO_NETWORK" | "HISTORICO_TIMEOUT"
            | "HISTORICO_IDENTITY" | "HISTORICO_CONTEXT")) => c,
        Some("LOCAL_TIMEOUT" | "SITFA_TIMEOUT") => "HISTORICO_TIMEOUT",
        Some("LOCAL_SIN_RESPUESTA" | "LOCAL_CERRADA" | "LOCAL_SIN_CONEXION" | "SITFA_HTTP" | "TAB_DISCARDED" | "TAB_MISSING"
            | "TAB_NOT_SITFA" | "SITE_ACCESS") => "HISTORICO_NETWORK",
        _ if error == "HISTORICO_RESPONSE" => "HISTORICO_RESPONSE",
        _ if error.contains("La extensión no respondió a tiempo") => "HISTORICO_TIMEOUT",
        _ if error.contains("No se pudo recibir la respuesta completa de la extensión") => "HISTORICO_NETWORK",
        _ => "HISTORICO_RESPALDO_INVALIDO",
    }
}

/// D-02: pide una ventana de lectura con hasta dos reintentos ante fallas transitorias (600 ms y 1.800 ms, cancelables).
fn pedir_con_reintentos(s: &mut Sesion<'_>, comando: &str, payload: Value) -> Result<Value, Detencion> {
    let mut intento = 0;
    loop {
        match s.pedir(comando, payload.clone()) {
            Ok(r) => return Ok(r),
            Err(e) if intento < ESPERAS_REINTENTO.len() && transitoria(&e) => {
                let fin = std::time::Instant::now() + ESPERAS_REINTENTO[intento];
                while std::time::Instant::now() < fin && !s.cancelar.load(Ordering::SeqCst) {
                    std::thread::sleep((fin - std::time::Instant::now()).min(Duration::from_millis(20)));
                }
                s.detener_si_cancelada()?;
                intento += 1;
                s.aperturas += 1;
            }
            Err(e) => return Err(Detencion::Consulta(e)),
        }
    }
}

/// `persona_por_rut`: clave de persona cuando la fila no trae `SITFA_PERSONA_RUS`. Es una huella, no el RUT.
pub fn persona_por_rut(rut: &str) -> String {
    format!("rut-{}", &sha256(rut.as_bytes())[..20])
}

/// `_leer_historico`: el Ingreso Histórico Protección de la persona de la fila. Una falla solo deja el histórico
/// FALLIDO; nunca invalida la bitácora ya leída. Devuelve si se abrió una ventana.
fn leer_historico(s: &mut Sesion<'_>, i: usize) -> Result<bool, Detencion> {
    static RUT: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"^[0-9]{6,9}[0-9K]$").unwrap());
    let r = s.estado["registros"][i].clone();
    // D-02: un tribunal con fallas puntuales no suspende el histórico de los tribunales siguientes.
    let tribunal = r["tribunal_codigo"].as_str().map_or_else(|| r["tribunal_codigo"].to_string(), str::to_string);
    if tribunal != s.historico_tribunal {
        s.historico_tribunal = tribunal;
        s.historicos_fallidos = 0;
        s.historico_suspendido = false;
    }
    let rut = lecturas::rut_canonico(r["rut"].as_str().unwrap_or(""));
    if !RUT.is_match(&rut) {
        s.estado["registros"][i]["historico_lectura"] = json!({"estado": "FALLIDA", "error": "HISTORICO_RUT"});
        return Ok(false);
    }
    let huella = persona_por_rut(&rut);
    let person_id = r["persona_id"].as_str().filter(|p| !p.is_empty()).map(str::to_string).unwrap_or_else(|| huella.clone());
    let campos = json!({"tribunal": r["tribunal_codigo"], "tribunal_nombre": r["tribunal_nombre"].as_str().unwrap_or(""),
        "person_id": person_id});
    let persona = json!({"tribunal": r["tribunal_codigo"], "tribunal_nombre": r["tribunal_nombre"].as_str().unwrap_or(""),
        "person_id": person_id, "rut": rut});
    let ahora = chrono::Local::now().fixed_offset().format("%Y-%m-%dT%H:%M:%S%.6f%:z").to_string();
    let mut base = campos.clone();
    for (k, v) in [("origen", json!("AUTOMATICA")), ("rut_hash", json!(huella)), ("leida", json!(ahora)),
        ("ownership", json!("INCIERTA")), ("filas", json!([]))]
    {
        base[k] = v;
    }
    let mut abierto = false;
    let carpeta = s.carpeta.clone();
    let resultado = (|| -> Result<Value, Detencion> {
        if s.historicos.is_none() {
            let previas = super::historico::cargar(&carpeta, &s.ahora.to_rfc3339())?;
            s.historicos = Some(
                previas
                    .into_iter()
                    .filter(|e| {
                        e["rut_hash"].as_str().is_some_and(|h| !h.is_empty())
                            && e["ownership"] == "VERIFICADA"
                            && matches!(e["estado"].as_str(), Some("LEIDA" | "VACIA_COMPROBADA"))
                    })
                    .map(|e| (e["rut_hash"].as_str().unwrap().to_string(), e))
                    .collect(),
            );
        }
        let previa = s.historicos.as_ref().and_then(|h| h.get(&huella)).cloned();
        let mut entrada = if let Some(mut p) = previa {
            for (k, v) in campos.as_object().unwrap() {
                p[k] = v.clone();
            }
            p
        } else if s.historico_suspendido {
            let mut e = base.clone();
            e["estado"] = json!("OMITIDA");
            e["error"] = json!("HISTORICO_SUSPENDIDO");
            e
        } else {
            if s.aperturas >= MAX_LECTURAS_POR_LOTE {
                s.estado["registros"][i]["historico_lectura"] = json!({"estado": "PENDIENTE", "error": "HISTORICO_TOPE"});
                return Err(Detencion::Lote(format!("Se alcanzó el máximo de {MAX_LECTURAS_POR_LOTE} lecturas por lote.")));
            }
            if !s.pausa().is_zero() {
                let fin = std::time::Instant::now() + s.pausa();
                while std::time::Instant::now() < fin && !s.cancelar.load(Ordering::SeqCst) {
                    std::thread::sleep((fin - std::time::Instant::now()).min(Duration::from_millis(20)));
                }
            }
            s.detener_si_cancelada()?;
            s.aperturas += 1;
            abierto = true;
            let params = json!({"tribunal": persona["tribunal"], "rut": rut});
            let respuesta = pedir_con_reintentos(s, "historico_open", json!({"params": params, "timeout": ESPERA_MS}))?;
            let datos = lote::cuerpo(&respuesta, false)?;
            if datos.len() > super::historico::MAX_BYTES
                || respuesta["digest"].as_str() != Some(sha256(&datos).as_str())
                || respuesta["params"] != params
            {
                return Err(Detencion::Consulta("HISTORICO_RESPONSE".into()));
            }
            let capturada = respuesta["startedAt"].as_str().unwrap_or("").to_string();
            let e = super::historico::capturar(&carpeta, &datos, &persona, &capturada, &huella)?;
            if e["estado"] == "FALLIDA" {
                super::historico::guardar_estructura(&carpeta, &datos);
            }
            return Ok(e);
        };
        super::historico::guardar_entrada(&carpeta, &mut entrada)?;
        Ok(entrada)
    })();
    let entrada = match resultado {
        Ok(e) => e,
        Err(Detencion::Lote(e)) => return Err(Detencion::Lote(e)),
        Err(Detencion::Consulta(e)) => {
            // D-02 (diferencia declarada con Flow Python, que anota «HISTORICO_RESPALDO_INVALIDO» para toda excepción
            // sin código): se conserva el código real de la extensión (plazo, red, enlace, identidad).
            let codigo = codigo_historico(&e);
            let mut entrada = base.clone();
            entrada["estado"] = json!("FALLIDA");
            entrada["error"] = json!(codigo);
            let _ = super::historico::guardar_entrada(&carpeta, &mut entrada);
            entrada
        }
    };
    s.estado["registros"][i]["historico_lectura"] = json!({
        "estado": entrada["estado"], "person_id": person_id, "ownership": entrada["ownership"],
        "error": entrada["error"].as_str().unwrap_or(""), "programas": entrada["filas"].as_array().map_or(0, Vec::len),
    });
    if abierto {
        if entrada["estado"] == "FALLIDA" || entrada["ownership"] != "VERIFICADA" {
            s.historicos_fallidos += 1;
            if s.historicos_fallidos >= MAX_HISTORICOS_FALLIDOS_SEGUIDOS {
                s.historico_suspendido = true;
                (s.avance)("warning", json!(format!("Falló el Ingreso Histórico en {MAX_HISTORICOS_FALLIDOS_SEGUIDOS} ventanas seguidas. \
                    Ahora se suspende el histórico. Las bitácoras siguen.")));
            }
        } else {
            s.historicos_fallidos = 0;
        }
        // D-02: una falla transitoria no se recuerda; si la persona reaparece en otra fila, se vuelve a leer.
        let transitoria = entrada["estado"] == "FALLIDA" && matches!(entrada["error"].as_str(), Some("HISTORICO_TIMEOUT" | "HISTORICO_NETWORK"));
        if let Some(h) = s.historicos.as_mut().filter(|_| !transitoria) {
            h.insert(huella, entrada);
        }
    }
    Ok(abierto)
}

/// `reutilizar_calendario`: al retomar, el calendario ya leído del mismo ingreso si su archivo conserva la huella.
fn reutilizar_calendario(s: &mut Sesion<'_>, i: usize, args: &Value) -> bool {
    let clave = s.estado["registros"][i]["clave"].as_str().unwrap_or("").to_string();
    let anterior = s.antiguos.get(&clave).map(|r| r["calendario_lectura"].clone()).unwrap_or(Value::Null);
    if anterior["estado"] != "LEIDA" || &anterior["args"] != args {
        return false;
    }
    let nombre = anterior["archivo"].as_str().unwrap_or("").to_string();
    static NOMBRE: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"^calendario-[0-9a-f]{24}-[0-9a-f]{16}\.html$").unwrap());
    if !NOMBRE.is_match(&nombre) {
        return false;
    }
    let Some(datos) = instantanea(&s.carpeta.join(&nombre), anterior["sha256"].as_str().unwrap_or("")) else {
        return false;
    };
    let Ok(argumentos) = serde_json::from_value::<Vec<String>>(args.clone()) else { return false };
    let Ok(leido) = lecturas::leer_calendario(&datos, &argumentos, "", "") else { return false };
    let lectura = &mut s.estado["registros"][i]["calendario_lectura"];
    lectura["estado"] = json!("LEIDA");
    lectura["archivo"] = json!(nombre);
    lectura["sha256"] = anterior["sha256"].clone();
    lectura["capturada"] = json!(anterior["capturada"].as_str().unwrap_or(""));
    lectura["proyecciones"] = leido["proyecciones"].clone();
    if leido["advertencias"].is_array() {
        lectura["advertencias"] = leido["advertencias"].clone();
    }
    lectura["reutilizada"] = json!(true);
    true
}

/// `_leer_calendario`: el calendario del ingreso tras su bitácora; una falla aquí no invalida la bitácora leída.
/// Devuelve si se abrió una ventana.
fn leer_calendario(s: &mut Sesion<'_>, i: usize, pausar: bool) -> Result<bool, Detencion> {
    let args = s.estado["registros"][i]["calendario"].clone();
    s.estado["registros"][i]["calendario_lectura"] = json!({"estado": "PENDIENTE", "args": args});
    if reutilizar_calendario(s, i, &args) {
        return Ok(false);
    }
    if s.aperturas >= MAX_LECTURAS_POR_LOTE {
        s.estado["registros"][i]["calendario_lectura"]["error"] = json!("Pendiente: se alcanzó el máximo de lecturas del lote.");
        return Err(Detencion::Lote(format!(
            "Se alcanzó el máximo de {MAX_LECTURAS_POR_LOTE} lecturas por lote. Usa «Más › Retomar paquete…» (o \
             «Reintentar lecturas fallidas…») para continuar."
        )));
    }
    if pausar && !s.pausa().is_zero() {
        let fin = std::time::Instant::now() + s.pausa();
        while std::time::Instant::now() < fin && !s.cancelar.load(Ordering::SeqCst) {
            std::thread::sleep((fin - std::time::Instant::now()).min(Duration::from_millis(20)));
        }
        s.detener_si_cancelada()?;
    }
    s.aperturas += 1;
    let clave = s.estado["registros"][i]["clave"].as_str().unwrap_or("").to_string();
    let pedida = match pedir_con_reintentos(s, "calendar_open", json!({"args": args, "timeout": ESPERA_MS})) {
        Err(Detencion::Lote(e)) => return Err(Detencion::Lote(e)),
        Err(Detencion::Consulta(e)) => Err(e),
        Ok(r) => Ok(r),
    };
    let lectura = (|| -> Result<Value, String> {
        let respuesta = pedida?;
        let datos = lote::cuerpo(&respuesta, false)?;
        let huella = sha256(&datos);
        if datos.len() > 8 * 1024 * 1024 || respuesta["digest"].as_str() != Some(huella.as_str()) || respuesta["args"] != args {
            return Err("La respuesta del calendario no coincide con la solicitud.".into());
        }
        let capturada = respuesta["startedAt"].as_str().unwrap_or("").to_string();
        chrono::DateTime::parse_from_rfc3339(&capturada.replace('Z', "+00:00"))
            .map_err(|_| "La fecha de la lectura del calendario no es válida.".to_string())?;
        let argumentos: Vec<String> = serde_json::from_value(args.clone()).map_err(|e| e.to_string())?;
        let leido = lecturas::leer_calendario(&datos, &argumentos, "", "")?;
        if clave.len() < 24 || !clave.is_ascii() {
            return Err("Clave de registro inválida para el calendario.".into());
        }
        let nombre = format!("calendario-{}-{}.html", &clave[..24], &huella[..16]);
        let ruta = s.carpeta.join(&nombre);
        if ruta.exists() {
            if std::fs::read(&ruta).map_err(|e| e.to_string())? != datos {
                return Err("El archivo local del calendario cambió.".into());
            }
        } else {
            lote::guardar_exclusivo(&ruta, &datos)?;
        }
        let mut v = json!({"archivo": nombre, "sha256": huella, "capturada": capturada, "proyecciones": leido["proyecciones"]});
        // Decisión 3A: filas apartadas por estado y fecha incoherentes; el resto del calendario queda LEIDA.
        if leido["advertencias"].is_array() {
            v["advertencias"] = leido["advertencias"].clone();
        }
        Ok(v)
    })();
    let destino = &mut s.estado["registros"][i]["calendario_lectura"];
    match lectura {
        Ok(v) => {
            destino["estado"] = json!("LEIDA");
            for (k, x) in v.as_object().unwrap() {
                destino[k] = x.clone();
            }
        }
        Err(e) => {
            destino["estado"] = json!("FALLIDA");
            destino["error"] = json!(e);
        }
    }
    Ok(true)
}

/// `_abrir_bitacora`: `diary_open`, cotejo de huella, parámetros y fecha, lectura e instantánea local exclusiva.
fn abrir(s: &mut Sesion<'_>, i: usize, params: &Value, siguientes: &[Value]) -> Result<(), Detencion> {
    let respuesta = if s.prefetched.front().is_some_and(|(p, _)| p == params) {
        s.prefetched.pop_front().ok_or_else(|| "No se identificó la lectura pendiente.".to_string())?.1?
    } else {
        s.prefetched.clear();
        if s.aperturas >= MAX_LECTURAS_POR_LOTE {
            return Err(Detencion::Lote(format!("Se alcanzó el máximo de {MAX_LECTURAS_POR_LOTE} lecturas por lote. Usa «Más › Retomar paquete…» (o «Reintentar lecturas fallidas…») para continuar.")));
        }
        s.aperturas += 1;
        s.pedir("diary_open", json!({"params": params, "timeout": ESPERA_MS}))?
    };
    let carpeta = s.carpeta.clone();
    let r = s.estado["registros"][i].clone();
    let params = params.clone();
    let procesar = move || procesar_bitacora(&respuesta, &params, &r, &carpeta);
    let resultado = if s.rapido && s.prefetched.is_empty() && !siguientes.is_empty() {
        // Solo un trabajador CPU a la vez. El manifiesto se modifica en el hilo dueño, en orden de fila.
        std::thread::scope(|scope| {
            let trabajo = scope.spawn(procesar);
            s.preparar_siguientes(siguientes);
            trabajo.join().map_err(|_| Detencion::Consulta("Falló el procesamiento local de la bitácora.".into()))?
        })
    } else { procesar() };
    if resultado.is_err() { let mut p = s.control_pausa.get(); p.observar(Duration::ZERO, false); s.control_pausa.set(p); }
    let campos = resultado?;
    if let Some(destino) = s.estado["registros"][i].as_object_mut() { destino.extend(campos); }
    Ok(())
}

fn procesar_bitacora(respuesta: &Value, params: &Value, r: &Value, carpeta: &Path) -> Result<Map<String, Value>, Detencion> {
    let datos = lote::cuerpo(respuesta, false)?;
    let huella = sha256(&datos);
    if datos.len() > 8 * 1024 * 1024 || respuesta["digest"].as_str() != Some(huella.as_str()) || &respuesta["params"] != params {
        return Err(Detencion::Consulta("La respuesta de bitácora no coincide con la solicitud.".into()));
    }
    let capturada = respuesta["startedAt"].as_str().unwrap_or("").to_string();
    chrono::DateTime::parse_from_rfc3339(&capturada.replace('Z', "+00:00"))
        .map_err(|_| Detencion::Consulta("La fecha de la lectura de bitácora no es válida.".into()))?;
    let parametros: BTreeMap<String, String> = serde_json::from_value(params.clone()).map_err(|e| e.to_string())?;
    let leida = lecturas::leer_bitacora(&datos, &parametros, "", &capturada)?;
    let avisos = advertencias(&leida, r["rit"].as_str().unwrap_or(""), r["nombre"].as_str().unwrap_or(""));
    let clave = r["clave"].as_str().filter(|c| c.len() == 64 && c.bytes().all(|b| b.is_ascii_hexdigit())).ok_or_else(|| "Huella de registro inválida.".to_string())?;
    let nombre = format!("bitacora-{}-{}.html", &clave[..24], &huella[..16]);
    let ruta = carpeta.join(&nombre);
    if ruta.exists() {
        if std::fs::read(&ruta).map_err(|e| e.to_string())? != datos {
            return Err(Detencion::Consulta("El archivo local de bitácora cambió.".into()));
        }
    } else {
        lote::guardar_exclusivo(&ruta, &datos)?;
    }
    Ok(Map::from_iter([
        ("error".into(), json!(avisos.join(" "))),
        ("advertencias".into(), json!(avisos)),
        ("estado".into(), json!("LEIDA")),
        ("archivo".into(), json!(nombre)),
        ("sha256".into(), json!(huella)),
        ("capturada".into(), json!(capturada)),
        ("entradas".into(), json!(leida["entries"].as_array().map_or(0, Vec::len))),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    /// Extensión de Flow Rust: estados y códigos de calendario e histórico, sin texto libre.
    #[test]
    fn diagnostico_cuenta_calendarios_e_historicos_sin_texto_libre() {
        let datos = json!({"estado": "COMPLETA", "consultas": [], "registros": [
            {"estado": "LEIDA", "calendario": [1], "historico_lectura": {"estado": "LEIDA"},
             "calendario_lectura": {"estado": "FALLIDA", "error": "El calendario contiene una fecha ilegible en «Fecha Informe» (forma «- x -»)."}},
            {"estado": "LEIDA", "calendario": [1], "calendario_lectura": {"estado": "LEIDA",
             "advertencias": [{"codigo": "CAL_FILA_ESTADO_FECHA", "fila": 2, "estado": "ENVIADO"}]}},
            {"estado": "LEIDA", "calendario": [1], "calendario_lectura": {"estado": "PENDIENTE", "error": "Pendiente: se alcanzó el máximo de lecturas del lote."}},
            {"estado": "LEIDA", "calendario": [1]},
            {"estado": "LEIDA"}]});
        let d = diagnostico_calendarios(&datos);
        assert_eq!(d["calendarios"], json!({"FALLIDA": 1, "LEIDA": 1, "NO_INTENTADO": 1, "PENDIENTE": 1}));
        assert_eq!(d["errores_calendario"], json!({"CAL_FECHA_ILEGIBLE": 1, "CAL_TOPE": 1}));
        assert_eq!(d["filas_apartadas"], json!({"CAL_FILA_ESTADO_FECHA": 1}));
        assert_eq!(d["historicos"], json!({"LEIDA": 1}));
        assert!(!d.to_string().contains("Fecha Informe"));
    }

    /// Reproduce las respuestas que Flow Python recibió del puente ficticio, en el mismo orden.
    struct Guion {
        pasos: Vec<Value>,
        pedidos: RefCell<Vec<Value>>,
    }

    impl Conexion for Guion {
        fn llamar(&self, comando: &str, payload: Value, _plazo: Duration) -> Result<Value, String> {
            let n = self.pedidos.borrow().len();
            self.pedidos.borrow_mut().push(json!({"comando": comando, "payload": payload}));
            let paso = self.pasos.get(n).ok_or_else(|| format!("orden {n} ({comando}) fuera del guion de Python"))?;
            if paso["comando"] != comando {
                return Err(format!("orden {n}: Rust pide {comando}, Python pidió {}", paso["comando"]));
            }
            match paso.get("respuesta") {
                Some(r) => Ok(r.clone()),
                None => Err(paso["error"].as_str().unwrap_or("error del puente").to_string()),
            }
        }
    }

    /// Guion de Python más las ventanas de histórico que Flow Rust abre de más por una diferencia declarada
    /// (D-02, reinicio de fallas por tribunal): responde con la última ventana del guion y la deja aparte.
    struct GuionConExtras {
        guion: Guion,
        extras: RefCell<Vec<Value>>,
    }

    impl Conexion for GuionConExtras {
        fn llamar(&self, comando: &str, payload: Value, plazo: Duration) -> Result<Value, String> {
            let n = self.guion.pedidos.borrow().len();
            if comando == "historico_open" && self.guion.pasos.get(n).is_some_and(|p| p["comando"] != "historico_open") {
                let plantilla = self.guion.pasos[..n].iter().rev()
                    .find(|p| p["comando"] == "historico_open" && p.get("respuesta").is_some())
                    .ok_or("histórico extra sin una ventana previa en el guion")?;
                let mut respuesta = plantilla["respuesta"].clone();
                respuesta["params"] = payload["params"].clone();
                self.extras.borrow_mut().push(payload);
                return Ok(respuesta);
            }
            self.guion.llamar(comando, payload, plazo)
        }
    }

    /// `null` (Python) y `{}` (Rust) son la misma orden sin datos.
    fn sin_vacio(v: &Value) -> Value {
        if v.is_null() || v.as_object().is_some_and(Map::is_empty) {
            Value::Null
        } else {
            v.clone()
        }
    }

    fn instantaneas(carpeta: &Path) -> BTreeMap<String, String> {
        let mut m = BTreeMap::new();
        for e in std::fs::read_dir(carpeta).unwrap().flatten() {
            let nombre = e.file_name().to_string_lossy().to_string();
            if nombre.ends_with(".html") {
                m.insert(nombre, sha256(&std::fs::read(e.path()).unwrap()));
            }
        }
        m
    }

    /// `historia/`: manifiesto, diagnóstico y estructura anónima de Escritos, más las huellas de las ventanas.
    fn historias(carpeta: &Path) -> Value {
        let mut salida = Map::new();
        for nombre in ["historias.json", "diagnostico_historia.json", "estructura_escritos.json"] {
            if let Ok(b) = std::fs::read(carpeta.join("historia").join(nombre)) {
                salida.insert(nombre.into(), serde_json::from_slice(&b).unwrap());
            }
        }
        let mut ventanas = Map::new();
        if let Ok(d) = std::fs::read_dir(carpeta.join("historia")) {
            for e in d.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                if n.starts_with("historia-") && n.ends_with(".html") {
                    ventanas.insert(n, json!(sha256(&std::fs::read(e.path()).unwrap())));
                }
            }
        }
        salida.insert("ventanas".into(), Value::Object(ventanas));
        Value::Object(salida)
    }

    /// `historico.json` (con `leida` declarada en las entradas sin respaldo), estructura anónima y respaldos.
    fn historicos(carpeta: &Path) -> Value {
        let mut salida = Map::new();
        if let Ok(b) = std::fs::read(carpeta.join("historico.json")) {
            let mut datos: Value = serde_json::from_slice(&b).unwrap();
            for e in datos["capturas"].as_object_mut().unwrap().values_mut() {
                if e["archivo"].as_str().is_none_or(str::is_empty) {
                    e["leida"] = json!("<LEIDA>");
                }
            }
            salida.insert("historico.json".into(), datos);
        }
        if let Ok(b) = std::fs::read(carpeta.join("historico").join("estructura_historico.json")) {
            salida.insert("estructura_historico.json".into(), serde_json::from_slice(&b).unwrap());
        }
        let mut respaldos = Map::new();
        if let Ok(d) = std::fs::read_dir(carpeta.join("historico")) {
            for e in d.flatten() {
                let n = e.file_name().to_string_lossy().to_string();
                if n.starts_with("historico-") && n.ends_with(".html") {
                    respaldos.insert(n, json!(sha256(&std::fs::read(e.path()).unwrap())));
                }
            }
        }
        salida.insert("respaldos".into(), Value::Object(respaldos));
        Value::Object(salida)
    }

    fn diferencia_paquete(captura: &crate::captura::Captura, esperado: &Value) -> Option<Value> {
        let tablas = ["consultas", "registros", "bitacoras", "calendarios", "historico_proteccion", "incidencias"];
        let cobertura: BTreeMap<_, _> = tablas.into_iter().map(|t| (t, captura.estado(t))).collect();
        let incidencias: Vec<_> = captura.filas("incidencias").map(|fila| fila.get("code")).collect();
        let obtenido = json!({"cobertura": cobertura, "incidencias": incidencias});
        (obtenido["cobertura"] != esperado["cobertura"] || obtenido["incidencias"] != esperado["incidencias"]).then_some(obtenido)
    }

    fn contrastar_paquete(e: &Value, destino: &Path, carpeta: &Path, registros: &Value) {
        use super::super::paquete;

        let mut esperado = e["paquete"].clone();
        if e["escenario"] == "cal_enviado_guiones" {
            // Decisión 3A: la fila incoherente se aparta con su propio código y el resto del calendario va al paquete.
            assert_eq!(esperado["incidencias"], json!(["CALENDARIO_FALLIDO"]));
            esperado["incidencias"] = json!([lecturas::CAL_FILA_ESTADO_FECHA]);
        }
        let esperado = &esperado;
        let listados = destino.join("listados");
        std::fs::create_dir(&listados).unwrap();
        for (nombre, datos) in esperado["archivos"].as_object().unwrap() {
            std::fs::write(listados.join(nombre), serde_json::to_vec(datos).unwrap()).unwrap();
        }
        let ruta = destino.join("paquete.zip");
        let manifiesto = carpeta.join(MANIFIESTO);
        let mut opciones = paquete::Opciones {
            bitacoras: vec![manifiesto.clone()],
            historico: (e["historico"] == true).then(|| carpeta.to_path_buf()),
            ..Default::default()
        };
        let exportado = paquete::exportar_con(std::slice::from_ref(&listados), &ruta, &opciones).unwrap();
        let captura = crate::captura::leer_captura(&std::fs::read(&ruta).unwrap()).unwrap();
        let caso = e["escenario"].as_str().unwrap();
        assert_eq!(diferencia_paquete(&captura, esperado), None, "{caso}");
        let (calendario, codigo) = match caso {
            "cal_pendiente_guiones" => ("LEIDA", None),
            "cal_enviado_guiones" => ("LEIDA", Some(lecturas::CAL_FILA_ESTADO_FECHA)),
            "cal_proyeccion_guiones" => ("FALLIDA", Some("CAL_FECHA_PROYECCION")),
            "cal_estado_desconocido" => ("FALLIDA", Some("CAL_ESTADO")),
            "historico_no_verificado" => ("", Some("HISTORICO_NO_VERIFICADA")),
            _ => panic!("Escenario de paquete sin prueba: {caso}"),
        };
        assert_eq!(registros[0]["estado"], "LEIDA");
        assert_eq!(registros[1]["estado"], "LEIDA");
        if calendario.is_empty() {
            assert_eq!(registros[1]["historico_lectura"]["estado"], "FALLIDA");
        } else {
            assert_eq!(registros[0]["calendario_lectura"]["estado"], "LEIDA");
            assert_eq!(registros[1]["calendario_lectura"]["estado"], calendario);
        }
        let diagnostico = paquete::leer_json(&ruta.with_extension("diagnostico_cobertura.json")).unwrap();
        assert_eq!(diagnostico["motivos"]["BITACORA_VENTANA_VERIFICADA"], 2, "{caso}");
        if let Some(codigo) = codigo {
            assert_eq!(diagnostico["motivos"][codigo], 1);
            assert!(exportado.aviso_cobertura.unwrap().contains(&format!("{codigo} (1)")));
        } else {
            assert!(exportado.aviso_cobertura.is_none());
            let mut alterado = esperado.clone();
            alterado["cobertura"]["calendarios"] = json!("FALLIDA");
            assert!(diferencia_paquete(&captura, &alterado).is_some());

            // Control persistido por el lector Python anterior a 38fa03d con la misma ventana PENDIENTE.
            let mut anterior = paquete::leer_json(&manifiesto).unwrap();
            anterior["registros"][1]["calendario_lectura"] = json!({
                "estado": "FALLIDA",
                "error": "El calendario contiene una fecha ilegible en «Fecha Informe» (forma «- - -»).",
            });
            let control = carpeta.join("control_anterior.json");
            std::fs::write(&control, serde_json::to_vec(&anterior).unwrap()).unwrap();
            opciones.bitacoras = vec![control];
            let ruta = destino.join("anterior.zip");
            let exportado = paquete::exportar_con(&[listados], &ruta, &opciones).unwrap();
            let captura = crate::captura::leer_captura(&std::fs::read(&ruta).unwrap()).unwrap();
            assert_eq!(anterior["registros"][1]["estado"], "LEIDA");
            assert_eq!(anterior["registros"][1]["calendario_lectura"]["estado"], "FALLIDA");
            assert_eq!(captura.estado("calendarios"), "PARCIAL");
            let incidencias: Vec<_> = captura.filas("incidencias").map(|fila| fila.get("code")).collect();
            assert_eq!(incidencias, ["CALENDARIO_FALLIDO"]);
            assert!(exportado.aviso_cobertura.unwrap().contains("CAL_FECHA_ILEGIBLE (1)"));
        }
    }

    /// E-Q4a: mismas órdenes al puente, mismo `bitacoras.json`, mismas instantáneas y mismo resultado que
    /// `DiaryRunner` de Flow Python en los escenarios de `app/qa/generar_bitacoras.py` (`fecha` declarada).
    #[test]
    fn pipeline_bitacoras_conserva_manifiesto_y_huellas() {
        let datos: Value = serde_json::from_str(include_str!("../../tests/datos/bitacoras.json")).unwrap();
        let caso = datos["escenarios"].as_array().unwrap().iter().find(|e| e["escenario"] == "basico").unwrap();
        let pasos: Vec<Value> = caso["guion"].as_array().unwrap().iter().filter(|v| v["comando"] == "diary_open").cloned().collect();
        assert_eq!(pasos.len(), 2);
        let params: Vec<Value> = pasos.iter().map(|p| p["payload"]["params"].clone()).collect();
        let mut sal = [0u8; 8]; getrandom::fill(&mut sal).unwrap();
        let raiz = std::env::temp_dir().join(format!("flow-pipeline-{}", sal.iter().map(|b| format!("{b:02x}")).collect::<String>()));
        std::fs::create_dir(&raiz).unwrap();
        let mut salidas = Vec::new();
        for rapido in [false, true] {
            let carpeta = raiz.join(rapido.to_string()); std::fs::create_dir(&carpeta).unwrap();
            let guion = Guion { pasos: pasos.clone(), pedidos: RefCell::default() };
            let cancelar = AtomicBool::new(false);
            let mut s = Sesion { conexion: &guion, carpeta: carpeta.clone(), estado: json!({"registros":caso["manifiesto"]["registros"]}), pendiente: 0,
                aperturas: 0, fallas_seguidas: 0, cancelar: &cancelar, control_pausa: Cell::new(PausaAdaptativa::nueva(Duration::ZERO, Rapido::default())), rapido,
                prefetched: VecDeque::new(), previos: Vec::new(), antiguos: BTreeMap::new(), ajenas: BTreeMap::new(), base_ajenas: PathBuf::new(), calendarios: false, historico: false,
                historicos: None, historicos_fallidos: 0, historico_suspendido: false, historico_tribunal: String::new(), ahora: chrono::DateTime::parse_from_rfc3339(caso["ahora"].as_str().unwrap()).unwrap(), historia: None,
                solo_ingresos: None, avance: &|_, _| {}, ultimo_guardado: std::time::Instant::now() };
            assert!(abrir(&mut s, 0, &params[0], &params[1..]).is_ok());
            if rapido { assert_eq!(s.prefetched.len(), 1); assert_eq!(guion.pedidos.borrow().len(), 2); }
            assert!(abrir(&mut s, 1, &params[1], &[]).is_ok());
            assert_eq!(s.aperturas, 2);
            assert_eq!(guion.pedidos.borrow().len(), 2);
            let huellas = instantaneas(&carpeta);
            let esperado: BTreeMap<String, String> = serde_json::from_value(caso["instantaneas"].clone()).unwrap();
            assert_eq!(huellas, esperado);
            salidas.push((s.estado.clone(), huellas));
        }
        assert_eq!(salidas[0], salidas[1]);
        std::fs::remove_dir_all(raiz).unwrap();
    }

    #[test]
    fn modo_rapido_avisa_en_29_y_activa_en_versiones_propias_con_calendarios() {
        let datos: Value = serde_json::from_str(include_str!("../../tests/datos/bitacoras.json")).unwrap();
        let caso = datos["escenarios"].as_array().unwrap().iter().find(|e| e["escenario"] == "calendario").unwrap();
        let catalogo: Catalogo = serde_json::from_value(datos["catalogo"].clone()).unwrap();
        let lista = |k: &str| -> Vec<String> { serde_json::from_value(caso["lote"][k].clone()).unwrap() };
        let lote = LoteBitacoras { tribunales: lista("tribunales"), modalidades: lista("modalidades"), pestanas: lista("pestanas"), fechas: None };
        let ahora = chrono::DateTime::parse_from_rfc3339(caso["ahora"].as_str().unwrap()).unwrap();
        let mut sal = [0u8; 8]; getrandom::fill(&mut sal).unwrap();
        let raiz = std::env::temp_dir().join(format!("flow-rapido-ext-{}", sal.iter().map(|b| format!("{b:02x}")).collect::<String>()));
        std::fs::create_dir(&raiz).unwrap();
        // 1) Extensión 2.9.0 con Modo Rápido marcado: emite aviso explícito y conserva versión 2.9.0.
        let d29 = raiz.join("ext29"); std::fs::create_dir(&d29).unwrap();
        let guion29 = Guion { pasos: caso["guion"].as_array().unwrap().clone(), pedidos: RefCell::default() };
        let avisos29 = RefCell::new(Vec::<String>::new());
        let op = Opciones {
            pausa: Duration::ZERO,
            rapido: Rapido { activado: true, pausa_ms: 200, concurrencia: 3 },
            calendarios: true,
            historico: false,
            ahora: Some(ahora),
            ..Default::default()
        };
        let r29 = ejecutar_con_avance(&guion29, &catalogo, &lote, &d29, &op, &AtomicBool::new(false), &|n, v| {
            if n == "warning" { avisos29.borrow_mut().push(v.as_str().unwrap_or("").to_string()); }
        }).unwrap();
        assert_eq!(r29["estado"], "COMPLETA");
        let incluida = crate::descargador::extension::version(Edicion::Integral);
        assert!(avisos29.borrow().iter().any(|a| a.contains("Modo Rápido desactivado") && a.contains(&incluida)), "avisos: {:?}", avisos29.borrow());
        // 2) Extensiones propias (por rango) con Modo Rápido + calendarios: sin aviso y registran su distribución.
        for (ver, rapido_val, sub) in [("2.10.0", 1, "ext210"), ("2.11.0", 2, "ext211"), ("2.11.1", 2, "ext2111"), ("2.12.0", 2, "ext2120"), ("3.0.0", 2, "ext300")] {
            let mut pasos = caso["guion"].as_array().unwrap().clone();
            pasos[0]["respuesta"]["flow_rust_rapido"] = json!(rapido_val);
            pasos[0]["respuesta"]["flow_rust_version"] = json!(ver);
            if rapido_val == 2 {
                pasos[0]["respuesta"]["protocolos"]["search_and_download"] = json!(1);
            }
            let dir = raiz.join(sub); std::fs::create_dir(&dir).unwrap();
            let guion = Guion { pasos, pedidos: RefCell::default() };
            let avisos = RefCell::new(Vec::<String>::new());
            let r = ejecutar_con_avance(&guion, &catalogo, &lote, &dir, &op, &AtomicBool::new(false), &|n, v| {
                if n == "warning" { avisos.borrow_mut().push(v.as_str().unwrap_or("").to_string()); }
            }).unwrap();
            assert_eq!(r["estado"], "COMPLETA");
            assert!(avisos.borrow().iter().all(|a| !a.contains("Modo Rápido desactivado")), "avisos inesperados: {:?}", avisos.borrow());
            let m: Value = serde_json::from_slice(&std::fs::read(r["manifest"].as_str().unwrap()).unwrap()).unwrap();
            assert_eq!(m["origen"]["version"], ver);
        }
        std::fs::remove_dir_all(raiz).unwrap();
    }

    /// Estado inicial del escenario de Python `reutilizar_de_otro_lote` en un destino nuevo, con su reloj.
    fn destino_con_lote_previo(etiqueta: &str) -> (PathBuf, PathBuf, Value, Value) {
        let datos: Value = serde_json::from_str(include_str!("../../tests/datos/bitacoras.json")).unwrap();
        let es = datos["escenarios"].as_array().unwrap();
        let viejo = es.iter().find(|e| e["escenario"] == "reutilizar_de_otro_lote").unwrap().clone();
        let mut sal = [0u8; 8];
        getrandom::fill(&mut sal).unwrap();
        let destino = std::env::temp_dir().join(format!("flow-reuso-{etiqueta}-{}", u64::from_ne_bytes(sal)));
        let carpeta = destino.join(viejo["inicial"]["carpeta"].as_str().unwrap());
        std::fs::create_dir_all(&carpeta).unwrap();
        use base64::Engine;
        for (archivo, b64) in viejo["inicial"]["archivos"].as_object().unwrap() {
            std::fs::write(carpeta.join(archivo), base64::engine::general_purpose::STANDARD.decode(b64.as_str().unwrap()).unwrap()).unwrap();
        }
        (destino, carpeta, viejo, datos)
    }

    /// Corre el lote «basico» sobre `destino` y devuelve (resultado, manifiesto, aperturas de bitácora en SITFA).
    fn correr_con_reuso(destino: &Path, datos: &Value, escenario: &Value, opciones: &Opciones) -> (Value, Value, usize) {
        let lista = |k: &str| -> Vec<String> { serde_json::from_value(escenario["lote"][k].clone()).unwrap() };
        let lote = LoteBitacoras { tribunales: lista("tribunales"), modalidades: lista("modalidades"), pestanas: lista("pestanas"), fechas: None };
        let catalogo: Catalogo = serde_json::from_value(datos["catalogo"].clone()).unwrap();
        let guion = Guion { pasos: escenario["guion"].as_array().unwrap().clone(), pedidos: RefCell::default() };
        let r = ejecutar_con_avance(&guion, &catalogo, &lote, destino, opciones, &AtomicBool::new(false), &|_, _| {}).unwrap();
        let m: Value = serde_json::from_slice(&std::fs::read(r["manifest"].as_str().unwrap()).unwrap()).unwrap();
        let aperturas = guion.pedidos.borrow().iter().filter(|v| v["comando"] == "diary_open").count();
        (r, m, aperturas)
    }

    /// Límites de cada ventana: se reutiliza a ventana − 1 min y no a ventana + 1 min, también si fue ayer.
    #[test]
    fn la_ventana_de_reutilizacion_se_respeta_en_sus_limites() {
        let (destino, carpeta, _, _) = destino_con_lote_previo("ventana");
        // Las dos lecturas previas se capturaron el 2026-10-08 a las 12:00:00Z.
        let capturada = chrono::DateTime::parse_from_rfc3339("2026-10-08T12:00:00+00:00").unwrap();
        let carpetas = carpetas_previas(&destino, None);
        assert_eq!(carpetas.len(), 1);
        for horas in VENTANAS_REUTILIZACION {
            let borde = capturada + chrono::Duration::hours(i64::from(horas));
            let dentro = lecturas_reutilizables(&carpetas, borde - chrono::Duration::minutes(1), horas);
            let fuera = lecturas_reutilizables(&carpetas, borde + chrono::Duration::minutes(1), horas);
            assert_eq!((dentro.len(), fuera.len()), (2, 0), "ventana de {horas} h");
        }
        let ayer = capturada + chrono::Duration::hours(23);
        assert_ne!(ayer.date_naive(), capturada.date_naive());
        assert_eq!(lecturas_reutilizables(&carpetas, ayer, 24).len(), 2, "lectura de ayer dentro de 24 h");
        assert_eq!(lecturas_reutilizables(&carpetas, capturada - chrono::Duration::minutes(1), 48).len(), 0);
        assert!(carpeta.is_dir());
        std::fs::remove_dir_all(destino).unwrap();
    }

    #[test]
    fn reutiliza_otro_lote_informa_conteos_y_relee_lo_alterado() {
        let (destino, carpeta, viejo, datos) = destino_con_lote_previo("conteos");
        let ahora = chrono::DateTime::parse_from_rfc3339(viejo["ahora"].as_str().unwrap()).unwrap();
        let opciones = Opciones { reutilizar_base: Some(destino.clone()), ahora: Some(ahora), ..Default::default() };
        let (r, m, aperturas) = correr_con_reuso(&destino, &datos, &viejo, &opciones);
        assert_eq!(aperturas, 0, "SITFA no recibe lecturas de las reutilizadas");
        let esperado = json!({"activada": true, "ventana_horas": 12, "reutilizadas": 2, "leidas_ahora": 0});
        assert_eq!((&r["reutilizacion"], &m["reutilizacion"]), (&esperado, &esperado));
        let origen = carpeta.file_name().unwrap().to_str().unwrap();
        assert!(m["registros"].as_array().unwrap().iter().all(|x| x["reutilizada"] == true
            && x["reutilizada_de"]["carpeta"] == origen && x["reutilizada_de"]["capturada"] == x["capturada"]));
        std::fs::remove_dir_all(destino).unwrap();

        // Una instantánea alterada en disco no se reutiliza: esa fila se vuelve a leer en SITFA.
        let (destino, carpeta, _, datos) = destino_con_lote_previo("alterada");
        let alterada = std::fs::read_dir(&carpeta).unwrap().flatten().map(|e| e.path())
            .find(|p| p.extension().is_some_and(|x| x == "html")).unwrap();
        std::fs::write(&alterada, b"<html>alterada</html>").unwrap();
        let fresco = datos["escenarios"].as_array().unwrap().iter().find(|e| e["escenario"] == "basico").unwrap().clone();
        // El guion «basico» responde las dos aperturas; con una lectura reutilizada solo se pide la alterada.
        let mut parcial = fresco.clone();
        let pasos = fresco["guion"].as_array().unwrap();
        let aperturas_guion: Vec<usize> = pasos.iter().enumerate().filter(|(_, p)| p["comando"] == "diary_open").map(|(i, _)| i).collect();
        assert_eq!(aperturas_guion.len(), 2);
        let ingreso = if alterada.file_name().unwrap().to_str().unwrap().starts_with("bitacora-ee22") { "201" } else { "202" };
        let sobra = *aperturas_guion.iter().find(|&&i| pasos[i]["payload"]["params"]["ID_Ingreso"] != ingreso).unwrap();
        let mut sin_sobra = pasos.clone();
        sin_sobra.remove(sobra);
        parcial["guion"] = json!(sin_sobra);
        let opciones = Opciones { reutilizar_base: Some(destino.clone()), ahora: Some(ahora), ..Default::default() };
        let (r, _, aperturas) = correr_con_reuso(&destino, &datos, &parcial, &opciones);
        assert_eq!(aperturas, 1);
        assert_eq!(r["leidas"], 2);
        assert_eq!((r["reutilizacion"]["reutilizadas"].as_u64(), r["reutilizacion"]["leidas_ahora"].as_u64()), (Some(1), Some(1)));
        std::fs::remove_dir_all(destino).unwrap();
    }

    #[test]
    fn un_lote_nuevo_no_usa_bitacoras_de_otro_lote() {
        let datos: Value = serde_json::from_str(include_str!("../../tests/datos/bitacoras.json")).unwrap();
        let es = datos["escenarios"].as_array().unwrap();
        let viejo = es.iter().find(|e| e["escenario"] == "reutilizar_de_otro_lote").unwrap();
        let fresco = es.iter().find(|e| e["escenario"] == "basico").unwrap();
        let catalogo: Catalogo = serde_json::from_value(datos["catalogo"].clone()).unwrap();
        let lista = |k: &str| -> Vec<String> { serde_json::from_value(fresco["lote"][k].clone()).unwrap() };
        let lote = LoteBitacoras { tribunales: lista("tribunales"), modalidades: lista("modalidades"), pestanas: lista("pestanas"), fechas: None };
        let destino = std::env::temp_dir().join(format!("flow-fresco-{}", std::process::id()));
        std::fs::create_dir(&destino).unwrap();
        let inicial = &viejo["inicial"];
        let carpeta = destino.join(inicial["carpeta"].as_str().unwrap());
        std::fs::create_dir(&carpeta).unwrap();
        use base64::Engine;
        for (archivo, b64) in inicial["archivos"].as_object().unwrap() {
            std::fs::write(carpeta.join(archivo), base64::engine::general_purpose::STANDARD.decode(b64.as_str().unwrap()).unwrap()).unwrap();
        }
        let guion = Guion { pasos: fresco["guion"].as_array().unwrap().clone(), pedidos: RefCell::default() };
        // Sin «Reutilizar bitácoras ya leídas» (`reutilizar_base: None`) cada lote lee de nuevo.
        let opciones = Opciones { ahora: Some(chrono::DateTime::parse_from_rfc3339(viejo["ahora"].as_str().unwrap()).unwrap()), ..Default::default() };
        let r = ejecutar_con_avance(&guion, &catalogo, &lote, &destino, &opciones, &AtomicBool::new(false), &|_, _| {}).unwrap();
        assert_eq!(r["leidas"], 2);
        assert_eq!(guion.pedidos.borrow().iter().filter(|v| v["comando"] == "diary_open").count(), 2);
        let m: Value = serde_json::from_slice(&std::fs::read(r["manifest"].as_str().unwrap()).unwrap()).unwrap();
        assert!(m["registros"].as_array().unwrap().iter().all(|r| r.get("reutilizada_de").is_none()));
        std::fs::remove_dir_all(destino).unwrap();
    }

    #[test]
    fn lote_de_bitacoras_igual_a_python() {
        let datos: Value = serde_json::from_str(include_str!("../../tests/datos/bitacoras.json")).unwrap();
        let catalogo: Catalogo = serde_json::from_value(datos["catalogo"].clone()).unwrap();
        let (mut iguales, mut fallos) = (0usize, Vec::new());
        let mut avances: Vec<(String, usize, usize, usize)> = Vec::new();
        let mut declaradas: Vec<String> = Vec::new();
        let escenarios = datos["escenarios"].as_array().unwrap();
        for e in escenarios {
            let nombre = e["escenario"].as_str().unwrap();

            let lista = |k: &str| -> Vec<String> { serde_json::from_value(e["lote"][k].clone()).unwrap() };
            let lote = LoteBitacoras { tribunales: lista("tribunales"), modalidades: lista("modalidades"), pestanas: lista("pestanas"), fechas: None };
            let guion = GuionConExtras {
                guion: Guion { pasos: e["guion"].as_array().unwrap().clone(), pedidos: RefCell::default() },
                extras: RefCell::default(),
            };
            let destino = std::env::temp_dir().join(format!("flow-eq4-{}-{nombre}", std::process::id()));
            let _ = std::fs::remove_dir_all(&destino);
            std::fs::create_dir_all(&destino).unwrap();
            let mut opciones = Opciones {
                ahora: Some(chrono::DateTime::parse_from_rfc3339(e["ahora"].as_str().unwrap()).unwrap()),
                calendarios: e["calendarios"] == true,
                historico: e["historico"] == true,
                historia: (e["historia"] == true).then_some(4),
                ..Default::default()
            };
            if let Some(inicial) = e.get("inicial") {
                // Estado inicial: la carpeta que dejó la primera corrida de Python, byte a byte.
                use base64::Engine;
                let carpeta = destino.join(inicial["carpeta"].as_str().unwrap());
                std::fs::create_dir(&carpeta).unwrap();
                for (archivo, b64) in inicial["archivos"].as_object().unwrap() {
                    let bytes = base64::engine::general_purpose::STANDARD.decode(b64.as_str().unwrap()).unwrap();
                    std::fs::write(carpeta.join(archivo), bytes).unwrap();
                }
                if e["modo"] == "retomar" {
                    opciones.retomar = Some(carpeta);
                } else {
                    opciones.reutilizar_base = Some(destino.clone());
                }
            }
            let cancelar = AtomicBool::new(e["cancelada"] == true);
            let eventos = std::cell::RefCell::new(Vec::<(String, Value)>::new());
            let resultado = ejecutar_con_avance(&guion, &catalogo, &lote, &destino, &opciones, &cancelar,
                &|n, v| eventos.borrow_mut().push((n.to_string(), v))).unwrap();
            // E-Q7: una fila de avance por registro enumerado en esta corrida y una consulta por perfil iniciado.
            let eventos = eventos.into_inner();
            let filas = eventos.iter().filter(|(n, _)| n == "diary_progress").count();
            let registros_corrida = serde_json::from_slice::<Value>(&std::fs::read(
                PathBuf::from(resultado["manifest"].as_str().unwrap())).unwrap()).unwrap()["registros"].as_array().map_or(0, Vec::len);
            avances.push((nombre.to_string(), filas, registros_corrida, eventos.iter().filter(|(n, _)| n == "query").count()));
            let carpeta = PathBuf::from(resultado["folder"].as_str().unwrap());
            if carpeta.file_name().and_then(|n| n.to_str()) != e["carpeta"].as_str() {
                fallos.push(format!("{nombre}: carpeta Rust {carpeta:?} / Python {}", e["carpeta"]));
            }
            let mut manifiesto: Value = serde_json::from_slice(&std::fs::read(carpeta.join(MANIFIESTO)).unwrap()).unwrap();
            manifiesto["fecha"] = json!("<FECHA>");
            let mut resultado = resultado;
            let mut obtenidas = instantaneas(&carpeta);
            let registros_rust = manifiesto["registros"].clone();
            let mut historicos_rust = historicos(&carpeta);
            let extras = guion.extras.borrow().clone();
            if declarar_diferencia(e, &mut manifiesto, &mut resultado, &mut obtenidas, &mut historicos_rust, &extras) {
                declaradas.push(nombre.to_string());
            } else if !extras.is_empty() {
                fallos.push(format!("{nombre}: Rust abrió {} históricos fuera del guion de Python", extras.len()));
            }
            // Diferencia declarada: Flow Rust resume en el manifiesto lo reutilizado de otros lotes.
            manifiesto.as_object_mut().unwrap().remove("reutilizacion");
            let mut diferencias = Vec::new();
            let pedidos = guion.guion.pedidos.borrow();
            let esperados = e["guion"].as_array().unwrap();
            if pedidos.len() != esperados.len() {
                diferencias.push(format!("órdenes: Rust {} / Python {}", pedidos.len(), esperados.len()));
            }
            for (k, (p, x)) in pedidos.iter().zip(esperados).enumerate() {
                if p["comando"] != x["comando"] || sin_vacio(&p["payload"]) != sin_vacio(&x["payload"]) {
                    diferencias.push(format!("orden {k}: Rust {p} / Python {}", json!({"comando": x["comando"], "payload": x["payload"]})));
                }
            }
            for clave in manifiesto.as_object().unwrap().keys().chain(e["manifiesto"].as_object().unwrap().keys()) {
                if manifiesto.get(clave) != e["manifiesto"].get(clave) {
                    diferencias.push(format!("manifiesto.{clave}:\n    Rust   {:?}\n    Python {:?}", manifiesto.get(clave), e["manifiesto"].get(clave)));
                }
            }
            let esperadas: BTreeMap<String, String> = serde_json::from_value(e["instantaneas"].clone()).unwrap();
            if obtenidas != esperadas {
                diferencias.push(format!("instantáneas: Rust {obtenidas:?} / Python {esperadas:?}"));
            }
            let diagnostico: Value =
                serde_json::from_slice(&std::fs::read(carpeta.join("diagnostico_bitacoras.json")).unwrap()).unwrap();
            if diagnostico != e["diagnostico"] {
                diferencias.push(format!("diagnóstico:\n    Rust   {diagnostico}\n    Python {}", e["diagnostico"]));
            }
            if let Some(esperado) = e.get("historias").filter(|h| !h.is_null()) {
                let obtenido = historias(&carpeta);
                if &obtenido != esperado {
                    diferencias.push(format!("historia:\n    Rust   {obtenido}\n    Python {esperado}"));
                }
            }
            if let Some(esperado) = e.get("historicos") {
                let obtenido = historicos_rust;
                if &obtenido != esperado {
                    diferencias.push(format!("histórico:\n    Rust   {obtenido}\n    Python {esperado}"));
                }
            }
            for (clave, valor) in e["resultado"].as_object().unwrap() {
                if &resultado[clave] != valor {
                    diferencias.push(format!("resultado.{clave}: Rust {} / Python {valor}", resultado[clave]));
                }
            }
            if e.get("paquete").is_some() {
                contrastar_paquete(e, &destino, &carpeta, &registros_rust);
            }
            let _ = std::fs::remove_dir_all(&destino);
            if diferencias.is_empty() {
                iguales += 1;
            } else {
                diferencias.dedup();
                fallos.push(format!("{nombre}:\n  {}", diferencias.join("\n  ")));
            }
        }
        for f in &fallos {
            println!("FALLA {f}");
        }
        println!("BITACORAS: {iguales}/{}, fallos {}", escenarios.len(), fallos.len());
        let distintos: Vec<_> = avances.iter().filter(|(_, filas, registros, _)| filas != registros).collect();
        println!("AVANCE: {} escenarios con una fila de avance por registro; distintos {distintos:?}", avances.len() - distintos.len());
        assert!(distintos.is_empty(), "el avance por fila no cubre cada registro");
        assert!(avances.iter().all(|(_, _, _, consultas)| *consultas > 0), "falta el evento de consulta");
        assert_eq!(escenarios.len(), 21, "el fixture cambió de tamaño: regenerar y revisar");
        assert_eq!(escenarios.iter().filter(|e| e.get("paquete").is_some()).count(), 5);
        println!("DECLARADAS: {declaradas:?}");
        assert_eq!(declaradas, DECLARADAS, "cada diferencia declarada con Flow Python debe ejercerse en su escenario");
        assert!(fallos.is_empty(), "{} escenarios difieren de Flow Python", fallos.len());
    }

    /// Corre un escenario del oráculo con otro guion; devuelve resultado, manifiesto y órdenes pedidas.
    fn correr_con_guion(e: &Value, pasos: Vec<Value>, etiqueta: &str) -> (Value, Value, Vec<Value>) {
        let datos: Value = serde_json::from_str(include_str!("../../tests/datos/bitacoras.json")).unwrap();
        let catalogo: Catalogo = serde_json::from_value(datos["catalogo"].clone()).unwrap();
        let lista = |k: &str| -> Vec<String> { serde_json::from_value(e["lote"][k].clone()).unwrap() };
        let lote = LoteBitacoras { tribunales: lista("tribunales"), modalidades: lista("modalidades"), pestanas: lista("pestanas"), fechas: None };
        let guion = Guion { pasos, pedidos: RefCell::default() };
        let destino = std::env::temp_dir().join(format!("flow-c3-{}-{etiqueta}", std::process::id()));
        let _ = std::fs::remove_dir_all(&destino);
        std::fs::create_dir_all(&destino).unwrap();
        let opciones = Opciones {
            ahora: Some(chrono::DateTime::parse_from_rfc3339(e["ahora"].as_str().unwrap()).unwrap()),
            calendarios: e["calendarios"] == true,
            historico: e["historico"] == true,
            ..Default::default()
        };
        let r = ejecutar_con_avance(&guion, &catalogo, &lote, &destino, &opciones, &AtomicBool::new(false), &|_, _| {}).unwrap();
        let m: Value = serde_json::from_slice(&std::fs::read(r["manifest"].as_str().unwrap()).unwrap()).unwrap();
        let _ = std::fs::remove_dir_all(&destino);
        (r, m, guion.pedidos.into_inner())
    }

    /// C3 · D-02: el Ingreso Histórico se reintenta ante fallas transitorias (código literal o texto del puente), una
    /// falla transitoria agotada no se recuerda (la fila siguiente de la persona vuelve a pedirla) y el calendario
    /// también se reintenta.
    #[test]
    fn historico_y_calendario_reintentan_fallas_transitorias_sin_recordarlas() {
        let datos: Value = serde_json::from_str(include_str!("../../tests/datos/bitacoras.json")).unwrap();
        let escenario = |n: &str| datos["escenarios"].as_array().unwrap().iter().find(|e| e["escenario"] == n).unwrap().clone();
        let e = escenario("historico");
        let pasos = e["guion"].as_array().unwrap().clone();
        let k = pasos.iter().position(|p| p["comando"] == "historico_open").unwrap();
        assert_eq!(pasos[k + 1]["comando"], "search");
        assert_eq!(pasos[k + 2]["comando"], "diary_open");
        let falla = |error: &str| json!({"comando": "historico_open", "error": error});
        let texto_puente = super::super::mensaje_codigo("LOCAL_TIMEOUT").unwrap();
        let abiertos = |pedidos: &[Value]| pedidos.iter().filter(|p| p["comando"] == "historico_open").count();

        // Dos fallas transitorias y luego la ventana: misma lectura que sin fallas, tres pedidos.
        let mut con_reintento = pasos[..k].to_vec();
        con_reintento.extend([falla("HISTORICO_TIMEOUT"), falla(texto_puente)]);
        con_reintento.extend(pasos[k..].iter().cloned());
        let (r, m, pedidos) = correr_con_guion(&e, con_reintento, "reintento");
        assert_eq!(abiertos(&pedidos), 3);
        assert_eq!(r["historicos"], json!({"LEIDA": 4}));
        assert_eq!(m["registros"], e["manifiesto"]["registros"]);

        // Tres fallas transitorias: la fila 1 queda FALLIDA con el código real y la fila 2 (misma persona) la vuelve a pedir.
        let mut agotado = pasos[..k].to_vec();
        agotado.extend([falla("HISTORICO_NETWORK"), falla("HISTORICO_NETWORK"), falla("HISTORICO_NETWORK")]);
        agotado.extend([pasos[k + 1].clone(), pasos[k + 2].clone(), pasos[k].clone()]);
        agotado.extend(pasos[k + 3..].iter().cloned());
        let (r, m, pedidos) = correr_con_guion(&e, agotado, "agotado");
        assert_eq!(abiertos(&pedidos), 4, "tres intentos de la fila 1 y uno nuevo en la fila 2");
        assert_eq!(m["registros"][0]["historico_lectura"]["error"], "HISTORICO_NETWORK");
        assert_eq!(m["registros"][1]["historico_lectura"]["estado"], "LEIDA");
        assert_eq!(r["historicos"], json!({"FALLIDA": 1, "LEIDA": 3}));

        // Una falla que no es transitoria (enlace) no se reintenta.
        let mut enlace = pasos[..k].to_vec();
        enlace.push(falla("HISTORICO_LINK"));
        enlace.extend(pasos[k + 1..].iter().cloned());
        let (_, m, pedidos) = correr_con_guion(&e, enlace, "enlace");
        assert_eq!(abiertos(&pedidos), 1);
        assert!(m["registros"].as_array().unwrap().iter().all(|r| r["historico_lectura"]["error"] == "HISTORICO_LINK"));

        // Calendario: una falla de red y luego la ventana.
        let e = escenario("calendario");
        let pasos = e["guion"].as_array().unwrap().clone();
        let k = pasos.iter().position(|p| p["comando"] == "calendar_open").unwrap();
        let mut calendario = pasos[..k].to_vec();
        calendario.push(json!({"comando": "calendar_open", "error": "CALENDAR_NETWORK"}));
        calendario.extend(pasos[k..].iter().cloned());
        let (r, m, pedidos) = correr_con_guion(&e, calendario, "calendario");
        assert_eq!(pedidos.iter().filter(|p| p["comando"] == "calendar_open").count(), pasos.iter().filter(|p| p["comando"] == "calendar_open").count() + 1);
        assert_eq!(r["calendarios_fallidos"], 0);
        assert_eq!(m["registros"], e["manifiesto"]["registros"]);
    }

    /// C3 · D-03 y D-07: una fila sin RUT utilizable (`HISTORICO_RUT`) no deja pendiente el respaldo del histórico y
    /// queda como incidencia informativa `HISTORICO_SIN_RUT`; una lectura realmente pendiente (`HISTORICO_TOPE`) sí lo
    /// deja. Un `historico.json` inválido de otra parte del reparto se informa con su número y sus tribunales.
    #[test]
    fn historico_sin_rut_no_deja_pendiente_y_parte_invalida_se_informa() {
        use super::super::paquete;
        let datos: Value = serde_json::from_str(include_str!("../../tests/datos/bitacoras.json")).unwrap();
        let escenario = |n: &str| datos["escenarios"].as_array().unwrap().iter().find(|e| e["escenario"] == n).unwrap().clone();
        let e = escenario("historico");
        let catalogo: Catalogo = serde_json::from_value(datos["catalogo"].clone()).unwrap();
        let lista = |k: &str| -> Vec<String> { serde_json::from_value(e["lote"][k].clone()).unwrap() };
        let lote = LoteBitacoras { tribunales: lista("tribunales"), modalidades: lista("modalidades"), pestanas: lista("pestanas"), fechas: None };
        let destino = std::env::temp_dir().join(format!("flow-c3-rut-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&destino);
        std::fs::create_dir_all(&destino).unwrap();
        let opciones = Opciones {
            ahora: Some(chrono::DateTime::parse_from_rfc3339(e["ahora"].as_str().unwrap()).unwrap()),
            historico: true,
            ..Default::default()
        };
        let guion = Guion { pasos: e["guion"].as_array().unwrap().clone(), pedidos: RefCell::default() };
        let r = ejecutar_con_avance(&guion, &catalogo, &lote, &destino, &opciones, &AtomicBool::new(false), &|_, _| {}).unwrap();
        let carpeta = PathBuf::from(r["folder"].as_str().unwrap());
        let listados = destino.join("listados");
        std::fs::create_dir(&listados).unwrap();
        for (nombre, d) in escenario("historico_no_verificado")["paquete"]["archivos"].as_object().unwrap() {
            std::fs::write(listados.join(nombre), serde_json::to_vec(d).unwrap()).unwrap();
        }
        let manifiesto: Value = serde_json::from_slice(&std::fs::read(carpeta.join(MANIFIESTO)).unwrap()).unwrap();
        let exportar = |nombre: &str, lectura: Value, extra: Option<PathBuf>| {
            let mut m = manifiesto.clone();
            m["registros"][3]["historico_lectura"] = lectura;
            let control = carpeta.join(format!("control_{nombre}.json"));
            std::fs::write(&control, serde_json::to_vec(&m).unwrap()).unwrap();
            let op = paquete::Opciones {
                bitacoras: vec![control], historico: Some(carpeta.clone()), historicos_extra: extra.into_iter().collect(),
                ..Default::default()
            };
            let ruta = destino.join(format!("{nombre}.zip"));
            paquete::exportar_con(std::slice::from_ref(&listados), &ruta, &op).unwrap();
            let captura = crate::captura::leer_captura(&std::fs::read(&ruta).unwrap()).unwrap();
            let diagnostico = paquete::leer_json(&ruta.with_extension("diagnostico_cobertura.json")).unwrap();
            let incidencias: Vec<(String, String)> = captura.filas("incidencias")
                .map(|f| (f.get("code").to_string(), f.get("message").to_string())).collect();
            (diagnostico["motivos"].clone(), incidencias)
        };
        let (motivos, incidencias) = exportar("rut", json!({"estado": "FALLIDA", "error": "HISTORICO_RUT"}), None);
        assert!(motivos.get("HISTORICO_PENDIENTE").is_none(), "una fila sin RUT no deja pendiente el histórico: {motivos}");
        assert!(motivos.get("HISTORICO_SIN_RUT").is_none(), "la incidencia sin RUT es informativa");
        let sin_rut: Vec<_> = incidencias.iter().filter(|(c, _)| c == "HISTORICO_SIN_RUT").collect();
        assert_eq!(sin_rut.len(), 1);
        assert!(sin_rut[0].1.starts_with("1 fila(s) sin RUT"));
        let (motivos, incidencias) = exportar("tope", json!({"estado": "PENDIENTE", "error": "HISTORICO_TOPE"}), None);
        assert_eq!(motivos["HISTORICO_PENDIENTE"], 1, "una lectura pendiente de verdad sí deja pendiente el respaldo");
        assert!(incidencias.iter().all(|(c, _)| c != "HISTORICO_SIN_RUT"));

        // D-07: otra parte del reparto con su `historico.json` dañado.
        let parte = destino.join("parte-2");
        std::fs::create_dir(&parte).unwrap();
        std::fs::write(parte.join("historico.json"), b"{}").unwrap();
        std::fs::write(parte.join(MANIFIESTO), serde_json::to_vec(&json!({"seleccion": {"tribunals": ["113", "121"]}})).unwrap()).unwrap();
        let (motivos, incidencias) = exportar("parte", manifiesto["registros"][3]["historico_lectura"].clone(), Some(parte));
        assert_eq!(motivos["HISTORICO_RESPALDO_INVALIDO"], 1);
        let parte: Vec<_> = incidencias.iter().filter(|(_, m)| m.contains("parte 2")).collect();
        assert_eq!(parte.len(), 1);
        assert!(parte[0].1.contains("113, 121"), "{}", parte[0].1);
        let _ = std::fs::remove_dir_all(&destino);
    }

    /// Diferencias declaradas con Flow Python, por escenario del oráculo (decisiones del usuario, informe 03-dic).
    const DECLARADAS: [&str; 4] = ["historico", "historico_falla", "historico_sin_tabla", "cal_enviado_guiones"];

    /// Comprueba lo propio de Flow Rust en un escenario declarado y lo lleva a la forma de Python para comparar el
    /// resto byte a byte. Devuelve si el escenario tenía una diferencia declarada.
    fn declarar_diferencia(
        e: &Value,
        manifiesto: &mut Value,
        resultado: &mut Value,
        instantaneas: &mut BTreeMap<String, String>,
        historicos: &mut Value,
        extras: &[Value],
    ) -> bool {
        let python = &e["manifiesto"];
        match e["escenario"].as_str().unwrap() {
            "historico" => {
                // MOT-01 (C5b): Flow Rust captura la columna opcional "Fecha Ingreso" del Ingreso Histórico Protección;
                // Flow Python no la incluía en `historico.json`.
                let capturas = historicos["historico.json"]["capturas"].as_object_mut().unwrap();
                assert_eq!(capturas.len(), 2);
                for (clave, c) in capturas.iter_mut() {
                    let filas = c["filas"].as_array_mut().unwrap();
                    assert_eq!(filas.len(), 2, "{clave}");
                    assert_eq!(filas[0]["fecha_ingreso"], "2/10/2026", "{clave}");
                    assert_eq!(filas[1]["fecha_ingreso"], "11/25/2025", "{clave}");
                    for f in filas.iter_mut() {
                        f.as_object_mut().unwrap().remove("fecha_ingreso");
                    }
                }
                true
            }
            "historico_falla" => {
                // D-02: la extensión respondió HISTORICO_LINK; Python lo anota como respaldo inválido, Flow Rust conserva
                // el código real. Una falla no transitoria se sigue recordando: mismas órdenes que Python.
                let mut filas = 0;
                for (r, p) in manifiesto["registros"].as_array_mut().unwrap().iter_mut().zip(python["registros"].as_array().unwrap()) {
                    if p["historico_lectura"]["error"] == "HISTORICO_RESPALDO_INVALIDO" {
                        assert_eq!(r["historico_lectura"]["error"], "HISTORICO_LINK");
                        r["historico_lectura"]["error"] = json!("HISTORICO_RESPALDO_INVALIDO");
                        filas += 1;
                    }
                }
                assert_eq!(filas, 4, "las cuatro filas de la persona llevan el código real");
                let capturas = historicos["historico.json"]["capturas"].as_object_mut().unwrap();
                assert_eq!(capturas.len(), 2);
                for c in capturas.values_mut() {
                    assert_eq!(c["error"], "HISTORICO_LINK");
                    c["error"] = json!("HISTORICO_RESPALDO_INVALIDO");
                }
                true
            }
            "historico_sin_tabla" => {
                // D-02: Python suspende el histórico tras 5 ventanas fallidas seguidas, aunque la quinta sea la primera
                // del tribunal 113; Flow Rust reinicia las fallas al cambiar de tribunal y lee 306, 307 y 308.
                let ruts: Vec<&str> = extras.iter().map(|x| x["params"]["rut"].as_str().unwrap()).collect();
                assert_eq!(ruts, ["100000060", "100000070", "100000080"]);
                assert!(extras.iter().all(|x| x["params"]["tribunal"] == "113"));
                let mut filas = 0;
                for (r, p) in manifiesto["registros"].as_array_mut().unwrap().iter_mut().zip(python["registros"].as_array().unwrap()) {
                    if p["historico_lectura"]["error"] == "HISTORICO_SUSPENDIDO" {
                        assert_eq!((&r["historico_lectura"]["estado"], &r["historico_lectura"]["error"]), (&json!("FALLIDA"), &json!("HISTORICO_NO_VERIFICADA")));
                        r["historico_lectura"] = p["historico_lectura"].clone();
                        filas += 1;
                    }
                }
                assert_eq!(filas, 6, "seis filas del tribunal 113 se leen en vez de suspenderse");
                let esperadas = &e["historicos"]["historico.json"]["capturas"];
                for persona in ["113|306", "113|307", "113|308"] {
                    let c = &mut historicos["historico.json"]["capturas"][persona];
                    assert_eq!(c["error"], "HISTORICO_NO_VERIFICADA", "{persona}");
                    *c = esperadas[persona].clone();
                }
                assert_eq!(resultado["historicos"], json!({"FALLIDA": 16}));
                resultado["historicos"] = e["resultado"]["historicos"].clone();
                true
            }
            "cal_enviado_guiones" => {
                // 3A: Python rechaza el calendario completo del segundo ingreso; Flow Rust aparta solo su fila incoherente
                // (la única de ese calendario), lo deja LEIDA y conserva su instantánea.
                let lectura = manifiesto["registros"][1]["calendario_lectura"].clone();
                assert_eq!(lectura["estado"], "LEIDA");
                assert_eq!(lectura["advertencias"], json!([{"codigo": lecturas::CAL_FILA_ESTADO_FECHA, "fila": 1, "estado": "ENVIADO"}]));
                assert_eq!(lectura["proyecciones"], json!([]), "la única fila del calendario quedó apartada");
                assert_eq!(python["registros"][1]["calendario_lectura"]["estado"], "FALLIDA");
                instantaneas.remove(lectura["archivo"].as_str().unwrap()).expect("instantánea del calendario conservado");
                manifiesto["registros"][1]["calendario_lectura"] = python["registros"][1]["calendario_lectura"].clone();
                assert_eq!((resultado["calendarios_leidos"].as_u64(), resultado["calendarios_fallidos"].as_u64()), (Some(2), Some(0)));
                resultado["calendarios_leidos"] = json!(1);
                resultado["calendarios_fallidos"] = json!(1);
                true
            }
            _ => false,
        }
    }

    #[test]
    fn bitacoras_acepta_rango_valido_y_detiene_busqueda_ante_cada_discrepancia_de_fechas() {
        let datos: Value = serde_json::from_str(include_str!("../../tests/datos/bitacoras.json")).unwrap();
        let catalogo: Catalogo = serde_json::from_value(datos["catalogo"].clone()).unwrap();
        let basico = datos["escenarios"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["escenario"] == "basico")
            .unwrap();
        let lista = |k: &str| -> Vec<String> { serde_json::from_value(basico["lote"][k].clone()).unwrap() };
        let pasos_base = basico["guion"].as_array().unwrap();
        let prepare_base = pasos_base.iter().find(|p| p["comando"] == "prepare").unwrap();
        let d1 = NaiveDate::from_ymd_opt(2099, 3, 1).unwrap();
        let d2 = NaiveDate::from_ymd_opt(2099, 3, 31).unwrap();

        let ajustar_pares = |flg: Option<&str>, chk: Option<&str>, ini: Option<&str>, fin: Option<&str>| -> Value {
            let mut pares: Vec<Value> = prepare_base["respuesta"]["pairs"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|par| {
                    !matches!(
                        par.as_array().and_then(|a| a.first()).and_then(Value::as_str),
                        Some("FLG_Consulta" | "CHK_Consulta" | "FEC_Inicio" | "FEC_Fin")
                    )
                })
                .cloned()
                .collect();
            for (k, v) in [("FLG_Consulta", flg), ("CHK_Consulta", chk), ("FEC_Inicio", ini), ("FEC_Fin", fin)] {
                if let Some(v) = v {
                    pares.push(json!([k, v]));
                }
            }
            Value::Array(pares)
        };

        let hacer_lote = |fechas: Option<(NaiveDate, NaiveDate)>| LoteBitacoras {
            tribunales: lista("tribunales"),
            modalidades: lista("modalidades"),
            pestanas: lista("pestanas"),
            fechas,
        };

        // 1) Rango correcto: avanza hasta search, completa y persiste el rango recuperable por guardado()
        let pasos_ok: Vec<Value> = pasos_base
            .iter()
            .map(|p| {
                let mut copia = p.clone();
                if copia["comando"] == "prepare" {
                    copia["respuesta"]["pairs"] = ajustar_pares(Some("1"), Some("on"), Some("01/03/2099"), Some("31/03/2099"));
                }
                copia
            })
            .collect();
        let guion_ok = Guion { pasos: pasos_ok, pedidos: RefCell::default() };
        let destino_ok = std::env::temp_dir().join(format!("flow-bit-fechas-ok-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&destino_ok);
        let r_ok = ejecutar_con_avance(
            &guion_ok,
            &catalogo,
            &hacer_lote(Some((d1, d2))),
            &destino_ok,
            &Opciones { ahora: Some(chrono::DateTime::parse_from_rfc3339(basico["ahora"].as_str().unwrap()).unwrap()), ..Default::default() },
            &AtomicBool::new(false),
            &|_, _| {},
        )
        .unwrap();
        assert_eq!(r_ok["estado"], "COMPLETA");
        assert_eq!(r_ok["consultas_fallidas"], 0);
        assert!(guion_ok.pedidos.borrow().iter().any(|p| p["comando"] == "search"));
        let recuperado = LoteBitacoras::guardado(Path::new(r_ok["folder"].as_str().unwrap())).unwrap();
        assert_eq!(recuperado.fechas, Some((d1, d2)));
        let _ = std::fs::remove_dir_all(&destino_ok);

        // 2) Cada discrepancia impide iniciar search y registra el campo exacto en el detalle de error
        let casos_malos: [(&str, Option<(NaiveDate, NaiveDate)>, Option<&str>, Option<&str>, Option<&str>, Option<&str>, &str); 6] = [
            ("flg_malo", Some((d1, d2)), Some("0"), Some("on"), Some("01/03/2099"), Some("31/03/2099"), "FLG_Consulta"),
            ("chk_inactiva", Some((d1, d2)), Some("1"), None, Some("01/03/2099"), Some("31/03/2099"), "CHK_Consulta"),
            ("ini_distinta", Some((d1, d2)), Some("1"), Some("on"), Some("02/03/2099"), Some("31/03/2099"), "FEC_Inicio"),
            ("fin_distinta", Some((d1, d2)), Some("1"), Some("on"), Some("01/03/2099"), Some("30/03/2099"), "FEC_Fin"),
            ("todas_flg_activo", None, Some("1"), None, None, None, "FLG_Consulta"),
            ("todas_chk_activo", None, Some("0"), Some("on"), None, None, "CHK_Consulta"),
        ];
        for (etiqueta, fechas, flg, chk, ini, fin, campo_esperado) in casos_malos {
            let guion = Guion {
                pasos: vec![
                    pasos_base[0].clone(),
                    pasos_base[1].clone(),
                    json!({"comando": "prepare", "respuesta": {"pairs": ajustar_pares(flg, chk, ini, fin)}}),
                    json!({"comando": "unlock", "respuesta": {"restored": true}}),
                ],
                pedidos: RefCell::default(),
            };
            let destino = std::env::temp_dir().join(format!("flow-bit-fechas-{etiqueta}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&destino);
            let r = ejecutar_con_avance(
                &guion,
                &catalogo,
                &hacer_lote(fechas),
                &destino,
                &Opciones::default(),
                &AtomicBool::new(false),
                &|_, _| {},
            )
            .unwrap();
            let _ = std::fs::remove_dir_all(&destino);
            assert_eq!(r["consultas_fallidas"], 1, "{etiqueta}: debió fallar la consulta");
            let detalle = r["detalle"].as_str().unwrap_or("");
            assert!(detalle.contains(campo_esperado), "{etiqueta}: esperaba {campo_esperado}, obtuvo {detalle}");
            assert!(
                guion.pedidos.borrow().iter().all(|p| p["comando"] != "search"),
                "{etiqueta}: no debía iniciar search"
            );
        }

        // 3) Rango invertido se rechaza antes de consultar el puente
        let guion_inv = Guion { pasos: vec![], pedidos: RefCell::default() };
        let destino_inv = std::env::temp_dir().join(format!("flow-bit-fechas-inv-{}", std::process::id()));
        let err_inv = ejecutar_con_avance(
            &guion_inv,
            &catalogo,
            &hacer_lote(Some((d2, d1))),
            &destino_inv,
            &Opciones::default(),
            &AtomicBool::new(false),
            &|_, _| {},
        )
        .unwrap_err();
        assert!(err_inv.contains("rango"), "{err_inv}");
        assert!(guion_inv.pedidos.borrow().is_empty());
    }
}
