# Waffle · Plan técnico del registrador RUS de Informes por vencer

**Documento de ejecución 1.0 · 18 de diciembre de 2026 · Base verificada 0.2.1**  
**Destinatario** — IA o equipo responsable de revisar, implementar, probar y entregar la siguiente versión de la extensión local para Chrome.  
**Estado** — Especificación y plan de trabajo. Las funciones futuras descritas aquí no están implementadas en el ZIP de referencia.

## 1. Encargo y resultado de uso

El operador debe poder cargar una vez el Excel de Waffle, trabajar sucesivamente con varios tribunales y modalidades, excluir intervenciones concretas, revisar en grupo las bitácoras con actividad de hoy y obtener **una única copia consolidada cuando decida finalizar**. La unidad de trabajo es el libro abierto. Cada consulta de SITFA muestra solo una parte de ese libro.

| ID | Cambio pedido | Criterio mínimo de aceptación |
|---|---|---|
| R1 | Descarga al terminar todos los procesos | Ninguna descarga al concluir, detener o interrumpir un lote, cambiar de vista o registrar una fila individual. Una acción explícita genera una copia acumulada. |
| R2 | Selección por fila | Casillas junto a fila, RIT y NNA. Una exclusión permanece al volver a cruzar y evita abrir, preparar, guardar o marcar esa fila. Se puede revertir. |
| R3 | Elegir tribunal y modalidad en la extensión | Catálogo derivado del Excel, navegación asistida en la pestaña vinculada cuando sea verificable y alternativa manual cuando falle. Cambiar de vista jamás autoriza un alta. |
| R4 | Observación del mismo día | Separar antes de preparar el formulario. Mostrar evidencia, permitir aprobar varias filas elegidas y comprobar de nuevo cada bitácora. Las demás filas pueden continuar. |

**Regla de negocio que no debe cambiar.** Candidata = misma intervención en la página actual de SITFA y en la hoja INFORMES, con AP vacía. El usuario decide las exclusiones. R4 modifica la ruta de aprobación, no borra candidatas. Una imposibilidad técnica debe aparecer con motivo y acción posible. Los conteos de la vista deben explicar todas las filas de SITFA.

El alcance es exclusivamente **Informes → Por vencer (a 25 días)**. Estado administrativo **Realizada**, sin envío al tribunal. Se registra el texto de OBSERVACION, normalmente AO. La extensión no envía correos, no cambia medidas y no entra a Vencidos, Recibidos u otras materias. Una autorización se limita a las filas incluidas en el resumen de selección de la vista validada.

### 1.1 Decisiones propuestas ante puntos abiertos

Aplicar estos valores iniciales salvo instrucción distinta del responsable. Documentar cualquier cambio con sus efectos.

| Punto | Decisión de partida | Efecto |
|---|---|---|
| Qué significa «hoy» | Día civil de Chile continental, zona America/Santiago, contrastado con Fecha Centro. Cualquier funcionario del centro, tipo o etapa. | Una gestión en Cumplimiento también deriva a revisión. Una respuesta solo del tribunal se indica aparte. Si se quiere incluir Fecha Tribunal como disparador, habilitarlo mediante una prueba y decisión explícita. |
| Texto idéntico existente | Conservar la protección de 0.2.1 en Informes, incluso si es de otro día. Si es de hoy, mostrarlo también en la revisión con advertencia de duplicado. | La aprobación grupal ordinaria no lo vuelve a crear ni asigna TT por su cuenta. |
| Exclusión | Vale para toda la sesión del archivo y se puede deshacer hasta iniciar el intento. | Al finalizar, AP de una excluida queda vacía. |
| Varias vistas | El usuario elige cada combinación. Se mantiene una sola pestaña vinculada. | Se puede navegar sin registrar. El recorrido autónomo de todas las combinaciones queda para una ampliación. |
| Cierre con pendientes | Permitir exportar lo confirmado, mostrando primero qué queda pendiente. No finalizar durante un envío. | Se conserva la posibilidad de volver a descargar y recuperar intentos inciertos. |
| Cambios al libro | Solo AP vacía de altas comprobadas pasa a 1 numérico. | No tocar AO, CC, hojas, filtros ni estructura. |

## 2. Punto de partida y evidencia

Usar el ZIP **Registrador_RUS25_0.2.1.zip** como referencia histórica de la implementación. SHA-256 de sus bytes originales:

```text
e06508c3df8eb78a12d9d4e7fc2b001e44fe80fd3e94fc4980662e84007510ac
```

Las pruebas de desarrollo del proyecto son locales y usan datos sintéticos. No presumir que la navegación automática futura ya está validada.

| Componente de 0.2.1 | Evidencia en código | Trabajo previsto |
|---|---|---|
| `extension/manifest.json` e `inicio.js` | MV3, Chrome mínimo declarado 112, permisos scripting y storage, origen familia.pjud.cl. El panel se abre asociado al ID de la pestaña. | Mantener ese alcance. Evitar dos coordinadores activos de una misma sesión. |
| `extension/excel.js` | `libro()` línea 5, `copia()` 137. Lee OOXML local, `completas` incluye ocultas. Modifica la hoja y vuelve a leer la copia. | Reutilizar el escritor quirúrgico. Probar integridad de las otras partes del libro. |
| `extension/reglas.js` | `clave()` 20, `validar()` 24, `cruzar()` 30. Trabaja por código de tribunal, causa e ingreso. | Conservar el cruce. Exponer la función de clave común y añadir agrupación para navegar. |
| `extension/lote.js` | `cargar()` 37, `una()` 106, `iniciar()` 154. `marcadas` vive en memoria. El bloque final llama a `exportar()`. | Separar sesión, presentación y ejecución. Eliminar la descarga en el bloque final. |
| `extension/panel.js` | `releer()` 90 descarga después de un alta. Cambiar de modo navega a otro HTML. | Incorporar el modo individual al mismo estado, autorizaciones y exportador. |
| `extension/puente.js` | `diario()` 5, `detectar()` 12, `ejecutar()` 32. Inyección por documento, detección en marcos. | Mantener el diario anterior y redetectar contexto tras navegar. |
| `extension/sitfa.js` | `listado()` 15, `ventana()` 52, `historial()` 75, `sinDuplicado()` 103, `altaUnica()` 108, `operacion()` 139. | Añadir inspección de hoy y huella del historial. Separar consultas y altas. |
| `extension/formulario.js` | `binding()` 21, `bindReal()` 71, validación de controles y destino. | Conservar los controles estructurales. No usar este detector para buscar medidas. |
| `pruebas/probar.py`, `pruebas/probar_lote.py` | Fixtures sintéticos, interceptación local, puente de Chrome simulado. Hoy se esperan descargas por lote. | Adaptar la prueba de descarga al nuevo contrato y mantener las regresiones de escritura. |

