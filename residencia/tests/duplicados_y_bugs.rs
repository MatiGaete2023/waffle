//! Pruebas de regresión para Agente B: duplicados (Decisión 2C), métricas en Control,
//! R-01 (`persona_por_rut` SHA-256 + `RUT (->RCEI)`) y R-02 (aislamiento de bitácoras sin `person_id`).

mod comun;

use calamine::{open_workbook, Reader, Xlsx};
use chrono::NaiveDate;
use comun::*;
use flow_residencia::corrida::{self, Fuentes, Operador};
use flow_residencia::duplicados;
use flow_residencia::entrada::plantilla::Columna;
use flow_residencia::entrada::waffle;
use flow_residencia::salida::control;
use flow_residencia::valor::Valor;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::{Cursor, Read, Write};
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};

fn variante_zip(origen: &[u8], csv: impl Fn(&str, String) -> String) -> Vec<u8> {
    let mut zip = ZipArchive::new(Cursor::new(origen)).unwrap();
    let mut entradas: Vec<(String, Vec<u8>)> = (0..zip.len())
        .map(|i| {
            let mut e = zip.by_index(i).unwrap();
            let mut b = Vec::new();
            e.read_to_end(&mut b).unwrap();
            (e.name().to_owned(), b)
        })
        .collect();
    for (n, b) in &mut entradas {
        if n.ends_with(".csv") {
            *b = csv(n, String::from_utf8(b.clone()).unwrap()).into_bytes();
        }
    }
    let mut m: Value = serde_json::from_slice(&entradas.iter().find(|e| e.0 == "manifest.json").unwrap().1).unwrap();
    for f in m["files"].as_array_mut().unwrap() {
        let b = &entradas.iter().find(|e| f["path"] == e.0.as_str()).unwrap().1;
        f["bytes"] = json!(b.len());
        f["sha256"] = json!(format!("{:x}", Sha256::digest(b)));
        if f["path"].as_str().is_some_and(|p| p.ends_with(".csv")) {
            let filas = String::from_utf8_lossy(b).lines().filter(|l| !l.trim().is_empty()).count().saturating_sub(1);
            f["rows"] = json!(filas);
        }
    }
    entradas.iter_mut().find(|e| e.0 == "manifest.json").unwrap().1 = serde_json::to_vec(&m).unwrap();
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    for (n, b) in &entradas {
        out.start_file(n, SimpleFileOptions::default()).unwrap();
        out.write_all(b).unwrap();
    }
    out.finish().unwrap().into_inner()
}

fn parse_csv_line(linea: &str) -> Vec<String> {
    let mut campos = Vec::new();
    let mut actual = String::new();
    let mut chars = linea.chars().peekable();
    let mut en_comillas = false;
    while let Some(c) = chars.next() {
        if en_comillas {
            if c == '"' {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    actual.push('"');
                } else {
                    en_comillas = false;
                }
            } else {
                actual.push(c);
            }
        } else if c == '"' {
            en_comillas = true;
        } else if c == ',' {
            campos.push(std::mem::take(&mut actual));
        } else {
            actual.push(c);
        }
    }
    campos.push(actual);
    campos
}

