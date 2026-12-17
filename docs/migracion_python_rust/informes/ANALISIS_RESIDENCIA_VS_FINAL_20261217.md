# Residencia · brecha entre el informe de la herramienta y la planilla final (corte noviembre 2026)

Fecha: 17-12-2026. Autor: sesión Claude Code (sin letra de agente). Sin datos personales: solo agregados, nombres de residencias, tribunales y programas.

## 0. Insumos y método

| Insumo | Origen | Contenido |
|---|---|---|
| `Informe_Residencia_20261201.xlsx` | Herramienta Residencia, versión `informe_residencia 0.1.0 · reglas 2026-12-01` (prototipo del 01-12, previo a `0843ba0`) | CUMPLIMIENTO 358 · ESPERA 14 |
| `Control_Residencia_20261201.xlsx` | Misma corrida | Cambios 1.623 · Cotejos 363 · Alertas 376 · Cobertura 1.841 |
| Planilla final «al 30-11-2026» | Tercero, a mano, mismas fuentes (Descargador + SITFA) | CUMPLIMIENTO 351 · ESPERA 14 · 4 hojas más |

- Base de la herramienta: la planilla del 31-10-2026. Paquete `Captura_CSMP.zip` (esquema 1.2.0), corte confirmado 01-12-2026.
- Cotejo de filas por RUT+RIT, luego RUT con RIT distinto y al final nombre: **357 NNA pareados**, 14 solo en el informe, 7 solo en la final.
- Las causas se atribuyen leyendo el código de `origin/estudio/integracion-auditoria-v2-20261216` (`6251569`, el más reciente) y el del 01-12 (`e852457`).
- Comparador reproducible: `tools/comparar_residencia.py` (solo imprime agregados).
- Convención: **N1** hecho medido en los archivos · **N2** inferencia con supuesto explícito · **N3** especulación.

## 1. Resultado global

- N1: el acuerdo es de **95,2 %** en las celdas B–X de los NNA pareados: 398 celdas distintas de 8.211.
- N1: el **38 %** de las diferencias está en **W** (151). Le siguen R (56), V (32), Q (30) e I (29). Esas cinco columnas suman el 75 %.
- N1: la final tiene **6 hojas** y el informe 2. Faltan «NNA Migrantes», «NNA con Orden de Busqueda», «RES-CUPOS-M.EDAD-EMB. PEND» y «RESUMEN OB».
- N2 (supuesto: cuando la herramienta escribe W, acierta como en la corrida medida): la mayor parte de la brecha **no viene de reglas mal calculadas**. Viene de **filas que no se enlazaron** con la fuente: no se actualizan W, R, I ni V, y la base de octubre queda como estaba.

```json
{"diferencias_por_columna":{"W":151,"R":56,"V":32,"Q":30,"I":29,"N":16,"D":10,"H":10,"F":9,"S":9,"T":9,"U":9,"X":8,"L":7,"G":5,"M":2,"C":2,"E":1,"K":1,"O":1,"P":1},
 "filas":{"informe":372,"final":365,"pareadas":357,"solo_informe":14,"solo_final":7}}
```

## 2. Diferencias y causa raíz

### 2.1 Enlace de filas (causa principal)

- N1: el control trae **89 `COTEJO_AMBIGUO`**. En 71 la coincidencia es «parcial por RUT y nombre (residencia distinta)». Hay además **86 `PRESENTE SIN ENLACE`**: la fila está en la fuente, pero se conserva la base sin actualizar.
- N1: 64 de esos 71 casos se reducen a **6 variantes de nombre de la misma residencia**:

```json
[["CREAD - LACTANTES ARRULLO","CTD - LACTANTES ARRULLO",17],
 ["RFA - RESIDENCIA FAMILIAR AADD CASTELLÓN","RFA - CASTELLÓN",12],
 ["RTA - RESIDENCIA DE VIDA FAMILIAR PARA ADOLESCENTE","RTA - ... PARA ADOLESCENTES",11],
 ["RFA - RESIDENCIA FAMILIAR AADD ADOLESCENCIA MAIPU","RFA - MAIPÚ",11],
 ["RFA - RESIDENCIA FAMILIAR AADD CHACABUCO","RFA - CHACABUCO",10],
 ["RVA CASA CENTRAL HUALPEN","RVA - CASA CENTRAL",3]]
```