### 2.1 Evidencia de SITFA consultada

Referencias a entradas del arreglo `log.entries`, numeradas desde cero. Los archivos HAR originales y el libro privado **quedan fuera del paquete**. Se puede implementar con datos ficticios. Si se vuelven a consultar los HAR, hacerlo en el equipo autorizado, sin reproducir solicitudes ni copiar cookies, cuerpos o identificadores privados al repositorio.

- **familia.pjud.cl.har**. Entrada 0, vista inicial GET `InformesViewAccion.do`. Entradas 14 y 33, actualización de programas. Entrada 15, búsqueda POST `InformesDAction.do`. Se observaron selectores de tribunal, modalidad, programa y tipo de informe. El cambio de modalidad llama a `cambiaInforme()` y `buscaPrograma()`. La versión capturada usa una petición síncrona, pero la nueva extensión debe esperar evidencias de actualización efectiva.
- **pestaña.har**. Entrada 0, respuesta POST `InformesDAction.do`. El historial distingue Fecha Centro, Usuario Centro y Observación Centro de las columnas del tribunal. Hay campos ocultos por identificador con texto completo, estado y destino. La captura respalda la estructura de esta respuesta, no todas las variantes posibles de SITFA.
- **Riesgo central**. La búsqueda y el alta comparten nombre de formulario, ruta de destino y nombre de botón. La ruta o `irAccion` por sí solos no identifican la acción. La extensión debe diferenciar `tablaInforme` del listado, `TablaInforme` de la bitácora y el botón exacto de cada una. La ficha abierta por GET lleva `tipo_popUp=13` en URL, aunque el campo oculto pueda venir vacío. La respuesta POST puede perder los parámetros de URL.

## 3. Flujo de trabajo que debe entregar la nueva versión

1. Abrir SITFA en la sesión habitual. Desde Informes abrir la extensión. Se detecta un único documento válido para consultas.
2. Elegir el .xlsx de Waffle. Validar, calcular huella y mostrar combinaciones del libro junto con AP ya ocupada, AP vacía y casos sin clasificación. Ofrecer recuperar el avance si corresponde.
3. Seleccionar tribunal y modalidad. Pulsar **Ir a esta vista en SITFA** o cambiar la vista manualmente y pulsar **Actualizar cruce**. Mostrar por separado la vista solicitada y la realmente verificada.
4. Presentar fila, casilla, RIT, NNA, programa, vencimiento, texto desplegable y estado. Mostrar todas las filas de la página, incluidas las que no tienen contraparte. Las candidatas normales parten marcadas salvo exclusión previa.
5. Pulsar **Registrar seleccionadas (N)** tras autorizar el conjunto. Inspeccionar secuencialmente. Desviar las que tengan observación de hoy, registrar las demás y actualizar el resumen sin descargar.
6. En **Revisión de hoy**, comparar la observación previa con la propuesta, seleccionar una o varias y pulsar **Aprobar y registrar (N)**. Debe quedar claro que ese botón inicia altas reales. Poder excluir o postergar las restantes.
7. Cambiar de vista y repetir. Si quedan revisiones de otra vista, conservarlas agrupadas con una acción para volver a ella. No registrar fuera de la vista comprobada.
8. En **Finalizar**, mostrar totales y excepciones. Pulsar **Finalizar y descargar Excel**. Mantener disponible la acción **Volver a descargar** sin nuevas altas. Cerrar la sesión de trabajo de forma separada.

### 3.1 Ejemplo de aceptación reproducible con datos ficticios

Usar 199 filas ficticias de datos, 129 con TT previo y 70 con AP vacía. Crear una prueba sintética con las 70 presentes en SITFA y dos tribunales para ejercitar el cambio.

| Paso de prueba | Resultado simulado | Altas acumuladas | Descargas |
|---|---|---:|---:|
| DCE, 21 candidatas. Excluir 2 y detectar 3 con actividad de hoy | 16 confirmadas | 16 | 0 |
| Aprobar 2 de las 3 | 1 sigue en revisión | 18 | 0 |
| Cambiar de tribunal y registrar 28 AMB | 28 confirmadas | 46 | 0 |
| Registrar 20 FAE y 1 RES en sus vistas | 21 confirmadas | 67 | 0 |
| Finalizar dejando 2 excluidas y 1 en revisión | 67 nuevas marcas, 196 unos en AP y 3 vacías | 67 | 1 |

La copia debe diferir del original solamente en esas 67 celdas. Recargar la copia no genera nuevas propuestas para las 196 ya marcadas. Las exclusiones temporales no se inventan como un nuevo valor en AP.

## 4. Arquitectura propuesta y contratos

Mantener JavaScript local y el empaquetado de la extensión sin dependencias remotas. Partir de los scripts actuales. Los nombres siguientes indican responsabilidades y pueden adaptarse con una justificación breve. Evitar una reescritura completa.

| Módulo propuesto | Contrato mínimo | Qué no debe hacer |
|---|---|---|
| `sesion.js` | `abrir(file)`, `restaurar(file)`, `persistir(evento)`, `resumen()`, `prepararCopia()` | Invocar botones de SITFA o asumir que una descarga se guardó en disco. |
| `seleccion.js` | `agrupar(completas)`, `proyectar(vista, sesion)`, `excluir(ids)`, `congelarSeleccion()` | Alterar el archivo o dar por coincidencia el solo nombre del tribunal. |
| `revision.js` | `clasificar(historial, propuesta, dia)`, `huellaHistorial()`, `validarAprobacion()` | Aprobar al encontrar una marca local o por coincidencia de fecha. |
| `navegacion.js` | `detectarConsulta()`, `leerOpciones()`, `cambiarFiltros()`, `buscar()`, `validarResultado()` | Enviar observaciones, construir un POST, abrir bitácoras o cambiar credenciales. |
| `motor.js` | `procesar(seleccion, contexto)`, `procesarAprobadas()`, `detener()`, `confirmarResultado()` | Descargar por lote o repetir una solicitud de guardado. |
| `lote.html`, `lote.js`, CSS | Resumen, navegación, selección, revisión y finalización. Modo individual dentro del mismo panel o delegando al mismo motor. | Usar el DOM como registro definitivo del estado. |

Introducir los módulos en el orden en que se necesiten. Si se conserva la carga por etiquetas script, registrar dependencias antes de los consumidores, aislarlas por ámbito y actualizar los inyectores de producción y pruebas. Si se eligen módulos ES, demostrar que el código inyectado en los marcos sigue funcionando. Conservar el panel como coordinador y el proceso de fondo para abrir/enfocar. El estado recuperable debe sobrevivir al cierre del panel.

