//! H e I (plan §5.5): nacimiento válido y años cumplidos al corte confirmado.

use crate::decision::Resultado;
use crate::valor::Valor;
use chrono::{Datelike, NaiveDate};

pub struct Entrada<'a> {
    pub corte: NaiveDate,
    /// Nacimientos que traen las fuentes del ingreso (los vacíos se ignoran).
    pub fuente: &'a [Valor],
    pub base_nacimiento: &'a Valor,
    pub base_edad: &'a Valor,
    pub edad_informada: &'a str,
}

const H: &str = "H · nacimiento";
const I: &str = "I · años cumplidos al corte";

fn valido(d: NaiveDate, corte: NaiveDate) -> bool {
    d <= corte && cumplidos(d, corte).is_some_and(|e| e <= 120)
}

/// Quien nació un 29 de febrero cumple el 1 de marzo en años no bisiestos.
pub fn cumplidos(nacimiento: NaiveDate, corte: NaiveDate) -> Option<i32> {
    if nacimiento > corte {
        return None;
    }
    let antes = (corte.month(), corte.day()) < (nacimiento.month(), nacimiento.day());
    Some(corte.year() - nacimiento.year() - i32::from(antes))
}

pub fn evaluar(e: &Entrada) -> (Resultado, Resultado) {
    let dmy = |d: NaiveDate| d.format("%d-%m-%Y").to_string();
    let dudoso = |motivo: String| {
        (
            Resultado::revisar(e.base_nacimiento, Valor::Vacio, H, motivo.clone()),
            Resultado::revisar(e.base_edad, Valor::Vacio, I, motivo),
        )
    };
    let informados: Vec<&Valor> = e.fuente.iter().filter(|v| !crate::texto::es_marcador(&v.texto())).collect();
    let mut fechas = Vec::new();
    for v in &informados {
        match v.fecha().filter(|d| valido(*d, e.corte)) {
            Some(d) => fechas.push(d),
            None => {
                return dudoso(format!("Nacimiento de la fuente imposible, ilegible o posterior al corte: «{}».", v.texto()))
            }
        }
    }
    fechas.sort();
    fechas.dedup();
    let previo = e.base_nacimiento.fecha().filter(|d| valido(*d, e.corte));
    let (nacimiento, mut h, procedencia) = match fechas[..] {
        [d] => {
            let nuevo = Valor::Fecha(d);
            let mut h = if previo == Some(d) {
                Resultado::conservar(e.base_nacimiento, H, "La fuente confirma el nacimiento registrado.")
            } else {
                Resultado::escribir(e.base_nacimiento, nuevo, H, format!("Nacimiento acreditado por la fuente: {}.", dmy(d)))
            };
            if let Some(p) = previo.filter(|p| *p != d) {
                h = h.con_alerta(format!("El nacimiento de la base ({}) difiere de la fuente ({}).", dmy(p), dmy(d)));
            }
            (d, h, "fuente")
        }
        [] => match previo {
            Some(p) => (p, Resultado::conservar(e.base_nacimiento, H, "La fuente no informa nacimiento."), "base (la fuente no lo informa)"),
            None => {
                let motivo = "No hay un nacimiento fiable en la fuente ni en la base.";
                return (Resultado::conservar(e.base_nacimiento, H, motivo), Resultado::conservar(e.base_edad, I, motivo));
            }
        },
        _ => {
            let lista = fechas.iter().map(|d| dmy(*d)).collect::<Vec<_>>().join(", ");
            return dudoso(format!("Las fuentes informan nacimientos distintos: {lista}."));
        }
    };
    h.propuesto = Valor::Fecha(nacimiento);
    let edad = cumplidos(nacimiento, e.corte).unwrap_or_default();
    let informada = if e.edad_informada.trim().is_empty() { "sin dato" } else { e.edad_informada.trim() };
    let motivo = format!(
        "Nacimiento {} ({procedencia}); corte {}; edad calculada {edad}; edad informada por la fuente: {informada}.",
        dmy(nacimiento),
        dmy(e.corte)
    );
    let nuevo = Valor::Numero(f64::from(edad));
    let mut i = if e.base_edad.texto().trim() == edad.to_string() {
        Resultado::conservar(e.base_edad, I, motivo)
    } else {
        Resultado::escribir(e.base_edad, nuevo.clone(), I, motivo)
    };
    i.propuesto = nuevo;
    if e.edad_informada.trim().parse::<i32>().is_ok_and(|x| x != edad) {
        i = i.con_alerta(format!("La edad informada ({informada}) difiere de la calculada al corte ({edad})."));
    }
    (h, i)
}
