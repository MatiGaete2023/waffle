//! V (plan §5.3). La vigencia del histórico replica `captura_trabajo::contextos` y añade el filtro de siglas (D04 + PIE).

use crate::decision::Resultado;
use crate::texto::{clave_waffle, normalizar};
use crate::valor::Valor;
use chrono::NaiveDate;

pub const SIGLAS: [&str; 7] = ["AFT", "PRM", "PRI", "PDC", "PEE", "PPF", "PIE"];

#[derive(Clone, Debug)]
pub struct Programa {
    pub nombre: String,
    pub egreso_fecha: String,
    pub egreso_causal: String,
    pub pertenencia_verificada: bool,
    pub fuente: String,
}

#[derive(Clone, Debug)]
pub struct Historico {
    pub cobertura: String,
    pub discordante: bool,
    pub programas: Vec<Programa>,
}

pub struct Entrada<'a> {
    pub base: &'a Valor,
    pub es_alta: bool,
    pub ficha_ambulatoria: Option<NaiveDate>,
    pub historico: Option<&'a Historico>,
    pub programa_actual: &'a str,
}

fn dos_guiones(s: &str) -> bool {
    let s = s.trim();
    s.chars().count() == 2 && s.chars().all(|c| "-\u{2010}\u{2011}\u{2012}\u{2013}\u{2014}\u{2212}".contains(c))
}

/// Sigla inicial completa del nombre normalizado.
pub fn sigla_aceptada(programa: &str) -> bool {
    normalizar(programa).split(' ').next().is_some_and(|s| SIGLAS.contains(&s))
}

pub fn evaluar(e: &Entrada) -> Resultado {
    let si = || Valor::Texto("SI".into());
    // En altas se mantiene la regla histórica de la ficha ambulatoria.
    if let Some(ficha) = e.ficha_ambulatoria.filter(|_| e.es_alta) {
        return Resultado::escribir(
            e.base,
            si(),
            "V · ficha ambulatoria (alta)",
            format!("Alta con ficha ambulatoria fechada el {}.", ficha.format("%d-%m-%Y")),
        );
    }
    const REGLA: &str = "V · histórico de protección";
    let Some(h) = e.historico else {
        return Resultado::conservar(e.base, REGLA, "Ninguna fuente trae el histórico de la persona.");
    };
    let revisar = |motivo: &str| Resultado::revisar(e.base, Valor::Vacio, REGLA, motivo);
    if h.discordante {
        return revisar("Las consultas del histórico son discordantes.");
    }
    if !matches!(h.cobertura.as_str(), "COMPLETA" | "PARCIAL" | "VACIA_COMPROBADA") {
        return Resultado::conservar(e.base, REGLA, format!("El histórico no se pudo leer ({}).", h.cobertura));
    }
    if h.programas.iter().any(|p| !p.pertenencia_verificada) {
        return revisar("El histórico tiene filas sin pertenencia verificada a la persona.");
    }
    let actual = clave_waffle(e.programa_actual);
    let hallazgos: Vec<&Programa> = h
        .programas
        .iter()
        .filter(|p| {
            !p.nombre.trim().is_empty()
                && dos_guiones(&p.egreso_fecha)
                && clave_waffle(&p.egreso_causal) == "sin informacion"
                && clave_waffle(&p.nombre) != actual
                && sigla_aceptada(&p.nombre)
        })
        .collect();
    if hallazgos.is_empty() {
        if !e.es_alta
            && matches!(h.cobertura.as_str(), "COMPLETA" | "VACIA_COMPROBADA")
            && e.base.texto().trim().eq_ignore_ascii_case("SI")
        {
            let mut r = Resultado::revisar(
                e.base,
                Valor::Texto("NO".into()),
                REGLA,
                "Histórico de protección completo y verificado sin programas ambulatorios vigentes; revisar si corresponde cambiar V a NO.",
            );
            r.cobertura = h.cobertura.clone();
            r.fuentes = h.programas.iter().map(|p| p.fuente.clone()).collect();
            return r;
        }
        return Resultado::conservar(e.base, REGLA, "Sin programa adicional vigente de las siglas aceptadas.");
    }
    let nombres = hallazgos.iter().map(|p| p.nombre.as_str()).collect::<Vec<_>>().join(", ");
    if actual.is_empty() {
        return Resultado::revisar(e.base, si(), REGLA, format!("Programa actual desconocido; no se puede descartar que sea {nombres}."));
    }
    let motivo = format!("Programa adicional vigente: {nombres}.");
    let mut r = if e.base.texto().trim().eq_ignore_ascii_case("SI") {
        Resultado::conservar(e.base, REGLA, motivo)
    } else if !e.es_alta && e.base.texto().trim().eq_ignore_ascii_case("NO") {
        // La planilla institucional no pasa un NO a SI por el histórico: queda como propuesta.
        Resultado::revisar(e.base, si(), REGLA, format!("{motivo} V registra NO; revisar si corresponde cambiarlo a SI."))
    } else {
        Resultado::escribir(e.base, si(), REGLA, motivo)
    };
    r.propuesto = si();
    r.cobertura = h.cobertura.clone();
    r.con_fuentes(hallazgos.iter().map(|p| p.fuente.clone()))
}
