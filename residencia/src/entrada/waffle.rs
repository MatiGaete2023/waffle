//! T03 · Importador de paquetes Waffle (`CSMP_CAPTURE`).
//!
//! La integridad y el contrato los valida `flow_rust::captura::leer_captura`. Aquí se clasifica cada archivo,
//! se descartan repeticiones, se indexan ingresos y eventos con su procedencia y se explica la cobertura por
//! pregunta. No decide valores de columnas (eso es T05 a T07).

use chrono::NaiveDate;
use flow_csmp::{leer_captura, persona_por_rut, rut_canonico, Captura, Fila};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Cursor, Read};

/// Código de la modalidad Residencia en Seguimiento (Meta 4: Residencia `1`, FAE `3`).
const RESIDENCIA: &str = "1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Producto {
    CapturaCsmp,
    /// ZIP de respaldo de un lote (`MANIFIESTO.json`): otro contrato.
    EntregaDeLote,
    Desconocido,
}

pub struct Fuente {
    pub nombre: String,
    pub huella: String,
    /// `captured_at` del manifiesto (el lector de Waffle no lo expone).
    pub capturada: String,
    pub captura: Captura,
}

#[derive(Debug)]
pub struct Rechazo {
    pub nombre: String,
    pub producto: Producto,
    pub motivo: String,
}

#[derive(Default)]
pub struct Importacion {
    /// Ordenadas por identidad de captura: el resultado no depende del orden de selección.
    pub fuentes: Vec<Fuente>,
    /// (archivo repetido, archivo conservado).
    pub repetidas: Vec<(String, String)>,
    pub rechazadas: Vec<Rechazo>,
}

/// Referencia de una fila en su fuente (plan §4.2, «Fila fuente»).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Procedencia {
    pub archivo: String,
    pub captura: String,
    pub consulta: String,
    pub tabla: &'static str,
    pub fila: String,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct ClaveIngreso {
    pub sistema: String,
    pub tribunal: String,
    pub causa: String,
    pub ingreso: String,
}

/// Una fila residencial de Espera o Cumplimiento. Dos filas con distinto contenido no se funden.
#[derive(Clone, Debug, PartialEq)]
pub struct Ingreso {
    pub clave: ClaveIngreso,
    pub estado: String,
    pub persona: String,
    pub identidad_verificada: bool,
    pub rit: String,
    /// Nombre del tribunal según la fila fuente.
    pub tribunal: String,
    pub datos: Value,
    pub procedencias: Vec<Procedencia>,
}

/// Trámite de historia o entrada de bitácora.
#[derive(Clone, Debug, PartialEq)]
pub struct Evento {
    /// Sistema, tribunal, causa e ingreso (vacío en los trámites de causa).
    pub objeto: [String; 4],
    pub id: String,
    pub fecha: String,
    /// `event_type`, `folio`, `reference`, texto y origen: lo que debe coincidir para considerarlo el mismo hecho.
    pub contenido: [String; 5],
    pub procedencias: Vec<Procedencia>,
    /// El mismo identificador llegó con contenido distinto: queda para revisión.
    pub discordante: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Corte {
    /// Fin de período común declarado por las consultas.
    Periodo(NaiveDate),
    /// Sin período: fecha de captura común, identificada como tal.
    Captura(NaiveDate),
    /// Fechas distintas con las consultas que las declaran: el usuario debe elegir.
    Divergente(BTreeMap<NaiveDate, Vec<String>>),
    SinDatos,
}

/// Fecha de corte tomada de los paquetes (decisión del usuario del 01-dic-2026).
#[derive(Debug, PartialEq, Eq)]
pub struct FechaPaquete {
    /// La fecha de captura más reciente.
    pub corte: NaiveDate,
    /// Hay capturas de más de un día.
    pub distintas: bool,
    /// «archivo: fecha», en el orden de los nombres.
    pub detalle: Vec<String>,
}

/// De menor a mayor: la agregación se queda con la mejor consulta.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Cobertura {
    NoConsultada,
    Fallida,
    Parcial,
    VaciaComprobada,
    Completa,
}

