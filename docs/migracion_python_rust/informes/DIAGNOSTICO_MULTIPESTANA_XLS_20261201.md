# Diagnóstico: descarga en 4 pestañas falla con «XLS no coincide» (01-dic-2026)

> Sin datos personales. Solo códigos de tribunal, estados, conteos y horas tomados de los
> `verificacion *.json` de los lotes fallidos.

## 1. Síntoma

Con 4 pestañas conectadas, la descarga termina así:

```
Descarga incompleta (11/17 consultas). Los archivos verificados se conservan.
Pestaña 1 · Los registros XLS no coinciden con la pagina HTML (puede ser un XLS anterior o de toda la consulta).
Pestaña 4 · La extensión no pudo completar la consulta. Revisa su pestaña de conexión y la sesión SITFA.
```

Se reproduce en los tres intentos revisados: `2026-12-01 11-07-01`, `2026-12-01 11-08-22` (piloto)
y `Paquete CSMP 2026-12-01 11-08-36` (multiventana).

## 2. Causa raíz

**SITFA guarda el XLS en una URL fija por usuario y plantilla, no por consulta:**
`https://familia.pjud.cl/sitfa/reportes/<usuario>_<plantilla>.xls`
(ver `ShowExcel()` en los fixtures: `u1_listdemo.xls`, `u1_amblistcump.xls`).

Las 4 pestañas usan **la misma sesión y el mismo usuario**. Por eso comparten **un único archivo en el servidor**
por plantilla. El comando `search_and_download` (`extension_integral/pagina.js:657-708`) hace dos pasos que no son atómicos:

1. `POST` de búsqueda → el servidor **reescribe** `<usuario>_<plantilla>.xls` con el resultado.
2. `GET` de ese `.xls`.

Si otra pestaña hace su `POST` entre el paso 1 y el 2, la primera descarga el XLS de **otra** consulta.
`xls.rs:636` lo detecta bien (los registros no calzan con el HTML) y aborta. El control funciona: protege contra datos cruzados.

Nada coordina las pestañas entre sí:

- `lock` (`pagina.js:335`) bloquea **solo su propio documento** (`window.__sitfaRun`), no las otras pestañas.
- `multiventana::repartir` (`multiventana.rs:117`) y `piloto::repartir` (`piloto.rs:52`) reparten por turno
  (`i % n`) **sin mirar la plantilla**.
- `correr_fases` (`multiventana.rs:252`) lanza los 4 hilos en paralelo sin exclusión alrededor del par POST+GET.

## 3. Evidencia

### 3.1 Las fallas caen justo cuando varias pestañas bajan un XLS de la misma plantilla

Selección de hoy: 17 tribunales × **1 pestaña (Espera) × 1 modalidad (Residencia)** → **una sola plantilla**
para las 17 consultas. Las consultas vacías no bajan XLS y pasan. Fallan las que tienen registros, cuando coinciden en el tiempo:

| Lote | Consulta (pestaña) | Hora | Estado |
|---|---|---|---|
| 11-07-01 | T45 Concepción (P4) | 11:07:14.27 | VALIDADA (iba sola) |
| 11-07-01 | T47 Los Ángeles (P2) | 11:07:17.26 | VALIDADA |
| 11-07-01 | T46 Coronel (P1) | 11:07:17.88 | **INCOMPLETA** |
| 11-07-01 | T48 Talcahuano (P3) | 11:07:17.89 | **INCOMPLETA** |
| 11-08-22 | T47 Los Ángeles (P2) | 11:08:25.77 | VALIDADA (llegó primero) |
| 11-08-22 | T48 Talcahuano (P3) | 11:08:26.02 | **INCOMPLETA** |
| 11-08-22 | T46 Coronel (P1) | 11:08:26.06 | **INCOMPLETA** |
| 11-08-22 | T45 Concepción (P4) | 11:08:26.31 | **INCOMPLETA** |
| Paquete 11-08-36 | T46 Coronel (P1) | 11:08:39.03 | **INCOMPLETA** |
| Paquete 11-08-36 | T48 / T47 (P3 / P2) | 11:08:39.08 / .73 | VALIDADA |

