#Requires -Version 5.1
<#
  Aplica con Excel de escritorio un plan JSON sobre una COPIA de la planilla (nunca sobre el original):
  inserta filas, traslada (con formato y notas), escribe las celdas autorizadas, elimina las filas salientes,
  repone los resaltados propios como formato condicional y deja las dos hojas operativas, ordenes y las
  hojas institucionales que viajan sin cambios (Migrantes, cupos y RESUMEN OB, con B a E recalculados).
#>
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$Plan = $env:RESIDENCIA_PLAN
$Cancelar = $env:RESIDENCIA_CANCELAR
$reloj = [Diagnostics.Stopwatch]::StartNew()
$p = Get-Content -LiteralPath $Plan -Raw -Encoding UTF8 | ConvertFrom-Json

function Test-Cancelacion { if (Test-Path -LiteralPath $Cancelar) { throw 'CANCELADO' } }
# La asignacion directa a Value2 por COM reutiliza el tipo anterior en PowerShell 5.1; InvokeMember lo conserva.
function Set-Celda($celda, $valor) {
  [void]$celda.GetType().InvokeMember('Value2', [Reflection.BindingFlags]::SetProperty, $null, $celda, [object[]]@($valor))
}
function Set-Dato($cel, $d) {
  switch ([string]$d.t) {
    'fecha' { $cel.NumberFormat = 'dd-mm-yyyy'; $s = [double]$d.v; if ($libro.Date1904) { $s -= 1462 } elseif ($s -lt 61) { $s -= 1 }; Set-Celda $cel $s }
    'numero' { if ([string]$cel.NumberFormat -eq '@') { $cel.NumberFormat = '0' }; Set-Celda $cel ([double]$d.v) }
    'texto' { if ([string]$d.v -match '^[=+\-@]|^[\d\s.,/:-]+[kK]?$') { $cel.NumberFormat = '@' }; Set-Celda $cel ([string]$d.v) }
    default { [void]$cel.ClearContents() }
  }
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
  $libro = $xl.Workbooks.Open([string]$p.origen, 0, $false)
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
        $sinTexto = ([string]$celda.Formula) -replace '"[^"]*"', ''
        if ($sinTexto -match '!') { throw "La celda $($celda.Address($false, $false)) de $nombre tiene una formula hacia otra hoja." }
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
  # Notas en columnas sin destino de filas trasladadas se descartan al eliminar la fila origen.
  foreach ($x in $p.copiar) {
    $de = $hoja[[string]$x.de_hoja]
    foreach ($cm in $de.Comments) {
      $cel = $cm.Parent
      if ($cel.Row -eq [int]$x.de_fila) {
        $copiada = $false
        foreach ($b in $x.bloques) {
          if ($cel.Column -ge [int]$b.desde -and $cel.Column -le [int]$b.hasta) { $copiada = $true; break }
        }
        if (-not $copiada) { $notasAntes-- }
      }
    }
  }
  foreach ($x in $p.eliminados_origen) {
    $hEl = $hoja[[string]$x.hoja]
    foreach ($cm in $hEl.Comments) { if ($cm.Parent.Row -eq [int]$x.fila) { $notasAntes-- } }
  }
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
    Set-Dato $celda $x
  }
  # 5. Filas trasladadas fuera de su hoja, de abajo hacia arriba.
  foreach ($x in $p.borrar) {
    Test-Cancelacion
    foreach ($f in $x.filas) { [void]$hoja[[string]$x.hoja].Rows.Item([int]$f).Delete() }
  }
  # Numeracion correlativa en bloque.
  foreach ($x in $p.numeracion) {
    $h = $hoja[[string]$x.hoja]
    $n = [int]$x.cantidad
    if ($n -gt 0) {
      $mat = New-Object 'object[,]' $n, 1
      for ($i = 0; $i -lt $n; $i++) { $mat[$i, 0] = [double]($i + 1) }
      $rango = $h.Range($h.Cells.Item([int]$x.desde, [int]$x.col), $h.Cells.Item([int]$x.desde + $n - 1, [int]$x.col))
      $rango.NumberFormat = '0'
      $rango.Value2 = $mat
    }
  }
  # Columna con la regla aplicada para alertas de color.
  foreach ($x in $p.columnas_alerta) {
    $h = $hoja[[string]$x.hoja]
    $col = [int]$x.col
    $enc = [int]$x.encabezado_fila
    $filasA = @($x.filas)
    if ($x.crear) {
      $h.Cells.Item($enc, $col - 1).Copy($h.Cells.Item($enc, $col))
      Set-Celda $h.Cells.Item($enc, $col) ([string]$x.titulo)
      if ($filasA.Count -gt 0) {
        $ultimaF = [int]$filasA[$filasA.Count - 1].fila
        $modelo = $h.Range($h.Cells.Item([int]$x.desde, $col - 1), $h.Cells.Item($ultimaF, $col - 1))
        $dest = $h.Range($h.Cells.Item([int]$x.desde, $col), $h.Cells.Item($ultimaF, $col))
        [void]$modelo.Copy($dest)
        [void]$dest.ClearContents()
        [void]$dest.ClearComments()
      }
      $h.Columns.Item($col).ColumnWidth = 44
      $h.Columns.Item($col).WrapText = $true
    }
    if ($filasA.Count -gt 0) {
      if ($x.contigua) {
        $n = $filasA.Count
        $mat = New-Object 'object[,]' $n, 1
        for ($i = 0; $i -lt $n; $i++) { $mat[$i, 0] = [string]$filasA[$i].texto }
        $rango = $h.Range($h.Cells.Item([int]$x.desde, $col), $h.Cells.Item([int]$x.desde + $n - 1, $col))
        $rango.NumberFormat = '@'
        $rango.Value2 = $mat
      } else {
        foreach ($fa in $filasA) {
          $cel = $h.Cells.Item([int]$fa.fila, $col)
          if ([string]$fa.texto -eq '') { [void]$cel.ClearContents() } else { $cel.NumberFormat = '@'; Set-Celda $cel ([string]$fa.texto) }
        }
      }
    }
  }
  # 6. Resaltados como formato condicional identificable: no alteran el formato base.
  foreach ($x in $p.colores) {
    $h = $hoja[[string]$x.hoja]
    $rango = $h.Range($h.Cells.Item([int]$x.desde, 1), $h.Cells.Item([int]$x.hasta, [int]$x.columnas))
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
  # 7. Solo las hojas operativas, ordenes (si existe), las institucionales conservadas y Resumen.
  $nombreOrdenes = if ($p.ordenes) { [string]$p.ordenes.nombre } else { '' }
  $conservar = @{}
  foreach ($nombre in @($p.conservar)) { if ($nombre) { $conservar[[string]$nombre] = $true } }
  for ($i = $libro.Worksheets.Count; $i -ge 1; $i--) {
    $h = $libro.Worksheets.Item($i)
    if (-not $hoja.ContainsKey($h.Name) -and $h.Name -cne $nombreOrdenes -and -not $conservar.ContainsKey($h.Name)) { $h.Visible = -1; [void]$h.Delete() }
  }
  $conservadas = 0
  for ($i = 1; $i -le $libro.Worksheets.Count; $i++) { if ($conservar.ContainsKey($libro.Worksheets.Item($i).Name)) { $conservadas++ } }
  # RESUMEN OB: B a E con los conteos de esta entrega; una celda con formula se respeta.
  if ($p.resumen_ob -and $conservar.ContainsKey([string]$p.resumen_ob.hoja)) {
    $hr = $libro.Worksheets.Item([string]$p.resumen_ob.hoja)
    $valoresOb = @($p.resumen_ob.valores)
    for ($ci = 0; $ci -lt $valoresOb.Count; $ci++) {
      $celdaOb = $hr.Cells.Item([int]$p.resumen_ob.fila, $ci + 2)
      if (-not $celdaOb.HasFormula) { Set-Celda $celdaOb ([double]$valoresOb[$ci]) }
    }
  }
  if ($p.ordenes) {
    $ho = $null
    for ($i = 1; $i -le $libro.Worksheets.Count; $i++) {
      if ($libro.Worksheets.Item($i).Name -ceq $nombreOrdenes) { $ho = $libro.Worksheets.Item($i); break }
    }
    if (-not $ho) {
      $ho = $libro.Worksheets.Add([Type]::Missing, $libro.Worksheets.Item($libro.Worksheets.Count))
      $ho.Name = $nombreOrdenes
    } else {
      $ho.Visible = -1
    }
    $filasO = @($p.ordenes.filas)
    $previasO = $ho.UsedRange.Row + $ho.UsedRange.Rows.Count - 1
    if ($filasO.Count -gt 0) {
      if ($previasO -ge 2 -and $filasO.Count -gt $previasO) {
        $modeloO = $ho.Rows.Item($previasO)
        for ($ri = $previasO + 1; $ri -le $filasO.Count; $ri++) {
          [void]$modeloO.Copy($ho.Rows.Item($ri))
          [void]$ho.Rows.Item($ri).ClearContents()
        }
      }
      for ($ri = 0; $ri -lt $filasO.Count; $ri++) {
        $filaO = @($filasO[$ri])
        for ($ci = 0; $ci -lt $filaO.Count; $ci++) { Set-Dato $ho.Cells.Item($ri + 1, $ci + 1) $filaO[$ci] }
      }
      if ($previasO -gt $filasO.Count) {
        [void]$ho.Rows.Item("$($filasO.Count + 1):$previasO").Delete()
      }
      if ($previasO -le 1) {
        $ho.Rows.Item(1).Font.Bold = $true
        $ho.UsedRange.Columns.ColumnWidth = 18
      }
    }
  }
  # Hoja de registros eliminados (ausentes en paquete/consolidado o sin SI en ordenes).
  $conEliminados = [bool]$p.eliminados
  if ($conEliminados) {
    $he = $libro.Worksheets.Add([Type]::Missing, $libro.Worksheets.Item($libro.Worksheets.Count))
    $he.Name = 'Registros Eliminados'
    $filasE = @($p.eliminados)
    for ($ri = 0; $ri -lt $filasE.Count; $ri++) {
      $filaE = @($filasE[$ri])
      for ($ci = 0; $ci -lt $filaE.Count; $ci++) { Set-Dato $he.Cells.Item($ri + 1, $ci + 1) $filaE[$ci] }
      if ($filaE.Count -gt 0 -and [string]$filaE[0].v -ceq 'HOJA ORIGEN') { $he.Rows.Item($ri + 1).Font.Bold = $true }
    }
    $he.UsedRange.Columns.ColumnWidth = 20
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
  # Hoja de duplicados (solo en perfil Revision interna; nunca en Envio institucional limpio).
  if ($p.incluir_duplicados) {
    $dup = $libro.Worksheets.Add([Type]::Missing, $libro.Worksheets.Item($libro.Worksheets.Count))
    $dup.Name = 'Duplicados'
    $dup.Cells.NumberFormat = '@'
    $encDup = @($p.duplicados_encabezados)
    for ($c = 0; $c -lt $encDup.Count; $c++) { $dup.Cells.Item(1, $c + 1) = [string]$encDup[$c] }
    $filasDup = @($p.duplicados)
    for ($ri = 0; $ri -lt $filasDup.Count; $ri++) {
      $filaDup = @($filasDup[$ri])
      for ($c = 0; $c -lt $filaDup.Count; $c++) { $dup.Cells.Item($ri + 2, $c + 1) = [string]$filaDup[$c] }
    }
    $dup.Rows.Item(1).Font.Bold = $true
    $dup.UsedRange.Columns.ColumnWidth = 20
    [void]$dup.Range($dup.Cells.Item(1, 1), $dup.Cells.Item([Math]::Max(1, $filasDup.Count + 1), $encDup.Count)).AutoFilter()
  }
  $primera = $libro.Worksheets.Item([string]$p.hojas[0])
  if ($primera.Index -ne 1) { [void]$primera.Move($libro.Worksheets.Item(1)) }
  $segunda = $libro.Worksheets.Item([string]$p.hojas[1])
  if ($segunda.Index -ne 2) { [void]$segunda.Move($libro.Worksheets.Item(2)) }
  if ($p.ordenes) {
    $tercera = $libro.Worksheets.Item($nombreOrdenes)
    if ($tercera.Index -ne 3) { [void]$tercera.Move($libro.Worksheets.Item(3)) }
  }
  [void]$primera.Activate()
  if (-not $p.incluir_regla_alerta) {
    foreach ($nombre in $p.hojas) { $h=$libro.Worksheets.Item([string]$nombre); for ($col=$h.UsedRange.Columns.Count; $col -ge 1; $col--) { if ([string]$h.Cells.Item(1,$col).Text -ceq 'REGLA ALERTA COLOR') { [void]$h.Columns.Item($col).Delete() } } }
  }
  try { $xl.Calculation = -4105 } catch {}
  Test-Cancelacion
  if ([bool]$p.origen_xls) { $libro.SaveAs([string]$p.copia, 51) } else { $libro.Save() }
  $libro.Close($false); $libro = $null

  # 8. Reapertura: hojas y notas tal como las ve Excel.
  $libro = $xl.Workbooks.Open([string]$p.copia, 0, $true)
  $conOrdenes = [int][bool]$p.ordenes
  $conElim = [int][bool]$p.eliminados
  $esperadas = 2 + $conOrdenes + $conservadas + $conElim + [int][bool]$p.resumen + [int][bool]$p.incluir_duplicados
  if ($libro.Worksheets.Count -ne $esperadas) { throw "El operativo no quedo con $esperadas hojas." }
  for ($i = 0; $i -lt 2; $i++) {
    if ($libro.Worksheets.Item($i + 1).Name -cne [string]$p.hojas[$i]) { throw 'El orden de las hojas operativas no es el esperado.' }
  }
  if ($p.ordenes -and $libro.Worksheets.Item(3).Name -cne $nombreOrdenes) { throw 'Falta la hoja de ordenes.' }
  if ($p.eliminados -and $libro.Worksheets.Item(3 + $conOrdenes + $conservadas).Name -cne 'Registros Eliminados') { throw 'Falta la hoja Registros Eliminados.' }
  if ($p.resumen -and $libro.Worksheets.Item(3 + $conOrdenes + $conservadas + $conElim).Name -cne 'Resumen') { throw 'Falta la hoja Resumen.' }
  if ($p.incluir_duplicados -and $libro.Worksheets.Item($esperadas).Name -cne 'Duplicados') { throw 'Falta la hoja Duplicados.' }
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
  foreach ($objeto in @($primera,$segunda,$tercera,$ho,$hr,$celdaOb,$he,$r,$dup,$h,$a,$de,$rango,$celda,$regla,$condiciones,$formulas,$used)) {
    if ($objeto -and [Runtime.InteropServices.Marshal]::IsComObject($objeto)) { try { [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($objeto) } catch {} }
  }
  if ($xl) { try { $xl.Quit() } catch {}; [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($xl) }
  Remove-Variable xl, libro, hoja, ho, he, r, dup, h, a, de, rango, celda, regla, condiciones, formulas, primera, segunda, tercera, used, objeto -ErrorAction SilentlyContinue
  [GC]::Collect(); [GC]::WaitForPendingFinalizers(); [GC]::Collect()
}
