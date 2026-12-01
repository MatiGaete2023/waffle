# Plan de ejecución: Descargador SITFA (multipestaña, Lite con cualquier extensión, opciones de Integral)

**Base.** Este plan se apoya en dos informes:
- [DIAGNOSTICO_MULTIPESTANA_XLS_20261201.md](DIAGNOSTICO_MULTIPESTANA_XLS_20261201.md): causa de las descargas incompletas en 4 pestañas.
- [REVISION_TECNICA_DESCARGADOR_20261201.md](REVISION_TECNICA_DESCARGADOR_20261201.md): hallazgos H1–H10 y decisiones del usuario del 01-dic-2026.

**Quién lo ejecuta.** Un programador distinto del que lo redactó. Cada paso dice qué cambiar, dónde y cómo se comprueba.
Las referencias `archivo:línea` corresponden a la copia revisada; si el código cambió, ubicar la función por su nombre.

---

## 1. Objetivos finales

El trabajo está terminado cuando se cumplen **todos** estos criterios y cada uno tiene una prueba en el repositorio que lo afirma:

| # | Objetivo | Criterio verificable |
|---|---|---|
| O1 | Descarga en 4 pestañas sin cruces de Excel | Con un SITFA simulado que **comparte** el archivo XLS entre pestañas (como el real), un lote de 17 consultas de una sola plantilla en 4 pestañas termina **VALIDADA 17/17**. Sin el arreglo, la misma prueba falla con «no coinciden». |
| O2 | Las 4 pestañas siguen trabajando en paralelo | En la misma prueba, la pausa, el cotejo y la escritura ocurren en paralelo. Solo el tramo búsqueda→Excel queda en turno; la prueba lo afirma con marcas de tiempo del simulador. |
| O3 | Errores con causa concreta | Cada falla de la extensión llega a Flow con un código propio y un texto propio. El `verificacion NNN.json` de una consulta INCOMPLETA incluye `motivo`. Nunca más «La extensión no pudo completar la consulta» por una causa conocida. |
| O4 | Versión de la extensión con una sola fuente | Rust valida por **rango** (`>= 2.11.0`) leyendo la versión real del manifiesto. Subir la versión de la extensión no rompe la conexión ni apaga el Modo Rápido. El mensaje de error nombra la versión incluida en el ejecutable. |
| O5 | Lite funciona con ambas extensiones | El Descargador Lite conecta con la extensión Lite 1.1.0/1.2.0 **y** con la Integral 2.11.x. Con la misma selección, ambas producen los mismos nombres de archivo, los mismos conteos y un `resumen.json` `lite-1` equivalente. |
| O6 | Integral con salida «Solo documentos Lite» | En Integral, la opción produce exactamente la salida de Lite: XLS por consulta, PDF de vacías si está marcado, nombres y resumen Lite. Funciona en 1 pestaña y en varias. |
| O7 | Casilla «Leer bitácoras» | Desmarcada, «Consultar y crear paquete» no lee bitácoras, calendario, historia ni histórico. El paquete queda marcado `bitacoras.estado = "OMITIDA_POR_USUARIO"`. El Asistente lo abre y avisa «Paquete sin bitácoras (omitidas al descargar)». Ninguna regla interpreta la ausencia como «sin movimientos». |
| O8 | Casilla «Reutilizar bitácoras ya leídas» con ventana configurable | Marcada, reutiliza lecturas `LEIDA` de lotes anteriores con huella intacta y antigüedad no mayor a la ventana elegida (6, 12, 24 o 48 h; 12 por omisión), sin exigir «mismo día». El resumen informa «N reutilizadas, M leídas ahora» y la ventana usada. Cada registro reutilizado indica su origen. |
| O9 | Saneamiento verificado | Se cumplen D2–D5 (sección 7). |

**Fuera de alcance (decisión del usuario):**
- Retirar crates de `rust/`.
- Dividir `ui.rs`.
- Tocar los árboles Python congelados (`descargador/`, `descargador_lite/`, `src/`, `tests/`, `META4_Bitacoras/`, `anonimizador/`).
- Modificar `descargador_lite/extension`.

---

## 2. Reglas del repositorio que aplican a todo el plan

1. Trabajar solo en `app/`, salvo D4 (`rust/crates/*/Cargo.toml`). La rama es la que indique el coordinador: `estudio/paridad-python-rust-20261119`, o una rama de agente `estudio/agente-<letra>-<tema>-<fecha>`.
2. Solo datos sintéticos en pruebas y fixtures. Nada de HTML, XLS, PDF ni identidades reales.
3. RUS y SATURNO quedan en solo lectura. La extensión no gana comandos de escritura y `escritura_rus` sigue en `false`.
4. Si cambia la extensión Integral, se sube su versión en `app/src/descargador/extension_integral/manifest.json` y en la
   prueba `extension.rs::integral_incluye_extension_propia_y_manifest_actualizado`. El usuario la actualiza con
   «Instalar extensión…» y «Recargar» en Chrome, sin reinstalar Flow.
5. Pruebas mientras se trabaja: `tools/probar_app.sh rapido <filtro>`. Antes de publicar, una vez: `tools/probar_app.sh todo`.
6. Al cerrar, en el mismo commit:
   - Actualizar `docs/migracion_python_rust/ESTADO.md`.
   - Agregar una entrada de 10 líneas como máximo en `REGISTRO_IMPLEMENTACION.md`.
   - Si es una rama de agente: no tocar esos archivos y entregar un informe `AGENTE_<letra>_<fecha>.md` con firma.
