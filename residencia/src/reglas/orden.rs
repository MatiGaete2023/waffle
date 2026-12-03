//! Q (plan §5.2): ciclo de vida de las órdenes de búsqueda por causa y NNA atribuible.
//!
//! `posterior` y `orden_tramite` son los de `motor/historia.rs` de Waffle. A diferencia de su regla R11, un cierre
//! sustentado solo en la cercanía no extingue la orden: queda como propuesta (D02 y D09).

use crate::decision::Resultado;
use crate::texto::{fecha as parse_fecha, normalizar};
use crate::valor::Valor;
use chrono::NaiveDate;
use std::collections::BTreeMap;

#[derive(Clone, Debug)]
pub struct Tramite {
    pub fecha: NaiveDate,
    pub folio: String,
    pub descripcion: String,
    pub referencia: String,
    pub fuente: String,
}

#[derive(Clone, Debug)]
pub struct Historia {
    pub tramites: Vec<Tramite>,
    /// La fuente declara historia integral (`history_complete`).
    pub integral: bool,
    /// Las consultas que cubren el período terminaron completas.
    pub completa: bool,
    /// Inicio del período cubierto sin huecos hasta `hasta`.
    pub desde: Option<NaiveDate>,
    pub hasta: Option<NaiveDate>,
    /// Explicación de lo que falta, si algo falta.
    pub motivo: String,
}

#[derive(Clone, Debug)]
pub struct Persona {
    pub id: String,
    pub nombre: String,
}

/// Inventario de órdenes abiertas verificado en una entrega anterior.
#[derive(Clone, Debug)]
pub struct Inventario {
    pub fecha: NaiveDate,
    /// (persona, orden abierta).
    pub abiertas: Vec<(String, Tramite)>,
}

pub struct Contexto {
    pub corte: NaiveDate,
    pub historia: Historia,
    /// Personas verificadas de la causa.
    pub personas: Vec<Persona>,
    /// El operador confirmó que la causa tiene un único NNA.
    pub unica_confirmada: Option<String>,
    pub inventario: Option<Inventario>,
}

#[derive(Clone, Debug)]
pub enum Estado {
    Abierta,
    Cerrada { cierre: Tramite, fundamento: String },
    /// Hay un cierre cuyo vínculo depende solo de la cercanía.
    Propuesta { cierre: Tramite },
    Conflicto { motivo: String },
}

#[derive(Clone, Debug)]
pub struct Analizada {
    pub orden: Tramite,
    /// `None`: no se pudo atribuir a una persona.
    pub persona: Option<String>,
    pub estado: Estado,
    /// Seguimientos «Pide cuenta búsqueda» vinculados a esta orden (no la cierran).
    pub pide_cuenta: Vec<Tramite>,
}

pub struct Analisis {
    pub ordenes: Vec<Analizada>,
    /// Alertas de la causa (cierres sin orden, duplicados, cronologías contradictorias).
    pub alertas: Vec<String>,
    /// La cobertura permite descartar órdenes abiertas al corte.
    pub suficiente: bool,
    pub cobertura: String,
    /// Período de historia que se leyó, para explicar un SI heredado.
    pub periodo: String,
}

/// Normalización tolerante para descripciones de trámites (sin tildes ni puntuación, minúsculas).
pub fn clave_desc(s: &str) -> String {
    normalizar(s).to_ascii_lowercase()
}

fn es_negacion_orden(k: &str) -> bool {
    [
        "no registra orden de busqueda",
        "sin orden de busqueda",
        "no posee orden de busqueda",
        "no tiene orden de busqueda",
        "no mantiene orden de busqueda",
        "no existe orden de busqueda",
        "sin ordenes de busqueda",
    ]
    .iter()
    .any(|p| k.contains(p))
}

fn es_cierre(desc: &str) -> bool {
    let k = clave_desc(desc);
    k.contains("busqueda") && (k.contains("sin efecto") || (k.contains("termino") && !k.contains("sin termino")))
}

fn es_pide_cuenta(desc: &str) -> bool {
    let k = clave_desc(desc);
    k.contains("busqueda")
        && (k.contains("pide cuenta") || k.contains("pidio cuenta") || k.contains("pedir cuenta"))
}

fn es_orden(desc: &str) -> bool {
    let k = clave_desc(desc);
    !es_cierre(desc) && !es_pide_cuenta(desc) && k.contains("orden de busqueda") && !es_negacion_orden(&k)
}

fn folio(t: &Tramite) -> Option<u64> {
    t.folio.trim().parse().ok()
}

