//! Lectura local de CSMP_CAPTURE, re-exportada desde el crate compartido `flow-csmp`.

pub use flow_csmp::*;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};
    use sha2::{Digest, Sha256};
    use std::io::{Cursor, Read, Write};
    use std::path::Path;
    use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};

    #[test]
    fn contrasta_el_contrato_y_rechaza_identidad_cambiada_con_huella_correcta() {
        let raiz = crate::prueba_entorno::requerida("FLOW_REFERENCIA");
        let raiz = Path::new(&raiz);
        let fixture = raiz.join("contracts/csmp_capture_v1/fixtures/completa.zip");
        let bytes = std::fs::read(fixture).unwrap();
        let captura = leer_captura(&bytes).unwrap();
        assert_eq!(captura.filas("registros").count(), 4);
        assert_eq!(captura.estado("bitacoras"), "COMPLETA");
        let parcial =
            std::fs::read(raiz.join("contracts/csmp_capture_v1/fixtures/parcial.zip")).unwrap();
        assert_eq!(
            leer_captura(&parcial).unwrap().estado("bitacoras"),
            "NO_CONSULTADA"
        );
        let extendido = std::fs::read(
            raiz.join("rust/crates/flow-trabajo/tests/datos/paquete_integracion.zip"),
        )
        .unwrap();
        assert_eq!(
            leer_captura(&extendido).unwrap().manifiesto.schema_version,
            "1.2.0"
        );

        let mut original = ZipArchive::new(Cursor::new(bytes)).unwrap();
        let mut manifest: Value =
            serde_json::from_slice(&leer_cursor(&mut original, "manifest.json")).unwrap();
        let registros = leer_cursor(&mut original, "data/registros.csv");
        let mut csv = csv::Reader::from_reader(registros.as_slice());
        let encabezados = csv.headers().unwrap().clone();
        let columna = encabezados.iter().position(|c| c == "court_code").unwrap();
        let mut nuevo = csv::Writer::from_writer(Vec::new());
        nuevo.write_record(&encabezados).unwrap();
        for (i, fila) in csv.records().enumerate() {
            let fila = fila.unwrap();
            nuevo
                .write_record(fila.iter().enumerate().map(|(j, v)| {
                    if i == 0 && j == columna {
                        "TRIBUNAL_FICTICIO_AJENO"
                    } else {
                        v
                    }
                }))
                .unwrap();
        }
        let nuevo = nuevo.into_inner().unwrap();
        let ficha = manifest["files"]
            .as_array_mut()
            .unwrap()
            .iter_mut()
            .find(|f| f["path"] == "data/registros.csv")
            .unwrap();
        ficha["bytes"] = json!(nuevo.len());
        ficha["sha256"] = json!(format!("{:x}", Sha256::digest(&nuevo)));
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        for i in 0..original.len() {
            let mut entrada = original.by_index(i).unwrap();
            let mut data = Vec::new();
            match entrada.name() {
                "manifest.json" => data = serde_json::to_vec(&manifest).unwrap(),
                "data/registros.csv" => data.extend_from_slice(&nuevo),
                _ => {
                    entrada.read_to_end(&mut data).unwrap();
                }
            }
            zip.start_file(entrada.name(), SimpleFileOptions::default())
                .unwrap();
            zip.write_all(&data).unwrap();
        }
        let mutado = zip.finish().unwrap().into_inner();
        assert!(verificar_integridad(&mutado).is_ok());
        assert!(leer_captura(&mutado)
            .unwrap_err()
            .contains("Identidad de consulta cruzada"));
    }

    fn leer_cursor(zip: &mut ZipArchive<Cursor<Vec<u8>>>, ruta: &str) -> Vec<u8> {
        let mut data = Vec::new();
        zip.by_name(ruta).unwrap().read_to_end(&mut data).unwrap();
        data
    }
}
