# Informe · «Descarga con tres pestañas» falla en la pestaña 1 con SITE_ACCESS

Fecha: 30 de noviembre de 2026.
Rama remota: `estudio/paridad-python-rust-20261119`, HEAD `8b2b03f` (30-nov-2026 12:41 UTC).
Copia local analizada: carpeta entregada sin `.git`; no se hicieron commits.
Alcance: diagnóstico y plan de corrección. **Este informe no cambia código.**

---

## 0. Ficha y límites del diagnóstico

- Se revisaron `app/src/descargador/extension_integral/{manifest.json,conexion.html,conexion.js,pagina.js,background.js}`,
  `app/src/descargador/{puente.rs,multiventana.rs,piloto.rs,descargador.rs,extension.rs}`,
  `app/src/descargador_ui.rs` y `app/src/descargador_ui/piloto.rs`.
- La extensión instalada en esta máquina (`%LOCALAPPDATA%\FlowRust\extension-integral`) es la **2.11.2** y coincide en
  contenido (normalizando fin de línea) con la del repositorio. El ejecutable
  `%LOCALAPPDATA%\Programs\FlowRust\flow_rust.exe` es del 30-nov-2026 12:59. **No se puede verificar qué copia tiene
  cargada Chrome**: si no se pulsó «Recargar» en `chrome://extensions` después de la última instalación, el navegador puede
  estar ejecutando 2.11.1/2.11.0 desde memoria. Esa comprobación es parte del Paso 5.
- No hay Chrome/SITFA real disponible en este entorno (Playwright no puede lanzar el navegador por el confinamiento de
  tuberías de Windows). El diagnóstico es estático, con contraste en la documentación y el seguimiento público de Chromium.
  La validación final en SITFA real queda para el ejecutor (§8).
- No se usaron ni se copiaron datos de causas. Las capturas aportadas por el usuario se describen, no se reproducen.

---

## 1. Resumen ejecutivo

1. El texto que ve el usuario, `Pestaña 1 · Comprueba que Chrome siga abierto en SITFA y que la extensión pueda acceder
   a esa pestaña.`, es la traducción de un único código de la extensión: **`SITE_ACCESS`**
   (`app/src/descargador/puente.rs:567-589`).
2. `SITE_ACCESS` **no** significa que el puente local esté roto ni que SITFA haya fallado: el puente está sano
   (por eso la interfaz muestra «Chrome conectado»). Significa que `chrome.scripting.executeScript` **rechazó** la
   inyección del script en la pestaña (`app/src/descargador/extension_integral/conexion.js:71-89`).
3. La extensión **descarta el mensaje real de Chrome** en un `catch` vacío (`conexion.js:77`). Por eso el programa no
   puede decir si la pestaña se cerró, se descartó por falta de memoria, perdió el permiso del sitio o si un marco de la
   página impidió la inyección. Ese es el primer defecto que hay que corregir.
4. La arquitectura fija el `tabId` al **cargar** la página de conexión (`?tab=N`) y **nunca lo revalida** —recargar la página de conexión no rompe el vínculo, pero cerrar o reemplazar la pestaña SITFA sí—. Además, solo
   protege del descarte automático de Chrome a la pestaña `conexion.html`; la pestaña SITFA se protege desde `lock`
   hasta `unlock`, así que **toda la prelectura del piloto** (catálogo, capacidades, verificación de alcance) queda
   desprotegida. Con tres pestañas SITFA inactivas mientras se trabaja en Flow, el descarte automático es un escenario
   real, y Chrome lo reporta con **el mismo mensaje genérico** que un problema de permisos.
5. `catalog` se inyecta siempre con `allFrames: true` (`conexion.js:75`). Chromium trata esa inyección como
   **todo o nada**: si un solo marco no es accesible o se está recargando, se rechaza la llamada completa. Es la vía
   directa a `SITE_ACCESS` justo en el primer comando del piloto («Comprobando Seguimiento…»). No es exclusivo de tres
   pestañas (la conexión única usa el mismo `catalog`), pero en tres pestañas hay más ventanas de prelectura y más
   pestañas expuestas.
6. En el piloto, la pestaña 1 es obligatoria: si falla, el piloto se detiene y no hay respaldo
   (`app/src/descargador/piloto.rs:104-153`); las pestañas 2 y 3 solo se excluyen con aviso
   (`app/src/descargador/multiventana.rs:183-210`). Por eso el usuario ve el error de la pestaña 1.
7. «Conectada» y «Chrome conectado» **no** significan que la pestaña sea inyectable: `Puente::conectado()` solo mide el
   transporte (`/next` reciente o tarea en plazo, `puente.rs:678-684`), y un error de comando no desconecta
   (`conexion.js:198-221`).

Conclusión: hay **defectos de código confirmados** (D1–D10 de §5) que hacen que un fallo de acceso a la pestaña se
vuelva opaco, permanente e imposible de distinguir. Ninguna condición es exclusiva de «tres pestañas»; lo específico del
modo es que hay tres vínculos `tabId` independientes, una prelectura serial antes de cualquier `lock` y un aborto en la
primera pestaña que oculta el estado de las otras dos. La causa concreta de esta sesión se confirma en 10 segundos con la
comprobación de §10; el plan de §6 corrige las causas probables a la vez y añade la instrumentación que faltaba.

---

## 2. Evidencia disponible

| Hecho | Evidencia |
|---|---|
| El mensaje mostrado es la traducción de `SITE_ACCESS` | `puente.rs:573`; el prefijo «Pestaña 1 ·» lo añade `piloto.rs:150` |
| La conexión con el puente funciona | La interfaz solo pinta «Chrome conectado» si `Puente::conectado()` es verdadero (`descargador_ui.rs:1284-1294`), y eso exige `/next` reciente o tarea en vuelo (`puente.rs:678-684`). **No dice nada sobre el acceso a la pestaña.** |
| La inyección es el único origen de `SITE_ACCESS` en este flujo | `conexion.js:71-89`; el otro uso (`conexion.js:118-121`) pertenece a `EVIDENCE_CAPTURE` y produce otro texto |
| La carpeta de la extensión es la 2.11.2 | `manifest.json` 2.11.2; comparación de contenido con `app/src/descargador/extension_integral`. No prueba qué copia está cargada en Chrome |
| El ejecutable instalado es reciente | `flow_rust.exe` del 30-nov-2026 12:59; HEAD remoto `8b2b03f` del 30-nov-2026 12:41 UTC; no hay indicios de una versión anterior |
| No hay `chrome_debug.log` ni registro de la app | No se encontró registro utilizable; la extensión no registra el error |

