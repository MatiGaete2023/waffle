//! Consolidador de exportaciones META4 (plan §5.1, punto 1), portado desde `Analisis_Codex.md`.
//! Sin el código original: la paridad no está contrastada con `consolidar_excels.py`.

use super::plantilla::{rejilla, Estado};
use super::Registro;
use crate::texto::{normalizar, rut};
use crate::valor::Valor;
use calamine::{open_workbook_auto, Reader};
use rust_xlsxwriter::{Format, Workbook, XlsxError};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const COMUNES: [&str; 17] = [
    "RIT", "TRIBUNAL", "RUT", "NOMBRE", "NACIONALIDAD / PAÍS", "TIPO", "SEXO", "DERIVACIÓN", "CURADOR",
    "FEC. RESOLUCIÓN", "80 BIS", "FEC. NACIMIENTO", "EDAD", "FEC. ACT. F. INDIVIDUAL", "FEC. ACT. F. AMBULATORIA",
    "FEC. ACT. F. FAE/FAS", "FEC. OÍDO",
];
const DE_ESPERA: [&str; 4] = ["T ESPERA", "REVISIÓN", "DURACIÓN", "PROXS. AUDS."];
const DE_CUMPLIMIENTO: [&str; 4] =
    ["FEC. INGRESO EFECTIVO", "FEC. EGRESO PROYECTADO", "DÍAS DE CUMPLIMIENTO", "DÍAS PARA EGRESAR"];

fn columnas(estado: Estado) -> Vec<&'static str> {
    let extra = match estado {
        Estado::Espera => DE_ESPERA,
        Estado::Cumplimiento => DE_CUMPLIMIENTO,
    };
    [&COMUNES[..], &extra[..]].concat()
}

#[derive(Debug, Default)]
pub struct Consolidado {
    pub espera: Vec<Registro>,
    pub cumplimiento: Vec<Registro>,
    /// Apariciones de cada par RUT + nombre repetido.
    pub duplicados: Vec<Registro>,
    pub grupos_duplicados: usize,
    /// «archivo · hoja · fila de encabezado · registros».
    pub archivos: Vec<String>,
}

impl Consolidado {
    pub fn registros(&self) -> impl Iterator<Item = &Registro> {
        self.cumplimiento.iter().chain(&self.espera)
    }
}

fn es_producto_previo(nombre: &str, base: &str) -> bool {
    normalizar(nombre)
        .strip_prefix(base)
        .is_some_and(|resto| resto.trim().chars().all(|c| c.is_ascii_digit()))
}

fn buscar(dir: &Path, salida: &mut Vec<PathBuf>) -> std::io::Result<()> {
    for entrada in std::fs::read_dir(dir)? {
        let entrada = entrada?;
        let ruta = entrada.path();
        let nombre = entrada.file_name().to_string_lossy().into_owned();
        if entrada.file_type()?.is_dir() {
            if !es_producto_previo(&nombre, "ARCHIVOS ETIQUETADOS") {
                buscar(&ruta, salida)?;
            }
            continue;
        }
        let extension = ruta.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
        let raiz = ruta.file_stem().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default();
        if matches!(extension.as_str(), "xls" | "xlsx" | "xlsm")
            && !nombre.starts_with("~$")
            && !es_producto_previo(&raiz, "REGISTROS CONSOLIDADOS")
        {
            salida.push(ruta);
        }
    }
    Ok(())
}

struct Candidata {
    hoja: String,
    encabezado: usize,
    titulos: Vec<String>,
    filas: Vec<Vec<Valor>>,
    con_rit: usize,
}

impl Candidata {
    /// Más filas con RIT, luego más encabezados distintos y finalmente nombre descendente.
    fn puntaje(&self) -> (usize, usize, &str) {
        let mut distintos: Vec<&String> = self.titulos.iter().filter(|t| !t.is_empty()).collect();
        distintos.sort();
        distintos.dedup();
        (self.con_rit, distintos.len(), &self.hoja)
    }
}