7. Un encargo pasa a `HECHO` solo con CI en verde y una prueba que afirme sus conteos. `ACEPTADO` lo declara el usuario tras usarlo en SITFA real.

---

## 3. Orden y dependencias

```
Paso 0 (preparación)
  │
  ├─► Bloque D1 (versión única) ─► Bloque A4 (códigos de error) ─┐
  │                                                              │
  ├─► Bloque A (A1 prueba roja → A2 turno → A3 reintento → A5 escalonado → A6 latencia → A7 PDF en paralelo)
  │                                                              │
  ├─► Bloque B (Lite con ambas extensiones; requiere D1) ────────┤
  │                                                              ▼
  ├─► Bloque C1 («Solo documentos Lite»; requiere B y, para varias pestañas, A)
  ├─► Bloque C2 («Leer bitácoras»; independiente)
  ├─► Bloque C3 («Reutilizar bitácoras»; independiente)
  └─► Bloque D2–D5 (saneamiento; independiente)
        │
        ▼
Paso final (verificación integral, documentación, entrega)
```

D1 va antes que A4 y que B. A4 obliga a subir la versión de la extensión y B amplía su validación; con las listas de
versiones fijas de hoy, cualquiera de los dos rompería la conexión.

---

## 4. Paso 0 · Preparación

0.1. Leer `AGENTS.md`, `docs/migracion_python_rust/ESTADO.md`, `PLAN.md` y los dos informes base.

0.2. Ejecutar `tools/probar_app.sh rapido descargador` y anotar el conteo de pruebas en verde como línea base.

0.3. Pedir al usuario una comprobación manual en SITFA real, que no requiere datos:
   - Abrir Seguimiento en dos pestañas con la misma sesión.
   - Consultar algo con registros en cada una.
   - Comparar **solo el prefijo** del enlace del Excel (`/sitfa/reportes/<prefijo>_<plantilla>.xls`).

   Anotar en el informe si el prefijo coincide (archivo por usuario) o difiere (por sesión). El plan se ejecuta igual;
   el dato confirma la causa raíz.

0.4. Registrar en `PLAN.md` las decisiones del usuario del 01-dic-2026, en la sección de decisiones y con fecha:
   - Reutilización con ventana configurable de 6/12/24/48 h, sin «mismo día». Revierte la regla de «lecturas frescas».
   - Un paquete sin bitácoras sirve al Asistente con aviso.
   - Lite acepta ambas extensiones.
   - `rust/` no se toca, salvo alinear versiones.

---

## 5. Bloque D1 · Una sola fuente para la versión de la extensión (H5, O4)

**Problema.** Hay listas fijas de versiones en `descargador.rs:150` y `:165-166` (2.10.0, 2.11.0, 2.11.1),
`bitacoras.rs:400` e `historia.rs:317-320`. `pagina.js:38` declara `flow_rust_version:'2.11.1'`, pero el manifiesto
es 2.11.3. El mensaje de error pide «2.11.1» o «1.2.0».

D1.1. **Extensión.** En `conexion.js`, en la respuesta de `capabilities` (contexto de extensión, donde hoy se agrega
`documento_piloto`, cerca de la línea 159):
   - Agregar `version_manifiesto: chrome.runtime.getManifest().version`.
   - Mantener `version: "2.9.0"` (contrato base) y `flow_rust_version`, pero que `flow_rust_version` tome el mismo valor
     que `version_manifiesto`.
   - Subir el manifiesto (por ejemplo, a `2.12.0`) y actualizar la prueba de `extension.rs`.

D1.2. **Rust, utilidad común.** En `app/src/descargador.rs`, crear:
   - `fn version_semver(texto: &str) -> Option<(u32, u32, u32)>`.
   - `fn version_flow(capacidades: &Value) -> Option<(u32,u32,u32)>`, que lee `version_manifiesto` o, si no está,
     `flow_rust_version`.

D1.3. **Reemplazar las listas fijas** por comparaciones de rango:
   - `descargador.rs:150` (Modo Rápido): `>= 2.11.0` con `flow_rust_rapido == 2`, o `== 2.10.0` con `flow_rust_rapido == 1`.
   - `descargador.rs:166` (`compuesto`): `version_flow >= 2.11.0`.
   - `bitacoras.rs:400` (`propia`) e `historia.rs:317-320`: la misma utilidad. Conservar como texto de registro la versión real recibida.

D1.4. **Mensaje de error** de `comprobar_extension` (`descargador.rs:192`): usar `extension::version(edicion)`, la
versión incluida en el ejecutable, en lugar del literal. En Lite el texto queda «Carga en Chrome la extensión Flow Lite
1.2.0 o la Integral X.Y.Z…» (coordina con B).

D1.5. **Pruebas.**
   - Capacidades con `version_manifiesto` 2.11.3, 2.12.0 y 3.0.0 → aceptadas, con Rápido y `search_and_download` activos.
   - 2.10.0 → aceptada, con Rápido 1 y sin `search_and_download`.
   - 2.9.0 sin `flow_rust_version` → aceptada sin Rápido (paridad Python).
   - 2.8.0 → rechazada.
   - El mensaje contiene la versión de `extension::version(Integral)`.
   - Ajustar las pruebas existentes de `bitacoras.rs:1550-1582` para que no dependan de la lista fija.

