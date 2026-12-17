# Informe Agente C · Descargador en paquetes grandes (C1..C6) · 3 de diciembre de 2026

## Firma

- Agente: **C** · Claude Code
- Herramienta y modelo: Claude Code, Claude Opus 5.5 (`claude-opus-5-5`)
- Identidad git: `Agente C <agente-c@example.test>`
- Ruta del clon: `D:\cmgaete\Downloads\Morph\waffle-agente-c-claude` (worktree propio). El trabajo empezó en `D:\cmgaete\Downloads\Morph\waffle` (ver «Incidente»).
- Rama: `estudio/agente-c-claude-descargador-lotes-20261203` (base `62f8efe`), **sin publicar**. La rama pedida, `estudio/agente-c-descargador-lotes-20261203`, está tomada por otra sesión (ver «Incidente»).
- Commits de esta sesión (en esta rama):
  - `1febd3d` C4 · 3A: CAL_FILA_ESTADO_FECHA aparta solo la fila incoherente del calendario
  - `a1bd106` C3 · Histórico y calendario resilientes; HISTORICO_RUT sin falso pendiente
  - `9bab689` C5 · D-04: la historia marcada entra al paquete; aviso ámbar si queda fuera
  - `84a2307` C1/C2 · Fase 2 con cola LPT ponderada, tramos de páginas y robo de trabajo
  - `bf9663a` Docs: informe firmado Agente C
  - más el commit de esta corrección (C2: caída de pestaña sin fallas de datos; prueba de paquete desde tramos).
- Commits de esta misma sesión fuera de esta rama, todos con `Agente: C · Claude Code` (ver «Incidente»):
  - `23ba4c3` C4: **publicado** dentro de `origin/estudio/agente-b-residencia-core-20261203`. Tiene el mismo contenido que `1febd3d`.
  - `423233a` (C3), `943fa60` (C5) y `f978c85` (C1/C2): solo locales y sin publicar. Los reemplazan `a1bd106`, `9bab689` y `84a2307`.
- Estado: **BLOQUEADO** (publicación y CI). La rama asignada está en uso por otra sesión de Agente C que tiene cambios sin commit; publicar con otro nombre contradice «solo en tu rama». La decisión es del usuario o del Orquestador.

## Incidente de coordinación (para el Orquestador)

1. **Directorio compartido.** El Agente B trabajaba en el mismo clon `D:\cmgaete\Downloads\Morph\waffle`. Antes de mi primer commit, cambió ahí a `estudio/agente-b-residencia-core-20261203`. Por eso mis commits quedaron intercalados en la rama de B: `23ba4c3` (C4), `423233a` (C3), `943fa60` (C5) y `f978c85` (C1/C2).
2. **B publicó C4.** `origin/estudio/agente-b-residencia-core-20261203` (`70ddfa5`) contiene `23ba4c3`, que es mi C4 y tiene el mismo contenido que `1febd3d`. No lo saqué, porque haría falta `--force`.
   - Al integrar B, ese commit entra con el mismo cambio que trae esta rama, sin conflicto.
   - La otra opción es revertirlo en B antes de integrar.
3. **Rama local de B.** La devolví con `git reset --keep 70ddfa5` a lo que B había publicado. Su árbol estaba limpio y no se perdió nada. Mis C3, C5 y C1/C2 quedaron solo en esta rama.
4. **Otra sesión de Agente C.** En `D:\cmgaete\Downloads\Morph\waffle-agente-c` (rama `estudio/agente-c-descargador-lotes-20261203`) hay ≈1.900 líneas sin commit en los mismos seis archivos. No toqué ese worktree. Hay que elegir una de las dos implementaciones, o combinarlas.
5. **El `app/` coincide.** El `app/` de esta rama es idéntico al de `f978c85`, donde se validó: `git diff f978c85 HEAD -- app crates tools` sale vacío. Los commits de B solo tocan `residencia/` y `docs/`.

## Lo hecho

