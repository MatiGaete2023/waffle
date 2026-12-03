//! Utilidades de prueba: libros base mínimos y exportaciones del circuito anterior.

#![allow(dead_code)]

use rust_xlsxwriter::Workbook;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static TEMPORAL_ID: AtomicU64 = AtomicU64::new(0);

pub fn dato(nombre: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/datos").join(nombre)
}

pub fn temporal(nombre: &str) -> PathBuf {
    let id = TEMPORAL_ID.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("residencia_{nombre}_{}_{}", std::process::id(), id));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

pub fn libro(ruta: &Path, hojas: &[(&str, Vec<Vec<&str>>)]) {
    let mut l = Workbook::new();
    for (nombre, filas) in hojas {
        let h = l.add_worksheet();
        h.set_name(*nombre).unwrap();
        for (r, fila) in filas.iter().enumerate() {
            for (c, v) in fila.iter().enumerate().filter(|(_, v)| !v.is_empty()) {
                h.write_string(r as u32, c as u16, *v).unwrap();
            }
        }
    }
    l.save(ruta).unwrap();
}

pub const BASE: [&str; 12] = [
    "NOMBRE NNA", "RUT NNA", "RIT CAUSA", "TRIBUNAL COMPETENTE", "NOMBRE RESIDENCIA", "FECHA NACIMIENTO", "EDAD",
    "ORDEN DE BÚSQUEDA", "FECHA FICHA INDIVIDUAL", "MEDIDA AMBULATORIA", "ÚLTIMA REVISIÓN CSMP", "JURISDICCIÓN",
];

/// Fila base: nombre, RUT, RIT y residencia en un tribunal ficticio.
pub fn fila(nombre: &'static str, rut: &'static str, rit: &'static str, residencia: &'static str) -> Vec<&'static str> {
    vec![nombre, rut, rit, "Juzgado de Concepción", residencia, "", "", "NO", "", "NO", "", ""]
}

/// Base con catálogo de las residencias indicadas.
pub fn base(ruta: &Path, cumplimiento: Vec<Vec<&'static str>>, espera: Vec<Vec<&'static str>>, residencias: &[&'static str]) {
    let hoja = |filas: Vec<Vec<&'static str>>| [vec![BASE.to_vec()], filas].concat();
    let mut catalogo = vec![vec!["NOMBRE RESIDENCIA", "CÓDIGO MEJOR NIÑEZ", "TIPO RESIDENCIA"]];
    catalogo.extend(residencias.iter().map(|r| vec![*r, "000009", "RESIDENCIA"]));
    libro(
        ruta,
        &[
            ("CUMPLIMIENTO", hoja(cumplimiento)),
            ("ESPERA", hoja(espera)),
            ("RES-CUPOS-M.EDAD-EMB. PEND", catalogo),
        ],
    );
}

const COMUNES: [&str; 17] = [
    "RIT", "TRIBUNAL", "RUT", "NOMBRE", "NACIONALIDAD / PAÍS", "TIPO", "SEXO", "DERIVACIÓN", "CURADOR",
    "FEC. RESOLUCIÓN", "80 BIS", "FEC. NACIMIENTO", "EDAD", "FEC. ACT. F. INDIVIDUAL", "FEC. ACT. F. AMBULATORIA",
    "FEC. ACT. F. FAE/FAS", "FEC. OÍDO",
];

/// Registro de exportación: nombre, RUT, derivación, nacimiento, ficha individual.
pub type Exportado = [&'static str; 5];

fn hoja_exportacion(extra: [&'static str; 4], filas: &[Exportado]) -> Vec<Vec<&'static str>> {
    let mut hoja = vec![[&COMUNES[..], &extra[..]].concat()];
    for [nombre, rut, derivacion, nacimiento, ficha] in filas {
        let mut f = vec![""; 21];
        (f[0], f[1], f[2], f[3]) = ("P-1-2099", "Juzgado de Concepción", rut, nombre);
        (f[7], f[11], f[13]) = (derivacion, nacimiento, ficha);
        hoja.push(f);
    }
    hoja
}

pub fn consolidado(ruta: &Path, cumplimiento: &[Exportado], espera: &[Exportado]) {
    libro(
        ruta,
        &[
            ("Espera", hoja_exportacion(["T ESPERA", "REVISIÓN", "DURACIÓN", "PROXS. AUDS."], espera)),
            (
                "Cumplimiento",
                hoja_exportacion(
                    ["FEC. INGRESO EFECTIVO", "FEC. EGRESO PROYECTADO", "DÍAS DE CUMPLIMIENTO", "DÍAS PARA EGRESAR"],
                    cumplimiento,
                ),
            ),
        ],
    );
}