/// Por folio si ambos son numéricos; si no, por fecha en sentido estricto.
fn posterior(a: &Tramite, b: &Tramite) -> bool {
    match (folio(a), folio(b)) {
        (Some(x), Some(y)) => x > y,
        _ => a.fecha > b.fecha,
    }
}

fn orden_tramite(t: &Tramite) -> (NaiveDate, Option<u64>) {
    (t.fecha, folio(t))
}

fn dmy(d: NaiveDate) -> String {
    d.format("%d-%m-%Y").to_string()
}

fn cita(t: &Tramite) -> String {
    let f = if t.folio.is_empty() { "s/f" } else { &t.folio };
    format!("{} de {} (folio {f})", t.descripcion, dmy(t.fecha))
}

/// Personas cuyo nombre completo aparece en el trámite (exacto o con palabras reordenadas).
fn mencionadas<'a>(c: &'a Contexto, t: &Tramite) -> Vec<&'a str> {
    let norm = normalizar(&format!("{} {}", t.descripcion, t.referencia));
    let texto = format!(" {norm} ");
    let palabras_texto: Vec<&str> = norm.split(' ').filter(|p| !p.is_empty()).collect();
    c.personas
        .iter()
        .filter(|p| {
            let nombre = crate::texto::nombre(&p.nombre);
            if !nombre.contains(' ') {
                return false;
            }
            if texto.contains(&format!(" {nombre} ")) {
                return true;
            }
            let palabras: Vec<&str> = nombre.split(' ').filter(|w| !w.is_empty()).collect();
            palabras.len() >= 2 && palabras.iter().all(|w| palabras_texto.contains(w))
        })
        .map(|p| p.id.as_str())
        .collect()
}

/// Persona atribuible: la única mencionada o, sin mención, la confirmada por el operador o el único NNA de la causa.
fn atribuida(c: &Contexto, t: &Tramite) -> Option<String> {
    match mencionadas(c, t)[..] {
        [unica] => Some(unica.into()),
        [] => c
            .unica_confirmada
            .clone()
            .or_else(|| (c.personas.len() == 1).then(|| c.personas[0].id.clone())),
        _ => None,
    }
}

/// Folios que el cierre cita expresamente.
fn folios_citados(t: &Tramite) -> Vec<u64> {
    let texto = normalizar(&t.referencia);
    let palabras: Vec<&str> = texto.split(' ').collect();
    palabras
        .iter()
        .enumerate()
        .filter(|(_, p)| **p == "FOLIO")
        .filter_map(|(i, _)| palabras[i + 1..].iter().take(2).find_map(|p| p.parse().ok()))
        .collect()
}

pub fn analizar(c: &Contexto) -> Analisis {
    let h = &c.historia;
    let mut tramites: Vec<&Tramite> = h.tramites.iter().filter(|t| t.fecha <= c.corte).collect();
    tramites.sort_by_key(|t| orden_tramite(t));
    // Las copias de un mismo trámite cuentan una vez.
    let mismo = |a: &Tramite, b: &Tramite| {
        a.fecha == b.fecha
            && a.folio == b.folio
            && clave_desc(&a.descripcion) == clave_desc(&b.descripcion)
            && a.referencia == b.referencia
    };
    tramites.dedup_by(|a, b| mismo(a, b));
    let mut ordenes: Vec<Analizada> = Vec::new();
    if let Some(inv) = &c.inventario {
        ordenes.extend(inv.abiertas.iter().map(|(p, o)| Analizada {
            orden: o.clone(),
            persona: Some(p.clone()),
            estado: Estado::Abierta,
            pide_cuenta: Vec::new(),
        }));
    }
    for t in tramites.iter().filter(|t| es_orden(&t.descripcion)) {
        if !ordenes.iter().any(|o| o.orden.fecha == t.fecha && o.orden.folio == t.folio) {
            ordenes.push(Analizada {
                orden: (*t).clone(),
                persona: atribuida(c, t),
                estado: Estado::Abierta,
                pide_cuenta: Vec::new(),
            });
        }
    }
    ordenes.sort_by_key(|o| orden_tramite(&o.orden));

    let mut alertas = Vec::new();
    for cierre in tramites.iter().filter(|t| es_cierre(&t.descripcion)) {
        aplicar_cierre(c, &mut ordenes, cierre, &mut alertas);
    }
    for pide in tramites.iter().filter(|t| es_pide_cuenta(&t.descripcion)) {
        asociar_pide_cuenta(c, &mut ordenes, pide);
    }

    let hasta_corte = h.hasta.is_some_and(|x| x >= c.corte);
    let continuo = c.inventario.as_ref().is_some_and(|inv| {
        h.desde.is_some_and(|desde| inv.fecha.succ_opt().is_some_and(|s| desde <= s))
    });
    let suficiente = h.completa && hasta_corte && (h.integral || continuo);
    let cobertura = if suficiente {
        match (&c.inventario, h.integral) {
            (_, true) => "Historia integral acreditada hasta el corte.".to_owned(),
            (Some(inv), _) => format!("Inventario verificado al {} y períodos continuos hasta el corte.", dmy(inv.fecha)),
            _ => String::new(),
        }
    } else {
        let desde = h.desde.map_or("sin dato".into(), dmy);
        let hasta = h.hasta.map_or("sin dato".into(), dmy);
        format!(
            "Cobertura insuficiente para descartar órdenes abiertas (período {desde} a {hasta}, lectura {}, sin historia integral ni inventario continuo). {}",
            if h.completa { "completa" } else { "incompleta" },
            h.motivo
        )
    };
    let periodo = format!(
        "La historia leída cubre {} a {}, lectura {}.",
        h.desde.map_or("sin dato".into(), dmy),
        h.hasta.map_or("sin dato".into(), dmy),
        if h.completa { "completa" } else { "incompleta" }
    );
    Analisis { ordenes, alertas, suficiente, cobertura, periodo }
}

