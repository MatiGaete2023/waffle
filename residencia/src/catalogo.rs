//! Catálogo de residencias (plan §5.1, punto 4): exacta o similitud de palabras ≥ 0,80 con 0,20 de ventaja.

use crate::entrada::plantilla::{Auxiliar, Base, Columna};
use crate::texto::similitud_palabras;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Default)]
pub struct Residencia {
    pub nombre: String,
    pub codigo: String,
    pub tipo: String,
    pub ubicacion: String,
    pub jurisdiccion: String,
}

#[derive(Default)]
pub struct Catalogo {
    mapa: BTreeMap<String, Residencia>,
    conflictos: BTreeSet<String>,
    equivalencias: BTreeMap<String, String>,
}

impl Catalogo {
    /// La hoja de cupos manda; las residencias de las hojas principales completan las que falten.
    pub fn nuevo(auxiliar: Option<&Auxiliar>, base: &Base) -> Self {
        Self::nuevo_con_equivalencias(auxiliar, base, &[])
    }

    pub fn nuevo_con_equivalencias(auxiliar: Option<&Auxiliar>, base: &Base, equivalencias: &[(String, String)]) -> Self {
        let mut eq = BTreeMap::new();
        for (variante, equivalente) in equivalencias {
            let v = crate::texto::residencia(variante);
            let e = crate::texto::residencia(equivalente);
            if !v.is_empty() && !e.is_empty() && v != e {
                eq.insert(v, e);
            }
        }
        let resolver_clave = |nombre: &str| {
            let mut actual = crate::texto::residencia(nombre);
            for _ in 0..4 {
                let Some(siguiente) = eq.get(&actual) else { break };
                if siguiente == &actual {
                    break;
                }
                actual = siguiente.clone();
            }
            actual
        };
        let mut mapa = BTreeMap::new();
        let mut conflictos = BTreeSet::new();
        if let Some(a) = auxiliar {
            let encabezado = a.filas.iter().take(10).position(|f| {
                f.iter().any(|v| Columna::reconocer(&v.texto()) == Some(Columna::Residencia))
            });
            if let Some(i) = encabezado {
                let columnas: Vec<Option<Columna>> = a.filas[i].iter().map(|v| Columna::reconocer(&v.texto())).collect();
                for fila in &a.filas[i + 1..] {
                    let de = |c: Columna| {
                        columnas.iter().position(|x| *x == Some(c)).and_then(|j| fila.get(j)).map(|v| v.texto().trim().to_owned()).unwrap_or_default()
                    };
                    let r = Residencia {
                        nombre: de(Columna::Residencia),
                        codigo: de(Columna::Codigo),
                        tipo: de(Columna::TipoResidencia),
                        ubicacion: de(Columna::Ubicacion),
                        jurisdiccion: de(Columna::Jurisdiccion),
                    };
                    let clave = resolver_clave(&r.nombre);
                    if clave.is_empty() {
                        continue;
                    }
                    let anterior = mapa.entry(clave.clone()).or_insert_with(|| r.clone());
                    if anterior.codigo.is_empty() {
                        anterior.codigo = r.codigo;
                    } else if !r.codigo.is_empty() && anterior.codigo != r.codigo {
                        conflictos.insert(clave);
                    }
                }
            }
        }
        for hoja in &base.hojas {
            for fila in &hoja.filas {
                let r = Residencia {
                    nombre: fila.texto(hoja, Columna::Residencia),
                    codigo: String::new(),
                    tipo: fila.texto(hoja, Columna::TipoResidencia),
                    ubicacion: fila.texto(hoja, Columna::Ubicacion),
                    jurisdiccion: fila.texto(hoja, Columna::Jurisdiccion),
                };
                let clave = resolver_clave(&r.nombre);
                if !clave.is_empty() {
                    mapa.entry(clave).or_insert(r);
                }
            }
        }
        Catalogo { mapa, conflictos, equivalencias: eq }
    }

    pub fn clave_canonica(&self, nombre: &str) -> String {
        let mut actual = crate::texto::residencia(nombre);
        for _ in 0..4 {
            let Some(siguiente) = self.equivalencias.get(&actual) else { break };
            if siguiente == &actual {
                break;
            }
            actual = siguiente.clone();
        }
        actual
    }

    pub fn conflictos(&self) -> Vec<String> {
        self.conflictos.iter().cloned().collect()
    }

    pub fn nombres_residencias(&self) -> Vec<String> {
        let mut nombres: Vec<String> =
            self.mapa.values().map(|r| r.nombre.clone()).filter(|n| !n.trim().is_empty()).collect();
        nombres.sort();
        nombres.dedup();
        nombres
    }

    /// `None` ante empate, poca similitud o residencia desconocida.
    pub fn resolver(&self, derivacion: &str) -> Option<&Residencia> {
        let clave = self.clave_canonica(derivacion);
        if clave.is_empty() {
            return None;
        }
        if let Some(r) = self.mapa.get(&clave) {
            return (!self.conflictos.contains(&clave)).then_some(r);
        }
        // «RVA CASA CENTRAL HUALPEN» = «RVA - CASA CENTRAL»: la comuna al final no distingue residencias.
        if let Some(sin_comuna) = crate::texto::sin_localidad_final(&clave) {
            if let Some(r) = self.mapa.get(&sin_comuna) {
                return (!self.conflictos.contains(&sin_comuna)).then_some(r);
            }
        }
        let mut puntajes: Vec<(f64, &Residencia)> =
            self.mapa.values().map(|r| (similitud_palabras(&clave, &self.clave_canonica(&r.nombre)), r)).collect();
        puntajes.sort_by(|a, b| b.0.total_cmp(&a.0));
        let (mejor, residencia) = *puntajes.first()?;
        let segunda = puntajes.get(1).map_or(0.0, |p| p.0);
        (mejor >= 0.80 - 1e-9
            && mejor - segunda >= 0.20 - 1e-9
            && !self.conflictos.contains(&self.clave_canonica(&residencia.nombre)))
            .then_some(residencia)
    }
}