### 4.1 Identidad y almacenamiento

- **Libro**. Calcular SHA-256 sobre los bytes iniciales. Mantenerlos en memoria con `leerLibro()` y el método `copia()`. El nombre de archivo, tamaño y fecha de modificación no bastan para recuperar una sesión.
- **Ingreso**. Usar la misma normalización de `clave()` para los códigos de tribunal, causa e ingreso. En el formato observado corresponden a V, W y X. Leer por encabezados de Waffle. No convertir identificadores largos a Number. No usar el RIT, coincidencia aproximada, nombre o posición de pantalla como identidad.
- **Fila del libro**. Identificar por huella de libro, número físico de fila y huella de clave. Verificar también la huella del texto antes de restituir una confirmación. Congelar la regla actual de normalización de saltos de línea. El índice de la fila de SITFA sirve solo para pintar la vista.
- **Intento de alta**. Leer el diario heredado de `puente.js`, cuyo índice es SHA-256 de `RUS25-v1|clave|vencimiento`. Conservar las reservas vigentes. Añadir un índice de intentos no resueltos por ingreso que siga bloqueando aunque cambie la fecha, se recargue otra copia o cambie el número de fila. No bloquear futuras gestiones legítimas solo porque hubo una confirmación en otro período.
- **Vista**. Asociar pestaña, documento del marco, código de tribunal, modalidad, tipo de informe, programa si aplica y huella de la lista de claves y accesos. Invalidar la autorización al cambiar cualquiera de esos elementos o la selección. Un nuevo documento requiere nuevo cruce aunque presente las mismas filas.
- **Sesión persistente**. Guardar localmente un índice versionado de referencias y un registro pequeño por fila o intento. Conservar las confirmaciones de todas las vistas, no solo de la última. Limitarse a identificadores opacos, huellas, fila, estado, motivo codificado, día y versión. Evitar guardar el archivo, RUT, NNA, textos, cookies, URL con parámetros o cuerpos de respuesta. Las huellas también se deben tratar como datos protegidos.

Ejemplo orientativo de datos persistidos, con valores ficticios. Las autorizaciones y el contenido visible de revisión solo viven en memoria.

```json
{
  "schema": 2,
  "sessionId": "sesion-demo",
  "bookHash": "sha256-libro",
  "revision": 8,
  "state": "abierta",
  "rows": [
    {"n": 2, "keyHash": "k1", "textHash": "t1", "state": "excluida"},
    {"n": 3, "keyHash": "k2", "textHash": "t2", "state": "revision_hoy", "day": "2026-12-18"},
    {"n": 4, "keyHash": "k3", "textHash": "t3", "state": "confirmada", "attemptId": "a4", "receiptHash": "r4"}
  ]
}
```

**Consistencia.** Bajo el bloqueo de escritura, volver a leer la revisión de sesión y las reservas. Si otra ventana cambió los datos, actualizar la interfaz y anular la selección autorizada. Serializar escrituras del diario y comprobar lo persistido antes del clic. No suponer que actualizar varias claves locales y SITFA sea una transacción indivisible. Dar prioridad a la evidencia del intento sobre un contador o índice desactualizado. Reconstruir los totales a partir de filas únicas.

### 4.2 Estados y recuperabilidad

| Estado | Entrada o evidencia | Siguiente acción permitida | AP nueva |
|---|---|---|---|
| Pendiente de cruce | AP vacía, vista aún no contrastada | Buscar y cruzar | Vacía |
| Disponible | Coincidencia única en vista validada | Excluir o autorizar | Vacía |
| Excluida | Desmarcada por el usuario | Reincorporar y volver a validar | Vacía |
| En revisión de hoy | Al menos una entrada del centro de hoy | Revisar y decidir expresamente | Vacía |
| Duplicado | Mismo texto de Informes según comparación existente | Revisión separada | Vacía |
| Error previo al envío | No se preparó una solicitud de alta | Corregir, volver a cruzar y autorizar | Vacía |
| Reservada | Intento persistido antes del clic | Un clic en el proceso que creó la reserva, o investigación si se interrumpe | Vacía |
| Incierta | Falta evidencia concluyente después de reservar | Pausar y verificar en lectura, nunca reintentar automáticamente | Vacía |
| Confirmada | Relectura válida y comprobante asociado a fila y libro | Incorporar una vez a la copia | 1 |
| AP de origen ocupada | 1 numérico o texto, otro valor, fórmula o error | Informar y preservar | Original |

Las filas sin contraparte en el Excel se cuentan en la vista de SITFA, sin sumarlas al total del libro. Las que todavía no se consultaron en SITFA no se etiquetan como ausentes. La selección visual es independiente del estado de ejecución. Una fila con observación de hoy que se excluye conserva esa evidencia si vuelve a incorporarse.

**Invariante de exportación** — El conjunto de marcas nuevas es la unión sin repetidos de las filas con AP originalmente vacía y confirmación válida ligada al libro. Debe ser independiente del lote, orden, vista activa o modo utilizado. Si la relectura demostró el alta y falló el almacenamiento local, conservar la evidencia en memoria, pausar, ofrecer recuperación explícita de la copia y advertir que no se garantiza la restauración tras cerrar.

## 5. Ejecución por etapas

Los números de versión son hitos propuestos. Las etapas pueden entregarse como cambios separados dentro de una única versión final. Cada etapa debe quedar comprobable sin escrituras reales.

### E0 · Congelar la base y demostrar la regresión inicial

1. Crear una carpeta de trabajo distinta del directorio instalado. Verificar el hash y extraer el ZIP. Si existe un repositorio con cambios posteriores, compararlos y conservarlos antes de tocar archivos.
2. Identificar qué rutas arrancan lotes, registran de forma individual, descargan, cambian de documento o modifican el diario. Buscar también las llamadas indirectas a `descargar`, `exportar`, `guardar` y `chrome.storage.local.set`.
3. Ejecutar las dos pruebas originales en un perfil de prueba sin sesión institucional, con interceptación local y datos ficticios. Registrar versión de Chrome, Python, dependencias, resultado y limitaciones.
4. Crear una prueba de aceptación que falle inicialmente por las descargas por lote. Capturar también que el modo individual descarga de inmediato y que una observación de hoy distinta del texto no activa revisión en la base.
5. Crear fixtures sintéticos del formulario inicial, listado, resultado vacío, bitácora GET y respuesta POST. Representar el listado en un marco y la bitácora en documento superior independiente.

