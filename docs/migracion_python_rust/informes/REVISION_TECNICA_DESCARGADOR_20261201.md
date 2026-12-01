# Revisión técnica de Flow Rust: Descargador SITFA y contraste con el informe externo (01-dic-2026)

## Autoría

- Revisor: Claude (Claude Code, modelo Opus 5.5), a pedido del usuario.
- Copia revisada: carpeta local `waffle-estudio-paridad-python-rust-20261119` (no es un clon git; no hay commits de esta sesión).
- Código modificado: ninguno. Este informe y [DIAGNOSTICO_MULTIPESTANA_XLS_20261201.md](DIAGNOSTICO_MULTIPESTANA_XLS_20261201.md) son documentación.
- Datos: solo rutas de código, estados, conteos y horas. Sin nombres, RUT ni RIT.

---

## 0. Resumen para el revisor

1. **Falla crítica nueva (H1).** Con varias pestañas, SITFA guarda el Excel en **un solo archivo por usuario y plantilla**
   (`/sitfa/reportes/<usuario>_<plantilla>.xls`). Las pestañas se pisan ese archivo. Es la causa de las descargas
   «incompletas» del 01-dic. Se puede mantener la descarga en 4 pestañas turnando solo el tramo búsqueda→Excel.
2. **El informe externo acierta en la forma, pero sobredimensiona el riesgo.** De 18 afirmaciones verificadas:
   - 7 se confirman.
   - 5 son parcialmente ciertas o de bajo impacto.
   - 6 no se sostienen (por ejemplo, `sitfa_ficticio.rs` ya está bajo `#[cfg(test)]`, la CI sí usa `rust/` y sí corre las
     pruebas `#[ignore]`).
   - Tres de sus recomendaciones **contradicen `AGENTS.md`**: dividir `ui.rs`, mover los árboles Python congelados y
     borrar crates de `rust/`.
3. **Pedidos del usuario incorporados al plan:**
   - **B.** Lite funcionando con cualquier extensión.
   - **C1.** Integral con salida «solo documentos Lite».
   - **C2.** Interruptor «Leer bitácoras».
   - **C3.** Interruptor «Reutilizar bitácoras ya leídas».

   La reutilización (C3) **ya está programada** en `bitacoras.rs`, pero quedó desconectada en producción.

---

## 1. Alcance y método

- **Leído:** `app/src/descargador/{multiventana,lote,xls,puente,piloto,sitfa,flujo_paquete,bitacoras,extension}.rs`,
  `app/src/descargador.rs` y `app/src/descargador_ui.rs` (tramos).
- **Extensiones:** `extension_integral/{pagina,conexion}.js` y `descargador_lite/extension/*`.
- **CI y documentación:** `.github/workflows/flow-rust-local.yml`, `README.md` y `AGENTS.md`.
- **Revisado puntualmente:** los archivos que cita el informe externo.
- **Datos de ejecución:** los `verificacion *.json` de los lotes del 26-nov al 01-dic, solo campos de estado y hora.
- **No verificado:**
  - Ejecución en SITFA real.
  - Si el prefijo del XLS es por usuario o por sesión.
  - Compilación y pruebas (no se modificó código).

---

## 2. Opinión sobre el informe externo

Leyenda:
- ✅ confirmado.
- 🟡 parcial o de bajo impacto.
- ❌ no se sostiene.
- ⚠️ contradice `AGENTS.md`.

### 2.1 Estabilidad (`unwrap`/`expect`)

| Afirmación | Veredicto | Evidencia |
|---|---|---|
| «99 `unwrap` de alto riesgo» | 🟡 **Sobrestimado** | El escaneo es por texto y no mira las guardas previas. Ejemplos protegidos: `lecturas.rs:237` (tras `len()==1`, línea 234), `:487` y `:604` (tras `tablas.len()!=1`), `ui.rs:203` (tras `is_none()`, línea 199), `sincronizar.rs:578` (tras `find(...encabezado.is_some())`), `motor.rs:866` (tras `len()>1`) y `lecturas.rs:233` (el selector exige `id`). |
| `bitacoras.rs:530/531` paniquea con estado corrupto al retomar | ❌ | `s.estado` se construye en el código con `"consultas": []` (`bitacoras.rs:362-364`). Del lote anterior solo se copian claves validadas (`:336-342`). |
| `lecturas.rs:501, 605, 606` (`position().unwrap()`) | 🟡 **Revisar** | Son seguras solo si la tabla se eligió por la presencia de todas esas cabeceras. Conviene cambiarlas a `ok_or("..._NO_VERIFICADA")`: es barato y mantiene el contrato de error. |
| `demo.rs:13` falla el 29 de febrero | ❌ | Construye siempre el **1 de junio** (`from_ymd_opt(año - n, 6, 1)`). Parsear el año con `format` es solo estilo. |
| `meta4.rs:485` `modalidad(...).unwrap()` | 🟡 | Depende de que el plan solo traiga modalidades conocidas. Recomendable cambiarlo a error explícito. |
| Activar `clippy::unwrap_used` en todo el crate | 🟡 | Genera cientos de avisos en código protegido. Mejor aplicarlo solo a `descargador/lecturas.rs` y `meta4.rs`. |

