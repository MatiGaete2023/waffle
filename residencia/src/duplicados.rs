//! Detección determinista de posibles identidades repetidas entre las filas finales.
use crate::corrida::{Corrida, FilaSalida};
use crate::entrada::plantilla::{Columna, Estado};
use crate::texto::{nombre, rut_utilizable};
use crate::valor::Valor;
use std::collections::BTreeMap;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilaDuplicado {
    pub grupo_id: String,
    pub criterio: &'static str,
    pub alcance: String,
    pub hoja: String,
    pub fila: u32,
    pub tribunal: String,
    pub rit: String,
    pub rut: String,
    pub nombre: String,
    pub residencia: String,
    pub clave: String,
    pub observacion: String,
}

fn campo(f: &FilaSalida, c: Columna) -> String { f.valores.get(&c).map(Valor::texto).unwrap_or_default() }

pub fn detectar(c: &Corrida) -> Vec<FilaDuplicado> {
    let filas: Vec<_> = c.filas.iter().filter(|f| matches!(f.estado, Estado::Cumplimiento | Estado::Espera)).collect();
    let mut grupos: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, f) in filas.iter().enumerate() {
        let rut = rut_utilizable(&campo(f, Columna::Rut));
        let nom = nombre(&campo(f, Columna::Nombre));
        if !rut.is_empty() { grupos.entry(format!("R:{rut}")).or_default().push(i); }
        if nom.split_whitespace().count() >= 2 { grupos.entry(format!("N:{nom}")).or_default().push(i); }
    }
    let mut salida = Vec::new();
    for (key, indices) in grupos {
        let mut unicos = indices;
        unicos.sort_unstable(); unicos.dedup();
        if unicos.len() < 2 { continue; }
        let items: Vec<_> = unicos.iter().map(|&i| filas[i]).collect();
        let ruts: Vec<_> = items.iter().map(|f| rut_utilizable(&campo(f, Columna::Rut))).collect();
        let nombres: Vec<_> = items.iter().map(|f| nombre(&campo(f, Columna::Nombre))).collect();
        let criterio = if !ruts[0].is_empty() && nombres.iter().all(|n| n == &nombres[0]) { "RUT + NOMBRE" }
            else if key.starts_with("R:") { "MISMO RUT" } else { "MISMO NOMBRE" };
        let cump = items.iter().filter(|f| f.estado == Estado::Cumplimiento).count();
        let espera = items.len() - cump;
        let alcance = match (cump > 0, espera > 0) { (true,true) => "CUMPLIMIENTO Y ESPERA", (true,false) => "SOLO CUMPLIMIENTO", _ => "SOLO ESPERA" }.to_string();
        let grupo_id = format!("DUP-{:04}", salida.len()+1);
        for f in items {
            salida.push(FilaDuplicado { grupo_id: grupo_id.clone(), criterio, alcance: alcance.clone(), hoja: f.estado.titulo().into(), fila: f.fila,
                tribunal: campo(f, Columna::Tribunal), rit: campo(f, Columna::Rit), rut: campo(f, Columna::Rut), nombre: campo(f, Columna::Nombre),
                residencia: campo(f, Columna::Residencia), clave: f.clave.as_ref().map(|k| format!("{}/{}/{}/{}",k.sistema,k.tribunal,k.causa,k.ingreso)).unwrap_or_default(), observacion: "Revisar identidad y posible duplicación".into() });
        }
    }
    salida
}
