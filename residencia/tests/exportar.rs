//! T08 · Libros y continuidad mensual (P15–P18). Las pruebas `ignored` requieren Excel de escritorio:
//! `cargo test --test exportar -- --ignored --test-threads=1`.

mod comun;

use calamine::{open_workbook, Data, Reader, Xlsx};
use comun::*;
use flow_residencia::corrida::{self, Corrida, Fuentes, Insumos, Operador};
use flow_residencia::entrada::control;
use flow_residencia::entrada::plantilla::{Columna, Estado};
use flow_residencia::salida::{self, control as salida_control, Etapa, Opciones};
use rust_xlsxwriter::{Note, Workbook};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::Path;
#[cfg(windows)]
use std::path::PathBuf;
use std::sync::atomic::Ordering;

fn corte() -> chrono::NaiveDate {
    "2026-10-31".parse().unwrap()
}

fn ficticias() -> Fuentes {
    Fuentes {
        base: dato("plantilla_ficticia.xlsx"),
        capturas: vec![dato("captura_espera.zip"), dato("captura_cumplimiento.zip")],
        legado: None,
        control_previo: None,
    }
}

fn correr(f: &Fuentes) -> (Insumos, Corrida) {
    let insumos = corrida::cargar(f).unwrap();
    let c = corrida::evaluar(&insumos, corte(), &Operador::default()).unwrap();
    (insumos, c)
}

fn hojas(ruta: &Path) -> Vec<String> {
    open_workbook::<Xlsx<_>, _>(ruta).unwrap().sheet_names()
}

fn tabla(ruta: &Path, hoja: &str) -> Vec<Vec<String>> {
    let mut libro: Xlsx<_> = open_workbook(ruta).unwrap();
    libro
        .worksheet_range(hoja)
        .unwrap()
        .rows()
        .map(|r| {
            r.iter()
                .map(|c| match c {
                    Data::DateTime(d) => d.as_datetime().unwrap().format("%d-%m-%Y").to_string(),
                    otro => otro.to_string(),
                })
                .collect()
        })
        .collect()
}

/// Filas como (encabezado, valor) localizables por texto.
fn fila_con<'a>(t: &'a [Vec<String>], texto: &str) -> impl Fn(&str) -> String + 'a {
    let fila = t.iter().find(|f| f.iter().any(|c| c == texto)).unwrap_or_else(|| panic!("{texto}: {t:?}"));
    move |titulo: &str| fila[t[0].iter().position(|c| c == titulo).unwrap_or_else(|| panic!("{titulo}"))].clone()
}

fn partes(ruta: &Path, prefijo: &str) -> String {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(ruta).unwrap()).unwrap();
    let nombres: Vec<String> = zip.file_names().filter(|n| n.starts_with(prefijo)).map(String::from).collect();
    let mut s = String::new();
    for n in nombres {
        zip.by_name(&n).unwrap().read_to_string(&mut s).unwrap();
    }
    s
}

fn huella(ruta: &Path) -> Vec<u8> {
    Sha256::digest(std::fs::read(ruta).unwrap()).to_vec()
}

fn contenido(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned()).collect();
    v.sort();
    v
}

// ── Sin Excel ───────────────────────────────────────────────────────────────

