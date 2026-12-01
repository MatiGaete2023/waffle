# Análisis de las herramientas de Codex(1).zip

El **Consolidador Excel Espera/Cumplimiento** reúne exportaciones META4 en un solo libro. El **Comparador Informe Residencia** puede consumir ese consolidado junto con un informe base. Genera una copia actualizada del informe e incorpora la auditoría en la hoja `CONTROL Y REVISION` del mismo Excel.

## Inventario

| Herramienta | Carpeta dentro del ZIP | Archivos y función |
| --- | --- | --- |
| Consolidador Excel Espera/Cumplimiento v1.2 | `Codex/Consolidador_Excel_Espera_Cumplimiento/` | `consolidar_excels.py` lee y genera el Excel. `selector_carpeta.py` implementa el diálogo. `Consolidar archivos Excel.bat` lo inicia. `Instalar dependencias.bat` instala lo declarado en `requirements.txt`. `LEEME.txt` documenta el uso. |
| Comparador Informe Residencia | `Codex/Comparador_Informe_Residencia_v1_2/` | `scripts/generar_informe_residencia.py` contiene el cotejo, la escritura y la interfaz. `EJECUTAR.bat` lo inicia. `INSTALAR_DEPENDENCIAS.bat` instala lo declarado en `requirements.txt`. `LEEME.txt` rotula la versión 1.2, mientras que `VERSION` en el código vale `1.3.2`. |

El ZIP tiene **25 entradas, de las que 18 son archivos y 7 directorios**. El comparador aparece también dentro de una subcarpeta homónima. Los cinco archivos de ambas copias tienen el mismo SHA-256, por lo que se analiza una implementación. Los dos archivos `__pycache__/selector_carpeta.cpython-312.pyc` y `selector_carpeta.cpython-313.pyc` son archivos de caché de Python. La revisión del selector se basa en `selector_carpeta.py`. El ZIP carece de Excel de ejemplo y de archivos de pruebas.

## 1. Consolidador Excel Espera/Cumplimiento

### Datos de entrada

Recibe una **carpeta** con exportaciones locales `.xls`, `.xlsx` o `.xlsm`, incluso repartidas en subcarpetas. Los archivos temporales de Excel, los consolidados anteriores reconocidos por nombre y las rutas relativas bajo `Archivos etiquetados` se excluyen. Un Excel ajeno que supere esos filtros se intenta procesar igual.

Para localizar la hoja, el código busca en sus **primeras 30 filas** un encabezado con `RIT`, `TRIBUNAL` y una columna que empiece por `DERIV` una vez normalizada. Para aceptar el archivo, exige además **todas las columnas del estado**. Normaliza tildes, mayúsculas y signos en encabezados. Las columnas siguientes corresponden a `HEADERS` en `consolidar_excels.py` (líneas 22–69).

| Aplicación | Columnas requeridas |
| --- | --- |
| Ambos estados, 17 columnas | `RIT`, `TRIBUNAL`, `RUT`, `NOMBRE`, `NACIONALIDAD / PAÍS`, `TIPO`, `SEXO`, `DERIVACIÓN`, `CURADOR`, `FEC. RESOLUCIÓN`, `80 BIS`, `FEC. NACIMIENTO`, `EDAD`, `FEC. ACT. F. INDIVIDUAL`, `FEC. ACT. F. AMBULATORIA`, `FEC. ACT. F. FAE/FAS`, `FEC. OÍDO`. |
| Espera, 4 adicionales | `T ESPERA`, `REVISIÓN`, `DURACIÓN`, `PROXS. AUDS.`. |
| Cumplimiento, 4 adicionales | `FEC. INGRESO EFECTIVO`, `FEC. EGRESO PROYECTADO`, `DÍAS DE CUMPLIMIENTO`, `DÍAS PARA EGRESAR`. |

Los lanzadores de Windows requieren Python 3.10 o superior, `openpyxl>=3.1,<3.3` y `xlrd>=2.0,<2.1`. Tkinter se usa al elegir la carpeta por ventana. El script admite una carpeta como argumento posicional y la opción `--dry-run` para analizar y contar sin guardar. El BAT solo reenvía un argumento de carpeta. Referencias en `requirements.txt:1–2`, `Consolidar archivos Excel.bat:6–48` y `consolidar_excels.py:575–608`.

### Flujo de principio a fin