**Salida** — Informe corto de línea base, pruebas de aceptación iniciales y copia inalterada para retroceso. Si falla una regresión previa, distinguir el fallo de entorno del defecto de producto.

### E1 · Sesión acumulativa y exportación única · 0.3.0 · R1

1. Separar la apertura de libro de la actualización de vista. Con el mismo archivo conservar confirmaciones, exclusiones, pendientes e historial de intentos. Cambiar archivo con avance pendiente debe ofrecer conservar la sesión o finalizar, sin mezclar libros.
2. Implementar el almacén de sesión antes de retirar las descargas. Hacer que lote e individual compartan altas, reservas, errores y exportación. Preferir abrir el modo individual en el mismo panel para conservar el objeto File. Si se conserva otra página, exigir restauración del mismo archivo antes de escribir.
3. Calcular en cada cruce la proyección de la sesión sobre el listado actual. Al restaurar, recorrer el libro completo y recuperar confirmaciones verificables incluso de vistas que no estén abiertas. No recuperar automáticamente autorizaciones.
4. En `lote.js`, retirar el envío a descarga de `iniciar().finally`. En `panel.js`, retirar la descarga de `releer()`. Mantener la generación de prueba en memoria previa a las altas para comprobar que es posible producir el Excel. Esa prueba no debe modificar marcas ni crear una descarga.
5. Introducir **Finalizar y descargar Excel**. Tomar una instantánea estable bajo bloqueo, ejecutar `libro.copia(marcas)`, comprobar la salida y llamar una sola vez a `descargar()`. Deshabilitar el botón durante el proceso y evitar dobles clics. Si hay pendientes, mostrar desglose con opción de volver o finalizar con lo confirmado.
6. Informar «Descarga solicitada» cuando se use el enlace de descarga actual. Si el navegador la bloquea o el usuario la cancela, permitir repetir solo la exportación. No borrar la sesión por el mero clic. Separar **Cerrar sesión de trabajo** de la sesión autenticada de SITFA.
7. Simular cierre tras varias vistas y tras la reserva. Volver a seleccionar el libro idéntico y reconstruir el avance. Una copia con bytes distintos inicia una sesión separada y respeta sus AP existentes. Las reservas no resueltas siguen visibles y protegidas.

**Salida** — Tres lotes y un registro individual, cero descargas intermedias y una copia correcta al finalizar, incluso desde una cuarta vista. El avance no depende del atributo de descarga del navegador.

### E2 · Selección y panel de avance · 0.3.0 · R2

1. Añadir una primera columna con casillas accesibles, nombre de fila y estado legible por texto. Dar prioridad visual a las pendientes. Deshabilitar las no seleccionables explicando el motivo.
2. Mantener el conjunto de exclusiones por identidad de fila. Los filtros visuales, el ordenamiento y el botón de detalle no cambian las casillas. Ofrecer **Marcar visibles** y **Desmarcar visibles** con alcance indicado, además de **Ver excluidas** y **Reincorporar**.
3. Mantener seleccionadas por defecto las disponibles de la vista. Separar completamente las casillas de aprobación de hoy, que parten desmarcadas. Indicar si existen seleccionadas fuera del filtro visual. Mostrar el número real antes de autorizar.
4. Construir una lista inmutable de filas elegidas y una huella del conjunto. Al cambiar una casilla o vista, invalidar la autorización anterior. Durante el proceso impedir cambios de archivo, vista, selección o modo. Permitir **Detener después de la actual**.
5. Comprobar que una fila excluida desde el inicio no llega ni a la creación de la pestaña de bitácora. Cuando la exclusión sea posterior a una inspección, no preparar ni guardar. Nunca permitir deshacer un alta confirmada con una casilla.
6. Mostrar dos resúmenes separados. El del libro cuadra con el total Excel por estados exclusivos. El de la página cuadra con los registros SITFA, incluidas filas sin correspondencia, ambiguas o con AP ocupada. Las marcas previas y nuevas se contabilizan por separado.

**Salida** — Una exclusión hecha en DCE sobrevive a AMB, a un orden inverso del listado, a la restauración del archivo y al regreso a DCE. Reincorporarla requiere una nueva autorización.

### E3 · Revisión de observaciones del día · 0.4.0 · R4

**Punto de inserción** — En 0.2.1, `inspeccionar` llama a `sinDuplicado()` y devuelve identificadores y día. Esto no basta para mostrar evidencia ni detectar cambios de texto conservando el mismo ID. Sustituir la decisión basada en prefijos de mensajes de error por resultados estructurados. Mantener las comprobaciones de integridad de `historial()`.

1. Extender la lectura para obtener ID, tipo, etapa, fecha y hora del centro, usuario, texto completo, estado y envío. Usar los campos `HOBS_Centro_` por ID, no el resumen truncado visible. No transmitir la bitácora completa al panel si basta la evidencia de hoy o el duplicado exacto.
2. Capturar un día de referencia mediante `R25.today()`. Convertir el componente DD/MM/AAAA de Fecha Centro a ISO y comparar días de calendario. No usar las últimas 24 horas ni convertir medianoche local a UTC. Si cambia el día o la fecha es ilegible, detener la decisión y volver a inspeccionar. Una fecha no interpretable nunca equivale a ausencia de actividad.
3. Calcular la huella SHA-256 de una serialización determinista del historial ordenado por ID que incluya fecha/hora, autor, texto completo, tipo, etapa, estado y envío. Exigir identidad de intervención y conjunto íntegro. Mantener en memoria únicamente lo necesario para la revisión.
4. Determinar por separado `hayHoy` y `duplicadoExacto`. Dar precedencia al bloqueo de duplicado y mostrar ambas señales si corresponde. Excluir de la aprobación masiva los intentos inciertos, los duplicados exactos y los historiales incompletos.
5. Si hay actividad hoy, registrar el estado de revisión antes de cargar texto, reservar o enviar. Cerrar solo la pestaña creada por la extensión si sigue siendo la misma lectura y no contiene un borrador. Continuar con la siguiente fila ordinaria.
6. Mostrar en **Revisión de hoy** las entradas pertinentes con hora, funcionario, etapa, texto previo y texto propuesto lado a lado o apilados. Incluir todas las entradas de hoy, no solo la primera. Renderizar contenido no confiable mediante `textContent`. Presentar **Seleccionar revisables de esta vista**, **Aprobar y registrar (N)**, **Excluir** y **Postergar**.
7. Crear una autorización temporal por cada fila elegida, limitada a libro, clave, fila, huella del texto, día, vista y huella de historial. No persistirla ni aceptar un simple booleano global. Al volver de otra vista o de una sesión recuperada, releer la evidencia antes de permitir aprobar.
8. Reabrir una bitácora fresca para cada aprobada. Si el historial, el texto, la vista o el día cambiaron, anular la aprobación de esa fila, mostrar el motivo y pedir una decisión nueva. Si cambió el contexto general, pausar el grupo entero. Comprobar otra vez el DOM de la ficha inmediatamente antes del clic.
9. Aplicar las mismas reglas a la vía individual, incluso si el usuario cambia de modo tras revisar una fila. Las órdenes `preparar` y `guardar` deben rechazar una revisión pendiente sin autorización válida. Mantener la relectura posterior separada de la detección de hoy para que el alta recién creada no se bloquee a sí misma.
10. Devolver resultados por fila y totales del grupo. Consumir la autorización al procesarla. Detener invalida las autorizaciones no utilizadas. No aprobar ni escribir automáticamente nada al restaurar una sesión.