---

## 3. Cadena exacta del error

1. El usuario pulsa «Ejecutar con tres pestañas» (`descargador_ui/piloto.rs:195`).
2. Se lanza `piloto::ejecutar` con `[principal, adicional2, adicional3]` (`descargador_ui/piloto.rs:196-200`).
3. Para la pestaña 1 emite «Comprobando Seguimiento…» y llama `p.llamar("catalog", {}, 15 s)`
   (`piloto.rs:146-150`).
4. `Puente::llamar` encola una `Tarea` para la extensión y espera la respuesta (`puente.rs:723-753`).
5. La pestaña `conexion.html` la recoge con `/next` y ejecuta `execute("catalog", payload)`
   (`conexion.js:198-200`, `225-237`).
6. `execute` llama `inject("catalog", …)` (`conexion.js:134-136`).
7. `inject` llama `chrome.scripting.executeScript({target:{tabId, allFrames:true}, world:"MAIN", func:sitfaTask, …})`
   (`conexion.js:75-76`).
8. Chrome **rechaza** la promesa. El `catch` la convierte en `SITE_ACCESS` y pierde el motivo (`conexion.js:77`).
9. La extensión responde `{ok:false,error:"SITE_ACCESS"}`; el puente lo traduce a texto
   (`puente.rs:559-563`, `749-752`, `573`).
10. El piloto lo devuelve como `Pestaña 1 · <texto>` y la interfaz lo pinta en rojo. El prefijo «Pestaña N ·» aparece en
    **dos** etapas: la prelectura (`piloto.rs:150`) y la fase del lote (`piloto.rs:295`). El mensaje no dice cuál falló;
    en la captura, la línea anterior es «Comprobando Seguimiento…», lo que apunta a la prelectura, pero conviene no darlo
    por seguro sin la traza.

---

## 4. Condiciones que producen SITE_ACCESS y cómo distinguirlas

`chrome.scripting.executeScript` rechaza la promesa cuando **la inyección no puede empezar**; los errores del script
inyectado, en cambio, llegan como `result` vacío por marco (no como rechazo). Por tanto, `SITE_ACCESS` pertenece a una
de estas familias:

| # | Condición | Qué devuelve Chrome (según versión) | ¿Persistente? | Cómo confirmarla en 1 minuto |
|---|---|---|---|---|
| A | La pestaña se cerró o Chrome la reemplazó | `No tab with id: N.` | Sí, hasta reconectar | ¿Sigue existiendo la pestaña SITFA desde la que se conectó? |
| B | Chrome **descartó** la pestaña SITFA (Memory Saver) | Mensaje genérico `Cannot access contents of the page…` (histórico) o uno de descarte en versiones nuevas | Sí, hasta recargarla | `chrome://discards` muestra la pestaña como descartada; al abrirla se recarga |
| C | La extensión no tiene acceso al sitio (`familia.pjud.cl`) | `Cannot access contents of url "https://familia.pjud.cl/…". Extension manifest must request permission…` | Sí, hasta cambiar el acceso | `chrome://extensions` → Detalles → **Acceso al sitio** |
| D | `allFrames:true` con un marco inaccesible o **en recarga** | `Cannot access contents of the page…` / error de marco | Intermitente | Reintentar funciona; la página tiene iframes o se está recargando |
| E | El `frameId` cacheado ya no existe | `Frame with ID N was removed.` / `No frame with id` | Sí, en esa conexión | Falla **después** del primer catálogo, no en «Comprobando» |
| F | La pestaña ya no es SITFA (p. ej., quedó en `chrome://…` o en una página de error) | `Cannot access contents of the page…` | Sí | Mira la barra de direcciones de esa pestaña |
| G | La extensión no cargó completa (`pagina.js` no cargó, `chrome.scripting` ausente) | TypeError convertido en `SITE_ACCESS` | Sí, para todos los comandos | En la consola de la pestaña de conexión: `typeof sitfaTask` |

> Nota importante: en Chrome, el descarte de una pestaña puede devolver **el mismo mensaje genérico** que un problema de
> permisos. Por eso la comprobación previa de `tab.discarded` y de `tab.url` (Paso 2 de §6) es más fiable que interpretar el
> texto del error.

Orden de probabilidad para el caso reportado (pestaña 1 falla y las 2/3 están conectadas):

1. **A o B** (pestaña cerrada/reemplazada o descartada). Son las únicas que explican que el puente siga «conectado»
   mientras la pestaña 1 no es accesible.
2. **C** (permiso del sitio retirado o «Al hacer clic» en Acceso al sitio).
3. **D** (fallo intermitente de `allFrames`; encaja con el primer comando del piloto, pero no explicaría un fallo repetido).
4. **E/F** (menos probables al inicio del piloto; E es la causa típica de fallos **a mitad** de un lote).

Ninguna de estas condiciones es exclusiva de «tres pestañas»: la conexión única usa el mismo `catalog` y el mismo `inject`.
Lo que cambia con tres pestañas es que hay **tres vínculos independientes** que pueden quedar obsoletos o descartarse, y que
la prelectura de las tres es serial y ocurre **antes** de cualquier `lock`.

Si la medición con una pestaña funcionó y la de tres falla solo en la 1, el sospechoso principal es que **la pestaña 1
cambió entre ambas**: se cerró, se reemplazó por otra pestaña o Chrome la descartó. Es exactamente lo que la interfaz no
puede distinguir hoy.

### 4.1 · Cómo se manifiesta en cada flujo