#[test]
fn p16_el_control_conserva_auxiliares_y_permite_reconstruir_cada_decision() {
    let (insumos, c) = correr(&ficticias());
    let ruta = temporal("control").join("Control.xlsx");
    salida_control::escribir(&insumos, &c, "ENTREGA-1", "Operativo.xlsx", "abc", &ruta).unwrap();
    let nombres = hojas(&ruta);
    for hoja in ["Resumen", "Cobertura", "Cambios", "Cotejos", "Alertas", "Órdenes", "Gestión y Vencimientos",
        "Registros Eliminados", "NNA con Orden de Busqueda", "RES-CUPOS-M.EDAD-EMB. PEND", "Equivalencias",
        "Vínculos", "Inventario órdenes", "Campos sin destino"]
    {
        assert!(nombres.iter().any(|n| n == hoja), "{hoja}: {nombres:?}");
    }
    let eq = tabla(&ruta, "Equivalencias");
    assert!(eq.iter().any(|f| f.iter().any(|c| c.contains("RTA - RESIDENCIA DE VIDA FAMILIAR PARA ADOLESCENTE"))), "{eq:?}");
    let base = dato("plantilla_ficticia.xlsx");
    for hoja in ["NNA con Orden de Busqueda", "RES-CUPOS-M.EDAD-EMB. PEND"] {
        assert_eq!(tabla(&ruta, hoja), tabla(&base, hoja), "{hoja}");
    }
    let ordenes = tabla(&ruta, "NNA con Orden de Busqueda");
    assert_eq!(ordenes[0].len(), 20);
    assert!(ordenes[1][19].len() > 255);
    let cambios = tabla(&ruta, "Cambios");
    let w = cambios.iter().find(|f| f.iter().any(|x| x == "W") && f.iter().any(|x| x == "22-10-2026")).expect("cambio de W");
    assert!(w.iter().any(|x| x.contains("captura_espera.zip")), "con su fuente: {w:?}");
    // El hallazgo automático apunta a la fila manual del listado sin reemplazarla.
    let hallazgos = tabla(&ruta, "Órdenes");
    let h = fila_con(&hallazgos, "Persona Ficticia A");
    assert_eq!((h("ESTADO").as_str(), h("FILA EN LISTADO MANUAL").as_str()), ("ABIERTA", "2"));
    let resumen = tabla(&ruta, "Resumen");
    let valor = |campo: &str| resumen.iter().find(|f| f[0] == campo).unwrap_or_else(|| panic!("{campo}"))[1].clone();
    assert_eq!(valor("Corte confirmado"), "31-10-2026");
    assert_eq!(valor("Filas con SI en Q"), "2");
    assert_eq!(valor("Huella SHA-256 del operativo"), "abc");
    // El propio control se puede volver a leer.
    let leido = control::leer(&ruta).unwrap();
    assert_eq!(leido.vinculos.len(), 3);
    assert_eq!(leido.ordenes.unwrap().filas.len(), 2);
    assert_eq!(leido.resumen["Identificador de entrega"], "ENTREGA-1");
}

#[test]
fn p16_el_control_recalcula_duplicados_aunque_existan_en_la_base() {
    let dir = temporal("duplicados_del_mes_anterior");
    let ruta_base = dir.join("base.xlsx");
    libro(&ruta_base, &[
        ("CUMPLIMIENTO", vec![BASE.to_vec()]),
        ("ESPERA", vec![BASE.to_vec()]),
        ("dUpLiCaDoS", vec![vec!["DUP anterior ficticio"]]),
        ("Actas", vec![vec!["Antecedente ficticio"]]),
    ]);
    let (insumos, c) = correr(&Fuentes { base: ruta_base, ..ficticias() });
    let ruta = dir.join("Control.xlsx");
    salida_control::escribir(&insumos, &c, "ENTREGA-2", "Operativo.xlsx", "abc", &ruta).unwrap();
    assert_eq!(hojas(&ruta).iter().filter(|n| n.eq_ignore_ascii_case("Duplicados")).count(), 1);
    assert_eq!(tabla(&ruta, "Duplicados")[0][0], "GRUPO_ID");
    assert_eq!(tabla(&ruta, "Actas"), [["Antecedente ficticio"]]);
}

#[test]
fn p03_sin_confirmar_el_corte_la_exportacion_queda_pendiente() {
    let (insumos, c) = correr(&ficticias());
    let destino = temporal("sin_confirmar");
    let error = salida::exportar(&insumos, &c, None, &destino, &Opciones::default()).unwrap_err();
    assert!(error.contains("Confirma"), "{error}");
    let otro = Some("2026-10-30".parse().unwrap());
    assert!(salida::exportar(&insumos, &c, otro, &destino, &Opciones::default()).is_err());
    assert!(contenido(&destino).is_empty());
}

#[test]
fn p18_sin_auxiliares_no_se_publica_una_entrega_que_perderia_datos() {
    let dir = temporal("sin_aux");
    let ruta = dir.join("base.xlsx");
    base(&ruta, vec![fila("Persona Ficticia A", "11111111-2", "P-1-2026", "Aurora")], vec![], &["Aurora"]);
    let exportado = dir.join("consolidado.xlsx");
    consolidado(&exportado, &[["Persona Ficticia A", "11111111-2", "Aurora", "01-11-2010", ""]], &[]);
    let (insumos, c) = correr(&Fuentes { base: ruta, capturas: vec![], legado: Some(exportado), control_previo: None });
    let destino = dir.join("salida");
    let error = salida::exportar(&insumos, &c, Some(corte()), &destino, &Opciones::default()).unwrap_err();
    assert!(error.contains("listado de órdenes"), "{error}");
}

