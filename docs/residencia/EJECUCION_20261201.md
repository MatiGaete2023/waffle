# Informe de Residencia · bitácora de ejecución y traspaso

**Actualizado:** 3 de diciembre de 2026. **El prototipo quedó integrado en Flow Rust** (Flow Studio → Residencia, tanda de integración del 3-dic). El estado vigente está en [ESTADO.md](../migracion_python_rust/ESTADO.md). Esta bitácora se conserva como traspaso del prototipo.
Reglas de negocio: [plan](Plan_ejecucion_Informe_Residencia.md). Reglas del repositorio: [`AGENTS.md`](../../AGENTS.md).
Guía de uso y pruebas: [`residencia/docs/operacion.md`](../../residencia/docs/operacion.md).

## Actualización · correcciones y optimizaciones (2 de diciembre de 2026)

Se aplicaron correcciones y optimizaciones sobre `residencia/`:
- **1A (Bitácoras / `W`):** `evidencia::bitacoras` acredita por fila toda entrada con `identity_status = VERIFICADA`, `origin = CENTRO`, `origin_verified = true`, fecha válida `<= corte` y texto en `<Observación Centro>` no vacío ni marcador (`---`), sin bloquear `W` por advertencias ajenas (ej. respuesta/fecha del Tribunal). Se ignoran filas sin texto en `<Observación Centro>`.
- **2B (Equivalencias):** `texto::residencia` unifica `RTA - RESIDENCIA DE VIDA FAMILIAR PARA ADOLESCENTE` y `... ADOLESCENTES`. Se incorpora soporte para equivalencias configurables mediante `equivalencias_residencias.csv` junto a la base y la hoja `Equivalencias` del libro de Control.
- **3A (Regla de alerta de color):** Se agrega/reutiliza al final de `CUMPLIMIENTO` y `ESPERA` la columna `REGLA ALERTA COLOR` explicando la regla aplicada (rojo `Q=SI` acreditado/heredado y/o amarillo `SOLO EN INFORME`), evitando duplicar columnas en meses siguientes.
- **4A (`Desc. Trámite` y `raw_json`):** `evidencia::historia` prioriza `raw_json["Desc. Trámite"]`, acepta `VACIA_COMPROBADA`, y `evidencia::personas` / `waffle::faltantes` leen `raw_json` sin sensibilidad a mayúsculas/tildes (`"Nombre"`, `"Fec. Nacimiento"`). `orden.rs` asocia `Pide cuenta búsqueda` a la orden correspondiente y tolera paréntesis y `"Sí"`/`"Si"`.
- **5C (`NNA con Orden de Busqueda`):** Nuevo módulo `ordenes_hoja.rs` que completa filas existentes (preservando `QUIÉN DILIGENCIA`, `CAUSAL`, `OBSERVACIONES` y valores previos sensibles) y agrega nuevas filas para NNA con orden vigente/detectada, incluyendo la hoja actualizada en posición 3 del Operativo además del Control.
- **6A (`filters_json` y continuidad Mes 2):** `waffle.rs` ignora claves técnicas de ámbito en `filters_json` para reactivar `SOLO EN INFORME`; `corrida.rs` guarda `Vínculos` tras normalizar nombres y `0-0`; `operativo.ps1` escribe numeración y `REGLA ALERTA COLOR` en bloque, agrupa rangos de formato condicional y descuenta notas de columnas sin destino al trasladar; `ui/revisar.rs` pre-indexa la tabla de revisión.

## Actualización de Codex · prototipo para pruebas

| Campo | Valor |
|---|---|
| Agente | Residencia |
| Herramienta y modelo | Codex · GPT-6.2 Sol |
| Base de trabajo | Rama `Residencia`, commit `31c548325ac3bc1f712618727c2c8421cde8fdea` |
| Entrega | Código en `residencia/`. El commit que incluye esta actualización figura en el historial de la rama. |

Se recuperó el prototipo local y se cotejaron las huellas de 379 archivos versionados de `app/`, `rust/` y `contracts/` contra la base de GitHub. El corte se toma de la captura más reciente. El código Mejor Niñez se deriva de cupos también en traslados y filas existentes. Si el catálogo presenta códigos contradictorios, se evita escoger uno automáticamente.

