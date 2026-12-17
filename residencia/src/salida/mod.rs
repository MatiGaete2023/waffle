//! Escritura de los productos y publicación conjunta del par (plan §6.3).

pub mod control;
mod operativo;

use crate::corrida::{Corrida, Insumos};
use crate::valor::Valor;
use chrono::NaiveDate;
use rust_xlsxwriter::{ExcelDateTime, Format, Worksheet, XlsxError};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// Escribe un valor conservando su tipo. El texto se escribe como texto (identificadores incluidos).
pub fn escribir_valor(h: &mut Worksheet, fila: u32, col: u16, v: &Valor, formato: Option<&Format>) -> Result<(), XlsxError> {
    let base = formato.cloned().unwrap_or_default();
    match v {
        Valor::Vacio => {}
        Valor::Texto(s) => {
            // Excel admite 32.767 caracteres por celda.
            let corto: String = s.chars().take(32_000).collect();
            h.write_string_with_format(fila, col, corto, &base)?;
        }
        Valor::Numero(n) => {
            h.write_number_with_format(fila, col, *n, &base)?;
        }
        Valor::Fecha(d) => {
            let fecha = ExcelDateTime::parse_from_str(&d.to_string())?;
            h.write_datetime_with_format(fila, col, &fecha, &base.set_num_format("dd-mm-yyyy"))?;
        }
    }
    Ok(())
}