- **Piloto de Seguimiento:** la pestaña 1 es obligatoria y aborta la medición; las 2/3 se excluyen con aviso tras 15 s
  (`multiventana.rs:62-63`, `183-210`). Es el caso de las capturas.
- **Descargar lote / Consultar y crear paquete / Descarga conjunta CSMP:** usan el mismo `multiventana::preparar`. Si falla
  la principal, se aborta; si falla una auxiliar, el aviso «Se reparte sin esa pestaña» puede pasar desapercibido y el lote
  termina con menos pestañas de las esperadas.
- **«Pestaña 1» no es «la primera pestaña SITFA que abrí»:** es el puente principal de «1. Conexión y Alcance». La interfaz
  no muestra a qué pestaña SITFA está atado (por eso el Paso 5 propone mostrarlo).

---

## 5. Defectos de código confirmados

### D1 · El error real de Chrome se descarta
`conexion.js:74-77`:
```js
try {
  results = await chrome.scripting.executeScript({...});
} catch (_) { throw failure("SITE_ACCESS"); }
```
El `try` cubre también cualquier excepción al **construir** la llamada (por ejemplo, `sitfaTask` indefinido si `pagina.js`
no cargó, o `chrome.scripting` ausente): todo se convierte en el mismo `SITE_ACCESS`. Consecuencia: no se puede distinguir
A–F ni dar una instrucción útil. Es la causa de que el usuario no sepa qué hacer.

### D2 · `catalog` es todo-o-nada por `allFrames`
`conexion.js:75` usa `allFrames:true` siempre para `catalog`. Chromium valida todos los marcos y rechaza la llamada
completa si uno no es accesible o desaparece durante la inyección. El primer comando de cada flujo es `catalog`, así que
cualquier marco inestable tumba la comprobación de la pestaña.

### D3 · `frameId` cacheado sin invalidación
`conexion.js:75` usa `frameIds:[frameId]` para todo lo que no es `catalog`. `frameId` solo se limpia en `navigate`
(`conexion.js:139`) y al desconectar (`conexion.js:178`). Si SITFA reemplaza el iframe del formulario (o navega), el
siguiente `capabilities`/`search`/`download` falla con `SITE_ACCESS`. No hay reintento ni redescubrimiento.

### D4 · El `tabId` se fija al cargar la página y nunca se revalida
`conexion.js:3` toma `?tab=N` una vez, al cargar `conexion.html` (no al pulsar «Conectar»). Recargar esa página no rompe
el vínculo; **cerrar o reemplazar la pestaña SITFA sí**. No hay comprobación de que la pestaña exista antes de cada tarea,
ni escucha de `chrome.tabs.onRemoved`/`onUpdated`. La conexión queda «viva» para el puente y muerta para Chrome: el usuario
ve «Chrome conectado» y un error genérico.

### D5 · La pestaña SITFA no se protege del descarte
`conexion.js:152-157` protege solo la pestaña de conexión. La pestaña SITFA se protege únicamente durante `lock`
(`conexion.js:125-128`) y **`unlock` vuelve a habilitar el descarte** (`130-133`). Entre tareas —y durante toda la
preparación del piloto— tres pestañas SITFA inactivas quedan a merced de Memory Saver. El descarte produce exactamente el
mensaje genérico que ve el usuario.

### D6 · Los errores de ejecución del script se confunden con «no hay formulario»
`conexion.js:78-79` filtra `r.result != null`. Si `sitfaTask` lanza una excepción, Chrome devuelve ese marco con
`result` vacío; la extensión lo interpreta como «sin formulario» y responde `FOLLOWUP_REQUIRED` (o `SITFA_TASK`), ocultando
el error real. No es la causa del caso, pero impide diagnosticar.

### D7 · La interfaz no puede verificar la versión de la extensión cargada
La interfaz dice «Extensión Integral 2.11.1 o posterior» como texto fijo
(`descargador_ui/piloto.rs:137`; también `descargador/piloto.rs:85`), y el protocolo anunciado es siempre
`flow_rust_version:'2.11.1'` (`pagina.js:38`). No hay forma de saber si Chrome recargó la carpeta tras
«Instalar extensión…». Es un riesgo permanente de «creo que probé la versión nueva y no era».

### D8 · El mensaje del piloto no ofrece la acción de recuperación
El texto de `SITE_ACCESS` (`puente.rs:573`) dice «Comprueba que…», pero no indica que hay que **volver a conectar esa
pestaña** ni cómo. En la interfaz, cerrar y volver a abrir la conexión son dos botones distintos
(`descargador_ui.rs:1286-1298`); para las pestañas 2/3, «Cerrar conexión N» y «Abrir conexión N»
(`descargador_ui/piloto.rs:140-157`).

### D9 · La deduplicación de pestañas usa `documentId`, que cambia al recargar
`registrar_documento` (`piloto.rs:77-91`) rechaza dos códigos de la misma pestaña comparando `documentId`. Ese valor cambia
al recargar la página: dos códigos sobre la misma pestaña SITFA, uno conectado antes y otro después de una recarga, pasan el
control y luego ejecutan dos fases concurrentes sobre el mismo formulario. No produce `SITE_ACCESS` por sí solo, pero sí
carreras y navegaciones inesperadas. Conviene devolver también `tabId` en `capabilities` (`conexion.js:85-87`) y deduplicar
por `tabId`, usando `documentId` solo para detectar recargas.

### D10 · El error no identifica la etapa ni el comando
El prefijo «Pestaña N ·» se usa en la prelectura (`piloto.rs:150`) y en la fase del lote (`piloto.rs:295`), y `SITE_ACCESS`
no dice si falló `catalog`, `capabilities`, `lock`, `prepare` o `search`. Sin ese dato, el diagnóstico por captura es
ambiguo. Añadir la etapa y el comando al texto es barato y no revela datos.

### Otras observaciones (no son la causa, pero conviene registrarlas)

