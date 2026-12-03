# Catálogo contextual — activación pendiente

> **Aviso · Versión Python congelada (3-dic-2026).** La versión Python (Flow Python: `src/`, `descargador/`, `tests/`, `anonimizador/`, `META4_Bitacoras/`, `descargador_lite/` y la rama `flow-python`) **ya no recibe mejoras ni actualizaciones, salvo orden expresa del usuario**. Se conserva solo como referencia funcional y como oráculo de las pruebas de Flow Rust; todo desarrollo nuevo se hace en `app/` (Flow Rust). Ver [PYTHON_CONGELADO.md](../../PYTHON_CONGELADO.md).

[Catálogo](catalog.json) conserva CT-01..CT-10 del documento 03 y CT-11 (19-oct-2026), con fuentes,
condiciones propuestas y límites. Ninguna genera hallazgos (`enabled: false`); falta
aceptación funcional individual y evidencia G1/G9 donde corresponda.

CT-01 y CT-02 están en `ACTIVA_SOLO_MOSTRAR` (decisión D5, WP-50): el Asistente muestra
la última observación atribuible al centro y las entradas posteriores de los últimos
cuatro meses (columna «Última obs. centro» y panel «Novedades posteriores» en Detalle).
No cambian observaciones, reglas, umbrales, `TT`, `CC` ni `RES`. Sin origen acreditado
se muestra `ORIGEN_DESCONOCIDO`. `nurus.capture.temporal.DISPLAY_RULES` debe coincidir
con este catálogo; vaciarlo es el rollback.

CT-05, CT-07 y CT-11 pasan a `ACTIVA_SOLO_MOSTRAR` por decisión del usuario del 19 de octubre
de 2026 (plan de ajustes, paquete 2), como avisos en la columna «Última obs. centro» y en el panel
«Novedades posteriores» (`nurus.personal.bitacora_avisos`). Las entradas «Centro» son las
observaciones propias del CSMP. CT-07 (B-01): la observación propuesta repite (≥0,92) la última del
centro. CT-11 (B-02, nueva): el correo de E-05 «solo correo» ya consta en la bitácora hace 30 días o
más; evaluar proyecto. CT-05 (B-03): observación «Al Tribunal» sin respuesta registrada pasados 30
días. Solo dentro del horizonte de cuatro meses; no cambian observaciones ni acciones.

`nurus.capture.temporal` implementa cronología de preview para CT-01/02/06,
exclusivamente con fixtures explícitas no sensibles. Producción informa contexto
NO_EVALUABLE y permite revisar hechos capturados íntegros. CT-03..10 se conservan
como diseño desactivado; no se declara su motor sustantivo implementado.

Ningún trámite titulado «informe» acredita recepción ni subsanación, ninguna glosa
acredita efecto jurídico, ninguna marca local acredita última observación remota.
Campos como origen/coverage deben ser acreditados en el alcance aceptado.

Para completar P10: dato requerido → fuente/alcance real → condición concreta →
fragmento aprobado → acciones candidatas → incertidumbre → fixture → diferencia
baseline → referencia de aprobación → prueba Windows/institucional aplicable.
Se activa cada regla por separado, con rollback, después de esa aceptación.