fn aplicar_cierre(c: &Contexto, ordenes: &mut [Analizada], cierre: &Tramite, alertas: &mut Vec<String>) {
    // Folio y fecha que se contradicen: no se usa el cierre; las órdenes que alcanzaría quedan en conflicto.
    let contradice = |o: &Tramite| {
        matches!((folio(cierre), folio(o)), (Some(x), Some(y)) if (x > y && cierre.fecha < o.fecha) || (x < y && cierre.fecha > o.fecha))
    };
    let citados = folios_citados(cierre);
    let persona = atribuida(c, cierre);
    let previas: Vec<usize> = (0..ordenes.len()).filter(|&i| posterior(cierre, &ordenes[i].orden)).collect();
    let dudosas: Vec<usize> = (0..ordenes.len())
        .filter(|&i| contradice(&ordenes[i].orden) && (persona.is_none() || ordenes[i].persona == persona))
        .collect();
    if !dudosas.is_empty() {
        let motivo = format!("El folio contradice la cronología: {}.", cita(cierre));
        for i in dudosas {
            ordenes[i].estado = Estado::Conflicto { motivo: motivo.clone() };
        }
        alertas.push(motivo);
        return;
    }
    if previas.is_empty() {
        // Mismo día sin folios comparables: no se sabe cuál va primero.
        let simultaneas: Vec<usize> = (0..ordenes.len())
            .filter(|&i| {
                let o = &ordenes[i].orden;
                o.fecha == cierre.fecha && (folio(o).is_none() || folio(cierre).is_none())
            })
            .collect();
        if !simultaneas.is_empty() {
            let motivo = format!("Orden y cierre del mismo día sin folios que permitan ordenarlos: {}.", cita(cierre));
            for i in simultaneas {
                ordenes[i].estado = Estado::Conflicto { motivo: motivo.clone() };
            }
            alertas.push(motivo);
            return;
        }
        alertas.push(format!("Cierre sin orden anterior: {}.", cita(cierre)));
        return;
    }
    let cerrada = |o: &Analizada| matches!(o.estado, Estado::Cerrada { .. } | Estado::Propuesta { .. });
    // 1. Referencia expresa a la orden.
    if !citados.is_empty() {
        let hallada: Vec<usize> = previas.iter().copied().filter(|&i| folio(&ordenes[i].orden).is_some_and(|f| citados.contains(&f))).collect();
        let [i] = hallada[..] else {
            alertas.push(format!("El cierre cita un folio que no identifica una sola orden anterior: {}.", cita(cierre)));
            return;
        };
        if cerrada(&ordenes[i]) {
            alertas.push(format!("Segundo cierre sobre una orden ya cerrada o propuesta: {}.", cita(cierre)));
        } else if persona.is_some() && ordenes[i].persona.is_some() && ordenes[i].persona != persona {
            let motivo = format!("El cierre nombra a otra persona que la orden: {}.", cita(cierre));
            ordenes[i].estado = Estado::Conflicto { motivo: motivo.clone() };
            alertas.push(motivo);
        } else {
            let fundamento = format!("{} cita la {}", cita(cierre), cita(&ordenes[i].orden));
            ordenes[i].estado = Estado::Cerrada { cierre: cierre.clone(), fundamento };
        }
        return;
    }
    // 2. Cierre atribuido y una sola orden posible para esa persona.
    if let Some(p) = &persona {
        let posibles: Vec<usize> = previas
            .iter()
            .copied()
            .filter(|&i| ordenes[i].persona.as_ref().is_none_or(|x| x == p))
            .collect();
        if let [i] = posibles[..] {
            if ordenes[i].persona.is_some() {
                if cerrada(&ordenes[i]) {
                    alertas.push(format!("Segundo cierre sobre una orden ya cerrada o propuesta: {}.", cita(cierre)));
                } else {
                    let fundamento = format!("{} es la única orden posible del NNA para {}", cita(&ordenes[i].orden), cita(cierre));
                    ordenes[i].estado = Estado::Cerrada { cierre: cierre.clone(), fundamento };
                }
                return;
            }
        }
        if posibles.is_empty() {
            alertas.push(format!("Cierre sin orden anterior de la persona que nombra: {}.", cita(cierre)));
            return;
        }
        proponer(ordenes, &posibles, cierre, alertas);
        return;
    }
    proponer(ordenes, &previas, cierre, alertas);
}