El informe presenta `0-0` para RUT ausentes, aplica los alias de residencias y limpia las anotaciones entre paréntesis. Para cotejar sin RUT se exige coincidencia exacta de nombre, tribunal, RIT y residencia y un vínculo único. Los registros sin respaldo de egreso se conservan según el plan. Excel presenta H, R y W con formato DD-MM-AAAA y el operativo agrega Resumen. Las consultas e incidencias de bitácora se agrupan en Importar. La cobertura sigue en el control y los SI heredados explican su origen y la verificación necesaria.

Para retomar, usa las pruebas de `residencia/` y la [guía](../../residencia/docs/operacion.md). GitHub Actions compila el ejecutable de prueba y guarda su huella. La escritura con Excel de escritorio se valida localmente con casos ficticios.

La suite local aprobó **86 pruebas** con `cargo test --locked --offline -- --include-ignored --test-threads=1` desde `residencia/`. Incluye la interfaz, la exportación con Excel 16.0, el traslado de notas y fechas, el segundo mes, la cancelación y el ensayo de 300 filas. Se comprueban los códigos contradictorios del catálogo, la concordancia de los dos resúmenes y el recuento separado de filas sin RUT.

Queda pendiente la prueba del usuario con una copia institucional y paquetes representativos, la comparación de paridad con las herramientas de `Codex(1).zip` cuando estén disponibles y los casos de aceptación institucional de la matriz histórica. Sigue vigente la decisión de conservar una fila por ausencia del listado. La captura actual informa egresos proyectados o históricos de programa y no entrega una baja acreditada del ingreso que se deba retirar automáticamente. La aceptación oficial corresponde al usuario.

## Firma de la sesión anterior · registro histórico

| Campo | Valor |
|---|---|
| Agente | Sin letra asignada (sesión directa con el usuario) |
| Herramienta y modelo | Claude Code · Claude Sonnet 5.5 (revisor de apoyo: Claude Opus 5.5) |
| Identidad git y commits | **Ninguno.** La carpeta recibida no es un repositorio git |
| Carpeta de trabajo | `C:\Users\cmgaete\test\waffle-Residencia` |
| Rama | No verificable (sin `.git`) |

## 1. Dónde está

El usuario confirmó el plan y pidió la implementación completa: **un prototipo listo para pruebas de usuario**.
**Hay prototipo ejecutable** con el recorrido Importar → Revisar → Exportar, probado solo con datos ficticios.

- Ejecutable: `C:\Users\cmgaete\test\waffle-Residencia\residencia\dist\InformeResidencia.exe`
  (SHA-256 `c21269080978283b77370d9d7e6494a1a060bb432033152889d2a81f8ed861ac`).
- **Última corrida completa:** 79 pruebas aprobadas, 0 fallidas, incluidas las que usan Excel. Clippy: 6 avisos de
  estilo (5 en la biblioteca, 1 en el generador). Verificador de RUT: sin hallazgos.
- La demostración con el ejecutable (`--demo`) publica el par en segundos y reproduce el caso del §8.

| Tarea | Estado | Qué hay | Qué falta para cerrarla |
|---|---|---|---|
| T01 Referencia | ABIERTO | Proyecto, datos ficticios, resultados esperados, inventario | Revisión del sénior; `BLOQUEADO`: comparar `fcacff7` y `d2c245e` sin git |
| T02 Ensayo de Excel | ABIERTO | Ensayo y adaptador definitivo (Excel COM) | Revisión visual del usuario; plantilla real |
| T03 Importador | ABIERTO | Importador y cobertura; incidencias visibles en Importar | Hechos iguales con ID distinto no se marcan |
| T04 Base y legado | ABIERTO | Lector por encabezado, consolidador, simulación | Paridad con `Codex(1).zip` (no disponible) |
| T05 Identidad y cotejo | ABIERTO | Enlace global 1:1, vínculos manuales y del mes anterior | Revisión; paquetes reales |
| T06 Q y V | ABIERTO | Reglas y evidencia | **Revisión obligada** de atribución, `posterior` y camino a `NO` |
| T07 W, H, I | ABIERTO | Reglas y evidencia | Responsable funcional: convención del 29/02 |
| T08 Libros | ABIERTO | Operativo, control, publicación conjunta, segundo mes | Falta de espacio sin ensayar; limpieza tras cierre forzado |
| T09 Interfaz | ABIERTO | Tres pasos, filtros, teclado, progreso, cancelación | Recorrido de un operador; accesibilidad |
| T10 Aceptación | ABIERTO | Matriz (§5), guía, ejecutable | Piloto autorizado; comparación con el circuito anterior `BLOQUEADA` |

