# Continuación · relevo del orquestador

## Punto de retomada · 3 de diciembre de 2026

- Repositorio `MatiGaete2023/waffle`. En este equipo, el clon de integración es `D:\cmgaete\Downloads\Morph\waffle`. Trabajar en `estudio/integracion-residencia-resiliencia-20261203`; la rama de destino tras validar la tanda es `estudio/paridad-python-rust-20261119`.
- Base publicada comprobada en GitHub `449787063ea3a49e4dc4d1d6f2c674b0979ba61c`, que contiene Fase 0 y B (`4b78b16`). La integración local contiene C, C5b (`6190d3e`), el alcance de A retomado por Codex (`7874950`; informe `3ca9baf`) y las correcciones finales de exportación (`44e5070`). Los worktrees alternativos de C se conservan para trazabilidad.
- Fuente vigente: [Estado](ESTADO.md), [plan técnico de la tanda](informes/INFORME_AUDITORIA_Y_PLAN_MULTIAGENTE_20261203.md) y [registro](REGISTRO_IMPLEMENTACION.md). Informes de autoría y evidencia: [A](informes/AGENTE_A_20261203_correos_residencia_ui.md), [B](informes/AGENTE_B_20261203_residencia_duplicados.md) y [C seleccionado](informes/AGENTE_C_20261203_descargador_lotes.md).

### Evidencia local

| Criterio | Evidencia |
|---|---|
| Multipestaña, 3.A y C5b | Las pruebas `planificador_lpt_reparte_17_tribunales_sin_que_una_pestana_supere_el_35_por_ciento`, `cola_lpt_completa_el_lote_aunque_caiga_una_pestana`, `diferencia_declarada_3a_detecta_una_expectativa_alterada` y `historico_propaga_fecha_ingreso_en_raw_json_del_zip` están en la app. D-05 no aplica al reparto vigente: cada pestaña tiene su propia caché y la Fase 1 distribuida no la alimenta. |
| Correos, BIT-01 y MOT-01 | Las pruebas `plantilla_sin_trabajo_y_borradores_eliminados_se_pueden_recuperar` y `mot01_y_bit01_usan_la_evidencia_verificada_del_zip` cubren la plantilla, deshacer, el ZIP, RES en Excel y la nomenclatura en Word. |
| Residencia y reempaquetado | `residencia_muestra_duplicados_y_distingue_lecturas_fallidas`, `reempaquetar_desde_respaldo_incluye_historia_sin_reconsultar` y `ui_flujo_csmp_ofrece_accion_sin_conexion`. Se generaron ocho capturas locales de Windows desde el ejecutable de producción, incluida la vista Duplicados. |
| Batería y oráculos | `tools/probar_app.sh todo` con `FLOW_E3_PAQUETE`, `FLOW_E3_HISTORIA` y `FLOW_E3_ESPERADO` generados desde `be9d9aee717d`: 158 pruebas de biblioteca, 180 del ejecutable y 4 del instalador. Quedaron los dos filtros deliberados del script. El crate `flow-csmp` pasó sus 7 pruebas con su propio lockfile. |
| Exportación y continuidad de Residencia | 103 pruebas aprobadas con `--all-features -- --include-ignored --test-threads=1`, incluidas 10 con Excel de escritorio y libros ficticios. `p16_el_control_recalcula_duplicados_aunque_existan_en_la_base` comprueba que Control regenere Duplicados una sola vez y conserve hojas auxiliares ajenas. Las pruebas de segunda entrega cubren reordenación de filas y restitución de datos manuales. `r04_convierte_la_base_xls_sin_modificar_el_original` cubre la conversión a `.xlsx`, la huella intacta del `.xls` original y que se publiquen solo Informe y Control. |
| Ejecutable | Entrega local verificada en `app/target/entrega-local-excel/`. El binario se compiló desde `44e50701180ec730de8cbbfe43fce48a1741d847`; el autodiagnóstico pasó y el SHA-256 es `e2c4d3fe0a8f30fc7af8505caa39209798d68eae62b8838d8ebc323d6455e221`. La entrega anterior `entrega-local-3ca9baf` sirve de referencia histórica. Las salidas de `target/` se regeneran si se cambia de equipo. |