// ── Con Excel ───────────────────────────────────────────────────────────────

#[test]
#[ignore = "requiere Excel de escritorio"]
fn r04_convierte_la_base_xls_sin_modificar_el_original() {
    let dir = temporal("base_xls");
    let origen = dato("plantilla_ficticia.xlsx");
    let xls = dir.join("base.xls");
    let comando = "$x=New-Object -ComObject Excel.Application; $x.DisplayAlerts=$false; try { $w=$x.Workbooks.Open($env:FLOW_XLS_ORIGEN,0,$true); $w.SaveAs($env:FLOW_XLS_DESTINO,56); $w.Close($false) } finally { $x.Quit() }";
    let estado = std::process::Command::new("powershell.exe")
        .args(["-NoProfile", "-NonInteractive", "-Command", comando])
        .env("FLOW_XLS_ORIGEN", origen)
        .env("FLOW_XLS_DESTINO", &xls)
        .status()
        .unwrap();
    assert!(estado.success() && xls.is_file());
    let original = huella(&xls);
    let (insumos, c) = correr(&Fuentes { base: xls.clone(), ..ficticias() });
    let e = salida::exportar(&insumos, &c, Some(corte()), &dir.join("salida"), &Opciones::default()).unwrap();
    assert_eq!(e.operativo.extension().unwrap(), "xlsx");
    assert_eq!(tabla(&e.operativo, "CUMPLIMIENTO").len(), 3);
    assert_eq!(tabla(&e.operativo, "ESPERA").len(), 2);
    assert_eq!(contenido(&e.carpeta), ["Control Residencia 20261031.xlsx", "Informe Residencia 20261031.xlsx"]);
    assert_eq!(huella(&xls), original);
}

#[test]
#[ignore = "requiere Excel de escritorio"]
fn p15_p18_entrega_el_par_sin_tocar_originales_y_versiona() {
    let (insumos, c) = correr(&ficticias());
    let original = huella(&dato("plantilla_ficticia.xlsx"));
    let destino = temporal("entrega");
    let e = salida::exportar(&insumos, &c, Some(corte()), &destino, &Opciones::default()).unwrap();
    assert_eq!(huella(&dato("plantilla_ficticia.xlsx")), original);
    assert_eq!(e.carpeta.file_name().unwrap(), "Residencia_20261031");
    assert_eq!(hojas(&e.operativo), ["CUMPLIMIENTO", "ESPERA", "NNA con Orden de Busqueda", "Registros Eliminados", "Resumen", "Duplicados"]);
    let resumen = tabla(&e.operativo, "Resumen");
    let campo = |c: &str| resumen.iter().find(|f| f[0] == c).unwrap_or_else(|| panic!("{c}"))[1].clone();
    assert_eq!((campo("Corte confirmado").as_str(), campo("Filas con SI en Q").as_str()), ("31-10-2026", "2"));
    let resumen_control = tabla(&e.control, "Resumen");
    let comun: Vec<_> = resumen_control.into_iter().filter(|f| f[0] != "Huella SHA-256 del operativo").collect();
    assert_eq!(resumen, comun);
    let cumplimiento = tabla(&e.operativo, "CUMPLIMIENTO");
    let a2 = fila_con(&cumplimiento, "FICHA-ingreso-A2");
    assert_eq!(
        ["ORDEN DE BÚSQUEDA", "MEDIDA AMBULATORIA", "ÚLTIMA REVISIÓN CSMP", "FECHA NACIMIENTO", "EDAD", "OBSERVACIÓN MANUAL", "REGLA ALERTA COLOR"].map(a2),
        ["SI", "SI", "30-10-2026", "01-11-2010", "15", "Dato manual de A2: ñandú", "Rojo · Q=SI (Orden de búsqueda vigente acreditada al corte)"]
    );
    let b1 = fila_con(&cumplimiento, "FICHA-ingreso-B1");
    assert_eq!(b1("REGLA ALERTA COLOR"), "");
    let espera = tabla(&e.operativo, "ESPERA");
    let a1 = fila_con(&espera, "FICHA-ingreso-A1");
    assert_eq!(a1("ÚLTIMA REVISIÓN CSMP"), "22-10-2026");
    assert_eq!(a1("JUSTIFICACIÓN ESPERA"), "Justificación ficticia de espera de A1");
    assert_eq!(a1("CÓDIGO MEJOR NIÑEZ"), "000001");
    assert_eq!(a1("REGLA ALERTA COLOR"), "Rojo · Q=SI (Orden de búsqueda vigente acreditada al corte)");
    assert_eq!(tabla(&e.operativo, "NNA con Orden de Busqueda"), tabla(&e.control, "NNA con Orden de Busqueda"));
    let notas = partes(&e.operativo, "xl/comments");
    assert!(notas.contains("Nota ficticia de A1") && notas.contains("Nota ficticia de A2"));
    // Resaltado por formato condicional propio (dos filas), sin tocar el formato base.
    let xml = partes(&e.operativo, "xl/worksheets/sheet");
    assert_eq!(xml.matches("residencia:orden").count(), 2, "{xml}");
    let leido = control::leer(&e.control).unwrap();
    assert_eq!(leido.resumen["Huella SHA-256 del operativo"], huella(&e.operativo).iter().map(|b| format!("{b:02x}")).collect::<String>());
    // Segunda entrega: nombre libre, nada reemplazado.
    let primero = huella(&e.operativo);
    let otra = salida::exportar(&insumos, &c, Some(corte()), &destino, &Opciones::default()).unwrap();
    assert_eq!(otra.carpeta.file_name().unwrap(), "Residencia_20261031_v2");
    assert_eq!(huella(&e.operativo), primero);
    assert_eq!(contenido(&destino), ["Residencia_20261031", "Residencia_20261031_v2"]);
}

