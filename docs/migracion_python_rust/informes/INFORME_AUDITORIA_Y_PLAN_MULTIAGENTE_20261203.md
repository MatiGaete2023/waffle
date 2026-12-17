# Informe Integral de Auditoría, Soluciones Técnicas y Plan de Ejecución Multiagente (Flow Rust + Residencia)

- **Fecha:** 3 de diciembre de 2026 (Actualizado con decisiones `1B · 2C · 3A · 4A`, cierre de **Agente B `4b78b16`**, y nuevas reglas de dominio **`BIT-01`** y **`MOT-01`**)
- **Estado de ejecución (3-dic, tarde; la fuente es [ESTADO.md](../ESTADO.md)):**
  - Productos 0 a 5: `HECHO`, integrados en la rama de integración y con la [CI #29](https://github.com/MatiGaete2023/waffle/actions/runs/47173929134) en verde (`83ba8d6`, `entrega=true`). Ninguno está `ACEPTADO`: eso lo declara el usuario en un acta.
  - D-05: el usuario decidió dejarla como está.
  - Tras la primera corrida real se corrigió la cobertura de las filas de calendario bajo 3.A (`ad55c61`). Se agregaron telemetría y el tope 4 / 100 ms (extensión 2.13.1). Estos cambios quedan `HECHO` con la CI [run #30](https://github.com/MatiGaete2023/waffle/actions/runs/47193165678) (`36f4949`).
  - La promoción a `estudio/paridad-python-rust-20261119` espera la orden del usuario.
- **Repositorio:** `MatiGaete2023/waffle`
- **Ramas auditadas:**
  1. `estudio/agente-a-resiliencia-ui-20261202` (`HEAD 0761554`, base común `d2c245e`) — Flow Rust (Descargador v2.13.0, Asistente, Meta 4, Anonimizador, UI «Flow Studio»).
  2. `Residencia` (`HEAD 142e343`, base común `d2c245e`) — Prototipo independiente `informe_residencia` (`residencia/`).
- **Rama de integración publicada (Fase 0 + Agente B COMPLETADOS):**
  - `origin/estudio/integracion-residencia-resiliencia-20261203` (`0897f6f` Fase 0 → `4b78b16` Agente B auditado e integrado)
- **Evidencia real analizada (anónima):**
  - `Captura_CSMP.diagnostico_cobertura.json` (1.103 consultas, 366 con cobertura no completa).
  - `proceso.json` (corrida 17 tribunales · modalidad Residencia · Espera + Cumplimiento · 4 pestañas · `09:17:56` → `09:38:46`).
  - `resumen.json` (34 consultas, 364 registros totales; 15 consultas `SIN_RESULTADOS`).
  - `diagnostico_columnas_html_xls.json` (encabezados HTML vs XLS en Espera y Cumplimiento).
  - `EXPORT_CONVERSACION_IA.md` (estado y contexto del hand-off anterior).

> [!IMPORTANT]
> ### Decisiones Aprobadas por el Usuario (`1B · 2C · 3A · 4A · BIT-01 · MOT-01`) y Estado Actual
>
> | Decisión / Regla | Estado | Alcance cerrado para los agentes |
> |---|---|---|
> | **1. Correos (Punto 6)** | **1.B — En curso (Agente A)** | Selector sobre **todas** las plantillas activas no archivadas de `self.cfg.plantillas` (Ajustes), sin exigir filas en Trabajo, con vista previa editable (`Para`, `CC` con `ucc_concepcion@pjud.cl` fijo, `Asunto`, `Cuerpo`), nómina opcional desde Trabajo, adjuntos libres y botón **`+ Agregar al lote de borradores`**. **No** se agrega lector externo de archivos Excel en `Correos`. |
> | **2. Pestaña `Duplicados` (Punto 3)** | **2.C — ✅ Núcleo integrado (`4b78b16`), UI en Agente A** | En `Informe Residencia AAAAMMDD.xlsx`, la pestaña `Duplicados` se incluye **exclusivamente** bajo el perfil **`Revisión interna`**. El perfil **`Envío institucional limpio`** se mantiene estrictamente limpio con sus **3 hojas originales** (`CUMPLIMIENTO`, `ESPERA`, `NNA con Orden de Busqueda`). `Control Residencia AAAAMMDD.xlsx` y la UI (`VistaRevision::Duplicados`) muestran `Duplicados` **siempre**. |
> | **3. `CAL_ESTADO_FECHA` (Punto 1/2)** | **3.A — En curso (Agente C)** | En `lecturas.rs:821-825`, aislar solo la fila incoherente del calendario como advertencia **`CAL_FILA_ESTADO_FECHA`** conservando el resto de proyecciones válidas de ese ingreso, documentándolo como **diferencia declarada** respecto de Flow Python y ajustando el comparador de oráculo correspondiente. |
> | **4. Fase 0 + Agente B** | **4.A — ✅ COMPLETADO (`0897f6f` + `4b78b16`)** | Base unificada + `crates/flow-csmp` + librería `flow-residencia` + fixes `R-01..R-12` + `duplicados.rs` + pruebas paralelas y `clippy -D warnings` (0 warnings) ya publicados en `origin/estudio/integracion-residencia-resiliencia-20261203`. |
> | **5. Bitácoras en Asistente (`BIT-01`)** | **Aprobada — Agente A** | Toda fila de bitácora con dato en **`Observación Centro`** o en **`Tipo Observación` / `Etapa` / `Fecha Centro` / `Usuario Centro`** acredita gestión realizada por el Centro (incluso con `BITACORA_ADVERTENCIA` por respuesta del Tribunal). **`Tipo Observación = "Al tribunal"`** significa gestión realizada por el Centro **con cargo** al tribunal, nunca origen ajeno al Centro. |
> | **6. Motor Espera ↔ SIS (`MOT-01`)** | **Aprobada — Agente C (captura `Fecha Ingreso`) + Agente A (regla motor + `RES = NOMENCL`)** | Si un registro está en **Espera** en RUS pero en **`Ingreso Histórico Protección`** el mismo programa/derivación figura con **`Fecha Ingreso`** informada y **sin `Fecha Egreso`**, el motor emite la observación de regularización SIS (`nomenclatura "Ingreso Efectivo"`) y marca la columna **`RES`** con **`NOMENCL`** (valor canónico `TIPOS_RES` para proyecto de nomenclatura). |

---

## 1. Diagnóstico Forense de la Corrida Real (`2026-12-03 09:17:56`)

Antes de listar los errores de código, los archivos adjuntos explican con **exactitud matemática** por qué ocurrió cada síntoma observado en tu prueba de 17 tribunales:

### 1.1 Por qué al final quedó trabajando una sola pestaña
En Fase 1 (listados de Seguimiento), `multiventana::ejecutar_dinamico` ya usa cola dinámica y terminó las 34 consultas en **31 segundos** (`09:17:56` → `09:18:27`).  
En cambio, en **Fase 2** (bitácoras, calendarios, historia e histórico, **20 minutos**: `09:18:27` → `09:38:30`), `flujo_paquete::dividir_alcance` repartió los 17 tribunales en **4 bloques estáticos round-robin por índice de tribunal** ignorando cuántos registros tenía cada tribunal en `resumen.json`:

| Parte (`proceso.json`) | Tribunales asignados | Registros reales (`resumen.json`) | % de la carga | Comportamiento observado |
|---|---|---:|---:|---|
| `bitacoras-parte-1` | `108, 112, 120, 46, 50` (Arauco 7, Cabrero 5, Sta. Bárbara 9, Coronel 46, Yumbel 2) | **69** | 19,0 % | Termina a mitad de corrida y la pestaña queda inactiva |
| `bitacoras-parte-2` | `109, 113, 121, 47` (Lebu 12, Laja 3, Sta. Juana 2, Los Ángeles 54) | **71** | 19,5 % | Termina a mitad de corrida y la pestaña queda inactiva |
| `bitacoras-parte-3` | `110, 114, 135, 48` (Curanilahue 5, Cañete 5, Nacimiento 5, Talcahuano 58) | **73** | 20,1 % | Termina a mitad de corrida y la pestaña queda inactiva |
| `bitacoras-parte-4` | `111, 119, 45, 49` (Florida 0, Mulchén 7, **Concepción 140**, Tomé 4) | **151** | **41,5 %** | **Queda sola los últimos ~10 minutos** procesando Concepción |

Como `partes.len() == canales.len() == 4`, la `VecDeque` de `bitacoras_repartidas` quedó **vacía en el segundo 0**. Al terminar las partes 1, 2 y 3, sus 3 hilos salieron y nadie pudo robar trabajo (*work-stealing*) a la parte 4.

### 1.2 Por qué el paquete salió `PARCIAL` y por qué faltó información en Residencia
Cruzando `proceso.json` y `Captura_CSMP.diagnostico_cobertura.json`:

1. **Causa oculta principal en Residencia (`historia_en_paquete: false`):** En `proceso.json:464-466` aparece `"historia": true, "historico": true, "historia_en_paquete": false`. Flow gastó varios minutos descargando las historias de causa a `respaldo/`, pero **no las metió al ZIP** (`"historia_tramites": "NO_SOLICITADA"`, `"escritos": "NO_SOLICITADA"`). Residencia se quedó sin historia de causa para evaluar órdenes de búsqueda (columna Q).
2. **`HISTORICO_PENDIENTE (1)` y `HISTORICO_RESPALDO_INVALIDO (2)` (sobre 7 filas `FALLIDA` en `proceso.json:486`):**
   - `bitacoras.rs:1200` llama a `historico_open` **sin reintentos** y clasifica cualquier error distinto de `"HISTORICO_RESPONSE"` como `"HISTORICO_RESPALDO_INVALIDO"` (ocultando si fue timeout o red), y además guarda la entrada fallida en `s.historicos` (`bitacoras.rs:1248`), impidiendo reintentar si el mismo NNA reaparece.
   - Si una fila tiene RUT ausente/extranjero/inválido (`bitacoras.rs:1140-1142`), escribe `historico_lectura = {"estado": "FALLIDA", "error": "HISTORICO_RUT"}` sin `person_id` y sin entrada en `historico.json`. Luego `paquete.rs:1658` (`historico_pendientes`) no encuentra `(tribunal, "")` en `historico.json` y dispara un **falso `HISTORICO_PENDIENTE`**, marcando todo el paquete `PARCIAL`.
   - Adicionalmente, cuando ocurren `5` fallos seguidos en una parte (`MAX_HISTORICOS_FALLIDOS_SEGUIDOS = 5`), se suspende el histórico del resto de la parte, dejando tribunales completos sin lectura.
3. **`CAL_ESTADO_FECHA (1)` (`consulta: 485`):** En `lecturas.rs:822-824`, una fila del calendario con estado `ENVIADO` sin fecha (o `PENDIENTE` con fecha) aborta la tabla completa de calendario de ese ingreso en vez de aislar la fila con advertencia (**Decisión 3.A aprobada**).
4. **`BITACORA_ADVERTENCIA (88)` y `BITACORA_VENTANA_VERIFICADA (274)`:** Son advertencias normales de lectura (p. ej. respuesta del tribunal sin fecha o viceversa en `lecturas.rs:250-252`, total `88 + 274 = 362` bitácoras); por sí solas **no** vuelven parcial el paquete (`paquete.rs:972`), pero se listan en el resumen cuando hay otras fallas reales.

---

## 2. Inventario de Errores en Ambas Ramas, Solución y Objetivo Específico (Punto 1)

### 2.1 Rama `estudio/agente-a-resiliencia-ui-20261202` (Flow Rust)

| ID | Severidad | Estado | Archivo y líneas | Problema detectado | Solución aprobada | Objetivo específico |
|---|---|---|---|---|---|---|
| **D-01** | Crítica | Agente C | `app/src/descargador/flujo_paquete.rs:424-458, 647-753` | Reparto estático de Fase 2 en `N` bloques iguales por tribunal (`dividir_alcance`), ignorando los conteos de Fase 1; al final solo 1 pestaña procesa Concepción (140/364 filas). Sin *work-stealing* ante fallo de pestaña ni salto de consultas `SIN_RESULTADOS`. | Sustituir los 4 bloques estáticos por una cola dinámica granular (unidades `(tribunal, modalidad, pestaña)` + subpartición por página/rango de filas para consultas >25 filas), ordenada LPT (mayor carga primero), omitiendo `SIN_RESULTADOS` y devolviendo micro-unidades fallidas a la cola. | Mantener las 4 pestañas saturadas hasta el final del lote, reducir el tiempo de Fase 2 en ~40–55 % y tolerar caída de una pestaña sin abortar la descarga. |
| **D-02** | Crítica | Agente C | `app/src/descargador/bitacoras.rs:1135-1252` | `historico_open` no tiene reintentos transitorios; cualquier error se mascara como `HISTORICO_RESPALDO_INVALIDO`; las fallas se cachean en `s.historicos` (`:1248`) evitando reintento en filas repetidas; 5 fallos seguidos suspenden el histórico de toda la parte sin distinguir tribunal. | Añadir hasta 2 reintentos con *backoff* exponencial en `historico_open` y `calendar_open`; propagar el código real de extensión (`HISTORICO_TIMEOUT`/`NETWORK`/`LINK`); **no** cachear entradas `FALLIDA` en `s.historicos`; reiniciar contador de fallos al cambiar de tribunal. | Eliminar falsos `HISTORICO_RESPALDO_INVALIDO`, recuperar lecturas transitorias del histórico y evitar que fallos puntuales dejen tribunales enteros sin histórico. |
| **D-03** | Alta | Agente C | `app/src/descargador/bitacoras.rs:1140-1143`, `app/src/descargador/paquete.rs:1641-1675` | `HISTORICO_RUT` (NNA extranjero o sin RUT válido) no crea entrada en `historico.json` ni `person_id`, lo que hace que `historico_pendientes` devuelva `true` y degrade el paquete con `HISTORICO_PENDIENTE`. | Excluir filas con `error == "HISTORICO_RUT"` del chequeo de respaldo pendiente y registrarlas como incidencia informativa `HISTORICO_SIN_RUT` sin degradar el resto del paquete. | Evitar que un único NNA sin RUT chileno invalide la cobertura de histórico de todo el paquete CSMP. |
| **D-04** | Alta | Agente C | `app/src/descargador_ui.rs:850`, `app/src/descargador/flujo_paquete.rs:1286` | Permite ejecutar `historia: true` con `historia_en_paquete: false` sin advertencia visible; se descarga toda la historia pero el ZIP sale con `historia_tramites: NO_SOLICITADA`. | Vincular por defecto «Historia en el paquete» al activar «Historia de la causa» y mostrar un aviso ámbar explícito si el usuario la desmarca manualmente; permitir re-empaquetar desde `respaldo/` sin volver a descargar. | Garantizar que las historias descargadas lleguen efectivamente a `Captura_CSMP.zip` para Asistente y Residencia. |
| **D-05** | Media | Agente C | `app/src/descargador/flujo_paquete.rs:890-927` | `ReusoConsultas` solo envuelve la conexión principal y devuelve crudos los canales de `pestanas_bitacoras`, desaprovechando el caché de páginas de Fase 1 en pestañas adicionales. | Envolver o compartir el ámbito efímero (`flow_scope`) en todos los canales de Fase 2 cuando las consultas provengan de la misma corrida. | Reducir solicitudes redundantes a SITFA al pasar de Fase 1 a Fase 2. |
| **D-06** | Media | Agente C (**Decisión 3.A**) | `app/src/descargador/lecturas.rs:821-825` | `CAL_ESTADO_FECHA`: una sola fila incoherente (`ENVIADO` sin fecha o `PENDIENTE` con fecha) hace fallar el calendario completo del ingreso. | **Aprobado 3.A:** aislar solo la fila incoherente como advertencia `CAL_FILA_ESTADO_FECHA` (conservando las demás proyecciones válidas de ese ingreso), ajustar la expectativa del comparador/oráculo y documentar la **diferencia declarada** frente a Flow Python (el Orquestador la registra en `ESTADO.md`). | Conservar proyecciones válidas de informes cuando una sola fila histórica de SITFA trae guiones en `Fecha Informe`. |
| **D-07** | Media | Agente C | `app/src/descargador/paquete.rs:1992-2010` | Si un `historico.json` de una subparte en `historicos_extra` es inválido, se concatena `"INVALIDO"` a la huella sin emitir incidencia indicando qué subparte/tribunales se perdieron. | Emitir incidencia estructurada por subparte fallida indicando el índice de parte y los tribunales afectados en `incidencias.csv` y `.diagnostico_cobertura.json`. | Dar trazabilidad exacta de qué tribunal quedó sin histórico y por qué motivo. |
| **A-01** | Alta | Agente A | `app/src/ui.rs:3283-3300` | `preparar_correos` reemplaza `self.borradores = out`, borrando todos los borradores agregados vía «Correo manual», «Gestión particular», «Reporte de proyectos» o nuevas plantillas. | Etiquetar los borradores agregados manualmente/desde plantilla (`origen_personalizado: bool`) y preservarlos al recalcular los borradores automáticos. | Permitir trabajar con borradores desde plantilla y automáticos en el mismo lote sin perder trabajo al recalcular. |
| **A-02** | Media | Agente A | `app/src/ui.rs:3100-3102, 3298` | `self.huellas_cache` no se invalida al editar un borrador ni al re-preparar/eliminar borradores, reteniendo hashes de borradores anteriores en el mismo índice `j`. | Limpiar `self.huellas_cache` en `preparar_correos`, al eliminar un borrador y poner `self.huellas_cache[j] = None` cada vez que `correo_editado == true`. | Asegurar que el estado «incierto» de Outlook y los recibos correspondan siempre al contenido actual del borrador. |
| **A-03** | Baja | Orquestador / A | `docs/migracion_python_rust/ESTADO.md` y tests `--bin` | `ESTADO.md` aún refiere extensión `2.12.0` (ya está en `2.13.0`); 5 warnings benignos `dead_code` en compilación de tests `--bin`. | Actualizar `ESTADO.md` al integrar (rol Orquestador) y limpiar/anotar las 5 funciones solo-Windows/test. | Mantener documentación coherente y 0 warnings en compilación de pruebas. |

### 2.2 Rama `Residencia` (`residencia/`) — Auditoría actualizada con hallazgos de Fase 0 (`R-09..R-12`)

| ID | Severidad | Estado | Archivo y líneas | Problema detectado | Solución aprobada | Objetivo específico |
|---|---|---|---|---|---|---|
| **R-01** | Crítica | Agente B | `residencia/src/entrada/waffle.rs:393-417` | `id_persona_verificada` fabrica `format!("rut-{rut}")` con **RUT en claro** cuando `person_id` viene vacío, mientras Waffle usa `rut-<sha256[..20]>`; además omite el alias `"RUT (->RCEI)"` de Espera. Resultado: los cruces de `historico_proteccion` fallan silenciosamente y se expone RUT en el ID. | Usar `flow_csmp::persona_por_rut` (`rut-<sha256[..20]>`, ya exportada en `crates/flow-csmp` en Fase 0) y añadir `"RUT (->RCEI)"` a los encabezados reconocidos. | Restablecer el 100 % de los cruces entre `registros.csv` y `historico_proteccion.csv` para evaluar columna V (medida ambulatoria) sin exponer PII en claves. |
| **R-02** | Crítica | Agente B | `residencia/src/corrida.rs:971` | Al reunir bitácoras de otros ingresos (`otros_ingresos`), compara `o.persona == r.persona` sin comprobar `!r.persona.is_empty()`. Dos NNA distintos sin `person_id` en el mismo tribunal se mezclan sus bitácoras. | Añadir guarda `!r.persona.is_empty() && o.persona == r.persona` (y en su defecto solo coincidir por RUT utilizable no vacío). | Impedir atribución cruzada de intervenciones de bitácora entre niños distintos (integridad clínica/jurídica de columna W). |
| **R-03** | Alta | Agente B + A (**Decisión 2.C**) | `residencia/src/corrida.rs:509-531`, `salida/operativo.rs`, `salida/control.rs` | En modo paquete solo detecta duplicados por `ClaveIngreso` exacta; no consigna duplicados de **Nombre y/o RUT** dentro de `CUMPLIMIENTO`, dentro de `ESPERA` ni cruzados (`CUMPLIMIENTO` + `ESPERA`), ni existe la pestaña `Duplicados`. | **Aprobado 2.C:** implementar `duplicados::detectar` (criterios `RUT + NOMBRE`, `MISMO RUT`, `MISMO NOMBRE`) y generar la pestaña **`Duplicados`** en `Informe Residencia` **solo en `Revisión interna`** (dejando `Envío institucional limpio` intacto con sus 3 hojas), **siempre** en `Control Residencia` y en la sub-vista `Duplicados` de la UI. | Visibilizar el 100 % de los casos duplicados de NNA en Cumplimiento y/o Espera para depuración interna sin alterar el formato institucional de envío. |
| **R-04** | Alta | Agente B | `residencia/src/salida/mod.rs:151-156`, `operativo.ps1:280` | Si la planilla base es `.xls` (BIFF), escribe sus bytes crudos con extensión `.xlsx` y luego guarda con `$libro.Save()`, provocando error de formato en Excel COM y en la relectura `calamine`. | Si la base es `.xls`, copiar temporalmente como `.xls`, abrir en Excel COM y guardar con `$libro.SaveAs($destXlsx, 51)` (`xlOpenXMLWorkbook`) antes de re-verificar. | Permitir partir de planillas base `.xls` antiguas sin corromper la copia operativa. |
| **R-05** | Alta | Agente A | `residencia/src/ui.rs:417-462` → `app/src/residencia_ui.rs` | `barra_salud_paquetes` cuenta todas las consultas por pantalla sin filtrar `coverage`; muestra en **verde** un paquete con históricos o historias `FALLIDA`. | Separar conteos verificados (`COMPLETA`/`VACIA_COMPROBADA`) vs `PARCIAL`/`FALLIDA`/`NO_SOLICITADA` por fuente, mostrando chip ámbar/rojo cuando existan fallas o tablas faltantes. | Alertar inmediatamente al usuario si el paquete tiene cobertura incompleta (p. ej. sin `historia_tramites` o con históricos fallidos) antes de confiar en el informe. |
| **R-06** | Media | Agente B | `residencia/src/salida/operativo.ps1:305-310`, `operativo.rs:109-117` | Liberación COM incompleta (`FinalReleaseComObject` solo en `$xl`, riesgo de `EXCEL.EXE` zombie) y fuga de columna `REGLA ALERTA COLOR` (o pestaña `Duplicados` previa) cuando se exporta `EnvioLimpio` desde una base que ya traía columnas/hojas de revisión interna. | Liberar todos los objetos COM hijos (patrón `copia_excel.rs`) y eliminar explícitamente `REGLA ALERTA COLOR` (y no crear/limpiar `Duplicados`) en perfil `EnvioLimpio`. | Garantizar cierres limpios de Excel en Windows y entregas institucionales estrictamente limpias. |
| **R-07** | Media | Agente B | `residencia/src/evidencia.rs:189, 221`, `salida/control.rs:115-121` | Re-parseo $O(N^2)$ de `i.tramites()` por cada causa, búsqueda lineal de ingresos por cada consulta de bitácora, y `fila_manual` toma solo el primer nombre coincidente ignorando RIT/tribunal. | Precalcular `tramites_discordantes` una sola vez por corrida, usar búsqueda directa `salida.get_mut(&key)` en bitácoras y refinar `fila_manual` con RIT/tribunal/RUT. | Acelerar evaluación de paquetes regionales (17 tribunales) a <1 s y evitar falsos vínculos en la hoja `Órdenes`. |
| **R-08** | Media | Fase 0 (parcial) + Agente B + A | `residencia/Cargo.toml`, `app/src/residencia_ui.rs` | Dependencia inversa `residencia → app` (generaba ciclo al integrar en Flow Rust) y `#[path = "../../app/src/theme.rs"]` apuntando a paleta antigua sin botones Flow Studio. | **Fase 0 (`0897f6f`) ya rompió el ciclo extrayendo `crates/flow-csmp/`.** Agente B convierte `residencia` en librería `flow-residencia` sin `egui`/`eframe` obligatorios (binario standalone bajo feature opcional); Agente A crea `app/src/residencia_ui.rs` con el `theme.rs` Fluent de Flow Studio. | Integrar Residencia dentro de `flow_rust.exe` (como Meta 4) con estética idéntica al Asistente y actualización única sin reinstalar. |
| **R-09** | Alta | **RESUELTO en Fase 0 (`0897f6f`)** | `residencia/tests/corrida.rs`, `residencia/tests/comun/mod.rs` | 23 RIT sintéticos de prueba usaban año `-2026`, haciendo fallar el verificador obligatorio `tools/check_contactos.py`. | Normalizados a año sintético `-2099` en `0897f6f`; `tools/check_contactos.py --stage` pasa limpio. | Cumplir los verificadores estáticos de privacidad en CI sin falsos positivos. |
| **R-10** | Alta | **RESUELTO en Fase 0 (`0897f6f`)** | `residencia/Cargo.toml`, `residencia/tests/exportar.rs:313` | `residencia/` no compilaba en Linux (`winit` sin feature `x11` de `eframe`, `calamine` sin feature `dates` al desacoplar de `app`, y test `p18_un_original_abierto_en_exclusiva_detiene_sin_publicar` usando `std::os::windows::fs::OpenOptionsExt` sin `#[cfg(windows)]`). | Añadidos `[target.'cfg(target_os = "linux")'.dependencies] eframe/x11`, `calamine/dates` y `#[cfg(windows)]` en `0897f6f`; `cargo test --manifest-path residencia/Cargo.toml --locked` compila y pasa en Linux (88 passed, 7 ignored COM). | Permitir pruebas y CI rápidas en Linux además de Windows. |
| **R-11** | Media | Agente B *(nuevo en Fase 0)* | `residencia/tests/comun/mod.rs`, `residencia/tests/interfaz.rs:46` | Condición de carrera al correr `cargo test` en paralelo: `comun::temporal("ui_excel")` reutiliza la misma ruta temporal entre pruebas concurrentes de `interfaz.rs` (obliga hoy a `--test-threads=1`). | Agregar contador atómico (`AtomicU64`) + `process::id()` en `comun::temporal` para que cada prueba obtenga su directorio aislado. | Permitir `cargo test` paralelo estable y determinista en Linux y Windows. |
| **R-12** | Baja | Agente B *(nuevo en Fase 0)* | `residencia/src/salida/operativo.rs` | 11 warnings de `dead_code` / imports sin usar al compilar en Linux (funciones y tipos usados únicamente bajo `#[cfg(windows)]`). | Anotar con `#[cfg(windows)]` (o `#[cfg(any(windows, test))]`) los elementos exclusivos de ejecución COM Windows. | Lograr 0 warnings en `cargo test` y `cargo clippy` tanto en Linux como en Windows. |

---

## 3. Solución Detallada para el Descargador en Paquetes Grandes (Punto 2)

```mermaid
flowchart LR
    F1["Fase 1 · Listados\n(Work-stealing 4 pestañas · 31 s)"] --> P["Planificador Ponderado Fase 2\nLee resumen.json"]
    P -->|"Descarta 15 consultas\nSIN_RESULTADOS"| Q["Cola Dinámica VecDeque\n(Micro-unidades ordenadas LPT)"]
    P -->|"Subdivide consultas >25 filas\nEj. Concepción: 133 → 5 chunks"| Q
    Q --> T1["Pestaña 1\n(concurrencia 3)"]
    Q --> T2["Pestaña 2\n(concurrencia 3)"]
    Q --> T3["Pestaña 3\n(concurrencia 3)"]
    Q --> T4["Pestaña 4\n(concurrencia 3)"]
    T1 & T2 & T3 & T4 -->|"Si cae 1 pestaña:\nreencola micro-unidad (≤1 traslado)"| Q
    T1 & T2 & T3 & T4 --> M["Ensamblador Paquete\nManifiestos + Historias + Históricos"]
```

### Cambios concretos de ingeniería (Agente C)
1. **Planificación ponderada en `flujo_paquete.rs` (`D-01`):**
   - Leer `resumen.json` recién validado de Fase 1 para obtener el conteo exacto de `registros` y `paginas` por `(tribunal, modalidad, pestaña)`.
   - Omitir de Fase 2 las consultas con `estado == "SIN_RESULTADOS"` (en la corrida real fueron 15 de 34: ahorra 15 búsquedas completas).
   - Generar una **unidad de trabajo por cada consulta con registros** (19 unidades en vez de 4 bloques) y, cuando una consulta supere `UMBRAL_SUBDIVISION = 25` registros (p. ej. Concepción Cumplimiento = 133, Talcahuano = 55, Los Ángeles = 53, Coronel = 44), **subdividirla por rango de páginas o rango de filas (`fila_desde..fila_hasta`)** en lotes de ~25 filas.
   - Ordenar la `VecDeque` de mayor a menor peso (algoritmo **LPT** — *Longest Processing Time first*), garantizando que todas las pestañas terminen con una diferencia máxima de ~10–15 segundos entre sí (nunca 10 minutos con 1 sola pestaña).
2. **Tolerancia a fallos (*work-stealing* por error) en `bitacoras_repartidas` (`D-01`, `D-05`):**
   - Replicar el patrón de `multiventana::ejecutar_dinamico` (`trabajadores_vivos: AtomicUsize` + `traslados < 1`): si una pestaña sufre `TAB_DISCARDED` / `LOCAL_TIMEOUT` / fallo de conexión en medio de una micro-unidad, se descuenta de `trabajadores_vivos`, devuelve la micro-unidad pendiente a la cola con su `retomar: Option<PathBuf>` parcial para que otra pestaña sana la concluya sin perder las filas ya leídas.
   - Compartir el ámbito de `ReusoConsultas` en todos los canales de Fase 2 cuando aplique.
3. **Resiliencia de `historico_open` y `calendar_open` (`bitacoras.rs`, `paquete.rs` · `D-02`, `D-03`, `D-07`):**
   - Bucle de reintento local (máx. 2 reintentos con espera `600 ms → 1800 ms`) ante fallos transitorios (`TIMEOUT`, `NETWORK`, `LOCAL_TIMEOUT`, respuesta cortada).
   - Preservar el código real devuelto por la extensión en `entrada["error"]` y en `paquete.rs` (agregar `HISTORICO_TIMEOUT`, `HISTORICO_NETWORK`, `HISTORICO_LINK`, `HISTORICO_RUT` al catálogo de motivos).
   - **Nunca** insertar una entrada con `estado == "FALLIDA"` en `s.historicos` (`bitacoras.rs:1248`).
   - En `paquete.rs:1658`, no marcar `HISTORICO_PENDIENTE` por filas cuyo `historico_lectura.error == "HISTORICO_RUT"` (registrarlas como `HISTORICO_SIN_RUT` en incidencias informativas).
   - Reiniciar el contador `s.historicos_fallidos` al cambiar de tribunal (para que un tribunal con problema puntual no suspenda el histórico de otros tribunales).
   - Emitir incidencia estructurada indicando índice de parte y tribunales afectados si algún `historico.json` de `historicos_extra` resulta inválido (`D-07`).
4. **Tolerancia por fila en calendario (`lecturas.rs` · `D-06` · Decisión 3.A):**
   - En `lecturas.rs:821-825`, cuando una fila individual tiene incoherencia `ENVIADO` sin fecha o `PENDIENTE` con fecha, omitir/aislar solo esa fila registrando la advertencia **`CAL_FILA_ESTADO_FECHA`** (con índice de fila y estado), conservando el resto de las proyecciones válidas de ese ingreso.
   - Documentar explícitamente en el informe del Agente C (para que el Orquestador lo registre en `ESTADO.md`) la **diferencia declarada frente a Flow Python** y ajustar el test/comparador de oráculo para esa regla.
5. **Coherencia `historia` ↔ `historia_en_paquete` (`descargador_ui.rs` · `D-04`):**
   - Al marcar «Historia de la causa», activar automáticamente «Historia en el paquete» (y si el usuario la desmarca expresamente, mostrar aviso ámbar: *"Las historias se guardarán en respaldo pero NO entrarán en Captura_CSMP.zip"*).

---

## 4. Diseño de la Pestaña `Duplicados` y Visual Flow Studio en Residencia (Punto 3)

### 4.1 Reglas y estructura de la hoja `Duplicados` (Decisión 2.C aprobada)
Se añade un módulo puro `duplicados.rs` ejecutado al cierre de `corrida::evaluar` sobre **todas las filas finales** de `CUMPLIMIENTO` y `ESPERA` (y también consignando duplicados detectados de entrada si existieran en modo legado):

- **Criterios de detección (ordenados por prioridad, sin duplicar grupos):**
  1. **`RUT + NOMBRE`**: mismo `rut_utilizable` (no vacío) **y** mismo `nombre` normalizado sin paréntesis (o similitud ≥ 95 % con igual número de palabras).
  2. **`MISMO RUT`**: mismo `rut_utilizable` (no vacío) pero distinto nombre normalizado (detecta errores tipográficos de nombre o RUT mal digitado en dos personas).
  3. **`MISMO NOMBRE`**: mismo `nombre` normalizado (≥ 2 palabras) cuando al menos una fila carece de RUT utilizable o difieren en RUT (detecta homónimos o duplicados donde una fila viene `0-0`).
- **Alcance clasificado por grupo:**
  - `SOLO CUMPLIMIENTO` (≥ 2 filas en Cumplimiento)
  - `SOLO ESPERA` (≥ 2 filas en Espera)
  - `CUMPLIMIENTO Y ESPERA` (aparece en ambas hojas — **prioridad crítica**).
- **Columnas de la pestaña `Duplicados`:**
  `GRUPO_ID` | `CRITERIO` | `ALCANCE` | `HOJA` | `FILA FINAL` | `TRIBUNAL` | `RIT` | `RUT` | `NOMBRE NNA` | `RESIDENCIA` | `CLAVE INGRESO` | `OBSERVACIÓN`
- **Dónde aparece (regla estricta según Decisión 2.C):**
  1. **`Informe Residencia AAAAMMDD.xlsx` — Perfil `Revisión interna`:** **SÍ incluye** la 4.ª pestaña `Duplicados` (generada y verificada en el paso 8 de `operativo.ps1`, con encabezados claros y autofiltro).
  2. **`Informe Residencia AAAAMMDD.xlsx` — Perfil `Envío institucional limpio`:** **NO incluye** la pestaña `Duplicados` (ni la columna `REGLA ALERTA COLOR`). Se conservan estrictamente las **3 hojas originales**: `CUMPLIMIENTO`, `ESPERA`, `NNA con Orden de Busqueda`, y el paso 8 de `operativo.ps1` valida que el conteo de hojas permanezca intacto en este perfil.
  3. **`Control Residencia AAAAMMDD.xlsx`:** **SIEMPRE incluye** la hoja `Duplicados` (tabla con autofiltro + métricas en `Resumen`: `Grupos duplicados (Nombre/RUT)` y `Filas involucradas en duplicados`).
  4. **Interfaz `Residencia` (Etapa `2 · Revisar`):** **SIEMPRE incluye** la 4.ª sub-vista `VistaRevision::Duplicados` junto a `Filas`, `Órdenes` y `Eliminados`, con filtro rápido por alcance (`Todos`, `Cumplimiento y Espera`, `Solo Cumplimiento`, `Solo Espera`) y salto directo a cada fila.

### 4.2 Rediseño visual alineado a «Flow Studio»
- Eliminar `#[path = "../../app/src/theme.rs"]` y usar directamente el `theme.rs` Fluent de Flow Studio (`Segoe UI` + `Consolas` + respaldo `seguisym.ttf`).
- Sustituir todos los controles estándar por los componentes del Asistente:
  - Botones de acción principal («Cargar y comprobar», «Calcular vista previa», «Exportar los dos libros») → `theme::primary(ui, p, ...)`.
  - Confirmaciones / aplicar ajuste / aprobado → `theme::success_button(ui, p, ...)`.
  - Acciones destructivas («Retirar», «Cancelar») → `theme::danger_button(ui, p, ...)`.
  - Navegación de pasos (`1 · Importar`, `2 · Revisar`, `3 · Exportar`) y sub-vistas (`Filas`, `Órdenes`, `Eliminados`, `Duplicados`) → `theme::segmented_tab(...)`.
  - Filtros KPI en Revisar (`Todas`, `Requieren decisión`, `Cambios clave`, `Duplicados`, etc.) → `theme::kpi_pill(...)`.
  - Barra de salud de fuentes → `theme::status_pill(...)` con semáforo real (verde / ámbar / rojo) + `theme::shield_badge(...)` («Solo lectura local»).
  - Agrupación en tarjetas elevadas `theme::card(p)` y `theme::card_subtle(p)`.

---

## 5. Arquitectura de Integración de Residencia en Flow Rust — Patrón Meta 4 (Punto 4)

> [!NOTE]
> **Por qué `crates/flow-csmp/` y no `rust/crates/flow-captura/`:** durante la Fase 0 verificamos que `rust/crates/flow-captura` ya existía en el workspace histórico congelado `rust/` (que `PLAN.md` prohíbe tocar). Por eso el crate compartido se creó en **`crates/flow-csmp/`**, limpio, independiente y ya integrado en `0897f6f`.

```mermaid
flowchart TD
    FC["crates/flow-csmp · YA EXTRAÍDO (Fase 0 · 0897f6f)\n(Lector CSMP_CAPTURE + Revisión bitácoras\n+ rut_canonico + persona_por_rut · SIN egui)"]
    FM["rust/crates/flow-meta4\n(Lógica y exportación Meta 4)"]
    FA["rust/crates/flow-anonimo\n(Anonimizador)"]
    FR["residencia/ → librería flow-residencia (Agente B)\n(Entrada, cotejo, reglas, duplicados, salida · SIN egui obligatorio)"]
    APP["app/ (flow_rust.exe) · Integración UI (Agente A)\nNavegación Flow Studio:\nDescargador | Meta 4 | Residencia | Trabajo |\nCorreos | Resoluciones | Resultados | Contactos | Anonimizador | Ajustes"]

    FC --> APP
    FC --> FR
    FM --> APP
    FA --> APP
    FR --> APP
```

### Pasos exactos de integración (espejo de Meta 4)
1. **✅ COMPLETADO en Fase 0 (`0897f6f`) — Extraer `crates/flow-csmp/`:**
   - Contiene `contrato.rs`, `json.rs`, `revision.rs`, `revision/v1.rs`, `tablas.rs`, `tablas/columnas.rs` y `lib.rs` (con `rut_canonico` y `persona_por_rut` compartidos), sin dependencias GUI.
   - `app/src/captura.rs` re-exporta `pub use flow_csmp::*;` (0 rupturas en los 151 tests `--lib`).
   - `residencia/Cargo.toml` ya depende de `flow-csmp = { path = "../crates/flow-csmp" }` en vez de `flow_rust`.
2. **Agente B — Convertir `residencia/` en librería pura `flow-residencia`:**
   - Dejar `eframe`/`egui`/`rfd` como dependencias opcionales detrás de `feature = "standalone"` (y el binario `informe_residencia` con `required-features = ["standalone"]`), de modo que `app/` importe solo la lógica pura sin duplicar GUI ni `eframe`.
3. **Agente A — Añadir en `app/Cargo.toml` y crear `app/src/residencia_ui.rs`:**
   - `flow-residencia = { path = "../residencia", default-features = false }`
   - Crear `pub struct ResidenciaVista` (análogo a `app/src/meta4_ui.rs`) usando `crate::theme` de Flow Studio y `mpsc` / hilo de fondo para carga y exportación.
4. **Agente A — Conectar en `app/src/ui.rs` (`Vista::Residencia`):**
   - Agregar `(Vista::Residencia, "📑", "Residencia")` (glifo soportado en `seguisym.ttf`) en el rail lateral justo después de `Meta 4`.
   - Agregar acceso directo en la paleta de comandos `Ctrl+K` (`"Ir a Residencia"`).
   - Agregar en `descargador_ui.rs` un botón **"Abrir en Residencia"** junto a «Abrir en Trabajo» cuando el paquete recién creado incluya modalidad Residencia (`modality == "1"`), precargando el ZIP automáticamente en `ResidenciaVista`.
   - Mantener `flow_rust.exe` como **único ejecutable Windows** actualizable en el lugar desde `%LOCALAPPDATA%\FlowRust\actualizaciones` (cumpliendo `AGENTS.md`).

---

## 6. Archivos Necesarios en tu Carpeta Local de Trabajo (Punto 5)

Debemos distinguir **dos carpetas distintas** para cumplir estrictamente las reglas de seguridad de `AGENTS.md` (sin datos personales reales ni archivos reales en entornos de IA):

### 6.1 Carpeta local para que los agentes de IA trabajen (en Morphy o aquí) — **100 % ANONIMIZADO**
Coloca en una carpeta dedicada (por ejemplo `C:\Trabajo\insumos-anonimos\`, **fuera del repo** y **nunca** commiteada):

| # | Archivo / Carpeta | Cómo generarlo | Para qué lo usan los agentes |
|---|---|---|---|
| 1 | **Clon local de `MatiGaete2023/waffle`** | `git fetch origin` sobre tu clon y checkout de **`estudio/integracion-residencia-resiliencia-20261203`** (`0897f6f`) | Código fuente unificado ya en verde y creación de los 3 worktrees en Morphy. |
| 2 | **`Captura_CSMP.zip` ANONIMIZADO** | Abrir tu `Captura_CSMP.zip` real en **Flow Rust → Anonimizador** y usar el ZIP de salida en `Anonimizados_*` | Probar Residencia, Meta 4 y el Asistente con la estructura real de los 17 tribunales, conteos reales y casos duplicados sin exponer ningún RUT ni nombre real. |
| 3 | **Planilla base de Residencia ANONIMIZADA** | Pasar una copia por `python tools/anonimizar_excel.py` (o vaciar nombres/RUT y dejar 10–15 filas ficticias conservando encabezados, fórmulas, formatos y hoja de cupos) | Verificar la conservación de formato COM en `operativo.ps1`, las 3 hojas limpias de `Envío institucional limpio`, la 4.ª hoja `Duplicados` en `Revisión interna` y el catálogo de cupos. |
| 4 | **`Control Residencia` anterior ANONIMIZADO** *(opcional)* | Anonimizar con `tools/anonimizar_excel.py` o usar uno sintético | Validar la continuidad del 2.º mes (`Vínculos`, `Inventario`, `Equivalencias`). |
| 5 | **Diagnósticos anónimos de la descarga real** | Copiar desde la carpeta del paquete: `Captura_CSMP.diagnostico_cobertura.json`, `respaldo/proceso.json`, `resumen.json`, `diagnostico_columnas_html_xls.json`, `diagnostico_bitacoras.json`, `diagnostico_calendarios.json`, y si existen `historico/estructura_historico.json` y `historia/estructura_pestanas.json` | Reproducir los pesos de 17 tribunales (Concepción = 140) y validar los nuevos motivos de cobertura y el planificador ponderado. |
| 6 | **Listado de nombres/placeholders de plantillas de correo** *(sin contactos reales)* | Un texto/JSON con los nombres y variables de las plantillas de `Ajustes` que más usas (sin correos reales) | Verificar que el nuevo panel `+ Nuevo borrador desde plantilla` (Decisión **1.B**) cubra todas tus plantillas activas. |
| 7 | **Este informe + `EXPORT_CONVERSACION_IA.md`** | Copiar en las notas del proyecto en Morphy | Contexto compartido para el Orquestador y los 3 agentes. |

> [!CAUTION]
> **Nunca** pongas dentro de la carpeta visible a la IA ni en el repositorio: `Captura_CSMP.zip` sin anonimizar, archivos HTML de `respaldo/`, Excel con nombres/RUT reales, contactos reales (`contactos.json`) ni cookies/HAR.

### 6.2 Carpeta local en tu PC Windows solo para TU prueba real (fuera de los agentes)
- **Asistente:** `Captura_CSMP.zip` (o Excel RUS) + tu `%APPDATA%\FlowRust\` (contactos, plantillas, matrices Word).
- **Residencia:** Planilla base `.xlsx`/`.xlsm` + `Captura_CSMP.zip` (descargado con **Bitácoras + Calendarios + Historia + Historia en el paquete + Histórico** activos) + `Control Residencia` del mes previo.
- **Resultados / Meta 4:** Carpeta de descarga (`resumen.json` + verificaciones + `.xls`/`.xlsx`), o carpeta `Paquete CSMP …` completa (`respaldo/proceso.json` + subcarpetas).

---

## 7. Mejoras en el Asistente · Vista `Correos` (Punto 6 · Decisión 1.B aprobada)

### 7.1 Eliminar correos propuestos
- **En cada tarjeta de la lista lateral (`correos_lista`):** botón compacto `×` (con tooltip *"Eliminar este borrador propuesto del lote"*).
- **En la barra de acciones del editor del borrador seleccionado:** `theme::danger_button(ui, p, "🗑  Eliminar borrador")`.
- **En la barra superior del lote (junto a `Guardar borradores marcados`):** acción secundaria `"Eliminar no marcados"` (con confirmación de 1 clic si hay >1 borrador).
- **Red de seguridad (Deshacer):** al eliminar un borrador se guarda en `ultimo_borrador_eliminado: Option<(usize, Borrador)>` y se muestra una barra/botón temporal **`↩ Deshacer eliminación`** (no borra archivos `.eml` ya escritos en disco ni borradores ya guardados en Outlook; si el borrador ya tenía `guardado.is_some()`, advierte que solo se quita de la vista).
- **Integridad de estado (`A-02`):** al eliminar índice `j`, actualizar `self.borradores.remove(j)`, `self.huellas_cache.remove(j)`, recalcular `self.bsel`, invalidar `self.obsoletos`, limpiar `self.huellas_cache[j] = None` en cada edición y llamar a `self.marcar_sucio()`.

### 7.2 Elegir una plantilla de correo, trabajar sobre ella y agregarla al lote (Decisión 1.B)
Se incorpora un panel desplegable **`+ Nuevo borrador desde plantilla`** en la vista `Correos` (ampliando y unificando el flujo de «Correo manual» / «Gestión particular»):

1. **Selector completo de `self.cfg.plantillas`:**
   - Desplegable con **todas las plantillas activas (no archivadas)** configuradas en Ajustes: `espera`, `cumplimiento`, `informes`, `programa_espera`, `programa_vencido`, `programa_por_vencer`, `medidas`, `especial`, `proyectos` y cualquier plantilla personalizada creada por el usuario.
   - **Sin bloqueo por filas vacías:** funciona tanto con una tabla cargada en Trabajo como con 0 filas seleccionadas.
2. **Alcance opcional de nómina desde Trabajo:**
   - *Sin filas (correo libre basado en plantilla)*,
   - *Con las filas marcadas en Trabajo*, o
   - *Con las filas filtradas de un tribunal/programa específico* (cuando haya datos cargados en Trabajo).
3. **Espacio de trabajo previo editable antes de agregar al lote:**
   - `Para` (con sugerencias rápidas desde `Contactos` y `Tribunales`),
   - `CC` (preservando siempre el obligatorio **`ucc_concepcion@pjud.cl`**),
   - `Asunto` y `Cuerpo` (pre-rellenados con la plantilla seleccionada, variables resueltas y firma institucional),
   - Adjuntos libres opcionales (cualquier archivo local).
4. **Botón primario **`+ Agregar al lote de borradores`**:**
   - Añade el nuevo borrador al `Vec<Borrador>`, lo selecciona automáticamente en el editor del lote y lo etiqueta con **`origen_personalizado: true`** (`A-01`) para que volver a pulsar **«Preparar borradores»** recalcule solo los automáticos **sin sobrescribir** los agregados desde plantilla.
   - Todos los borradores pasan por el mismo circuito seguro (`outlook::guardar_outlook_lote` con **`mail.Save()` únicamente** y CC fijo `ucc_concepcion@pjud.cl`, o exportación `.eml`).

### 7.3 Nuevas Reglas de Dominio del Asistente y Descargador (`BIT-01` y `MOT-01` · Decisión expresa del usuario)

#### A. `BIT-01` — Acreditación de gestión del Centro en bitácoras y significado de `"Al tribunal"` (**Agente A**)
- **Regla de negocio (SITFA):** en la tabla de bitácora RUS, el bloque izquierdo (`Tipo Observación`, `Etapa`, `Fecha Centro`, `Usuario Centro`, `Observación Centro`) corresponde siempre a gestiones realizadas por el **Centro**, y el bloque derecho (`Fecha Tribunal`, `Usuario Tribunal`, `Observación Tribunal`) a la respuesta del **Tribunal**.
  - Si existe texto bajo **`Observación Centro`** (`text` no vacío) o datos bajo **`Tipo Observación`**, **`Etapa`**, **`Fecha Centro`** y **`Usuario Centro`**, **es una gestión realizada por el Centro**.
  - Cuando **`Tipo Observación`** dice **`"Al tribunal"`**, significa que la observación realizada por el **Centro es con cargo al tribunal** (espera respuesta del tribunal); **nunca** debe desacreditar la autoría del Centro ni enviarla a «Origen del centro sin acreditar».
- **Causa raíz en el código actual:** `crates/flow-csmp/src/revision/v1.rs:228` anula `centro` cuando existe cualquier `BITACORA_ADVERTENCIA` (como el desajuste en columnas del Tribunal de `lecturas.rs:250-252`), y el Asistente (`app/src/captura_trabajo.rs:753`, `app/src/captura_trabajo/cronologia.rs:154`) solo consultaba `revision.acredita_centro(f)`.
- **Implementación exacta (`app/src/captura_trabajo.rs`, `app/src/captura_trabajo/cronologia.rs`, `app/src/ui.rs`):**
  1. Incorporar `es_gestion_centro(evento: Fila<'_>, revision: &Revision) -> bool`: devuelve `true` si `revision.acredita_centro(evento)` **o** si la fila verificada proviene de los campos del Centro (`!evento.get("text").trim().is_empty()` o presencia de `event_type`/`stage`/`event_at`/`author` con `origin == "CENTRO"` y `origin_verified == "true"`), independientemente de que `event_type` sea `"Al tribunal"` o exista `BITACORA_ADVERTENCIA` en la respuesta del tribunal.
  2. Usar `es_gestion_centro` tanto al construir `notas_por_ingreso` (`captura_trabajo.rs:753`) como en `cronologia::leer` (`cronologia.rs:154`).
  3. En la pestaña `Bitácora` de `app/src/ui.rs`, rotular las entradas con `al_tribunal == true` de forma explícita como gestión del **Centro con cargo (Al tribunal)** y mantener el aviso ámbar si llevan ≥30 días sin respuesta del tribunal.

#### B. `MOT-01` — Espera en RUS + Ingreso efectivo vigente en «Ingreso Histórico Protección» (SIS) → `NOMENCL` (**Agente C + Agente A**)
- **Regla de negocio:** cuando un registro aparece en **`Mode::Espera`** en RUS, pero en el apartado **`Ingreso Histórico Protección`** (tabla `historico_proteccion`) el **mismo programa o derivación** figura con **`Fecha Ingreso`** informada y **sin `Fecha Egreso`**, significa que el NNA ya registró ingreso efectivo en Sistema SIS y solo falta regularizar informáticamente la causa en SITFA.
- **Parte 1 — Descargador (`Agente C · Paso C5b` · `lecturas.rs`, `historico.rs`, `paquete.rs`):**
  - En `app/src/descargador/lecturas.rs::leer_historico` (`:615-629`), extraer también la columna opcional **`"Fecha Ingreso"`** (`col_ingreso = cabecera.iter().position(|c| *c == normalizar("Fecha ingreso"))`, tolerando ausencia en HTML antiguos) y emitir `"Fecha ingreso": valor_o_vacio`.
  - En `app/src/descargador/historico.rs::capturar` (`:176`), persistir `"fecha_ingreso": f["Fecha ingreso"]` en `historico.json` (manteniéndolo opcional en `cargar` para compatibilidad retroactiva).
  - En `app/src/descargador/paquete.rs:1724`, incluir `"Fecha ingreso": f["fecha_ingreso"]` dentro del `raw_json` de `historico_proteccion.csv` (**sin cambiar las columnas CSV del contrato `CSMP_CAPTURE`** ni romper `crates/flow-csmp` ni `residencia/`).
- **Parte 2 — Asistente y Motor (`Agente A · Paso A2b` · `captura_trabajo.rs`, `motor.rs`, `motor/historia.rs`, `trabajo.rs`, `producto_excel.rs`, `productos.rs`):**
  - En `app/src/captura_trabajo.rs:913-952` (`ResumenHistorico`), leer `"Fecha ingreso"` / `"Fecha Ingreso"` desde `raw_json` (verificando que no esté vacía ni sea guiones `--`/`---`) junto con `egreso_date` vacío o guiones (`sin_fecha_egreso`), exponiendo los programas verificados con **ingreso efectivo vigente** (`ingresos_vigentes: Vec<String>`).
  - En `app/src/motor/historia.rs` + `app/src/motor.rs::espera`, agregar la regla **`HISTORIA.ESPERA_INGRESO_EFECTIVO_SIS`** (extensión aprobada expresamente por el usuario; la constante de texto vive en `motor/historia.rs`, **fuera** de `config.rs::TEXTOS` para mantener `tools/verificar_textos_umbrales.py` y `src/nurus/personal/textos_base.json` 100 % intactos y sin tocar `src/`):
    - Si `Mode::Espera` y `ctx.captura.historico` verificado contiene el mismo programa/derivación en `ingresos_vigentes` (cotejo normalizado de derivación/programa), emitir con el prefijo estándar (`Nombre + Siglas programa: `):
      > `{PREFIJO}Atendido que en Sistema SIS se registra ingreso efectivo a la derivación "{PROGRAMA}", se remite proyecto de resolución a fin de aplicar nomenclatura "Ingreso Efectivo", a fin de regularizar informáticamente la causa.`
  - En `app/src/motor.rs::acciones` (`:809`), agregar `"HISTORIA.ESPERA_INGRESO_EFECTIVO_SIS"` para activar **`"NOMENCL"`**.
  - En `app/src/trabajo.rs` (al construir/recalcular registros), si el motor emite `"HISTORIA.ESPERA_INGRESO_EFECTIVO_SIS"` y el usuario no definió override manual de `RES`, pre-marcar **`r.res = "NOMENCL".into()`** (el valor canónico de `TIPOS_RES` aceptado por la validación de Excel en `producto_excel.rs` y `copia_excel.rs`, y que en `productos.rs:665` extrae automáticamente `{{NOMENCLATURA}} = "Ingreso Efectivo"` para el proyecto de resolución Word).

---

## 8. Plan de Ejecución Paso a Paso con 3 Agentes + Orquestador en Morphy (Punto 7)

### 8.1 Estado de la Integración y Propiedad de Archivos

```mermaid
flowchart TB
    BASE["✅ FASE 0 + AGENTE B COMPLETADOS · origin/estudio/integracion-residencia-resiliencia-20261203\nCommits 0897f6f (Fase 0 + flow-csmp) → 4b78b16 (Agente B auditado + endurecido)"]
    BASE --> C["Agente C · Descargador (LPT + Históricos + 3A + MOT-01 Fecha Ingreso)\nRama: estudio/agente-c-descargador-lotes-20261203\nArchivos: flujo_paquete.rs, bitacoras.rs,\nhistorico.rs, paquete.rs, lecturas.rs, descargador_ui.rs"]
    BASE --> A["Agente A · Correos (1B) + BIT-01 + MOT-01 Motor + UI Residencia Flow Studio (2C)\nRama: estudio/agente-a-asistente-ui-20261203\nArchivos: app/Cargo.toml, app/src/ui.rs, productos.rs, preparados.rs,\ncaptura_trabajo.rs, cronologia.rs, motor.rs, motor/historia.rs, trabajo.rs, residencia_ui.rs"]
    C & A --> ORQ["Orquestador (Antigravity)\nRevisión informes firmados → Integración (C → A)\n→ probar_app.sh todo + verificadores → CI entrega=true (.exe + SHA256.txt)"]
```

### 8.2 Asignación detallada paso a paso por Agente

#### ✅ Fase 0 — Preparación y Extracción Compartida (Orquestador — COMPLETADA · `0897f6f`)
- Unificación limpia de `origin/estudio/agente-a-resiliencia-ui-20261202` (`0761554`) + `residencia/` y `docs/residencia/` (`142e343`), extracción de `crates/flow-csmp/`, y fixes `R-09` y `R-10`.

#### ✅ Agente B — Residencia: Librería `flow-residencia`, Bugs (`R-01..R-12`) y Pestaña `Duplicados` (Decisión 2C) — COMPLETADO E INTEGRADO (`4b78b16`)
- Integrado y endurecido por el Orquestador en `origin/estudio/integracion-residencia-resiliencia-20261203` (`4b78b16`):
  - Librería pura `flow-residencia` (`default = []`, GUI/binario tras `standalone`), `R-01` (`flow_csmp::rut_canonico` + `persona_por_rut` + `"RUT (->RCEI)"`), `R-02` (`!r.persona.is_empty()`), `R-04` (`.xls` → `SaveAs 51`), `R-06` (liberación COM completa + `"incluir_regla_alerta"` en JSON + limpieza en `EnvioLimpio`), `R-07` (`BTreeMap` en `evidencia::bitacoras` + `fila_manual` por RIT), `R-11` (`comun::temporal` atómico), `R-12` (0 warnings Linux/Windows), `duplicados.rs` sin grupos redundantes + orden `Duplicados` después de `Resumen` en `operativo.ps1` + métricas en `Control::resumen`.
  - Validado: `cargo test --locked` (librería y `--all-features`, 92 passed, 7 ignored COM), `cargo clippy --locked -- -D warnings` (0 warnings), `check_real_ids.py` y `check_contactos.py --stage` en verde.

---

#### Agente C — Descargador: Paquetes Grandes, Multipestaña Fase 2, Históricos, `3A` y `MOT-01` (`Fecha Ingreso`)
- **Base:** `origin/estudio/integracion-residencia-resiliencia-20261203`
- **Rama:** `estudio/agente-c-descargador-lotes-20261203`
- **Archivos exclusivos:** `app/src/descargador/flujo_paquete.rs`, `app/src/descargador/bitacoras.rs`, `app/src/descargador/historico.rs`, `app/src/descargador/paquete.rs`, `app/src/descargador/lecturas.rs`, `app/src/descargador_ui.rs` (solo sección opciones/aviso `historia_en_paquete`), y tests del comparador de oráculo afectados por 3A.
- **Paso a paso:**
  1. **Paso C1 — Planificador ponderado Fase 2 (`flujo_paquete.rs` · D-01):** Leer `resumen.json` de Fase 1; filtrar consultas con `registros > 0` (saltar `SIN_RESULTADOS`); dividir consultas con >25 filas en chunks de página/fila; ordenar LPT (mayor a menor); persistir micro-unidades en `bitacoras_partes` de `proceso.json` para que «Retomar paquete…» siga funcionando sin pérdida.
  2. **Paso C2 — Work-stealing con tolerancia a fallos en `bitacoras_repartidas` (`flujo_paquete.rs` · D-01, D-05):** Si una pestaña falla en una micro-unidad y quedan pestañas sanas (`trabajadores_vivos > 0`), reencolar la micro-unidad con su carpeta parcial (`traslados < 1`) para que otra pestaña la termine; conectar `ReusoConsultas` en todas las pestañas cuando aplique.
  3. **Paso C3 — Resiliencia `historico_open` y `calendar_open` (`bitacoras.rs`, `historico.rs`, `paquete.rs` · D-02, D-03, D-07):** Reintento automático (2 veces con backoff 600/1800 ms) en errores transitorios; preservar código real de extensión (`HISTORICO_TIMEOUT`, `HISTORICO_NETWORK`, `HISTORICO_LINK`); **no** insertar entradas `FALLIDA` en caché `s.historicos`; reiniciar `s.historicos_fallidos` al cambiar de tribunal; excluir `HISTORICO_RUT` de `historico_pendientes` (registrando incidencia informativa `HISTORICO_SIN_RUT`); registrar incidencia explícita si falla algún `historicos_extra`.
  4. **Paso C4 — Tolerancia por fila en calendario (`lecturas.rs` · D-06 · Decisión 3A):** Aislar solo la fila incoherente `ENVIADO` sin fecha / `PENDIENTE` con fecha como advertencia `CAL_FILA_ESTADO_FECHA`, conservando el resto de las proyecciones válidas de ese ingreso; ajustar el oráculo/test correspondiente y redactar en el informe el texto exacto de **diferencia declarada vs Flow Python** para que el Orquestador lo registre en `ESTADO.md`.
  5. **Paso C5 — Coherencia `historia` ↔ `historia_en_paquete` (`descargador_ui.rs` · D-04) y Paso C5b — `MOT-01` (`Fecha Ingreso` en histórico · `lecturas.rs`, `historico.rs`, `paquete.rs`):**
     - Auto-marcar `historia_en_paquete` al activar `historia` y mostrar aviso ámbar si el usuario la desactiva manualmente.
     - En `lecturas.rs::leer_historico`, extraer la columna opcional `"Fecha Ingreso"`; guardarla en `historico.rs::capturar` como `"fecha_ingreso"` (opcional en `cargar` para compatibilidad retroactiva); incluir `"Fecha ingreso"` en `raw_json` de `historico_proteccion.csv` en `paquete.rs:1724` (sin alterar columnas CSV del contrato `CSMP_CAPTURE`).
  6. **Paso C6 — Pruebas y evidencia:**
     - Test sintético multipestaña asimétrico (17 tribunales, 140 filas en 1 tribunal): reparto equilibrado ≤35 % por pestaña y absorción ante caída de 1 pestaña.
     - Tests de `historico_open`, `CAL_FILA_ESTADO_FECHA` (3A), y propagación de `"Fecha Ingreso"` hasta `raw_json` de `historico_proteccion.csv` (`MOT-01`).
     - Correr `tools/probar_app.sh todo`, `tools/verificar_solo_lectura.py`, `tools/inventario_escrituras.py`.
     - Escribir informe firmado `docs/migracion_python_rust/informes/AGENTE_C_20261203_descargador_lotes.md`.

---

#### Agente A — Asistente (`Correos` 1B + `BIT-01` + `MOT-01` Motor) + Integración Visual «Flow Studio» de Residencia en `app/`
- **Base:** `origin/estudio/integracion-residencia-resiliencia-20261203` (`4b78b16` — `flow-residencia` ya listo)
- **Rama:** `estudio/agente-a-asistente-ui-20261203`
- **Archivos exclusivos:** `app/Cargo.toml`, `app/Cargo.lock`, `app/src/lib.rs`, `app/src/main.rs`, `app/src/ui.rs`, `app/src/productos.rs`, `app/src/preparados.rs`, `app/src/captura_trabajo.rs`, `app/src/captura_trabajo/cronologia.rs`, `app/src/motor.rs`, `app/src/motor/historia.rs`, `app/src/trabajo.rs`, `app/src/residencia_ui.rs` *(nuevo)*, `app/src/descargador_ui.rs` (solo botón «Abrir en Residencia» coordinado con C).
- **Paso a paso:**
  1. **Paso A1 — Eliminar correos propuestos y corregir caché (`ui.rs`, `productos.rs` · A-01, A-02):**
     - Eliminación individual (`×` en tarjeta + `danger_button("🗑 Eliminar borrador")` en editor), eliminación masiva de no marcados, y botón `↩ Deshacer eliminación`.
     - Invalidar `huellas_cache` (`A-02`) y preservar borradores `origen_personalizado` al re-preparar (`A-01`).
  2. **Paso A2 — Selector `+ Nuevo borrador desde plantilla` (Decisión 1B · `ui.rs`, `productos.rs`):**
     - Desplegable con **todas las plantillas activas no archivadas** de `self.cfg.plantillas`, **sin exigir filas en Trabajo**, nómina opcional desde Trabajo, vista previa editable (`Para`, `CC` con `ucc_concepcion@pjud.cl` obligatorio, `Asunto`, `Cuerpo`, adjuntos libres) y `+ Agregar al lote de borradores`. Sin lector Excel externo; Outlook solo `Save()`.
  3. **Paso A2b — Reglas de dominio `BIT-01` y `MOT-01` (`captura_trabajo.rs`, `cronologia.rs`, `motor.rs`, `motor/historia.rs`, `trabajo.rs`, `ui.rs`):**
     - **`BIT-01`:** Implementar `es_gestion_centro` en `captura_trabajo.rs` y `cronologia.rs`: toda fila verificada con `Observación Centro` (`text`) o columnas del Centro (`Tipo Observación`, `Etapa`, `Fecha Centro`, `Usuario Centro`) acredita gestión del Centro aunque `Tipo Observación == "Al tribunal"` (gestión del Centro **con cargo** al tribunal) o exista `BITACORA_ADVERTENCIA` por respuesta del tribunal. Reflejarlo claramente en la pestaña `Bitácora` de `ui.rs`.
     - **`MOT-01`:** Leer `"Fecha ingreso"` / `"Fecha Ingreso"` desde `raw_json` de `historico_proteccion` en `captura_trabajo.rs` (`ingresos_vigentes`: fecha de ingreso presente y sin fecha de egreso); en `motor/historia.rs` y `motor.rs::espera`, emitir la regla `HISTORIA.ESPERA_INGRESO_EFECTIVO_SIS` (constante fuera de `config.rs::TEXTOS` para no romper `verificar_textos_umbrales.py`) con texto exacto:
       `{PREFIJO}Atendido que en Sistema SIS se registra ingreso efectivo a la derivación "{PROGRAMA}", se remite proyecto de resolución a fin de aplicar nomenclatura "Ingreso Efectivo", a fin de regularizar informáticamente la causa.`
       Activar `"NOMENCL"` en `motor::acciones` y pre-marcar `r.res = "NOMENCL"` en `trabajo.rs` cuando no exista override manual, de modo que la planilla exportada marque `RES = NOMENCL` y Word extraiga `{{NOMENCLATURA}} = "Ingreso Efectivo"`.
  4. **Paso A3 — Vista integrada `Residencia` en Flow Studio (`app/src/residencia_ui.rs`, `app/src/ui.rs`, `app/Cargo.toml` · sobre `4b78b16`):**
     - Integrar `flow-residencia = { path = "../residencia", default-features = false }` (`Vista::Residencia` en rail lateral y `Ctrl+K`).
     - Construir las 3 etapas (`1 · Importar`, `2 · Revisar` con 4.ª sub-vista **`Duplicados`** usando `flow_residencia::duplicados::detectar`/`resumen`, `3 · Exportar` con aviso de Decisión **2C**) usando `crate::theme` Fluent de Flow Studio, semáforo real de salud (`R-05`) y botón «Abrir en Residencia» en Descargador.
  5. **Paso A4 — Pruebas y evidencia:**
     - Tests unitarios y kittest: eliminar/deshacer borrador, plantilla `1B`, `BIT-01` (`Al tribunal` + `Observación Centro` + `BITACORA_ADVERTENCIA` acredita Centro), `MOT-01` (Espera + `historico_proteccion` con `Fecha Ingreso` y sin `Fecha Egreso` emite observación exacta, `r.res == "NOMENCL"`, Excel exporta `RES = NOMENCL` y Word extrae `Ingreso Efectivo`), `Vista::Residencia` + `Duplicados` + `R-05` + contraste WCAG AA.
     - Correr `tools/probar_app.sh todo`, `tools/verificar_textos_umbrales.py` y `cargo clippy --manifest-path app/Cargo.toml --lib -- -D warnings`.
     - Escribir informe firmado `docs/migracion_python_rust/informes/AGENTE_A_20261203_correos_residencia_ui.md`.

---

#### Fase Final — Integración, Validación y Entrega Windows (Orquestador)
1. Auditar informes firmados de C y A (`Firma`, SHA, archivos exclusivos).
2. Integrar en orden sobre `estudio/integracion-residencia-resiliencia-20261203`: **Agente C** → **Agente A** (Agente B ya integrado en `4b78b16`).
3. Validar suite completa (`tools/probar_app.sh todo`, `crates/flow-csmp`, `residencia`, `clippy -D warnings`, todos los verificadores estáticos).
4. Actualizar `ESTADO.md` (registrando diferencias declaradas `3A`, `BIT-01` y `MOT-01` + extensión `2.13.0`), `PLAN.md` y `REGISTRO_IMPLEMENTACION.md`.
5. Lanzar CI GitHub Actions `Flow Rust local · Windows` con `entrega=true` (`flow_rust.exe` + `SHA256.txt` + capturas OpenGL Windows).

---

## 9. Cómo Trabajar con los Agentes en Morphy (`appmorphy.com`)

### 9.1 Estado actual y coordinación (Morphy Freemium + Orquestador en Antigravity)
- **Agente B** ya está **terminado, auditado e integrado** en `origin/estudio/integracion-residencia-resiliencia-20261203` (`4b78b16`).
- Solo quedan activos **Agente C** y **Agente A** en Morphy (cada uno en su rama/worktree) y **Antigravity** aquí como Orquestador único.

### 9.2 Prompts actualizados listos para pegar en Morphy

> **Prompt completo (o ampliación si ya está corriendo) — Agente C (Descargador · LPT + Históricos + 3A + MOT-01 `Fecha Ingreso`):**
> *"Lee `AGENTS.md` y las secciones 2.1, 3, 7.3 (MOT-01 parte 1) y 8.2 (Agente C) de `docs/migracion_python_rust/informes/INFORME_AUDITORIA_Y_PLAN_MULTIAGENTE_20261203.md`. Trabajas SOLO en tu rama `estudio/agente-c-descargador-lotes-20261203` y SOLO en tus archivos del Descargador (`flujo_paquete.rs`, `bitacoras.rs`, `historico.rs`, `paquete.rs`, `lecturas.rs`, `descargador_ui.rs` sección historia). No toques `ESTADO.md`, `PLAN.md`, `REGISTRO_IMPLEMENTACION.md`, `src/`, `descargador/`, `rust/` ni `residencia/`. Además de C1..C5 (cola LPT en `bitacoras_repartidas`, work-stealing, reintentos y códigos reales en `historico_open`, fix `HISTORICO_RUT`, coherencia `historia_en_paquete` y **Decisión 3A** `CAL_FILA_ESTADO_FECHA`), implementa el **Paso C5b (`MOT-01`)**: en `lecturas.rs::leer_historico` extrae también la columna opcional `"Fecha Ingreso"` de la tabla «Ingreso Histórico Protección», guárdala en `historico.rs::capturar` como `"fecha_ingreso"` (opcional en `cargar` para compatibilidad retroactiva) e inclúyela en `raw_json` de `historico_proteccion.csv` en `paquete.rs:1724` como `"Fecha ingreso"` (sin cambiar las columnas CSV de `CSMP_CAPTURE`), con prueba unitaria/integración que confirme su presencia en el ZIP. Valida con `tools/probar_app.sh todo`, entrega tu informe firmado en `docs/migracion_python_rust/informes/AGENTE_C_20261203_descargador_lotes.md`, firma cada commit con `Agente: C · <herramienta>` y haz `git push -u origin estudio/agente-c-descargador-lotes-20261203`."*

> **Prompt completo (o ampliación si ya está corriendo) — Agente A (Correos 1B + `BIT-01` + `MOT-01` Motor + UI Residencia 2C):**
> *"Lee `AGENTS.md` y las secciones 4.2, 5, 7 (incluida 7.3: `BIT-01` y `MOT-01`) y 8.2 (Agente A) de `docs/migracion_python_rust/informes/INFORME_AUDITORIA_Y_PLAN_MULTIAGENTE_20261203.md`. **Agente B ya está integrado en `origin/estudio/integracion-residencia-resiliencia-20261203` (`4b78b16`)**. Trabajas SOLO en `estudio/agente-a-asistente-ui-20261203` y SOLO en `app/`. No toques `ESTADO.md`, `PLAN.md`, `REGISTRO_IMPLEMENTACION.md`, `residencia/`, `src/`, `descargador/` ni `rust/`. Ejecuta: (1) **A1–A2 (`1B`)**: eliminar borradores + deshacer, fix `huellas_cache` (`A-02`) y preservación de borradores (`A-01`), y `+ Nuevo borrador desde plantilla` solo con `self.cfg.plantillas` (sin lector Excel externo); (2) **A2b (`BIT-01`)**: en `captura_trabajo.rs`, `captura_trabajo/cronologia.rs` y `ui.rs`, acreditar como gestión del Centro toda fila verificada con `Observación Centro` (`text`) o columnas del Centro (`Tipo Observación`, `Etapa`, `Fecha Centro`, `Usuario Centro`), incluso cuando `Tipo Observación` sea `"Al tribunal"` (gestión del Centro **con cargo** al tribunal) o haya `BITACORA_ADVERTENCIA` del tribunal; (3) **A2b (`MOT-01`)**: en `captura_trabajo.rs`, `motor/historia.rs`, `motor.rs` y `trabajo.rs`, si un registro está en `Mode::Espera` pero `historico_proteccion` verificado trae el mismo programa/derivación con `"Fecha Ingreso"` informada (en `raw_json`) y sin `"Fecha Egreso"`, emitir con la constante en `motor/historia.rs` (NO en `config.rs::TEXTOS` para mantener `verificar_textos_umbrales.py` en verde) la observación exacta `{PREFIJO}Atendido que en Sistema SIS se registra ingreso efectivo a la derivación "{PROGRAMA}", se remite proyecto de resolución a fin de aplicar nomenclatura "Ingreso Efectivo", a fin de regularizar informáticamente la causa.`, activar `"NOMENCL"` en `motor::acciones` y pre-marcar `r.res = "NOMENCL"` en la planilla (de modo que Word resuelva `{{NOMENCLATURA}} = "Ingreso Efectivo"`); (4) **A3**: integrar `flow-residencia = { path = "../residencia", default-features = false }` en `app/src/residencia_ui.rs` y `Vista::Residencia` (Flow Studio `crate::theme`, sub-vista `Duplicados`, aviso Decisión `2C`, semáforo `R-05` y botón «Abrir en Residencia»). Regla inviolable: Outlook solo `Save()` y CC fijo `ucc_concepcion@pjud.cl`. Valida con `tools/probar_app.sh todo` y `python tools/verificar_textos_umbrales.py`, entrega tu informe firmado en `docs/migracion_python_rust/informes/AGENTE_A_20261203_correos_residencia_ui.md`, firma cada commit con `Agente: A · <herramienta>` y haz `git push -u origin estudio/agente-a-asistente-ui-20261203`."*

---

## 10. Productos Finales Esperados y Criterios de Aceptación

| Producto final | Descripción | Criterio verificable de salida (`HECHO`) |
|---|---|---|
| **0. Base unificada + `crates/flow-csmp` + `flow-residencia` (Fase 0 + Agente B)** | **✅ YA PUBLICADO** en `estudio/integracion-residencia-resiliencia-20261203` (`0897f6f` → `4b78b16`). | ✅ `app --lib` (151/151), `flow-csmp` (7/7), `residencia` (92/92 + 7 ignored COM), `clippy -D warnings` (0) y verificadores estáticos PASS. |
| **1. `flow_rust.exe` (--release) + `SHA256.txt`** | Ejecutable único Windows integrando Descargador + Meta 4 + **Residencia** + Asistente + Anonimizador, instalable sin reinstalar vía `%LOCALAPPDATA%\FlowRust\actualizaciones`. | CI GitHub Actions (`entrega=true`) en verde, `--self-test` OK, 0 warnings en `--lib` y `clippy`, todos los verificadores estáticos en verde. |
| **2. Descargador multipestaña balanceado + `3A` + `Fecha Ingreso` (`MOT-01`)** | Fase 2 con cola dinámica ponderada LPT, subpartición de tribunales grandes (Concepción), reintentos en `historico_open`, sin falsos `HISTORICO_PENDIENTE`, aviso `historia_en_paquete`, `CAL_FILA_ESTADO_FECHA` y `"Fecha ingreso"` en `historico_proteccion.csv`. | Test multipestaña asimétrico (≤35 % por pestaña + caída de 1 pestaña), test `CAL_FILA_ESTADO_FECHA` y test de `"Fecha ingreso"` en `raw_json` del ZIP. |
| **3. Módulo `Residencia` integrado en Flow Studio (`2C`)** | Pestaña propia en el rail lateral y `Ctrl+K`, estética Fluent idéntica al Asistente, semáforo real (`R-05`), botón «Abrir en Residencia», `Duplicados` solo en `Revisión interna` (`Envío institucional limpio` intacto con 3 hojas) + siempre en `Control` y UI. | Pruebas de integración + capturas OpenGL reales en Windows (`Flow_Rust_Local_Capturas_Windows`) verificadas visualmente sin recorte ni glifos faltantes. |
| **4. Asistente: `Correos` (`1B`), Bitácora (`BIT-01`) y Motor Espera↔SIS (`MOT-01`)** | Eliminación/deshacer y selector `+ Nuevo borrador desde plantilla` (`cfg.plantillas`); acreditación de gestión del Centro en bitácoras (`Al tribunal` = con cargo); nueva regla `HISTORIA.ESPERA_INGRESO_EFECTIVO_SIS` con `RES = NOMENCL` y Word `Ingreso Efectivo`. | Pruebas unitarias y kittest para `1B`, `BIT-01` y `MOT-01`, `verificar_textos_umbrales.py` PASS (0 discrepancias), guardia `Save()` + CC `ucc_concepcion@pjud.cl`. |
| **5. Informes firmados y trazabilidad** | `AGENTE_A_*.md`, `AGENTE_B_*.md`, `AGENTE_C_*.md` + actualización consolidada de `ESTADO.md` (diferencias declaradas `3A`, `BIT-01`, `MOT-01`), `PLAN.md` y `REGISTRO_IMPLEMENTACION.md` en la rama de integración (sin tocar `main`). | Cada commit con firma `Agente: <letra>`, verificado por el Orquestador antes de pasar a prueba operativa real del usuario (`ACEPTADO` reservado al acta del usuario). |
