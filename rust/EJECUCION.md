# Flow en Rust — plan de ejecución y estado

> **Aviso · Versión Python congelada (3-dic-2026).** La versión Python (Flow Python: `src/`, `descargador/`, `tests/`, `anonimizador/`, `META4_Bitacoras/`, `descargador_lite/` y la rama `flow-python`) **ya no recibe mejoras ni actualizaciones, salvo orden expresa del usuario**. Se conserva solo como referencia funcional y como oráculo de las pruebas de Flow Rust; todo desarrollo nuevo se hace en `app/` (Flow Rust). Ver [PYTHON_CONGELADO.md](../PYTHON_CONGELADO.md).

**Si eres otra IA o persona que retoma: lee este archivo entero y sigue desde el foco activo indicado abajo.**
Actualiza la tabla de estado y haz commit al terminar cada paso.

## 0. Cómo retomar

```bash
git fetch origin rust/producto && git checkout rust/producto
```

```bash
cd rust && cargo test --workspace
```

- Rama única de trabajo: `rust/producto`. No tocar `Rediseno` (herramientas Python) ni `main`.
- Plan general y decisiones: `docs/proyecto_rust/PLAN_PROYECTO_RUST_20261112.md`.
- Informe previo: `docs/migracion_rust/INFORME_MIGRACION_RUST_20261112.md`.
- El código Python del repo es la **especificación y el oráculo**. No se modifica.
- Antes de cada commit: `python3 tools/check_real_ids.py --stage && python3 tools/check_contactos.py --stage`.
- Commits pequeños, mensaje en español, push a `origin rust/producto`.

### Punto de continuación (13-nov-2026)

- Revisión de las tres ramas: `informe/migracion-rust` (`86fba39`) es antecesora de `plan/proyecto-rust`
  (`ef97158`), y ambas están contenidas en `rust/producto`. No hay trabajo divergente que integrar.
- Último avance anterior a esta continuación: `050a425` (8.1 y 8.2 terminados; CI Linux/Windows PASA).
- **Foco activo: 8.4, prueba del usuario en su equipo y perfil reales.** Los diez hallazgos del 13-nov
  están corregidos en `06be5cb`, con 144 pruebas, Clippy del ejecutable y comprobación cruzada Windows.
  CI 43360472798 aprobada en Linux/MV3 y Windows, con construcción, arranque del EXE y artefacto `Flow_Windows`.
  Detalle y regresiones: `REVISION_20261113.md`. Se conservó la base remota `0e56732` de META4,
  regeneración y plantillas. El uso real de SITFA/Outlook y la aceptación no se sustituyen por CI.
- Instrucción actual del usuario: continuar sobre la misma parte y sin ramas nuevas. Trabajar directamente en
  `rust/producto`; la convención antigua de una rama por fase del plan general queda sustituida para este trabajo.
- Objetivo ampliado vigente: terminar todos los pasos y pruebas y dejar un producto listo para usar. Tras 7.4,
  cerrar 5b.2/5b.3, 6.1, 8.1 y 8.2; no confundir un paso terminado con la entrega final del producto.

## 1. Reglas que no se negocian (decisión del usuario, 12-nov-2026)

1. Sin ingreso de datos en RUS ni SATURNO. No existe módulo de escritura.
2. Sin envío de correos. Outlook: solo guardar borrador. El identificador `Send` no puede aparecer en
   `crates/flow-outlook` (lo controla `crates/flow-outlook/tests/sin_envio.rs`).
3. Todo correo con CC `ucc_concepcion@pjud.cl` (constante `CC_FIJO`, no configurable).
4. Sin datos reales en repo, CI ni conversaciones: solo ficticios. Si alguien ofrece un archivo real, pedir el
   extracto anónimo (`descargador/extraer_estructura_*.py`, `tools/anonimizar_excel.py`).
5. Sin credenciales, cookies ni tokens en código, registros o fixtures.
6. Los textos de observaciones se copian literalmente de `src/nurus/personal/textos_base.json`. No se redactan.
7. Reglas y umbrales: los vigentes. Cambiar una regla es decisión del usuario.
8. No marcar nada como «aceptado»: solo el usuario.

## 2. Arquitectura

```
rust/
  Cargo.toml              workspace
  EJECUCION.md            este archivo
  datos/                  textos.json, umbrales.json (copiados del Python)
  oraculo/                scripts Python que generan casos esperados con el motor Python
  casos/                  casos JSON generados (ficticios) que las pruebas de Rust comparan
  crates/
    flow-dominio          tipos (Celda, Registro, Etapa, Tribunal, Tramite…), fechas y texto en español
    flow-motor            reglas → observación, eventos, marcas, incidencias, acciones. Sin E/S ni reloj
    flow-tabular          lectura de Excel RUS (.xls BIFF/HTML/XML 2003, .xlsx), cabeceras y mapeo de columnas
    flow-productos        Excel de observaciones y nóminas, Word de proyectos, cuerpo de correos
    flow-outlook          borradores por COM (solo Windows); en otros sistemas, simulación para pruebas
    flow-trabajo          tabla analizada + observación final editable; guardar/cargar y retención
    flow-captura          puente local, validación, lotes, checkpoints, PDF y reanudación
    flow-anonimo          anonimizador (fase posterior)
    flow-meta4            Meta 4 (fase posterior)
    flow                  ejecutable: subcomandos y ventana (egui)
  extension/              extensión Chrome MV3 de Flow (solo consultas)
```

Decisiones técnicas tomadas (cambiar solo con motivo escrito aquí):

- **Interfaz: egui/eframe.** Rust puro, un `.exe`, compila en Linux para probar. Motivo: velocidad de
  implementación y cero dependencias de sistema.
- **Motor por traducción fiel de la lógica, con tipos.** El orden de evaluación de `reglas_*.py` se conserva porque
  el texto final depende de él. Lo «rediseñado» es la entrada tipada (`Celda`, ausente ≠ ilegible), sin estado
  global: el contexto es un struct que se pasa.
- **Oráculo.** `oraculo/generar_casos.py` arma registros ficticios al azar (semilla fija), ejecuta el motor Python y
  guarda entrada y salida esperada en `casos/*.json`. `cargo test -p flow-motor` exige igualdad exacta. Las
  diferencias aceptadas se anotan en la sección 5.
- **Fechas en texto:** se aceptan `aaaa-mm-dd`, `aaaa-mm-dd hh:mm:ss`, `dd/mm/aaaa`, `dd-mm-aaaa` y serial de Excel.
  El Python además acepta formatos libres vía pandas; en Rust eso es «ilegible» e incidencia. Diferencia deliberada.

## 3. Estado

Marcar `[x]` al terminar. Un paso está terminado cuando su verificación pasa.

### Fase 1 — Base
- [x] 1.1 Workspace, `flow-dominio` (Celda, fechas, texto), datos copiados.
- [x] 1.2 CI `.github/workflows/rust.yml`: test Linux + compilación Windows que publica el `.exe` como artefacto.

### Fase 2 — Motor
- [x] 2.1 `flow-motor`: textos, composición, comunes, Espera, Cumplimiento, Informes, Historia, acciones.
- [x] 2.2 Oráculo: `oraculo/generar_casos.py` y casos en `casos/`.
- [x] 2.3 Prueba diferencial en verde (`cargo test -p flow-motor`).

### Fase 3 — Lectura
- [x] 3.1 `flow-tabular`: detección por contenido, BIFF/OOXML (calamine), HTML y XML 2003 (propio).
- [x] 3.2 Fila de cabecera, mapeo de columnas (`src/nurus/rus/columns.py`), hoja 2 de cruce, pre-pase
      (duplicidad, acumulados).
- [x] 3.3 `flow observar ARCHIVO --etapa E --corte F` imprime JSON; comparado con Python sobre fixtures ficticios.

### Fase 4 — Productos
- [x] 4.1 Excel de salida con observaciones (libro nuevo `.xlsx`, columnas originales + OBSERVACIÓN + avisos).
- [x] 4.2 Correos: destinatarios por programa (contactos locales), asunto, cuerpo, tabla; CC fijo.
- [x] 4.3 `flow-outlook`: `guardar_borrador` por COM; prueba `sin_envio`.
- [x] 4.4 Word: proyectos PC_IE, PC_INFO, NOMENCL desde plantillas `.docx`.
- [x] 4.5 `flow-almacen`: guardar/cargar trabajo, retención 60 días / 10 sesiones.

### Fase 5 — Interfaz
- [x] 5.1 Ventana: Trabajo (abrir Excel, tabla, editar observación), Correos, Resoluciones, Resultados.
- [x] 5.2 Prueba de humo con `xvfb-run` y captura.