#[test]
#[ignore = "requiere Excel de escritorio"]
fn p17_el_segundo_mes_revalida_por_claves_aunque_reordenen_filas() {
    let (insumos, c) = correr(&ficticias());
    let destino = temporal("dos_meses");
    let uno = salida::exportar(&insumos, &c, Some(corte()), &destino, &Opciones::default()).unwrap();
    // El operador intercambia a mano las dos filas de Cumplimiento.
    let script = format!(
        "$x=New-Object -ComObject Excel.Application; $x.DisplayAlerts=$false; try {{ $w=$x.Workbooks.Open('{}'); $h=$w.Worksheets.Item('CUMPLIMIENTO'); [void]$h.Rows.Item(3).Cut(); [void]$h.Rows.Item(2).Insert(); $w.Save(); $w.Close($false) }} finally {{ $x.Quit() }}",
        uno.operativo.display()
    );
    let ok = std::process::Command::new("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command", &script]).status().unwrap();
    assert!(ok.success());
    let mut f = ficticias();
    f.base = uno.operativo.clone();
    f.control_previo = Some(uno.control.clone());
    f.capturas.push(dato("captura_espera.zip"));
    let (insumos, c) = correr(&f);
    assert!(c.alertas.iter().any(|a| a.codigo == "OPERATIVO_EDITADO"), "{:#?}", c.alertas);
    assert_eq!(c.cotejos.iter().filter(|x| x.tipo == "VÍNCULO ANTERIOR").count(), 3, "{:#?}", c.cotejos);
    assert_eq!(c.filas.len(), 3, "sin altas duplicadas");
    let a2 = c.filas.iter().find(|x| x.clave.as_ref().unwrap().ingreso == "ingreso-A2").unwrap();
    assert_eq!(a2.origen, Some((Estado::Cumplimiento, 3)));
    assert_eq!(a2.valores[&Columna::Revision].texto(), "30-10-2026");
    let dos = salida::exportar(&insumos, &c, Some(corte()), &destino, &Opciones::default()).unwrap();
    assert_eq!(partes(&dos.operativo, "xl/worksheets/sheet").matches("residencia:orden").count(), 2, "sin resaltados acumulados");
    assert_eq!(tabla(&dos.operativo, "CUMPLIMIENTO")[0].len(), tabla(&uno.operativo, "CUMPLIMIENTO")[0].len(), "no duplica columna de regla alerta");
    for hoja in ["NNA con Orden de Busqueda", "RES-CUPOS-M.EDAD-EMB. PEND"] {
        assert_eq!(tabla(&dos.control, hoja), tabla(&uno.control, hoja), "{hoja} pervive desde el control");
    }
    assert_eq!(tabla(&dos.operativo, "NNA con Orden de Busqueda"), tabla(&dos.control, "NNA con Orden de Busqueda"));
    assert!(partes(&dos.operativo, "xl/comments").contains("Nota ficticia de A1"));
}

