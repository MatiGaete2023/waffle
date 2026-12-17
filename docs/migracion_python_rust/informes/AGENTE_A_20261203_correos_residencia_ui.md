# Informe del encargo A · Correos, Bitácora y Residencia

## Firma

- Implementación y auditoría: **Orquestador · Codex**, que retomó el alcance de A durante la pausa de los ejecutores.
- Herramienta y modelo: Codex, GPT-6.
- Identidad git: `Codex <codex@example.test>`.
- Clon: `D:\cmgaete\Downloads\Morph\waffle`.
- Rama: `estudio/integracion-residencia-resiliencia-20261203`.
- Commit de implementación:
  - `78749503a88268ab8f2ca4ca4adc8a7cf8e57cdd` · Integra Residencia, gestión de borradores y reglas BIT-01 y MOT-01.

## Cambios

- **Correos 1.B.** El selector ofrece las plantillas activas de Ajustes. La vista previa admite filas marcadas como nómina opcional, edición y adjuntos con huella. El CC obligatorio se mantiene al añadir al lote y al guardar. La eliminación individual o masiva se puede deshacer. Al recalcular se conservan los borradores personalizados y se invalidan las huellas de la lista.
- **BIT-01.** Los datos del Centro en una fila verificada acreditan su gestión. «Al tribunal» se muestra como gestión del Centro con cargo al tribunal; una advertencia sobre la respuesta no invalida la observación.
- **MOT-01.** La fecha de ingreso vigente del mismo programa activa la observación aprobada, la sugerencia de `RES = NOMENCL` y la nomenclatura Word «Ingreso Efectivo». El valor de RES derivado se recalcula cuando cambia el contexto; los valores manuales se trasladan al recalcular, conciliar o reabrir.
- **Residencia 2.C y R-05.** Flow Studio reutiliza `flow-residencia` como librería desde el rail, Ctrl+K o «Abrir en Residencia». La importación, la vista previa y la entrega usan los contratos de la librería. La cobertura cuenta lecturas acreditadas, parciales, fallidas y ausentes por fuente. Duplicados está disponible en la revisión y en Control; el Informe de Envío institucional limpio mantiene sus tres hojas.
- **Integración de C.** El reempaquetado admite respaldos completos sin catálogo ni conexión, conserva el ZIP anterior y comparte la publicación del ZIP y su diagnóstico con el flujo normal.

## Evidencia

- Windows: 158 pruebas de biblioteca, 172 del ejecutable y 4 del instalador. Las pruebas que exigen el ZIP de contexto de Flow Python quedaron omitidas.
- `flow-csmp`: 7 pruebas con el lockfile de la aplicación. Residencia: 92 pruebas y 9 omitidas con todas las funciones.
- Clippy de biblioteca, control del inventario de escrituras, solo lectura, correos/RIT, RUT, textos y umbrales y referencia Python en verde.
- Las pruebas de regresión cubren el ZIP sintético de BIT-01/MOT-01, el texto aprobado, la salida Excel/Word, la plantilla sin Trabajo, eliminación y deshacer, cobertura y duplicados, y la disponibilidad del reempaquetado sin catálogo.
- Pendientes para el cierre: CI de integración y entrega Windows, revisión visual de las capturas y prueba operativa del usuario.