---

## 6. Bloque A · Multipestaña correcto y en paralelo (H1–H4, H9; O1–O3)

### A1 · Prueba roja que reproduce el choque (H2)

A1.1. En `app/src/descargador/sitfa_ficticio.rs` (ya es `#[cfg(test)]`), agregar al simulador un **almacén compartido**
`Arc<Mutex<BTreeMap<plantilla, Vec<u8>>>>` que represente `/sitfa/reportes/<usuario>_<plantilla>.xls`:
   - El `POST` de búsqueda (`search` y la primera mitad de `search_and_download`) escribe ahí el XLS de **esa** consulta.
   - El `GET` (`download` y la segunda mitad de `search_and_download`) lee lo que haya en ese momento.
   - Exponer un constructor que reciba el almacén para que varias instancias lo compartan. El actual sigue funcionando
     con un almacén propio, para no alterar las demás pruebas.

A1.2. Agregar una **barrera de prueba** opcional entre el `POST` y el `GET` (`std::sync::Barrier` o un canal) que fuerce
la intercalación: la pestaña 1 hace su `POST`, la pestaña 2 hace el suyo y recién entonces la pestaña 1 hace su `GET`.

A1.3. En `multiventana.rs::pruebas`, crear `cuatro_pestanas_una_plantilla_no_cruzan_xls`:
   - 4 `Ficticio` que comparten el almacén.
   - Un plan de 17 consultas de Seguimiento con la misma pestaña y modalidad (una plantilla). Al menos 6 con registros,
     con RIT ficticios distintos por tribunal.
   - Ejecutar `ejecutar_preparado` con `repartir(&plan, 4)`.
   - **Resultado esperado hoy:** `Err` con «no coinciden». Dejar la prueba escrita y comprobar que falla antes de A2.

A1.4. Agregar la misma prueba para `piloto.rs` (flujo `PILOTO_LISTADOS`), porque tiene su propio `repartir` y sus hilos (`piloto.rs:52` y `:242`).

### A2 · Turno por plantilla alrededor de búsqueda→Excel (H1, O1, O2)

A2.1. En `lote.rs`, crear el tipo de turnos:
```rust
pub struct Turnos(Mutex<BTreeMap<String, Arc<Mutex<()>>>>);
impl Turnos { pub fn de(&self, plantilla: &str) -> Arc<Mutex<()>> { /* crea o devuelve */ } }
```

A2.2. Extender el trait `Conexion` (`lote.rs:34`) con un método con implementación por omisión, que no altera
`Puente` ni los simuladores existentes:
```rust
/// Turno compartido entre pestañas para el tramo búsqueda→Excel. `None`: una sola pestaña, sin turno.
fn turnos(&self) -> Option<&Turnos> { None }
```

A2.3. En `multiventana.rs` crear `struct ConTurno<'a> { interior: &'a (dyn lote::Conexion + Sync), turnos: &'a Turnos }`:
   - Implementa `Conexion` delegando todo en `interior` y devolviendo `Some(turnos)`.
   - En `correr_fases` (`multiventana.rs:252`), crear **un** `Turnos` por ejecución y pasar a `lote::ejecutar` un
     `ConTurno` por canal, en lugar de `canal.0`.
   - Hacer lo mismo en `piloto.rs` (donde lanza los hilos, `:242-250`).

A2.4. En `lote.rs`, tomar el turno **exactamente** alrededor del tramo que toca el archivo compartido:
   - **Página 1** (`lote.rs:1249-1262`): antes de `lote.pedir("search_and_download", …)` o de `lote.pedir("search", …)`,
     tomar el guardián con la clave `consulta.plantilla.unwrap_or("*")`.
     - Con `search_and_download`: soltarlo al recibir la respuesta. El XLS ya viene en ella.
     - Con `search` + `download` (extensión sin `search_and_download`): mantenerlo hasta recibir el XLS de la página 1.
       Revisar el camino de `lote.rs:585`, donde se pide `download` de la primera página.
   - **Páginas 2 y siguientes** (`fn paginas`, `lote.rs:658`; llamadas en `:746`, `:760`, `:844`, `:852`): por cada
     página, tomar el guardián antes de la búsqueda de esa página y soltarlo al recibir sus bytes XLS.
   - **Nunca** mantener el guardián durante la pausa, el cotejo (`Verificador::verificar`), la escritura de archivos ni
     la evidencia PDF ya capturada.
   - Usar un guardián con alcance de bloque (`let _turno = …lock()`) para que se suelte también en caso de error.

A2.5. Con la prueba A1.3 (y A1.4) se debe obtener **VALIDADA 17/17**.

A2.6. Agregar a la prueba la comprobación de paralelismo (O2): el simulador registra `(pestaña, inicio, fin)` del tramo
en turno y de la pausa. Afirmar:
   - Que nunca se solapan dos tramos en turno de la misma plantilla.
   - Que sí se solapan pausas o cotejos de pestañas distintas.

A2.7. Prueba con **dos plantillas** (Espera y Cumplimiento): las dos plantillas avanzan a la vez (hay solapamiento
entre plantillas distintas).

