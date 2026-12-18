//! Control de la entrega anterior (plan §6.3, «Segundo mes»). El formato lo escribe `salida::control`.

use super::plantilla::{es_hoja_catalogo, es_hoja_ordenes, rejilla, Auxiliar};
use super::waffle::ClaveIngreso;
use crate::reglas::orden::Tramite;
use crate::texto::normalizar;
use crate::valor::Valor;
use calamine::{open_workbook_auto, Reader};
use chrono::NaiveDate;
use std::collections::BTreeMap;
use std::path::Path;

pub const RESUMEN: &str = "Resumen";
pub const VINCULOS: &str = "Vínculos";
pub const INVENTARIO: &str = "Inventario órdenes";
pub const SIN_DESTINO: &str = "Campos sin destino";
pub const EQUIVALENCIAS: &str = "Equivalencias";

/// Datos de una fila entregada, para revalidar el vínculo el mes siguiente.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Identificadores {
    pub nombre: String,
    pub rut: String,
    pub rit: String,
    pub residencia: String,
}

#[derive(Clone, Debug)]
pub struct VinculoPrevio {
    pub clave: ClaveIngreso,
    pub ids: Identificadores,
}

#[derive(Clone, Debug)]
pub struct EntradaInventario {
    /// Sistema, tribunal, causa.
    pub causa: (String, String, String),
    pub persona: String,
    pub fecha: NaiveDate,
    /// `None`: verificado sin órdenes abiertas.
    pub orden: Option<Tramite>,
}

/// Valor que no tenía columna en la hoja de destino de un traslado.
#[derive(Clone, Debug, PartialEq)]
pub struct CampoSinDestino {
    pub ids: Identificadores,
    pub hoja_origen: String,
    pub columna: String,
    pub valor: Valor,
}

#[derive(Debug, Default)]
pub struct ControlPrevio {
    pub resumen: BTreeMap<String, String>,
    pub vinculos: Vec<VinculoPrevio>,
    pub inventario: Vec<EntradaInventario>,
    pub sin_destino: Vec<CampoSinDestino>,
    pub equivalencias: Vec<(String, String)>,
    pub ordenes: Option<Auxiliar>,
    pub catalogo: Option<Auxiliar>,
}

/// Lee pares `(variante, equivalente)` desde `equivalencias_residencias.csv` si existe junto a la base.
pub fn leer_equivalencias_archivo(carpeta_base: &Path) -> Vec<(String, String)> {
    let ruta = carpeta_base.join("equivalencias_residencias.csv");
    let Ok(contenido) = std::fs::read_to_string(&ruta) else {
        return Vec::new();
    };
    let contenido = contenido.strip_prefix('\u{feff}').unwrap_or(&contenido);
    let mut salida = Vec::new();
    for (idx, linea) in contenido.lines().enumerate() {
        let linea = linea.trim();
        if linea.is_empty() || linea.starts_with('#') {
            continue;
        }
        let sep = if linea.contains(';') { ';' } else { ',' };
        let partes: Vec<String> = linea
            .split(sep)
            .map(|p| p.trim().trim_matches('"').replace("\"\"", "\"").trim().to_owned())
            .collect();
        if partes.len() < 2 {
            continue;
        }
        let primera = normalizar(&partes[0]);
        if idx == 0 && matches!(primera.as_str(), "VARIANTE" | "ORIGEN") {
            continue;
        }
        if !partes[0].is_empty() && !partes[1].is_empty() {
            salida.push((partes[0].clone(), partes[1].clone()));
        }
    }
    salida
}

/// Agrega o actualiza un par `(variante, equivalente)` en `equivalencias_residencias.csv` junto a la base.
pub fn guardar_equivalencia_archivo(carpeta_base: &Path, variante: &str, equivalente: &str) -> Result<(), String> {
    let v = variante.trim();
    let e = equivalente.trim();
    if v.is_empty() || e.is_empty() {
        return Err("Debes indicar tanto la derivación origen como su residencia equivalente.".into());
    }
    let mut pares = leer_equivalencias_archivo(carpeta_base);
    let clave = crate::texto::residencia(v);
    if let Some((_, destino)) = pares.iter_mut().find(|(ov, _)| crate::texto::residencia(ov) == clave) {
        *destino = e.to_owned();
    } else {
        pares.push((v.to_owned(), e.to_owned()));
    }
    let mut contenido = String::from("variante;equivalente\n");
    for (pv, pe) in pares {
        let esc = |s: &str| {
            if s.contains(';') || s.contains('"') || s.contains('\n') {
                format!("\"{}\"", s.replace('"', "\"\""))
            } else {
                s.to_owned()
            }
        };
        contenido.push_str(&format!("{};{}\n", esc(&pv), esc(&pe)));
    }
    let ruta = carpeta_base.join("equivalencias_residencias.csv");
    std::fs::write(&ruta, contenido).map_err(|err| format!("No se pudo guardar {}: {err}", ruta.display()))
}

