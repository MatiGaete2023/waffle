//! T02 · Ensayo de Excel. Ejecuta el adaptador PowerShell/COM sobre la plantilla ficticia y compara los dos
//! libros con el original usando un lector ajeno a Excel (calamine y el XML del paquete).
//! Requiere Windows y Excel de escritorio: `cargo test --test ensayo_excel -- --ignored`.
#![cfg(windows)]

use calamine::{open_workbook, Data, Reader, Xlsx};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;

type Fila = BTreeMap<String, Data>;

fn raiz() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn hojas(ruta: &Path) -> Vec<String> {
    open_workbook::<Xlsx<_>, _>(ruta).unwrap().sheet_names()
}

/// Filas de datos de una hoja, cada una como encabezado → valor.
fn filas(ruta: &Path, hoja: &str) -> Vec<Fila> {
    let mut libro: Xlsx<_> = open_workbook(ruta).unwrap();
    let rango = libro.worksheet_range(hoja).unwrap();
    let mut it = rango.rows();
    let titulos: Vec<String> = it.next().unwrap().iter().map(ToString::to_string).collect();
    it.filter(|r| r.iter().any(|c| !matches!(c, Data::Empty)))
        .map(|r| titulos.iter().cloned().zip(r.iter().cloned()).collect())
        .collect()
}

fn texto(f: &Fila, titulo: &str) -> String {
    match &f[titulo] {
        Data::DateTime(d) => d.as_datetime().unwrap().date().to_string(),
        otro => otro.to_string(),
    }
}

fn parte(ruta: &Path, prefijo: &str) -> Vec<String> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(ruta).unwrap()).unwrap();
    let nombres: Vec<String> = zip.file_names().filter(|n| n.starts_with(prefijo)).map(String::from).collect();
    nombres
        .iter()
        .map(|n| {
            let mut s = String::new();
            zip.by_name(n).unwrap().read_to_string(&mut s).unwrap();
            s
        })
        .collect()
}

fn huella(ruta: &Path) -> Vec<u8> {
    Sha256::digest(std::fs::read(ruta).unwrap()).to_vec()
}

fn ensayo(destino: &Path) -> std::process::Output {
    Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(raiz().join("ensayo_excel/ensayo.ps1"))
        .arg("-Plantilla")
        .arg(raiz().join("tests/datos/plantilla_ficticia.xlsx"))
        .arg("-Destino")
        .arg(destino)
        .output()
        .unwrap()
}