/// Base con una columna exclusiva de Espera y una nota en W.
fn base_con_justificacion(ruta: &Path) {
    let mut libro = Workbook::new();
    let comunes = BASE.to_vec();
    for (nombre, extra, con_fila) in [("CUMPLIMIENTO", None, false), ("ESPERA", Some("JUSTIFICACIÓN ESPERA"), true)] {
        let h = libro.add_worksheet();
        h.set_name(nombre).unwrap();
        for (c, t) in comunes.iter().copied().chain(extra).enumerate() {
            h.write_string(0, c as u16, t).unwrap();
        }
        if con_fila {
            for (c, v) in fila("Persona Ficticia A", "11111111-2", "P-1-2099", "Aurora").iter().enumerate() {
                h.write_string(1, c as u16, *v).unwrap();
            }
            h.write_string(1, 12, "Justificación que debe sobrevivir").unwrap();
            let ajeno = rust_xlsxwriter::Format::new().set_num_format("m/d/yy");
            h.write_datetime_with_format(1, 5, rust_xlsxwriter::ExcelDateTime::from_ymd(2010, 11, 1).unwrap(), &ajeno).unwrap();
            h.write_string(1, 10, "30/10/2026").unwrap();
            h.insert_note(1, 10, &Note::new("Nota que viaja").add_author_prefix(false)).unwrap();
        }
    }
    for (nombre, titulos) in [("NNA con Orden de Busqueda", ["RUT NNA", "RIT P"]), ("RES-CUPOS-M.EDAD-EMB. PEND", ["NOMBRE RESIDENCIA", "CUPOS"])] {
        let h = libro.add_worksheet();
        h.set_name(nombre).unwrap();
        h.write_row(0, 0, titulos).unwrap();
    }
    libro.save(ruta).unwrap();
}

#[test]
#[ignore = "requiere Excel de escritorio"]
fn p15_una_fila_va_a_cumplimiento_y_al_volver_recupera_su_justificacion() {
    let dir = temporal("ida_vuelta");
    let ruta = dir.join("base.xlsx");
    base_con_justificacion(&ruta);
    let persona = ["Persona Ficticia A", "11111111-2", "Aurora", "01-11-2010", ""];
    let ida = dir.join("ida.xlsx");
    consolidado(&ida, &[persona], &[]);
    let (insumos, c) = correr(&Fuentes { base: ruta, capturas: vec![], legado: Some(ida), control_previo: None });
    let uno = salida::exportar(&insumos, &c, Some(corte()), &dir.join("salida"), &Opciones::default()).unwrap();
    let cumplimiento = tabla(&uno.operativo, "CUMPLIMIENTO");
    assert_eq!(fila_con(&cumplimiento, "Persona Ficticia A")("RUT NNA"), "11111111-2");
    assert_eq!(fila_con(&cumplimiento, "Persona Ficticia A")("ÚLTIMA REVISIÓN CSMP"), "30-10-2026");
    assert_eq!(formato(&uno.operativo, "CUMPLIMIENTO", "F2"), "dd-mm-yyyy");
    assert_eq!(formato(&uno.operativo, "CUMPLIMIENTO", "K2"), "dd-mm-yyyy");
    assert!(partes(&uno.operativo, "xl/comments").contains("Nota que viaja"));
    assert_eq!(fila_con(&tabla(&uno.control, "Campos sin destino"), "Persona Ficticia A")("VALOR"), "Justificación que debe sobrevivir");

    let vuelta = dir.join("vuelta.xlsx");
    consolidado(&vuelta, &[], &[persona]);
    let (insumos, c) = correr(&Fuentes { base: uno.operativo.clone(), capturas: vec![], legado: Some(vuelta), control_previo: Some(uno.control.clone()) });
    let dos = salida::exportar(&insumos, &c, Some(corte()), &dir.join("salida"), &Opciones::default()).unwrap();
    let espera = tabla(&dos.operativo, "ESPERA");
    assert_eq!(fila_con(&espera, "Persona Ficticia A")("JUSTIFICACIÓN ESPERA"), "Justificación que debe sobrevivir");
    assert!(partes(&dos.operativo, "xl/comments").contains("Nota que viaja"));
    assert_eq!(tabla(&dos.control, "Campos sin destino").len(), 1, "ya restaurado: solo el encabezado");
}