/// Solo cercanía: la orden anterior de mayor fecha y folio queda propuesta; nunca se consume otra por descarte.
fn proponer(ordenes: &mut [Analizada], posibles: &[usize], cierre: &Tramite, alertas: &mut Vec<String>) {
    let Some(maximo) = posibles.iter().map(|&i| orden_tramite(&ordenes[i].orden)).max() else { return };
    let cercanas: Vec<usize> = posibles.iter().copied().filter(|&i| orden_tramite(&ordenes[i].orden) == maximo).collect();
    let [i] = cercanas[..] else {
        let motivo = format!("Dos órdenes empatan como candidatas por cercanía para {}.", cita(cierre));
        for i in cercanas {
            ordenes[i].estado = Estado::Conflicto { motivo: motivo.clone() };
        }
        alertas.push(motivo);
        return;
    };
    if matches!(ordenes[i].estado, Estado::Cerrada { .. } | Estado::Propuesta { .. }) {
        alertas.push(format!("La candidata por cercanía está ya cerrada o propuesta; no se consume otra: {}.", cita(cierre)));
        return;
    }
    alertas.push(format!("Cierre vinculado solo por cercanía (propuesta): {} cerraría {}.", cita(cierre), cita(&ordenes[i].orden)));
    ordenes[i].estado = Estado::Propuesta { cierre: cierre.clone() };
}

fn asociar_pide_cuenta(c: &Contexto, ordenes: &mut [Analizada], pide: &Tramite) {
    let previas: Vec<usize> = (0..ordenes.len()).filter(|&i| posterior(pide, &ordenes[i].orden)).collect();
    if previas.is_empty() {
        return;
    }
    let citados = folios_citados(pide);
    if !citados.is_empty() {
        let hallada: Vec<usize> = previas.iter().copied().filter(|&i| folio(&ordenes[i].orden).is_some_and(|f| citados.contains(&f))).collect();
        if let [i] = hallada[..] {
            ordenes[i].pide_cuenta.push(pide.clone());
            return;
        }
    }
    let persona = atribuida(c, pide);
    let posibles: Vec<usize> = match &persona {
        Some(p) => previas.iter().copied().filter(|&i| ordenes[i].persona.as_ref().is_none_or(|x| x == p)).collect(),
        None => previas,
    };
    let Some(maximo) = posibles.iter().map(|&i| orden_tramite(&ordenes[i].orden)).max() else {
        return;
    };
    let cercanas: Vec<usize> = posibles.into_iter().filter(|&i| orden_tramite(&ordenes[i].orden) == maximo).collect();
    if let [i] = cercanas[..] {
        ordenes[i].pide_cuenta.push(pide.clone());
    }
}

const REGLA: &str = "Q · orden de búsqueda";

