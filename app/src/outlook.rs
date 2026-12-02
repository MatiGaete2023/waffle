//! Borradores en Outlook (`nurus.adapters.outlook.save_draft` de Flow Python): solo `Save()`, nunca se envía; el CC fijo
//! siempre va; se puede elegir la cuenta por su dirección o nombre exactos. Si Outlook falla antes de guardar, no se creó
//! nada; si falla después de intentar guardar, el borrador pudo existir y no se reintenta hasta que la persona lo revise.

use crate::config::CC_OBLIGATORIO;
use crate::productos::Borrador;
#[cfg(target_os = "windows")]
use crate::productos::{nueva_ruta_temporal, xlsx_libro};
#[cfg(target_os = "windows")]
use crate::util::safe_filename;
use serde_json::json;

/// Identidad del borrador que Outlook confirmó.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReciboOutlook {
    pub entry_id: String,
    pub store_id: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ErrorOutlook {
    /// Falló antes de guardar: no existe ningún borrador nuevo y se puede reintentar.
    NoGuardado(String),
    /// Pudo haberse guardado sin confirmación suficiente: revisar Borradores antes de repetir (`DraftSaveUncertain`).
    Incierto(String),
}

impl ErrorOutlook {
    pub fn mensaje(&self) -> &str {
        match self {
            ErrorOutlook::NoGuardado(m) | ErrorOutlook::Incierto(m) => m,
        }
    }
}

/// Script de Outlook clásico. Cada paso informa su avance por la salida estándar: `PREPARADO` justo antes de `Save()` y
/// `GUARDADO|<EntryID>|<StoreID>` solo si Outlook devolvió la identidad completa.
pub const TIMEOUT_COM: std::time::Duration = std::time::Duration::from_secs(90);
pub const SCRIPT: &str = r#"$ErrorActionPreference = 'Stop'
$d = Get-Content -Raw -Encoding UTF8 -LiteralPath $env:FLOW_BORRADOR | ConvertFrom-Json
$rcw = New-Object System.Collections.ArrayList
function Tomar($obj) { if ($null -ne $obj) { [void]$rcw.Add($obj) }; return ,$obj }
$m = $null
try {
  $o = Tomar (New-Object -ComObject Outlook.Application)
  $s = Tomar $o.Session
  $cuenta = ([string]$d.cuenta).Trim().ToLower()
  $acc = $null
  if ($cuenta) {
    $coinc = @()
    $cuentas = Tomar $s.Accounts
    for ($i = 1; $i -le $cuentas.Count; $i++) {
      $a = Tomar ($cuentas.Item($i))
      foreach ($v in @($a.SmtpAddress, $a.DisplayName)) {
        if ($v -and ([string]$v).Trim().ToLower() -eq $cuenta) { $coinc += $a; break }
      }
    }
    if ($coinc.Count -ne 1) { Write-Output 'NOCUENTA'; exit 3 }
    $acc = $coinc[0]
    $almacen = Tomar $acc.DeliveryStore
    $carpeta = Tomar ($almacen.GetDefaultFolder(16))
  } else {
    $carpeta = Tomar ($s.GetDefaultFolder(16))
  }
  $items = Tomar $carpeta.Items
  $m = Tomar ($items.Add('IPM.Note'))
  if ($acc) { $m.SendUsingAccount = $acc }
  $m.To = [string]$d.to
  $m.CC = [string]$d.cc
  $m.Subject = [string]$d.subject
  $m.BodyFormat = 2
  # Outlook inserta la firma de la cuenta al abrir el editor con el cuerpo vacío.
  $m.Display($false)
  $inspector = Tomar $m.GetInspector
  $documento = Tomar $inspector.WordEditor
  $inicio = Tomar ($documento.Range(0, 0))
  $salto = [string][char]13
  $cuerpo = ([string]$d.body) -replace '\r\n?|\n', $salto
  [void]$inicio.InsertBefore($cuerpo + $salto + $salto)
  $adjuntos = Tomar $m.Attachments
  foreach ($a in $d.attachments) { $adjunto = Tomar ($adjuntos.Add([string]$a)) }
  try { [void]$m.Recipients.ResolveAll() } catch {}
  Write-Output 'PREPARADO'
  $m.Save()
  $id = [string]$m.EntryID
  $store = Tomar $carpeta.Store
  $st = [string]$store.StoreID
  if (-not $id.Trim() -or -not $st.Trim()) { Write-Output 'SIN_IDENTIDAD'; exit 4 }
  Write-Output "GUARDADO|$id|$st"
} finally {
  # olDiscard evita un segundo guardado. No cerrar Outlook, que puede pertenecer al usuario.
  if ($m) { try { $m.Close(1) } catch {} }
  for ($i = $rcw.Count - 1; $i -ge 0; $i--) {
    try { if ([Runtime.InteropServices.Marshal]::IsComObject($rcw[$i])) { [void][Runtime.InteropServices.Marshal]::ReleaseComObject($rcw[$i]) } } catch {}
  }
  $rcw.Clear()
  [GC]::Collect(); [GC]::WaitForPendingFinalizers()
}
"#;