**Salida** — Tres observaciones distintas de hoy se apartan sin tocar el editor. Si el usuario selecciona dos y una cambió antes de procesarse, se registra únicamente la que mantiene su evidencia. La tercera permanece sin aprobar.

### E4 · Catálogo y navegación asistida · 0.5.0 · R3

Entregar primero el catálogo con cambio manual y después la automatización. El registrador debe poder seguir trabajando con la vista elegida manualmente aunque SITFA cambie su interfaz.

#### E4.1 Catálogo del libro

1. Agrupar las filas completas por código de tribunal y MODALIDAD, normalmente U. Obtener la etiqueta de tribunal de la planilla y contrastarla con las opciones de SITFA por código. Normalizar espacios para mostrar. Mantener «Sin clasificar» para metadatos faltantes o no reconocidos.
2. Contar por grupo las filas totales, AP ocupada, AP vacía, confirmadas, excluidas y en revisión. Las cantidades antes del cruce indican presencia en Excel. Informar por separado cuántas se verificaron en la página.
3. Conservar **Usar página actual**. La agrupación sirve para navegar y organizar, nunca para descartar un ingreso coincidente con AP vacía. Una discrepancia en el rótulo de modalidad se informa sin reincorporar filtros eliminados en 0.2.1.
4. Si un tribunal del Excel no está entre las opciones disponibles en la sesión, mostrarlo como no disponible. No inventar códigos ni seleccionar por parecido de nombres.

#### E4.2 Controles y separación de operaciones

| Elemento | Evidencia observada | Comprobación |
|---|---|---|
| Consulta inicial | `InformesViewAccion.do` | Permitir descubrir el formulario de búsqueda. Prohibir altas en esta fase. |
| Formulario | `InformesPpalForm`, POST a `InformesDAction.do` | Validar origen, destino, controles visibles y contexto de consulta único. |
| Tribunal | `COD_Tribunal_sel` | Seleccionar el código exacto entre opciones habilitadas. |
| Modalidad | `TIP_Consulta` | 1 = RES, 2 = AMB, 3 = FAE, 4 = DCE. El 0 no corresponde a una modalidad operativa. |
| Programa | `COD_CentroResidencial` | En la captura, la opción general insertada usa -1. Verificarla después de cada cambio. |
| Filtro | `TIP_Informe` | 1 y etiqueta Por vencer (a 25 días). Los valores 2 y 3 quedan fuera de alcance. |
| Buscar | `input[type=submit][name=irAccion]` con valor Buscar medida | Botón único de consulta, respeta Envio() y validaPag(). |
| Resultado | `tablaInforme` dentro del documento de resultados | Releer encabezados, filtros originales, tribunal, modalidad, claves y enlaces de Obs. |
| Ficha de trabajo | `IrPopUpInformesAccion.do` y `TablaInforme` | Únicamente el motor de registro, con una selección autorizada, puede entrar a la ruta de escritura. |

#### E4.3 Secuencia de navegación comprobable

1. Con el motor inactivo, obtener un bloqueo compartido con las altas. Identificar la pestaña vinculada al panel y sus marcos mediante `detectar()`. Incorporar un tipo de documento de consulta inicial además del listado ya detectado por 0.2.1. Rechazar contextos ambiguos.
2. Invalidar selección autorizada anterior antes de modificar controles. Si hay otra bitácora en edición, una vista ajena o pérdida de sesión, pausar. Mostrar filtros adicionales activos, por ejemplo programa, RUT, rol o fechas. No borrarlos silenciosamente. Para un grupo completo exigir el programa general y resolver los demás filtros con el usuario si restringen la consulta.
3. Seleccionar tribunal antes de modalidad. Emitir los eventos normales observados y comprobar la respuesta del selector de programas. Si ambos cambios disparan recargas, esperar a que concluya cada una. Comprobar que el programa corresponde al estado final, sin elegir por defecto un centro específico.
4. Seleccionar el tipo de informe 1. Validar los valores de todos los controles y la acción de búsqueda. Si ya está abierta una vista válida idéntica, permitir actualizar el cruce sin una navegación redundante.
5. Pulsar una sola vez el botón nativo **Buscar medida**. No llamar a `form.submit()`, no construir un POST, no simular sesiones, no invocar directamente la URL de programas ni aceptar alertas en nombre del usuario.
6. Esperar un documento de resultado válido dentro de la pestaña original, aunque cambie solo un marco. Como punto inicial usar 30 segundos y comprobaciones espaciadas, con un límite ajustable según medición. No considerar el transcurso de un tiempo fijo como prueba de éxito. Si SITFA actualiza en el mismo documento, exigir una señal verificable de resultado nuevo. Si no existe, pasar al modo manual.
7. Redetectar el documento e inyectar los módulos requeridos. Ejecutar `listado()` con sus validaciones originales. El control de filtros modificados sin buscar debe seguir vigente. No forzar propiedades como `defaultSelected` para que parezcan resultados válidos.
8. Comprobar códigos, filtro por vencer, encabezados, acceso `ShowObservaciones` y la huella de la vista. Solo entonces reemplazar el listado del panel y habilitar una nueva selección. Un resultado vacío acreditado muestra cero. Una tabla no identificable indica error, nunca cero ni reutilización de la cola anterior.
9. Si hay paginación, declarar el alcance «página actual». Permitir avanzar manualmente y actualizar. La búsqueda automática por todas las páginas requiere otra prueba y una decisión de producto. No afirmar que se procesó el tribunal completo si solo se examinó una página.

**Salida** — El usuario puede consultar dos tribunales y varias modalidades sin recargar el Excel. La navegación sola produce cero altas y cero descargas. Si falla, la selección manual sigue operativa conservando el avance.

### E5 · Robustez, recuperación y compatibilidad · 0.6.0