- N1: el código actual (`texto::residencia`, introducido en `0843ba0` el 02-12) ya trata CREAD=CTD, las variantes de RFA y ADOLESCENTE→ADOLESCENTES. **No trata `RVA CASA CENTRAL HUALPEN`**.
- N1: las mismas variantes explican **7 `RESIDENCIA_SIN_EQUIVALENCIA`**: NNA que la herramienta no agregó. La final sí los tiene (6 como filas nuevas y 1 enlazado a una fila existente).
- N2 (supuesto: el cotejo actual usa `clave_canonica` en todos los caminos): con la versión actual, unos 61 de los 71 casos dejarían de ser ambiguos. Hay que medirlo (§4, P0-1).

### 2.2 W · «ULTIMA REVISION DE MEDIDA POR EL CSMP (fecha bitacora)»

- N1: en la final, W cae en **noviembre de 2026 en todas las filas** (352, más 2 «FUERA DE RUS»). En el informe, 142 filas quedaron con fecha de octubre.
- N1: cuando la herramienta **escribe** W, coincide con la final en **204 de 206** casos (99 %).
- N1: las 148 diferencias en W tienen estas causas:

```json
{"sin_enlace_sin_cambio":82,"revisar_autoria_no_acreditada":57,"altas_revisar":4,"no_comparable":2,"escribir_distinto":2,"conservar":1}
```

- N1: las 57 de `REVISAR` tienen el motivo «N entrada(s) sin origen o autoría comprobados; no se acredita intervención del Centro» (`reglas/bitacora.rs`, `evidencia.rs:257`). La regla exige que la entrada sea del Centro y esté verificada. Si no lo está, conserva la fecha de octubre.
- N2: la final toma la **última bitácora del mes sin exigir autoría**. El rótulo dice «revisión por el CSMP», y la herramienta mide «intervención acreditada del Centro». **[CONFLICTO_ABIERTO]**: cuál de los dos criterios es el institucional lo decide el usuario.

### 2.3 Filas solo en el informe: 14 «NO COMPARABLE»

- N1: las 14 filas que sobran en el informe vienen de la base y no aparecen en los listados. El control las clasifica como `NO COMPARABLE`: «sin listados completos de Espera y Cumplimiento para su tribunal».
- N1: según la hoja Cobertura, **los 34 listados de Seguimiento (17 tribunales × 2 pestañas) están `COMPLETA` o `VACIA_COMPROBADA`**.
- N1: la final retiró 14 de las 18 filas `NO COMPARABLE` y conservó 4.
- N2: `corrida.rs::comparable()` devolvió falso con cobertura completa. Se descartaron estas hipótesis: el nombre del tribunal (`texto::tribunal` normaliza «JF X» y «Juzgado de Familia X» al mismo valor), los filtros (todas las claves son de ámbito) y la fecha de captura (es igual al corte). **Causa no determinada sin el paquete.** Candidatas: fotografías discordantes del mismo listado, o consultas de otro `source_system` para el mismo tribunal.
- N1: el código actual mueve a «Registros Eliminados» las filas ausentes **solo si son comparables**, así que este defecto también bloquea esa depuración.

### 2.4 Q · orden de búsqueda

- N1: Cobertura marca **Q `NoConsultada` en las 364 consultas**: el paquete no trae `historia_tramites`. La herramienta conservó los 24 SI de la base.
- N1: la final tiene 25 SI, y la hoja OB de la final tiene **11 altas y 10 bajas** respecto de la base.
- N1: la final cumple que Q=SI equivale a estar en la hoja OB: 25/25 por nombre, con el estado (CUMPLIMIENTO/ESPERA) coherente. **Por RUT coinciden 23/25**: hay 2 RUT distintos entre hojas, un error de la final.

### 2.5 V · medida ambulatoria

- N1: la herramienta cambió V de NO a SI en 26 filas (`V · histórico de protección`). La final aceptó **1** y rechazó las de PRI (7/7), PRM (15/15) y PEE (3/4). Total de SI: final 161, informe 186.
- N1: en 56 filas la base tiene SI sin programa vigente en la fuente, y la final las mantiene en SI.
- N2: la final arrastra V de la base y no lo reverifica, o excluye programas que la regla acepta. Los archivos no permiten distinguir entre ambas. **[CONFLICTO_ABIERTO]**.

### 2.6 I, H y corte