/// Script por lote: abre Outlook COM una sola vez y guarda N borradores secuencialmente con `Save()` (nunca envío).
/// Emite por cada índice `PREPARADO:<idx>` antes de `Save()`, `GUARDADO:<idx>|<EntryID>|<StoreID>` tras confirmar,
/// o `ERROR:<idx>|<detalle>` / `SIN_IDENTIDAD:<idx>` para mantener la misma garantía ante fallos inciertos.
pub const SCRIPT_LOTE: &str = r#"$ErrorActionPreference = 'Stop'
$lote = Get-Content -Raw -Encoding UTF8 -LiteralPath $env:FLOW_BORRADORES | ConvertFrom-Json
$rcw = New-Object System.Collections.ArrayList
function Tomar($obj) { if ($null -ne $obj) { [void]$rcw.Add($obj) }; return ,$obj }
try {
  $o = Tomar (New-Object -ComObject Outlook.Application)
  $s = Tomar $o.Session
  $cuenta = ([string]$lote.cuenta).Trim().ToLower()
  $acc = $null
  if ($cuenta) {
    $coinc = @()
    $cuentas = Tomar $s.Accounts
    for ($i = 1; $i -le $cuentas.Count; $i++) {
      $a = Tomar ($cuentas.Item($i))
      foreach ($v in @($a.SmtpAddress, $a.DisplayName)) {
        if ($v -and ([string]$v).Trim().ToLower() -eq $cuenta) { $coinc += $a; break }
      }
    }
    if ($coinc.Count -ne 1) { Write-Output 'NOCUENTA'; exit 3 }
    $acc = $coinc[0]
    $almacen = Tomar $acc.DeliveryStore
    $carpeta = Tomar ($almacen.GetDefaultFolder(16))
  } else {
    $carpeta = Tomar ($s.GetDefaultFolder(16))
  }
  $items = Tomar $carpeta.Items
  $store = Tomar $carpeta.Store
  $st = [string]$store.StoreID
  $salto = [string][char]13
  $lista = @($lote.borradores)
  for ($idx = 0; $idx -lt $lista.Count; $idx++) {
    $d = $lista[$idx]
    $m = $null
    $rcwItem = New-Object System.Collections.ArrayList
    function TomarItem($obj) { if ($null -ne $obj) { [void]$rcwItem.Add($obj) }; return ,$obj }
    try {
      $m = TomarItem ($items.Add('IPM.Note'))
      if ($acc) { $m.SendUsingAccount = $acc }
      $m.To = [string]$d.to
      $m.CC = [string]$d.cc
      $m.Subject = [string]$d.subject
      $m.BodyFormat = 2
      # Outlook inserta la firma de la cuenta al abrir el editor con el cuerpo vacío.
      $m.Display($false)
      $inspector = TomarItem $m.GetInspector
      $documento = TomarItem $inspector.WordEditor
      $inicio = TomarItem ($documento.Range(0, 0))
      $cuerpo = ([string]$d.body) -replace '\r\n?|\n', $salto
      [void]$inicio.InsertBefore($cuerpo + $salto + $salto)
      $adjuntos = TomarItem $m.Attachments
      foreach ($a in $d.attachments) { $adjunto = TomarItem ($adjuntos.Add([string]$a)) }
      try { [void]$m.Recipients.ResolveAll() } catch {}
      Write-Output "PREPARADO:$idx"
      $m.Save()
      $id = [string]$m.EntryID
      if (-not $id.Trim() -or -not $st.Trim()) {
        Write-Output "SIN_IDENTIDAD:$idx"
      } else {
        Write-Output "GUARDADO:$idx|$id|$st"
      }
    } catch {
      $msg = ([string]$_.Exception.Message) -replace '[\r\n]+', ' '
      Write-Output "ERROR:$idx|$msg"
    } finally {
      if ($m) { try { $m.Close(1) } catch {} }
      for ($j = $rcwItem.Count - 1; $j -ge 0; $j--) {
        try { if ([Runtime.InteropServices.Marshal]::IsComObject($rcwItem[$j])) { [void][Runtime.InteropServices.Marshal]::ReleaseComObject($rcwItem[$j]) } } catch {}
      }
      $rcwItem.Clear()
    }
  }
} finally {
  for ($i = $rcw.Count - 1; $i -ge 0; $i--) {
    try { if ([Runtime.InteropServices.Marshal]::IsComObject($rcw[$i])) { [void][Runtime.InteropServices.Marshal]::ReleaseComObject($rcw[$i]) } } catch {}
  }
  $rcw.Clear()
  [GC]::Collect(); [GC]::WaitForPendingFinalizers()
}
"#;