### Fase 5b — Paquete del Descargador (agregada)
- [x] 5b.1 `flow-trabajo::paquete`: importa el ZIP `CSMP_CAPTURE` (huellas verificadas), historia por causa, bitácora
      por ingreso y próximo informe del calendario. Oráculo `oraculo/generar_paquete.py` contra `import_capture`.
- [x] 5b.2 Avisos de bitácora CT-05, CT-07 (con texto `COMUN.REITERA_OBSERVACION`) y CT-11
      (`src/nurus/personal/bitacora_avisos.py`; necesita la cronología de `capture/temporal.py` y una razón de
      similitud como `difflib.SequenceMatcher`).
- [x] 5b.3 Avisos N-03/N-04 (`contexto_excel.marcar_paquete`), OB-01..05 (`ordenes_busqueda.py`), cotejo y
      proyecciones del calendario por ingreso (`calendario_ingreso.py`), registros EGRESADOS (hoy se omiten).

### Fase 6 — Anonimizador
- [x] 6.1 `flow-anonimo` + `flow anonimizar`, modos y verificación «falla cerrado» del Anonimizador Python.
  - [x] 6.1a Núcleo local: texto, JSON/JSONL anidado, CSV/TSV y Excel BIFF/OOXML/XML 2003/HTML con salida XLSX;
        seudónimos, fechas, clasificación de columnas y revisión antes de publicar sin sobrescribir.
  - [x] 6.1b.1 HTML independiente, ICS y DOCX; dimensiones/celdas declaradas de XLSX antes de calamine y tamaño
        de identidades antes de construir sus índices. Pruebas de documentos y entradas adversas.
  - [x] 6.1b.2 ZIP genéricos y CSMP_CAPTURE, carpetas y sesión común entre archivos; rehacer manifiestos y
        huellas, relaciones y metadatos; exclusión/rechazo e informe. Validar las referencias entre todas las
        tablas: `parent_event_id` debe usar el mismo seudónimo que `event_id`, además de las identidades remotas
        presentes en `filters_json`, JSON normalizado y consolidado. Nunca copiar miembros sin tratarlos.
  - [x] 6.1c Subcomando, ventana con trabajo en hilo, avance/cancelación e instrucciones de revisión manual.
        Los formatos aún no portados deben seguir rechazándose; no copiar miembros sin tratarlos.

### Fase 7 — Captura SITFA

Se porta primero el alcance de **SITFA Lite** (descargar los XLS); bitácoras e historia quedan para 7.4. Mientras,
el Descargador Python sigue sirviendo y su ZIP se importa con 5b.1.

Cómo funciona hoy (leído en `descargador_lite/`):

1. El programa abre un servidor HTTP en `127.0.0.1:<puerto libre>` y muestra el código `<puerto>-<32 hex>`.
2. El usuario pulsa el icono de la extensión en la pestaña SITFA; se abre `conexion.html`, pega el código.
3. La extensión hace `POST /connect` y luego un ciclo `GET /next` (espera larga de 4 s; responde `{"idle":true}` o
   una tarea `{id, command, payload}`) y `POST /complete` con `{id, ok, result | error, motivo?}`.
   Cabeceras obligatorias: `X-Sitfa-Code` (los 32 hex, comparación en tiempo constante) y `X-Sitfa-Extension`
   (id de la extensión, `[a-p]{32}`); `Origin` `chrome-extension://<id>` si viene. El primer origen queda fijado.
   CORS: `Access-Control-Allow-Origin` solo a ese origen, `Allow-Private-Network: true`, `Cache-Control: no-store`.
   Límite de cuerpo 112 MiB. Sin registro de peticiones. Código y tareas solo en RAM.
4. Comandos permitidos (lista cerrada): `capabilities`, `catalog`, `lock`, `unlock`, `prepare`, `search`,
   `download`, `evidence_open`, `evidence_capture`, `evidence_close`.
   - `capabilities` → `{tipo, version, protocolos, escritura_rus:false}`; el programa exige versión y protocolos
     iguales y **rechaza si `escritura_rus` no es `false`**.
   - `catalog {screen?}` → tribunales, modalidades, informes, medidas, pestañas, estados, meses, años, selección.
   - `lock` / `unlock`: cubre la página y restaura el formulario.
   - `prepare {selection, dates, keep_filters}` → `{pairs}` (el formulario tal como lo enviaría SITFA).
   - `search {pairs, timeout}` → `{status, type, body(base64 del HTML)}`.
   - `download {url, timeout}` → igual, con el XLS. Solo `https://familia.pjud.cl/sitfa/reportes/<nombre>.xls`.
5. El programa valida cada respuesta antes de guardar (`descargador_lite/app/motor.py`): no es página de login;
   un solo formulario `InformesPpalForm` con el destino esperado; mismo tribunal, modalidad y pestaña; sin campos
   `csrf|token|nonce`; paginación `1 ≤ actual ≤ total ≤ 500`; la URL de exportación cumple el patrón; y los
   registros (RIT + nombre) del XLS coinciden con los de las páginas HTML. Consulta vacía → PDF de evidencia.
6. Lote (`lotes.py`): por cada selección (tribunal × pestaña × modalidad): `prepare` → `search` página 1 →
   resto de páginas → `download` → verificación → guardar con nombre seguro, `resumen.json` y `verificacion.json`.
   Pausa entre consultas, cancelación, y nunca sobrescribe.

Pasos:

- [x] 7.1 `flow-captura::puente`: servidor HTTP con el protocolo del punto 3 y `llamar(comando, payload, plazo)`.
      Pruebas con un cliente HTTP en el mismo test: código malo → 403; origen distinto → 403; tarea → resultado;
      plazo vencido → `TASK_EXPIRED`. Fuente: `descargador_lite/app/puente.py`.
- [x] 7.2 `flow-captura::sitfa`: validación de respuestas y paginación (puntos 5). Fuente: `motor.py`,
      `perfiles.py`, `filtros_respuesta.py`. Probar con HTML del SITFA ficticio
      (`descargador_lite/tests/sitfa_ficticio.py` lo genera; muestras en `tests/datos/sitfa_ficticio.json`).
      Incluye cotejo XLS/HTML con multiplicidad, rechazo de páginas/filas repetidas y verificación del mes del
      calendario. Conectada al lote y a la ventana en 7.3.
- [x] 7.3 Lote, extensión y ventana: copiar `descargador_lite/extension/` a `rust/extension/` cambiando nombre y
      textos (y `tipo`/`version` de `capabilities`, que el programa verifica); pestaña «Captura» con código de
      conexión, opciones y avance; lo descargado pasa directo a Trabajo. Probar de punta a punta con Playwright +
      Chromium (están en este contenedor) contra el SITFA ficticio.
- [x] 7.4 Bitácoras, historia de la causa y calendario (`descargador/lectura_bitacoras.py`,
      `lectura_historia.py`, `extension/pagina.js` del Descargador integral, `src/nurus/bitacora_html.py`,
      `historia_html.py`, `calendario_html.py`). Ritmo y límite de 600 lecturas por lote (decisión m).
  - [x] 7.4a Lectores locales de las tres ventanas, identidad de bitácora/calendario y ventana de 1 a 4 meses;
        oráculo de ventanas ficticias contra Python y pruebas negativas.
  - [x] 7.4b Extracción y cotejo de los enlaces del listado actual, adaptación de los comandos de lectura
        `diary_open`, `history_open`, `calendar_open` y negociación de sus protocolos; sin persistir valores cifrados.
  - [x] 7.4c Integración con lotes, checkpoints, reutilización de lecturas del día, tope de 600, controles de período
        y paso de los contextos verificados a Trabajo; pruebas de extremo a extremo de las lecturas.

Prohibido en toda la fase: leer cookies o contraseñas, enviar formularios que no sean las consultas listadas,
guardar el código de conexión, y cualquier escritura en RUS.

### Fase 8 — Meta 4 y cierre
- [x] 8.1 `flow-meta4`: cálculo, cinco productos, consola y pestaña (sobre lotes de Flow).
- [x] 8.2 Manual (`LEEME.md`) y guía de pruebas (`GUIA_PRUEBAS_WINDOWS.md`, 34 pruebas). Sin instalador: un
      `flow.exe` y la carpeta `extension`.
- [x] 8.3 Meta 4: regeneración y plantilla propia (`meta4_bitacoras.py::regenerar`,
      `generate_meta4.py::load_template`); leer lotes del Descargador Python solo si el usuario lo pide.
  - [x] 8.3a Regenerar los cinco productos desde `Registros.xlsx` revisado y el reporte original;
        recalcular alertas, conservar bitácoras, no sobrescribir, comando y pestaña.
  - [x] 8.3b Aplicar estilos de plantillas XLSX compatibles (colores, bordes, fuentes, números,
        anchos, alturas y tema) a las cuatro hojas sin copiar contenido activo ni macros;
        usarla en consola y ventana y comprobar que ningún valor cambia.