- N1: la herramienta fijó el corte en el día de la captura (01-12-2026). La planilla es «al 30-11-2026».
- N1: de las diferencias en I, **19 son errores de la final**: la edad no corresponde a su propia H al 30-11. Otras **5 son omisiones de la herramienta**: filas sin enlace a las que no se recalculó I (`corrida.rs:840` solo corre dentro del registro enlazado).
- N1: en H hay 10 diferencias. En todas, la herramienta tomó el valor de la fuente y la final conservó la base. **6 son inversiones dd/mm** en la final.

### 2.7 Altas, N, X, Y y forma

- Altas (N1): la herramienta dejó vacías D (10), F (9), L (7) y S/T/U (9 cada una). La final usa siempre F=CONCEPCION, S=NO, T=N/A y U=NO, D del catálogo de cupos y L=CHILENA. El código actual ya rellena F, D y la nacionalidad de la fuente.
- N (N1): 6 filas con RIT X pasaron de CAUTELAR a DEFINITIVA en la final, y la herramienta conservó CAUTELAR. En 9 altas N quedó vacío. La final tiene 9 filas con RIT X y CAUTELAR, así que el prefijo es solo un indicio. El código actual escribe el indicio en las vacías y marca REVISAR cuando difiere.
- X curador (N1): la final usa 3 categorías: PROGRAMA MI ABOGADO (352), NAD (10) y NO POSEE (3). La herramienta copió en 3 filas el valor crudo «(RUT)NOMBRE»; la final puso NAD en 2 y PMA en 1. `normalizar_curador` solo reconoce «MI ABOGADO».
- Y en ESPERA (N1): 7 de las 12 filas pareadas difieren. La final actualiza la justificación (FALTA APLICAR NOMENCLATURA 9, LE REAL 4, OB VIGENTE 1) y la herramienta conserva la base. En las altas Y cae en «Campos sin destino».
- Forma (N1): «REM - AYELEN» frente a «REM - AYELÉN» (16 filas; el catálogo de cupos usa tilde). El informe dejó «()» vacíos en 3 nombres.

### 2.8 Estructura del libro

- N1: en la final, el encabezado de CUMPLIMIENTO, ESPERA, Migrantes y OB está en la fila 2 (la fila 1 está vacía). En el informe está en la fila 1.
- N1: el informe trae 21 reglas de formato condicional (colores de alerta). La final no trae ninguna.
- N1: los anchos de columna, las fuentes y el formato de fecha son idénticos (se respeta la plantilla).
- N1: el perfil actual «Envío institucional limpio» entrega solo CUMPLIMIENTO, ESPERA y OB.
- N1: en RESUMEN OB, B2 es 365 (= 351+14), C2 es 25 (OB), D2 es 1 (causas P) y E2 es 24 (causas X). La fórmula de F2 es `=E2/B2`.
- N2: F2 debería ser `C2/B2`, porque el rótulo pide el total de órdenes sobre el total de NNA.
- N1: Migrantes tiene 17 filas. 13 coinciden con NNA de L≠CHILENA. K y M son texto libre.
- N1: «MAYORES DE 18» de RES-CUPOS no se deriva de la planilla (ninguna fila tiene 18 o más). Es un dato externo y mensual.
- N1: el orden de las filas es el de la base en ambos libros. La final reordenó alfabéticamente el bloque JF Talcahuano (56 filas).

### 2.9 Lo que la final hace peor (no copiar)

- Las 6 H con día y mes invertidos.
- Las 19 I que no corresponden a su propia H.
- L con el valor «FEMENINO» y «VENEZOLANO» junto a «VENEZOLANA».
- Los 2 RUT que no coinciden entre la hoja principal y la OB.
- La fórmula `E2/B2`.
- El curador inconsistente: el mismo caso aparece como NAD y como PMA.

## 3. Lo que ya cubre el código actual (`6251569`)

N1, por lectura de código; falta medirlo con datos reales (P0-1):

- Equivalencias CREAD/RFA/RTA y el archivo `equivalencias_residencias.csv` junto a la base.
- N por RIT con alerta.
- Altas con F, D y nacionalidad.
- Retiro de paréntesis del nombre.
- Hoja «NNA con Orden de Busqueda» híbrida (5C) y respaldo de Q en bitácoras.
- «Registros Eliminados».
- Perfil «Envío limpio» sin colores.

## 4. Cambios propuestos, por prioridad