/// Lo que se le entrega al script: destinatarios, CC con el fijo, texto y la nómina ya escrita como Excel.
pub fn datos(b: &Borrador, cuenta: &str, adjuntos: &[String]) -> serde_json::Value {
    let cc = crate::config::cc_obligatorio(&b.cc);
    json!({"cuenta": cuenta.trim(), "to": b.para, "cc": cc, "subject": b.asunto, "body": b.cuerpo, "attachments": adjuntos})
}

/// Traduce lo que dijo PowerShell en un recibo o en el tipo de fallo que corresponde.
pub fn interpretar(exito: bool, salida: &str, error: &str, titulo: &str) -> Result<ReciboOutlook, ErrorOutlook> {
    let detalle = error.lines().next().unwrap_or("").trim();
    let lineas: Vec<&str> = salida.lines().map(str::trim).collect();
    if lineas.contains(&"NOCUENTA") {
        return Err(ErrorOutlook::NoGuardado("No existe una cuenta Outlook única que coincida exactamente con la cuenta elegida en Ajustes.".into()));
    }
    let guardado = lineas.iter().find_map(|l| l.strip_prefix("GUARDADO|"));
    if let (true, Some(ids)) = (exito, guardado) {
        if let Some((entry, store)) = ids.split_once('|') {
            if !entry.trim().is_empty() && !store.trim().is_empty() {
                return Ok(ReciboOutlook { entry_id: entry.trim().into(), store_id: store.trim().into() });
            }
        }
    }
    if lineas.contains(&"PREPARADO") || lineas.contains(&"SIN_IDENTIDAD") {
        return Err(ErrorOutlook::Incierto(format!(
            "Outlook pudo haber guardado «{titulo}» sin confirmarlo; revisa Borradores de Outlook antes de repetir. {detalle}"
        )));
    }
    Err(ErrorOutlook::NoGuardado(format!("No se pudo preparar el borrador «{titulo}» en Outlook; no se guardó nada. {detalle}")))
}