### C1 · Planificador ponderado (D-01) · `flujo_paquete.rs`
- `planificar_unidades(alcance, resumen)` lee el `resumen.json` ya validado de la Fase 1. Crea una unidad por consulta con registros (tribunal × pestaña × modalidad).
  - Omite las `SIN_RESULTADOS` que tienen el mismo filtro que el listado de bitácoras: Informes «1»; las demás pestañas sin filtro de medidas.
  - Una consulta de más de 25 filas y varias páginas se divide en **tramos de páginas** de ~25 filas.
  - Orden **LPT**: de mayor a menor peso, estable.
  - Lo que el resumen no acredita, o trae otro filtro, entra completo con peso 25. Nunca se pierde alcance.
  - Sin resumen legible, o con menos de dos unidades, se usa el reparto anterior (`dividir_alcance`).
- `bitacoras_partes` de `proceso.json` guarda `paginas` y `peso`. `partes_guardadas` los relee, y «Retomar paquete…» sigue funcionando. Los controles anteriores, que no traen esos campos, siguen valiendo.
- `bitacoras::ejecutar_tramo` (nueva, `pub`):
  - Recorre las páginas anteriores al tramo sin leer sus filas. Las páginas en SITFA son secuenciales: la página N se construye con la paginación de la N−1.
  - Lee solo las filas, la historia y el histórico de su tramo.
  - Exige el mismo total de páginas que acreditó la Fase 1. Si cambió, devuelve `LISTADO_CAMBIO` y no lee, para no perder ni repetir filas.
  - La `seleccion` del manifiesto lleva `paginas`, así que dos tramos no se confunden al retomar.
  - `ejecutar_con_avance` no cambia (llama con `None`).
- `REUTILIZAR_CARPETAS` pasa de 40 a 160 (una carpeta por unidad).

### C2 · Robo de trabajo ante caída de pestaña · `flujo_paquete.rs`
- **Detección de caída.** Una parte cuenta como caída si termina `INCOMPLETA` (o con error) y su detalle trae alguno de estos motivos:
  - `TAB_MISSING`, `TAB_DISCARDED`, `TAB_NOT_SITFA`, `SITE_ACCESS`, `SITE_PERMISSION`;
  - `LOCAL_SIN_CONEXION`, `LOCAL_CERRADA`, `LOCAL_SIN_RESPUESTA`, `LOCAL_TIMEOUT`;
  - «La extensión no respondió a tiempo».
  - Cinco fallas seguidas de bitácoras cuentan como caída solo si el último error es de la pestaña, porque el detalle lo incluye. Cinco fallas de datos (por ejemplo, de identidad) no son una caída: se repetirían en otra pestaña.
- **Traslado.** La parte caída vuelve al frente de la cola con su carpeta parcial (a lo sumo un traslado). La toma otra pestaña sana, que reutiliza lo ya leído. La pestaña caída deja de tomar partes.
- **Pestañas libres.** Una pestaña sin trabajo espera mientras otra siga ocupada. La cola y el conteo de partes en curso cambian bajo el mismo candado, así que una parte devuelta nunca queda sin quién la tome.
- **Retomar.** La carpeta de cada parte terminada queda en el control apenas termina. «Retomar paquete…» no relee aunque otra parte falle después.
- **D-05 no aplicado.** La caché de páginas vive en `window.__sitfaReuse` de cada pestaña. Además, la Fase 1 repartida (`ejecutar_distribuido`) no pasa por `ReusoConsultas` y no graba nada. Conectarla a las pestañas de la Fase 2 solo agregaría fallos de lectura de caché.

