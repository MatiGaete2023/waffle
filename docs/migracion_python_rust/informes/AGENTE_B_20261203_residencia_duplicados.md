# Informe firmado · Agente B · Residencia y duplicados

## Firma

- Agente y letra: B
- Herramienta y modelo: Codex · GPT-6
- Identidad Git: Carlos Matias Gaete Aguero <cmgaete@poderjudicial.cl>
- Clon: `D:\cmgaete\Downloads\Morph\waffle`
- Rama: `estudio/agente-b-residencia-core-20261203`
- Commits de esta sesion:
  - `7a47ca9bd848c7c6fd46eea2ad88c9191f76be6c` · Agente: B · Codex
  - `d6a20bcca1e89277b3d150185905bbea68c75bcc` · Agente: B · Codex (informe)

## Cambios

- El paquete ahora se llama `flow-residencia`; GUI/binario quedan bajo `standalone`, apagado por defecto. Las pruebas de interfaz requieren esa feature.
- R-01 usa `flow_csmp::persona_por_rut` para la clave SHA-256 y reconoce encabezados RUT/RCEI. R-02 impide cruzar bitacoras si la identidad esta vacia.
- R-04 conserva `.xls` temporal y convierte con `SaveAs(..., 51)`. R-06 libera referencias COM y quita columna de revision y hojas auxiliares previas en Envio Limpio.
- R-07 calcula una sola vez por corrida las causas con tramites discordantes; R-11 agrega PID y contador atomico a los directorios temporales.
- Se anadio `duplicados::detectar`; Control siempre lleva Duplicados. El operativo la agrega solo en Revision Interna y la excluye de Envio Limpio. El script PowerShell se comprime para respetar el limite de CreateProcess.
- No se modificaron `ESTADO.md`, `PLAN.md`, `REGISTRO_IMPLEMENTACION.md`, `app/` ni `rust/`.

## Validacion

- `cargo test --manifest-path residencia/Cargo.toml --locked`: PASS en Windows, pruebas en paralelo.
- `cargo clippy --manifest-path residencia/Cargo.toml --locked -- -D warnings`: PASS, 0 warnings.
- Excel COM real y compilacion Linux no se verificaron en este host.
- La sub-vista de UI Flow Studio Duplicados queda para Agente A (`app/`); la UI standalone existente sigue tras `standalone`.

## Texto propuesto para coordinacion

- `ESTADO.md`: `flow-residencia` separado de GUI por defecto; R-01/R-02/R-04/R-06/R-07/R-11 corregidos; exportacion duplicados conforme a Decision 2C.
- `PLAN.md`: integrar `flow-residencia = { path = "../residencia", default-features = false }` con la vista de Agente A.
- Registro: tests y clippy pasan en Windows; coordinacion valida Linux y Excel COM real.