### 2.2 Disco, concurrencia y actualización

| Afirmación | Veredicto | Evidencia / matiz |
|---|---|---|
| `copia_excel.rs:593/636`: hay una ventana entre la comprobación y el uso, y el renombrado se intenta una sola vez | ✅ **y más grave de lo dicho** | En Windows, `std::fs::rename` **reemplaza** un destino existente (MoveFileEx con REPLACE_EXISTING). Si el archivo aparece en esa ventana, se **sobrescribe** sin aviso. |
| `actualizacion.rs:469-473` archiva ignorando errores | ✅ 🟡 | Es cierto. El efecto práctico es menor: un `.exe` no archivado con la misma huella no se vuelve a ofrecer. Conviene registrar un aviso. |
| `intercambiar` usa un nombre fijo `flow_rust.exe.intercambio` | ✅ 🟡 | Es cierto e inocuo con el nombre de instalación habitual. Corregir por coherencia. |
| `reiniciar` provoca un «conflicto de puerto» | ❌ | El puente abre un puerto libre (`TcpListener::bind("127.0.0.1:0")`, `puente.rs:598`). Sí puede haber escritura simultánea de configuración: guardar antes de reiniciar. |
| 14 `thread::spawn` «explican» fallas de persistencia | ❌ **No demostrado** | `ESTADO.md` atribuye y corrige esa falla por otra vía. Unificar la cancelación es deseable, pero no es una corrección. |

### 2.3 Regex y OOXML

| Afirmación | Veredicto | Evidencia |
|---|---|---|
| `lote.rs:175` recompila regex | ❌ | Está dentro de `static REGLAS: LazyLock` (`lote.rs:171`). |
| `sitfa/filtro.rs:22` «dinámica, puede paniquear» | ❌ | Está dentro de un `LazyLock` y el patrón es constante y escapado. Un error ahí lo detectan las pruebas. |
| `personalizar.rs:443-444` recompila | ✅ 🟡 | Ocurre una vez por cada importación de ZIP. Impacto nulo; se puede cambiar a `LazyLock`. |
| `productos.rs` edita XML con regex | ✅ | El riesgo es real ante plantillas editadas en otra versión de Word. Migrar a `quick-xml` es trabajo medio y debe hacerse con la paridad golden. |

### 2.4 Versiones, pruebas y estructura

| Afirmación | Veredicto | Evidencia |
|---|---|---|
| Versiones de extensión desalineadas | ✅ **y con consecuencias** | Ver H5: además de `README.md` (2.10.0), el **mensaje al usuario pide 2.11.1** y `pagina.js` informa 2.11.1, mientras el manifiesto dice 2.11.3. |
| Las 10 pruebas `#[ignore]` pueden no correr | ❌ | La CI las corre con `--include-ignored` (`flow-rust-local.yml:194` y `:227`). Solo se omiten `exporta_mismo_lote_de_python` y `velocidad_20000`. |
| `sitfa_ficticio.rs` se compila en release | ❌ | `descargador.rs:30-31`: `#[cfg(test)] mod sitfa_ficticio;`. |
| 5 crates de `rust/` «muertos», retirar 18 000 LOC | ❌ ⚠️ | La CI prueba crates de `rust/` (`flow-rust-local.yml:98`) y `-p flow` (`:233`). `AGENTS.md` define `rust/` como fuente de lógica y evidencia. Requiere decisión del usuario y un inventario de oráculos. |
| Dependencias duplicadas | ✅ 🟡 | Ocurren entre `app/` y `rust/crates` (`rust_xlsxwriter` 0.102/0.103, `quick-xml` 0.41/0.42, `getrandom` 0.3/0.4). La mayoría de los 46 duplicados son transitivos de `eframe` por plataforma y no se pueden eliminar. Ganancia moderada. |
| Mover videos y PDF de `descargador_lite/docs` y deduplicar `flowkit.py` | ⚠️ | Son árboles Python **congelados** y verificados por `tools/verificar_referencia_python.py`. No tocar en esta rama. |
| Dividir `ui.rs`, `productos.rs` y `descargador_ui.rs` | ⚠️ / 🟡 | `AGENTS.md` pide conservar `ui.rs` como base de navegación. Dividir `productos.rs` y `descargador_ui.rs` es razonable, pero no es prioridad. |
| `util::ejecutar_ps_codificado` y helper de tribunal | ✅ 🟡 | Deduplicación sensata y de bajo riesgo. |