/// Traduce la salida de `SCRIPT_LOTE` en un resultado individual por cada borrador del lote.
pub fn interpretar_lote(salida: &str, error: &str, titulos: &[&str]) -> Vec<Result<ReciboOutlook, ErrorOutlook>> {
    let detalle_global = error.lines().next().unwrap_or("").trim();
    let lineas: Vec<&str> = salida.lines().map(str::trim).collect();
    if lineas.contains(&"NOCUENTA") {
        return titulos
            .iter()
            .map(|_| Err(ErrorOutlook::NoGuardado("No existe una cuenta Outlook única que coincida exactamente con la cuenta elegida en Ajustes.".into())))
            .collect();
    }
    titulos
        .iter()
        .enumerate()
        .map(|(idx, titulo)| {
            let pref_g = format!("GUARDADO:{idx}|");
            if let Some(ids) = lineas.iter().find_map(|l| l.strip_prefix(&pref_g)) {
                if let Some((entry, store)) = ids.split_once('|') {
                    if !entry.trim().is_empty() && !store.trim().is_empty() {
                        return Ok(ReciboOutlook { entry_id: entry.trim().into(), store_id: store.trim().into() });
                    }
                }
            }
            let pref_err = format!("ERROR:{idx}|");
            let detalle = lineas
                .iter()
                .find_map(|l| l.strip_prefix(&pref_err))
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or(detalle_global);
            let preparado = format!("PREPARADO:{idx}");
            let sin_id = format!("SIN_IDENTIDAD:{idx}");
            if lineas.contains(&preparado.as_str()) || lineas.contains(&sin_id.as_str()) {
                return Err(ErrorOutlook::Incierto(format!(
                    "Outlook pudo haber guardado «{titulo}» sin confirmarlo; revisa Borradores de Outlook antes de repetir. {detalle}"
                )));
            }
            Err(ErrorOutlook::NoGuardado(format!(
                "No se pudo preparar el borrador «{titulo}» en Outlook; no se guardó nada. {detalle}"
            )))
        })
        .collect()
}

/// Prepara los adjuntos (nómina y copias de adjuntos verificados) de un borrador dentro de una carpeta temporal.
#[cfg(target_os = "windows")]
fn preparar_adjuntos(b: &Borrador, carpeta: &std::path::Path) -> Result<Vec<String>, ErrorOutlook> {
    let no = |m: String| ErrorOutlook::NoGuardado(m);
    if b.adjunto_obligatorio && b.nomina.as_ref().is_none_or(|n| !n.incluir.iter().any(|x| *x)) {
        return Err(no(format!("«{}» necesita una nómina con al menos una fila.", b.titulo)));
    }
    let mut adjuntos = Vec::new();
    if let Some(n) = &b.nomina {
        let filas: Vec<Vec<String>> = n.rows.iter().zip(&n.incluir).filter(|(_, i)| **i).map(|(r, _)| r.clone()).collect();
        if !filas.is_empty() {
            let p = carpeta.join(format!("{}.xlsx", safe_filename(if b.programa.is_empty() { &b.titulo } else { &b.programa })));
            xlsx_libro(&[("Nómina", n.headers.clone(), filas)], &p).map_err(no)?;
            adjuntos.push(p.display().to_string());
        }
    }
    // Outlook recibe copias de los mismos bytes que se revisaron.
    crate::manual::verificar_adjuntos(b).map_err(no)?;
    for (i, (ruta, _)) in b.adjuntos.iter().enumerate() {
        let origen = std::path::Path::new(ruta);
        let nombre = origen
            .file_name()
            .filter(|n| !n.is_empty())
            .ok_or_else(|| no(format!("Ruta de adjunto inválida: {ruta}")))?;
        let carpeta_adj = carpeta.join(format!("adjunto{i}"));
        std::fs::create_dir_all(&carpeta_adj).map_err(|e| no(e.to_string()))?;
        let copia = carpeta_adj.join(nombre);
        std::fs::copy(origen, &copia).map_err(|e| no(format!("No se pudo copiar el adjunto {ruta}: {e}")))?;
        adjuntos.push(copia.display().to_string());
    }
    Ok(adjuntos)
}

