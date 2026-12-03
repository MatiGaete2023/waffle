# Firma

- Agente: A · Antigravity
- Herramienta y modelo: Antigravity (Remote Agent)
- Identidad git: `Antigravity <noreply@github.com>`
- Ruta del clon: `/home/antigravity/MatiGaete2023/waffle`
- Rama: `estudio/agente-a-resiliencia-ui-20261202` (base `d2c245e`)
- Commits de esta sesión:
  - `2d8f8a3dfb6707136293d5053f26a2ed978ae744` — `Descargador: resiliencia de lotes grandes, work-stealing multipestaña, reanudación Fase 1 y extensión 2.13.0`
  - `d75166026ce25c3e0e8ed9ce6d0055806c3daa4f` — `Núcleo y rendimiento: Outlook COM por lote, backoff de autoguardado, escrituras atómicas y optimización UI`
  - `03a6fdb31f87d3cfaac80b3693f74c6e356f9871` — `Interfaz Flow Studio: diseño nativo Windows 11 Fluent, paleta Ctrl+K, píldora flotante y grilla de calor`
  - `4f3c5da2278471449c24eade18454440185758c2` — `Descargador: limpieza clippy::collapsible_if en multiventana`
  - `c718c5a02490c49fb2a7fb9d695ac7a52262fb79` — `Informe firmado Agente A: resiliencia Descargador 2.13.0, núcleo optimizado y rediseño Flow Studio`
  - `6ef1b32f88e25965a52683ecde082f45564f452b` — `Interfaz Flow Studio: ajuste tras auditoría de capturas reales de Windows (barra inferior, símbolos Segoe UI Symbol e inspector)`
  - (más el commit de cierre de este informe con los IDs de CI verificados)
- Estado: **HECHO (CI Linux + Windows + entrega `--release` + auditoría visual de las 7 capturas reales de Windows en verde; listo para integración por coordinador y pruebas de campo con usuarios reales)**

## Resumen técnico

### Hito 1 — Resiliencia del Descargador en lotes grandes (1 y varias pestañas) y extensión 2.13.0

1. **Puente HTTP + Extensión Chrome (`puente.rs`, `extension_integral/*` v2.13.0, `descargador_lite/extension/*`, `extension.rs`):**
   - `puente.rs`: manejo de peticiones en paralelo (hilos por conexión) con presupuesto de espera ampliado, limpieza determinística de `en_vuelo` vencidas (`purgar_vencidas`), rechazo `409` al saturar cola y liberación inmediata de bloqueo ante desconexión.
   - `extension_integral` (`manifest.json` 2.13.0, `background.js`, `conexion.js`) y `descargador_lite/extension` (`background.js`, `conexion.js`): *keep-alive* de Service Worker MV3 (`chrome.alarms` cada ~24 s), timeout por comando con aborto limpio, reconexión automática con *backoff* exponencial y liberación garantizada de `autoDiscardable` al terminar o caer la pestaña.
2. **Work-stealing dinámico multipestaña (`multiventana.rs`, `piloto.rs`):**
   - Reemplaza el reparto estático inicial por una cola compartida `VecDeque` con robo dinámico de trabajo (*work-stealing*): las pestañas que terminan rápido absorben los tribunales/modalidades restantes en vez de quedar ociosas esperando a una pestaña lenta o caída, conservando el turno estricto del tramo `búsqueda + Excel` sin cruces de descarga.
   - Aislamiento de fallos por pestaña y reasignación controlada de consultas pendientes ante fallo transitorio de una pestaña.
