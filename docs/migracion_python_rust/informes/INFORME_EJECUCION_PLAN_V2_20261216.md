# Ejecución del plan de auditoría v2 · 16-dic-2026

## Firma

- Agente: coordinador y agentes A, B y C ejecutados en una sola sesión. Cada commit lleva su letra.
- Herramienta y modelo: Claude Code · Claude Opus 5.5.
- Identidad git: `Claude Code <noreply@anthropic.com>`, configurada solo en este clon.
- Clon: `Repo\waffle-impl` (desde `MatiGaete2023/waffle`).
- Rama: `estudio/integracion-auditoria-v2-20261216`, creada desde `3478f30`. Publicada con autorización del propietario (CA5: rama nueva desde la de integración). CI [49932642817](https://github.com/MatiGaete2023/waffle/actions/runs/49932642817) (Linux y Windows) y Residencia [49932642986](https://github.com/MatiGaete2023/waffle/actions/runs/49932642986) en verde sobre `f7b5306`.
- Commits de esta sesión:
  - `a5042c8` B0 · Coordinador
  - `a46264a` B1 · A
  - `99caff0` B12 · Coordinador
  - `023d6ae` B6 · C
  - `cb52e2e` B2 · A
  - `e057ef9` B3 · A
  - `1476261` informe y T08 aislada · Coordinador
  - `b6bde39` B4 · A
  - `d577dec` B8 · B
  - `47b8a87` B7a · C
  - `81fe476` B7b · A
  - `29b23a7` B11 · C
  - `5a9afcc` B10 · C
  - `ef9e543` B5 · A
  - `64c069c` T04, RIT ficticio · A
  - `8868d60` informe final, ESTADO y registro · Coordinador
  - `a071278` E3 y contraste Python registrados; CI Linux sin Residencia · Coordinador
  - `9489d70` B11, la ruta escrita a mano debe existir · C
  - `09617c0` firma con todos los commits · Coordinador
  - `2246957` B9 · B
  - `466a05c` B9, `.gitattributes` binarios · B
  - `d52bc3d` informe por B9 · Coordinador
  - `f7b5306` CI: Residencia con `standalone`; T02 omitida en el runner sin Excel · Coordinador
  - el commit que registra la CI en verde · Coordinador

## Línea base y reglas

- `git ls-remote` (16-dic): `estudio/integracion-residencia-resiliencia-20261203` sigue en `3478f30`, así que CA4 no
  tiene cambios.
- **CA5 (rama de publicación) sigue abierta.** Se siguió la recomendación del plan: la integración desciende de la rama
  de integración, no de la de paridad. Publicar (push), elegir la rama y correr la CI corresponde al propietario.
- Pruebas: datos sintéticos y `perfil_aislado` en las pruebas nuevas que leen el perfil.
- T08 corrió una vez sin aislar, antes del commit `1476261`. Pudo leer, sin modificarlas, las plantillas propias de
  `%APPDATA%\FlowRust\plantillas`. Desde ese commit corre aislada.
- No se escribió en `%APPDATA%\FlowRust` ni en `%LOCALAPPDATA%\FlowRust` del usuario. No se accedió a SITFA.

## Estado por bloque

`HECHO` = commit con CI en verde (CI [49932642817](https://github.com/MatiGaete2023/waffle/actions/runs/49932642817) (Linux y Windows) y Residencia [49932642986](https://github.com/MatiGaete2023/waffle/actions/runs/49932642986) en verde sobre `f7b5306`). La aceptación (§VII.8) es del propietario.

| Bloque | U | Estado | Evidencia |
|---|---|---|---|
| B0 CI | — | `HECHO` | Workflows con `estudio/integracion-**`, `crates/**` y `residencia/**`; pasos del crate y de Residencia; T00 abajo |
| B1 Excel↔Trabajo | U03, U14 | `HECHO` | T01 falló antes del cambio. Pasan T02 (Excel COM real sobre un consolidado sintético), T03, T04, T05, T06 y T20. Paridad sync 38/38 |
| B2 RES única | U04 | `HECHO` | T07; paridad sync 38/38 |
| B3 nomenclatura | U05 (CA1) | `HECHO` | T08; pruebas de nomenclatura existentes en verde |
| B4 fechas | U02, U06 | `HECHO` | T09 (lista explícita de divergencias más mutación), T10 |
| B5 saludo | U07 | `HECHO` | T11; verificador de textos en verde |
| B6 evidencia Centro | U08 | `HECHO` | T12 en el crate, V1 y V2 (la mutación falla). Residencia 84/84 |
| B7a paquete | U01 | `HECHO` | T13 (función y paquete del oráculo) |
| B7b Trabajo/Excel | U01 | `HECHO` | T13: Trabajo, XLSX y plan iguales; `meses < 4`; paquete antiguo |
| B8 actualizador | U13 | `HECHO` | T14; 10 pruebas del actualizador; instalador |
| B9 íconos | U09 | `HECHO`; diseño provisional (DP2) | T18; el exe lleva el recurso de ícono enlazado (comprobado en el binario). Diseño según la recomendación de DP2 («motivo común, color por edición»), reemplazable con `tools/generar_iconos.py`. El instalador con `SetupIconFile` se compila en la CI de entrega (no hay Inno Setup local) |
| B10 seis pestañas | U10 | `HECHO` | T15 con 1, 4 y 6 pestañas, caída de la 5 y de la 6, y límite global con puentes reales. Piloto SITFA: BLOQUEADO (DP5) |
| B11 carpetas | U12 | `HECHO` | T16; inventario de escrituras en verde |
| B12 navegación | U11 | `HECHO` | T17 y paleta |

**T19 (regresión general, local).**
- `tools/probar_app.sh todo` final: 171 (lib) + 190 (bin, incluidas las ignoradas y T02 con COM) + 4 (instalador).
  Las pruebas del ZIP de contexto E3 se omiten porque falta `FLOW_E3_PAQUETE`.
- Crate `flow-csmp`: 10. Residencia: 84 activas.
- `--all-targets` compila. `verificar_paquete` pasa sobre `completa.zip` y `parcial.zip`. El autodiagnóstico sale con
  `ok=true`.
- Verificadores en verde: `check_real_ids`, `check_contactos`, `verificar_textos_umbrales`, `inventario_escrituras`,
  `verificar_solo_lectura` (con autoprueba) y `verificar_referencia_python`.
- **Con la referencia Python** (venv en el scratchpad con `requirements/windows-py312.lock`; la referencia es el árbol
  del repo, que `verificar_referencia_python` iguala a `be9d9aee`):
  - `app/qa/generar_contexto_e3.py` y `esperado_contexto_e3.py` corrieron.
  - `todo` con `FLOW_E3_PAQUETE`, `FLOW_E3_HISTORIA` y `FLOW_E3_ESPERADO` pasó: 171 + 198 + 4. Incluye
    `a2_consignacion_p1_y_sesion`, `ui_trabajo_consigna_otro_programa_y_conserva`, los `contexto_e3_*` y el paquete C.
    Solo quedan fuera `velocidad_20000` y `exporta_mismo_lote_de_python`, que la CI también omite.
  - `app/qa/contrastar_bitacoras.py` pasó: 5 casos P2, 10 de V1 y legado, productos Excel y JSON iguales, e identidad
    discrepante.
- **No ejecutado en local:** la regeneración de oráculos de la CI. No se tocó `app/qa` ni `app/tests/datos`.
- **Pruebas E3 (lectura estática).** Todas abren con el corte 19/10/2026, el mismo de la sesión que guarda la prueba de
  UI. La recuperación por prefijo (D04, otro corte) no se activa entre ellas.

## T00 · conteo de los filtros (`-- <filtro> --list --include-ignored`, antes de B4)

| Filtro | Destino | Pruebas |
|---|---|---|
| `sincronizar` / `pruebas_sincronia` / `trabajo::` | bin | 16 / 4 / 28 |
| `copia_excel` / `productos::` / `preparados` | bin | 6 / 15 / 2 |
| `revision` / `captura_trabajo` / `actualizacion` | bin | 7 / 8 / 10 |
| `descargador_ui` / `correos` / `t17_` / `ui_paleta` | bin | 12 / 8 / 1 / 1 |
| `multiventana` / `flujo_paquete` / `piloto` / `paquete::` / `lecturas` / `preferencias` | lib | 14 / 23 / 3 / 31 / 8 / 5 |
| crate `flow-csmp` / `residencia` | — | 10 / 94 (84 activas) |

`producto_excel` selecciona 0 pruebas, así que no se usó como evidencia: T03, T07 y T20 lo cubren desde `sincronizar`.
La CI se disparó en la rama con los pasos del crate y de Residencia (T00 completa).

## Decisiones reabiertas y diferencias declaradas

- **D08 (reabierta, §VIII.4, por incompatibilidad).** La nomenclatura entrecomillada en la observación **editada**
  prevalece sobre los eventos del motor.
  - Motivo: la prueba existente de `trabajo.rs` exige que la edición humana gane sobre C10.
  - El resto sigue a D08: SIS, P_FINALIZADA, C10; luego la nomenclatura entrecomillada de la propuesta o del texto
    original de CT-07; luego la heurística.
- **B1.**
  - Los rechazos agregan `(fila N de Excel, campo X)` al texto de Python. El comparador del oráculo `sync` acepta solo
    ese sufijo.
  - Una sesión antigua con identificadores y sin base sigue a Python (conflicto en `NURUS_DECISIONES`). D03 rige sin
    sesión o al abrir el XLSX de Flow.
  - FECHA_OBS, TT y CC parten de una base vacía, porque Flow solo los escribe desde una edición humana.
- **B2/U04 · diferencia frente a Python.**
  - En filas automáticas, el XLSX nuevo y la copia preservada escriben en RES el primer tipo efectivo del motor.
  - `NURUS_DECISIONES` lleva `resolution="auto"` con la misma `resolution_cell`.
  - Python deja RES vacía. Una copia de Flow abierta en Python verá RES con un tipo.
- **B2.** En un `auto` estructurado, `resolution_cell` es la sugerencia. `equivalente` la normaliza a vacío, así que
  una copia de Python (celda vacía) y una de Flow (con la sugerencia) son la misma decisión.
- **B3/CA1.** El bloqueo de proyectos con `{{…}}` o sin NOMENCLATURA está en `generar_word_formato`, la ruta del
  producto. El constructor que contrastan los oráculos Word no cambia.
- **B4/U06.** La lista `DIVERGENCIAS_WORD` del comparador `word_tribunal` ajusta solo FECHA_RESOLUCION de PC_IE no
  Laja. El oráculo no se regeneró. DP3 queda anotada.
- **B5.** El plan contaba 7 plantillas con «Buen día:»; son 9, porque el informativo genera una por pestaña.
- **B6 · contraste Python (CI Windows).**
  - No se ejecutó. Sus casos usan `popup()`, que trae autor y texto y deja respuesta y fecha en «---». No hay
    advertencias de respuesta ni entradas sin texto, así que la clasificación no cambia.
  - Con advertencias solo de respuesta, Rust dice «Con observación» y Python «No verificable». Es lo pedido en U08.
- **B6/R11.** El filtro `con_aviso` de Residencia no cambia. Decide `completa` (la ausencia), que por D10 sigue
  exigiendo cero advertencias.
- **B7a.**
  - `centro_ultima_obs` y `centro_ultima_obs_estado` son columnas opcionales al final de `consultas` (DICCIONARIO.md).
  - `sin_ultima_observacion` las quita solo en los contrastes con Python: paquete, archivo_local y paquete de la
    interfaz.
- **B7b.** Además de `ULTIMA_OBS_CENTRO` se agrega `ULTIMA_OBS_CENTRO_ESTADO`, para distinguir la «última visible»
  (PARCIAL) y NO_CONSULTADA. Solo aparece en paquetes que traen las columnas de B7a.
- **B8.**
  - Una entrega Debug, sin secuencia, de otro canal o anterior no se anuncia. Queda en Ajustes > Actualizaciones con
    «Aplicar de todos modos…».
  - Existe una opción explícita de desarrollo.
  - El ejecutable anterior (`da7bc6b`) sigue anunciando cualquier huella distinta hasta que se instale el nuevo.
  - **Consecuencias operativas (R6), para las notas de la entrega:**
    - `canal` es el nombre de la rama. Cuando CA5 fije otra rama, la primera entrega de esa rama no se anunciará y
      habrá que aplicarla desde Ajustes > Actualizaciones («Aplicar de todos modos…»).
    - Las compilaciones Debug de la CI (sin `entrega=true`) nunca se anuncian, salvo con la opción de desarrollo.
    - Una compilación local (secuencia 0) no ordena entregas.
- **B0.** El job Linux prueba `flow-csmp`. Residencia corre en `informe-residencia.yml`, que ahora se dispara en ramas
  de integración y de agente y con cambios en `crates/**`. Su paso Linux se retiró: nunca se ejecutó en Linux.
- **D04, visible para el usuario.** Al abrir un archivo sin sesión del corte de hoy, Trabajo retoma la sesión guardada
  con su corte y lo avisa. Con varias sesiones, pide elegir. Queda anotado en ESTADO.
- **B10.** Límite global 16 = 4 × 4. Con 6 pestañas son 2 lecturas por pestaña (12 en total). El respaldo sin
  `resumen.json` subdivide 3×2 en 6 partes.
- **B12.** Los atajos Ctrl+número siguen el orden visual. Trabajo pasa de Ctrl+3 a Ctrl+4.

## Decisiones del propietario (16-dic-2026)

- **Mitigación U13.** Verificada: el exe viejo (`10c5d0f`) y su `SHA256.txt` ya estaban en
  `actualizaciones\aplicadas`. En `actualizaciones` y en la carpeta adicional de OneDrive no queda ningún candidato.
  No hubo que mover nada.
- **DP2.** Aprobado el ícono provisional de B9 (Flow azul, Integral verde, «F» con onda). Queda como definitivo.
- **DP5.** Autorizado un piloto acotado con 4 y 6 pestañas. Lo ejecuta el propietario en SITFA, en horario
  autorizado, comparando las métricas de §VII.6 (Flow no navega SITFA por su cuenta). El límite global sigue en 16
  hasta ver el resultado.
- **Entrega.** El propietario dará acceso con `gh` para lanzar `entrega=true` desde esta sesión.

## Pendiente del propietario

1. **Mitigación inmediata de U13 (B0).** Mover `flow_rust.exe` y `SHA256.txt` de
   `%LOCALAPPDATA%\FlowRust\actualizaciones` a su subcarpeta `aplicadas`, y revisar la «carpeta adicional». No pulsar
   «Aplicar» mientras tanto. No se hizo desde esta sesión.
2. ~~CA5 y publicación~~ (hecho: push autorizado; CI en verde). Queda: lanzar la entrega con `entrega=true` (workflow_dispatch) para el exe Release, el instalador con ícono y el `SHA256.txt` con secuencia. Elegir la rama y autorizar el push de `estudio/integracion-auditoria-v2-20261216`. Después,
   confirmar la CI: Linux, Windows, crate, Residencia y contraste Python.
3. **DP2**: aprobar o reemplazar el ícono provisional de B9 (Flow azul, Integral verde, «F» con onda). **DP5**: piloto SITFA con 6 pestañas.
4. **Protocolo de aceptación §VII.8**, con respaldo previo. Avisar en las notas de la entrega (R10): los proyectos
   preparados antes de actualizar aparecen una vez «desactualizados», así que conviene generar antes los Word
   pendientes.
5. CA1–CA3 siguen dependiendo de datos del propietario.

## Texto propuesto para ESTADO, PLAN y registro

ESTADO y registro van en el commit de este informe. PLAN no cambia: las decisiones vigentes del usuario siguen igual y
DP1–DP7 quedan en el plan de auditoría v2.
