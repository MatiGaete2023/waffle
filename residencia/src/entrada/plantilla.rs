//! Libro base institucional: columnas resueltas por encabezado y celda real de cada fila (plan §4.1 y §4.2).

use crate::texto::normalizar;
use crate::valor::Valor;
use calamine::{open_workbook_auto, Reader};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Estado {
    Cumplimiento,
    Espera,
}

impl Estado {
    pub fn titulo(self) -> &'static str {
        match self {
            Estado::Cumplimiento => "Cumplimiento",
            Estado::Espera => "Espera",
        }
    }
}

macro_rules! columnas {
    ($($nombre:ident => $titulo:literal),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
        pub enum Columna { $($nombre),+ }

        impl Columna {
            pub fn titulo(self) -> &'static str {
                match self { $(Columna::$nombre => $titulo),+ }
            }
        }
    };
}

columnas! {
    Numero => "N°", Jurisdiccion => "JURISDICCIÓN", Residencia => "NOMBRE RESIDENCIA",
    Codigo => "CÓDIGO MEJOR NIÑEZ", TipoResidencia => "TIPO RESIDENCIA", Ubicacion => "UBICACIÓN",
    Tribunal => "TRIBUNAL COMPETENTE", Nombre => "NOMBRE NNA", Rut => "RUT NNA", Rit => "RIT CAUSA",
    Nacimiento => "FECHA NACIMIENTO", Edad => "EDAD", Sexo => "SEXO", Nacionalidad => "NACIONALIDAD",
    Ochenta => "80 BIS", Curador => "CURADOR", Orden => "ORDEN DE BÚSQUEDA",
    FichaIndividual => "FECHA FICHA INDIVIDUAL", TipoMedida => "TIPO MEDIDA", Adopcion => "ADOPCIÓN / SUSCEPTIBILIDAD",
    RitA => "RIT CAUSA A", Ambulatoria => "MEDIDA AMBULATORIA", Revision => "ÚLTIMA REVISIÓN CSMP",
    PreEgreso => "PRE EGRESO", Justificacion => "JUSTIFICACIÓN ESPERA", ReglaAlerta => "REGLA ALERTA COLOR",
}