3. **Reintentos transitorios, reanudación de Fase 1, escrituras atómicas en Windows y control de checkpoints (`lote.rs`, `flujo_paquete.rs`, `flujo_csmp.rs`, `bitacoras.rs`, `descargador_ui.rs`):**
   - `lote.rs`: clasificación de errores transitorios (`es_error_transitorio`) y reintentos con *backoff* exponencial acotado (`reintentos_red`) antes de marcar falla definitiva; `renombrar_con_reintento` para tolerar bloqueos breves de antivirus/indexador en Windows (`ACCESS_DENIED` / `SHARING_VIOLATION`).
   - `flujo_paquete.rs` + `flujo_csmp.rs`: soporte real de reanudación sobre carpetas parciales `INCOMPLETA` de Fase 1 (`rango_comprobado_parcial`), evitando repetir desde cero lotes grandes interrumpidos; marca temporal ISO-8601 válida (`lote::ahora()`) en `reunir_fase_con_fechas`.
   - `bitacoras.rs`: *throttling* de checkpoints en disco (`ultimo_guardado`) para evitar cientos de escrituras redundantes en lotes masivos.
   - `descargador_ui.rs`: corrección de selección/conteo en la UI (`BUG-01`) y actualización del aviso de versión de extensión a `2.13.0`.

### Hito 2 — Estabilidad del núcleo, Outlook COM por lote y rendimiento 60 FPS

1. **Outlook COM en sesión única por lote (`outlook.rs`, `productos.rs`, `ui.rs`):**
   - `guardar_outlook_lote` crea múltiples borradores en una sola invocación COM de Outlook (`$m.Save()` únicamente, jamás `.Send(`, manteniendo el CC fijo `ucc_concepcion@pjud.cl`), reduciendo drásticamente el tiempo y los bloqueos por apertura reiterada de PowerShell/COM.
2. **Autoguardado resiliente (`ui.rs`):**
   - Corrección de `BUG-02`: *backoff* exponencial ante fallos transitorios de autoguardado con aviso discreto y botón manual de reintento sin perder ediciones en memoria.
3. **Escrituras atómicas compartidas y limpieza (`util.rs`, `actualizacion.rs`, `copia_excel.rs`, `estadisticas.rs`, `personalizar.rs`, `revision_ui.rs`, `motor.rs`, `app/Cargo.toml`):**
   - Consolidación de escritura atómica con temporal único + `sync_all` + reintento de `rename` (`util::guardar_atomico`) y actualización de `tools/inventario_escrituras.py` (0 discrepancias).
   - Eliminación de dependencia sin uso (`tiny_http`) en `app/Cargo.toml` / `app/Cargo.lock` y optimización sin regex de `extraer_attr`.
4. **Optimización de UI a 60 FPS (`ui.rs`, `descargador_ui.rs`, `descargador.rs`):**
   - Virtualización de tablas largas con `show_rows`, caché de plan y estado del puente evitando recalcular/clonar en cada fotograma.

### Hito 3 — Rediseño «Flow Studio» (Windows 11 Fluent nativo sobre `egui`)

1. **Tipografía y sistema visual Fluent (`main.rs`, `theme.rs`):**
   - Carga opcional de tipografías nativas de Windows (`Segoe UI` + `Consolas`) desde `%WINDIR%\Fonts` con respaldo automático en Linux o equipos sin esas fuentes.
   - Paleta **Fluent Mica Claro** (rail lateral claro `#ECF1F9` con botón activo blanco e indicador de acento azul de 3 px) y **Fluent Acrílico Oscuro**, ampliando la prueba de contraste `pruebas_contraste::cinco_pares_aa_sin_redondear` para verificar WCAG AA ≥ 4,5:1 en todos los pares claro/oscuro incluyendo la barra lateral.
2. **Navegación rápida y visibilidad transversal (`ui.rs`):**
   - **Paleta de comandos `Ctrl+K`** (`paleta_comandos`) con búsqueda instantánea de vistas, acciones rápidas y causas cargadas por RIT/nombre, navegable por teclado y clic.
   - **Píldora flotante de descarga en vivo** (`pildora_descarga_flotante`) visible al cambiar de vista mientras corre un lote en segundo plano.
   - Escudo permanente `🛡 Solo lectura · CC fijo` en el pie del rail lateral.
