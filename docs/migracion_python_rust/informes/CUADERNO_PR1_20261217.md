# Firma

- Agente: Cuaderno (coordinador del rediseño «Cuaderno de Jornada», PR 1 de 6)
- Herramienta y modelo: Claude Code (el modelo no se registra en el repositorio)
- Identidad git: `Claude <noreply@anthropic.com>`
- Ruta del clon: `<repo>`
- Rama: `estudio/cuaderno-pr1-tema-20261217`, creada desde `claude/upbeat-dijkstra-qgavz7` (`9d23519`) con autorización del usuario (17-12-2026)
- Commits de esta sesión:
  - el commit que agrega este informe: «Cuaderno PR 1: paleta verde DP2 con hilo, fuentes incrustadas y contraste AA»

---

# PR 1 · Tokens, fuentes y contraste

Diseño de referencia: `docs/rediseno_cuaderno/` en la rama `main` (informe y prototipo de 11 pantallas). Decisiones del usuario del 17-12-2026: marca verde DP2 `#006B4F`, atajos Ctrl+1…9 en el orden del riel (se aplican en el PR 3) y esta rama base.

## 1. Lo implementado

- **`app/src/theme.rs`**
  - `Pal` con la paleta integrada (papel, verde DP2, terracota, ámbar) en claro y oscuro. Se conservan todos los campos y se agregan `hilo` y `hilo_soft`, que usará el riel del PR 3 (`#[allow(dead_code)]` hasta entonces).
  - `fondo_chip(color, dark)`: 0,10 en claro y 0,12 en oscuro. Con el factor anterior (0,24) el chip gris en oscuro quedaba en 3,81:1.
  - Fuentes incrustadas con `include_bytes!`: Instrument Sans 400 (`Proportional`), Fraunces 600 (`Name("display")`), Instrument Sans 600 (`Name("fuerte")`), Instrument Sans SemiCondensed 500 (`Name("denso")`) y JetBrains Mono 500 (`Monospace`).
  - `definiciones_fuentes(sistema)` e `instalar_fuentes(ctx)`. Segoe UI, Segoe UI Symbol y Consolas quedan de respaldo, detrás las de egui (✓, ●, ↵, emoji).
  - `familia()` con respaldo seguro: si la familia con nombre aún no está activa, devuelve la proporcional. Evita el pánico «FontFamily::Name(…) is not bound» en el primer cuadro y en los arneses de `egui_kittest`.
  - `aplicar()` instala las fuentes incrustadas si faltan; los colores de widgets salen de la paleta en vez de valores fijos azulados.
  - `titulo()` usa Fraunces (`display`, 24 px). Afecta solo a las vistas que ya llamaban `theme::titulo` (Resoluciones, Resultados, Contactos, Ajustes).
- **`app/src/main.rs`**: `cargar_fuentes_nativas()` se reemplaza por `theme::instalar_fuentes()`.
- **`app/assets/fonts/`**: 5 TTF (330 KB en total; el informe estimaba 0,6–0,9 MB), las 3 licencias OFL y `LEEME.md`. En Instrument Sans el «·» se ensanchó de 0,10 a 0,30 em (la OFL lo permite y no hay nombre reservado), porque pegaba «Trabajo · Espera».
- **`.gitattributes`**: `*.ttf binary`.

Sin cambios de rótulos, de flujo ni de lógica. No se tocan RUS, SATURNO, Outlook ni el CC fijo.

## 2. Pruebas

Pruebas nuevas en `theme::pruebas_contraste`; reemplazan `cinco_pares_aa_sin_redondear`, cuyos pares quedan cubiertos:

- `pares_de_la_paleta_aa`: 13 pares × 2 temas = 26 contrastes, todos ≥ 4,5. El mínimo es 5,07 (claro) y 5,34 (oscuro).
- `chips_aa`: 5 colores de estado × 2 temas = 10, texto del chip sobre su fondo mezclado con la tarjeta.
- `botones_riel_e_hilo`: texto blanco en los botones primario, de peligro y de revisada; riel; elemento activo; hilo ≥ 3:1 sobre el riel (3,28 en claro, 9,95 en oscuro).
- `marca_verde_dp2`.
- `fuentes_incrustadas_y_familias`.
- `familia_con_respaldo_seguro`: el primer cuadro sin fuentes no entra en pánico; desde el siguiente usa `display`.
- `punto_medio_legible`.

`tools/probar_app.sh todo` (Linux, sin `FLOW_E3_PAQUETE`): 174 + 196 + 1 pruebas, 0 fallas. Compila con `--locked`, sin crates nuevos y sin warnings nuevos (18 antes y 18 después, todos previos).

Revisión visual bajo Xvfb con `--screenshot` y datos ficticios (Trabajo en claro y en oscuro, Correos, Ajustes). Se ve bien. No hay capturas en el repositorio.

Sin correr: la CI de la rama y el render en Windows. El `.exe` de entrega no se compila hasta que el usuario lo ordene.

## 3. Texto propuesto para el coordinador

`ESTADO.md` (tabla de encargos):

> Rediseño PR 1 · tokens, fuentes y contraste — HECHO en `estudio/cuaderno-pr1-tema-20261217`. Paleta verde DP2 con hilo, 5 TTF incrustadas (OFL), `fondo_chip` AA y 7 pruebas en `theme::pruebas_contraste`.

`REGISTRO_IMPLEMENTACION.md`:

> 17-12-2026 · Cuaderno PR 1 · `theme.rs`, `main.rs`, `app/assets/fonts/`. Paleta integrada (verde DP2 `#006B4F`, hilo `#A9781E`) en claro y oscuro; fuentes Instrument Sans, Fraunces y JetBrains Mono incrustadas con respaldo seguro; `fondo_chip` 0,10/0,12. Pruebas: 26 pares AA, 10 chips AA, hilo ≥ 3:1, familias y respaldo. `probar_app.sh todo`: 371 en verde.

## 4. Siguiente

PR 2 · íconos dibujados con `Painter` (44 íconos de `prototipo/iconos.js`) y fin de los glifos de texto. Necesita una orden del usuario y su propia rama.
