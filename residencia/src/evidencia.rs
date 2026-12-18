//! Antecedentes de las capturas al corte, con los filtros temporales de Waffle (`captura_trabajo.rs`).

use crate::entrada::waffle::{id_persona_verificada, ClaveIngreso, Cobertura, Importacion, Pregunta};
use crate::reglas::ambulatoria::{Historico, Programa};
use crate::reglas::bitacora::Intervencion;
use crate::reglas::orden::{self, Historia, Persona, Tramite};
use chrono::NaiveDate;
use flow_csmp::{revision::Revision, Fila};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// Sistema, tribunal y causa.
pub type Causa = (String, String, String);
/// Sistema, tribunal y persona.
pub type ClavePersona = (String, String, String);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SenalBitacora {
    pub fecha: NaiveDate,
    pub etiqueta: String,
    pub extracto: String,
    pub fuente: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InformeCalendario {
    pub fecha_limite: Option<NaiveDate>,
    pub titulo: String,
    pub tipo: String,
    pub fuente: String,
}

#[derive(Default)]
pub struct Bitacora {
    pub intervenciones: Vec<Intervencion>,
    pub ordenes_bitacora: Vec<Tramite>,
    pub extractos_orden: Vec<String>,
    pub senales: Vec<SenalBitacora>,
    pub inciertas: usize,
    /// Entradas con fecha sin origen o autoría comprobados.
    pub fechas_inciertas: Vec<Intervencion>,
    pub completa: bool,
    pub con_fuente: bool,
}

fn dia(s: &str) -> Option<NaiveDate> {
    s.get(..10)?.parse().ok()
}

fn filtros(q: Fila<'_>) -> Value {
    serde_json::from_str(q.get("filters_json")).unwrap_or(Value::Null)
}

fn causa_de(f: Fila<'_>) -> Causa {
    (f.get("source_system").into(), f.get("court_code").into(), f.get("cause_id").into())
}

fn campo_raw(raw_json: &str, claves: &[&str]) -> String {
    let Ok(Value::Object(obj)) = serde_json::from_str::<Value>(raw_json) else {
        return String::new();
    };
    for clave in claves {
        let buscada = crate::texto::normalizar(clave);
        if let Some((_, v)) = obj.iter().find(|(k, _)| crate::texto::normalizar(k) == buscada) {
            if let Some(s) = v.as_str() {
                let s = s.trim();
                if !s.is_empty() {
                    return s.to_owned();
                }
            }
        }
    }
    String::new()
}

fn es_observacion_vacia(s: &str) -> bool {
    let s = s.trim();
    s.is_empty() || s.chars().all(|c| matches!(c, '-' | '\u{2010}' | '\u{2011}' | '\u{2012}' | '\u{2013}' | '\u{2014}' | '\u{2212}') || c.is_whitespace())
}

/// Personas verificadas de cada causa, con todos sus nombres.
pub fn personas(i: &Importacion) -> BTreeMap<Causa, Vec<Persona>> {
    let mut salida: BTreeMap<Causa, BTreeSet<(String, String)>> = BTreeMap::new();
    for f in &i.fuentes {
        for r in f.captura.filas("registros") {
            if r.get("identity_status") != "VERIFICADA" {
                continue;
            }
            let id = id_persona_verificada(r);
            if id.is_empty() {
                continue;
            }
            let nombre = campo_raw(r.get("raw_json"), &["NOMBRE", "NOMBRE NNA", "NOMBRE DEL NNA"]);
            salida.entry(causa_de(r)).or_default().insert((id, nombre));
        }
    }
    salida
        .into_iter()
        .map(|(c, p)| (c, p.into_iter().map(|(id, nombre)| Persona { id, nombre }).collect()))
        .collect()
}

/// Historia por causa; `None` si ninguna consulta la trae.
pub fn historia(i: &Importacion, causa: &Causa, corte: NaiveDate, discordantes: &BTreeSet<Causa>) -> Option<Historia> {
    let mut tramites: Vec<Tramite> = Vec::new();
    // (desde, hasta, completa, integral)
    let mut periodos: Vec<(NaiveDate, NaiveDate, bool, bool)> = Vec::new();
    let mut motivos = Vec::new();
    let mut consultada = false;
    for f in &i.fuentes {
        for q in f.captura.filas("consultas").filter(|q| q.get("screen") == "historia_tramites") {
            let filtro = filtros(q);
            let id = &filtro["historia_causa"];
            if q.get("source_system") != causa.0 || q.get("court_code") != causa.1 || id["cause_id"] != causa.2.as_str() {
                continue;
            }
            consultada = true;
            let nombre = format!("{} · {}", f.nombre, q.get("query_id"));
            if !dia(q.get("captured_at")).is_some_and(|d| d <= corte) {
                motivos.push(format!("{nombre}: capturada después del corte; no se usa."));
                continue;
            }
            let extremo = |k: &str, columna: &str| {
                let v = filtro["ventana"][k]
                    .as_str()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| q.get(columna));
                dia(v)
            };
            let desde = extremo("desde", "period_from");
            let hasta = extremo("hasta", "period_to").or_else(|| dia(q.get("captured_at")));
            if !matches!(q.get("coverage"), "COMPLETA" | "PARCIAL" | "VACIA_COMPROBADA") || desde.is_some_and(|d| corte < d) {
                motivos.push(format!("{nombre}: lectura {} no utilizable al corte.", q.get("coverage")));
                continue;
            }
            let completa = matches!(q.get("coverage"), "COMPLETA" | "VACIA_COMPROBADA");
            let integral = q.get("history_complete") == "true";
            if let Some(hasta) = hasta {
                // Una historia integral sin inicio declarado cubre todo lo anterior.
                let desde = desde.or_else(|| integral.then_some(NaiveDate::MIN));
                if let Some(desde) = desde {
                    periodos.push((desde, hasta, completa, integral));
                }
            }
            for t in f.captura.filas("historia_tramites").filter(|t| t.get("query_id") == q.get("query_id")) {
                let Some(fecha) = dia(t.get("event_at")) else { continue };
                let desc_raw = campo_raw(t.get("raw_json"), &["Desc. Trámite"]);
                let descripcion = if desc_raw.is_empty() { t.get("description").trim().to_owned() } else { desc_raw };
                if t.get("scope") != "CAUSA"
                    || t.get("identity_status") != "CAUSA"
                    || causa_de(t) != *causa
                    || !dia(t.get("captured_at")).is_some_and(|d| d <= corte)
                    || fecha > hasta.unwrap_or(corte).min(corte)
                    || descripcion.is_empty()
                {
                    continue;
                }
                let nuevo = Tramite {
                    fecha,
                    folio: t.get("folio").trim().into(),
                    descripcion,
                    referencia: t.get("reference").into(),
                    fuente: format!("{nombre} · historia_tramites {}", t.get("event_id")),
                };
                let repetido = tramites.iter().any(|x| {
                    (x.fecha, &x.folio, &x.descripcion, &x.referencia) == (nuevo.fecha, &nuevo.folio, &nuevo.descripcion, &nuevo.referencia)
                });
                if !repetido {
                    tramites.push(nuevo);
                }
            }
        }
    }
    if !consultada {
        return None;
    }
    // Período continuo de lecturas completas que llega más lejos.
    let mut completos: Vec<_> = periodos.iter().filter(|p| p.2).copied().collect();
    completos.sort();
    let mut tramos: Vec<(NaiveDate, NaiveDate, bool)> = Vec::new();
    for (desde, hasta, _, integral) in completos {
        match tramos.last_mut() {
            Some(t) if desde <= t.1.succ_opt().unwrap_or(t.1) => {
                t.1 = t.1.max(hasta);
                t.2 |= integral;
            }
            _ => tramos.push((desde, hasta, integral)),
        }
    }
    let mejor = tramos.into_iter().max_by_key(|t| t.1);
    let discordante = discordantes.contains(causa);
    if discordante {
        motivos.push("Un mismo trámite llegó con contenido distinto entre capturas.".into());
    }
    let (desde, hasta, completa, integral) = match mejor {
        Some((d, h, integral)) => (Some(d), Some(h), !discordante, integral),
        None => (periodos.iter().map(|p| p.0).min(), periodos.iter().map(|p| p.1).max(), false, false),
    };
    Some(Historia {
        tramites,
        integral,
        completa,
        desde: desde.filter(|d| *d != NaiveDate::MIN).or(desde),
        hasta,
        motivo: motivos.join(" "),
    })
}

