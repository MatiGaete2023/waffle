//! Excel de control (plan §6.3). Se escribe sin Excel; permite reconstruir cada cambio y preparar el mes siguiente.

use super::escribir_valor;
use crate::corrida::{Corrida, Insumos};
use crate::entrada::control::{EQUIVALENCIAS, INVENTARIO, RESUMEN, SIN_DESTINO, VINCULOS};
use crate::entrada::plantilla::{es_hoja_catalogo, es_hoja_ordenes, rejilla, Columna};
use crate::texto::{normalizar, nombre as nombre_cotejo, rut_utilizable, EQUIVALENCIAS_INTEGRADAS};
use crate::valor::Valor;
use calamine::{open_workbook_auto, Reader};
use rust_xlsxwriter::{Color, Format, Workbook, XlsxError};
use std::collections::BTreeSet;
use std::path::Path;

pub const VERSION_REGLAS: &str = concat!("informe_residencia ", env!("CARGO_PKG_VERSION"), " · reglas 2026-12-01");
pub const GESTION: &str = "Gestión y Vencimientos";
pub const ELIMINADOS: &str = "Registros Eliminados";
const DUPLICADOS: &str = "Duplicados";

/// Tabla de la hoja `Registros Eliminados`, agrupada por hoja origen con sus encabezados exactos.
pub fn tabla_eliminados(c: &Corrida) -> Vec<Vec<Valor>> {
    if c.eliminados.is_empty() {
        return vec![vec![t("HOJA ORIGEN"), t("FILA BASE"), t("MOTIVO")]];
    }
    let mut orden_hojas: Vec<String> = Vec::new();
    for nombre in ["CUMPLIMIENTO", "ESPERA", "NNA con Orden de Busqueda"] {
        if c.eliminados.iter().any(|e| normalizar(&e.hoja_origen) == normalizar(nombre)) {
            if let Some(real) = c.eliminados.iter().find(|e| normalizar(&e.hoja_origen) == normalizar(nombre)) {
                orden_hojas.push(real.hoja_origen.clone());
            }
        }
    }
    for e in &c.eliminados {
        if !orden_hojas.iter().any(|h| h == &e.hoja_origen) {
            orden_hojas.push(e.hoja_origen.clone());
        }
    }
    let mut filas: Vec<Vec<Valor>> = Vec::new();
    for (idx_sec, hoja) in orden_hojas.iter().enumerate() {
        let grupo: Vec<_> = c.eliminados.iter().filter(|e| &e.hoja_origen == hoja).collect();
        if grupo.is_empty() {
            continue;
        }
        if idx_sec > 0 {
            filas.push(Vec::new());
        }
        let mut enc = vec![t("HOJA ORIGEN"), t("FILA BASE"), t("MOTIVO")];
        enc.extend(grupo[0].encabezados.iter().map(t));
        filas.push(enc);
        for item in grupo {
            let mut fila = vec![t(&item.hoja_origen), Valor::Numero(f64::from(item.fila_base)), t(&item.motivo)];
            fila.extend(item.celdas.iter().cloned());
            filas.push(fila);
        }
    }
    filas
}

fn t(s: impl Into<String>) -> Valor {
    let s: String = s.into();
    if s.is_empty() {
        Valor::Vacio
    } else {
        Valor::Texto(s)
    }
}

fn n(x: usize) -> Valor {
    Valor::Numero(x as f64)
}

/// Una tabla con encabezado fijo y filtro.
fn tabla(libro: &mut Workbook, nombre: &str, titulos: &[&str], filas: &[Vec<Valor>]) -> Result<(), XlsxError> {
    let cabecera = Format::new().set_bold().set_background_color(Color::RGB(0x1F4E78)).set_font_color(Color::White).set_text_wrap();
    let h = libro.add_worksheet();
    h.set_name(nombre)?;
    for (c, titulo) in titulos.iter().enumerate() {
        h.write_string_with_format(0, c as u16, *titulo, &cabecera)?;
        let ancho = if matches!(*titulo, "MOTIVO" | "DETALLE" | "MENSAJE" | "FUENTES" | "VALOR" | "FILTROS") { 70.0 } else { 18.0 };
        h.set_column_width(c as u16, ancho)?;
    }
    for (r, fila) in filas.iter().enumerate() {
        for (c, v) in fila.iter().enumerate() {
            escribir_valor(h, r as u32 + 1, c as u16, v, None)?;
        }
    }
    h.set_freeze_panes(1, 0)?;
    h.autofilter(0, 0, filas.len() as u32, titulos.len() as u16 - 1)?;
    Ok(())
}