### A3 · Reintento acotado si el Excel no coincide (defensa en profundidad)

A3.1. En `xls.rs`, sustituir el texto repetido de `:627` y `:637` por una constante pública
`pub const XLS_NO_COINCIDE: &str = "Los registros XLS no coinciden con la pagina HTML (puede ser un XLS anterior o de toda la consulta).";`
y usarla en ambos lugares y en `sitfa_ficticio.rs:896`.

A3.2. En `lote.rs`, cuando la verificación de una página devuelva exactamente `XLS_NO_COINCIDE` **y** `conexion.turnos().is_some()`:
   - Repetir **una vez** la búsqueda y la descarga de esa página bajo el mismo turno, sin soltarlo entre la repetición y
     la recepción del XLS, y volver a verificar.
   - Si vuelve a fallar, conservar el error actual.
   - Registrar en el `verificacion` de esa consulta `reintentos_xls: 1`.

A3.3. Prueba: el simulador entrega una vez un XLS ajeno (inyección controlada) → la consulta queda VALIDADA con
`reintentos_xls == 1`. Con una sola pestaña no hay reintento y el error se mantiene: la prueba lo afirma.

### A4 · Códigos de error con causa (H3, O3) · requiere D1

A4.1. En `extension_integral/pagina.js`, reemplazar los `throw new Error("sesion"|"estructura"|"ocupado")` de los
comandos `lock`, `search`, `search_and_download` y `download` por códigos cerrados:

| Situación | Código |
|---|---|
| `POST` con estado distinto de 200 o cuerpo vacío | `SITFA_HTTP` |
| `GET` del XLS con estado distinto de 200 o cuerpo vacío | `XLS_HTTP` |
| `lock` con `__sitfaRun` ya presente | `SITFA_BUSY` |
| Tipo de contenido o estructura inesperados, URL de reporte inválida | `SITFA_STRUCTURE` |
| `AbortSignal.timeout` | `SITFA_TIMEOUT` (distinguir `error.name === "TimeoutError"`) |

   Devolverlos con el mismo mecanismo que `__sitfaError` (`pagina.js:804-808`).

A4.2. En `conexion.js`, agregar los cinco códigos a `messages` (`:4-48`) con su texto, para que `safeCode` (`:53`) no los
convierta en `SITFA_TASK`.

A4.3. En `puente.rs::mensaje_error` (`:567`), agregar un texto propio por código. Por ejemplo, `XLS_HTTP`: «SITFA
devolvió el Excel vacío o con error. Si usas varias pestañas, otra pudo estar generando el mismo listado; se reintentará.»
Agregar también `SITFA_TASK` con un texto propio, en lugar de caer en el genérico.

A4.4. En `lote.rs`, cuando una consulta termina INCOMPLETA por un error de la extensión, escribir en su `verificacion NNN.json`:
   - `"motivo": "<código>"`.
   - `"mensaje": "<texto de mensaje_error>"`.

   Revisar dónde se escribe hoy el `verificacion` de una INCOMPLETA (unos 640 bytes, sin motivo) y agregar ambos campos.

A4.5. Pruebas:
   - Por cada código, `mensaje_error` devuelve su texto propio.
   - Una consulta simulada con `XLS_HTTP` produce un `verificacion` con `motivo == "XLS_HTTP"`.
   - Prueba estática: `conexion.js` contiene los cinco códigos (ver el patrón de `extension.rs:192`).

A4.6. Subir la versión de la extensión (sigue de D1.1; si D1 ya la subió y no se publicó, basta una sola subida).

### A5 · Inicio escalonado de las pestañas

A5.1. En `multiventana.rs::correr_fases` y en `piloto.rs`, antes de `lote::ejecutar` en el hilo `i`, dormir
`i × ESCALON` con `const ESCALON: Duration = Duration::from_millis(300)`, respetando `cancelar` (usar el patrón de
`lote::pausa`).

A5.2. Prueba: con el simulador que registra marcas de tiempo, el primer `POST` de la pestaña `i` ocurre al menos `i × 300 ms` después del de la pestaña 1.

### A6 · Medición de latencia (H4)

A6.1. En `lote.rs`, guardar por cada archivo de `verificacion` los campos `latencia_busqueda_ms` (hoy `latencia_p1`,
`:1256`, y su equivalente por página en `paginas`) y `espera_turno_ms` (tiempo esperando el guardián de A2).

A6.2. En `multiventana.rs::ejecutar_preparado`, sumar en `resumen.json` un bloque
`"medidas": {"latencia_busqueda_ms_total", "espera_turno_ms_total", "pestanas"}`.

A6.3. Prueba: los campos existen y son numéricos en una ejecución simulada de 4 pestañas.

### A7 · Multipestaña con PDF de consultas vacías (H9)

**Contexto.** Hoy el reparto en pestañas se desactiva si está marcado el PDF de vacías:
`lote.rs:1127` exige `!opciones.evidencia`. El objetivo es habilitarlo.

A7.1. El `POST` que hace `evidence_open` (`pagina.js:188`) también reescribe el archivo del servidor: va **dentro** del
turno de A2, con la misma plantilla. La captura y la generación del PDF quedan **fuera**.

