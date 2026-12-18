# Estado de Flow Rust

## Reglas OBS del 18-dic-2026 sobre Cuaderno · 64 decisiones y riel sin solaparse

**HECHO (`3ad659e` en `estudio/integracion-cuaderno-20261217`, por orden del usuario): entrega [50361713887](https://github.com/MatiGaete2023/waffle/actions/runs/50361713887) con `Flow_Rust_Windows_exe`, CI 50361717359 y Residencia 50361717318 en verde. Falta la revisión del usuario.** La primera entrega (`e5536d4`, run 50342013644) partió de `estudio/paridad` del 1-dic, sin Cuaderno ni Residencia: **no se instala**.

- Reglas OBS (decisiones 1–64, I-B, II-B, III-A, IV-A): interruptor «Reglas OBS del 18-dic-2026» (`reglas_obs_dic2026`, solo con redacción del registro). `TEXTOS_REGISTRO` (24) y `UMBRALES_REGISTRO` (2) van aparte de `TEXTOS`, `TEXTOS_CORREO` (R9) y `UMBRALES`; la paridad no cambia. El detalle está en el registro del 18-dic.
- SIS: se usa `ingresos_vigentes` de Cuaderno (MOT-01), y el formato de «Fecha ingreso» se deduce del paquete. Con `2/10/2026` y `11/25/2025` del ejemplo SITFA, el formato es mes/día. Una fecha ambigua sin formato deducible no se lee (Cuaderno la leía como día/mes). `ingreso_date` y la extensión del contrato quedaron descartados: Cuaderno lleva la fecha en `raw_json`.
- **MOT-01 frente a la decisión 7: decidido por el usuario el 18-dic-2026 a favor de la decisión 7 (III-A).** Espera conserva su gestión y agrega «(En SIS consta ingreso efectivo con fecha …)», sin el proyecto de nomenclatura «Ingreso Efectivo». MOT-01 queda solo para el modo sin las reglas OBS (interruptor apagado).
- Interfaz:
  - En ventanas bajas, el pie del riel (Contactos, Ajustes, Tema, Modo seguro) ya no se dibuja sobre «Resguardo»: el riel se desplaza.
  - En Correos, el «×» de cada tarjeta se reserva primero, de modo que un título largo se trunca sin ensanchar la lista ni desplazar el detalle.
- Pruebas: `ui_ventana_baja_no_superpone_riel_ni_tarjetas_de_correo` (1357×713, falla con el código anterior) y `mot01_y_bit01_…` en ambos modos; `motor::decisiones_obs` (39 decisiones). `probar_app.sh todo` 174 + 222 + 1; los cuatro verificadores en verde.
- `BLOQUEADO` o parcial:
  - planilla de Residencia y «sedes confirmadas» (IV-A);
  - decisiones 53 y 63;
  - formato real de «Fecha Ingreso» en SITFA.

## Ajustes de uso real · 17 de diciembre de 2026

Rama `claude/upbeat-dijkstra-qgavz7` (desde `6251569`). **`HECHO`**: CI Flow Rust con `entrega=true` [50088625270](https://github.com/MatiGaete2023/waffle/actions/runs/50088625270) y Residencia [50088629107](https://github.com/MatiGaete2023/waffle/actions/runs/50088629107) en verde sobre `f2329b5` (lanzadas por orden del usuario). El `.exe` está en el artefacto `Flow_Rust_Windows_exe` del primer run.

- **Asistente.** Saludo neutro «Estimados:». NOMENCL reconoce «Ingreso Efectivo» y «Ingreso de servicio…» y permite elegir entre las cuatro nomenclaturas o escribir otra. En Resoluciones se ve la observación de cada fila. «Advirtiendo el Tribunal…» lleva en negrita solo NNA con cédula y programa (NOMENCL sin negrita, D5); el plazo queda «N meses» (D6).
- **Descargador.** Historias: máximo 2 simultáneas y un reintento a 90 s; el conteo y las fallidas se avisan. La extensión Integral 2.13.4 muestra «Conexión N de T», su estado según Flow y un número en el ícono; Flow muestra el motivo de una conexión no conectada. `flujo.json` del piloto guarda el motivo y la pestaña que originó la detención.
- **Decisiones D1–D3.** D1: «Historia en el paquete» se reactiva una vez en preferencias antiguas. D2: en `diagnostico_cobertura` la bitácora con solo ventana verificada cuenta como completa (`bitacoras_cobertura_efectiva`); el paquete conserva `coverage` PARCIAL porque lo usan el motor y Trabajo. D3: la telemetría cuenta consultas por código; el paquete conserva una incidencia por registro (contrato Python; la UI ya agrupa).
- Meta 4 agrupa avisos repetidos. «EN EL MES» no cambia: es texto del oráculo Python. Telemetría sin la tabla inexistente «informes».
- Diferencia declarada: el historial del proceso agrega «; historias {…}» (el comparador Python lo omite).
- **Residencia · brecha con la final.** Integrado R-BF-01 a R-BF-09 desde `f820f1f` (traspaso en `informes/RESIDENCIA_BRECHA_FINAL_20261217.md`; hojas extra del envío por decisión del usuario, reemplaza 2.C en ese punto). Pendientes del análisis:
  - §6: el corte se propone en el último día del mes informado cuando la captura es de los días 1–10; sigue editable.
  - §12: alerta `MIGRANTE_CANDIDATO` (L distinta de CHILENA y RUT fuera de «NNA Migrantes»).
  - §13: Y en ESPERA con Q=SI queda propuesta «OB VIGENTE» (REVISAR); la alerta de altas cita el vocabulario de Y.
  - §14: L en femenino institucional (VENEZOLANO → VENEZOLANA); un sexo en L da `NACIONALIDAD_CON_SEXO` y no se toca. Los «()» vacíos ya los retiraba `sin_parentesis`.
  - **`BLOQUEADO`:** §9 Q (falta `historia_tramites` de causas residenciales en el Descargador) y §15 orden de altas (las filas conservadas mantienen su número de fila; insertar altas en el bloque exige mover filas en el guion de Excel, no verificable en Linux). Medición con `tools/comparar_residencia.py`: usuario.
- **Residencia.** «Control Residencia anterior» no es nuevo (existe desde `7874950`) y es opcional. El rótulo ahora lo dice. Si en esa casilla se elige la planilla base, el mensaje explica qué archivo espera y que basta «Quitar».
- **Pendiente del usuario:** recargar la Integral 2.13.4, orden de compilación y acta.

## Auditoría consolidada v2 · 16 de diciembre de 2026

Rama `estudio/integracion-auditoria-v2-20261216` (desde `3478f30`), publicada. **`HECHO`**: CI [49932642817](https://github.com/MatiGaete2023/waffle/actions/runs/49932642817) (Linux y Windows) y Residencia [49932642986](https://github.com/MatiGaete2023/waffle/actions/runs/49932642986) en verde sobre `f7b5306`. Detalle, pruebas y diferencias declaradas en el
[informe](informes/INFORME_EJECUCION_PLAN_V2_20261216.md).

- **Excel↔Trabajo (U03, U14).** La copia guardada vuelve a cargarse otro día sin sesión. La identidad y la línea base
  se toman de la propia copia. Abrir un XLSX de Flow trae su revisión. «Actualizar desde Excel…» queda siempre visible.
- **Resoluciones (U02, U04–U06).**
  - RES muestra el tipo automático.
  - La nomenclatura se toma por fila, sin mezclar personas; dos nomenclaturas dan dos proyectos.
  - Ningún proyecto se genera con `{{…}}`.
  - La fecha del cuerpo PC_IE va en números.
  - Hay una fecha masiva para los proyectos.
- **Correos (U07).** Saludo por lote: Mantener plantilla, Buenos días, Buenas tardes o Neutro.
- **Bitácoras (U01, U08).**
  - Un Usuario Centro ya no sale «No verificable» por una advertencia de respuesta.
  - El paquete y Trabajo traen la última observación del Centro (`ULTIMA_OBS_CENTRO`).
- **Descargador (U10, U12).**
  - Hasta 6 pestañas, con un límite global de 16 lecturas (el techo vigente).
  - El destino se guarda al elegirlo y aparece en Ajustes > Carpetas.
- **Entrega (U11, U13).**
  - Residencia va junto a Meta 4.
  - El actualizador solo anuncia entregas Release posteriores.
- **Cambios que verá el usuario.**
  - Al abrir un archivo sin sesión del corte de hoy, Trabajo retoma la sesión guardada con su corte y lo avisa
    («Se recuperó tu trabajo del corte …»). Para usar otro corte, hay que cambiarlo y volver a abrir.
  - Con varias sesiones de otros cortes, Trabajo pide elegir cuál retomar.
  - Las filas automáticas muestran su tipo en RES del Excel.
  - Trabajo se abre con Ctrl+4.
- **Íconos (U09).** El programa, la ventana, el instalador y la extensión Integral (2.13.3) tienen ícono. Diseño aprobado por el usuario (DP2). Tras actualizar, «Recargar» la Integral en `chrome://extensions`.
- Piloto SITFA con 4 y 6 pestañas autorizado (DP5); lo ejecuta el usuario. El límite global sigue en 16.
- **Pendiente del usuario:**
  - Mover el exe viejo de `actualizaciones` a `aplicadas`.
  - Autorizar la publicación.
  - Seguir el protocolo §VII.8.

## Integración Flow Rust y Residencia · 3 de diciembre de 2026

La tanda se valida en `estudio/integracion-residencia-resiliencia-20261203`. Su destino es `estudio/paridad-python-rust-20261119`. La extensión Integral incluida es **2.13.2**: tras actualizar Flow, «Recargar» en `chrome://extensions`. Las decisiones de los puntos siguientes (**1.B**, **2.C**, **BIT-01** y **MOT-01**) quedan `HECHO` con la CI #29 en verde, y **3.A** con la corrección de cobertura de `ad55c61` y la CI #30; ninguno está `ACEPTADO`.

- **Descargador.** La fase de bitácoras reparte las consultas por peso y reasigna tramos ante la caída de una pestaña. El histórico conserva los códigos de error, reintenta fallas transitorias y reinicia la suspensión al cambiar de tribunal. Una fila incoherente del calendario queda como `CAL_FILA_ESTADO_FECHA`, con cobertura parcial y las proyecciones válidas conservadas (**3.A**). El reempaquetado de un respaldo local funciona sin conexión ni catálogo.
- **Asistente.** Correos incorpora plantillas activas, nómina opcional de Trabajo y edición de destinatarios, adjuntos y texto (**1.B**). Se pueden quitar borradores y deshacer la eliminación. Los borradores personalizados se conservan al recalcular.
- **Diferencias declaradas frente a Flow Python.** **BIT-01** reconoce la evidencia del bloque del Centro en registros de bitácora verificados, incluso «Al tribunal» y con advertencias de respuesta. **MOT-01** usa la fecha de ingreso y la ausencia de egreso del mismo programa de Protección para proponer «Ingreso Efectivo» en Espera y marcar `RES = NOMENCL`. Los valores manuales de RES conservan prioridad.
- **Residencia.** La vista de Flow Studio carga paquetes desde el Descargador, muestra cobertura por fuente, permite revisar duplicados y exporta con Excel de escritorio. Revisión interna incluye `Duplicados` en Informe y Control. Envío institucional limpio conserva las tres hojas del Informe y mantiene `Duplicados` en el Control (**2.C**). El adaptador ejecuta el guion embebido desde el temporal propio y Control recalcula Duplicados al reutilizar el Informe de un mes anterior.
- **Corrida real multipestaña (3-dic, tarde) · `HECHO`** (`ad55c61`; CI [run #30](https://github.com/MatiGaete2023/waffle/actions/runs/47193165678) con `entrega=true` en verde sobre `36f4949`; `flow_rust.exe` SHA-256 `9b1da756854b506994a96e87d7588457be39fc03b301b02b89a7176c40c0941b`).
  - El paquete fallaba con «calendarios, registro N: Cobertura de fila incompatible con su consulta» cuando 3.A apartaba una fila: las filas del calendario declaraban `COMPLETA` bajo una consulta `PARCIAL`. Ahora heredan la cobertura de su consulta (prueba `calendario_con_fila_apartada_y_proyecciones_validas_pasa_el_contrato`). Un respaldo que falló se rehace con «Re-empaquetar desde respaldo…».
  - Cada paquete deja `telemetria_descarga.json` junto al ZIP, también si falla: fases y duración, consultas por pestaña, qué pestaña leyó cada parte y cuánto tardó, lecturas lentas o fallidas, veces que la protección bajó a una lectura, tamaño de las historias y cobertura final. Solo conteos, tiempos, tamaños y códigos; las rutas del paquete y del perfil se enmascaran. Cada parte guarda `telemetria_lecturas.json` y el reparto `respaldo/telemetria_reparto.json`. La escriben «Consultar y crear paquete», «Un paquete por hoja», «Retomar paquete…» y «Re-empaquetar desde respaldo…»; no la escriben la descarga conjunta CSMP ni «Crear paquete» de Resultados (armado sin descarga).
  - Modo Rápido Seguro: hasta **4** lecturas simultáneas por pestaña (antes 3) y pausa mínima **100 ms** (antes 150). La protección adaptativa no cambia: con latencia ≥ 4 s o dos fallas seguidas baja esa pestaña a una lectura.
  - Hallazgo (conteos del respaldo, sin datos): el cuello de botella es la historia: sus páginas pesan 1–7 MB y tardan 5–70 s, así que la protección deja esa pestaña en una lectura. Subir el tope no la acelera.
- **Historia compartida entre pestañas (3-dic, noche) · `HECHO`** (`8ee9b1a`, `fcc38ae`; CI [run #31](https://github.com/MatiGaete2023/waffle/actions/runs/47203711828) con `entrega=true` en verde; `flow_rust.exe` SHA-256 `57e29805a88a77327a8938ea27c17ba4aca323157c25a8bf17e1949fd57e4e39`; la extensión sigue en 2.13.1). Falta medirla en SITFA real. A pedido del usuario. Una pestaña que termina sus partes toma historias **enteras** de la página que otra parte está leyendo, desde el final de su lista. Antes habilita sus lecturas, bloquea su pestaña (`lock`) y repite la búsqueda de esa página, porque la extensión solo abre historias enlazadas en el listado cargado. Al tomar otra parte o al terminar, la desbloquea. Ninguna historia se reparte ni se pide dos veces. La parte dueña coteja y guarda todas. Si la otra pestaña no logra abrirla, o la trae y no pasa el cotejo, la dueña la vuelve a pedir, y una pestaña deja de ayudar tras dos fallas seguidas. Pruebas `pestanas_libres_leen_historias_enteras_de_la_parte_lenta` y `historia_que_otra_pestana_no_abre_la_lee_su_duena`. La telemetría suma `historias_leidas_por_otra_pestana` y `historia_ayuda_por_pestana`.
- **Corrida CSMP de 2 pestañas (4-dic) · `HECHO` (CI [47371251010](https://github.com/MatiGaete2023/waffle/actions/runs/47371251010) verde, commit `39fa31f`, que además corrige la etiqueta de Chrome de la extensión a 2.13.1, `flow_rust.exe` SHA-256 `81e2399e30b563d2a43f78e801799b742a02fbd4e0c0ed5d3c21003b22f5c456`); falta la corrida real del usuario.** A pedido del usuario, tras su `telemetria_descarga.json` (4 min 38 s; 966 bitácoras leídas, 280 conservadas).
  - **Arreglo 1 · solo los ingresos de la consulta inicial.** La Fase 2 lista Cumplimiento con todas las medidas, pero CSMP consulta por vencer («4») y vencidas («5») y el paquete descartaba las demás (686 de 966). Ahora `ingresos_consulta_inicial` toma los ingresos verificados de las verificaciones de la Fase 1 y la Fase 2 solo abre la bitácora, el calendario, el histórico y la historia de esos ingresos. Una fila sin vínculo verificado sigue como antes (`SIN_VINCULO`, sin lectura). Las filas saltadas quedan en `filas_fuera_de_seleccion` de la telemetría. Pruebas `solo_se_leen_los_ingresos_de_la_consulta_inicial` (14 de 42 filas: 14 bitácoras y 14 historias) y asertos en `bitacoras_repartidas_entre_pestanas…`.
  - **Arreglo 2 · pesos del reparto.** Con otro filtro de medidas, el peso de cada parte es la suma de sus registros (antes todas pesaban 25) y la parte sin resultados en todos sus filtros se omite. Prueba `planificador_lpt_reparte_17_tribunales_sin_que_una_pestana_supere_el_35_por_ciento` (47: 53 + 7 = 60, 45 omitida).
  - **Pestañas que parecen caídas (4-dic, tarde) · `HECHO`** (CI con `entrega=true` verde: [47383286818](https://github.com/MatiGaete2023/waffle/actions/runs/47383286818) (commit `da7bc6b`, `flow_rust.exe` SHA-256 `e5e8d77b9844d1fc304e7f9598fdbb009a73295b74e9c12f6bf15f3bd1ab24f2`; la corrida 47381677975 de `1d139cc` queda descartada)). Una historia lenta podía hacer que el puente diera por desconectada una pestaña viva; ahora se sondea 30 s antes de dejarla fuera, la telemetría guarda el código (`codigo`, `PESTANA_RECUPERADA`/`PESTANA_CAIDA`) y, si se abandona, la página de conexión recibe `TAB_RELEASED` y suelta SITFA (extensión 2.13.2). Los tramos pesan las filas reales de cada página (100 + resto). Una historia fallida ya no baja la pestaña entera (bitácoras incluidas) a una lectura. Pendiente: corrida real.
  - **R9 · medidas vencidas y por vencer (solo esa descarga).** Únicamente en las filas descargadas en Cumplimiento con el filtro de medidas «Por vencer (a 45 días)» (reporte 4) o «Vencidos» (reporte 5), `CUMPLIMIENTO.C04_VENCIDA` y `CUMPLIMIENTO.C05_POR_VENCER` usan los textos propios `…_CORREO` (correo al Tribunal con la fecha de egreso) y la reiteración no los reemplaza. Toda otra fila, y toda fila sin «Redacción del registro mensual», conserva el texto de Python; los oráculos de paridad siguen estrictos. Pruebas `r9_solo_las_filas_de_la_descarga_de_medidas_dicen_el_correo_al_tribunal` y `solo_las_consultas_de_medidas_4_y_5_marcan_el_correo`. Corrección del 4-dic: una primera versión lo aplicaba a toda fila (commits `f3d40f5`, `9984184`; corridas 47348680451 y 47351461882 descartadas).
- **Decisiones del 3-dic (usuario).** D-05 se deja como está. Las capturas de la CI #29 quedaron revisadas y descargadas por el usuario.
- **Cierre.** El [relevo](CONTINUACION.md) reúne la batería con el contexto E3 de Python, la entrega local y las capturas de Windows. La rama de integración quedó publicada en GitHub (`ec2f71a`). La CI de integración con `entrega=true` pasó en Linux y Windows ([run #29](https://github.com/MatiGaete2023/waffle/actions/runs/47173929134), `83ba8d6`) y dejó `flow_rust.exe` con `SHA256.txt`. Pendientes la promoción (en espera por decisión del usuario) a la rama de migración y el contraste operativo con SITFA y Office del usuario.

Actualizado: 4 de diciembre de 2026. Este archivo es la única fuente del estado y se edita en el mismo commit que cierra cada encargo. Lo anterior a la tanda de integración (Tandas 1 a 3, E-Q11, E-P2-OPT, Plan Waffle, auditoría integral y rediseño de interfaz) está implementado y con CI en verde; su detalle está en el [registro](REGISTRO_IMPLEMENTACION.md).

- Aplicación: `app/` (`flow_rust.exe`). Referencia funcional: rama `flow-python` en `MatiGaete2023/waffle` (fijada en `be9d9aee717d`), congelada desde el 3-dic ([PYTHON_CONGELADO.md](../../PYTHON_CONGELADO.md)).
- Ramas: la migración vive en `estudio/paridad-python-rust-20261119`; la tanda actual se valida en `estudio/integracion-residencia-resiliencia-20261203` y se promueve solo cuando el usuario lo indique.
- Estados: **Sí** (existe y tiene contraste con Python), **Parcial** (falta lo que se indica), **No** (ausente). Ninguno significa «aceptado»: eso solo lo declara el usuario en un acta.

## Descargador · varias pestañas

En «1. Conexión y Alcance» → «Descarga con varias pestañas» se conectan hasta **seis** pestañas (principal + cinco), cada una con su código; en bitácoras, el límite global es de 16 lecturas simultáneas (auditoría v2). Usa la extensión Integral **2.13.1**.

- **Fase 1 · listados.** Seguimiento, Litigantes, Calendario de informes, Calendario de medidas y Carga se reparten por consultas completas; solo el tramo búsqueda → Excel se turna entre pestañas y un Excel ajeno se repite una vez. Una pestaña adicional que no responde al iniciar se espera 15 s y se excluye con aviso. Los listados con PDF o filtros adicionales van en la principal.
- **Fase 2 · bitácoras, calendarios, historia e histórico.** «Consultar y crear paquete» arma una cola por peso (páginas de 100 filas) y cada pestaña toma la parte siguiente al quedar libre; si una pestaña cae, su tramo vuelve a la cola. Sin partes por tomar, una pestaña lee historias enteras de otra parte (historia compartida). Cada parte es un lote propio (`respaldo/bitacoras-parte-N`) y el paquete los une. «Retomar paquete…» retoma cada parte con lo ya leído.
- **Modo Rápido Seguro.** Por pestaña: hasta 4 lecturas simultáneas y pausa de 100–350 ms. La protección baja una pestaña a una lectura con latencia ≥ 4 s o dos fallas seguidas y la recupera tras lecturas sanas.
- **Telemetría.** `telemetria_descarga.json` junto al paquete; ver la sección de la tanda de integración.
- **Fallas.** Cada falla de la extensión tiene código y texto propios (`TAB_MISSING`, `TAB_DISCARDED`, `TAB_NOT_SITFA`, `SITE_PERMISSION`, …); la verificación incompleta guarda `motivo`.
- **Lite.** Acepta la extensión Lite o la Integral; Integral ofrece «Solo documentos Lite» (con PDF de vacías, una sola pestaña). Casillas «Leer bitácoras» y «Reutilizar bitácoras ya leídas» (6, 12, 24 o 48 h).
- **Piloto de Seguimiento.** «Piloto · tres pestañas de Seguimiento» mide un mismo plan con una y con tres pestañas y compara filas, multiplicidad, encabezados y alcance.
- `BLOQUEADO`: A7.3, reparto en pestañas con PDF de consultas vacías, hasta comprobar la captura en Chrome.

Historial de diseño: [cierre del 1-dic](informes/CIERRE_DESCARGADOR_20261201.md) y [diagnóstico de tres pestañas](informes/INFORME_TRES_PESTANAS_SITE_ACCESS_20261130.md). Sin paridad con Python (decisión del usuario).

## Siguiente paso

1. **Nueva corrida real con la entrega de esta rama.** Actualizar `flow_rust.exe` desde el artefacto de la CI, pulsar «Instalar extensión…» y «Recargar» la Integral **2.13.1** en `chrome://extensions`. Rehacer el paquete que falló con «Re-empaquetar desde respaldo…» y repetir una descarga multipestaña con historia. Enviar solo `telemetria_descarga.json`.
2. **Velocidad de la historia.** El usuario eligió repartir historias enteras por causa entre pestañas (`HECHO` con la CI #31; falta la corrida real). Queda como alternativa un umbral de latencia propio para la historia.
3. **Promoción** a `estudio/paridad-python-rust-20261119`: en espera hasta que el usuario la pida.
4. **Prueba operativa y acta.** Outlook COM (2 cuentas, firma, CC fijo), Excel preservado COM, Meta 4 con alcance acreditado y actualización desde OneDrive. Luego comparar la extracción `01/11/2026`–`26/11/2026` y completar un mes real en paralelo con Flow Python antes del acta.
5. **Decisiones vigentes del usuario:** ver «Decisiones del usuario vigentes» de [PLAN.md](PLAN.md).

## Pendiente del usuario

- **Corrida real** del paso 1 y la telemetría resultante.
- **Diagnósticos de paquetes parciales (si ocurren):** con «Paquete con cobertura incompleta», enviar el `.diagnostico_cobertura.json` hermano del ZIP, el `telemetria_descarga.json` y el texto del aviso con sus códigos; con `CAL_MENSUAL_INCOMPLETO`, el código, los meses faltantes y cuántas consultas quedaron verificadas. Guía en [informes/AGENTE_C_20261125.md](informes/AGENTE_C_20261125.md#qué-enviar).
- **Lote antiguo de Flow Python rechazado por Resultados (si persiste):** enviar solo la lista de nombres de archivos (`dir /b`), sin contenido.
- **Acta de uso real:** un mes completo en paralelo con Python (prevista alrededor del 25 de diciembre de 2026).

## Capacidades

### Asistente

- **F01 Lectura de hojas — Sí.** `lectura.rs` (con cuotas XML/ZIP compartidas desde `descargador::xls` y compilación única de regex).
- **F02 Trabajo y cruces — Parcial.** Tres etapas, Hoja 2, calendario 91, CAL-03, egresados (E-A2) y órdenes de búsqueda OB-01 a OB-05 (E-A5, 21 casos contra Python; soporte `null` en E-P1-A1). Política multi-tribunal con perfil Tomé para otros tribunales válidos y revisión manual para vacíos/marcadores/ambiguos (Plan Waffle). Falta la identidad multifila: no hay en Python un comportamiento distinto del ya cotejado en el corpus multifila de E3.
- **F03 Reglas de Excel — Sí.** `oraculo_python` y `flow-motor` (924/924/911/943 casos regenerados con Plan Waffle).
- **F04 Contexto de causa — Sí.** `oraculo_historia`, 2.585 casos; paquete C con ZIP de Flow Python.
- **F05 Otro programa, reiteración y Escritos — Sí.** Cronología con 181 casos, R5 parcial y consignación con deshacer.
- **F06 Revisión de bitácoras — Sí.** V1 y V2 contrastadas en la CI.
- **F07 Importación de paquetes — Sí.** Conciliación entre capturas (E-A2, E-P1-A1): traslada decisiones, `resolucion` y `excluido` por identidad remota, resuelve conflictos en pantalla y muestra filas nuevas, modificadas y egresadas. Contrastado con Python en 12 casos. Trabajo concilia la etapa abierta.
- **F08 Edición y revisión — Parcial.** Edición masiva con «Deshacer» (E-A5), gestión de correo por fila `include`/`omit` (E-A8, 24 casos en `correos.json`) y anulaciones de columnas de origen por fila con recálculo de pares `_prepass_peers` (E-A10, 13 casos en `anulaciones.json`). Trabajo en 4 pestañas, navegación por teclado y `Ctrl+F` (E-P1-A2). Variables de Word por fila y exclusión manual quedan fuera por decisión del usuario (25-nov).
- **F09 Sesión y vigencia — Sí, sin oráculo de huellas.** Los correos y proyectos preparados se sellan con la huella de lo que leen (registros, plantillas, contactos, firma, captura, `gestiones_correo`, `resolucion`); si cambia algo quedan «desactualizados» y no se guardan. Guardado automático al cambiar de vista y en `on_exit()` (E-P1-A2). Recibos persistidos en sesión.
- **F10 Excel preservado — Parcial.** «Actualizar desde Excel» (E-A1, E-A7, E-A8, E-A9, E-A11, E-P1-A1): sincroniza revisión, columnas de origen recalculadas (en archivos RUS y paquetes) y estado completo de `NURUS_DECISIONES` (codificador canónico único con límite 32.000 UTF-16 y proyección preservada); 38 casos en `sync.json` y 6 en `sync_paquete.json`. Excel COM corre en `BackgroundJob<T>` con timeout y limpieza de RCWs (E-P1-A2). Sin libro base, genera libro nuevo con la estructura `FAE_RES`. La copia preservada exige Windows y Excel de escritorio (pendiente prueba real).
- **F11 Configuración y contactos — Sí.** 16 umbrales y textos con verificador; alias de contactos, editor de plantillas de correo, importación de matrices Word ZIP (E-A4, 44 casos), importación de catastros Excel/JSON (E-A6, 36 casos) y migración Python independiente por fuente conservando contactos locales (E-P1-A1). Ajustes en sub-pestañas (E-P1-A2).
- **F12 Correos y nómina — Sí.** Agrupación, destinatarios con procedencia automática/manual de `Para`, CC fijo por coincidencia exacta, sanitización MIME, firma y alcance contrastados en 24 casos (E-A5, E-A8, E-P1-A1). Diferencia declarada y decidida por el usuario (25-nov): «módulo» con tilde en Cumplimiento.
- **F13 Borradores Outlook — Parcial.** EML y Outlook COM en `BackgroundJob<T>` con cuenta elegible, solo `Save()`, CC fijo, firma de cuenta preservada, timeout + limpieza RCW y estado «incierto» ante fallo posterior a guardar (E-T1, E-P1-A2). Botón «Guardar un borrador de prueba en Outlook» en Ajustes (E-T6). Falta prueba con Outlook real del usuario.
- **F14 Proyectos Word — Sí (E-P1, E-P2, E-P1-A1, Plan Waffle).** Matrices de Laja y Mulchén; aviso en Resoluciones si falta matriz para otro tribunal válido. Elección «Un .docx por proyecto» o «Un .docx por tribunal» con índice, saltos de página, medios/relaciones/numeración al estilo `docxcompose`, protección contra ciclos `.rels`, selección Word por fila y `RESUELTAS_POR_EVIDENCIA`. Oráculo `word_tribunal` (12 casos, 13 archivos).
- **F15 Formularios manuales — Sí.** Correo manual con adjuntos verificados por huella y CC fijo; Word libre o con matriz `{{CAMPO}}`, bloques favoritos y recuperación de lo escrito (E-T2, 19 casos). Sin paginación manual (descartada por el usuario).
- **F16 Resultados y estadísticas — Sí.** Vista con `ScrollArea`, estadísticas de constancias con propuestas aprobadas y exportación Excel, y métricas locales opcionales sin datos de casos (E-T3, E-P1-A1, E-P1-A2; 14 casos).

### Descargador

- **F17 Integral y Lite — Sí** sobre SITFA ficticio. Extensión Integral propia **`2.13.1`** en `app/src/descargador/extension_integral/` con índice DOM por página (`V-01`) y concurrencia acotada 1–4 con degradación (`V-04`), puente HTTP `chunked`/acotado (E-P1-C2), «Modo Rápido Seguro» calibrado (`V-01`..`V-04`, E-P2-OPT; la reutilización entre lotes es opcional desde el 1-dic) y validación diferenciada de fechas del formulario antes de `search` (Plan Waffle Paso 4). Primera corrida real multipestaña el 3-dic: completó consultas y bitácoras; el paquete falló por el contrato de calendarios (corregido, pendiente nueva corrida).
- **F18 Gestión de lotes — Sí.** Pausa, cancelación, pendientes, favoritos, preferencias, rango único con «Todas las fechas» y Dos Calendarios (E-P0-C1, E-P1-C2).
- **F19 Bitácora, historia y calendario — Sí** sobre SITFA ficticio (35 ventanas de lectura, 21 recorridos de bitácoras; E-Q1..E-Q8, E-P1-C2, E-P2-OPT). Pipelining local (`V-02`) y pausa adaptativa (`V-03`). Cobertura parcial controlada (`CALENDARIO_FALLIDO`, `CAL_MENSUAL_INCOMPLETO`) y aviso en UI si la extensión cargada en Chrome es anterior a la incluida.
- **F20 Escritos — Sí** dentro de la lectura de historia.
- **F21 Histórico de Protección — Sí**, con suspensión por fallas.
- **F22 Exportaciones de lote y flujos — Sí (`HECHO`, run `45894872026`).**
  - Paquete `CSMP_CAPTURE` publicado en pareja con `.diagnostico_cobertura.json` anónimo, validación canónica anti-traversal y carga única de historias (E-P0-C1, E-P1-B2).
  - Excel del lote (`EXCEL_BITACORAS` 3/3), libro consolidado en memoria y «Para CSMP» (`LIBROS` 14/14), libro consolidado **Lite solo con columnas originales** (`exportar_libro_solo_originales`, sin columnas `SITFA_*` del asistente), CSV (con cabeceras sanitizadas), ICS, ZIP y comparador (`PRODUCTOS` 13/13).
  - «Consultar y crear paquete» en una acción con reanudación (E-Q9, 12 casos), «Un paquete por hoja» (E-Q10, E-P0-C1) y descarga conjunta CSMP con «Retomar pendientes» (E-Q11, 8 casos).
  - «Resultados del lote» con conjuntos `flujo.json`, reunión de bitácoras de otras carpetas (E-S2, 22 casos), historial local, vista conjunta (E-S3) e índice cacheado en memoria (E-P1-C2).
- **F27 Intercambio entre herramientas — Sí, opción B (D-9).** «Abrir en Trabajo» tras crear el paquete.

### Otras herramientas

- **F23 y F24 Meta 4 — Sí (alcance A, E-R1..E-R3, E-P0-C1, E-P1-B2; `HECHO`).** `descargador/meta4.rs` + `flow-meta4` (32/32 pruebas, fix `count="01"` y cuota ZIP). Vista «Meta 4» con período Desde/Hasta inclusivo separado del alcance acreditado del lote, tribunales, plantilla opcional, generar y regenerar. Oráculo `meta4` (33 casos, 55 filas, 3 regeneraciones, 5 plantillas). Formatos antiguos (`bitacoras_meta4.json` y Excel sueltos) descartados por el usuario.
- **F25 Anonimizador — Sí (E-T4, E-P0-B1; `HECHO`).** `app/src/anon.rs` delega en `flow-anonimo` (40/40 pruebas): compatible con `CSMP_CAPTURE` 1.0/1.1/1.2, cuota real de descompresión ZIP, verificación previa a publicación y carpeta `Anonimizados_*` nueva. Conteo de reemplazos por tipo descartado por el usuario.
- **F26 Distribución y actualización — Sí (E-T5, E-I1..E-I3, E-P0-B1; `HECHO`).** `--self-test` en CI; actualizador en el lugar con SHA-256 obligatorio en ambas rutas (`%LOCALAPPDATA%\FlowRust\actualizaciones` y carpeta adicional OneDrive), `share_mode(0)`, publicación atómica y rollback (`flow_rust.exe.anterior`); extensión de Chrome en carpeta fija; instalador por usuario sin administrador (`Instalar_Flow.cmd`, `Instalar_Flow.ps1`, `FlowRust.iss`) con manifiesto de propiedad `FlowRustOwnership/1` y desinstalación acotada sin borrado recursivo (`Desinstalar_Flow.ps1`). Sin firma Authenticode (decisión del usuario).
- **F28 Utilidades y ayuda — Sí (E-T5, E-P1-A2; `HECHO`).** Ayuda por vista, reglas fijas y autodiagnóstico con estados explícitos por componente en Ajustes. Manuales aparte descartados por el usuario.

## Diferencias declaradas frente a Python

- **Extensión Integral propia (E-P1-C2):** `downloader.version` emite la versión del manifiesto incluido (hoy `"2.13.1"`); los comparadores normalizan ese metadato al cotejar el oráculo congelado Python `2.9.0`.
- **Correos:** «módulo» con tilde en la plantilla de Cumplimiento (Python: «modulo»). Decisión del usuario del 25-nov: se conserva la tilde.
- **Meta 4:** mensajes de error de lote con las palabras de `_lote`; 9 hojas auxiliares declaradas del crate (D-13); al regenerar conserva la fecha de corte y filas `fuera_de_meta4`; rechaza plantillas con celdas combinadas o dibujos.
- **R1 a R6 y orden de columnas NURUS:** decisiones del usuario (ver [PLAN.md](PLAN.md)).
- **D-3:** mensaje propio de Rust ante un XML 2003 con entidad externa.
- **Carga en XLS BIFF:** Python escribe `5.0` y Rust `5`. En HTML y XLSX coinciden.
- **Historia:** Rust la lee siempre que se elige «Historia de la causa»; Python solo al retomar.
- **Paquete:** sin `include_originals` (ninguna ruta de Python lo activa).

## Documentos

- Lectura al iniciar: `AGENTS.md`, este archivo, [PLAN.md](PLAN.md) y, para continuar una sesión anterior, [CONTINUACION.md](CONTINUACION.md).
- Según necesidad: [VERIFICACION.md](VERIFICACION.md), [DISENO.md](DISENO.md), [REGISTRO_IMPLEMENTACION.md](REGISTRO_IMPLEMENTACION.md), [Residencia](../residencia/README.md) e [informes/](informes/README.md).
- Fuera de esta carpeta solo se conserva `docs/evidencia_p0/golden/` (usado por las pruebas del workspace `rust/`). La documentación del proyecto Python sigue en `flow-python`.
- [historico/](historico/) guarda lo reemplazado: el registro, los encargos, la matriz y los informes anteriores al 24 de noviembre, la revisión y el análisis del 24-nov, el plan de la Tanda 3 y el relevo del 26-27 de noviembre. No se lee al iniciar.