1. Resuelve la carpeta dada por argumento o abre el selector. Busca Excel de forma recursiva y ordena las rutas encontradas.
2. Lee todas las hojas de cada archivo y selecciona **una**. Prevalece la hoja con más filas con RIT, luego la que tenga más encabezados distintos y, en empate, el nombre en orden descendente.
3. Clasifica el archivo como `Espera` o `Cumplimiento` usando el título en **A2** y los encabezados. `T ESPERA` señala Espera. `FEC. INGRESO EFECTIVO` o `DÍAS DE CUMPLIMIENTO` señalan Cumplimiento. Si hay señales de ambos estados o el título contradice los encabezados, registra un error.
4. Verifica las 21 columnas del estado y extrae todas las filas posteriores al encabezado con **RIT no vacío**. El contenido de las demás celdas se copia como valor. Basta que exista un RIT para tomar una fila. No se valida su formato ni se distingue FAE de Residencia.
5. Informa en consola qué hoja y fila de encabezado usó, además del número de registros. Si **cualquier** archivo falla en lectura o extracción, informa los errores y aborta antes de guardar. Si todo es válido, acumula registros por estado y detecta repeticiones por **RUT normalizado + nombre normalizado**, dentro de una hoja o entre ambas.
6. En una ejecución normal, guarda un libro nuevo. En simulación termina después de la validación y de los recuentos. Referencias en `consolidar_excels.py:190–323`, `327–408` y `518–572`.

### Productos

- **`Registros consolidados.xlsx`**, en la carpeta elegida. Usa `Registros consolidados 2.xlsx`, `Registros consolidados 3.xlsx`, etc., si esos nombres ya existen.
- **`Espera` y `Cumplimiento`** contienen todos los registros aceptados en su estado, incluidas las repeticiones, con las 21 columnas correspondientes.
- **`Duplicados`** contiene las apariciones de cada par repetido, con `UBICACIÓN` indicando el estado y la unión de los encabezados de ambos estados. Los campos que no existen en el estado de una aparición quedan vacíos. La hoja se crea aunque quede solo con encabezados.
- **Salida de consola** con el resultado por archivo y un resumen por estado y por duplicados. El modo de ventana también muestra un mensaje de éxito o error cuando corresponde. Los archivos fuente se abren para lectura. Referencias en `consolidar_excels.py:71–98`, `353–487` y `518–608`.

### Funciones y estructuras de `consolidar_excels.py`

| Línea | Función o estructura | Qué recibe, hace y devuelve |
| ---: | --- | --- |
| 102 | `SheetData` | Agrupa el nombre de una hoja y sus filas como listas de valores. |
| 108 | `ExtractedFile` | Agrupa ruta, estado, hoja elegida, número de fila del encabezado y filas extraídas. |
| 116 | `normalize` | Convierte una celda a texto comparable. Quita marcas de acento, usa mayúsculas y convierte separadores en espacios. Para `None` devuelve texto vacío. |
| 124 | `import_xlrd` | Devuelve el módulo lector de `.xls` o informa que falta. |
| 134 | `import_openpyxl` | Devuelve el módulo que lee formatos modernos y genera el libro, o informa que falta. |
| 144 | `read_xls` | Recorre un libro `.xls`, interpreta las fechas según el modo de fechas del libro y cambia los vacíos a `None`. Devuelve un `SheetData` por hoja y libera los recursos del libro. |
| 170 | `read_xlsx` | Abre `.xlsx` o `.xlsm` en modo de solo lectura y de valores guardados (`data_only=True`). Pide preservar VBA durante la lectura de `.xlsm`, materializa las filas y cierra el libro. El producto es un `.xlsx` nuevo. |
| 190 | `read_workbook` | Escoge lector por extensión. Rechaza extensiones ajenas al conjunto admitido. |
| 198 | `find_header_row` | Devuelve el índice de la primera fila que reúne RIT, tribunal y una derivación en las primeras 30 filas por defecto, o `None`. |
| 210 | `header_map` | Devuelve un diccionario de nombre normalizado a posición de columna. Conserva la primera posición cuando se repite un nombre. |
| 219 | `get_header_index` | Busca una columna normalizada exacta. Para derivación, acepta también la primera que empieza por `DERIV`. Devuelve `None` si falta. |
| 231 | `detect_status` | Contrasta título y encabezados. Devuelve el estado o lanza un error si no puede inferirlo o si las señales discrepan. |
| 259 | `value_at` | Lee una posición de la fila. Devuelve `None` si el índice falta o excede el ancho. |
| 265 | `is_record_row` | Devuelve verdadero si la celda RIT tiene algún valor distinto de vacío tras quitar los espacios de los extremos. |
| 270 | `select_data_sheet` | Puntúa las hojas por filas con RIT, cantidad de encabezados y nombre. Devuelve la mejor con su índice de encabezado o lanza un error. |
| 293 | `extract_file` | Lee un archivo, escoge su hoja, detecta el estado, verifica sus columnas y devuelve un `ExtractedFile` con filas reordenadas según el esquema de salida. |
| 327 | `is_prior_output` | Identifica por nombre normalizado un consolidado base o numerado y cualquier componente de ruta `Archivos etiquetados` base o numerado. |
| 342 | `find_excels` | Devuelve las rutas Excel elegibles en orden, tras filtrar extensiones, temporales y productos previos o etiquetados. |
| 353 | `next_output_path` | Devuelve el primer nombre de salida libre, empezando por el nombre sin sufijo. |
| 365 | `safe_excel_value` | Retira la información de zona horaria de un `datetime` sin convertir la hora. Devuelve los demás valores tal como llegan. |
| 371 | `normalize_rut` | Deja únicamente dígitos y `K` mayúscula. No verifica el dígito verificador. |
| 375 | `find_duplicate_records` | Agrupa por RUT y nombre normalizados, ambos presentes. Devuelve todas las apariciones de grupos con más de una fila y el número de grupos. Ordena por clave y, dentro del grupo, por estado y RIT. |
| 411 | `create_output` | Construye las tres hojas sobre un libro nuevo, lo guarda en la ruta indicada y lo cierra. |
| 440 | `add_sheet` | Función interna que añade encabezados y datos, fija la primera fila, agrega filtros y aplica anchos, ajuste de texto, altura y formato de fecha a las celdas de fecha correspondientes. |
| 490 | `select_folder` | Carga `seleccionar_carpeta_excel` y devuelve la ruta elegida o `None` al cancelar. |
| 501 | `show_message` | Muestra una ventana de información o error si Tkinter está disponible. Absorbe errores de la interfaz. |
| 518 | `run` | Ejecuta búsqueda, extracción, validación global, agrupación y escritura. Devuelve la ruta creada o `None` en simulación. |
| 575 | `parse_args` | Define la carpeta posicional opcional y `--dry-run`. Devuelve los argumentos interpretados. |
| 588 | `main` | Resuelve y valida la carpeta, invoca `run` y presenta el resultado. Devuelve `0` al completar, `3` al cancelar o `1` ante error manejado. El bloque de la línea 611 propaga el código de salida. |