#[test]
#[ignore = "requiere Excel de escritorio"]
fn excel_traslada_agrega_colorea_y_separa_sin_perder_datos() {
    let plantilla = raiz().join("tests/datos/plantilla_ficticia.xlsx");
    let antes = huella(&plantilla);
    let destino = raiz().join("ensayo_excel/salida").join(format!("ensayo_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&destino);
    let salida = ensayo(&destino);
    assert!(
        salida.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&salida.stdout),
        String::from_utf8_lossy(&salida.stderr)
    );
    assert_eq!(huella(&plantilla), antes, "el original cambió");
    let operativo = destino.join("Operativo.xlsx");
    let control = destino.join("Control.xlsx");

    // Operativo: exactamente las dos hojas, en orden, con los encabezados originales.
    assert_eq!(hojas(&operativo), ["CUMPLIMIENTO", "ESPERA"]);
    for hoja in ["CUMPLIMIENTO", "ESPERA"] {
        let titulos = |r: &Path| {
            let mut l: Xlsx<_> = open_workbook(r).unwrap();
            l.worksheet_range(hoja).unwrap().rows().next().unwrap().to_vec()
        };
        assert_eq!(titulos(&operativo), titulos(&plantilla), "encabezados de {hoja}");
    }
    let base_c = filas(&plantilla, "CUMPLIMIENTO");
    let base_e = filas(&plantilla, "ESPERA");
    let c = filas(&operativo, "CUMPLIMIENTO");
    let e = filas(&operativo, "ESPERA");
    // Cuadre: final = base + altas + entrantes − salientes.
    assert_eq!((c.len(), e.len()), (base_c.len() + 1, base_e.len() + 1 - 1));
    let fichas = |f: &[Fila]| f.iter().map(|x| texto(x, "FICHA")).collect::<Vec<_>>();
    assert_eq!(fichas(&c), ["FICHA-ingreso-A2", "FICHA-ingreso-B1", "FICHA-ingreso-A1"]);
    assert_eq!(fichas(&e), ["FICHA-ALTA"]);

    // Cada columna con destino conserva valor y tipo; solo cambian N° y Q.
    for (nueva, vieja) in [(&c[0], &base_c[0]), (&c[1], &base_c[1]), (&c[2], &base_e[0])] {
        for (titulo, valor) in nueva {
            if titulo != "N°" && titulo != "ORDEN DE BÚSQUEDA" {
                assert_eq!(valor, &vieja[titulo], "{titulo}");
            }
        }
    }
    assert_eq!(c.iter().map(|f| texto(f, "N°")).collect::<Vec<_>>(), ["1", "2", "3"]);
    assert_eq!(c.iter().map(|f| texto(f, "ORDEN DE BÚSQUEDA")).collect::<Vec<_>>(), ["SI", "NO", "SI"]);
    // Alta: fecha real, identificadores como texto, Q y V vacíos.
    assert!(matches!(e[0]["FECHA NACIMIENTO"], Data::DateTime(_)));
    assert_eq!(texto(&e[0], "FECHA NACIMIENTO"), "2013-07-04");
    // El alta del ensayo es de la Residencia Dos; el código conserva los ceros a la izquierda.
    assert_eq!(e[0]["CÓDIGO MEJOR NIÑEZ"], Data::String("000002".into()));
    assert_eq!(texto(&e[0], "ORDEN DE BÚSQUEDA"), "");
    assert_eq!(texto(&e[0], "OBSERVACIÓN MANUAL"), "");

    // Notas: las dos siguen a su registro en CUMPLIMIENTO (filas 2 y 4); el alta no hereda ninguna.
    let notas = parte(&operativo, "xl/comments");
    assert_eq!(notas.len(), 1, "solo CUMPLIMIENTO debe tener notas");
    let nota = |referencia: &str| {
        let desde = notas[0].find(&format!("ref=\"{referencia}\"")).unwrap_or_else(|| panic!("sin nota en {referencia}"));
        let hasta = desde + notas[0][desde..].find("</comment>").unwrap();
        notas[0][desde..hasta].to_owned()
    };
    assert!(nota("W2").contains("Nota ficticia de A2"));
    assert!(nota("W4").contains("Nota ficticia de A1"));

    // Control: auxiliares íntegros (incluido el texto de más de 255 caracteres) y el campo sin destino.
    assert_eq!(hojas(&control), ["Cambios", "Campos sin destino", "NNA con Orden de Busqueda", "RES-CUPOS-M.EDAD-EMB. PEND"]);
    for hoja in ["NNA con Orden de Busqueda", "RES-CUPOS-M.EDAD-EMB. PEND"] {
        assert_eq!(filas(&control, hoja), filas(&plantilla, hoja), "{hoja}");
    }
    assert!(texto(&filas(&control, "NNA con Orden de Busqueda")[0], "OBSERVACIONES").len() > 255);
    let sin_destino = filas(&control, "Campos sin destino");
    assert_eq!(sin_destino.len(), 1);
    assert_eq!(texto(&sin_destino[0], "FICHA"), "FICHA-ingreso-A1");
    assert_eq!(texto(&sin_destino[0], "COLUMNA"), "JUSTIFICACIÓN ESPERA");
    assert_eq!(texto(&sin_destino[0], "VALOR"), texto(&base_e[0], "JUSTIFICACIÓN ESPERA"));
    let cambios = filas(&control, "Cambios");
    assert!(cambios.iter().any(|f| texto(f, "FICHA") == "FICHA-ingreso-A1"
        && texto(f, "ACCIÓN") == "TRASLADO" && texto(f, "ORIGEN") == "ESPERA!2" && texto(f, "DESTINO") == "CUMPLIMIENTO!4"));

    // Informe del entorno.
    let bytes = std::fs::read(destino.join("informe.json")).unwrap();
    let informe: Value = serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&bytes)).unwrap();
    for clave in ["windows", "excel_version", "excel_build", "segundos", "segundos_sin_pdf", "filas_coloreadas"] {
        assert!(!informe[clave].is_null(), "{clave}");
    }
    assert_eq!(informe["filas_coloreadas"], serde_json::json!(["CUMPLIMIENTO!2", "CUMPLIMIENTO!4"]));

    // Un destino existente no se sobrescribe.
    let primero = huella(&operativo);
    let repetido = ensayo(&destino);
    assert!(!repetido.status.success());
    assert_eq!(huella(&operativo), primero);
}
