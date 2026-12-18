# Verificación de RUS25 1.0.0 · 18 de diciembre de 2026

## Resultado

Se probaron localmente el cruce, el panel, la selección, la navegación simulada, la revisión de actividad diaria, la lógica de envío, la recuperación de confirmaciones y la escritura de una copia del libro. Se comprobó la base 0.2.1 antes de editarla. La versión entregada es candidata a validación institucional. No hubo envíos a SITFA ni intervención sobre fichas reales en estas pruebas.

**Entorno** — Windows, Chrome 159.0.8154.59 en modo sin interfaz, Python 3.14.6, openpyxl 3.1.5, Playwright 1.63.0. Node 24.18.0 para verificación sintáctica. Estas dependencias son de desarrollo. La extensión se distribuye como archivos de Chrome sin compilación.

**Límites** — El botón de Chrome, el proceso de fondo, la inyección por documento en marcos reales, el almacenamiento de Chrome y la descarga en un perfil administrado no están acreditados en conjunto. El intento de cargar el paquete descomprimido en un perfil temporal no detectó el proceso de fondo dentro del plazo. Las suites ejecutan los scripts en documentos de Chrome, con un puente de pestañas y almacenamiento simulado en memoria. No afirman que la instalación de destino esté validada. Tampoco se abrió la copia en Excel 2010.

## Reproducción

En una consola situada en la carpeta que contiene extension y pruebas, con las dependencias de desarrollo disponibles, ejecutar lo siguiente. Las pruebas aplican aserciones. No usar Python con optimización que las deshabilite.

```powershell
python -B pruebas/probar.py
python -B pruebas/probar_lote.py
python -B pruebas/probar_lote.py --sesion
python -B pruebas/probar_lote.py --limites
```

Los cuatro comandos terminaron con código 0 en la corrida final. Los llamamos A, B, C y D en el mismo orden. Si cambia una función compartida, ejecutar sus casos y luego la serie completa. Los cambios de interfaz se pueden revisar primero en la página simulada.

| Requisito | Evidencia |
|---|---|
| R1 · Consolidado | B, C y D. Confirmaciones de varias vistas, restauración y exportación de emergencia. |
| R2 · Exclusión | C. Dos exclusiones conservadas, selección filtrada reversible y cero aperturas para esas dos fichas. |
| R3 · Navegación | C y D. Tres búsquedas simuladas entre cuatro vistas y dos tribunales, sin altas por navegar. Verificación real pendiente. |
| R4 · Revisión | A, C y D. Tres casos de hoy, dos elegidos, uno con cambio de texto bajo el mismo ID que vuelve a revisión. Tras aprobarlo otra vez queda una fila sin aprobar. |

## Matriz del plan

«Local» indica un ejercicio satisfactorio con datos ficticios. «Parcial» indica que se ejercitó parte del caso y que hay variantes pendientes. Los casos no equivalen a 28 pruebas independientes de extremo a extremo.