A7.2. La captura exige que la pestaña sea visible (`conexion.js`, `evidence_capture`). Antes de habilitarla en
paralelo, comprobar en Chrome si `captureVisibleTab` funciona con pestañas de una misma ventana que no están al frente:
   - **Si no funciona:** encolar las capturas en un único turno global de captura (`Turnos::de("__captura__")`) y que
     `conexion.js` active la pestaña antes de capturar. Esto ya ocurre en `evidence_capture`; verificar que se tolere la
     activación alternada entre pestañas.
   - **Si funciona:** solo el turno de A7.1.

A7.3. Quitar `!opciones.evidencia` de la condición de `lote.rs:1127` solo cuando A7.1 y A7.2 estén probados.

A7.4. Prueba: plan con consultas vacías y PDF activado en 4 pestañas → todos los PDF generados, sin capturas
superpuestas (el simulador registra los intervalos de captura).

---

## 7. Bloque B · Lite con ambas extensiones (H6, O5) · requiere D1

B1. **Comparar los protocolos antes de tocar código.**
   - Leer el `prepare` de `descargador_lite/extension/pagina.js:356` y el de `extension_integral/pagina.js:371`.
   - Lite envía `selection.start/end` (`lote.rs:338-345`: `seleccion_edicion` no los anula en Lite) y además `dates`.
   - Confirmar que el `prepare` de Integral produce los mismos `pairs` con esa entrada. Si Integral rechaza o interpreta
     distinto `start`/`end` en Seguimiento, Litigantes o Calendarios, **no cambiar Integral**: anular esos campos en
     Rust cuando Lite use la extensión Integral (ver B3.2).
   - Revisar lo mismo para `catalog`, `lock` (Lite no envía `flow_scope`), `evidence_open`/`evidence_show`/`evidence_capture`
     y `navigate`.
   - Dejar la tabla comando por comando en el informe de cierre.

B2. **Validación de capacidades** (`descargador.rs::comprobar_extension`, `:160-193`). Para `Edicion::Lite`, aceptar
también la extensión Integral:
   - Caso A (Lite propia): reglas actuales, sin cambios.
   - Caso B (Integral): `tipo == "CSMP_RUS_CAPACIDADES"`, `escritura_rus == false`, `version_flow >= 2.11.0` (D1) y un
     **subconjunto** de protocolos: los que Lite necesita (`search_and_download` si se usa). No exigir igualdad exacta
     del objeto `protocolos`.
   - Devolver qué extensión se detectó (por ejemplo, `enum ExtensionDetectada { Lite, Integral }`) y guardarlo en `Puente`
     para B3.
   - En `registrar_capacidades` (`:138`), con Lite y la extensión Integral, no habilitar lecturas
     (`habilitar_lecturas(false)`, igual que hoy en Lite) y sí habilitar `search_and_download`.

B3. **Ajustes de comandos** solo si B1 detectó diferencias:
   - B3.1. Implementarlos en Rust (`lote.rs`, en la preparación del `payload` de `prepare`), condicionados a «Lite con
     extensión Integral».
   - B3.2. Por ejemplo: si Integral no admite `start`/`end` en `selection` fuera de Carga, usar para ese caso la misma
     rama que Integral en `seleccion_edicion` (anular `start`/`end`) y mantener `dates`.

B4. **Interfaz** (`descargador_ui.rs` y el instalador de la extensión):
   - Cambiar el texto de error de Lite a «Carga en Chrome la extensión Flow Lite 1.2.0 o la Integral X.Y.Z…» (D1.4).
   - En la edición Lite, «Instalar extensión…» sigue instalando la Lite y agrega la nota «Si ya usas la extensión
     Integral, también sirve».
   - Revisar los textos fijos de la interfaz que dicen «Conecta la extensión Integral» (por ejemplo, `descargador_ui.rs:814`)
     para que sigan siendo correctos en cada edición.

B5. **No modificar** `descargador_lite/extension/*`.

B6. **Pruebas.**
   - B6.1. `comprobar_extension(Lite, caps)` acepta las capacidades Lite 1.1.0/1.2.0 y las Integral 2.11.3/2.12.0.
     Rechaza las Integral 2.9.0 sin `flow_rust_version` y cualquier `escritura_rus: true`.
   - B6.2. **Paridad de salida.** Con el mismo plan Lite (Seguimiento, con vacías y con varias páginas), ejecutar
     `lote::ejecutar(Edicion::Lite, …)` contra un simulador que anuncia capacidades **Lite** y contra otro que anuncia
     **Integral**. Afirmar iguales:
     - La lista de nombres de archivo (incluidos `… - SIN REGISTROS.pdf` y `… - p1 de N.xls`).
     - Las huellas de los XLS.
     - Los conteos de `resumen.json` (`version: "lite-1"`, `consultas_completadas`, `estado`).
   - B6.3. Prueba de interfaz (flujo): en Lite, con un puente que anuncia Integral, el botón de descarga queda habilitado.

---

## 8. Bloque C · Opciones de la versión Integral

### C1 · «Solo documentos Lite» (O6) · requiere B; en varias pestañas, también A

C1.1. **Modelo.** Agregar a las preferencias o al estado del Descargador Integral un `formato_lite: bool` (desactivado
por omisión), persistido igual que las demás preferencias de la vista (`preferencias.rs`).

