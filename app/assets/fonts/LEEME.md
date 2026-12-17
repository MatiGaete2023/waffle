# Fuentes incrustadas

Instancias estáticas TTF descargadas de Google Fonts el 17-12-2026 (egui no interpola fuentes variables). Licencia SIL Open Font License 1.1 (`OFL-*.txt`); ninguna declara nombre reservado.

| Archivo | Familia en Flow | Instancia |
|---|---|---|
| `InstrumentSans-Regular.ttf` | `Proportional` | wght 400 |
| `InstrumentSans-SemiBold.ttf` | `Name("fuerte")` | wght 600 |
| `InstrumentSans-SemiCondensedMedium.ttf` | `Name("denso")` | wdth 87,5 · wght 500 |
| `Fraunces-SemiBold.ttf` | `Name("display")` | opsz 48 · wght 600 |
| `JetBrainsMono-Medium.ttf` | `Monospace` | wght 500 |

Modificación (permitida por la OFL): en las tres Instrument Sans el punto medio `·` (U+00B7) pasó de 0,10 em a 0,30 em de avance, centrado, para que «Trabajo · Espera» no se pegue. No se tocó otro glifo. La prueba `theme::pruebas_contraste::punto_medio_legible` lo vigila.

Detrás de estas quedan, como respaldo, Segoe UI, Segoe UI Symbol y Consolas (Windows) y las fuentes de egui, que aportan ✓, ●, ↵ y los emoji.