pub enum Pregunta {
    Listado { sistema: String, tribunal: String, pestana: String },
    Historia { sistema: String, tribunal: String, causa: String },
    Bitacora(ClaveIngreso),
    Historico { sistema: String, tribunal: String, persona: String },
}

#[derive(Debug)]
pub struct Respuesta {
    pub estado: Cobertura,
    pub motivos: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Campo {
    Q,
    V,
    W,
    H,
}

#[derive(Debug)]
pub struct Faltante {
    pub ingreso: ClaveIngreso,
    pub campo: Campo,
    pub cobertura: Cobertura,
    pub motivo: String,
}

fn nombres_zip(datos: &[u8]) -> Option<zip::ZipArchive<Cursor<&[u8]>>> {
    zip::ZipArchive::new(Cursor::new(datos)).ok()
}

fn entrada(zip: &mut zip::ZipArchive<Cursor<&[u8]>>, ruta: &str) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    // Solo para diagnosticar un rechazo: se acota igual que el lector (80 MiB).
    zip.by_name(ruta).ok()?.take(80 * 1024 * 1024).read_to_end(&mut bytes).ok()?;
    Some(bytes)
}

fn manifiesto(datos: &[u8]) -> Option<Value> {
    let bytes = entrada(&mut nombres_zip(datos)?, "manifest.json")?;
    serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes)).ok()
}

pub fn clasificar(datos: &[u8]) -> Producto {
    if manifiesto(datos).is_some_and(|m| m["schema_id"] == "CSMP_CAPTURE") {
        Producto::CapturaCsmp
    } else if nombres_zip(datos).is_some_and(|z| z.index_for_name("MANIFIESTO.json").is_some()) {
        Producto::EntregaDeLote
    } else {
        Producto::Desconocido
    }
}

/// Entradas del paquete cuya huella difiere de la declarada.
fn alteradas(datos: &[u8]) -> Vec<String> {
    let (Some(m), Some(mut zip)) = (manifiesto(datos), nombres_zip(datos)) else {
        return Vec::new();
    };
    m["files"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|f| {
            let ruta = f["path"].as_str()?;
            let real = entrada(&mut zip, ruta).map(|b| format!("{:x}", Sha256::digest(b)));
            (real.as_deref() != f["sha256"].as_str()).then(|| ruta.to_owned())
        })
        .collect()
}

