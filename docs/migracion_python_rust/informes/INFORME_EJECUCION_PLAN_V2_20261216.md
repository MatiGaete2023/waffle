# Ejecución del plan de auditoría v2 · 16-dic-2026

## Firma

- Agente: coordinador y agentes A, B y C ejecutados en una sola sesión (letra en cada commit).
- Herramienta y modelo: Claude Code · Claude Opus 5.5.
- Identidad git: `Claude Code <noreply@anthropic.com>` (configuración local del clon).
- Clon: `Repo\waffle-impl` (desde `MatiGaete2023/waffle`).
- Rama: `estudio/integracion-auditoria-v2-20261216`, creada desde `3478f30`. **No publicada**: ver CA5.
- Commits: se listan en «Estado por bloque».

## Línea base y reglas

- `git ls-remote` (16-dic): `estudio/integracion-residencia-resiliencia-20261203` sigue en `3478f30`, así que CA4 no
  tiene cambios.
- CA5 (rama de publicación): queda la recomendación del plan. La integración desciende de la rama de integración, no
  de la de paridad. No se publicó nada: publicar es una decisión del propietario.
- Pruebas: datos sintéticos y `perfil_aislado` en las pruebas nuevas que leen el perfil.
- Corrección: antes de aislarla, T08 corrió una vez sin `perfil_aislado`. Pudo leer sin modificar las plantillas
  propias de `%APPDATA%\FlowRust\plantillas` (solo lectura). Desde el commit de corrección corre aislada.
- No se escribió en `%APPDATA%\FlowRust` ni en `%LOCALAPPDATA%\FlowRust` del usuario. No se accedió a SITFA.

## Estado por bloque

| Bloque | Estado | Commit | Evidencia |
|---|---|---|---|
| B0 CI | Implementado; CI PENDIENTE (sin publicar) | `a5042c8` | Workflows con `estudio/integracion-**`, `crates/**`, `residencia/**`; pasos del crate y de Residencia |
| B1 Excel↔Trabajo | Validado localmente | `a46264a` | T01 falló antes del cambio («identidades ajenas o vacías»). Pasan T02 (Excel COM real), T03, T04, T05, T06 y T20. Paridad sync 38/38 |
| B12 Residencia junto a Meta 4 | Validado localmente | `99caff0` | T17 + paleta |
| B6 evidencia Centro | Validado localmente | `023d6ae` | T12 en el crate, V1 y V2 (la mutación al comportamiento anterior falla). Residencia 84/84. Revisión en app: 44 pruebas |
| B2 RES única | Validado localmente | `cb52e2e` | T07; paridad sync 38/38 |
| B3 nomenclatura | Validado localmente | `e057ef9` + corrección | T08; las pruebas existentes de nomenclatura siguen en verde |

`tools/probar_app.sh todo` después de B3: 184 + 167 + 4 en verde, incluidas las ignoradas y T02 con Excel COM. Las
pruebas del ZIP de contexto E3 se omiten porque falta `FLOW_E3_PAQUETE`.

## T00 · conteo de los filtros (`-- <filtro> --list --include-ignored`)

| Filtro | Destino | Pruebas |
|---|---|---|
| `sincronizar` | bin | 16 |
| `pruebas_sincronia` | bin | 4 |
| `trabajo::` | bin | 28 |
| `copia_excel` | bin | 6 |
| `productos::` | bin | 15 |
| `preparados` | bin | 2 |
| `revision` | bin | 7 |
| `captura_trabajo` | bin | 8 |
| `t17_` / `ui_paleta` | bin | 1 / 1 |
| `actualizacion` | bin | 10 |
| `descargador_ui` | bin | 12 |
| `correos` | bin | 8 |
| `multiventana` | lib | 14 |
| `flujo_paquete` | lib | 23 |
| `piloto` | lib | 3 |
| `paquete::` | lib | 31 |
| `lecturas` | lib | 8 |
| `preferencias` | lib | 5 |
| crate `flow-csmp` | — | 10 |
| `residencia` | — | 94 (84 activas) |

`producto_excel` selecciona 0 pruebas en bin: no se usa como evidencia. Lo cubren T03, T07 y T20, que están en
`sincronizar`. La parte de T00 que dice «CI se dispara en la rama» queda PENDIENTE hasta que se publique.

## Decisiones reabiertas y diferencias declaradas

- **D08 (reabierta, §VIII.4 por incompatibilidad).** La nomenclatura entrecomillada en la observación **editada** por
  la persona prevalece sobre los eventos del motor. Motivo: la prueba existente de `trabajo.rs`, que el plan exige
  mantener en verde, espera que la edición «Ingreso informe de diagnóstico» gane sobre C10. El resto de la precedencia
  sigue a D08: evento SIS, P_FINALIZADA y C10; luego la entrecomillada en la propuesta o en el texto original de CT-07;
  luego la heurística.
- **B1.** Los rechazos de «Actualizar desde Excel» agregan `(fila N de Excel, campo X)` al texto de Python. El
  comparador del oráculo `sync` acepta ese sufijo y nada más.
- **B1.** Una sesión antigua con identificadores y sin línea base sigue el comportamiento Python: conflicto en
  `NURUS_DECISIONES`. La base de la propia copia (D03) se usa solo cuando no hay sesión o al abrir el XLSX de Flow.
- **B1/D03.** FECHA_OBS, TT y CC parten de una base vacía, porque Flow solo los escribe desde una edición humana.
- **B2.** En un `auto` estructurado, `resolution_cell` es la sugerencia del motor. `equivalente` la normaliza a vacío,
  así que una copia de Python (celda vacía) y una de Flow (celda con la sugerencia) son la misma decisión.
- **B3/CA1.** El bloqueo de proyectos con `{{…}}` o sin NOMENCLATURA está en `generar_word_formato`, la ruta del
  producto. El constructor interno que contrastan los oráculos Word de Python no cambia.
- **B6/R11.** El filtro `con_aviso` de Residencia no cambia. Decide `completa` (la conclusión de ausencia), que por D10
  sigue exigiendo cero advertencias. La existencia le llega por `Revision::acredita_centro`.
- **B6 · contraste Python (CI Windows).** No se ejecutó en local. Los casos de `contrastar_bitacoras.py` usan el
  fixture `popup()`, que trae autor y texto y deja respuesta y fecha en «---». No generan advertencias de respuesta ni
  entradas sin texto, así que la clasificación no cambia. Para paquetes con advertencias solo de respuesta, Rust dice
  «Con observación» donde Python dice «No verificable». Es la diferencia pedida en U08.
- **B12.** Los atajos Ctrl+número siguen el orden visual. Trabajo pasa de Ctrl+3 a Ctrl+4, y lo mismo las vistas que
  siguen a Residencia.