### Funciones de `selector_carpeta.py`

| Línea | Función | Qué hace |
| ---: | --- | --- |
| 12 | `_desktop_folder` | Obtiene el Escritorio real desde Windows. Si no lo puede resolver, prueba `Desktop` y finalmente la carpeta personal. |
| 31 | `_available_drives` | Enumera unidades lógicas de Windows. Usa la raíz de la carpeta personal si falla y `/` fuera de Windows. |
| 47 | `seleccionar_carpeta_excel` | Crea la ventana de navegación. Empieza en el Escritorio y devuelve la carpeta confirmada o `None`. Las funciones siguientes son internas al selector. |
| 97 | `size_text` | Formatea bytes en B, KB o MB usando divisores de 1024. |
| 104 | `clear_tree` | Vacía la tabla y la asociación entre filas visuales y rutas. |
| 109 | `add_item` | Inserta nombre, tipo y tamaño en la tabla y guarda la ruta del elemento. |
| 113 | `show_drives` | Cambia a la lista de unidades y deshabilita la confirmación hasta entrar en una carpeta. |
| 123 | `show_folder` | Resuelve la ruta y lista, por separado, las subcarpetas y los Excel inmediatos excepto temporales. Si no puede abrirla, muestra el error. La búsqueda recursiva ocurre después, en el motor. |
| 165 | `open_selected` | Abre el elemento seleccionado si es una carpeta. Los Excel se muestran para inspeccionar la lista. |
| 173 | `go_to_entry` | Quita espacios externos y comillas de la ruta escrita e intenta abrirla. |
| 178 | `go_up` | Sube al directorio padre o muestra las unidades cuando está en una raíz. |
| 187 | `confirm` | Guarda la carpeta abierta y cierra el diálogo. Avisa si no hay una carpeta seleccionable. |
| 199 | `cancel` | Cierra el diálogo sin asignar una carpeta. |

`Consolidar archivos Excel.bat` comprueba una versión compatible de Python y la importación de ambas dependencias, llama al script y trata la cancelación `3` como salida correcta. `Instalar dependencias.bat` localiza Python con el mismo criterio e invoca `pip install` sobre `requirements.txt` en ese entorno. Referencias en `Consolidar archivos Excel.bat:6–53` e `Instalar dependencias.bat:6–37`.

### Límites que afectan al resultado

- **Una hoja por archivo.** El programa elige antes de hacer la validación completa. Una hoja que gane por cantidad de filas puede hacer que el archivo entero falle aunque haya otra válida. Cualquier fila al pie con texto en RIT puede entrar como registro. Referencias en `consolidar_excels.py:265–317`.
- **Valores de origen.** En `.xlsx` y `.xlsm` lee el valor guardado de una fórmula. No hay paso para recalcularlo. Si el libro no guarda un resultado utilizable, el consolidado puede recibir una celda vacía. Referencias en `consolidar_excels.py:170–187` y `440–452`.
- **Duplicados conservados.** La identidad para esta hoja no incluye RIT ni tribunal, y el programa normaliza el nombre completo, incluidos los caracteres de un texto entre paréntesis. La ubicación indica la hoja de salida, no el archivo o la fila original. Referencias en `consolidar_excels.py:71–98`, `116–121` y `375–408`.

## 2. Comparador Informe Residencia

### Datos de entrada