pub fn importar(entradas: &[(String, Vec<u8>)]) -> Importacion {
    let mut salida = Importacion::default();
    let mut ordenadas: Vec<_> = entradas.iter().collect();
    ordenadas.sort_by(|a, b| a.0.cmp(&b.0));
    let mut vistas: BTreeMap<String, String> = BTreeMap::new();
    for (nombre, datos) in ordenadas {
        let huella = format!("{:x}", Sha256::digest(datos));
        if let Some(conservada) = vistas.get(&huella) {
            salida.repetidas.push((nombre.clone(), conservada.clone()));
            continue;
        }
        vistas.insert(huella.clone(), nombre.clone());
        let producto = clasificar(datos);
        let leida = match producto {
            Producto::CapturaCsmp => leer_captura(datos).map_err(|e| match alteradas(datos).as_slice() {
                [] => e,
                rutas => format!("{e} Entradas alteradas: {}.", rutas.join(", ")),
            }),
            Producto::EntregaDeLote => Err("Es el ZIP de entrega de un lote, no una captura CSMP_CAPTURE.".into()),
            Producto::Desconocido => Err("No es un paquete CSMP_CAPTURE legible.".into()),
        };
        match leida {
            Ok(captura) => {
                let capturada = manifiesto(datos).and_then(|m| m["captured_at"].as_str().map(str::to_owned)).unwrap_or_default();
                salida.fuentes.push(Fuente { nombre: nombre.clone(), huella, capturada, captura });
            }
            Err(motivo) => salida.rechazadas.push(Rechazo { nombre: nombre.clone(), producto, motivo }),
        }
    }
    // Dos contenidos con la misma identidad son incompatibles: ninguno aporta hasta que el usuario retire uno.
    let mut por_id: BTreeMap<String, usize> = BTreeMap::new();
    for f in &salida.fuentes {
        *por_id.entry(f.captura.manifiesto.capture_id.clone()).or_default() += 1;
    }
    let (conflicto, mut limpias): (Vec<_>, Vec<_>) = std::mem::take(&mut salida.fuentes)
        .into_iter()
        .partition(|f| por_id[&f.captura.manifiesto.capture_id] > 1);
    salida.rechazadas.extend(conflicto.into_iter().map(|f| Rechazo {
        motivo: format!(
            "Hay archivos distintos con la misma identidad de captura ({}). Retira uno.",
            f.captura.manifiesto.capture_id
        ),
        nombre: f.nombre,
        producto: Producto::CapturaCsmp,
    }));
    limpias.sort_by(|a, b| a.captura.manifiesto.capture_id.cmp(&b.captura.manifiesto.capture_id));
    salida.fuentes = limpias;
    salida.rechazadas.sort_by(|a, b| a.nombre.cmp(&b.nombre));
    salida
}

fn procedencia(f: &Fuente, tabla: &'static str, fila: Fila<'_>, id: &str) -> Procedencia {
    Procedencia {
        archivo: f.nombre.clone(),
        captura: f.captura.manifiesto.capture_id.clone(),
        consulta: fila.get("query_id").into(),
        tabla,
        fila: fila.get(id).into(),
    }
}

fn clave(fila: Fila<'_>) -> ClaveIngreso {
    let [sistema, tribunal, causa, ingreso] =
        ["source_system", "court_code", "cause_id", "ingreso_id"].map(|k| fila.get(k).to_owned());
    ClaveIngreso { sistema, tribunal, causa, ingreso }
}

fn residencial(fila: Fila<'_>) -> bool {
    matches!(fila.get("record_type"), "ESPERA" | "CUMPLIMIENTO") && fila.get("modality_code") == RESIDENCIA
}

struct Consulta<'a> {
    fuente: &'a Fuente,
    fila: Fila<'a>,
    filtros: Value,
}