Nada está `HECHO` (`AGENTS.md` exige commit y CI en verde) ni `ACEPTADO` (solo el usuario).

## 2. Cómo retomar

Desde **PowerShell** (en Git Bash, `/usr/bin/link` puede tapar al enlazador de MSVC; no se probó compilar desde Bash):

```powershell
cd C:\Users\cmgaete\test\waffle-Residencia\residencia
cargo test --offline -j 2                                       # sin Excel
cargo test --offline -j 2 -- --include-ignored --test-threads=1 # incluye Excel (unos 2 minutos de pruebas)
cargo clippy --offline -j 2 --all-targets
cargo build --offline --release                                 # luego copiar a dist\ y regenerar SHA256.txt
cargo run --offline --example generar_datos                     # no toca esperado_s8.json
python -X utf8 ..\tools\check_real_ids.py tests src examples ensayo_excel\ensayo.ps1
```

Entorno: Windows 11 Pro 10.0.22631, Rust/Cargo 1.100.0 (MSVC), Python 3.13, PowerShell 5.1, Excel 16.0 build 17830.

Trampas del entorno:
- Con poca memoria libre la compilación falla con `os error 1455` o «can't find crate»: usar `-j 2`.
- El usuario suele tener Excel abierto. Las pruebas crean instancias propias; **no cerrar procesos Excel ajenos**.
- En PowerShell 5.1, asignar `.Value2` por COM falla al cambiar de tipo: usar `Set-Celda` (`InvokeMember`).
- `ensayo_excel/ensayo.ps1` necesita UTF-8 con BOM. `src/salida/operativo.ps1` se pasa por `-EncodedCommand`.
- Cada `Range.Copy` costó ≈ 2 s en el primer ensayo y ≈ 0,1 s en una medición aparte; causa no investigada.
- La fuente de la interfaz no dibuja flechas (`→`, `↑`): usar palabras.
- `residencia/target/` ocupa varios GB y se puede borrar; `dist/` queda fuera de git por la regla raíz.

## 3. Mapa del código (`residencia/src`)

| Módulo | Responsabilidad |
|---|---|
| `entrada/plantilla.rs` | Base por encabezado normalizado (`Columna::reconocer`), fila real de cada registro |
| `entrada/legado.rs` | Consolidador META4 y lectura de consolidados |
| `entrada/waffle.rs` | `CSMP_CAPTURE`: repetidos, conflictos, índices, corte sugerido, cobertura |
| `entrada/control.rs` | Control del mes anterior (vínculos, inventario, campos sin destino, auxiliares) |
| `cotejo.rs`, `catalogo.rs` | Identidad 1:1 y residencias |
| `evidencia.rs` | Historia, bitácora e histórico al corte (filtros de Waffle) |
| `reglas/` | Q (`orden.rs`), V, W, H/I como funciones puras |
| `decision.rs`, `corrida.rs` | Contrato §6.1 y orquestación; los recuentos salen de las decisiones y filas |
| `salida/` | `control.rs` (sin Excel), `operativo.rs` + `.ps1` (plan JSON que ejecuta Excel), publicación |
| `ui.rs`, `ui/` | Interfaz; `main.rs` agrega `--demo` y `--capturas` |

Reutiliza de `app/` por ruta: `leer_captura`, `Revision` y `theme.rs`. No se modificó `app/`, `rust/` ni Python.
`ensayo_excel/` es el ensayo histórico de T02; la aplicación no lo usa.

### Referencia local (T01)

| Archivo | SHA-256 |
|---|---|
| `app/src/lib.rs` | `1b7ec9a316cb1769dce330e0fcf34f27ee73ccee5671e952d4a78199b9361e1a` |
| `app/src/captura.rs` | `be1b8cb2b555ca639c49fa0a0b754deaed085a261afa828051bc03530c2312d2` |
| `app/src/captura_trabajo.rs` | `81f8b0857c3bcdfff312139f009007fc48dc7e5e8b2c41a3b64cc2d1c2aba2ca` |
| `app/src/motor/historia.rs` | `9bd429552465e0f5a2f00e728ca19febe904b5b25e5ce114248ae22ed4b006d4` |
| `app/src/descargador/paquete.rs` | `87da53941999f9d564d1747451570c8aafab9139629f14d952806082acd0ca8d` |
| `app/src/copia_excel.rs` | `343f390bcbc3a0ff32562755952b0bdf6ecd4f73011b5774d1d15d7f93e306b9` |
| `app/Cargo.lock` | `695b239ebe4a240d3adf2034c26c72d77ff416c2f0bc2283e5755b06bb2ece58` |

