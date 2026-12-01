//! Valor de una celda, independiente de Excel.

use chrono::NaiveDate;

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Valor {
    #[default]
    Vacio,
    Texto(String),
    Numero(f64),
    Fecha(NaiveDate),
}

impl Valor {
    /// Texto visible: fechas en `DD-MM-AAAA` y enteros sin decimales.
    pub fn texto(&self) -> String {
        match self {
            Valor::Vacio => String::new(),
            Valor::Texto(s) => s.clone(),
            Valor::Numero(n) if n.fract() == 0.0 && n.abs() < 1e15 => format!("{}", *n as i64),
            Valor::Numero(n) => n.to_string(),
            Valor::Fecha(d) => d.format("%d-%m-%Y").to_string(),
        }
    }

    pub fn es_vacio(&self) -> bool {
        self.texto().trim().is_empty()
    }

    /// Fecha civil de la celda: fecha, serial de Excel o texto en los formatos admitidos.
    pub fn fecha(&self) -> Option<NaiveDate> {
        match self {
            Valor::Fecha(d) => Some(*d),
            Valor::Numero(n) if (1.0..=100_000.0).contains(n) => {
                NaiveDate::from_ymd_opt(1899, 12, 30)?.checked_add_days(chrono::Days::new(*n as u64))
            }
            Valor::Texto(s) => crate::texto::fecha(s),
            _ => None,
        }
    }

    pub fn de_celda(c: &calamine::Data) -> Valor {
        use calamine::Data;
        match c {
            Data::Empty => Valor::Vacio,
            Data::String(s) => Valor::Texto(s.clone()),
            Data::Float(n) => Valor::Numero(*n),
            Data::Int(n) => Valor::Numero(*n as f64),
            // calamine ya aplica el sistema de fechas del libro (1900 o 1904).
            Data::DateTime(d) => d.as_datetime().map_or(Valor::Vacio, |d| Valor::Fecha(d.date())),
            Data::DateTimeIso(s) => crate::texto::fecha(s).map_or_else(|| Valor::Texto(s.clone()), Valor::Fecha),
            otro => Valor::Texto(otro.to_string()),
        }
    }
}