### 2.5 Adendum de funcionalidades

- **Útiles y alineadas:** «Doctor del entorno» con verificación de la versión de la extensión (resuelve H5), `schema_version` con migración, y aviso de desfase de extensión en la barra.
- **Valiosas, pero de otro tramo:** comparador entre corridas, verificación previa (pre-flight) y tablero de tendencias.
  Requieren decisiones de producto.
- **Precaución:** el «paquete de soporte anonimizado» debe pasar por `flow-anonimo` y por las reglas de `AGENTS.md`
  (sin HTML, Excel ni PDF reales).

---

## 3. Hallazgos nuevos

Severidad: **C** crítica (resultados incorrectos o pérdida de función), **A** alta, **M** media, **B** baja.

### H1 · C · El Excel compartido en el servidor rompe la descarga en varias pestañas

- **Causa.** SITFA publica el XLS en `/sitfa/reportes/<usuario>_<plantilla>.xls`. Una búsqueda (`POST`) reescribe ese
  archivo y el `GET` posterior lo lee (`pagina.js:657-708`). El `lock` es por documento (`pagina.js:335`), no entre pestañas.
  `multiventana::repartir` (`:117`) y `piloto::repartir` (`:52`) reparten por turno.
- **Evidencia.** En los lotes 11-07-01, 11-08-22 y 11-08-36, las consultas con registros fallan en la misma fracción de
  segundo. Las mismas consultas salen VALIDADA en todos los lotes de 1 pestaña.
- **Control existente.** `xls.rs:636` (registros por clave de fila, `sitfa.rs:17`) detecta el cruce y evita mezclar datos.
- **Detalle:** [DIAGNOSTICO_MULTIPESTANA_XLS_20261201.md](DIAGNOSTICO_MULTIPESTANA_XLS_20261201.md).

### H2 · A · Las pruebas multipestaña no pueden reproducir H1

`multiventana::pruebas::Ficticio` crea un `SitfaFicticio` independiente por pestaña (`multiventana.rs:518-533`).
Cada pestaña simulada tiene su propio «servidor».

### H3 · A · El motivo real de los errores de la extensión se pierde

- `pagina.js` lanza `"sesion"`, `"estructura"` u `"ocupado"`, y `conexion.js:53` los convierte en `SITFA_TASK`.
- `puente.rs:567` no tiene texto para `SITFA_TASK` y muestra el genérico «La extensión no pudo completar la consulta».
- El `verificacion` INCOMPLETO (unos 640 B) no guarda motivo.
- Por esto no se puede diagnosticar la caída de la Pestaña 4.

### H4 · M · No se guarda la latencia de SITFA

`latencia_p1` se mide (`lote.rs:1256`), pero no se escribe en `verificacion`. Sin ese dato no se puede dimensionar el
paralelismo ni la pausa adaptativa con datos reales.

### H5 · A · Versiones de la extensión en listas fijas, desacopladas del manifiesto

- Hay listas cerradas en `descargador.rs:150` y `:165-166` (2.10.0, 2.11.0, 2.11.1), `bitacoras.rs:400` y `historia.rs:317-320`.
- `pagina.js:38` declara `flow_rust_version:'2.11.1'`, pero el manifiesto es 2.11.3.
- El mensaje de error pide «(2.11.1)» en Integral y «(1.2.0)» en Lite (`descargador.rs:165`, `:175`, `:192`).
- Riesgo 1: al subir `flow_rust_version` a 2.11.3, `comprobar_extension` **rechazaría** la extensión, porque `compuesto`
  queda en falso y los protocolos no calzan, y el Modo Rápido se apagaría sin aviso.