Portado: `posterior` y `orden_tramite` (`historia.rs:283,338`), filtros de `tramites_causa` y vigencia del histórico
(`captura_trabajo.rs`). La regla R11 de Waffle **no** se copió tal cual (ver R12). El código Python de las herramientas
anteriores **no está en la carpeta**: se portó desde [Analisis_Codex.md](Analisis_Codex.md).

## 4. Resoluciones tomadas sin consulta (revisar)

| # | Resolución | Coste si está mal |
|---|---|---|
| R1 | Proyecto independiente en `residencia/`; no se modifica el código existente | Mover la carpeta |
| R2 | Depende de `flow_rust` por ruta (lector, bitácoras) e incluye `theme.rs` | Aislar un crate común |
| R3 | **Plantilla ficticia supuesta** en nombres y orden de columnas, listado de 20 columnas y catálogo. RUT ficticios sin dígito válido | Ajustar reconocimiento y pruebas con la real |
| R4 | §8: W vacío en A1 y B1, H vacío en A1/A2, B nace 15-03-2012, programas actuales residenciales | Ajustar datos esperados |
| R5 | Capturas ficticias en contratos 1.2.0 y 1.0.0 | Bajo |
| R6 | Cobertura estricta: captura posterior, filtros o período corto dan `Parcial` | Sobran alertas |
| R7 | Dos archivos distintos con el mismo `capture_id` se rechazan | Retirar uno |
| R8 | Sin git, worktrees ni revisor independiente del código (hubo autorrevisión y consejo del revisor de apoyo) | Pedir revisión externa |
| R9 | Varias suites pasaron en su primera ejecución (importador, exportación, parte de corrida e interfaz): **no se vio fallar cada aserción**. `p04_el_orden_de_los_archivos…` y `el_orden_de_los_archivos…` **no pueden fallar** porque `importar` ordena por nombre | Probar con datos alterados |
| R10 | Q→`NO` solo con `history_complete=true` o inventario verificado del control anterior más períodos continuos. El productor escribe `false` (`paquete.rs:914`) | **En la práctica los cierres no cambian Q**; relajarlo sería afirmar sin prueba |
| R11 | Atribución: nombre completo de una sola persona verificada de la causa, o NNA único confirmado. Cierre inequívoco: cita el folio o nombra a quien tiene una sola orden posible | Más casos a revisión, o atribución errónea según el texto |
| R12 | Una orden abierta e independiente sostiene `SI` aunque otra tenga cierre dudoso. La cercanía solo propone | Revisar tabla §5.2 |
| R13 | Vigencia positiva: lectura completa desde antes (o el día) de la orden hasta el corte | Órdenes antiguas quedan en revisión |
| R14 | Listas propias de localidades y palabras vacías; sin alias de residencias | Cotejos o altas distintos del circuito anterior |
| R15 | `canonical_header` como reglas de sinónimos; lo no reconocido se conserva | Columna mal asignada: revisar en Importar |
| R16 | «Solo en informe» exige Espera y Cumplimiento completos del tribunal | Más `NO COMPARABLE` |
| R17 | Con paquetes, residencia contradictoria impide el enlace automático; ficha sin fecha conserva R (`NO POSEE` solo en ruta Excel y altas) | Más vínculos manuales |
| R18 | Resaltado como formato condicional marcado `residencia:` | El usuario ve reglas condicionales |
| R19 | El operativo deja solo dos hojas; las demás van al control. Se detiene ante hoja protegida o fórmula a otra hoja | La plantilla real podría no exportar |
| R20 | El control guarda auxiliares como **valores**, sin su formato | Cambiar a copia con Excel |
| R21 | Capturas posteriores al corte no aportan historia, bitácora ni histórico (filtro de Waffle). Con el corte tomado del paquete ya no ocurre en la interfaz | Solo afecta a quien llame al motor con otra fecha |
| R22 | Anulada por la decisión del usuario sobre el corte (R27) | — |
| R23 | Excel se lanza con `-EncodedCommand` como `copia_excel.rs`; el guion se compacta | Volver a archivo `.ps1` |
| R24 | Una tabla de Excel en la base detiene la exportación | Habrá que soportar tablas si la plantilla las usa |
| R25 | Un `SI` acreditado muestra cobertura de vigencia, no la de descarte | Bajo |
| R26 | Las filas sin enlace no se tocan, **tampoco la edad** | Edades antiguas en filas no enlazadas |
| R27 | **Decisión del usuario:** el corte es la fecha del paquete. **Interpretación:** «fecha del paquete» = captura más reciente del manifiesto y sus consultas; con días distintos se usa la más reciente y se avisa. Sin paquete (solo Excel) se escribe y confirma | Lo capturado antes puede quedar `Parcial` (se conserva el valor) |

