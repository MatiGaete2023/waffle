# Informe de Residencia CSMP · prototipo

> **Integrado en Flow Rust desde el 3-dic-2026** (Flow Studio → Residencia). El estado vigente está en [ESTADO.md](../docs/migracion_python_rust/ESTADO.md).

Aplicación local para Windows que toma la planilla institucional y los paquetes de Waffle (o las exportaciones Excel
anteriores), muestra las diferencias con su evidencia y emite dos libros: el **operativo** (Cumplimiento, Espera y Resumen) y el
de **control**. No modifica los archivos originales.

- **Guía de uso y de pruebas:** [docs/operacion.md](docs/operacion.md).
- **Estado, decisiones y pendientes (leer antes de seguir desarrollando):** [../docs/residencia/EJECUCION_20261201.md](../docs/residencia/EJECUCION_20261201.md).
- **Reglas de negocio:** [../docs/residencia/Plan_ejecucion_Informe_Residencia.md](../docs/residencia/Plan_ejecucion_Informe_Residencia.md).

## Ejecutar

`InformeResidencia.exe` y su huella se descargan desde la ejecución de Windows de GitHub Actions. Exportar requiere Excel de escritorio.

## Compilar y probar (PowerShell, desde esta carpeta)

```powershell
cargo build --offline --release                 # target\release\informe_residencia.exe
cargo test --offline                            # sin Excel
cargo test --offline -- --include-ignored --test-threads=1   # incluye Excel
cargo clippy --offline --all-targets
cargo run --offline --example generar_datos     # regenera los datos ficticios (no toca esperado_s8.json)
.\target\release\informe_residencia.exe --demo C:\ruta\nueva        # corrida completa con datos ficticios
.\target\release\informe_residencia.exe --capturas C:\ruta\nueva    # imagen de cada paso
```

## Estructura

| Ruta | Contenido |
|---|---|
| `src/entrada/` | Planilla base, exportaciones anteriores, paquetes Waffle, control anterior |
| `src/reglas/` | Q, V, W, H e I como funciones sin acceso a archivos |
| `src/cotejo.rs`, `catalogo.rs`, `evidencia.rs` | Identidad, residencias y antecedentes al corte |
| `src/corrida.rs` | De los insumos y el corte a decisiones, alertas y recuentos |
| `src/salida/` | Control (sin Excel), operativo (Excel COM) y publicación conjunta |
| `src/ui/`, `main.rs` | Interfaz Importar · Revisar · Exportar |
| `tests/` | Pruebas nombradas por criterio (P01–P18) y datos ficticios |
| `ensayo_excel/` | Ensayo T02 (histórico; la aplicación usa `src/salida/operativo.ps1`) |

Reutiliza de `../app` (crate `flow_rust`) el lector de capturas, la acreditación de bitácoras y el tema visual.