/// Bitácora por ingreso: intervenciones del Centro acreditadas por la revisión de Waffle.
pub fn bitacoras(i: &Importacion, ingresos: &[ClaveIngreso], corte: NaiveDate) -> BTreeMap<ClaveIngreso, Bitacora> {
    let mut salida: BTreeMap<ClaveIngreso, Bitacora> = ingresos.iter().map(|k| (k.clone(), Bitacora::default())).collect();
    let mut por_id: BTreeMap<(String, String, String), Vec<ClaveIngreso>> = BTreeMap::new();
    for k in ingresos {
        por_id
            .entry((k.tribunal.clone(), k.causa.clone(), k.ingreso.clone()))
            .or_default()
            .push(k.clone());
    }
    let mut advertidas: BTreeSet<ClaveIngreso> = BTreeSet::new();
    for f in &i.fuentes {
        let revision = Revision::al_corte(&f.captura, corte);
        let con_aviso: BTreeSet<&str> = f
            .captura
            .filas("incidencias")
            .filter(|x| x.get("code") == "BITACORA_ADVERTENCIA")
            .map(|x| x.get("query_id"))
            .collect();
        for q in f.captura.filas("consultas").filter(|q| q.get("screen") == "bitacoras") {
            let filtro = filtros(q);
            let id = &filtro["remote_identity"];
            let (Some(causa), Some(ingreso)) = (id["cause_id"].as_str(), id["ingreso_id"].as_str()) else {
                continue;
            };
            let clave_busqueda = (q.get("court_code").to_string(), causa.to_string(), ingreso.to_string());
            let Some(claves) = por_id.get(&clave_busqueda) else { continue };
            let avisos = filtro["revision_bitacoras"]["warnings"].as_u64().is_some_and(|n| n > 0)
                || con_aviso.contains(q.get("query_id"));
            for k in claves {
                if let Some(b) = salida.get_mut(k) {
                    b.con_fuente = true;
                    if avisos {
                        advertidas.insert(k.clone());
                    }
                }
            }
        }
        for e in f.captura.filas("bitacoras") {
            let (sistema, tribunal, causa) = causa_de(e);
            let k = ClaveIngreso { sistema, tribunal, causa, ingreso: e.get("ingreso_id").into() };
            let Some(b) = salida.get_mut(&k) else { continue };
            b.con_fuente = true;
            let Some(fecha) = dia(e.get("event_at")).filter(|d| *d <= corte) else { continue };
            if !dia(e.get("captured_at")).is_some_and(|d| d <= corte) {
                continue;
            }
            if es_observacion_vacia(e.get("text")) {
                continue;
            }
            let acreditada = e.get("identity_status") == "VERIFICADA"
                && (revision.acredita_centro(e) || (e.get("origin") == "CENTRO" && e.get("origin_verified") == "true"));
            if acreditada {
                let fuente = format!("{} · bitacoras {}", f.nombre, e.get("event_id"));
                let texto = e.get("text");
                let hallados = orden::extraer_de_bitacora(texto, fecha, &fuente);
                if !hallados.is_empty() {
                    b.extractos_orden.push(format!("{} · {}", fecha.format("%d-%m-%Y"), extracto_limpio(texto, 240)));
                }
                b.ordenes_bitacora.extend(hallados);
                b.senales.extend(detectar_senales(texto, fecha, &fuente));
                b.intervenciones.push(Intervencion { fecha, fuente });
            } else if !(e.get("origin") == "OTRO" && e.get("origin_verified") == "true") {
                b.inciertas += 1;
                b.fechas_inciertas.push(Intervencion { fecha, fuente: format!("{} · bitacoras {}", f.nombre, e.get("event_id")) });
            }
        }
    }
    for (k, b) in salida.iter_mut() {
        b.intervenciones.sort_by(|a, z| (a.fecha, &a.fuente).cmp(&(z.fecha, &z.fuente)));
        // El mismo evento en dos capturas cuenta una vez (incluyendo diary-{qi}-{entry_id}).
        let identificador = |x: &Intervencion| -> String {
            let id = x.fuente.rsplit(' ').next().unwrap_or_default();
            if let Some(resto) = id.strip_prefix("diary-") {
                if let Some((_, entry)) = resto.split_once('-') {
                    return entry.to_owned();
                }
            }
            id.to_owned()
        };
        b.intervenciones.dedup_by(|a, z| a.fecha == z.fecha && identificador(a) == identificador(z));
        b.ordenes_bitacora.sort_by(|a, z| {
            let fa = a.folio.trim().parse::<u64>().ok();
            let fz = z.folio.trim().parse::<u64>().ok();
            (a.fecha, fa, &a.folio, orden::clave_desc(&a.descripcion))
                .cmp(&(z.fecha, fz, &z.folio, orden::clave_desc(&z.descripcion)))
        });
        b.ordenes_bitacora.dedup_by(|a, z| {
            a.fecha == z.fecha
                && a.folio.trim() == z.folio.trim()
                && orden::clave_desc(&a.descripcion) == orden::clave_desc(&z.descripcion)
        });
        b.extractos_orden.sort();
        b.extractos_orden.dedup();
        b.senales.sort_by(|a, z| (z.fecha, &a.etiqueta, &a.extracto).cmp(&(a.fecha, &z.etiqueta, &z.extracto)));
        b.senales.dedup_by(|a, z| a.fecha == z.fecha && a.etiqueta == z.etiqueta && a.extracto == z.extracto);
        let respuesta = i.cobertura(&Pregunta::Bitacora(k.clone()), corte);
        b.completa = respuesta.estado >= Cobertura::VaciaComprobada && !advertidas.contains(k);
    }
    salida
}