## 5. Matriz de aceptación P01–P18 (pruebas locales)

«Cubierto» significa afirmado por pruebas con datos ficticios, no aceptado.

| ID | Pruebas | Situación |
|---|---|---|
| P01 | `importador.rs`: reconoce_por_manifiesto…, un_paquete_repetido…, senala_el_archivo_alterado…, distingue_el_zip… | Cubierto |
| P02 | `base_y_legado.rs`: `p02_*` | En parte; **sin contrastar con Codex(1).zip** |
| P03 | `importador.rs` (corte, cobertura, filtros, parcial, fecha del paquete); `p03_*` en corrida, exportar e interfaz | Cubierto, con D10 modificada (R27) |
| P04 | `corrida.rs`: `p04_*` | Cubierto (ver R9) |
| P05–P08 | `reglas.rs`: `p05_*` a `p08_*` | Cubierto |
| P09–P10 | `reglas.rs`: `p09_*`, `p10_*` | Cubierto |
| P11–P12 | `reglas.rs`: `p11_*`, `p12_*` | Cubierto; «no disponible al corte» solo por el filtro de `evidencia.rs`, sin prueba propia |
| P13 | `reglas.rs`: `p13_*` | Cubierto; sistema de fechas 1904 delegado al lector, sin prueba |
| P14 | `p14_*` en base_y_legado y corrida | Cubierto; **sin contrastar con Codex(1).zip** |
| P15 | `exportar.rs`: `p15_*` (Excel) | Nota, campo exclusivo y color; falta cerrar y reabrir una orden entre meses |
| P16 | `exportar.rs`: `p16_*` | Cubierto; referencias por hoja y fila, sin hipervínculos |
| P17 | `exportar.rs`: `p17_*` (Excel) | En parte: no compara decisión por decisión ni cambia la versión del catálogo |
| P18 | `exportar.rs`: `p18_*`, `una_tabla_de_excel…`, `p15_p18_*` | Salvo **falta de espacio** y cierre forzado |

Cuadre `final = base + altas + entrantes − salientes`: probado en corrida y en volumen.
**Volumen:** 300 filas, 30 traslados, 20 altas: evaluación 0,12 s, exportación 48 s.

## 6. Pendiente técnico (en orden sugerido)

1. **Validar con plantilla y paquetes reales** (el usuario, en su equipo; la IA solo con encabezados y conteos). Supuestos a comprobar: encabezados de la base;
   `raw_json` con `NOMBRE`, `RUT`, `RIT`, `FEC. NACIMIENTO`, `DERIVACIÓN` (la atribución de órdenes lee solo `NOMBRE`);
   modalidad Residencia `1`; descripción de trámites igual a los cuatro nombres del motor; bitácoras acreditables.
2. Poner bajo git, agregar `residencia/` a la CI (`.github/workflows/flow-rust-local.yml` no la prueba) y publicar.
3. Revisión de código independiente, empezando por `reglas/orden.rs`, `cotejo.rs` y `salida/operativo.ps1`.
4. P18: falta de espacio; limpiar carpetas `~residencia-*` propias tras un cierre forzado.
5. P15/P17: ciclo cerrar y reabrir orden; reproducibilidad completa del segundo mes; cambio de catálogo.
6. T03: marcar para revisión hechos iguales con identificadores distintos entre capturas.
7. Paridad con las herramientas anteriores cuando exista `Codex(1).zip`.
8. Menores: 6 avisos de clippy; escribir la columna N° en bloque (posible causa del tiempo, sin medir);
   formato de auxiliares en el control; firma del ejecutable (SmartScreen puede advertir).