#[test]
#[ignore = "requiere Excel de escritorio"]
fn p18_cancelar_o_fallar_a_mitad_no_deja_un_par_parcial_y_se_puede_reintentar() {
    let (insumos, c) = correr(&ficticias());
    let destino = temporal("fallos");
    // Cancelación entre la escritura del operativo y la del control.
    let mut opciones = Opciones::default();
    let marca = opciones.cancelar.clone();
    opciones.progreso = Some(Box::new(move |etapa| {
        if etapa == Etapa::Control {
            marca.store(true, Ordering::SeqCst);
        }
    }));
    let error = salida::exportar(&insumos, &c, Some(corte()), &destino, &opciones).unwrap_err();
    assert!(error.contains("cancel"), "{error}");
    assert!(contenido(&destino).is_empty(), "{:?}", contenido(&destino));
    let e = salida::exportar(&insumos, &c, Some(corte()), &destino, &Opciones::default()).unwrap();
    assert!(e.operativo.exists() && e.control.exists());
}

#[cfg(windows)]
#[test]
#[ignore = "requiere Excel de escritorio"]
fn p18_un_original_abierto_en_exclusiva_detiene_sin_publicar() {
    use std::os::windows::fs::OpenOptionsExt;
    let dir = temporal("bloqueado");
    let base: PathBuf = dir.join("base.xlsx");
    std::fs::copy(dato("plantilla_ficticia.xlsx"), &base).unwrap();
    let mut f = ficticias();
    f.base = base.clone();
    let (insumos, c) = correr(&f);
    let candado = std::fs::OpenOptions::new().read(true).share_mode(0).open(&base).unwrap();
    let destino = dir.join("salida");
    let error = salida::exportar(&insumos, &c, Some(corte()), &destino, &Opciones::default()).unwrap_err();
    assert!(error.contains("base"), "{error}");
    drop(candado);
    assert!(!destino.exists() || contenido(&destino).is_empty());
}

#[test]
#[ignore = "requiere Excel de escritorio; mide el tiempo con volumen"]
fn p18_volumen_de_un_mes_300_filas_30_traslados_20_altas() {
    let dir = temporal("volumen");
    let ruta = dir.join("base.xlsx");
    // RUT sin dígito verificador válido: son identificadores ficticios.
    let persona = |i: usize| (format!("Persona Ficticia N{i}"), format!("{}-X", 7_000_000 + i));
    let mut libro = Workbook::new();
    for (nombre, rango) in [("CUMPLIMIENTO", 0..150usize), ("ESPERA", 150..300)] {
        let h = libro.add_worksheet();
        h.set_name(nombre).unwrap();
        h.write_row(0, 0, BASE).unwrap();
        for (r, i) in rango.enumerate() {
            let (n, rut) = persona(i);
            let valores = [n.as_str(), rut.as_str(), "P-1-2099", "Juzgado de Concepción", "Aurora", "", "", "NO", "", "NO", "", ""];
            for (c, v) in valores.iter().enumerate() {
                h.write_string(r as u32 + 1, c as u16, *v).unwrap();
            }
            if i % 10 == 0 {
                h.insert_note(r as u32 + 1, 10, &Note::new(format!("Nota {i}"))).unwrap();
            }
        }
    }
    for (nombre, titulos) in [("NNA con Orden de Busqueda", ["RUT NNA", "RIT P"]), ("RES-CUPOS-M.EDAD-EMB. PEND", ["NOMBRE RESIDENCIA", "CUPOS"])] {
        let h = libro.add_worksheet();
        h.set_name(nombre).unwrap();
        h.write_row(0, 0, titulos).unwrap();
    }
    libro.save(&ruta).unwrap();
    let fijo = |s: String| -> &'static str { Box::leak(s.into_boxed_str()) };
    let exportado = |i: usize| {
        let (n, rut) = persona(i);
        [fijo(n), fijo(rut), "Aurora", "01-01-2012", "01-10-2026"]
    };
    // 15 traslados en cada sentido y 20 altas.
    let cumplimiento: Vec<_> = (15..150).chain(150..165).chain(400..410).map(exportado).collect();
    let espera: Vec<_> = (165..300).chain(0..15).chain(410..420).map(exportado).collect();
    let fuente = dir.join("consolidado.xlsx");
    consolidado(&fuente, &cumplimiento, &espera);
    let inicio = std::time::Instant::now();
    let (insumos, c) = correr(&Fuentes { base: ruta, capturas: vec![], legado: Some(fuente), control_previo: None });
    let evaluacion = inicio.elapsed();
    assert_eq!(c.filas.len(), 320);
    assert_eq!(c.recuentos.iter().map(|r| (r.altas, r.entrantes, r.salientes)).collect::<Vec<_>>(), [(10, 15, 15), (10, 15, 15)]);
    let inicio = std::time::Instant::now();
    let e = salida::exportar(&insumos, &c, Some(corte()), &dir.join("salida"), &Opciones::default()).unwrap();
    println!("VOLUMEN evaluación {evaluacion:?} · exportación {:?} · {}", inicio.elapsed(), e.detalle);
    // Cada nota sigue a su registro: la persona 0 pasó a Espera.
    let espera = tabla(&e.operativo, "ESPERA");
    assert!(espera.iter().any(|f| f[0] == "Persona Ficticia N0"));
    assert_eq!(espera.len() - 1, 160);
}

