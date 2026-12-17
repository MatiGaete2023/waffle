# Traspaso · Residencia: cambios para acercarse a la planilla final (17-12-2026)

Documento autocontenido para integrar estos cambios junto a otras mejoras. Análisis de origen: [ANALISIS_RESIDENCIA_VS_FINAL_20261217.md](ANALISIS_RESIDENCIA_VS_FINAL_20261217.md) (§4 propuestas, §6 aplicados).

## Firma

- Herramienta: Claude Code, sesión en la nube (sin letra de agente).
- Rama: `claude/kind-dijkstra-dxwq3s`.
- Base del parche: `6251569` (cabeza de `estudio/integracion-auditoria-v2-20261216`).
- Commits:
  - `6b57800` · análisis y `tools/comparar_residencia.py`
  - `add842c` · merge de `estudio/integracion-auditoria-v2-20261216`
  - `f820f1f` · código y pruebas (contenido del parche)
  - `3f2552c` · `ESTADO.md` y registro a `HECHO`
- CI en verde sobre `f820f1f`: Flow Rust local [50080995908](https://github.com/MatiGaete2023/waffle/actions/runs/50080995908) (Linux y Windows) y Residencia [50080991615](https://github.com/MatiGaete2023/waffle/actions/runs/50080991615). Sin `.exe` de entrega.

## Cómo aplicar

- Parche: [RESIDENCIA_BRECHA_FINAL_20261217.patch](RESIDENCIA_BRECHA_FINAL_20261217.patch). Toca solo `residencia/`: 13 archivos, +376 −43.
  - SHA-256: `42f3f6a6f49bcfee700f99aeff4b2dbed89a563cdc694fae3a3c3487ee995196`.
- Aplica limpio sobre `6251569`. No aplica sobre `estudio/paridad-python-rust-20261119`, porque esa rama no tiene `residencia/`.
- Comandos:

  ```bash
  git apply --check docs/migracion_python_rust/informes/RESIDENCIA_BRECHA_FINAL_20261217.patch
  ```

  ```bash
  git apply docs/migracion_python_rust/informes/RESIDENCIA_BRECHA_FINAL_20261217.patch
  ```

  ```bash
  cargo test --manifest-path residencia/Cargo.toml --locked
  ```

- Otra opción: `git cherry-pick f820f1f`.

## Decisiones que lo sustentan

- Usuario, 17-12: «aplica tus criterios que reducen la brecha; aunque el producto oficial tiene errores, lo que entregue la herramienta debe parecerse lo más posible a ella».
- Usuario, 17-12: NAD = Línea de Representación Jurídica Especializada de NNA «La Niñez y Adolescencia se Defiende». El valor va en Curador (X).
- No se copian los errores propios de la final (§2.9 del análisis): H con día y mes invertidos, I sin recalcular, L con «FEMENINO» y la fórmula `E2/B2`.

## Cambios

Cada ítem se puede integrar por separado, salvo las dependencias que se indican. Todos viven en `residencia/src/`.

### R-BF-01 · Enlace por RUT+RIT con cambio de residencia

- **Antes:** si la residencia de la fuente contradecía la de la fila, no se enlazaba (`COTEJO_AMBIGUO` o fila sin datos).
- **Ahora:**
  - `cotejo.rs` (`cotejar`): se enlaza si RUT y RIT coinciden y ninguna otra fuente está en la residencia de la fila.
  - `corrida.rs` (`evaluar`): en filas enlazadas que no son alta, si `catalogo.resolver(derivación)` da otra clave canónica, escribe C con la regla «C · residencia de la fuente» y la alerta «Cambio de residencia: «A» → «B»». También escribe tipo de residencia y ubicación cuando el catálogo los trae.
- **Prueba:** `tests/corrida.rs::brecha_planilla_final_enlace_residencia_curador_w_i_y_altas` (fila «Traslado»).

### R-BF-02 · Alias de residencia con localidad al final

- `texto.rs`: nueva `pub fn sin_localidad_final(clave) -> Option<String>`. Quita una entrada de `LOCALIDADES` al final si quedan 2 palabras o más.
- `catalogo.rs` (`resolver`): si la búsqueda exacta falla, reintenta sin la localidad, respetando los conflictos.
- Caso cubierto: «RVA CASA CENTRAL HUALPEN» → «RVA - CASA CENTRAL».
- **Prueba:** `brecha_…` (fila «Comuna», derivación «RVA AURORA CENTRAL CONCEPCION»).

### R-BF-03 · Encabezado de código de la planilla institucional

- `entrada/plantilla.rs` (`Columna::reconocer`): «COD/ MEJOR NINEZ» y «COD. MEJOR NINEZ» se reconocen como `Codigo`.
- N1: antes no se reconocían, así que la columna D nunca se escribía con la planilla real. Es un defecto independiente del resto; conviene integrarlo aunque se descarte lo demás.
- **Prueba:** `tests/corrida.rs::encabezados_de_codigo_de_la_planilla_institucional`.

### R-BF-04 · W sin exigir autoría acreditada

- `reglas/bitacora.rs`:
  - `Entrada.inciertas` pasa de `usize` a `&'a [Intervencion]`. **Cambia la firma.**
  - Nueva constante `AVISO_INCIERTA`.
  - Si la bitácora incierta más nueva con fecha ≤ corte es más reciente que la propia, o no hay propia, se ESCRIBE con el motivo «Última bitácora del mes, sin autoría acreditada» y una alerta.
  - Se elimina la rama que dejaba REVISAR.
- `evidencia.rs`: `Bitacora` gana `fechas_inciertas: Vec<Intervencion>`. **Campo nuevo en un struct público.**
- **Pruebas:** `tests/reglas.rs` (autoría incierta y casos mixtos) y `brecha_…` (W 25-11-2026 desde un origen `DESCONOCIDO`).

### R-BF-05 · V: de NO a SI queda propuesto

- `reglas/ambulatoria.rs`: en filas existentes con base NO y programa vigente, el resultado es `Resultado::revisar` (conserva NO y propone SI). Con base vacía sigue escribiendo SI.
- `tests/datos/esperado_s8.json`: V esperado = "NO" en A1 y A2, más la clave `_decision_20261217` con la nota.
- **Pruebas:** `tests/reglas.rs` p09 y p10, y el golden s8.

### R-BF-06 · Curador en 3 categorías

- `corrida.rs`: nueva `pub fn categoria_curador(&str) -> Option<String>`.
  - PROGRAMA MI ABOGADO: contiene «MI ABOGADO».
  - NAD: «NAD», «SE DEFIENDE», «REPRESENTACION JURIDICA ESPECIALIZADA» o una persona natural (empieza con «(» y tiene 7 dígitos o más).
  - NO POSEE: «NO POSEE», «NO TIENE», «SIN CURADOR» o «NO».
  - Cualquier otro texto: `None`, y el valor no se toca.
- Se aplica en dos lugares: en la limpieza de la base (bucle `[Residencia, Nombre, Rut, Codigo, Curador]`) y en el autocompletado desde la fuente (`elegible` acepta un cambio de categoría).
- **Pruebas:** `tests/corrida.rs::categorias_de_curador_de_la_planilla` y `brecha_…`.

### R-BF-07 · Valores por defecto de las altas

- `corrida.rs`: si la celda está vacía o es un marcador, se escribe con la regla «Alta · valor por defecto» y la fuente «Planilla institucional»:
  - L = CHILENA
  - S = NO
  - T = N/A
  - U = NO
  - V = NO
  - X = NO POSEE
  - Y = OB VIGENTE si Q = SI; si no, FALTA APLICAR NOMENCLATURA
- Una alerta `VALOR_POR_DEFECTO` por alta, que lista los campos puestos.
- **Depende de:** R-BF-06 (X usa la misma categoría).
- **Prueba:** `brecha_…` (fila «Alta»).

### R-BF-08 · I en filas sin enlace y grafía del catálogo

- `corrida.rs`, rama sin registro: si la fila no es alta y H es una fecha válida, I se recalcula con `edad::evaluar` (`fuente: &[]`), con la fuente «Fecha de nacimiento de la planilla».
- `corrida.rs`, limpieza: C toma la grafía del catálogo de cupos cuando la clave canónica coincide y el catálogo trae código. Ejemplo: «REM - Ayelén».
- **Prueba:** `brecha_…` (filas «Sin enlace», I = 15, y «Grafía»).

### R-BF-09 · El envío conserva las hojas institucionales y RESUMEN OB

- `entrada/plantilla.rs`:
  - `Base` gana `pub conservadas: Vec<String>`. **Campo nuevo en un struct público.** Solo lo construye `plantilla::leer`; `app/` compila sin cambios.
  - Nuevas `es_hoja_resumen_ob` y `es_hoja_conservada` (MIGRANTE, CUPOS, RESUMEN OB).
- `salida/operativo.rs`:
  - El plan JSON agrega `conservar` y `resumen_ob {hoja, fila: 2, valores: [total, con OB, causas P, causas X]}`.
  - Nueva `pub(crate) fn resumen_ob(&Corrida) -> [u32; 4]`.
- `salida/operativo.ps1`:
  - No borra las hojas de `conservar`.
  - Escribe B2–E2 de RESUMEN OB si la celda no tiene fórmula. F2 no se toca.
  - El conteo y el orden de hojas en la verificación final suman las hojas conservadas.
- **Prueba:** `salida/operativo.rs::pruebas::plan_respeta_decision_2c_y_origen_xls`. Afirma `conservar` = [NNA Migrantes, RESUMEN OB] y `valores` = [n, 1, 1, 0].
- **Límite (N1):** el guion de Excel no se probó; en Linux no hay Excel. Falta una corrida real en Windows.

## [CONFLICTO_ABIERTO] R-BF-09 frente a la decisión 2.C

- N1: `ESTADO.md` registra la decisión **2.C** (03-12): «Envío institucional limpio conserva las tres hojas del Informe». También el informe del Agente B (R-06): «quita … hojas auxiliares previas en Envío Limpio».
- N1: R-BF-09 conserva además Migrantes, RES-CUPOS y RESUMEN OB, en ambos perfiles. La planilla final tiene 6 hojas.
- Hay que decidir una de estas opciones:
  - **(a)** Mantener R-BF-09 y registrar que la decisión del 17-12 reemplaza a 2.C.
  - **(b)** Limitarlo a Revisión interna: en `salida/mod.rs`, pasar `conservar` vacío en `PerfilEntrega::EnvioLimpio`.
  - **(c)** Descartar R-BF-09.
- N2: (a) es lo coherente con «parecerse lo más posible a la final», pero no se aplica sin tu decisión, porque 2.C fue una decisión expresa.

## Cambios de API para otras ramas

```yaml
reglas::bitacora::Entrada.inciertas: usize -> &'a [Intervencion]   # rompe a quien construya Entrada
evidencia::Bitacora: + fechas_inciertas: Vec<Intervencion>         # rompe literales de struct
entrada::plantilla::Base: + conservadas: Vec<String>               # rompe literales de struct
nuevas_pub:
  - texto::sin_localidad_final
  - corrida::categoria_curador
  - plantilla::es_hoja_resumen_ob
  - plantilla::es_hoja_conservada
plan_operativo_json: + conservar, + resumen_ob                     # lo consume operativo.ps1
```

## Pendientes (no incluidos)

- **Medición (usuario):** re-correr noviembre con un ejecutable que incluya el parche y ejecutar:

  ```bash
  python -I tools/comparar_residencia.py INFORME CONTROL FINAL --json brecha.json
  ```

  Criterio del análisis: `COTEJO_AMBIGUO` ≤ 30 y `RESIDENCIA_SIN_EQUIVALENCIA` = 0.
- **Q:** depende de que el Descargador incluya `historia_tramites` de las causas residenciales. Además falta validar que Q=SI equivalga a estar en la hoja OB **por RUT**.
- **Corte por defecto:** último día del mes informado.
- **Migrantes:** alerta con candidatos (L ≠ CHILENA que no estén en la hoja).
- **Y en ESPERA** para filas existentes; hoy solo se cubren las altas.
- **Forma:** quitar «()» vacíos, L en femenino institucional y orden de las altas dentro del bloque de tribunal.

## Datos

Sin datos reales en el parche ni en las pruebas. Los nombres, RUT y residencias son sintéticos y `tools/check_real_ids.py` no detecta RUT reales en el parche.