- `frameId` es una variable única compartida por todas las tareas de una conexión (`conexion.js:2`, `84`). Con lecturas
  paralelas (`parallel > 1`, `conexion.js:224-237`) dos `inject` pueden intercalarse y una tarea puede usar el `frameId`
  fijado por otra. En el piloto no ocurre (una tarea por puente), pero sí en el camino de lecturas.
- `configurar_concurrencia` se aplica solo al puente principal (`descargador_ui.rs:701`, `1705`); las pestañas
  adicionales quedan en 1. No es un defecto, pero explica que el reparto no acelere como se espera.
- `catalogo_remoto` no se limpia al cerrar la conexión (`descargador_ui.rs:1220-1227`); el piloto puede mostrarse
  habilitado con un catálogo de la conexión anterior. La prevalidación del piloto vuelve a leer el catálogo vivo, así que
  no debería producir `SITE_ACCESS`, pero sí confusión.
- `piloto::ejecutar` crea la carpeta de la medición **después** de la prelectura (`piloto.rs:224`): si falla la comprobación,
  no queda ni `flujo.json`. Conviene escribir un `flujo.json` con `estado: INCOMPLETA`, la etapa y el comando fallidos antes
  de abortar; es la evidencia que hoy falta.
- Restauración de sesión de Chrome: una pestaña de conexión restaurada conserva su `?tab=` viejo, que puede apuntar a otra
  pestaña (o a ninguna). El chequeo de origen del Paso 2 detecta «ninguna» y «no SITFA», pero **no** detecta que el id
  apunte a otra pestaña SITFA distinta. Mostrar en la página de conexión el `tabId`, la URL y el título de la pestaña atada
  (Paso 5) hace visible ese error; si se quiere detección automática, guardar en `/connect` el `documentId` y la URL y
  compararlos con `chrome.tabs.get` en la primera tarea.
- `Piloto::mostrar` no comprueba que «Cargar opciones» siga en vuelo (`descargador_ui/piloto.rs:190`): se puede lanzar el
  piloto mientras el mismo puente está ocupado cargando el catálogo.
- La página de conexión no muestra a qué pestaña SITFA quedó atada (`conexion.html:6-9`); un vínculo equivocado es
  invisible. Mostrar `tabId`/título/URL (sin datos de la causa) ayuda a diagnosticar.
- La carpeta instalada está en CRLF y el repositorio en LF: el contenido coincide al normalizar. Si una entrega se compila
  en Linux (LF) y el usuario tiene CRLF, «Instalar extensión…» reescribirá los seis archivos una vez y pedirá «Recargar»
  aunque no haya cambios funcionales. No es la causa del fallo; si se quiere idempotencia estricta, comparar con fin de
  línea normalizado o escribir siempre el mismo.

---

## 6. Plan de corrección paso a paso (para el ejecutor)

> Regla de oro: `flow_rust_version` (`'2.11.1'` en `pagina.js`) es el **contrato de protocolo** y lo valida
> `comprobar_extension` (`descargador.rs:160-190`). **No se cambia** al subir el manifiesto. La versión que se sube es
> `manifest.json` `version` (2.11.2 → 2.11.3) y los textos de la interfaz.

### Paso 0 · Preparación

1. Clonar la rama (no trabajar sobre el ZIP): `git clone -b estudio/paridad-python-rust-20261119 https://github.com/MatiGaete2023/waffle`.
2. Confirmar HEAD `8b2b03f` y leer `docs/migracion_python_rust/ESTADO.md` y `PLAN.md`.
3. Crear rama de trabajo `estudio/agente-c-tres-pestanas-<fecha>` (o la que asigne el coordinador).
4. Línea base: `cargo test --manifest-path app/Cargo.toml --locked --all-targets` y
   `node --check app/src/descargador/extension_integral/conexion.js` (y `pagina.js`).

### Paso 1 · Instrumentar el acceso (archivo nuevo `acceso.js`)

Crear `app/src/descargador/extension_integral/acceso.js`:

```js
/* Clasifica el rechazo de chrome.scripting.executeScript. No expone URLs ni datos de causas. */
function clasificarAcceso(error) {
  const texto = String(error?.message || "");
  if (/No tab with id|Invalid tab ID|No window with id/i.test(texto)) return "TAB_MISSING";
  if (/Frame with ID .* was removed|No frame with id|frame.*(removed|deleted)/i.test(texto)) return "FRAME_GONE";
  if (/discard/i.test(texto)) return "TAB_DISCARDED";
  if (/Cannot access contents of url "?chrome/i.test(texto)) return "TAB_NOT_SITFA";
  if (/manifest must request permission|Missing host permission|permission to access this host/i.test(texto)) return "SITE_PERMISSION";
  return "SITE_ACCESS";
}
function esFalloDeMarco(codigo) {
  return codigo === "FRAME_GONE";
}
function extensionCompleta() {
  try { return typeof sitfaTask === "function" && !!(chrome && chrome.scripting && chrome.scripting.executeScript); }
  catch (_) { return false; }
}
function acceso(error, porDefecto) {
  const codigo = porDefecto || clasificarAcceso(error);
  return Object.assign(failure(codigo), { code: codigo });
}
```

- Añadirlo a `INTEGRAL` en `app/src/descargador/extension.rs:34-41` (pasa a 7 archivos).
- Cargarlo en `conexion.html` **antes** de `conexion.js`.
- Añadir los códigos a `messages` en `conexion.js` (junto a `SITE_ACCESS`):

```js
TAB_MISSING:"La pestaña SITFA de esta conexión se cerró o se reemplazó. Abre la conexión de nuevo desde la pestaña de SITFA que quieras usar.",
TAB_DISCARDED:"Chrome suspendió la pestaña SITFA para ahorrar memoria. Ábrela, espera a que cargue y, si sigue igual, vuelve a conectar desde esa pestaña.",
TAB_NOT_SITFA:"La pestaña de esta conexión ya no muestra SITFA. Vuelve a conectar desde una pestaña en familia.pjud.cl.",
SITE_PERMISSION:"La extensión no tiene acceso a familia.pjud.cl. En chrome://extensions → Detalles → Acceso al sitio, elige «En todos los sitios» y pulsa Recargar.",
FRAME_GONE:"La página de SITFA se recargó y el formulario cambió de marco; la conexión se recupera sola.",
ALLFRAMES_BLOCKED:"SITFA tiene un marco que impide inyectar el formulario. Recarga la pestaña de SITFA y reintenta.",
EXTENSION_INCOMPLETA:"La extensión no cargó completa. Cierra esta pestaña de conexión, vuelve a abrirla desde SITFA y, si sigue, pulsa Recargar en chrome://extensions.",
```

