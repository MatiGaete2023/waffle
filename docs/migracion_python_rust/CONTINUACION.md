# Continuación · relevo del orquestador

## Punto de retomada · 4 de diciembre de 2026

- Repositorio `MatiGaete2023/waffle`. En este equipo, el clon es `D:\cmgaete\Downloads\Morph\waffle`. Se trabaja en `estudio/integracion-residencia-resiliencia-20261203`. La promoción a `estudio/paridad-python-rust-20261119` **espera la orden del usuario** («No, todavía», 3-dic).
- Orquestador: Claude Code. Commits con `Agente: Orquestador · Claude Code`.
- Fuente vigente: [Estado](ESTADO.md), [plan](PLAN.md), [plan técnico de la tanda](informes/INFORME_AUDITORIA_Y_PLAN_MULTIAGENTE_20261203.md) y [registro](REGISTRO_IMPLEMENTACION.md). Informes de la tanda: [A](informes/AGENTE_A_20261203_correos_residencia_ui.md), [B](informes/AGENTE_B_20261203_residencia_duplicados.md) y [C seleccionado](informes/AGENTE_C_20261203_descargador_lotes.md).
- Herramientas en este equipo: sin `gh`. El workflow se lanza a mano desde GitHub (Actions → «Flow Rust local · Windows» → «Run workflow», rama de integración, `entrega=true`), porque el disparador `push` solo cubre `estudio/paridad-python-rust-20261119` y `estudio/agente-**`. El estado de un run se lee sin sesión en `https://api.github.com/repos/MatiGaete2023/waffle/actions/runs/<id>`.

### Sesión del 4 de diciembre

