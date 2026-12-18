//! Adaptador del operativo: traduce la corrida a un plan JSON que ejecuta Excel de escritorio.

use crate::corrida::{mapa_columnas, Color, Corrida, FilaSalida, Insumos};
use crate::entrada::plantilla::{Columna, Estado, Hoja};
use crate::valor::Valor;
use chrono::NaiveDate;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::atomic::AtomicBool;
#[cfg(windows)]
use std::sync::atomic::Ordering;
#[cfg(windows)]
use std::time::{Duration, Instant};

#[cfg_attr(not(windows), allow(dead_code))]
const SCRIPT: &str = include_str!("operativo.ps1");
#[cfg(windows)]
const PLAZO: Duration = Duration::from_secs(20 * 60);
#[cfg_attr(not(windows), allow(dead_code))]
const COLUMNAS_FECHA: [Columna; 3] = [Columna::Nacimiento, Columna::FichaIndividual, Columna::Revision];

#[cfg_attr(not(windows), allow(dead_code))]
fn valor_json(v: &Valor) -> Value {
    let (tipo, valor) = match v {
        Valor::Vacio => ("vacio", Value::Null),
        Valor::Texto(s) => ("texto", json!(s)),
        Valor::Numero(n) => ("numero", json!(n)),
        Valor::Fecha(d) => {
            let origen = NaiveDate::from_ymd_opt(1899, 12, 30).unwrap_or_default();
            ("fecha", json!((*d - origen).num_days()))
        }
    };
    json!({"t": tipo, "v": valor})
}

#[cfg_attr(not(windows), allow(dead_code))]
fn celda(hoja: &str, fila: u32, col: usize, v: &Valor) -> Value {
    let mut obj = valor_json(v);
    obj["hoja"] = json!(hoja);
    obj["fila"] = json!(fila);
    obj["col"] = json!(col + 1);
    obj
}

/// Columnas contiguas en origen y destino que se pueden copiar de una vez (base 1).
#[cfg_attr(not(windows), allow(dead_code))]
fn bloques(mapa: &[(usize, usize)]) -> Vec<Value> {
    let mut salida: Vec<(usize, usize, usize)> = Vec::new();
    for &(origen, destino) in mapa {
        match salida.last_mut() {
            Some((desde, hasta, inicio)) if origen == *hasta + 1 && destino == *inicio + (*hasta - *desde) + 1 => *hasta = origen,
            _ => salida.push((origen, origen, destino)),
        }
    }
    salida.into_iter().map(|(desde, hasta, destino)| json!({"desde": desde + 1, "hasta": hasta + 1, "destino": destino + 1})).collect()
}

#[cfg_attr(not(windows), allow(dead_code))]
pub(super) struct ExtrasOperativo<'a> {
    pub resumen: Option<&'a [Vec<String>]>,
    pub eliminados: Option<&'a [Vec<Valor>]>,
    pub incluir_regla_alerta: bool,
    pub incluir_duplicados: bool,
    pub origen_xls: bool,
}

