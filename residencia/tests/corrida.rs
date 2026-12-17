//! T05 · Corrida completa: caso del §8, identidad y cotejo (P04, P14) y cuadres.

mod comun;

use comun::*;
use flow_residencia::corrida::{self, Color, Corrida, Fuentes, Operador, Vinculo};
use flow_residencia::decision::Accion;
use flow_residencia::entrada::plantilla::{Columna, Estado};
use serde_json::Value;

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

fn correr(f: &Fuentes) -> Corrida {
    let insumos = corrida::cargar(f).unwrap();
    corrida::evaluar(&insumos, corte(), &Operador::default()).unwrap()
}

#[test]
fn s8_reproduce_los_resultados_escritos_a_mano() {
    let esperado: Value = serde_json::from_slice(&std::fs::read(dato("esperado_s8.json")).unwrap()).unwrap();
    let c = correr(&ficticias());
    assert_eq!(c.filas.len(), 3, "sin altas ni bajas");
    for fila in esperado["filas"].as_array().unwrap() {
        let ingreso = fila["ingreso_id"].as_str().unwrap();
        let salida = c.filas.iter().find(|f| f.clave.as_ref().is_some_and(|k| k.ingreso == ingreso)).unwrap_or_else(|| panic!("{ingreso} sin enlace: {:#?}", c.alertas));
        assert_eq!(salida.estado.titulo().to_uppercase(), fila["hoja"].as_str().unwrap());
        for (letra, columna) in [("Q", Columna::Orden), ("V", Columna::Ambulatoria), ("W", Columna::Revision), ("H", Columna::Nacimiento), ("I", Columna::Edad)] {
            let obtenido = &salida.valores[&columna];
            let texto = match &fila["esperado"][letra] {
                Value::Null => String::new(),
                Value::Number(n) => n.to_string(),
                v => {
                    let s = v.as_str().unwrap();
                    s.parse::<chrono::NaiveDate>().map_or(s.to_owned(), |d| d.format("%d-%m-%Y").to_string())
                }
            };
            assert_eq!(obtenido.texto(), texto, "{ingreso} {letra}: {:#?}", c.decisiones.iter().filter(|d| d.clave == salida.clave).collect::<Vec<_>>());
        }
        assert_eq!(salida.color == Some(Color::Orden), fila["esperado"]["resaltada_por_orden"].as_bool().unwrap(), "{ingreso}");
        // El control conserva la edad informada por la fuente.
        let edad = c.decisiones.iter().find(|d| d.clave == salida.clave && d.campo == "I").unwrap();
        assert!(edad.resultado.motivo.contains(&format!("informada por la fuente: {}", fila["edad_fuente"])), "{}", edad.resultado.motivo);
    }
    let a2 = c.decisiones.iter().find(|d| d.clave.as_ref().is_some_and(|k| k.ingreso == "ingreso-A2") && d.campo == "W").unwrap();
    assert_eq!(a2.resultado.accion, Accion::Conservar);
    assert_eq!(a2.resultado.propuesto.texto(), "28-10-2026");
}

#[test]
fn cada_cambio_tiene_previo_final_y_evidencia_y_los_recuentos_cuadran() {
    let c = correr(&ficticias());
    for d in c.decisiones.iter().filter(|d| d.resultado.cambia()) {
        assert!(!d.resultado.motivo.is_empty() && !d.resultado.regla.is_empty(), "{d:?}");
        assert!(!d.resultado.fuentes.is_empty(), "{} {} sin evidencia", d.referencia, d.campo);
    }
    for r in &c.recuentos {
        assert_eq!(r.finales, r.base + r.altas + r.entrantes - r.salientes, "{r:?}");
    }
    assert_eq!(c.recuentos.iter().map(|r| r.finales).sum::<usize>(), c.filas.len());
}

#[test]
fn p04_el_orden_de_los_archivos_no_cambia_las_decisiones() {
    let mut invertidas = ficticias();
    invertidas.capturas.reverse();
    let resumen = |c: &Corrida| c.decisiones.iter().map(|d| format!("{:?} {} {} {}", d.destino, d.campo, d.resultado.aplicado.texto(), d.resultado.motivo)).collect::<Vec<_>>();
    assert_eq!(resumen(&correr(&ficticias())), resumen(&correr(&invertidas)));
}

#[test]
fn p04_dos_filas_identicas_sin_id_quedan_en_empate_con_sus_candidatos() {
    let dir = temporal("empate");
    let ruta = dir.join("base.xlsx");
    let fila_a = fila("Persona Ficticia A", "11111111-2", "P-1-2099", "Aurora");
    base(&ruta, vec![fila_a.clone(), fila_a], vec![], &["Aurora"]);
    let exportado = dir.join("consolidado.xlsx");
    consolidado(&exportado, &[["Persona Ficticia A", "11111111-2", "Aurora", "01-11-2010", ""]], &[]);
    let c = correr(&Fuentes { base: ruta, capturas: vec![], legado: Some(exportado), control_previo: None });
    assert_eq!(c.filas.len(), 2, "sin altas por empate");
    assert!(c.filas.iter().all(|f| f.cambios.keys().all(|k| *k == Columna::Numero)), "no se escribe en ninguna");
    let alerta = c.alertas.iter().find(|a| a.codigo == "COTEJO_AMBIGUO").expect("alerta");
    assert!(alerta.mensaje.contains("fila 2") && alerta.mensaje.contains("fila 3"), "{}", alerta.mensaje);
}

#[test]
fn p04_el_operador_resuelve_un_empate_identificando_el_antecedente() {
    let dir = temporal("manual");
    let ruta = dir.join("base.xlsx");
    let fila_a = fila("Persona Ficticia A", "11111111-2", "P-1-2099", "Aurora");
    base(&ruta, vec![fila_a.clone(), fila_a], vec![], &["Aurora"]);
    let exportado = dir.join("consolidado.xlsx");
    consolidado(&exportado, &[["Persona Ficticia A", "11111111-2", "Aurora", "01-11-2010", ""]], &[]);
    let insumos = corrida::cargar(&Fuentes { base: ruta, capturas: vec![], legado: Some(exportado), control_previo: None }).unwrap();
    let antes = corrida::evaluar(&insumos, corte(), &Operador::default()).unwrap();
    let pendiente = antes.pendientes.first().expect("registro por vincular");
    let mut vinculo = Vinculo { registro: pendiente.registro.clone(), fila: pendiente.candidatas[1], autor: String::new(), antecedente: String::new() };
    let operador = |v: &Vinculo| Operador { vinculos: vec![v.clone()], ..Operador::default() };
    assert!(corrida::evaluar(&insumos, corte(), &operador(&vinculo)).is_err(), "falta autoría y antecedente");
    vinculo.autor = "Operadora Ficticia".into();
    vinculo.antecedente = "Expediente ficticio revisado".into();
    let c = corrida::evaluar(&insumos, corte(), &operador(&vinculo)).unwrap();
    let elegida = c.filas.iter().find(|f| f.origen == Some((Estado::Cumplimiento, 3))).unwrap();
    assert_eq!(elegida.valores[&Columna::Edad].texto(), "15");
    assert!(c.cotejos.iter().any(|x| x.detalle.contains("Operadora Ficticia") && x.detalle.contains("Expediente ficticio")));
}

#[test]
fn p14_alta_traslado_residencia_desconocida_fae_duplicado_ausencia_y_ortografia() {
    let dir = temporal("paridad");
    let ruta = dir.join("base.xlsx");
    base(
        &ruta,
        vec![
            fila("Persona Ficticia Traslado", "11111111-2", "P-1-2099", "Aurora Austral"),
            fila("Persona Ficticia Ausente", "55555555-6", "P-1-2099", "Aurora Austral"),
        ],
        vec![
            fila("MARIA ANTONIETA PEREZ SOTO", "22222222-3", "P-1-2099", "Aurora Austral"),
            fila("Persona Ficticia Repetida", "33333333-4", "P-1-2099", "Aurora Austral"),
        ],
        &["Aurora Austral", "Boreal Norte Sur Este Oeste"],
    );
    let exportado = dir.join("consolidado.xlsx");
    consolidado(
        &exportado,
        &[],
        &[
            // Traslado de Cumplimiento a Espera.
            ["Persona Ficticia Traslado", "11111111-2", "Aurora Austral", "01-01-2012", "texto raro"],
            // Coincidencia ortográfica (≥ 95 %): conserva el nombre visible del informe.
            ["MARIA ANTONIETA PERES SOTO", "22222222-3", "Aurora Austral", "", "05-10-2026"],
            // Duplicado que incluye una fila FAE: se omiten ambos (comportamiento anterior).
            ["Persona Ficticia Repetida", "33333333-4", "FAE Ficticia", "01-01-2012", ""],
            ["Persona Ficticia Repetida", "33333333-4", "Aurora Austral", "01-01-2012", ""],
            // Alta por similitud de residencia del 80 % con margen.
            ["Persona Ficticia Nueva", "44444444-5", "Boreal Norte Sur Este", "02-02-2013", ""],
            // Residencia sin equivalencia: no entra.
            ["Persona Ficticia Otra", "66666666-7", "Centro Desconocido", "02-02-2013", ""],
        ],
    );
    let c = correr(&Fuentes { base: ruta, capturas: vec![], legado: Some(exportado), control_previo: None });
    let de = |nombre: &str| c.filas.iter().filter(|f| f.etiqueta.contains(nombre)).collect::<Vec<_>>();
    let traslado = de("Traslado")[0];
    assert_eq!((traslado.origen, traslado.estado), (Some((Estado::Cumplimiento, 2)), Estado::Espera));
    assert_eq!(traslado.valores[&Columna::FichaIndividual].texto(), "NO POSEE");
    assert!(c.alertas.iter().any(|a| a.codigo == "FICHA_NO_INTERPRETABLE" && a.mensaje.contains("texto raro")));
    let orto = de("PEREZ SOTO")[0];
    assert_eq!(orto.valores[&Columna::FichaIndividual].texto(), "05-10-2026");
    assert!(!orto.cambios.contains_key(&Columna::Nombre));
    assert!(c.cotejos.iter().any(|x| x.tipo == "ORTOGRÁFICO"));
    assert_eq!(c.cotejos.iter().filter(|x| x.tipo == "DUPLICADO OMITIDO").count(), 1);
    assert_eq!(c.cotejos.iter().filter(|x| x.tipo == "FAE EXCLUIDO").count(), 1);
    let nueva = de("Nueva")[0];
    assert_eq!(nueva.origen, None);
    assert_eq!(nueva.valores[&Columna::Residencia].texto(), "Boreal Norte Sur Este Oeste");
    assert!(!nueva.valores.contains_key(&Columna::Codigo), "solo se escribe en columnas existentes");
    assert_eq!(nueva.valores[&Columna::Jurisdiccion].texto(), "CONCEPCION");
    assert_eq!(nueva.valores[&Columna::Orden].texto(), "");
    assert_eq!(nueva.valores[&Columna::FichaIndividual].texto(), "NO POSEE");
    assert!(de("Otra").is_empty());
    assert!(c.alertas.iter().any(|a| a.codigo == "RESIDENCIA_SIN_EQUIVALENCIA"));
    // Ausencia en listado comparable: se elimina de CUMPLIMIENTO/ESPERA y pasa a Registros Eliminados.
    assert!(de("Ausente").is_empty());
    assert!(c.eliminados.iter().any(|e| e.celdas.iter().any(|v| v.texto().contains("Ausente"))), "{:#?}", c.eliminados);
    // La repetida sigue presente en la fuente: se conserva en su hoja.
    assert_eq!(de("Repetida")[0].color, None);
}

#[test]
fn p14_bajo_el_95_por_ciento_queda_ambiguo_y_sin_alta() {
    let dir = temporal("limite");
    let ruta = dir.join("base.xlsx");
    base(&ruta, vec![fila("JUAN PEREZ SOTO A", "22222222-3", "P-1-2099", "Aurora")], vec![], &["Aurora"]);
    let exportado = dir.join("consolidado.xlsx");
    consolidado(&exportado, &[["JUAN PEREZ SOTA A", "22222222-3", "Aurora", "", ""]], &[]);
    let c = correr(&Fuentes { base: ruta, capturas: vec![], legado: Some(exportado), control_previo: None });
    assert_eq!(c.filas.len(), 1);
    assert!(c.alertas.iter().any(|a| a.codigo == "COTEJO_AMBIGUO"));
}