#[test]
#[ignore = "requiere Excel de escritorio"]
fn una_tabla_de_excel_en_la_base_detiene_antes_de_escribir() {
    let dir = temporal("tabla");
    let ruta = dir.join("base.xlsx");
    base_con_justificacion(&ruta);
    // La misma base con la hoja de Espera convertida en tabla de Excel.
    let script = format!(
        "$x=New-Object -ComObject Excel.Application; $x.DisplayAlerts=$false; try {{ $w=$x.Workbooks.Open('{}'); $h=$w.Worksheets.Item('ESPERA'); [void]$h.ListObjects.Add(1,$h.Range('A1:M2'),[Type]::Missing,1); $w.Save(); $w.Close($false) }} finally {{ $x.Quit() }}",
        ruta.display()
    );
    let ok = std::process::Command::new("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command", &script]).status().unwrap();
    assert!(ok.success());
    let fuente = dir.join("consolidado.xlsx");
    consolidado(&fuente, &[], &[["Persona Ficticia A", "11111111-2", "Aurora", "01-11-2010", ""]]);
    let (insumos, c) = correr(&Fuentes { base: ruta, capturas: vec![], legado: Some(fuente), control_previo: None });
    let destino = dir.join("salida");
    let error = salida::exportar(&insumos, &c, Some(corte()), &destino, &Opciones::default()).unwrap_err();
    assert!(error.contains("tabla de Excel"), "{error}");
    assert!(contenido(&destino).is_empty());
}

/// Formato numérico de una celda tal como lo ve Excel.
fn formato(ruta: &Path, hoja: &str, celda: &str) -> String {
    let script = format!(
        "$x=New-Object -ComObject Excel.Application; $x.DisplayAlerts=$false; try {{ $w=$x.Workbooks.Open('{}',0,$true); $w.Worksheets.Item('{hoja}').Range('{celda}').NumberFormat; $w.Close($false) }} finally {{ $x.Quit() }}",
        ruta.display()
    );
    let salida = std::process::Command::new("powershell.exe").args(["-NoProfile", "-NonInteractive", "-Command", &script]).output().unwrap();
    String::from_utf8_lossy(&salida.stdout).trim().to_owned()
}