| Entrada | Estructura que exige la lectura completa | Campos adicionales que aprovecha |
| --- | --- | --- |
| **Informe Residencia base** | Hojas `Espera` y `Cumplimiento`. En ambas, encabezados dentro de las primeras diez filas con `NOMBRE NNA`, `RUT NNA`, `TRIBUNAL COMPETENTE` y un encabezado que contenga `NOMBRE RESIDENCIA` tras normalizar. | RIT causa, ficha, fecha de nacimiento, edad, número, jurisdicción, código Mejor Niñez, tipo de residencia y otros campos mapeados por `canonical_header`. La salida coloca los campos solo donde existe un encabezado reconocido. |
| **Registros consolidados** | Hojas `Espera` y `Cumplimiento`. En ambas, `RIT`, `TRIBUNAL`, `RUT`, `NOMBRE` y `DERIVACIÓN` dentro de las primeras diez filas. | Nacionalidad, sexo, curador, 80 bis, fecha de nacimiento, edad y fechas de ficha individual y ficha ambulatoria. Ignora `Duplicados`. |
| **Catálogo de residencias, opcional** | Hoja `RES-CUPOS-M.EDAD-EMB. PEND` del informe base, si contiene encabezados reconocibles de nombre y código de residencia dentro de las diez primeras filas. | Código, tipo y ubicación jurisdiccional. Sin esta hoja, usa las residencias presentes en las dos hojas principales. Si existe, las dos hojas principales aportan residencias que falten en el catálogo. |

El recorrido automático busca `.xlsx` de forma recursiva. Los lanzadores son para Windows. El manual indica Python 3.10 o superior y `requirements.txt:1` declara `openpyxl>=3.1,<4`. El BAT comprueba que exista un intérprete e importa `openpyxl`, sin comprobar explícitamente la versión mínima. La interfaz usa Tkinter. El script admite `--carpeta`, `--informe`, `--consolidado`, `--salida` y `--sin-interfaz`. Sin interfaz exige una carpeta incluso con rutas de entrada explícitas. `--sin-interfaz` también **genera el archivo**. Referencias en `EJECUTAR.bat:8–25`, `LEEME.txt:3–6` y `scripts/generar_informe_residencia.py:398–611`, `1311–1369`.

### Flujo y reglas de cotejo

1. **Localiza y confirma los dos Excel.** Revisa la carpeta y subcarpetas, omite temporales y nombres que empiecen por `Informe Residencia actualizado`. Identifica cada libro por hojas y encabezados. Si hay cero o varios candidatos para un rol, la interfaz pide elegir un archivo. Sin interfaz exige un candidato por rol salvo que se indique su ruta. Con interfaz, confirma ambos nombres antes de procesar.
2. **Copia el informe base y prepara los índices.** Crea la copia de salida antes de validar las filas de ambos libros. De cada hoja toma filas con al menos uno de nombre, RUT o RIT informado. Indexa el informe por distintas combinaciones de RUT, nombre y tribunal. Prepara el catálogo de residencias y la escritura habitual de los tribunales.
3. **Excluye FAE y duplicados del consolidado.** Cuenta pares RUT utilizable + nombre normalizado en todas las filas fuente. Durante el cotejo omite primero las derivaciones que comiencen con `FAE ` tras normalizar. Luego omite cada fila restante cuyo par RUT + nombre aparezca más de una vez. Por el orden de los pasos, una fila FAE puede contribuir a que se omita otra fila residencial con el mismo par.
4. **Busca coincidencia exacta.** Usa RUT utilizable, nombre sin bloques entre paréntesis y tribunal canónico. Un candidato único se actualiza. Si la identidad aparece varias veces en el informe, deriva el caso a revisión manual.
5. **Evalúa una discrepancia de nombre.** Exige RUT y tribunal canónico coincidentes, un solo candidato para ese par, igual número de palabras y similitud de nombre de al menos **95 %** mediante `SequenceMatcher`. Solo aplica este paso si ese candidato aún no fue cotejado. Conserva el nombre visible del informe. Si la variante no pasa, la primera coincidencia parcial que encuentre se informa como ambigua. Busca en orden RUT + nombre, RUT + tribunal, nombre + tribunal, RUT y nombre.
6. **Actualiza o traslada coincidencias aceptadas.** El estado del consolidado determina la hoja final. Actualiza nacimiento si la fecha es interpretable y edad si el valor no es un marcador de ausencia. Escribe la fecha de ficha individual cuando la interpreta. En caso contrario escribe `NO POSEE` y registra una incidencia si había un valor distinto de vacío o marcador de ausencia. Conserva los demás campos del registro existente, incluida la residencia.
7. **Intenta incorporar un registro nuevo cuando no hay candidatos.** Busca la derivación por nombre normalizado, alias fijo y, finalmente, similitud de palabras. La mejor similitud debe llegar al **80 %** y superar en al menos **20 puntos porcentuales** a la siguiente. Si no resuelve una residencia, omite la incorporación y la informa. Si la resuelve, construye el registro para la hoja del estado fuente.
8. **Conserva y destaca filas que solo están en el informe.** Para una fila original sin cotejo ni traslado, comprueba presencia con RUT utilizable por sí solo. Si esa fila no tiene un RUT utilizable, usa nombre + tribunal. Esta búsqueda omite FAE, pero examina las demás filas fuente aunque no hayan podido actualizar el informe. Si no detecta presencia, la fila se conserva, se resalta y se añade a la revisión.
9. **Reescribe las dos hojas y guarda la auditoría.** Renumera registros si hay columna reconocida, ajusta referencias de autofiltro y tablas, crea la hoja de control y guarda la copia. Presenta un resumen en consola y, en modo interactivo, por ventana. Referencias en `scripts/generar_informe_residencia.py:454–566`, `614–899`, `1138–1226` y `1321–1389`.