C1.2. **Interfaz** (`descargador_ui.rs`, junto a «Descargar lote», `:1152`, y en «1. Conexión y Alcance»):
   - Casilla «Solo documentos Lite (XLS por consulta y PDF de vacías, con los nombres de Lite)».
   - Si la selección contiene una pantalla no disponible en Lite (`Pantalla::LITE`, por ejemplo Carga) o una opción que
     Lite no admite, la casilla queda deshabilitada con la explicación en el tooltip.

C1.3. **Ejecución en una pestaña.** Con `formato_lite`:
   - Construir el plan con `catalogo.planificar(Edicion::Lite, &seleccion)` (respeta el orden de pestañas de Lite,
     `descargador.rs:386-392`).
   - Verificar la conexión con `Puente::verificar(Edicion::Lite)`, que con B acepta la extensión Integral.
   - Llamar `lote::ejecutar(conexion, catalogo, Edicion::Lite, …)`. Esto produce nombres `unico(base, …)`,
     `" - SIN REGISTROS.pdf"` y un `resumen` `lite-1` (`lote.rs:1194`, `:1270-1297`).

C1.4. **Ejecución en varias pestañas.** Hoy `lote::ejecutar` solo reparte si `integral` (`lote.rs:1127`), y
`multiventana` fija `Edicion::Integral` en `correr_fases` (`:294`) y en `ejecutar_preparado` (`:364`, `:408`):
   - C1.4.1. Usar `solicitud.edicion` en esos tres lugares.
   - C1.4.2. Generalizar el armado final de `ejecutar_preparado` para Lite:
     - Archivos con los **nombres de Lite**, sin prefijo de índice. `incorporar` y `flujo_csmp::copiar_original` hoy
       anteponen el índice: agregar un modo que conserve el nombre original y resuelva colisiones con el mismo criterio
       que `unico`.
     - `resumen.json` con el esquema Lite (`version: "lite-1"`, campos de `lote.rs:1190-1200`).
     - Avisos y PDF en el orden del plan.
   - C1.4.3. Cambiar la condición de `lote.rs:1127` a `(integral || reparto_lite_habilitado) && …`. El reparto Lite se
     habilita solo cuando la conexión es Integral con varias pestañas.

C1.5. **Pruebas.**
   - C1.5.1. Una pestaña: misma salida que B6.2.
   - C1.5.2. Cuatro pestañas con el almacén compartido de A1: la salida (nombres, huellas y conteos de `resumen` Lite)
     es **igual** a la de una pestaña con el mismo plan.

### C2 · Casilla «Leer bitácoras» (O7)

C2.1. **Opciones** (`flujo_paquete.rs:50-125`): agregar `pub bitacoras: bool` (por omisión `true`):
   - En `a_json`, escribir `"bitacoras"`.
   - En `desde_json`, leer `"bitacoras"` y usar `true` si falta, para que los controles antiguos de «Retomar paquete…»
     sigan leyendo bitácoras.

C2.2. **Interfaz** (`descargador_ui.rs:782-802`, sección «Bitácoras y paquete»):
   - Agregar al inicio la casilla «Leer bitácoras» (marcada por omisión).
   - Desmarcada, deshabilitar «Calendario de informes», «Historia de la causa», «Historia en el paquete», «Ingreso
     Histórico» y «Meses de bitácora», con el tooltip «Requieren leer bitácoras».
   - Pasar el valor a `flujo_paquete::Opciones` donde se construye hoy (cerca de `descargador_ui.rs:705`).

C2.3. **Flujo** (`flujo_paquete.rs:980-1060`). Si `!op.bitacoras`:
   - No llamar `fase(…, "bitacoras", …)` ni `bitacoras::ejecutar_con_avance` / `bitacoras_repartidas`.
   - Registrar en el control:
     - `estado["fases"]["bitacoras"] = {"estado": "OMITIDA_POR_USUARIO"}`.
     - `anotar(&mut estado, "bitácoras omitidas por el usuario")`.
   - Dejar `alcance_ingresos.bitacoras_aplicado` en `null`.
   - Construir un `diarios` vacío explícito, que la fase paquete reconozca como omitido:
     `{"estado": "OMITIDA_POR_USUARIO", "leidas": 0, "fallidas": 0, "consultas_fallidas": 0}`, sin carpeta.
   - Revisar **todo** el código posterior que usa `diarios`, `carpetas_bit`, `historicos`, `historia` y `calendarios`
     (a partir de `flujo_paquete.rs:1048`) y la función que arma el ZIP o manifiesto `CSMP_CAPTURE` (`paquete.rs`), para
     que acepten la ausencia de carpeta de bitácoras sin error y sin avisos de «incompleto».

C2.4. **Manifiesto del paquete** (`paquete.rs`): con bitácoras omitidas, el manifiesto `CSMP_CAPTURE` lleva
`"bitacoras": {"estado": "OMITIDA_POR_USUARIO"}`. Las tablas `bitacoras`, `calendarios` e `historia_tramites` no se
incluyen o quedan vacías con esa marca.
   - Si el esquema (`contracts/csmp_capture_v1`) no admite el campo, subir la **versión menor** del esquema (siguiente a
     `VERSION_EXTENDIDA = "1.2.0"`, `paquete.rs:16`), con su fixture sintético y la lectura compatible de las versiones
     anteriores.