#[test]
fn p14_sin_la_columna_de_ficha_se_conserva_el_dato_previo() {
    let dir = temporal("sin_ficha");
    let ruta = dir.join("base.xlsx");
    let mut con_ficha = fila("Persona Ficticia A", "11111111-2", "P-1-2099", "Aurora");
    con_ficha[8] = "01-02-2026";
    base(&ruta, vec![con_ficha], vec![], &["Aurora"]);
    let exportado = dir.join("consolidado.xlsx");
    let titulos = vec!["RIT", "TRIBUNAL", "RUT", "NOMBRE", "DERIVACIÓN"];
    let dato = vec!["P-1-2099", "Juzgado de Concepción", "11111111-2", "Persona Ficticia A", "Aurora"];
    libro(&exportado, &[("Espera", vec![titulos.clone()]), ("Cumplimiento", vec![titulos, dato])]);
    let c = correr(&Fuentes { base: ruta, capturas: vec![], legado: Some(exportado), control_previo: None });
    assert_eq!(c.filas[0].valores[&Columna::FichaIndividual].texto(), "01-02-2026");
    assert!(c.alertas.iter().any(|a| a.codigo == "FUENTE_SIN_COLUMNA"));
}

#[test]
fn p03_una_ausencia_sin_listado_comparable_no_se_marca_solo_en_informe() {
    let mut f = ficticias();
    f.capturas = vec![dato("captura_espera.zip")];
    let c = correr(&f);
    // Sin el listado de Cumplimiento, A2 y B1 no son comparables.
    assert!(c.filas.iter().all(|x| x.color != Some(Color::SoloInforme)));
    assert!(c.cotejos.iter().filter(|x| x.tipo == "NO COMPARABLE").count() >= 1, "{:#?}", c.cotejos);
}

#[test]
fn exige_una_sola_clase_de_fuente_y_explica_los_rechazos() {
    let mut f = ficticias();
    f.legado = Some(dato("plantilla_ficticia.xlsx"));
    assert!(corrida::cargar(&f).err().unwrap().contains("una sola"));
    let mut f = ficticias();
    f.capturas.push(dato("esperado_s8.json"));
    assert!(corrida::cargar(&f).err().unwrap().contains("esperado_s8.json"));
}

#[test]
fn sin_rut_se_incorpora_mueve_y_deja_0_0_aunque_se_repita() {
    let dir = temporal("sin_rut");
    let ruta = dir.join("base.xlsx");
    base(
        &ruta,
        vec![fila("Persona Sin Rut Uno", "0-0", "P-1-2099", "CTD Lactantes Arrullo"), fila("Persona Sin Celda", "", "P-1-2099", "CTD Lactantes Arrullo")],
        vec![],
        &["CTD Lactantes Arrullo", "RFA Chacabuco"],
    );
    let exportado = dir.join("consolidado.xlsx");
    consolidado(
        &exportado,
        &[],
        &[
            ["Persona Sin Rut Uno", "", "CREAD Lactantes Arrullo", "01-01-2012", ""],
            ["Persona Sin Celda", "0-0", "CREAD Lactantes Arrullo", "", ""],
            ["Persona Nueva Dos", "", "RFA- Residencia Familiar AADD Chacabuco", "02-02-2013", ""],
            ["Persona Nueva Tres", "0-0", "RFA Residencia Familiar ADD Chacabuco", "03-03-2013", ""],
        ],
    );
    let c = correr(&Fuentes { base: ruta, capturas: vec![], legado: Some(exportado), control_previo: None });
    let de = |n: &str| c.filas.iter().filter(|f| f.etiqueta.contains(n)).collect::<Vec<_>>();
    let uno = de("Sin Rut Uno")[0];
    assert_eq!((uno.origen, uno.estado), (Some((Estado::Cumplimiento, 2)), Estado::Espera));
    assert_eq!(uno.valores[&Columna::Rut].texto(), "0-0");
    assert_eq!(uno.valores[&Columna::Residencia].texto(), "CTD Lactantes Arrullo");
    assert_eq!(de("Sin Celda")[0].valores[&Columna::Rut].texto(), "0-0", "celda vacía queda en 0-0");
    for nombre in ["Nueva Dos", "Nueva Tres"] {
        let f = de(nombre)[0];
        assert_eq!(f.origen, None, "{nombre}");
        assert_eq!(f.valores[&Columna::Rut].texto(), "0-0");
        assert_eq!(f.valores[&Columna::Residencia].texto(), "RFA Chacabuco");
    }
    assert!(!c.alertas.iter().any(|a| a.codigo == "IDENTIDAD_INSUFICIENTE" || a.codigo == "RESIDENCIA_SIN_EQUIVALENCIA"), "{:#?}", c.alertas);
}

#[test]
fn codigo_de_cupos_se_aplica_a_altas_traslados_y_filas_existentes() {
    let dir = temporal("codigo_cupos");
    let ruta = dir.join("base.xlsx");
    let mut titulos = BASE.to_vec();
    titulos.push("CÓDIGO MEJOR NIÑEZ");
    let con_codigo = |nombre, rut, residencia, codigo| {
        let mut fila = fila(nombre, rut, "P-1-2099", residencia);
        fila.push(codigo);
        fila
    };
    libro(&ruta, &[
        ("CUMPLIMIENTO", vec![
            titulos.clone(),
            con_codigo("Persona Traslado", "0-0", "CREAD Lactantes Arrullo", "456"),
            con_codigo("Persona (Alias) Conservada", "SIN DATO", "CTD Lactantes Arrullo", "987"),
            con_codigo("Persona Conflicto", "11111111-2", "RFA Chacabuco", "303"),
        ]),
        ("ESPERA", vec![titulos]),
        ("RES-CUPOS-M.EDAD-EMB. PEND", vec![
            vec!["NOMBRE RESIDENCIA", "CÓDIGO MEJOR NIÑEZ"],
            vec!["CTD Lactantes Arrullo", "000012"],
            vec!["RFA Chacabuco", "000014"],
            vec!["RFA- Residencia Familiar AADD Chacabuco", "000015"],
        ]),
    ]);
    let exportado = dir.join("consolidado.xlsx");
    consolidado(&exportado, &[], &[
        ["Persona Traslado", "22222222-3", "CTD Lactantes Arrullo", "", ""],
        ["Persona Alta", "", "CREAD Lactantes Arrullo", "", ""],
        ["Otra Persona Conflicto", "", "RFA Chacabuco", "", ""],
    ]);
    let c = correr(&Fuentes { base: ruta, capturas: vec![], legado: Some(exportado), control_previo: None });
    let fila = |nombre: &str| c.filas.iter().find(|f| f.valores[&Columna::Nombre].texto() == nombre).unwrap();
    // Persona Conservada y Persona Conflicto no vienen en el consolidado: pasan a Registros Eliminados.
    assert_eq!(c.filas.len(), 2);
    assert_eq!(c.eliminados.len(), 2);
    assert_eq!(fila("Persona Traslado").estado, Estado::Espera);
    for nombre in ["Persona Traslado", "Persona Alta"] {
        let f = fila(nombre);
        assert_eq!(f.valores[&Columna::Codigo].texto(), "000012", "{nombre}");
        assert_eq!(f.valores[&Columna::Rut].texto(), "0-0", "{nombre}");
    }
    assert!(c.alertas.iter().any(|a| a.codigo == "RESIDENCIA_SIN_EQUIVALENCIA"));
    let resumen = flow_residencia::salida::control::resumen(&c, "ENTREGA", "Informe.xlsx", None, "base");
    let total = |campo: &str| resumen.iter().find(|f| f[0].texto() == campo).unwrap()[1].texto();
    assert_eq!(total("Personas distintas (RUT) en el operativo"), "0");
    assert_eq!(total("Filas sin RUT utilizable"), "2");
    assert_eq!(total("Registros eliminados"), "2");
}

#[test]
fn los_nombres_del_informe_final_no_llevan_parentesis() {
    let dir = temporal("parentesis");
    let ruta = dir.join("base.xlsx");
    base(&ruta, vec![fila("Persona Con (Alias) Base", "11111111-2", "P-1-2099", "Aurora")], vec![], &["Aurora"]);
    let exportado = dir.join("consolidado.xlsx");
    consolidado(&exportado, &[["Persona Con Base", "11111111-2", "Aurora", "01-01-2012", ""], ["Persona Nueva (Otro Nombre)", "33333333-4", "Aurora", "02-02-2013", ""]], &[]);
    let c = correr(&Fuentes { base: ruta, capturas: vec![], legado: Some(exportado), control_previo: None });
    let nombres: Vec<String> = c.filas.iter().map(|f| f.valores[&Columna::Nombre].texto()).collect();
    assert!(nombres.contains(&"Persona Con Base".to_owned()) && nombres.contains(&"Persona Nueva".to_owned()), "{nombres:?}");
}

#[test]
fn la_ficha_ausente_se_avisa_una_sola_vez_y_el_si_sin_vinculo_se_explica() {
    let dir = temporal("avisos");
    let ruta = dir.join("base.xlsx");
    let mut con_si = fila("Persona Antigua", "55555555-6", "P-9-2099", "Aurora");
    con_si[7] = "SI";
    base(&ruta, vec![fila("Persona Uno", "11111111-2", "P-1-2099", "Aurora"), fila("Persona Dos", "22222222-3", "P-2-2099", "Aurora"), con_si], vec![], &["Aurora"]);
    let exportado = dir.join("consolidado.xlsx");
    let titulos = vec!["RIT", "TRIBUNAL", "RUT", "NOMBRE", "DERIVACIÓN"];
    libro(&exportado, &[
        ("Espera", vec![titulos.clone()]),
        ("Cumplimiento", vec![titulos, vec!["P-1-2099", "Juzgado de Concepción", "11111111-2", "Persona Uno", "Aurora"], vec!["P-2-2099", "Juzgado de Concepción", "22222222-3", "Persona Dos", "Aurora"]]),
    ]);
    let c = correr(&Fuentes { base: ruta, capturas: vec![], legado: Some(exportado), control_previo: None });
    assert_eq!(c.alertas.iter().filter(|a| a.codigo == "FUENTE_SIN_COLUMNA").count(), 1);
    assert!(c.filas.iter().all(|f| f.valores[&Columna::Nombre].texto() != "Persona Antigua"));
    assert!(c.eliminados.iter().any(|e| e.celdas.iter().any(|v| v.texto() == "Persona Antigua")), "{:#?}", c.eliminados);
}

fn construir_zip(tablas: &[(&str, &str, Vec<Vec<String>>)], consultas: Vec<Value>, incidencias: Vec<Vec<String>>, id: &str) -> Vec<u8> {
    use sha2::{Digest, Sha256};
    use std::io::Write;
    use zip::{write::SimpleFileOptions, ZipWriter};

    let campo = |v: &str| {
        if v.contains([',', '"', '\n', '\r']) {
            format!("\"{}\"", v.replace('"', "\"\""))
        } else {
            v.to_owned()
        }
    };
    let csv = |enc: &str, filas: &[Vec<String>]| -> Vec<u8> {
        let mut s = format!("{enc}\n");
        for f in filas {
            s.push_str(&f.iter().map(|v| campo(v)).collect::<Vec<_>>().join(","));
            s.push('\n');
        }
        s.into_bytes()
    };
    const CONS_H: &str = "query_id,source_system,screen,tab,court_code,court_name,modality_code,coverage,captured_at,filters_json,expected_pages,saved_pages,period_from,period_to,time_zone,history_complete,institutional_verified,error";
    const INC_H: &str = "capture_id,query_id,record_id,incident_id,phase,code,severity,message,recoverable";
    let cons_filas: Vec<Vec<String>> = consultas
        .iter()
        .map(|q| {
            CONS_H
                .split(',')
                .map(|k| q[k].as_str().unwrap_or_default().to_owned())
                .collect()
        })
        .collect();
    let mut archivos_csv = vec![
        ("consultas", csv(CONS_H, &cons_filas), cons_filas.len()),
        ("incidencias", csv(INC_H, &incidencias), incidencias.len()),
    ];
    for (nombre, enc, filas) in tablas {
        archivos_csv.push((nombre, csv(enc, filas), filas.len()));
    }
    let mut estados = serde_json::Map::new();
    for t in ["consultas", "registros", "incidencias", "bitacoras", "calendarios", "historia_tramites", "documentos"] {
        estados.insert(t.into(), serde_json::json!("NO_SOLICITADA"));
    }
    for (nombre, _, _) in &archivos_csv {
        let es_parcial = (*nombre == "bitacoras" && consultas.iter().any(|q| q["screen"] == "bitacoras" && q["coverage"] == "PARCIAL"))
            || (*nombre == "registros" && consultas.iter().any(|q| q["screen"] == "seguimiento" && q["coverage"] == "PARCIAL"));
        estados.insert((*nombre).into(), serde_json::json!(if es_parcial { "PARCIAL" } else { "COMPLETA" }));
    }
    let files: Vec<Value> = archivos_csv
        .iter()
        .map(|(t, b, n)| {
            serde_json::json!({
                "path": format!("data/{t}.csv"),
                "bytes": b.len(),
                "rows": n,
                "sha256": format!("{:x}", Sha256::digest(b)),
                "table": t,
                "type": "normalized_table"
            })
        })
        .collect();
    let manifiesto = serde_json::json!({
        "schema_id": "CSMP_CAPTURE",
        "schema_version": "1.2.0",
        "capture_id": id,
        "captured_at": "2026-10-31T15:00:00-03:00",
        "contains_sensitive_data": false,
        "downloader": {"version": "2.12.0", "commit": "TEST"},
        "mapping_version": "test-v1",
        "originals_authorized": false,
        "required_features": [],
        "table_states": estados,
        "queries": consultas,
        "files": files,
    });
    let mut zip = ZipWriter::new(std::io::Cursor::new(Vec::new()));
    let opt = SimpleFileOptions::default();
    for (t, b, _) in &archivos_csv {
        zip.start_file(format!("data/{t}.csv"), opt).unwrap();
        zip.write_all(b).unwrap();
    }
    zip.start_file("manifest.json", opt).unwrap();
    zip.write_all(&serde_json::to_vec_pretty(&manifiesto).unwrap()).unwrap();
    zip.finish().unwrap().into_inner()
}