### Campos que entrega al agregar un registro

| Datos de salida | Regla aplicada a un registro nuevo |
| --- | --- |
| Hoja y numeración | Estado de la fila fuente. El número correlativo se asigna al escribir si el encabezado está reconocido. |
| Residencia | Nombre, código y tipo tomados del catálogo resuelto. La jurisdicción usa el valor disponible o `CONCEPCION`. La ubicación usa la ubicación de la residencia, luego su jurisdicción y finalmente `CONCEPCION`. |
| Identificación y causa | Nombre, RUT y RIT como texto de origen con extremos recortados. Tribunal según el nombre más frecuente de esa localidad en el informe, una abreviatura fija o el valor de origen. |
| Datos personales | Nacimiento interpretado, edad convertida cuando es un entero reconocible, sexo normalizado y nacionalidad en mayúsculas a partir del texto antes de la primera barra. |
| Medidas y representación | Convierte 80 bis a `SI`, `NO` o vacío. Escribe fecha de ficha o `NO POSEE`. Escribe `SI` en medida ambulatoria si hay una fecha de ficha ambulatoria interpretable. Normaliza algunos nombres de programa de curaduría y conserva el texto de otros. |
| Campos que asigna vacíos | Tipo de medida, orden de búsqueda, adopción o susceptibilidad, RIT causa A, pre egreso, última revisión y justificación de espera. |

Referencias en `scripts/generar_informe_residencia.py:141–195`, `229–293`, `569–624`, `791–844` y `880–884`.

### Productos

- **`Informe Residencia actualizado AAAAMMDD_HHMMSS.xlsx`**, en la carpeta elegida, salvo ruta explícita de salida. Incluye `Espera` y `Cumplimiento` reescritas sobre una copia del informe base. Las hojas auxiliares quedan en el libro sin una rutina de recálculo.
- **`CONTROL Y REVISION`**, creada o reemplazada en la copia. Contiene fecha y rutas de los archivos, recuentos, registros solo en informe con vínculos, duplicados, coincidencias ambiguas, derivaciones sin equivalencia, fichas no interpretables, traslados, altas y coincidencias ortográficas aceptadas. Incluye reglas aplicadas y detalle FAE. Hay una categoría para errores de archivo con una limitación de detección descrita más adelante.
- **Salida de consola y ventana** con el nombre del producto y recuentos de nuevas filas, traslados y revisión. La hoja de control contiene identificadores de los registros revisados, como RUT y nombre.

El `LEEME.txt:19–22` anuncia también un TXT y presenta la hoja de cupos como requisito. La implementación realiza una única escritura final de Excel y toma el catálogo auxiliar de forma opcional. Referencias en `scripts/generar_informe_residencia.py:569–611`, `932–1134`, `1217–1226` y `1365–1388`.

### Funciones de `scripts/generar_informe_residencia.py` para normalizar datos

| Línea | Función | Qué recibe, hace y devuelve |
| ---: | --- | --- |
| 89 | `text` | Convierte un valor a texto recortado. Para `None` devuelve vacío. |
| 95 | `normalize` | Quita marcas de acento, usa mayúsculas, trata `_X000D_` como separador y compacta signos y espacios para el cotejo. |
| 103 | `normalize_name` | Elimina bloques completos entre paréntesis, incluidos anidamientos simples por iteración, y normaliza lo restante. Devuelve una clave de comparación. |
| 118 | `normalize_rut` | Conserva solo dígitos y `K`. |
| 122 | `usable_rut` | Exige al menos siete caracteres y algún dígito distinto de cero o una `K`. Devuelve vacío si falla. No verifica el dígito verificador. |
| 129 | `is_placeholder` | Comprueba si el valor normalizado está en la lista de marcadores de ausencia, incluidos vacío, guiones, `SIN DATOS` y `NO POSEE`. |
| 133 | `canonical_tribunal` | Expande `STA` y devuelve la primera localidad de la lista fija contenida en el texto. Si no hay localidad reconocida, devuelve el texto normalizado. |
| 141 | `canonical_header` | Convierte un encabezado del informe base en una clave semántica mediante coincidencias exactas o fragmentos. Devuelve `None` para encabezados ajenos al mapa. |
| 198 | `source_header_index` | Busca primero cada alias exacto y después devuelve la primera columna que contiene algún alias. Devuelve `-1` si no encuentra ninguno. |
| 210 | `get_value` | Devuelve la celda de un índice válido o `None` si falta o queda fuera de la fila. |
| 214 | `identity_key` | Une RUT utilizable, nombre normalizado y tribunal canónico. Devuelve vacío si falta algún componente. |
| 223 | `rut_name_key` | Une RUT utilizable y nombre normalizado cuando ambos existen. |
| 229 | `parse_date` | Acepta fechas y fechas con hora, seriales numéricos de 1 a 100000 sobre la base 1899-12-30 y texto día/mes/año o día-mes-año con año de dos o cuatro dígitos. Devuelve un `datetime` o `None`. |
| 250 | `parse_age` | Devuelve `None` para marcadores de ausencia, convierte números enteros y cadenas de uno a tres dígitos a enteros y retiene los demás valores numéricos o su texto. |
| 260 | `normalize_sex` | Convierte códigos y variantes reconocidas a `FEMENINO` o `MASCULINO`. Para otros valores devuelve su texto en mayúscula o vacío. |
| 269 | `normalize_nationality` | Conserva la parte antes de la primera barra en mayúsculas. Devuelve vacío para marcadores de ausencia. |
| 276 | `normalize_yes_no` | Convierte `S` y `SI` a `SI`, `N` y `NO` a `NO`. Lo demás queda vacío. |
| 285 | `normalize_curator` | Reconoce `PROGRAMA MI ABOGADO` y dos denominaciones que transforma en `NAD`. Devuelve vacío para marcadores y el texto de origen para otros casos. |