#[cfg(target_os = "windows")]
fn ejecutar_ps(script: &str, env_var: &str, json: &std::path::Path, timeout: std::time::Duration) -> Result<std::process::Output, ErrorOutlook> {
    use base64::Engine;
    use std::os::windows::process::CommandExt;
    let utf16: Vec<u8> = script.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    let enc = base64::engine::general_purpose::STANDARD.encode(utf16);
    crate::util::output_timeout(
        std::process::Command::new(crate::util::powershell_exe())
            .args(["-NoProfile", "-NonInteractive", "-EncodedCommand", &enc])
            .env(env_var, json)
            .creation_flags(0x0800_0000),
        timeout,
    )
    .map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            ErrorOutlook::NoGuardado(format!("No se pudo iniciar PowerShell: {e}"))
        } else {
            ErrorOutlook::Incierto(format!("PowerShell no confirmó el resultado; revisa Borradores de Outlook antes de repetir. {e}"))
        }
    })
}

/// Guarda el borrador en la carpeta Borradores de Outlook (Windows, Outlook clásico). Solo llama a `Save()`.
#[cfg(target_os = "windows")]
pub fn guardar_outlook(b: &Borrador, cuenta: &str) -> Result<ReciboOutlook, ErrorOutlook> {
    let no = |m: String| ErrorOutlook::NoGuardado(m);
    let tmp = nueva_ruta_temporal("flow_outlook");
    std::fs::create_dir_all(&tmp).map_err(|e| no(e.to_string()))?;
    let resultado = (|| {
        let adjuntos = preparar_adjuntos(b, &tmp)?;
        let json = tmp.join("borrador.json");
        let payload = serde_json::to_vec(&datos(b, cuenta, &adjuntos)).map_err(|e| no(e.to_string()))?;
        std::fs::write(&json, payload).map_err(|e| no(e.to_string()))?;
        let salida = ejecutar_ps(SCRIPT, "FLOW_BORRADOR", &json, TIMEOUT_COM)?;
        interpretar(salida.status.success(), &String::from_utf8_lossy(&salida.stdout), &String::from_utf8_lossy(&salida.stderr), &b.titulo)
    })();
    let _ = std::fs::remove_dir_all(&tmp);
    resultado
}