fn extraer(ruta: &Path, etiqueta: &str) -> Result<(Estado, Vec<Registro>, String), String> {
    let mut libro = open_workbook_auto(ruta).map_err(|e| format!("no se pudo leer: {e}"))?;
    let mut mejor: Option<Candidata> = None;
    for hoja in libro.sheet_names() {
        let filas = rejilla(&libro.worksheet_range(&hoja).map_err(|e| format!("hoja «{hoja}» ilegible: {e}"))?);
        let titulos = |f: &Vec<Valor>| f.iter().map(|v| normalizar(&v.texto())).collect::<Vec<_>>();
        let Some(encabezado) = filas.iter().take(30).position(|f| {
            let t = titulos(f);
            t.iter().any(|x| x == "RIT") && t.iter().any(|x| x == "TRIBUNAL") && t.iter().any(|x| x.starts_with("DERIV"))
        }) else {
            continue;
        };
        let t = titulos(&filas[encabezado]);
        let rit = t.iter().position(|x| x == "RIT").unwrap_or(0);
        let con_rit = filas.iter().skip(encabezado + 1).filter(|f| f.get(rit).is_some_and(|v| !v.es_vacio())).count();
        let nueva = Candidata { hoja, encabezado, titulos: t, filas, con_rit };
        if mejor.as_ref().is_none_or(|m| nueva.puntaje() > m.puntaje()) {
            mejor = Some(nueva);
        }
    }
    let c = mejor.ok_or("ninguna hoja tiene encabezado con RIT, TRIBUNAL y DERIVACIÓN en sus primeras 30 filas")?;
    let titulo = c.filas.get(1).and_then(|f| f.first()).map(|v| normalizar(&v.texto())).unwrap_or_default();
    let tiene = |n: &str| c.titulos.iter().any(|t| t == &normalizar(n));
    let senales = [
        tiene("T ESPERA").then_some(Estado::Espera),
        (tiene("FEC. INGRESO EFECTIVO") || tiene("DÍAS DE CUMPLIMIENTO")).then_some(Estado::Cumplimiento),
        titulo.contains("ESPERA").then_some(Estado::Espera),
        titulo.contains("CUMPLIMIENTO").then_some(Estado::Cumplimiento),
    ];
    let mut senales: Vec<Estado> = senales.into_iter().flatten().collect();
    senales.sort();
    senales.dedup();
    let [estado] = senales[..] else {
        return Err(if senales.is_empty() {
            "no se puede determinar si es de Espera o de Cumplimiento".into()
        } else {
            "el título y los encabezados señalan estados contradictorios".into()
        });
    };
    let indice = |n: &str| {
        let n = normalizar(n);
        c.titulos
            .iter()
            .position(|t| t == &n)
            .or_else(|| c.titulos.iter().position(|t| n == "DERIVACION" && t.starts_with("DERIV")))
    };
    let esperadas = columnas(estado);
    let faltan: Vec<&str> = esperadas.iter().copied().filter(|n| indice(n).is_none()).collect();
    if !faltan.is_empty() {
        return Err(format!("faltan columnas de {}: {}", estado.titulo(), faltan.join(", ")));
    }
    let rit = indice("RIT").unwrap_or(0);
    let registros: Vec<Registro> = c
        .filas
        .iter()
        .enumerate()
        .skip(c.encabezado + 1)
        .filter(|(_, f)| f.get(rit).is_some_and(|v| !v.es_vacio()))
        .map(|(i, f)| Registro {
            estado,
            clave: None,
            persona: String::new(),
            datos: esperadas
                .iter()
                .map(|n| (normalizar(n), indice(n).and_then(|j| f.get(j)).cloned().unwrap_or_default()))
                .collect(),
            origen: vec![format!("{etiqueta} · {} · fila {}", c.hoja, i + 1)],
        })
        .collect();
    let resumen =
        format!("{etiqueta} · {} · encabezado en fila {} · {} registros", c.hoja, c.encabezado + 1, registros.len());
    Ok((estado, registros, resumen))
}

fn duplicados<'a>(todos: impl Iterator<Item = &'a Registro>) -> (Vec<Registro>, usize) {
    let mut grupos: BTreeMap<(String, String), Vec<&Registro>> = BTreeMap::new();
    for r in todos {
        let clave = (rut(&r.rut()), normalizar(&r.nombre()));
        if !clave.0.is_empty() && !clave.1.is_empty() {
            grupos.entry(clave).or_default().push(r);
        }
    }
    let repetidos: Vec<_> = grupos.into_values().filter(|g| g.len() > 1).collect();
    let n = repetidos.len();
    let filas = repetidos
        .into_iter()
        .flat_map(|mut g| {
            g.sort_by_key(|r| (r.estado.titulo() != "Espera", r.rit()));
            g.into_iter().cloned()
        })
        .collect();
    (filas, n)
}

/// Lee todas las exportaciones de la carpeta (simulación: no escribe). Si un archivo falla, informa todos los errores.
pub fn consolidar(carpeta: &Path) -> Result<Consolidado, Vec<String>> {
    let mut rutas = Vec::new();
    buscar(carpeta, &mut rutas).map_err(|e| vec![format!("No se pudo recorrer la carpeta: {e}")])?;
    rutas.sort();
    if rutas.is_empty() {
        return Err(vec!["La carpeta no contiene exportaciones Excel.".into()]);
    }
    let (mut c, mut errores) = (Consolidado::default(), Vec::new());
    for ruta in rutas {
        let etiqueta = ruta.strip_prefix(carpeta).unwrap_or(&ruta).display().to_string();
        match extraer(&ruta, &etiqueta) {
            Ok((estado, registros, resumen)) => {
                match estado {
                    Estado::Espera => c.espera.extend(registros),
                    Estado::Cumplimiento => c.cumplimiento.extend(registros),
                }
                c.archivos.push(resumen);
            }
            Err(e) => errores.push(format!("{etiqueta}: {e}")),
        }
    }
    if !errores.is_empty() {
        return Err(errores);
    }
    (c.duplicados, c.grupos_duplicados) = duplicados(c.espera.iter().chain(&c.cumplimiento));
    Ok(c)
}