### Estructuras y métodos de registro

| Línea | Estructura o método | Qué almacena o devuelve |
| ---: | --- | --- |
| 297 | `SourceRecord` | Estado, fila, valores y campos de una fila del consolidado. |
| 316 | `SourceRecord.identity` | Clave del registro por RUT, nombre y tribunal. |
| 320 | `SourceRecord.rut_name` | Clave del registro por RUT y nombre para detectar duplicados. |
| 324 | `SourceRecord.is_fae` | Verdadero si la derivación normalizada tiene el prefijo `FAE ` seguido de texto. El valor literal `FAE` no cumple esta condición. |
| 327 | `SourceRecord.label` | Etiqueta de auditoría con estado, fila, RUT, nombre, tribunal y derivación del consolidado. |
| 336 | `ReportRecord` | Identificación interna, estado actual y de origen, fila de origen, datos semánticos, marcas de cotejo y fila de salida. |
| 350 | `ReportRecord.identity` | Clave triple desde los datos semánticos. |
| 357 | `ReportRecord.rut_name` | Clave doble desde los datos semánticos. Para este índice, `build_indexes` la construye directamente. |
| 362 | `ResidenceMeta` | Nombre, código, tipo, jurisdicción y ubicación de una residencia. |
| 371 | `SheetLayout` | Encabezados originales y su fila por estado. |
| 377 | `ResultStats` | Recuentos de fuentes y resultados, además de listas de casos para auditoría. |

### Funciones de descubrimiento, lectura y cotejo

| Línea | Función | Qué recibe, hace y devuelve |
| ---: | --- | --- |
| 398 | `find_sheet` | Busca una hoja por título normalizado en un libro. Devuelve la primera o `None`. |
| 406 | `locate_header_row` | Devuelve la primera fila entre las diez primeras que contiene todos los encabezados exigidos, por igualdad o por fragmento. Devuelve número de fila y valores, o `None`. |
| 420 | `is_report_workbook` | Comprueba si existen ambas hojas y si Espera tiene las tres columnas base de identificación. Devuelve un booleano. Convierte las excepciones en falso. |
| 437 | `is_consolidated_workbook` | Comprueba si existen ambas hojas y si Espera tiene los cinco encabezados del consolidado. Devuelve un booleano. Convierte las excepciones en falso. |
| 454 | `scan_folder` | Busca `.xlsx`, aplica filtros y devuelve candidatos por rol y una lista prevista para excepciones de clasificación. |
| 475 | `read_source_records` | Valida encabezados en ambas hojas del consolidado, localiza columnas obligatorias y adicionales y devuelve filas `SourceRecord`. Si nombre, RUT y RIT están vacíos, omite la fila. |
| 533 | `read_report_records` | Valida las dos hojas del informe, recoge su diseño y convierte filas en `ReportRecord` con campos semánticos. Omite filas con nombre, RUT y RIT vacíos. |
| 569 | `build_aux_map` | Construye el catálogo por nombre normalizado. El catálogo auxiliar aporta los primeros datos y las filas de Espera y Cumplimiento cubren claves ausentes. Cuando una residencia ya existe en el mapa, la lectura de las filas del informe no completa sus campos vacíos. |
| 614 | `build_tribunal_map` | Parte de abreviaturas fijas. Para cada localidad presente en el informe devuelve la variante de tribunal usada más veces. |
| 627 | `token_similarity` | Quita palabras frecuentes como `RESIDENCIA` y `DE` y calcula la proporción entre intersección y unión de conjuntos de palabras. Devuelve cero si algún conjunto queda vacío. |
| 636 | `resolve_residence` | Intenta igualdad de nombre, alias fijo y similitud con los umbrales 80 % y 20 puntos. Devuelve metadatos de una residencia o `None`. |
| 655 | `build_indexes` | Indexa filas del informe por identidad completa, tres combinaciones de dos campos y RUT o nombre por separado. Guarda todas las filas de cada clave. |
| 682 | `report_record_present_in_source` | Evalúa presencia del registro en el consolidado residencial. Usa RUT para un informe con RUT utilizable y nombre + tribunal en su ausencia. Devuelve un booleano. |
| 708 | `relaxed_candidates` | Devuelve la descripción y lista de la primera regla de coincidencia parcial con candidatos. Si ninguna aplica, devuelve texto y lista vacíos. |
| 725 | `approximate_name_candidate` | Devuelve candidato único y similitud si coinciden RUT y tribunal, hay igual número de palabras y la puntuación alcanza 95 %. Si no, devuelve `None` y cero o la similitud medida. |
| 753 | `format_report_candidate` | Formatea estado actual, fila original, RUT, nombre y tribunal para los detalles de revisión. |
| 760 | `apply_updates` | Modifica nacimiento, edad y ficha de la fila aceptada según reglas de interpretación. Suma fichas `NO POSEE` y anota valores de ficha no interpretables. |
| 777 | `apply_source_match` | Marca la fila como cotejada, aplica los cambios y ajusta estado y contador de traslado o contador de cotejo en la misma hoja. |
| 791 | `make_new_record` | Construye un `ReportRecord` nuevo con los datos fuente, los datos de residencia y el mapa de tribunales. Asigna orden de alta y actualiza los contadores de ficha cuando corresponde. |