- Riesgo 2: el mensaje pide al usuario una versión menor que la incluida.

### H6 · A · Lite solo funciona con la extensión Lite 1.2.0 del árbol Python congelado

- `comprobar_extension(Edicion::Lite)` exige `tipo == "SITFA_LITE_CAPACIDADES"` y la versión 1.1.0 o 1.2.0 (`descargador.rs:172-176`).
- La extensión Lite incluida en el ejecutable sale de `descargador_lite/extension` (`extension.rs:16-27`).
- Con la Integral 2.11.3 instalada, Lite responde «Carga en Chrome la extensión… (1.2.0)».
- La Integral ya implementa todos los comandos que usa Lite: `catalog`, `capabilities`, `lock`/`unlock`, `prepare`,
  `search`, `download`, `search_and_download`, `navigate` y `evidence_open`/`show`/`close`/`capture`.

### H7 · M · La reutilización de bitácoras entre lotes está programada, pero desconectada

- `bitacoras::carpetas_previas` (`:795`) y `lecturas_reutilizables` (`:833`) reutilizan lecturas LEIDA de menos de 12 h,
  del mismo día y con su huella intacta (`REUTILIZAR_HORAS`, `:59`).
- En producción siempre se pasa `reutilizar_base: None` (`flujo_paquete.rs:524` y `:1017`, `descargador_ui.rs:705`).
- `Opciones.reutilizar` se fuerza a `false` al leer el control (`flujo_paquete.rs:115`).
- La interfaz dice «Cada lote realiza lecturas frescas» (`descargador_ui.rs:786`).
- Hoy solo se retoma lo del propio lote. Fue una decisión explícita: la prueba en `bitacoras.rs:1626` dice «ahora exige lecturas frescas».

### H8 · M · «Consultar y crear paquete» siempre lee bitácoras

La fase `bitacoras` es incondicional (`flujo_paquete.rs:982`). No hay forma de producir el paquete solo con los listados,
aunque el usuario ya tenga las bitácoras o no las necesite.

### H9 · M · El PDF de consultas vacías vuelve a buscar en SITFA

`evidence_open` envía un `POST` nativo de la consulta (`pagina.js:188`), que cuenta para el archivo compartido de H1.
Además, la captura exige que la pestaña esté visible. Afecta al diseño del paralelismo.

### H10 · B · Documentación desalineada con el código

`README.md:27` dice 2.10.0. `ESTADO.md` mezcla «tres pestañas / 2.11.1» con «cuatro / 2.11.3».

---

## 4. Plan de implementación consolidado

El paso a paso detallado está en [PLAN_EJECUCION_DESCARGADOR_20261201.md](PLAN_EJECUCION_DESCARGADOR_20261201.md). El ✱ marca los pedidos del usuario.
Cada encargo cierra con una prueba en el repositorio que afirme sus conteos (regla `HECHO` de `AGENTS.md`).

### Tramo A · Multipestaña correcto y rápido (H1–H4, H9)

| # | Cambio | Archivos | Prueba |
|---|---|---|---|
| A1 | **Turno por plantilla entre pestañas.** Candado compartido `Arc<Turnos>` (plantilla → `Mutex`) que cubre **la página completa**: `search_and_download`, o `search` + `download` desde la página 2. El resto queda en paralelo: pausa, `prepare`, cotejo, escritura y bitácoras. | `lote.rs` (hook en `Conexion`, sin efecto con 1 pestaña), `multiventana.rs`, `piloto.rs` | Prueba A6 |
| A2 | Inicio escalonado de las pestañas (unos 300 ms). | `multiventana.rs::correr_fases` | Unitaria de orden |
| A3 | Un reintento bajo turno exclusivo si el XLS no coincide y hay más de una pestaña activa. | `lote.rs` | A6 con choque forzado → 17/17 |
| A4 | Códigos cerrados `SITFA_HTTP`, `XLS_HTTP`, `SITFA_BUSY`, `SITFA_STRUCTURE` y `SITFA_TIMEOUT`, con texto propio en `puente.rs` y `motivo` en el `verificacion` INCOMPLETO. **Exige subir la versión de la extensión** (ver D1). | `pagina.js`, `conexion.js`, `puente.rs`, `lote.rs` | Por cada código, el texto esperado |
| A5 | Guardar `latencia_ms` por página en `verificacion`. | `lote.rs` | Afirma que el campo existe |
| A6 | `Ficticio` con **un servidor compartido** (último XLS por plantilla) y una barrera entre `POST` y `GET`. | `multiventana.rs` (pruebas), `sitfa_ficticio.rs` | Sin A1 falla con «no coinciden»; con A1 da 17/17 en 4 pestañas y 1 plantilla |
| A7 | PDF de vacías: el `POST` de `evidence_open` dentro del turno; la captura fuera de él. Si la pestaña no es visible, se encola en la principal. | `lote.rs`, `conexion.js` | Ficticio con PDF |

