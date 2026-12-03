//! Informe de Residencia CSMP: motor independiente de Excel.
//! Estado de las tareas del plan: `docs/residencia/EJECUCION_20261201.md`.

pub mod catalogo;
pub mod corrida;
pub mod cotejo;
pub mod decision;
pub mod demo;
pub mod duplicados;
pub mod entrada;
pub mod evidencia;
pub mod ordenes_hoja;
pub mod reglas;
pub mod salida;
pub mod texto;
#[cfg(feature = "standalone")]
pub mod ui;
pub mod valor;