/// Crea un archivo nuevo; nunca reemplaza uno existente.
pub fn crear_nuevo(ruta: &Path, datos: &[u8]) -> Result<(), String> {
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(ruta)
        .and_then(|mut f| std::io::Write::write_all(&mut f, datos))
        .map_err(|e| format!("No se pudo crear {}: {e}", ruta.display()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Etapa {
    Preparar,
    Operativo,
    Control,
    Publicar,
}

impl Etapa {
    pub fn titulo(self) -> &'static str {
        match self {
            Etapa::Preparar => "Preparando la copia",
            Etapa::Operativo => "Escribiendo el operativo con Excel",
            Etapa::Control => "Escribiendo y comprobando el control",
            Etapa::Publicar => "Publicando la entrega",
        }
    }
}

pub type Progreso = Box<dyn Fn(Etapa) + Send>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PerfilEntrega {
    #[default]
    RevisionInterna,
    EnvioLimpio,
}

#[derive(Default)]
pub struct Opciones {
    pub cancelar: Arc<AtomicBool>,
    pub progreso: Option<Progreso>,
    pub perfil: PerfilEntrega,
}

#[derive(Clone, Debug)]
pub struct Entrega {
    pub carpeta: PathBuf,
    pub operativo: PathBuf,
    pub control: PathBuf,
    /// Resumen del adaptador de Excel (notas, versión y tiempo).
    pub detalle: String,
}

const CANCELADA: &str = "Exportación cancelada; no se publicó ningún archivo.";
const ENTRADA_XLS: &str = "~entrada.xls";

/// `confirmado` es la fecha de corte que el operador confirmó; debe coincidir con la de la corrida.
pub fn exportar(
    insumos: &Insumos,
    c: &Corrida,
    confirmado: Option<NaiveDate>,
    destino: &Path,
    opciones: &Opciones,
) -> Result<Entrega, String> {
    if confirmado != Some(c.corte) {
        return Err("Confirma la fecha de corte de esta vista previa antes de exportar.".into());
    }
    if c.ordenes.is_none() || c.catalogo.is_none() {
        return Err("Falta el listado de órdenes o el catálogo de cupos: agrega el control anterior o la última base que los contiene.".into());
    }
    let datos = std::fs::read(&insumos.base.ruta)
        .map_err(|e| format!("No se pudo leer la base (¿está abierta en otro programa?): {e}"))?;
    if format!("{:x}", Sha256::digest(&datos)) != insumos.huella_base {
        return Err("La base cambió después de cargarla. Vuelve a Importar y recalcula.".into());
    }
    let extension = insumos.base.ruta.extension().map(|e| e.to_string_lossy().to_ascii_lowercase()).unwrap_or_default();
    if !matches!(extension.as_str(), "xlsx" | "xlsm" | "xls") {
        return Err("La base debe ser un libro de Excel.".into());
    }
    std::fs::create_dir_all(destino).map_err(|e| format!("No se pudo crear la carpeta de destino: {e}"))?;
    let destino = std::path::absolute(destino).map_err(|e| format!("Carpeta de destino inválida: {e}"))?;
    let marca = format!("{}-{}", std::process::id(), chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default());
    // Carpeta temporal hermana: la publicación es un solo cambio de nombre en el mismo volumen.
    let temporal = destino.join(format!("~residencia-{marca}"));
    std::fs::create_dir(&temporal).map_err(|e| format!("No se pudo preparar la entrega: {e}"))?;
    let resultado = construir(insumos, c, &datos, &extension, &temporal, &destino, &marca, opciones);
    if resultado.is_err() {
        // Solo se limpia el temporal propio de esta corrida.
        let _ = std::fs::remove_dir_all(&temporal);
    }
    resultado
}

#[allow(clippy::too_many_arguments)]
fn construir(
    insumos: &Insumos,
    c: &Corrida,
    datos: &[u8],
    extension: &str,
    temporal: &Path,
    destino: &Path,
    marca: &str,
    opciones: &Opciones,
) -> Result<Entrega, String> {
    let avanzar = |etapa: Etapa| {
        if let Some(p) = &opciones.progreso {
            p(etapa);
        }
        if opciones.cancelar.load(Ordering::SeqCst) {
            Err(CANCELADA.to_owned())
        } else {
            Ok(())
        }
    };
    let fecha = c.corte.format("%Y%m%d");
    let origen_xls = extension == "xls";
    let extension_salida = if origen_xls { "xlsx" } else { extension };
    let nombre_operativo = format!("Informe Residencia {fecha}.{extension_salida}");
    let nombre_control = format!("Control Residencia {fecha}.xlsx");
    avanzar(Etapa::Preparar)?;
    let operativo = temporal.join(&nombre_operativo);
    if origen_xls {
        crear_nuevo(&temporal.join(ENTRADA_XLS), datos)?;
    } else {
        crear_nuevo(&operativo, datos)?;
    }
    avanzar(Etapa::Operativo)?;
    let entrega_id = format!("{fecha}-{marca}");
    let mut resumen: Vec<Vec<String>> = vec![vec!["CAMPO".into(), "VALOR".into()]];
    resumen.extend(control::resumen(c, &entrega_id, &nombre_operativo, None, &insumos.huella_base).iter().map(|f| f.iter().map(Valor::texto).collect()));
    let eliminados = control::tabla_eliminados(c);
    let extras = match opciones.perfil {
        PerfilEntrega::RevisionInterna => operativo::ExtrasOperativo {
            resumen: Some(resumen.as_slice()),
            eliminados: Some(eliminados.as_slice()),
            incluir_regla_alerta: true,
            incluir_duplicados: true,
            origen_xls,
        },
        PerfilEntrega::EnvioLimpio => operativo::ExtrasOperativo {
            resumen: None,
            eliminados: None,
            incluir_regla_alerta: false,
            incluir_duplicados: false,
            origen_xls,
        },
    };
    let detalle = operativo::aplicar(insumos, c, &operativo, temporal, &opciones.cancelar, &extras).map_err(|e| {
        if opciones.cancelar.load(Ordering::SeqCst) {
            CANCELADA.to_owned()
        } else {
            e
        }
    })?;
    if origen_xls {
        std::fs::remove_file(temporal.join(ENTRADA_XLS))
            .map_err(|e| format!("No se pudo retirar la copia temporal del libro .xls: {e}"))?;
    }
    operativo::comprobar(insumos, c, &operativo, extras.incluir_regla_alerta)?;
    avanzar(Etapa::Control)?;
    let huella = format!("{:x}", Sha256::digest(std::fs::read(&operativo).map_err(|e| format!("No se pudo releer el operativo: {e}"))?));
    let control_ruta = temporal.join(&nombre_control);
    control::escribir(insumos, c, &entrega_id, &nombre_operativo, &huella, &control_ruta)?;
    let releido = crate::entrada::control::leer(&control_ruta)?;
    if releido.vinculos.len() != c.vinculos.len() || releido.sin_destino.len() != c.sin_destino.len() {
        return Err("El control releído no coincide con la corrida; no se publica.".into());
    }
    avanzar(Etapa::Publicar)?;
    let base = format!("Residencia_{fecha}");
    for version in 1..1000 {
        let nombre = if version == 1 { base.clone() } else { format!("{base}_v{version}") };
        let carpeta = destino.join(nombre);
        if carpeta.exists() {
            continue;
        }
        std::fs::rename(temporal, &carpeta).map_err(|e| format!("No se pudo publicar la entrega: {e}"))?;
        return Ok(Entrega {
            operativo: carpeta.join(&nombre_operativo),
            control: carpeta.join(&nombre_control),
            carpeta,
            detalle,
        });
    }
    Err("No queda un nombre de entrega libre en el destino.".into())
}