### C3 · Histórico y calendario (D-02, D-03, D-07) · `bitacoras.rs`, `paquete.rs`
- **Reintentos.** `historico_open` y `calendar_open` se reintentan hasta 2 veces (esperas de 600 y 1.800 ms, cancelables) ante fallas transitorias: `*_TIMEOUT`, `*_NETWORK`, `LOCAL_*`, `SITFA_TIMEOUT/HTTP`, `TAB_DISCARDED`.
- **Código real.** El histórico conserva el código real: `HISTORICO_TIMEOUT`, `HISTORICO_NETWORK`, `HISTORICO_LINK`, `HISTORICO_CONTEXT` o `HISTORICO_IDENTITY`. Lo reconoce por el texto fijo del puente o por el código literal. Las fallas locales (respaldo, respuesta que no coincide) mantienen los códigos de Python. `paquete.rs` agrega estos motivos a su catálogo.
- **Caché de fallas, desviación consciente.** No se recuerdan en `s.historicos` las fallas **transitorias** agotadas (`HISTORICO_TIMEOUT`/`NETWORK`): la siguiente fila de esa persona vuelve a pedirla.
  - Las fallas deterministas (`NO_VERIFICADA`, `LINK`, `IDENTITY`) se siguen recordando, como en Python.
  - Releerlas daría el mismo resultado, duplicaría ventanas y rompería los escenarios 11 y 15 del oráculo.
- **Reinicio por tribunal.** Las fallas seguidas y la suspensión del histórico se reinician al cambiar de tribunal.
- **D-03.** Las filas `HISTORICO_RUT` ya no cuentan en `historico_pendientes`, así que no hay falso `HISTORICO_PENDIENTE`.
  - Se emite la incidencia **informativa** `HISTORICO_SIN_RUT`, sin motivo, atada a la primera consulta del histórico.
  - Si ninguna fila tenía RUT, el histórico queda `VACIA_COMPROBADA`.
- **D-07.** Si el `historico.json` de una parte del reparto es inválido, se crea la consulta `historico-parte-N` `FALLIDA`, con `HISTORICO_RESPALDO_INVALIDO` y los tribunales de esa parte.
- **Unión de partes.** Una persona leída en dos partes queda una sola vez en el histórico (tribunal + persona; primero la verificada, luego la más reciente). Lo mismo vale para las causas de historia. Esto se aplica solo cuando hay partes extra.

### C4 · Decisión 3A `CAL_FILA_ESTADO_FECHA` · `lecturas.rs`, `bitacoras.rs`, `paquete.rs`
- **Lector.** `leer_calendario` ya no rechaza el calendario completo. Aparta la fila incoherente (`ENVIADO` sin fecha o `PENDIENTE` con fecha) en `advertencias: [{codigo, fila, estado}]` y conserva las demás proyecciones. Sin filas apartadas, la salida es idéntica a la de Python.
- **Bitácoras.** `calendario_lectura` queda `LEIDA` con sus `advertencias`, y `diagnostico_calendarios.json` cuenta `filas_apartadas` por código.
- **Paquete.** Ese calendario queda `PARCIAL`, con sus proyecciones exportadas, la incidencia `CAL_FILA_ESTADO_FECHA` (fila y estado, sin fechas) y el motivo `CAL_FILA_ESTADO_FECHA`.
  - Lo dejé en `PARCIAL` porque falta una proyección: es lo honesto.
  - Si el usuario prefiere que sea solo informativo, basta con quitar el `d.motivo` en `paquete.rs`.
- **Cambio en una función compartida.** `vinculos::abrir_calendario` (archivo fuera de mi territorio) usa `leer_calendario`. Ahora recibe `Ok` con `advertencias` donde antes recibía un error.

### C5 · `historia` ↔ `historia_en_paquete` (D-04) · `descargador_ui.rs`
- Al marcar «Historia de la causa» se marca «Historia en el paquete». Si el usuario la desmarca después, se respeta.
- Hay un aviso ámbar siempre que la historia se lee sin entrar al paquete, también con la combinación guardada de una sesión anterior (fue el caso de la corrida real). Texto: «Las historias se guardarán en respaldo pero NO entrarán en Captura_CSMP.zip: el Asistente y Residencia no las verán.»
- No implementé «re-empaquetar desde `respaldo/` sin volver a descargar»: no estaba en el paso C5.