- En `inject`, antes de construir la llamada: `if (!extensionCompleta()) throw failure("EXTENSION_INCOMPLETA");`.

- Sustituir el `catch` de `inject` por `throw acceso(error);` y registrar el texto crudo **solo en la consola** de la
  pestaña de conexión (`console.warn("Flow · inyección rechazada:", String(error?.message||error))`). Sin datos de causas.

### Paso 2 · Comprobación previa de la pestaña

En `conexion.js`, añadir:

```js
let tabPerdida = false;
async function estadoPestana() {
  if (tabPerdida) throw failure("TAB_MISSING");
  let tab;
  try { tab = await chrome.tabs.get(tabId); } catch (_) { tabPerdida = true; throw failure("TAB_MISSING"); }
  if (tab.discarded) throw failure("TAB_DISCARDED");
  let origen = null;
  try { origen = tab.url ? new URL(tab.url).origin : null; } catch (_) { origen = null; }
  if (origen !== "https://familia.pjud.cl") {
    const permiso = await chrome.permissions.contains({origins:["https://familia.pjud.cl/*"]}).catch(() => true);
    throw failure(permiso ? "TAB_NOT_SITFA" : "SITE_PERMISSION");
  }
  return tab;
}
async function protegerPestanaSitfa() { try { await chrome.tabs.update(tabId, { autoDiscardable:false }); } catch (_) {} }
async function liberarPestanaSitfa() { try { await chrome.tabs.update(tabId, { autoDiscardable:true }); } catch (_) {} }
chrome.tabs.onRemoved.addListener(id => { if (id === tabId) tabPerdida = true; });
chrome.tabs.onUpdated.addListener((id, info) => { if (id === tabId && info.status === "loading") frameId = null; });
```

- Llamar `await estadoPestana()` al inicio de `execute` (después de validar el comando) y también al conectar, antes de
  `protegerPestanaSitfa()`; así una conexión restaurada con un `?tab=` viejo se rechaza en el acto.
- Llamar `protegerPestanaSitfa()` en el alta de la conexión (junto a `protegerConexion(true)`, `conexion.js:193`).
- **Cambiar `unlock`** (`conexion.js:130-133`) para que **no** devuelva `autoDiscardable:true` mientras la conexión siga
  viva: si no, la primera consulta deshace la protección. La pestaña se libera solo en `disconnect`
  (`conexion.js:173-180`). Es el cambio de comportamiento más importante del Paso 2.
- Si `chrome.permissions.contains({origins:["https://familia.pjud.cl/*"]})` devuelve `false` al conectar, fallar con
  `SITE_PERMISSION` (es una pista, no una garantía: el control «Acceso al sitio» es independiente).

### Paso 3 · Inyección robusta (reemplaza `inject`)

```js
const REINTENTOS_MARCOS = 3;
const espera = ms => new Promise(resolver => setTimeout(resolver, ms));
function encontrados(results) { return results.filter(r => r.result !== null && r.result !== undefined); }

async function inyectar(target, command, payload) {
  return chrome.scripting.executeScript({target, world:"MAIN", func:sitfaTask, args:[command, payload]});
}

// Catálogo: primero el marco principal. Si el formulario vive en un iframe, todos los marcos con reintentos.
async function inyectarCatalogo(payload) {
  // Si el marco principal no es inyectable, el fallo es de pestaña (cerrada, descartada, sin permiso, no SITFA):
  // no tiene sentido reintentar allFrames ni clasificarlo como problema de marcos.
  let principal;
  try {
    principal = encontrados(await inyectar({tabId}, "catalog", payload));
  } catch (error) {
    throw acceso(error);
  }
  if (principal.length) return principal;
  let ultimo;
  for (let intento = 0; intento < REINTENTOS_MARCOS; intento++) {
    if (intento) await espera(150 * 2 ** (intento - 1));
    try { return encontrados(await inyectar({tabId, allFrames:true}, "catalog", payload)); }
    catch (error) { ultimo = error; }
  }
  const clase = clasificarAcceso(ultimo);
  throw acceso(ultimo, clase === "SITE_ACCESS" ? "ALLFRAMES_BLOCKED" : clase);
}

async function inject(command, payload = {}) {
  if (!allowedInjectCommands.has(command)) throw failure("SITFA_TASK");
  let results;
  if (command === "catalog") {
    results = await inyectarCatalogo(payload);
  } else {
    if (frameId === null) throw failure("FOLLOWUP_REQUIRED");
    try {
      results = await inyectar({tabId, frameIds:[frameId]}, command, payload);
    } catch (error) {
      if (!esFalloDeMarco(clasificarAcceso(error))) { throw acceso(error); }
      // El formulario cambió de marco: se redescubre una vez.
      frameId = null;
      const marco = await inyectarCatalogo({});
      if (!marco.length) throw failure("FOLLOWUP_REQUIRED");
      frameId = marco[0].frameId;
      results = await inyectar({tabId, frameIds:[frameId]}, command, payload)
        .catch(nuevo => { throw acceso(nuevo); });
    }
  }
  const candidates = encontrados(results);
  if (!candidates.length) throw failure(command === "catalog" ? "FOLLOWUP_REQUIRED" : "SITFA_TASK");
  if (candidates.length !== 1) throw failure("MULTIPLE_FORMS");
  if (candidates[0].result?.__sitfaError) {
    throw Object.assign(
      failure(Object.hasOwn(messages, candidates[0].result.__sitfaError) ? candidates[0].result.__sitfaError : "SITFA_TASK"),
      evidenceReasons.includes(candidates[0].result.motivo) ? {motivo: candidates[0].result.motivo} : {}
    );
  }
  const candidate = candidates[0];
  frameId = candidate.frameId;
  if (command === "capabilities" && payload.documento_piloto === true) {
    return {...candidate.result, documento_piloto: candidate.documentId};
  }
  return candidate.result;
}
```

