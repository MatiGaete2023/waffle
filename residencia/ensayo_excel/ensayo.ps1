#Requires -Version 5.1
<#
  T02 - Ensayo de Excel (docs/residencia/Plan_ejecucion_Informe_Residencia.md).
  Sobre una copia de la plantilla ficticia: agrega un alta con fecha en ESPERA, traslada la fila con nota y
  justificacion de ESPERA a CUMPLIMIENTO, marca Q y colorea esas filas, y separa las hojas auxiliares en el control.
  No es el adaptador definitivo: los pasos estan fijos a la plantilla de ensayo.
#>
param(
  [Parameter(Mandatory = $true)][string]$Plantilla,
  [Parameter(Mandatory = $true)][string]$Destino
)
$ErrorActionPreference = 'Stop'
$reloj = [Diagnostics.Stopwatch]::StartNew()
$etapas = [ordered]@{}
function Add-Etapa($nombre) { $etapas[$nombre] = [math]::Round($reloj.Elapsed.TotalSeconds, 2) }
$Plantilla = (Resolve-Path -LiteralPath $Plantilla).Path
$Destino = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Destino)
if (Test-Path -LiteralPath $Destino) { Write-Error "El destino ya existe; no se sobrescribe: $Destino" }
$padre = Split-Path -Parent $Destino
[void](New-Item -ItemType Directory -Force -Path $padre)
# Se trabaja en una carpeta hermana y se publica con un solo cambio de nombre.
$temporal = Join-Path $padre ("~residencia-" + [guid]::NewGuid().ToString('N'))
[void](New-Item -ItemType Directory -Path $temporal)

$xlUp = -4162; $xlToLeft = -4159; $xlOpenXml = 51
$rojoClaro = 13421823   # RGB(255,204,204) en orden BGR de Excel
$auxiliares = @('NNA con Orden de Busqueda', 'RES-CUPOS-M.EDAD-EMB. PEND')

# La asignacion directa a Value2 por COM reutiliza el tipo de la asignacion anterior en PowerShell 5.1
# (falla "System.Double a System.String"); InvokeMember conserva el tipo de cada valor.
function Set-Celda($celda, $valor) {
  [void]$celda.GetType().InvokeMember('Value2', [Reflection.BindingFlags]::SetProperty, $null, $celda, [object[]]@($valor))
}
function Get-Columnas($hoja) {
  $mapa = [ordered]@{}
  $ultima = $hoja.Cells.Item(1, $hoja.Columns.Count).End($xlToLeft).Column
  for ($c = 1; $c -le $ultima; $c++) {
    $t = [string]$hoja.Cells.Item(1, $c).Value2
    if ($mapa.Contains($t)) { throw "Encabezado repetido en $($hoja.Name): $t" }
    $mapa[$t] = $c
  }
  return $mapa
}
function Get-UltimaFila($hoja, $columna) { return $hoja.Cells.Item($hoja.Rows.Count, $columna).End($xlUp).Row }
function Find-Fila($hoja, $columnas, $ficha) {
  $halladas = @()
  for ($r = 2; $r -le (Get-UltimaFila $hoja $columnas['FICHA']); $r++) {
    if ([string]$hoja.Cells.Item($r, $columnas['FICHA']).Value2 -eq $ficha) { $halladas += $r }
  }
  if ($halladas.Count -ne 1) { throw "Se esperaba una fila con $ficha en $($hoja.Name); hay $($halladas.Count)." }
  return $halladas[0]
}
function Write-Tabla($hoja, $filas) {
  $hoja.Cells.NumberFormat = '@'
  for ($r = 0; $r -lt $filas.Count; $r++) {
    for ($c = 0; $c -lt $filas[$r].Count; $c++) { Set-Celda $hoja.Cells.Item($r + 1, $c + 1) ([string]$filas[$r][$c]) }
  }
  $hoja.Rows.Item(1).Font.Bold = $true
  [void]$hoja.UsedRange.Columns.AutoFit()
}