impl Consulta<'_> {
    fn capturada(&self) -> Option<NaiveDate> {
        self.fila.get("captured_at").get(..10)?.parse().ok()
    }

    fn ventana(&self, extremo: &str) -> Option<NaiveDate> {
        let columna = if extremo == "desde" { "period_from" } else { "period_to" };
        let declarada = self.filtros["ventana"][extremo]
            .as_str()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| self.fila.get(columna));
        declarada.get(..10)?.parse().ok()
    }

    fn nombre(&self) -> String {
        format!("{} · {}", self.fuente.nombre, self.fila.get("query_id"))
    }

    fn responde(&self, pregunta: &Pregunta) -> bool {
        let q = self.fila;
        let es = |pantalla: &str, sistema: &str, tribunal: &str| {
            q.get("screen") == pantalla && q.get("source_system") == sistema && q.get("court_code") == tribunal
        };
        match pregunta {
            Pregunta::Listado { sistema, tribunal, pestana } => {
                es("seguimiento", sistema, tribunal) && q.get("tab") == pestana && q.get("modality_code") == RESIDENCIA
            }
            Pregunta::Historia { sistema, tribunal, causa } => {
                es("historia_tramites", sistema, tribunal) && self.filtros["historia_causa"]["cause_id"] == causa.as_str()
            }
            Pregunta::Bitacora(c) => {
                let id = &self.filtros["remote_identity"];
                es("bitacoras", &c.sistema, &c.tribunal)
                    && id["cause_id"] == c.causa.as_str()
                    && id["ingreso_id"] == c.ingreso.as_str()
            }
            Pregunta::Historico { sistema, tribunal, persona } => {
                es("historico_proteccion", sistema, tribunal) && self.filtros["historico_persona"]["person_id"] == persona.as_str()
            }
        }
    }

    /// Cobertura de esta consulta para afirmar algo al corte.
    fn al_corte(&self, pregunta: &Pregunta, corte: NaiveDate, motivos: &mut Vec<String>) -> Cobertura {
        let mut estado = match self.fila.get("coverage") {
            "COMPLETA" => Cobertura::Completa,
            "VACIA_COMPROBADA" => Cobertura::VaciaComprobada,
            "PARCIAL" | "IDENTIDAD_INCIERTA" => Cobertura::Parcial,
            "FALLIDA" | "CANCELADA" => Cobertura::Fallida,
            _ => Cobertura::NoConsultada,
        };
        let nombre = self.nombre();
        let mut limitar = |motivo: String| {
            estado = estado.min(Cobertura::Parcial);
            motivos.push(format!("{nombre}: {motivo}"));
        };
        let dmy = |d: NaiveDate| d.format("%d-%m-%Y").to_string();
        let hasta = self.ventana("hasta");
        match self.capturada() {
            Some(c) if c > corte => limitar(format!("captura posterior al corte ({}).", dmy(c))),
            // Sin ventana declarada, lo observado llega hasta el día de la captura.
            Some(c) if c < corte && hasta.is_none() => limitar(format!("capturada el {}, antes del corte.", dmy(c))),
            Some(_) => {}
            None => limitar("sin fecha de captura legible.".into()),
        }
        if let Some(h) = hasta.filter(|h| *h < corte) {
            limitar(format!("su período termina el {}, antes del corte.", dmy(h)));
        }
        if matches!(pregunta, Pregunta::Listado { .. }) && self.tiene_filtro_restrictivo() {
            limitar(format!("el listado se pidió con filtros: {}.", self.filtros));
        }
        if matches!(pregunta, Pregunta::Historia { .. }) && self.fila.get("history_complete") != "true" {
            let texto = |d: Option<NaiveDate>| d.map_or("sin dato".into(), dmy);
            motivos.push(format!(
                "{nombre}: ventana acotada (desde {} hasta {}), no es una historia integral.",
                texto(self.ventana("desde")),
                texto(hasta)
            ));
        }
        estado
    }

    fn tiene_filtro_restrictivo(&self) -> bool {
        const CLAVES_AMBITO: [&str; 15] = [
            "screen",
            "tab",
            "tribunal",
            "tribunal_nombre",
            "modality",
            "modality_code",
            "modalidad",
            "modalidad_nombre",
            "state",
            "fecha_descarga",
            "capture_tables",
            "meses",
            "source_system",
            "court_code",
            "court_name",
        ];
        let Some(obj) = self.filtros.as_object() else {
            return false;
        };
        obj.iter().any(|(k, v)| {
            !CLAVES_AMBITO.contains(&k.as_str())
                && match v {
                    Value::Null => false,
                    Value::String(s) => !s.trim().is_empty(),
                    Value::Array(a) => !a.is_empty(),
                    Value::Object(o) => !o.is_empty(),
                    _ => true,
                }
        })
    }
}