/// Copia una hoja auxiliar conservando posiciones, textos, números y fechas.
fn auxiliar(libro: &mut Workbook, nombre: &str, filas: &[Vec<Valor>]) -> Result<(), XlsxError> {
    let negrita = Format::new().set_bold().set_text_wrap();
    let h = libro.add_worksheet();
    h.set_name(nombre)?;
    for (r, fila) in filas.iter().enumerate() {
        for (c, v) in fila.iter().enumerate() {
            escribir_valor(h, r as u32, c as u16, v, (r == 0).then_some(&negrita))?;
        }
    }
    let columnas = filas.iter().map(Vec::len).max().unwrap_or(0);
    for c in 0..columnas {
        h.set_column_width(c as u16, 22.0)?;
    }
    if !filas.is_empty() {
        h.set_freeze_panes(1, 0)?;
    }
    Ok(())
}

/// Fila (de Excel) del listado manual que corresponde a una persona de la causa.
fn fila_manual(c: &Corrida, nombre: &str, rit: &str) -> String {
    let Some((ordenes, _)) = &c.ordenes else { return String::new() };
    let nombre = nombre_cotejo(nombre);
    let rit = normalizar(rit);
    let rut_persona = c
        .filas
        .iter()
        .find(|f| {
            nombre_cotejo(&f.valores.get(&Columna::Nombre).map(Valor::texto).unwrap_or_default()) == nombre
                && (rit.is_empty()
                    || normalizar(&f.valores.get(&Columna::Rit).map(Valor::texto).unwrap_or_default()) == rit)
        })
        .or_else(|| {
            c.filas
                .iter()
                .find(|f| nombre_cotejo(&f.valores.get(&Columna::Nombre).map(Valor::texto).unwrap_or_default()) == nombre)
        })
        .and_then(|f| f.valores.get(&Columna::Rut))
        .map(|v| rut_utilizable(&v.texto()))
        .unwrap_or_default();
    if nombre.is_empty() && rut_persona.is_empty() {
        return String::new();
    }
    let enc_idx = ordenes
        .filas
        .iter()
        .take(10)
        .position(|f| {
            f.iter().any(|v| {
                let s = normalizar(&v.texto());
                matches!(s.as_str(), "NOMBRE NNA" | "NOMBRE" | "NOMBRE DEL NNA" | "RUT NNA" | "RUT")
                    || (s.contains("NOMBRE") && s.contains("NNA") && !s.contains("RESIDENCIA"))
            })
        })
        .unwrap_or(0);
    let titulos: Vec<String> = ordenes
        .filas
        .get(enc_idx)
        .map(|f| f.iter().map(|v| normalizar(&v.texto())).collect())
        .unwrap_or_default();
    let c_nom = titulos.iter().position(|t| {
        matches!(t.as_str(), "NOMBRE NNA" | "NOMBRE" | "NOMBRE DEL NNA" | "NOMBRE COMPLETO" | "NOMBRE COMPLETO NNA")
            || (t.contains("NOMBRE") && t.contains("NNA") && !t.contains("RESIDENCIA"))
    });
    let c_rut = titulos.iter().position(|t| matches!(t.as_str(), "RUT NNA" | "RUT" | "RUT DEL NNA"));
    let c_ritp = titulos
        .iter()
        .position(|t| matches!(t.as_str(), "RIT P" | "RIT CAUSA P") || (t.contains("RIT") && t.contains("CAUSAS P")));
    let c_ritx = titulos
        .iter()
        .position(|t| matches!(t.as_str(), "RIT X" | "RIT CAUSA X") || (t.contains("RIT") && t.contains("CAUSAS X")));
    ordenes
        .filas
        .iter()
        .enumerate()
        .skip(enc_idx + 1)
        .filter(|(_, f)| {
            let rut_match = !rut_persona.is_empty()
                && c_rut
                    .and_then(|j| f.get(j))
                    .is_some_and(|v| rut_utilizable(&v.texto()) == rut_persona);
            let nom_match = !nombre.is_empty()
                && c_nom.map_or_else(
                    || f.iter().any(|v| nombre_cotejo(&v.texto()) == nombre),
                    |j| f.get(j).is_some_and(|v| nombre_cotejo(&v.texto()) == nombre),
                );
            let rit_match = rit.is_empty()
                || match (c_ritp, c_ritx) {
                    (None, None) => f.iter().any(|v| normalizar(&v.texto()) == rit),
                    _ => [c_ritp, c_ritx]
                        .into_iter()
                        .flatten()
                        .any(|j| f.get(j).is_some_and(|v| normalizar(&v.texto()) == rit)),
                };
            rut_match || (nom_match && rit_match)
        })
        .map(|(i, _)| (i + 1).to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

type HojaValores = (String, Vec<Vec<Valor>>);

/// Hojas de la base que no son operativas ni las dos auxiliares: el operativo no las lleva y aquí se conservan.
fn otras_hojas(insumos: &Insumos) -> Result<Vec<HojaValores>, String> {
    let mut libro = open_workbook_auto(&insumos.base.ruta).map_err(|e| format!("No se pudo releer la base: {e}"))?;
    let mut salida = Vec::new();
    for nombre in libro.sheet_names() {
        let operativa = insumos.base.hojas.iter().any(|h| h.nombre == nombre);
        if operativa || es_hoja_ordenes(&nombre) || es_hoja_catalogo(&nombre) {
            continue;
        }
        let filas = libro.worksheet_range(&nombre).map(|r| rejilla(&r)).map_err(|e| format!("Hoja «{nombre}»: {e}"))?;
        salida.push((nombre, filas));
    }
    Ok(salida)
}

pub fn escribir(
    insumos: &Insumos,
    c: &Corrida,
    entrega: &str,
    operativo: &str,
    huella_operativo: &str,
    ruta: &Path,
) -> Result<(), String> {
    let mut libro = Workbook::new();
    let otras = otras_hojas(insumos)?;
    armar(&mut libro, c, entrega, operativo, huella_operativo, &insumos.huella_base, &otras)
        .map_err(|e| format!("No se pudo armar el control: {e}"))?;
    let datos = libro.save_to_buffer().map_err(|e| format!("No se pudo guardar el control: {e}"))?;
    super::crear_nuevo(ruta, &datos)
}

/// Filas de la hoja Resumen, comunes al control y al informe. El informe no puede traer su propia huella.
pub fn resumen(c: &Corrida, entrega: &str, operativo: &str, huella_operativo: Option<&str>, huella_base: &str) -> Vec<Vec<Valor>> {
    let con_si = c.filas.iter().filter(|f| f.valores.get(&Columna::Orden).is_some_and(|v| normalizar(&v.texto()) == "SI")).count();
    let ingresos = c.filas.iter().filter_map(|f| f.clave.as_ref()).collect::<BTreeSet<_>>().len();
    let ruts: Vec<String> = c
        .filas
        .iter()
        .map(|f| f.valores.get(&Columna::Rut).map(|v| crate::texto::rut_utilizable(&v.texto())).unwrap_or_default())
        .collect();
    let personas = ruts.iter().filter(|r| !r.is_empty()).collect::<BTreeSet<_>>().len();
    let sin_rut = ruts.iter().filter(|r| r.is_empty()).count();
    let dup = crate::duplicados::detectar(c);
    let (grupos_dup, filas_dup) = crate::duplicados::resumen(&dup);
    let mut resumen = vec![
        vec![t("Identificador de entrega"), t(entrega)],
        vec![t("Corte confirmado"), t(c.corte.format("%d-%m-%Y").to_string())],
        vec![t("Versión de reglas"), t(VERSION_REGLAS)],
        vec![t("Operativo emitido"), t(operativo)],
        vec![t("Huella SHA-256 de la base"), t(huella_base)],
    ];
    if let Some(huella) = huella_operativo {
        resumen.push(vec![t("Huella SHA-256 del operativo"), t(huella)]);
    }
    for r in &c.recuentos {
        let h = r.estado.titulo();
        for (campo, valor) in [("base", r.base), ("altas", r.altas), ("traslados entrantes", r.entrantes), ("traslados salientes", r.salientes), ("final", r.finales)] {
            resumen.push(vec![t(format!("{h}: {campo}")), n(valor)]);
        }
    }
    for (campo, valor) in [
        ("Filas con SI en Q", con_si),
        ("Personas distintas (RUT) en el operativo", personas),
        ("Filas sin RUT utilizable", sin_rut),
        ("Ingresos identificados", ingresos),
        ("Órdenes analizadas", c.hallazgos.len()),
        ("Celdas modificadas", c.decisiones.iter().filter(|d| d.resultado.cambia()).count()),
        ("Alertas", c.alertas.len()),
        ("Alertas de gestión y vencimientos", c.gestion.len()),
        ("Registros eliminados", c.eliminados.len()),
        ("Registros sin vincular", c.pendientes.len()),
        ("Grupos duplicados (Nombre/RUT)", grupos_dup),
        ("Filas involucradas en duplicados", filas_dup),
    ] {
        resumen.push(vec![t(campo), n(valor)]);
    }
    for (a, origen) in [&c.ordenes, &c.catalogo].into_iter().flatten() {
        resumen.push(vec![t(format!("Versión usada de «{}»", a.nombre)), t(format!("{origen:?}"))]);
    }
    resumen.push(vec![t("Leyenda · rojo claro"), t("Orden de búsqueda vigente o SI heredado (ver Alertas). Tiene prioridad.")]);
    resumen.push(vec![t("Leyenda · amarillo"), t("SOLO EN INFORME: no aparece en un listado comparable. No acredita egreso.")]);
    for f in &c.filas {
        if f.motivos_color.len() > 1 || f.motivos_color.iter().any(|m| m.contains("HEREDADO")) {
            resumen.push(vec![t(format!("Resaltado {} fila {}", f.estado.titulo(), f.fila)), t(f.motivos_color.join(" + "))]);
        }
    }
    resumen.extend(c.fuentes.iter().map(|f| vec![t("Fuente"), t(f.clone())]));
    resumen
}

fn armar(
    libro: &mut Workbook,
    c: &Corrida,
    entrega: &str,
    operativo: &str,
    huella_operativo: &str,
    huella_base: &str,
    otras: &[(String, Vec<Vec<Valor>>)],
) -> Result<(), XlsxError> {
    let resumen = resumen(c, entrega, operativo, Some(huella_operativo), huella_base);
    tabla(libro, RESUMEN, &["CAMPO", "VALOR"], &resumen)?;

    let cobertura: Vec<Vec<Valor>> = c.cobertura.iter().map(|f| f.iter().map(|v| t(v.clone())).collect()).collect();
    tabla(libro, "Cobertura", &["ARCHIVO", "CONSULTA O DESTINO", "PANTALLA O CAMPO", "PESTAÑA", "TRIBUNAL", "MODALIDAD", "COBERTURA", "CAPTURADA", "DESDE", "HASTA", "FILTROS", "PÁGINAS", "ESPERADAS", "ERROR"], &cobertura)?;

    let cambios: Vec<Vec<Valor>> = c
        .decisiones
        .iter()
        .map(|d| {
            let r = &d.resultado;
            vec![
                t(d.origen.map_or("", |o| o.0.titulo())),
                d.origen.map_or(Valor::Vacio, |o| n(o.1 as usize)),
                t(d.destino.0.titulo()),
                n(d.destino.1 as usize),
                t(d.referencia.clone()),
                t(d.campo.clone()),
                t(r.accion.titulo()),
                r.previo.clone(),
                r.propuesto.clone(),
                r.aplicado.clone(),
                t(r.regla.clone()),
                t(r.motivo.clone()),
                t(r.cobertura.clone()),
                t(r.fuentes.join("; ")),
                t(d.clave.as_ref().map_or(String::new(), |k| format!("{}/{}/{}/{}", k.sistema, k.tribunal, k.causa, k.ingreso))),
            ]
        })
        .collect();
    tabla(libro, "Cambios", &["HOJA ORIGEN", "FILA ORIGEN", "HOJA FINAL", "FILA FINAL", "REFERENCIA", "CAMPO", "ACCIÓN", "VALOR PREVIO", "VALOR PROPUESTO", "VALOR APLICADO", "REGLA", "MOTIVO", "COBERTURA", "FUENTES", "CLAVE"], &cambios)?;

    let lugar = |x: Option<(crate::entrada::plantilla::Estado, u32)>| t(x.map_or(String::new(), |(e, f)| format!("{} fila {f}", e.titulo())));
    let cotejos: Vec<Vec<Valor>> = c.cotejos.iter().map(|x| vec![t(x.tipo), lugar(x.origen), lugar(x.destino), t(x.detalle.clone())]).collect();
    tabla(libro, "Cotejos", &["TIPO", "ORIGEN", "DESTINO", "DETALLE"], &cotejos)?;

    let alertas: Vec<Vec<Valor>> = c
        .alertas
        .iter()
        .map(|a| vec![t(a.codigo), t("PENDIENTE"), lugar(a.destino), t(a.referencia.clone()), t(a.mensaje.clone())])
        .collect();
    tabla(libro, "Alertas", &["MOTIVO", "ESTADO", "DESTINO", "REFERENCIA", "MENSAJE"], &alertas)?;

    let hallazgos: Vec<Vec<Valor>> = c
        .hallazgos
        .iter()
        .enumerate()
        .map(|(i, h)| {
            vec![
                t(format!("ORD-{:04}", i + 1)), t(format!("{}/{}/{}", h.causa.0, h.causa.1, h.causa.2)), t(h.rit.clone()),
                t(h.persona.clone()), t(h.nombre.clone()), t(h.orden.clone()), t(h.estado.clone()), t(h.cierre.clone()),
                t(fila_manual(c, &h.nombre, &h.rit)), t(h.detalle.clone()), t(h.fuentes.clone()),
            ]
        })
        .collect();
    tabla(libro, "Órdenes", &["CLAVE", "CAUSA", "RIT", "PERSONA", "NOMBRE", "ORDEN", "ESTADO", "CIERRE", "FILA EN LISTADO MANUAL", "DETALLE", "FUENTES"], &hallazgos)?;

    let duplicados: Vec<Vec<Valor>> = crate::duplicados::detectar(c).iter().map(|d| vec![t(d.grupo_id.clone()), t(d.criterio), t(d.alcance.clone()), t(d.hoja.clone()), n(d.fila as usize), t(d.tribunal.clone()), t(d.rit.clone()), t(d.rut.clone()), t(d.nombre.clone()), t(d.residencia.clone()), t(d.clave.clone()), t(d.observacion.clone())]).collect();
    tabla(libro, DUPLICADOS, &["GRUPO_ID", "CRITERIO", "ALCANCE", "HOJA", "FILA FINAL", "TRIBUNAL", "RIT", "RUT", "NOMBRE NNA", "RESIDENCIA", "CLAVE INGRESO", "OBSERVACIÓN"], &duplicados)?;

    let gestion: Vec<Vec<Valor>> = c
        .gestion
        .iter()
        .map(|g| {
            let prio = match g.prioridad {
                1 => "1 · Crítica",
                2 => "2 · Alta",
                _ => "3 · Informativa",
            };
            vec![
                t(prio),
                t(g.destino.0.titulo()),
                n(g.destino.1 as usize),
                t(&g.referencia),
                t(g.categoria),
                g.fecha.map_or(Valor::Vacio, Valor::Fecha),
                t(&g.detalle),
                t(&g.fuente),
            ]
        })
        .collect();
    tabla(libro, GESTION, &["PRIORIDAD", "HOJA", "FILA", "REFERENCIA", "CATEGORÍA", "FECHA", "DETALLE", "FUENTE"], &gestion)?;
    auxiliar(libro, ELIMINADOS, &tabla_eliminados(c))?;

    for (a, _) in [&c.ordenes, &c.catalogo].into_iter().flatten() {
        auxiliar(libro, &a.nombre, &a.filas)?;
    }
    for (nombre, filas) in otras {
        // Una hoja heredada no puede llamarse como una de este control.
        let reservado = [RESUMEN, "Cobertura", "Cambios", "Cotejos", "Alertas", "Órdenes", DUPLICADOS, GESTION, ELIMINADOS, VINCULOS, INVENTARIO, SIN_DESTINO, EQUIVALENCIAS];
        if !reservado.iter().any(|r| normalizar(r) == normalizar(nombre)) {
            auxiliar(libro, nombre, filas)?;
        }
    }

    let mut eq_filas: Vec<Vec<Valor>> = EQUIVALENCIAS_INTEGRADAS
        .iter()
        .map(|(v, e)| vec![t(*v), t(*e), t("INTEGRADA")])
        .collect();
    for (v, e) in &c.equivalencias {
        eq_filas.push(vec![t(v.clone()), t(e.clone()), t("USUARIO")]);
    }
    tabla(libro, EQUIVALENCIAS, &["VARIANTE", "RESIDENCIA EQUIVALENTE", "ORIGEN"], &eq_filas)?;

    let vinculos: Vec<Vec<Valor>> = c
        .vinculos
        .iter()
        .map(|(v, destino)| {
            let k = &v.clave;
            vec![
                t(k.sistema.clone()), t(k.tribunal.clone()), t(k.causa.clone()), t(k.ingreso.clone()), t(destino.0.titulo()),
                n(destino.1 as usize), t(v.ids.nombre.clone()), t(v.ids.rut.clone()), t(v.ids.rit.clone()), t(v.ids.residencia.clone()),
            ]
        })
        .collect();
    tabla(libro, VINCULOS, &["SISTEMA", "TRIBUNAL", "CAUSA", "INGRESO", "HOJA", "FILA", "NOMBRE", "RUT", "RIT", "RESIDENCIA"], &vinculos)?;

    let inventario: Vec<Vec<Valor>> = c
        .inventario
        .iter()
        .map(|e| {
            let o = e.orden.as_ref();
            vec![
                t(e.causa.0.clone()), t(e.causa.1.clone()), t(e.causa.2.clone()), t(e.persona.clone()), Valor::Fecha(e.fecha),
                o.map_or(Valor::Vacio, |o| Valor::Fecha(o.fecha)), t(o.map_or("", |o| &o.folio)), t(o.map_or("", |o| &o.descripcion)),
                t(o.map_or("", |o| &o.referencia)),
            ]
        })
        .collect();
    tabla(libro, INVENTARIO, &["SISTEMA", "TRIBUNAL", "CAUSA", "PERSONA", "FECHA INVENTARIO", "FECHA ORDEN", "FOLIO", "DESCRIPCIÓN", "REFERENCIA"], &inventario)?;

    let sin_destino: Vec<Vec<Valor>> = c
        .sin_destino
        .iter()
        .map(|x| {
            vec![t(x.ids.nombre.clone()), t(x.ids.rut.clone()), t(x.ids.rit.clone()), t(x.ids.residencia.clone()), t(x.hoja_origen.clone()), t(x.columna.clone()), x.valor.clone()]
        })
        .collect();
    tabla(libro, SIN_DESTINO, &["NOMBRE", "RUT", "RIT", "RESIDENCIA", "HOJA ORIGEN", "COLUMNA", "VALOR"], &sin_destino)?;
    Ok(())
}