pub fn resolver(c: &Contexto, a: &Analisis, persona: &str, base: &Valor, es_alta: bool) -> Resultado {
    let si = || Valor::Texto("SI".into());
    let no = || Valor::Texto("NO".into());
    let base_norm = normalizar(&base.texto());
    let h = &c.historia;
    let propias: Vec<&Analizada> = a.ordenes.iter().filter(|o| o.persona.as_deref() == Some(persona)).collect();
    let sin_atribuir: Vec<&Analizada> = a
        .ordenes
        .iter()
        .filter(|o| o.persona.is_none() && !matches!(o.estado, Estado::Cerrada { .. }))
        .collect();
    // Vigencia: lectura completa desde la apertura (o inventario) hasta el corte.
    let vigente = |o: &Analizada| {
        let desde_inventario = c.inventario.as_ref().is_some_and(|i| {
            i.abiertas.iter().any(|(_, x)| x.fecha == o.orden.fecha && x.folio == o.orden.folio)
                && h.desde.is_some_and(|d| i.fecha.succ_opt().is_some_and(|s| d <= s))
        });
        h.completa
            && h.hasta.is_some_and(|x| x >= c.corte)
            && (h.integral || desde_inventario || h.desde.is_some_and(|d| d <= o.orden.fecha))
    };
    let mut acreditado = false;
    let mut r = if let Some(o) = propias.iter().find(|o| matches!(o.estado, Estado::Abierta)) {
        let plena = vigente(o);
        acreditado = plena;
        let motivo = if plena {
            format!("Orden abierta al corte: {}.", cita(&o.orden))
        } else {
            format!("Orden abierta sin cierre posterior: {}.", cita(&o.orden))
        };
        let mut r = if base_norm == "SI" {
            Resultado::conservar(base, REGLA, motivo)
        } else {
            Resultado::escribir(base, si(), REGLA, motivo)
        };
        r.propuesto = si();
        if !plena {
            r = r.con_alerta(format!(
                "Orden abierta detectada sin cobertura completa hasta el corte; se marca SI por precaución — revisar el cambio. {}",
                a.cobertura
            ));
        } else if base_norm != "SI" {
            r = r.con_alerta(format!(
                "Cambio aplicado en Q («{}» → SI): orden abierta al corte ({}); revisar el cambio.",
                base.texto(),
                cita(&o.orden)
            ));
        }
        r.con_fuentes([o.orden.fuente.clone()])
    } else if let Some(o) = propias.iter().find(|o| !matches!(o.estado, Estado::Cerrada { .. })) {
        let r = match &o.estado {
            Estado::Propuesta { cierre } => {
                let motivo = format!("Cierre por cercanía de {}: {}.", cita(&o.orden), cita(cierre));
                if base_norm == "NO" {
                    let mut r = Resultado::conservar(base, REGLA, motivo);
                    r.propuesto = no();
                    r.con_alerta(format!("Cierre por cercanía ({}) confirma NO; revisar.", cita(cierre)))
                } else {
                    Resultado::escribir(base, no(), REGLA, motivo).con_alerta(format!(
                        "Cambio aplicado en Q («{}» → NO) por cierre cercano ({}); revisar el cambio.",
                        base.texto(),
                        cita(cierre)
                    ))
                }
            }
            Estado::Conflicto { motivo } => {
                Resultado::revisar(base, Valor::Vacio, REGLA, format!("Orden en conflicto, {}: {motivo}", cita(&o.orden)))
            }
            _ => {
                let motivo = format!("Posible orden vigente sin cobertura que acredite su vigencia: {}. {}", cita(&o.orden), a.cobertura);
                if base_norm == "SI" {
                    let mut r = Resultado::conservar(base, REGLA, motivo);
                    r.propuesto = si();
                    r.con_alerta(format!("Posible orden vigente sin cobertura completa ({}); revisar.", cita(&o.orden)))
                } else {
                    Resultado::escribir(base, si(), REGLA, motivo).con_alerta(format!(
                        "Cambio aplicado en Q («{}» → SI) sin cobertura completa ({}); revisar el cambio.",
                        base.texto(),
                        cita(&o.orden)
                    ))
                }
            }
        };
        r.con_fuentes([o.orden.fuente.clone()])
    } else if !sin_atribuir.is_empty() {
        let lista = sin_atribuir.iter().map(|o| cita(&o.orden)).collect::<Vec<_>>().join("; ");
        Resultado::revisar(base, Valor::Vacio, REGLA, format!("Orden sin atribución a un NNA en la causa: {lista}."))
            .con_fuentes(sin_atribuir.iter().map(|o| o.orden.fuente.clone()))
    } else if !propias.is_empty() {
        let detalle: Vec<String> = propias
            .iter()
            .filter_map(|o| match &o.estado {
                Estado::Cerrada { fundamento, .. } => Some(fundamento.clone()),
                _ => None,
            })
            .collect();
        let fuentes: Vec<String> = propias
            .iter()
            .flat_map(|o| {
                let cierre = match &o.estado {
                    Estado::Cerrada { cierre, .. } => Some(cierre.fuente.clone()),
                    _ => None,
                };
                [Some(o.orden.fuente.clone()), cierre].into_iter().flatten()
            })
            .collect();
        let motivo = format!("{}. {}", detalle.join("; "), a.cobertura);
        let conflicto = a.alertas.iter().any(|x| x.contains("contradice") || x.contains("folio que no identifica"));
        let r = if !conflicto {
            if base_norm == "NO" {
                let mut r = Resultado::conservar(base, REGLA, motivo);
                r.propuesto = no();
                if !a.suficiente {
                    r = r.con_alerta(format!("Cierres registrados sin cobertura integral; se mantiene NO ({}).", a.cobertura));
                }
                r
            } else {
                let r = Resultado::escribir(base, no(), REGLA, motivo);
                if a.suficiente {
                    r.con_alerta(format!(
                        "Cambio aplicado en Q («{}» → NO) por cierre acreditado ({}); revisar el cambio.",
                        base.texto(),
                        detalle.join("; ")
                    ))
                } else {
                    r.con_alerta(format!(
                        "Cambio aplicado en Q («{}» → NO) por cierre registrado sin cobertura integral ({}); revisar el cambio.",
                        base.texto(),
                        a.cobertura
                    ))
                }
            }
        } else {
            Resultado::revisar(base, no(), REGLA, format!("Cierres con conflicto cronológico/folio; revisar antes de cambiar a NO. {motivo}"))
        };
        r.con_fuentes(fuentes)
    } else if base_norm == "SI" {
        Resultado::conservar(base, REGLA, "Sin orden atribuible en las fuentes.").con_alerta(format!(
            "SI heredado pendiente de verificación: el SI viene de la planilla o del listado manual, y los paquetes de este mes no muestran ninguna orden de búsqueda atribuida a esta persona ni su cierre. {} Se conserva el SI. Qué hacer: confirma en la causa si la orden sigue vigente; si ya no lo está, corrige Q a mano.",
            a.periodo
        ))
    } else {
        let motivo = if base.es_vacio() || es_alta {
            "Sin antecedente para asignar valor."
        } else {
            "Sin orden atribuible; se conserva el valor previo."
        };
        Resultado::conservar(base, REGLA, motivo)
    };
    // Las alertas de la causa acompañan a quien tiene órdenes involucradas o un valor en revisión.
    if !propias.is_empty() || !sin_atribuir.is_empty() {
        for alerta in &a.alertas {
            r = r.con_alerta(alerta.clone());
        }
    }
    r.cobertura = if acreditado {
        format!("Lectura suficiente para acreditar la vigencia de la orden hasta el corte ({}).", dmy(c.corte))
    } else {
        a.cobertura.clone()
    };
    r
}

