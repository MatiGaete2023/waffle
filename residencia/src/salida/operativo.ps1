#Requires -Version 5.1
<#
  Aplica con Excel de escritorio un plan JSON sobre una COPIA de la planilla (nunca sobre el original):
  inserta filas, traslada (con formato y notas), escribe las celdas autorizadas, elimina las filas salientes,
  repone los resaltados propios como formato condicional y deja solo las dos hojas operativas.
#>
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$Plan = $env:RESIDENCIA_PLAN
$Cancelar = $env:RESIDENCIA_CANCELAR
$reloj = [Diagnostics.Stopwatch]::StartNew()
$p = Get-Content -LiteralPath $Plan -Raw -Encoding UTF8 | ConvertFrom-Json

function Test-Cancelacion { if (Test-Path -LiteralPath $Cancelar) { throw 'CANCELADO' } }
# La asignacion directa a Value2 por COM reutiliza el tipo anterior en PowerShell 5.1; InvokeMember lo conserva.
function Set-Celda($celda, $valor) {
  [void]$celda.GetType().InvokeMember('Value2', [Reflection.BindingFlags]::SetProperty, $null, $celda, [object[]]@($valor))
}
function Get-Notas($libro) {
  $n = 0
  foreach ($nombre in $p.hojas) { $n += $libro.Worksheets.Item([string]$nombre).Comments.Count }
  return $n
}

