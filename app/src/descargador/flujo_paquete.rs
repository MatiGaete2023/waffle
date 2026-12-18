//! E-Q9 · «Consultar y crear paquete» en una sola acción (equivalente de `descargador/flujo_paquete.py`).
//!
//! Encadena las fases de Flow Python en una carpeta nueva «Paquete CSMP <fecha y hora>»: consultas (`lote::ejecutar`),
//! bitácoras con calendarios, historia e histórico (`bitacoras::ejecutar_con_avance`), informes por vencer de los
//! próximos 60 días (`Pantalla::CalendarioInformes`) y el paquete CSMP (`paquete::exportar_con`). Deja
//! `respaldo/proceso.json` con estado, fase, carpetas, opciones, historial y reintentos, y `Captura_CSMP.zip` junto a
//! `respaldo/`. Con [`retomar`] continúa un paquete cortado: reutiliza las consultas validadas y las bitácoras ya
//! leídas y vuelve a crear el ZIP. Solo lee de SITFA con la sesión del usuario; no escribe en RUS ni SATURNO.

use crate::descargador::bitacoras::{self, LoteBitacoras, MANIFIESTO};
use crate::descargador::lote::{self, Conexion, Evento as EventoLote, Opciones as OpcionesLote};
use crate::descargador::paquete::{self, Opciones as OpcionesPaquete};
use crate::descargador::{Catalogo, Edicion, Pantalla, PlanLote, Seleccion, TODAS_LAS_MEDIDAS};
use chrono::{Datelike, NaiveDate};
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// `PROCESO`: control del paquete dentro de `respaldo/`.
pub const PROCESO: &str = "proceso.json";
/// `CAPTURA_CSMP_ZIP`: nombre del paquete en la raíz de la carpeta del flujo.
pub const ZIP: &str = "Captura_CSMP.zip";
/// Prefijo de la carpeta que crea el flujo (y que `pendientes` reconoce).
pub const PREFIJO: &str = "Paquete CSMP ";
const HISTORIAL_MAXIMO: usize = 200;
const CANCELADO: &str = "Proceso detenido. Los originales verificados se conservan en respaldo.";
const NO_IDENTIFICO: &str = "La consulta no identificó sus originales; no se creó el paquete.";
/// Estado de las bitácoras que la persona decidió no leer.
pub const OMITIDA: &str = "OMITIDA_POR_USUARIO";
/// Aviso que muestran el Descargador y el Asistente para un paquete así.
pub const SIN_BITACORAS: &str = "Paquete sin bitácoras (omitidas al descargar)";
const SEGUIMIENTO: &str =
    "Consultar y crear paquete requiere Seguimiento; las otras consultas siguen en Avanzado.";
const OPCIONES_INVALIDAS: &str = "Las opciones guardadas del paquete no son válidas.";
const CONTROL_INVALIDO: &str = "El control del paquete (respaldo/proceso.json) no es válido.";
const CONTROL_AJENO: &str =
    "Elige una carpeta «Paquete CSMP …» creada por «Consultar y crear paquete».";
const YA_COMPLETO: &str = "Ese paquete ya está completo; no hay nada que retomar.";
const FUERA_DE_RESPALDO: &str = "El control del paquete apunta fuera de su respaldo.";
const SIN_ALCANCE: &str =
    "Este paquete no guardó su alcance (se cortó en las consultas). Crea un paquete nuevo.";
const FUENTES_FUERA: &str = "La carpeta de fuentes quedó fuera de respaldo.";
const CONTROL_FUERA: &str = "El control de bitácoras quedó fuera de respaldo.";
const HISTORIA_AVISO: &str = "La historia no pudo incluirse en el paquete; las bitácoras se conservan.";
const HISTORICO_AVISO: &str =
    "Quedaron lecturas del Ingreso Histórico Protección sin verificar. El paquete queda parcial.";
const CALENDARIO_AVISO: &str =
    "No se incluyó completo el calendario de informes por vencer: ";
const CALENDARIO_INCOMPLETO: &str =
    "Se pidió el calendario de informes por vencer y no quedó completo en el paquete.";

/// Opciones del flujo, con los mismos nombres y validación que `_validar_opciones` de Python.
#[derive(Clone, Debug, PartialEq)]
pub struct Opciones {
    pub consolidado: bool,
    pub calendarios: bool,
    pub historia: bool,
    pub historico: bool,
    pub historia_en_paquete: bool,
    pub meses: u32,
    pub informes: bool,
    pub fecha_informes: NaiveDate,
    pub pdf_vacias: bool,
    pub pausa: Duration,
    pub rapido: super::preferencias::Rapido,
    /// «Leer bitácoras»: sin ellas el paquete queda marcado `OMITIDA_POR_USUARIO`.
    pub bitacoras: bool,
    /// «Reutilizar bitácoras ya leídas» de otros lotes del destino, hasta `reutilizar_horas` de antigüedad.
    pub reutilizar: bool,
    pub reutilizar_horas: u32,
    /// Ingresos verificados de la consulta inicial (Fase 1): la Fase 2 solo lee sus filas. No se guarda en el control:
    /// se recalcula de las consultas al leer bitácoras.
    pub solo_ingresos: Option<std::sync::Arc<std::collections::BTreeSet<bitacoras::Ingreso>>>,
}

impl Default for Opciones {
    fn default() -> Self {
        Self {
            consolidado: true,
            calendarios: false,
            historia: false,
            historico: false,
            historia_en_paquete: true,
            meses: 4,
            informes: false,
            fecha_informes: chrono::Local::now().date_naive(),
            pdf_vacias: true,
            pausa: Duration::from_secs(1),
            rapido: super::preferencias::Rapido::default(),
            bitacoras: true,
            reutilizar: false,
            reutilizar_horas: bitacoras::REUTILIZAR_HORAS,
            solo_ingresos: None,
        }
    }
}

impl Opciones {
    /// `state.setdefault('opciones', {...})` y `_validar_opciones`.
    pub fn desde_json(v: &Value) -> Result<Self, String> {
        let b = |k: &str| v[k].as_bool().ok_or_else(|| OPCIONES_INVALIDAS.to_string());
        let meses = v["meses"].as_u64().filter(|m| (1..=4).contains(m)).ok_or_else(|| OPCIONES_INVALIDAS.to_string())?;
        let fecha = v["fecha_informes"]
            .as_str()
            .and_then(|f| NaiveDate::parse_from_str(f, "%Y-%m-%d").ok())
            .ok_or_else(|| OPCIONES_INVALIDAS.to_string())?;
        Ok(Self {
            consolidado: b("consolidado")?,
            calendarios: b("calendarios")?,
            historia: b("historia")?,
            historico: b("historico")?,
            historia_en_paquete: b("historia_en_paquete")?,
            meses: meses as u32,
            informes: b("informes")?,
            fecha_informes: fecha,
            pdf_vacias: b("pdf_vacias")?,
            // Los controles antiguos carecen de pausa; nunca recuperar cero por omisión.
            pausa: match v.get("pausa_ms") {
                Some(ms) => Duration::from_millis(ms.as_u64().filter(|n| *n > 0).ok_or(OPCIONES_INVALIDAS)?),
                None => Self::default().pausa,
            },
            rapido: match v.get("rapido") {
                Some(r) => serde_json::from_value::<super::preferencias::Rapido>(r.clone()).map_err(|_| OPCIONES_INVALIDAS)?.limitado(),
                None => super::preferencias::Rapido::default(),
            },
            // Los controles anteriores no traen estas claves: leen bitácoras y no reutilizan.
            bitacoras: match v.get("bitacoras") {
                Some(_) => b("bitacoras")?,
                None => true,
            },
            reutilizar: match v.get("reutilizar") {
                Some(_) => b("reutilizar")?,
                None => false,
            },
            reutilizar_horas: match v.get("reutilizar_horas") {
                Some(h) => h
                    .as_u64()
                    .and_then(|h| bitacoras::VENTANAS_REUTILIZACION.into_iter().find(|v| u64::from(*v) == h))
                    .ok_or(OPCIONES_INVALIDAS)?,
                None => bitacoras::REUTILIZAR_HORAS,
            },
            solo_ingresos: None,
        })
    }

    pub fn a_json(&self) -> Value {
        let mut valor = json!({
            "consolidado": self.consolidado, "calendarios": self.calendarios, "historia": self.historia,
            "historico": self.historico, "historia_en_paquete": self.historia_en_paquete, "meses": self.meses,
            "informes": self.informes, "fecha_informes": self.fecha_informes.to_string(),
            "pdf_vacias": self.pdf_vacias, "pausa_ms": self.pausa.as_millis().min(u128::from(u64::MAX)) as u64,
        });
        if self.rapido.activado { valor["rapido"] = json!(self.rapido.limitado()); }
        // Como `rapido`, solo se escribe lo que difiere del valor por omisión.
        if !self.bitacoras { valor["bitacoras"] = json!(false); }
        if self.reutilizar {
            valor["reutilizar"] = json!(true);
            valor["reutilizar_horas"] = json!(self.reutilizar_horas);
        }
        valor
    }
}

/// Eventos del flujo: los mismos de `pipeline_folder`, `pipeline_source`, `phase`, `status`, `warning` y
/// `package_done` de Flow Python, más el avance por fila del lote de bitácoras (E-Q7).
#[derive(Clone, Debug, PartialEq)]
pub enum Evento {
    /// `pipeline_folder`: la carpeta «Paquete CSMP …» recién creada.
    Carpeta(PathBuf),
    /// `phase`: consultas, bitácoras, informes, paquete (o `informes-AAAA-MM`).
    Fase(String),
    /// `pipeline_source`: subcarpeta de fuentes de una fase, dentro de `respaldo/`.
    Origen { fase: String, carpeta: PathBuf },
    /// `status`: mensaje de avance.
    Estado(String),
    /// `query`, `diary_progress` o `warning` del lote de bitácoras.
    Avance(String, Value),
    /// `warning`: aviso visible al terminar.
    Aviso(String),
    /// `package_done`: resultado del paquete.
    Paquete(Value),
}

/// Resultado del flujo, equivalente al diccionario de `flujo_paquete.run` de Python.
#[derive(Clone, Debug)]
pub struct Resultado {
    pub paquete: PathBuf,
    pub parcial: bool,
    pub consultas: PathBuf,
    pub manifiesto: PathBuf,
    pub historia: Option<Value>,
    pub historico_incompleto: bool,
}

/// `_proceso`: control leído y validado de un paquete que se retoma.
struct Control {
    datos: Value,
}

fn ahora() -> chrono::DateTime<chrono::Local> {
    chrono::Local::now()
}

/// `«Paquete CSMP » + now().strftime('%Y-%m-%d %H-%M-%S-%f')`.
fn nombre_carpeta() -> String {
    format!("{PREFIJO}{}", ahora().format("%Y-%m-%d %H-%M-%S-%6f"))
}

/// `anotar`: últimos 200 eventos de vocabulario controlado, con hora local y segundos.
fn anotar(estado: &mut Value, evento: &str) {
    let texto = evento.split_whitespace().collect::<Vec<_>>().join(" ");
    let texto: String = texto.chars().take(500).collect();
    let linea = format!("{} {}", ahora().to_rfc3339_opts(chrono::SecondsFormat::Secs, false), texto);
    if !estado["historial"].is_array() {
        estado["historial"] = json!([]);
    }
    let historial = estado["historial"].as_array_mut().unwrap();
    historial.push(json!(linea));
    let sobran = historial.len().saturating_sub(HISTORIAL_MAXIMO);
    if sobran > 0 {
        historial.drain(..sobran);
    }
}

/// `write(control, state)`: JSON con temporal y renombrado seguro (nunca deja un control a medias).
fn escribir_control(ruta: &Path, estado: &Value) -> Result<(), String> {
    let temporal = ruta.with_extension("tmp");
    let datos = serde_json::to_vec_pretty(estado).map_err(|e| e.to_string())?;
    std::fs::write(&temporal, datos).map_err(|e| format!("No se pudo guardar el control del paquete: {e}"))?;
    lote::renombrar_con_reintento(&temporal, ruta).map_err(|e| format!("No se pudo guardar el control del paquete: {e}"))
}

fn checkpoint(cancelar: &AtomicBool) -> Result<(), String> {
    if cancelar.load(Ordering::SeqCst) {
        Err(CANCELADO.into())
    } else {
        Ok(())
    }
}

fn fase(
    estado: &mut Value,
    ruta: &Path,
    nombre: &str,
    cancelar: &AtomicBool,
    emitir: &mut dyn FnMut(Evento),
) -> Result<(), String> {
    checkpoint(cancelar)?;
    estado["fase"] = json!(nombre);
    anotar(estado, &format!("fase {nombre}"));
    escribir_control(ruta, estado)?;
    emitir(Evento::Fase(nombre.to_string()));
    Ok(())
}

/// `relay('folder', …)`: la subcarpeta de la fase queda dentro de `respaldo/` y se anota relativa a la raíz.
fn registrar_origen(
    estado: &mut Value,
    control: &Path,
    respaldo: &Path,
    raiz: &Path,
    nombre: &str,
    carpeta: &Path,
    emitir: &mut dyn FnMut(Evento),
) -> Result<(), String> {
    let resuelta = carpeta.canonicalize().unwrap_or_else(|_| carpeta.to_path_buf());
    let dentro = respaldo.canonicalize().map(|r| resuelta.starts_with(&r)).unwrap_or(false);
    if !dentro {
        return Err(FUENTES_FUERA.into());
    }
    // canonicalize en Windows devuelve \\?\C:\…: la raíz se compara canonicalizada para que la carpeta quede relativa.
    let raiz_canonica = raiz.canonicalize().unwrap_or_else(|_| raiz.to_path_buf());
    let relativa = resuelta
        .strip_prefix(&raiz_canonica)
        .or_else(|_| resuelta.strip_prefix(raiz))
        .unwrap_or(&resuelta)
        .to_string_lossy()
        .into_owned();
    estado["carpetas"][nombre] = json!(relativa);
    escribir_control(control, estado)?;
    emitir(Evento::Origen { fase: nombre.to_string(), carpeta: resuelta });
    Ok(())
}

fn consultas_validadas(carpeta: Option<&PathBuf>, fechas: Option<(NaiveDate, NaiveDate)>) -> bool {
    carpeta.is_some_and(|c| {
        std::fs::read(c.join("resumen.json")).ok()
            .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
            .is_some_and(|r| rango_comprobado_lote(c, &r).ok() == Some(fechas))
    })
}

/// El alcance aplicado del listado debe coincidir con cada comprobante de consulta validada.
/// `None` dentro de `Ok` prueba que no se aplicó filtro, pero no prueba por sí solo que fue solicitado así.
pub fn rango_comprobado_lote(carpeta: &Path, resumen: &Value) -> Result<Option<(NaiveDate, NaiveDate)>, String> {
    rango_comprobado_con(carpeta, resumen, false)
}

/// Comprueba el rango de ingresos de una carpeta parcial de Fase 1 (puede estar `INCOMPLETA` o `EN_CURSO`),
/// exigiendo que toda consulta reutilizable (`VALIDADA`/`SIN_RESULTADOS`) acredite exactamente ese rango.
fn rango_comprobado_parcial(carpeta: &Path, resumen: &Value) -> Result<Option<(NaiveDate, NaiveDate)>, String> {
    rango_comprobado_con(carpeta, resumen, true)
}

fn rango_comprobado_con(carpeta: &Path, resumen: &Value, aceptar_parcial: bool) -> Result<Option<(NaiveDate, NaiveDate)>, String> {
    let invalido = || "Las consultas no acreditan el rango de ingresos solicitado.".to_string();
    let rango = |v: &Value, desde: &str, hasta: &str| -> Result<Option<(NaiveDate, NaiveDate)>, String> {
        if v.is_null() { Ok(None) } else { bitacoras::leer_rango(v, desde, hasta).map(Some) }
    };
    if !aceptar_parcial && resumen["estado"] != "VALIDADA" { return Err(invalido()); }
    let esperado = rango(resumen.get("filtro_fecha").ok_or_else(invalido)?, "desde", "hasta")?;
    let consultas = resumen["consultas"].as_array().filter(|c| !c.is_empty()).ok_or_else(invalido)?;
    for consulta in consultas {
        if !matches!(consulta["estado"].as_str(), Some("VALIDADA" | "SIN_RESULTADOS")) {
            if aceptar_parcial { continue; }
            return Err(invalido());
        }
        let nombre = consulta["verificacion"].as_str().ok_or_else(invalido)?;
        if !matches!(Path::new(nombre).components().collect::<Vec<_>>().as_slice(), [std::path::Component::Normal(_)])
            || nombre.contains(['/', '\\', ':']) { return Err(invalido()); }
        let comprobante = paquete::leer_json(&carpeta.join(nombre))?;
        if comprobante["estado"] != consulta["estado"]
            || rango(comprobante.get("filtro_fecha").ok_or_else(invalido)?, "start", "end")? != esperado {
            return Err(invalido());
        }
    }
    Ok(esperado)
}

/// Alcance solicitado, independiente del período de observaciones de Meta 4.
fn alcance_json(fechas: Option<(NaiveDate, NaiveDate)>) -> Value {
    match fechas {
        Some((a, b)) => json!({"modo": "rango", "desde": a.to_string(), "hasta": b.to_string()}),
        None => json!({"modo": "todas_las_fechas"}),
    }
}

pub fn leer_alcance_ingresos(v: &Value) -> Result<Option<(NaiveDate, NaiveDate)>, String> {
    match v["modo"].as_str() {
        Some("rango") => bitacoras::leer_rango(v, "desde", "hasta").map(Some),
        Some("todas_las_fechas") if v.get("desde").is_none() && v.get("hasta").is_none() => Ok(None),
        _ => Err("Alcance de ingresos sin acreditar. Crea un paquete nuevo con el rango explícito.".into()),
    }
}

fn carpeta_del_estado(raiz: &Path, estado: &Value, fase: &str) -> Option<PathBuf> {
    estado["carpetas"][fase].as_str().map(|c| raiz.join(relativa(c)))
}

/// El `proceso.json` puede venir de Windows (`respaldo\\...`) y leerse en Linux: los separadores se normalizan.
fn relativa(texto: &str) -> PathBuf {
    PathBuf::from(texto.replace('\\', "/"))
}

/// `_proceso`: valida el control y las carpetas del respaldo.
fn leer_control(raiz: &Path) -> Result<Control, String> {
    let respaldo = raiz.join("respaldo");
    let ruta = respaldo.join(PROCESO);
    let datos = std::fs::read(&ruta).map_err(|_| CONTROL_AJENO.to_string())?;
    let estado: Value = serde_json::from_slice(&datos).map_err(|_| CONTROL_AJENO.to_string())?;
    if !estado.is_object() || !estado["carpetas"].is_object() {
        return Err(CONTROL_INVALIDO.into());
    }
    for carpeta in estado["carpetas"].as_object().map(|c| c.values()).into_iter().flatten() {
        let Some(relativa_texto) = carpeta.as_str() else {
            return Err(FUERA_DE_RESPALDO.into());
        };
        let destino = raiz.join(relativa(relativa_texto));
        let dentro = destino
            .canonicalize()
            .map(|d| d.starts_with(respaldo.canonicalize().unwrap_or_else(|_| respaldo.clone())))
            .unwrap_or_else(|_| {
                // Una carpeta que ya no existe no puede apuntar fuera: se comprueba la ruta escrita.
                normalize(&destino).starts_with(normalize(&respaldo))
            });
        if !dentro {
            return Err(FUERA_DE_RESPALDO.into());
        }
    }
    Ok(Control { datos: estado })
}

/// Normaliza `..` y `.` sin tocar el disco (para rutas que aún no existen).
fn normalize(ruta: &Path) -> PathBuf {
    let mut salida = PathBuf::new();
    for parte in ruta.components() {
        match parte {
            std::path::Component::ParentDir => {
                salida.pop();
            }
            std::path::Component::CurDir => {}
            otro => salida.push(otro.as_os_str()),
        }
    }
    salida
}

/// `_alcance`: el alcance guardado (`seleccion`) o, en paquetes anteriores, el de su lote de bitácoras.
fn alcance_guardado(raiz: &Path, estado: &Value) -> Result<LoteBitacoras, String> {
    let lista = |v: &Value, k: &str| -> Option<Vec<String>> {
        v[k].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect())
    };
    if estado["seleccion"].is_object() {
        let s = &estado["seleccion"];
        match (lista(s, "tribunals"), lista(s, "modalities"), lista(s, "tabs")) {
            (Some(t), Some(m), Some(p)) => return Ok(LoteBitacoras { tribunales: t, modalidades: m, pestanas: p, fechas: leer_alcance_ingresos(&estado["alcance_ingresos"]["solicitado"])? }),
            _ => return Err(SIN_ALCANCE.into()),
        }
    }
    if let Some(carpeta) = carpeta_del_estado(raiz, estado, "bitacoras") {
        if carpeta.join(MANIFIESTO).is_file() {
            let mut alcance = LoteBitacoras::guardado(&carpeta)?;
            let fechas = leer_alcance_ingresos(&estado["alcance_ingresos"]["solicitado"])?;
            if alcance.fechas != fechas { return Err(SIN_ALCANCE.into()); }
            alcance.fechas = fechas;
            return Ok(alcance);
        }
    }
    Err(SIN_ALCANCE.into())
}

/// Divide el alcance de bitácoras en hasta `n` partes por la dimensión con más valores (tribunales primero en empate).
/// Cada parte es un lote de bitácoras completo: su pestaña consulta el listado y lee sus filas.
/// Respaldo sin `resumen.json`: divide por la dimensión con más valores y, si quedan pestañas ociosas (U10, D13),
/// subdivide cada parte por la siguiente dimensión (p. ej., 3 tribunales × 2 modalidades en 6 pestañas: 6 partes).
fn dividir_alcance(alcance: &LoteBitacoras, n: usize) -> Vec<LoteBitacoras> {
    let mut partes = dividir_por_dimension(alcance, n);
    while partes.len() < n {
        let combinaciones = |p: &LoteBitacoras| [p.tribunales.len(), p.modalidades.len(), p.pestanas.len()].into_iter().max().unwrap_or(1);
        let Some(i) = (0..partes.len()).filter(|&i| combinaciones(&partes[i]) > 1).max_by_key(|&i| combinaciones(&partes[i])) else {
            break;
        };
        let division = dividir_por_dimension(&partes[i], n - partes.len() + 1);
        if division.len() < 2 {
            break;
        }
        partes.splice(i..=i, division);
    }
    partes
}

fn dividir_por_dimension(alcance: &LoteBitacoras, n: usize) -> Vec<LoteBitacoras> {
    let largos = [alcance.tribunales.len(), alcance.modalidades.len(), alcance.pestanas.len()];
    let mut dimension = 0;
    for (i, largo) in largos.iter().enumerate() {
        if *largo > largos[dimension] {
            dimension = i;
        }
    }
    let partes = n.min(largos[dimension]);
    if partes < 2 {
        return vec![alcance.clone()];
    }
    let valores = match dimension {
        0 => &alcance.tribunales,
        1 => &alcance.modalidades,
        _ => &alcance.pestanas,
    };
    let mut salida = vec![alcance.clone(); partes];
    for parte in &mut salida {
        match dimension {
            0 => parte.tribunales.clear(),
            1 => parte.modalidades.clear(),
            _ => parte.pestanas.clear(),
        }
    }
    for (i, valor) in valores.iter().enumerate() {
        let parte = &mut salida[i % partes];
        match dimension {
            0 => parte.tribunales.push(valor.clone()),
            1 => parte.modalidades.push(valor.clone()),
            _ => parte.pestanas.push(valor.clone()),
        }
    }
    salida
}

/// Parte de un reparto de bitácoras: su alcance (una consulta o, en repartos anteriores, un bloque de tribunales), su
/// tramo de páginas si la consulta se subdividió, su peso en filas y la carpeta que alcanzó a crear, si existe.
#[derive(Clone, Debug)]
struct ParteBitacoras {
    alcance: LoteBitacoras,
    tramo: Option<bitacoras::TramoPaginas>,
    peso: u64,
    carpeta: Option<PathBuf>,
}

impl ParteBitacoras {
    fn nueva(alcance: LoteBitacoras, tramo: Option<bitacoras::TramoPaginas>, peso: u64) -> Self {
        ParteBitacoras { alcance, tramo, peso, carpeta: None }
    }
}

/// Ingresos con vínculo verificado en las páginas de la consulta inicial (`vinculos_ingreso` de cada verificación).
/// El paquete solo conserva bitácoras de esos ingresos (`importar_lotes` excluye las ajenas), así que la Fase 2 lee
/// solo sus filas. Sin lote legible o sin vínculos devuelve `None` y se leen todas, como antes.
fn ingresos_consulta_inicial(consultas: &Path) -> Option<std::sync::Arc<std::collections::BTreeSet<bitacoras::Ingreso>>> {
    let lote = paquete::cargar_lote_con(consultas, false).ok()?;
    let mut ingresos = std::collections::BTreeSet::new();
    for (q, m) in &lote.consultas {
        let seleccion = if q["seleccion"].is_object() { &q["seleccion"] } else { &m["seleccion"] };
        if seleccion["screen"] != "seguimiento" {
            continue;
        }
        for item in m["archivos"].as_array().into_iter().flatten().filter(|i| i["estado"] == "OK") {
            for v in item["vinculos_ingreso"].as_array().into_iter().flatten() {
                let campo = |k: &str| v[k].as_str().unwrap_or_default().to_string();
                let ingreso = (campo("tribunal_codigo"), campo("causa_id"), campo("ingreso_id"));
                if !ingreso.0.is_empty() && !ingreso.1.is_empty() && !ingreso.2.is_empty() {
                    ingresos.insert(ingreso);
                }
            }
        }
    }
    (!ingresos.is_empty()).then(|| std::sync::Arc::new(ingresos))
}

/// D-01: filas objetivo de cada tramo cuando una consulta grande se subdivide por páginas.
const UMBRAL_SUBDIVISION: u64 = 25;
/// Filas por página del listado de Seguimiento de SITFA: todas las páginas van llenas salvo la última. Si el conteo de
/// una consulta no calza con este tamaño (otro paginado), el planificador reparte las filas por igual entre las páginas.
const FILAS_POR_PAGINA_SITFA: u64 = 100;

/// D-01 · C1: unidades de la Fase 2 a partir del `resumen.json` ya validado de la Fase 1. Una unidad por consulta con
/// registros (tribunal × pestaña × modalidad); una consulta de más de `UMBRAL_SUBDIVISION` filas y varias páginas se
/// divide en tramos de páginas de ~25 filas; las consultas `SIN_RESULTADOS` con el mismo filtro no se vuelven a
/// consultar. Lo que el resumen no acredita entra completo, con peso desconocido: nunca se pierde alcance. Orden LPT
/// (mayor peso primero, estable).
///
/// Con otro filtro de medidas (CSMP: por vencer «4» y vencidas «5»), el peso es la suma de sus registros, sin
/// subdividir (el listado de bitácoras tiene otras páginas), y se omite la unidad cuyas consultas son todas
/// `SIN_RESULTADOS`: el paquete solo conserva bitácoras de ingresos de la consulta inicial y esa unidad no tiene ninguno.
fn planificar_unidades(alcance: &LoteBitacoras, resumen: &Value) -> Vec<ParteBitacoras> {
    let mut conteos: BTreeMap<(String, String, String), (String, u64, u64)> = BTreeMap::new();
    // Otros filtros: (consultas validadas, sin resultados, en otro estado) y registros sumados.
    let mut filtradas: BTreeMap<(String, String, String), ([u64; 3], u64)> = BTreeMap::new();
    for q in resumen["consultas"].as_array().into_iter().flatten() {
        let s = &q["seleccion"];
        // Mismo filtro que el listado de bitácoras: Informes «1» y las demás pestañas sin filtro de medidas.
        let tab = s["tab"].as_str().unwrap_or_default();
        let filtro = if tab == "Informes" { json!("1") } else { Value::Null };
        if s["screen"] != "seguimiento" {
            continue;
        }
        let texto = |v: &Value| v.as_str().map_or_else(|| v.to_string(), str::to_string);
        let clave = (texto(&s["tribunal"]), tab.to_string(), texto(&s["modality"]));
        let (estado, filas) = (q["estado"].as_str().unwrap_or_default(), q["registros"].as_u64().unwrap_or(0));
        if s["report"] != filtro {
            let (estados, suma) = filtradas.entry(clave).or_default();
            estados[match estado { "VALIDADA" => 0, "SIN_RESULTADOS" => 1, _ => 2 }] += 1;
            *suma += filas;
            continue;
        }
        conteos.insert(clave, (estado.to_string(), filas, q["paginas"].as_u64().unwrap_or(0)));
    }
    let mut unidades = Vec::new();
    for t in &alcance.tribunales {
        for tab in &alcance.pestanas {
            for m in &alcance.modalidades {
                let una = LoteBitacoras { tribunales: vec![t.clone()], modalidades: vec![m.clone()], pestanas: vec![tab.clone()], fechas: alcance.fechas };
                match conteos.get(&(t.clone(), tab.clone(), m.clone())) {
                    Some((estado, _, _)) if estado == "SIN_RESULTADOS" => {}
                    Some((estado, filas, paginas)) if estado == "VALIDADA" && *filas > UMBRAL_SUBDIVISION && *paginas > 1 => {
                        // Corrida del 04-dic: 133 filas en 2 páginas pesaban 67/66 y eran 100/33.
                        let por_pagina = if filas.div_ceil(FILAS_POR_PAGINA_SITFA) == *paginas { FILAS_POR_PAGINA_SITFA } else { filas.div_ceil(*paginas) };
                        let por_tramo = (UMBRAL_SUBDIVISION / por_pagina).max(1);
                        let mut desde = 1;
                        while desde <= *paginas {
                            let hasta = (desde + por_tramo - 1).min(*paginas);
                            let peso = (hasta * por_pagina).min(*filas).saturating_sub((desde - 1) * por_pagina);
                            let tramo = bitacoras::TramoPaginas { desde: desde as usize, hasta: hasta as usize, total: *paginas as usize };
                            unidades.push(ParteBitacoras::nueva(una.clone(), Some(tramo), peso));
                            desde = hasta + 1;
                        }
                    }
                    Some((estado, filas, _)) if estado == "VALIDADA" => unidades.push(ParteBitacoras::nueva(una, None, *filas)),
                    Some(_) => unidades.push(ParteBitacoras::nueva(una, None, UMBRAL_SUBDIVISION)),
                    None => match filtradas.get(&(t.clone(), tab.clone(), m.clone())) {
                        Some(([0, _, 0], _)) => {}
                        Some(([_, _, 0], suma)) => unidades.push(ParteBitacoras::nueva(una, None, *suma)),
                        _ => unidades.push(ParteBitacoras::nueva(una, None, UMBRAL_SUBDIVISION)),
                    },
                }
            }
        }
    }
    unidades.sort_by_key(|u| std::cmp::Reverse(u.peso));
    unidades
}