#[test]
#[ignore = "requiere Excel de escritorio"]
fn perfil_envio_limpio_y_eliminacion_real_en_excel() {
    let dir = temporal("envio_limpio_y_elim");
    let ruta = dir.join("base.xlsx");
    let mut libro = Workbook::new();
    let enc = BASE.to_vec();
    let mut f_activa = fila("Persona Ficticia Activa", "11111111-2", "P-1-2099", "Aurora");
    f_activa[7] = "SI";
    let mut f_ausente = fila("Persona Ficticia Ausente", "22222222-3", "X-2-2099", "Aurora");
    f_ausente[7] = "SI";
    let h_c = libro.add_worksheet();
    h_c.set_name("CUMPLIMIENTO").unwrap();
    h_c.write_row(0, 0, enc.clone()).unwrap();
    h_c.write_row(1, 0, f_activa).unwrap();
    h_c.write_row(2, 0, f_ausente).unwrap();
    let h_e = libro.add_worksheet();
    h_e.set_name("ESPERA").unwrap();
    h_e.write_row(0, 0, enc).unwrap();
    let h_o = libro.add_worksheet();
    h_o.set_name("NNA con Orden de Busqueda").unwrap();
    h_o.write_row(0, 0, ["N°", "NOMBRE NNA", "RUT NNA", "RIT P", "RIT X", "OBSERVACIONES"]).unwrap();
    h_o.write_row(1, 0, ["1", "Persona Ficticia Activa", "11111111-2", "P-1-2099", "", "Mantener"]).unwrap();
    h_o.write_row(2, 0, ["2", "Persona Ficticia Ausente", "22222222-3", "", "X-2-2099", "Debe eliminarse"]).unwrap();
    let h_cat = libro.add_worksheet();
    h_cat.set_name("RES-CUPOS-M.EDAD-EMB. PEND").unwrap();
    h_cat.write_row(0, 0, ["NOMBRE RESIDENCIA", "CÓDIGO MEJOR NIÑEZ", "TIPO RESIDENCIA"]).unwrap();
    h_cat.write_row(1, 0, ["Aurora", "000001", "RESIDENCIA"]).unwrap();
    libro.save(&ruta).unwrap();

    let fuente = dir.join("consolidado.xlsx");
    consolidado(&fuente, &[["Persona Ficticia Activa", "11111111-2", "Aurora", "01-11-2010", ""]], &[]);
    let (insumos, c) = correr(&Fuentes { base: ruta, capturas: vec![], legado: Some(fuente), control_previo: None });

    // 1. Perfil Revisión interna: incluye Registros Eliminados, Resumen y Duplicados.
    let e_rev = salida::exportar(&insumos, &c, Some(corte()), &dir.join("sal_rev"), &Opciones::default()).unwrap();
    assert_eq!(hojas(&e_rev.operativo), ["CUMPLIMIENTO", "ESPERA", "NNA con Orden de Busqueda", "Registros Eliminados", "Resumen", "Duplicados"]);
    assert_eq!(tabla(&e_rev.operativo, "CUMPLIMIENTO").len(), 2, "encabezado + única fila activa");
    assert_eq!(tabla(&e_rev.operativo, "NNA con Orden de Busqueda").len(), 2, "encabezado + única orden activa");
    let elim = tabla(&e_rev.operativo, "Registros Eliminados");
    assert!(elim.iter().any(|f| f.iter().any(|x| x == "Persona Ficticia Ausente")), "{elim:?}");
    assert!(elim.iter().any(|f| f.iter().any(|x| x == "NNA con Orden de Busqueda")), "{elim:?}");

    // 2. Perfil Envío Institucional Limpio: solo las 3 hojas operativas y sin columna REGLA ALERTA COLOR.
    let op_limpio = Opciones { perfil: salida::PerfilEntrega::EnvioLimpio, ..Opciones::default() };
    let e_limpio = salida::exportar(&insumos, &c, Some(corte()), &dir.join("sal_limpio"), &op_limpio).unwrap();
    assert_eq!(hojas(&e_limpio.operativo), ["CUMPLIMIENTO", "ESPERA", "NNA con Orden de Busqueda"]);
    let enc_cump = &tabla(&e_limpio.operativo, "CUMPLIMIENTO")[0];
    assert!(!enc_cump.iter().any(|h| h == "REGLA ALERTA COLOR"), "{enc_cump:?}");
    assert!(hojas(&e_limpio.control).iter().any(|h| h == "Gestión y Vencimientos"));
    assert!(hojas(&e_limpio.control).iter().any(|h| h == "Registros Eliminados"));
    assert_eq!(tabla(&e_limpio.control, "Duplicados"), tabla(&e_rev.control, "Duplicados"));
}
