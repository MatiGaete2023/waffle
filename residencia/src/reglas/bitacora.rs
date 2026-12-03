//! W (plan §5.4): última intervención acreditada del Centro para el ingreso de la fila.

use crate::decision::Resultado;
use crate::valor::Valor;
use chrono::NaiveDate;

#[derive(Clone, Debug)]
pub struct Intervencion {
    pub fecha: NaiveDate,
    pub fuente: String,
}

pub struct Entrada<'a> {
    pub corte: NaiveDate,
    pub base: &'a Valor,
    /// Intervenciones del Centro acreditadas para este ingreso (cualquier etapa).
    pub propias: &'a [Intervencion],
    /// Intervenciones acreditadas de otros ingresos de la misma persona.
    pub otros_ingresos: &'a [Intervencion],
    /// La bitácora del ingreso se leyó completa hasta el corte.
    pub completa: bool,
    /// Entradas del ingreso sin origen o autoría comprobados.
    pub inciertas: usize,
    /// Alguna fuente trae bitácora de este ingreso.
    pub con_fuente: bool,
}

const REGLA: &str = "W · última intervención acreditada del Centro";

pub fn evaluar(e: &Entrada) -> Resultado {
    let dmy = |d: NaiveDate| d.format("%d-%m-%Y").to_string();
    let maxima = e.propias.iter().filter(|i| i.fecha <= e.corte).map(|i| i.fecha).max();
    let otra = e
        .otros_ingresos
        .iter()
        .filter(|i| i.fecha <= e.corte && maxima.is_none_or(|m| i.fecha > m))
        .map(|i| i.fecha)
        .max();
    let aviso_otro = otra.map(|o| format!("Hay una intervención más nueva ({}) en otro ingreso de la misma persona; no se usó.", dmy(o)));
    let mut r = decidir(e, maxima);
    if let Some(aviso) = aviso_otro {
        if maxima.is_none() && e.base.es_vacio() {
            r = Resultado::revisar(e.base, Valor::Vacio, REGLA, aviso);
        } else {
            r = r.con_alerta(aviso);
        }
    }
    r
}

fn decidir(e: &Entrada, maxima: Option<NaiveDate>) -> Resultado {
    let dmy = |d: NaiveDate| d.format("%d-%m-%Y").to_string();
    let previa = e.base.fecha();
    let Some(nueva) = maxima else {
        if !e.con_fuente {
            return Resultado::conservar(e.base, REGLA, "Ninguna fuente trae la bitácora de este ingreso.");
        }
        if e.inciertas > 0 {
            return Resultado::revisar(
                e.base,
                Valor::Vacio,
                REGLA,
                format!("{} entrada(s) sin origen o autoría comprobados; no se acredita intervención del Centro.", e.inciertas),
            );
        }
        let motivo = if e.completa {
            "Sin intervenciones del Centro hasta el corte en la bitácora leída."
        } else {
            "Sin intervenciones acreditadas; la bitácora no está completa hasta el corte."
        };
        return Resultado::conservar(e.base, REGLA, motivo);
    };
    let fuentes: Vec<String> = e.propias.iter().filter(|i| i.fecha == nueva).map(|i| i.fuente.clone()).collect();
    let valor = Valor::Fecha(nueva);
    let r = if !e.base.es_vacio() && previa.is_none() {
        Resultado::revisar(e.base, valor, REGLA, format!("El dato previo no es una fecha legible: «{}».", e.base.texto()))
    } else if previa.is_some_and(|p| p > e.corte) {
        Resultado::revisar(e.base, valor, REGLA, "La fecha de la base es posterior al corte.")
    } else if previa.is_some_and(|p| p >= nueva) {
        let mut r = Resultado::conservar(
            e.base,
            REGLA,
            format!("La fecha registrada no es anterior a la última acreditada ({}).", dmy(nueva)),
        );
        r.propuesto = valor;
        r
    } else {
        Resultado::escribir(e.base, valor, REGLA, format!("Última intervención del Centro acreditada: {}.", dmy(nueva)))
    };
    r.con_fuentes(fuentes)
}