$xl = $null; $libro = $null
try {
  $xl = New-Object -ComObject Excel.Application
  $xl.Visible = $false
  $xl.DisplayAlerts = $false
  $xl.ScreenUpdating = $false
  $xl.EnableEvents = $false
  $xl.AskToUpdateLinks = $false
  $xl.AutomationSecurity = 3
  $libro = $xl.Workbooks.Open([string]$p.copia, 0, $false)
  if ($libro.ReadOnly) { throw 'La copia se abrio en solo lectura.' }
  try { $xl.Calculation = -4135 } catch {}
  $hoja = @{}
  $filtros = @{}
  foreach ($nombre in $p.hojas) {
    $h = $libro.Worksheets.Item([string]$nombre)
    if ($h.ProtectContents) { throw "La hoja $nombre esta protegida; quita la proteccion en la base." }
    if ($h.ListObjects.Count -gt 0) { throw "La hoja $nombre contiene una tabla de Excel; conviertela en rango en la base (las filas nuevas quedarian fuera)." }
    if ($h.FilterMode) { $h.ShowAllData() }
    $filtros[[string]$nombre] = [bool]$h.AutoFilterMode
    if ($h.AutoFilterMode) { $h.AutoFilterMode = $false }
    # Formulas que dependan de hojas que no van en el operativo quedarian rotas.
    $formulas = $null
    try { $formulas = $h.UsedRange.SpecialCells(-4123) } catch {}
    if ($formulas) {
      foreach ($celda in $formulas.Cells) {
        if ([string]$celda.Formula -match '!') { throw "La celda $($celda.Address($false, $false)) de $nombre tiene una formula hacia otra hoja." }
      }
    }
    # Retira solo los resaltados puestos por esta aplicacion.
    $condiciones = $h.Cells.FormatConditions
    for ($i = $condiciones.Count; $i -ge 1; $i--) {
      $formula = ''
      try { $formula = [string]$condiciones.Item($i).Formula1 } catch {}
      if ($formula -like '*residencia:*') { $condiciones.Item($i).Delete() }
    }
    $hoja[[string]$nombre] = $h
  }
  $notasAntes = Get-Notas $libro
  Test-Cancelacion

  # 1. Filas nuevas al final de los registros (lo que haya debajo se desplaza).
  foreach ($x in $p.insertar) {
    $h = $hoja[[string]$x.hoja]
    $desde = [int]$x.despues_de + 1
    [void]$h.Rows.Item("$($desde):$($desde + [int]$x.cantidad - 1)").Insert()
  }
  # 2. Altas: formato de una fila existente, sin sus valores ni sus notas.
  foreach ($x in $p.altas) {
    $h = $hoja[[string]$x.hoja]
    if ($x.modelo) {
      [void]$h.Rows.Item([int]$x.modelo).Copy($h.Rows.Item([int]$x.fila))
      [void]$h.Rows.Item([int]$x.fila).ClearContents()
      [void]$h.Rows.Item([int]$x.fila).ClearComments()
    }
  }
  # 3. Traslados por bloques de columnas; Range.Copy lleva valor, formato y nota.
  foreach ($x in $p.copiar) {
    Test-Cancelacion
    $de = $hoja[[string]$x.de_hoja]; $a = $hoja[[string]$x.a_hoja]
    foreach ($b in $x.bloques) {
      $rango = $de.Range($de.Cells.Item([int]$x.de_fila, [int]$b.desde), $de.Cells.Item([int]$x.de_fila, [int]$b.hasta))
      [void]$rango.Copy($a.Cells.Item([int]$x.a_fila, [int]$b.destino))
    }
    $a.Rows.Item([int]$x.a_fila).RowHeight = $de.Rows.Item([int]$x.de_fila).RowHeight
  }
  # 4. Celdas autorizadas.
  $n = 0
  foreach ($x in $p.celdas) {
    if ((++$n % 50) -eq 0) { Test-Cancelacion }
    $celda = $hoja[[string]$x.hoja].Cells.Item([int]$x.fila, [int]$x.col)
    if ($x.formato_solamente -and $celda.HasFormula) { continue }
    $formato = [string]$celda.NumberFormat
    switch ([string]$x.t) {
      'fecha' {
        $celda.NumberFormat = 'dd-mm-yyyy'
        $serial = [double]$x.v
        if ($libro.Date1904) { $serial -= 1462 }
        elseif ($serial -lt 61) { $serial -= 1 }
        Set-Celda $celda $serial
      }
      'numero' {
        if ($formato -eq '@') { $celda.NumberFormat = '0' }
        Set-Celda $celda ([double]$x.v)
      }
      'texto' {
        # Identificadores y textos que Excel podria convertir se guardan como texto.
        if ([string]$x.v -match '^[=+\-@]|^[\d\s.,/:-]+[kK]?$') { $celda.NumberFormat = '@' }
        Set-Celda $celda ([string]$x.v)
      }
      default { [void]$celda.ClearContents() }
    }
  }
  # 5. Filas trasladadas fuera de su hoja, de abajo hacia arriba.
  foreach ($x in $p.borrar) {
    Test-Cancelacion
    foreach ($f in $x.filas) { [void]$hoja[[string]$x.hoja].Rows.Item([int]$f).Delete() }
  }
  # 6. Resaltados como formato condicional identificable: no alteran el formato base.
  foreach ($x in $p.colores) {
    $h = $hoja[[string]$x.hoja]
    $rango = $h.Range($h.Cells.Item([int]$x.fila, 1), $h.Cells.Item([int]$x.fila, [int]$x.columnas))
    $color = if ([string]$x.color -eq 'orden') { 13421823 } else { 10092543 }
    $regla = $rango.FormatConditions.Add(2, 0, "=N(""residencia:$($x.color)"")=0")
    $regla.SetFirstPriority()
    $regla.Interior.Color = $color
    $regla.StopIfTrue = $true
  }
  # Las fechas se ven siempre DD-MM-AAAA, tambien las que viajaron con el formato de otra hoja.
  foreach ($x in $p.formato_fechas) {
    $h = $hoja[[string]$x.hoja]
    [void]($h.Range($h.Cells.Item([int]$x.desde, [int]$x.col), $h.Cells.Item([int]$x.hasta, [int]$x.col)).NumberFormat = 'dd-mm-yyyy')
  }
  foreach ($x in $p.filtros) {
    if ($filtros[[string]$x.hoja]) {
      $h = $hoja[[string]$x.hoja]
      [void]$h.Range($h.Cells.Item([int]$x.encabezado, 1), $h.Cells.Item([int]$x.ultima, [int]$x.columnas)).AutoFilter()
    }
  }
  # 7. Solo las dos hojas operativas, Cumplimiento primero.
  for ($i = $libro.Worksheets.Count; $i -ge 1; $i--) {
    $h = $libro.Worksheets.Item($i)
    if (-not $hoja.ContainsKey($h.Name)) { $h.Visible = -1; [void]$h.Delete() }
  }
  # Hoja de resumen del informe (la misma del control, sin la huella del propio informe).
  $conResumen = [bool]$p.resumen
  if ($conResumen) {
    $r = $libro.Worksheets.Add([Type]::Missing, $libro.Worksheets.Item($libro.Worksheets.Count))
    $r.Name = 'Resumen'
    $r.Cells.NumberFormat = '@'
    $n = @($p.resumen).Count
    $datos = New-Object 'object[,]' $n, 2
    for ($i = 0; $i -lt $n; $i++) { $datos[$i, 0] = [string]$p.resumen[$i][0]; $datos[$i, 1] = [string]$p.resumen[$i][1] }
    $r.Range($r.Cells.Item(1, 1), $r.Cells.Item($n, 2)).Value2 = $datos
    $r.Rows.Item(1).Font.Bold = $true
    $r.Columns.Item(1).ColumnWidth = 44
    $r.Columns.Item(2).ColumnWidth = 120
    $r.Range($r.Cells.Item(1, 1), $r.Cells.Item($n, 2)).WrapText = $true
    $r.Range($r.Cells.Item(1, 1), $r.Cells.Item($n, 2)).VerticalAlignment = -4160
  }
  $primera = $libro.Worksheets.Item([string]$p.hojas[0])
  if ($primera.Index -ne 1) { [void]$primera.Move($libro.Worksheets.Item(1)) }
  [void]$primera.Activate()
  try { $xl.Calculation = -4105 } catch {}
  Test-Cancelacion
  $libro.Save()
  $libro.Close($false); $libro = $null

  # 8. Reapertura: hojas y notas tal como las ve Excel.
  $libro = $xl.Workbooks.Open([string]$p.copia, 0, $true)
  $esperadas = 2 + [int][bool]$p.resumen
  if ($libro.Worksheets.Count -ne $esperadas) { throw "El operativo no quedo con $esperadas hojas." }
  if ($p.resumen -and $libro.Worksheets.Item(3).Name -cne 'Resumen') { throw 'Falta la hoja Resumen.' }
  for ($i = 0; $i -lt 2; $i++) {
    if ($libro.Worksheets.Item($i + 1).Name -cne [string]$p.hojas[$i]) { throw 'El orden de las hojas operativas no es el esperado.' }
  }
  $notasDespues = Get-Notas $libro
  if ($notasDespues -ne $notasAntes) { throw "El numero de notas cambio de $notasAntes a $notasDespues." }
  $version = [string]$xl.Version
  $libro.Close($false); $libro = $null
  "RESULTADO notas=$notasDespues excel=$version segundos=$([math]::Round($reloj.Elapsed.TotalSeconds, 1))"
}
catch {
  [Console]::Error.WriteLine("Excel no pudo completar: $($_.Exception.Message)")
  exit 1
}
finally {
  if ($libro) { try { $libro.Close($false) } catch {} }
  if ($xl) { try { $xl.Quit() } catch {}; [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($xl) }
  Remove-Variable xl, libro, hoja, h, a, de, rango, celda, regla, condiciones, formulas, primera -ErrorAction SilentlyContinue
  [GC]::Collect(); [GC]::WaitForPendingFinalizers(); [GC]::Collect()
}
