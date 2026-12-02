//! Actualización híbrida (5C) de la pestaña `NNA con Orden de Busqueda` a partir de las filas finales y análisis de Q.

use crate::catalogo::Catalogo;
use crate::corrida::FilaSalida;
use crate::entrada::plantilla::{Auxiliar, Columna};
use crate::entrada::waffle::ClaveIngreso;
use crate::evidencia::Causa;
use crate::reglas::orden;
use crate::texto::{self, normalizar};
use crate::valor::Valor;
use chrono::NaiveDate;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum ColOrden {
    Numero,
    Jurisdiccion,
    Tribunal,
    Nombre,
    Rut,
    Edad,
    Sexo,
    RitP,
    RitX,
    Residencia,
    Codigo,
    FechaInicial,
    FechaReiteracion,
    QuienDiligencia,
    PideCuenta,
    FechaPideCuenta,
    Causal,
    Estado,
    FechaTermino,
    Observaciones,
}

impl ColOrden {
    fn reconocer(titulo: &str) -> Option<Self> {
        let n = normalizar(titulo);
        let s = n.as_str();
        Some(match s {
            "N" | "NRO" | "NUMERO" | "NUM" | "N CORRELATIVO" => Self::Numero,
            "JURISDICCION" => Self::Jurisdiccion,
            "TRIBUNAL" | "TRIBUNAL COMPETENTE" => Self::Tribunal,
            "NOMBRE NNA" | "NOMBRE" | "NOMBRE DEL NNA" | "NOMBRE COMPLETO" | "NOMBRE COMPLETO NNA" => Self::Nombre,
            "RUT NNA" | "RUT" | "RUT DEL NNA" => Self::Rut,
            "EDAD" | "EDAD NNA" => Self::Edad,
            "SEXO" => Self::Sexo,
            "RIT P" | "RIT CAUSA P" => Self::RitP,
            "RIT X" | "RIT CAUSA X" => Self::RitX,
            "NOMBRE RESIDENCIA" | "RESIDENCIA" => Self::Residencia,
            "CODIGO MEJOR NINEZ" | "CODIGO" => Self::Codigo,
            "FECHA INICIAL" => Self::FechaInicial,
            "FECHA REITERACION" => Self::FechaReiteracion,
            "QUIEN DILIGENCIA" => Self::QuienDiligencia,
            "PIDE CUENTA" => Self::PideCuenta,
            "FECHA PIDE CUENTA" => Self::FechaPideCuenta,
            "CAUSAL" => Self::Causal,
            "ESTADO" => Self::Estado,
            "FECHA TERMINO" => Self::FechaTermino,
            "OBSERVACIONES" => Self::Observaciones,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug)]
struct ResumenOrden {
    jurisdiccion: String,
    tribunal: String,
    nombre: String,
    rut: String,
    edad: Option<f64>,
    sexo: String,
    rit_p: String,
    rit_x: String,
    /// Residencias asociadas al NNA en el operativo: (nombre, código).
    residencias: Vec<(String, String)>,
    fecha_inicial: Option<NaiveDate>,
    fecha_reiteracion: Option<NaiveDate>,
    pide_cuenta: Option<NaiveDate>,
    estado: String,
    fecha_termino: Option<NaiveDate>,
    agregar_si_falta: bool,
}

fn separar_rit(rit: &str) -> (String, String) {
    let trimmed = rit.trim();
    let n = normalizar(trimmed);
    if n.starts_with("P ") || n == "P" {
        (trimmed.to_owned(), String::new())
    } else if n.starts_with("X ") || n == "X" {
        (String::new(), trimmed.to_owned())
    } else {
        (String::new(), String::new())
    }
}

fn texto_col(fila: &FilaSalida, c: Columna) -> String {
    fila.valores.get(&c).map(|v| v.texto().trim().to_owned()).unwrap_or_default()
}

fn edad_al_corte(fila: &FilaSalida, corte: NaiveDate) -> Option<f64> {
    if let Some(Valor::Numero(n)) = fila.valores.get(&Columna::Edad) {
        return Some(*n);
    }
    if let Ok(n) = texto_col(fila, Columna::Edad).parse::<f64>() {
        return Some(n);
    }
    fila.valores
        .get(&Columna::Nacimiento)
        .and_then(Valor::fecha)
        .and_then(|n| crate::reglas::edad::cumplidos(n, corte))
        .map(f64::from)
}

pub fn actualizar(
    auxiliar: &Auxiliar,
    filas: &[FilaSalida],
    por_ingreso: &BTreeMap<ClaveIngreso, String>,
    analisis: &BTreeMap<Causa, Option<(orden::Contexto, orden::Analisis)>>,
    catalogo: &Catalogo,
    corte: NaiveDate,
) -> Auxiliar {
    let mut salida = auxiliar.clone();
    if salida.filas.is_empty() {
        return salida;
    }
    let mapear = |fila: &Vec<Valor>| {
        let mut cols = BTreeMap::new();
        for (i, v) in fila.iter().enumerate() {
            if let Some(c) = ColOrden::reconocer(&v.texto()) {
                cols.entry(c).or_insert(i);
            }
        }
        cols
    };
    let Some(enc_idx) = salida
        .filas
        .iter()
        .take(10)
        .position(|f| mapear(f).len() >= 2)
        .or_else(|| (!mapear(&salida.filas[0]).is_empty()).then_some(0))
    else {
        return salida;
    };
    let cols = mapear(&salida.filas[enc_idx]);
    if !cols.contains_key(&ColOrden::Nombre) && !cols.contains_key(&ColOrden::Rut) {
        return salida;
    }
    let ancho = salida.filas[enc_idx].len();

    // Agrupar filas finales por (causa, persona_id) o clave sintética por fila sin vínculo.
    let mut grupos: BTreeMap<(Option<Causa>, String), Vec<&FilaSalida>> = BTreeMap::new();
    for f in filas {
        let causa = f.clave.as_ref().map(|k| (k.sistema.clone(), k.tribunal.clone(), k.causa.clone()));
        let persona = f
            .clave
            .as_ref()
            .and_then(|k| por_ingreso.get(k))
            .filter(|p| !p.is_empty())
            .cloned()
            .unwrap_or_else(|| format!("fila:{:?}:{}", f.estado, f.fila));
        grupos.entry((causa, persona)).or_default().push(f);
    }

    let mut resumenes: Vec<ResumenOrden> = Vec::new();
    for ((causa, persona), grupo) in grupos {
        let tiene_si = grupo
            .iter()
            .any(|f| f.valores.get(&Columna::Orden).is_some_and(|v| normalizar(&v.texto()) == "SI"));
        let mut ordenes_nna: Vec<&orden::Analizada> = causa
            .as_ref()
            .and_then(|c| analisis.get(c))
            .and_then(|opt| opt.as_ref())
            .map(|(_, a)| {
                a.ordenes
                    .iter()
                    .filter(|o| o.persona.as_deref() == Some(persona.as_str()))
                    .collect()
            })
            .unwrap_or_default();
        if !tiene_si && ordenes_nna.is_empty() {
            continue;
        }
        ordenes_nna.sort_by_key(|o| (o.orden.fecha, o.orden.folio.trim().parse::<u64>().ok()));
        let primera = grupo[0];
        let mut rit_p = String::new();
        let mut rit_x = String::new();
        for f in &grupo {
            let (p, x) = separar_rit(&texto_col(f, Columna::Rit));
            if rit_p.is_empty() && !p.is_empty() {
                rit_p = p;
            }
            if rit_x.is_empty() && !x.is_empty() {
                rit_x = x;
            }
            let rit_a = texto_col(f, Columna::RitA);
            let (ap, ax) = separar_rit(&rit_a);
            if rit_p.is_empty() && !ap.is_empty() {
                rit_p = ap;
            }
            if rit_x.is_empty() && !ax.is_empty() {
                rit_x = ax;
            }
        }
        let residencias: Vec<(String, String)> = grupo
            .iter()
            .map(|f| (texto_col(f, Columna::Residencia), texto_col(f, Columna::Codigo)))
            .filter(|(r, _)| !r.is_empty())
            .collect();

        let fecha_inicial = ordenes_nna.first().map(|o| o.orden.fecha);
        let fecha_reiteracion = (ordenes_nna.len() > 1).then(|| ordenes_nna.last().map(|o| o.orden.fecha)).flatten();
        let pide_cuenta = ordenes_nna.iter().flat_map(|o| o.pide_cuenta.iter().map(|t| t.fecha)).max();
        let tiene_abierta = ordenes_nna.iter().any(|o| matches!(o.estado, orden::Estado::Abierta));
        let tiene_duda = ordenes_nna
            .iter()
            .any(|o| matches!(o.estado, orden::Estado::Propuesta { .. } | orden::Estado::Conflicto { .. }));
        let todas_cerradas = !ordenes_nna.is_empty() && ordenes_nna.iter().all(|o| matches!(o.estado, orden::Estado::Cerrada { .. }));
        let estado = if tiene_abierta || (tiene_si && ordenes_nna.is_empty()) {
            "VIGENTE".to_owned()
        } else if tiene_duda {
            "POR REVISAR".to_owned()
        } else if todas_cerradas {
            "CERRADA".to_owned()
        } else if tiene_si {
            "VIGENTE".to_owned()
        } else {
            String::new()
        };
        let fecha_termino = if todas_cerradas {
            ordenes_nna
                .iter()
                .filter_map(|o| match &o.estado {
                    orden::Estado::Cerrada { cierre, .. } => Some(cierre.fecha),
                    _ => None,
                })
                .max()
        } else {
            None
        };
        let agregar_si_falta = tiene_si || !todas_cerradas;
        let rut = texto_col(primera, Columna::Rut);
        let rut = if texto::rut_utilizable(&rut).is_empty() { "0-0".to_owned() } else { rut };
        resumenes.push(ResumenOrden {
            jurisdiccion: texto_col(primera, Columna::Jurisdiccion),
            tribunal: texto_col(primera, Columna::Tribunal),
            nombre: texto::sin_parentesis(&texto_col(primera, Columna::Nombre)),
            rut,
            edad: edad_al_corte(primera, corte),
            sexo: texto_col(primera, Columna::Sexo),
            rit_p,
            rit_x,
            residencias,
            fecha_inicial,
            fecha_reiteracion,
            pide_cuenta,
            estado,
            fecha_termino,
            agregar_si_falta,
        });
    }

    let celda_str = |fila: &[Valor], col: ColOrden| -> String {
        cols.get(&col)
            .and_then(|&j| fila.get(j))
            .map(|v| v.texto().trim().to_owned())
            .unwrap_or_default()
    };
    let es_vacio = |fila: &[Valor], col: ColOrden| -> bool {
        cols.get(&col).and_then(|&j| fila.get(j)).is_none_or(Valor::es_vacio)
    };
    let fijar = |fila: &mut Vec<Valor>, col: ColOrden, valor: Valor| {
        if let Some(&j) = cols.get(&col) {
            if fila.len() <= j {
                fila.resize(j + 1, Valor::Vacio);
            }
            fila[j] = valor;
        }
    };
    let completar_si_vacio = |fila: &mut Vec<Valor>, col: ColOrden, valor: Valor| {
        if !valor.es_vacio() && es_vacio(fila, col) {
            fijar(fila, col, valor);
        }
    };

    let mut filas_usadas = vec![false; salida.filas.len()];
    let mut max_num: u64 = 0;
    for (idx, fila) in salida.filas.iter().enumerate() {
        if idx <= enc_idx {
            continue;
        }
        if let Ok(n) = celda_str(fila, ColOrden::Numero).parse::<u64>() {
            max_num = max_num.max(n);
        } else if !fila.iter().all(Valor::es_vacio) {
            max_num += 1;
        }
    }

    for res in &resumenes {
        let rut_res = texto::rut_utilizable(&res.rut);
        let nom_res = texto::nombre(&res.nombre);
        let ritp_res = normalizar(&res.rit_p);
        let ritx_res = normalizar(&res.rit_x);
        let sin_contradiccion_rit = |fila: &[Valor]| {
            let fp = normalizar(&celda_str(fila, ColOrden::RitP));
            let fx = normalizar(&celda_str(fila, ColOrden::RitX));
            let ok_p = fp.is_empty() || ritp_res.is_empty() || fp == ritp_res;
            let ok_x = fx.is_empty() || ritx_res.is_empty() || fx == ritx_res;
            ok_p && ok_x
        };
        let coincide_rit = |fila: &[Valor]| {
            let fp = normalizar(&celda_str(fila, ColOrden::RitP));
            let fx = normalizar(&celda_str(fila, ColOrden::RitX));
            (!ritp_res.is_empty() && fp == ritp_res) || (!ritx_res.is_empty() && fx == ritx_res)
        };

        let mut candidata: Option<usize> = None;
        // 1. RUT utilizable igual sin contradicción de RIT.
        if !rut_res.is_empty() {
            let mut m: Vec<usize> = (enc_idx + 1..salida.filas.len())
                .filter(|&i| !filas_usadas[i] && texto::rut_utilizable(&celda_str(&salida.filas[i], ColOrden::Rut)) == rut_res && sin_contradiccion_rit(&salida.filas[i]))
                .collect();
            if m.len() > 1 {
                let con_rit: Vec<usize> = m.iter().copied().filter(|&i| coincide_rit(&salida.filas[i])).collect();
                if !con_rit.is_empty() {
                    m = con_rit;
                }
            }
            if let [unica] = m[..] {
                candidata = Some(unica);
            }
        }
        // 2. Nombre normalizado + RIT P o X igual.
        if candidata.is_none() && !nom_res.is_empty() {
            let m: Vec<usize> = (enc_idx + 1..salida.filas.len())
                .filter(|&i| !filas_usadas[i] && texto::nombre(&celda_str(&salida.filas[i], ColOrden::Nombre)) == nom_res && coincide_rit(&salida.filas[i]))
                .collect();
            if let [unica] = m[..] {
                candidata = Some(unica);
            }
        }

        if let Some(i) = candidata {
            filas_usadas[i] = true;
            let fila = &mut salida.filas[i];
            // Actualizar campos objetivos derivados.
            if let Some(e) = res.edad {
                fijar(fila, ColOrden::Edad, Valor::Numero(e));
            }
            let res_actual = celda_str(fila, ColOrden::Residencia);
            let elegida = res
                .residencias
                .iter()
                .find(|(r, _)| catalogo.clave_canonica(r) == catalogo.clave_canonica(&res_actual))
                .or_else(|| res.residencias.first());
            if let Some((nom_residencia, cod_residencia)) = elegida {
                if res.residencias.len() == 1 || es_vacio(fila, ColOrden::Residencia) {
                    fijar(fila, ColOrden::Residencia, Valor::Texto(nom_residencia.clone()));
                }
                if !cod_residencia.is_empty() {
                    fijar(fila, ColOrden::Codigo, Valor::Texto(cod_residencia.clone()));
                }
            }
            if !res.rit_p.is_empty() {
                completar_si_vacio(fila, ColOrden::RitP, Valor::Texto(res.rit_p.clone()));
            }
            if !res.rit_x.is_empty() {
                completar_si_vacio(fila, ColOrden::RitX, Valor::Texto(res.rit_x.clone()));
            }
            if let Some(fecha_pc) = res.pide_cuenta {
                fijar(fila, ColOrden::PideCuenta, Valor::Texto("SI".into()));
                let previa_pc = cols.get(&ColOrden::FechaPideCuenta).and_then(|&j| fila.get(j)).and_then(Valor::fecha);
                if previa_pc.is_none_or(|p| fecha_pc > p) {
                    fijar(fila, ColOrden::FechaPideCuenta, Valor::Fecha(fecha_pc));
                }
            }
            if let Some(fecha_reit) = res.fecha_reiteracion {
                let previa_reit = cols.get(&ColOrden::FechaReiteracion).and_then(|&j| fila.get(j)).and_then(Valor::fecha);
                if previa_reit.is_none_or(|p| fecha_reit > p) {
                    fijar(fila, ColOrden::FechaReiteracion, Valor::Fecha(fecha_reit));
                }
            }
            // Completar solo si estaban vacíos: identificación faltante y campos sensibles (fecha inicial, estado, término).
            completar_si_vacio(fila, ColOrden::Jurisdiccion, Valor::Texto(res.jurisdiccion.clone()));
            completar_si_vacio(fila, ColOrden::Tribunal, Valor::Texto(res.tribunal.clone()));
            completar_si_vacio(fila, ColOrden::Nombre, Valor::Texto(res.nombre.clone()));
            completar_si_vacio(fila, ColOrden::Rut, Valor::Texto(res.rut.clone()));
            completar_si_vacio(fila, ColOrden::Sexo, Valor::Texto(res.sexo.clone()));
            if let Some(fi) = res.fecha_inicial {
                completar_si_vacio(fila, ColOrden::FechaInicial, Valor::Fecha(fi));
            }
            if !res.estado.is_empty() {
                completar_si_vacio(fila, ColOrden::Estado, Valor::Texto(res.estado.clone()));
            }
            if let Some(ft) = res.fecha_termino {
                completar_si_vacio(fila, ColOrden::FechaTermino, Valor::Fecha(ft));
            }
        } else if res.agregar_si_falta && cols.contains_key(&ColOrden::Nombre) && cols.contains_key(&ColOrden::Rut) {
            max_num += 1;
            let mut nueva = vec![Valor::Vacio; ancho];
            let t = |s: &str| if s.is_empty() { Valor::Vacio } else { Valor::Texto(s.to_owned()) };
            fijar(&mut nueva, ColOrden::Numero, Valor::Numero(max_num as f64));
            fijar(&mut nueva, ColOrden::Jurisdiccion, t(&res.jurisdiccion));
            fijar(&mut nueva, ColOrden::Tribunal, t(&res.tribunal));
            fijar(&mut nueva, ColOrden::Nombre, t(&res.nombre));
            fijar(&mut nueva, ColOrden::Rut, t(&res.rut));
            if let Some(e) = res.edad {
                fijar(&mut nueva, ColOrden::Edad, Valor::Numero(e));
            }
            fijar(&mut nueva, ColOrden::Sexo, t(&res.sexo));
            fijar(&mut nueva, ColOrden::RitP, t(&res.rit_p));
            fijar(&mut nueva, ColOrden::RitX, t(&res.rit_x));
            if let Some((nom_res, cod_res)) = res.residencias.first() {
                fijar(&mut nueva, ColOrden::Residencia, t(nom_res));
                fijar(&mut nueva, ColOrden::Codigo, t(cod_res));
            }
            if let Some(fi) = res.fecha_inicial {
                fijar(&mut nueva, ColOrden::FechaInicial, Valor::Fecha(fi));
            }
            if let Some(fr) = res.fecha_reiteracion {
                fijar(&mut nueva, ColOrden::FechaReiteracion, Valor::Fecha(fr));
            }
            if let Some(fpc) = res.pide_cuenta {
                fijar(&mut nueva, ColOrden::PideCuenta, Valor::Texto("SI".into()));
                fijar(&mut nueva, ColOrden::FechaPideCuenta, Valor::Fecha(fpc));
            } else {
                fijar(&mut nueva, ColOrden::PideCuenta, Valor::Texto("NO".into()));
            }
            fijar(&mut nueva, ColOrden::Estado, t(&res.estado));
            if let Some(ft) = res.fecha_termino {
                fijar(&mut nueva, ColOrden::FechaTermino, Valor::Fecha(ft));
            }
            salida.filas.push(nueva);
            filas_usadas.push(true);
        }
    }
    salida
}