Detalles que el ejecutor **no** debe cambiar:
- `func:sitfaTask` debe seguir siendo una función autocontenida de `pagina.js`; no moverla ni envolverla en un closure.
- `capabilities` debe seguir devolviendo `documento_piloto` con `candidate.documentId`; el piloto lo usa para rechazar dos
  códigos de la misma pestaña (`piloto.rs:77-91`).
- El orden `frameId !== null` para comandos que no son `catalog` es intencional: hay tareas que deben ejecutarse en el
  mismo marco del formulario.

### Paso 4 · Textos en la aplicación

En `app/src/descargador/puente.rs:567-589`, añadir:

```rust
"TAB_MISSING" => "La pestaña SITFA de esa conexión se cerró o se reemplazó. Vuelve a conectar esa pestaña desde la pestaña de SITFA.",
"TAB_DISCARDED" => "Chrome suspendió la pestaña SITFA para ahorrar memoria. Ábrela, espera a que cargue y reintenta.",
"TAB_NOT_SITFA" => "La pestaña de esa conexión ya no muestra SITFA. Vuelve a conectar desde una pestaña en familia.pjud.cl.",
"SITE_PERMISSION" => "La extensión no tiene acceso al sitio familia.pjud.cl. En chrome://extensions → Detalles → Acceso al sitio, elige «En todos los sitios» y pulsa Recargar.",
"ALLFRAMES_BLOCKED" => "SITFA no permitió inyectar el formulario porque un marco de la página no era accesible. Recarga la pestaña de SITFA y reintenta.",
"EXTENSION_INCOMPLETA" => "La extensión no cargó completa. Cierra la pestaña de conexión, vuelve a abrirla desde SITFA y, si sigue, pulsa Recargar en chrome://extensions.",
```

Mejorar el texto de `SITE_ACCESS` para que nombre la acción:

```rust
"SITE_ACCESS" => "No se pudo acceder a la pestaña SITFA. Comprueba que siga abierta y en familia.pjud.cl; si el problema sigue, cierra esa conexión y vuelve a abrirla desde la pestaña.",
```

Añadir la etapa y el comando al error de la prelectura del piloto (`piloto.rs:104-152`): que el cierre devuelva
`"catálogo · {e}"` y `"capacidades · {e}"`, y que el `map_err` exterior siga anteponiendo «Pestaña N ·». Lo mismo en
`multiventana::comprobar` (`multiventana.rs:141-181`). Así el usuario y el informe saben si falló el catálogo o la
verificación de capacidades.

Añadir en `descargador_ui.rs` (panel de conexión) un botón **«Renovar código»** que haga `cerrar()` y `Puente::abrir()`
en una sola pulsación, para la principal; y en `descargador_ui/piloto.rs:140-157` un **«Renovar conexión N»** equivalente.
Es la acción que piden los nuevos mensajes y evita el paso doble «Cerrar conexión» + «Abrir conexión local».

### Paso 5 · Versión e identidad de la pestaña verificables

1. Subir `manifest.json` a `"version": "2.11.3"` y `version_name` acorde. **No** tocar `pagina.js:38`
   (`flow_rust_version:'2.11.1'`).
2. En la extensión, al conectar, enviar la versión real del manifiesto y la pestaña atada:
   `bridge("/connect", {version: chrome.runtime.getManifest().version, tab: {id: tabId, url: tab.url, title: tab.title}})`
   (`conexion.js:191`). El `tab` se obtiene del `estadoPestana()` del Paso 2.
3. En `puente.rs`, guardar esa información en `Estado` (nuevo `conexion: Mutex<Option<Value>>`) y exponer
   `Puente::version_extension()` / `Puente::pestana_extension()`; mostrarla en el panel de conexión junto a
   «Chrome conectado» («Extensión 2.11.3 · pestaña 184 · SITFAWEB…»). Así se detecta una pestaña mal atada o una
   extensión sin recargar.
4. Actualizar textos fijos: `descargador_ui/piloto.rs:137`, `descargador/piloto.rs:85` y el comentario de `pagina.js:37`.
5. Actualizar las afirmaciones de versión en `app/src/descargador/extension.rs:187,197,232`.

### Paso 6 · Pruebas

Obligatorias para CI (Rust):

1. `puente.rs` (módulo `pruebas`): una extensión ficticia responde `{"ok":false,"error":"TAB_MISSING"}` (y cada código
   nuevo) y se afirma que `llamar` devuelve textos **distintos**, no vacíos y con la acción esperada. Debe fallar si se
   elimina un código del `match`.
2. `extension.rs`:
   - el manifiesto incluido declara `2.11.3`;
   - `INTEGRAL` incluye `acceso.js` y `conexion.html` lo carga antes de `conexion.js`;
   - `conexion.js` contiene `TAB_MISSING`, `TAB_DISCARDED`, `TAB_NOT_SITFA`, `SITE_PERMISSION`, `ALLFRAMES_BLOCKED`,
     `EXTENSION_INCOMPLETA`, `allFrames:true` y `autoDiscardable:false` (prueba de presencia; si alguien borra el bloque, falla).
3. Mantener verdes las pruebas existentes del piloto y de multiventana
   (`piloto_tres_pestanas_conserva_filas_y_detecta_una_pagina_ausente`,
   `pestana_adicional_sin_respuesta_se_excluye_y_el_lote_se_reparte_entre_las_demas`).

Recomendadas (locales y, si el coordinador lo autoriza, en CI):