## Pruebas (C6)

| Prueba | Qué afirma |
|---|---|
| `flujo_paquete::planificador_lpt_reparte_17_tribunales_sin_que_una_pestana_supere_el_35_por_ciento` | Usa los conteos anónimos de la corrida: 34 consultas, 364 filas, 15 `SIN_RESULTADOS`, Concepción 133 + 7. Da 26 unidades en orden LPT, que suman 364. Las 15 vacías no se consultan. Concepción queda en 5 tramos de 1 página. Ninguna pestaña pasa del 35 %, contra 151 filas (41,5 %) del reparto estático. Lo no acreditado o con otro filtro entra completo. |
| `flujo_paquete::cola_lpt_completa_el_lote_aunque_caiga_una_pestana` | Con 4 pestañas y un SITFA paginado sintético (140, 30, 12, 5, 0, 3 filas), salen 12 unidades. La pestaña 2 cae tras 15 lecturas, su parte se traslada y el lote termina `COMPLETA`: 190/190 filas, 0 fallidas, **cada fila pedida una vez** (suma de lecturas = 190) y las 4 pestañas trabajaron. `bitacoras_partes` lleva 9 tramos y `partes_guardadas` los relee con peso 190. Se corrió 8 veces seguidas: estable. |
| (misma prueba, Fase 3) | Los 12 manifiestos, 9 de ellos tramos, pasan por `paquete::exportar_con`: 190 bitácoras con 190 ingresos distintos, sin repetidos ni perdidos. El único motivo es `BITACORA_ADVERTENCIA` (380, dos por fila), propio del popup ficticio, cuyo RIT y nombre visibles no son los del listado. Además, cinco fallas de identidad seguidas no se toman como pestaña caída. |
| `bitacoras::historico_y_calendario_reintentan_fallas_transitorias_sin_recordarlas` | 2 transitorias y luego la ventana: 3 pedidos, resultado idéntico. 3 transitorias: la fila 1 queda `HISTORICO_NETWORK` y la fila 2 vuelve a pedirla (4 pedidos). `HISTORICO_LINK` no se reintenta. El calendario se reintenta ante `CALENDAR_NETWORK`. |
| `bitacoras::historico_sin_rut_no_deja_pendiente_y_parte_invalida_se_informa` | `HISTORICO_RUT` no deja `HISTORICO_PENDIENTE` y genera una incidencia `HISTORICO_SIN_RUT`. `HISTORICO_TOPE` sí deja pendiente (contraste). Una parte 2 con `historico.json` dañado da `HISTORICO_RESPALDO_INVALIDO` con «parte 2» y «113, 121». |
| `lecturas::diferencia_declarada_3a_detecta_una_expectativa_alterada` | Prueba de mutación del comparador declarado: falla si se altera la fila apartada, si falta la advertencia o si se compara con la salida de Python. |
| `descargador_ui::historia_marcada_entra_al_paquete_y_avisa_si_queda_fuera` | Vínculo y aviso de C5. |
| Oráculos ajustados | `lecturas_iguales_a_python`: 35 casos, 2 declarados 3A, con conteo afirmado. `lote_de_bitacoras_igual_a_python`: 21/21, con `DECLARADAS` = `historico_falla`, `historico_sin_tabla`, `cal_enviado_guiones` afirmado por escenario. `oraculo_de_lecturas_detecta_un_error_alterado` usa ahora `cal_estado_desconocido`. |

