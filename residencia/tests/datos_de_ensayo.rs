//! T01 · Las entradas ficticias existen, las acepta el lector de Waffle y contienen el caso del §8.

use calamine::{open_workbook, Data, Reader, Xlsx};
use chrono::NaiveDate;
use flow_rust::captura::{leer_captura, revision::Revision, Captura};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::PathBuf;

fn dato(nombre: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/datos").join(nombre)
}

fn captura(nombre: &str) -> Captura {
    let bytes = std::fs::read(dato(nombre)).unwrap_or_else(|e| panic!("{nombre}: {e}"));
    leer_captura(&bytes).unwrap_or_else(|e| panic!("{nombre}: {e}"))
}

fn esperado() -> Value {
    serde_json::from_slice(&std::fs::read(dato("esperado_s8.json")).unwrap()).unwrap()
}

#[test]
fn las_capturas_traen_una_causa_compartida_y_dos_ingresos_de_un_nna() {
    let mut filas = BTreeSet::new();
    for nombre in ["captura_espera.zip", "captura_cumplimiento.zip"] {
        let c = captura(nombre);
        for r in c.filas("registros") {
            if matches!(r.get("record_type"), "ESPERA" | "CUMPLIMIENTO") {
                assert_eq!(r.get("identity_status"), "VERIFICADA");
                filas.insert(["cause_id", "person_id", "ingreso_id", "record_type"].map(|k| r.get(k).to_owned()));
            }
        }
    }
    let f = |p: &str, i: &str, t: &str| ["causa-C1", p, i, t].map(str::to_owned);
    assert_eq!(
        filas,
        BTreeSet::from([
            f("persona-A", "ingreso-A1", "ESPERA"),
            f("persona-A", "ingreso-A2", "CUMPLIMIENTO"),
            f("persona-B", "ingreso-B1", "CUMPLIMIENTO"),
        ])
    );
}

#[test]
fn waffle_acredita_al_centro_exactamente_las_fechas_del_caso() {
    let corte: NaiveDate = "2026-10-31".parse().unwrap();
    let mut centro: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut otras: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for nombre in ["captura_espera.zip", "captura_cumplimiento.zip"] {
        let c = captura(nombre);
        let revision = Revision::al_corte(&c, corte);
        for e in c.filas("bitacoras") {
            let destino = if revision.acredita_centro(e) { &mut centro } else { &mut otras };
            destino.entry(e.get("ingreso_id").into()).or_default().insert(e.get("event_at").into());
        }
    }
    for fila in esperado()["filas"].as_array().unwrap() {
        let id = fila["ingreso_id"].as_str().unwrap();
        for (campo, mapa) in [("centro_acreditado", &centro), ("otra_entidad", &otras)] {
            let quiero: BTreeSet<String> =
                fila[campo].as_array().unwrap().iter().map(|v| v.as_str().unwrap().into()).collect();
            assert_eq!(mapa.get(id).cloned().unwrap_or_default(), quiero, "{id} {campo}");
        }
    }
}

#[test]
fn la_captura_de_espera_trae_la_orden_y_el_historico_de_a() {
    let c = captura("captura_espera.zip");
    let ordenes: Vec<_> = c
        .filas("historia_tramites")
        .filter(|t| t.get("description").contains("Orden de Búsqueda"))
        .collect();
    assert_eq!(ordenes.len(), 1);
    assert_eq!((ordenes[0].get("event_at"), ordenes[0].get("scope"), ordenes[0].get("ingreso_id")), ("2026-10-15", "CAUSA", ""));
    assert!(ordenes[0].get("reference").contains("Persona Ficticia A"));
    let historico: Vec<_> = c.filas("historico_proteccion").collect();
    assert_eq!(historico.len(), 1);
    let h = historico[0];
    assert_eq!(
        ["person_id", "program_name", "egreso_date", "egreso_cause", "ownership"].map(|k| h.get(k)),
        ["persona-A", "PRM Ejemplo", "--", "SIN INFORMACIÓN", "VERIFICADA"]
    );
}

fn encabezados(libro: &mut Xlsx<std::io::BufReader<std::fs::File>>, hoja: &str) -> Vec<String> {
    let rango = libro.worksheet_range(hoja).unwrap();
    rango.rows().next().unwrap().iter().map(ToString::to_string).collect()
}

#[test]
fn la_plantilla_reproduce_la_estructura_y_los_valores_base() {
    let mut libro: Xlsx<_> = open_workbook(dato("plantilla_ficticia.xlsx")).unwrap();
    assert_eq!(
        libro.sheet_names(),
        ["CUMPLIMIENTO", "ESPERA", "NNA con Orden de Busqueda", "RES-CUPOS-M.EDAD-EMB. PEND"]
    );
    let cumplimiento = encabezados(&mut libro, "CUMPLIMIENTO");
    let espera = encabezados(&mut libro, "ESPERA");
    // H, I, Q, V y W en la misma letra en ambas hojas; la justificación (Y) solo en Espera.
    for h in [&cumplimiento, &espera] {
        assert_eq!(
            [7, 8, 16, 21, 22].map(|i| h[i].as_str()),
            ["FECHA NACIMIENTO", "EDAD", "ORDEN DE BÚSQUEDA", "MEDIDA AMBULATORIA", "ÚLTIMA REVISIÓN CSMP"]
        );
        assert!(h.iter().any(|t| t == "OBSERVACIÓN MANUAL"));
    }
    assert_eq!(espera[24], "JUSTIFICACIÓN ESPERA");
    assert!(!cumplimiento.iter().any(|t| t == "JUSTIFICACIÓN ESPERA"));
    assert_eq!(encabezados(&mut libro, "NNA con Orden de Busqueda").len(), 20);

    let mut vistas = 0;
    for fila in esperado()["filas"].as_array().unwrap() {
        let rango = libro.worksheet_range(fila["hoja"].as_str().unwrap()).unwrap();
        let ficha = format!("FICHA-{}", fila["ingreso_id"].as_str().unwrap());
        let valores = rango.rows().find(|r| r[23].to_string() == ficha);
        let valores = valores.unwrap_or_else(|| panic!("falta {ficha}"));
        let texto = |i: usize| match &valores[i] {
            Data::Empty => Value::Null,
            Data::DateTime(d) => Value::from(d.as_datetime().unwrap().date().to_string()),
            Data::Float(n) => Value::from(*n as i64),
            otro => Value::from(otro.to_string()),
        };
        for (letra, col) in [("H", 7), ("I", 8), ("Q", 16), ("V", 21), ("W", 22)] {
            assert_eq!(texto(col), fila["base"][letra], "{ficha} columna {letra}");
        }
        vistas += 1;
    }
    assert_eq!(vistas, 3);
}

#[test]
fn la_plantilla_trae_notas_en_w_en_ambas_hojas() {
    let archivo = std::fs::File::open(dato("plantilla_ficticia.xlsx")).unwrap();
    let mut zip = zip::ZipArchive::new(archivo).unwrap();
    let nombres: Vec<String> = zip.file_names().filter(|n| n.starts_with("xl/comments")).map(String::from).collect();
    assert_eq!(nombres.len(), 2, "{nombres:?}");
    let mut todo = String::new();
    for n in nombres {
        zip.by_name(&n).unwrap().read_to_string(&mut todo).unwrap();
    }
    assert!(todo.contains("Nota ficticia de A1") && todo.contains("Nota ficticia de A2"));
    assert_eq!(todo.matches(r#"ref="W2""#).count(), 2);
}
