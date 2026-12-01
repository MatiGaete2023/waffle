# Cierre del plan «Descargador SITFA»: multipestaña, Lite con ambas extensiones y opciones de Integral (01-dic-2026)

## Firma

- Ejecutó: Claude (Claude Code, modelo Sonnet 5.5, con revisor Opus 5.5), a pedido del usuario.
- Copia de trabajo: carpeta local sin git, idéntica al commit `fcacff7` salvo tres informes del 01-dic. Los cambios se publicaron después en `estudio/paridad-python-rust-20261119` (el commit que incluye este informe).
- Tras compilar el ejecutable local, el usuario informó que le funcionó. No es un acta ni marca nada como aceptado.
- Plan ejecutado: el entregado por el usuario sobre [DIAGNOSTICO_MULTIPESTANA_XLS_20261201.md](DIAGNOSTICO_MULTIPESTANA_XLS_20261201.md) y [REVISION_TECNICA_DESCARGADOR_20261201.md](REVISION_TECNICA_DESCARGADOR_20261201.md).
- Datos: solo sintéticos.

## Estado por objetivo

Según `AGENTS.md`, ninguno puede pasar a `HECHO` sin commit y CI en verde. Todos quedan **implementados en local; pendientes de commit, CI y prueba en SITFA real**.

| Obj. | Estado local | Prueba que lo afirma |
|---|---|---|
| O1 | Implementado | `multiventana::…::cuatro_pestanas_una_plantilla_no_cruzan_xls` (17/17, ambos caminos) y `piloto::…::piloto_cuatro_pestanas_una_plantilla_no_cruzan_xls`. Antes del arreglo fallaban con «no coinciden» (4/17 y 0/12). |
| O2 | Implementado | `solo_el_tramo_busqueda_excel_se_turna_y_las_pausas_corren_en_paralelo`, `dos_plantillas_avanzan_a_la_vez` |
| O3 | Implementado | `puente::…` (texto por código), `una_consulta_con_xls_http_guarda_motivo_y_mensaje`, `extension::…` |
| O4 | Implementado | `la_version_de_la_extension_se_valida_por_rango` |
| O5 | Implementado | `lite_admite_su_extension_y_la_integral_desde_2_11`, `lite_entrega_la_misma_salida_con_extension_lite_e_integral`, `ui_lite_con_extension_integral_habilita_la_descarga` |
| O6 | Implementado; **con PDF de vacías usa una sola pestaña** | `solo_lite_en_cuatro_pestanas_entrega_lo_mismo_que_en_una`, `un_lote_lite_se_reparte_solo_si_la_conexion_lo_admite`, `ui_solo_documentos_lite_persiste_y_no_vale_en_carga` |
| O7 | Implementado | `paquete_sin_bitacoras_no_las_lee_y_queda_marcado`, `un_paquete_sin_bitacoras_se_abre_con_el_aviso`, `sin_bitacoras_el_oido_informa_sin_dato_en_vez_de_proponerlo` |
| O8 | Implementado | `la_ventana_de_reutilizacion_se_respeta_en_sus_limites`, `reutiliza_otro_lote_informa_conteos_y_relee_lo_alterado`, `paquete_con_reutilizacion_informa_conteos_y_no_relee`; el escenario `reutilizar_de_otro_lote` volvió al oráculo de bitácoras |
| O9 | Implementado, salvo `quick-xml` (D4) | `mover_nunca_reemplaza_un_destino_aparecido_despues_de_comprobarlo`, `un_archivado_que_falla_produce_el_aviso`, `una_tabla_sin_una_cabecera_devuelve_su_codigo` |

## Bloqueado o pendiente

| Punto | Motivo |
|---|---|
| **A7.3** (multipestaña con PDF de vacías) — `BLOQUEADO` | Falta comprobar en Chrome real la captura entre pestañas. A7.1 (vista en turno) y A7.2 (una captura a la vez) están hechos y probados con el simulador; la condición `!opciones.evidencia` de `lote::ejecutar` se conserva. |
| **0.3** (prefijo del XLS) | Comprobación del usuario en SITFA real. Sin resultado. El turno funciona sea por usuario o por sesión. |
| **F3** (CI y `.exe`) | La CI corre al publicar; revisar su resultado antes de marcar `HECHO`. El `.exe` de entrega de la CI se pide aparte (`entrega=true`). |
| **D4 `quick-xml` 0.42** | Exige cambios de código en `flow-meta4` (22 errores al compilar). Queda en 0.41. `flow-productos` sigue en `rust_xlsxwriter` 0.102 (no estaba en el alcance). |
| Árboles congelados | `verificar_referencia_python` se corre en el clon antes de publicar. No se editaron `descargador/`, `src/`, `tests/`, `descargador_lite/`, `META4_Bitacoras/` ni `anonimizador/`. |
| **F5** | Lista de comprobación del usuario (abajo), sin marcar. |