pub fn leer(ruta: &Path) -> Result<ControlPrevio, String> {
    let mut libro = open_workbook_auto(ruta).map_err(|e| format!("No se pudo abrir el control anterior: {e}"))?;
    let nombres = libro.sheet_names();
    let mut filas = |nombre: &str| -> Result<Vec<Vec<Valor>>, String> {
        libro.worksheet_range(nombre).map(|r| rejilla(&r)).map_err(|e| format!("Control anterior, hoja «{nombre}»: {e}"))
    };
    // Cada fila como encabezado normalizado → valor.
    let mut registros = |nombre: &str| -> Result<Vec<BTreeMap<String, Valor>>, String> {
        if !nombres.iter().any(|n| n == nombre) {
            return Err(format!("El archivo elegido como «Control Residencia anterior» no es un control de esta aplicación: falta la hoja «{nombre}». Ese campo es opcional y espera el Excel que exportó Residencia en el informe anterior, no la planilla base: quítalo con «Quitar» para continuar."));
        }
        let f = filas(nombre)?;
        let Some((encabezado, resto)) = f.split_first() else { return Ok(Vec::new()) };
        Ok(resto
            .iter()
            .map(|fila| {
                encabezado
                    .iter()
                    .enumerate()
                    .map(|(i, t)| (normalizar(&t.texto()), fila.get(i).cloned().unwrap_or_default()))
                    .collect()
            })
            .collect())
    };
    let texto = |r: &BTreeMap<String, Valor>, k: &str| r.get(&normalizar(k)).map(Valor::texto).unwrap_or_default();
    let ids = |r: &BTreeMap<String, Valor>| Identificadores {
        nombre: texto(r, "NOMBRE"),
        rut: texto(r, "RUT"),
        rit: texto(r, "RIT"),
        residencia: texto(r, "RESIDENCIA"),
    };
    let mut c = ControlPrevio::default();
    for r in registros(RESUMEN)? {
        c.resumen.insert(texto(&r, "CAMPO"), texto(&r, "VALOR"));
    }
    c.vinculos = registros(VINCULOS)?
        .iter()
        .map(|r| VinculoPrevio {
            clave: ClaveIngreso {
                sistema: texto(r, "SISTEMA"),
                tribunal: texto(r, "TRIBUNAL"),
                causa: texto(r, "CAUSA"),
                ingreso: texto(r, "INGRESO"),
            },
            ids: ids(r),
        })
        .collect();
    for r in registros(INVENTARIO)? {
        let fecha = |k: &str| r.get(&normalizar(k)).and_then(Valor::fecha);
        let Some(verificado) = fecha("FECHA INVENTARIO") else { continue };
        let orden = fecha("FECHA ORDEN").map(|f| Tramite {
            fecha: f,
            folio: texto(&r, "FOLIO"),
            descripcion: texto(&r, "DESCRIPCIÓN"),
            referencia: texto(&r, "REFERENCIA"),
            fuente: format!("inventario del control anterior ({})", verificado.format("%d-%m-%Y")),
        });
        c.inventario.push(EntradaInventario {
            causa: (texto(&r, "SISTEMA"), texto(&r, "TRIBUNAL"), texto(&r, "CAUSA")),
            persona: texto(&r, "PERSONA"),
            fecha: verificado,
            orden,
        });
    }
    c.sin_destino = registros(SIN_DESTINO)?
        .iter()
        .map(|r| CampoSinDestino {
            ids: ids(r),
            hoja_origen: texto(r, "HOJA ORIGEN"),
            columna: texto(r, "COLUMNA"),
            valor: r.get("VALOR").cloned().unwrap_or_default(),
        })
        .collect();
    if nombres.iter().any(|n| n == EQUIVALENCIAS) {
        for r in registros(EQUIVALENCIAS)? {
            let origen = normalizar(&texto(&r, "ORIGEN"));
            if origen == "INTEGRADA" {
                continue;
            }
            let variante = texto(&r, "VARIANTE");
            let equivalente = texto(&r, "RESIDENCIA EQUIVALENTE");
            if !variante.is_empty() && !equivalente.is_empty() {
                c.equivalencias.push((variante, equivalente));
            }
        }
    }
    let mut auxiliar = |es: fn(&str) -> bool| -> Result<Option<Auxiliar>, String> {
        let Some(nombre) = nombres.iter().find(|n| es(n) && *n != INVENTARIO) else { return Ok(None) };
        Ok(Some(Auxiliar { nombre: nombre.clone(), filas: filas(nombre)? }))
    };
    c.ordenes = auxiliar(es_hoja_ordenes)?;
    c.catalogo = auxiliar(es_hoja_catalogo)?;
    Ok(c)
}