/// Partes de un reparto anterior de bitácoras, con la carpeta que alcanzó a crear cada una.
fn partes_guardadas(
    raiz: &Path,
    estado: &Value,
    fechas: Option<(NaiveDate, NaiveDate)>,
) -> Result<Option<Vec<ParteBitacoras>>, String> {
    let Some(partes) = estado["bitacoras_partes"].as_array().filter(|p| !p.is_empty()) else {
        return Ok(None);
    };
    let lista = |v: &Value, k: &str| -> Result<Vec<String>, String> {
        v[k].as_array()
            .ok_or(SIN_ALCANCE)?
            .iter()
            .map(|x| x.as_str().map(str::to_string).ok_or_else(|| SIN_ALCANCE.to_string()))
            .collect()
    };
    partes
        .iter()
        .map(|p| {
            let alcance = LoteBitacoras {
                tribunales: lista(&p["alcance"], "tribunals")?,
                modalidades: lista(&p["alcance"], "modalities")?,
                pestanas: lista(&p["alcance"], "tabs")?,
                fechas,
            };
            let carpeta = p["carpeta"]
                .as_str()
                .map(|r| raiz.join(relativa(r)))
                .filter(|c| c.join(MANIFIESTO).is_file());
            // Controles anteriores al reparto ponderado no traen tramo ni peso.
            let tramo = match p.get("paginas").filter(|v| !v.is_null()) {
                Some(v) => Some(bitacoras::TramoPaginas::desde_json(v).ok_or(SIN_ALCANCE)?),
                None => None,
            };
            Ok(ParteBitacoras { alcance, tramo, peso: p["peso"].as_u64().unwrap_or(0), carpeta })
        })
        .collect::<Result<Vec<_>, String>>()
        .map(Some)
}

fn relativa_a(raiz: &Path, carpeta: &Path) -> String {
    let resuelta = carpeta.canonicalize().unwrap_or_else(|_| carpeta.to_path_buf());
    let raiz_canonica = raiz.canonicalize().unwrap_or_else(|_| raiz.to_path_buf());
    resuelta
        .strip_prefix(&raiz_canonica)
        .or_else(|_| resuelta.strip_prefix(raiz))
        .unwrap_or(&resuelta)
        .to_string_lossy()
        .into_owned()
}

enum Parte {
    Avance(usize, String, Value),
    Carpeta(usize, PathBuf),
    Fin(usize, Result<Value, String>),
}

/// Estado del reparto que solo modifica el hilo que coordina: control del paquete y avance visible.
struct Reparto<'e> {
    estado: &'e mut Value,
    control: &'e Path,
    raiz: &'e Path,
    emitir: &'e mut dyn FnMut(Evento),
    total: usize,
    carpetas: Vec<Option<PathBuf>>,
    resultados: Vec<Option<Result<Value, String>>>,
    error: Option<String>,
}

impl Reparto<'_> {
    fn recibir(&mut self, mensaje: Parte) {
        match mensaje {
            Parte::Avance(i, nombre, mut valor) => {
                if nombre == "query" {
                    if let Some(etiqueta) = valor["label"].as_str() {
                        valor["label"] = json!(format!("Parte {} de {} · {etiqueta}", i + 1, self.total));
                    }
                }
                (self.emitir)(Evento::Avance(nombre, valor));
            }
            Parte::Carpeta(i, carpeta) => {
                self.estado["bitacoras_partes"][i]["carpeta"] = json!(relativa_a(self.raiz, &carpeta));
                self.carpetas[i] = Some(carpeta);
                if let Err(e) = escribir_control(self.control, self.estado) {
                    self.error.get_or_insert(e);
                }
            }
            Parte::Fin(i, resultado) => {
                // La carpeta de cada parte terminada queda en el control: «Retomar paquete…» no relee lo ya leído
                // aunque otra parte falle después.
                if let Some(carpeta) = resultado.as_ref().ok().and_then(|v| v["folder"].as_str()).map(PathBuf::from) {
                    self.recibir(Parte::Carpeta(i, carpeta));
                }
                self.resultados[i] = Some(resultado);
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn correr_parte(
    conexion: &dyn Conexion,
    catalogo: &Catalogo,
    alcance: &LoteBitacoras,
    tramo: Option<bitacoras::TramoPaginas>,
    retomar: Option<PathBuf>,
    indice: usize,
    op: &Opciones,
    respaldo: &Path,
    cancelar: &AtomicBool,
    avance: bitacoras::Avance<'_>,
    ayuda: Option<&std::sync::Arc<super::historia::AyudaHistoria>>,
) -> Result<Value, String> {
    let destino = respaldo.join(format!("bitacoras-parte-{}", indice + 1));
    let historia_anterior = retomar.as_ref().map(|c| c.join("historia").join("historias.json")).filter(|h| h.is_file());
    let opciones = bitacoras::Opciones {
        pausa: op.pausa,
        retomar,
        reutilizar_base: base_reutilizacion(op, respaldo),
        reutilizar_horas: op.reutilizar_horas,
        rapido: op.rapido,
        calendarios: op.calendarios,
        historico: op.historico,
        historia: op.historia.then_some(op.meses),
        historia_anterior,
        ahora: None,
        ayuda_historia: ayuda.filter(|_| op.historia).map(|a| (a.clone(), indice)),
        solo_ingresos: op.solo_ingresos.clone(),
    };
    bitacoras::ejecutar_tramo(conexion, catalogo, alcance, tramo, &destino, &opciones, cancelar, avance)
}

/// D-01 · C2: la parte terminó sin completarse porque su pestaña dejó de responder (cerrada, descartada por Chrome,
/// sin conexión local o con fallas seguidas): otra pestaña sana puede retomarla con lo ya leído.
/// Código anónimo de la caída de pestaña (para la telemetría del reparto), o `None` si la parte no cayó por su pestaña.
fn codigo_caida(resultado: &Result<Value, String>) -> Option<&'static str> {
    let detalle = match resultado {
        Ok(v) if v["estado"] == "INCOMPLETA" => v["detalle"].as_str().unwrap_or_default(),
        Ok(_) => return None,
        Err(e) => e.as_str(),
    };
    const CODIGOS: [&str; 9] = ["TAB_MISSING", "TAB_DISCARDED", "TAB_NOT_SITFA", "SITE_ACCESS", "SITE_PERMISSION",
        "LOCAL_SIN_CONEXION", "LOCAL_CERRADA", "LOCAL_SIN_RESPUESTA", "LOCAL_TIMEOUT"];
    // Las fallas seguidas de bitácoras cuentan solo si su último error es de la pestaña (el detalle lo incluye): cinco
    // fallas de datos (p. ej. identidad) no son una pestaña caída y se repetirían en otra.
    CODIGOS.iter().copied().find(|c| super::mensaje_codigo(c).is_some_and(|m| detalle.contains(m)) || detalle.contains(c))
        .or_else(|| detalle.contains("La extensión no respondió a tiempo").then_some("EXTENSION_SIN_RESPUESTA"))
}

/// Plazo de la segunda oportunidad de una pestaña que pareció caída antes de dejarla fuera del reparto.
#[cfg(not(test))]
const SEGUNDA_OPORTUNIDAD: Duration = Duration::from_secs(30);
#[cfg(test)]
const SEGUNDA_OPORTUNIDAD: Duration = Duration::from_millis(120);

/// Corrida del 04-dic: una historia lenta (75 s) dejó a la extensión sin consultar al puente más de 20 s y la parte
/// siguiente falló al instante como «sin conexión», aunque la pestaña seguía viva. Antes de abandonarla se la sondea
/// con `capabilities` (lectura inocua) cada pocos segundos durante `SEGUNDA_OPORTUNIDAD`.
fn segunda_oportunidad(con: &dyn Conexion, cancelar: &AtomicBool) -> bool {
    let hasta = std::time::Instant::now() + SEGUNDA_OPORTUNIDAD;
    let intervalo = SEGUNDA_OPORTUNIDAD / 10;
    loop {
        if !super::preferencias::esperar(intervalo, cancelar) {
            return false;
        }
        if con.llamar("capabilities", json!({}), Duration::from_secs(15)).is_ok() {
            return true;
        }
        if std::time::Instant::now() >= hasta {
            return false;
        }
    }
}

/// Carpeta de destino del usuario (`destino/Paquete CSMP …/respaldo`), si se pidió reutilizar bitácoras.
fn base_reutilizacion(op: &Opciones, respaldo: &Path) -> Option<PathBuf> {
    op.reutilizar.then(|| respaldo.parent().and_then(Path::parent).map(Path::to_path_buf)).flatten()
}

/// «N reutilizadas, M leídas ahora (ventana X h)».
fn texto_reutilizacion(r: &Value) -> Option<String> {
    r.is_object().then(|| {
        let n = |k: &str| r[k].as_u64().unwrap_or(0);
        format!("{} reutilizadas, {} leídas ahora (ventana {} h)", n("reutilizadas"), n("leidas_ahora"), n("ventana_horas"))
    })
}

fn mensaje_avance(indice: usize, nombre: &str, valor: Value) -> Parte {
    if nombre == "folder" {
        Parte::Carpeta(indice, PathBuf::from(valor.as_str().unwrap_or("")))
    } else {
        Parte::Avance(indice, nombre.to_string(), valor)
    }
}

/// Une los resultados de las partes como si fueran un solo lote de bitácoras.
fn combinar_diarios(partes: &[Value]) -> Value {
    let estados: Vec<&str> = partes.iter().map(|d| d["estado"].as_str().unwrap_or("")).collect();
    let estado = if estados.contains(&"CANCELADA") {
        "CANCELADA"
    } else if estados.iter().all(|e| *e == "COMPLETA") {
        "COMPLETA"
    } else {
        "INCOMPLETA"
    };
    let mut total = json!({
        "estado": estado, "folder": partes[0]["folder"], "manifest": partes[0]["manifest"],
        "detalle": partes.iter().map(|d| d["detalle"].as_str().unwrap_or("")).find(|d| !d.is_empty()).unwrap_or(""),
        "partes": partes.len(),
    });
    for clave in ["leidas", "fallidas", "consultas_fallidas", "calendarios_leidos", "calendarios_fallidos"] {
        total[clave] = json!(partes.iter().filter_map(|d| d[clave].as_u64()).sum::<u64>());
    }
    let mut historicos = serde_json::Map::new();
    let mut historias = serde_json::Map::new();
    let mut faltantes = serde_json::Map::new();
    for d in partes {
        for (k, v) in d["historias"].as_object().into_iter().flatten() {
            let n = historias.get(k).and_then(Value::as_u64).unwrap_or(0) + v.as_u64().unwrap_or(0);
            historias.insert(k.clone(), json!(n));
        }
        for (k, v) in d["historicos"].as_object().into_iter().flatten() {
            let n = historicos.get(k).and_then(Value::as_u64).unwrap_or(0) + v.as_u64().unwrap_or(0);
            historicos.insert(k.clone(), json!(n));
        }
        for (tribunal, item) in d["faltantes_por_tribunal"].as_object().into_iter().flatten() {
            let destino = faltantes.entry(tribunal.clone()).or_insert_with(|| json!({"nombre": item["nombre"]}));
            for (k, v) in item.as_object().into_iter().flatten().filter(|(k, _)| *k != "nombre") {
                let n = destino[k].as_u64().unwrap_or(0) + v.as_u64().unwrap_or(0);
                destino[k] = json!(n);
            }
        }
    }
    if let Some(primera) = partes.iter().map(|d| &d["reutilizacion"]).find(|r| r.is_object()) {
        let suma = |k: &str| partes.iter().filter_map(|d| d["reutilizacion"][k].as_u64()).sum::<u64>();
        total["reutilizacion"] = json!({"activada": true, "ventana_horas": primera["ventana_horas"],
            "reutilizadas": suma("reutilizadas"), "leidas_ahora": suma("leidas_ahora")});
    }
    total["historicos"] = Value::Object(historicos);
    if !historias.is_empty() {
        total["historias"] = Value::Object(historias);
    }
    total["faltantes_por_tribunal"] = Value::Object(faltantes);
    total
}

/// Bitácoras, calendarios, historia e histórico repartidos: cada parte del alcance es un lote completo que una
/// pestaña consulta y lee. Las pestañas toman partes de una cola; sin pestañas adicionales, la principal las lee
/// una tras otra (retomar un reparto). Cada parte queda en el control para retomarla por separado.
#[allow(clippy::too_many_arguments)]
fn bitacoras_repartidas(
    principal: &dyn Conexion,
    catalogo: &Catalogo,
    partes: Vec<ParteBitacoras>,
    canales: Vec<(&(dyn Conexion + Sync), Catalogo)>,
    op: &Opciones,
    respaldo: &Path,
    raiz: &Path,
    estado: &mut Value,
    control: &Path,
    cancelar: &AtomicBool,
    emitir: &mut dyn FnMut(Evento),
) -> Result<(Value, Vec<PathBuf>), String> {
    let total = partes.len();
    estado["bitacoras_partes"] = json!(partes
        .iter()
        .map(|p| {
            let a = &p.alcance;
            let mut v = json!({
                "alcance": {"tribunals": a.tribunales, "modalities": a.modalidades, "tabs": a.pestanas},
                "carpeta": p.carpeta.as_ref().map(|c| relativa_a(raiz, c)),
                "peso": p.peso,
            });
            if let Some(t) = p.tramo {
                v["paginas"] = t.a_json();
            }
            v
        })
        .collect::<Vec<_>>());
    escribir_control(control, estado)?;
    emitir(Evento::Estado(if canales.len() > 1 {
        format!("Bitácoras repartidas en {total} partes entre {} pestañas…", canales.len())
    } else {
        format!("Bitácoras en {total} partes, una tras otra en la pestaña principal…")
    }));
    let mut reparto = Reparto {
        estado,
        control,
        raiz,
        emitir,
        total,
        carpetas: partes.iter().map(|p| p.carpeta.clone()).collect(),
        resultados: (0..total).map(|_| None).collect(),
        error: None,
    };
    // Telemetría: qué pestaña leyó cada parte, cuándo y cómo terminó (sin datos de personas).
    let trabajo = std::sync::Mutex::new(Vec::<Value>::new());
    let ayuda = std::sync::Arc::new(super::historia::AyudaHistoria::default());
    let anotar = |pestana: usize, parte: usize, inicio: chrono::DateTime<chrono::Local>, duracion: Duration,
                  resultado: &Result<Value, String>, desenlace: &str, codigo: Option<&str>| {
        let mut fila = json!({
            "pestana": pestana + 1, "parte": parte + 1,
            "inicio": inicio.format("%H:%M:%S").to_string(), "duracion_s": (duracion.as_secs_f64() * 10.0).round() / 10.0,
            "desenlace": desenlace,
            "estado": resultado.as_ref().map_or("ERROR", |v| v["estado"].as_str().unwrap_or("")),
            "leidas": resultado.as_ref().ok().and_then(|v| v["leidas"].as_u64()).unwrap_or(0),
        });
        if let Some(c) = codigo {
            fila["codigo"] = json!(c);
        }
        trabajo.lock().unwrap_or_else(|e| e.into_inner()).push(fila);
    };
    if canales.len() > 1 {
        // C2: cola dinámica (ya en orden LPT) con robo de trabajo. Si una pestaña cae a mitad de una parte, la devuelve
        // al frente de la cola con su carpeta parcial (a lo sumo un traslado) para que otra pestaña sana la termine
        // sin repetir lo ya leído, y deja de tomar partes.
        struct EnCola {
            indice: usize,
            parte: ParteBitacoras,
            traslados: u8,
        }
        let cola = std::sync::Mutex::new(
            partes.into_iter().enumerate().map(|(indice, parte)| EnCola { indice, parte, traslados: 0 })
                .collect::<std::collections::VecDeque<_>>(),
        );
        let vivas = std::sync::atomic::AtomicUsize::new(canales.len());
        // Partes en curso. Se cambia junto con la cola (bajo su candado): una pestaña libre solo termina cuando la cola
        // está vacía y nadie más puede devolver una parte.
        let ocupadas = std::sync::atomic::AtomicUsize::new(0);
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::scope(|grupo| {
            for (n, (con, cat)) in canales.iter().enumerate() {
                let (tx, cola, vivas, ocupadas, ayuda) = (tx.clone(), &cola, &vivas, &ocupadas, &ayuda);
                let con: &(dyn Conexion + Sync) = *con;
                grupo.spawn(move || {
                    // Historia compartida: esta pestaña ayuda solo tras terminar una parte propia (su extensión quedó
                    // verificada y en Seguimiento) y deja de ayudar tras dos fallas seguidas.
                    // Como una parte: lecturas habilitadas en el puente y `lock` en la pestaña (sin él la extensión no
                    // indexa el listado de `search` y `history_open` se rechaza); `soltar` lo deshace antes de tomar una
                    // parte o al terminar.
                    let (mut ayudar, mut fallas, mut cargada, mut bloqueada) = (false, 0u8, None::<(usize, usize)>, false);
                    // Una sola segunda oportunidad por pestaña: una caída repetida la deja fuera del reparto.
                    let mut rescatada = false;
                    let mut pausa = super::preferencias::PausaAdaptativa::nueva(op.pausa, op.rapido.limitado());
                    let soltar = |bloqueada: &mut bool| {
                        if std::mem::take(bloqueada) {
                            let _ = con.llamar("unlock", json!({}), Duration::from_secs(8));
                            con.habilitar_lecturas(false);
                        }
                    };
                    let liberar = || {
                        let _candado = cola.lock().unwrap_or_else(|e| e.into_inner());
                        ocupadas.fetch_sub(1, Ordering::SeqCst);
                    };
                    loop {
                        if cancelar.load(Ordering::SeqCst) {
                            break;
                        }
                        let siguiente = {
                            let mut pendientes = cola.lock().unwrap_or_else(|e| e.into_inner());
                            match pendientes.pop_front() {
                                Some(item) => {
                                    ocupadas.fetch_add(1, Ordering::SeqCst);
                                    Some(item)
                                }
                                None if ocupadas.load(Ordering::SeqCst) == 0 => break,
                                None => None,
                            }
                        };
                        let Some(mut item) = siguiente else {
                            if let Some(robo) = ayudar.then(|| ayuda.robar(cargada)).flatten() {
                                let reloj = std::time::Instant::now();
                                let buscar = cargada != Some((robo.parte, robo.pagina));
                                let mut previa: Result<(), String> = Ok(());
                                if !bloqueada {
                                    con.habilitar_lecturas(true);
                                    previa = con.llamar("lock", json!({}), lote::PLAZO).map(|_| ());
                                    bloqueada = previa.is_ok();
                                    if !bloqueada { con.habilitar_lecturas(false); }
                                }
                                if buscar && previa.is_ok() {
                                    super::preferencias::esperar(pausa.pausa(), cancelar);
                                    previa = con.llamar("search", json!({"pairs": robo.pares, "timeout": 60_000}), lote::PLAZO)
                                        .and_then(|r| lote::cuerpo(&r, false).map(|_| ()));
                                    cargada = previa.is_ok().then_some((robo.parte, robo.pagina));
                                }
                                let respuesta = previa.and_then(|()| {
                                    super::preferencias::esperar(pausa.pausa(), cancelar);
                                    let inicio = std::time::Instant::now();
                                    let _cupo = super::historia::permiso_historia(1, cancelar);
                                    let r = con.llamar("history_open", json!({"params": robo.params, "timeout": 60_000}), lote::PLAZO);
                                    pausa.observar(inicio.elapsed(), r.is_ok());
                                    r
                                });
                                let fallida = respuesta.is_err();
                                ayuda.anotar(n + 1, cargada.is_some(), fallida, buscar, reloj.elapsed().as_secs_f64());
                                ayuda.entregar(&robo, respuesta);
                                fallas = if fallida { fallas + 1 } else { 0 };
                                ayudar = fallas < 2;
                                continue;
                            }
                            std::thread::sleep(Duration::from_millis(50));
                            continue;
                        };
                        soltar(&mut bloqueada);
                        cargada = None;
                        let i = item.indice;
                        let envio = tx.clone();
                        let avance = move |nombre: &str, valor: Value| {
                            let _ = envio.send(mensaje_avance(i, nombre, valor));
                        };
                        let p = &item.parte;
                        let (inicio, reloj) = (chrono::Local::now(), std::time::Instant::now());
                        let resultado = correr_parte(con, cat, &p.alcance, p.tramo, p.carpeta.clone(), i, op, respaldo, cancelar, &avance, Some(ayuda));
                        let duracion = reloj.elapsed();
                        let codigo = (!cancelar.load(Ordering::SeqCst)).then(|| codigo_caida(&resultado)).flatten();
                        let Some(codigo) = codigo else {
                            anotar(n, i, inicio, duracion, &resultado, "TERMINADA", None);
                            ayudar = fallas < 2 && op.historia;
                            let _ = tx.send(Parte::Fin(i, resultado));
                            liberar();
                            continue;
                        };
                        // La carpeta parcial (con lo ya leído) viaja con la parte.
                        let parcial = resultado.as_ref().ok().and_then(|v| v["folder"].as_str()).map(PathBuf::from);
                        item.parte.carpeta = parcial.filter(|c| c.join(MANIFIESTO).is_file()).or(item.parte.carpeta);
                        let devolver = |item: EnCola| {
                            let mut pendientes = cola.lock().unwrap_or_else(|e| e.into_inner());
                            pendientes.push_front(item);
                            ocupadas.fetch_sub(1, Ordering::SeqCst);
                        };
                        // Otra pestaña viva la retoma enseguida (a lo sumo un traslado) mientras esta espera su sondeo.
                        let mut propia = Some(item);
                        if propia.as_ref().is_some_and(|it| it.traslados < 1) && vivas.load(Ordering::SeqCst) > 1 {
                            let mut it = propia.take().expect("parte propia");
                            it.traslados += 1;
                            let _ = tx.send(Parte::Avance(i, "warning".into(), json!(format!(
                                "Pestaña {} detenida; su parte {} pasa a otra pestaña con lo ya leído.", n + 1, i + 1
                            ))));
                            devolver(it);
                        }
                        if !rescatada {
                            rescatada = true;
                            if segunda_oportunidad(con, cancelar) {
                                anotar(n, i, inicio, duracion, &resultado, "PESTANA_RECUPERADA", Some(codigo));
                                let _ = tx.send(Parte::Avance(i, "warning".into(), json!(format!(
                                    "Pestaña {} volvió a responder tras la espera y sigue leyendo.", n + 1
                                ))));
                                if let Some(it) = propia {
                                    devolver(it);
                                }
                                continue;
                            }
                        }
                        anotar(n, i, inicio, duracion, &resultado, "PESTANA_CAIDA", Some(codigo));
                        vivas.fetch_sub(1, Ordering::SeqCst);
                        // Sin respuesta: se intenta soltar SITFA y se deja un aviso que la página de conexión recoge en su
                        // próxima consulta (quita el «Descargando el lote…» si la pestaña vuelve).
                        let _ = con.llamar("unlock", json!({}), Duration::from_secs(8));
                        con.avisar_pestana_liberada();
                        let _ = tx.send(Parte::Avance(i, "warning".into(), json!(format!(
                            "Pestaña {} no volvió a responder ({codigo}); el lote sigue con las demás.", n + 1
                        ))));
                        if propia.is_some() {
                            let _ = tx.send(Parte::Fin(i, resultado));
                            liberar();
                        }
                        return;
                    }
                    soltar(&mut bloqueada);
                    vivas.fetch_sub(1, Ordering::SeqCst);
                });
            }
            drop(tx);
            for mensaje in rx {
                reparto.recibir(mensaje);
            }
        });
    } else {
        let celda = std::cell::RefCell::new(&mut reparto);
        for (i, p) in partes.into_iter().enumerate() {
            let avance = |nombre: &str, valor: Value| celda.borrow_mut().recibir(mensaje_avance(i, nombre, valor));
            let (inicio, reloj) = (chrono::Local::now(), std::time::Instant::now());
            let resultado = correr_parte(principal, catalogo, &p.alcance, p.tramo, p.carpeta, i, op, respaldo, cancelar, &avance, None);
            anotar(0, i, inicio, reloj.elapsed(), &resultado, "TERMINADA", None);
            celda.borrow_mut().recibir(Parte::Fin(i, resultado));
        }
    }
    let mut trabajo = trabajo.into_inner().unwrap_or_else(|e| e.into_inner());
    trabajo.sort_by_key(|f| (f["pestana"].as_u64(), f["inicio"].as_str().map(str::to_string)));
    let _ = std::fs::write(respaldo.join(super::telemetria::REPARTO), serde_json::to_vec_pretty(&json!({
        "version": 1, "pestanas": canales.len().max(1), "partes": total, "trabajo": trabajo,
        "historia_ayuda": ayuda.telemetria(),
    })).unwrap_or_default());
    if let Some(e) = reparto.error.take() {
        return Err(e);
    }
    let mut diarios = Vec::with_capacity(total);
    let mut errores = Vec::new();
    for (i, r) in reparto.resultados.iter().enumerate() {
        match r {
            Some(Ok(v)) => diarios.push(v.clone()),
            Some(Err(e)) => errores.push(format!("Parte {} · {e}", i + 1)),
            None => errores.push(format!("Parte {} · no terminó.", i + 1)),
        }
    }
    if !errores.is_empty() {
        return Err(format!(
            "Las bitácoras repartidas quedaron incompletas; usa «Retomar paquete…» para completar solo lo pendiente. {}",
            errores.join(" · ")
        ));
    }
    let carpetas: Vec<PathBuf> = diarios
        .iter()
        .map(|d| d["folder"].as_str().map(PathBuf::from).ok_or_else(|| "Una parte de bitácoras no identificó su carpeta.".to_string()))
        .collect::<Result<_, _>>()?;
    let respaldo_canonico = respaldo.canonicalize().unwrap_or_else(|_| respaldo.to_path_buf());
    if !carpetas.iter().all(|c| c.canonicalize().is_ok_and(|c| c.starts_with(&respaldo_canonico))) {
        return Err(FUENTES_FUERA.into());
    }
    for (i, c) in carpetas.iter().enumerate() {
        reparto.estado["bitacoras_partes"][i]["carpeta"] = json!(relativa_a(raiz, c));
    }
    registrar_origen(reparto.estado, control, respaldo, raiz, "bitacoras", &carpetas[0], reparto.emitir)?;
    let mut combinado = combinar_diarios(&diarios);
    // Libro de bitácoras de todas las partes; un fallo no anula la lectura.
    let manifiestos: Vec<PathBuf> = carpetas.iter().map(|c| c.join(MANIFIESTO)).collect();
    match super::excel::exportar_bitacoras(&manifiestos, &super::excel::nombre_libre(respaldo, "Bitacoras_RUS")) {
        Ok(r) => combinado["excel"] = json!(r.display().to_string()),
        Err(e) => (reparto.emitir)(Evento::Aviso(format!("No se generó el libro conjunto de bitácoras: {e}"))),
    }
    Ok((combinado, carpetas))
}

/// `Batch.plan(catalog)` para el alcance guardado, con el catálogo de Seguimiento ya cargado.
fn plan_del_alcance(alcance: &LoteBitacoras, catalogo: &Catalogo, edicion: Edicion) -> Result<PlanLote, String> {
    let lote = crate::descargador::SeleccionLote {
        tribunales: alcance.tribunales.clone(),
        pestanas: alcance.pestanas.clone(),
        modalidades: alcance.modalidades.clone(),
        informes: vec!["1".into()],
        medidas: vec![TODAS_LAS_MEDIDAS.into()],
        fechas: alcance.fechas,
        ..Default::default()
    };
    catalogo.planificar(edicion, &lote)
}

/// `meses_informes`: meses (mes, año) desde hoy hasta hoy + 60 días; a veces dos, a veces tres.
pub fn meses_informes(hoy: NaiveDate, dias: u32) -> Vec<(String, String)> {
    let fin = hoy + chrono::Days::new(u64::from(dias));
    let mut actual = hoy.with_day(1).unwrap_or(hoy);
    let mut meses = Vec::new();
    while actual <= fin {
        meses.push((actual.month().to_string(), actual.year().to_string()));
        actual = if actual.month() == 12 {
            NaiveDate::from_ymd_opt(actual.year() + 1, 1, 1)
        } else {
            NaiveDate::from_ymd_opt(actual.year(), actual.month() + 1, 1)
        }
        .unwrap_or(fin + chrono::Days::new(1));
    }
    meses
}

/// `bridge.call('catalog', {'screen': …})` + `catalogo_para`: el catálogo de otra pantalla, sin pasar por `Puente`.
fn catalogo_de(conexion: &dyn Conexion, pantalla: Pantalla) -> Result<Catalogo, String> {
    let codigo = match pantalla {
        Pantalla::Seguimiento => "seguimiento",
        Pantalla::Litigantes => "litigantes",
        Pantalla::CalendarioInformes => "calendario_informes",
        Pantalla::CalendarioMedidas => "calendario_medidas",
        Pantalla::Carga => "carga",
    };
    let datos = conexion.llamar("catalog", json!({"screen": codigo}), Duration::from_secs(75))?;
    if datos["pantalla"].as_str() != Some(codigo) {
        return Err("Chrome devolvió un catálogo de otra pantalla.".into());
    }
    serde_json::from_value(datos).map_err(|_| "Chrome no devolvió un catálogo válido.".into())
}

/// Plan de una consulta de calendario por tribunal (equivalente a `Batch(tribunals, …, screen='calendario_informes')`).
fn plan_calendario(
    catalogo: &Catalogo,
    alcance: &LoteBitacoras,
    mes: &str,
    anio: &str,
    edicion: Edicion,
) -> Result<PlanLote, String> {
    let mut consultas = Vec::new();
    for tribunal in &alcance.tribunales {
        let seleccion = Seleccion {
            tribunal: tribunal.clone(),
            mes: mes.to_string(),
            anio: anio.to_string(),
            ..Default::default()
        };
        consultas.push(catalogo.preparar(edicion, &seleccion)?);
    }
    Ok(PlanLote { consultas, fechas: None })
}

/// `aviso_faltantes`: un texto por tribunal; con `nombre` = false usa «tribunal N» (anotación del historial).
fn aviso_faltantes(faltantes: &Value, con_nombre: bool) -> Vec<String> {
    let Some(mapa) = faltantes.as_object() else { return Vec::new() };
    let mut claves: Vec<&String> = mapa.keys().collect();
    claves.sort();
    let mut avisos = Vec::new();
    for codigo in claves {
        if !con_nombre && !codigo.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        let item = &mapa[codigo];
        let mut partes = Vec::new();
        for (clave, etiqueta) in [("SIN_VINCULO", "sin vínculo"), ("FALLIDA", "fallidas"), ("PENDIENTE", "pendientes")] {
            if let Some(n) = item[clave].as_u64().filter(|n| *n > 0) {
                partes.push(format!("{n} {etiqueta}"));
            }
        }
        let nombre = item["nombre"].as_str().unwrap_or("");
        let tribunal = if con_nombre && !nombre.is_empty() {
            format!("{nombre} ({codigo})")
        } else {
            format!("tribunal {codigo}")
        };
        avisos.push(format!("Bitácoras no leídas en {tribunal}: {}.", partes.join(", ")));
    }
    avisos
}

/// Conserva ambos productos anteriores antes de publicar y no borra el temporal si falla la pareja.
fn publicar_captura(nuevo: &Path, objetivo: &Path, respaldo: &Path) -> Result<(), String> {
    let diagnostico_nuevo = nuevo.with_extension("diagnostico_cobertura.json");
    let diagnostico = objetivo.with_extension("diagnostico_cobertura.json");
    let marca = ahora().format("%Y-%m-%d %H-%M-%S-%6f").to_string();
    let anterior_zip = respaldo.join(format!("Captura_CSMP anterior {marca}.zip"));
    let anterior_diag = anterior_zip.with_extension("diagnostico_cobertura.json");
    let tenia_diag = diagnostico.exists();
    // Los respaldos son exclusivos, incluso si el reloj repite una marca.
    for (origen, anterior) in [(objetivo, &anterior_zip), (diagnostico.as_path(), &anterior_diag)] {
        if origen.exists() {
            if anterior.exists() {
                return Err("El archivo ya existe y no se sobrescribe.".into());
            }
            std::fs::copy(origen, anterior).map_err(|e| format!("No se pudo conservar el producto anterior: {e}"))?;
        }
    }
    if tenia_diag && !diagnostico_nuevo.is_file() {
        return Err("El nuevo paquete no trae diagnóstico; se conserva la pareja anterior.".into());
    }
    if diagnostico_nuevo.is_file() {
        std::fs::rename(&diagnostico_nuevo, &diagnostico).map_err(|e| format!("No se pudo publicar el diagnóstico: {e}"))?;
    }
    if let Err(e) = std::fs::rename(nuevo, objetivo) {
        // Devuelve el diagnóstico nuevo al temporal y restituye el anterior, si lo había.
        if diagnostico.is_file() && !diagnostico_nuevo.exists() {
            std::fs::rename(&diagnostico, &diagnostico_nuevo).map_err(|r| format!("No se pudo publicar el ZIP ({e}) ni recuperar su diagnóstico ({r}). Respaldo conservado."))?;
        }
        if tenia_diag {
            std::fs::copy(&anterior_diag, &diagnostico).map_err(|r| format!("No se pudo publicar el ZIP ({e}) ni restaurar el diagnóstico ({r}). Respaldo conservado."))?;
        }
        return Err(format!("No se pudo publicar el paquete: {e}"));
    }
    Ok(())
}

fn exportar_y_publicar_captura(
    lotes: &[PathBuf],
    objetivo: &Path,
    respaldo: &Path,
    mut opciones: OpcionesPaquete,
    historia_ok: &mut bool,
    cancelar: &AtomicBool,
    emitir: &mut dyn FnMut(Evento),
) -> Result<paquete::Exportado, String> {
    let temporal = respaldo.join(format!(".captura-{}", ahora().format("%Y%m%d%H%M%S%6f")));
    std::fs::create_dir_all(&temporal).map_err(|e| format!("No se pudo preparar el paquete: {e}"))?;
    let nuevo = temporal.join(ZIP);
    let resultado = match paquete::exportar_con(lotes, &nuevo, &opciones) {
        Ok(e) => Ok(e),
        Err(_) if opciones.historia.is_some() => {
            emitir(Evento::Aviso(HISTORIA_AVISO.into()));
            *historia_ok = false;
            opciones.historia = None;
            opciones.historias_extra.clear();
            let _ = std::fs::remove_file(&nuevo);
            paquete::exportar_con(lotes, &nuevo, &opciones)
        }
        Err(e) => Err(e),
    };
    let resultado = match resultado {
        Ok(e) => e,
        Err(e) => {
            let _ = std::fs::remove_dir_all(&temporal);
            return Err(e);
        }
    };
    if let Err(e) = checkpoint(cancelar) {
        let _ = std::fs::remove_dir_all(&temporal);
        return Err(e);
    }
    publicar_captura(&nuevo, objetivo, respaldo)?;
    let _ = std::fs::remove_dir_all(&temporal);
    Ok(resultado)
}

/// Etiqueta efímera de UNA ejecución del paquete. Chrome conserva solo páginas de búsqueda de
/// la primera fase y únicamente las puede restituir durante la segunda, por igualdad exacta de pares.
/// Nunca persiste el HTML ni la clave del ámbito ni los incluye en manifiestos.
struct ReusoConsultas<'a> {
    real: &'a dyn Conexion,
    ambito: String,
    fase: std::cell::Cell<u8>,
    limpiar: std::cell::Cell<bool>,
}
impl<'a> ReusoConsultas<'a> {
    fn nuevo(real: &'a dyn Conexion) -> Result<Self, String> {
        let mut azar = [0u8; 16];
        getrandom::fill(&mut azar).map_err(|_| "No se pudo crear el ámbito de la consulta local.")?;
        Ok(ReusoConsultas { real, ambito: azar.iter().map(|b| format!("{b:02x}")).collect(), fase: std::cell::Cell::new(0), limpiar: std::cell::Cell::new(false) })
    }
}
impl Conexion for ReusoConsultas<'_> {
    fn ejecutar_distribuido(
        &self, solicitud: &lote::Solicitud<'_>, emitir: &mut dyn FnMut(EventoLote),
    ) -> Option<Result<Vec<Value>, String>> {
        self.real.ejecutar_distribuido(solicitud, emitir)
    }
    fn llamar(&self, comando: &str, mut payload: Value, plazo: Duration) -> Result<Value, String> {
        let fase = self.fase.get();
        if fase < 2 && matches!(comando, "lock" | "search" | "search_and_download" | "unlock") {
            payload["flow_scope"] = json!(self.ambito);
            payload["flow_cache"] = json!(if fase == 0 { "record" } else { "replay" });
            if comando == "lock" { self.limpiar.set(true); }
        }
        let r = self.real.llamar(comando, payload, plazo);
        if comando == "unlock" && fase == 1 && r.is_ok() { self.limpiar.set(false); }
        r
    }
    fn habilitar_lecturas(&self, integral: bool) { self.real.habilitar_lecturas(integral); }
    fn soporta_search_and_download(&self) -> bool { self.real.soporta_search_and_download() }
    fn pestanas_bitacoras(
        &self, solicitud: &lote::Solicitud<'_>, emitir: &mut dyn FnMut(EventoLote),
    ) -> Vec<(&(dyn Conexion + Sync), Catalogo)> {
        self.real.pestanas_bitacoras(solicitud, emitir)
    }
}
impl Drop for ReusoConsultas<'_> {
    fn drop(&mut self) {
        if self.limpiar.get() { let _ = self.real.llamar("unlock", json!({}), Duration::from_secs(8)); }
    }
}

