//! Detección determinista de posibles identidades repetidas entre las filas finales
//! de `CUMPLIMIENTO` y `ESPERA` (prioridad: `RUT + NOMBRE` → `MISMO RUT` → `MISMO NOMBRE`,
//! sin emitir grupos redundantes).

use crate::corrida::{Corrida, FilaSalida};
use crate::entrada::plantilla::{Columna, Estado};
use crate::texto::{nombre, rut_utilizable};
use crate::valor::Valor;
use std::collections::{BTreeMap, BTreeSet};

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

fn campo(f: &FilaSalida, c: Columna) -> String {
    f.valores.get(&c).map(Valor::texto).unwrap_or_default()
}

fn prioridad_alcance(alcance: &str) -> u8 {
    match alcance {
        "CUMPLIMIENTO Y ESPERA" => 0,
        "SOLO CUMPLIMIENTO" => 1,
        _ => 2,
    }
}

fn prioridad_criterio(criterio: &str) -> u8 {
    match criterio {
        "RUT + NOMBRE" => 0,
        "MISMO RUT" => 1,
        _ => 2,
    }
}

fn alcance_de(items: &[&FilaSalida]) -> &'static str {
    let cump = items.iter().filter(|f| f.estado == Estado::Cumplimiento).count();
    let espera = items.len() - cump;
    match (cump > 0, espera > 0) {
        (true, true) => "CUMPLIMIENTO Y ESPERA",
        (true, false) => "SOLO CUMPLIMIENTO",
        _ => "SOLO ESPERA",
    }
}

fn observacion_de(criterio: &str, alcance: &str) -> String {
    match (criterio, alcance) {
        (_, "CUMPLIMIENTO Y ESPERA") => {
            format!("Prioridad crítica ({criterio}): figura simultáneamente en Cumplimiento y Espera.")
        }
        ("RUT + NOMBRE", _) => "Mismo RUT y mismo nombre normalizado; revisar posible ingreso duplicado.".into(),
        ("MISMO RUT", _) => "Mismo RUT con distinto nombre; verificar digitación de RUT o nombre.".into(),
        _ => "Mismo nombre normalizado sin coincidencia plena de RUT; verificar homónimo o RUT 0-0.".into(),
    }
}

/// Detecta grupos de duplicados sobre las filas finales de `CUMPLIMIENTO` y `ESPERA`.
pub fn detectar(c: &Corrida) -> Vec<FilaDuplicado> {
    let filas: Vec<&FilaSalida> = c
        .filas
        .iter()
        .filter(|f| matches!(f.estado, Estado::Cumplimiento | Estado::Espera))
        .collect();
    let ruts: Vec<String> = filas.iter().map(|f| rut_utilizable(&campo(f, Columna::Rut))).collect();
    let nombres: Vec<String> = filas.iter().map(|f| nombre(&campo(f, Columna::Nombre))).collect();

    let mut por_rut: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    let mut por_nombre: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for i in 0..filas.len() {
        if !ruts[i].is_empty() {
            por_rut.entry(ruts[i].as_str()).or_default().push(i);
        }
        if nombres[i].split_whitespace().count() >= 2 {
            por_nombre.entry(nombres[i].as_str()).or_default().push(i);
        }
    }

    // (criterio, alcance, indices)
    let mut candidatos: Vec<(&'static str, &'static str, Vec<usize>)> = Vec::new();
    let mut conjuntos_rut: Vec<BTreeSet<usize>> = Vec::new();

    // 1. Grupos por RUT utilizable (`RUT + NOMBRE` o `MISMO RUT`).
    for indices in por_rut.into_values() {
        if indices.len() < 2 {
            continue;
        }
        let items: Vec<&FilaSalida> = indices.iter().map(|&i| filas[i]).collect();
        let primer_nom = &nombres[indices[0]];
        let mismo_nombre = !primer_nom.is_empty() && indices.iter().all(|&i| &nombres[i] == primer_nom);
        let criterio = if mismo_nombre { "RUT + NOMBRE" } else { "MISMO RUT" };
        let alcance = alcance_de(&items);
        conjuntos_rut.push(indices.iter().copied().collect());
        candidatos.push((criterio, alcance, indices));
    }

    // 2. Grupos por `MISMO NOMBRE` (solo si aporta al menos una fila sin RUT o con RUT distinto
    //    que no esté ya contenida íntegramente en un mismo grupo de RUT).
    for indices in por_nombre.into_values() {
        if indices.len() < 2 {
            continue;
        }
        let conjunto: BTreeSet<usize> = indices.iter().copied().collect();
        if conjuntos_rut.iter().any(|g| conjunto.is_subset(g)) {
            continue;
        }
        let items: Vec<&FilaSalida> = indices.iter().map(|&i| filas[i]).collect();
        let alcance = alcance_de(&items);
        candidatos.push(("MISMO NOMBRE", alcance, indices));
    }

    // Orden determinista: alcance crítico primero, luego criterio, luego primera ubicación.
    candidatos.sort_by(|a, b| {
        prioridad_alcance(a.1)
            .cmp(&prioridad_alcance(b.1))
            .then_with(|| prioridad_criterio(a.0).cmp(&prioridad_criterio(b.0)))
            .then_with(|| {
                let fa = filas[a.2[0]];
                let fb = filas[b.2[0]];
                (fa.estado, fa.fila).cmp(&(fb.estado, fb.fila))
            })
    });

    let mut salida = Vec::new();
    for (nro_grupo, (criterio, alcance, mut indices)) in candidatos.into_iter().enumerate() {
        indices.sort_by_key(|&i| (filas[i].estado, filas[i].fila));
        let grupo_id = format!("DUP-{:04}", nro_grupo + 1);
        let observacion = observacion_de(criterio, alcance);
        for i in indices {
            let f = filas[i];
            salida.push(FilaDuplicado {
                grupo_id: grupo_id.clone(),
                criterio,
                alcance: alcance.to_string(),
                hoja: f.estado.titulo().to_string(),
                fila: f.fila,
                tribunal: campo(f, Columna::Tribunal),
                rit: campo(f, Columna::Rit),
                rut: campo(f, Columna::Rut),
                nombre: campo(f, Columna::Nombre),
                residencia: campo(f, Columna::Residencia),
                clave: f
                    .clave
                    .as_ref()
                    .map(|k| format!("{}/{}/{}/{}", k.sistema, k.tribunal, k.causa, k.ingreso))
                    .unwrap_or_default(),
                observacion: observacion.clone(),
            });
        }
    }
    salida
}

/// Devuelve `(grupos_distintos, filas_unicas_involucradas)`.
pub fn resumen(filas: &[FilaDuplicado]) -> (usize, usize) {
    let grupos: BTreeSet<&str> = filas.iter().map(|d| d.grupo_id.as_str()).collect();
    let ubicaciones: BTreeSet<(&str, u32)> = filas.iter().map(|d| (d.hoja.as_str(), d.fila)).collect();
    (grupos.len(), ubicaciones.len())
}