/// Guarda varios borradores en una sola sesión COM de Outlook (`Save()`, nunca envío) con CC obligatorio.
#[cfg(target_os = "windows")]
pub fn guardar_outlook_lote(borradores: &[&Borrador], cuenta: &str) -> Vec<Result<ReciboOutlook, ErrorOutlook>> {
    if borradores.len() <= 1 {
        return borradores.iter().map(|b| guardar_outlook(b, cuenta)).collect();
    }
    let tmp = nueva_ruta_temporal("flow_outlook_lote");
    if let Err(e) = std::fs::create_dir_all(&tmp) {
        return borradores.iter().map(|_| Err(ErrorOutlook::NoGuardado(e.to_string()))).collect();
    }
    let mut resultados: Vec<Option<Result<ReciboOutlook, ErrorOutlook>>> = vec![None; borradores.len()];
    let mut pendientes: Vec<(usize, serde_json::Value, &str)> = Vec::new();
    for (idx, b) in borradores.iter().enumerate() {
        let sub = tmp.join(format!("b{idx}"));
        if let Err(e) = std::fs::create_dir_all(&sub) {
            resultados[idx] = Some(Err(ErrorOutlook::NoGuardado(e.to_string())));
            continue;
        }
        match preparar_adjuntos(b, &sub) {
            Ok(adjuntos) => pendientes.push((idx, datos(b, cuenta, &adjuntos), b.titulo.as_str())),
            Err(e) => resultados[idx] = Some(Err(e)),
        }
    }
    if !pendientes.is_empty() {
        let payloads: Vec<serde_json::Value> = pendientes.iter().map(|(_, v, _)| v.clone()).collect();
        let titulos: Vec<&str> = pendientes.iter().map(|(_, _, t)| *t).collect();
        let json_ruta = tmp.join("borradores.json");
        let lote_json = serde_json::to_vec(&json!({"cuenta": cuenta.trim(), "borradores": payloads}));
        let res_lote = match lote_json.and_then(|b| std::fs::write(&json_ruta, b).map_err(serde_json::Error::io)) {
            Ok(()) => {
                let timeout = std::time::Duration::from_secs((90 + 25 * pendientes.len().min(20) as u64).min(360));
                match ejecutar_ps(SCRIPT_LOTE, "FLOW_BORRADORES", &json_ruta, timeout) {
                    Ok(salida) => interpretar_lote(
                        &String::from_utf8_lossy(&salida.stdout),
                        &String::from_utf8_lossy(&salida.stderr),
                        &titulos,
                    ),
                    Err(e) => titulos.iter().map(|_| Err(e.clone())).collect(),
                }
            }
            Err(e) => titulos.iter().map(|_| Err(ErrorOutlook::NoGuardado(e.to_string()))).collect(),
        };
        for ((orig_idx, _, _), r) in pendientes.into_iter().zip(res_lote) {
            resultados[orig_idx] = Some(r);
        }
    }
    let _ = std::fs::remove_dir_all(&tmp);
    resultados
        .into_iter()
        .map(|r| r.unwrap_or_else(|| Err(ErrorOutlook::NoGuardado("No se pudo preparar el borrador.".into()))))
        .collect()
}

/// Guarda un borrador sintético de prueba en Outlook (`Save()`, nunca envío) con CC obligatorio.
pub fn borrador_prueba(cuenta: Option<&str>) -> Result<ReciboOutlook, ErrorOutlook> {
    let b = Borrador {
        titulo: "Borrador de prueba".into(),
        para: cuenta.unwrap_or_default().trim().to_string(),
        cc: CC_OBLIGATORIO.to_string(),
        asunto: "Flow Rust · borrador de prueba".to_string(),
        cuerpo: "Este es un borrador sintético de comprobación generado por Flow Rust.\n\nNo contiene datos de causas ni de personas y no fue enviado. Puedes revisarlo en la carpeta Borradores de Outlook y eliminarlo manualmente.".to_string(),
        ..Default::default()
    };
    guardar_outlook(&b, cuenta.unwrap_or_default())
}

#[cfg(not(target_os = "windows"))]
pub fn guardar_outlook(_b: &Borrador, _cuenta: &str) -> Result<ReciboOutlook, ErrorOutlook> {
    Err(ErrorOutlook::NoGuardado("Guardar en Outlook solo está disponible en Windows; usa archivos .eml.".into()))
}