1. Reutilizar el bloqueo exclusivo `waffle-rus25` para control de procesos. Evitar bloqueos anidados. Bajo el bloqueo, refrescar el diario antes de cada envío y descartar autorizaciones obsoletas. Si hay otro panel activo, enfocar o informar. Este mecanismo no coordina equipos o perfiles distintos.
2. Validar la copia en memoria antes de iniciar un lote, incluidas las marcas anteriores. Si falla la comprobación del libro o el almacenamiento, no iniciar nuevas altas. Diferenciar falta de espacio, libro incompatible y error de sesión.
3. Registrar reserva duradera con ID de intento único antes de pulsar. No esperar un segundo clic si la respuesta del navegador se pierde al navegar. Verificar la respuesta en la misma pestaña con un documento nuevo. Un intento reservado que queda abierto al reiniciar pasa a incierto.
4. Verificar una sola entrada nueva, preservación de las anteriores, ID distinto, texto coincidente, autor válido, tipo Administrativa, etapa Informes, estado 9, envío 0 y fecha esperada. Conservar la tolerancia actual al salto de línea final. Si se cruza medianoche durante un envío, revisar el resultado en vez de repetirlo.
5. Comprobar y persistir el recibo antes de continuar. Si se interrumpe entre la confirmación y el guardado local, usar la reserva para impedir una repetición. Una reconciliación posterior necesita evidencia suficiente. Una anotación parecida por fecha o nombre no acredita el alta.
6. Distinguir respuestas mediante códigos como `REVISION_HOY`, `DUPLICADO`, `FICHA_NO_DISPONIBLE`, `VISTA_CAMBIO`, `SESION_VENCIDA`, `ENVIO_INCIERTO` y `FALLO_PERSISTENCIA`. No derivar decisiones de comparar frases de interfaz.
7. Cerrar exclusivamente pestañas creadas por la operación cuando siga acreditada su identidad y sea seguro cerrarlas. Ante incertidumbre, conservar el aviso y la evidencia. No recargar la respuesta POST ni usar Cancelar para volver al formulario.
8. Recuperar el diario de 0.2.1 sin borrarlo. Un recibo antiguo con mismo archivo, fila, clave y texto puede reconstruir una marca si se acredita la identidad. Una reserva anterior no resuelta bloquea. Los recibos individuales antiguos sin huella de archivo o fila requieren contraste manual. Conservar la opción de exportar lo confirmado antes de actualizar o retroceder de versión.

**Salida** — La sesión puede reabrirse sin reenvíos automáticos. Interrumpir, cerrar, cambiar de tribunal o agotar el tiempo de espera no genera TT falso.

### E6 · Integración y entrega · 1.0.0

1. Unificar etiquetas, resúmenes y mensajes en español. Botones con cantidad y propósito. Asegurar manejo con teclado, desplazamiento de tablas y lectura clara de la diferencia entre revisar, aprobar, registrar y descargar.
2. Ejecutar la matriz de pruebas siguiente. No repetir una suite larga por cada ajuste de estilo. Ejecutar al final ambas suites existentes adaptadas y la integración completa con sesión recuperada.
3. Empaquetar solo la extensión, pruebas sintéticas, instrucciones, resultados y registro de cambios. Comprobar instalación descomprimida en un perfil de prueba. Mantener la base intacta y una ruta de retroceso.
4. Separar en el informe de entrega los resultados locales, la comprobación institucional de solo lectura y las altas reales efectivamente verificadas. Si falta el piloto, entregar como versión candidata con esa limitación explícita.

## 6. Orden de ejecución de una fila y tratamiento de fallos

Pseudocódigo de referencia. Las funciones representan contratos, no código para ejecutar contra el sitio.

```text
procesarSeleccion(autorizacion)
  adquirir bloqueo exclusivo del perfil
  verificar sesión, libro, documento de resultados y selección congelada
  probar en memoria la copia potencial
  para cada fila seleccionada en orden
    si se solicitó detener, salir sin abrir la siguiente
    volver a validar clave, AP original, exclusión, reserva y acceso actual
    abrir una sola ficha nueva de esa intervención
    comprobar formulario, destino, identidad e historial completo
    si falta evidencia, aplicar la política de errores
    si hay un duplicado exacto, apartar y continuar
    si hay actividad hoy y falta aprobación vinculada, apartar y continuar
    si hubo aprobación y cambió su evidencia, devolver a revisión y continuar
    preparar texto de Excel, estado 9 y envío desmarcado
    revalidar selección, contexto, estado, día, historial y permiso
    si se detuvo antes de reservar, cancelar la preparación sin enviar
    persistir y releer reserva exclusiva
    realizar como máximo un clic de alta
    esperar respuesta de esa misma ficha sin reenviar
    si el alta no es inequívoca, dejar incierta y pausar
    registrar recibo, acumular fila y actualizar resumen
  liberar bloqueo y retirar autorización
  mostrar resultado sin descargar
```

| Situación | Respuesta del motor | Recuperación |
|---|---|---|
| AP ocupada, exclusión o falta de contraparte | Omitir y explicar | Sin clic ni cambio de AP. |
| Observación de hoy o texto idéntico | Apartar y continuar | Decisión en la sección correspondiente. |
| Error aislado de lectura antes de reservar | Continuar solo si está acreditado que no hubo clic, la vista sigue válida y no quedan fichas dudosas | Reintentar lectura bajo nueva selección. Ante repetición sistemática, pausar. |
| Identidad distinta, cambio de vista, página de acceso, alerta o estructura desconocida | Pausar antes de escribir | Restablecer sesión o vista y volver a cruzar. |
| Detener durante una operación | Antes de reservar, salir sin enviar. Una vez iniciado el intento, resolverlo sin repetir | Preservar lo ya confirmado y dejar intacta la cola pendiente. |
| Respuesta tardía, dos altas nuevas o fallo tras reservar | Pausar y dejar incierta, sin TT adicional | Leer de nuevo desde una ficha segura. Mantener bloqueada si falla la verificación. |
| Clic de descarga cancelado o bloqueado | Mantener sesión y recibos | Repetir solamente la descarga. |

**Límite de garantía.** El navegador y SITFA no comparten una transacción. La protección implementable es un solo clic por intento, bloqueo local y comprobación posterior. No se puede demostrar que otro funcionario no intervino entre la lectura y el guardado. Volver a abrir la ficha para las aprobadas y verificar el resultado reduce el riesgo. Si el DOM contiene datos antiguos, leer dos veces el mismo DOM no equivale a consultar una versión nueva del servidor.

## 7. Pruebas y criterios de aceptación

### 7.1 Preparación del entorno