/// Histórico de protección elegido para la persona.
pub fn historico(i: &Importacion, persona: &ClavePersona, corte: NaiveDate) -> Option<Historico> {
    struct Lectura {
        rango: u8,
        capturada: String,
        cobertura: String,
        programas: Vec<Programa>,
    }
    let mut lecturas = Vec::new();
    for f in &i.fuentes {
        for q in f.captura.filas("consultas").filter(|q| q.get("screen") == "historico_proteccion") {
            let filtro = filtros(q);
            if q.get("source_system") != persona.0
                || q.get("court_code") != persona.1
                || filtro["historico_persona"]["person_id"] != persona.2.as_str()
                || !dia(q.get("captured_at")).is_some_and(|d| d <= corte)
            {
                continue;
            }
            let programas = f
                .captura
                .filas("historico_proteccion")
                .filter(|h| h.get("query_id") == q.get("query_id"))
                .map(|h| Programa {
                    nombre: h.get("program_name").into(),
                    egreso_fecha: h.get("egreso_date").into(),
                    egreso_causal: h.get("egreso_cause").into(),
                    pertenencia_verificada: h.get("ownership") == "VERIFICADA",
                    fuente: format!("{} · historico_proteccion {}", f.nombre, h.get("historico_id")),
                })
                .collect();
            let rango = match q.get("coverage") {
                "COMPLETA" | "VACIA_COMPROBADA" => 3,
                "PARCIAL" => 2,
                _ => 0,
            };
            lecturas.push(Lectura { rango, capturada: q.get("captured_at").into(), cobertura: q.get("coverage").into(), programas });
        }
    }
    let contenido = |l: &Lectura| {
        let mut c: Vec<String> = l
            .programas
            .iter()
            .map(|p| format!("{}|{}|{}|{}", p.nombre, p.egreso_fecha, p.egreso_causal, p.pertenencia_verificada))
            .collect();
        c.sort();
        c
    };
    lecturas.sort_by(|a, b| (b.rango, &b.capturada).cmp(&(a.rango, &a.capturada)));
    let discordante = lecturas.first().is_some_and(|m| {
        lecturas.iter().skip(1).any(|o| (o.rango, &o.capturada) == (m.rango, &m.capturada) && contenido(o) != contenido(m))
    });
    lecturas.into_iter().next().map(|l| Historico { cobertura: l.cobertura, discordante, programas: l.programas })
}