| Caso | Nivel | Resultado y alcance |
|---|---|---|
| T01 | Local A, C | 63 cruces, inspección, preparación, alta única y flujo individual integrado. |
| T02 | Local C | Un alta individual junto con varios lotes. Cero descargas intermedias y una al terminar. |
| T03 | Parcial B, C | Se detuvo un lote y se recreó el estado desde el archivo en otra vista. Falta cerrar y reabrir el navegador con almacenamiento real. |
| T04 | Parcial B, C | Se recargaron copias con igual nombre y distintos bytes. No se forzó un reordenamiento físico dentro del libro. |
| T05 | Parcial C | Cancelación del diálogo de la aplicación y descarga posterior. No se simuló cancelar desde el gestor de descargas del sistema. |
| T06 | Local A, B | 21 ingresos, 20 con diferencias de presentación. Se confirmaron los 21 y se validaron las AP. |
| T07 | Local C | Dos exclusiones sobreviven al cruce y a la reconstrucción de sesión. |
| T08 | Local B, C | Filtro, desmarcado y selección visibles, invalidación de autorización y ausencia de candidatas después de la recarga. |
| T09 | Local B | AP numerada, textual, cero, fórmula y fórmula ajena. Espacios tratados como valor no vacío por implementación. |
| T10 | Local A, B | Colisiones, duplicados, texto ausente o excesivo y claves incompletas. |
| T11 | Parcial C | Actualización sintética de programas en dos tribunales. Verificar tiempos y alertas del sitio real. |
| T12 | Parcial C, D | Vista inicial, cambio de ID de documento simulado y resultado vacío. Falta reemplazo real del marco. |
| T13 | Parcial D | Tribunal ausente y rol activo bloquean. Año precargado sin rol no bloquea. Falta alerta institucional. |
| T14 | Local A, D | Filtro ajeno y botón de búsqueda repetido se rechazan. |
| T15 | Local C, D | Actividad de hoy y otra etapa sin preparación automática. |
| T16 | Local D | Ayer, respuesta de tribunal hoy, fecha ilegible y gestión de otra etapa. |
| T17 | Local C | Cambió la evidencia de una elegida sin cambiar el ID. Se exigió nueva aprobación. |
| T18 | Local A, B, D | Texto idéntico antes o durante el día y salto de línea final. Se evita la repetición. |
| T19 | Parcial D | Día anterior inyectado en la autorización. No se esperó una medianoche real. |
| T20 | Local A | tipo_popUp 13 o vacío, contradicciones de URL y datos ocultos. |
| T21 | Local A, B | Historial 15 a 16 y 15 a 17, destino cambiado, sin segundo envío. Relectura del resultado original. |
| T22 | Parcial B, C, D | Reservas, fallos antes y después del clic y restauración de confirmaciones. No se mató Chrome en cada punto. |
| T23 | Parcial C, D | Cambio de versión de sesión por otro panel simulado. Dos perfiles o equipos no comparten bloqueo. |
| T24 | Local B, C | XML ajeno idéntico, estilos, otras hojas, filtro, fila oculta y valores AP exactos con openpyxl. |
| T25 | Local C | 199 filas, 129 TT originales, 67 nuevas, 196 unos, 3 vacías y 1 descarga. |
| T26 | Local D | Reserva previa bloqueada, recibo con evidencia recuperado y recibo incompleto sin TT. |
| T27 | Local D | Fallo al generar la copia, almacenamiento sin espacio antes de enviar y copia de emergencia tras un alta acreditada. |
| T28 | Parcial | Lista de archivos y código revisados. Solo pruebas sintéticas. Falta inspección del tráfico de la extensión en Chrome institucional. |

## Límites operativos y comprobación en destino

1. Abrir con la misma ruta de extensión y perfil, comprobar versión y permisos, y realizar una lectura de prueba desde la pantalla Informes. No abrir simultáneamente la versión anterior.
2. Comprobar que los filtros de dos combinaciones disponibles se actualizan y que el resumen coincide con la página. Si el sitio usa otra estructura, seleccionar manualmente y pulsar Actualizar cruce. No se recorre la paginación automáticamente.
3. Usar Revisar sin escribir, comprobar la evidencia de una ficha con actividad y la exclusión de una fila. Una fecha del tribunal por sí sola no activa la aprobación del centro. El día se calcula en America/Santiago.
4. Solo al realizar una gestión legítima, comparar la anotación con la bitácora, revisar que no se envió al tribunal y comprobar la copia en Excel. Continuar con un lote pequeño y luego con otras vistas.
5. Ante un resultado incierto, la extensión no repite el clic. Volver a comprobar opera solo sobre la respuesta original disponible en ese panel. Si no se acredita, revisar manualmente. El recibo no es una transacción entre el servidor y el almacenamiento local.

Las opciones de edición de AO, asignación de TT por similitud con una gestión preexistente y recorrido autónomo de todos los tribunales quedaron fuera del alcance acordado. El plan incluido es la especificación histórica. El presente informe identifica la implementación efectivamente probada.