1. Corrida real CSMP con 2 pestañas, sin historia: COMPLETA en 4 min 38 s. Leyó 966 bitácoras y el paquete conservó 280: la Fase 2 lista todas las medidas y CSMP consulta las por vencer («4») y vencidas («5»). Todas las partes pesaron 25, así que una pestaña quedó 2 min ociosa. La protección se activó 90 veces (9 lecturas de 11–15 s).
2. Implementado: la Fase 2 lee solo los ingresos verificados de la consulta inicial (arreglo 1); los pesos suman los registros de los filtros de medidas (arreglo 2); y la decisión **R9** del usuario: solo en las filas de la descarga de medidas por vencer (reporte 4) o vencidas (reporte 5), los textos de medida vencida y por vencer dicen el correo al Tribunal. No reemplaza la regla general.
3. CI con `entrega=true` verde: [47371251010](https://github.com/MatiGaete2023/waffle/actions/runs/47371251010), commit `39fa31f`, que además corrige la etiqueta de Chrome de la extensión a 2.13.1, `flow_rust.exe` SHA-256 `81e2399e30b563d2a43f78e801799b742a02fbd4e0c0ed5d3c21003b22f5c456`. Pendiente: nueva corrida real con `telemetria_descarga.json` (mirar `filas_fuera_de_seleccion` y la duración de la fase de bitácoras). La protección adaptativa no se tocó: suavizarla es decisión del usuario.

4. Nueva corrida real (4 pestañas, 17 tribunales): bitácoras en 1171 s. La pestaña 3 pareció caída a los 0 s (falsa desconexión tras una historia de 75 s) y dejó SITFA bloqueado. Implementado: código de la caída en la telemetría, segunda oportunidad de 30 s con sondeo, aviso `TAB_RELEASED` a la página de conexión y extensión **2.13.2**; pesos de tramos con 100 filas por página; las fallas de historia ya no bajan la pestaña entera a una lectura (puente y extensión). Detalle en el [registro](REGISTRO_IMPLEMENTACION.md). CI con `entrega=true` verde: [47383286818](https://github.com/MatiGaete2023/waffle/actions/runs/47383286818) (commit `da7bc6b`, `flow_rust.exe` SHA-256 `e5e8d77b9844d1fc304e7f9598fdbb009a73295b74e9c12f6bf15f3bd1ab24f2`; la corrida 47381677975 de `1d139cc` queda descartada). Pendiente: «Recargar» la Integral 2.13.2 y otra corrida real (mirar `desenlace`/`codigo` en `respaldo/telemetria_reparto.json`). La historia misma sigue a una lectura por sus umbrales de lentitud (4 s y 8 s): subirlos es decisión del usuario.

### Sesión del 3 de diciembre

1. Rama publicada (`ec2f71a`) y [CI #29](https://github.com/MatiGaete2023/waffle/actions/runs/47173929134) con `entrega=true` en verde sobre `83ba8d6`. El usuario revisó y descargó las capturas.
2. Primera corrida real multipestaña con historia: más de 30 minutos y paquete rechazado por el contrato (`calendarios, registro N: Cobertura de fila incompatible con su consulta`). Causa: las filas de un calendario con una fila apartada por 3.A declaraban `COMPLETA`. Corregido en `ad55c61`.
3. En el mismo commit: telemetría anónima por paquete (`telemetria_descarga.json`, `telemetria_lecturas.json` por parte y `respaldo/telemetria_reparto.json`), Modo Rápido con tope 4 y pausa mínima 100 ms (extensión 2.13.1) y limpieza A-03 (0 advertencias).
4. Documentación al día: estado, plan y relevo reescritos. Los documentos reemplazados pasaron a `historico/`: la Tanda 3, la revisión y el análisis del 24-nov, y el relevo del 26-27.

### Hallazgos de la corrida real (solo conteos y tiempos)

- La Fase 2 con 4 pestañas terminó todas sus partes. La parte más pesada, con 100 filas, fijó el tiempo total: unos 4 min de bitácoras y unos 17,5 min de historia.
- Las páginas de historia pesan 1–7 MB y tardan 5–70 s. La protección deja esa pestaña en una lectura, así que el tope 4 acelera bitácoras y calendarios, pero no la historia.
- El armado del paquete tardó 268 s.
- La protección no se veía en pantalla. Ahora queda en `telemetria_lecturas.json` (`veces_a_una_lectura`, `lentas_4s`, `degradaciones`).

### Evidencia local de esta sesión

| Criterio | Evidencia |
|---|---|
| Contrato 3.A | `calendario_con_fila_apartada_y_proyecciones_validas_pasa_el_contrato` (calendario `PARCIAL`, todas sus filas `PARCIAL`, incidencia `CAL_FILA_ESTADO_FECHA`). El respaldo real (una copia) se reempaquetó y validó. |
| Telemetría | Asertos en `bitacoras_repartidas_entre_pestanas…` (2 partes, 6 registros, `trabajo` por pestaña, `sesion` por parte, ZIP válido con 18 filas de registros) y `el_error_no_lleva_la_ruta_del_paquete`. Un barrido de la telemetría real no encontró rutas, RIT, RUT ni correos. |
| Modo Rápido | `despacho_tope_cuatro_y_degradacion` y la estadística de `PausaAdaptativa` (31 lecturas, 2 fallidas, 2 lentas, 1 muy lenta, 1 degradación, pausa máxima 2000 ms). La extensión exige `Math.min(4,task.parallel)`. |
| Batería | `tools/probar_app.sh todo` sin `FLOW_E3_PAQUETE`: 160 de biblioteca, 172 del ejecutable y 4 del instalador. Clippy de biblioteca y los 6 verificadores en verde; `inventario_escrituras` clasifica las 3 escrituras de telemetría. |

### Qué queda

1. ~~CI de la rama con `entrega=true`.~~ **Hecho:** [run #30](https://github.com/MatiGaete2023/waffle/actions/runs/47193165678) sobre `36f4949`, `linux` y `validar` en verde; `flow_rust.exe` SHA-256 `9b1da756854b506994a96e87d7588457be39fc03b301b02b89a7176c40c0941b`. Contrato 3.A corregido, telemetría y tope 4 / 100 ms quedan `HECHO`.
2. **Nueva corrida real del usuario.** Actualizar el `.exe`, «Recargar» la Integral 2.13.2 y rehacer el paquete fallido con «Re-empaquetar desde respaldo…». Pedir solo `telemetria_descarga.json`.
3. ~~Velocidad de la historia.~~ El usuario eligió repartir historias enteras entre pestañas; quedó implementado (`AyudaHistoria` en `historia.rs` y las pestañas libres en `bitacoras_repartidas`). CI [run #31](https://github.com/MatiGaete2023/waffle/actions/runs/47203711828) en verde (`fcc38ae`, SHA-256 `57e29805a88a77327a8938ea27c17ba4aca323157c25a8bf17e1949fd57e4e39`). Falta medirlo en la corrida real con `historias_leidas_por_otra_pestana`; si `historia_ayuda_por_pestana` muestra fallas sin historias pedidas, SITFA bloquea a la pestaña ayudante. Riesgo a vigilar: las pestañas comparten la sesión de SITFA.
4. **Promoción en espera.** Al recibir la orden, volver a verificar las puntas de las dos ramas (la de destino era `d2c245e`, ancestro de la integración), avanzar sin `--force` y verificar su CI.
5. **Contraste con SITFA y Office y acta**, a cargo del usuario. `ACEPTADO` solo en el acta.

### Reproducción del contexto E3

Usar un checkout o un archivo de la referencia indicada en [Verificación](VERIFICACION.md). En este equipo, los paquetes sintéticos y la expectativa quedaron en `app/target/auditoria-e3-3ca9baf/datos-exactos/`. Las capturas están en `app/target/auditoria-e3-3ca9baf/capturas/`. Si se cambia de equipo, las salidas de `target/` se regeneran.

## Procedimiento de revisión e integración

1. Leer el informe: firma completa y línea `Agente: <letra> · <herramienta>` en cada commit (`git log --format='%h %s | %(trailers:key=Agente,valueonly)'`). Confirmar con `git diff --stat` que solo tocó sus archivos.
2. Verificar la CI directamente (`gh run list` / `gh run view`), nunca solo la cita del agente: `linux` y `validar` en `success`, y «Regenerar los oráculos» **corrido** (no «skipped») cuando el cambio toca oráculos o referencia.
3. Si hubo cambios de oráculos, regenerar en Linux el oráculo del encargo dos veces y exigir bytes idénticos al versionado.
4. Integrar en la rama de destino que fije el usuario (hoy la de integración; la promoción a `estudio/paridad-python-rust-20261119` espera su orden). Correr `tools/probar_app.sh todo`, `cargo clippy --manifest-path app/Cargo.toml --locked --lib -- -D warnings` y los 6 verificadores estáticos (`inventario_escrituras`, `verificar_solo_lectura`, `verificar_referencia_python`, `check_real_ids app/src`, `check_contactos app/src`, `verificar_textos_umbrales`) más `check_links.py`.
5. Actualizar `ESTADO.md`, `PLAN.md` y `REGISTRO_IMPLEMENTACION.md` (entrada de 10 líneas como máximo) y publicar. Recién con la CI de Windows en verde en la rama principal el encargo queda `HECHO`.
6. Lo ambiguo lo decide el orquestador y lo registra como revertible en `PLAN.md`. Solo se pregunta al usuario lo que cambie reglas o textos judiciales (tandas de opción múltiple, máximo 4).

## Lecciones operativas

- **Generadores deterministas e independientes del sistema:**
  - escribir bytes y normalizar a LF el JSON o texto antes de pasarlo a base64;
  - `Path(tmp).resolve()`, porque Windows entrega `RUNNER~1`;
  - `as_posix()` y `sorted(rglob(...))`;
  - en ZIP y docx, `ZipInfo.create_system = 3` y fecha fija; docx con `ZIP_STORED`;
  - importar `generar_lote`, que trae reloj fijo y `write_text` con LF;
  - sin horas locales;
  - si Python se comporta distinto por sistema (separadores `\`), emular Windows en el generador.
- Venv local para regenerar oráculos: `python3.12 -m venv --system-site-packages` (con `python3-tk` instalado), más `openpyxl pandas docxcompose python-docx xlrd lxml pillow numpy reportlab pytest icalendar`.
- Un agente sin checkout válido no arranca: cada prompt empieza con el paso 0 (clon con `origin` `MatiGaete2023/waffle`, rama y commit verificados, o `BLOQUEADO`).
- Un ejecutor por letra y un solo orquestador activo; si hay dos, chocan `ESTADO`, `PLAN` y `REGISTRO`.
- `check_contactos` rechaza direcciones con aspecto real en pruebas: usar `example.test`.
- No hacer trabajo pesado en cada cuadro de la interfaz (`BackgroundJob<T>`).
- Clippy se corre con `--lib -- -D warnings`.

El reparto con tres agentes del 26-27 de noviembre está en [historico/CONTINUACION_hasta_20261127.md](historico/CONTINUACION_hasta_20261127.md).