#[cfg_attr(not(windows), allow(dead_code))]
pub(super) fn plan(
    insumos: &Insumos,
    c: &Corrida,
    copia: &Path,
    extras: &ExtrasOperativo<'_>,
) -> Value {
    let incluir_regla_alerta = extras.incluir_regla_alerta;
    let incluir_duplicados = extras.incluir_duplicados;
    let resumen = extras.resumen;
    let eliminados = extras.eliminados;
    let hojas: BTreeMap<Estado, &Hoja> = insumos.base.hojas.iter().map(|h| (h.estado, h)).collect();
    let salientes = |e: Estado| -> Vec<u32> {
        let mut filas: Vec<u32> = c
            .filas
            .iter()
            .filter(|f| f.estado != e)
            .filter_map(|f| f.origen.filter(|o| o.0 == e).map(|o| o.1))
            .chain(c.eliminados.iter().filter(|x| x.estado_origen == Some(e)).map(|x| x.fila_base))
            .collect();
        filas.sort_unstable_by(|a, b| b.cmp(a));
        filas
    };
    let (mut insertar, mut altas, mut copiar, mut celdas, mut borrar, mut colores, mut filtros) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    let (mut fechas, mut numeracion, mut columnas_alerta) = (Vec::new(), Vec::new(), Vec::new());
    for (&estado, hoja) in &hojas {
        let nombre = hoja.nombre.as_str();
        let bajan = salientes(estado).len() as u32;
        let propias: Vec<&FilaSalida> = c.filas.iter().filter(|f| f.estado == estado).collect();
        let nuevas = propias.iter().filter(|f| f.origen.is_none_or(|o| o.0 != estado)).count();
        if nuevas > 0 {
            insertar.push(json!({"hoja": nombre, "despues_de": hoja.ultima_fila(), "cantidad": nuevas}));
        }
        // Modelo de formato para las altas: el último registro de la hoja.
        let modelo = hoja.filas.last().map(|f| f.numero);
        let (col_alerta, crear_alerta) = match hoja.columnas.get(&Columna::ReglaAlerta) {
            Some(&idx) => (idx + 1, false),
            None => (hoja.titulos.len().max(1) + 1, true),
        };
        let ancho = if incluir_regla_alerta {
            hoja.titulos.len().max(1).max(col_alerta)
        } else {
            hoja.titulos.len().max(1)
        };
        let contigua = propias
            .iter()
            .enumerate()
            .all(|(idx, f)| f.fila == hoja.fila_encabezado + 1 + idx as u32);
        let mut bloques_color: Vec<(u32, u32, &'static str)> = Vec::new();
        for f in &propias {
            // Fila que ocupa antes de eliminar las salientes.
            let previa = match f.origen {
                Some((e, n)) if e == estado => n,
                _ => f.fila + bajan,
            };
            match f.origen {
                None => altas.push(json!({"hoja": nombre, "fila": previa, "modelo": modelo})),
                Some((e, n)) if e != estado => {
                    if let Some(origen) = hojas.get(&e) {
                        copiar.push(json!({"de_hoja": origen.nombre, "de_fila": n, "a_hoja": nombre, "a_fila": previa,
                            "bloques": bloques(&mapa_columnas(origen, hoja))}));
                    }
                }
                Some(_) => {}
            }
            for (columna, valor) in &f.cambios {
                if *columna == Columna::ReglaAlerta || (*columna == Columna::Numero && contigua) {
                    continue;
                }
                if let Some(&col) = hoja.columnas.get(columna) {
                    celdas.push(celda(nombre, previa, col, valor));
                }
            }
            for (col, valor) in &f.restaurados {
                celdas.push(celda(nombre, previa, *col, valor));
            }
            for columna in COLUMNAS_FECHA {
                if let (Some(&col), Some(Valor::Texto(texto))) = (hoja.columnas.get(&columna), f.valores.get(&columna)) {
                    if !f.cambios.contains_key(&columna) {
                        if let Some(fecha) = crate::texto::fecha(texto) {
                            let mut cambio = celda(nombre, previa, col, &Valor::Fecha(fecha));
                            cambio["formato_solamente"] = json!(true);
                            celdas.push(cambio);
                        }
                    }
                }
            }
            if let Some(color) = f.color {
                let color = match color {
                    Color::Orden => "orden",
                    Color::SoloInforme => "informe",
                };
                match bloques_color.last_mut() {
                    Some((_, hasta, c_ant)) if *c_ant == color && f.fila == *hasta + 1 => *hasta = f.fila,
                    _ => bloques_color.push((f.fila, f.fila, color)),
                }
            }
        }
        for (desde, hasta, color) in bloques_color {
            colores.push(json!({"hoja": nombre, "desde": desde, "hasta": hasta, "columnas": ancho, "color": color}));
        }
        if contigua && !propias.is_empty() {
            if let Some(&col_num) = hoja.columnas.get(&Columna::Numero) {
                numeracion.push(json!({
                    "hoja": nombre,
                    "col": col_num + 1,
                    "desde": hoja.fila_encabezado + 1,
                    "cantidad": propias.len()
                }));
            }
        }
        if incluir_regla_alerta {
            let filas_alerta: Vec<Value> = propias.iter().map(|f| json!({"fila": f.fila, "texto": f.regla_alerta})).collect();
            columnas_alerta.push(json!({
                "hoja": nombre,
                "col": col_alerta,
                "crear": crear_alerta,
                "encabezado_fila": hoja.fila_encabezado,
                "titulo": Columna::ReglaAlerta.titulo(),
                "contigua": contigua,
                "desde": hoja.fila_encabezado + 1,
                "filas": filas_alerta,
            }));
        }
        if bajan > 0 {
            borrar.push(json!({"hoja": nombre, "filas": salientes(estado)}));
        }
        let ultima = propias.iter().map(|f| f.fila).max().unwrap_or(hoja.fila_encabezado);
        for columna in COLUMNAS_FECHA {
            if let Some(&col) = hoja.columnas.get(&columna) {
                fechas.push(json!({"hoja": nombre, "col": col + 1, "desde": hoja.fila_encabezado + 1, "hasta": ultima.max(hoja.fila_encabezado + 1)}));
            }
        }
        filtros.push(json!({"hoja": nombre, "encabezado": hoja.fila_encabezado, "ultima": ultima, "columnas": ancho}));
    }
    let ordenes = c.ordenes.as_ref().map(|(aux, _)| {
        let filas: Vec<Vec<Value>> = aux.filas.iter().map(|f| f.iter().map(valor_json).collect()).collect();
        json!({"nombre": aux.nombre, "filas": filas})
    });
    let eliminados_origen: Vec<Value> = c
        .eliminados
        .iter()
        .filter_map(|e| e.estado_origen.map(|st| json!({"hoja": hojas[&st].nombre, "fila": e.fila_base})))
        .collect();
    let eliminados_json = eliminados.map(|filas| {
        filas.iter().map(|f| f.iter().map(valor_json).collect::<Vec<Value>>()).collect::<Vec<Vec<Value>>>()
    });
    let nombres: Vec<&str> = hojas.values().map(|h| h.nombre.as_str()).collect();
    let resumen_ob = insumos
        .base
        .conservadas
        .iter()
        .find(|n| crate::entrada::plantilla::es_hoja_resumen_ob(n))
        .map(|n| json!({"hoja": n, "fila": 2, "valores": resumen_ob(c)}));
    let duplicados = if incluir_duplicados { crate::duplicados::detectar(c).iter().map(|d| json!([d.grupo_id,d.criterio,d.alcance,d.hoja,d.fila,d.tribunal,d.rit,d.rut,d.nombre,d.residencia,d.clave,d.observacion])).collect::<Vec<_>>() } else { Vec::new() };
    json!({"copia": copia, "origen": if extras.origen_xls { copia.with_file_name(super::ENTRADA_XLS) } else { copia.to_path_buf() }, "origen_xls": extras.origen_xls, "incluir_regla_alerta": incluir_regla_alerta, "incluir_duplicados": incluir_duplicados, "duplicados": duplicados, "duplicados_encabezados": ["GRUPO_ID","CRITERIO","ALCANCE","HOJA","FILA FINAL","TRIBUNAL","RIT","RUT","NOMBRE NNA","RESIDENCIA","CLAVE INGRESO","OBSERVACIÓN"], "hojas": nombres, "insertar": insertar, "altas": altas, "copiar": copiar,
        "celdas": celdas, "borrar": borrar, "eliminados_origen": eliminados_origen,
        "numeracion": numeracion, "columnas_alerta": columnas_alerta,
        "colores": colores, "filtros": filtros, "formato_fechas": fechas, "ordenes": ordenes,
        "eliminados": eliminados_json, "resumen": resumen,
        "conservar": insumos.base.conservadas, "resumen_ob": resumen_ob})
}

/// RESUMEN OB, B a E de la fila 2: total de NNA, con orden de búsqueda, y de esas, causas P y X.
pub(crate) fn resumen_ob(c: &Corrida) -> [u32; 4] {
    let texto = |f: &FilaSalida, col: Columna| f.valores.get(&col).map(|v| crate::texto::normalizar(&v.texto())).unwrap_or_default();
    let con_ob: Vec<_> = c.filas.iter().filter(|f| texto(f, Columna::Orden) == "SI").collect();
    let causa = |letra: char| con_ob.iter().filter(|f| texto(f, Columna::Rit).starts_with(letra)).count() as u32;
    [c.filas.len() as u32, con_ob.len() as u32, causa('P'), causa('X')]
}

#[cfg(windows)]
pub(super) fn aplicar(
    insumos: &Insumos,
    c: &Corrida,
    copia: &Path,
    temporal: &Path,
    cancelar: &AtomicBool,
    extras: &ExtrasOperativo<'_>,
) -> Result<String, String> {
    use std::io::Read;
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    let datos = temporal.join("~plan.json");
    let senal = temporal.join("~cancelar");
    let guion = temporal.join("~operativo.ps1");
    let fallo = |e: std::io::Error| format!("No se pudo preparar Excel: {e}");
    super::crear_nuevo(&datos, &serde_json::to_vec(&plan(insumos, c, copia, extras)).map_err(|e| format!("Plan inválido: {e}"))?)?;
    super::crear_nuevo(&guion, SCRIPT.as_bytes())?;
    let raiz = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".into());
    // El archivo se crea en la carpeta temporal propia de la entrega. La línea de órdenes tiene longitud fija.
    let mut hijo = Command::new(Path::new(&raiz).join("System32\\WindowsPowerShell\\v1.0\\powershell.exe"))
        .args(["-NoProfile", "-NonInteractive", "-Command",
            "$ErrorActionPreference='Stop'; & ([ScriptBlock]::Create((Get-Content -LiteralPath $env:RESIDENCIA_SCRIPT -Raw -Encoding UTF8)))"])
        .env("RESIDENCIA_SCRIPT", &guion)
        .env("RESIDENCIA_PLAN", &datos)
        .env("RESIDENCIA_CANCELAR", &senal)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .creation_flags(0x0800_0000)
        .spawn()
        .map_err(fallo)?;
    let leer = |flujo: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut b = Vec::new();
            if let Some(mut f) = flujo {
                let _ = f.read_to_end(&mut b);
            }
            String::from_utf8_lossy(&b).into_owned()
        })
    };
    let salida = leer(hijo.stdout.take().map(|s| Box::new(s) as Box<dyn Read + Send>));
    let errores = leer(hijo.stderr.take().map(|s| Box::new(s) as Box<dyn Read + Send>));
    let inicio = Instant::now();
    let mut avisado: Option<Instant> = None;
    let estado = loop {
        if let Some(estado) = hijo.try_wait().map_err(fallo)? {
            break estado;
        }
        if avisado.is_none() && (cancelar.load(Ordering::SeqCst) || inicio.elapsed() > PLAZO) {
            // Cancelación cooperativa: el guion cierra Excel antes de salir.
            let _ = std::fs::write(&senal, b"");
            avisado = Some(Instant::now());
        }
        if avisado.is_some_and(|t| t.elapsed() > Duration::from_secs(60)) {
            let _ = hijo.kill();
            let _ = hijo.wait();
            return Err("Excel no respondió. Revisa en el Administrador de tareas si quedó un proceso de Excel oculto.".into());
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let salida = salida.join().unwrap_or_default();
    let errores = errores.join().unwrap_or_default();
    for propio in [&datos, &senal, &guion] {
        let _ = std::fs::remove_file(propio);
    }
    match salida.lines().find(|l| l.starts_with("RESULTADO ")) {
        Some(linea) if estado.success() => Ok(linea.trim_start_matches("RESULTADO ").to_owned()),
        _ => {
            let detalle = errores.lines().find(|l| l.starts_with("Excel no pudo completar")).unwrap_or("Excel no produjo un archivo verificable.");
            Err(format!("El operativo requiere Excel de escritorio. {detalle}"))
        }
    }
}

#[cfg(not(windows))]
pub(super) fn aplicar(_: &Insumos, _: &Corrida, _: &Path, _: &Path, _: &AtomicBool, _: &ExtrasOperativo<'_>) -> Result<String, String> {
    Err("El operativo requiere Windows y Excel de escritorio.".into())
}

/// Relectura sin Excel: cada valor reconocido de cada fila final debe estar donde dice la corrida.
pub(super) fn comprobar(insumos: &Insumos, c: &Corrida, ruta: &Path, incluir_regla_alerta: bool) -> Result<(), String> {
    let leido = crate::entrada::plantilla::leer(ruta)?;
    for hoja in &leido.hojas {
        let esperadas: Vec<&FilaSalida> = c.filas.iter().filter(|f| f.estado == hoja.estado).collect();
        if hoja.filas.len() != esperadas.len() {
            return Err(format!("La hoja {} quedó con {} registros y se esperaban {}.", hoja.nombre, hoja.filas.len(), esperadas.len()));
        }
        for f in esperadas {
            let Some(real) = hoja.filas.iter().find(|x| x.numero == f.fila) else {
                return Err(format!("Falta la fila {} en {}.", f.fila, hoja.nombre));
            };
            for (columna, valor) in &f.valores {
                let obtenido = real.valor(hoja, *columna);
                let coincide = match valor {
                    Valor::Fecha(d) => obtenido.fecha() == Some(*d),
                    otro => obtenido.texto().trim() == otro.texto().trim() || (obtenido.fecha().is_some() && obtenido.fecha() == otro.fecha()),
                };
                // Las fórmulas se recalculan al moverse; solo se exige lo que la corrida escribió o copió como dato.
                if !coincide && f.cambios.contains_key(columna) {
                    return Err(format!("La celda {} de {} fila {} no quedó como se decidió.", columna.titulo(), hoja.nombre, f.fila));
                }
            }
            if incluir_regla_alerta && hoja.columnas.contains_key(&Columna::ReglaAlerta) {
                let obtenida = real.valor(hoja, Columna::ReglaAlerta).texto();
                if obtenida.trim() != f.regla_alerta.trim() {
                    return Err(format!("La regla de alerta de {} fila {} no coincide.", hoja.nombre, f.fila));
                }
            }
        }
    }
    if let Some((esp, _)) = &c.ordenes {
        let Some(real_ord) = &leido.ordenes else {
            return Err("Falta la hoja de órdenes de búsqueda en el operativo.".into());
        };
        if real_ord.filas.len() != esp.filas.len() {
            return Err(format!(
                "La hoja «{}» quedó con {} filas y se esperaban {}.",
                real_ord.nombre,
                real_ord.filas.len(),
                esp.filas.len()
            ));
        }
    }
    let _ = insumos;
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::corrida::{Fuentes, Operador};

    #[test]
    fn el_guion_libera_excel_y_no_envia_ni_guarda_fuera_de_la_copia() {
        assert!(SCRIPT.contains("FinalReleaseComObject") && SCRIPT.contains("$xl.Quit()"));
        assert!(!SCRIPT.to_lowercase().contains(".send("));
        // Evitar regresiones de sintaxis y de orden de hojas (Duplicados va después de Resumen).
        assert!(!SCRIPT.contains("`r`n"), "operativo.ps1 no debe contener `r`n literal");
        let pos_resumen = SCRIPT.find("$r.Name = 'Resumen'").expect("creación Resumen");
        let pos_dup = SCRIPT.find("$dup.Name = 'Duplicados'").expect("creación Duplicados");
        assert!(pos_dup > pos_resumen, "Duplicados debe crearse después de Resumen para ocupar la posición $esperadas");
        assert!(SCRIPT.contains("SaveAs([string]$p.copia, 51)"), "debe convertir .xls con SaveAs 51");
    }

    #[test]
    fn plan_respeta_decision_2c_y_origen_xls() {
        let dir = std::env::temp_dir().join(format!("residencia_plan_2c_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let base = dir.join("base.xlsx");
        let mut wb = rust_xlsxwriter::Workbook::new();
        for nombre in ["CUMPLIMIENTO", "ESPERA"] {
            let h = wb.add_worksheet();
            h.set_name(nombre).unwrap();
            for (c, tit) in [
                "NOMBRE NNA", "RUT NNA", "RIT CAUSA", "TRIBUNAL COMPETENTE", "NOMBRE RESIDENCIA",
                "FECHA NACIMIENTO", "EDAD", "ORDEN DE BÚSQUEDA", "FECHA FICHA INDIVIDUAL",
                "MEDIDA AMBULATORIA", "ÚLTIMA REVISIÓN CSMP", "JURISDICCIÓN",
            ]
            .iter()
            .enumerate()
            {
                h.write_string(0, c as u16, *tit).unwrap();
            }
            h.write_string(1, 0, "Persona Duplicada Uno").unwrap();
            h.write_string(1, 1, "11111111-2").unwrap();
            h.write_string(1, 2, "P-1-2099").unwrap();
            h.write_string(1, 3, "Juzgado Sintético").unwrap();
            h.write_string(1, 4, "Aurora").unwrap();
            h.write_string(1, 7, if nombre == "CUMPLIMIENTO" { "SI" } else { "NO" }).unwrap();
            h.write_string(1, 9, "NO").unwrap();
        }
        for nombre in ["NNA Migrantes", "RESUMEN OB"] {
            wb.add_worksheet().set_name(nombre).unwrap().write_string(0, 0, "DATO").unwrap();
        }
        wb.save(&base).unwrap();
        let leg = dir.join("legado.xlsx");
        let mut wbl = rust_xlsxwriter::Workbook::new();
        for (nombre, extra) in [
            ("Cumplimiento", ["FEC. INGRESO EFECTIVO", "FEC. EGRESO PROYECTADO", "DÍAS DE CUMPLIMIENTO", "DÍAS PARA EGRESAR"]),
            ("Espera", ["T ESPERA", "REVISIÓN", "DURACIÓN", "PROXS. AUDS."]),
        ] {
            let h = wbl.add_worksheet();
            h.set_name(nombre).unwrap();
            let cab = [
                "RIT", "TRIBUNAL", "RUT", "NOMBRE", "NACIONALIDAD / PAÍS", "TIPO", "SEXO", "DERIVACIÓN", "CURADOR",
                "FEC. RESOLUCIÓN", "80 BIS", "FEC. NACIMIENTO", "EDAD", "FEC. ACT. F. INDIVIDUAL", "FEC. ACT. F. AMBULATORIA",
                "FEC. ACT. F. FAE/FAS", "FEC. OÍDO", extra[0], extra[1], extra[2], extra[3],
            ];
            for (c, tit) in cab.iter().enumerate() {
                h.write_string(0, c as u16, *tit).unwrap();
            }
            h.write_string(1, 0, "P-1-2099").unwrap();
            h.write_string(1, 1, "Juzgado Sintético").unwrap();
            h.write_string(1, 2, "11111111-2").unwrap();
            h.write_string(1, 3, "Persona Duplicada Uno").unwrap();
            h.write_string(1, 7, "Aurora").unwrap();
        }
        wbl.save(&leg).unwrap();
        let insumos = crate::corrida::cargar(&Fuentes { base, capturas: vec![], legado: Some(leg), control_previo: None }).unwrap();
        let corrida = crate::corrida::evaluar(&insumos, NaiveDate::from_ymd_opt(2026, 10, 31).unwrap(), &Operador::default()).unwrap();
        let copia = dir.join("Informe Residencia 20261031.xlsx");

        let rev = plan(
            &insumos,
            &corrida,
            &copia,
            &ExtrasOperativo {
                resumen: None,
                eliminados: None,
                incluir_regla_alerta: true,
                incluir_duplicados: true,
                origen_xls: true,
            },
        );
        assert_eq!(rev["incluir_duplicados"], json!(true));
        assert_eq!(rev["duplicados"].as_array().unwrap().len(), 2);
        assert_eq!(rev["duplicados_encabezados"].as_array().unwrap().len(), 12);
        assert_eq!(rev["origen_xls"], json!(true));
        assert!(rev["origen"].as_str().unwrap().ends_with("~entrada.xls"));

        let limpio = plan(
            &insumos,
            &corrida,
            &copia,
            &ExtrasOperativo {
                resumen: None,
                eliminados: None,
                incluir_regla_alerta: false,
                incluir_duplicados: false,
                origen_xls: false,
            },
        );
        assert_eq!(limpio["incluir_duplicados"], json!(false));
        assert!(limpio["duplicados"].as_array().unwrap().is_empty());
        assert_eq!(limpio["incluir_regla_alerta"], json!(false));
        assert_eq!(limpio["origen_xls"], json!(false));
        // Envío limpio: Migrantes y RESUMEN OB viajan; B a E de RESUMEN OB se recalculan.
        assert_eq!(limpio["conservar"], json!(["NNA Migrantes", "RESUMEN OB"]));
        assert_eq!(limpio["resumen_ob"]["hoja"], json!("RESUMEN OB"));
        assert_eq!(limpio["resumen_ob"]["valores"], json!([corrida.filas.len(), 1, 1, 0]));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
