//! T04 · Libro base, catálogo, normalizaciones y consolidación de Excel (P02, P14).
//! La paridad se porta desde `docs/residencia/Analisis_Codex.md`: el código legado no está disponible.

use informe_residencia::entrada::{legado, plantilla};
use informe_residencia::texto;
use rust_xlsxwriter::Workbook;
use std::path::{Path, PathBuf};

fn dato(nombre: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/datos").join(nombre)
}

fn temporal(nombre: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("residencia_{nombre}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn libro(ruta: &Path, hojas: &[(&str, Vec<Vec<&str>>)]) {
    let mut l = Workbook::new();
    for (nombre, filas) in hojas {
        let h = l.add_worksheet();
        h.set_name(*nombre).unwrap();
        for (r, fila) in filas.iter().enumerate() {
            for (c, v) in fila.iter().enumerate().filter(|(_, v)| !v.is_empty()) {
                h.write_string(r as u32, c as u16, *v).unwrap();
            }
        }
    }
    l.save(ruta).unwrap();
}

// ── Normalizaciones y similitud ─────────────────────────────────────────────

#[test]
fn p14_normaliza_nombre_rut_y_tribunal_como_el_comparador() {
    assert_eq!(texto::nombre("Persona  (alias (otro)) Ñandú_x000D_Árbol"), "PERSONA NANDU ARBOL");
    assert_eq!(texto::rut_utilizable("11.111.111-2"), "111111112");
    assert_eq!(texto::rut_utilizable("12-3"), "");
    assert_eq!(texto::rut_utilizable("0000000-0"), "");
    assert_eq!(texto::tribunal("Juzgado de Familia de Los Ángeles"), texto::tribunal("JF LOS ANGELES"));
    assert_eq!(texto::tribunal("Juzgado Sta. Juana"), texto::tribunal("Santa Juana"));
    assert_ne!(texto::tribunal("Juzgado Ficticio"), texto::tribunal("Juzgado Inventado"));
}

#[test]
fn p14_la_similitud_de_nombres_replica_sequencematcher_en_el_limite() {
    // Valores de difflib.SequenceMatcher(None, a, b).ratio() de Python 3.13.
    for (a, b, esperado) in [
        ("abcd", "bcde", 0.75),
        ("MARIA ANTONIETA PEREZ SOTO", "MARIA ANTONIETA PERES SOTO", 0.9615384615384616),
        ("JUAN PEREZ SOTO A", "JUAN PEREZ SOTA A", 0.9411764705882353),
        ("ABCDEFGHIJKLMNOPQRST", "ABCDEFGHIJKLMNOPQRSX", 0.95),
        ("qabxcd", "abycdf", 0.6666666666666666),
        ("", "", 1.0),
    ] {
        assert!((texto::similitud(a, b) - esperado).abs() < 1e-12, "{a} / {b}: {}", texto::similitud(a, b));
    }
}

#[test]
fn p14_la_similitud_de_residencias_compara_conjuntos_de_palabras() {
    assert_eq!(texto::similitud_palabras("Residencia de la Aurora Austral", "AURORA AUSTRAL"), 1.0);
    assert!((texto::similitud_palabras("UNO DOS TRES CUATRO CINCO", "UNO DOS TRES CUATRO") - 0.8).abs() < 1e-12);
    assert_eq!(texto::similitud_palabras("RESIDENCIA", "RESIDENCIA"), 0.0);
}

#[test]
fn interpreta_las_fechas_admitidas() {
    let f = |s: &str| texto::fecha(s).map(|d| d.to_string());
    for s in ["01-11-2010", "1/11/2010", "01-11-10", "2010-11-01", "2010-11-01T00:00:00"] {
        assert_eq!(f(s).as_deref(), Some("2010-11-01"), "{s}");
    }
    for s in ["", "NO POSEE", "31-02-2020", "2010", "11-2010"] {
        assert_eq!(f(s), None, "{s}");
    }
}

// ── Libro base ──────────────────────────────────────────────────────────────

#[test]
fn p14_lee_la_base_por_encabezado_y_registra_la_celda_real() {
    let base = plantilla::leer(&dato("plantilla_ficticia.xlsx")).unwrap();
    let nombres: Vec<_> = base.hojas.iter().map(|h| (h.estado, h.nombre.as_str(), h.filas.len())).collect();
    assert_eq!(
        nombres,
        [(plantilla::Estado::Cumplimiento, "CUMPLIMIENTO", 2), (plantilla::Estado::Espera, "ESPERA", 1)]
    );
    let espera = &base.hojas[1];
    use plantilla::Columna::*;
    for (columna, letra) in [(Nacimiento, "H"), (Edad, "I"), (Orden, "Q"), (FichaIndividual, "R"), (Ambulatoria, "V"), (Revision, "W"), (Justificacion, "Y")] {
        assert_eq!(espera.letra(columna).as_deref(), Some(letra), "{columna:?}");
    }
    let fila = &espera.filas[0];
    assert_eq!(fila.numero, 2);
    assert_eq!(fila.texto(espera, Rut), "11111111-2");
    assert_eq!(fila.texto(espera, Residencia), "RESIDENCIA FICTICIA UNO");
    assert_eq!(base.ordenes.as_ref().unwrap().filas[0].len(), 20);
    assert_eq!(base.catalogo.as_ref().unwrap().filas.len(), 3, "encabezado y dos residencias");
}

#[test]
fn resuelve_encabezados_renombrados_reordenados_y_con_titulos_previos_e_informa_los_desconocidos() {
    let dir = temporal("base");
    let ruta = dir.join("base.xlsx");
    let titulos = vec!["Observaciones propias", "Rut del NNA ", "NOMBRE NNA", "Tribunal Competente", "Nombre de la Residencia", "NOMBRE RESIDENCIA", "RIT causa", "F. Nacimiento"];
    let fila = vec!["texto", "11111111-2", "Persona Ficticia", "Juzgado Ficticio", "", "UNO", "P-1-2026", "01-11-2010"];
    let hoja = vec![vec!["Informe de ejemplo"], vec![], titulos.clone(), fila, vec![], vec!["", "", "", "", "", "", "", "Nota al pie"]];
    libro(&ruta, &[("Espera", hoja.clone()), ("Cumplimiento ", vec![titulos])]);
    let base = plantilla::leer(&ruta).unwrap();
    let espera = base.hojas.iter().find(|h| h.estado == plantilla::Estado::Espera).unwrap();
    assert_eq!((espera.fila_encabezado, espera.filas.len(), espera.filas[0].numero), (3, 1, 4), "el pie no es un registro");
    assert_eq!(espera.letra(plantilla::Columna::Rut).as_deref(), Some("B"));
    assert!(espera.desconocidas.contains(&"Observaciones propias".to_owned()), "{:?}", espera.desconocidas);
    assert!(espera.faltantes().contains(&plantilla::Columna::Orden));
}

#[test]
fn explica_que_falta_cuando_la_base_no_sirve() {
    let dir = temporal("base_mala");
    let ruta = dir.join("base.xlsx");
    libro(&ruta, &[("Espera", vec![vec!["NOMBRE NNA", "RUT NNA"]])]);
    let error = plantilla::leer(&ruta).unwrap_err();
    assert!(error.contains("CUMPLIMIENTO") || error.contains("Cumplimiento"), "{error}");
    libro(&ruta, &[("Espera", vec![vec!["NOMBRE NNA", "RUT NNA"]]), ("Cumplimiento", vec![vec!["x"]])]);
    let error = plantilla::leer(&ruta).unwrap_err();
    assert!(error.contains("TRIBUNAL") && error.contains("RESIDENCIA"), "{error}");
}

// ── Consolidador ────────────────────────────────────────────────────────────

const COMUNES: [&str; 17] = [
    "RIT", "TRIBUNAL", "RUT", "NOMBRE", "NACIONALIDAD / PAÍS", "TIPO", "SEXO", "DERIVACIÓN", "CURADOR",
    "FEC. RESOLUCIÓN", "80 BIS", "FEC. NACIMIENTO", "EDAD", "FEC. ACT. F. INDIVIDUAL", "FEC. ACT. F. AMBULATORIA",
    "FEC. ACT. F. FAE/FAS", "FEC. OÍDO",
];

fn exportacion(estado: &str, filas: &[[&'static str; 3]]) -> Vec<Vec<&'static str>> {
    let extra: [&str; 4] = if estado == "Espera" {
        ["T ESPERA", "REVISIÓN", "DURACIÓN", "PROXS. AUDS."]
    } else {
        ["FEC. INGRESO EFECTIVO", "FEC. EGRESO PROYECTADO", "DÍAS DE CUMPLIMIENTO", "DÍAS PARA EGRESAR"]
    };
    let titulo = if estado == "Espera" { "Informe de Ingresos en Lista de Espera" } else { "Informe de Ingresos en Lista de Cumplimiento" };
    let mut hoja = vec![vec!["Poder Judicial ficticio"], vec![titulo], [&COMUNES[..], &extra[..]].concat()];
    for [rit, rut, nombre] in filas {
        let mut f = vec![""; 21];
        (f[0], f[1], f[2], f[3], f[7]) = (rit, "Juzgado Ficticio", rut, nombre, "RESIDENCIA FICTICIA UNO");
        hoja.push(f);
    }
    hoja
}

#[test]
fn p02_consolida_ambos_estados_omite_temporales_y_anteriores_y_marca_duplicados() {
    let dir = temporal("legado");
    std::fs::create_dir_all(dir.join("sub")).unwrap();
    std::fs::create_dir_all(dir.join("Archivos etiquetados")).unwrap();
    libro(&dir.join("espera.xlsx"), &[("Hoja1", exportacion("Espera", &[["P-1", "11111111-2", "Persona Ficticia A"]]))]);
    libro(
        &dir.join("sub/cumplimiento.xlsx"),
        &[("Hoja1", exportacion("Cumplimiento", &[["P-2", "22222222-3", "Persona Ficticia B"], ["P-1", "11.111.111-2", "PERSONA FICTICIA A"]]))],
    );
    for ignorado in ["~$temporal.xlsx", "Registros consolidados 2.xlsx", "Archivos etiquetados/otro.xlsx"] {
        std::fs::write(dir.join(ignorado), b"ilegible").unwrap();
    }
    let c = legado::consolidar(&dir).unwrap();
    assert_eq!((c.espera.len(), c.cumplimiento.len(), c.grupos_duplicados, c.duplicados.len()), (1, 2, 1, 2));
    assert_eq!(c.archivos.len(), 2);
    // Simular no escribe nada; guardar elige un nombre libre.
    assert!(!dir.join("Registros consolidados.xlsx").exists());
    let primero = legado::guardar(&c, &dir).unwrap();
    let segundo = legado::guardar(&c, &dir).unwrap();
    assert_eq!(primero.file_name().unwrap(), "Registros consolidados.xlsx");
    assert_eq!(segundo.file_name().unwrap(), "Registros consolidados 3.xlsx", "el 2 ya existe");
    let releido = legado::leer_consolidado(&primero).unwrap();
    assert_eq!((releido.espera.len(), releido.cumplimiento.len()), (1, 2));
}

#[test]
fn p02_un_lote_defectuoso_informa_todos_los_errores_y_no_consolida() {
    let dir = temporal("legado_malo");
    libro(&dir.join("bueno.xlsx"), &[("Hoja1", exportacion("Espera", &[["P-1", "11111111-2", "A"]]))]);
    let mut incompleto = exportacion("Espera", &[["P-1", "11111111-2", "A"]]);
    incompleto[2].pop();
    libro(&dir.join("incompleto.xlsx"), &[("Hoja1", incompleto)]);
    let mut contradictorio = exportacion("Espera", &[["P-1", "11111111-2", "A"]]);
    contradictorio[1] = vec!["Informe de Ingresos en Lista de Cumplimiento"];
    libro(&dir.join("contradictorio.xlsx"), &[("Hoja1", contradictorio)]);
    libro(&dir.join("sin encabezado.xlsx"), &[("Hoja1", vec![vec!["nada"]])]);
    let errores = legado::consolidar(&dir).unwrap_err();
    assert_eq!(errores.len(), 3, "{errores:?}");
    for nombre in ["incompleto.xlsx", "contradictorio.xlsx", "sin encabezado.xlsx"] {
        assert!(errores.iter().any(|e| e.contains(nombre)), "{nombre}: {errores:?}");
    }
}

#[test]
fn p14_residencias_equivalentes_y_nombres_sin_parentesis() {
    let igual = |a: &str, b: &str| assert_eq!(texto::residencia(a), texto::residencia(b), "{a} / {b}");
    igual("CREAD Lactantes Arrullo", "CTD Lactantes Arrullo");
    igual("RFA- Residencia Familiar AADD Chacabuco", "RFA Chacabuco");
    igual("RFA Residencia Familiar ADD Chacabuco", "RFA Chacabuco");
    igual("RFA residencia Familiar AADD Adolescencia Maipu", "RFA Maipú");
    igual(
        "RTA - RESIDENCIA DE VIDA FAMILIAR PARA ADOLESCENTE",
        "RTA - RESIDENCIA DE VIDA FAMILIAR PARA ADOLESCENTES",
    );
    assert_ne!(texto::residencia("RFA Maipú"), texto::residencia("RFA Chacabuco"));
    assert_ne!(texto::residencia("CREAD Arrullo"), texto::residencia("CTD Otro"));
    assert_eq!(texto::sin_parentesis("  Juan  (Pedro) Pérez (apodo (x))  "), "Juan Pérez");
    assert_eq!(texto::sin_parentesis("Sin paréntesis"), "Sin paréntesis");
}
