//! Lectores de las entradas del informe (plan §4.1).

pub mod control;
pub mod legado;
pub mod plantilla;
pub mod waffle;

use crate::valor::Valor;
use plantilla::Estado;
use std::collections::BTreeMap;
use waffle::ClaveIngreso;

/// Un registro residencial de cualquier fuente (paquete Waffle o exportación Excel).
#[derive(Clone, Debug, PartialEq)]
pub struct Registro {
    pub estado: Estado,
    /// Solo en paquetes con identidad verificada.
    pub clave: Option<ClaveIngreso>,
    pub persona: String,
    /// Encabezado normalizado → valor. Un encabezado ausente significa que la fuente no trae la columna.
    pub datos: BTreeMap<String, Valor>,
    /// Referencias legibles de la fuente (archivo, consulta y fila).
    pub origen: Vec<String>,
}

impl Registro {
    /// Primer encabezado con valor entre los alias; `None` si la fuente no trae ninguno.
    pub fn dato(&self, alias: &[&str]) -> Option<&Valor> {
        let presentes: Vec<&Valor> = alias.iter().filter_map(|a| self.datos.get(&crate::texto::normalizar(a))).collect();
        presentes.iter().find(|v| !v.es_vacio()).or_else(|| presentes.first()).copied()
    }

    pub fn texto(&self, alias: &[&str]) -> String {
        self.dato(alias).map_or(String::new(), |v| v.texto().trim().to_owned())
    }

    pub fn nombre(&self) -> String {
        self.texto(&["NOMBRE", "NOMBRE NNA"])
    }

    pub fn rut(&self) -> String {
        self.texto(&["RUT", "RUT NNA"])
    }

    pub fn rit(&self) -> String {
        self.texto(&["RIT", "RIT CAUSA"])
    }

    pub fn tribunal(&self) -> String {
        self.texto(&["TRIBUNAL", "TRIBUNAL COMPETENTE"])
    }

    pub fn derivacion(&self) -> String {
        self.texto(&["DERIVACIÓN", "PROGRAMA", "NOMBRE CENTRO"])
    }

    /// Etiqueta para la hoja de control.
    pub fn etiqueta(&self) -> String {
        format!("{} · {} · {} · {}", self.estado.titulo(), self.rit(), self.nombre(), self.derivacion())
    }
}