C2.5. **Asistente** (`app/src/captura.rs` y el motor que consume la captura):
   - Al abrir un paquete con `bitacoras.estado == "OMITIDA_POR_USUARIO"`, mostrar el aviso «Paquete sin bitácoras
     (omitidas al descargar)».
   - Ubicar **cada** regla que deduce algo de la ausencia de entradas de bitácora (por ejemplo, «sin movimientos»,
     «sin oficio», plazos) y hacer que, con esa marca, informe «sin dato de bitácora» en vez de concluir.
   - Dejar la lista de reglas tocadas en el informe de cierre. **No** cambiar umbrales ni textos tradicionales
     (`textos_base.json`).

C2.6. **Pruebas.**
   - Paquete simulado con `bitacoras: false` → control con `OMITIDA_POR_USUARIO`, manifiesto con la marca y sin tablas
     de bitácora, y la prueba afirma que no hubo ninguna llamada de lectura de bitácoras al simulador.
   - El Asistente, al abrirlo, emite el aviso, y al menos una regla dependiente de bitácoras devuelve «sin dato» en vez
     de su conclusión habitual.
   - Un control antiguo sin el campo `bitacoras` se retoma leyendo bitácoras.

### C3 · Casilla «Reutilizar bitácoras ya leídas» con ventana configurable (O8)

C3.1. **Parámetro de ventana.** En `bitacoras.rs`:
   - Reemplazar el uso de `REUTILIZAR_HORAS` (`:59`) por `opciones.reutilizar_horas: u32` en `bitacoras::Opciones` (`:30-50`).
   - Conservar la constante como valor por omisión (12).

C3.2. **Quitar «mismo día».** En `lecturas_reutilizables` (`:833-866`):
   - Recibir `horas: u32`.
   - Eliminar `mismo_dia` (`:856`) de la condición de `:857`.
   - Mantener los demás filtros: `estado == "LEIDA"`, `estructura_reutilizable`, `clave` no vacía, edad no negativa,
     edad ≤ `horas`, y la lectura más reciente gana.
   - Mantener la verificación de huella al copiar (`instantanea`, `:869`).
   - Actualizar el comentario de la función.

C3.3. **Opciones del flujo** (`flujo_paquete.rs`):
   - Agregar `reutilizar_horas: u32` (12 por omisión, valores admitidos 6/12/24/48).
   - Dejar de forzar `reutilizar: false` (`:115`): leer `reutilizar` y `reutilizar_horas` del control (por omisión
     `false` y 12), validar el conjunto admitido y escribirlos en `a_json`.

C3.4. **Conexión con producción.** Donde hoy se pasa `reutilizar_base: None` (`flujo_paquete.rs:524` y `:1017`,
`descargador_ui.rs:705`, y la construcción de opciones dentro de `bitacoras_repartidas`, cerca de `flujo_paquete.rs:682`):
   - Pasar `reutilizar_base: op.reutilizar.then(|| <carpeta destino raíz del usuario>)` y `reutilizar_horas: op.reutilizar_horas`.
   - La carpeta raíz es la misma que recibe `carpetas_previas(base, actual)` (`bitacoras.rs:795`), que recorre los lotes
     y sus `respaldo/`.
   - Comprobar que `bitacoras::ejecutar_con_avance` sigue llamando `carpetas_previas` y `lecturas_reutilizables` cuando
     `reutilizar_base` es `Some`. La prueba de `bitacoras.rs:1593-1613` muestra que el camino existe.
   - Al **retomar** un paquete, la reutilización del propio lote (`reutilizar_retomada`) tiene prioridad sobre la de
     otros lotes.

C3.5. **Registro en el resultado.** En el manifiesto del lote de bitácoras y en el resumen del paquete:
   - `"reutilizacion": {"activada": true, "ventana_horas": h, "reutilizadas": n, "leidas_ahora": m}`.
   - Cada registro reutilizado conserva `reutilizada: true` y agrega `reutilizada_de` (carpeta relativa del lote de
     origen) y su `capturada` original.
   - El texto de cierre muestra «N reutilizadas, M leídas ahora (ventana X h)».

C3.6. **Interfaz** (`descargador_ui.rs:784-802`):
   - Reemplazar el texto «Cada lote realiza lecturas frescas…» (`:786`).
   - Agregar la casilla «Reutilizar bitácoras ya leídas» (desmarcada por omisión) y, a su lado, un `ComboBox` «hasta» con
     6 / 12 / 24 / 48 h (12 por omisión).
   - Deshabilitar ambos si «Leer bitácoras» (C2) está desmarcada.

C3.7. **Pruebas.**
   - Límites de ventana: para cada valor (6, 12, 24, 48), una lectura con edad = ventana − 1 min se reutiliza y una con
     edad = ventana + 1 min no.
   - Una lectura de **ayer** dentro de la ventana de 24 h se reutiliza (comprueba que se quitó «mismo día»).
   - Una lectura con huella alterada en disco no se reutiliza y se lee de nuevo.
   - Paquete completo simulado con `reutilizar: true` → el resumen informa `reutilizadas` y `leidas_ahora` con los
     conteos esperados, y el simulador **no** recibe lecturas para las reutilizadas.
   - Reactivar en el camino de producción el escenario `reutilizar_de_otro_lote`, hoy omitido en la prueba de `bitacoras.rs:1626`.
   - Control antiguo sin los campos → `reutilizar: false` y 12 h.

---

## 9. Bloque D2–D5 · Saneamiento (O9)

