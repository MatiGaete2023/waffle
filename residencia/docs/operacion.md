# Informe de Residencia · guía de uso y de pruebas

Versión de prueba del 1 de diciembre de 2026. **No usar todavía como informe oficial.** Todo se procesa en el equipo;
ningún original se modifica.

## Antes de empezar

**Datos.** La aplicación está hecha para tu planilla institucional y tus paquetes reales, con sus datos personales.
Se procesan solo en tu equipo. Trabaja sobre una carpeta de ensayo. Lo único que no debe salir de ahí es lo que se
envíe a terceros o a una IA para pedir ayuda (ver el final).

**Fecha de corte.** Con paquetes, el corte es **la fecha del paquete** y no se edita. Si agregas paquetes de días
distintos, se usa la más reciente y la aplicación lo avisa: conviene descargar Espera y Cumplimiento el mismo día.
Solo con exportaciones Excel (sin paquete) la fecha se escribe y se confirma.

## Probar sin datos reales (5 minutos)

1. Abre `InformeResidencia.exe` desde la carpeta de la entrega.
2. Pulsa **Cargar demostración ficticia**.
3. Comprueba el corte (31-10-2026, fecha del paquete) y pulsa **Calcular vista previa**.
4. En **Revisar**, selecciona cada fila (clic o flechas) y abre Q, V, W, H e I.
5. En **Exportar**, elige una carpeta y pulsa **Exportar los dos libros**.

Resultado esperado:

| Fila | Q | V | W | I |
|---|---|---|---|---|
| A en Espera | SI (resaltada) | SI | 22-10-2026 | 15 |
| A en Cumplimiento | SI (resaltada) | SI | 30-10-2026 (se conserva) | 15 |
| B en Cumplimiento | NO | NO | 29-10-2026 | 14 |

## Uso mensual

**1 · Importar.** Elige la planilla base (`.xlsx` con hojas CUMPLIMIENTO y ESPERA). Agrega los paquetes
`Captura_CSMP.zip` **o** una carpeta de exportaciones META4 / un consolidado (no ambas clases). Desde el segundo mes,
la base es el último informe emitido y se agrega **su control**. Revisa «Lo que se cargó»: qué columna se reconoció
para H, I, Q, R, V y W, qué columnas faltan y cuál es el corte. Despliega un paquete si necesitas revisar su cobertura.
Las acciones de carga y vista previa están al pie de la ventana.

**2 · Revisar.** Filtra por hoja, motivo o texto. Cada fila muestra antes, propuesta, resultado y evidencia.
- *Orden vigente*: hay una orden atribuida y abierta.
- *Orden por revisar*: cierre dudoso, orden sin atribución o lectura insuficiente. Se conserva el valor.
- *SI heredado*: se conserva el SI de la planilla o del listado manual. El detalle indica qué faltó y, cuando se conoce, el período consultado. Verifica en la causa si la orden sigue vigente antes de corregir Q.
- *Registros sin vincular*: para unir uno a una fila, elige la fila e indica quién decide y qué antecedente revisó.
- Si una causa muestra un solo NNA y su orden no lo nombra, puedes confirmar que es el único.

**3 · Exportar.** Revisa los cuadres y exporta. Se crea `Residencia_AAAAMMDD` (o `_v2`, …). Exportar no resuelve
ninguna alerta: quedan en el control. No abras ni cierres ventanas de Excel ocultas durante la exportación.

## Comportamientos esperados que no son errores

- **Q casi nunca pasa a NO.** El descargador actual declara la historia como no integral, así que un cierre se propone y
  se alerta, y la celda conserva su valor. Solo cambia a NO con historia integral o con un inventario verificado.
- Una fila que no aparece en las fuentes **no se borra** (una ausencia no acredita egreso).
- Dos filas idénticas sin identificador quedan sin actualizar hasta que alguien elija.

## Requisitos y límites

- Windows y **Excel de escritorio** para exportar. Unas 300 filas con 30 traslados y 20 altas se exportan en bloque para mayor rapidez.
- La exportación se detiene si la hoja está protegida, contiene una **tabla de Excel** o tiene fórmulas hacia otra hoja.
- El operativo contiene `CUMPLIMIENTO`, `ESPERA`, `NNA con Orden de Busqueda` (actualizada con los datos disponibles) y `Resumen`, además de la columna `REGLA ALERTA COLOR` al final de `CUMPLIMIENTO` y `ESPERA`. El control trae su propio `Resumen`, `Equivalencias`, el listado de órdenes y el catálogo como valores.
- Se pueden agregar equivalencias de residencias adicionales en un archivo `equivalencias_residencias.csv` junto a la planilla base (columnas `VARIANTE,RESIDENCIA EQUIVALENTE`), o en la hoja `Equivalencias` del control del mes anterior.
- Si una exportación se interrumpe por un cierre forzado o un corte de luz, puede quedar una carpeta
  `~residencia-…` en el destino (contiene datos personales): no es una entrega; bórrala a mano y revisa si quedó Excel abierto en el
  Administrador de tareas.

## Lista de comprobación para tus pruebas (con tu planilla)

1. ¿Importar reconoce las columnas correctas para H, I, Q, R, V y W?
2. ¿El número de registros por hoja coincide con tu planilla? ¿Y con los paquetes?
3. Revisa altas y traslados con y sin RUT. Confirma que los RUT ausentes aparecen como `0-0` y que el código Mejor Niñez coincide con el catálogo.
4. Revisa órdenes vigentes y heredadas, nombres sin anotaciones y que H, R y W se vean como DD-MM-AAAA.
5. En Excel, revisa formatos, notas, anchos, colores y filtros. Compara las dos hojas Resumen.
6. ¿El control explica cada cambio y conserva las 20 columnas del listado y los cupos?
7. En el segundo mes, usa el operativo y el control recién emitidos. Edita o reordena alguna fila antes.
8. Compara con el circuito anterior usando los mismos insumos y corte.

## Cómo informar un problema sin enviar datos

Esto vale para lo que compartas fuera de tu equipo, no para usar la aplicación. **No envíes la planilla, los paquetes,
el control, capturas de pantalla ni nombres, RUT o RIT.** Basta con:

- El texto del error, quitando nombres y rutas.
- De «Lo que se cargó»: las líneas de columnas reconocidas y no reconocidas, y cobertura/filas por consulta.
- Cuántas filas hubo, altas, traslados, alertas y «sin vincular».
- El código de la alerta (columna MOTIVO de la hoja Alertas), por ejemplo `COTEJO_AMBIGUO`.
- Si aparecen **0 registros residenciales** con paquetes: la aplicación supone que Residencia es la modalidad `1`.
