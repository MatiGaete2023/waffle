//! Datos ficticios incluidos en el ejecutable para probar el recorrido sin archivos reales.

use crate::corrida::Fuentes;
use std::path::Path;

const ARCHIVOS: [(&str, &[u8]); 3] = [
    ("plantilla_ficticia.xlsx", include_bytes!("../tests/datos/plantilla_ficticia.xlsx")),
    ("captura_espera.zip", include_bytes!("../tests/datos/captura_espera.zip")),
    ("captura_cumplimiento.zip", include_bytes!("../tests/datos/captura_cumplimiento.zip")),
];

/// Copia los datos de demostración a `dir` sin reemplazar nada distinto.
pub fn preparar(dir: &Path) -> Result<Fuentes, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("No se pudo crear la carpeta de demostración: {e}"))?;
    for (nombre, datos) in ARCHIVOS {
        let ruta = dir.join(nombre);
        if std::fs::read(&ruta).is_ok_and(|actual| actual == datos) {
            continue;
        }
        crate::salida::crear_nuevo(&ruta, datos)?;
    }
    Ok(Fuentes {
        base: dir.join(ARCHIVOS[0].0),
        capturas: vec![dir.join(ARCHIVOS[1].0), dir.join(ARCHIVOS[2].0)],
        legado: None,
        control_previo: None,
    })
}

/// Carpeta nueva para una demostración.
pub fn carpeta_temporal() -> std::path::PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static CONTADOR: AtomicU64 = AtomicU64::new(0);
    let marca = chrono::Utc::now().timestamp_nanos_opt().unwrap_or_default();
    let seq = CONTADOR.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("informe_residencia_demo_{}_{marca}_{seq}", std::process::id()))
}