fn format_csv_line(campos: &[String]) -> String {
    campos
        .iter()
        .map(|c| {
            if c.contains(',') || c.contains('"') || c.contains('\n') {
                format!("\"{}\"", c.replace('"', "\"\""))
            } else {
                c.clone()
            }
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn transformar_csv(contenido: &str, mut f: impl FnMut(&[String], &mut Vec<String>) -> bool) -> String {
    let mut lineas = contenido.lines();
    let Some(cab) = lineas.next() else { return String::new() };
    let headers = parse_csv_line(cab);
    let mut out = vec![cab.to_string()];
    for l in lineas {
        if l.trim().is_empty() {
            continue;
        }
        let mut row = parse_csv_line(l);
        if f(&headers, &mut row) {
            out.push(format_csv_line(&row));
        }
    }
    out.join("\n") + "\n"
}

#[test]
fn duplicados_detecta_los_tres_criterios_sin_duplicar_grupos_y_control_los_consigna() {
    let dir = temporal("duplicados_control");
    let ruta_base = dir.join("base.xlsx");
    base(
        &ruta_base,
        vec![
            // Grupo 1 (crítico): RUT + NOMBRE cruzado Cumplimiento y Espera (NO debe repetirse como MISMO NOMBRE)
            fila("Ana Maria Perez Soto", "11111111-2", "P-1-2099", "Aurora"),
            // Grupo 2: MISMO RUT con distinto nombre en SOLO CUMPLIMIENTO
            fila("Luis Gomez Vera", "22222222-3", "P-2-2099", "Aurora"),
            fila("Luis Gomes Vera", "22222222-3", "P-3-2099", "Aurora"),
            // Caso único sin duplicados
            fila("Sofia Unica Rojas", "44444444-5", "P-7-2099", "Aurora"),
        ],
        vec![
            fila("Ana Maria Perez Soto", "11111111-2", "P-4-2099", "Boreal"),
            // Grupo 3: MISMO NOMBRE con 0-0 en SOLO ESPERA
            fila("Pedro Andres Silva", "33333333-4", "P-5-2099", "Boreal"),
            fila("Pedro Andres Silva", "0-0", "P-6-2099", "Boreal"),
        ],
        &["Aurora", "Boreal"],
    );
    let ruta_leg = dir.join("legado.xlsx");
    consolidado(
        &ruta_leg,
        &[
            ["Ana Maria Perez Soto", "11111111-2", "Aurora", "", ""],
            ["Luis Gomez Vera", "22222222-3", "Aurora", "", ""],
            ["Luis Gomes Vera", "22222222-3", "Aurora", "", ""],
            ["Sofia Unica Rojas", "44444444-5", "Aurora", "", ""],
        ],
        &[
            ["Ana Maria Perez Soto", "11111111-2", "Boreal", "", ""],
            ["Pedro Andres Silva", "33333333-4", "Boreal", "", ""],
            ["Pedro Andres Silva", "0-0", "Boreal", "", ""],
        ],
    );
    let insumos = corrida::cargar(&Fuentes { base: ruta_base, capturas: vec![], legado: Some(ruta_leg), control_previo: None }).unwrap();
    let corrida = corrida::evaluar(&insumos, NaiveDate::from_ymd_opt(2026, 10, 31).unwrap(), &Operador::default()).unwrap();

    let dups = duplicados::detectar(&corrida);
    assert_eq!(duplicados::resumen(&dups), (3, 6), "{dups:#?}");
    assert_eq!(dups.len(), 6, "no debe duplicar el grupo RUT + NOMBRE bajo MISMO NOMBRE");

    // Orden esperado: primero CUMPLIMIENTO Y ESPERA, luego SOLO CUMPLIMIENTO, luego SOLO ESPERA.
    assert_eq!(dups[0].grupo_id, "DUP-0001");
    assert_eq!(dups[0].criterio, "RUT + NOMBRE");
    assert_eq!(dups[0].alcance, "CUMPLIMIENTO Y ESPERA");
    assert_eq!(dups[1].grupo_id, "DUP-0001");

    assert_eq!(dups[2].grupo_id, "DUP-0002");
    assert_eq!(dups[2].criterio, "MISMO RUT");
    assert_eq!(dups[2].alcance, "SOLO CUMPLIMIENTO");
    assert_eq!(dups[3].grupo_id, "DUP-0002");

    assert_eq!(dups[4].grupo_id, "DUP-0003");
    assert_eq!(dups[4].criterio, "MISMO NOMBRE");
    assert_eq!(dups[4].alcance, "SOLO ESPERA");
    assert_eq!(dups[5].grupo_id, "DUP-0003");

    // Control Residencia siempre incluye la hoja Duplicados y sus métricas en Resumen.
    let ctrl = dir.join("Control Residencia 20261031.xlsx");
    control::escribir(&insumos, &corrida, "ENT-1", "Informe.xlsx", "abc", &ctrl).unwrap();
    let mut libro: Xlsx<_> = open_workbook(&ctrl).unwrap();
    assert!(libro.sheet_names().iter().any(|s| s == "Duplicados"));
    let hoja_dup = libro.worksheet_range("Duplicados").unwrap();
    assert_eq!(hoja_dup.height(), 7, "1 encabezado + 6 filas de duplicados");
    assert_eq!(hoja_dup.width(), 12);

    let resumen = control::resumen(&corrida, "ENT-1", "Informe.xlsx", Some("abc"), "base");
    let campo = |k: &str| resumen.iter().find(|f| f[0].texto() == k).unwrap()[1].texto();
    assert_eq!(campo("Grupos duplicados (Nombre/RUT)"), "3");
    assert_eq!(campo("Filas involucradas en duplicados"), "6");
}

#[test]
fn r01_id_persona_verificada_usa_hash_sha256_y_reconoce_rut_rcei() {
    let orig = std::fs::read(dato("captura_espera.zip")).unwrap();
    let modificado = variante_zip(&orig, |nombre, texto| {
        if !nombre.ends_with("registros.csv") {
            return texto;
        }
        transformar_csv(&texto, |headers, row| {
            if let Some(i) = headers.iter().position(|h| h == "person_id") {
                row[i].clear();
            }
            if let Some(i) = headers.iter().position(|h| h == "normalized_json") {
                row[i] = "{}".into();
            }
            if let Some(i) = headers.iter().position(|h| h == "raw_json") {
                let mut v: Value = serde_json::from_str(&row[i]).unwrap();
                if let Some(obj) = v.as_object_mut() {
                    obj.remove("RUT");
                    obj.remove("RUT NNA");
                    obj.remove("RUT DEL NNA");
                    obj.insert("RUT (->RCEI)".into(), json!("11.111.111-2"));
                }
                row[i] = serde_json::to_string(&v).unwrap();
            }
            true
        })
    });
    let captura = flow_csmp::leer_captura(&modificado).unwrap();
    let fila = captura.filas("registros").next().unwrap();
    let id = waffle::id_persona_verificada(fila);
    let esperado = flow_csmp::persona_por_rut(&flow_csmp::rut_canonico("11.111.111-2"));
    assert_eq!(id, esperado);
    assert!(id.starts_with("rut-") && id.len() == 24, "debe ser rut-<20 hex>, obtuvo {id}");
    assert!(!id.contains("11111111"), "nunca debe exponer el RUT en claro");
}

#[test]
fn r02_bitacoras_de_otros_ingresos_no_se_mezclan_si_person_id_esta_vacio() {
    let dir = temporal("r02_aislamiento");
    let orig_cump = std::fs::read(dato("captura_cumplimiento.zip")).unwrap();
    let orig_esp = std::fs::read(dato("captura_espera.zip")).unwrap();

    // Dos NNA verificados de causas distintas en el mismo tribunal sin person_id y con RUT 0-0.
    // Eliminamos las bitácoras propias de ingreso-B1 conservando las de ingreso-A1 (28-10-2026);
    // ingreso-B1 NO debe heredar la bitácora de otro niño.
    let limpiar_identidad = |nombre: &str, texto: String| -> String {
        if nombre.ends_with("registros.csv") {
            return transformar_csv(&texto, |headers, row| {
                if let Some(i) = headers.iter().position(|h| h == "person_id") {
                    row[i].clear();
                }
                for col in ["normalized_json", "raw_json"] {
                    if let Some(i) = headers.iter().position(|h| h == col) {
                        if let Ok(mut v) = serde_json::from_str::<Value>(&row[i]) {
                            if let Some(obj) = v.as_object_mut() {
                                for k in ["RUT", "RUT NNA", "RUT DEL NNA", "RUT (->RCEI)"] {
                                    if obj.contains_key(k) {
                                        obj.insert(k.into(), json!("0-0"));
                                    }
                                }
                            }
                            row[i] = serde_json::to_string(&v).unwrap();
                        }
                    }
                }
                true
            });
        }
        if nombre.ends_with("bitacoras.csv") {
            return transformar_csv(&texto, |headers, row| {
                let idx_ing = headers.iter().position(|h| h == "ingreso_id").unwrap();
                row[idx_ing] != "ingreso-B1"
            });
        }
        texto
    };

    let zip_cump = dir.join("cump_sin_id.zip");
    let zip_esp = dir.join("esp_sin_id.zip");
    std::fs::write(&zip_cump, variante_zip(&orig_cump, limpiar_identidad)).unwrap();
    std::fs::write(&zip_esp, variante_zip(&orig_esp, limpiar_identidad)).unwrap();

    let insumos = corrida::cargar(&Fuentes {
        base: dato("plantilla_ficticia.xlsx"),
        capturas: vec![zip_esp, zip_cump],
        legado: None,
        control_previo: None,
    })
    .unwrap();
    let c = corrida::evaluar(&insumos, NaiveDate::from_ymd_opt(2026, 10, 31).unwrap(), &Operador::default()).unwrap();
    let b1 = c
        .filas
        .iter()
        .find(|f| f.clave.as_ref().is_some_and(|k| k.ingreso == "ingreso-B1"))
        .expect("ingreso-B1 vinculado");
    assert_ne!(
        b1.valores.get(&Columna::Revision).and_then(Valor::fecha),
        NaiveDate::from_ymd_opt(2026, 10, 28),
        "ingreso-B1 no debe heredar bitácoras de otro NNA cuando ambos carecen de person_id y RUT"
    );
}