Cada cambio de regla requiere una decisión expresa del usuario (`AGENTS.md`: reglas intactas). Ninguno escribe en RUS ni en SATURNO.

### P0 · Mayor impacto

1. **Medir antes de cambiar** (acción del usuario, local): re-correr el paquete del 01-12 con el ejecutable actual y luego este comando:

   ```bash
   python -I tools/comparar_residencia.py Informe.xlsx Control.xlsx Final.xlsx --json brecha.json
   ```

   Criterio: `COTEJO_AMBIGUO` ≤ 30 y `RESIDENCIA_SIN_EQUIVALENCIA` = 0.
2. **Enlace con RUT y RIT exactos aunque la residencia difiera.** El enlace se acepta y C pasa a REVISAR (posible traslado), en lugar de dejar la fila sin enlazar. Agregar `RVA CASA CENTRAL HUALPEN → RVA - CASA CENTRAL` en `equivalencias_residencias.csv`. Archivos: `cotejo.rs` y `corrida.rs`. Prueba: un caso sintético con el mismo RUT y RIT y la residencia escrita de otra forma, que debe enlazar.
   - N2: el impacto estimado es que +82 filas reciban W, R, I y V.
3. **W cuando la autoría no está comprobada** [decisión del usuario]:
   - Opción A: ESCRIBIR la última bitácora del mes con la alerta «autoría no acreditada». Costo: puede tomar entradas que no son del Centro. Beneficio: replica la final en 57 casos.
   - Opción B: mantener REVISAR, pero proponer la fecha en VALOR PROPUESTO (hoy queda vacío) y la acción «aceptar todo» en Revisar. Costo: un clic por lote. Beneficio: conserva la trazabilidad.
   - Recomendación: B, porque respeta la regla actual y deja la decisión al operador en un solo paso.
   - N2 (supuesto: se cumplen 2 y 3): el acuerdo en W pasaría de 206/357 (58 %) a cerca de 345/357 (97 %).
4. **Defecto de `comparable()`.** Incluir los `motivos` de `cobertura()` en el detalle del cotejo NO COMPARABLE y reproducirlo con un extracto anónimo del paquete (`tools/anonimizar_excel.py` y un diagnóstico anónimo). Prueba: con 34 listados completos, una fila ausente debe resultar «SOLO EN INFORME». Impacto: las 14 filas sobrantes pasan a «Registros Eliminados».

### P1

5. **I para todas las filas con H válida**, enlazadas o no: es una función pura de H y del corte. Archivo: `corrida.rs`, fuera del bloque `if let Some(r) = registro`. Impacto: 5 filas y la robustez del dato.
6. **Corte por defecto en el último día del mes informado.** En Importar, proponer 30-11 cuando la captura cae en los primeros días del mes siguiente; el corte sigue siendo editable.
7. **Valores por defecto de las altas** S=NO, T=N/A y U=NO (9 de 9 en la final), con la alerta `VALOR_POR_DEFECTO` existente. L=CHILENA solo si la fuente viene vacía y con alerta.
8. **Curador en 3 categorías:** PROGRAMA MI ABOGADO, NAD y NO POSEE. Una persona natural («(RUT)NOMBRE») pasa a NAD.
   - N1 (usuario, 17-12): NAD = Línea de Representación Jurídica Especializada de NNA «La Niñez y Adolescencia se Defiende»; el dato está en Curador.
9. **Q necesita historia.** El Descargador debe incluir `historia_tramites` de las causas residenciales, porque hoy Q es `NoConsultada` en 364 de 364. Además, validar que Q=SI equivalga a estar en la hoja OB **por RUT** y alertar las discrepancias.

### P2

10. **V** [decisión del usuario]:
    - Opción A: excluir PRI de las siglas aceptadas.
    - Opción B: el cambio de NO a SI queda solo como propuesta (REVISAR).
    - Recomendación: B mientras no se fije el criterio. La final rechazó 25 de 26 escrituras.
11. **Envío limpio con las 6 hojas.**
    - Migrantes y RES-CUPOS se copian de la base sin cambios.
    - RESUMEN OB se recalcula: B (total de filas), C (OB), D (P) y E (X). La fórmula de F se deja como esté en la plantilla y se señala si es `E/B`.
    - Se conserva la fila 1 vacía si la base la trae (verificar con la base real, N2).