- [ ] 8.4 Prueba del usuario en Windows real y su resultado. Nada está aceptado hasta entonces.
- [x] 8.5 Revisión funcional del 13-nov: diez hallazgos corregidos, regresiones de datos locales,
      alcance de META4, estados de Outlook, reintentos y capturas; evidencia en `REVISION_20261113.md`.

## 4. Guía por paso (fuentes en el Python)

| Paso | Leer | Notas |
| --- | --- | --- |
| 2.1 | `src/nurus/personal/motor/*.py`, `personal/work.py` (`analyze`, `_prepass`, `actions_for`), `personal/contexto_excel.py` | El orden de los fragmentos importa |
| 3.1 | `descargador/motor.py` (`read_excel`), `src/nurus/rus/reader.py` | SITFA guarda HTML y XML con extensión `.xls` |
| 3.2 | `src/nurus/rus/columns.py`, `rus/util.py` | Columna ambigua = error, no adivinar |
| 4.1 | `src/nurus/services/exports.py`, `personal/excel_presentation.py` | Textos que empiezan con `=` se escriben como texto |
| 4.2 | `src/nurus/personal/outputs.py` (`prepare_drafts`), `personal/correos_base.json`, `personal/config.py` | |
| 4.3 | `src/nurus/adapters/outlook.py` | Solo `Save()` |
| 4.4 | `src/nurus/personal/resolutions.py`, `outputs.py` (`fill_docx`, `word_values`), `plantillas_word/` | |
| 4.5 | `src/nurus/personal/session.py`, `work.py` (`save`, `load`) | |
| 6.1 | `anonimizador/anonimizador_csmp/` | |
| 7.x | `descargador/puente.py`, `motor.py`, `lotes.py`, `perfiles.py`, `lectura_bitacoras.py`, `extension/` | |
| 8.1 | `META4_Bitacoras/scripts/` y `LEEME.md` | |

## 5. Diferencias aceptadas con el Python

- **Fechas en texto libre.** Python acepta cualquier formato que entienda pandas; Rust solo los cuatro listados en
  la sección 2. Lo demás es «ilegible» y genera incidencia.
- **Filas de totales.** Python toma como registro cualquier fila con un dato en una columna reconocida; Rust exige
  dos. Evita que «Total: 2» bajo RIT se analice como causa.
- **Etapa deducida.** Rust deduce la etapa por el nombre de la hoja, por ser la única compatible o por el nombre
  del archivo; Python la pide siempre.
- **Hoja de cruce.** Rust la detecta sola si hay exactamente una hoja con las seis columnas; no hay selector.
- **Época 1904 de Excel:** no soportada (RUS no la usa).

## 6. Bitácora de avance

- 2026-11-12: creado el plan. Motor Python leído completo.
- 2026-11-12: `flow-dominio` y `flow-motor` completos. Oráculo con 2.713 casos ficticios (900 al azar + dirigidos por
  etapa): Rust responde idéntico a Python en observación, reglas, acciones, avisos y marcas. Cubre 58 de 61 textos;
  los otros 3 no los usa el motor (`COMUN.REITERA_OBSERVACION` es CT-07 y se aplica fuera del motor: revisar
  `src/nurus/personal/bitacora_avisos.py` al hacer el paso 3.3; `C09_BASE_BREVE` y `HISTORIA.VARIOS` no se alcanzan).
  Se comprobó que la prueba detecta una mutación de texto (13 casos fallan al cambiar «Asimismo»).
- 2026-11-12: `flow-tabular` (BIFF, OOXML, XML 2003, HTML; encabezado desplazado; cruce), `flow-trabajo`
  (pre-pase + análisis de la tabla) y ejecutable `flow observar`. Prueba de punta a punta con los libros ficticios de
  `docs/evidencia_p0/golden`: mismas observaciones, reglas, acciones y avisos que `semantic.json`. CI en
  `.github/workflows/rust.yml` (no se ha visto correr todavía: revisar el primer resultado en GitHub Actions).
  Pendiente de 3.3: CT-07 (`COMUN.REITERA_OBSERVACION`), que necesita bitácora y se hace con la captura (fase 7).
- 2026-11-12: `flow-productos` (Excel de observaciones, nóminas, borradores con CC fijo y salida `.eml` con
  `X-Unsent: 1`, Word con un proyecto por página) y `flow-outlook` (COM por IDispatch: crear, llenar, adjuntar y
  guardar; verificado solo con `cargo check --target x86_64-pc-windows-gnu`, **nunca ejecutado contra Outlook real**:
  es lo primero que debe probar el usuario en Windows). Comando `flow producir`. Word validado con python-docx y el
  `.eml` con el módulo `email` de Python.
  Decisiones: NOMENCLATURA se deduce de la regla (C10_ESCRITO o P_FINALIZADA); Tomé no trae plantillas Word (el
  usuario las deja en su carpeta de datos como `TOME_PC_IE.docx`); un documento Word por tribunal y tipo.
  No portado del Python (decidir con el usuario si hace falta): firma de Outlook preservada, elección de cuenta,
  cuerpo HTML, edición libre del texto del proyecto, parches de matriz, diario de recibos.
- 2026-11-12: almacén local (`flow-trabajo::almacen`, retención 60 días / 10 sesiones) y ventana egui
  (`crates/flow/src/ui.rs`): Trabajo (tabla, filtros, edición, revisada), Correos (modalidades, borradores editables,
  guardar en Outlook o `.eml`, aprende contactos), Resoluciones (completar faltantes, generar Word), Resultados y
  Contactos. Sin argumentos abre la ventana; con comando, consola. Probada en Linux con `xvfb-run` y clics de
  `xdotool` (capturas con datos ficticios en `rust/docs/capturas/`). `cargo check --target x86_64-pc-windows-gnu`
  pasa para todo el workspace. **No probado en Windows real.**
  Para probar la ventana en Linux hacen falta `libxkbcommon-x11-0`, `libegl1` y `libgl1-mesa-dri`.
- 2026-11-12: CI corregida (el `.gitignore` raíz excluía `.docx`/`.xls`/`.zip`; `rust/.gitignore` los readmite solo
  en carpetas de plantillas y datos de prueba). `flow.exe` compilado en Linux con mingw (10,9 MB, solo DLL del
  sistema) y ejecutado bajo Wine: consola y ventana funcionan con datos ficticios. Entregado al usuario.
- 2026-11-12: importación del paquete ZIP del Descargador, con varias etapas por archivo (botones «Ver ETAPA»).
  Mismas observaciones, reglas, acciones y marcas que el Asistente en el paquete ficticio con historia.
- 2026-11-12: retomada la captura desde `aa455a2`. Paso 7.2: perfiles de las cuatro pantallas y cuatro pestañas,
  parámetros de consulta en lista cerrada, formulario/destino/filtros, selector dinámico auditado (sin ejecutar
  JavaScript), paginación de hasta 500 páginas, exportación limitada al sitio y cotejo de registros del XLS.
  El calendario exige fechas del mes/año consultados; las descargas repetidas se detectan por huella y por filas
  completas, conservando las distintas medidas de una misma persona.
  Oráculo reproducible: `python3 rust/oraculo/generar_sitfa.py` (14 respuestas ficticias, cotejadas con Python,
  RIT del año reservado 2099). Regresiones en `crates/flow-captura/tests/sitfa.rs` (17 pruebas nuevas).
  Verificación: suite anterior de `aa455a2` reproducida desde un archivo temporal del commit: 36 pruebas;
  suite completa actual: 53 pruebas, sin fallos. Clippy de `flow-captura` y comprobación del workspace para
  `x86_64-pc-windows-gnu`; controles de identidades y contactos sobre los cambios. No se ha probado contra SITFA
  ni en Windows real; la prueba nativa Windows corresponde a la CI y el uso real sigue pendiente del usuario.
  Siguiente: 7.3; usar `Perfil::desde_catalogo`, `validar_respuesta`, `siguiente_consulta` y
  `VerificadorDescargas` antes de guardar o importar cada descarga. La negociación de capacidades
  (`escritura_rus:false` y versiones/protocolos exactos), el lote, los checkpoints, la extensión y la interfaz
  aún corresponden a 7.3. El estado de `VerificadorDescargas` debe durar toda una consulta y reiniciarse al cambiarla.