El usuario final sigue usando Chrome y el .xlsx de Waffle. La extensión trabaja localmente sin instalar Python, automatizar Excel ni utilizar servicios externos adicionales. Comprobar las políticas institucionales sobre extensiones descomprimidas y descargas. No se requiere cambiar la configuración del equipo como parte del plan.

Las pruebas de desarrollo existentes usan Python, openpyxl, Playwright y Chrome. Identificar primero si están disponibles. Si faltan paquetes, usar un entorno virtual de desarrollo autorizado, sin instalación global. No enviar datos institucionales a herramientas remotas. En PowerShell, situarse en el directorio que contiene el ZIP. Usar un destino nuevo para la extracción.

```powershell
Get-FileHash -LiteralPath .\Registrador_RUS25_0.2.1.zip -Algorithm SHA256
Expand-Archive -LiteralPath .\Registrador_RUS25_0.2.1.zip -DestinationPath .\base-0.2.1
Set-Location -LiteralPath .\base-0.2.1
python --version
python -B -m pip show openpyxl playwright
python -B .\pruebas\probar.py
python -B .\pruebas\probar_lote.py
```

Usar una copia distinta para los cambios. Adaptar el comando al intérprete existente. Para las nuevas pruebas, simular el origen con datos ficticios y abortar el resto de la red. No portar cookies ni perfiles de producción. Añadir pruebas del paquete MV3 cargado de forma aislada cuando el entorno lo permita. La sustitución del puente por un doble de prueba no acredita por sí sola la inyección en marcos de Chrome.

### 7.2 Matriz mínima

| Prueba | Requisito | Estímulo | Resultado medible |
|---|---|---|---|
| T01 | Base | Listado sintético original de 63 ingresos y panel individual | Mantener el cruce, los controles del formulario y la relectura. |
| T02 | R1 | Dos lotes, cambio de modalidad y una alta individual | Cero descargas parciales. Una final con la unión de las marcas. |
| T03 | R1 | Detener, reiniciar panel y abrir el mismo libro en otra vista | Todas las confirmaciones anteriores disponibles. Ningún reenvío ni descarga automática. |
| T04 | R1 | Mismo nombre de archivo con bytes diferentes o filas reordenadas | No trasladar por número de fila las marcas de otro libro. |
| T05 | R1 | Cancelar descarga, pulsar de nuevo y hacer doble clic | Una solicitud por acción válida, ningún registro adicional. Original intacto. |
| T06 | R1/R2 | 21 claves DCE, 20 presentaciones distintas, filas ocultas y orden inverso | 21 candidatas si AP vacía, texto correcto por identidad, sin filtros por nombre, fecha o reglas de Waffle. |
| T07 | R2 | Desmarcar dos, filtrar, reordenar y volver a cruzar | Dos exclusiones conservadas. Ninguna apertura ni alta de esas filas. |
| T08 | R2 | Marcar visibles, dejar selección vacía o cambiarla tras autorizar | Alcance anunciado, botón inactivo cuando N = 0, autorización anterior inválida. |
| T09 | Base | AP con 1 numérico, 1 textual, 0, espacios, error o fórmula. Fórmula ajena a AP | AP no vacía se conserva, fórmula ajena no elimina una fila válida. |
| T10 | Base | Misma causa con distintos ingresos, claves duplicadas, texto faltante o superior a 2000 | Distinguir ingresos. Sin alta ambigua ni truncamiento. Motivo por fila. |
| T11 | R3 | Dos tribunales y RES, AMB, FAE y DCE, con programas que se actualizan | Orden correcto, un Buscar por cambio solicitado, nuevo cruce y cero escrituras por navegar. |
| T12 | R3 | Vista inicial, marco reemplazado y resultado vacío | Detectar el documento correcto. Limpiar cola anterior. Mostrar cero solo con evidencia suficiente. |
| T13 | R3 | Tribunal ausente, filtro de causa activo, programa no actualizado o alerta | No seleccionar valor similar, impedir guardado y ofrecer cruce manual. |
| T14 | R3 | Misma ruta de búsqueda y de alta, controles duplicados o página Vencidos | No confundir los botones. No realizar altas en una vista ajena. |
| T15 | R4 | Entrada del centro de hoy de otro usuario, otra etapa y texto distinto | Revisión previa, editor intacto, cero reservas y cero clics para esa fila. |
| T16 | R4 | Entrada de ayer, respuesta solo del tribunal hoy, varias del centro hoy y fecha inválida | Aplicar política declarada. Mostrar todas las del centro de hoy. Fecha ilegible sin alta automática. |
| T17 | R4 | Tres en revisión, aprobar dos y cambiar el texto histórico de una sin cambiar ID | Una alta válida, una aprobación invalidada y una sin aprobar. |
| T18 | R4 | Texto idéntico hoy o en un día anterior, con salto final de Excel | No duplicar ni marcar TT por inferencia. Bloquear aprobación ordinaria para ese caso. |
| T19 | R4 | Cambio de día entre revisión y alta. Cambio de libro o vista | Autorización caducada. Nueva inspección antes del clic. |
| T20 | Base | URL con tipo_popUp 13 y campo oculto vacío o 13. Valor 12, parámetro repetido o ingreso ajeno | Admitir los dos casos correctos y rechazar los contradictorios. |
| T21 | Base | Pasar de 15 a 16 entradas o de 15 a 17, respuesta POST sin query, envío 1 o estado distinto | Solo una entrada nueva íntegramente verificada puede marcar TT. Cero reenvíos. |
| T22 | R1/R4 | Cierre antes de reserva, después de reserva, tras clic y tras confirmar antes de exportar | Recuperar lo confirmado, bloquear lo incierto. Ningún clic automático al restaurar. |
| T23 | Todas | Abrir segundo panel, cambiar a individual y simular dos intentos sobre la misma clave | Un solo ejecutor. Ninguna vía alternativa omite la revisión o la exclusión. |
| T24 | R1 | Libro con estilos, filtros, filas ocultas, hojas adicionales y CC | Comparar archivos ZIP descomprimidos. Solo cambia el XML de INFORMES y únicamente valores AP esperados. |
| T25 | Todas | Escenario de 199 filas de la sección 3.1 | 67 altas verificadas, 196 TT = 1, tres vacías y una única descarga final. |
| T26 | R1 | Reserva antigua, comprobante antiguo sin fila y comprobante completo de 0.2.1 | No borrar reservas, no inventar correspondencias, recuperar solo comprobantes válidos. |
| T27 | Todas | Bloqueo del almacenamiento o falla de generación de copia | Si ocurre antes del clic, cero escrituras. Si es posterior, detener y conservar cualquier evidencia disponible. |
| T28 | Todas | Revisión del ZIP, registros, almacenamiento y tráfico del entorno sintético | Ningún dato real, token, HAR, libro, ruta de perfil, texto de bitácora o dependencia remota en la entrega. |