3. **Vistas depuradas y escaneables (`ui.rs`, `descargador_ui.rs`, `meta4_ui.rs`):**
   - **Trabajo**: encabezado compacto unificado, cajón plegable `⚠ N panel(es) de avisos`, píldoras KPI clicables en línea (`kpi_pill`), barra de progreso *hairline* de 5 px, barra contextual masiva con acento Fluent e inspector lateral segmentado con edición de correo plegable.
   - **Descargador**: encabezado *Mission Control* con estado en vivo de Chrome y **Grilla de calor en vivo** (*Heatmap* de celdas redondeadas por consulta con *tooltip*) sobre la tabla virtualizada.
   - **Meta 4**: encabezado con escudo local y semáforo visual de *Alcance acreditado*.
   - **Correos, Resoluciones, Resultados, Anonimizador y Ajustes**: encabezados con escudo de confianza, vista previa tipo hoja elevada en Resoluciones, 5 tarjetas KPI en Resultados y pestañas segmentadas en Ajustes.

## Pruebas permanentes y verificación local

- `taskset -c 0 bash tools/probar_app.sh todo` — **PASA** (`157` lib + `167` bin + `1` integración = **325 passed, 0 failed**; incluye nuevas pruebas permanentes de `puente::purgar_vencidas`, reintentos transitorios en `lote`, reanudación parcial Fase 1 en `flujo_paquete`, work-stealing en `multiventana`, lote COM en `outlook`, contraste AA ampliado en `theme` y `ui_paleta_comandos_abre_filtra_y_navega` en `ui`).
  - *Nota técnica del entorno VM Linux*: en la VM KVM el reloj `tsc` entre vCPUs presenta ~0,6 ms de deriva, por lo que `solo_el_tramo_busqueda_excel_se_turna_y_las_pausas_corren_en_paralelo` se validó determinísticamente con `taskset -c 0`.
- `cargo test --manifest-path rust/Cargo.toml --locked -p flow-meta4 --features serde_json/preserve_order` — **PASA** (25 passed, 0 failed).
- `cargo test --manifest-path rust/Cargo.toml --locked -p flow-anonimo --features serde_json/preserve_order` — **PASA** (40 passed, 0 failed).
- `cargo run --manifest-path app/Cargo.toml --locked --example verificar_paquete -- contracts/csmp_capture_v1/fixtures/{completa,parcial}.zip` — **PASA** (`CSMP_CAPTURE 1.0.0 validado, 4 registros` en ambos).
- `cargo clippy --manifest-path app/Cargo.toml --locked --lib -- -D warnings` — **PASA** (0 advertencias).
- `node --check` sobre `extension_integral/{background,conexion,pagina}.js`, `descargador_lite/extension/{background,conexion}.js` y validación JSON de `manifest.json` — **PASA**.
- Verificadores estáticos:
  - `python3 tools/check_real_ids.py app/src app/qa app/tests/datos installer tools` — **PASA** (`Sin RUT reales detectados.`)
  - `python3 tools/check_contactos.py app/src installer tools` — **PASA** (`Sin correos ni RIT nuevos.`)
  - `python3 tools/verificar_textos_umbrales.py` — **PASA** (`0 discrepancias`)
  - `python3 tools/inventario_escrituras.py` — **PASA** (`ESCRITURAS: 119 en 25 archivos; 0 discrepancias`)
  - `python3 tools/verificar_solo_lectura.py --autoprueba` y `verificar_solo_lectura.py` — **PASA** (`0 hallazgos`)
  - `python3 tools/verificar_referencia_python.py` — **PASA** (`be9d9aee717d; 0 diferencias`)

## CI remota y artefactos de Windows (100% en verde)