El patrón: en cada choque, una pestaña gana y las demás reciben el XLS equivocado.

### 3.2 Las mismas consultas funcionan con 1 pestaña

T45, T46, T47 y T48 (Espera, M1) salen **VALIDADA en todos los lotes de una pestaña** revisados
(26-nov, 27-nov y `Paquete 08-33-08` de hoy). El dato no está malo: lo que falla es la concurrencia.

### 3.3 Por qué el 27-nov sí funcionó con 3 pestañas

El lote `2026-11-27 16-14-01` (68 consultas, VALIDADA) mezclaba **4 plantillas** (ESP/CUMP × Residencia/FAE).
Como había menos choques sobre el mismo archivo, ganó la suerte. Hoy, con 1 plantilla y 4 pestañas, el choque está casi garantizado.

### 3.4 Por qué no lo detectaron las pruebas

`multiventana::pruebas::Ficticio` crea **un `SitfaFicticio` independiente por pestaña** (`multiventana.rs:518-533`).
Cada pestaña falsa tiene su propio «servidor», así que la prueba no puede reproducir el archivo compartido del SITFA real.

## 4. Error secundario: el mensaje genérico de la Pestaña 4

La Pestaña 4 muestra «La extensión no pudo completar la consulta…». Se pierde el motivo real:

- `pagina.js` lanza `"sesion"` (HTTP ≠ 200 o cuerpo vacío en el POST o en el GET del XLS), `"estructura"` u `"ocupado"`.
- `conexion.js:53` (`safeCode`) convierte todo eso en `SITFA_TASK`.
- `puente.rs:567` no conoce `SITFA_TASK` y cae en el texto genérico.
- El `verificacion 00N.json` INCOMPLETO (≈640 bytes) no guarda motivo.

Causa probable (no confirmable sin el código real):

- **11-08-22:** P4 cae en T45 (con registros) a las 11:08:26.31, en la misma ventana de choque. Lo más probable es que el `GET`
  del XLS devolviera vacío o 404 mientras otra pestaña lo reescribía (→ `"sesion"`).
- **Paquete 11-08-36:** P4 cae en su **primera** consulta (T111, sin registros) a las 11:08:37, cuando las 4 pestañas hacen su
  primer `POST` a la vez con la misma sesión. El servidor probablemente rechazó o cortó una de las peticiones simultáneas.

## 5. Soluciones (en orden de prioridad)

### S1 · Afinidad por plantilla al repartir (corrige la causa)

Repartir **por plantilla**, no por turno: todas las consultas de una misma plantilla van a la misma pestaña.
Dos pestañas nunca escriben el mismo `<usuario>_<plantilla>.xls` a la vez.

- Archivos: `multiventana::repartir` y `piloto::repartir`. La plantilla sale de `Consulta::plantilla`
  (`sitfa.rs:64`), que se resuelve con el catálogo.
- Si hay menos plantillas que pestañas (como hoy: 1 plantilla), las pestañas sobrantes no reciben consultas
  y el aviso lo dice: «Hay 1 tipo de listado; se usa 1 pestaña».
- Costo: hoy no habría ganancia de velocidad para esta selección. Pero la paralela **no puede** dar
  resultados correctos con una sola plantilla y una sola sesión.

### S2 · Exclusión entre pestañas alrededor de POST+GET (defensa en profundidad)

Un `Mutex` compartido por plantilla (`Arc<Mutex<BTreeMap<plantilla, Arc<Mutex<()>>>>>`) se toma en un envoltorio de
`lote::Conexion` alrededor de `search_and_download`, y de `search` + `download` en el camino alternativo.
Así se mantiene en paralelo lo que no toca el archivo: `prepare`, el PDF de vacías, las bitácoras y la verificación.
Con S1 casi nunca se espera. Sin S1, sigue siendo correcto, aunque más lento.

### S3 · Reintento acotado ante «XLS no coincide» en modo multipestaña

Si `xls.rs` rechaza por registros distintos **y** hay más de una pestaña activa, se repite esa consulta **una vez** con el
candado exclusivo de S2, antes de marcarla INCOMPLETA. No relaja la validación: el reintento pasa por el mismo cotejo.