/// Fases del flujo y estado a partir del cual se puede retomar. `ejecutar` crea y ejecuta la carpeta; `retomar`
/// continúa una cortada.
#[allow(clippy::too_many_arguments)]
fn correr(
    conexion: &dyn Conexion,
    catalogo: &Catalogo,
    edicion: Edicion,
    plan: &PlanLote,
    alcance: &LoteBitacoras,
    destino_usuario: Option<&Path>,
    raiz: &Path,
    previo: Option<Control>,
    opciones: &Opciones,
    cancelar: &AtomicBool,
    emitir: &mut dyn FnMut(Evento),
) -> Result<Resultado, String> {
    let reloj = std::time::Instant::now();
    let r = correr_fases(conexion, catalogo, edicion, plan, alcance, destino_usuario, raiz, previo, opciones, cancelar, emitir);
    // Telemetría anónima junto al ZIP, también si el flujo falló (para buscar la causa).
    super::telemetria::escribir(raiz, &r.as_ref().map(|_| ()).map_err(Clone::clone), reloj.elapsed());
    r
}

#[allow(clippy::too_many_arguments)]
fn correr_fases(
    conexion: &dyn Conexion,
    catalogo: &Catalogo,
    edicion: Edicion,
    plan: &PlanLote,
    alcance: &LoteBitacoras,
    _destino_usuario: Option<&Path>,
    raiz: &Path,
    previo: Option<Control>,
    opciones: &Opciones,
    cancelar: &AtomicBool,
    emitir: &mut dyn FnMut(Evento),
) -> Result<Resultado, String> {
    let retomando = previo.is_some();
    if plan.fechas != alcance.fechas {
        return Err("El rango de consultas y bitácoras no coincide.".into());
    }
    if catalogo.pantalla != Pantalla::Seguimiento
        || plan.consultas.iter().any(|p| p.pantalla != Pantalla::Seguimiento)
    {
        return Err(SEGUIMIENTO.into());
    }
    let mut estado = match previo {
        Some(control) => control.datos,
        None => json!({
            "estado": "EN_CURSO", "fase": "consultas", "carpetas": {},
            "seleccion": {"tribunals": alcance.tribunales, "modalities": alcance.modalidades, "tabs": alcance.pestanas},
            "alcance_ingresos": {"solicitado": alcance_json(plan.fechas), "aplicado": null, "bitacoras_aplicado": null},
            "consultas_planificadas": plan.consultas.iter().map(|p| lote::seleccion_edicion(p, edicion)).collect::<Vec<_>>(),
            "compilacion": {"version": env!("CARGO_PKG_VERSION"), "commit": option_env!("GITHUB_SHA")},
        }),
    };
    let respaldo = raiz.join("respaldo");
    let control = respaldo.join(PROCESO);
    let guardadas = estado.get("opciones").cloned();
    let op = match guardadas {
        Some(v) => Opciones::desde_json(&v)?,
        None if retomando => return Err(OPCIONES_INVALIDAS.into()),
        None => {
            estado["opciones"] = opciones.a_json();
            opciones.clone()
        }
    };
    estado["opciones"]["pausa_ms"] = op.a_json()["pausa_ms"].clone();
    // Calendario por ingreso, historia, histórico y reutilización dependen de leer bitácoras.
    let op = if op.bitacoras {
        op
    } else {
        Opciones { calendarios: false, historia: false, historico: false, reutilizar: false, ..op }
    };
    estado["ultima_compilacion"] = json!({"version": env!("CARGO_PKG_VERSION"), "commit": option_env!("GITHUB_SHA")});
    std::fs::create_dir_all(&respaldo)
        .map_err(|e| format!("No se pudo crear la carpeta del paquete: {e}"))?;
    if estado["historial_version"] != 2 {
        estado["historial"] = json!([]);
        estado["historial_version"] = json!(2);
    }
    let reintentos = estado["reintentos"].as_u64().unwrap_or(0);
    anotar(&mut estado, &if retomando { format!("inicio; reintento {reintentos}") } else { "inicio".into() });
    escribir_control(&control, &estado)?;
    emitir(Evento::Carpeta(raiz.to_path_buf()));
    let anterior: BTreeMap<String, PathBuf> = if retomando {
        estado["carpetas"]
            .as_object()
            .map(|m| m.iter().filter_map(|(k, v)| Some((k.clone(), raiz.join(relativa(v.as_str()?))))).collect())
            .unwrap_or_default()
    } else {
        BTreeMap::new()
    };

    let reuso = if op.rapido.activado && !retomando && op.bitacoras { Some(ReusoConsultas::nuevo(conexion)?) } else { None };
    let conexion: &dyn Conexion = reuso.as_ref().map_or(conexion, |r| r as &dyn Conexion);
    let corrida = (|| -> Result<(Resultado, Value), String> {
        // -- consultas (`BatchRunner.run`)
        fase(&mut estado, &control, "consultas", cancelar, emitir)?;
        if consultas_validadas(anterior.get("consultas"), plan.fechas) {
            anotar(&mut estado, "consultas reutilizadas del intento anterior");
            emitir(Evento::Estado("Consultas ya validadas en el intento anterior: se reutilizan.".into()));
        } else {
            estado["alcance_ingresos"]["aplicado"] = Value::Null;
            estado["alcance_ingresos"]["bitacoras_aplicado"] = Value::Null;
            if let Some(carpetas) = estado["carpetas"].as_object_mut() {
                carpetas.remove("consultas");
            }
            let clave_sel = |s: &Value| {
                const CAMPOS: [&str; 10] = ["tribunal", "tab", "modality", "report", "screen", "state", "month", "year", "start", "end"];
                serde_json::to_string(&CAMPOS.map(|c| s.get(c).cloned().unwrap_or(Value::Null))).unwrap_or_default()
            };
            let respaldo_canonico = respaldo.canonicalize().unwrap_or_else(|_| respaldo.clone());
            // Recuperación real de Fase 1: reutiliza consultas ya verificadas de intentos cortados.
            let mut parciales_previas: Vec<paquete::Lote> = Vec::new();
            let mut terminadas: std::collections::BTreeSet<String> = std::collections::BTreeSet::new();
            if retomando {
                let mut rutas_parciales: Vec<PathBuf> = estado["carpetas_parciales_consultas"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(|s| raiz.join(relativa(s)))
                    .collect();
                if let Some(ant) = anterior.get("consultas") {
                    if !rutas_parciales.contains(ant) {
                        rutas_parciales.push(ant.clone());
                    }
                }
                for p in rutas_parciales {
                    let Ok(canon) = p.canonicalize() else { continue };
                    if !canon.starts_with(&respaldo_canonico) || !canon.is_dir() {
                        continue;
                    }
                    let Ok(cargado) = paquete::cargar_lote_con(&canon, true) else { continue };
                    if rango_comprobado_parcial(&canon, &cargado.resumen).ok() != Some(plan.fechas) {
                        continue;
                    }
                    let mut aporta = false;
                    for (q, _) in &cargado.consultas {
                        if matches!(q["estado"].as_str(), Some("VALIDADA" | "SIN_RESULTADOS"))
                            && terminadas.insert(clave_sel(&q["seleccion"]))
                        {
                            aporta = true;
                        }
                    }
                    if aporta {
                        parciales_previas.push(cargado);
                    }
                }
            }
            let pendientes: Vec<crate::descargador::Perfil> = plan
                .consultas
                .iter()
                .filter(|p| !terminadas.contains(&clave_sel(&lote::seleccion_edicion(p, edicion))))
                .cloned()
                .collect();
            let esperadas: Vec<Value> = plan.consultas.iter().map(|p| lote::seleccion_edicion(p, edicion)).collect();
            let carpeta_final = if pendientes.is_empty() && !parciales_previas.is_empty() {
                emitir(Evento::Estado("Todas las consultas ya estaban verificadas en respaldo: reuniendo…".into()));
                crate::descargador::flujo_csmp::reunir_fase_con_fechas(&parciales_previas, &esperadas, plan.fechas, &respaldo)?
            } else {
                let plan_ejecutar = if parciales_previas.is_empty() {
                    plan.clone()
                } else {
                    emitir(Evento::Estado(format!(
                        "Reanudando consultas: {} ya verificadas, {} pendientes…",
                        plan.consultas.len() - pendientes.len(),
                        pendientes.len()
                    )));
                    PlanLote { consultas: pendientes, fechas: plan.fechas }
                };
                let opciones_lote = OpcionesLote {
                    conservar_filtros: false,
                    evidencia: op.pdf_vacias,
                    pausa: op.rapido.pausa_lote(op.pausa),
                    reintentos_red: 2,
                };
                let mut carpeta = None;
                let mut relé = |evento: EventoLote| match evento {
                    EventoLote::Carpeta(c) => {
                        // Persistir la carpeta parcial de inmediato para poder retomar sin repetir lo descargado.
                        if c.canonicalize().is_ok_and(|x| x.starts_with(&respaldo_canonico)) {
                            let rel = relativa_a(raiz, &c);
                            if !estado["carpetas_parciales_consultas"].is_array() {
                                estado["carpetas_parciales_consultas"] = json!([]);
                            }
                            if let Some(arr) = estado["carpetas_parciales_consultas"].as_array_mut() {
                                let v = json!(rel);
                                if !arr.contains(&v) {
                                    arr.push(v);
                                    let _ = escribir_control(&control, &estado);
                                }
                            }
                        }
                        carpeta = Some(c);
                    }
                    EventoLote::Aviso(a) => emitir(Evento::Aviso(a)),
                    EventoLote::Estado(t) => emitir(Evento::Estado(t)),
                    EventoLote::Consulta { indice, total, etiqueta } => {
                        emitir(Evento::Estado(format!("Consultando {indice} de {total}: {etiqueta}")))
                    }
                    EventoLote::Pagina { pagina, total, .. } => emitir(Evento::Estado(format!("Página {pagina} de {total}"))),
                    _ => {}
                };
                lote::ejecutar(conexion, catalogo, edicion, &plan_ejecutar, &respaldo, &opciones_lote, cancelar, &mut relé)?;
                let carpeta = carpeta.ok_or_else(|| NO_IDENTIFICO.to_string())?;
                if parciales_previas.is_empty() {
                    carpeta
                } else {
                    let mut lotes_reunir = parciales_previas;
                    lotes_reunir.push(paquete::cargar_lote(&carpeta)?);
                    crate::descargador::flujo_csmp::reunir_fase_con_fechas(&lotes_reunir, &esperadas, plan.fechas, &respaldo)?
                }
            };
            registrar_origen(&mut estado, &control, &respaldo, raiz, "consultas", &carpeta_final, emitir)?;
        }
        let consultas = carpeta_del_estado(raiz, &estado, "consultas").ok_or_else(|| NO_IDENTIFICO.to_string())?;
        if !consultas_validadas(Some(&consultas), plan.fechas) {
            return Err("Las consultas no acreditan el rango de ingresos solicitado.".into());
        }
        estado["alcance_ingresos"]["aplicado"] = alcance_json(plan.fechas);
        escribir_control(&control, &estado)?;
        if !consultas.is_dir() {
            return Err(NO_IDENTIFICO.into());
        }
        checkpoint(cancelar)?;

        if let Some(r) = &reuso { r.fase.set(1); }
        // -- bitácoras, calendarios, historia e histórico (`DiaryRunner.run`)
        let (diarios, carpetas_bit) = if !op.bitacoras {
            estado["fases"]["bitacoras"] = json!({"estado": OMITIDA});
            estado["alcance_ingresos"]["bitacoras_aplicado"] = Value::Null;
            anotar(&mut estado, "bitácoras omitidas por el usuario");
            escribir_control(&control, &estado)?;
            emitir(Evento::Estado("Bitácoras omitidas por el usuario.".into()));
            (json!({"estado": OMITIDA, "leidas": 0, "fallidas": 0, "consultas_fallidas": 0}), Vec::new())
        } else {
        fase(&mut estado, &control, "bitacoras", cancelar, emitir)?;
        estado["alcance_ingresos"]["bitacoras_aplicado"] = Value::Null;
        escribir_control(&control, &estado)?;
        let op = Opciones { solo_ingresos: ingresos_consulta_inicial(&consultas), ..op.clone() };
        let previas = anterior.get("bitacoras").filter(|c| c.join(MANIFIESTO).is_file()).cloned();
        let guardadas = partes_guardadas(raiz, &estado, alcance.fechas)?;
        // Reparto entre pestañas: al retomar un reparto, o en un lote nuevo con varias pestañas que respondan.
        let mut reparto = None;
        if guardadas.is_some() || previas.is_none() {
            let opciones_prueba = OpcionesLote::default();
            let solicitud = lote::Solicitud {
                catalogo, edicion, plan, destino: &respaldo, opciones: &opciones_prueba, cancelar,
            };
            let mut relé = |evento: EventoLote| if let EventoLote::Aviso(a) = evento { emitir(Evento::Aviso(a)) };
            let canales = conexion.pestanas_bitacoras(&solicitud, &mut relé);
            let partes = match guardadas {
                Some(p) => Some(p),
                None if canales.len() > 1 => {
                    // C1: unidades ponderadas por los conteos de la Fase 1; sin resumen legible o con menos de dos
                    // unidades, el reparto anterior por tribunal.
                    let resumen = std::fs::read(consultas.join("resumen.json")).ok()
                        .and_then(|b| serde_json::from_slice::<Value>(&b).ok());
                    let unidades = resumen.map(|r| planificar_unidades(alcance, &r)).unwrap_or_default();
                    if unidades.len() > 1 {
                        Some(unidades)
                    } else {
                        let division = dividir_alcance(alcance, canales.len());
                        (division.len() > 1).then(|| division.into_iter().map(|a| ParteBitacoras::nueva(a, None, 0)).collect())
                    }
                }
                None => None,
            };
            if let Some(partes) = partes {
                reparto = Some((partes, canales));
            }
        }
        if let Some((partes, canales)) = reparto {
            bitacoras_repartidas(
                conexion, catalogo, partes, canales, &op, &respaldo, raiz, &mut estado, &control, cancelar, emitir,
            )?
        } else {
            let historia_anterior = previas.as_ref().map(|c| c.join("historia").join("historias.json")).filter(|h| h.is_file());
            let opciones_bit = bitacoras::Opciones {
                ayuda_historia: None,
                pausa: op.pausa,
                retomar: previas.clone(),
                reutilizar_base: base_reutilizacion(&op, &respaldo),
                reutilizar_horas: op.reutilizar_horas,
                rapido: op.rapido,
                calendarios: op.calendarios,
                historico: op.historico,
                historia: op.historia.then_some(op.meses),
                historia_anterior,
                ahora: None,
                solo_ingresos: op.solo_ingresos.clone(),
            };
            let carpeta_bitacoras = std::cell::RefCell::new(None::<PathBuf>);
            let diarios = {
                // `Avance` es un `Fn`: el emisor y la carpeta se comparten por dentro (RefCell) para no pedir `FnMut`.
                let emisor = std::cell::RefCell::new(&mut *emitir);
                let avance = |nombre: &str, valor: Value| {
                    if nombre == "folder" {
                        *carpeta_bitacoras.borrow_mut() = valor.as_str().map(PathBuf::from);
                    } else {
                        let mut emitir = emisor.borrow_mut();
                        emitir(Evento::Avance(nombre.to_string(), valor));
                    }
                };
                bitacoras::ejecutar_con_avance(conexion, catalogo, alcance, &respaldo, &opciones_bit, cancelar, &avance)?
            };
            checkpoint(cancelar)?;
            let carpeta_bitacoras = carpeta_bitacoras
                .into_inner()
                .or_else(|| diarios["folder"].as_str().map(PathBuf::from))
                .ok_or_else(|| "El lote de bitácoras no identificó su carpeta; no se creó el paquete.".to_string())?;
            registrar_origen(&mut estado, &control, &respaldo, raiz, "bitacoras", &carpeta_bitacoras, emitir)?;
            (diarios, vec![carpeta_bitacoras])
        }
        };
        checkpoint(cancelar)?;
        if diarios["estado"] == "COMPLETA" && diarios["consultas_fallidas"].as_u64() == Some(0) {
            estado["alcance_ingresos"]["bitacoras_aplicado"] = alcance_json(plan.fechas);
        }
        let n = |k: &str| diarios[k].as_u64().unwrap_or(0);
        let mut resumen_bit = format!(
            "bitácoras {}; leídas {}; no leídas {}; consultas fallidas {}",
            diarios["estado"].as_str().unwrap_or("?"),
            n("leidas"),
            n("fallidas"),
            n("consultas_fallidas"),
        );
        let historicos = &diarios["historicos"];
        let texto_historicos = match historicos {
            Value::Object(m) if !m.is_empty() => {
                let partes: Vec<String> = m.iter().map(|(k, v)| format!("'{k}': {}", v.as_u64().unwrap_or(0))).collect();
                format!("{{{}}}", partes.join(", "))
            }
            _ => String::new(),
        };
        if !texto_historicos.is_empty() {
            resumen_bit.push_str(&format!("; históricos {texto_historicos}"));
        }
        // 17-dic-2026: las historias que no se pudieron leer se informan (antes quedaban ocultas tras «COMPLETA»).
        if let Some(h) = diarios["historias"].as_object().filter(|m| !m.is_empty()) {
            let partes: Vec<String> = h.iter().map(|(k, v)| format!("'{k}': {}", v.as_u64().unwrap_or(0))).collect();
            resumen_bit.push_str(&format!("; historias {{{}}}", partes.join(", ")));
            let fallidas = h.get("FALLIDA").and_then(Value::as_u64).unwrap_or(0);
            if fallidas > 0 {
                emitir(Evento::Aviso(format!(
                    "{fallidas} historia(s) no se pudieron leer, aun después de reintentar. Las reglas que dependen de la historia no se aplican a esas causas; usa «Retomar paquete…» para volver a pedirlas."
                )));
            }
        }
        if op.bitacoras {
            anotar(&mut estado, &resumen_bit);
        }
        let reutilizacion = texto_reutilizacion(&diarios["reutilizacion"]);
        if let Some(texto) = &reutilizacion {
            estado["reutilizacion"] = diarios["reutilizacion"].clone();
            anotar(&mut estado, texto);
            emitir(Evento::Estado(format!("Bitácoras: {texto}.")));
        }
        let faltantes = diarios["faltantes_por_tribunal"].clone();
        for aviso in aviso_faltantes(&faltantes, true) {
            emitir(Evento::Aviso(aviso));
        }
        for aviso in aviso_faltantes(&faltantes, false) {
            anotar(&mut estado, &aviso);
        }
        escribir_control(&control, &estado)?;

        if let Some(r) = &reuso { r.fase.set(2); }
        // -- informes por vencer (`_informes`): solo con la hoja de Cumplimiento
        let (carpetas_informes, informes_completos) =
            informes(conexion, edicion, alcance, &respaldo, raiz, &mut estado, &control, &op, cancelar, emitir)?;

        // -- paquete (`package_current_lot`)
        fase(&mut estado, &control, "paquete", cancelar, emitir)?;
        let respaldo_canonico = respaldo.canonicalize().unwrap_or_else(|_| respaldo.clone());
        let manifiestos: Vec<PathBuf> = carpetas_bit.iter().map(|c| c.join(MANIFIESTO)).collect();
        if manifiestos.is_empty() == op.bitacoras
            || !manifiestos.iter().all(|m| m.canonicalize().is_ok_and(|m| m.starts_with(&respaldo_canonico)))
        {
            return Err(CONTROL_FUERA.into());
        }
        let manifiesto = manifiestos.first().cloned().unwrap_or_default();
        let historias: Vec<PathBuf> = carpetas_bit.iter().map(|c| c.join("historia").join("historias.json")).collect();
        let resumenes_historia: Vec<Option<Value>> = if op.historia {
            historias
                .iter()
                .map(|h| std::fs::read(h).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()))
                .collect()
        } else {
            Vec::new()
        };
        let resumen_historia = resumenes_historia.first().cloned().flatten();
        let mut historia_ok = !resumenes_historia.is_empty()
            && resumenes_historia.iter().all(|r| r.as_ref().is_some_and(|r| r["estado"] == "COMPLETA"));
        let historias_existentes: Vec<PathBuf> = if op.historia && op.historia_en_paquete {
            historias.iter().filter(|h| h.is_file()).cloned().collect()
        } else {
            Vec::new()
        };
        let mut avisos = Vec::new();
        if !informes_completos {
            avisos.push(("CALENDARIO_INCOMPLETO".to_string(), CALENDARIO_INCOMPLETO.to_string()));
        }
        let mut lotes = vec![consultas.clone()];
        lotes.extend(carpetas_informes.iter().cloned());
        let opciones_paquete = OpcionesPaquete {
            bitacoras: manifiestos,
            emparejar: true,
            historia: historias_existentes.first().cloned(),
            historias_extra: historias_existentes.into_iter().skip(1).collect(),
            historico: op.historico.then(|| carpetas_bit[0].clone()),
            historicos_extra: if op.historico { carpetas_bit.iter().skip(1).cloned().collect() } else { Vec::new() },
            meses: op.meses,
            avisos,
            consolidado: op.consolidado,
            bitacoras_omitidas: !op.bitacoras,
        };
        let objetivo = raiz.join(ZIP);
        let resultado = exportar_y_publicar_captura(
            &lotes, &objetivo, &respaldo, opciones_paquete, &mut historia_ok, cancelar, emitir,
        )?;
        let historico_fallido = op.historico && resultado.historico_incompleto;
        if historico_fallido {
            emitir(Evento::Aviso(HISTORICO_AVISO.into()));
        }
        let mut parcial = (op.bitacoras && diarios["estado"] != "COMPLETA") || n("fallidas") > 0 || n("consultas_fallidas") > 0;
        parcial |= n("calendarios_fallidos") > 0;
        parcial |= !informes_completos || historico_fallido;
        if op.historia {
            parcial |= !historia_ok;
        }
        estado["estado"] = json!(if parcial { "PARCIAL" } else { "COMPLETO" });
        estado["paquete"] = json!(objetivo.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
        let fin = format!(
            "fin {}{}",
            if parcial { "PARCIAL" } else { "COMPLETO" },
            if informes_completos { "" } else { "; calendario de informes incompleto" }
        );
        anotar(&mut estado, &fin);
        escribir_control(&control, &estado)?;
        let historico_incompleto = resultado.historico_incompleto;
        let mut valor = resultado.respuesta_interfaz();
        valor["path"] = json!(objetivo.to_string_lossy().into_owned());
        valor["sheets_folder"] = json!(consultas.to_string_lossy().into_owned());
        valor["diary_manifest"] = json!(manifiesto.to_string_lossy().into_owned());
        valor["partial"] = json!(parcial);
        if !op.bitacoras {
            valor["reuse"] = json!(format!("{SIN_BITACORAS}.{}", resultado_nota(&valor)));
            valor["bitacoras"] = json!({"estado": OMITIDA});
        }
        if let Some(texto) = reutilizacion {
            valor["reutilizacion"] = diarios["reutilizacion"].clone();
            valor["resumen_reutilizacion"] = json!(format!("Bitácoras: {texto}."));
        }
        if op.historia {
            valor["historia"] = resumen_historia.clone().unwrap_or_else(|| json!({"estado": "INCOMPLETA"}));
        }
        Ok((
            Resultado {
                paquete: objetivo,
                parcial,
                consultas,
                manifiesto,
                historia: resumen_historia,
                historico_incompleto,
            },
            valor,
        ))
    })();

    match corrida {
        Ok((resultado, valor)) => {
            emitir(Evento::Paquete(valor));
            Ok(resultado)
        }
        Err(e) => {
            estado["estado"] = json!("INCOMPLETO");
            let codigo = "ERROR_OPERACION";
            let fase_actual = estado["fase"].as_str().unwrap_or("").to_string();
            anotar(&mut estado, &format!("error en fase {fase_actual} ({codigo})"));
            let _ = escribir_control(&control, &estado);
            Err(e)
        }
    }
}

/// D-04 · Re-empaqueta un «Paquete CSMP …» ya descargado usando solo su `respaldo/`, sin conectar a SITFA ni volver
/// a descargar listados, bitácoras ni historias. Útil cuando la historia se descargó con `historia_en_paquete = false`.
pub fn reempaquetar_desde_respaldo(
    carpeta: &Path,
    historia_en_paquete: bool,
    consolidado: bool,
    cancelar: &AtomicBool,
    emitir: &mut dyn FnMut(Evento),
) -> Result<Resultado, String> {
    let reloj = std::time::Instant::now();
    let r = reempaquetar(carpeta, historia_en_paquete, consolidado, cancelar, emitir);
    if let Ok(raiz) = carpeta.canonicalize() {
        super::telemetria::escribir(&raiz, &r.as_ref().map(|_| ()).map_err(Clone::clone), reloj.elapsed());
    }
    r
}

fn reempaquetar(
    carpeta: &Path,
    historia_en_paquete: bool,
    consolidado: bool,
    cancelar: &AtomicBool,
    emitir: &mut dyn FnMut(Evento),
) -> Result<Resultado, String> {
    let raiz = carpeta.canonicalize().map_err(|_| CONTROL_AJENO.to_string())?;
    let control_leido = leer_control(&raiz)?;
    let mut estado = control_leido.datos;
    let respaldo = raiz.join("respaldo");
    let control = respaldo.join(PROCESO);
    let respaldo_canonico = respaldo.canonicalize().map_err(|_| CONTROL_AJENO.to_string())?;
    let mut op = Opciones::desde_json(estado.get("opciones").ok_or(OPCIONES_INVALIDAS)?)?;
    op.historia_en_paquete = op.historia && historia_en_paquete;
    op.consolidado = consolidado;
    if !op.bitacoras {
        op = Opciones { calendarios: false, historia: false, historia_en_paquete: false, historico: false, reutilizar: false, ..op };
    }
    estado["opciones"] = op.a_json();

    let consultas_rel = estado["carpetas"]["consultas"].as_str().ok_or(FUENTES_FUERA)?;
    let consultas = raiz.join(relativa(consultas_rel));
    let consultas_canon = consultas.canonicalize().map_err(|_| FUENTES_FUERA.to_string())?;
    if !consultas_canon.starts_with(&respaldo_canonico) || !consultas_canon.join("resumen.json").is_file() {
        return Err(FUENTES_FUERA.into());
    }

    let mut carpetas_bit: Vec<PathBuf> = Vec::new();
    if op.bitacoras {
        if let Some(partes) = estado["bitacoras_partes"].as_array().filter(|p| !p.is_empty()) {
            for p in partes {
                if let Some(rel) = p["carpeta"].as_str() {
                    let c = raiz.join(relativa(rel));
                    if c.canonicalize().is_ok_and(|x| x.starts_with(&respaldo_canonico)) && c.join(MANIFIESTO).is_file() {
                        carpetas_bit.push(c);
                    }
                }
            }
        } else if let Some(rel) = estado["carpetas"]["bitacoras"].as_str() {
            let c = raiz.join(relativa(rel));
            if c.canonicalize().is_ok_and(|x| x.starts_with(&respaldo_canonico)) && c.join(MANIFIESTO).is_file() {
                carpetas_bit.push(c);
            }
        }
    }
    let manifiestos: Vec<PathBuf> = carpetas_bit.iter().map(|c| c.join(MANIFIESTO)).collect();
    if manifiestos.is_empty() == op.bitacoras {
        return Err(CONTROL_FUERA.into());
    }

    let mut informes_k: Vec<String> = estado["carpetas"]
        .as_object()
        .map(|m| m.keys().filter(|k| k.starts_with("informes-")).cloned().collect())
        .unwrap_or_default();
    informes_k.sort();
    let mut carpetas_informes = Vec::new();
    for k in &informes_k {
        if let Some(rel) = estado["carpetas"][k].as_str() {
            let c = raiz.join(relativa(rel));
            if c.canonicalize().is_ok_and(|x| x.starts_with(&respaldo_canonico)) && c.join("resumen.json").is_file() {
                carpetas_informes.push(c);
            }
        }
    }

    checkpoint(cancelar)?;
    emitir(Evento::Fase("paquete".into()));
    let manifiesto = manifiestos.first().cloned().unwrap_or_default();
    let historias: Vec<PathBuf> = carpetas_bit.iter().map(|c| c.join("historia").join("historias.json")).collect();
    let resumenes_historia: Vec<Option<Value>> = if op.historia {
        historias
            .iter()
            .map(|h| std::fs::read(h).ok().and_then(|b| serde_json::from_slice::<Value>(&b).ok()))
            .collect()
    } else {
        Vec::new()
    };
    let resumen_historia = resumenes_historia.first().cloned().flatten();
    let mut historia_ok = !resumenes_historia.is_empty()
        && resumenes_historia.iter().all(|r| r.as_ref().is_some_and(|r| r["estado"] == "COMPLETA"));
    let historias_existentes: Vec<PathBuf> = if op.historia && op.historia_en_paquete {
        historias.iter().filter(|h| h.is_file()).cloned().collect()
    } else {
        Vec::new()
    };
    let mut lotes = vec![consultas.clone()];
    lotes.extend(carpetas_informes);
    let opciones_paquete = OpcionesPaquete {
        bitacoras: manifiestos,
        emparejar: true,
        historia: historias_existentes.first().cloned(),
        historias_extra: historias_existentes.into_iter().skip(1).collect(),
        historico: op.historico.then(|| carpetas_bit[0].clone()),
        historicos_extra: if op.historico { carpetas_bit.iter().skip(1).cloned().collect() } else { Vec::new() },
        meses: op.meses,
        avisos: Vec::new(),
        consolidado: op.consolidado,
        bitacoras_omitidas: !op.bitacoras,
    };
    let objetivo = raiz.join(ZIP);
    let resultado = exportar_y_publicar_captura(
        &lotes, &objetivo, &respaldo, opciones_paquete, &mut historia_ok, cancelar, emitir,
    )?;
    let historico_incompleto = op.historico && resultado.historico_incompleto;
    if historico_incompleto {
        emitir(Evento::Aviso(HISTORICO_AVISO.into()));
    }
    let parcial = historico_incompleto || (op.historia && !historia_ok) || resultado.aviso_cobertura.is_some();
    estado["fase"] = json!("paquete");
    estado["estado"] = json!(if parcial { "PARCIAL" } else { "COMPLETO" });
    estado["paquete"] = json!(objetivo.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
    anotar(&mut estado, &format!("re-empaquetado desde respaldo ({})", if parcial { "PARCIAL" } else { "COMPLETO" }));
    escribir_control(&control, &estado)?;
    let mut valor = resultado.respuesta_interfaz();
    valor["path"] = json!(objetivo.to_string_lossy().into_owned());
    valor["sheets_folder"] = json!(consultas.to_string_lossy().into_owned());
    valor["diary_manifest"] = json!(manifiesto.to_string_lossy().into_owned());
    valor["partial"] = json!(parcial);
    if op.historia {
        valor["historia"] = resumen_historia.clone().unwrap_or_else(|| json!({"estado": "INCOMPLETA"}));
    }
    emitir(Evento::Paquete(valor));
    Ok(Resultado {
        paquete: objetivo,
        parcial,
        consultas,
        manifiesto,
        historia: resumen_historia,
        historico_incompleto,
    })
}

/// Lo que `respuesta_interfaz` agregó tras el resumen de bitácoras (la nota del XLSX consolidado).
fn resultado_nota(valor: &Value) -> String {
    valor["reuse"].as_str().and_then(|r| r.strip_prefix(paquete::SIN_BITACORAS_ANADIDAS)).unwrap_or("").to_string()
}

/// `_informes`: calendario de informes por vencer de los próximos 60 días, solo con la hoja de Cumplimiento.
/// Devuelve (carpetas, completo): un mes que falla no descarta los ya descargados, pero el paquete queda parcial.
#[allow(clippy::too_many_arguments)]
fn informes(
    conexion: &dyn Conexion,
    edicion: Edicion,
    alcance: &LoteBitacoras,
    respaldo: &Path,
    raiz: &Path,
    estado: &mut Value,
    control: &Path,
    opciones: &Opciones,
    cancelar: &AtomicBool,
    emitir: &mut dyn FnMut(Evento),
) -> Result<(Vec<PathBuf>, bool), String> {
    if !opciones.informes || !alcance.pestanas.iter().any(|p| p == "Cumplimiento") {
        return Ok((Vec::new(), true));
    }
    fase(estado, control, "informes", cancelar, emitir)?;
    let meses = meses_informes(opciones.fecha_informes, 60);
    let mut carpetas = Vec::new();
    let corrida = (|| -> Result<(), String> {
        let catalogo = catalogo_de(conexion, Pantalla::CalendarioInformes)?;
        for (mes, anio) in &meses {
            let nombre = format!("informes-{anio}-{mes}");
            estado["fase"] = json!(nombre);
            escribir_control(control, estado)?;
            let plan = plan_calendario(&catalogo, alcance, mes, anio, edicion)?;
            let opciones_lote = OpcionesLote {
                conservar_filtros: false,
                evidencia: opciones.pdf_vacias,
                pausa: opciones.rapido.pausa_lote(opciones.pausa),
                reintentos_red: 2,
            };
            let mut carpeta = None;
            let mut relé = |evento: EventoLote| match evento {
                EventoLote::Carpeta(c) => carpeta = Some(c),
                EventoLote::Aviso(a) => emitir(Evento::Aviso(a)),
                _ => {}
            };
            lote::ejecutar(conexion, &catalogo, edicion, &plan, respaldo, &opciones_lote, cancelar, &mut relé)?;
            let carpeta = carpeta.ok_or_else(|| NO_IDENTIFICO.to_string())?;
            registrar_origen(estado, control, respaldo, raiz, &nombre, &carpeta, emitir)?;
            carpetas.push(carpeta);
        }
        Ok(())
    })();
    // `finally`: la consulta siguiente parte en Seguimiento; si no se puede volver, el aviso lo dirá.
    if !cancelar.load(Ordering::SeqCst) {
        let _ = conexion.llamar("catalog", json!({"screen": "seguimiento"}), Duration::from_secs(75));
    }
    match corrida {
        Ok(()) => Ok((carpetas.clone(), carpetas.len() == meses.len())),
        Err(e) => {
            if cancelar.load(Ordering::SeqCst) {
                return Err(CANCELADO.into());
            }
            emitir(Evento::Aviso(format!("{CALENDARIO_AVISO}{e}")));
            Ok((carpetas.clone(), false))
        }
    }
}

/// `run`: consulta, bitácoras, informes y ZIP en una carpeta nueva dentro de `destino`. No escribe en SITFA.
#[allow(clippy::too_many_arguments)]
pub fn ejecutar(
    conexion: &dyn Conexion,
    catalogo: &Catalogo,
    edicion: Edicion,
    plan: &PlanLote,
    alcance: &LoteBitacoras,
    destino: &Path,
    opciones: &Opciones,
    cancelar: &AtomicBool,
    emitir: &mut dyn FnMut(Evento),
) -> Result<Resultado, String> {
    let raiz = destino.join(nombre_carpeta());
    correr(conexion, catalogo, edicion, plan, alcance, Some(destino), &raiz, None, opciones, cancelar, emitir)
}

/// Plan de una sola hoja: las consultas del plan completo cuya pestaña es `hoja`, en el mismo orden.
fn plan_de_hoja(plan: &PlanLote, hoja: &str) -> PlanLote {
    let consultas = plan
        .consultas
        .iter()
        .filter(|p| matches!(&p.alcance, crate::descargador::Alcance::Seguimiento { pestana, .. } if pestana == hoja))
        .cloned()
        .collect();
    PlanLote { consultas, fechas: plan.fechas }
}

/// `run_por_hoja`: un paquete y un ZIP por hoja seleccionada, con su propio `proceso.json`. Cada hoja es un `run`
/// completo con su alcance reducido a esa pestaña (y los informes solo en Cumplimiento, como Python). Una hoja que
/// falla no impide las siguientes; si todas fallan se devuelve el primer error.
#[allow(clippy::too_many_arguments)]
pub fn ejecutar_por_hoja(
    conexion: &dyn Conexion,
    catalogo: &Catalogo,
    edicion: Edicion,
    plan: &PlanLote,
    alcance: &LoteBitacoras,
    destino: &Path,
    opciones: &Opciones,
    cancelar: &AtomicBool,
    emitir: &mut dyn FnMut(Evento),
) -> Result<Vec<Resultado>, String> {
    if plan.fechas != alcance.fechas {
        return Err("El rango de consultas y bitácoras no coincide.".into());
    }
    let mut resultados = Vec::new();
    let mut fallas: Vec<String> = Vec::new();
    let total = alcance.pestanas.len();
    for (numero, hoja) in alcance.pestanas.iter().enumerate() {
        if cancelar.load(Ordering::SeqCst) {
            break;
        }
        emitir(Evento::Estado(format!("Hoja {} de {total}: {hoja}.", numero + 1)));
        let de_la_hoja = LoteBitacoras {
            tribunales: alcance.tribunales.clone(),
            modalidades: alcance.modalidades.clone(),
            pestanas: vec![hoja.clone()],
            fechas: plan.fechas,
        };
        let mut opciones_hoja = opciones.clone();
        opciones_hoja.informes = opciones.informes && hoja == "Cumplimiento";
        let plan_hoja = plan_de_hoja(plan, hoja);
        match correr(
            conexion,
            catalogo,
            edicion,
            &plan_hoja,
            &de_la_hoja,
            Some(destino),
            &destino.join(nombre_carpeta()),
            None,
            &opciones_hoja,
            cancelar,
            emitir,
        ) {
            Ok(resultado) => resultados.push(resultado),
            Err(e) => {
                if cancelar.load(Ordering::SeqCst) {
                    return Err(e);
                }
                // Una hoja que falla no impide las siguientes; sus fuentes quedan en su propia carpeta.
                emitir(Evento::Aviso(format!("La hoja {hoja} no se pudo completar: {e}")));
                fallas.push(e);
            }
        }
    }
    if !fallas.is_empty() && resultados.is_empty() {
        return Err(fallas.remove(0));
    }
    Ok(resultados)
}

/// `retomar`: continúa un paquete cortado en `carpeta` («Paquete CSMP …»): no repite consultas validadas ni
/// bitácoras ya leídas y vuelve a crear el ZIP.
pub fn retomar(
    conexion: &dyn Conexion,
    catalogo: &Catalogo,
    edicion: Edicion,
    carpeta: &Path,
    opciones: &Opciones,
    cancelar: &AtomicBool,
    emitir: &mut dyn FnMut(Evento),
) -> Result<Resultado, String> {
    let raiz = carpeta.canonicalize().map_err(|_| CONTROL_AJENO.to_string())?;
    let mut control = leer_control(&raiz)?;
    if control.datos["estado"] == "COMPLETO" {
        return Err(YA_COMPLETO.into());
    }
    let alcance = alcance_guardado(&raiz, &control.datos)?;
    let plan = if let Some(v) = control.datos.get("consultas_planificadas") {
        let perfiles = v.as_array().filter(|p| !p.is_empty()).ok_or(CONTROL_INVALIDO)?;
        let mut consultas = Vec::with_capacity(perfiles.len());
        for p in perfiles {
            let texto = |k: &str| p[k].as_str().ok_or(CONTROL_INVALIDO);
            let (tribunal, pestana, modalidad) = (texto("tribunal")?, texto("tab")?, texto("modality")?);
            if p["screen"] != "seguimiento"
                || !alcance.tribunales.iter().any(|t| t == tribunal)
                || !alcance.pestanas.iter().any(|t| t == pestana)
                || !alcance.modalidades.iter().any(|m| m == modalidad) {
                return Err(CONTROL_INVALIDO.into());
            }
            let seleccion = Seleccion {
                tribunal: tribunal.into(), pestana: pestana.into(), modalidad: modalidad.into(),
                reporte: p["report"].as_str().unwrap_or(if pestana == "Cumplimiento" { TODAS_LAS_MEDIDAS } else { "" }).into(),
                ..Default::default()
            };
            let perfil = catalogo.preparar(edicion, &seleccion)?;
            if consultas.contains(&perfil) { return Err(CONTROL_INVALIDO.into()); }
            consultas.push(perfil);
        }
        PlanLote { consultas, fechas: alcance.fechas }
    } else {
        plan_del_alcance(&alcance, catalogo, edicion)?
    };
    control.datos["estado"] = json!("EN_CURSO");
    let reintentos = control.datos["reintentos"].as_u64().unwrap_or(0) + 1;
    control.datos["reintentos"] = json!(reintentos);
    correr(conexion, catalogo, edicion, &plan, &alcance, None, &raiz, Some(control), opciones, cancelar, emitir)
}

/// `pendientes`: paquetes cortados en `destino` de los últimos `dias`, del más reciente al más antiguo.
pub fn pendientes(destino: &Path, dias: u32) -> Vec<(PathBuf, String)> {
    let limite = std::time::SystemTime::now()
        .checked_sub(Duration::from_secs(u64::from(dias) * 86_400))
        .unwrap_or(std::time::SystemTime::UNIX_EPOCH);
    let mut encontrados = Vec::new();
    for entrada in std::fs::read_dir(destino).into_iter().flatten().flatten() {
        if !entrada.file_name().to_string_lossy().starts_with(PREFIJO) {
            continue;
        }
        let carpeta = entrada.path();
        let control = carpeta.join("respaldo").join(PROCESO);
        let Ok(meta) = std::fs::metadata(&control) else { continue };
        let Ok(modificado) = meta.modified() else { continue };
        if modificado < limite {
            continue;
        }
        let Ok(estado) = std::fs::read(&control).map_err(|_| ()).and_then(|b| serde_json::from_slice::<Value>(&b).map_err(|_| ())) else {
            continue;
        };
        if matches!(estado["estado"].as_str(), Some("EN_CURSO" | "INCOMPLETO")) {
            encontrados.push((modificado, carpeta, estado["fase"].as_str().unwrap_or("").to_string()));
        }
    }
    encontrados.sort_by_key(|e| std::cmp::Reverse(e.0));
    encontrados.into_iter().map(|(_, carpeta, fase)| (carpeta, fase)).collect()
}


#[cfg(test)]
pub(crate) mod pruebas {
    use super::*;
    use crate::descargador::sitfa_ficticio::SitfaFicticio;
    use crate::descargador::SeleccionLote;
    use base64::Engine;
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::sync::atomic::Ordering;
    use std::time::Duration;

    const PERSONAS: [(&str, &str, &str); 3] = [
        ("X-1-2026", "11111111-0", "Persona Ficticia 1"),
        ("X-2-2026", "11111112-0", "Persona Ficticia 2"),
        ("X-3-2026", "11111113-0", "Persona Ficticia 3"),
    ];

    /// Listado (con enlaces) o XLS (sin ellos) de tres personas ficticias, como el oráculo de Python.
    fn tabla(con_enlaces: bool, id: &str) -> String {
        let mut filas = String::new();
        for (n, (rit, rut, nombre)) in PERSONAS.iter().enumerate() {
            let (causa, ingreso) = (100 + n + 1, 200 + n + 1);
            let acciones = if con_enlaces {
                format!(
                    "<a onclick=\"ShowHistoria('901','{rit}','{causa}')\">Causa</a>\
                     <a onclick=\"ShowObservaciones('{causa}','901','{ingreso}','12','3','0')\">Obs</a>\
                     <a onclick=\"ShowInformesProgramados('{causa}','300','901','400','{rit}','01/03/2026',\
                     'PRM Centro Ficticio','{nombre}','6 Meses','3 Meses','{ingreso}','1')\">Inf</a>"
                )
            } else {
                String::new()
            };
            filas.push_str(&format!(
                "<tr><td>{rit}</td><td>{rut}</td><td>{nombre}</td><td>PRM Centro Ficticio</td><td>{acciones}</td></tr>"
            ));
        }
        format!("<table id=\"{id}\"><tr><td>RIT</td><td>RUT</td><td>Nombre</td><td>Derivacion</td><td>Acciones</td></tr>{filas}</table>")
    }

    /// Listado del calendario de informes: dos tablas y los RIT en el script, como SITFA.
    fn pagina_calendario() -> String {
        let filas: String = PERSONAS.iter().map(|(rit, _, nombre)| format!("<tr><td>{rit}</td><td>{nombre}</td></tr>")).collect();
        let tablas: String = ["TablaCalendarioSemana", "TablaCalendarioDia"]
            .iter()
            .map(|i| format!("<table id=\"{i}\">{filas}</table>"))
            .collect();
        let scripts: String = PERSONAS
            .iter()
            .map(|(rit, _, nombre)| format!("Ritxdias[dia] = \"{rit}\"; Nombresxdias[dia] = \"{nombre}\";"))
            .collect();
        format!("{tablas}<script>{scripts}</script>")
    }

    /// Bitácora sintética con una observación del centro; la identidad visible no siempre coincide.
    fn popup(params: &BTreeMap<String, String>) -> Vec<u8> {
        let cabecera = "<td>Tipo Observación</td><td>Etapa</td><td>Fecha Centro</td><td>Usuario Centro</td>\
                        <td>Observación Centro</td><td>Fecha Tribunal</td><td>Usuario Tribunal</td>\
                        <td>Observación Tribunal</td><td>Acción</td>";
        let fila = "<td>Al Tribunal</td><td>Cumplimiento</td><td>12/08/2026 10:13</td><td>Usuario ficticio</td>\
                    <td>Texto recortado</td><td>---</td><td>---</td><td>---</td><td><img id=\"44\"></td>";
        let mut campos: String = params
            .iter()
            .filter(|(k, _)| !["tipo_popUp", "RIT_Causa", "GLS_Nombre", "GLS_Centro"].contains(&k.as_str()))
            .map(|(k, v)| format!("<input type=\"hidden\" name=\"{k}\" value=\"{v}\">"))
            .collect();
        campos.push_str("<input type=\"hidden\" name=\"tipo_popUp\" value=\"\">");
        campos.push_str("<input type=\"hidden\" name=\"RIT_Causa\" value=\"X-1-2026\">");
        campos.push_str("<input type=\"hidden\" name=\"GLS_Nombre\" value=\"Persona ficticia\">");
        campos.push_str("<input type=\"hidden\" name=\"GLS_Centro\" value=\"PRM Centro ficticio\">");
        let ocultos = "<input type=\"hidden\" name=\"HOBS_Centro_44\" value=\"Texto completo\nSegunda línea\">\
                       <input type=\"hidden\" name=\"HOBS_Tribunal_44\" value=\"---\">\
                       <input type=\"hidden\" name=\"HCOD_Estado_44\" value=\"6\">\
                       <input type=\"hidden\" name=\"HFUN_Tribunal_44\" value=\"\">\
                       <input type=\"hidden\" name=\"HFLG_Envio_44\" value=\"1\">";
        format!(
            "<html><form name=\"InformesPpalForm\" action=\"/SITFAWEB/InformesDAction.do\">{campos}\
             <table id=\"TablaInforme\"><tr>{cabecera}</tr><tr>{fila}</tr>{ocultos}</table></form></html>"
        )
        .into_bytes()
    }

    /// Calendario del ingreso: formulario con la identidad del enlace y dos proyecciones (más una fila ENVIADO sin
    /// fecha de informe si `incoherente`).
    fn calendario(args: &[String], incoherente: bool) -> Vec<u8> {
        let campos = format!(
            "<input type=\"hidden\" name=\"COD_Tribunal\" value=\"{}\">\
             <input type=\"hidden\" name=\"COD_Tribunal_sel\" value=\"{}\">\
             <input type=\"hidden\" name=\"CRR_IdCausa\" value=\"{}\">\
             <input type=\"hidden\" name=\"ID_Ingreso\" value=\"{}\">",
            args[2], args[2], args[0], args[10]
        );
        let mut filas = "<tr><td>01/03/2026</td><td>15/03/2026</td><td>ENVIADO</td></tr>\
                         <tr><td>01/04/2026</td><td>---</td><td>PENDIENTE</td></tr>"
            .to_string();
        if incoherente {
            filas.push_str("<tr><td>01/05/2026</td><td>---</td><td>ENVIADO</td></tr>");
        }
        format!(
            "<html><form name=\"InformesPpalForm\" action=\"/SITFAWEB/InformesDAction.do\">{campos}\
             <table><tr><td>Fecha Proyección</td><td>Fecha Informe</td><td>Estado</td></tr>{filas}</table>\
             <span>Plazo remisión: 6 meses</span></form></html>"
        )
        .into_bytes()
    }

    pub(crate) fn catalogo_json_publico(pantalla: &str) -> Value {
        catalogo_json(pantalla)
    }

    fn catalogo_json(pantalla: &str) -> Value {
        let tribunales = json!({"901": "Juzgado de Familia Ficticio Norte", "902": "Juzgado de Familia Ficticio Sur"});
        match pantalla {
            "seguimiento" => json!({
                "pantalla": "seguimiento", "tribunales": tribunales,
                "modalidades": {"1": "Residencia", "2": "Ambulatorio", "3": "FAE", "4": "DCE"},
                "informes": {"1": "Por vencer (a 25 días)", "2": "Vencidos", "3": "Recibidos"},
                "medidas": {"4": "Por vencer (a 45 días)", "5": "Vencidos"},
                "pestanas": ["Espera", "Cumplimiento", "Informes", "Egresados"],
            }),
            _ => json!({
                "pantalla": pantalla, "tribunales": tribunales,
                "meses": {"1": "Enero", "2": "Febrero", "3": "Marzo", "4": "Abril", "5": "Mayo", "6": "Junio",
                          "7": "Julio", "8": "Agosto", "9": "Septiembre", "10": "Octubre", "11": "Noviembre", "12": "Diciembre"},
                "anios": {"2026": "2026", "2027": "2027"},
            }),
        }
    }

    /// SITFA ficticio del flujo: `SitfaFicticio` responde `prepare`; los listados, bitácoras y calendarios son los
    /// mismos documentos sintéticos que sirve el oráculo de Python.
    pub(crate) struct Doble {
        seguimiento: SitfaFicticio,
        calendario: SitfaFicticio,
        pantalla: RefCell<&'static str>,
        pares: RefCell<BTreeMap<String, String>>,
        mes: RefCell<String>,
        /// Cancela el flujo en la primera descarga de las consultas (caso cancelado_tras_consultas).
        cancelar_tras_consultas: bool,
        cancelar: Option<std::sync::Arc<AtomicBool>>,
        /// Ingreso cuya primera bitácora falla (caso bitacora_fallida).
        fallar_bitacora: RefCell<Option<String>>,
        /// E-Q10: pestaña de la última consulta preparada.
        tab: RefCell<String>,
        /// E-Q10: hoja que falla al prepararse.
        fallar_hoja: Option<&'static str>,
        /// E-Q10: hoja en la que se pide cancelar al descargar.
        cancelar_en_hoja: Option<&'static str>,
        /// 3A: el calendario agrega una fila ENVIADO sin fecha de informe junto a sus dos proyecciones válidas.
        calendario_incoherente: bool,
    }

    impl Doble {
        pub(crate) fn nuevo() -> Self {
            Self {
                seguimiento: SitfaFicticio::nuevo("seguimiento", &[]),
                calendario: SitfaFicticio::nuevo("calendario_informes", &[]),
                pantalla: RefCell::new("seguimiento"),
                pares: RefCell::new(BTreeMap::new()),
                mes: RefCell::new(String::new()),
                cancelar_tras_consultas: false,
                cancelar: None,
                fallar_bitacora: RefCell::new(None),
                tab: RefCell::new(String::new()),
                fallar_hoja: None,
                cancelar_en_hoja: None,
                calendario_incoherente: false,
            }
        }

        fn documento(&self, con_enlaces: bool) -> Vec<u8> {
            let pantalla = *self.pantalla.borrow();
            let pares = self.pares.borrow();
            let formulario: String = pares
                .iter()
                .map(|(k, v)| {
                    // La paginación del listado va con valores; prepare la entrega vacía para que la ponga la página.
                    let valor = if k.starts_with("NUM_Pagina") || k.starts_with("NUM_Total") { "1" } else { v.as_str() };
                    if ["COD_Tribunal_sel", "TIP_Consulta", "COD_Mes_sel", "COD_Anio_Sel"].contains(&k.as_str()) {
                        format!("<select name=\"{k}\"><option value=\"{valor}\" selected>{valor}</option></select>")
                    } else {
                        format!("<input name=\"{k}\" value=\"{valor}\">")
                    }
                })
                .collect();
            if pantalla.starts_with("calendario_") {
                format!(
                    "<html><body><form name=\"InformesPpalForm\" method=\"post\" action=\"/SITFAWEB/InformesDAction.do\">\
                     {formulario}{}</form><script>function ShowExcel(){{window.open(\"https://familia.pjud.cl/sitfa/reportes/u1_InfoPorVencer.xls\");}}</script></body></html>",
                    pagina_calendario()
                )
                .into_bytes()
            } else {
                let p = self.tab.borrow().clone();
                let id = match pantalla {
                    "litigantes" => "tablaLitigantes",
                    _ => match p.as_str() {
                        "Espera" => "tablaEspera",
                        "Informes" => "tablaInforme",
                        "Egresados" => "tablaEgresados",
                        _ => "tablaCumplimiento",
                    },
                };
                format!(
                    "<html><body><form name=\"InformesPpalForm\" method=\"post\" action=\"/SITFAWEB/InformesDAction.do\">\
                     {formulario}{}</form><script>function ShowExcel(){{window.open(\"https://familia.pjud.cl/sitfa/reportes/u1_listdemo.xls\");}}</script></body></html>",
                    tabla(con_enlaces, id)
                )
                .into_bytes()
            }
        }
    }

    fn digest(datos: &[u8]) -> String {
        use sha2::{Digest, Sha256};
        format!("{:x}", Sha256::digest(datos))
    }

    impl Conexion for Doble {
        fn llamar(&self, comando: &str, payload: Value, plazo: Duration) -> Result<Value, String> {
            match comando {
                "capabilities" => Ok(json!({
                    "tipo": "CSMP_RUS_CAPACIDADES", "version": "2.9.0", "escritura_rus": false,
                    "protocolos": {"bitacoras_lectura": 1, "descarga_conjunta": 1, "pdf_seleccion": 1,
                                   "pdf_copia_fija": 1, "calendario_lectura": 1, "historia_lectura": 1,
                                   "historico_lectura": 2},
                })),
                "lock" | "unlock" => Ok(json!({"ok": true})),
                "catalog" => {
                    let pantalla = match payload["screen"].as_str() {
                        Some("calendario_informes") => "calendario_informes",
                        Some("calendario_medidas") => "calendario_medidas",
                        Some("litigantes") => "litigantes",
                        _ => "seguimiento",
                    };
                    *self.pantalla.borrow_mut() = pantalla;
                    Ok(catalogo_json(pantalla))
                }
                "prepare" => {
                    let base = match *self.pantalla.borrow() {
                        "calendario_informes" => &self.calendario,
                        "calendario_medidas" => &self.calendario,
                        _ => &self.seguimiento,
                    };
                    if let Some(hoja) = payload["selection"]["tab"].as_str() {
                        *self.tab.borrow_mut() = hoja.to_string();
                        if self.fallar_hoja == Some(hoja) {
                            return Err(format!("La hoja {hoja} no se pudo preparar."));
                        }
                    }
                    let respuesta = base.llamar("prepare", payload.clone(), plazo)?;
                    let mut pares = BTreeMap::new();
                    for par in respuesta["pairs"].as_array().into_iter().flatten() {
                        if let Some([Value::String(k), Value::String(v)]) = par.as_array().map(Vec::as_slice) {
                            pares.insert(k.clone(), v.clone());
                        }
                    }
                    if let Some(mes) = payload["selection"]["month"].as_str().filter(|m| !m.is_empty()) {
                        *self.mes.borrow_mut() = mes.to_string();
                    }
                    *self.pares.borrow_mut() = pares;
                    Ok(respuesta)
                }
                "search" | "evidence_open" => {
                    for par in payload["pairs"].as_array().into_iter().flatten() {
                        if let Some([Value::String(k), Value::String(v)]) = par.as_array().map(Vec::as_slice) {
                            self.pares.borrow_mut().insert(k.clone(), v.clone());
                        }
                    }
                    let cuerpo = self.documento(comando == "search");
                    let mut respuesta = json!({"status": 200, "type": "text/html",
                        "body": base64::engine::general_purpose::STANDARD.encode(&cuerpo)});
                    if comando == "evidence_open" {
                        respuesta["digest"] = json!(digest(&cuerpo));
                    }
                    Ok(respuesta)
                }
                "download" => {
                    if self.cancelar_en_hoja == Some(self.tab.borrow().as_str()) {
                        if let Some(c) = &self.cancelar {
                            c.store(true, Ordering::SeqCst);
                        }
                    }
                    if self.cancelar_tras_consultas {
                        if let Some(c) = &self.cancelar {
                            c.store(true, Ordering::SeqCst);
                        }
                    }
                    let pantalla = *self.pantalla.borrow();
                    let cuerpo = if pantalla.starts_with("calendario_") {
                        let mes: u32 = self.mes.borrow().parse().unwrap_or(1);
                        let filas: String = PERSONAS
                            .iter()
                            .map(|(rit, _, nombre)| format!("<tr><td>{rit}</td><td>{nombre}</td><td>15/{mes:02}/2026</td></tr>"))
                            .collect();
                        format!("<html><meta charset=\"utf-8\"><table><tr><td>RIT</td><td>Nombre</td><td>Fecha Vencimiento</td></tr>{filas}</table></html>")
                    } else {
                        format!("<html><meta charset=\"utf-8\">{}</html>", tabla(false, "tablaCumplimiento"))
                    };
                    Ok(json!({"status": 200, "type": "application/vnd.ms-excel",
                              "body": base64::engine::general_purpose::STANDARD.encode(cuerpo)}))
                }
                "diary_open" => {
                    let params: BTreeMap<String, String> = serde_json::from_value(payload["params"].clone())
                        .map_err(|e| e.to_string())?;
                    let falla = self.fallar_bitacora.borrow().as_deref() == params.get("ID_Ingreso").map(String::as_str);
                    if falla {
                        *self.fallar_bitacora.borrow_mut() = None;
                        return Err("La bitácora no cargó.".into());
                    }
                    let cuerpo = popup(&params);
                    Ok(json!({"status": 200, "type": "text/html",
                              "body": base64::engine::general_purpose::STANDARD.encode(&cuerpo),
                              "digest": digest(&cuerpo), "params": payload["params"],
                              "startedAt": "2026-10-08T12:00:00Z"}))
                }
                "calendar_open" => {
                    let args: Vec<String> = serde_json::from_value(payload["args"].clone()).map_err(|e| e.to_string())?;
                    let cuerpo = calendario(&args, self.calendario_incoherente);
                    Ok(json!({"status": 200, "type": "text/html",
                              "body": base64::engine::general_purpose::STANDARD.encode(&cuerpo),
                              "digest": digest(&cuerpo), "args": payload["args"],
                              "startedAt": "2026-10-08T12:00:00Z"}))
                }
                "history_open" | "historico_open" => Err("El oráculo no sirve historia ni histórico.".into()),
                otro => Err(format!("comando no previsto en el doble: {otro}")),
            }
        }
    }

    fn datos() -> Value {
        serde_json::from_str(include_str!("../../tests/datos/flujo_paquete.json")).unwrap()
    }

    fn carpeta(nombre: &str) -> PathBuf {
        static SERIE: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let serie = SERIE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let base = std::env::temp_dir().join(format!("flow-flujo-{}-{nombre}-{serie}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        base
    }

    fn reconstruir(destino: &Path, archivos: &Value) {
        for (ruta, b64) in archivos.as_object().unwrap() {
            let ruta = destino.join(ruta);
            std::fs::create_dir_all(ruta.parent().unwrap()).unwrap();
            std::fs::write(ruta, base64::engine::general_purpose::STANDARD.decode(b64.as_str().unwrap()).unwrap()).unwrap();
        }
    }

    /// Fecha y hora de las carpetas e historial: `<FECHA>`; separadores a `/` para comparar Windows y Linux.
    fn normalizar(texto: &str) -> String {
        static RELOJ: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new(r"\d{4}-\d{2}-\d{2} \d{2}-\d{2}-\d{2}(-\d{6})?").unwrap());
        static MARCA: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new(r"^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}[+-]\d{2}:\d{2} ").unwrap());
        // Diferencia declarada (17-dic-2026): Rust agrega al historial el conteo de historias; Python no lo tiene.
        static HISTORIAS: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new(r"; historias \{[^}]*\}").unwrap());
        let texto = MARCA.replace(texto, "");
        let texto = HISTORIAS.replace_all(&texto, "");
        RELOJ.replace_all(&texto, "<FECHA>").replace('\\', "/")
    }

    // El oráculo Python congelado precede a la acreditación de alcance. Solo sus fixtures sintéticos
    // de reanudación válida se completan con el alcance conocido del guion (sin modificar el oráculo).
    fn acreditar_fixture(paquete: &Path) {
        let ruta = paquete.join("respaldo").join(PROCESO);
        let mut v: Value = serde_json::from_slice(&std::fs::read(&ruta).unwrap()).unwrap();
        v["alcance_ingresos"] = json!({"solicitado": alcance_json(None), "aplicado": alcance_json(None)});
        v["opciones"]["pausa_ms"] = json!(1);
        std::fs::write(ruta, serde_json::to_vec_pretty(&v).unwrap()).unwrap();
    }

    fn volcado_proceso(carpeta: &Path) -> Value {
        let Ok(crudo) = std::fs::read_to_string(carpeta.join("respaldo").join(PROCESO)) else {
            return json!({"invalido": true});
        };
        let Ok(datos) = serde_json::from_str::<Value>(&crudo) else { return json!({"invalido": true}) };
        if !datos.is_object() {
            return json!({"invalido": true});
        }
        let carpetas: BTreeMap<String, String> = datos["carpetas"]
            .as_object()
            .map(|m| m.iter().map(|(k, v)| (k.clone(), normalizar(v.as_str().unwrap_or("")))).collect())
            .unwrap_or_default();
        let mut opciones = datos["opciones"].clone();
        if let Some(o) = opciones.as_object_mut() { o.remove("pausa_ms"); }
        json!({
            "estado": datos["estado"], "fase": datos["fase"], "reintentos": datos["reintentos"].as_u64().unwrap_or(0),
            "paquete": normalizar(datos["paquete"].as_str().unwrap_or("")),
            "carpetas": carpetas,
            "historial": datos["historial"].as_array().into_iter().flatten()
                .map(|h| normalizar(h.as_str().unwrap_or(""))).collect::<Vec<_>>(),
            "opciones": opciones,
        })
    }

    fn zip(carpeta: &Path) -> Result<Value, String> {
        let ruta = carpeta.join(ZIP);
        let archivo = std::fs::File::open(&ruta).map_err(|e| format!("sin ZIP: {e}"))?;
        let mut zip = zip::ZipArchive::new(archivo).map_err(|e| e.to_string())?;
        let manifiesto: Value = {
            use std::io::Read;
            let mut texto = String::new();
            zip.by_name("manifest.json").map_err(|e| e.to_string())?.read_to_string(&mut texto).map_err(|e| e.to_string())?;
            serde_json::from_str(&texto).map_err(|e| e.to_string())?
        };
        let mut tablas = serde_json::Map::new();
        for nombre in ["consultas", "registros", "bitacoras", "calendarios", "historia_tramites", "documentos",
                       "incidencias", "escritos", "historico_proteccion"] {
            let filas = manifiesto["files"].as_array().into_iter().flatten()
                .find(|f| f["table"] == nombre).map(|f| f["rows"].clone()).unwrap_or_else(|| json!(0));
            tablas.insert(nombre.into(), filas);
        }
        let mut codigos: Vec<String> = Vec::new();
        {
            use std::io::Read;
            if let Ok(mut csv) = zip.by_name("data/incidencias.csv") {
                let mut texto = String::new();
                if csv.read_to_string(&mut texto).is_ok() {
                    let mut lineas = texto.lines();
                    if let Some(cabecera) = lineas.next() {
                        let columnas: Vec<&str> = cabecera.split(',').collect();
                        if let Some(i) = columnas.iter().position(|c| c.trim_matches('"') == "code") {
                            for linea in lineas {
                                if let Some(v) = linea.split(',').nth(i) {
                                    codigos.push(v.trim_matches('"').to_string());
                                }
                            }
                        }
                    }
                }
            }
        }
        codigos.sort();
        codigos.dedup();
        let estados = manifiesto["table_states"].clone();
        Ok(json!({
            "nombre": ZIP, "tablas": tablas, "estados": estados,
            "consolidado": manifiesto.get("consolidated").is_some_and(|v| !v.is_null()),
            "schema": manifiesto["schema_version"], "incidencias": codigos,
        }))
    }

    fn opciones(caso: &Value) -> Opciones {
        let mut op = Opciones {
            fecha_informes: chrono::NaiveDate::from_ymd_opt(2026, 10, 14).unwrap(),
            pausa: Duration::ZERO,
            ..Default::default()
        };
        if let Some(o) = caso["opciones"].as_object() {
            if let Some(v) = o.get("calendars").and_then(Value::as_bool) { op.calendarios = v; }
            if let Some(v) = o.get("historia").and_then(Value::as_bool) { op.historia = v; }
            if let Some(v) = o.get("historico").and_then(Value::as_bool) { op.historico = v; }
            if let Some(v) = o.get("informes").and_then(Value::as_bool) { op.informes = v; }
            if let Some(v) = o.get("consolidated").and_then(Value::as_bool) { op.consolidado = v; }
        }
        op
    }

    /// Corre un caso del oráculo y devuelve lo observable con la forma del JSON de Python.
    fn correr(caso: &Value) -> (Result<Resultado, String>, Vec<String>, Option<Value>, Option<Value>) {
        let nombre = caso["caso"].as_str().unwrap();
        let base = carpeta(nombre);
        let mut doble = Doble::nuevo();
        doble.cancelar_tras_consultas = caso["caso"] == "cancelado_tras_consultas";
        let cancelar = std::sync::Arc::new(AtomicBool::new(false));
        doble.cancelar = Some(cancelar.clone());
        if caso["caso"] == "bitacora_fallida" {
            *doble.fallar_bitacora.borrow_mut() = Some("201".into());
        }
        let catalogo: Catalogo = serde_json::from_value(catalogo_json("seguimiento")).unwrap();
        // La pantalla que no es Seguimiento se rechaza antes de planificar: se le pasa el catálogo equivocado.
        let ejecucion: Catalogo = if caso["otra_pantalla"].as_bool().unwrap_or(false) {
            serde_json::from_value(catalogo_json("calendario_informes")).unwrap()
        } else {
            catalogo.clone()
        };
        let alcance = LoteBitacoras {
            tribunales: vec!["901".into()], modalidades: vec!["2".into()], pestanas: vec!["Cumplimiento".into()], fechas: None,
        };
        let mut eventos: Vec<Evento> = Vec::new();
        let mut emitir = |e: Evento| eventos.push(e);
        let op = opciones(caso);
        let resultado = if caso["retomar"].as_bool().unwrap_or(false) {
            let entrada = base.join("entrada");
            reconstruir(&entrada, &caso["entrada"]);
            let paquete = std::fs::read_dir(&entrada).unwrap().flatten().map(|e| e.path())
                .find(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(PREFIJO))).unwrap();
            if matches!(nombre, "retomado" | "bitacora_retomada") { acreditar_fixture(&paquete); }
            retomar(&doble, &ejecucion, Edicion::Integral, &paquete, &op, cancelar.as_ref(), &mut emitir)
        } else {
            let lote = SeleccionLote {
                tribunales: vec!["901".into()], pestanas: vec!["Cumplimiento".into()], modalidades: vec!["2".into()],
                informes: vec!["1".into()], medidas: vec![TODAS_LAS_MEDIDAS.into()], ..Default::default()
            };
            let plan = catalogo.planificar(Edicion::Integral, &lote).unwrap();
            let destino = base.join("destino");
            std::fs::create_dir_all(&destino).unwrap();
            ejecutar(&doble, &ejecucion, Edicion::Integral, &plan, &alcance, &destino, &op, cancelar.as_ref(), &mut emitir)
        };
        let fases = eventos.iter().filter_map(|e| match e {
            Evento::Fase(f) => Some(f.clone()),
            _ => None,
        }).collect::<Vec<_>>();
        let buscar = |dir: &Path| {
            std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path())
                .find(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(PREFIJO)))
        };
        let paquete = match &resultado {
            Ok(r) => r.paquete.parent().map(Path::to_path_buf),
            Err(_) => buscar(&base.join("destino")).or_else(|| buscar(&base.join("entrada"))),
        };
        let proceso = paquete.as_ref().map(|p| volcado_proceso(p));
        let volcado_zip = paquete.as_ref().and_then(|p| zip(p).ok());
        let _ = std::fs::remove_dir_all(&base);
        (resultado, fases, proceso, volcado_zip)
    }

    /// Diferencias conocidas del escritor de paquetes (paquete.rs, fuera de este encargo): el manifiesto de Rust no
    /// lista escritos/historico_proteccion cuando el paquete no los trae, y agrega CONSOLIDADO_OMITIDO cuando el
    /// lote no es apto. Se comparan las tablas y los estados comunes y el resto de las incidencias.
    fn normalizar_zip(rust: &Value, python: &Value) -> (Value, Value) {
        let depurar = |v: &Value, claves: Option<Vec<String>>| {
            let mut v = v.clone();
            if let Some(tablas) = v["tablas"].as_object_mut() {
                for (_, fila) in tablas.iter_mut() {
                    if fila.is_null() {
                        *fila = json!(0);
                    }
                }
            }
            if let Some(estados) = v["estados"].as_object_mut() {
                if let Some(claves) = &claves {
                    estados.retain(|k, _| claves.contains(k));
                }
            }
            if let Some(codigos) = v["incidencias"].as_array_mut() {
                let extra = codigos.iter().filter(|c| *c == "CONSOLIDADO_OMITIDO").count();
                codigos.retain(|c| c != "CONSOLIDADO_OMITIDO");
                if extra > 0 {
                    let filas = v["tablas"]["incidencias"].as_u64().unwrap_or(0);
                    v["tablas"]["incidencias"] = json!(filas.saturating_sub(extra as u64));
                }
            }
            v
        };
        let comunes: Option<Vec<String>> = rust["estados"].as_object().map(|r| {
            r.keys().filter(|k| python["estados"].get(*k).is_some()).cloned().collect()
        });
        (depurar(rust, comunes.clone()), depurar(python, comunes))
    }

    fn comparar_caso(caso: &Value) -> Vec<String> {
        let nombre = caso["caso"].as_str().unwrap();
        let (resultado, fases, proceso, volcado) = correr(caso);
        let mut dif = Vec::new();
        match (&resultado, caso["error"].as_str()) {
            (Err(e), Some(p)) if e == p => {}
            (Err(e), Some(p)) => dif.push(format!("{nombre}: error distinto · Rust «{e}» · Python «{p}»")),
            (Err(e), None) => dif.push(format!("{nombre}: Rust falló («{e}») y Python no")),
            (Ok(_), Some(p)) => dif.push(format!("{nombre}: Python falló («{p}») y Rust no")),
            (Ok(_), None) => {}
        }
        if fases != caso["fases"].as_array().unwrap().iter().map(|f| f.as_str().unwrap().to_string()).collect::<Vec<_>>() {
            dif.push(format!("{nombre}.fases: Rust {fases:?} · Python {}", caso["fases"]));
        }
        let proceso_rust = proceso.unwrap_or(Value::Null);
        if &proceso_rust != &caso["proceso"] {
            dif.push(format!("{nombre}.proceso: Rust {proceso_rust} · Python {}", caso["proceso"]));
        }
        if let Ok(r) = &resultado {
            let esperado = &caso["resultado"];
            if Some(r.parcial) != esperado["parcial"].as_bool() {
                dif.push(format!("{nombre}.parcial: Rust {} · Python {}", r.parcial, esperado["parcial"]));
            }
            let historia = r.historia.as_ref().and_then(|h| h["estado"].as_str().map(str::to_string));
            if historia.as_deref() != esperado["historia"].as_str() {
                dif.push(format!("{nombre}.historia: Rust {historia:?} · Python {}", esperado["historia"]));
            }
            match &volcado {
                Some(obtenido) => {
                    let (a, b) = normalizar_zip(obtenido, &caso["zip"]);
                    if a != b {
                        dif.push(format!("{nombre}.zip: Rust {a} · Python {b}"));
                    }
                }
                None => dif.push(format!("{nombre}: el ZIP de Rust no se pudo leer")),
            }
        }
        dif
    }

    #[test]
    fn rango_y_pausa_sobreviven_interrupcion_y_nueva_sesion() {
        let fechas = Some((NaiveDate::from_ymd_opt(2026, 11, 1).unwrap(), NaiveDate::from_ymd_opt(2026, 11, 26).unwrap()));
        let catalogo: Catalogo = serde_json::from_value(catalogo_json("seguimiento")).unwrap();
        let seleccion = SeleccionLote {
            tribunales: vec!["901".into()], pestanas: vec!["Cumplimiento".into()], modalidades: vec!["2".into()],
            medidas: vec![TODAS_LAS_MEDIDAS.into()], fechas, ..Default::default()
        };
        let plan = catalogo.planificar(Edicion::Integral, &seleccion).unwrap();
        let alcance = LoteBitacoras { tribunales: seleccion.tribunales, modalidades: seleccion.modalidades, pestanas: seleccion.pestanas, fechas };
        for (nombre, tras_consultas) in [("antes", false), ("despues", true)] {
            let base = carpeta(nombre);
            let cancelar = AtomicBool::new(false);
            let mut raiz = None;
            let op = Opciones { pausa: Duration::from_millis(37), ..Default::default() };
            let primero = ejecutar(&Doble::nuevo(), &catalogo, Edicion::Integral, &plan, &alcance, &base, &op, &cancelar, &mut |e| {
                match e {
                    Evento::Carpeta(c) => { raiz = Some(c); if !tras_consultas { cancelar.store(true, Ordering::SeqCst); } }
                    Evento::Origen { fase, .. } if tras_consultas && fase == "consultas" => cancelar.store(true, Ordering::SeqCst),
                    _ => {}
                }
            });
            assert!(primero.is_err());
            let raiz = raiz.unwrap();
            let ruta = raiz.join("respaldo").join(PROCESO);
            let antes: Value = paquete::leer_json(&ruta).unwrap();
            assert_eq!(antes["alcance_ingresos"]["solicitado"], alcance_json(fechas));
            assert_eq!(antes["opciones"]["pausa_ms"], 37);
            assert_eq!(Opciones::desde_json(&antes["opciones"]).unwrap().pausa, op.pausa);
            assert_eq!(antes["compilacion"]["version"], env!("CARGO_PKG_VERSION"));
            let doble = Doble::nuevo();
            let resultado = retomar(&doble, &catalogo, Edicion::Integral, &raiz,
                &Opciones { pausa: Duration::from_secs(9), ..Default::default() }, &AtomicBool::new(false), &mut |_| {}).unwrap();
            let despues = paquete::leer_json(&ruta).unwrap();
            assert_eq!(despues["alcance_ingresos"]["aplicado"], alcance_json(fechas));
            assert_eq!(despues["alcance_ingresos"]["bitacoras_aplicado"], alcance_json(fechas));
            assert_eq!(despues["opciones"]["pausa_ms"], 37);
            let resumen = paquete::leer_json(&resultado.consultas.join("resumen.json")).unwrap();
            assert_eq!(rango_comprobado_lote(&resultado.consultas, &resumen).unwrap(), fechas);
            let diario = paquete::leer_json(&resultado.manifiesto).unwrap();
            assert_eq!(diario["seleccion"]["dates"], json!({"start": "01/11/2026", "end": "26/11/2026"}));
            assert_eq!(doble.pares.borrow().get("FLG_Consulta").map(String::as_str), Some("1"));
            assert_eq!(doble.pares.borrow().get("FEC_Inicio").map(String::as_str), Some("01/11/2026"));
            assert_eq!(doble.pares.borrow().get("FEC_Fin").map(String::as_str), Some("26/11/2026"));
            assert!(resultado.paquete.is_file());
            assert!(resultado.paquete.with_extension("diagnostico_cobertura.json").is_file());
            // Una alteración del comprobante debe invalidar la acreditación (no basta el resumen).
            let comprobante = resultado.consultas.join("verificacion 001.json");
            let mut v = paquete::leer_json(&comprobante).unwrap();
            v["filtro_fecha"] = Value::Null;
            std::fs::write(&comprobante, serde_json::to_vec(&v).unwrap()).unwrap();
            assert!(rango_comprobado_lote(&resultado.consultas, &resumen).is_err());
            let _ = std::fs::remove_dir_all(&base);
        }
        let mut v = Opciones::default().a_json();
        v["pausa_ms"] = json!(0);
        assert!(Opciones::desde_json(&v).is_err());
        v.as_object_mut().unwrap().remove("pausa_ms");
        assert_eq!(Opciones::desde_json(&v).unwrap().pausa, Duration::from_secs(1));
        assert!(leer_alcance_ingresos(&Value::Null).is_err());
    }

    #[test]
    fn publicar_reemplazo_conserva_pareja_anterior_y_revierte_si_falla_zip() {
        let base = carpeta("publicar-pareja");
        let respaldo = base.join("respaldo");
        let temporal = respaldo.join("temporal");
        std::fs::create_dir_all(&temporal).unwrap();
        let objetivo = base.join(ZIP);
        let nuevo = temporal.join(ZIP);
        let diagnostico = objetivo.with_extension("diagnostico_cobertura.json");
        let diagnostico_nuevo = nuevo.with_extension("diagnostico_cobertura.json");
        std::fs::write(&objetivo, b"zip anterior").unwrap();
        std::fs::write(&diagnostico, b"diag anterior").unwrap();
        std::fs::write(&diagnostico_nuevo, b"diag nuevo").unwrap();
        assert!(publicar_captura(&nuevo, &objetivo, &respaldo).is_err());
        assert_eq!(std::fs::read(&objetivo).unwrap(), b"zip anterior");
        assert_eq!(std::fs::read(&diagnostico).unwrap(), b"diag anterior");
        assert_eq!(std::fs::read(&diagnostico_nuevo).unwrap(), b"diag nuevo");
        // Usar carpeta distinta para evitar colisión de marcas en relojes de baja resolución.
        let respaldo2 = respaldo.join("otra");
        std::fs::create_dir(&respaldo2).unwrap();
        std::fs::write(&nuevo, b"zip nuevo").unwrap();
        publicar_captura(&nuevo, &objetivo, &respaldo2).unwrap();
        assert_eq!(std::fs::read(&objetivo).unwrap(), b"zip nuevo");
        assert_eq!(std::fs::read(&diagnostico).unwrap(), b"diag nuevo");
        let anteriores: Vec<_> = std::fs::read_dir(&respaldo2).unwrap().map(|e| std::fs::read(e.unwrap().path()).unwrap()).collect();
        assert!(anteriores.iter().any(|a| a.as_slice() == b"zip anterior"));
        assert!(anteriores.iter().any(|a| a.as_slice() == b"diag anterior"));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// E-Q9 · El flujo completo de Rust contra `flujo_paquete.run`/`retomar` de Python sobre el mismo mundo sintético.
    #[test]
    fn flujo_paquete_igual_a_python() {
        let datos = datos();
        let casos = datos["casos"].as_array().unwrap();
        let (mut errores, mut fases) = (0usize, 0usize);
        let mut diferencias = Vec::new();
        for caso in casos {
            diferencias.extend(comparar_caso(caso));
            if caso["error"].is_string() {
                errores += 1;
            }
            fases += caso["fases"].as_array().unwrap().len();
        }
        assert!(diferencias.is_empty(), "{}", diferencias.join("\n"));
        assert_eq!((casos.len(), errores, fases), (12, 4, 26), "conteos del oráculo");
        println!("oraculo flujo de paquete: {} casos, {errores} errores, {fases} fases", casos.len());
    }

    /// Alterar una fase, un mensaje de error y una tabla del ZIP debe hacer fallar el comparador.
    #[test]
    fn oraculo_de_flujo_paquete_detecta_alteraciones() {
        let datos = datos();
        let mut caso = datos["casos"][0].clone();
        caso["fases"][0] = json!("otra");
        assert!(comparar_caso(&caso).iter().any(|d| d.contains("fases")), "fase alterada no detectada");
        let mut caso = datos["casos"].as_array().unwrap().iter().find(|c| c["caso"] == "otra_pantalla").unwrap().clone();
        caso["error"] = json!("otro mensaje");
        assert!(comparar_caso(&caso).iter().any(|d| d.contains("error")), "mensaje alterado no detectado");
        let mut caso = datos["casos"][0].clone();
        caso["zip"]["tablas"]["bitacoras"] = json!(99);
        assert!(comparar_caso(&caso).iter().any(|d| d.contains(".zip")), "tabla alterada no detectada");
        // E-Q10: una alteración por hoja también debe detectarse.
        let mut por_hoja = datos["por_hoja"][0].clone();
        por_hoja["paquetes"][1]["zip"]["tablas"]["bitacoras"] = json!(99);
        assert!(comparar_por_hoja(&por_hoja).iter().any(|d| d.contains("zip")), "alteración por hoja no detectada");
    }

    /// E-Q10 · Un paquete por hoja contra `run_por_hoja`: fases globales, paquetes completos, una hoja que falla y la
    /// cancelación en la segunda hoja con su retomar.
    fn comparar_por_hoja(caso: &Value) -> Vec<String> {
        let nombre = caso["caso"].as_str().unwrap();
        let hojas: Vec<String> = caso["hojas"].as_array().unwrap().iter().map(|h| h.as_str().unwrap().to_string()).collect();
        let base = carpeta(&format!("por-hoja-{nombre}"));
        let mut doble = Doble::nuevo();
        doble.fallar_hoja = match nombre {
            "una_hoja_falla" => Some("Espera"),
            _ => None,
        };
        doble.cancelar_en_hoja = if nombre == "cancelada_y_retomada" { Some("Espera") } else { None };
        let cancelar = std::sync::Arc::new(AtomicBool::new(false));
        doble.cancelar = Some(cancelar.clone());
        let catalogo: Catalogo = serde_json::from_value(catalogo_json("seguimiento")).unwrap();
        let lote = SeleccionLote {
            tribunales: vec!["901".into()],
            pestanas: hojas.clone(),
            modalidades: vec!["2".into()],
            informes: vec!["1".into()],
            medidas: vec![TODAS_LAS_MEDIDAS.into()],
            ..Default::default()
        };
        let plan = catalogo.planificar(Edicion::Integral, &lote).unwrap();
        let alcance = LoteBitacoras {
            tribunales: vec!["901".into()], modalidades: vec!["2".into()], pestanas: hojas.clone(), fechas: None,
        };
        let destino = base.join("destino");
        std::fs::create_dir_all(&destino).unwrap();
        let mut eventos = Vec::new();
        let resultado = ejecutar_por_hoja(
            &doble, &catalogo, Edicion::Integral, &plan, &alcance, &destino,
            &Opciones { pausa: Duration::ZERO, fecha_informes: NaiveDate::from_ymd_opt(2026, 10, 14).unwrap(), ..Default::default() },
            &cancelar, &mut |e| eventos.push(e),
        );
        let mut dif = Vec::new();
        let fases: Vec<String> = eventos.iter().filter_map(|e| match e {
            Evento::Fase(f) => Some(f.clone()),
            _ => None,
        }).collect();
        if fases != caso["fases"].as_array().unwrap().iter().map(|f| f.as_str().unwrap().to_string()).collect::<Vec<_>>() {
            dif.push(format!("{nombre}.fases: Rust {fases:?} · Python {}", caso["fases"]));
        }
        match (&resultado, caso["error"].as_str()) {
            (Ok(_), None) => {}
            (Err(e), Some(p)) if e == p => {}
            (Err(e), Some(p)) => dif.push(format!("{nombre}: error distinto · Rust «{e}» · Python «{p}»")),
            (Err(e), None) => dif.push(format!("{nombre}: Rust falló («{e}») y Python no")),
            (Ok(_), Some(p)) => dif.push(format!("{nombre}: Python falló («{p}») y Rust no")),
        }
        if let Ok(resultados) = &resultado {
            let paquetes = caso["paquetes"].as_array().unwrap();
            if resultados.len() != paquetes.len() {
                dif.push(format!("{nombre}: {} paquetes en Rust y {} en Python", resultados.len(), paquetes.len()));
            }
            for (r, p) in resultados.iter().zip(paquetes) {
                let proceso = volcado_proceso(r.paquete.parent().unwrap());
                if proceso != p["proceso"] {
                    dif.push(format!("{nombre}.proceso: Rust {proceso} · Python {}", p["proceso"]));
                }
                if let Ok(z) = zip(r.paquete.parent().unwrap()) {
                    let (a, b) = normalizar_zip(&z, &p["zip"]);
                    if a != b {
                        dif.push(format!("{nombre}.zip: Rust {a} · Python {b}"));
                    }
                } else {
                    dif.push(format!("{nombre}: el ZIP de Rust no se pudo leer"));
                }
            }
        }
        // La cancelación deja una carpeta cortada: se retoma y debe completarse igual que Python.
        if let Some(entrada) = caso.get("entrada").and_then(Value::as_object) {
                let dir = base.join("entrada");
            reconstruir(&dir, &Value::Object(entrada.clone()));
            let paquete = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path())
                .find(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(PREFIJO)))
                .unwrap();
            let doble = Doble::nuevo();
            let (mut eventos, cancelar) = (Vec::new(), AtomicBool::new(false));
            acreditar_fixture(&paquete);
            let retomado = retomar(
                &doble, &catalogo, Edicion::Integral, &paquete,
                &Opciones { pausa: Duration::ZERO, ..Default::default() }, &cancelar, &mut |e| eventos.push(e),
            );
            let esperado = &caso["retomado"];
            match (&retomado, esperado["error"].as_str()) {
                (Ok(r), None) => {
                    let proceso = volcado_proceso(r.paquete.parent().unwrap());
                    if proceso != esperado["proceso"] {
                        dif.push(format!("{nombre}.retomado.proceso: Rust {proceso} · Python {}", esperado["proceso"]));
                    }
                    if let Ok(z) = zip(r.paquete.parent().unwrap()) {
                        let (a, b) = normalizar_zip(&z, &esperado["zip"]);
                        if a != b {
                            dif.push(format!("{nombre}.retomado.zip: Rust {a} · Python {b}"));
                        }
                    }
                }
                (Err(e), Some(p)) if e == p => {}
                (otro, p) => dif.push(format!("{nombre}.retomado: Rust {otro:?} · Python {p:?}")),
            }
        }
        let _ = std::fs::remove_dir_all(&base);
        dif
    }

    #[test]
    fn por_hoja_igual_a_python() {
        let datos = datos();
        let casos = datos["por_hoja"].as_array().unwrap();
        let mut diferencias = Vec::new();
        let mut paquetes = 0usize;
        for caso in casos {
            diferencias.extend(comparar_por_hoja(caso));
            paquetes += caso["paquetes"].as_array().unwrap().len();
        }
        assert!(diferencias.is_empty(), "{}", diferencias.join("\n"));
        assert_eq!((casos.len(), paquetes), (4, 6), "conteos del oráculo por hoja");
        println!("oraculo por hoja: {} casos, {paquetes} paquetes", casos.len());
    }

    #[test]
    fn multiventana_conserva_el_paquete_con_todas_las_fuentes_y_su_rango() {
        use crate::descargador::multiventana;
        use std::sync::Mutex;

        struct Pestaña(Mutex<Doble>);
        impl Conexion for Pestaña {
            fn llamar(&self, comando: &str, carga: Value, plazo: Duration) -> Result<Value, String> {
                self.0.lock().unwrap().llamar(comando, carga, plazo)
            }
        }
        struct Tres {
            principal: Doble,
            listados: [Pestaña; 3],
        }
        impl Conexion for Tres {
            fn llamar(&self, comando: &str, carga: Value, plazo: Duration) -> Result<Value, String> {
                self.principal.llamar(comando, carga, plazo)
            }
            fn ejecutar_distribuido(
                &self, solicitud: &lote::Solicitud<'_>, emitir: &mut dyn FnMut(EventoLote),
            ) -> Option<Result<Vec<Value>, String>> {
                let n = solicitud.plan.consultas.len().min(3);
                let canales: Vec<multiventana::Canal<'_>> = self.listados[..n].iter()
                    .map(|p| (p as &(dyn Conexion + Sync), solicitud.catalogo.clone())).collect();
                Some(multiventana::ejecutar_preparado(&canales, &multiventana::repartir(solicitud.plan, n), solicitud, emitir))
            }
        }
        let fechas = Some(("2026-10-01".parse().unwrap(), "2026-11-27".parse().unwrap()));
        let catalogo: Catalogo = serde_json::from_value(catalogo_json("seguimiento")).unwrap();
        let lote = SeleccionLote {
            tribunales: vec!["901".into()], pestanas: vec!["Cumplimiento".into()], modalidades: vec!["2".into()],
            medidas: vec![TODAS_LAS_MEDIDAS.into(), "4".into(), "5".into()], fechas, ..Default::default()
        };
        let plan = catalogo.planificar(Edicion::Integral, &lote).unwrap();
        let alcance = LoteBitacoras {
            tribunales: lote.tribunales, modalidades: lote.modalidades, pestanas: lote.pestanas, fechas,
        };
        let op = Opciones {
            pausa: Duration::ZERO, pdf_vacias: false, calendarios: true, historia: true, historico: true,
            informes: true, fecha_informes: "2026-11-27".parse().unwrap(),
            rapido: super::super::preferencias::Rapido { activado: true, pausa_ms: 150, concurrencia: 3 },
            ..Default::default()
        };
        let tres = Tres {
            principal: Doble::nuevo(), listados: std::array::from_fn(|_| Pestaña(Mutex::new(Doble::nuevo()))),
        };
        let base = carpeta("multiventana-paquete");
        let ejecutar_en = |conexion: &dyn Conexion, nombre: &str| ejecutar(
            conexion, &catalogo, Edicion::Integral, &plan, &alcance, &base.join(nombre), &op,
            &AtomicBool::new(false), &mut |_| {},
        ).unwrap();
        let uno = ejecutar_en(&Doble::nuevo(), "uno");
        let tres = ejecutar_en(&tres, "tres");
        let listados = paquete::cargar_lote(&tres.consultas).unwrap();
        assert_eq!(listados.resumen["pestanas_conectadas"], 3);
        assert_eq!(listados.consultas.len(), 3);
        assert_eq!(rango_comprobado_lote(&tres.consultas, &listados.resumen).unwrap(), fechas);
        assert_eq!(uno.parcial, tres.parcial);
        let a = zip(uno.paquete.parent().unwrap()).unwrap();
        let b = zip(tres.paquete.parent().unwrap()).unwrap();
        let (a, b) = normalizar_zip(&a, &b);
        assert_eq!(a, b, "el paquete distribuido debe conservar la cobertura y las tablas del habitual");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// 3A en el paquete: un calendario con una fila incoherente y proyecciones válidas queda PARCIAL y sus filas
    /// declaran la misma cobertura que su consulta, de modo que el ZIP pasa el contrato CSMP_CAPTURE.
    #[test]
    fn calendario_con_fila_apartada_y_proyecciones_validas_pasa_el_contrato() {
        let fechas = Some(("2026-10-01".parse().unwrap(), "2026-11-27".parse().unwrap()));
        let catalogo: Catalogo = serde_json::from_value(catalogo_json("seguimiento")).unwrap();
        let lote = SeleccionLote {
            tribunales: vec!["901".into()], pestanas: vec!["Cumplimiento".into()], modalidades: vec!["2".into()],
            medidas: vec![TODAS_LAS_MEDIDAS.into()], fechas, ..Default::default()
        };
        let plan = catalogo.planificar(Edicion::Integral, &lote).unwrap();
        let alcance = LoteBitacoras {
            tribunales: lote.tribunales, modalidades: lote.modalidades, pestanas: lote.pestanas, fechas,
        };
        let op = Opciones { pausa: Duration::ZERO, pdf_vacias: false, calendarios: true, ..Default::default() };
        let mut doble = Doble::nuevo();
        doble.calendario_incoherente = true;
        let base = carpeta("calendario-3a-contrato");
        let r = ejecutar(&doble, &catalogo, Edicion::Integral, &plan, &alcance, &base, &op, &AtomicBool::new(false), &mut |_| {})
            .expect("el paquete con una fila de calendario apartada debe pasar el contrato");
        let captura = crate::captura::leer_captura(&std::fs::read(&r.paquete).unwrap()).unwrap();
        assert_eq!(captura.estado("calendarios"), "PARCIAL");
        let coberturas: Vec<String> = captura.filas("calendarios").map(|f| f.get("coverage").to_string()).collect();
        assert!(!coberturas.is_empty(), "las proyecciones válidas siguen en el paquete");
        assert!(coberturas.iter().all(|c| c == "PARCIAL"), "{coberturas:?}");
        let incidencias: Vec<String> = captura.filas("incidencias").map(|f| f.get("code").to_string()).collect();
        assert!(incidencias.iter().any(|c| c == super::super::lecturas::CAL_FILA_ESTADO_FECHA), "{incidencias:?}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Resumen de Fase 1 sintético: (tribunal, pestaña, filas) de Residencia con `por_pagina` filas por página.
    fn resumen_sintetico(consultas: &[(&str, &str, u64)], por_pagina: u64) -> Value {
        json!({"estado": "VALIDADA", "consultas": consultas.iter().map(|(t, tab, n)| json!({
            "estado": if *n > 0 { "VALIDADA" } else { "SIN_RESULTADOS" }, "registros": n, "paginas": n.div_ceil(por_pagina),
            "seleccion": {"screen": "seguimiento", "tribunal": t, "tab": tab, "modality": "1",
                "report": if *tab == "Informes" { json!("1") } else { Value::Null }},
        })).collect::<Vec<_>>()})
    }

    /// Carga máxima de una pestaña (filas) al repartir `pesos` en orden entre `n` pestañas: cada una toma la siguiente
    /// unidad de la cola al quedar libre (la de menor carga acumulada), como `bitacoras_repartidas`.
    fn carga_maxima_en_cola(pesos: &[u64], n: usize) -> u64 {
        let mut cargas = vec![0u64; n];
        for p in pesos {
            let libre = (0..n).min_by_key(|&i| cargas[i]).unwrap();
            cargas[libre] += p;
        }
        cargas.into_iter().max().unwrap()
    }

    /// C6 · D-01: la corrida real de 17 tribunales (Residencia, Espera + Cumplimiento, 34 consultas, 364 filas, 15
    /// SIN_RESULTADOS, Concepción con 140) se planifica en unidades LPT que mantienen las cuatro pestañas parejas: ninguna
    /// supera el 35 % de las filas, frente al 41,5 % del reparto estático por tribunal.
    #[test]
    fn planificador_lpt_reparte_17_tribunales_sin_que_una_pestana_supere_el_35_por_ciento() {
        // (tribunal, Cumplimiento, Espera): conteos de `resumen.json` de la corrida del 03-dic (anónimos).
        // En el orden del alcance guardado (`seleccion.tribunals`), que fija los bloques del reparto estático.
        let tribunales: [(&str, u64, u64); 17] = [
            ("108", 7, 0), ("109", 12, 0), ("110", 5, 0), ("111", 0, 0), ("112", 5, 0), ("113", 3, 0), ("114", 5, 0),
            ("119", 7, 0), ("120", 9, 0), ("121", 2, 0), ("135", 5, 0), ("45", 133, 7), ("46", 46, 0), ("47", 53, 1),
            ("48", 55, 3), ("49", 4, 0), ("50", 2, 0),
        ];
        let consultas: Vec<(&str, &str, u64)> = tribunales.iter()
            .flat_map(|(t, c, e)| [(*t, "Espera", *e), (*t, "Cumplimiento", *c)]).collect();
        assert_eq!(consultas.len(), 34);
        assert_eq!(consultas.iter().map(|c| c.2).sum::<u64>(), 364);
        assert_eq!(consultas.iter().filter(|c| c.2 == 0).count(), 15);
        let resumen = resumen_sintetico(&consultas, 30);
        let alcance = LoteBitacoras {
            tribunales: tribunales.iter().map(|t| t.0.to_string()).collect(), modalidades: vec!["1".into()],
            pestanas: vec!["Espera".into(), "Cumplimiento".into()], fechas: None,
        };
        let unidades = planificar_unidades(&alcance, &resumen);
        let pesos: Vec<u64> = unidades.iter().map(|u| u.peso).collect();
        assert_eq!(pesos.iter().sum::<u64>(), 364, "cada fila en una sola unidad");
        assert!(pesos.windows(2).all(|w| w[0] >= w[1]), "orden LPT: {pesos:?}");
        // 19 consultas con filas; las 4 de más de 25 filas se dividen en 5 + 2 + 2 + 2 tramos.
        assert_eq!(unidades.len(), 26);
        let consultas_leidas: std::collections::BTreeSet<_> = unidades.iter()
            .map(|u| (u.alcance.tribunales[0].clone(), u.alcance.pestanas[0].clone())).collect();
        assert_eq!(consultas_leidas.len(), 19, "las 15 consultas SIN_RESULTADOS no se vuelven a consultar");
        assert!(unidades.iter().all(|u| u.alcance.tribunales.len() == 1 && u.alcance.modalidades == ["1"]));
        let mut concepcion: Vec<_> = unidades.iter()
            .filter(|u| u.alcance.tribunales == ["45"] && u.alcance.pestanas == ["Cumplimiento"])
            .map(|u| u.tramo.unwrap()).collect();
        concepcion.sort_by_key(|t| t.desde);
        assert_eq!(concepcion.iter().map(|t| (t.desde, t.hasta, t.total)).collect::<Vec<_>>(),
            [(1, 1, 5), (2, 2, 5), (3, 3, 5), (4, 4, 5), (5, 5, 5)], "Concepción: 133 filas en 5 tramos de una página");
        assert!(unidades.iter().all(|u| u.peso <= 30), "ninguna unidad supera una página de 30 filas");
        let maxima = carga_maxima_en_cola(&pesos, 4);
        assert!(maxima * 100 <= 364 * 35, "una pestaña lleva {maxima} de 364 filas");
        // El reparto estático anterior (bloques por tribunal) dejaba 151 filas (41,5 %) en una sola pestaña.
        let filas_de = |t: &str| tribunales.iter().find(|x| x.0 == t).map_or(0, |x| x.1 + x.2);
        let estatico: Vec<u64> = dividir_alcance(&alcance, 4).iter().map(|b| b.tribunales.iter().map(|t| filas_de(t)).sum()).collect();
        assert_eq!(estatico.iter().max(), Some(&151));

        // Lo que el resumen no acredita entra completo con peso desconocido (46). Con otro filtro de medidas (CSMP: «4» y
        // «5») el peso suma sus registros sin subdividir (47: 53 + 7 en una página) y la unidad sin resultados en
        // todos sus filtros se omite (45).
        let mut parcial = resumen_sintetico(&[("45", "Cumplimiento", 0), ("45", "Cumplimiento", 0), ("47", "Cumplimiento", 53), ("47", "Cumplimiento", 7)], 60);
        for (i, filtro) in ["4", "5", "4", "5"].iter().enumerate() {
            parcial["consultas"][i]["seleccion"]["report"] = json!(filtro);
        }
        let una = LoteBitacoras { tribunales: vec!["45".into(), "46".into(), "47".into()], ..alcance.clone() };
        let unidades = planificar_unidades(&LoteBitacoras { pestanas: vec!["Cumplimiento".into()], ..una }, &parcial);
        let resumen_unidades: Vec<_> = unidades.iter().map(|u| (u.alcance.tribunales[0].as_str(), u.peso, u.tramo.is_none())).collect();
        assert_eq!(resumen_unidades, [("47", 60, true), ("46", UMBRAL_SUBDIVISION, true)]);
    }

    /// Con el paginado real de SITFA (100 filas por página) el último tramo pesa solo el resto: 133 filas son 100 + 33.
    #[test]
    fn tramos_pesan_las_filas_reales_de_cada_pagina() {
        let alcance = LoteBitacoras {
            tribunales: vec!["45".into(), "48".into()], modalidades: vec!["1".into()], pestanas: vec!["Cumplimiento".into()], fechas: None,
        };
        let resumen = resumen_sintetico(&[("45", "Cumplimiento", 133), ("48", "Cumplimiento", 255)], 100);
        let mut tramos: Vec<_> = planificar_unidades(&alcance, &resumen).iter()
            .map(|u| (u.alcance.tribunales[0].clone(), u.tramo.unwrap().desde, u.peso)).collect();
        tramos.sort();
        assert_eq!(tramos, [("45".into(), 1, 100), ("45".into(), 2, 33), ("48".into(), 1, 100), ("48".into(), 2, 100), ("48".into(), 3, 55)]);
    }

    /// SITFA paginado de Seguimiento (Cumplimiento, Residencia) para el reparto de la Fase 2: `filas` por tribunal, diez
    /// por página, cada una con su bitácora. Con `caer_tras`, la pestaña deja de responder después de esas lecturas.
    struct Paginado {
        filas: BTreeMap<String, usize>,
        pares: std::sync::Mutex<BTreeMap<String, String>>,
        lecturas: std::sync::atomic::AtomicUsize,
        caer_tras: Option<usize>,
        caida: AtomicBool,
        /// Con `revivir_tras`, la pestaña caída vuelve a responder tras esos sondeos de `capabilities` y ya no cae.
        revivir_tras: Option<usize>,
        sondeos: std::sync::atomic::AtomicUsize,
        revivida: AtomicBool,
        /// Historias servidas por esta pestaña y su demora (la historia es la lectura lenta de SITFA).
        historias: std::sync::atomic::AtomicUsize,
        historia_ms: u64,
        /// La pestaña no puede abrir historias de otra parte (contexto distinto): responde `HISTORY_LINK`.
        historia_ajena_falla: bool,
        /// Devuelve la historia de 901 con otro RIT visible a la pestaña que no leyó sus bitácoras (cotejo fallido).
        historia_ajena_otro_rit: bool,
        /// Compuertas reales: `lock` de la pestaña y lecturas habilitadas en el puente.
        bloqueada: AtomicBool,
        habilitada: AtomicBool,
    }

    impl Paginado {
        const POR_PAGINA: usize = 10;

        fn nuevo(filas: &[(&str, usize)], caer_tras: Option<usize>) -> Self {
            Paginado {
                filas: filas.iter().map(|(t, n)| (t.to_string(), *n)).collect(),
                pares: Default::default(), lecturas: Default::default(), caer_tras, caida: AtomicBool::new(false),
                revivir_tras: None, sondeos: Default::default(), revivida: AtomicBool::new(false),
                historias: Default::default(), historia_ms: 0, historia_ajena_falla: false, historia_ajena_otro_rit: false,
                bloqueada: AtomicBool::new(false), habilitada: AtomicBool::new(false),
            }
        }

        /// `history_open` como la extensión: solo abre la historia de una causa enlazada en el listado cargado en esta
        /// pestaña (mismo tribunal y misma página); si no, `HISTORY_LINK`.
        fn historia(&self, payload: &Value) -> Result<Value, String> {
            if !self.bloqueada.load(Ordering::SeqCst) || !self.habilitada.load(Ordering::SeqCst) {
                return Err("HISTORY_CONTEXT".into());
            }
            let p = &payload["params"];
            let pares = self.pares.lock().unwrap().clone();
            let tribunal = pares.get("COD_Tribunal_sel").cloned().unwrap_or_default();
            let pagina = pares.get("NUM_PaginaCumplimiento").and_then(|v| v.parse().ok()).unwrap_or(1usize);
            let base = tribunal.parse::<usize>().unwrap_or(0) * 1000;
            let n = p["causa"].as_str().and_then(|c| c.parse::<usize>().ok()).unwrap_or(0).wrapping_sub(100_000);
            let enlazada = p["tribunal"] == tribunal.as_str() && n >= base && n < base + self.filas.get(&tribunal).copied().unwrap_or(0)
                && (n - base) / Self::POR_PAGINA + 1 == pagina && p["rit"] == format!("X-{n}-2099").as_str();
            if !enlazada || (self.historia_ajena_falla && n >= 901_000 && n < 902_000 && self.lecturas.load(Ordering::SeqCst) < 10) {
                return Err("HISTORY_LINK".into());
            }
            std::thread::sleep(Duration::from_millis(self.historia_ms));
            self.historias.fetch_add(1, Ordering::SeqCst);
            let ajena = n >= 901_000 && n < 902_000 && self.lecturas.load(Ordering::SeqCst) < 10;
            let visible = if self.historia_ajena_otro_rit && ajena { n + 1 } else { n };
            let cuerpo = format!("<html><body><label>RIT:</label> X-{visible}-2099 <label>Tribunal:</label> Tribunal ficticio {tribunal}\
                <table><tr><th>Folio</th><th>Doc.</th><th>Sel</th><th>Anexo</th><th>Etapa</th><th>Trámite</th><th>Desc. Trámite</th>\
                <th>Referencia</th><th>Fecha Tram</th></tr><tr><td>1</td><td></td><td></td><td></td><td>E</td><td>T</td><td>D</td>\
                <td>R</td><td>01/10/2026</td></tr></table></body></html>").into_bytes();
            Ok(json!({"status": 200, "type": "text/html", "body": base64::engine::general_purpose::STANDARD.encode(&cuerpo),
                "digest": digest(&cuerpo), "params": payload["params"], "startedAt": "2026-10-08T12:00:00Z"}))
        }

        fn listado(&self) -> Vec<u8> {
            let pares = self.pares.lock().unwrap().clone();
            let tribunal = pares.get("COD_Tribunal_sel").cloned().unwrap_or_default();
            let total_filas = self.filas.get(&tribunal).copied().unwrap_or(0);
            let total = total_filas.div_ceil(Self::POR_PAGINA);
            let pagina = pares.get("NUM_PaginaCumplimiento").and_then(|v| v.parse().ok()).unwrap_or(1usize);
            let formulario: String = pares.iter().map(|(k, v)| {
                let valor = match k.as_str() {
                    "NUM_PaginaCumplimiento" => pagina.to_string(),
                    "NUM_TotalCumplimiento" => total.to_string(),
                    _ => v.clone(),
                };
                if ["COD_Tribunal_sel", "TIP_Consulta"].contains(&k.as_str()) {
                    format!("<select name=\"{k}\"><option value=\"{valor}\" selected>{valor}</option></select>")
                } else {
                    format!("<input name=\"{k}\" value=\"{valor}\">")
                }
            }).collect();
            let base: usize = tribunal.parse::<usize>().unwrap_or(0) * 1000;
            let filas: String = ((pagina - 1) * Self::POR_PAGINA..(pagina * Self::POR_PAGINA).min(total_filas)).map(|i| {
                let n = base + i;
                let (rit, nombre, causa, ingreso) = (format!("X-{n}-2099"), format!("Persona Ficticia {n}"), 100_000 + n, 500_000 + n);
                format!("<tr><td>{rit}</td><td>11111111-1</td><td>{nombre}</td><td>PRM Centro Ficticio</td><td>\
                    <a onclick=\"ShowHistoria('{tribunal}','{rit}','{causa}')\">Causa</a>\
                    <a onclick=\"ShowObservaciones('{causa}','{tribunal}','{ingreso}','12','3','0')\">Obs</a></td></tr>")
            }).collect();
            format!("<html><body><form name=\"InformesPpalForm\" method=\"post\" action=\"/SITFAWEB/InformesDAction.do\">{formulario}\
                <table id=\"tablaCumplimiento\"><tr><td>RIT</td><td>RUT</td><td>Nombre</td><td>Derivacion</td><td>Acciones</td></tr>{filas}</table>\
                </form><script>function ShowExcel(){{window.open(\"https://familia.pjud.cl/sitfa/reportes/u1_listdemo.xls\");}}</script></body></html>")
            .into_bytes()
        }
    }

    impl Conexion for Paginado {
        fn llamar(&self, comando: &str, payload: Value, plazo: Duration) -> Result<Value, String> {
            if self.caida.load(Ordering::SeqCst) && comando == "capabilities"
                && self.revivir_tras.is_some_and(|n| self.sondeos.fetch_add(1, Ordering::SeqCst) + 1 >= n) {
                self.revivida.store(true, Ordering::SeqCst);
                self.caida.store(false, Ordering::SeqCst);
            }
            if self.caida.load(Ordering::SeqCst) && comando != "unlock" {
                return Err(super::super::mensaje_codigo("TAB_DISCARDED").unwrap().into());
            }
            match comando {
                "capabilities" => Ok(json!({"tipo": "CSMP_RUS_CAPACIDADES", "version": "2.9.0", "escritura_rus": false,
                    "protocolos": {"bitacoras_lectura": 1, "descarga_conjunta": 1, "pdf_seleccion": 1, "pdf_copia_fija": 1,
                        "calendario_lectura": 1, "historia_lectura": 1, "historico_lectura": 2}})),
                "lock" => {
                    if self.bloqueada.swap(true, Ordering::SeqCst) { return Err("SITFA_BUSY".into()); }
                    Ok(json!({"ok": true}))
                }
                "unlock" => {
                    self.bloqueada.store(false, Ordering::SeqCst);
                    Ok(json!({"ok": true}))
                }
                "prepare" => {
                    let respuesta = SitfaFicticio::nuevo("seguimiento", &[]).llamar("prepare", payload, plazo)?;
                    let mut pares = BTreeMap::new();
                    for par in respuesta["pairs"].as_array().into_iter().flatten() {
                        if let Some([Value::String(k), Value::String(v)]) = par.as_array().map(Vec::as_slice) {
                            pares.insert(k.clone(), v.clone());
                        }
                    }
                    *self.pares.lock().unwrap() = pares;
                    Ok(respuesta)
                }
                "search" => {
                    for par in payload["pairs"].as_array().into_iter().flatten() {
                        if let Some([Value::String(k), Value::String(v)]) = par.as_array().map(Vec::as_slice) {
                            self.pares.lock().unwrap().insert(k.clone(), v.clone());
                        }
                    }
                    let cuerpo = self.listado();
                    Ok(json!({"status": 200, "type": "text/html", "body": base64::engine::general_purpose::STANDARD.encode(&cuerpo)}))
                }
                "diary_open" => {
                    if !self.revivida.load(Ordering::SeqCst) && self.caer_tras.is_some_and(|n| self.lecturas.load(Ordering::SeqCst) >= n) {
                        self.caida.store(true, Ordering::SeqCst);
                        return Err(super::super::mensaje_codigo("TAB_DISCARDED").unwrap().into());
                    }
                    std::thread::sleep(Duration::from_millis(2));
                    self.lecturas.fetch_add(1, Ordering::SeqCst);
                    let params: BTreeMap<String, String> = serde_json::from_value(payload["params"].clone()).map_err(|e| e.to_string())?;
                    let cuerpo = popup(&params);
                    Ok(json!({"status": 200, "type": "text/html", "body": base64::engine::general_purpose::STANDARD.encode(&cuerpo),
                        "digest": digest(&cuerpo), "params": payload["params"], "startedAt": "2026-10-08T12:00:00Z"}))
                }
                "history_open" => self.historia(&payload),
                otro => Err(format!("comando no previsto en el SITFA paginado: {otro}")),
            }
        }

        fn habilitar_lecturas(&self, integral: bool) {
            self.habilitada.store(integral, Ordering::SeqCst);
        }
    }

    /// A (04-dic): una pestaña que deja de responder un momento (historia lenta) vuelve tras su segunda oportunidad y
    /// sigue tomando partes; su parte la terminó otra con lo ya leído, sin repetir filas.
    #[test]
    fn pestana_que_vuelve_en_su_segunda_oportunidad_sigue_en_el_reparto() {
        let filas = [("901", 140usize), ("902", 30), ("903", 12), ("904", 5), ("906", 3)];
        let catalogo: Catalogo = serde_json::from_value(json!({
            "pantalla": "seguimiento", "tribunales": filas.iter().map(|(t, _)| (t.to_string(), json!(format!("Tribunal ficticio {t}")))).collect::<serde_json::Map<_, _>>(),
            "modalidades": {"1": "Residencia"}, "pestanas": ["Espera", "Cumplimiento", "Informes", "Egresados"],
            "informes": {"1": "Por vencer (a 25 días)"}, "medidas": {"4": "Por vencer (a 45 días)"},
        })).unwrap();
        let alcance = LoteBitacoras {
            tribunales: filas.iter().map(|(t, _)| t.to_string()).collect(), modalidades: vec!["1".into()],
            pestanas: vec!["Cumplimiento".into()], fechas: None,
        };
        let consultas: Vec<(&str, &str, u64)> = filas.iter().map(|(t, n)| (*t, "Cumplimiento", *n as u64)).collect();
        let partes = planificar_unidades(&alcance, &resumen_sintetico(&consultas, Paginado::POR_PAGINA as u64));
        let pestanas: Vec<Paginado> = (0..4).map(|i| Paginado {
            revivir_tras: (i == 1).then_some(3), ..Paginado::nuevo(&filas, (i == 1).then_some(15))
        }).collect();
        let canales: Vec<(&(dyn Conexion + Sync), Catalogo)> =
            pestanas.iter().map(|p| (p as &(dyn Conexion + Sync), catalogo.clone())).collect();
        let base = carpeta("cola-pestana-recuperada");
        let respaldo = base.join("respaldo");
        std::fs::create_dir_all(&respaldo).unwrap();
        let op = Opciones { pausa: Duration::ZERO, calendarios: false, historia: false, historico: false, ..Default::default() };
        let mut estado = json!({});
        let mut avisos = Vec::new();
        let (diarios, _) = bitacoras_repartidas(
            &pestanas[0], &catalogo, partes, canales, &op, &respaldo, &base, &mut estado, &respaldo.join(PROCESO),
            &AtomicBool::new(false), &mut |e| if let Evento::Avance(n, v) = e { if n == "warning" { avisos.push(v.to_string()) } },
        ).unwrap();
        assert!(pestanas[1].revivida.load(Ordering::SeqCst), "la pestaña 2 respondió al tercer sondeo");
        assert!(avisos.iter().any(|a| a.contains("Pestaña 2 volvió a responder")), "{avisos:?}");
        assert!(!avisos.iter().any(|a| a.contains("no volvió a responder")), "{avisos:?}");
        assert_eq!(diarios["estado"], "COMPLETA", "{diarios}");
        let lecturas: Vec<usize> = pestanas.iter().map(|p| p.lecturas.load(Ordering::SeqCst)).collect();
        assert_eq!(lecturas.iter().sum::<usize>(), 190, "cada fila se pidió una sola vez: {lecturas:?}");
        let reparto: Value = serde_json::from_slice(&std::fs::read(respaldo.join(super::super::telemetria::REPARTO)).unwrap()).unwrap();
        let trabajo = reparto["trabajo"].as_array().unwrap();
        let recuperada: Vec<_> = trabajo.iter().filter(|f| f["desenlace"] != "TERMINADA").collect();
        assert_eq!(recuperada.len(), 1, "{recuperada:?}");
        assert_eq!((&recuperada[0]["pestana"], &recuperada[0]["desenlace"], &recuperada[0]["codigo"]),
            (&json!(2), &json!("PESTANA_RECUPERADA"), &json!("TAB_DISCARDED")));
    }

    /// C6 · D-01/C2: cuatro pestañas leen una carga asimétrica (un tribunal con 140 filas, otros con 0 a 30) por la cola
    /// LPT; una pestaña cae a mitad de una parte y otra la retoma con lo ya leído: el lote queda COMPLETO, cada fila se
    /// lee una sola vez y las cuatro pestañas trabajaron.
    /// T15 (U10, D13, I06): con 1, 4 y 6 pestañas y el mismo alcance se lee cada fila una sola vez y el lote queda
    /// completo; también si cae la pestaña 5 o la 6. Sin `resumen.json`, 3 tribunales × 2 modalidades dan 6 partes.
    #[test]
    fn t15_seis_pestanas_mismo_resultado_y_caidas() {
        let filas = [("901", 140usize), ("902", 30), ("903", 12), ("904", 5), ("905", 0), ("906", 3)];
        let catalogo: Catalogo = serde_json::from_value(json!({
            "pantalla": "seguimiento", "tribunales": filas.iter().map(|(t, _)| (t.to_string(), json!(format!("Tribunal ficticio {t}")))).collect::<serde_json::Map<_, _>>(),
            "modalidades": {"1": "Residencia"}, "pestanas": ["Espera", "Cumplimiento", "Informes", "Egresados"],
            "informes": {"1": "Por vencer (a 25 días)"}, "medidas": {"4": "Por vencer (a 45 días)"},
        })).unwrap();
        let alcance = LoteBitacoras {
            tribunales: filas.iter().map(|(t, _)| t.to_string()).collect(), modalidades: vec!["1".into()],
            pestanas: vec!["Cumplimiento".into()], fechas: None,
        };
        let consultas: Vec<(&str, &str, u64)> = filas.iter().map(|(t, n)| (*t, "Cumplimiento", *n as u64)).collect();
        let op = Opciones { pausa: Duration::ZERO, calendarios: false, historia: false, historico: false, ..Default::default() };
        for (n, cae) in [(1usize, None), (4, None), (6, None), (6, Some(4usize)), (6, Some(5))] {
            let partes = planificar_unidades(&alcance, &resumen_sintetico(&consultas, Paginado::POR_PAGINA as u64));
            let pestanas: Vec<Paginado> = (0..n).map(|i| Paginado::nuevo(&filas, (Some(i) == cae).then_some(3))).collect();
            let canales: Vec<(&(dyn Conexion + Sync), Catalogo)> =
                pestanas.iter().map(|p| (p as &(dyn Conexion + Sync), catalogo.clone())).collect();
            let base = carpeta(&format!("t15-{n}-{cae:?}"));
            let respaldo = base.join("respaldo");
            std::fs::create_dir_all(&respaldo).unwrap();
            let mut estado = json!({});
            let (diarios, carpetas) = bitacoras_repartidas(
                &pestanas[0], &catalogo, partes, canales, &op, &respaldo, &base, &mut estado, &respaldo.join(PROCESO),
                &AtomicBool::new(false), &mut |_| {},
            ).unwrap();
            assert_eq!(diarios["estado"], "COMPLETA", "{n} pestañas, cae {cae:?}: {diarios}");
            assert_eq!((diarios["leidas"].as_u64(), diarios["fallidas"].as_u64()), (Some(190), Some(0)), "{n} pestañas, cae {cae:?}");
            assert_eq!(carpetas.len(), 12);
            let lecturas: Vec<usize> = pestanas.iter().map(|p| p.lecturas.load(Ordering::SeqCst)).collect();
            assert_eq!(lecturas.iter().sum::<usize>(), 190, "cada fila una sola vez con {n} pestañas, cae {cae:?}: {lecturas:?}");
            if let Some(i) = cae {
                assert!(pestanas[i].caida.load(Ordering::SeqCst), "la pestaña {} cayó", i + 1);
            }
            if n > 1 {
                assert!(lecturas.iter().filter(|l| **l > 0).count() > 1, "el trabajo se reparte: {lecturas:?}");
            }
            let _ = std::fs::remove_dir_all(&base);
        }
        // Respaldo sin resumen: 3 tribunales × 2 modalidades con 6 pestañas ⇒ 6 partes de una combinación cada una.
        let tres_por_dos = LoteBitacoras {
            tribunales: vec!["901".into(), "902".into(), "903".into()], modalidades: vec!["1".into(), "2".into()],
            pestanas: vec!["Cumplimiento".into()], fechas: None,
        };
        let partes = dividir_alcance(&tres_por_dos, 6);
        assert_eq!(partes.len(), 6);
        let mut combinaciones: Vec<(String, String)> = partes
            .iter()
            .flat_map(|p| p.tribunales.iter().flat_map(move |t| p.modalidades.iter().map(move |m| (t.clone(), m.clone()))))
            .collect();
        combinaciones.sort();
        assert_eq!(combinaciones.len(), 6, "cada combinación una sola vez");
        combinaciones.dedup();
        assert_eq!(combinaciones.len(), 6);
        assert_eq!(dividir_alcance(&tres_por_dos, 4).len(), 4, "con 4 pestañas, 4 partes");
        assert_eq!(dividir_alcance(&tres_por_dos, 1).len(), 1);
        // Con resumen.json: el planificador LPT por combinación también da 6 unidades.
        let por_combinacion = planificar_unidades(
            &tres_por_dos,
            &resumen_sintetico(&[("901", "Cumplimiento", 20), ("902", "Cumplimiento", 20), ("903", "Cumplimiento", 20)], Paginado::POR_PAGINA as u64),
        );
        assert!(!por_combinacion.is_empty());
    }

    #[test]
    fn cola_lpt_completa_el_lote_aunque_caiga_una_pestana() {
        let filas = [("901", 140usize), ("902", 30), ("903", 12), ("904", 5), ("905", 0), ("906", 3)];
        let catalogo: Catalogo = serde_json::from_value(json!({
            "pantalla": "seguimiento", "tribunales": filas.iter().map(|(t, _)| (t.to_string(), json!(format!("Tribunal ficticio {t}")))).collect::<serde_json::Map<_, _>>(),
            "modalidades": {"1": "Residencia"}, "pestanas": ["Espera", "Cumplimiento", "Informes", "Egresados"],
            "informes": {"1": "Por vencer (a 25 días)"}, "medidas": {"4": "Por vencer (a 45 días)"},
        })).unwrap();
        let alcance = LoteBitacoras {
            tribunales: filas.iter().map(|(t, _)| t.to_string()).collect(), modalidades: vec!["1".into()],
            pestanas: vec!["Cumplimiento".into()], fechas: None,
        };
        let consultas: Vec<(&str, &str, u64)> = filas.iter().map(|(t, n)| (*t, "Cumplimiento", *n as u64)).collect();
        let partes = planificar_unidades(&alcance, &resumen_sintetico(&consultas, Paginado::POR_PAGINA as u64));
        // 901: 14 páginas en 7 tramos de 20; 902: 3 páginas en tramos de 20 y 10; 903, 904 y 906 completos; 905 se omite.
        assert_eq!(partes.len(), 12);
        let pestanas: Vec<Paginado> = (0..4).map(|i| Paginado::nuevo(&filas, (i == 1).then_some(15))).collect();
        let canales: Vec<(&(dyn Conexion + Sync), Catalogo)> =
            pestanas.iter().map(|p| (p as &(dyn Conexion + Sync), catalogo.clone())).collect();
        let base = carpeta("cola-lpt-pestana-caida");
        let respaldo = base.join("respaldo");
        std::fs::create_dir_all(&respaldo).unwrap();
        let op = Opciones { pausa: Duration::ZERO, calendarios: false, historia: false, historico: false, ..Default::default() };
        let mut estado = json!({});
        let mut avisos = Vec::new();
        let (diarios, carpetas) = bitacoras_repartidas(
            &pestanas[0], &catalogo, partes, canales, &op, &respaldo, &base, &mut estado, &respaldo.join(PROCESO),
            &AtomicBool::new(false), &mut |e| if let Evento::Avance(n, v) = e { if n == "warning" { avisos.push(v.to_string()) } },
        ).unwrap();
        assert!(pestanas[1].caida.load(Ordering::SeqCst), "la pestaña 2 cayó");
        assert!(avisos.iter().any(|a| a.contains("Pestaña 2 detenida")), "{avisos:?}");
        assert!(avisos.iter().any(|a| a.contains("Pestaña 2 no volvió a responder (TAB_DISCARDED)")), "{avisos:?}");
        // La telemetría guarda el código anónimo de la caída; la pestaña no se recuperó en su segunda oportunidad.
        let reparto: Value = serde_json::from_slice(&std::fs::read(respaldo.join(super::super::telemetria::REPARTO)).unwrap()).unwrap();
        let caidas: Vec<_> = reparto["trabajo"].as_array().unwrap().iter().filter(|f| f["desenlace"] != "TERMINADA").collect();
        assert_eq!(caidas.len(), 1, "{caidas:?}");
        assert_eq!((&caidas[0]["pestana"], &caidas[0]["desenlace"], &caidas[0]["codigo"]), (&json!(2), &json!("PESTANA_CAIDA"), &json!("TAB_DISCARDED")));
        assert!(pestanas[1].sondeos.load(Ordering::SeqCst) == 0 && !pestanas[1].revivida.load(Ordering::SeqCst));
        assert_eq!(diarios["estado"], "COMPLETA", "{diarios}");
        assert_eq!((diarios["leidas"].as_u64(), diarios["fallidas"].as_u64()), (Some(190), Some(0)));
        assert_eq!(carpetas.len(), 12);
        let lecturas: Vec<usize> = pestanas.iter().map(|p| p.lecturas.load(Ordering::SeqCst)).collect();
        assert_eq!(lecturas.iter().sum::<usize>(), 190, "cada fila se pidió una sola vez: {lecturas:?}");
        assert_eq!(lecturas[1], 15);
        assert!(lecturas.iter().all(|n| *n > 0), "{lecturas:?}");
        let partes = estado["bitacoras_partes"].as_array().unwrap();
        assert_eq!(partes.iter().filter(|p| p["paginas"].is_object()).count(), 9, "7 tramos de 901 y 2 de 902");
        assert!(partes.iter().all(|p| p["carpeta"].as_str().is_some_and(|c| base.join(relativa(c)).join(MANIFIESTO).is_file())));
        // «Retomar paquete…» relee las partes del control con su tramo y su peso.
        let guardadas = partes_guardadas(&base, &estado, None).unwrap().unwrap();
        assert_eq!(guardadas.iter().filter(|p| p.tramo.is_some()).count(), 9);
        assert_eq!(guardadas.iter().map(|p| p.peso).sum::<u64>(), 190);
        assert!(codigo_caida(&Ok(json!({"estado": "INCOMPLETA",
            "detalle": "5 bitácoras seguidas fallaron (La identidad solicitada no coincide). Se detuvo el lote."}))).is_none(),
            "fallas de datos seguidas no son una pestaña caída");
        // El caso real del 04-dic: el puente da por desconectada una pestaña que no consultó en 20 s.
        assert_eq!(codigo_caida(&Err("Conecta la extensión desde la pestaña SITFA y mantén abierta su ventana de conexión.".into())),
            Some("LOCAL_SIN_CONEXION"));

        // Fase 3: los 12 manifiestos (9 de tramos) forman un paquete con las 190 bitácoras, una por fila.
        let datos: Value = serde_json::from_str(include_str!("../../tests/datos/bitacoras.json")).unwrap();
        let escenario = datos["escenarios"].as_array().unwrap().iter().find(|e| e["escenario"] == "historico_no_verificado").unwrap();
        let listados = base.join("listados");
        std::fs::create_dir(&listados).unwrap();
        for (nombre, d) in escenario["paquete"]["archivos"].as_object().unwrap() {
            std::fs::write(listados.join(nombre), serde_json::to_vec(d).unwrap()).unwrap();
        }
        let op = paquete::Opciones { bitacoras: carpetas.iter().map(|c| c.join(MANIFIESTO)).collect(), ..Default::default() };
        let ruta = base.join("paquete.zip");
        paquete::exportar_con(std::slice::from_ref(&listados), &ruta, &op).unwrap();
        let captura = crate::captura::leer_captura(&std::fs::read(&ruta).unwrap()).unwrap();
        assert_eq!(captura.filas("bitacoras").count(), 190);
        let ingresos: std::collections::BTreeSet<String> = captura.filas("bitacoras").map(|f| f.get("ingreso_id").to_string()).collect();
        assert_eq!(ingresos.len(), 190, "ningún ingreso repetido ni perdido entre tramos");
        let diagnostico = paquete::leer_json(&ruta.with_extension("diagnostico_cobertura.json")).unwrap();
        // Solo las advertencias de lectura del popup ficticio (su RIT y nombre visibles no son los del listado): dos por
        // bitácora. Ningún motivo de consulta, cobertura o repetición por venir de tramos.
        assert_eq!(diagnostico["motivos"], json!({"BITACORA_ADVERTENCIA": 380}));
        let _ = std::fs::remove_dir_all(&base);
    }

    /// 3-dic · Historia compartida: la parte grande (10 historias lentas en una página) no queda sola en su pestaña;
    /// las pestañas que terminan sus partes repiten la búsqueda de esa página y piden historias enteras desde el final.
    /// Cada historia se pide una sola vez, ninguna falla y la parte dueña las coteja y guarda todas.
    #[test]
    fn pestanas_libres_leen_historias_enteras_de_la_parte_lenta() {
        let filas = [("901", 10usize), ("902", 1), ("903", 1)];
        let catalogo: Catalogo = serde_json::from_value(json!({
            "pantalla": "seguimiento", "tribunales": filas.iter().map(|(t, _)| (t.to_string(), json!(format!("Tribunal ficticio {t}")))).collect::<serde_json::Map<_, _>>(),
            "modalidades": {"1": "Residencia"}, "pestanas": ["Espera", "Cumplimiento", "Informes", "Egresados"],
            "informes": {"1": "Por vencer (a 25 días)"}, "medidas": {"4": "Por vencer (a 45 días)"},
        })).unwrap();
        let alcance = LoteBitacoras {
            tribunales: filas.iter().map(|(t, _)| t.to_string()).collect(), modalidades: vec!["1".into()],
            pestanas: vec!["Cumplimiento".into()], fechas: None,
        };
        let consultas: Vec<(&str, &str, u64)> = filas.iter().map(|(t, n)| (*t, "Cumplimiento", *n as u64)).collect();
        let partes = planificar_unidades(&alcance, &resumen_sintetico(&consultas, Paginado::POR_PAGINA as u64));
        assert_eq!(partes.len(), 3);
        let pestanas: Vec<Paginado> = (0..3).map(|_| Paginado { historia_ms: 60, ..Paginado::nuevo(&filas, None) }).collect();
        let canales: Vec<(&(dyn Conexion + Sync), Catalogo)> =
            pestanas.iter().map(|p| (p as &(dyn Conexion + Sync), catalogo.clone())).collect();
        let base = carpeta("historia-compartida");
        let respaldo = base.join("respaldo");
        std::fs::create_dir_all(&respaldo).unwrap();
        let op = Opciones { pausa: Duration::ZERO, calendarios: false, historia: true, meses: 4, historico: false, ..Default::default() };
        let mut estado = json!({});
        let (diarios, carpetas) = bitacoras_repartidas(
            &pestanas[0], &catalogo, partes, canales, &op, &respaldo, &base, &mut estado, &respaldo.join(PROCESO),
            &AtomicBool::new(false), &mut |_| {},
        ).unwrap();
        assert_eq!(diarios["estado"], "COMPLETA", "{diarios}");
        assert_eq!(diarios["leidas"].as_u64(), Some(12));
        let servidas: Vec<usize> = pestanas.iter().map(|p| p.historias.load(Ordering::SeqCst)).collect();
        assert_eq!(servidas.iter().sum::<usize>(), 12, "cada historia se pidió una sola vez: {servidas:?}");
        assert!(servidas.iter().all(|n| *n < 10), "la parte grande no quedó sola en su pestaña: {servidas:?}");
        let mut leidas = 0;
        let mut ajenas = 0;
        for c in &carpetas {
            let h: Value = serde_json::from_slice(&std::fs::read(c.join("historia").join("historias.json")).unwrap()).unwrap();
            assert_eq!(h["estado"], "COMPLETA", "{h}");
            leidas += h["causas"].as_object().unwrap().values().filter(|c| c["estado"] == "LEIDA").count();
            let t: Value = serde_json::from_slice(&std::fs::read(c.join(bitacoras::TELEMETRIA_LECTURAS)).unwrap()).unwrap();
            ajenas += t["lecturas_historia"]["leidas_por_otra_pestana"].as_u64().unwrap();
        }
        assert_eq!(leidas, 12);
        assert!(ajenas >= 1, "otra pestaña leyó historias de la parte grande");
        let reparto: Value = serde_json::from_slice(&std::fs::read(respaldo.join(super::super::telemetria::REPARTO)).unwrap()).unwrap();
        let ayuda = reparto["historia_ayuda"].as_array().unwrap();
        assert_eq!(ayuda.iter().filter_map(|a| a["historias_pedidas"].as_u64()).sum::<u64>(), ajenas);
        assert_eq!(ayuda.iter().filter_map(|a| a["fallidas"].as_u64()).sum::<u64>(), 0, "{reparto}");
        assert!(ayuda.iter().all(|a| a["busquedas"].as_u64() >= Some(1)), "repitió la búsqueda de la página: {reparto}");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// 4-dic · Arreglo 1: el listado de bitácoras (todas las medidas) trae más filas que la consulta inicial (CSMP:
    /// por vencer y vencidas). Solo se abren la bitácora y la historia de los ingresos de esa consulta; las demás filas
    /// quedan contadas como fuera de selección y la lectura sigue COMPLETA.
    #[test]
    fn solo_se_leen_los_ingresos_de_la_consulta_inicial() {
        let filas = [("901", 30usize), ("902", 12)];
        let catalogo: Catalogo = serde_json::from_value(json!({
            "pantalla": "seguimiento", "tribunales": filas.iter().map(|(t, _)| (t.to_string(), json!(format!("Tribunal ficticio {t}")))).collect::<serde_json::Map<_, _>>(),
            "modalidades": {"1": "Residencia"}, "pestanas": ["Espera", "Cumplimiento", "Informes", "Egresados"],
            "informes": {"1": "Por vencer (a 25 días)"}, "medidas": {"4": "Por vencer (a 45 días)"},
        })).unwrap();
        let alcance = LoteBitacoras {
            tribunales: filas.iter().map(|(t, _)| t.to_string()).collect(), modalidades: vec!["1".into()],
            pestanas: vec!["Cumplimiento".into()], fechas: None,
        };
        // Ingresos de la consulta inicial: una de cada tres filas de 901 (10) y las 4 primeras de 902.
        let ingreso = |t: &str, i: usize| {
            let n = t.parse::<usize>().unwrap() * 1000 + i;
            (t.to_string(), (100_000 + n).to_string(), (500_000 + n).to_string())
        };
        let solo: std::collections::BTreeSet<_> = (0..30).step_by(3).map(|i| ingreso("901", i)).chain((0..4).map(|i| ingreso("902", i))).collect();
        assert_eq!(solo.len(), 14);
        let consultas: Vec<(&str, &str, u64)> = filas.iter().map(|(t, n)| (*t, "Cumplimiento", *n as u64)).collect();
        let partes = planificar_unidades(&alcance, &resumen_sintetico(&consultas, Paginado::POR_PAGINA as u64));
        let pestanas: Vec<Paginado> = (0..2).map(|_| Paginado::nuevo(&filas, None)).collect();
        let canales: Vec<(&(dyn Conexion + Sync), Catalogo)> =
            pestanas.iter().map(|p| (p as &(dyn Conexion + Sync), catalogo.clone())).collect();
        let base = carpeta("solo-ingresos-iniciales");
        let respaldo = base.join("respaldo");
        std::fs::create_dir_all(&respaldo).unwrap();
        let op = Opciones {
            pausa: Duration::ZERO, calendarios: false, historia: true, meses: 4, historico: false,
            solo_ingresos: Some(std::sync::Arc::new(solo.clone())), ..Default::default()
        };
        let mut estado = json!({});
        let (diarios, carpetas) = bitacoras_repartidas(
            &pestanas[0], &catalogo, partes, canales, &op, &respaldo, &base, &mut estado, &respaldo.join(PROCESO),
            &AtomicBool::new(false), &mut |_| {},
        ).unwrap();
        assert_eq!(diarios["estado"], "COMPLETA", "{diarios}");
        assert_eq!((diarios["leidas"].as_u64(), diarios["fallidas"].as_u64()), (Some(14), Some(0)));
        let abiertas: usize = pestanas.iter().map(|p| p.lecturas.load(Ordering::SeqCst)).sum();
        assert_eq!(abiertas, 14, "solo se abren las bitácoras de los 14 ingresos de la consulta inicial");
        let historias: usize = pestanas.iter().map(|p| p.historias.load(Ordering::SeqCst)).sum();
        assert_eq!(historias, 14, "ni la historia de las causas ajenas");
        let (mut leidos, mut fuera) = (std::collections::BTreeSet::new(), 0);
        for c in &carpetas {
            let m: Value = serde_json::from_slice(&std::fs::read(c.join(MANIFIESTO)).unwrap()).unwrap();
            for r in m["registros"].as_array().unwrap() {
                assert_eq!(r["estado"], "LEIDA", "{r}");
                let campo = |k: &str| r[k].as_str().unwrap().to_string();
                leidos.insert((campo("tribunal_codigo"), campo("causa_id"), campo("ingreso_id")));
            }
            let t: Value = serde_json::from_slice(&std::fs::read(c.join(bitacoras::TELEMETRIA_LECTURAS)).unwrap()).unwrap();
            fuera += t["filas_fuera_de_seleccion"].as_u64().unwrap();
        }
        assert_eq!(leidos, solo);
        assert_eq!(fuera, 42 - 14, "las filas ajenas quedan contadas, no leídas");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Si la pestaña libre no logra abrir la historia tomada, la dueña la vuelve a pedir: nada queda sin leer, y la
    /// pestaña deja de ayudar tras dos fallas seguidas.
    #[test]
    fn historia_que_otra_pestana_no_abre_la_lee_su_duena() {
        let filas = [("901", 10usize), ("902", 1)];
        let catalogo: Catalogo = serde_json::from_value(json!({
            "pantalla": "seguimiento", "tribunales": filas.iter().map(|(t, _)| (t.to_string(), json!(format!("Tribunal ficticio {t}")))).collect::<serde_json::Map<_, _>>(),
            "modalidades": {"1": "Residencia"}, "pestanas": ["Espera", "Cumplimiento", "Informes", "Egresados"],
            "informes": {"1": "Por vencer (a 25 días)"}, "medidas": {"4": "Por vencer (a 45 días)"},
        })).unwrap();
        let alcance = LoteBitacoras {
            tribunales: filas.iter().map(|(t, _)| t.to_string()).collect(), modalidades: vec!["1".into()],
            pestanas: vec!["Cumplimiento".into()], fechas: None,
        };
        let consultas: Vec<(&str, &str, u64)> = filas.iter().map(|(t, n)| (*t, "Cumplimiento", *n as u64)).collect();
        let partes = planificar_unidades(&alcance, &resumen_sintetico(&consultas, Paginado::POR_PAGINA as u64));
        // Ninguna pestaña abre historias de 901 si no leyó bitácoras de 901: solo la dueña puede.
        let pestanas: Vec<Paginado> = (0..2).map(|_| Paginado { historia_ms: 60, historia_ajena_falla: true, ..Paginado::nuevo(&filas, None) }).collect();
        let canales: Vec<(&(dyn Conexion + Sync), Catalogo)> =
            pestanas.iter().map(|p| (p as &(dyn Conexion + Sync), catalogo.clone())).collect();
        let base = carpeta("historia-compartida-falla");
        let respaldo = base.join("respaldo");
        std::fs::create_dir_all(&respaldo).unwrap();
        let op = Opciones { pausa: Duration::ZERO, calendarios: false, historia: true, meses: 4, historico: false, ..Default::default() };
        let mut estado = json!({});
        let (diarios, carpetas) = bitacoras_repartidas(
            &pestanas[0], &catalogo, partes, canales, &op, &respaldo, &base, &mut estado, &respaldo.join(PROCESO),
            &AtomicBool::new(false), &mut |_| {},
        ).unwrap();
        assert_eq!(diarios["estado"], "COMPLETA", "{diarios}");
        let mut leidas = 0;
        for c in &carpetas {
            let h: Value = serde_json::from_slice(&std::fs::read(c.join("historia").join("historias.json")).unwrap()).unwrap();
            assert_eq!(h["estado"], "COMPLETA", "{h}");
            leidas += h["causas"].as_object().unwrap().values().filter(|c| c["estado"] == "LEIDA").count();
        }
        assert_eq!(leidas, 11);
        assert_eq!(pestanas.iter().map(|p| p.historias.load(Ordering::SeqCst)).sum::<usize>(), 11);
        let reparto: Value = serde_json::from_slice(&std::fs::read(respaldo.join(super::super::telemetria::REPARTO)).unwrap()).unwrap();
        let fallidas: u64 = reparto["historia_ayuda"].as_array().unwrap().iter().filter_map(|a| a["fallidas"].as_u64()).sum();
        assert!((1..=2).contains(&fallidas), "dejó de ayudar tras dos fallas: {reparto}");
        let _ = std::fs::remove_dir_all(&base);

        // La otra pestaña trae una historia que no pasa el cotejo (RIT visible distinto): la dueña la vuelve a pedir.
        let partes = planificar_unidades(&alcance, &resumen_sintetico(&consultas, Paginado::POR_PAGINA as u64));
        let pestanas: Vec<Paginado> = (0..2).map(|_| Paginado { historia_ms: 60, historia_ajena_otro_rit: true, ..Paginado::nuevo(&filas, None) }).collect();
        let canales: Vec<(&(dyn Conexion + Sync), Catalogo)> =
            pestanas.iter().map(|p| (p as &(dyn Conexion + Sync), catalogo.clone())).collect();
        let base = carpeta("historia-compartida-otro-rit");
        let respaldo = base.join("respaldo");
        std::fs::create_dir_all(&respaldo).unwrap();
        let mut estado = json!({});
        let (_, carpetas) = bitacoras_repartidas(
            &pestanas[0], &catalogo, partes, canales, &op, &respaldo, &base, &mut estado, &respaldo.join(PROCESO),
            &AtomicBool::new(false), &mut |_| {},
        ).unwrap();
        let mut leidas = 0;
        for c in &carpetas {
            let h: Value = serde_json::from_slice(&std::fs::read(c.join("historia").join("historias.json")).unwrap()).unwrap();
            assert_eq!(h["estado"], "COMPLETA", "{h}");
            leidas += h["causas"].as_object().unwrap().values().filter(|c| c["estado"] == "LEIDA").count();
        }
        assert_eq!(leidas, 11);
        let ajenas: u64 = pestanas.iter().map(|p| p.historias.load(Ordering::SeqCst) as u64).sum::<u64>() - 11;
        assert!(ajenas >= 1, "la otra pestaña trajo al menos una historia que no pasó el cotejo");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn bitacoras_repartidas_entre_pestanas_dan_el_mismo_paquete_y_se_pueden_retomar() {
        use std::sync::Mutex;
        struct Pestaña(Mutex<Doble>, std::sync::atomic::AtomicUsize, std::sync::atomic::AtomicUsize);
        impl Conexion for Pestaña {
            fn llamar(&self, comando: &str, carga: Value, plazo: Duration) -> Result<Value, String> {
                if comando == "diary_open" || carga["command"] == "diary_open" {
                    self.1.fetch_add(1, Ordering::SeqCst);
                }
                if comando == "search" {
                    self.2.fetch_add(1, Ordering::SeqCst);
                }
                self.0.lock().unwrap().llamar(comando, carga, plazo)
            }
        }
        let nueva = || Pestaña(Mutex::new(Doble::nuevo()), Default::default(), Default::default());
        struct Varias {
            principal: Doble,
            pestanas: [Pestaña; 3],
        }
        impl Conexion for Varias {
            fn llamar(&self, comando: &str, carga: Value, plazo: Duration) -> Result<Value, String> {
                self.principal.llamar(comando, carga, plazo)
            }
            fn pestanas_bitacoras(
                &self, solicitud: &lote::Solicitud<'_>, _emitir: &mut dyn FnMut(EventoLote),
            ) -> Vec<(&(dyn Conexion + Sync), Catalogo)> {
                self.pestanas.iter().map(|p| (p as &(dyn Conexion + Sync), solicitud.catalogo.clone())).collect()
            }
        }
        let fechas = Some(("2026-10-01".parse().unwrap(), "2026-11-27".parse().unwrap()));
        let catalogo: Catalogo = serde_json::from_value(catalogo_json("seguimiento")).unwrap();
        let lote = SeleccionLote {
            tribunales: vec!["901".into(), "902".into()], pestanas: vec!["Cumplimiento".into()],
            modalidades: vec!["2".into()], medidas: vec![TODAS_LAS_MEDIDAS.into()], fechas, ..Default::default()
        };
        let plan = catalogo.planificar(Edicion::Integral, &lote).unwrap();
        let alcance = LoteBitacoras {
            tribunales: lote.tribunales, modalidades: lote.modalidades, pestanas: lote.pestanas, fechas,
        };
        assert_eq!(dividir_alcance(&alcance, 4).len(), 2, "dos tribunales: dos partes aunque haya cuatro pestañas");
        let op = Opciones {
            pausa: Duration::ZERO, pdf_vacias: false, calendarios: true, historia: true, historico: true,
            informes: true, fecha_informes: "2026-11-27".parse().unwrap(), ..Default::default()
        };
        let varias = Varias {
            principal: Doble::nuevo(), pestanas: std::array::from_fn(|_| nueva()),
        };
        let base = carpeta("bitacoras-repartidas");
        let ejecutar_en = |conexion: &dyn Conexion, nombre: &str| ejecutar(
            conexion, &catalogo, Edicion::Integral, &plan, &alcance, &base.join(nombre), &op,
            &AtomicBool::new(false), &mut |_| {},
        ).unwrap();
        let uno = ejecutar_en(&Doble::nuevo(), "uno");
        let repartido = ejecutar_en(&varias, "repartido");
        let raiz = repartido.paquete.parent().unwrap().to_path_buf();
        let control = paquete::leer_json(&raiz.join("respaldo").join(PROCESO)).unwrap();
        let partes = control["bitacoras_partes"].as_array().unwrap();
        assert_eq!(partes.len(), 2);
        assert!(partes.iter().all(|p| p["carpeta"].as_str().is_some_and(|c| raiz.join(relativa(c)).join(MANIFIESTO).is_file())));
        assert_eq!(partes[0]["alcance"]["tribunals"], json!(["901"]));
        assert_eq!(partes[1]["alcance"]["tribunals"], json!(["902"]));
        // La Fase 2 lee solo los ingresos con vínculo verificado de la consulta inicial: los tres de 901.
        let consultas = raiz.join(relativa(control["carpetas"]["consultas"].as_str().unwrap()));
        let ingresos = ingresos_consulta_inicial(&consultas).expect("ingresos de la consulta inicial");
        assert_eq!(ingresos.len(), 3);
        assert!(ingresos.iter().all(|(t, c, i)| t == "901" && !c.is_empty() && !i.is_empty()), "{ingresos:?}");
        // Telemetría anónima junto al ZIP: dos partes, cada una con su pestaña y su sesión, y el paquete válido.
        let t = paquete::leer_json(&raiz.join(super::super::telemetria::ARCHIVO)).unwrap();
        assert_eq!(t["resultado"]["ok"], true);
        assert_eq!(t["fase_bitacoras"]["partes"], 2);
        // Seis filas enumeradas; las tres de 902 no tienen vínculo de bitácora en el doble, así que se leen tres.
        assert_eq!(t["fase_bitacoras"]["registros"], 6);
        assert_eq!(t["fase_bitacoras"]["trabajo"].as_array().map(Vec::len), Some(2));
        let por_pestana = t["fase_bitacoras"]["por_pestana_chrome"].as_array().unwrap();
        assert_eq!(por_pestana.iter().filter_map(|p| p["registros_leidos"].as_u64()).sum::<u64>(), 3);
        let sesion = &t["fase_bitacoras"]["detalle_partes"][0]["sesion"];
        assert_eq!(sesion["version"], 1, "cada parte deja su telemetría de lecturas");
        assert!(sesion["lecturas_bitacoras_calendario_historico"]["lecturas"].as_u64().is_some());
        assert_eq!(t["paquete"]["zip"], true);
        assert_eq!(t["paquete"]["tablas"]["registros"]["filas"], 18, "filas de registros del paquete del doble");
        assert!(t["paquete"]["tablas"].get("informes").is_none(), "«informes» no es tabla del paquete");
        let por_codigo = t["paquete"]["incidencias_por_codigo"].as_object().unwrap();
        let por_consulta = t["paquete"]["consultas_por_codigo"].as_object().unwrap();
        assert_eq!(por_codigo.keys().collect::<Vec<_>>(), por_consulta.keys().collect::<Vec<_>>());
        assert!(por_codigo.iter().all(|(k, n)| por_consulta[k].as_u64().is_some_and(|q| q >= 1 && q <= n.as_u64().unwrap())));
        assert!(t["linea_de_tiempo"]["fases"].as_array().is_some_and(|f| f.iter().any(|f| f["fase"] == "bitacoras")));
        assert!(t["fase_consultas"]["consultas"].as_u64().is_some_and(|n| n >= 2));
        // Cada parte consultó su listado en su propia pestaña y leyó ahí sus bitácoras.
        let consultaron = varias.pestanas.iter().filter(|p| p.2.load(Ordering::SeqCst) > 0).count();
        assert!((1..=2).contains(&consultaron), "{consultaron}");
        assert_eq!(varias.pestanas.iter().map(|p| p.2.load(Ordering::SeqCst)).sum::<usize>(), 2, "una búsqueda por parte");
        assert_eq!(varias.pestanas.iter().map(|p| p.1.load(Ordering::SeqCst)).sum::<usize>(), 3, "las tres bitácoras sintéticas");
        assert_eq!(uno.parcial, repartido.parcial);
        let a = zip(uno.paquete.parent().unwrap()).unwrap();
        let b = zip(&raiz).unwrap();
        let (a, b) = normalizar_zip(&a, &b);
        assert_eq!(a, b, "repartir las bitácoras debe dar las mismas tablas que leerlas en una pestaña");
        assert!(b["tablas"]["bitacoras"].as_u64().is_some_and(|n| n > 0), "{b}");

        // Retomar sin pestañas adicionales: las partes guardadas se leen una tras otra en la principal y
        // reutilizan lo ya leído por cada parte.
        let guardadas = partes_guardadas(&raiz, &control, fechas).unwrap().unwrap();
        assert_eq!(guardadas.len(), 2);
        assert!(guardadas.iter().all(|p| p.carpeta.is_some()));
        let mut estado = control.clone();
        let principal = nueva();
        let (diarios, carpetas) = bitacoras_repartidas(
            &principal, &catalogo, guardadas, Vec::new(), &op, &raiz.join("respaldo"), &raiz, &mut estado,
            &raiz.join("respaldo").join(PROCESO), &AtomicBool::new(false), &mut |_| {},
        ).unwrap();
        assert_eq!(carpetas.len(), 2);
        assert_eq!(diarios["partes"], 2);
        // El doble no sirve historia ni histórico: las partes quedan INCOMPLETA igual que en una pestaña.
        assert_eq!(diarios["estado"], "INCOMPLETA");
        assert_eq!(diarios["leidas"], 3);
        assert_eq!(principal.1.load(Ordering::SeqCst), 0, "lo leído no se vuelve a pedir");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Una sola hoja en el flujo por hoja debe dar lo mismo que `run`: mismas fases, proceso y ZIP.
    #[test]
    fn por_hoja_de_una_hoja_igual_a_run() {
        let catalogo: Catalogo = serde_json::from_value(catalogo_json("seguimiento")).unwrap();
        let lote = SeleccionLote {
            tribunales: vec!["901".into()], pestanas: vec!["Cumplimiento".into()], modalidades: vec!["2".into()],
            informes: vec!["1".into()], medidas: vec![TODAS_LAS_MEDIDAS.into()], ..Default::default()
        };
        let plan = catalogo.planificar(Edicion::Integral, &lote).unwrap();
        let alcance = LoteBitacoras {
            tribunales: vec!["901".into()], modalidades: vec!["2".into()], pestanas: vec!["Cumplimiento".into()], fechas: None,
        };
        let base = carpeta("una-hoja-igual-a-run");
        let opciones = Opciones { pausa: Duration::ZERO, ..Default::default() };
        let (mut eventos, cancelar) = (Vec::new(), AtomicBool::new(false));
        let simple = ejecutar(&Doble::nuevo(), &catalogo, Edicion::Integral, &plan, &alcance, &base.join("a"), &opciones, &cancelar, &mut |e| eventos.push(e)).unwrap();
        let (mut eventos, cancelar) = (Vec::new(), AtomicBool::new(false));
        let hojas = ejecutar_por_hoja(&Doble::nuevo(), &catalogo, Edicion::Integral, &plan, &alcance, &base.join("b"), &opciones, &cancelar, &mut |e| eventos.push(e)).unwrap();
        assert_eq!(hojas.len(), 1);
        let a = volcado_proceso(simple.paquete.parent().unwrap());
        let b = volcado_proceso(hojas[0].paquete.parent().unwrap());
        assert_eq!(a, b, "el proceso por hoja difiere de run");
        let (za, zb) = (zip(simple.paquete.parent().unwrap()).unwrap(), zip(hojas[0].paquete.parent().unwrap()).unwrap());
        let (a, b) = normalizar_zip(&za, &zb);
        assert_eq!(a, b, "el ZIP por hoja difiere de run");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Retomar un paquete cuyo `proceso.json` trae `respaldo/<fecha>` o `respaldo\\<fecha>` debe resolver la carpeta y
    /// reutilizar las consultas validadas en cualquier sistema (Linux incluido), como `_consultas_validadas` de Python.
    /// Doble que anota cada orden y fecha las lecturas hace una hora, para que otro paquete pueda reutilizarlas.
    struct Anotador(Doble, RefCell<Vec<String>>);

    impl Anotador {
        fn nuevo() -> Self {
            Anotador(Doble::nuevo(), RefCell::default())
        }
        fn veces(&self, comando: &str) -> usize {
            self.1.borrow().iter().filter(|c| *c == comando).count()
        }
    }

    impl Conexion for Anotador {
        fn llamar(&self, comando: &str, payload: Value, plazo: Duration) -> Result<Value, String> {
            self.1.borrow_mut().push(comando.into());
            let mut r = self.0.llamar(comando, payload, plazo)?;
            if r.get("startedAt").is_some() {
                let hace = chrono::Utc::now() - chrono::Duration::hours(1);
                r["startedAt"] = json!(hace.format("%Y-%m-%dT%H:%M:%SZ").to_string());
            }
            Ok(r)
        }
    }

    fn paquete_de_prueba(destino: &Path, conexion: &dyn Conexion, op: &Opciones) -> (Resultado, Vec<Evento>) {
        let catalogo: Catalogo = serde_json::from_value(catalogo_json("seguimiento")).unwrap();
        let lote = SeleccionLote {
            tribunales: vec!["901".into()], pestanas: vec!["Cumplimiento".into()], modalidades: vec!["2".into()],
            informes: vec!["1".into()], medidas: vec![TODAS_LAS_MEDIDAS.into()], ..Default::default()
        };
        let plan = catalogo.planificar(Edicion::Integral, &lote).unwrap();
        let alcance = LoteBitacoras {
            tribunales: vec!["901".into()], modalidades: vec!["2".into()], pestanas: vec!["Cumplimiento".into()], fechas: None,
        };
        let mut eventos = Vec::new();
        let r = ejecutar(conexion, &catalogo, Edicion::Integral, &plan, &alcance, destino, op, &AtomicBool::new(false),
            &mut |e| eventos.push(e))
        .unwrap();
        (r, eventos)
    }

    fn valor_paquete(eventos: &[Evento]) -> &Value {
        eventos.iter().find_map(|e| match e { Evento::Paquete(v) => Some(v), _ => None }).unwrap()
    }

    /// C2: sin «Leer bitácoras» no se abre ninguna lectura y el control, el manifiesto y el Asistente lo dicen.
    #[test]
    fn paquete_sin_bitacoras_no_las_lee_y_queda_marcado() {
        let destino = carpeta("sin-bitacoras");
        std::fs::create_dir_all(&destino).unwrap();
        let sitfa = Anotador::nuevo();
        let op = Opciones {
            bitacoras: false, calendarios: true, historia: true, historico: true, reutilizar: true,
            pausa: Duration::from_millis(1), ..Default::default()
        };
        let (r, eventos) = paquete_de_prueba(&destino, &sitfa, &op);
        for comando in ["diary_open", "calendar_open", "history_open", "historico_open"] {
            assert_eq!(sitfa.veces(comando), 0, "{comando}");
        }
        assert!(!r.parcial);
        assert!(r.manifiesto.as_os_str().is_empty());
        let raiz = r.paquete.parent().unwrap();
        let control = paquete::leer_json(&raiz.join("respaldo").join(PROCESO)).unwrap();
        assert_eq!(control["estado"], "COMPLETO");
        assert_eq!(control["fases"]["bitacoras"]["estado"], "OMITIDA_POR_USUARIO");
        assert_eq!(control["opciones"]["bitacoras"], false);
        assert!(control["alcance_ingresos"]["bitacoras_aplicado"].is_null());
        assert!(control["historial"].as_array().unwrap().iter().any(|h| h.as_str().unwrap().contains("bitácoras omitidas por el usuario")));
        assert!(!std::fs::read_dir(raiz.join("respaldo")).unwrap().flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with("Bitacoras ")));
        let valor = valor_paquete(&eventos);
        assert!(valor["reuse"].as_str().unwrap().starts_with(SIN_BITACORAS), "{valor}");
        let bytes = std::fs::read(&r.paquete).unwrap();
        let mut zip = zip::ZipArchive::new(std::io::Cursor::new(&bytes)).unwrap();
        for tabla in ["bitacoras", "calendarios", "historia_tramites"] {
            assert!(zip.by_name(&format!("data/{tabla}.csv")).is_err(), "{tabla}");
        }
        let manifiesto: Value = serde_json::from_reader(zip.by_name("manifest.json").unwrap()).unwrap();
        assert_eq!(manifiesto["bitacoras"], json!({"estado": "OMITIDA_POR_USUARIO"}));
        assert_eq!(manifiesto["table_states"]["bitacoras"], "NO_SOLICITADA");
        // El Asistente: la revisión de bitácoras informa «sin dato» en vez de su conclusión habitual.
        let captura = crate::captura::leer_captura(&bytes).unwrap();
        assert!(captura.bitacoras_omitidas());
        let revision = crate::captura::revision::Revision::nueva(&captura);
        let dia = chrono::NaiveDate::from_ymd_opt(2026, 10, 1).unwrap();
        let registro = captura.filas("registros").next().unwrap();
        let clasificado = revision.clasificar(registro, dia, dia).unwrap();
        assert_eq!(clasificado.motivo, crate::captura::revision::MOTIVO_BITACORAS_OMITIDAS);
        assert_eq!(clasificado.clase, crate::captura::revision::Clase::NoVerificable);
        let _ = std::fs::remove_dir_all(destino);
    }

    #[test]
    fn controles_antiguos_leen_bitacoras_y_no_reutilizan() {
        let base = Opciones::default().a_json();
        for clave in ["bitacoras", "reutilizar", "reutilizar_horas"] {
            assert!(base.get(clave).is_none(), "{clave}");
        }
        let leidas = Opciones::desde_json(&base).unwrap();
        assert_eq!((leidas.bitacoras, leidas.reutilizar, leidas.reutilizar_horas), (true, false, 12));
        for horas in [6, 12, 24, 48] {
            let op = Opciones { reutilizar: true, reutilizar_horas: horas, bitacoras: false, ..Default::default() };
            let vuelta = Opciones::desde_json(&op.a_json()).unwrap();
            assert_eq!((vuelta.bitacoras, vuelta.reutilizar, vuelta.reutilizar_horas), (false, true, horas));
        }
        let mut mala = base.clone();
        mala["reutilizar_horas"] = json!(7);
        assert!(Opciones::desde_json(&mala).is_err());
        mala = base;
        mala["bitacoras"] = json!("no");
        assert!(Opciones::desde_json(&mala).is_err());
    }

    /// C3: el segundo paquete del mismo destino reutiliza las lecturas del primero y no las pide a SITFA.
    #[test]
    fn paquete_con_reutilizacion_informa_conteos_y_no_relee() {
        let destino = carpeta("con-reuso");
        std::fs::create_dir_all(&destino).unwrap();
        let op = Opciones { pausa: Duration::from_millis(1), ..Default::default() };
        let primero = Anotador::nuevo();
        let (a, _) = paquete_de_prueba(&destino, &primero, &op);
        let leidas = primero.veces("diary_open");
        assert!(leidas > 0);
        std::thread::sleep(Duration::from_millis(1100));
        let segundo = Anotador::nuevo();
        let con_reuso = Opciones { reutilizar: true, reutilizar_horas: 6, ..op.clone() };
        let (b, eventos) = paquete_de_prueba(&destino, &segundo, &con_reuso);
        assert_ne!(a.paquete, b.paquete);
        assert_eq!(segundo.veces("diary_open"), 0);
        let esperado = json!({"activada": true, "ventana_horas": 6, "reutilizadas": leidas, "leidas_ahora": 0});
        let valor = valor_paquete(&eventos);
        assert_eq!(valor["reutilizacion"], esperado);
        let texto = format!("{leidas} reutilizadas, 0 leídas ahora (ventana 6 h)");
        assert!(valor["resumen_reutilizacion"].as_str().unwrap().contains(&texto), "{valor}");
        let control = paquete::leer_json(&b.paquete.parent().unwrap().join("respaldo").join(PROCESO)).unwrap();
        assert_eq!(control["reutilizacion"], esperado);
        assert!(control["historial"].as_array().unwrap().iter().any(|h| h.as_str().unwrap().ends_with(&texto)));
        let diario = paquete::leer_json(&b.manifiesto).unwrap();
        assert_eq!(diario["reutilizacion"], esperado);
        let origen = a.paquete.parent().unwrap().file_name().unwrap().to_string_lossy().into_owned();
        assert!(diario["registros"].as_array().unwrap().iter().all(|r| r["reutilizada"] == true
            && r["reutilizada_de"]["carpeta"].as_str().unwrap().starts_with(&format!("{origen}/respaldo/Bitacoras "))));
        // Sin la casilla, un tercer paquete vuelve a leer todo.
        std::thread::sleep(Duration::from_millis(1100));
        let tercero = Anotador::nuevo();
        let (_, eventos) = paquete_de_prueba(&destino, &tercero, &op);
        assert_eq!(tercero.veces("diary_open"), leidas);
        assert!(valor_paquete(&eventos).get("reutilizacion").is_none());
        let _ = std::fs::remove_dir_all(destino);
    }

    #[test]
    fn retomar_resuelve_separadores_y_reutiliza_consultas() {
        let datos = datos();
        let caso = datos["casos"].as_array().unwrap().iter().find(|c| c["caso"] == "retomado").unwrap().clone();
        for (nombre, separador) in [("barra", "/"), ("inversa", "\\")] {
            let base = carpeta(&format!("retomar-{nombre}"));
            let entrada = base.join("entrada");
            reconstruir(&entrada, &caso["entrada"]);
            let paquete = std::fs::read_dir(&entrada).unwrap().flatten().map(|e| e.path())
                .find(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with(PREFIJO)))
                .unwrap();
            acreditar_fixture(&paquete);
            let control = paquete.join("respaldo").join(PROCESO);
            let mut proceso: Value = serde_json::from_slice(&std::fs::read(&control).unwrap()).unwrap();
            for (_, valor) in proceso["carpetas"].as_object_mut().unwrap().iter_mut() {
                *valor = json!(valor.as_str().unwrap_or("").replace('/', separador));
            }
            std::fs::write(&control, serde_json::to_vec_pretty(&proceso).unwrap()).unwrap();
            let doble = Doble::nuevo();
            let catalogo: Catalogo = serde_json::from_value(catalogo_json("seguimiento")).unwrap();
            let (mut eventos, cancelar) = (Vec::new(), AtomicBool::new(false));
            let resultado = retomar(
                &doble, &catalogo, Edicion::Integral, &paquete, &Opciones { pausa: Duration::ZERO, ..Default::default() },
                &cancelar, &mut |e| eventos.push(e),
            );
            assert!(resultado.is_ok(), "{separador}: {:?}", resultado.err());
            let volcado = volcado_proceso(&paquete);
            let historial = volcado["historial"].as_array().cloned().unwrap_or_default();
            assert!(
                historial.iter().any(|h| h.as_str().unwrap_or("").contains("consultas reutilizadas del intento anterior")),
                "{separador}: {historial:?}"
            );
            let _ = std::fs::remove_dir_all(&base);
        }
    }
}

#[cfg(test)]
mod pruebas_flujo {
    use super::*;
    use crate::descargador::SeleccionLote;

    /// E-Q9 · El flujo deja una sola carpeta «Paquete CSMP …» con `respaldo/` (las fuentes) y el ZIP, y nada suelto
    /// en el destino; el proceso queda COMPLETO y el resultado informa la ruta.
    #[test]
    fn deja_una_sola_carpeta_con_las_fuentes_y_el_zip() {
        let datos: Value = serde_json::from_str(include_str!("../../tests/datos/flujo_paquete.json")).unwrap();
        let caso = &datos["casos"][0];
        let base = std::env::temp_dir().join(format!("flow-flujo-vista-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let catalogo: Catalogo = serde_json::from_value(super::pruebas::catalogo_json_publico("seguimiento")).unwrap();
        let lote = SeleccionLote {
            tribunales: vec!["901".into()], pestanas: vec!["Cumplimiento".into()], modalidades: vec!["2".into()],
            informes: vec!["1".into()], medidas: vec![TODAS_LAS_MEDIDAS.into()], ..Default::default()
        };
        let plan = catalogo.planificar(Edicion::Integral, &lote).unwrap();
        let alcance = LoteBitacoras {
            tribunales: vec!["901".into()], modalidades: vec!["2".into()], pestanas: vec!["Cumplimiento".into()], fechas: None,
        };
        let doble = super::pruebas::Doble::nuevo();
        let mut eventos = Vec::new();
        let cancelar = AtomicBool::new(false);
        let resultado = ejecutar(
            &doble, &catalogo, Edicion::Integral, &plan, &alcance, &base, &Opciones { pausa: Duration::ZERO, ..Default::default() },
            &cancelar, &mut |e| eventos.push(e),
        )
        .unwrap();
        let mut entradas: Vec<PathBuf> = std::fs::read_dir(&base).unwrap().flatten().map(|e| e.path()).collect();
        entradas.retain(|p| p.is_dir());
        assert_eq!(entradas.len(), 1, "una sola carpeta en el destino: {entradas:?}");
        let paquete = &entradas[0];
        assert!(paquete.file_name().unwrap().to_string_lossy().starts_with(PREFIJO));
        assert!(paquete.join("respaldo").is_dir());
        assert!(paquete.join(ZIP).is_file());
        assert!(paquete.join(ZIP).with_extension("diagnostico_cobertura.json").is_file());
        assert_eq!(paquete.join(ZIP), resultado.paquete);
        assert!(!resultado.parcial);
        let proceso: Value = serde_json::from_slice(&std::fs::read(paquete.join("respaldo").join(PROCESO)).unwrap()).unwrap();
        assert_eq!(proceso["estado"], "COMPLETO");
        assert!(eventos.iter().any(|e| matches!(e, Evento::Paquete(_))));
        let _ = caso;
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn retomar_reutiliza_consultas_parciales_de_fase_1_sin_repetirlas() {
        struct FallaEnSegundaConsulta {
            base: super::pruebas::Doble,
            busquedas: std::cell::Cell<usize>,
            fallar_en: usize,
        }
        impl Conexion for FallaEnSegundaConsulta {
            fn llamar(&self, comando: &str, payload: Value, plazo: Duration) -> Result<Value, String> {
                if comando == "search" {
                    let n = self.busquedas.get() + 1;
                    self.busquedas.set(n);
                    if self.fallar_en > 0 && n == self.fallar_en {
                        return Err("Corte simulado en segunda consulta".into());
                    }
                }
                self.base.llamar(comando, payload, plazo)
            }
        }
        let base = std::env::temp_dir().join(format!("flow-flujo-retomar-f1-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let catalogo: Catalogo = serde_json::from_value(super::pruebas::catalogo_json_publico("seguimiento")).unwrap();
        let lote = SeleccionLote {
            tribunales: vec!["901".into()],
            pestanas: vec!["Cumplimiento".into(), "Espera".into()],
            modalidades: vec!["2".into()],
            informes: vec!["1".into()],
            medidas: vec![TODAS_LAS_MEDIDAS.into()],
            ..Default::default()
        };
        let plan = catalogo.planificar(Edicion::Integral, &lote).unwrap();
        assert_eq!(plan.consultas.len(), 2);
        let alcance = LoteBitacoras {
            tribunales: vec!["901".into()],
            modalidades: vec!["2".into()],
            pestanas: vec!["Cumplimiento".into(), "Espera".into()],
            fechas: None,
        };
        let cancelar = AtomicBool::new(false);
        let opciones = Opciones { pausa: Duration::from_millis(1), bitacoras: false, ..Default::default() };
        let primer_intento = FallaEnSegundaConsulta {
            base: super::pruebas::Doble::nuevo(),
            busquedas: std::cell::Cell::new(0),
            fallar_en: 2,
        };
        let mut carpeta_paquete = None;
        let err = ejecutar(
            &primer_intento,
            &catalogo,
            Edicion::Integral,
            &plan,
            &alcance,
            &base,
            &opciones,
            &cancelar,
            &mut |e| {
                if let Evento::Carpeta(c) = e {
                    carpeta_paquete = Some(c);
                }
            },
        )
        .unwrap_err();
        assert!(err.contains("Corte simulado"), "{err}");
        let carpeta = carpeta_paquete.expect("carpeta del paquete");
        let proceso_parcial: Value =
            serde_json::from_slice(&std::fs::read(carpeta.join("respaldo").join(PROCESO)).unwrap()).unwrap();
        assert!(
            proceso_parcial["carpetas_parciales_consultas"].as_array().is_some_and(|a| !a.is_empty()),
            "debe guardar la carpeta parcial de consultas para retomar Fase 1: {proceso_parcial}"
        );

        let segundo_intento = FallaEnSegundaConsulta {
            base: super::pruebas::Doble::nuevo(),
            busquedas: std::cell::Cell::new(0),
            fallar_en: 0,
        };
        let res = retomar(
            &segundo_intento,
            &catalogo,
            Edicion::Integral,
            &carpeta,
            &opciones,
            &cancelar,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(
            segundo_intento.busquedas.get(),
            1,
            "al retomar solo debe descargar la 1 consulta faltante, sin repetir la ya verificada"
        );
        assert!(res.paquete.is_file());
        let proceso_final: Value =
            serde_json::from_slice(&std::fs::read(carpeta.join("respaldo").join(PROCESO)).unwrap()).unwrap();
        assert_eq!(proceso_final["estado"], "COMPLETO");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// D-04: re-empaquetar desde `respaldo/` incorpora la historia descargada sin reconsultar SITFA.
    #[test]
    fn reempaquetar_desde_respaldo_incluye_historia_sin_reconsultar() {
        let base = std::env::temp_dir().join(format!("flow-c5-reempaq-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap();
        let catalogo: Catalogo = serde_json::from_value(super::pruebas::catalogo_json_publico("seguimiento")).unwrap();
        let lote = crate::descargador::SeleccionLote {
            tribunales: vec!["901".into()],
            pestanas: vec!["Cumplimiento".into()],
            modalidades: vec!["2".into()],
            medidas: vec![TODAS_LAS_MEDIDAS.into()],
            ..Default::default()
        };
        let plan = catalogo.planificar(Edicion::Integral, &lote).unwrap();
        let alcance = LoteBitacoras {
            tribunales: lote.tribunales,
            modalidades: lote.modalidades,
            pestanas: lote.pestanas,
            fechas: None,
        };
        let op = Opciones {
            pausa: Duration::from_millis(1),
            historia: true,
            historia_en_paquete: false,
            ..Default::default()
        };
        let cancelar = AtomicBool::new(false);
        let res = ejecutar(&super::pruebas::Doble::nuevo(), &catalogo, Edicion::Integral, &plan, &alcance, &base, &op, &cancelar, &mut |_| {}).unwrap();
        let raiz = res.paquete.parent().unwrap().to_path_buf();
        let cap_sin = crate::captura::leer_captura(&std::fs::read(&res.paquete).unwrap()).unwrap();
        assert_eq!(cap_sin.estado("historia_tramites"), "NO_SOLICITADA");

        let ruta_control = raiz.join("respaldo").join(PROCESO);
        let mut control = leer_control(&raiz).unwrap().datos;
        control["estado"] = json!("COMPLETO");
        escribir_control(&ruta_control, &control).unwrap();

        let res_con = reempaquetar_desde_respaldo(&raiz, true, false, &cancelar, &mut |_| {}).unwrap();
        let cap_con = crate::captura::leer_captura(&std::fs::read(&res_con.paquete).unwrap()).unwrap();
        assert_ne!(cap_con.estado("historia_tramites"), "NO_SOLICITADA");
        let respaldo_prev = std::fs::read_dir(raiz.join("respaldo"))
            .unwrap()
            .flatten()
            .any(|e| e.file_name().to_string_lossy().starts_with("Captura_CSMP anterior "));
        assert!(respaldo_prev, "debe conservar el ZIP anterior al re-empaquetar");
        let _ = std::fs::remove_dir_all(&base);
    }
}