### Qué queda para cerrar

1. ~~Publicar la rama de integración.~~ **Hecho el 3 de diciembre a las 15:10** con autorización del usuario: avance normal `4497870..ec2f71a`, sin `--force`, tras repetir en local la batería (app 158 + 172 + 4, Residencia 93, `flow-csmp` 7, Clippy de biblioteca) y los seis verificadores estáticos. Los autores de los commits usan solo correos ficticios o genéricos de GitHub.
   - El disparador `push` del workflow cubre solo `estudio/paridad-python-rust-20261119` y `estudio/agente-**`; la rama de integración no lanza CI sola. Hay que dispatchar el paso 2 a mano.
2. ~~CI de integración con `entrega=true`.~~ **Hecho:** [run #29](https://github.com/MatiGaete2023/waffle/actions/runs/47173929134) (`workflow_dispatch`) sobre `83ba8d6`; `linux` y `validar` (Windows) en éxito; artefactos `Flow_Rust_Windows_exe` y `Flow_Rust_Local_Capturas_Windows` publicados. El usuario descarga el ejecutable y comprueba `SHA256.txt`.
3. **Promoción en espera:** el usuario pidió no promover todavía a `estudio/paridad-python-rust-20261119` (3 de diciembre).
   Tras validar la integración, incorporar la tanda a `estudio/paridad-python-rust-20261119` siguiendo las reglas de la rama y verificar su CI. La punta de destino observada era `d2c245e`, ancestro de la integración. Volver a verificar ambas referencias antes de promover. Usar el ejecutable y el SHA-256 para actualizar sin reinstalar.
4. El usuario contrasta con SITFA y Office, comparte solo conteos o diagnósticos anonimizados y decide el acta de aceptación. Dejar el estado como pendiente hasta tener evidencia de CI y reservar `ACEPTADO` para el acta.

### Reproducción del contexto E3

Usar un checkout o un archivo de la referencia indicada en [Verificación](VERIFICACION.md). En este equipo, los paquetes sintéticos y la expectativa quedaron en `app/target/auditoria-e3-3ca9baf/datos-exactos/`. Las capturas están en `app/target/auditoria-e3-3ca9baf/capturas/`. El generador se ejecutó con las dependencias públicas fijadas por hash en un directorio aislado; Windows necesitó permitir la escritura de los XLSX temporales del generador.

## Archivo histórico · 26 y 27 de noviembre de 2026

Para continuar la coordinación como **Orquestador (Antigravity)** con tres agentes ChatGPT en paralelo (**A**, **B**, **C**) en modo ZIP + `.patch`. La fuente del estado es [ESTADO.md](ESTADO.md); este archivo resume el proyecto, el reparto, el procedimiento y las lecciones.

## Relevo del 27 de noviembre de 2026

La [Tanda 3](PLAN_TANDA_3_20261127.md) sucede al resumen del 26. Los encargos A, B y C se integraron en el orden B, C y A. Las tareas son confirmar la CI, preparar el ejecutable de Windows y probar los flujos reales con la extensión Integral 2.11.0 y la Lite 1.2.0. El resultado de la comparación de encabezados HTML y XLS determina el alcance de la Tanda 4.

## Resumen

**Hechos (26-nov, CI Linux + Windows + regeneración de oráculos en verde — run `45894872026`, commit `60cdfce` en `MatiGaete2023/waffle`)**

- **Tanda 1 (`HECHO`):** `E-P0-C1` (rango único, persistencia y Meta 4), `E-P0-B1` (entrega segura `FlowRustOwnership/1`, actualizador SHA-256 y `flow-anonimo` v1.2.0 40/40) y `E-P1-A1` (integridad `NURUS_DECISIONES`, Word por fila, conciliación, correos y CC exacto).
- **Tanda 2 (`HECHO`):** `E-P1-A2` (`BackgroundJob<T>`, `on_exit()`, WCAG AA ≥ 4,5:1, rediseños Asistente y COM seguro), `E-P1-B2` (cuotas XML/ZIP reales, rutas canónicas anti-traversal, lectura única de historias y `flow-meta4` 32/32) y `E-P1-C2` (puente HTTP `chunked`/acotado, extensión Integral `2.10.0`, «Modo Rápido Seguro» `V-01`..`V-04` sin caché entre lotes del día y display Descargador).
- **E-Q11 (`HECHO`):** descarga conjunta CSMP (`flujo_csmp.rs`) y «Retomar pendientes».
- **E-P2-OPT (`HECHO`):** calibración real de «Modo Rápido Seguro», aviso si Chrome sigue en extensión `2.9.0` y limpieza de rendimiento/clippy.
- **Plan Waffle (`HECHO`):** política multi-tribunal con perfil Tomé para otros tribunales válidos y revisión manual para vacíos/marcadores/ambiguos (`flow-python` `be9d9ae`, `app/` y `flow-motor`), regeneración de `rust/casos` y validación diferenciada de fechas del formulario SITFA en `lote.rs` y `bitacoras.rs`.
- **Fuera del proyecto por decisión del usuario:** manuales aparte, registrador de observaciones RUS, extractores de estructura, variables Word por fila, exclusión manual de una fila, paginación del Word manual, M6, M7, formatos antiguos de Meta 4, conteo del Anonimizador, firma Authenticode del instalador y **caché entre lotes del día** en el Descargador.

**Siguiente paso (entrega `--release` + prueba operativa real)**

1. Lanzar `workflow_dispatch` con `entrega=true` en `MatiGaete2023/waffle` (`estudio/paridad-python-rust-20261119`) para producir el artefacto `Flow_Rust_Windows_exe` (`--release`, `SHA256.txt`, `Instalar_Flow.cmd`, instalador Inno Setup y `LEEME.txt`) y `Flow_Rust_Local_Capturas_Windows`.
2. Prueba operativa real del usuario en Windows (extensión Integral `2.10.0`, SITFA real, Outlook COM, Excel preservado COM, Meta 4 y actualización desde OneDrive).
3. Comparación mensual (`01/11/2026`–`26/11/2026` y mes completo en paralelo con Python) para el acta de aceptación (solo el usuario declara `ACEPTADO`).

## Reparto vigente (decisión del usuario del 26-nov; revertible)

| Agente · ejecutor | Rama | Territorio |
|---|---|---|
| A · ChatGPT | `estudio/agente-a-<tema>-<fecha>` | Asistente: `sincronizar.rs`, `trabajo.rs`, `copia_excel.rs`, `producto_excel.rs`, `productos.rs`, `conciliar.rs`, `estadisticas.rs`, `ordenes.rs`, `config.rs`, `outlook.rs`, `preparados.rs`, `theme.rs`, `ui.rs` |
| B · ChatGPT | `estudio/agente-b-<tema>-<fecha>` | Entrega, seguridad y herramientas auxiliares: `installer/`, `tools/verify_flow_rust_installer.ps1`, `app/tests/instalador.rs`, `actualizacion.rs`, `anon.rs`, `rust/crates/flow-anonimo/`, `rust/crates/flow-meta4/`, `lectura.rs` |
| C · ChatGPT | `estudio/agente-c-<tema>-<fecha>` | Descargador y Meta 4 UI: `descargador/`, `descargador_ui.rs`, `descargador_resultados_ui.rs`, `meta4_ui.rs` |

- **El Orquestador (Antigravity)** compila, prueba (`tools/probar_app.sh todo`, `flow-anonimo`, `flow-meta4`, `clippy --lib`, 6 verificadores), resuelve ajustes de compilación/oráculos, integra con `merge --no-ff` (o aplica `.patch` en modo ZIP + `.patch`) y es el único que edita `ESTADO.md`, `PLAN.md`, `REGISTRO_IMPLEMENTACION.md`, `AGENTS.md`, `CONTINUACION.md` y `.github/workflows/**`.

## Procedimiento de revisión e integración

1. Leer el informe: firma completa y línea `Agente: <letra> · <herramienta>` en cada commit (`git log --format='%h %s | %(trailers:key=Agente,valueonly)'`). Confirmar con `git diff --stat` que solo tocó sus archivos.
2. Verificar la CI directamente (`gh run list` / `gh run view`), nunca solo la cita del agente: `linux` y `validar` en `success`, y «Regenerar los oráculos» **corrido** (no «skipped») cuando el cambio toca oráculos o referencia.
3. Si hubo cambios de oráculos, regenerar en Linux el oráculo del encargo dos veces y exigir bytes idénticos al versionado.
4. Integrar en `estudio/paridad-python-rust-20261119`. Correr `tools/probar_app.sh todo`, `cargo clippy --manifest-path app/Cargo.toml --locked --lib -- -D warnings` y los 6 verificadores estáticos (`inventario_escrituras`, `verificar_solo_lectura`, `verificar_referencia_python`, `check_real_ids app/src`, `check_contactos app/src`, `verificar_textos_umbrales`) más `check_links.py`.
5. Actualizar `ESTADO.md`, `PLAN.md` y `REGISTRO_IMPLEMENTACION.md` (entrada de 10 líneas como máximo) y publicar. Recién con la CI de Windows en verde en la rama principal el encargo queda `HECHO`.
6. Lo ambiguo lo decide el orquestador y lo registra como revertible en `PLAN.md`. Solo se pregunta al usuario lo que cambie reglas o textos judiciales (tandas de opción múltiple, máximo 4).

## Lecciones operativas

- **Generadores deterministas e independientes del sistema:**
  - escribir bytes y normalizar a LF el JSON o texto antes de pasarlo a base64;
  - `Path(tmp).resolve()`, porque Windows entrega `RUNNER~1`;
  - `as_posix()` y `sorted(rglob(...))`;
  - en ZIP y docx, `ZipInfo.create_system = 3` y fecha fija; docx con `ZIP_STORED`;
  - importar `generar_lote`, que trae reloj fijo y `write_text` con LF;
  - sin horas locales;
  - si Python se comporta distinto por sistema (separadores `\`), emular Windows en el generador.
- Venv local para regenerar oráculos: `python3.12 -m venv --system-site-packages` (con `python3-tk` instalado), más `openpyxl pandas docxcompose python-docx xlrd lxml pillow numpy reportlab pytest icalendar`.
- Un agente sin checkout válido no arranca: cada prompt empieza con el paso 0 (clon con `origin` `MatiGaete2023/waffle`, rama y commit verificados, o `BLOQUEADO`).
- Un ejecutor por letra y un solo orquestador activo; si hay dos, chocan `ESTADO`, `PLAN` y `REGISTRO`.
- `check_contactos` rechaza direcciones con aspecto real en pruebas: usar `example.test`.
- No hacer trabajo pesado en cada cuadro de la interfaz (`BackgroundJob<T>`).
- Clippy se corre con `--lib -- -D warnings`.

## Pendiente del usuario

- Prueba operativa real con el `.exe` de la entrega (`entrega=true`): extensión Integral `2.10.0`, «Consultar y crear paquete», descarga conjunta CSMP y «Retomar pendientes», Modo Rápido Seguro, Meta 4 con alcance acreditado, actualizar desde OneDrive, Excel preservado COM y «Guardar un borrador de prueba en Outlook».
- Lista `dir /b` (solo nombres) si persiste algún lote antiguo de Python rechazado por Resultados.
- Acta de un mes real en paralelo con Python (~25-dic).
