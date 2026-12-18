# RUS25 · Informes por vencer

Extensión local e independiente para Chrome. Versión 1.0.0 candidata a validación en el entorno de destino. Esta carpeta pertenece exclusivamente a la rama de trabajo de RUS25. El programa de escritorio Flow Rust y el descargador conservan su alcance de solo lectura.

- [Instalación y operación](LEEME.txt)
- [Pruebas y límites](VERIFICACION.md)
- [Plan de referencia](PLAN.md)

## Qué cambia desde 0.2.1

El libro permanece abierto durante varios lotes. El registro individual se usa desde el nombre de cada fila en el mismo panel. Las exclusiones se guardan por libro, las actividades del centro de hoy se apartan para revisión y la copia se solicita al finalizar. El selector de combinaciones permite pedir una búsqueda en la pestaña vinculada o actualizar manualmente el cruce.

## Instalación desde esta rama

Descarga la rama y utiliza solo el contenido de `rus25/extension`. No hace falta compilar el programa Rust. Si actualizas desde 0.2.1, conserva la ruta y el perfil para mantener el diario de intentos. Antes de reemplazar archivos, termina las operaciones y comprueba que conservas el último Excel.

## Desarrollo

Los scripts de `pruebas` usan Python, openpyxl, Playwright y Chrome. Trabajan con un origen ficticio interceptado, no con sesiones reales. Las instrucciones reproducibles y el alcance verificado están en VERIFICACION.md.

Este componente tiene su propio ciclo de distribución. No se instala por el actualizador de escritorio ni modifica los permisos de las otras extensiones. No incorporar archivos de causas, perfiles, capturas, HAR o libros de trabajo.