### Tramo B ✱ · Lite con cualquier extensión (H5, H6)

| # | Cambio | Detalle |
|---|---|---|
| B1 | `comprobar_extension(Lite)` acepta **también** la extensión Integral. | Aceptar `tipo == "CSMP_RUS_CAPACIDADES"` con `escritura_rus == false` y los protocolos que Lite usa (subconjunto, no igualdad exacta). Lite 1.1.0 y 1.2.0 se siguen aceptando. |
| B2 | Comprobar la compatibilidad de comandos con Lite. | Lite envía `start`/`end` dentro de `selection` (`lote.rs:338-345`) y además `dates`. Confirmar que el `prepare` de Integral los ignora o los acepta, y que el catálogo de Integral filtrado por `Pantalla::LITE` da las mismas opciones. |
| B3 | Prueba de paridad. | El mismo plan Lite contra un Ficticio que habla el protocolo Integral produce **los mismos nombres de archivo** (`… - SIN REGISTROS.pdf`, `… - p1 de N.xls`) y un `resumen.json` `lite-1` idéntico al que produce con el protocolo Lite. |
| B4 | Interfaz y mensajes. | En Lite, «Instalar extensión…» ofrece la Integral si el usuario ya la usa. El error deja de pedir «1.2.0» y dice «extensión Flow Lite 1.2.0 o Integral 2.11.x». |
| B5 | **No tocar** `descargador_lite/extension`. | Es un árbol congelado. La compatibilidad se logra en Rust. |

### Tramo C ✱ · Opciones de la versión Integral

| # | Cambio | Detalle |
|---|---|---|
| C1 | **«Solo documentos Lite»** en Integral. | Opción en «Descargar lote» y en la pestaña Avanzado: ejecuta `lote::ejecutar` con el formato Lite (`integral = false`: nombres, PDF de vacías y `resumen` `lite-1`) sobre la conexión Integral. Usa el multipestaña de A. Depende de B1–B2. Prueba: salida byte a byte igual en nombres y conteos a la de B3. |
| C2 | **Casilla «Leer bitácoras»** en «Bitácoras y paquete» (activada por omisión). | Desactivada, se omite la fase `bitacoras` (`flujo_paquete.rs:982`) y se bloquean «Calendario», «Historia» e «Histórico», que dependen de ella. El control y el manifiesto del paquete registran `bitacoras: {"estado": "OMITIDA_POR_USUARIO"}`. **Riesgo:** el Asistente debe distinguir «omitida» de «sin entradas»; revisar quién consume `CSMP_CAPTURE` (`captura.rs`) y, si hace falta, subir una versión menor del esquema. Prueba: paquete sin la tabla `bitacoras`, con la marca y con el Asistente informando «bitácoras no incluidas». |
| C3 | **Casilla «Reutilizar bitácoras ya leídas» con selector de antigüedad máxima (6/12/24/48 h, 12 h por omisión)**, desactivada por omisión. Ver la decisión 1 de la sección 5. | Conectar `carpetas_previas` + `lecturas_reutilizables` mediante `reutilizar_base: Some(destino)`. Persistir `reutilizar` en `Opciones::a_json`/`desde_json` (dejar de forzarlo a `false`). Cada registro reutilizado lleva `reutilizada_de` y huella. El resumen dice «N reutilizadas, M leídas ahora». Cambiar el texto de `descargador_ui.rs:786`. Aplica también a `bitacoras_repartidas` (cada parte). Prueba: reactivar el escenario `reutilizar_de_otro_lote` en el camino de producción y afirmar los conteos. |
| C4 | Registrar la decisión. | Revierte la decisión «lecturas frescas»: anotarla en `PLAN.md` como decisión del usuario, con fecha. |

### Tramo D · Saneamiento tomado del informe externo (solo lo verificado)