## Brecha conocida: copias anonimizadas

El Anonimizador reconstruye el manifiesto de una captura con una lista fija de campos (`rust/crates/flow-anonimo/src/archivos.rs`, bloque `Archivo::Captura`), así que **la copia anonimizada de un paquete sin bitácoras pierde la marca** `bitacoras.estado = "OMITIDA_POR_USUARIO"`. En esa copia el Asistente no muestra el aviso y vuelve a proponer el oído como en un paquete sin la casilla (incumple O7 para esas copias; el original no cambia). No se corrigió porque `rust/` solo podía tocarse para alinear versiones. Propuesta, con permiso: agregar al manifiesto reconstruido el campo `bitacoras` del original cuando exista, con su prueba en `app/src/anon.rs`.

## Archivos modificados

- `app/`: `Cargo.lock`; en `src/`: `actualizacion.rs`, `captura.rs`, `captura/revision.rs`, `copia_excel.rs`, `descargador.rs`, `descargador_ui.rs`, `descargador_ui/piloto.rs`, `motor.rs`, `motor/historia.rs`, `personalizar.rs`, `revision_ui.rs`, `trabajo.rs`, `ui.rs`, `util.rs`; en `src/descargador/`: `bitacoras.rs`, `extension.rs`, `extension_integral/{conexion.js,manifest.json,pagina.js}`, `flujo_csmp.rs`, `flujo_paquete.rs`, `historia.rs`, `lecturas.rs`, `lote.rs`, `meta4.rs`, `multiventana.rs`, `paquete.rs`, `piloto.rs`, `preferencias.rs`, `puente.rs`, `sitfa_ficticio.rs`, `xls.rs`.
- Fuera de `app/`: `rust/crates/flow-meta4/Cargo.toml`, `rust/crates/flow-anonimo/Cargo.toml`, `rust/Cargo.lock`, `tools/inventario_escrituras.py`, `README.md` y en `docs/migracion_python_rust/`: `ESTADO.md`, `PLAN.md`, `REGISTRO_IMPLEMENTACION.md`.
- Compilar dejó las carpetas `app/target/` y `rust/target/`; son salida de compilación.

## Verificación

- Línea base (`probar_app.sh rapido descargador`): 124 + 17.
- Final (`probar_app.sh todo`): 151 + 166 + 4 en verde; se omiten las 10 de siempre (ZIP de Flow Python sin `FLOW_E3_PAQUETE`, `velocidad_20000`, `exporta_mismo_lote_de_python`). Las pruebas de varias pestañas, que miden solapamientos, se repitieron 5 veces sin fallas.
- `flow-meta4` y `flow-anonimo` (como en la CI) en verde; `cargo check -p flow` compila.
- Verificadores: `verificar_solo_lectura` (y autoprueba), `inventario_escrituras`, `verificar_textos_umbrales`: pasan. `check_real_ids` y `check_contactos`: pasan sobre los archivos modificados, en un repositorio temporal.
- `inventario_escrituras.py` se actualizó: `util.rs` 8, `copia_excel.rs` 6 y `multiventana.rs` 1.

## B1 · Compatibilidad de comandos Lite ↔ Integral (lectura del código)

| Comando | Lite envía | Integral | Ajuste |
|---|---|---|---|
| `catalog` | `screen` | Mismas claves; Carga agrega las suyas, que Lite no pide | No |
| `capabilities` | — | Otro `tipo` y más protocolos | Rust acepta subconjunto (`search_and_download`, `pdf_seleccion`, `pdf_copia_fija`), `escritura_rus: false` y versión ≥ 2.11.0 |
| `lock` / `unlock` | sin `flow_scope` | Sin ámbito: no guarda caché | No |
| `prepare` | `selection` **sin** `start`/`end` fuera de Carga, `dates`, `keep_filters` | Solo lee `start`/`end` en Carga | No (B3 innecesario) |
| `search`, `download` | `pairs`, `url` | Igual | No |
| `search_and_download` | `pairs`, `index_dom`, `template` | Igual | No |
| `navigate` | `screen` | Igual (admite además Carga) | No |
| `evidence_open/show/capture/close` | `pairs`, `label`, `context`, `digest` | Igual | No |

`descargador_lite/extension` no se tocó.

## C2.5 · Reglas del Asistente tocadas (solo con `bitacoras.estado = OMITIDA_POR_USUARIO`)