D2. **Renombrado seguro y con reintentos.**
   - D2.1. Crear en `app/src/util.rs` `pub fn mover_sin_reemplazar(origen, destino) -> Result<(), String>`:
     - Intentar `std::fs::hard_link(origen, destino)`, que falla si `destino` existe, y luego borrar `origen`. Reintentar
       hasta 5 veces con 30 ms ante los errores de sistema 5, 32 y 33, como en `guardar_atomico`, `util.rs:549-564`.
     - Si el enlace duro no es posible (otro volumen), copiar con `OpenOptions::new().create_new(true)` y luego borrar el origen.
   - D2.2. Usarla en `copia_excel.rs:636` en lugar de `std::fs::rename`. Si el destino apareció mientras Excel trabajaba,
     devolver «El archivo de destino ya existe; vuelve a guardar.» sin sobrescribir.
   - D2.3. En `actualizacion.rs:469-473`, reemplazar los `let _ = rename(…)` por reintentos. Si fallan, devolver un aviso
     no bloqueante, que la interfaz muestra, en lugar de descartarlo.
   - D2.4. Pruebas:
     - Destino creado entre la comprobación y el movimiento → error y destino intacto.
     - Un archivado que falla produce el aviso.

D3. **Errores explícitos en lugar de `unwrap`** en `descargador/lecturas.rs:501`, `:605` y `:606`, y `meta4.rs:485`:
   - Usar `ok_or("ESCRITOS_NO_VERIFICADA")`, `ok_or("HISTORICO_NO_VERIFICADA")` y un error de modalidad desconocida,
     respectivamente.
   - Agregar `#![warn(clippy::unwrap_used)]` solo en esos dos módulos.
   - Pruebas: una tabla sintética sin una de las cabeceras devuelve el código de error, sin pánico.

D4. **Alinear versiones de dependencias** en `rust/crates/flow-meta4/Cargo.toml` y `rust/crates/flow-anonimo/Cargo.toml`:
   - `rust_xlsxwriter = "0.103"`, `quick-xml = "0.42"` y `getrandom = "0.4"`, si la API lo permite. Si una subida exige
     cambios de código, dejarla fuera y anotarla.
   - Actualizar `rust/Cargo.lock` y `app/Cargo.lock`.
   - Verificación: los pasos de CI que prueban `rust/` (`flow-rust-local.yml:98` y `:233`) y `app/` en verde.

D5. **Detalles menores.**
   - D5.1. `personalizar.rs:443-444`: pasar las regex a `LazyLock`.
   - D5.2. `actualizacion.rs:490`: derivar el nombre temporal de `actual.file_name()`, como hace `anterior_de` (`:396`).
   - D5.3. Antes de `actualizacion::reiniciar`, guardar la configuración y detener el puente local (en `ui.rs`, donde se
     invoca el reinicio).
   - D5.4. `README.md:27` y `ESTADO.md`: versión vigente de la extensión y número de pestañas (4).

---

## 10. Paso final · Verificación integral y entrega

F1. `tools/probar_app.sh todo` una vez, en verde. Filtrar la salida (`test result`, `FAILED`, `panicked`) para el informe.

F2. Correr solo los verificadores estáticos afectados:
   - `inventario_escrituras` (D2 toca escrituras).
   - `verificar_solo_lectura` (A4 y B tocan la extensión).
   - `check_real_ids`, si se agregaron fixtures.

F3. Comprobar la CI de la rama en verde, incluidos los pasos de `rust/` (D4) y la entrega del `.exe` con `SHA256.txt`.

F4. **Documentación de cierre**, en el mismo commit, o en el informe de agente si es rama de agente:
   - `ESTADO.md`: qué quedó en `HECHO` por objetivo O1–O9, la versión nueva de la extensión y las instrucciones para el
     usuario («Instalar extensión…» y «Recargar»).
   - `REGISTRO_IMPLEMENTACION.md`: una entrada de 10 líneas como máximo.
   - `PLAN.md`: las decisiones del paso 0.4.
   - Informe de cierre con:
     - La tabla de compatibilidad de comandos de B1.
     - La lista de reglas del Asistente tocadas en C2.5.
     - El resultado de la comprobación 0.3 (prefijo del XLS).
     - Lo que haya quedado `BLOQUEADO`, con su motivo.

F5. **Lista de comprobación para el usuario en SITFA real.** La firma el usuario; no la marca el programador:
   1. Lote de 17 tribunales × Espera × Residencia en **4 pestañas** → VALIDADA 17/17; comparar el tiempo con el de 1 pestaña.
   2. El mismo lote con «PDF de las consultas sin registros» en 4 pestañas (si A7 quedó habilitado).
   3. Descargador **Lite** conectado con la extensión **Integral** → descarga correcta.
   4. Integral con «Solo documentos Lite» en 4 pestañas → la carpeta tiene la misma forma que una descarga Lite.
   5. «Consultar y crear paquete» con «Leer bitácoras» desmarcada → el paquete se abre en el Asistente con el aviso.
   6. «Consultar y crear paquete» con «Reutilizar bitácoras» (12 h), justo después de otro paquete → informa N
      reutilizadas y termina antes que el primero.
   7. Forzar un error (cerrar sesión SITFA a mitad del lote) → el mensaje indica la causa concreta y el `verificacion`
      tiene `motivo`.