### Funciones de escritura y arranque

| Línea | Función | Qué recibe, hace y devuelve |
| ---: | --- | --- |
| 847 | `copy_row_style` | Copia estilo, formato, alineación y protección de las celdas de una fila modelo, además de la altura si está definida. |
| 861 | `write_report_sheets` | Para cada hoja coloca primero registros que ya estaban allí en orden original. Después incorpora trasladados ordenados por fila de origen y altas en orden de incorporación. Sobrescribe valores, marca revisiones, vacía valores sobrantes y ajusta filtros y tablas existentes. |
| 902 | `_style_section_title` | Fusiona A–I en la fila indicada y aplica estilo a su título. |
| 911 | `_style_table_header` | Escribe y formatea encabezados de una tabla en la hoja de control. |
| 922 | `_write_detail_rows` | Escribe categoría, acción y detalle para cada incidencia. Devuelve la siguiente fila libre. |
| 932 | `write_control_sheet` | Reemplaza la hoja de control en la copia y escribe metadatos, resumen, revisión manual, detalles de altas y traslados, reglas y exclusiones. Añade vínculos a filas cuando corresponde. |
| 1138 | `compare_and_generate` | Copia el informe, abre ambos libros, aplica el cotejo y las reglas de presencia, escribe las hojas, guarda el producto y devuelve `ResultStats`. |
| 1230 | `choose_folder` | Abre el diálogo nativo de carpetas y devuelve la ruta seleccionada o `None`. |
| 1245 | `choose_candidate` | Si hay un único candidato lo devuelve. Si hay cero o varios, abre el selector, valida el archivo manual o devuelve `None` al cancelar. |
| 1280 | `confirm_inputs` | Muestra las rutas del informe y consolidado y devuelve la confirmación. |
| 1298 | `show_message` | Muestra un diálogo de información o error con el texto indicado. |
| 1311 | `parse_arguments` | Declara las cuatro opciones de ruta y la bandera de ejecución sin interfaz. Devuelve los argumentos interpretados. |
| 1321 | `main` | Resuelve entradas y salida, llama al cotejo, calcula el recuento de revisión y muestra el resumen. Devuelve `0` si termina o se cancela. El bloque de la línea 1392 informa excepciones e indica error con código `1`. |

`EJECUTAR.bat` da preferencia a `py -3`, comprueba `openpyxl` y llama al script sin pasar argumentos. `INSTALAR_DEPENDENCIAS.bat` invoca `pip install` sobre su `requirements.txt`. Referencias en `EJECUTAR.bat:8–53` e `INSTALAR_DEPENDENCIAS.bat:6–33`.

### Límites que afectan al resultado