| Lugar | Antes (sin entradas) | Con la marca |
|---|---|---|
| `motor.rs::oido` (`COMUN.OIDO`) | Propone la constancia del oído | No la propone; marca `SIN_DATO_BITACORA` |
| `motor/historia.rs::reitera` (curador, sin ficha, sin ficha FAE) | Sugerencia original | **Conserva** la sugerencia (sale del dato de RUS) y marca `SIN_DATO_BITACORA`: no se sabe si ya se hizo |
| `captura/revision.rs::clasificar` | «Sin bitácora asociada…» | «Sin dato de bitácora: el paquete se descargó sin bitácoras.» |
| `trabajo.rs::analizar` | — | Aviso «Paquete sin bitácoras (omitidas al descargar).» |

Las reglas basadas en historia e histórico (novedad de trámites, búsqueda, prórroga, oído por historia, otro programa) no pueden activarse: sin bitácoras el flujo fuerza historia e histórico apagados, así que el paquete no trae esos datos. Umbrales y `textos_base.json` sin cambios.

**A confirmar por el usuario:** el criterio de las dos primeras filas (suprimir el oído, conservar la sugerencia reiterable).

## Desviaciones respecto del plan

1. **Clave del turno en Seguimiento.** El plan pedía `plantilla.unwrap_or("*")`, pero en Seguimiento la plantilla solo se conoce al responder y `"*"` impediría A2.7. Se usa pestaña + modalidad. Si dos claves devuelven la misma plantilla, se pasa a un turno único; el reintento A3 cubre esa transición. 0.3 y los nombres reales de plantilla permiten confirmarlo.
2. **Turnos** es una cola por clave (en orden de llegada y cancelable) en vez de `Mutex<BTreeMap<…>>`.
3. **A3:** el Excel se coteja en el hilo principal fuera del turno; si no coincide se repite una vez con el turno tomado hasta recibirlo.
4. **B6.2:** el lote no consulta `capabilities`; la paridad se prueba entre el camino `search`+`download` y `search_and_download`, más las pruebas de `comprobar_extension`.
5. **C1:** el plan Lite se deriva con `PlanLote::para_lite()` (la prueba afirma que es igual a `planificar(Lite)`). En varias pestañas el `resumen.json` Lite no lleva `medidas` (quedan en cada verificación) y las carpetas `Pestana-N` se quitan solo si el lote queda VALIDADO.
6. **C2.1 / C3.3:** `bitacoras`, `reutilizar` y `reutilizar_horas` se escriben en el control solo si difieren del valor por omisión (igual que `rapido`; conserva la paridad con Python).
7. **C2.4:** `contracts/` no se modificó ni se subió la versión: el esquema ya admite campos adicionales en el manifiesto.
8. **C3:** se revisan hasta 40 lotes previos (antes 10) y también `respaldo/bitacoras-parte-N/`. Con lecturas reutilizables no se anticipan lecturas (Modo Rápido secuencial en ese lote).
9. El botón suelto «Leer bitácoras del lote» sigue disponible aunque la casilla esté desmarcada (acción explícita); respeta la casilla de reutilización.
10. **O3:** las fallas de `prepare` por opción o filtro no disponibles siguen llegando como `SITFA_TASK` (con texto propio, «causa no identificada»): el plan definió códigos solo para cierre de red, XLS, ocupado, estructura y plazo.
11. **D3:** los demás `unwrap` protegidos de `lecturas.rs` pasaron a `expect` con su motivo para que la regla de clippy quede limpia. Sin prueba nueva en `meta4.rs` (la modalidad desconocida se filtra antes).

## Para el usuario

Extensión Integral **2.12.0**: en Flow pulsa «Instalar extensión…» y en `chrome://extensions` pulsa «Recargar». No hace falta reinstalar Flow.

### Lista de comprobación en SITFA real (la firma el usuario)

- [ ] Previo (0.3): Seguimiento en dos pestañas; comparar solo el prefijo de `/sitfa/reportes/<prefijo>_<plantilla>.xls`. Anotar también la parte `<plantilla>` por pestaña y modalidad.
- [ ] 17 tribunales × Espera × Residencia en 4 pestañas → VALIDADA 17/17; comparar el tiempo con 1 pestaña.
- [ ] A7.3: en dos pestañas de una misma ventana, comprobar la captura del PDF (hoy ese lote usa una sola pestaña).
- [ ] Descargador Lite conectado con la extensión Integral.
- [ ] «Solo documentos Lite» en 4 pestañas (sin PDF de vacías) → carpeta con forma de descarga Lite.
- [ ] «Consultar y crear paquete» sin «Leer bitácoras» → el Asistente abre el paquete con el aviso.
- [ ] «Reutilizar bitácoras» (12 h) tras otro paquete → informa N reutilizadas y termina antes.
- [ ] Cerrar la sesión SITFA a mitad de un lote → mensaje con causa y `motivo` en la verificación.