### S4 · Conservar el motivo real del error de la extensión

- `pagina.js`: lanzar códigos cerrados (`SITFA_HTTP`, `XLS_HTTP`, `SITFA_BUSY`, `SITFA_STRUCTURE`, `SITFA_TIMEOUT`)
  en lugar de `"sesion"`, `"estructura"` y `"ocupado"`.
- `conexion.js`: agregarlos a `messages`.
- `puente.rs::mensaje_error`: dar un texto propio a cada uno (hoy, por ejemplo, «SITFA devolvió el Excel vacío; otra
  pestaña pudo estar descargando el mismo listado»).
- `verificacion` INCOMPLETA: agregar un campo `motivo` con el código.

Así, la próxima falla de la Pestaña 4 sale explicada.

### S5 · Prueba que reproduzca el choque

En `multiventana::pruebas`, hacer que las 4 `Ficticio` compartan **un** `SitfaFicticio`, o al menos un
`ultimo_xls[plantilla]` común que el `POST` reescribe y el `GET` lee, con una barrera entre los dos pasos.
Con el código actual la prueba debe fallar con «no coinciden». Con S1 o S2 debe pasar y afirmar `17/17`.
Según `AGENTS.md`, es la prueba que exige el `HECHO`.

## 5 bis. Cuatro pestañas con un solo tipo de listado (reemplaza a S1 como solución principal)

El archivo compartido solo obliga a turnarse en la ventana **búsqueda → Excel**. Lo demás puede ir en paralelo:

| Paso por consulta | ¿Toca el XLS compartido? | En 4 pestañas |
|---|---|---|
| Pausa de cortesía, `prepare` | No | Paralelo |
| `POST` de búsqueda + `GET` del XLS (cada página) | **Sí** | **Por turno** (candado por plantilla) |
| Cotejo HTML↔XLS, vínculos, escritura de archivos | No | Paralelo |
| PDF de consulta vacía: el `POST` que carga la vista (`pagina.js:188`) | Puede ser | Por turno |
| PDF de consulta vacía: captura e impresión | No* | Paralelo* |
| Bitácoras, historia, histórico | No (otros endpoints) | Paralelo (ya existe) |

\* La captura exige que la pestaña esté visible; con 4 pestañas en una misma ventana hay que verificarlo.

Puntos del diseño:

- El candado vive en `lote.rs` y abarca la página completa, porque desde la página 2 se usan `search` y `download`
  como **dos** llamadas (`lote.rs:746`, `:844`, `:852`). Envolver una sola llamada no basta.
- Es seguro: `Registros` es un mapa por clave de fila (`sitfa.rs:17`), así que un XLS ajeno nunca pasa el cotejo.
  Lo peor que puede pasar es un reintento (S3).
- Escalonar el inicio de las pestañas (unos 300 ms), para no mandar 4 `POST` simultáneos con la misma sesión.
  Esa pudo ser la caída de P4 en el paquete 11-08-36.
- Medir antes de prometer: guardar `latencia_p1` (ya se mide en `lote.rs:1256`) en cada `verificacion`.
  Referencia con 1 pestaña: 2,8 s por consulta (paquete 08-33-08: 67 consultas en 3 min 7 s). Las vacías con PDF
  tardan 3,5 s en promedio y las con registros 1,7 s. La ganancia en 4 pestañas depende de qué parte de eso sea la ventana por turno.
- Pendiente de confirmar: si el prefijo del XLS es por **usuario** o por **sesión**. Si fuera por sesión, se podría tener una sesión
  por pestaña y desaparecería el turno.

## 6. Qué hacer hoy, sin cambiar código

1. Descargar esta selección (1 pestaña × 1 modalidad) **con una sola pestaña conectada**. Los lotes de una pestaña salen VALIDADA.
2. Si se quiere usar varias pestañas, que cada una tenga un tipo de listado distinto (Espera vs Cumplimiento, Residencia vs FAE).
   Aun así hay riesgo mientras no exista S1 o S2.
3. Los 11 archivos verificados del paquete se conservan. Las 6 consultas pendientes se pueden completar con
   `lote::pendientes` en una pestaña.