Registrar por prueba el entorno, resultado esperado, resultado observado, conteos de búsquedas, clics, reservas, lecturas, descargas y cambios AP cuando corresponda. Clasificar como aprobada, fallida, bloqueada o no ejecutada. Medir duración de lectura, apertura de ficha y confirmación por separado para ajustar esperas. El tiempo de SITFA depende de la red y del servidor, por lo que no se fija una velocidad sin medición.

### 7.3 Validación institucional progresiva

1. **Sin escritura**. Con una sesión autorizada, contrastar manualmente las opciones visibles y la identificación de filtros. Ejecutar solo búsquedas solicitadas. Verificar dos tribunales disponibles, dos modalidades y regreso a la primera. Si el entorno no lo permite, documentar el estado y conservar el modo manual.
2. **Solo lectura de fichas**. Con autorización para los datos, probar una entrada con actividad de hoy, otra sin ella y una con texto idéntico si existen. Validar las fuentes de fecha y el acceso a los textos completos. No crear datos para fabricar estos casos.
3. **Piloto de registro**. Únicamente cuando el operador decida ejecutar gestiones reales pendientes. Verificar una fila legítima, luego un lote pequeño con exclusión y, si se presenta un caso real, la aprobación agrupada. No escribir mensajes de prueba en causas reales. La autorización de un lote no se hereda por cambiar de vista.
4. **Cierre**. Comparar lo comprobado en bitácora con las AP del consolidado. Abrir una muestra del .xlsx en el Excel de destino y verificar que no pida reparación. Si no se dispone de Excel 2010, dejar esa compatibilidad como pendiente de comprobación específica.

## 8. Límites, prioridades y retroceso

| Riesgo o límite | Medida de diseño |
|---|---|
| Un HAR no representa todas las respuestas, marcos, permisos ni alertas | Detectar lo que existe en cada página. Si cambia el contrato, detener la operación afectada. |
| Una bitácora puede estar incompleta o paginada | No concluir que no hay actividad de hoy si falta evidencia. Mostrar revisión técnica. |
| Se cerró Chrome, venció la sesión o se limpió el perfil | Recuperación local solo con estado disponible y el archivo original. No prometer recuperación en otro perfil o equipo. |
| El usuario sustituye el Excel durante el trabajo | Aislar por huella. Conservar la sesión anterior y no mezclar libros. |
| El usuario cambia de modo o hay operaciones concurrentes | Un motor y un diario común. Ninguna garantía de exclusión mutua con otro computador. |
| Cambio de versión durante un intento | No actualizar mientras haya operaciones en curso. Resolver el intento o conservar su bloqueo. |
| Protección de información | Sin telemetría, servidores adicionales ni almacenamiento de bitácoras completas. Borrar datos temporales al cerrar. Separar la limpieza de sesiones terminadas de las reservas pendientes. |

**Prioridad** — Primero R1 y R2, después R4 y por último la navegación automatizada de R3. El catálogo manual puede adelantarse a R4 si ya existe el modelo de sesión. Esta secuencia permite usar y verificar el flujo central sin depender de automatizar el selector de SITFA.

**Retroceso** — Conservar el ZIP original y el perfil. Detener el proceso, descargar el avance confirmado y revisar lo incierto antes de sustituir archivos en la misma carpeta de la extensión. Mantener la compatibilidad del diario heredado. Si la base no puede reconocer una reserva nueva, no volver a usarla para ese ingreso hasta aclararlo. Recargar la extensión desde la administración de Chrome únicamente con el panel inactivo. Volver al código anterior no revierte altas ya guardadas en RUS.

### 8.1 Mejoras opcionales fuera del mínimo

| Mejora | Recomendación |
|---|---|
| Guardar avance | Botón voluntario para emergencias. Disponible únicamente por decisión del operador. Una descarga parcial no cierra la sesión. |
| Analizar todo sin registrar | Lectura previa de bitácoras con tiempo y conteo separados. Revalidar al registrar. |
| Reconocer un alta preexistente y marcar TT | Requiere una decisión expresa del usuario y evidencia verificable. Contabilizarla separada de una nueva alta. |
| Editar la observación y actualizar AO | Postergar. Cambia el contrato de salida y requiere pruebas de preservación de textos y estilos. |
| Recorrido autónomo de todas las vistas y páginas | Postergar hasta validar navegación, coincidencia, paginación, revisión y alcance de la autorización por lote. |

## 9. Instrucción de entrega para la IA ejecutora

> Trabaja desde la versión base indicada y lee este documento completo. Primero contrasta cada supuesto con el código vigente y emite una revisión breve con los riesgos, discrepancias materiales y ajustes justificados. Si hay una implementación posterior, compara y conserva el trabajo existente. Después ejecuta E0 a E6 en el alcance solicitado. No conviertas sugerencias opcionales en requisitos. Mantén una lista de R1 a R4 vinculada a cambios y pruebas. Para cada fase indica qué cambiaste, cómo lo comprobaste y qué falta. No realices altas reales durante el desarrollo. Utiliza datos sintéticos y conserva el modo manual cuando la navegación no esté acreditada. No publiques ni incorpores datos privados. Si falta acceso institucional, completa lo verificable localmente y señala qué piloto queda pendiente. Entrega el producto completo y el informe de verificación, no solo fragmentos de código.

### Archivos esperados de la futura entrega

- ZIP versionado con `extension/manifest.json` y todos los recursos locales para cargar la extensión descomprimida.
- `LEEME.txt` con actualización desde 0.2.1, operación paso a paso, significado de contadores, autorización de grupo, pausas, recuperación, descarga y retroceso.
- `pruebas/` con pruebas originales adaptadas y casos nuevos reproducibles. Datos exclusivamente sintéticos.
- `VERIFICACION.md` con matriz T01–T28, entorno, resultados, incidencias, riesgos pendientes, trazabilidad R1–R4 y diferencia entre simulación y validación institucional.
- Registro de cambios, versión efectiva, hash SHA-256 del ZIP y ubicación del código fuente editable. Sin cachés, perfiles de navegador ni archivos de trabajo reales.

**Definición de término** — El usuario puede trabajar con múltiples vistas en una sesión, elegir las filas, separar y aprobar las de hoy, detenerse y volver, y obtener voluntariamente el consolidado correcto. No hay escrituras fuera del ámbito de Informes por vencer, descargas involuntarias, duplicados inducidos por reintentos ni marcas sin confirmación. Una prueba institucional no ejecutada debe quedar identificada como tal.
