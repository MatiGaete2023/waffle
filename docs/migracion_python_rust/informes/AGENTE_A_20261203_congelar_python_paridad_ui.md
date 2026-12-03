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
| 3 | Inventario de controles: Python (CustomTkinter) vs Rust | PENDIENTE |
| 4 | Implementar controles faltantes | PENDIENTE |
| 5 | Auditoría de errores adicionales y correcciones | PENDIENTE |
| 6 | Verificación local, CI, informe | PENDIENTE |

## Hecho

- Paso 2: comparación de rótulos de botones/casillas/pestañas entre la base `d2c245e` y la rama actual en `ui.rs`, `descargador_ui.rs` y `meta4_ui.rs`. No hay controles retirados por el rediseño.

- Paso 1: aviso «Versión Python congelada (3-dic-2026)» en README, MIGRACION_RUST, anonimizador, descargador_lite (4), META4_Bitacoras, requirements, rust (6), app/MECHANICS, contracts (3), DISENO, VERIFICACION, informes/README e installer/LEEME.txt; política en `PYTHON_CONGELADO.md`.
- Paso 3 (parcial): inventario Python→Rust por rótulos. La mayoría son rótulos distintos o decisiones declaradas del usuario (variables Word por fila, exclusión manual, PDF, etc.).

## Texto propuesto para los archivos reservados al coordinador

Agregar bajo el título de `ESTADO.md`, `PLAN.md`, `CONTINUACION.md`, `REGISTRO_IMPLEMENTACION.md` y en `AGENTS.md` (sección Migración):

> **3-dic-2026 (usuario):** la versión Python ya no recibe mejoras ni actualizaciones salvo orden expresa. Ver `PYTHON_CONGELADO.md`.

## Falta

- Todo lo marcado PENDIENTE arriba.
