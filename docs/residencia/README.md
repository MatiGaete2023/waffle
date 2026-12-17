# Proyecto Residencia

Esta carpeta reúne el diseño para generar el Informe de Residencia CSMP a partir de una planilla base y los paquetes de Waffle. La entrega mensual comprende un Excel operativo con **Cumplimiento, Espera y Resumen** y un **Excel de control** con cambios, alertas, listado manual de órdenes y catálogo de residencias.

| Si necesitas… | Documento |
| --- | --- |
| Retomar el desarrollo o revisar qué debe cumplir el producto | [Plan de ejecución e implementación](./Plan_ejecucion_Informe_Residencia.md). Las secciones 3 a 6 detallan las 12 decisiones confirmadas. La sección 7 ordena las diez tareas y la sección 9 define las 18 pruebas de aceptación. |
| Identificar los datos disponibles en cada paquete | [Informe de integración con Waffle](./Informe_Waffle_Integracion_Residencia.md). Describe el contrato, los archivos opcionales, su cobertura y los límites de verificación. |
| Conservar el comportamiento de las herramientas anteriores | [Análisis del consolidador y del comparador](./Analisis_Codex.md). Inventaría sus entradas y salidas y documenta las funciones y los criterios de cotejo. |

## Punto de partida

Las reglas de negocio acordadas están en el plan. El informe de integración conserva propuestas exploratorias anteriores. Para el producto mensual prevalecen las decisiones posteriores del plan.

La rama parte del commit `d2c245eeae4e0f14548a0a6b548ab053969dca05`. El análisis de Waffle se hizo sobre `fcacff73bf62a67236f801913bc90d55d286d8b4`. Entre ambos cambian, entre otros, el lector de capturas, la revisión, el productor de paquetes y el motor de historia. En **T01**, comprobar esos cambios y fijar la referencia de las pruebas antes de portar reglas. [Comparación de las dos revisiones](https://github.com/MatiGaete2023/waffle/compare/fcacff73bf62a67236f801913bc90d55d286d8b4...d2c245eeae4e0f14548a0a6b548ab053969dca05)

Para empezar, preparar una plantilla ficticia con una causa compartida, dos ingresos de un mismo NNA, una nota en W y una justificación exclusiva de Espera. En **T02**, utilizarla para verificar que la nota sigue a su registro al moverlo y que los campos manuales se recuperan al mes siguiente. El ejemplo de la sección 8 del plan detalla los valores esperados por fila.

**Desde el 3 de diciembre de 2026, Residencia está integrada en Flow Rust** (Flow Studio → Residencia, decisión 2.C). Carga paquetes desde el Descargador, muestra cobertura por fuente, revisa duplicados y exporta con Excel de escritorio. El crate es [`residencia/`](../../residencia/README.md). El estado vigente está en [ESTADO.md](../migracion_python_rust/ESTADO.md); la [bitácora de ejecución y traspaso](./EJECUCION_20261201.md) conserva el desarrollo del prototipo. El piloto con datos reales sigue pendiente. Los documentos utilizan estructura de planilla y casos ficticios para que el equipo pueda continuar sin datos personales.