| Hallazgo por lectura estática | Consecuencia y referencia |
| --- | --- |
| **La detección inicial es más permisiva que la lectura.** | Ambos identificadores requieren las dos hojas, pero solo revisan los encabezados de Espera. En el informe, el identificador tampoco revisa el encabezado de residencia. Un archivo puede aparecer como candidato y fallar después. Los identificadores convierten excepciones de lectura en `False`, por lo que un libro ilegible normalmente se descarta sin llegar a `invalid_files`. `generar_informe_residencia.py:420–472`, `475–549`. |
| **La copia se crea antes de validar y la ruta explícita carece de controles de colisión.** | Si el análisis falla después de copiar, puede quedar un Excel con nombre de resultado cuyo contenido es el del informe base. `--salida` puede reemplazar un archivo existente, incluso el consolidado si se le asigna esa ruta. El nombre automático usa precisión de segundos y tampoco se comprueba si ya existe. `generar_informe_residencia.py:1138–1145`, `1217–1224`, `1365–1369`. |
| **Las columnas sin mapeo se escriben vacías.** | La reescritura puede borrar contenido de columnas adicionales en Espera y Cumplimiento. El código reutiliza estilos por posición en filas existentes y solo copia una fila modelo al ampliar la hoja. Con `data_only=False`, toma la fórmula de un campo mapeado y la reescribe sin ajustar sus referencias al mover la fila. Tampoco hay una rutina para reasociar comentarios preexistentes a los registros reordenados. `generar_informe_residencia.py:533–566`, `847–899`, `1138–1141`. |
| **La identidad es una aproximación de negocio.** | Los tribunales que contienen la misma localidad conocida comparten clave. RUT, nombre y tribunal son necesarios para la coincidencia exacta, pero no existe un control equivalente antes de un alta sin candidatos. Una fila con datos incompletos puede entrar si se resuelve su derivación. RIT identifica la causa en el Excel, pero queda fuera de la clave de cotejo. `generar_informe_residencia.py:118–138`, `214–226`, `505–529`, `1167–1201`. |
| **El índice del cotejo se construye una vez.** | Las altas no se incorporan a ese índice en la misma ejecución. El cotejo aproximado comprueba si la fila del informe ya fue utilizada. El exacto puede volver a aplicar cambios si esa misma fila se aceptó antes por similitud. Los resultados de ciertos casos de conflicto pueden depender del orden de las filas fuente. `generar_informe_residencia.py:1151–1201`. |
| **Presencia y actualización tienen criterios distintos.** | Un RUT hallado en el consolidado puede impedir la marca `SOLO EN INFORME` aunque nombre o tribunal difieran. Para aprobar una actualización el código exige el cotejo de los tres campos o la regla ortográfica. El resaltado se reserva para filas sin presencia residencial según el criterio más amplio. `generar_informe_residencia.py:682–705`, `1167–1215`. |
| **Las conversiones son acotadas.** | Una fecha escrita como texto `AAAA-MM-DD` queda fuera de los formatos aceptados. Una ficha no interpretable pasa a `NO POSEE`. Una edad textual que no sea un marcador de ausencia puede sustituir la existente sin comprobar su rango ni consistencia con el nacimiento. `generar_informe_residencia.py:229–257`, `760–774`. |

## Cómo se conectan las dos herramientas

1. **Exportaciones META4 → consolidado.** El primer programa entrega `Registros consolidados.xlsx` con los encabezados de Espera y Cumplimiento que el comparador reconoce. También admite un consolidado equivalente de otro origen si cumple el mismo esquema de lectura.
2. **Consolidado + informe base → informe actualizado.** El segundo programa vuelve a detectar duplicados directamente en las dos hojas de datos. Ignora la tercera hoja `Duplicados`. Además de quitar anotaciones entre paréntesis en los nombres, exige la longitud y composición mínimas de un RUT utilizable. Por esas diferencias, la hoja `Duplicados` y el control del comparador pueden listar casos distintos.
3. **La búsqueda recursiva afecta a ambos.** Si hay varios consolidados numerados, todos pueden competir como candidatos del comparador. Si el informe base o uno actualizado queda en el árbol explorado por el consolidador, este puede tratarlo como otra exportación e impedir una nueva consolidación si su estructura no cumple.

Referencias en `consolidar_excels.py:22–69`, `327–350`, `371–408`, `518–544` y `scripts/generar_informe_residencia.py:103–126`, `437–530`, `1155–1165`, `1336–1356`.

## Alcance de la verificación

- Inspección estática de los tres archivos fuente Python, los cuatro BAT únicos, los dos manuales y los dos archivos de dependencias. El inventario de sintaxis comprende **96 definiciones de funciones o métodos y 7 clases**. Las tablas recogen todas las definiciones con nombre, incluidas las funciones internas y las propiedades. Los callbacks anónimos se leen dentro de su función contenedora.
- En el inventario, las rutas parten de la raíz del ZIP. Los números de línea corresponden al texto original de cada archivo. El SHA-256 del ZIP revisado es `0f9c61e12065ec23d342cb3d7f65a8b53388b04d894e9c5f57b68c215fab562d`.
- La revisión usó el código como texto y comprobó sus definiciones con el analizador de sintaxis de Python. El ZIP y sus herramientas quedaron intactos. La revisión se hizo sin importar o ejecutar sus scripts, lanzar los BAT, instalar dependencias, abrir la interfaz ni procesar datos reales. El análisis de los instaladores muestra que invocarían `pip`, con cambios en el entorno y posible descarga de paquetes.
- Quedan por verificar con archivos representativos el comportamiento de la interfaz y de las dependencias instaladas, la lectura efectiva de las exportaciones reales, la exactitud del cotejo respecto a las reglas de negocio y la conservación de fórmulas, formatos, vínculos y objetos de Excel. La correspondencia de los dos archivos de caché con el fuente tampoco se evaluó. Las salidas y los casos límite del informe se deducen de las instrucciones del código.
