//! Correspondencia uno a uno entre registros fuente y filas de la base (plan §4.2 y §5.1, puntos 2 y 6).
//! El resultado no depende del orden de las fuentes: solo se enlaza lo que es único en ambos sentidos.

use crate::entrada::plantilla::Estado;
use crate::texto::similitud;
use std::collections::{BTreeMap, BTreeSet};

pub type IdFila = (Estado, u32);

/// Datos de identificación ya normalizados.
#[derive(Clone, Debug, Default)]
pub struct Identidad {
    pub nombre: String,
    pub rut: String,
    pub tribunal: String,
    pub rit: String,
    pub residencia: String,
    /// Clave remota verificada del ingreso, si existe.
    pub clave: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Enlace {
    Exacto(IdFila),
    Ortografico(IdFila, f64),
    /// Vínculo acreditado en una entrega anterior.
    Previo(IdFila),
    Manual(IdFila),
    Ambiguo(Vec<IdFila>, String),
    SinCandidatos,
}

impl Enlace {
    pub fn fila(&self) -> Option<IdFila> {
        match self {
            Enlace::Exacto(f) | Enlace::Ortografico(f, _) | Enlace::Previo(f) | Enlace::Manual(f) => Some(*f),
            _ => None,
        }
    }
}

fn contradice(a: &str, b: &str) -> bool {
    !a.is_empty() && !b.is_empty() && a != b
}

fn igual(a: &str, b: &str) -> bool {
    !a.is_empty() && a == b
}

fn coincide_exacto(a: &Identidad, b: &Identidad) -> bool {
    if !igual(&a.nombre, &b.nombre) || !igual(&a.tribunal, &b.tribunal) {
        return false;
    }
    if igual(&a.rut, &b.rut) {
        return true;
    }
    (a.rut.is_empty() || b.rut.is_empty())
        && igual(&a.rit, &b.rit)
        && igual(&a.residencia, &b.residencia)
}

type Candidata = (Vec<IdFila>, Option<f64>, Vec<&'static str>);
type ReglaParcial = (&'static str, fn(&Identidad, &Identidad) -> bool);

/// `fijos`: enlaces ya decididos (operador o entrega anterior), por índice de fuente.
pub fn cotejar(filas: &[(IdFila, Identidad)], fuentes: &[Identidad], fijos: &BTreeMap<usize, Enlace>) -> Vec<Enlace> {
    let mut resultado: Vec<Option<Enlace>> = (0..fuentes.len()).map(|i| fijos.get(&i).cloned()).collect();
    let mut usadas: BTreeSet<IdFila> = fijos.values().filter_map(Enlace::fila).collect();
    // Candidatas exactas u ortográficas de cada fuente pendiente.
    let mut candidatas: BTreeMap<usize, Candidata> = BTreeMap::new();
    for (i, f) in fuentes.iter().enumerate().filter(|(i, _)| resultado[*i].is_none()) {
        let mut motivos = Vec::new();
        let exactas: Vec<&(IdFila, Identidad)> = filas
            .iter()
            .filter(|(_, r)| coincide_exacto(f, r))
            .collect();
        let mut posibles: Vec<&(IdFila, Identidad)> = exactas.clone();
        let mut ratio = None;
        if exactas.is_empty() {
            // Discrepancia de nombre: mismo RUT y tribunal, una sola fila, igual número de palabras y 95 %.
            let par: Vec<&(IdFila, Identidad)> =
                filas.iter().filter(|(_, r)| igual(&f.rut, &r.rut) && igual(&f.tribunal, &r.tribunal)).collect();
            if let [unica] = par[..] {
                let s = similitud(&unica.1.nombre, &f.nombre);
                if unica.1.nombre.split(' ').count() == f.nombre.split(' ').count() && s >= 0.95 - 1e-12 {
                    posibles = vec![unica];
                    ratio = Some(s);
                }
            }
        }
        posibles.retain(|(_, r)| {
            let rit = contradice(&f.rit, &r.rit);
            // Con paquetes, otra residencia puede ser otro ingreso: no se enlaza solo, salvo que RUT y RIT
            // coincidan y ningún otro registro de la misma causa esté en la residencia de la fila.
            let misma_causa = igual(&f.rut, &r.rut) && igual(&f.rit, &r.rit);
            let otro_en_su_residencia = fuentes.iter().any(|g| {
                g.clave.is_some() && igual(&g.rut, &r.rut) && igual(&g.rit, &r.rit) && igual(&g.residencia, &r.residencia)
            });
            let residencia =
                f.clave.is_some() && contradice(&f.residencia, &r.residencia) && !(misma_causa && !otro_en_su_residencia);
            if rit {
                motivos.push("RIT distinto");
            }
            if residencia {
                motivos.push("residencia distinta");
            }
            !rit && !residencia
        });
        for criterio in [|a: &Identidad, b: &Identidad| igual(&a.rit, &b.rit), |a: &Identidad, b: &Identidad| igual(&a.residencia, &b.residencia)] {
            if posibles.len() > 1 {
                let filtradas: Vec<_> = posibles.iter().copied().filter(|(_, r)| criterio(f, r)).collect();
                if !filtradas.is_empty() {
                    posibles = filtradas;
                }
            }
        }
        let libres = posibles.iter().map(|(id, _)| *id).filter(|id| !usadas.contains(id)).collect();
        candidatas.insert(i, (libres, ratio, motivos));
    }
    // Aceptación global: una fuente con una sola candidata que ninguna otra reclama.
    loop {
        let mut reclamos: BTreeMap<IdFila, usize> = BTreeMap::new();
        for (c, _, _) in candidatas.values() {
            for id in c {
                *reclamos.entry(*id).or_default() += 1;
            }
        }
        let aceptadas: Vec<(usize, IdFila, Option<f64>)> = candidatas
            .iter()
            .filter(|(_, (c, _, _))| c.len() == 1 && reclamos[&c[0]] == 1)
            .map(|(i, (c, r, _))| (*i, c[0], *r))
            .collect();
        if aceptadas.is_empty() {
            break;
        }
        for (i, id, ratio) in aceptadas {
            resultado[i] = Some(ratio.map_or(Enlace::Exacto(id), |r| Enlace::Ortografico(id, r)));
            usadas.insert(id);
            candidatas.remove(&i);
        }
        for (c, _, _) in candidatas.values_mut() {
            c.retain(|id| !usadas.contains(id));
        }
    }
    // Filas enlazadas a un ingreso verificado.
    let enlazadas: BTreeMap<IdFila, Option<String>> = resultado
        .iter()
        .enumerate()
        .filter_map(|(i, e)| Some((e.as_ref()?.fila()?, fuentes[i].clave.clone())))
        .collect();
    for (i, f) in fuentes.iter().enumerate() {
        if resultado[i].is_some() {
            continue;
        }
        let (c, _, motivos) = candidatas.remove(&i).unwrap_or_default();
        resultado[i] = Some(if !c.is_empty() {
            Enlace::Ambiguo(c, "empate: varias filas o varios registros compiten".into())
        } else {
            // Coincidencias parciales, en el orden del comparador anterior.
            let reglas: [ReglaParcial; 5] = [
                ("RUT y nombre", |a, b| igual(&a.rut, &b.rut) && igual(&a.nombre, &b.nombre)),
                ("RUT y tribunal", |a, b| igual(&a.rut, &b.rut) && igual(&a.tribunal, &b.tribunal)),
                ("nombre y tribunal", |a, b| igual(&a.nombre, &b.nombre) && igual(&a.tribunal, &b.tribunal)),
                ("RUT", |a, b| igual(&a.rut, &b.rut)),
                ("nombre", |a, b| igual(&a.nombre, &b.nombre)),
            ];
            let otro_ingreso = |id: &IdFila| {
                f.clave.is_some() && enlazadas.get(id).is_some_and(|k| k.is_some() && *k != f.clave)
            };
            reglas
                .iter()
                .find_map(|(nombre, regla)| {
                    let halladas: Vec<IdFila> =
                        filas.iter().filter(|(id, r)| regla(f, r) && !otro_ingreso(id)).map(|(id, _)| *id).collect();
                    let detalle = if motivos.is_empty() {
                        format!("coincidencia parcial por {nombre}")
                    } else {
                        let mut m = motivos.clone();
                        m.dedup();
                        format!("coincidencia parcial por {nombre} ({})", m.join(", "))
                    };
                    (!halladas.is_empty()).then_some(Enlace::Ambiguo(halladas, detalle))
                })
                .unwrap_or(Enlace::SinCandidatos)
        });
    }
    resultado.into_iter().map(|r| r.unwrap_or(Enlace::SinCandidatos)).collect()
}