const REGLA_BITACORA: &str = "Q · orden de búsqueda (bitácora del Centro)";

fn dividir_oraciones(texto: &str) -> Vec<&str> {
    const ABREV: [&str; 12] = ["N", "NO", "NRO", "ART", "SR", "SRA", "DR", "DRA", "FS", "INC", "REF", "RES"];
    let mut salida = Vec::new();
    let mut inicio = 0usize;
    for (idx, ch) in texto.char_indices() {
        let corte = match ch {
            '\n' | ';' => true,
            '.' => {
                let resto = &texto[idx + 1..];
                let sigue_espacio = resto.is_empty() || resto.starts_with(char::is_whitespace);
                if !sigue_espacio {
                    false
                } else {
                    let previo = texto[inicio..idx].trim_end();
                    let ult = previo
                        .split(|c: char| !c.is_alphanumeric())
                        .next_back()
                        .unwrap_or("")
                        .to_ascii_uppercase();
                    !(ult.len() == 1 && ult.chars().all(|c| c.is_ascii_alphabetic()) && !previo.ends_with("s/f"))
                        && !ABREV.contains(&ult.as_str())
                }
            }
            _ => false,
        };
        if corte {
            let frag = texto[inicio..idx].trim();
            if !frag.is_empty() {
                salida.push(frag);
            }
            inicio = idx + ch.len_utf8();
        }
    }
    let cola = texto[inicio..].trim();
    if !cola.is_empty() {
        salida.push(cola);
    }
    salida
}