#[test]
fn bitacora_con_advertencia_del_tribunal_acredita_observacion_centro_y_ordenes_en_desc_tramite() {
    let dir = temporal("bitacora_y_ordenes");
    let ruta_base = dir.join("base.xlsx");
    let ord_headers = vec![
        "N°", "JURISDICCIÓN", "TRIBUNAL", "NOMBRE NNA", "RUT NNA", "EDAD", "SEXO", "RIT P", "RIT X",
        "NOMBRE RESIDENCIA", "CÓDIGO MEJOR NIÑEZ", "FECHA INICIAL", "FECHA REITERACIÓN", "QUIÉN DILIGENCIA",
        "PIDE CUENTA", "FECHA PIDE CUENTA", "CAUSAL", "ESTADO", "FECHA TÉRMINO", "OBSERVACIONES",
    ];
    let ord_existente = vec![
        "1", "CONCEPCION", "Juzgado de Concepción", "Persona Existente", "11111111-2", "10", "FEMENINO", "", "X-51-2099",
        "RTA - RESIDENCIA DE VIDA FAMILIAR PARA ADOLESCENTES", "000123", "", "", "Unidad Manual", "NO", "", "Causal manual", "", "", "Obs manual intacta",
    ];
    let mut titulos_base = BASE.to_vec();
    titulos_base.push("CÓDIGO MEJOR NIÑEZ");
    let mut fila_existente = fila("Persona Existente", "11111111-2", "X-51-2099", "RTA - RESIDENCIA DE VIDA FAMILIAR PARA ADOLESCENTES");
    fila_existente.push("000123");
    let mut fila_solo_informe = fila("Persona Solo Informe", "33333333-4", "X-99-2099", "RTA - RESIDENCIA DE VIDA FAMILIAR PARA ADOLESCENTES");
    fila_solo_informe[7] = "SI";
    fila_solo_informe.push("000123");
    libro(&ruta_base, &[
        ("CUMPLIMIENTO", vec![titulos_base.clone(), fila_existente, fila_solo_informe]),
        ("ESPERA", vec![titulos_base]),
        ("NNA con Orden de Busqueda", vec![ord_headers, ord_existente]),
        ("RES-CUPOS-M.EDAD-EMB. PEND", vec![
            vec!["NOMBRE RESIDENCIA", "CÓDIGO MEJOR NIÑEZ", "TIPO RESIDENCIA"],
            vec!["RTA - RESIDENCIA DE VIDA FAMILIAR PARA ADOLESCENTES", "000123", "RESIDENCIA"],
        ]),
    ]);

    const REG_ENC: &str = "capture_id,query_id,source_system,court_code,court_name,rit_original,cause_id,ingreso_id,person_id,program_id,modality_raw,modality_code,tab,captured_at,original_file,original_sheet,original_row,source_sha256,coverage,record_id,record_type,identity_status,raw_json,normalized_json";
    const BIT_ENC: &str = "capture_id,query_id,source_system,court_code,court_name,rit_original,cause_id,ingreso_id,person_id,program_id,modality_raw,modality_code,tab,captured_at,original_file,original_sheet,original_row,source_sha256,coverage,event_id,event_at,time_precision,time_zone,origin,origin_verified,author,event_type,text,response,response_at,identity_status";
    const HIS_ENC: &str = "capture_id,query_id,source_system,court_code,court_name,rit_original,cause_id,ingreso_id,person_id,program_id,modality_raw,modality_code,tab,captured_at,original_file,original_sheet,original_row,source_sha256,coverage,event_id,event_at,time_precision,time_zone,scope,event_type,description,reference,status,document_id,identity_status,folio,stage";
    const HIST_EXTRA: &str = "folio,stage,annex_visible,raw_json";
    let his_full = format!("capture_id,query_id,source_system,court_code,court_name,rit_original,cause_id,ingreso_id,person_id,program_id,modality_raw,modality_code,tab,captured_at,original_file,original_sheet,original_row,source_sha256,coverage,event_id,event_at,time_precision,time_zone,scope,event_type,description,reference,status,document_id,identity_status,{HIST_EXTRA}");

    let sha = "a".repeat(64);
    let cap = "cap-real-1";
    let capturada = "2026-10-31T15:00:00-03:00";
    let mk_reg = |qid: &str, rit: &str, causa: &str, ing: &str, per: &str, nom: &str, rut: &str, deriv: &str, nac: &str| {
        let raw = serde_json::json!({
            "RIT": rit, "Tribunal": "Juzgado de Concepción", "RUT": rut, "Nombre": nom,
            "Derivación": deriv, "Fec. Nacimiento": nac, "Edad": "15", "Sexo": "F",
        }).to_string();
        vec![cap, qid, "RUS", "49", "Juzgado de Concepción", rit, causa, ing, per, "p1", "1", "1", "Cumplimiento", capturada, "f.xls", "H1", "2", &sha, "COMPLETA", ing, "CUMPLIMIENTO", "VERIFICADA", &raw, &raw]
            .into_iter().map(String::from).collect::<Vec<_>>()
    };
    let mk_bit = |qid: &str, rit: &str, causa: &str, ing: &str, eid: &str, dia: &str, txt: &str| {
        vec![cap, qid, "RUS", "49", "Juzgado de Concepción", rit, causa, ing, "", "", "1", "1", "Cumplimiento", capturada, "b.html", "TablaInforme", "2", &sha, "PARCIAL", eid, dia, "DIA", "America/Santiago", "CENTRO", "true", "Centro", "Al tribunal", txt, "Texto tribunal", "", "VERIFICADA"]
            .into_iter().map(String::from).collect::<Vec<_>>()
    };
    let mk_his = |qid: &str, rit: &str, causa: &str, eid: &str, dia: &str, folio: &str, desc: &str, refe: &str| {
        let raw = serde_json::json!({"Folio": folio, "Etapa": "Cumplimiento", "Trámite": "Resolución", "Desc. Trámite": desc, "Referencia": refe, "Fecha Tram": dia}).to_string();
        vec![cap, qid, "RUS", "49", "Juzgado de Concepción", rit, causa, "", "", "", "1", "1", "Cumplimiento", capturada, "h.html", "Historia", "2", &sha, "COMPLETA", eid, dia, "DIA", "America/Santiago", "CAUSA", "tramite", "Otro texto", refe, "", "", "CAUSA", folio, "Cumplimiento", "false", &raw]
            .into_iter().map(String::from).collect::<Vec<_>>()
    };
    let _ = HIS_ENC;

    let consultas = vec![
        serde_json::json!({"query_id":"q-cump","source_system":"RUS","screen":"seguimiento","tab":"Cumplimiento","court_code":"49","court_name":"Juzgado de Concepción","modality_code":"1","coverage":"COMPLETA","captured_at":capturada,"filters_json":r#"{"screen":"seguimiento","tab":"Cumplimiento","tribunal":"49","modality":"1"}"#,"expected_pages":"1","saved_pages":"1","period_from":"","period_to":"","time_zone":"America/Santiago","history_complete":"false","institutional_verified":"false","error":""}),
        serde_json::json!({"query_id":"q-esp","source_system":"RUS","screen":"seguimiento","tab":"Espera","court_code":"49","court_name":"Juzgado de Concepción","modality_code":"1","coverage":"VACIA_COMPROBADA","captured_at":capturada,"filters_json":r#"{"screen":"seguimiento","tab":"Espera","tribunal":"49","modality":"1"}"#,"expected_pages":"1","saved_pages":"1","period_from":"","period_to":"","time_zone":"America/Santiago","history_complete":"false","institutional_verified":"false","error":""}),
        serde_json::json!({
            "query_id":"diary-1","source_system":"RUS","screen":"bitacoras","tab":"Cumplimiento","court_code":"49","court_name":"Juzgado de Concepción","modality_code":"1","coverage":"PARCIAL","captured_at":capturada,
            "filters_json":r#"{"remote_identity":{"source_system":"RUS","court_code":"49","cause_id":"c-51","ingreso_id":"ing-1"},"revision_bitacoras":{"version":2,"metodo":"SITFA_TABLA_INFORME_INGRESO_V1","completa":false,"warnings":1,"coverage":"COMPLETA","desde":"2026-10-01","hasta":"2026-10-31","captured_at":"2026-10-31T15:00:00-03:00"}}"#,
            "expected_pages":"1","saved_pages":"1","period_from":"","period_to":"","time_zone":"America/Santiago","history_complete":"false","institutional_verified":"false","error":""
        }),
        serde_json::json!({
            "query_id":"hist-51","source_system":"RUS","screen":"historia_tramites","tab":"","court_code":"49","court_name":"Juzgado de Concepción","modality_code":"1","coverage":"COMPLETA","captured_at":capturada,
            "filters_json":r#"{"historia_causa":{"source_system":"RUS","court_code":"49","cause_id":"c-51"},"ventana":{"criterio":"4m","desde":"2026-07-01","hasta":"2026-10-31"}}"#,
            "expected_pages":"1","saved_pages":"1","period_from":"2026-07-01","period_to":"2026-10-31","time_zone":"America/Santiago","history_complete":"false","institutional_verified":"false","error":""
        }),
        serde_json::json!({
            "query_id":"hist-45","source_system":"RUS","screen":"historia_tramites","tab":"","court_code":"49","court_name":"Juzgado de Concepción","modality_code":"1","coverage":"COMPLETA","captured_at":capturada,
            "filters_json":r#"{"historia_causa":{"source_system":"RUS","court_code":"49","cause_id":"c-45"},"ventana":{"criterio":"4m","desde":"2026-07-01","hasta":"2026-10-31"}}"#,
            "expected_pages":"1","saved_pages":"1","period_from":"2026-07-01","period_to":"2026-10-31","time_zone":"America/Santiago","history_complete":"false","institutional_verified":"false","error":""
        }),
        serde_json::json!({
            "query_id":"hist-99","source_system":"RUS","screen":"historia_tramites","tab":"","court_code":"49","court_name":"Juzgado de Concepción","modality_code":"1","coverage":"VACIA_COMPROBADA","captured_at":capturada,
            "filters_json":r#"{"historia_causa":{"source_system":"RUS","court_code":"49","cause_id":"c-99"},"ventana":{"criterio":"4m","desde":"2026-07-01","hasta":"2026-10-31"}}"#,
            "expected_pages":"1","saved_pages":"1","period_from":"2026-07-01","period_to":"2026-10-31","time_zone":"America/Santiago","history_complete":"false","institutional_verified":"false","error":""
        }),
    ];
    let registros = vec![
        mk_reg("q-cump", "X-51-2099", "c-51", "ing-1", "p-1", "Persona Existente", "11111111-2", "RTA - RESIDENCIA DE VIDA FAMILIAR PARA ADOLESCENTE", "01-11-2010"),
        mk_reg("q-cump", "X-45-2099", "c-45", "ing-2", "p-2", "Persona Nueva Orden", "22222222-3", "RTA - RESIDENCIA DE VIDA FAMILIAR PARA ADOLESCENTE", "15-03-2012"),
    ];
    let bitacoras = vec![
        mk_bit("diary-1", "X-51-2099", "c-51", "ing-1", "diary-1-1", "2026-10-05", "Primera observacion centro"),
        mk_bit("diary-1", "X-51-2099", "c-51", "ing-1", "diary-1-2", "2026-10-12", "Segunda observacion centro"),
        mk_bit("diary-1", "X-51-2099", "c-51", "ing-1", "diary-1-3", "2026-10-18", "Tercera observacion centro"),
        mk_bit("diary-1", "X-51-2099", "c-51", "ing-1", "diary-1-4", "2026-10-25", "Cuarta observacion centro"),
        mk_bit("diary-1", "X-51-2099", "c-51", "ing-1", "diary-1-5", "2026-10-26", "---"),
    ];
    let historia = vec![
        mk_his("hist-51", "X-51-2099", "c-51", "h-1", "2026-10-01", "10", "Orden de búsqueda", "Respecto de Persona Existente"),
        mk_his("hist-51", "X-51-2099", "c-51", "h-2", "2026-10-15", "12", "Pide cuenta búsqueda", "folio 10"),
        mk_his("hist-45", "X-45-2099", "c-45", "h-3", "2026-10-02", "20", "Orden de búsqueda", "Respecto de Persona Nueva Orden"),
        mk_his("hist-45", "X-45-2099", "c-45", "h-4", "2026-10-20", "25", "Orden de búsqueda", "Respecto de Persona Nueva Orden"),
    ];
    let incidencias = vec![
        vec![cap, "diary-1", "", "inc-1", "lectura", "BITACORA_ADVERTENCIA", "warning", "Entrada 1: respuesta y fecha del tribunal no concuerdan.", "true"]
            .into_iter().map(String::from).collect::<Vec<_>>(),
    ];
    let zip_bytes = construir_zip(
        &[("registros", REG_ENC, registros), ("bitacoras", BIT_ENC, bitacoras), ("historia_tramites", &his_full, historia)],
        consultas,
        incidencias,
        cap,
    );
    let ruta_zip = dir.join("paquete_real_sim.zip");
    std::fs::write(&ruta_zip, zip_bytes).unwrap();

    let c = correr(&Fuentes { base: ruta_base, capturas: vec![ruta_zip], legado: None, control_previo: None });
    // 1A: acredita 25-10-2026 en W y no emite alerta de entradas sin autoría comprobada.
    let f1 = c.filas.iter().find(|f| f.clave.as_ref().is_some_and(|k| k.ingreso == "ing-1")).unwrap();
    assert_eq!(f1.valores[&Columna::Revision].texto(), "25-10-2026");
    assert!(!c.alertas.iter().any(|a| a.mensaje.contains("sin origen o autoría")), "{:#?}", c.alertas);
    // 2B: RTA singular y plural equivalen y permiten alta automática.
    let f2 = c.filas.iter().find(|f| f.clave.as_ref().is_some_and(|k| k.ingreso == "ing-2")).unwrap();
    assert_eq!(f2.valores[&Columna::Codigo].texto(), "000123");
    // Persona Solo Informe no viene en el paquete comparable: se elimina de CUMPLIMIENTO y pasa a Registros Eliminados.
    assert!(c.filas.iter().all(|f| f.valores[&Columna::Nombre].texto() != "Persona Solo Informe"));
    assert!(c.eliminados.iter().any(|e| e.hoja_origen == "CUMPLIMIENTO" && e.celdas.iter().any(|v| v.texto() == "Persona Solo Informe")));
    // 4A: orden atribuida por raw_json["Nombre"] (Title Case) y raw_json["Desc. Trámite"].
    assert_eq!(f1.valores[&Columna::Orden].texto(), "SI");
    assert_eq!(f2.valores[&Columna::Orden].texto(), "SI");
    // 5C: pestaña NNA con Orden de Busqueda actualizada (solo activas con Q=SI en ESPERA/CUMPLIMIENTO).
    let (ord, _) = c.ordenes.as_ref().unwrap();
    assert_eq!(ord.filas.len(), 3, "encabezado + existente + nueva: {:?}", ord.filas);
    assert_eq!(ord.filas[1][5].texto(), "15", "EDAD actualizada");
    assert_eq!(ord.filas[1][11].texto(), "01-10-2026", "FECHA INICIAL completada si vacía");
    assert_eq!(ord.filas[1][13].texto(), "Unidad Manual", "QUIÉN DILIGENCIA intacto");
    assert_eq!(ord.filas[1][14].texto(), "SI", "PIDE CUENTA actualizado");
    assert_eq!(ord.filas[1][15].texto(), "15-10-2026", "FECHA PIDE CUENTA actualizado");
    assert_eq!(ord.filas[1][19].texto(), "Obs manual intacta", "OBSERVACIONES intacto");
    let nueva = ord.filas.iter().find(|f| f[3].texto() == "Persona Nueva Orden").unwrap();
    assert_eq!(nueva[8].texto(), "X-45-2099", "RIT X");
    assert_eq!(nueva[11].texto(), "02-10-2026", "FECHA INICIAL");
    assert_eq!(nueva[12].texto(), "20-10-2026", "FECHA REITERACIÓN");
    assert_eq!(nueva[17].texto(), "VIGENTE", "ESTADO");
}

#[test]
fn segundo_mes_sin_rut_mantiene_vinculo_y_usa_equivalencias_csv() {
    let dir = temporal("mes2_sin_rut");
    std::fs::write(dir.join("equivalencias_residencias.csv"), "VARIANTE,RESIDENCIA EQUIVALENTE\nCentro Alias Usuario,Aurora\n").unwrap();
    let ruta_base = dir.join("base.xlsx");
    base(&ruta_base, vec![fila("Persona Sin (Apodo) Rut", "SIN DATO", "P-1-2099", "Aurora")], vec![], &["Aurora"]);
    const REG_ENC: &str = "capture_id,query_id,source_system,court_code,court_name,rit_original,cause_id,ingreso_id,person_id,program_id,modality_raw,modality_code,tab,captured_at,original_file,original_sheet,original_row,source_sha256,coverage,record_id,record_type,identity_status,raw_json,normalized_json";
    let sha = "b".repeat(64);
    let capturada = "2026-10-31T15:00:00-03:00";
    let raw = serde_json::json!({
        "RIT": "P-1-2099", "Tribunal": "Juzgado de Concepción", "RUT": "", "Nombre": "Persona Sin Rut", "Derivación": "Centro Alias Usuario",
    }).to_string();
    let reg = vec!["cap-sr", "q1", "RUS", "49", "Juzgado de Concepción", "P-1-2099", "c1", "ing-sr", "p-sr", "pr1", "1", "1", "Cumplimiento", capturada, "f.xls", "H1", "2", &sha, "COMPLETA", "r1", "CUMPLIMIENTO", "VERIFICADA", &raw, &raw]
        .into_iter().map(String::from).collect::<Vec<_>>();
    let q = serde_json::json!({"query_id":"q1","source_system":"RUS","screen":"seguimiento","tab":"Cumplimiento","court_code":"49","court_name":"Juzgado de Concepción","modality_code":"1","coverage":"COMPLETA","captured_at":capturada,"filters_json":"{}","expected_pages":"1","saved_pages":"1","period_from":"","period_to":"","time_zone":"America/Santiago","history_complete":"false","institutional_verified":"false","error":""});
    let zip1 = dir.join("cap1.zip");
    std::fs::write(&zip1, construir_zip(&[("registros", REG_ENC, vec![reg])], vec![q], vec![], "cap-sr")).unwrap();

    let c1 = correr(&Fuentes { base: ruta_base.clone(), capturas: vec![zip1.clone()], legado: None, control_previo: None });
    assert_eq!(c1.vinculos.len(), 1);
    assert_eq!(c1.vinculos[0].0.ids.nombre, "Persona Sin Rut");
    assert_eq!(c1.vinculos[0].0.ids.rut, "0-0");
    assert!(!c1.equivalencias.is_empty());

    // Simular operativo del mes 2 con el nombre ya limpio y RUT 0-0 + control del mes 1.
    let base2 = dir.join("base2.xlsx");
    base(&base2, vec![fila("Persona Sin Rut", "0-0", "P-1-2099", "Aurora")], vec![], &["Aurora"]);
    let ctrl1 = dir.join("control1.xlsx");
    let ins1 = corrida::cargar(&Fuentes { base: ruta_base, capturas: vec![zip1.clone()], legado: None, control_previo: None }).unwrap();
    flow_residencia::salida::control::escribir(&ins1, &c1, "E1", "Op.xlsx", "abc", &ctrl1).unwrap();

    let c2 = correr(&Fuentes { base: base2, capturas: vec![zip1], legado: None, control_previo: Some(ctrl1) });
    assert!(c2.cotejos.iter().any(|x| x.tipo == "VÍNCULO ANTERIOR"), "{:#?}", c2.cotejos);
}

#[test]
fn historia_en_dos_paquetes_no_dispara_discordante_con_person_id_vacio_ni_ventana_vacia() {
    let dir = temporal("historia_dos_paquetes");
    let ruta_base = dir.join("base.xlsx");
    base(
        &ruta_base,
        vec![
            fila("Persona Ficticia Alfa", "11111111-2", "X-10-2099", "Aurora"),
            fila("Persona Ficticia Beta", "22222222-3", "X-20-2099", "Aurora"),
        ],
        vec![],
        &["Aurora"],
    );
    const REG_ENC: &str = "capture_id,query_id,source_system,court_code,court_name,rit_original,cause_id,ingreso_id,person_id,program_id,modality_raw,modality_code,tab,captured_at,original_file,original_sheet,original_row,source_sha256,coverage,record_id,record_type,identity_status,raw_json,normalized_json";
    let his_full = "capture_id,query_id,source_system,court_code,court_name,rit_original,cause_id,ingreso_id,person_id,program_id,modality_raw,modality_code,tab,captured_at,original_file,original_sheet,original_row,source_sha256,coverage,event_id,event_at,time_precision,time_zone,scope,event_type,description,reference,status,document_id,identity_status,folio,stage,annex_visible,raw_json";
    let sha = "c".repeat(64);
    let capturada = "2026-10-31T15:00:00-03:00";

    // Registro verificado con person_id vacío + filtros reales (state, modalidad_nombre, fecha_descarga).
    let raw_reg = serde_json::json!({
        "RIT": "X-10-2099", "Tribunal": "Juzgado de Concepción", "RUT": "11111111-2",
        "Nombre": "Persona Ficticia Alfa", "Derivación": "Aurora",
    }).to_string();
    let mk_reg = |cap: &str| vec![
        vec![cap, "q-cump", "RUS", "49", "Juzgado de Concepción", "X-10-2099", "c-10", "ing-10", "", "p1", "1", "1", "Cumplimiento", capturada, "f.xls", "H1", "2", &sha, "COMPLETA", "r-10", "CUMPLIMIENTO", "VERIFICADA", &raw_reg, &raw_reg]
            .into_iter().map(String::from).collect::<Vec<_>>()
    ];
    let mk_his = |cap: &str, eid: &str, dia: &str, folio: &str, desc: &str| {
        let raw = serde_json::json!({"Folio": folio, "Etapa": "Cumplimiento", "Trámite": "Resolución", "Desc. Trámite": desc, "Referencia": "Sin referencia.", "Fecha Tram": dia}).to_string();
        vec![cap, "hist-1", "RUS", "49", "Juzgado de Concepción", "X-10-2099", "c-10", "", "", "", "1", "1", "Cumplimiento", capturada, "h.html", "Historia", "2", &sha, "COMPLETA", eid, dia, "DIA", "America/Santiago", "CAUSA", "tramite", desc, "Sin referencia.", "", "", "CAUSA", folio, "Cumplimiento", "false", &raw]
            .into_iter().map(String::from).collect::<Vec<_>>()
    };
    let mk_consultas = |hasta: &str| vec![
        serde_json::json!({
            "query_id":"q-cump","source_system":"RUS","screen":"seguimiento","tab":"Cumplimiento","court_code":"49","court_name":"Juzgado de Concepción","modality_code":"1","coverage":"COMPLETA","captured_at":capturada,
            "filters_json":r#"{"tribunal":"49","tab":"Cumplimiento","modality":"1","report":null,"screen":"seguimiento","state":"1","month":null,"year":null,"start":null,"end":null,"tribunal_nombre":"Juzgado de Concepción","modalidad_nombre":"Residencia","fecha_descarga":"2026-10-31T15:00:00-03:00"}"#,
            "expected_pages":"1","saved_pages":"1","period_from":"","period_to":"","time_zone":"America/Santiago","history_complete":"false","institutional_verified":"false","error":""
        }),
        serde_json::json!({
            "query_id":"q-esp","source_system":"RUS","screen":"seguimiento","tab":"Espera","court_code":"49","court_name":"Juzgado de Concepción","modality_code":"1","coverage":"VACIA_COMPROBADA","captured_at":capturada,
            "filters_json":r#"{"tribunal":"49","tab":"Espera","modality":"1","report":null,"screen":"seguimiento","state":"1","month":null,"year":null,"start":null,"end":null,"tribunal_nombre":"Juzgado de Concepción","modalidad_nombre":"Residencia","fecha_descarga":"2026-10-31T15:00:00-03:00"}"#,
            "expected_pages":"1","saved_pages":"1","period_from":"","period_to":"","time_zone":"America/Santiago","history_complete":"false","institutional_verified":"false","error":""
        }),
        serde_json::json!({
            "query_id":"hist-1","source_system":"RUS","screen":"historia_tramites","tab":"","court_code":"49","court_name":"Juzgado de Concepción","modality_code":"1","coverage":"COMPLETA","captured_at":capturada,
            "filters_json":format!(r#"{{"historia_causa":{{"source_system":"RUS","court_code":"49","cause_id":"c-10"}},"ventana":{{"criterio":"4m","desde":"2026-07-01","hasta":"{hasta}"}}}}"#),
            "expected_pages":"1","saved_pages":"1","period_from":"2026-07-01","period_to":hasta,"time_zone":"America/Santiago","history_complete":"false","institutional_verified":"false","error":""
        }),
    ];

    let zip1 = dir.join("p1.zip");
    std::fs::write(&zip1, construir_zip(
        &[("registros", REG_ENC, mk_reg("cap-a")), ("historia_tramites", his_full, vec![mk_his("cap-a", "hist-1-1", "2026-10-05", "50", "Designa abogado")])],
        mk_consultas(""),
        vec![],
        "cap-a",
    )).unwrap();

    // En la segunda captura entró una Orden de búsqueda arriba (hist-1-1) corriendo la fila anterior a hist-1-2.
    let zip2 = dir.join("p2.zip");
    std::fs::write(&zip2, construir_zip(
        &[("registros", REG_ENC, mk_reg("cap-b")), ("historia_tramites", his_full, vec![
            mk_his("cap-b", "hist-1-1", "2026-10-25", "70", "Orden de búsqueda"),
            mk_his("cap-b", "hist-1-2", "2026-10-05", "50", "Designa abogado"),
        ])],
        mk_consultas(""),
        vec![],
        "cap-b",
    )).unwrap();

    let c = correr(&Fuentes { base: ruta_base, capturas: vec![zip1, zip2], legado: None, control_previo: None });
    let alfa = c.filas.iter().find(|f| f.valores[&Columna::Nombre].texto() == "Persona Ficticia Alfa").unwrap();
    assert_eq!(alfa.valores[&Columna::Orden].texto(), "SI", "{:?}", c.alertas);
    assert_eq!(alfa.color, Some(Color::Orden));
    assert!(c.filas.iter().all(|f| f.valores[&Columna::Nombre].texto() != "Persona Ficticia Beta"));
    assert!(c.eliminados.iter().any(|e| e.celdas.iter().any(|v| v.texto() == "Persona Ficticia Beta")), "ausente en listado comparable debe pasar a Registros Eliminados");
}

#[test]
fn sin_historia_usa_bitacoras_acreditadas_y_rellena_encabezados_reales_de_ordenes() {
    let dir = temporal("bitacora_q_y_20_cols");
    let ruta_base = dir.join("base.xlsx");
    let enc_base = vec![
        "NOMBRE NNA", "RUT NNA", "RIT CAUSA", "TRIBUNAL COMPETENTE", "NOMBRE RESIDENCIA",
        "UBICACION JURISDICCIONAL DE LA RESIDENCIA", "JURISDICCION", "NACIONALIDAD", "SEXO",
        "FECHA NACIMIENTO", "EDAD", "CURADOR AD LITEM", "ORDEN DE BÚSQUEDA",
        "FECHA FICHA INDIVIDUAL", "MEDIDA AMBULATORIA", "ÚLTIMA REVISIÓN CSMP",
    ];
    let fila_cierre = vec![
        "Persona Ficticia Cierre", "11111111-2", "X-10-2099", "Juzgado de Concepción", "Residencia Sur",
        "CONCEPCION", "CONCEPCION", "CHILENA", "FEMENINO", "01-11-2010", "15", "CURADOR A", "SI", "", "NO", "",
    ];
    let fila_nueva = vec![
        "Persona Ficticia Apertura", "22222222-3", "X-20-2099", "Juzgado de Concepción", "Residencia Sur",
        "CONCEPCION", "CONCEPCION", "CHILENA", "MASCULINO", "15-03-2012", "14", "CURADOR B", "NO", "", "NO", "",
    ];
    let ord_headers_reales = vec![
        "N°",
        "JURISDICCION",
        "RIT ORDENES DE BUSQUEDA EN CAUSAS \"P\"",
        "RIT ORDENES DE BUSQUEDA EN CAUSAS \"X\"",
        "NOMBRE DEL NNA AFECTO A LA MEDIDA CAUTELAR DECRETADA",
        "RUT NNA",
        "NACIONALIDAD",
        "SEXO DEL NNA",
        "FECHA DE NACIMIENTO",
        "EDAD DEL SUJETO DE PROTECCION AFECTO A ESTA CAUTELAR",
        "CURADOR AD LITEM",
        "JUZGADO QUE DECRETA LA ORDEN DE BUSQUEDA",
        "FECHA EN LA QUE SE DECRETA LA MEDIDA CAUTELAR DE ORDEN DE BUSQUEDA POR PRIMERA VEZ",
        "ULTIMA FECHA EN LA QUE SE MANTIENE Y/O REITERA LA ORDEN DE BUSQUEDA",
        "QUIEN DILIGENCIA LA MEDIDA DE ORDEN DE BUSQUEDA",
        "NUMERO DE PIDE CUENTA AL ORGANO POLICIAL ENCARGADO DE LA ORDEN DE BUSQUEDA",
        "NOMBRE DE LA RESIDENCIA EN LA QUE ESTA INGRESADO EL NNA",
        "JURISDICCION DE EMPLAZAMIENTO DE LA RESIDENCIA",
        "CAUSAL QUE ORIGINO LA ORDEN DE BUSQUEDA",
        "ESTADO DE LA MEDIDA EN RUS (ESPERA-CUMPLIMIENTO)",
    ];
    libro(&ruta_base, &[
        ("CUMPLIMIENTO", vec![enc_base.clone(), fila_cierre, fila_nueva]),
        ("ESPERA", vec![enc_base]),
        ("NNA con Orden de Busqueda", vec![ord_headers_reales]),
        ("RES-CUPOS-M.EDAD-EMB. PEND", vec![
            vec!["NOMBRE RESIDENCIA", "CÓDIGO MEJOR NIÑEZ", "TIPO RESIDENCIA"],
            vec!["Residencia Sur", "000321", "RESIDENCIA"],
        ]),
    ]);

    const REG_ENC: &str = "capture_id,query_id,source_system,court_code,court_name,rit_original,cause_id,ingreso_id,person_id,program_id,modality_raw,modality_code,tab,captured_at,original_file,original_sheet,original_row,source_sha256,coverage,record_id,record_type,identity_status,raw_json,normalized_json";
    const BIT_ENC: &str = "capture_id,query_id,source_system,court_code,court_name,rit_original,cause_id,ingreso_id,person_id,program_id,modality_raw,modality_code,tab,captured_at,original_file,original_sheet,original_row,source_sha256,coverage,event_id,event_at,time_precision,time_zone,origin,origin_verified,author,event_type,text,response,response_at,identity_status";
    let sha = "d".repeat(64);
    let cap = "cap-bit-q";
    let capturada = "2026-12-01T13:00:00-03:00";
    let mk_reg = |qid: &str, rit: &str, causa: &str, ing: &str, per: &str, nom: &str, rut: &str| {
        let raw = serde_json::json!({
            "RIT": rit, "TRIBUNAL": "Juzgado de Concepción", "RUT": rut, "NOMBRE": nom, "DERIVACIÓN": "Residencia Sur",
        }).to_string();
        vec![cap, qid, "RUS", "49", "Juzgado de Concepción", rit, causa, ing, per, "p1", "1", "1", "Cumplimiento", capturada, "f.xls", "H1", "2", &sha, "COMPLETA", ing, "CUMPLIMIENTO", "VERIFICADA", &raw, &raw]
            .into_iter().map(String::from).collect::<Vec<_>>()
    };
    let mk_bit = |qid: &str, rit: &str, causa: &str, ing: &str, eid: &str, dia: &str, txt: &str| {
        vec![cap, qid, "RUS", "49", "Juzgado de Concepción", rit, causa, ing, "", "", "", "", "BITACORAS", capturada, "b.html", "TablaInforme", "2", &sha, "PARCIAL", eid, dia, "DIA", "America/Santiago", "CENTRO", "true", "Centro", "Al tribunal", txt, "", "", "VERIFICADA"]
            .into_iter().map(String::from).collect::<Vec<_>>()
    };
    let consultas = vec![
        serde_json::json!({"query_id":"q-cump","source_system":"RUS","screen":"seguimiento","tab":"Cumplimiento","court_code":"49","court_name":"Juzgado de Concepción","modality_code":"1","coverage":"COMPLETA","captured_at":capturada,"filters_json":r#"{"screen":"seguimiento","tab":"Cumplimiento","tribunal":"49","modality":"1"}"#,"expected_pages":"1","saved_pages":"1","period_from":"","period_to":"","time_zone":"America/Santiago","history_complete":"false","institutional_verified":"false","error":""}),
        serde_json::json!({"query_id":"q-esp","source_system":"RUS","screen":"seguimiento","tab":"Espera","court_code":"49","court_name":"Juzgado de Concepción","modality_code":"1","coverage":"VACIA_COMPROBADA","captured_at":capturada,"filters_json":r#"{"screen":"seguimiento","tab":"Espera","tribunal":"49","modality":"1"}"#,"expected_pages":"1","saved_pages":"1","period_from":"","period_to":"","time_zone":"America/Santiago","history_complete":"false","institutional_verified":"false","error":""}),
        serde_json::json!({"query_id":"diary-1","source_system":"RUS","screen":"bitacoras","tab":"BITACORAS","court_code":"49","court_name":"Juzgado de Concepción","modality_code":"","coverage":"PARCIAL","captured_at":capturada,"filters_json":r#"{"remote_identity":{"source_system":"RUS","court_code":"49","cause_id":"c-1","ingreso_id":"ing-1"}}"#,"expected_pages":"1","saved_pages":"1","period_from":"","period_to":"","time_zone":"America/Santiago","history_complete":"false","institutional_verified":"false","error":""}),
        serde_json::json!({"query_id":"diary-2","source_system":"RUS","screen":"bitacoras","tab":"BITACORAS","court_code":"49","court_name":"Juzgado de Concepción","modality_code":"","coverage":"PARCIAL","captured_at":capturada,"filters_json":r#"{"remote_identity":{"source_system":"RUS","court_code":"49","cause_id":"c-2","ingreso_id":"ing-2"}}"#,"expected_pages":"1","saved_pages":"1","period_from":"","period_to":"","time_zone":"America/Santiago","history_complete":"false","institutional_verified":"false","error":""}),
    ];
    let registros = vec![
        mk_reg("q-cump", "X-10-2099", "c-1", "ing-1", "p-1", "Persona Ficticia Cierre", "11111111-2"),
        mk_reg("q-cump", "X-20-2099", "c-2", "ing-2", "p-2", "Persona Ficticia Apertura", "22222222-3"),
    ];
    let bitacoras = vec![
        mk_bit("diary-1", "X-10-2099", "c-1", "ing-1", "diary-0-10", "2026-11-23", "Se hace presente en resolución de fecha 30 de octubre de 2026 (folio 1470), se decretó orden de búsqueda. Posteriormente, en resolución de fecha 10 de noviembre de 2026 (folio 1476), se dejó sin efecto la búsqueda."),
        mk_bit("diary-2", "X-20-2099", "c-2", "ing-2", "diary-1-20", "2026-11-23", "Se hace presente que en resolución de fecha 4 de noviembre de 2026 (folio 309), se decretó orden de búsqueda."),
    ];
    let zip_path = dir.join("sin_hist.zip");
    std::fs::write(&zip_path, construir_zip(
        &[("registros", REG_ENC, registros), ("bitacoras", BIT_ENC, bitacoras)],
        consultas,
        vec![],
        cap,
    )).unwrap();

    let insumos = corrida::cargar(&Fuentes { base: ruta_base, capturas: vec![zip_path], legado: None, control_previo: None }).unwrap();
    let c = corrida::evaluar(&insumos, "2026-12-01".parse().unwrap(), &Operador::default()).unwrap();

    let f_cierre = c.filas.iter().find(|f| f.valores[&Columna::Nombre].texto() == "Persona Ficticia Cierre").unwrap();
    assert_eq!(f_cierre.valores[&Columna::Orden].texto(), "NO");
    assert_eq!(f_cierre.color, None);

    let f_nueva = c.filas.iter().find(|f| f.valores[&Columna::Nombre].texto() == "Persona Ficticia Apertura").unwrap();
    assert_eq!(f_nueva.valores[&Columna::Orden].texto(), "SI");
    assert_eq!(f_nueva.color, Some(Color::Orden));
    assert!(f_nueva.regla_alerta.contains("bitácora del Centro"), "{}", f_nueva.regla_alerta);

    let (ord, _) = c.ordenes.as_ref().unwrap();
    assert_eq!(ord.filas.len(), 2, "encabezado + única orden vigente: {:?}", ord.filas);
    let fila_ord = &ord.filas[1];
    assert_eq!(fila_ord[1].texto(), "CONCEPCION");
    assert_eq!(fila_ord[3].texto(), "X-20-2099");
    assert_eq!(fila_ord[4].texto(), "Persona Ficticia Apertura");
    assert_eq!(fila_ord[5].texto(), "22222222-3");
    assert_eq!(fila_ord[6].texto(), "CHILENA");
    assert_eq!(fila_ord[7].texto(), "MASCULINO");
    assert_eq!(fila_ord[8].texto(), "15-03-2012");
    assert_eq!(fila_ord[9].texto(), "14");
    assert_eq!(fila_ord[10].texto(), "CURADOR B");
    assert_eq!(fila_ord[11].texto(), "Juzgado de Concepción");
    assert_eq!(fila_ord[12].texto(), "04-11-2026");
    assert_eq!(fila_ord[15].texto(), "0");
    assert_eq!(fila_ord[16].texto(), "Residencia Sur");
    assert_eq!(fila_ord[17].texto(), "CONCEPCION");
    assert_eq!(fila_ord[19].texto(), "CUMPLIMIENTO");
}

#[test]
fn regla_n_rit_autocompletado_gestion_overrides_y_depuracion_ordenes() {
    let dir = temporal("mejoras_integrales");
    let ruta_base = dir.join("base.xlsx");
    let titulos = vec![
        "N°", "NOMBRE RESIDENCIA", "CÓDIGO MEJOR NIÑEZ", "NOMBRE NNA", "RUT NNA", "RIT CAUSA",
        "FECHA NACIMIENTO", "EDAD", "SEXO", "NACIONALIDAD", "TRIBUNAL COMPETENTE", "80 BIS",
        "CURADOR", "TIPO MEDIDA", "ORDEN DE BÚSQUEDA", "MEDIDA AMBULATORIA", "ÚLTIMA REVISIÓN CSMP",
    ];
    let ord_headers = vec![
        "N°", "JURISDICCIÓN", "TRIBUNAL", "NOMBRE NNA", "RUT NNA", "EDAD", "SEXO", "RIT P", "RIT X",
        "NOMBRE RESIDENCIA", "CÓDIGO MEJOR NIÑEZ", "FECHA INICIAL", "FECHA REITERACIÓN", "QUIÉN DILIGENCIA",
        "PIDE CUENTA", "FECHA PIDE CUENTA", "CAUSAL", "ESTADO", "FECHA TÉRMINO", "OBSERVACIONES",
    ];
    let f_p_vacio = vec![
        "1", "Residencia Sur", "000010", "Persona Cautelar", "11111111-2", "P-10-2099",
        "15-12-2008", "17", "", "", "Juzgado de Concepción", "NO", "", "", "NO", "NO", "",
    ];
    let f_x_conflicto = vec![
        "2", "Residencia Sur", "000010", "Persona Definitiva", "22222222-3", "X-20-2099",
        "01-01-2012", "14", "FEMENINO", "CHILENA", "Juzgado de Concepción", "SI", "CURADOR A", "CAUTELAR", "SI", "NO", "",
    ];
    let f_ausente = vec![
        "3", "Residencia Sur", "000010", "Persona Egresada", "33333333-4", "X-30-2099",
        "01-01-2011", "15", "MASCULINO", "CHILENA", "Juzgado de Concepción", "NO", "CURADOR B", "DEFINITIVA", "SI", "NO", "",
    ];
    let ord_1 = vec![
        "1", "CONCEPCION", "Juzgado de Concepción", "Persona Cautelar", "11111111-2", "17", "FEMENINO", "P-10-2099", "",
        "Residencia Sur", "000010", "01-10-2026", "", "Unidad A", "NO", "", "Causal", "VIGENTE", "", "Obs 1",
    ];
    let ord_2_cerrada = vec![
        "2", "CONCEPCION", "Juzgado de Concepción", "Persona Definitiva", "22222222-3", "14", "FEMENINO", "", "X-20-2099",
        "Residencia Sur", "000010", "01-09-2026", "", "Unidad B", "NO", "", "Causal", "VIGENTE", "", "Obs 2",
    ];
    let ord_3_egresada = vec![
        "3", "CONCEPCION", "Juzgado de Concepción", "Persona Egresada", "33333333-4", "15", "MASCULINO", "", "X-30-2099",
        "Residencia Sur", "000010", "01-08-2026", "", "Unidad C", "NO", "", "Causal", "VIGENTE", "", "Obs 3",
    ];
    libro(&ruta_base, &[
        ("CUMPLIMIENTO", vec![titulos.clone(), f_p_vacio, f_x_conflicto, f_ausente]),
        ("ESPERA", vec![titulos]),
        ("NNA con Orden de Busqueda", vec![ord_headers, ord_1, ord_2_cerrada, ord_3_egresada]),
        ("RES-CUPOS-M.EDAD-EMB. PEND", vec![
            vec!["NOMBRE RESIDENCIA", "CÓDIGO MEJOR NIÑEZ", "TIPO RESIDENCIA", "UBICACIÓN", "JURISDICCIÓN"],
            vec!["Residencia Sur", "000010", "RESIDENCIA", "CONCEPCION", "CONCEPCION"],
        ]),
    ]);

    const REG_ENC: &str = "capture_id,query_id,source_system,court_code,court_name,rit_original,cause_id,ingreso_id,person_id,program_id,modality_raw,modality_code,tab,captured_at,original_file,original_sheet,original_row,source_sha256,coverage,record_id,record_type,identity_status,raw_json,normalized_json";
    const BIT_ENC: &str = "capture_id,query_id,source_system,court_code,court_name,rit_original,cause_id,ingreso_id,person_id,program_id,modality_raw,modality_code,tab,captured_at,original_file,original_sheet,original_row,source_sha256,coverage,event_id,event_at,time_precision,time_zone,origin,origin_verified,author,event_type,text,response,response_at,identity_status";
    const CAL_ENC: &str = "capture_id,query_id,source_system,court_code,court_name,rit_original,cause_id,ingreso_id,person_id,program_id,modality_raw,modality_code,tab,captured_at,original_file,original_sheet,original_row,source_sha256,coverage,calendar_id,event_at,event_type,status,association,raw_json,normalized_json";

    let raw1 = serde_json::json!({
        "RIT": "P-10-2099", "TRIBUNAL": "Juzgado de Concepción", "NOMBRE": "Persona Cautelar",
        "RUT": "11111111-2", "DERIVACIÓN": "Residencia Sur", "FEC. NACIMIENTO": "15-12-2008",
        "SEXO": "F", "NACIONALIDAD": "CHILENA / CHILE", "80 BIS": "SI", "CURADOR": "Programa Mi Abogado Bio Bio",
        "FEC. EGRESO PROYECTADO": "10-11-2026"
    }).to_string();
    let raw2 = serde_json::json!({
        "RIT": "X-20-2099", "TRIBUNAL": "Juzgado de Concepción", "NOMBRE": "Persona Definitiva",
        "RUT": "22222222-3", "DERIVACIÓN": "Residencia Sur", "FEC. NACIMIENTO": "01-01-2012",
        "SEXO": "F", "NACIONALIDAD": "CHILENA", "80 BIS": "SI", "CURADOR": "CURADOR A",
        "FEC. EGRESO PROYECTADO": "20-10-2026"
    }).to_string();

    let sha = "a".repeat(64);
    let reg1 = vec![
        "cap-m".into(), "q-seg-c".into(), "RUS".into(), "T1".into(), "Juzgado de Concepción".into(), "P-10-2099".into(),
        "c-10".into(), "ing-10".into(), "p-10".into(), "pr-1".into(), "1".into(), "1".into(), "Cumplimiento".into(),
        "2026-10-31T10:00:00Z".into(), "f.xlsx".into(), "s".into(), "1".into(), sha.clone(), "COMPLETA".into(),
        "r-10".into(), "CUMPLIMIENTO".into(), "VERIFICADA".into(), raw1, "{}".into(),
    ];
    let reg2 = vec![
        "cap-m".into(), "q-seg-c".into(), "RUS".into(), "T1".into(), "Juzgado de Concepción".into(), "X-20-2099".into(),
        "c-20".into(), "ing-20".into(), "p-20".into(), "pr-1".into(), "1".into(), "1".into(), "Cumplimiento".into(),
        "2026-10-31T10:00:00Z".into(), "f.xlsx".into(), "s".into(), "2".into(), sha.clone(), "COMPLETA".into(),
        "r-20".into(), "CUMPLIMIENTO".into(), "VERIFICADA".into(), raw2, "{}".into(),
    ];
    let bit1 = vec![
        "cap-m".into(), "q-bit-10".into(), "RUS".into(), "T1".into(), "Juzgado de Concepción".into(), "P-10-2099".into(),
        "c-10".into(), "ing-10".into(), "p-10".into(), "pr-1".into(), "1".into(), "1".into(), "Cumplimiento".into(),
        "2026-10-31T10:00:00Z".into(), "f.xlsx".into(), "s".into(), "1".into(), sha.clone(), "COMPLETA".into(),
        "ev-10".into(), "2026-10-20".into(), "DIA".into(), "America/Santiago".into(), "CENTRO".into(), "true".into(), "Centro".into(), "Al tribunal".into(),
        "Se despacha orden de búsqueda por fuga y se evalúa prórroga de medida.".into(), "".into(), "".into(), "VERIFICADA".into(),
    ];
    let bit2 = vec![
        "cap-m".into(), "q-bit-20".into(), "RUS".into(), "T1".into(), "Juzgado de Concepción".into(), "X-20-2099".into(),
        "c-20".into(), "ing-20".into(), "p-20".into(), "pr-1".into(), "1".into(), "1".into(), "Cumplimiento".into(),
        "2026-10-31T10:00:00Z".into(), "f.xlsx".into(), "s".into(), "2".into(), sha.clone(), "COMPLETA".into(),
        "ev-20".into(), "2026-10-25".into(), "DIA".into(), "America/Santiago".into(), "CENTRO".into(), "true".into(), "Centro".into(), "Al tribunal".into(),
        "Tribunal deja sin efecto orden de búsqueda; proceso de pre egreso.".into(), "".into(), "".into(), "VERIFICADA".into(),
    ];
    let cal1 = vec![
        "cap-m".into(), "q-cal-10".into(), "RUS".into(), "T1".into(), "Juzgado de Concepción".into(), "P-10-2099".into(),
        "c-10".into(), "ing-10".into(), "p-10".into(), "pr-1".into(), "1".into(), "1".into(), "Cumplimiento".into(),
        "2026-10-31T10:00:00Z".into(), "f.xlsx".into(), "s".into(), "1".into(), sha, "COMPLETA".into(),
        "cal-1".into(), "2026-10-15".into(), "INFORME_PROYECTADO".into(), "PENDIENTE".into(), "VERIFICADA".into(), "{}".into(), "{}".into(),
    ];
    let consultas = vec![
        serde_json::json!({
            "query_id": "q-seg-c", "source_system": "RUS", "screen": "seguimiento", "tab": "Cumplimiento",
            "court_code": "T1", "court_name": "Juzgado de Concepción", "modality_code": "1", "coverage": "COMPLETA",
            "captured_at": "2026-10-31T10:00:00Z", "filters_json": "{}",
            "expected_pages": "1", "saved_pages": "1", "period_from": "", "period_to": "",
            "time_zone": "America/Santiago", "history_complete": "false", "institutional_verified": "false", "error": ""
        }),
        serde_json::json!({
            "query_id": "q-seg-e", "source_system": "RUS", "screen": "seguimiento", "tab": "Espera",
            "court_code": "T1", "court_name": "Juzgado de Concepción", "modality_code": "1", "coverage": "VACIA_COMPROBADA",
            "captured_at": "2026-10-31T10:00:00Z", "filters_json": "{}",
            "expected_pages": "1", "saved_pages": "1", "period_from": "", "period_to": "",
            "time_zone": "America/Santiago", "history_complete": "false", "institutional_verified": "false", "error": ""
        }),
        serde_json::json!({
            "query_id": "q-bit-10", "source_system": "RUS", "screen": "bitacoras", "tab": "Cumplimiento",
            "court_code": "T1", "court_name": "Juzgado de Concepción", "modality_code": "1", "coverage": "COMPLETA",
            "captured_at": "2026-10-31T10:00:00Z",
            "filters_json": r#"{"remote_identity":{"source_system":"RUS","court_code":"T1","cause_id":"c-10","ingreso_id":"ing-10"}}"#,
            "expected_pages": "1", "saved_pages": "1", "period_from": "", "period_to": "",
            "time_zone": "America/Santiago", "history_complete": "false", "institutional_verified": "false", "error": ""
        }),
        serde_json::json!({
            "query_id": "q-bit-20", "source_system": "RUS", "screen": "bitacoras", "tab": "Cumplimiento",
            "court_code": "T1", "court_name": "Juzgado de Concepción", "modality_code": "1", "coverage": "COMPLETA",
            "captured_at": "2026-10-31T10:00:00Z",
            "filters_json": r#"{"remote_identity":{"source_system":"RUS","court_code":"T1","cause_id":"c-20","ingreso_id":"ing-20"}}"#,
            "expected_pages": "1", "saved_pages": "1", "period_from": "", "period_to": "",
            "time_zone": "America/Santiago", "history_complete": "false", "institutional_verified": "false", "error": ""
        }),
        serde_json::json!({
            "query_id": "q-cal-10", "source_system": "RUS", "screen": "calendario_ingreso", "tab": "Cumplimiento",
            "court_code": "T1", "court_name": "Juzgado de Concepción", "modality_code": "1", "coverage": "COMPLETA",
            "captured_at": "2026-10-31T10:00:00Z", "filters_json": "{}",
            "expected_pages": "1", "saved_pages": "1", "period_from": "", "period_to": "",
            "time_zone": "America/Santiago", "history_complete": "false", "institutional_verified": "false", "error": ""
        }),
    ];
    let ruta_zip = dir.join("paquete_mejoras.zip");
    std::fs::write(&ruta_zip, construir_zip(
        &[("registros", REG_ENC, vec![reg1, reg2]), ("bitacoras", BIT_ENC, vec![bit1, bit2]), ("calendarios", CAL_ENC, vec![cal1])],
        consultas,
        vec![],
        "cap-m",
    )).unwrap();

    let insumos = corrida::cargar(&Fuentes { base: ruta_base, capturas: vec![ruta_zip], legado: None, control_previo: None }).unwrap();
    let c = corrida::evaluar(&insumos, corte(), &Operador::default()).unwrap();

    // 1. Persona Egresada ausente: eliminada de CUMPLIMIENTO y movida a c.eliminados.
    assert_eq!(c.filas.len(), 2);
    assert!(c.eliminados.iter().any(|e| e.hoja_origen == "CUMPLIMIENTO" && e.celdas.iter().any(|v| v.texto() == "Persona Egresada")));

    // 2. Regla N por RIT (P=CAUTELAR con alerta, X=DEFINITIVA en conflicto -> Revisar).
    let f1 = c.filas.iter().find(|f| f.valores[&Columna::Nombre].texto() == "Persona Cautelar").unwrap();
    let f2 = c.filas.iter().find(|f| f.valores[&Columna::Nombre].texto() == "Persona Definitiva").unwrap();
    assert_eq!(f1.valores[&Columna::TipoMedida].texto(), "CAUTELAR");
    assert!(c.alertas.iter().any(|a| a.codigo == "REVISAR_N" && a.destino == Some((f1.estado, f1.fila))));
    assert_eq!(f2.valores[&Columna::TipoMedida].texto(), "CAUTELAR");
    let dec_n2 = c.decisiones.iter().find(|d| d.destino == (f2.estado, f2.fila) && d.campo == "N").unwrap();
    assert_eq!((dec_n2.resultado.accion, dec_n2.resultado.propuesto.texto().as_str()), (Accion::Revisar, "DEFINITIVA"));

    // 3. Autocompletado silencioso en fila existente (Sexo, Nacionalidad, 80 BIS NO->SI, Curador).
    assert_eq!(f1.valores[&Columna::Sexo].texto(), "FEMENINO");
    assert_eq!(f1.valores[&Columna::Nacionalidad].texto(), "CHILENA");
    assert_eq!(f1.valores[&Columna::Ochenta].texto(), "SI");
    assert_eq!(f1.valores[&Columna::Curador].texto(), "PROGRAMA MI ABOGADO");

    // 4. Q se actualiza aplicando SI (f1) y NO (f2) con alerta de cambio; hoja NNA con Orden de Busqueda depura f2 y f3!
    assert_eq!(f1.valores[&Columna::Orden].texto(), "SI");
    assert_eq!(f2.valores[&Columna::Orden].texto(), "NO");
    let (ord, _) = c.ordenes.as_ref().unwrap();
    assert_eq!(ord.filas.len(), 2, "solo encabezado + Persona Cautelar con Q=SI: {:?}", ord.filas);
    assert_eq!(ord.filas[1][0].texto(), "1", "renumerado secuencial");
    assert_eq!(ord.filas[1][3].texto(), "Persona Cautelar");
    assert_eq!(c.eliminados.iter().filter(|e| e.hoja_origen == "NNA con Orden de Busqueda").count(), 2);

    // 5. Extractos, señales y gestión (medida vencida/próxima, calendario pendiente, 18 años en <=90d).
    assert!(!c.extractos_evidencia.get(&(f1.estado, f1.fila)).unwrap().is_empty());
    assert!(c.senales_bitacora.get(&(f1.estado, f1.fila)).unwrap().iter().any(|s| s.etiqueta == "Prórroga" || s.etiqueta == "Fuga / Abandono"));
    assert!(c.gestion.iter().any(|g| g.categoria == "Informe vencido"));
    assert!(c.gestion.iter().any(|g| g.categoria == "Medida vencida"));
    assert!(c.gestion.iter().any(|g| g.categoria == "Medida por vencer (<=30d)"));
    assert!(c.gestion.iter().any(|g| g.categoria == "Próxima mayoría de edad (<=90d)"));

    // 6. Overrides del operador en N y Q.
    use flow_residencia::valor::Valor;
    let mut op = Operador::default();
    op.ajustes.insert((corrida::id_ajuste_fila(f2), "N".into()), (Valor::Texto("DEFINITIVA".into()), "Verificado en causa".into()));
    op.ajustes.insert((corrida::id_ajuste_fila(f1), "Q".into()), (Valor::Texto("NO".into()), "Sin efecto reciente".into()));
    let c2 = corrida::evaluar(&insumos, corte(), &op).unwrap();
    let f2_adj = c2.filas.iter().find(|f| f.valores[&Columna::Nombre].texto() == "Persona Definitiva").unwrap();
    let f1_adj = c2.filas.iter().find(|f| f.valores[&Columna::Nombre].texto() == "Persona Cautelar").unwrap();
    assert_eq!(f2_adj.valores[&Columna::TipoMedida].texto(), "DEFINITIVA");
    assert_eq!(f1_adj.valores[&Columna::Orden].texto(), "NO");
    assert_eq!(c2.ordenes.as_ref().unwrap().0.filas.len(), 1, "sin Q=SI solo queda el encabezado");
}

/// Brecha con la planilla institucional (análisis del 17-12-2026): enlace por RUT y RIT con otra residencia,
/// comuna al final del nombre, grafía del catálogo, curador por categoría, W sin autoría acreditada, I en filas
/// sin enlace y valores por defecto de las altas.
#[test]
fn brecha_planilla_final_enlace_residencia_curador_w_i_y_altas() {
    let dir = temporal("brecha_final");
    let ruta_base = dir.join("base.xlsx");
    let enc = vec![
        "NOMBRE NNA", "RUT NNA", "RIT CAUSA", "TRIBUNAL COMPETENTE", "NOMBRE RESIDENCIA", "COD/ MEJOR NINEZ",
        "TIPO RESIDENCIA", "UBICACION JURISDICCIONAL DE LA RESIDENCIA", "NACIONALIDAD", "FECHA NACIMIENTO", "EDAD",
        "CURADOR AD LITEM", "POSEE ORDEN DE BUSQUEDA", "POSEE MEDIDA AMBULATORIA (SI - NO)",
        "ULTIMA REVISION DE MEDIDA POR EL CSMP (fecha bitacora)", "NNA EN PROCESO DE SUSCEPTIBILIDAD O ADOPCION (SI - NO)",
        "RIT CAUSA A", "NNA CON PRE-EGRESO",
    ];
    let fila = |nombre: &'static str, rut: &'static str, rit: &'static str, res: &'static str, curador: &'static str| {
        vec![nombre, rut, rit, "JF CONCEPCION", res, "", "OCA", "CONCEPCION", "CHILENA", "01-12-2010", "14", curador, "NO", "NO", "28-10-2026", "NO", "N/A", "NO"]
    };
    // 17-12 (pendientes §12–§14): L en femenino, L con un sexo, candidatos a Migrantes e Y en ESPERA con Q=SI.
    let con_l = |mut f: Vec<&'static str>, l: &'static str| { f[8] = l; f };
    let mut enc_esp = enc.clone();
    enc_esp.push("JUSTIFICACIÓN ESPERA");
    let mut espera = fila("Persona Ficticia Espera", "66666666-7", "X-6-2099", "RTA - Boreal", "NO POSEE");
    espera[12] = "SI";
    espera.push("LE REAL");
    libro(&ruta_base, &[
        ("CUMPLIMIENTO", vec![
            enc.clone(),
            con_l(fila("Persona Ficticia Comuna", "11111111-2", "X-1-2099", "RVA - Aurora Central", "PROGRAMA MI ABOGADO"), "PERUANO"),
            fila("Persona Ficticia Traslado", "22222222-3", "X-2-2099", "RTA - Boreal", "PROGRAMA MI ABOGADO"),
            con_l(fila("Persona Ficticia Sin Enlace", "33333333-4", "X-3-2099", "RTA - Boreal", "PROGRAMA MI ABOGADO"), "FEMENINO"),
            con_l(fila("Persona Ficticia Grafia", "44444444-5", "X-4-2099", "REM - Ayelen", "(12345678-9)ABOGADA FICTICIA"), "VENEZOLANO"),
        ]),
        ("ESPERA", vec![enc_esp.clone(), espera]),
        ("NNA Migrantes", vec![vec!["NOMBRE NNA", "RUT NNA", "RED FAMILIAR"], vec!["Persona Ficticia Grafia", "44444444-5", ""]]),
        ("RES-CUPOS-M.EDAD-EMB. PEND", vec![
            vec!["NOMBRE RESIDENCIA", "CÓDIGO MEJOR NIÑEZ", "TIPO RESIDENCIA"],
            vec!["RVA - Aurora Central", "000101", "OCA"],
            vec!["RTA - Boreal", "000102", "OCA"],
            vec!["RTA - Austral", "000103", "AADD"],
            vec!["REM - Ayelén", "000104", "OCA"],
        ]),
    ]);

    const REG_ENC: &str = "capture_id,query_id,source_system,court_code,court_name,rit_original,cause_id,ingreso_id,person_id,program_id,modality_raw,modality_code,tab,captured_at,original_file,original_sheet,original_row,source_sha256,coverage,record_id,record_type,identity_status,raw_json,normalized_json";
    const BIT_ENC: &str = "capture_id,query_id,source_system,court_code,court_name,rit_original,cause_id,ingreso_id,person_id,program_id,modality_raw,modality_code,tab,captured_at,original_file,original_sheet,original_row,source_sha256,coverage,event_id,event_at,time_precision,time_zone,origin,origin_verified,author,event_type,text,response,response_at,identity_status";
    let sha = "e".repeat(64);
    let cap = "cap-brecha";
    let capturada = "2026-11-30T15:00:00-03:00";
    let tribunal = "Juzgado de Familia Concepción";
    let mk_reg = |rit: &str, causa: &str, ing: &str, nom: &str, rut: &str, deriv: &str, curador: &str| {
        let raw = serde_json::json!({"RIT": rit, "TRIBUNAL": tribunal, "RUT": rut, "NOMBRE": nom, "DERIVACIÓN": deriv, "CURADOR": curador}).to_string();
        vec![cap, "q-cump", "RUS", "49", tribunal, rit, causa, ing, "", "p1", "1", "1", "Cumplimiento", capturada, "f.xls", "H1", "2", &sha, "COMPLETA", ing, "CUMPLIMIENTO", "VERIFICADA", &raw, &raw]
            .into_iter().map(String::from).collect::<Vec<_>>()
    };
    let registros = vec![
        mk_reg("X-1-2099", "c-1", "ing-1", "Persona Ficticia Comuna", "11111111-2", "RVA AURORA CENTRAL CONCEPCION", "PROGRAMA MI ABOGADO"),
        mk_reg("X-2-2099", "c-2", "ing-2", "Persona Ficticia Traslado", "22222222-3", "RTA - Austral", "LA NIÑEZ Y ADOLESCENCIA SE DEFIENDE"),
        // Mismo RUT, otro RIT: aparece en la fuente pero no se enlaza.
        mk_reg("X-9-2099", "c-9", "ing-9", "Persona Ficticia Sin Enlace", "33333333-4", "RTA - Boreal", ""),
        mk_reg("X-4-2099", "c-4", "ing-4", "Persona Ficticia Grafia", "44444444-5", "REM - Ayelén", ""),
        mk_reg("X-5-2099", "c-5", "ing-5", "Persona Ficticia Alta", "55555555-6", "RTA - Austral", ""),
        mk_reg("X-6-2099", "c-6", "ing-6", "Persona Ficticia Espera", "66666666-7", "RTA - Boreal", "")
            .into_iter()
            .map(|v| match v.as_str() { "q-cump" => "q-esp".into(), "Cumplimiento" => "Espera".into(), "CUMPLIMIENTO" => "ESPERA".into(), _ => v })
            .collect(),
    ];
    let bitacoras = vec![
        // Sin origen ni autoría comprobados: igual cuenta como la revisión del mes.
        vec![cap, "diary-1", "RUS", "49", tribunal, "X-1-2099", "c-1", "ing-1", "", "", "", "", "BITACORAS", capturada, "b.html", "TablaInforme", "2", &sha, "COMPLETA", "diary-1-1", "2026-11-25", "DIA", "America/Santiago", "DESCONOCIDO", "false", "", "Al tribunal", "Revisión mensual de la medida.", "", "", "VERIFICADA"]
            .into_iter().map(String::from).collect::<Vec<_>>(),
    ];
    let listado = |tab: &str, cobertura: &str| serde_json::json!({
        "query_id": if tab == "Espera" { "q-esp" } else { "q-cump" },"source_system":"RUS","screen":"seguimiento","tab":tab,"court_code":"49","court_name":tribunal,"modality_code":"1","coverage":cobertura,"captured_at":capturada,
        "filters_json":format!(r#"{{"tribunal":"49","tab":"{tab}","modality":"1","screen":"seguimiento","state":"1","tribunal_nombre":"{tribunal}","modalidad_nombre":"Residencia","fecha_descarga":"{capturada}"}}"#),
        "expected_pages":"1","saved_pages":"1","period_from":"","period_to":"","time_zone":"America/Santiago","history_complete":"false","institutional_verified":"false","error":""
    });
    let consultas = vec![
        listado("Cumplimiento", "COMPLETA"),
        listado("Espera", "COMPLETA"),
        serde_json::json!({"query_id":"diary-1","source_system":"RUS","screen":"bitacoras","tab":"BITACORAS","court_code":"49","court_name":tribunal,"modality_code":"","coverage":"COMPLETA","captured_at":capturada,"filters_json":r#"{"remote_identity":{"source_system":"RUS","court_code":"49","cause_id":"c-1","ingreso_id":"ing-1"}}"#,"expected_pages":"1","saved_pages":"1","period_from":"","period_to":"","time_zone":"America/Santiago","history_complete":"false","institutional_verified":"false","error":""}),
    ];
    let zip = dir.join("brecha.zip");
    std::fs::write(&zip, construir_zip(&[("registros", REG_ENC, registros), ("bitacoras", BIT_ENC, bitacoras)], consultas, vec![], cap)).unwrap();

    let insumos = corrida::cargar(&Fuentes { base: ruta_base, capturas: vec![zip], legado: None, control_previo: None }).unwrap();
    let c = corrida::evaluar(&insumos, "2026-11-30".parse().unwrap(), &Operador::default()).unwrap();
    let fila_de = |nombre: &str| c.filas.iter().find(|f| f.valores[&Columna::Nombre].texto() == nombre).unwrap_or_else(|| panic!("{nombre}: {:#?}", c.alertas));
    let enlazadas = |nombre: &str| c.cotejos.iter().any(|x| x.tipo == "EXACTO" && x.detalle.contains(nombre));

    assert_eq!(c.filas.len(), 6, "5 de la base y 1 alta");
    assert!(!c.alertas.iter().any(|a| a.codigo == "RESIDENCIA_SIN_EQUIVALENCIA"), "{:#?}", c.alertas);
    // Comuna al final del nombre de la derivación.
    let comuna = fila_de("Persona Ficticia Comuna");
    assert!(enlazadas("Persona Ficticia Comuna"), "{:#?}", c.cotejos);
    assert_eq!(comuna.valores[&Columna::Residencia].texto(), "RVA - Aurora Central");
    // W: la última bitácora del mes, sin autoría acreditada.
    assert_eq!(comuna.valores[&Columna::Revision].texto(), "25-11-2026");
    // Mismo RUT y RIT en otra residencia: se enlaza y se escribe la residencia de la fuente.
    let traslado = fila_de("Persona Ficticia Traslado");
    assert!(enlazadas("Persona Ficticia Traslado"), "{:#?}", c.cotejos);
    assert_eq!(traslado.valores[&Columna::Residencia].texto(), "RTA - Austral");
    assert_eq!(traslado.valores[&Columna::TipoResidencia].texto(), "AADD");
    assert_eq!(traslado.valores[&Columna::Codigo].texto(), "000103");
    assert_eq!(traslado.valores[&Columna::Curador].texto(), "NAD");
    // Sin enlace: I se recalcula con la H de la planilla (01-12-2010 → 15 al 30-11-2026).
    let sin_enlace = fila_de("Persona Ficticia Sin Enlace");
    assert_eq!(sin_enlace.valores[&Columna::Edad].texto(), "15");
    // Grafía del catálogo y curador persona natural.
    let grafia = fila_de("Persona Ficticia Grafia");
    assert_eq!(grafia.valores[&Columna::Residencia].texto(), "REM - Ayelén");
    assert_eq!(grafia.valores[&Columna::Curador].texto(), "NAD");
    // Alta con los valores habituales de la planilla.
    let alta = fila_de("Persona Ficticia Alta");
    for (col, esperado) in [
        (Columna::Nacionalidad, "CHILENA"),
        (Columna::Adopcion, "NO"),
        (Columna::RitA, "N/A"),
        (Columna::PreEgreso, "NO"),
        (Columna::Ambulatoria, "NO"),
        (Columna::Curador, "NO POSEE"),
        (Columna::TipoMedida, ""),
    ] {
        if col == Columna::TipoMedida {
            continue;
        }
        assert_eq!(alta.valores[&col].texto(), esperado, "{col:?}");
    }
    assert_eq!(
        c.alertas.iter().filter(|a| a.codigo == "VALOR_POR_DEFECTO" && a.mensaje.contains("CURADOR=NO POSEE")).count(),
        1,
        "{:#?}",
        c.alertas
    );
    // §14: L en el femenino institucional; un sexo en L se alerta y no se toca.
    assert_eq!(comuna.valores[&Columna::Nacionalidad].texto(), "PERUANA");
    assert_eq!(grafia.valores[&Columna::Nacionalidad].texto(), "VENEZOLANA");
    assert_eq!(sin_enlace.valores[&Columna::Nacionalidad].texto(), "FEMENINO");
    let codigos = |codigo: &str| c.alertas.iter().filter(|a| a.codigo == codigo).map(|a| a.referencia.clone()).collect::<Vec<_>>();
    assert_eq!(codigos("NACIONALIDAD_CON_SEXO").len(), 1, "{:#?}", c.alertas);
    // §12: PERUANA fuera de «NNA Migrantes» es candidata; VENEZOLANA ya está (por RUT) y CHILENA no cuenta.
    let candidatos = codigos("MIGRANTE_CANDIDATO");
    assert_eq!(candidatos.len(), 1, "{candidatos:?}");
    assert!(candidatos[0].contains("Comuna"), "{candidatos:?}");
    // §13: Y en ESPERA con Q=SI queda propuesta como OB VIGENTE (REVISAR), sin escribirse.
    let espera = fila_de("Persona Ficticia Espera");
    assert_eq!(espera.valores[&Columna::Justificacion].texto(), "LE REAL");
    assert!(c.decisiones.iter().any(|d| d.campo == "Y" && d.resultado.propuesto.texto() == "OB VIGENTE"), "{:#?}", c.decisiones.iter().map(|d| &d.campo).collect::<Vec<_>>());
}

#[test]
fn nacionalidad_en_el_femenino_institucional() {
    use flow_residencia::texto::nacionalidad_institucional as l;
    for (entrada, esperado) in [
        ("VENEZOLANO", Some("VENEZOLANA")), ("Peruano", Some("PERUANA")), ("CHILENA", Some("CHILENA")),
        ("Francés", Some("FRANCESA")), ("HAITIANA", Some("HAITIANA")), ("", Some("")),
        ("FEMENINO", None), ("M", None),
    ] {
        assert_eq!(l(entrada).as_deref(), esperado, "{entrada}");
    }
}

#[test]
fn categorias_de_curador_de_la_planilla() {
    use flow_residencia::corrida::categoria_curador;
    for (entrada, esperado) in [
        ("Programa Mi Abogado", Some("PROGRAMA MI ABOGADO")),
        ("NAD", Some("NAD")),
        ("Línea de Representación Jurídica Especializada La Niñez y Adolescencia se Defiende", Some("NAD")),
        ("(12345678-9)ABOGADA FICTICIA", Some("NAD")),
        ("No posee", Some("NO POSEE")),
        ("Otro curador", None),
        ("", None),
    ] {
        assert_eq!(categoria_curador(entrada).as_deref(), esperado, "{entrada}");
    }
}

#[test]
fn encabezados_de_codigo_de_la_planilla_institucional() {
    for encabezado in ["COD/ MEJOR NINEZ", "COD. MEJOR NINEZ", "CÓDIGO MEJOR NIÑEZ"] {
        assert_eq!(Columna::reconocer(encabezado), Some(Columna::Codigo), "{encabezado}");
    }
    assert_eq!(Columna::reconocer("TIPO RESIDENCIA"), Some(Columna::TipoResidencia));
}

#[test]
fn corte_propuesto_es_el_ultimo_dia_del_mes_informado() {
    use flow_residencia::entrada::waffle::Importacion;
    let d = |s: &str| s.parse::<chrono::NaiveDate>().unwrap();
    assert_eq!(Importacion::corte_propuesto(d("2026-12-03")), d("2026-11-30"));
    assert_eq!(Importacion::corte_propuesto(d("2026-03-10")), d("2026-02-28"));
    assert_eq!(Importacion::corte_propuesto(d("2026-11-30")), d("2026-11-30"));
    assert_eq!(Importacion::corte_propuesto(d("2026-11-11")), d("2026-11-11"));
}