12. **Migrantes:** proponer como candidatos a los NNA con L≠CHILENA que no estén en la hoja (alerta). Red familiar y observación quedan a mano.
13. **Y (ESPERA):** si Q=SI, sugerir «OB VIGENTE». En las altas, alerta con el vocabulario {FALTA APLICAR NOMENCLATURA, LE REAL, OB VIGENTE}.

### P3

14. **Forma:**
    - El nombre visible de la residencia se toma del catálogo de cupos (AYELÉN).
    - Se eliminan los «()» vacíos.
    - L se normaliza al femenino institucional (VENEZOLANA) y se valida que no contenga SEXO.
15. **Orden:** se mantiene el de la base; las altas se insertan al final de su bloque de tribunal. Bajo impacto.

## 5. Próximo paso

- P0-1: re-correr con el ejecutable actual y ejecutar el comparador. Sin esa medición no corresponde modificar reglas.
- Después, P0-2 y P0-4, en ese orden: son defectos de enlace y no cambian reglas de negocio.

## 6. Cambios aplicados (17-12, decisión del usuario)

Decisión del usuario: «aplica tus criterios que reducen la brecha; aunque el producto oficial tiene errores, lo que entregue la herramienta debe parecerse lo más posible a ella». Con eso quedan resueltas W (opción A) y V (opción B). No se copian los errores de §2.9.

| # | Cambio | Archivos | Prueba |
|---|---|---|---|
| 2 | Enlace por RUT+RIT aunque la residencia difiera (si ninguna otra fuente está en la residencia de la fila); C, tipo y código toman la residencia de la fuente con alerta «Cambio de residencia». Alias con localidad final (… HUALPEN) en `resolver`. Encabezados «COD/ MEJOR NINEZ» y «COD. MEJOR NINEZ» reconocidos como código (antes no se escribía). | `cotejo.rs`, `corrida.rs`, `catalogo.rs`, `texto.rs`, `entrada/plantilla.rs` | `brecha_planilla_final_…`, `encabezados_de_codigo_…` |
| 3 | W: la última bitácora del mes al corte se escribe aunque la autoría no esté acreditada, con alerta; una bitácora propia más nueva gana. | `reglas/bitacora.rs`, `evidencia.rs` | `tests/reglas.rs` (autoría) |
| 5 | I se recalcula también en filas sin enlace, desde la H de la planilla. | `corrida.rs` | `brecha_…` (I=15) |
| 7, 13 | Altas: L=CHILENA, S=NO, T=N/A, U=NO, V=NO, X=NO POSEE y Y (OB VIGENTE si Q=SI; si no, FALTA APLICAR NOMENCLATURA) cuando la fuente no los trae; una alerta `VALOR_POR_DEFECTO`. | `corrida.rs` | `brecha_…` |
| 8 | X en 3 categorías: PROGRAMA MI ABOGADO, NAD («SE DEFIENDE», «REPRESENTACION JURIDICA ESPECIALIZADA» o persona natural «(RUT)NOMBRE») y NO POSEE; se aplica a la base y a la fuente. | `corrida.rs` | `categorias_de_curador_…`, `brecha_…` |
| 10 | V: el cambio de NO a SI en filas existentes queda en REVISAR con el SI propuesto; vacío → SI sigue escribiéndose. Golden s8 actualizado con nota de la decisión. | `reglas/ambulatoria.rs`, `tests/datos/esperado_s8.json` | p09, p10, golden s8 |
| 11 | Envío (ambos perfiles): se conservan Migrantes, RES-CUPOS y RESUMEN OB de la base; B2–E2 de RESUMEN OB se recalculan (total, OB, causas P y X) salvo que la celda tenga fórmula. F2 no se toca. | `entrada/plantilla.rs`, `salida/operativo.rs`, `salida/operativo.ps1` | `plan_respeta_decision_2c_y_origen_xls` |
| 14 | C toma la grafía del catálogo de cupos cuando la clave canónica coincide (AYELÉN). | `corrida.rs` | `brecha_…` |

No aplicados:
- 1 (medición): la hace el usuario con el ejecutable nuevo.
- 4: ya estaba corregido en el código actual (`tiene_filtro_restrictivo`).
- 6 (corte por defecto), 9 (Q requiere `historia_tramites` del Descargador), 12 (candidatos a Migrantes), el resto de 14 («()» vacíos y L en femenino) y 15 (orden).
- El guion de Excel no se probó en Linux; la verificación es la del plan JSON. La comprobación real corresponde al usuario en Windows.