$xl = $null; $libro = $null; $control = $null; $publicado = $false
try {
  $copia = Join-Path $temporal 'Operativo.xlsx'
  Copy-Item -LiteralPath $Plantilla -Destination $copia
  $xl = New-Object -ComObject Excel.Application
  $xl.Visible = $false
  $xl.DisplayAlerts = $false
  $xl.ScreenUpdating = $false
  $xl.AutomationSecurity = 3
  $libro = $xl.Workbooks.Open($copia, 0, $false)
  $cumplimiento = $libro.Worksheets.Item('CUMPLIMIENTO')
  $espera = $libro.Worksheets.Item('ESPERA')
  $colC = Get-Columnas $cumplimiento
  $colE = Get-Columnas $espera

  Add-Etapa 'abrir'
  # 1. Alta en ESPERA: formato de una fila existente, sin sus valores ni su nota.
  $modelo = Find-Fila $espera $colE 'FICHA-ingreso-A1'
  $alta = (Get-UltimaFila $espera $colE['FICHA']) + 1
  [void]$espera.Rows.Item($modelo).Copy($espera.Rows.Item($alta))
  [void]$espera.Rows.Item($alta).ClearContents()
  [void]$espera.Rows.Item($alta).ClearComments()
  $datos = [ordered]@{
    'JURISDICCIÓN' = 'CONCEPCION'; 'NOMBRE RESIDENCIA' = 'RESIDENCIA FICTICIA DOS'; 'CÓDIGO MEJOR NIÑEZ' = '000002'
    'NOMBRE NNA' = 'Persona Ficticia C'; 'RUT NNA' = '33333333-4'; 'RIT CAUSA' = 'P-2-2026'; 'FICHA' = 'FICHA-ALTA'
    'TRIBUNAL COMPETENTE' = 'Juzgado Ficticio'
  }
  foreach ($titulo in $datos.Keys) { Set-Celda $espera.Cells.Item($alta, $colE[$titulo]) $datos[$titulo] }
  Set-Celda $espera.Cells.Item($alta, $colE['FECHA NACIMIENTO']) ([datetime]'2013-07-04').ToOADate()
  Set-Celda $espera.Cells.Item($alta, $colE['EDAD']) 13

  Add-Etapa 'alta'
  # 2. Traslado ESPERA -> CUMPLIMIENTO por encabezado. Range.Copy lleva valor, formato y nota.
  $origen = Find-Fila $espera $colE 'FICHA-ingreso-A1'
  $llegada = (Get-UltimaFila $cumplimiento $colC['FICHA']) + 1
  # Cada llamada a Copy cuesta cerca de dos segundos: se copian bloques de columnas contiguas en ambas hojas.
  $bloques = @()
  foreach ($titulo in $colC.Keys) {
    if (-not $colE.Contains($titulo)) { throw "Sin columna de origen para $titulo" }
    $de = $colE[$titulo]; $a = $colC[$titulo]
    $previo = if ($bloques.Count) { $bloques[-1] } else { $null }
    if ($previo -and $de -eq $previo.hasta + 1 -and $a -eq $previo.destino + $previo.hasta - $previo.desde + 1) { $previo.hasta = $de }
    else { $bloques += , @{ desde = $de; hasta = $de; destino = $a } }
  }
  foreach ($b in $bloques) {
    $rango = $espera.Range($espera.Cells.Item($origen, $b.desde), $espera.Cells.Item($origen, $b.hasta))
    [void]$rango.Copy($cumplimiento.Cells.Item($llegada, $b.destino))
  }
  $cumplimiento.Rows.Item($llegada).RowHeight = $espera.Rows.Item($origen).RowHeight
  $sinDestino = @(, @('FICHA', 'HOJA ORIGEN', 'FILA ORIGEN', 'COLUMNA', 'VALOR'))
  foreach ($titulo in $colE.Keys) {
    if ($colC.Contains($titulo)) { continue }
    $valor = [string]$espera.Cells.Item($origen, $colE[$titulo]).Value2
    if ($valor -ne '') { $sinDestino += , @('FICHA-ingreso-A1', 'ESPERA', "$origen", $titulo, $valor) }
  }
  [void]$espera.Rows.Item($origen).Delete()

  Add-Etapa 'traslado'
  # 3. Orden de busqueda: Q = SI y relleno en toda la fila de datos.
  $coloreadas = @()
  foreach ($ficha in @('FICHA-ingreso-A2', 'FICHA-ingreso-A1')) {
    $r = Find-Fila $cumplimiento $colC $ficha
    Set-Celda $cumplimiento.Cells.Item($r, $colC['ORDEN DE BÚSQUEDA']) 'SI'
    $cumplimiento.Range($cumplimiento.Cells.Item($r, 1), $cumplimiento.Cells.Item($r, $colC.Count)).Interior.Color = $rojoClaro
    $coloreadas += "CUMPLIMIENTO!$r"
  }

  # 4. Renumerar por hoja.
  foreach ($par in @(@($cumplimiento, $colC), @($espera, $colE))) {
    $hoja = $par[0]; $col = $par[1]
    for ($r = 2; $r -le (Get-UltimaFila $hoja $col['FICHA']); $r++) { Set-Celda $hoja.Cells.Item($r, $col['N°']) ($r - 1) }
  }

  Add-Etapa 'color_y_numeracion'
  # 5. Control: cambios, campos sin destino y copia de las hojas auxiliares.
  $control = $xl.Workbooks.Add()
  while ($control.Worksheets.Count -gt 1) { $control.Worksheets.Item($control.Worksheets.Count).Delete() }
  $cambios = $control.Worksheets.Item(1)
  $cambios.Name = 'Cambios'
  $filaAlta = Find-Fila $espera $colE 'FICHA-ALTA'
  $filaA1 = Find-Fila $cumplimiento $colC 'FICHA-ingreso-A1'
  Write-Tabla $cambios @(
    @('FICHA', 'ACCIÓN', 'ORIGEN', 'DESTINO'),
    @('FICHA-ALTA', 'ALTA', '', "ESPERA!$filaAlta"),
    @('FICHA-ingreso-A1', 'TRASLADO', "ESPERA!$origen", "CUMPLIMIENTO!$filaA1"),
    @('FICHA-ingreso-A1', 'Q=SI', '', "CUMPLIMIENTO!$filaA1"),
    @('FICHA-ingreso-A2', 'Q=SI', '', "CUMPLIMIENTO!$(Find-Fila $cumplimiento $colC 'FICHA-ingreso-A2')")
  )
  $campos = $control.Worksheets.Add([Type]::Missing, $cambios)
  $campos.Name = 'Campos sin destino'
  Write-Tabla $campos $sinDestino
  foreach ($nombre in $auxiliares) {
    $ultima = $control.Worksheets.Item($control.Worksheets.Count)
    [void]$libro.Worksheets.Item($nombre).Copy([Type]::Missing, $ultima)
    # Worksheet.Copy puede recortar celdas largas: se reescriben las que difieran.
    $de = $libro.Worksheets.Item($nombre).UsedRange
    $a = $control.Worksheets.Item($nombre)
    foreach ($celda in $de.Cells) {
      $copiada = $a.Cells.Item($celda.Row, $celda.Column)
      if ([string]$copiada.Value2 -cne [string]$celda.Value2) { Set-Celda $copiada $celda.Value2 }
    }
  }
  foreach ($nombre in $auxiliares) { $libro.Worksheets.Item($nombre).Delete() }

  [void]$cumplimiento.Activate()
  $libro.Save()
  $control.SaveAs((Join-Path $temporal 'Control.xlsx'), $xlOpenXml)
  $libro.Close($false); $libro = $null
  $control.Close($false); $control = $null

  Add-Etapa 'control_y_guardado'
  # 6. Reapertura de ambos libros y comprobacion dentro de Excel (las notas se leen como Excel las ve).
  $libro = $xl.Workbooks.Open($copia, 0, $true)
  $control = $xl.Workbooks.Open((Join-Path $temporal 'Control.xlsx'), 0, $true)
  if ($libro.Worksheets.Count -ne 2) { throw 'El operativo no quedo con dos hojas.' }
  $c = $libro.Worksheets.Item('CUMPLIMIENTO')
  $notas = [ordered]@{}
  foreach ($nota in $c.Comments) { $notas[$nota.Parent.Address($false, $false)] = $nota.Text() }
  if ($notas['W2'] -notlike '*Nota ficticia de A2*' -or $notas['W4'] -notlike '*Nota ficticia de A1*') { throw 'Las notas no siguieron a su fila.' }
  if ($libro.Worksheets.Item('ESPERA').Comments.Count -ne 0) { throw 'ESPERA conserva notas ajenas.' }
  $segundosVerificado = [math]::Round($reloj.Elapsed.TotalSeconds, 2)
  Add-Etapa 'reapertura_y_notas'
  $visual = Join-Path $temporal 'revision_visual.pdf'
  $pdf = $true
  try {
    foreach ($hoja in $libro.Worksheets) {
      $hoja.PageSetup.Orientation = 2; $hoja.PageSetup.Zoom = $false
      $hoja.PageSetup.FitToPagesWide = 1; $hoja.PageSetup.FitToPagesTall = $false
    }
    $libro.ExportAsFixedFormat(0, $visual)
  } catch { $pdf = $false }
  $version = [string]$xl.Version; $build = [string]$xl.Build
  $libro.Close($false); $libro = $null
  $control.Close($false); $control = $null

  $os = [Environment]::OSVersion.Version
  [ordered]@{
    windows          = "$((Get-CimInstance Win32_OperatingSystem).Caption) $os"
    powershell       = [string]$PSVersionTable.PSVersion
    excel_version    = $version
    excel_build      = $build
    segundos         = [math]::Round($reloj.Elapsed.TotalSeconds, 2)
    segundos_sin_pdf = $segundosVerificado
    etapas_acumuladas = $etapas
    filas_coloreadas = @($coloreadas | Sort-Object)
    notas            = $notas
    pdf_de_revision  = $pdf
    dependencias     = @('Windows PowerShell 5.1', 'Excel de escritorio (COM)')
  } | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath (Join-Path $temporal 'informe.json') -Encoding UTF8

  Move-Item -LiteralPath $temporal -Destination $Destino
  $publicado = $true
  'PUBLICADO'
}
finally {
  foreach ($w in @($libro, $control)) { if ($w) { try { $w.Close($false) } catch {} } }
  if ($xl) { try { $xl.Quit() } catch {}; [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($xl) }
  Remove-Variable xl, libro, control, cumplimiento, espera, cambios, campos, c, a, de, rango, ultima, hoja, celda, copiada, nota, par -ErrorAction SilentlyContinue
  [GC]::Collect(); [GC]::WaitForPendingFinalizers(); [GC]::Collect()
  # Solo se limpia el temporal propio de esta corrida.
  if (-not $publicado -and (Test-Path -LiteralPath $temporal)) { Remove-Item -LiteralPath $temporal -Recurse -Force -ErrorAction SilentlyContinue }
}