fn escribir(libro: &mut Workbook, nombre: &str, titulos: &[&str], filas: &[Registro]) -> Result<(), XlsxError> {
    let negrita = Format::new().set_bold();
    let h = libro.add_worksheet();
    h.set_name(nombre)?;
    for (j, t) in titulos.iter().enumerate() {
        h.write_string_with_format(0, j as u16, *t, &negrita)?;
        h.set_column_width(j as u16, 20.0)?;
    }
    for (i, r) in filas.iter().enumerate() {
        for (j, t) in titulos.iter().enumerate() {
            let valor = if *t == "UBICACIÓN" {
                Valor::Texto(r.estado.titulo().into())
            } else {
                r.datos.get(&normalizar(t)).cloned().unwrap_or_default()
            };
            crate::salida::escribir_valor(h, i as u32 + 1, j as u16, &valor, None)?;
        }
    }
    h.set_freeze_panes(1, 0)?;
    h.autofilter(0, 0, filas.len() as u32, titulos.len() as u16 - 1)?;
    Ok(())
}

/// Escribe `Registros consolidados.xlsx` (o con el siguiente número libre) sin reemplazar nada.
pub fn guardar(c: &Consolidado, carpeta: &Path) -> Result<PathBuf, String> {
    let ruta = (1..1000)
        .map(|n| {
            carpeta.join(if n == 1 { "Registros consolidados.xlsx".into() } else { format!("Registros consolidados {n}.xlsx") })
        })
        .find(|r| !r.exists())
        .ok_or("No queda un nombre de salida libre.")?;
    let mut libro = Workbook::new();
    let mut union = columnas(Estado::Espera);
    union.extend(DE_CUMPLIMIENTO);
    union.push("UBICACIÓN");
    let fallo = |e: XlsxError| format!("No se pudo escribir el consolidado: {e}");
    escribir(&mut libro, "Espera", &columnas(Estado::Espera), &c.espera).map_err(fallo)?;
    escribir(&mut libro, "Cumplimiento", &columnas(Estado::Cumplimiento), &c.cumplimiento).map_err(fallo)?;
    escribir(&mut libro, "Duplicados", &union, &c.duplicados).map_err(fallo)?;
    let datos = libro.save_to_buffer().map_err(fallo)?;
    crate::salida::crear_nuevo(&ruta, &datos)?;
    Ok(ruta)
}

/// Lee un consolidado ya generado (hojas Espera y Cumplimiento; ignora Duplicados).
pub fn leer_consolidado(ruta: &Path) -> Result<Consolidado, String> {
    let mut libro = open_workbook_auto(ruta).map_err(|e| format!("No se pudo abrir el consolidado: {e}"))?;
    let nombres = libro.sheet_names();
    let etiqueta = ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    let mut c = Consolidado::default();
    for estado in [Estado::Espera, Estado::Cumplimiento] {
        let nombre = nombres
            .iter()
            .find(|n| normalizar(n) == normalizar(estado.titulo()))
            .ok_or_else(|| format!("{etiqueta}: falta la hoja {}.", estado.titulo()))?;
        let filas = rejilla(&libro.worksheet_range(nombre).map_err(|e| format!("{etiqueta}: {e}"))?);
        let obligatorias = ["RIT", "TRIBUNAL", "RUT", "NOMBRE", "DERIVACION"];
        let (encabezado, titulos) = filas
            .iter()
            .take(10)
            .enumerate()
            .map(|(i, f)| (i, f.iter().map(|v| normalizar(&v.texto())).collect::<Vec<_>>()))
            .find(|(_, t)| obligatorias.iter().all(|o| t.iter().any(|x| x == o)))
            .ok_or_else(|| format!("{etiqueta}: la hoja {nombre} no tiene RIT, TRIBUNAL, RUT, NOMBRE y DERIVACIÓN."))?;
        let registros = filas
            .iter()
            .enumerate()
            .skip(encabezado + 1)
            .map(|(i, f)| Registro {
                estado,
                clave: None,
                persona: String::new(),
                datos: titulos
                    .iter()
                    .enumerate()
                    .filter(|(_, t)| !t.is_empty())
                    .map(|(j, t)| (t.clone(), f.get(j).cloned().unwrap_or_default()))
                    .collect(),
                origen: vec![format!("{etiqueta} · {nombre} · fila {}", i + 1)],
            })
            .filter(|r| !(r.nombre().is_empty() && r.rut().is_empty() && r.rit().is_empty()));
        match estado {
            Estado::Espera => c.espera.extend(registros),
            Estado::Cumplimiento => c.cumplimiento.extend(registros),
        }
    }
    (c.duplicados, c.grupos_duplicados) = duplicados(c.espera.iter().chain(&c.cumplimiento));
    c.archivos.push(etiqueta);
    Ok(c)
}