4. `node --test app/tests/js/acceso.test.mjs`: carga `acceso.js` en un `vm` y afirma la clasificación de los mensajes de
   Chrome (tab cerrada, marco removido, descartada, chrome://, permiso, desconocido) y el caso de extensión incompleta.
5. `descargador/verificar_flujos_extension.py` (Playwright, Chrome for Testing) ampliado o un
   `descargador/verificar_acceso_extension.py` nuevo con páginas SITFA ficticias:
   - página con un iframe de otro origen (`https://otro.invalid/`) → el catálogo debe funcionar por la vía del marco
     principal;
   - iframe que se recarga justo antes de la inyección → los reintentos deben resolver;
   - pestaña cerrada → `TAB_MISSING`;
   - pestaña descartada (`chrome.tabs.discard` desde la página de conexión) → `TAB_DISCARDED`.
6. Las pruebas de interfaz no cambian: las valida el usuario.

### Paso 7 · Validación y entrega

1. `cargo test --manifest-path app/Cargo.toml --locked --all-targets`.
2. `node --check` de los cuatro `.js` de la extensión (incluido `acceso.js`).
3. `python descargador/verificar_flujos_extension.py` (si el entorno tiene Chrome for Testing).
4. Compilar el `.exe` y ejecutar «Instalar extensión…»; en `chrome://extensions` pulsar **Recargar** y comprobar que el
   panel de conexión muestra `2.11.3`.
5. Prueba manual real (§7 y §8), sin datos de causas en los artefactos.
6. CI verde y actualización de `ESTADO.md` + entrada del registro en el mismo commit, según `AGENTS.md`.

---

## 7. Criterios de aceptación

| Criterio | Cómo se comprueba |
|---|---|
| Con tres pestañas conectadas, el piloto completa las tres fases | `flujo.json` con `estado: VALIDADA`, `fases` Pestaña 1..3 y `consultas` iguales al plan |
| Cerrar la pestaña SITFA de la pestaña 2 no produce `SITE_ACCESS` | La app muestra «Pestaña 2 · La pestaña SITFA…» y continúa con las que quedan (o aborta con texto accionable si es la 1) |
| Descartar la pestaña SITFA (chrome://discards) no produce `SITE_ACCESS` | Mensaje `TAB_DISCARDED` o recuperación automática; nunca el texto genérico |
| Una página con iframe de otro origen no tumba el catálogo | Prueba de extensión con iframe cross-origin |
| Un iframe que se recarga durante la inyección se recupera | Prueba de extensión con recarga; sin `SITE_ACCESS` |
| El panel muestra la versión real de la extensión | «2.11.3» tras Instalar + Recargar |
| El panel muestra la pestaña atada | id, URL y título de la pestaña SITFA de cada conexión |
| El error dice la etapa y el comando | «Pestaña 1 · catálogo · …» o «Pestaña 1 · capacidades · …»; nunca solo el texto genérico |
| Si falla la prelectura queda evidencia | `flujo.json` con `estado: INCOMPLETA` y la etapa/comando fallidos |
| Dos códigos de la misma pestaña se rechazan aunque haya recarga entre medio | Prueba con `tabId` devuelto por `capabilities` y `documentId` distinto |
| No hay regresiones | `cargo test` completo y verificadores estáticos en verde |

---

## 8. Prueba manual en SITFA real (protocolo)

Entorno: Windows, Chrome 158, sesión SITFA del usuario, extensión 2.11.3 recargada. **No adjuntar datos de causas.**

1. Abrir tres pestañas de SITFA en **Seguimiento**, con los mismos filtros y fechas.
2. En Flow, «1. Conexión y Alcance»:
   - pestaña 1: «Copiar código» → en la pestaña SITFA 1, icono de la extensión → pegar → «Conectar»;
   - pestañas 2 y 3: «Abrir conexión 2/3» → copiar su código → conectar cada una **desde su propia pestaña SITFA**.
3. Confirmar tres conexiones y que el panel muestra la versión 2.11.3.
4. «Medir con una pestaña» y luego «Ejecutar con tres pestañas» con el mismo alcance, fechas y pausa.
5. Esperado: tres fases, `VALIDADA`, mismos registros/columnas que la medición de una pestaña (comparador).
6. Pruebas negativas, una por una y reconectando después:
   - cerrar la pestaña SITFA 2 → mensaje claro y exclusión;
   - `chrome://discards` → descartar la pestaña 3 → mensaje claro o recuperación;
   - `chrome://extensions` → Acceso al sitio: «Al hacer clic» → reintentar → mensaje de permiso. Restaurar a
     «En todos los sitios» y «Recargar».
7. Anotar en el acta solo: versión, resultado, códigos mostrados y tiempos. Sin nombres, RUT ni capturas de SITFA.

---

## 9. Solución inmediata para el usuario (sin tocar código)

Mientras se publica la corrección, el fallo se puede sortear casi siempre reconectando la pestaña 1:

1. En Chrome, localizar la pestaña SITFA desde la que se conectó la pestaña 1. Debe seguir abierta y mostrar
   `familia.pjud.cl`. Si aparece «dormida» o con el icono de recarga, abrirla y esperar a que cargue.
2. En Flow → «1. Conexión y Alcance» → **«Cerrar conexión»** y luego **«Abrir conexión local»** (la principal).
3. **«Copiar código»**.
4. En esa pestaña SITFA, pulsar el **icono de la extensión** (abre una pestaña nueva de conexión), pegar el código y
   «Conectar».
5. Repetir para las pestañas 2 y 3 **desde sus propias pestañas SITFA** (un código por pestaña; nunca el mismo código en
   dos pestañas).
6. No cerrar, recargar ni mover a otra ventana las pestañas SITFA durante el lote. Mantener también abiertas las tres
   pestañas de conexión.
7. Reintentar «Ejecutar con tres pestañas».

Si el error se repite nada más empezar, hacer la comprobación de §10 antes de reintentar.

---

## 10. Comprobación de 10 segundos (para confirmar la causa)

En la pestaña de conexión de la pestaña 1, abrir las herramientas de desarrollo (F12 → Consola) y ejecutar:

```js
const id = Number(new URLSearchParams(location.search).get("tab"));
console.log("sitfaTask:", typeof sitfaTask, "scripting:", !!(chrome && chrome.scripting));
chrome.permissions.contains({origins:["https://familia.pjud.cl/*"]})
  .then(v => console.log("permiso familia.pjud.cl:", v));
chrome.tabs.get(id).then(t => console.log("PESTAÑA", t.id, t.url, "descartada:", t.discarded))
  .catch(e => console.error("NO EXISTE:", e.message));
chrome.scripting.executeScript({target:{tabId:id}, world:"MAIN", func:() => document.title})
  .then(r => console.log("INYECCIÓN OK", r))
  .catch(e => console.error("INYECCIÓN RECHAZADA:", e.message));
```

Interpretación:

- `sitfaTask: undefined` o `scripting: false` → causa **G**. Recargar la extensión.
- `NO EXISTE: No tab with id…` → causa **A**. Reconectar desde la pestaña actual.
- `descartada: true` → causa **B**. Abrir la pestaña; si se recarga, reconectar.
- `INYECCIÓN RECHAZADA: … manifest must request permission…` → causa **C**. Acceso al sitio.
- `INYECCIÓN OK` pero el piloto falla en `catalog` → causa **D** (allFrames). Aplicar el Paso 3 o reintentar.
- `Frame with ID … was removed` → causa **E**. Aplicar el Paso 3.

Guardar **solo el texto del error** (sin datos de la página) para el informe de la incidencia.

---

## 11. Qué recoger si el fallo persiste

- Texto exacto de la línea de estado de la pestaña de conexión y del error de Flow.
- Resultado de §10 (código y mensaje de Chrome).
- `chrome://extensions` → Errores de la extensión (si hay).
- Estado en `chrome://discards` de la pestaña afectada.
- Número de ventanas y de pestañas SITFA; si la pestaña se cerró, movió, recargó o sufrió una restauración desde que se
  conectó (una página de conexión restaurada con un `?tab=` viejo también produce el fallo).
- Si reconectar la pestaña resuelve el problema (sí/no).
- **Nunca** cookies, encabezados, HTML, HAR ni capturas de la tabla de causas.

---

## Anexo A · Prompt listo para el ejecutor

```text
Trabaja en la rama estudio/paridad-python-rust-20261119 (o tu rama de agente) del repositorio MatiGaete2023/waffle.
Lee docs/migracion_python_rust/ESTADO.md, PLAN.md y el informe
docs/migracion_python_rust/informes/INFORME_TRES_PESTANAS_SITE_ACCESS_20261130.md.

Objetivo: que «Descarga con tres pestañas» no falle con SITE_ACCESS y que, si una pestaña no es accesible, el usuario
reciba la causa y la acción correcta.

Implementa los pasos 1 a 6 del informe:
1) acceso.js con clasificación de errores; mensajes nuevos en conexion.js;
2) estadoPestana() antes de cada tarea; autoDiscardable:false para la pestaña SITFA al conectar y liberación al desconectar;
3) inyección de catálogo marco-principal-primero y allFrames con 3 reintentos; redescubrimiento de frameId;
4) textos nuevos en puente.rs, etapa/comando en los errores del piloto y botón «Renovar código» en la interfaz;
5) manifiesto 2.11.3, versión real de la extensión y pestaña atada (id/URL/título) en /connect, visibles en el panel;
6) pruebas Rust obligatorias y pruebas locales de la extensión.

Restricciones: no cambies flow_rust_version ('2.11.1'), no toques ESTADO/PLAN/REGISTRO salvo al cierre, no uses datos
reales de SITFA, no agregues permisos nuevos al manifiesto, no cambies la firma de las funciones compartidas.
Entrega: commit en tu rama, informe firmado, cargo test --all-targets en verde, node --check en verde y evidencia de la
prueba manual del §8 (sin datos de causas).
```

---

## Anexo B · Mapa de códigos

| Código | Origen | Texto para el usuario (resumen) |
|---|---|---|
| `TAB_MISSING` | `estadoPestana` / `onRemoved` / Chrome `No tab with id` | La pestaña se cerró o reemplazó; reconectar desde SITFA |
| `TAB_DISCARDED` | `tab.discarded` / mensaje de descarte | Chrome la suspendió; abrirla y reintentar |
| `TAB_NOT_SITFA` | `tab.url` fuera de `familia.pjud.cl` | La pestaña ya no es SITFA; reconectar |
| `SITE_PERMISSION` | patrón «manifest must request permission» / `permissions.contains` | Revisar Acceso al sitio y Recargar |
| `FRAME_GONE` | patrón «Frame with ID … was removed» | Recuperación automática; si falla, recargar SITFA |
| `ALLFRAMES_BLOCKED` | 3 rechazos de `allFrames` | Un marco impide la inyección; recargar SITFA |
| `EXTENSION_INCOMPLETA` | `sitfaTask`/`chrome.scripting` ausente | Recargar la extensión o reabrir la conexión |
| `SITE_ACCESS` | rechazo no clasificado | Texto genérico con la acción de reconectar |

---

## Anexo C · Referencias

- Chromium, `scripting.executeScript` rechaza la llamada completa si algún marco de `allFrames` no es accesible o
  desaparece: [issue 40225351](https://issues.chromium.org/issues/40225351).
- Chromium, el descarte de pestaña produce el mensaje genérico «Cannot access contents of the page…»:
  [issue 40875684](https://issues.chromium.org/issues/40875684).
- Documentación de `chrome.scripting` (resultados por marco, `frameIds`/`allFrames`, mundo `MAIN`):
  [developer.chrome.com](https://developer.chrome.com/docs/extensions/reference/api/scripting).
- Código del repositorio citado en §3 y §5 (rutas y líneas de este informe).

---

## Origen del informe

- Sesión: DeepSeek Harness, agente `lead`, modelo deepseek-flash, 30-nov-2026.
- Método: lectura estática del repositorio y de la extensión instalada; contraste con la documentación de Chromium.
- Cambios de código: ninguno. Commits: ninguno (la copia de trabajo no contiene `.git`).
- Datos: no se usaron datos reales de causas ni credenciales.
