# AVANCE · Agente A · 3-dic-2026 · Congelar Python, paridad de controles y correcciones

> Archivo de seguimiento vivo: se actualiza tras cada paso para poder retomar si se corta la sesión.

## Firma

- Agente: A · Antigravity
- Rama: `estudio/agente-a-resiliencia-ui-20261202` (continuación)
- Identidad git: `Antigravity <noreply@github.com>`
- Commits de esta tanda: (se completan al publicar)

## Encargo del usuario (3-dic)

1. Anotar en toda la documentación que la versión Python **ya no recibe mejoras ni actualizaciones salvo orden expresa**.
2. Revisar que la versión Rust muestre **todos los botones y opciones** de la vista anterior.
3. Corregir otros errores hallados.
4. Orden: revisar → analizar → planificar → implementar; mantener este avance al día.

## Plan

| # | Paso | Estado |
|---|------|--------|
| 1 | Inventario de documentos y aviso de congelación de Python | HECHO: aviso en 21 documentos + `PYTHON_CONGELADO.md`. Quedan sin tocar por regla: `ESTADO.md`, `PLAN.md`, `REGISTRO_IMPLEMENTACION.md`, `AGENTS.md`, `CONTINUACION.md` (texto propuesto abajo) y los árboles congelados `descargador/`, `src/`, `tests/` (romperían `verificar_referencia_python.py`) |
| 2 | Inventario de controles: Rust antes (`d2c245e`) vs ahora | HECHO: solo 4 rótulos renombrados (espacios, `＋`→`+`, icono 📊), ninguno retirado |
| 3 | Inventario de controles: Python (CustomTkinter) vs Rust | HECHO: sin brechas funcionales nuevas; ver abajo |
| 4 | Implementar controles faltantes | HECHO: panel de avisos de Trabajo abierto por defecto (antes oculto tras un botón) |
| 5 | Auditoría de errores adicionales y correcciones | HECHO: README citaba extensión 2.12.0 (ahora 2.13.0); resto revisado sin hallazgos |
| 6 | Verificación local, CI, informe | PENDIENTE |

## Hecho

- Paso 2: comparación de rótulos de botones/casillas/pestañas entre la base `d2c245e` y la rama actual en `ui.rs`, `descargador_ui.rs` y `meta4_ui.rs`. No hay controles retirados por el rediseño.

- Paso 1: aviso «Versión Python congelada (3-dic-2026)» en README, MIGRACION_RUST, anonimizador, descargador_lite (4), META4_Bitacoras, requirements, rust (6), app/MECHANICS, contracts (3), DISENO, VERIFICACION, informes/README e installer/LEEME.txt; política en `PYTHON_CONGELADO.md`.
- Paso 3 (parcial): inventario Python→Rust por rótulos. La mayoría son rótulos distintos o decisiones declaradas del usuario (variables Word por fila, exclusión manual, PDF, etc.).

## Hallazgos de la paridad de controles

- Rust vs Rust (base `d2c245e` → hoy): 4 rótulos con otro espaciado/icono; **ningún control retirado**. «Deshacer», «Vista previa del documento», barra masiva, correo por fila y revisión de bitácoras siguen.
- Único control que el rediseño había ocultado: el panel «Frente a la captura anterior / Órdenes de búsqueda / Avisos del paquete» quedaba tras el botón «⚠ N panel(es) de avisos»; ahora aparece abierto (el botón lo plega).
- Python vs Rust: los rótulos faltantes son decisiones ya declaradas del usuario (variables Word por fila, exclusión manual, vista PDF, módulos de manuales aparte) o equivalentes con otro nombre (Contactos: 🗑 quitar; Resultados: «Abrir», «Carpeta»; Ajustes: plantillas y matrices). Posibles extras de Python no portados, solo si el usuario los pide: «Copiar resumen», «Adjuntar a todos…», «Buscar destinatario», «Exportar caso de prueba anónimo», «Editar matriz en Word».
- Hechos secundarios: 5 avisos `dead_code` en el binario de pruebas (`date_of`, `Frag::grupo/texto`, `estado_export`, `tabla_observaciones`, `powershell_exe` solo en Windows); no son errores.

## Texto propuesto para los archivos reservados al coordinador

Agregar bajo el título de `ESTADO.md`, `PLAN.md`, `CONTINUACION.md`, `REGISTRO_IMPLEMENTACION.md` y en `AGENTS.md` (sección Migración):

> **3-dic-2026 (usuario):** la versión Python ya no recibe mejoras ni actualizaciones salvo orden expresa. Ver `PYTHON_CONGELADO.md`.

## Falta

- Todo lo marcado PENDIENTE arriba.