/// Identificador de persona para una fila verificada: `person_id` si viene, o huella por RUT/ingreso si falta.
pub fn id_persona_verificada(r: Fila<'_>) -> String {
    let pid = r.get("person_id").trim();
    if !pid.is_empty() {
        return pid.to_owned();
    }
    let rut = [r.get("normalized_json"), r.get("raw_json")].into_iter().find_map(|raw| {
        let Value::Object(obj) = serde_json::from_str::<Value>(raw).ok()? else {
            return None;
        };
        obj.iter()
            .find(|(k, _)| matches!(crate::texto::normalizar(k).as_str(), "RUT" | "RUT NNA" | "RUT DEL NNA" | "RUT RCEI" | "RUT (->RCEI)"))
            .and_then(|(_, v)| v.as_str())
            .map(|v| {
                let c = rut_canonico(v);
                if c.is_empty() { crate::texto::rut_utilizable(v) } else { c }
            })
            .filter(|s| !s.is_empty())
    });
    if let Some(rut) = rut {
        return persona_por_rut(&rut);
    }
    let ing = r.get("ingreso_id").trim();
    if !ing.is_empty() {
        format!("ing-{ing}")
    } else {
        String::new()
    }
}

impl Importacion {
    fn consultas(&self) -> impl Iterator<Item = Consulta<'_>> {
        self.fuentes.iter().flat_map(|fuente| {
            fuente.captura.filas("consultas").map(move |fila| Consulta {
                fuente,
                fila,
                filtros: serde_json::from_str(fila.get("filters_json")).unwrap_or(Value::Null),
            })
        })
    }

    /// Filas residenciales de Seguimiento (Espera y Cumplimiento).
    pub fn ingresos(&self) -> Vec<Ingreso> {
        let mut salida: Vec<Ingreso> = Vec::new();
        for f in &self.fuentes {
            let seguimiento: BTreeSet<&str> = f
                .captura
                .filas("consultas")
                .filter(|q| q.get("screen") == "seguimiento")
                .map(|q| q.get("query_id"))
                .collect();
            for r in f.captura.filas("registros") {
                if !residencial(r) || !seguimiento.contains(r.get("query_id")) {
                    continue;
                }
                let verificada = r.get("identity_status") == "VERIFICADA";
                let nuevo = Ingreso {
                    clave: clave(r),
                    estado: r.get("record_type").into(),
                    persona: if verificada { id_persona_verificada(r) } else { r.get("person_id").into() },
                    identidad_verificada: verificada,
                    rit: r.get("rit_original").into(),
                    tribunal: r.get("court_name").into(),
                    datos: serde_json::from_str(r.get("raw_json")).unwrap_or(Value::Null),
                    procedencias: vec![procedencia(f, "registros", r, "record_id")],
                };
                // Solo se funden copias de una identidad verificada presentes en capturas distintas.
                let copia = salida.iter_mut().find(|i| {
                    nuevo.identidad_verificada
                        && i.identidad_verificada
                        && (&i.clave, &i.estado, &i.persona, &i.datos) == (&nuevo.clave, &nuevo.estado, &nuevo.persona, &nuevo.datos)
                        && i.procedencias.iter().all(|p| p.captura != nuevo.procedencias[0].captura)
                });
                match copia {
                    Some(i) => i.procedencias.extend(nuevo.procedencias),
                    None => salida.push(nuevo),
                }
            }
        }
        salida.sort_by(|a, b| (&a.clave, &a.estado).cmp(&(&b.clave, &b.estado)));
        salida
    }

    fn eventos(&self, tabla: &'static str, texto: &str, por_hecho: bool) -> Vec<Evento> {
        let mut por_id: BTreeMap<([String; 4], String), Vec<Evento>> = BTreeMap::new();
        for f in &self.fuentes {
            for e in f.captura.filas(tabla) {
                let c = clave(e);
                let objeto = [c.sistema, c.tribunal, c.causa, c.ingreso];
                let fecha = e.get("event_at").to_owned();
                let contenido = ["event_type", "folio", "reference", texto, "origin"].map(|k| e.get(k).to_owned());
                let clave_evento = if por_hecho {
                    // `event_id` en historia es posicional (`hist-N-fila`); comparar por fecha/folio evita falsos
                    // positivos al cambiar el orden de filas cuando entra un trámite nuevo.
                    let folio = e.get("folio").trim();
                    let tipo = e.get("event_type").trim();
                    let desc = e.get(texto).trim();
                    if !folio.is_empty() {
                        format!("f|{fecha}|{folio}|{tipo}")
                    } else if !fecha.is_empty() || !desc.is_empty() {
                        format!("s|{fecha}|{tipo}|{desc}")
                    } else {
                        format!("id|{}|{}", f.captura.manifiesto.capture_id, e.get("event_id"))
                    }
                } else {
                    e.get("event_id").into()
                };
                let p = procedencia(f, tabla, e, "event_id");
                let versiones = por_id.entry((objeto.clone(), clave_evento)).or_default();
                match versiones.iter_mut().find(|v| v.fecha == fecha && v.contenido == contenido) {
                    Some(v) => v.procedencias.push(p),
                    None => versiones.push(Evento {
                        objeto,
                        id: e.get("event_id").into(),
                        fecha,
                        contenido,
                        procedencias: vec![p],
                        discordante: false,
                    }),
                }
            }
        }
        por_id
            .into_values()
            .flat_map(|mut versiones| {
                let discordante = versiones.len() > 1;
                versiones.sort_by(|a, b| (&a.fecha, &a.contenido).cmp(&(&b.fecha, &b.contenido)));
                versiones.into_iter().map(move |v| Evento { discordante, ..v })
            })
            .collect()
    }

    pub fn tramites(&self) -> Vec<Evento> {
        self.eventos("historia_tramites", "description", true)
    }

    pub fn bitacoras(&self) -> Vec<Evento> {
        self.eventos("bitacoras", "text", false)
    }

    /// Fecha del paquete: la captura más reciente declarada por el manifiesto o por sus consultas.
    /// Corte propuesto (análisis §6): una captura de los primeros 10 días del mes informa el mes anterior y propone su
    /// último día (03-12 → 30-11). El corte sigue siendo editable.
    pub fn corte_propuesto(captura: NaiveDate) -> NaiveDate {
        use chrono::Datelike;
        if captura.day() <= 10 {
            captura.with_day(1).and_then(|d| d.pred_opt()).unwrap_or(captura)
        } else {
            captura
        }
    }

    pub fn fecha_paquete(&self) -> Option<FechaPaquete> {
        let dia = |s: &str| s.get(..10)?.parse::<NaiveDate>().ok();
        let mut fechas = BTreeSet::new();
        let mut detalle = Vec::new();
        for f in &self.fuentes {
            let propias: BTreeSet<NaiveDate> = f
                .captura
                .filas("consultas")
                .filter_map(|q| dia(q.get("captured_at")))
                .chain(dia(&f.capturada))
                .collect();
            if let Some(ultima) = propias.last() {
                detalle.push(format!("{}: {}", f.nombre, ultima.format("%d-%m-%Y")));
            }
            fechas.extend(propias);
        }
        detalle.sort();
        let corte = *fechas.last()?;
        Some(FechaPaquete { corte, distintas: fechas.len() > 1, detalle })
    }

    /// Corte sugerido (plan §4.3, punto 1). La confirmación explícita corresponde a la corrida y la interfaz.
    pub fn sugerir_corte(&self) -> Corte {
        let reunir = |fecha: fn(&Consulta<'_>) -> Option<NaiveDate>| {
            let mut mapa: BTreeMap<NaiveDate, Vec<String>> = BTreeMap::new();
            for q in self.consultas() {
                if let Some(d) = fecha(&q) {
                    mapa.entry(d).or_default().push(q.nombre());
                }
            }
            mapa
        };
        let mut periodos = reunir(|q| q.ventana("hasta"));
        let es_periodo = !periodos.is_empty();
        if !es_periodo {
            periodos = reunir(|q| q.capturada());
        }
        match (periodos.len(), periodos.keys().next().copied()) {
            (1, Some(d)) if es_periodo => Corte::Periodo(d),
            (1, Some(d)) => Corte::Captura(d),
            (0, _) => Corte::SinDatos,
            _ => Corte::Divergente(periodos),
        }
    }

    /// Cobertura de una pregunta concreta al corte. Se calcula en cada llamada: cambiar el corte o las fuentes
    /// no deja resultados anteriores.
    pub fn cobertura(&self, pregunta: &Pregunta, corte: NaiveDate) -> Respuesta {
        let mut motivos = Vec::new();
        let mut estado = Cobertura::NoConsultada;
        let mut fotografias: BTreeMap<NaiveDate, BTreeSet<BTreeSet<String>>> = BTreeMap::new();
        let mut halladas = 0;
        for q in self.consultas().filter(|q| q.responde(pregunta)) {
            halladas += 1;
            let propia = q.al_corte(pregunta, corte, &mut motivos);
            estado = estado.max(propia);
            if matches!(pregunta, Pregunta::Listado { .. }) && propia >= Cobertura::VaciaComprobada {
                let filas = q
                    .fuente
                    .captura
                    .filas("registros")
                    .filter(|r| r.get("query_id") == q.fila.get("query_id"))
                    .map(|r| r.get("ingreso_id").to_owned())
                    .collect();
                fotografias.entry(q.capturada().unwrap_or(corte)).or_default().insert(filas);
            }
        }
        if halladas == 0 {
            motivos.push("Ninguna fuente consultó este dato.".into());
        }
        if fotografias.values().any(|f| f.len() > 1) {
            estado = estado.min(Cobertura::Parcial);
            motivos.push("Fotografías discordantes del mismo listado en la misma fecha.".into());
        }
        Respuesta { estado, motivos }
    }

    /// Qué antecedentes faltan para cada columna de cada ingreso verificado.
    pub fn faltantes(&self, corte: NaiveDate) -> Vec<Faltante> {
        let mut salida = Vec::new();
        let mut vistos = BTreeSet::new();
        for i in self.ingresos().into_iter().filter(|i| i.identidad_verificada) {
            if !vistos.insert(i.clave.clone()) {
                continue;
            }
            let (sistema, tribunal) = (i.clave.sistema.clone(), i.clave.tribunal.clone());
            let preguntas = [
                (Campo::Q, Pregunta::Historia { sistema: sistema.clone(), tribunal: tribunal.clone(), causa: i.clave.causa.clone() }),
                (Campo::V, Pregunta::Historico { sistema, tribunal, persona: i.persona.clone() }),
                (Campo::W, Pregunta::Bitacora(i.clave.clone())),
            ];
            for (campo, pregunta) in preguntas {
                let r = self.cobertura(&pregunta, corte);
                // Para Q una ventana acotada nunca descarta órdenes abiertas (plan §5.2).
                let acotada = campo == Campo::Q && r.motivos.iter().any(|m| m.contains("ventana acotada"));
                if r.estado < Cobertura::VaciaComprobada || acotada {
                    salida.push(Faltante {
                        ingreso: i.clave.clone(),
                        campo,
                        cobertura: r.estado,
                        motivo: r.motivos.join(" "),
                    });
                }
            }
            let tiene_nacimiento = i.datos.as_object().is_some_and(|obj| {
                obj.iter().any(|(k, v)| {
                    matches!(
                        crate::texto::normalizar(k).as_str(),
                        "FEC NACIMIENTO" | "FECHA NACIMIENTO" | "FECHA DE NACIMIENTO"
                    ) && v.as_str().is_some_and(|s| !s.trim().is_empty())
                })
            });
            if !tiene_nacimiento {
                salida.push(Faltante {
                    ingreso: i.clave,
                    campo: Campo::H,
                    cobertura: Cobertura::NoConsultada,
                    motivo: "La fila fuente no trae la fecha de nacimiento.".into(),
                });
            }
        }
        salida
    }
}