- 2026-11-12: 7.3 completo: pestaña Captura con conexión, carga de opciones por pantalla, selección múltiple,
  fechas, filtros, descarga, cancelación y Retomar. Las llamadas a Chrome corren en un hilo; la interfaz sigue
  respondiendo. Negociación de versión/protocolos y `escritura_rus:false` obligatoria antes de consultar.
  Cada página se coteja antes de guardarse sin sobrescribir; `resumen.json` conserva el avance. Al reanudar se
  verifican las huellas, se cotejan las páginas parciales con la respuesta actual y se reutilizan las válidas.
  PDF de consulta vacía desde PNG, sin imágenes intermedias; se acredita la selección visible y su huella.
  Los Excel de intervención pasan a Trabajo con la etapa de la consulta, agrupando páginas; se comprueba de
  nuevo la huella antes de analizar los mismos bytes. Litigantes y calendarios quedan como archivos de consulta.
  Pruebas nuevas: 6 del lote y 2 del pase a Trabajo; más dos recorridos con el puente Rust y la extensión MV3
  real en Chromium contra páginas ficticias (dos páginas XLS y consulta vacía con PDF). La prueba pulsa la acción
  de la extensión mediante CDP `Extensions.triggerAction` sobre el target de tipo `tab`, sin ampliar permisos:
  así Chrome concede `activeTab` igual que al pulsar el icono. No se contacta con SITFA real.
  Reproducir: `cd rust/pruebas && npm ci && npx playwright install chromium`, luego desde `rust/`:
  `cargo run --locked -p flow-captura --example probar_captura` y el mismo comando con `-- --vacia`.
  CI Linux ejecuta ambos; el artefacto Windows incluye la extensión. El commit anterior, `f8f78bf`, pasó pruebas
  y compilación Windows nativas en [run 43252413001](https://github.com/MatiGaete2023/flow/actions/runs/43252413001).
  El uso real en SITFA y Outlook sigue sin ejecutarse. Próximo paso de desarrollo: 7.4.
- 2026-11-12: 7.4a: `flow-captura::lecturas` porta los lectores de `bitacora_html.py`, `historia_html.py` y
  `calendario_html.py`. La bitácora vincula los textos completos con el ID de observación, coteja la identidad
  remota y conserva respuesta, fecha, estado y metadatos de envío. Mantiene cobertura PARCIAL: una ventana no
  acredita por sí sola todo el historial remoto. Historia lee solo la tabla visible, conserva fechas ilegibles
  con advertencia y detecta posible paginación; nunca sigue enlaces de documentos. El calendario coteja tribunal,
  causa e ingreso y exige coherencia entre ENVIADO/PENDIENTE y fecha del informe. Límite local de 8 MiB por ventana;
  UTF-8/Windows-1252 y alias auditados, con error ante bytes inválidos. Una respuesta cortada o de acceso no se
  convierte en una lista vacía. Ventana de meses naturales (1–4) con fechas futuras y sin fecha separadas.
  Oráculo reproducible: `python3 rust/oraculo/generar_lecturas.py` (8 ventanas ficticias; mismas salidas que Python).
  Siete pruebas nuevas, suite completa 68 PASA, Clippy y comprobación cruzada Windows PASA. El paso 7.4 sigue
  abierto hasta integrar protocolo/lote/UI: continuar en 7.4b desde `descargador/vinculos.py` y los tres comandos
  de `descargador/extension/pagina.js`. CI nativa y Chromium del avance 7.3: run 43259160734 PASA.
- 2026-11-12: 7.4b: `flow-captura::vinculos` conserva todas las filas del listado, extrae solo argumentos
  literales de acciones directas y coteja causa, ingreso, tribunal, RIT y calendario. Nunca obtiene identidad de
  comentarios, cadenas, plantillas, regex ni expresiones ejecutables. Las ambigüedades se marcan; no se deducen IDs.
  `abrir_bitacora`, `abrir_historia` y `abrir_calendario` exigen capacidades de solo lectura, parámetros idénticos,
  huella HTML y fecha de captura. Historia coteja además el RIT y tribunal visibles. Extensión 0.2.0 con protocolos
  de lectura explícitos; los valores cifrados de la apertura de Historia quedan en Chrome y una reflexión de esos
  valores en el HTML se rechaza antes de devolverlo. Se conservan cuatro pantallas de consulta (sin agregar Carga).
  Oráculo: `python3 rust/oraculo/generar_vinculos.py` (9 listados ficticios); 6 pruebas Rust nuevas. Suite completa:
  74 PASA. Pruebas JS de bitácora, historia y calendario, Clippy, compilación cruzada Windows y dos recorridos MV3
  (descarga y PDF vacío) PASA. Los comandos quedan disponibles, pero la fase sigue abierta hasta 7.4c: invocarlos
  dentro de cada página vigente, con ritmo y checkpoints, y pasar solamente contextos verificados al análisis.

- 2026-11-12: 7.4c: lecturas durante cada página vigente del lote; selección independiente en Captura y período
  de 1–4 meses naturales. Pausa cancelable antes de cada lectura; límite compartido de 600 bitácoras/calendarios
  y otro de 600 historias por corrida, como en Python. Guarda JSON estructurado con SHA-256 y vínculo, sin HTML
  ni valores cifrados. Reutiliza lecturas verificadas del mismo día entre los diez lotes hermanos más recientes;
  bitácora/historia requieren el mismo período. Los fallos parciales conservan Excel y lecturas y dejan la consulta
  pendiente; Retomar coteja páginas y reintenta lo que falta. Trabajo verifica huellas, vincula por los cuatro
  campos completos dentro de su consulta y reúne páginas antes del pre-pase; historia, bitácora y próximo informe
  llegan al motor vigente. No atribuye contextos de otra persona por compartir RIT o RUT.
  Pruebas nuevas: límite de lecturas, cuatro de persistencia/reutilización/reanudación y dos de importación,
  identidad y archivos alterados. Suite completa: 81 PASA. Recorrido MV3 real con SITFA ficticio: dos Excel y
  18 lecturas verificadas (seis de cada tipo), filtros restaurados; nuevo escenario `probar_captura -- --lecturas`
  incluido en CI. Clippy sin advertencias y comprobación cruzada Windows PASA; CI nativa del paso anterior
  `1b7950b` PASA (run 43263570103). Continúa en 5b.2; este paso no implementa todavía los avisos CT/N/OB ni Meta 4/anonimizador.

- 2026-11-12: CI de `66c0cf2`: Linux y los tres recorridos MV3 PASA (run 43268712430). Windows detectó una
  colisión de carpetas temporales entre pruebas paralelas: `SystemTime` tiene menor precisión allí. Las tres
  fábricas nuevas de carpetas de prueba incorporan un contador atómico, además de proceso y reloj. No se altera
  el flujo del producto ni se evita la ejecución paralela de pruebas.

- 2026-11-12: 5b.2: `flow-trabajo::cronologia` porta la vista CT-01/02 de cuatro meses naturales y los avisos
  CT-05, CT-07 y CT-11. Respeta origen acreditado, cobertura, corte y empates con hora/zona inciertas; distingue
  no solicitada, no leída, origen desconocido y sin entradas capturadas. La similitud reproduce
  `difflib.SequenceMatcher(autojunk=False)`, sin ignorar caracteres repetidos. CT-07 aplica literalmente
  `COMUN.REITERA_OBSERVACION`, conserva el prefijo y las acciones y guarda el texto previo en el aviso; se puede
  desactivar con la misma regla. Integrado tanto en ZIP CSMP_CAPTURE como en capturas nativas, con identidad
  verificada. La cronología persiste en las sesiones; el detalle muestra observaciones, respuestas, posteriores,
  empates y avisos. Los avisos CT no generan acciones nuevas.
  Oráculo reproducible: `python3 rust/oraculo/generar_cronologia.py`: 164 cronologías (incluidos los límites
  29/30 días y similitud 0,91/0,92), 256 comparaciones y un ZIP ficticio cotejado con Python. Cuatro pruebas nuevas
  entre diferencial e integración; suite completa 85 PASA, Clippy y comprobación cruzada Windows PASA. CI del
  arreglo `0d2fdff`: Linux/MV3 y pruebas Windows PASA; compilación release aún en curso al escribir esta nota.
  Siguiente: 5b.3, sin considerar terminados anonimización, Meta 4 ni entrega.

- 2026-11-12: 5b.3: controles por identidad remota verificada N-03/N-04 y Q-03; órdenes de búsqueda activas
  OB-01..05 conservando columnas ausentes frente a vacías; calendario proyectado por ingreso y cotejo CAL-03.
  Hoja2 conserva la prioridad; el calendario del ingreso aporta la próxima PENDIENTE solo si Hoja2 no aporta
  fecha (sin aplicar a esa proyección el límite de 60 días del listado calendario 91), igual que Python.
  Las proyecciones se conservan y muestran en el detalle; no alteran la fecha original de Informes ni duplican
  observaciones. En lotes nativos el calendario 91 se cruza por selección de tribunal e identidad completa y
  avisa si no trae las columnas necesarias. Solo una fecha inequívoca aporta contexto.
  EGRESADOS y Búsqueda Lit se conservan como trabajos auxiliares con fuente explícita, columnas originales y
  avisos. No ejecutan el motor tradicional ni generan acciones. Internamente mantienen la etapa de lectura
  ESPERA, como el importador Python, y `fuente`/`nombre()` identifican su tipo real en la ventana, Excel y sesión;
  no se modificó el enum ni las reglas del motor. Las sesiones de auxiliares ya no pueden sobrescribir las de
  Espera del mismo ZIP. La apertura local detecta Búsqueda Lit por su columna de estado y Egresados por nombre.
  Oráculo: `python3 rust/oraculo/generar_controles.py`: 94 órdenes, 100 calendarios y un ZIP ficticio con cinco
  registros y cuatro tipos de fuente, cotejados con Python. Cinco pruebas nuevas entre diferencial, importación
  nativa y consulta local; suite completa 90 PASA. Clippy y comprobación cruzada Windows PASA. La CI completa del
  avance anterior `c2dc05b`, incluidas las pruebas y el ejecutable nativo Windows, PASA (run 43270528975).
  Siguiente: 6.1; no considerar terminados Anonimizador, Meta 4 ni la entrega del producto.

- 2026-11-12: 6.1a: nuevo `flow-anonimo`, aún sin integrar al ejecutable. Dos pasadas, modo Estricto (omite texto
  libre) y Conservador (reemplaza patrones/nombres y advierte revisión), seudónimos de sesión y semilla HMAC en RAM.
  JSON anidado y JSONL, CSV/TSV con delimitador y neutralización de fórmulas, TXT/MD/LOG, XLS BIFF/OOXML/XML 2003/HTML
  reconstruidos como XLSX solo con valores. Preserva fechas y horas, desplazamiento y generalización de nacimiento.
  RUT ficticios con DV inválido; RIT del año reservado 2099, conservando su letra porque el motor distingue causas
  P. Evita RIT ya presentes. Revisión final de nombres e identificadores antes de devolver una salida publicable;
  nombres y rutas de archivos nuevos independientes del original, publicación exclusiva con temporal/enlace físico.
  Código/señales de credenciales etiquetadas se omiten también en Conservador. Ninguna red ni modificación de
  originales. Archivos/entradas ZIP con rutas inseguras, cifrado, enlaces, expansión excesiva o DTD/ENTITY se rechazan.
  Límites actuales: 80 MiB por archivo, dos millones de celdas/nodos; identidades no latinas o demasiado cortas
  fallan cerrado y deben mantenerse así hasta implementar y probar su tratamiento. El Conservador no acredita
  anonimización absoluta: falta su presentación al usuario y la revisión manual documentada.
  `python3 rust/oraculo/generar_anonimo.py` reproduce vocabulario y 187 clasificaciones iguales a Python.
  Doce pruebas nuevas cubren relaciones, nombres entre archivos, RUT/DV, RIT/telefonía, JSON anidado, fechas/horas,
  las tres variantes XLS, conservación de columnas útiles, publicación sin sobrescritura y entradas rechazadas.
  Suite completa: 102 PASA; Clippy del crate y comprobación cruzada Windows PASA. CI del avance 5b.3 `8abdaf0`
  completa en Linux/MV3/Windows: run 43273832868 PASA. La fase 6.1 sigue abierta: completar 6.1b y 6.1c.

- 2026-11-12: 6.1b.1: HTML independiente reconstruido solo como párrafos/tablas, sin atributos, scripts, imágenes
  ni vínculos. ICS conserva fechas, horas, zonas IANA y recurrencia con gramática cerrada; cambia UID, trata los
  textos y excluye alarmas, asistentes, organizadores y propiedades no admitidas. No conserva parámetros libres.
  Word reúne párrafos entre runs y lee también encabezados, pies, notas y comentarios; reconstruye un DOCX mínimo
  de texto, sin formato, relaciones ni metadatos del original. Rechaza imágenes, objetos y macros incrustados.
  Antes de abrir XLSX, revisa dimensiones, coordenadas y conteos XML para evitar reservas desmesuradas. Identidades
  de más de 512 bytes o 64 palabras fallan cerrado; HTML con profundidad >128 o más de 200.000 elementos se rechaza.
  Cinco pruebas nuevas: HTML sin contenido activo, ICS con zona/hora/pliegues, Word con metadatos y texto partido,
  coordenadas/conteos Excel adversos y estructuras/identidades excesivas. Suite completa 107 PASA; Clippy y
  comprobación cruzada Windows PASA. CI anterior `c937fbd`: Linux/MV3 y Windows PASA (run 43283361127).
  Continúa en 6.1b.2; no están portados todavía ZIP genérico, CSMP_CAPTURE, carpetas, consola ni ventana.

- 2026-11-12: 6.1b.2/6.1c: ZIP genéricos y CSMP_CAPTURE reconstruidos sin copiar archivos sin tratar,
  huellas nuevas y claves foráneas coherentes (incluido evento padre). Tres paquetes sintéticos pasan el
  contrato estricto Python; prueba adicional de documento/evento. Carpetas en dos pasadas con sesión común,
  nombres neutros, límites, exclusión/rechazo, informe sin identidades ni semilla, cancelación y limpieza de
  salidas propias. Consola `anonimizar` y pestaña con hilo de trabajo; semilla solo en RAM. Preserva coordenadas
  de celdas Excel. Suite completa: 114 pruebas, más una prueba focal de coordenadas Excel (115 en total); comprobación Windows cruzada y clippy focal del anonimizador.
  CI del avance anterior `d9faef6`: Linux y Windows aprobados (43287539795). META4 y cierre siguen pendientes.

- 2026-11-12: 8.1 Meta 4. Crate `flow-meta4` sobre los lotes de captura de Flow (`resumen.json`, XLS verificados,
  vínculos y lecturas de bitácora): período de mes calendario móvil, última observación del centro de etapa
  Espera/Cumplimiento (Informes no participa), empate → revisar, alerta roja, controles (verificada, sin observación,
  lectura no completada, no verificable, leída antes del corte, identidad/nombre visible, ambigua, sin bitácora),
  filtro de tribunales con `- parcial`, consulta repetida entre lotes rechazada, publicación atómica en carpeta
  nueva. Salidas: planilla de cuatro hojas con bloques por tribunal y hoja de control, Registros, consolidado con
  resumen por tribunal/duplicados/alertas, bitácoras del mes y reporte JSON sin datos de personas.
  Diferencias deliberadas con el Python: no acepta el alias «LA» en una celda; no lee lotes del Descargador Python,
  PDF de consulta vacía ni carpetas de reportes sueltos; sin regenerar ni plantilla (8.3). Paridad **por reglas**
  (mismos ejemplos del LEEME de Meta 4), no por comparación de archivos. Suite completa: 39 conjuntos PASA.
- 2026-11-12: prueba del usuario en el Descargador Python: «Calendario de informes no leído: fecha ilegible en
  Fecha Informe (forma - - -)». Causa: SITFA escribe la fecha vacía con guiones separados y el lector solo aceptaba
  `-`, `--` y `---`. Corregido en `src/nurus/calendario_html.py` (rama `Rediseno`, commit 38fa03d) y en
  `flow-captura::lecturas::fecha_calendario`, con prueba en ambos.
  El usuario también informa que los paquetes grandes no leen todas las bitácoras. Causa: tope de 600 lecturas por
  corrida, en el que cada calendario cuenta igual que una bitácora (decisión del 19-oct, con prueba propia
  `test_calendario_cuenta_en_el_maximo_de_lecturas`); con calendario activo alcanza para 300 ingresos y hay que
  «Retomar». **No se cambió**: es decisión del usuario (subir el tope, contar el calendario aparte o seguir retomando).

- 2026-11-12: 8.3a: importación estricta de Registros.xlsx revisado y su reporte (período, filtros, tribunal),
  cálculo de alertas desde la etapa revisada, publicación atómica en nueva carpeta y conservación literal del
  libro Bitacoras_del_mes.xlsx. Consola `flow meta4-regenerar` y botón en pestaña Meta 4; pruebas ficticias con
  corrección de fecha, alerta manipulada, fuente ausente, fecha ilegible y no sobrescritura. Los reportes nuevos
  conservan también la atribución de consultas sin bitácora por tribunal; en reportes antiguos sin ese dato no
  se inventa la asociación. El soporte de plantillas y la aceptación en Windows real siguen pendientes.

- 2026-11-12: 8.3b implementada. Plantilla XLSX opcional con cuatro hojas y filas modelo.
  Se copian únicamente estilos por rol de fila, anchos, alturas y tema a la planilla
  reconstruida; el formato de fechas es dd-mm-yyyy. El XLSX modelo no se modifica:
  se rechazan formatos incompatibles, macros, vínculos externos, dibujos/celdas combinadas
  en hojas modelo. Se verifica igualdad de todos los valores y hojas antes/después de
  aplicar estilos y se rechaza una salida parcial. Consola y pestaña actualizadas.
  Pruebas ficticias en Linux PASA; solo 8.4 depende del uso real y decisión del usuario.

- 2026-11-13: incorporada la revisión funcional de diez hallazgos sobre `0e56732`: límites de ventana y alcance
  parcial en META4; consultas auxiliares sin productos de gestión; Outlook con recibos previos/posteriores,
  exclusión de guardados e inciertos en reintentos, bloqueo entre procesos y respaldo .eml en consola; contactos
  protegidos ante errores y guardados atómicos; PDF huérfano recuperable; avisos por página; apertura de Excel
  recupera la sesión editada; caché única de plantillas. Regresiones y límites en `REVISION_20261113.md`.
  Se conservaron los avances remotos de regeneración y plantillas; no se añadieron ramas ni se modificó Python.

- 2026-11-13: CI de `06be5cb` (43360472798) aprobada: pruebas Linux, contrato Python del anonimizador,
  Chrome/MV3 sintético, pruebas nativas Windows, release y arranque de consola. Artefacto `Flow_Windows`
  producido. Se reforzó además el aviso por página con un fallo real simulado; una mutación que omite la
  página reproduce la pérdida del aviso y hace fallar la prueba. Código restaurado y cinco pruebas de
  recolección aprobadas. Solo la comprobación personal de 8.4 permanece fuera de las pruebas automáticas.

- 2026-11-13: decisión del usuario sobre el tope de lecturas: «Sube el tope o elimínalo, si no causa problemas».
  Se sube a 2000 por corrida (bitácoras y calendarios comparten el tope; historias 2000 aparte) en el Descargador
  Python (rama `Rediseno`, 2cbacfd; 382 pruebas PASA) y en Flow (`flow-captura::recoleccion::TOPE`). No se
  elimina: el paquete ZIP tiene su propio límite (80 MiB, 200.000 filas) y el tope evita corridas sin fin con la
  sesión caída. Si un paquete de ~1000 ingresos con calendario excede el ZIP, usar «Un paquete por hoja».
  Pendiente solo 8.4 (prueba del usuario en Windows real).

- 2026-11-13: prueba del usuario en Windows: «el módulo para tomar capturas no funciona, se queda pegado en la carga
  de opciones». Reproducción con la ventana real de Flow, Chromium, la extensión de Flow y SITFA ficticio: con la
  pestaña en Seguimiento carga; el código esperaba hasta 70 s por llamada (dos llamadas) sin aviso ni forma de
  cancelar, y pedía la versión antes que las opciones (al revés que el Descargador Python, que sí le funciona).
  Corrección en `flow-captura::lotes::catalogo` (opciones primero con 40 s, versión después con 15 s) y en
  `captura_ui.rs` (segundos transcurridos, indicador y botón Cancelar). Con SITFA fuera de una pantalla de consulta
  ahora muestra en segundos «Entra a Seguimiento…». Prueba nueva en `flow-captura/tests/lotes.rs`.
  **No reproducido con SITFA real**: si persiste, pedir al usuario el texto de la pestaña de conexión de Chrome.

- 2026-11-13 · Captura «sin descargas» (resumen INCOMPLETA, sin archivos). Revisión contra `motor.py` del Descargador:
  Flow era más estricto y detenía la consulta en estructuras que el Descargador acepta. Alineado en
  `flow-captura::sitfa::{mod,registros}`: (1) el listado cuenta solo filas de datos del cuerpo
  (`./tr[td] | ./tbody/tr[td]`); títulos en `th`, `thead` y paginación en `tfoot` ya no detienen el lote;
  (2) tabla dentro de una celda: aporta su texto (antes «tabla anidada no auditada»); (3) calendario: coteja filas
  de datos, no todas (antes la fila de encabezado provocaba «SITFA cambió la estructura del calendario»);
  (4) selector con varias opciones marcadas: vale la primera; (5) Excel sin `_` en el nombre: plantilla = nombre;
  (6) la comprobación de otras pestañas en respuesta vacía no es estricta. Se mantiene: una fila de datos
  desconocida en el cuerpo detiene la consulta. Prueba nueva en `tests/sitfa.rs`. **No verificado con SITFA real**:
  si persiste, pedir al usuario la línea «Lote detenido: …» del resumen.
- 2026-11-13 · Ejecutables por herramienta (pedido del usuario). `ui::Herramienta` decide por el nombre del `.exe`
  qué pestañas abre: `Flow_Asistente`, `Flow_Descargador` (sin «Llevar a Trabajo»: abre la carpeta del lote),
  `Flow_Anonimizador`, `Flow_Meta4`; `flow.exe` sigue con todo. La CI copia el mismo binario con esos nombres,
  publica `SHA256SUMS.txt` y sube un artefacto por herramienta (`Flow_<Herramienta>_Windows`) más `Flow_Windows`.
- 2026-11-13 · Prueba del usuario con Flow_Descargador (Cumplimiento, tribunal ficticio omitido): «Lote detenido: No se
  encontró una única exportación XLS auditada.» Causa: Flow exigía exactamente un `window.open("url")` o
  `window.open("url","nombre")` en `ShowExcel`; el Descargador Python toma el primero con URL literal, con cualquier
  número de argumentos (p. ej. opciones de ventana). Alineado en `sitfa::exportacion` (sigue rechazando URL
  concatenadas y fuera de `familia.pjud.cl/sitfa/reportes/*.xls`). Si vuelve a fallar, el mensaje indica solo la
  estructura (cuántas aperturas y si su argumento es texto o variable), sin valores. **No verificado con SITFA real.**
- 2026-11-15 · Paridad Descargador (revisión de captura). A1: una lectura por ingreso fallida o un listado sin vínculos
  legibles ya no detiene el lote: queda como aviso «…pendiente(s).», la consulta con XLS verificados sigue en
  `terminadas`, el lote termina `VALIDADA` con «Quedaron N lecturas…» y «Retomar lote…» recorre solo esas consultas
  (XLS desde disco); corta tras 5 bitácoras fallidas seguidas (`MAX_FALLAS_SEGUIDAS`). Sin campos nuevos en `Resumen`.
  M3: vínculos del listado siempre en Seguimiento (Meta 4 los ignora si no se pidieron bitácoras). M4: listado con
  `flow_tabular::html::decodificar`. M1: 252 entidades HTML 4 + `apos`. B5: HTML detectado más allá de 4 KiB.
  M2: `==` no cuenta como asignación; literales con escapes como `ast.literal_eval`. M5: avisos de restauración
  separados con código técnico. B1, B3, B4 (75 s; `capabilities` una vez por lote), B8 (sin casillas repetidas).
  Historia: `contexto_anterior` como `nurus.capture.historias` (campo nuevo en la lectura; falta usarlo en
  `flow-trabajo/src/captura.rs`). Pruebas ficticias nuevas. **No verificado con SITFA real.**
- 2026-11-16 · flow-anonimo, paridad con Python (A1–A10): identidades fuera de límites ya no abortan (la celda sale
  como seudónimo); un archivo que falla no cancela el lote (INFORME.json `rechazados`, «Archivo N» y motivo fijo);
  encabezados según `grid.header_row`, conservados en Estricto y revisados como protegidos; JSON por extensión con
  NDJSON y NaN; texto sin extensión, `.text` y controles; HTML por contenido; CSV con `|`; ICS de Outlook tolerante;
  nombres ZIP normalizados como safezip; etiquetas de 40 caracteres depuradas; nombres de archivo de `resumen.json`
  como `fuente_N`; Excel conserva fechas y lógicos; la semilla persiste; ocultos saltados; estado INCOMPLETO/VERIFICADO
  del ZIP. Se mantiene el barrido final `verificar`. Pruebas: `tests/paridad.rs` (13).
- 2026-11-16 · Paridad Asistente (A1–A5, M7, M9–M11, B4) y contexto anterior de historia: la hoja de cruce ya no se
  toma como Informes (se prefiere la hoja con nombre de etapa); encabezado repetido usa la primera fila; sin tabla se
  conserva el error de mapeo; en un lote, páginas no compatibles quedan como aviso; EGRESADOS/OTRO se mapean por
  registro; `contexto_anterior` llega al motor; la sesión guarda `version_reglas` y, si cambió, recalcula conservando
  ediciones y marcas (una sesión ilegible se aparta como `.json.ilegible`); filtro de modalidades como modalities.py;
  un tipo de correo fallido no anula los demás; nombres de archivo como `program_filename`; Outlook conserva la firma
  (HTMLBody, `Save()`, sin envío; ruta COM solo compilada, sin probar en Windows real).
- 2026-11-16 · Meta 4, paridad con META4_Bitacoras: exige lotes VALIDADA; una lectura fallida o pendiente no
  bloquea (fila «LECTURA NO COMPLETADA», aviso por lote, Control de lecturas por bitácora con RUT y LECTURA); la misma
  consulta solo se rechaza en dos lotes distintos; solo hay error si ningún tribunal elegido tiene candidatos
  (consultas vacías como SIN REGISTROS); Registros.xlsx con INVENTARIO_ARCHIVOS y MATRIZ_COBERTURA; Observaciones del
  mes incluye LEIDA_ANTES e IDENTIDAD_VISIBLE; regenerar omite filas sin RIT y no exige Bitacoras_del_mes.xlsx; fecha
  ilegible deja solo esa bitácora no verificable; textos >32767 se truncan; la UI propone el corte por día de lectura,
  ofrece solo los tribunales presentes y expande carpetas con varios lotes. Pendiente: nombre del tribunal en el
  Resumen de Captura. Suite completa: 204 pruebas, 0 fallos.
- 2026-11-16 · **Decisiones del usuario** sobre `rust/REVISION_20261115.md` (regla general: «en caso de dudas, para
  todo, dejarlo igual que en Python»): (1) proyectos Word agrupados como Python; (2) Word se genera solo:
  NOMENCLATURA automática y variables faltantes como en Python; (3) correo «Medidas» con un adjunto por programa;
  (4) se agregan los correos «Reporte de proyectos» y «Gestión particular»; (5) sin selector de cuenta Outlook ni
  apertura de carpetas de lote (sin cambios); (6) retención automática de sesiones se mantiene; (7) la sesión guarda
  también borradores y proyectos; (8) Anonimizador sin cambios; (9) Meta 4 acepta «LA» como Los Ángeles;
  (10) Excel de observaciones reutiliza columnas y escribe TT/CC como Python; (11) Meta 4 exige el PDF de evidencia
  para contar una consulta vacía; (12) se acepta que el Anonimizador reemplace valores que Python deja.
- 2026-11-16 · Paridad Asistente, decisiones 1, 2, 3, 4, 7 y 10: proyectos Word por tribunal + RIT + tipo con todas
  las filas de la causa y todos los tipos de sus acciones (salvo que la observación nombre uno), «A y B», plurales y
  «Personas comprendidas» como `render_project` (texto cotejado con Python); el Word se genera con «[COMPLETAR X]»;
  al volver a preparar se conservan los valores editados. Medidas: un adjunto por programa. Nuevos «Reporte de
  proyectos» y «Gestión particular» («Preparar este tipo», CC fijo, solo borradores). La sesión guarda borradores,
  proyectos, selección, modalidades, período y carpeta (compatible con sesiones anteriores). Excel de observaciones:
  reutiliza OBSERVACION, FECHA_OBS, TT, CC y RES del origen (`_column_plan`), no pisa lo escrito salvo edición del
  usuario, lista cerrada en RES y presentación de `excel_presentation`. Suite: 217 pruebas, 0 fallos.
  Pendiente para paridad total: Word único por lote, productos obsoletos marcados (no descartados), conservar
  ediciones de borradores al volver a preparar, selección manual de filas.
- 2026-11-16 · Paridad Asistente, cierre de diferencias: borradores y proyectos guardan la huella de sus registros,
  contactos o plantilla y reglas; si cambian quedan obsoletos (no se guardan; al generar el Word se preparan de nuevo).
  Volver a preparar conserva las ediciones de los borradores (`merge_draft_edits`). Un solo Word
  (`Resoluciones_<fecha>.docx`) con todos los proyectos y estilos como docxcompose; textos cotejados con Python.
  «Solo filas seleccionadas en Trabajo» como `manual_selection`; con columna RES en el origen, la selección sigue a
  RES (`reviewed_resolution_ids`). «Preparar todos» y `producir` exigen modalidades, en el orden de
  `prepare_required_drafts`. Quedan: plantillas con imágenes o numeración en documento aparte; sin rama `structured`
  (Flow no tiene NURUS_DECISIONES). Suite: 225 pruebas, 0 fallos.
- 2026-11-16 · Descargador, pieza 1 — «Crear paquete de este lote…»: nuevo `flow-trabajo/src/exportar.rs` arma
  `Captura_CSMP.zip` (`CSMP_CAPTURE_V1` 1.0.0) desde lotes Rust terminados, como `export_csmp_capture.py` con
  `match_diaries=True`: manifiesto con las 7 tablas, consultas (COMPLETA, VACIA_COMPROBADA con VACIA_SIN_PDF,
  PARCIAL/NO_CONSULTADA), registros con `raw_json`/`normalized_json` (TRIBUNAL, MODALIDAD o SITFA_MODALIDAD,
  SITFA_TRIBUNAL_CODIGO y columnas SITFA_* del vínculo; NOMBRE sin paréntesis), identidad VERIFICADA solo con vínculo
  único (índice `captura::Vinculos`, compartido con la importación del lote), bitácoras por ingreso verificado
  (pendientes como FALLIDA), calendario del ingreso, calendario de informes con `asociar_calendarios`, historia por
  causa con `contexto_anterior` (si falla, el paquete sale sin ella y lo avisa) y avisos del flujo. El resumen del
  lote guarda `inicio` y los nombres de tribunal. Botón en `captura_ui.rs` (Flow_Descargador y flow.exe). Oráculo
  `rust/oraculo/validar_paquete_lote.py`: `read_capture` de Python acepta el ZIP del lote ficticio y
  `import_capture` propone lo mismo que `paquete::importar`, que a su vez coincide con `captura::importar` del lote.
  Sin XLSX consolidado (schema 1.1.0) ni originales. Suite: 233 pruebas, 0 fallos.
- 2026-11-16 · Descargador, pieza 2 — «Consultar y crear paquete» y «Retomar paquete…» en `captura_ui.rs` (solo
  Seguimiento, también sin filtros), con `flow-trabajo/src/flujo.rs` como `flujo_paquete.run`: carpeta
  «Paquete CSMP <fecha>» con `respaldo/proceso.json` (estado, fase, carpetas, selección, reintentos); lote de
  Seguimiento con bitácoras siempre y historia/calendario del ingreso según las casillas; calendario de informes por
  vencer de los 60 días siguientes (`meses_informes`, un lote por mes dentro de `respaldo/`, solo con Cumplimiento;
  un mes fallido avisa, conserva los descargados y deja CALENDARIO_INCOMPLETO); ZIP `Captura_CSMP.zip` al final
  (el anterior pasa a `respaldo/`). Estados COMPLETO, PARCIAL (lecturas pendientes, calendario incompleto o historia
  fuera del paquete) e INCOMPLETO (corte o «Detener»); retomar reutiliza lotes validados, continúa los cortados y
  rechaza un paquete COMPLETO; `pendientes` lista los cortados. Las lecturas de hoy se reutilizan también desde
  paquetes anteriores del mismo destino. El ZIP del flujo ficticio pasa `read_capture`/`import_capture` de Python
  (oráculo `validar_paquete_lote.py`) y el Asistente Rust lo abre con «Abrir Excel o paquete…». Suite: 240 pruebas,
  0 fallos. Faltan: preferencias persistentes, aviso automático de paquetes cortados al abrir, `paquete_por_hoja`.
- 2026-11-16 · Descargador, paquete robusto: como `tables()` del Descargador, una página que no trae las columnas del
  motor (el calendario de informes real trae solo RIT, Nombre y Fecha Vencimiento; un listado sin Tribunal) se lleva
  al paquete como tabla de personas con el tipo de registro de su consulta; si el calendario aun así no entra, el
  paquete se crea sin él (CALENDARIO_INCOMPLETO, PARCIAL). El lote del calendario que arma el flujo pasa por
  `lotes::ejecutar` real con el SITFA ficticio y su ZIP pasa `read_capture` de Python. Suite: 242 pruebas, 0 fallos.
- 2026-11-17 · Descargador, nombres de archivo como Python: `lotes.rs` rotula los XLS y los PDF sin registros con
  `nombre_seguro`/`nombre_tribunal`/`base_archivo` (= `lotes.safe_name`/`tribunal_name`/`file_base`: «ESP|CUMP
  <Modalidad> <Tribunal>», «Informes <Tribunal>», «Egresados <Tribunal>», «Litigantes <estado> <tribunal>»,
  «Medidas por vencer <Tribunal>», con «Jdo Familia», «Jdo Letras», «Jdo Letras y Garantia») y el ordinal ` N`
  contado por base en todo el lote (XLS: si hay varias páginas o la base se repite; PDF: si la base se repite). El
  ordinal sale de los archivos ya registrados en `Resumen.archivos`; al retomar, una página verificada conserva el
  nombre del avance (los lotes anteriores con «consulta-NNN-pNNN-de-NNN.xls» siguen retomándose, exportándose y
  leyéndose en Meta 4). La carpeta del lote es «AAAA-MM-DD HH-MM-SS» (con microsegundos si coincide el segundo),
  como `BatchRunner.run`; `exportar::inicio` lee las dos formas. Diferencias deliberadas con Python: el conteo de
  bases no distingue mayúsculas (Windows) y un nombre reservado de Windows recibe el prefijo «Consulta ». El ZIP del
  calendario regenerado (nombres nuevos y anteriores mezclados) pasa `read_capture`/`import_capture` de Python.
  Suite: 246 pruebas, 0 fallos.
- 2026-11-17 · Asistente, DURACION de «pide cuenta» por todas las vías: el fallo estaba solo en `Captura_CSMP.zip`.
  `paquete.rs` arma las tablas del motor con las columnas canónicas (como `capture_input.py`, que lleva a
  `row.values` solo lo que mapea `columns.py`) y la columna DURACIÓN del registro se perdía; `word.rs::valores_de`
  la buscaba en `cabeceras`. Comprobado con el Python de referencia: el mismo ZIP con DURACIÓN en `raw_json` y
  `normalized_json` da DURACION vacía también en `import_capture` + `word_values` (FECHA_RESOLUCION sí sale), y el
  consolidado XLSX solo sirve de base de la copia Excel (`work._consolidated_base`), no de valores. Diferencia
  deliberada pedida por el usuario: `controles::Origen.columnas_word` guarda del registro del paquete las columnas
  «duracion»/«plazo»/«vigencia» (`controles::columna_duracion`, normalizadas) y `valores_de` las usa cuando la tabla
  no trae la columna; la regla es la de `word_values` (exactamente una, si no vacía) y el texto el mismo del Excel
  directo. La tabla del motor y el Excel de salida no cambian. Pruebas `flow-productos/tests/duracion.rs`: Excel RUS
  golden, XLS de SITFA HTML (DURACIÓN, Duracion, PLAZO, Vigencia, dos columnas) y XML 2003 con número 6 → «6», lote
  del Descargador («Llevar a Trabajo») y su ZIP: DURACION «6», «6 meses» y vacía, y FECHA_RESOLUCION «uno de agosto
  de dos mil veintiséis» iguales en todas. Suite: 249 pruebas, 0 fallos.
- 2026-11-17 · Asistente, contactos como Python: (a) si Flow no tiene contactos propios (sin programas ni
  destinatarios de tribunal; un `contactos.json` vacío de versiones anteriores no cuenta), lee en solo lectura
  `%LOCALAPPDATA%\CSMP_Personal\contactos.json` (`correos::ruta_csmp`, `Contactos::leer_csmp` =
  `config.parse_contacts`: lista {Nombre, Mail} o formato histórico, sin inválidos ni ambiguos, «Tribunal: LAJA» a
  los tribunales), avisa «Contactos tomados de CSMP» y no guarda nada (ni al cerrar ni lo aprendido de los
  borradores) hasta «Guardar en Flow»; el archivo de CSMP no se modifica. (b) «Importar contactos de CSMP…» (JSON,
  `app_base._import_contacts`) e «Importar catastro Excel…» (`outputs.import_contacts`: Nombre/Programa y
  Mail/Correo, direcciones validadas como `config.emails`) muestran nuevos, tribunales que cambian y conflictos (un
  nombre con otra dirección nunca se sustituye) y solo se guardan con «Confirmar importación». (c) Programas con
  «Guardar contacto» (nuevo, editar o renombrar, con alias), «Editar», «Quitar» y «Nuevo», con las validaciones de
  `personalization.save_contact`. (d) `de_programa` = `resolve_contact` con `aliases_base.json` (copiado a
  `rust/datos/aliases.json`) y los alias del usuario. «No permite generar correos»: sin contactos los borradores se
  preparaban con el destinatario vacío y al guardar se omitían por «falta destinatario»; Python hace lo mismo
  (`check_products` los excluye con «Completar destinatario»), así que eso se conserva y ahora se avisa al abrir
  (`CONTACTOS_FALTAN`, como `CONTACTS_MISSING`). Diferencias: los alias base no se pueden borrar (Python los quita al
  editar el contacto) y no se carga el ejemplo ficticio `contactos_ejemplo.json`. Suite: 255 pruebas, 0 fallos.
- 2026-11-17 · Anonimizador y nombres nuevos del Descargador: `flow-anonimo::texto::nombre_archivo` reconocía solo
  nombres sin espacios, así que «ESP Ambulatorio Jdo Familia X 2.xls» en `resumen.json` se trataba como un nombre de
  persona; ahora admite espacios interiores y el archivo sale como `fuente_N` (prueba A8). Suite: 255 pruebas, 0 fallos.
- 2026-11-17 · Descargador, nombres: una base que termina en número («… Ficticio 1», una página) ya no choca con
  la página 1 de otra («… Ficticio» con varias): si el nombre ya figura en `Resumen.archivos` (sin distinguir
  mayúsculas) se sigue contando el ordinal (diferencia con Python, que fallaría al escribir). Las pruebas de Meta 4
  usan ahora nombres con espacios del Descargador. Suite: 260 pruebas, 0 fallos.
- 2026-11-17 · Asistente, contactos de Python en su fuente real: Python guarda lo editado en
  `%LOCALAPPDATA%\CSMP_Personal_Prototipo_Integral\configuracion.json` (`contactos`, `correos.tribunales.*.para`,
  `aliases`, `cc_adicional`, `firma`) y `CSMP_Personal\contactos.json` solo al importar; `correos::rutas_csmp` lee
  primero la configuración y luego `contactos.json`, siempre en solo lectura y sin los contactos ficticios de
  `contactos_ejemplo.json`. Prueba de UI: sin contactos los correos se preparan y al guardarlos quedan pendientes
  por «falta destinatario» (como «Completar destinatario» de `check_products`). `rust/datos/aliases.json` se
  compara con `aliases_base.json` en una prueba. Suite: 260 pruebas, 0 fallos.
- 2026-11-17 · DURACION, formato medido con el Python de referencia (openpyxl + `Work.analyze` + `word_values`):
  6 → «6», 6.5 → «6.5», vacía → «», 6.0 → «6»; Rust da lo mismo (prueba con XLSX ficticio). `valores_de` ya no
  recorta el valor (Python usa `str(v)`); `flow_tabular` sí recorta las celdas de texto al leer, así que « 6 meses »
  queda «6 meses» (diferencia solo de espacios). Suite: 260 pruebas, 0 fallos.
- 2026-11-17 · Decisión del usuario: «Medida revisada, sin observaciones.» (CUMPLIMIENTO.C09_SIN_OBSERVACIONES) no se
  reitera (CT-07): se repite tal cual. Aplicado en Python (Rediseno e96d99d, `bitacora_avisos.NO_REITERAR`) y en Rust
  (`flow-trabajo/src/cronologia.rs`); oráculo `generar_cronologia.py` con dos casos nuevos (181 cronologías). Suite:
  260 pruebas, 0 fallos. Pendiente: portar a Rust el cambio de Python «NOMENCLATURA desde RES + observación»
  (Rediseno ac1a99c, PR #58, de otra sesión).
- 2026-11-17 · Asistente, NOMENCLATURA desde RES + observación y Word sin cursiva (Python ac1a99c y 93d32f7, PR #58):
  `word::nomenclatura_proyecto` = `project_nomenclature` (orden: fila con RES NOMENCL, luego acción NOMENCL, luego el
  resto; en cada una manda `nomenclatura_observada` = `observed_nomenclature` sobre la observación revisada —texto
  entre comillas tras «nomenclatura», o egreso / informe de avance o cumplimiento— y, si no nombra ninguna, la regla
  HISTORIA.P_FINALIZADA / C10_ESCRITO; una observación ambigua no cae a la regla). Antes solo miraba la regla de las
  filas con acción NOMENCL. Ambigua o ausente: «[COMPLETAR NOMENCLATURA]»; una edición del usuario se conserva
  (`conservar_ediciones`). `sin_cursiva` = `without_italics`: cada tramo lleva `<w:i w:val="0"/><w:iCs w:val="0"/>`
  y la marca de párrafo pierde `w:i`/`w:iCs`, en el documento combinado y en el aparte, y en encabezados y pies.
  Oráculo `oraculo/generar_nomenclatura.py` (34 casos, `tests/datos/nomenclatura_python.json`) y
  `tests/nomenclatura.rs` con los casos de `tests/test_nomenclatura_proyecto_20261116.py`; el Word generado se
  revisó también con python-docx (`_cursivas` vacío). Diferencias: sin `word_overrides` por fila ni `project.text`
  editable (la edición va en el valor del proyecto); `without_italics` de Python no toca encabezados de páginas pares,
  aquí sí (las matrices incluidas no traen encabezados); `valores_de` sigue poniendo la NOMENCLATURA de la regla en
  proyectos que no son NOMENCL (sin efecto: sus matrices no la usan). Prueba adicional: con columna OBSERVACION en
  el origen manda esa columna sobre la propuesta. Suite: 272 pruebas, 0 fallos.