## 7. Pendientes del usuario

1. **Probar el ejecutable con su plantilla y paquetes reales**, en su equipo, con la [lista de comprobación](../../residencia/docs/operacion.md).
   La aplicación está hecha para datos personales y los procesa localmente.
2. Para ajustar el reconocimiento, informar **solo los encabezados** y las líneas de «Lo que se cargó» (sin filas).
3. Entregar `Codex(1).zip` si se quiere contrastar con las herramientas anteriores (el código, sin datos).
4. Entregar un clon git (o inicializar uno) para commits y CI.
5. Más adelante: paquetes anonimizados de Espera y Cumplimiento y autorización del piloto.

**La regla de `AGENTS.md` aplica a lo que se entrega a una IA o se versiona, no al uso local de la aplicación:**
ninguna IA debe recibir archivos con datos reales.

## 8. Archivos de las sesiones

Nuevo: todo `residencia/` y este documento. Modificados: `docs/residencia/README.md` y, en
`docs/migracion_python_rust/`, `ESTADO.md` y `REGISTRO_IMPLEMENTACION.md`.

## 9. Cambios pedidos al terminar la sesión anterior

Esta lista registra el estado que dejó la sesión anterior. La actualización al comienzo de esta bitácora describe lo que se incorporó después.

1. **Código Mejor Niñez:** manda la hoja `RES-CUPOS-M.EDAD-EMB. PEND`: la residencia de una fila calza con esa hoja y su
   código sale de ahí (ya ocurre en altas vía `catalogo.rs`; comprobar traslados y filas existentes).
2. **Quitar la alerta** «La cobertura de la bitácora impide asegurar que la fecha sea exhaustiva» (`reglas/bitacora.rs`).
   Criterio general: no emitir alertas que aparecerían en todas las filas (también `FUENTE_SIN_COLUMNA`: una sola vez).
3. **Equivalencias de residencias** (nueva `texto::residencia`, usada en `catalogo.rs` y `corrida.rs`): `CREAD X` = `CTD X`;
   `RFA- Residencia Familiar AADD Chacabuco`, `RFA Residencia Familiar ADD Chacabuco` = `RFA Chacabuco`;
   `RFA residencia Familiar AADD Adolescencia Maipu` = `RFA Maipú` (quitar RESIDENCIA, FAMILIAR, AADD, ADD, ADOLESCENCIA).
4. **Registros sin RUT:** se incorporan, mueven y sacan igual que los demás; la celda RUT queda `0-0` (puede repetirse).
   Cotejar por nombre + tribunal (+ RIT y residencia); `cotejo.rs` exige hoy RUT igual y `corrida.rs` rechaza altas sin RUT.
5. **Nombres sin `()`:** quitar los paréntesis (interpretación: con su contenido) en los nombres del informe final.
6. **Pantalla Importar:** las consultas de bitácora saturan la pantalla. Resumirlas por pantalla y cobertura
   («bitacoras: N consultas»), colapsar por paquete y dejar «Cargar y comprobar» y «Calcular vista previa» siempre a la vista.
7. **Fechas siempre DD-MM-AAAA:** forzar el formato `dd-mm-yyyy` en H, R y W al escribir y tras mover filas
   (`salida/operativo.ps1`; hoy solo se fuerza si la celda era General o texto).
8. **Hoja de resumen también en el informe:** agregar al operativo una hoja `Resumen` (las mismas filas del control, sin la
   huella del propio operativo). Esto modifica D07 («dos únicas hojas»): ajustar `operativo.ps1`, `comprobar` y pruebas.
9. **«SI heredado pendiente de verificación»:** explicarlo mejor: el SI viene de la planilla o del listado manual; los
   paquetes no muestran orden ni cierre de esa persona en el período leído (indicar el período); se conserva; qué hacer
   (confirmar en la causa y corregir Q a mano). Cubrir también filas no vinculadas y causas sin historia.

Las pruebas pensadas están descritas en el orden de esta lista; reutilizar `tests/comun/mod.rs`.