| # | Cambio | Prioridad |
|---|---|---|
| D1 | **Fuente única de versión.** `pagina.js` informa la versión del manifiesto, y Rust compara rangos semánticos (`>= 2.11.0`) en lugar de listas fijas en `descargador.rs`, `bitacoras.rs` e `historia.rs`. El texto de error usa `extension::version()`. Corrige H5 y facilita A4. | Alta |
| D2 | `util::renombrar_con_reintentos` sin reemplazo del destino en `copia_excel.rs` (no sobrescribir lo que apareció), reutilizado en `guardar_atomico` y `actualizacion.rs`, con aviso si el archivado falla. | Media |
| D3 | `ok_or` en `lecturas.rs:501/605/606` y `meta4.rs:485`, y `clippy::unwrap_used` solo en esos módulos. | Media |
| D4 | Alinear `rust_xlsxwriter` 0.103, `quick-xml` 0.42 y `getrandom` 0.4 en `rust/crates/flow-{meta4,anonimo}`. | Baja |
| D5 | `LazyLock` en `personalizar.rs:443`, nombre derivado en `intercambiar`, guardar la configuración antes de `reiniciar`, y `README.md`/`ESTADO.md` alineados (H10). | Baja |

**No recomendado sin decisión del usuario:** borrar crates de `rust/`, mover o deduplicar los árboles Python
congelados, dividir `ui.rs`, y migrar OOXML a `quick-xml` fuera de un tramo con paridad golden.

### Orden sugerido

**A1 + A6 → A4 + D1 → B → C1 → C2 → C3 → A2/A3/A5/A7 → D2–D5.**

D1 va temprano porque A4 obliga a subir la versión de la extensión y, sin D1, esa subida rompe la conexión (H5).

---

## 5. Decisiones del usuario (01-dic-2026)

1. **C3 · Reutilizar bitácoras: ventana configurable.**
   - Al lado de la casilla, un selector de antigüedad máxima: 6, 12, 24 o 48 h, con 12 h por omisión.
   - `REUTILIZAR_HORAS` (`bitacoras.rs:59`) pasa a ser un parámetro de `bitacoras::Opciones` y de `flujo_paquete::Opciones`
     (`a_json`/`desde_json`).
   - Se elimina el requisito «mismo día local» (`bitacoras.rs:856-857`); si no, 24 y 48 h no tendrían efecto. Se mantienen
     la huella intacta, el estado `LEIDA` y `estructura_reutilizable`.
   - El resumen y el manifiesto registran la ventana usada y, por cada registro reutilizado, `reutilizada_de` y su `capturada`.
   - La prueba cubre los límites: una lectura justo dentro y otra justo fuera de cada ventana.
   - Esto revierte la decisión anterior de «lecturas frescas»: se anota en `PLAN.md`.
2. **C2 · Paquete sin bitácoras: sirve al Asistente con aviso.**
   - El manifiesto `CSMP_CAPTURE` lleva `bitacoras: {"estado": "OMITIDA_POR_USUARIO"}`.
   - El Asistente abre el paquete y muestra «Paquete sin bitácoras (omitidas al descargar)». Las reglas que dependen de
     bitácoras no infieren «sin movimientos» desde la ausencia.
   - Falta revisar en `captura.rs` y en el motor dónde se distingue «omitida» de «vacía». Si el esquema lo exige, se sube
     la versión menor con migración.
3. **B · Extensiones Lite: se aceptan ambas.**
   - Lite funciona con la extensión Lite 1.1.0/1.2.0 o con la Integral 2.11.x.
   - «Instalar extensión…» en Lite sigue ofreciendo la Lite, e indica que la Integral también sirve.
4. **rust/: no se toca por ahora.** Solo D4 (alinear versiones de dependencias). Retirar crates queda fuera del plan.

## 6. Riesgos y pendientes de verificación

- **Prefijo del XLS.** Confirmar en SITFA real si es por usuario o por sesión: comparar el enlace del Excel en dos pestañas
  después de buscar. Si es por sesión, A1 se simplifica.
- **`prepare` de Integral con la selección Lite** (`start`/`end` dentro de `selection`): verificar con B3 antes de liberar B.
- **Paralelismo real.** Medir con A5 antes de anunciar una ganancia. La estimación (2× a 3× en 4 pestañas) se basa en
  2,8 s por consulta con 1 pestaña y en que buena parte de ese tiempo es pausa y PDF.
- **Captura del PDF de vacías con varias pestañas en una misma ventana** (A7): validar en Chrome.