fn numero_mes(s: &str) -> Option<u32> {
    Some(match s {
        "ENERO" => 1,
        "FEBRERO" => 2,
        "MARZO" => 3,
        "ABRIL" => 4,
        "MAYO" => 5,
        "JUNIO" => 6,
        "JULIO" => 7,
        "AGOSTO" => 8,
        "SEPTIEMBRE" | "SETIEMBRE" => 9,
        "OCTUBRE" => 10,
        "NOVIEMBRE" => 11,
        "DICIEMBRE" => 12,
        _ => return None,
    })
}

fn extraer_fecha_oracion(oracion: &str) -> Option<NaiveDate> {
    let mut fecha_num = None;
    for tok in oracion.split_whitespace() {
        let limpio = tok.trim_matches(|c: char| !c.is_ascii_alphanumeric());
        if (limpio.contains('-') || limpio.contains('/')) && limpio.len() >= 8 {
            if let Some(d) = parse_fecha(limpio) {
                fecha_num = Some(d);
                break;
            }
        }
    }
    let n = normalizar(oracion);
    let p: Vec<&str> = n.split(' ').filter(|x| !x.is_empty()).collect();
    let mut fecha_txt = None;
    for i in 0..p.len() {
        let Ok(dia) = p[i].parse::<u32>() else { continue };
        if !(1..=31).contains(&dia) || p.get(i + 1) != Some(&"DE") {
            continue;
        }
        let Some(mes) = p.get(i + 2).and_then(|m| numero_mes(m)) else {
            continue;
        };
        let anio_idx = if matches!(p.get(i + 3).copied(), Some("DE" | "DEL")) { i + 4 } else { i + 3 };
        let Some(Ok(anio)) = p.get(anio_idx).filter(|a| a.len() == 4).map(|a| a.parse::<i32>()) else {
            continue;
        };
        if let Some(d) = NaiveDate::from_ymd_opt(anio, mes, dia) {
            fecha_txt = Some(d);
            break;
        }
    }
    // Si aparecen ambos formatos, prioriza fecha en español de resolución salvo cuando no existe.
    fecha_txt.or(fecha_num)
}

fn extraer_folio_oracion(oracion: &str) -> Option<String> {
    let n = normalizar(oracion);
    let p: Vec<&str> = n.split(' ').filter(|x| !x.is_empty()).collect();
    for (i, w) in p.iter().enumerate() {
        if *w == "FOLIO" {
            for cand in p[i + 1..].iter().take(2) {
                if matches!(*cand, "N" | "NO" | "NRO") {
                    continue;
                }
                if !cand.is_empty() && cand.bytes().all(|b| b.is_ascii_digit()) {
                    return Some((*cand).to_owned());
                }
            }
        }
    }
    None
}

/// Extrae resoluciones de orden de búsqueda, pide cuenta o cierres desde una observación acreditada del Centro.
pub fn extraer_de_bitacora(texto: &str, fecha_nota: NaiveDate, fuente: &str) -> Vec<Tramite> {
    let mut salida = Vec::new();
    let mut fecha_por_folio: BTreeMap<String, NaiveDate> = BTreeMap::new();
    for oracion in dividir_oraciones(texto) {
        let fecha_explicita = extraer_fecha_oracion(oracion);
        let folio = extraer_folio_oracion(oracion).unwrap_or_default();
        if let (Some(f), false) = (fecha_explicita, folio.is_empty()) {
            fecha_por_folio.insert(folio.clone(), f);
        }
        let k = clave_desc(oracion);
        if !k.contains("busqueda") {
            continue;
        }
        let descripcion = if k.contains("sin efecto") {
            "Deja sin efecto búsqueda"
        } else if k.contains("termino") && !k.contains("sin termino") {
            "Termino de búsqueda"
        } else if k.contains("pide cuenta") || k.contains("pidio cuenta") || k.contains("pedir cuenta") {
            "Pide cuenta búsqueda"
        } else if k.contains("orden de busqueda") && !es_negacion_orden(&k) {
            "Orden de búsqueda"
        } else {
            continue;
        };
        let fecha = fecha_explicita
            .or_else(|| (!folio.is_empty()).then(|| fecha_por_folio.get(&folio).copied()).flatten())
            .unwrap_or(fecha_nota);
        salida.push(Tramite {
            fecha,
            folio,
            descripcion: descripcion.to_owned(),
            referencia: String::new(),
            fuente: fuente.to_owned(),
        });
    }
    salida
}