Ejecutado en local (Windows) sobre `f978c85`. Su `app/` es el de esta rama antes de la corrección final. `git diff --name-only f978c85 84a2307 | grep -vE '^(residencia|docs)/'` no imprime nada. La corrección final se validó con `probar_app.sh rapido flujo_paquete` y `clippy --lib`, directamente en esta rama:
- `tools/probar_app.sh todo` pasa: lib **155**, bin **169**, instalador **4**, 0 fallas. Se omiten las pruebas de `FLOW_E3_PAQUETE`, como siempre.
- `cargo clippy --lib -- -D warnings`: 0 advertencias. En `--tests`, C1/C2 no agregan advertencias: 38 antes y después, medido contra C5, no contra la base `62f8efe`.
- `verificar_solo_lectura.py`, `inventario_escrituras.py` (119 en 25 archivos), `check_real_ids.py` y `check_contactos.py` pasan.
- CI: **sin correr**, porque la rama no está publicada (ver «Incidente»).

## Límites conocidos

- **Fallas sostenidas.** Con un histórico roto de forma sostenida, el reinicio por tribunal permite hasta 5 ventanas fallidas por tribunal o unidad, en vez de 5 por lote. Con plazos agotados y reintentos, eso puede alargar mucho la corrida.
- **Ingreso repetido entre tramos.** Dentro de una consulta subdividida, un ingreso repetido entre páginas de tramos distintos no se detecta durante la lectura; antes se detectaba en la misma consulta. Al unir, el histórico y la historia se unifican.
- **Listado que cambia.** `LISTADO_CAMBIO` es estricto: si SITFA agrega filas durante la corrida, el tramo no se lee y hay que crear un paquete nuevo.

## Texto propuesto

**ESTADO.md** (sección Descargador):
> Desde el 3-dic, la Fase 2 de «Consultar y crear paquete» con varias pestañas sigue estos pasos:
> - Planifica con los conteos de la Fase 1. Arma una unidad por consulta con registros, omite las vacías y divide en tramos de páginas de ~25 filas las de más de 25.
> - Reparte las unidades con una cola LPT.
> - Si una pestaña cae, otra retoma su parte con lo ya leído.
>
> El Ingreso Histórico y el calendario se reintentan dos veces ante fallas transitorias. El histórico conserva el código real de la extensión. Una fila sin RUT ya no deja el paquete `PARCIAL` (`HISTORICO_SIN_RUT` es informativa).
>
> «Historia de la causa» marca «Historia en el paquete» y avisa en ámbar si queda fuera. Falta CI y prueba en SITFA real.
>
> **Diferencias declaradas con Flow Python (03-dic):**
> - (a) 3A `CAL_FILA_ESTADO_FECHA`: una fila del calendario con estado y fecha de informe incoherentes se aparta y se conservan las demás proyecciones; Python rechaza el calendario completo. El calendario queda `PARCIAL`.
> - (b) El histórico guarda el código real de la extensión (`HISTORICO_LINK`, `HISTORICO_TIMEOUT`, `HISTORICO_NETWORK`…); Python anota `HISTORICO_RESPALDO_INVALIDO`.
> - (c) Las fallas seguidas del histórico se reinician al cambiar de tribunal; Python suspende tras 5 en todo el lote.
> - (d) Una falla transitoria agotada del histórico no se recuerda para otras filas de la persona.

**PLAN.md**: marcar D-01, D-02, D-03, D-04, D-06 y D-07 como implementados por el Agente C (pendiente CI). Anotar D-05 como «no aplica: caché por pestaña».

**Registro** (≤10 líneas):
> 03-dic · Agente C (Claude Code) · Descargador en paquetes grandes.
> - C1/C2: cola LPT por consulta y tramos de páginas, desde el resumen de la Fase 1, con traslado ante caída de pestaña.
> - C3: reintentos y códigos reales del histórico y del calendario; `HISTORICO_RUT` sin falso pendiente; parte de histórico inválida informada.
> - C4: 3A `CAL_FILA_ESTADO_FECHA`.
> - C5: aviso historia ↔ paquete.
> - Pruebas: planificador con los 17 tribunales (≤ 35 %), cola con pestaña caída (190/190), reintentos y `HISTORICO_SIN_RUT`; oráculos con 3+2 diferencias declaradas.
> - `probar_app.sh todo` en verde en local; CI pendiente.