fn extracto_limpio(texto: &str, max_chars: usize) -> String {
    let compacto = texto.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = compacto.chars();
    let recorte: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() { format!("{recorte}…") } else { recorte }
}

fn detectar_senales(texto: &str, fecha: NaiveDate, fuente: &str) -> Vec<SenalBitacora> {
    let n = crate::texto::normalizar(texto);
    if n.is_empty() {
        return Vec::new();
    }
    let extracto = extracto_limpio(texto, 200);
    let mut out = Vec::new();
    for (etiqueta, hit) in [
        ("Prórroga", n.contains("PRORROG")),
        ("Pre-egreso", n.contains("PRE EGRESO") || n.contains("PREEGRESO")),
        ("Susceptibilidad / Adopción", n.contains("SUSCEPTIB") || n.contains("ADOPCI")),
        ("Fuga / Abandono", n.contains("FUGA") || n.contains("ABANDONO")),
        ("Ficha pendiente", n.contains("NO REGISTRA FICHA")),
    ] {
        if hit {
            out.push(SenalBitacora { fecha, etiqueta: etiqueta.into(), extracto: extracto.clone(), fuente: fuente.into() });
        }
    }
    out
}

/// Informes pendientes verificados de `calendarios.csv` hasta la fecha de corte.
pub fn calendarios_pendientes(
    i: &Importacion,
    ingresos: &[ClaveIngreso],
    corte: NaiveDate,
) -> BTreeMap<ClaveIngreso, Vec<InformeCalendario>> {
    let mut salida: BTreeMap<ClaveIngreso, Vec<InformeCalendario>> =
        ingresos.iter().map(|k| (k.clone(), Vec::new())).collect();
    for f in &i.fuentes {
        for c in f.captura.filas("calendarios") {
            let (sistema, tribunal, causa) = causa_de(c);
            let k = ClaveIngreso { sistema, tribunal, causa, ingreso: c.get("ingreso_id").into() };
            let Some(lista) = salida.get_mut(&k) else { continue };
            if c.get("association") != "VERIFICADA" || !c.get("status").eq_ignore_ascii_case("PENDIENTE") {
                continue;
            }
            if !dia(c.get("captured_at")).is_some_and(|d| d <= corte) {
                continue;
            }
            let fecha_limite = dia(c.get("event_at"));
            let tipo = match c.get("event_type").trim() {
                "" | "INFORME_PROYECTADO" => "Informe proyectado".to_owned(),
                otro => otro.replace('_', " "),
            };
            let titulo = match fecha_limite {
                Some(d) => format!("{tipo} ({})", d.format("%d-%m-%Y")),
                None => tipo.clone(),
            };
            let fuente = format!("{} · calendarios {}", f.nombre, c.get("calendar_id"));
            lista.push(InformeCalendario { fecha_limite, titulo, tipo, fuente });
        }
    }
    for lista in salida.values_mut() {
        lista.sort_by(|a, b| (a.fecha_limite, &a.titulo, &a.fuente).cmp(&(b.fecha_limite, &b.titulo, &b.fuente)));
        lista.dedup_by(|a, b| a.fecha_limite == b.fecha_limite && a.titulo == b.titulo);
    }
    salida
}