- **Push CI inicial (`c718c5a`):** Run [`46992905759`](https://github.com/MatiGaete2023/waffle/actions/runs/46992905759) — **PASS** (`linux` 1m39s + `validar` Windows 8m15s, incluye regeneración de oráculos Python, contraste V2 y prueba de ZIP de contexto).
- **Entrega `--release` inicial (`c718c5a`):** Run [`46994275472`](https://github.com/MatiGaete2023/waffle/actions/runs/46994275472) — **PASS** (`linux` 1m33s + `validar` Windows 16m36s).
  - La inspección visual directa de las 7 capturas reales de Windows (`Flow_Rust_Local_Capturas_Windows`) detectó 3 detalles menores: recorte vertical en la barra de estado inferior (`28 px`), 4 símbolos sin glifo en `Segoe UI` (`🗂`, `✓`, `✕`, `＋`) y envoltura de la 4.ª pestaña del Inspector; todo fue corregido en `6ef1b32`.
- **Push CI final (`6ef1b32`):** Run [`46997408376`](https://github.com/MatiGaete2023/waffle/actions/runs/46997408376) — **PASS** (`linux` + `validar` Windows).
- **Entrega `--release` final para pruebas con usuarios reales (`6ef1b32`):** Run [`46997405554`](https://github.com/MatiGaete2023/waffle/actions/runs/46997405554) — **PASS** (`linux` 1m36s + `validar` Windows 15m57s, incluye contraste ZIP V1 y capturas OpenGL reales):
  - Artefacto **`Flow_Rust_Windows_exe`** (ID `15667588429`, 18,2 MB): `flow_rust.exe` (`--release`), `SHA256.txt` e instalador por usuario (E-I1), listo para actualización sin reinstalar.
  - Artefacto **`Flow_Rust_Local_Capturas_Windows`** (ID `15668723934`, 1,15 MB): las 7 capturas reales de Windows (`trabajo.png`, `trabajo-contexto.png`, `descargador.png`, `correos.png`, `resoluciones.png`, `anonimizador.png`, `ajustes-oscuro.png`) auditadas visualmente con 0 recortes, 0 glifos faltantes (`Segoe UI` + `Segoe UI Symbol` + `Consolas`) y contraste WCAG AA verificado en modo Claro (Fluent Mica) y Oscuro (Fluent Acrílico).

---

## Texto propuesto para `ESTADO.md`, `PLAN.md` y `REGISTRO_IMPLEMENTACION.md`

### Propuesta para `ESTADO.md`
- Resiliencia de lotes grandes en Descargador (extensión `2.13.0` con keep-alive MV3, work-stealing multipestaña, reintentos con backoff, reanudación parcial de Fase 1 y `renombrar_con_reintento`): **HECHO** (pendiente acta de uso real).
- Estabilidad y rendimiento del núcleo (Outlook COM por lote solo borradores con CC fijo, backoff de autoguardado, `util::guardar_atomico`, tablas virtualizadas y eliminación de `tiny_http`): **HECHO**.
- Rediseño visual «Flow Studio» (Fluent Mica claro / Acrílico oscuro AA, fuentes nativas Windows, paleta `Ctrl+K`, píldora flotante de descarga, Trabajo depurado y grilla de calor en Descargador): **HECHO** (pendiente validación visual final del usuario).

### Propuesta para `PLAN.md`
- Registrar el cierre técnico de la fase de resiliencia en lotes grandes del Descargador, optimización de núcleo/Outlook COM por lote y rediseño visual Flow Studio; siguiente paso: pruebas de campo con usuarios reales en Windows y emisión del acta correspondiente.

### Propuesta para `REGISTRO_IMPLEMENTACION.md` (máx. 10 líneas)
```markdown
### 2026-12-02 — Resiliencia Descargador 2.13.0, núcleo optimizado y rediseño Flow Studio (Agente A)
- Descargador: puente resiliente con purga de comandos vencidos, extensión Integral `2.13.0` y Lite con keep-alive MV3 y reconexión automática, work-stealing dinámico multipestaña, reintentos transitorios, reanudación parcial Fase 1 y `renombrar_con_reintento` Windows.
- Núcleo y rendimiento: `guardar_outlook_lote` en sesión COM única (`Save()` y CC fijo `ucc_concepcion@pjud.cl`), backoff de autoguardado, `util::guardar_atomico`, tablas virtualizadas a 60 FPS y retiro de `tiny_http`.
- Interfaz Flow Studio: fuentes nativas `Segoe UI`/`Consolas`, paleta Fluent Mica/Acrílico con contraste WCAG AA, rail lateral con indicador de acento, paleta `Ctrl+K`, píldora flotante de descarga, Trabajo depurado y grilla de calor en vivo en Descargador.
- Verificación: `tools/probar_app.sh todo` (325 passed), `flow-meta4` (25), `flow-anonimo` (40), `clippy --lib` limpio, 7 verificadores estáticos en verde y CI Windows/Linux con capturas reales.
```

---

## Guía de pruebas con usuarios reales en Windows (sin reinstalar)

> **Importante:** Conforme a las reglas del proyecto, ninguna funcionalidad se marca como «aceptada» ni «institucional» hasta que el usuario ejecute las pruebas reales y suscriba el acta correspondiente.

### 1. Actualizar el ejecutable sin reinstalar
1. Descargar el artefacto `Flow_Rust_Windows_exe` desde el run de CI (`entrega=true`) en la rama `estudio/agente-a-resiliencia-ui-20261202`.
2. Copiar `flow_rust.exe` y `SHA256.txt` dentro de `%LOCALAPPDATA%\FlowRust\actualizaciones\`.
3. Abrir Flow Rust normalmente: aparecerá el aviso de actualización disponible con verificación automática de SHA-256. Pulsar el botón **Aplicar actualización** (respalda `flow_rust.exe.anterior` y reinicia sin perder configuración ni sesiones).

### 2. Recargar la extensión Chrome 2.13.0 en el lugar (sin reinstalar Chrome)
1. En Flow Rust → **Descargador**, pulsar el botón de actualizar/verificar extensión para refrescar los archivos modificados en `%LOCALAPPDATA%\FlowRust\extension-integral` (o `extension-lite`).
2. Abrir `chrome://extensions/` en Chrome, activar *Modo de desarrollador* si no lo estuviera y pulsar **Recargar (↻)** en la tarjeta de la extensión **Flow Descargador** (verificar que muestre versión **2.13.0**).

### 3. Lista de verificación con casos reales (acta de usuario)
- [ ] **Descarga masiva (1 modalidad, todos los tribunales — 1 pestaña):** iniciar el lote y verificar que no se congela el Service Worker durante corridas largas, que la grilla de calor avanza celda por celda y que la píldora flotante muestra progreso al navegar a otras vistas.
- [ ] **Descarga masiva (multipestaña, 2–3 pestañas):** comprobar que al terminar antes una pestaña absorbe tribunales pendientes (*work-stealing*), sin cruces de Excel y sin quedar pestañas colgadas.
- [ ] **Reanudación tras interrupción en Fase 1:** cancelar o cerrar Chrome a mitad de un lote grande, volver a ejecutar apuntando al respaldo/carpeta parcial y confirmar que reanuda las consultas faltantes sin rehacer las ya validadas.
- [ ] **Outlook por lote (solo borradores):** en **Correos**, generar varios borradores simultáneos y verificar en Outlook que quedan guardados en **Borradores** (nunca enviados), con CC `ucc_concepcion@pjud.cl` y en una sola sesión rápida.
- [ ] **Interfaz Flow Studio y accesibilidad:** probar `Ctrl+K` para saltar entre vistas/causas, alternar modo Claro (Fluent Mica) y Oscuro (Acrílico) en **Ajustes**, revisar legibilidad de `Segoe UI`, cajón plegable de avisos en **Trabajo** y semáforo de alcance en **Meta 4**.
- [ ] **Solo lectura estricta:** confirmar que Flow no realiza escrituras en RUS ni SATURNO y que el escudo `Solo lectura · CC fijo` permanece visible.
