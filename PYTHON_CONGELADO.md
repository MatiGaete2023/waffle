# Versión Python congelada

**Desde el 3 de diciembre de 2026, la versión Python (Flow Python) ya no recibe mejoras ni actualizaciones, salvo orden expresa del usuario.**

## Qué queda congelado

- `src/`, `descargador/` y `tests/` (árboles fijados por [`app/qa/REFERENCIA_PYTHON.json`](app/qa/REFERENCIA_PYTHON.json) y verificados por `tools/verificar_referencia_python.py`).
- `anonimizador/`, `META4_Bitacoras/` y `descargador_lite/` (código Python y su documentación).
- La rama [`flow-python`](https://github.com/MatiGaete2023/waffle/tree/flow-python).

## Qué sigue vivo

- **Flow Rust** (`app/`, `flow_rust.exe`) es la única versión que evoluciona: funciones nuevas, correcciones, rediseño y entrega.
- Python se usa solo como **referencia funcional** (reglas, contratos, flujos y casos de prueba) y como **oráculo** de las pruebas de paridad de Flow Rust.

## Reglas

- No se agregan funciones ni correcciones a Python. Un error en Python se corrige en Flow Rust o se documenta como diferencia declarada.
- Excepción: una **orden expresa del usuario** por escrito. Entonces se anota aquí la fecha, el alcance y el motivo.
- Los árboles `descargador/`, `src/` y `tests/` no pueden cambiar sin romper `tools/verificar_referencia_python.py`; por eso su documentación interna no lleva este aviso y remite a este archivo.

## Órdenes expresas registradas

_Ninguna._