/// Resuelve Q desde las menciones acreditadas del Centro en bitácora cuando el paquete no trae historia de causa.
pub fn resolver_desde_bitacora(
    corte: NaiveDate,
    persona: &str,
    nombre: &str,
    tramites: &[Tramite],
    base: &Valor,
    es_alta: bool,
) -> (Contexto, Analisis, Resultado) {
    let desde = tramites.iter().map(|t| t.fecha).min().unwrap_or(corte);
    let ctx = Contexto {
        corte,
        historia: Historia {
            tramites: tramites.to_vec(),
            integral: true,
            completa: true,
            desde: Some(desde),
            hasta: Some(corte),
            motivo: String::new(),
        },
        personas: vec![Persona { id: persona.into(), nombre: nombre.into() }],
        unica_confirmada: Some(persona.into()),
        inventario: None,
    };
    let mut a = analizar(&ctx);
    let si = || Valor::Texto("SI".into());
    let no = || Valor::Texto("NO".into());
    let base_norm = normalizar(&base.texto());

    if let Some(o) = a.ordenes.iter().find(|o| matches!(o.estado, Estado::Abierta)) {
        let motivo = format!("Orden abierta según bitácora acreditada del Centro: {}.", cita(&o.orden));
        let mut r = if base_norm == "SI" {
            Resultado::conservar(base, REGLA_BITACORA, motivo)
        } else {
            Resultado::escribir(base, si(), REGLA_BITACORA, motivo).con_alerta(format!(
                "Cambio aplicado en Q («{}» → SI) según bitácora del Centro ({}); revisar el cambio.",
                base.texto(),
                cita(&o.orden)
            ))
        };
        r.propuesto = si();
        r.cobertura = "Bitácora acreditada del Centro al corte.".into();
        let r = r.con_fuentes([o.orden.fuente.clone()]);
        return (ctx, a, r);
    }

    if !a.ordenes.is_empty()
        && a.ordenes.iter().all(|o| matches!(o.estado, Estado::Cerrada { .. }))
        && !a.alertas.iter().any(|x| x.contains("contradice") || x.contains("folio que no identifica"))
    {
        let detalle: Vec<String> = a
            .ordenes
            .iter()
            .filter_map(|o| match &o.estado {
                Estado::Cerrada { fundamento, .. } => Some(fundamento.clone()),
                _ => None,
            })
            .collect();
        let fuentes: Vec<String> = a
            .ordenes
            .iter()
            .flat_map(|o| {
                let cierre = match &o.estado {
                    Estado::Cerrada { cierre, .. } => Some(cierre.fuente.clone()),
                    _ => None,
                };
                [Some(o.orden.fuente.clone()), cierre].into_iter().flatten()
            })
            .collect();
        let motivo = format!("Cierre según bitácora acreditada del Centro: {}.", detalle.join("; "));
        let mut r = if base_norm == "NO" {
            let mut r = Resultado::conservar(base, REGLA_BITACORA, motivo);
            r.propuesto = no();
            r
        } else {
            Resultado::escribir(base, no(), REGLA_BITACORA, motivo).con_alerta(format!(
                "Cambio aplicado en Q («{}» → NO) por cierre en bitácora del Centro ({}); revisar el cambio.",
                base.texto(),
                detalle.join("; ")
            ))
        };
        r.cobertura = "Bitácora acreditada del Centro al corte.".into();
        return (ctx, a, r.con_fuentes(fuentes));
    }

    if a.ordenes.is_empty() {
        a.alertas.clear();
        let cierres: Vec<&Tramite> = tramites.iter().filter(|t| t.fecha <= corte && es_cierre(&t.descripcion)).collect();
        if let Some(ult) = cierres.iter().max_by_key(|t| orden_tramite(t)) {
            let motivo = format!("Cierre consignado en bitácora acreditada del Centro: {}.", cita(ult));
            let mut r = if base_norm == "SI" {
                Resultado::escribir(base, no(), REGLA_BITACORA, motivo).con_alerta(format!(
                    "Cambio aplicado en Q («{}» → NO) por cierre en bitácora del Centro ({}); revisar el cambio.",
                    base.texto(),
                    cita(ult)
                ))
            } else {
                let mut r = Resultado::conservar(base, REGLA_BITACORA, motivo);
                if base_norm == "NO" {
                    r.propuesto = no();
                }
                r
            };
            r.cobertura = "Bitácora acreditada del Centro al corte.".into();
            return (ctx, a, r.con_fuentes([ult.fuente.clone()]));
        }
    }

    let r = resolver(&ctx, &a, persona, base, es_alta);
    (ctx, a, r)
}