#[cfg(not(target_os = "windows"))]
pub fn guardar_outlook_lote(borradores: &[&Borrador], _cuenta: &str) -> Vec<Result<ReciboOutlook, ErrorOutlook>> {
    borradores
        .iter()
        .map(|_| Err(ErrorOutlook::NoGuardado("Guardar en Outlook solo está disponible en Windows; usa archivos .eml.".into())))
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn borrador() -> Borrador {
        Borrador { titulo: "Prueba".into(), para: "a@ejemplo.invalid".into(), cc: "otro@ejemplo.invalid".into(), asunto: "Asunto".into(), cuerpo: "Cuerpo".into(), ..Default::default() }
    }

    #[test]
    fn el_script_solo_guarda_y_nunca_envia() {
        assert!(TIMEOUT_COM.as_secs() > 0 && TIMEOUT_COM.as_secs() <= 120);
        assert!(SCRIPT.contains("finally") && SCRIPT.contains("ReleaseComObject"));
        assert!(SCRIPT.contains(".Save()"));
        assert!(!SCRIPT.to_lowercase().contains(".send("), "el script no puede enviar correos");
        assert!(SCRIPT.contains("PREPARADO") && SCRIPT.contains("GUARDADO|"));
        // `Save()` va después de `PREPARADO`: un fallo anterior no deja un borrador, uno posterior sí puede.
        assert!(SCRIPT.find("PREPARADO").unwrap() < SCRIPT.find(".Save()").unwrap());
    }

    #[test]
    fn el_cuerpo_se_inserta_despues_de_que_outlook_aplica_la_firma() {
        let cuenta = SCRIPT.find("$m.SendUsingAccount = $acc").unwrap();
        let mostrar = SCRIPT.find("$m.Display($false)").unwrap();
        let insertar = SCRIPT.find("$inicio.InsertBefore(").unwrap();
        let guardar = SCRIPT.find("$m.Save()").unwrap();
        assert!(cuenta < mostrar && mostrar < insertar && insertar < guardar);
        assert!(SCRIPT.contains("$m.GetInspector") && SCRIPT.contains("$inspector.WordEditor"));
        assert!(SCRIPT.contains(".Range(0, 0)") && SCRIPT.contains("$m.Close(1)"));
        assert!(!SCRIPT.contains("$m.Body =") && !SCRIPT.contains("$m.HTMLBody ="));
    }

    #[test]
    fn el_cc_fijo_y_la_cuenta_viajan_al_script() {
        let d = datos(&borrador(), "  Cuenta@Ejemplo.invalid ", &[]);
        assert_eq!(d["cuenta"], "Cuenta@Ejemplo.invalid");
        assert!(d["cc"].as_str().unwrap().starts_with(CC_OBLIGATORIO), "{}", d["cc"]);
        assert!(d["cc"].as_str().unwrap().contains("otro@ejemplo.invalid"));
        let mut con_cc = borrador();
        con_cc.cc = format!("x@ejemplo.invalid; {CC_OBLIGATORIO}");
        assert_eq!(datos(&con_cc, "", &[])["cc"], con_cc.cc, "el CC fijo no se repite");
    }

    /// Fallos simulados antes y después de guardar (E-T1).
    #[test]
    fn un_fallo_antes_de_guardar_se_distingue_de_uno_despues() {
        // Todo bien: Outlook devuelve la identidad completa.
        let ok = interpretar(true, "PREPARADO\nGUARDADO|ENTRADA|ALMACEN\n", "", "T").unwrap();
        assert_eq!((ok.entry_id.as_str(), ok.store_id.as_str()), ("ENTRADA", "ALMACEN"));
        // Antes de guardar: ni cuenta ni inicio de Outlook; no hay borrador y se puede reintentar.
        assert!(matches!(interpretar(false, "NOCUENTA\n", "", "T"), Err(ErrorOutlook::NoGuardado(m)) if m.contains("cuenta Outlook única")));
        assert!(matches!(interpretar(false, "", "Outlook no está instalado", "T"), Err(ErrorOutlook::NoGuardado(m)) if m.contains("no se guardó nada")));
        // Después de intentar guardar: el borrador pudo existir; no se reintenta sin revisar.
        assert!(matches!(interpretar(false, "PREPARADO\n", "Fallo al guardar", "T"), Err(ErrorOutlook::Incierto(m)) if m.contains("antes de repetir")));
        assert!(matches!(interpretar(false, "PREPARADO\nSIN_IDENTIDAD\n", "", "T"), Err(ErrorOutlook::Incierto(_))));
        // Salida de éxito sin identidad completa: también incierto.
        assert!(matches!(interpretar(true, "PREPARADO\nGUARDADO||ALMACEN\n", "", "T"), Err(ErrorOutlook::Incierto(_))));
        assert!(matches!(interpretar(true, "PREPARADO\nGUARDADO|ENTRADA|\n", "", "T"), Err(ErrorOutlook::Incierto(_))));
    }

    /// E-T6: borrador de prueba sintético para verificar la configuración de Outlook.
    #[test]
    fn borrador_de_prueba_cumple_requisitos_y_solo_guarda() {
        let b = Borrador {
            titulo: "Borrador de prueba".into(),
            para: "funcionario@example.test".into(),
            cc: CC_OBLIGATORIO.into(),
            asunto: "Flow Rust · borrador de prueba".into(),
            cuerpo: "Cuerpo de prueba sin datos de causas".into(),
            ..Default::default()
        };
        let d = datos(&b, "funcionario@example.test", &[]);
        assert_eq!(d["subject"], "Flow Rust · borrador de prueba");
        assert!(d["cc"].as_str().unwrap().contains(CC_OBLIGATORIO));
        assert!(SCRIPT.contains(".Save()"));
        assert!(!SCRIPT.to_lowercase().contains(".send("));
    }

    #[test]
    fn outlook_script_resuelve_destinatarios_y_nunca_envia() {
        let to = SCRIPT.find("$m.To =").unwrap();
        let cc = SCRIPT.find("$m.CC =").unwrap();
        let resolve = SCRIPT.find("try { [void]$m.Recipients.ResolveAll() } catch {}").unwrap();
        let preparado = SCRIPT.find("Write-Output 'PREPARADO'").unwrap();
        let save = SCRIPT.find("$m.Save()").unwrap();
        assert!(to < cc && cc < resolve && resolve < preparado && preparado < save);
        assert!(!SCRIPT.to_lowercase().contains(".send("));

        let b = Borrador {
            titulo: "Prueba resolución".into(),
            para: "destinatario@example.test".into(),
            cc: "copia@example.test".into(),
            asunto: "Asunto sintético".into(),
            cuerpo: "Cuerpo sintético".into(),
            ..Default::default()
        };
        let d = datos(&b, "", &[]);
        assert_eq!(d["to"], "destinatario@example.test");
        assert!(d["cc"].as_str().unwrap().contains(CC_OBLIGATORIO));
    }

    #[test]
    fn script_lote_solo_guarda_y_interpreta_resultados_por_indice() {
        assert!(SCRIPT_LOTE.contains(".Save()"));
        assert!(!SCRIPT_LOTE.to_lowercase().contains(".send("), "el script por lote jamás puede enviar correos");
        assert!(SCRIPT_LOTE.contains("ReleaseComObject") && SCRIPT_LOTE.contains("finally"));
        assert!(SCRIPT_LOTE.find("PREPARADO:$idx").unwrap() < SCRIPT_LOTE.find("$m.Save()").unwrap());

        let salida = "\
PREPARADO:0
GUARDADO:0|E0|S0
PREPARADO:1
ERROR:1|Fallo tras Save
ERROR:2|Adjunto bloqueado
PREPARADO:3
GUARDADO:3|E3|S3
";
        let res = interpretar_lote(salida, "", &["B0", "B1", "B2", "B3"]);
        assert_eq!(res.len(), 4);
        assert_eq!(res[0], Ok(ReciboOutlook { entry_id: "E0".into(), store_id: "S0".into() }));
        assert!(matches!(&res[1], Err(ErrorOutlook::Incierto(m)) if m.contains("B1") && m.contains("Fallo tras Save")));
        assert!(matches!(&res[2], Err(ErrorOutlook::NoGuardado(m)) if m.contains("B2") && m.contains("Adjunto bloqueado")));
        assert_eq!(res[3], Ok(ReciboOutlook { entry_id: "E3".into(), store_id: "S3".into() }));

        let sin_cuenta = interpretar_lote("NOCUENTA\n", "", &["B0", "B1"]);
        assert!(sin_cuenta.iter().all(|r| matches!(r, Err(ErrorOutlook::NoGuardado(m)) if m.contains("cuenta Outlook única"))));
    }
}