impl Columna {
    /// `canonical_header`: reconoce un encabezado por su significado. El orden de las reglas importa.
    pub fn reconocer(encabezado: &str) -> Option<Columna> {
        use Columna::*;
        let n = normalizar(encabezado);
        let n = n.as_str();
        let tiene = |s: &str| n.contains(s);
        let es = |l: &[&str]| l.contains(&n);
        Some(match () {
            _ if es(&["N", "NRO", "NUMERO", "NUM", "N CORRELATIVO"]) => Numero,
            _ if tiene("UBICACION") => Ubicacion,
            _ if tiene("JURISDICCION") => Jurisdiccion,
            _ if tiene("NOMBRE") && tiene("RESIDENCIA") => Residencia,
            // «COD/ MEJOR NINEZ» y «COD. MEJOR NINEZ» en la planilla institucional.
            _ if tiene("CODIGO") || n.starts_with("COD MEJOR") => Codigo,
            _ if tiene("TIPO") && tiene("RESIDENCIA") => TipoResidencia,
            _ if tiene("TRIBUNAL") => Tribunal,
            _ if es(&["RIT CAUSA A", "RIT A"]) => RitA,
            _ if es(&["RIT", "RIT CAUSA", "RIT CAUSA P", "RIT P", "RIT X", "RIT CAUSA X"]) => Rit,
            _ if tiene("RUT") => Rut,
            _ if es(&["NOMBRE", "NOMBRE NNA", "NOMBRE DEL NNA", "NOMBRE COMPLETO", "NOMBRE COMPLETO NNA"]) => Nombre,
            _ if tiene("NACIMIENTO") || es(&["F NAC", "FEC NAC"]) => Nacimiento,
            _ if es(&["EDAD", "EDAD NNA"]) => Edad,
            _ if es(&["SEXO"]) => Sexo,
            _ if tiene("NACIONALIDAD") => Nacionalidad,
            _ if tiene("80 BIS") => Ochenta,
            _ if tiene("CURADOR") => Curador,
            _ if tiene("ORDEN") && tiene("BUSQUEDA") => Orden,
            // La ficha ambulatoria no es la medida ambulatoria.
            _ if tiene("FICHA") && tiene("INDIVIDUAL") => FichaIndividual,
            _ if tiene("FICHA") && (tiene("AMBULATORIA") || tiene("FAE")) => return None,
            _ if tiene("AMBULATORIA") => Ambulatoria,
            _ if tiene("REVISION") && (tiene("ULTIMA") || tiene("CSMP")) => Revision,
            _ if tiene("TIPO") && tiene("MEDIDA") => TipoMedida,
            _ if tiene("ADOPCION") || tiene("SUSCEPTIB") => Adopcion,
            _ if tiene("PRE EGRESO") || tiene("PREEGRESO") => PreEgreso,
            _ if tiene("JUSTIFICACION") => Justificacion,
            _ if (tiene("REGLA") && tiene("ALERTA")) || es(&["ALERTA COLOR", "MOTIVO ALERTA COLOR"]) => ReglaAlerta,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug)]
pub struct FilaBase {
    /// Número de fila de Excel (1 es la primera).
    pub numero: u32,
    /// Celdas desde la columna A.
    pub celdas: Vec<Valor>,
}

impl FilaBase {
    pub fn valor(&self, hoja: &Hoja, c: Columna) -> Valor {
        hoja.columnas.get(&c).and_then(|&i| self.celdas.get(i)).cloned().unwrap_or_default()
    }

    pub fn texto(&self, hoja: &Hoja, c: Columna) -> String {
        self.valor(hoja, c).texto().trim().to_owned()
    }
}

#[derive(Clone, Debug)]
pub struct Hoja {
    pub estado: Estado,
    pub nombre: String,
    pub fila_encabezado: u32,
    /// Encabezados desde la columna A (vacío si la columna no tiene título).
    pub titulos: Vec<String>,
    /// Columna semántica → índice desde 0.
    pub columnas: BTreeMap<Columna, usize>,
    pub filas: Vec<FilaBase>,
    /// Encabezados sin significado conocido: se conservan sin cambios.
    pub desconocidas: Vec<String>,
}

pub fn letra_columna(mut i: usize) -> String {
    let mut s = String::new();
    loop {
        s.insert(0, (b'A' + (i % 26) as u8) as char);
        if i < 26 {
            return s;
        }
        i = i / 26 - 1;
    }
}

impl Hoja {
    pub fn letra(&self, c: Columna) -> Option<String> {
        self.columnas.get(&c).map(|&i| letra_columna(i))
    }

    /// Columnas que el informe usa y que esta hoja no tiene.
    pub fn faltantes(&self) -> Vec<Columna> {
        use Columna::*;
        [Nacimiento, Edad, Orden, FichaIndividual, Ambulatoria, Revision, Rit]
            .into_iter()
            .filter(|c| !self.columnas.contains_key(c))
            .collect()
    }

    pub fn ultima_fila(&self) -> u32 {
        self.filas.last().map_or(self.fila_encabezado, |f| f.numero)
    }
}

/// Hoja auxiliar tal como se lee: la primera fila es su encabezado.
#[derive(Clone, Debug, PartialEq)]
pub struct Auxiliar {
    pub nombre: String,
    pub filas: Vec<Vec<Valor>>,
}

#[derive(Clone, Debug)]
pub struct Base {
    pub ruta: PathBuf,
    /// Cumplimiento y Espera, en ese orden.
    pub hojas: Vec<Hoja>,
    pub ordenes: Option<Auxiliar>,
    pub catalogo: Option<Auxiliar>,
    /// Hojas de la planilla institucional que el envío conserva tal como vienen (Migrantes, cupos, RESUMEN OB).
    pub conservadas: Vec<String>,
    /// Hoja «NNA Migrantes» de la base, si existe (solo lectura: candidatos a revisar).
    pub migrantes: Option<Auxiliar>,
}

/// Filas de una hoja con posiciones absolutas desde A1.
pub fn rejilla(rango: &calamine::Range<calamine::Data>) -> Vec<Vec<Valor>> {
    let Some((fila0, col0)) = rango.start() else { return Vec::new() };
    let mut salida = vec![Vec::new(); fila0 as usize];
    for fila in rango.rows() {
        let mut celdas = vec![Valor::Vacio; col0 as usize];
        celdas.extend(fila.iter().map(Valor::de_celda));
        salida.push(celdas);
    }
    salida
}

pub fn es_hoja_ordenes(nombre: &str) -> bool {
    normalizar(nombre).contains("ORDEN DE BUSQUEDA")
}

pub fn es_hoja_catalogo(nombre: &str) -> bool {
    normalizar(nombre).contains("CUPOS")
}

pub fn es_hoja_migrantes(nombre: &str) -> bool {
    normalizar(nombre).contains("MIGRANTE")
}

/// RUT utilizables de la columna «RUT» de una hoja auxiliar (encabezado en cualquiera de sus primeras filas).
pub fn ruts_de(aux: &Auxiliar) -> std::collections::BTreeSet<String> {
    let encabezado = aux.filas.iter().take(10).enumerate().find_map(|(i, f)| {
        f.iter().position(|v| normalizar(&v.texto()).split_whitespace().any(|w| w == "RUT")).map(|c| (i, c))
    });
    let Some((fila, col)) = encabezado else { return Default::default() };
    aux.filas[fila + 1..]
        .iter()
        .filter_map(|f| f.get(col))
        .map(|v| crate::texto::rut_utilizable(&v.texto()))
        .filter(|r| !r.is_empty())
        .collect()
}

pub fn es_hoja_resumen_ob(nombre: &str) -> bool {
    normalizar(nombre).starts_with("RESUMEN OB")
}

/// Hojas de la planilla institucional que viajan sin cambios en el envío.
pub fn es_hoja_conservada(nombre: &str) -> bool {
    es_hoja_migrantes(nombre) || es_hoja_catalogo(nombre) || es_hoja_resumen_ob(nombre)
}

fn leer_hoja(estado: Estado, nombre: &str, filas: &[Vec<Valor>]) -> Result<Hoja, String> {
    use Columna::*;
    let obligatorias = [Nombre, Rut, Tribunal, Residencia];
    let mapear = |fila: &Vec<Valor>| {
        let mut columnas = BTreeMap::new();
        for (i, v) in fila.iter().enumerate() {
            if let Some(c) = Columna::reconocer(&v.texto()) {
                columnas.entry(c).or_insert(i);
            }
        }
        columnas
    };
    let candidatas: Vec<_> = filas.iter().take(10).map(mapear).collect();
    let Some(indice) = candidatas.iter().position(|m| obligatorias.iter().all(|c| m.contains_key(c))) else {
        let mejor = candidatas.iter().max_by_key(|m| obligatorias.iter().filter(|c| m.contains_key(c)).count());
        let faltan: Vec<_> = obligatorias
            .iter()
            .filter(|c| !mejor.is_some_and(|m| m.contains_key(c)))
            .map(|c| c.titulo())
            .collect();
        return Err(format!(
            "La hoja «{nombre}» no tiene en sus primeras 10 filas un encabezado con: {}.",
            faltan.join(", ")
        ));
    };
    let columnas = candidatas[indice].clone();
    let titulos: Vec<String> = filas[indice].iter().map(|v| v.texto().trim().to_owned()).collect();
    let desconocidas = titulos
        .iter()
        .enumerate()
        .filter(|(i, t)| !t.is_empty() && !columnas.values().any(|c| c == i))
        .map(|(_, t)| t.clone())
        .collect();
    // Un registro tiene nombre, RUT o RIT; las demás filas (notas al pie, totales) se dejan intactas.
    let registros = filas
        .iter()
        .enumerate()
        .skip(indice + 1)
        .filter(|(_, f)| {
            [Nombre, Rut, Rit].iter().any(|c| columnas.get(c).and_then(|&i| f.get(i)).is_some_and(|v| !v.es_vacio()))
        })
        .map(|(i, f)| FilaBase { numero: i as u32 + 1, celdas: f.clone() })
        .collect();
    Ok(Hoja { estado, nombre: nombre.into(), fila_encabezado: indice as u32 + 1, titulos, columnas, filas: registros, desconocidas })
}

pub fn leer(ruta: &Path) -> Result<Base, String> {
    let mut libro = open_workbook_auto(ruta).map_err(|e| format!("No se pudo abrir el libro base: {e}"))?;
    let nombres = libro.sheet_names();
    let mut leer_filas = |nombre: &str| {
        libro
            .worksheet_range(nombre)
            .map(|r| rejilla(&r))
            .map_err(|e| format!("No se pudo leer la hoja «{nombre}»: {e}"))
    };
    let mut hojas = Vec::new();
    for estado in [Estado::Cumplimiento, Estado::Espera] {
        let buscada = normalizar(estado.titulo());
        let Some(nombre) = nombres.iter().find(|n| normalizar(n) == buscada) else {
            return Err(format!("El libro base no tiene la hoja «{}».", estado.titulo().to_uppercase()));
        };
        hojas.push(leer_hoja(estado, nombre, &leer_filas(nombre)?)?);
    }
    let mut auxiliar = |es: fn(&str) -> bool| -> Result<Option<Auxiliar>, String> {
        let Some(nombre) = nombres.iter().find(|n| es(n)) else { return Ok(None) };
        Ok(Some(Auxiliar { nombre: nombre.clone(), filas: leer_filas(nombre)? }))
    };
    let ordenes = auxiliar(es_hoja_ordenes)?;
    let catalogo = auxiliar(es_hoja_catalogo)?;
    let conservadas = nombres.iter().filter(|n| es_hoja_conservada(n) && !es_hoja_ordenes(n)).cloned().collect();
    let migrantes = auxiliar(es_hoja_migrantes)?;
    Ok(Base { ruta: ruta.into(), hojas, ordenes, catalogo, conservadas, migrantes })
}
