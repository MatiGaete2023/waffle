//! T03 · Importador de paquetes Waffle: P01 (contrato) y la parte de P03 que corresponde al importador.

use informe_residencia::entrada::waffle::{importar, Campo, Cobertura, Corte, Importacion, Producto, Pregunta};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::{Cursor, Read, Write};
use std::path::PathBuf;
use zip::{write::SimpleFileOptions, ZipArchive, ZipWriter};

fn bytes(nombre: &str) -> Vec<u8> {
    std::fs::read(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/datos").join(nombre)).unwrap()
}

fn espera() -> (String, Vec<u8>) {
    ("captura_espera.zip".into(), bytes("captura_espera.zip"))
}

fn cumplimiento() -> (String, Vec<u8>) {
    ("captura_cumplimiento.zip".into(), bytes("captura_cumplimiento.zip"))
}

fn dia(s: &str) -> chrono::NaiveDate {
    s.parse().unwrap()
}

type Entradas = Vec<(String, Vec<u8>)>;

fn abrir(datos: &[u8]) -> Entradas {
    let mut zip = ZipArchive::new(Cursor::new(datos)).unwrap();
    (0..zip.len())
        .map(|i| {
            let mut e = zip.by_index(i).unwrap();
            let mut b = Vec::new();
            e.read_to_end(&mut b).unwrap();
            (e.name().to_owned(), b)
        })
        .collect()
}

fn cerrar(entradas: &Entradas) -> Vec<u8> {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (n, b) in entradas {
        zip.start_file(n, SimpleFileOptions::default()).unwrap();
        zip.write_all(b).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

/// Cambia CSV y manifiesto de forma coherente: tamaños, huellas y copia de las consultas.
fn variante(datos: &[u8], csv: impl Fn(&str, String) -> String, manifiesto: impl FnOnce(&mut Value)) -> Vec<u8> {
    let mut entradas = abrir(datos);
    for (n, b) in &mut entradas {
        if n.ends_with(".csv") {
            *b = csv(n, String::from_utf8(b.clone()).unwrap()).into_bytes();
        }
    }
    let mut m: Value = serde_json::from_slice(&entradas.iter().find(|e| e.0 == "manifest.json").unwrap().1).unwrap();
    for f in m["files"].as_array_mut().unwrap() {
        let b = &entradas.iter().find(|e| f["path"] == e.0.as_str()).unwrap().1;
        f["bytes"] = json!(b.len());
        f["sha256"] = json!(format!("{:x}", Sha256::digest(b)));
    }
    manifiesto(&mut m);
    entradas.iter_mut().find(|e| e.0 == "manifest.json").unwrap().1 = serde_json::to_vec(&m).unwrap();
    cerrar(&entradas)
}

/// La misma consulta, cambiada en `consultas.csv` y en el manifiesto.
fn cambiar_consulta(datos: &[u8], id: &str, de: &str, a: &str, campo: &str, valor: &str, captura: &str) -> Vec<u8> {
    variante(
        datos,
        |n, s| {
            let s = s.replace("residencia-ficticia-espera-20261031", captura);
            if n != "data/consultas.csv" {
                return s;
            }
            s.lines()
                .map(|l| if l.starts_with(&format!("{id},")) { l.replacen(de, a, 1) } else { l.to_owned() })
                .map(|l| l + "\n")
                .collect()
        },
        |m| {
            m["capture_id"] = json!(captura);
            m["queries"].as_array_mut().unwrap().iter_mut().find(|q| q["query_id"] == id).unwrap()[campo] = json!(valor);
        },
    )
}

fn ingresos(i: &Importacion) -> Vec<String> {
    i.ingresos().into_iter().map(|r| r.clave.ingreso).collect()
}

// ── P01 ─────────────────────────────────────────────────────────────────────

#[test]
fn reconoce_por_manifiesto_las_versiones_1_0_1_1_y_1_2_aunque_cambie_el_nombre() {
    let consolidado = {
        let mut libro = rust_xlsxwriter::Workbook::new();
        libro.add_worksheet().write_string(0, 0, "RIT").unwrap();
        libro.save_to_buffer().unwrap()
    };
    let mut con_excel = abrir(&variante(&cumplimiento().1, |_, s| s, |m| m["schema_version"] = json!("1.1.0")));
    let posicion = con_excel.iter().position(|e| e.0 == "manifest.json").unwrap();
    let mut m: Value = serde_json::from_slice(&con_excel[posicion].1).unwrap();
    m["files"].as_array_mut().unwrap().push(json!({"path": "consolidado/consolidado.xlsx", "type": "consolidated_workbook",
        "bytes": consolidado.len(), "sha256": format!("{:x}", Sha256::digest(&consolidado))}));
    con_excel[posicion].1 = serde_json::to_vec(&m).unwrap();
    con_excel.push(("consolidado/consolidado.xlsx".into(), consolidado));

    for (datos, version, filas) in [
        (cumplimiento().1, "1.0.0", 2),
        (cerrar(&con_excel), "1.1.0", 2),
        (espera().1, "1.2.0", 1),
    ] {
        let i = importar(&[("cualquier nombre.dat".into(), datos)]);
        assert!(i.rechazadas.is_empty(), "{:?}", i.rechazadas);
        assert_eq!(i.fuentes[0].captura.manifiesto.schema_version, version);
        // El Excel incrustado no duplica las filas del CSV.
        assert_eq!(i.ingresos().len(), filas);
    }
}

#[test]
fn un_paquete_repetido_aporta_cada_fila_una_sola_vez() {
    let (_, datos) = espera();
    let i = importar(&[("b copia.zip".into(), datos.clone()), espera(), cumplimiento()]);
    assert_eq!(i.fuentes.len(), 2);
    assert_eq!(i.repetidas, [("captura_espera.zip".to_owned(), "b copia.zip".to_owned())]);
    assert_eq!(ingresos(&i), ["ingreso-A1", "ingreso-A2", "ingreso-B1"]);
}

#[test]
fn el_orden_de_los_archivos_no_cambia_el_resultado() {
    let a = importar(&[espera(), cumplimiento()]);
    let b = importar(&[cumplimiento(), espera()]);
    assert_eq!(a.ingresos(), b.ingresos());
    assert_eq!(a.tramites(), b.tramites());
    assert_eq!(a.bitacoras(), b.bitacoras());
}

#[test]
fn senala_el_archivo_alterado_y_lo_deja_fuera_por_completo() {
    let mut entradas = abrir(&espera().1);
    let bitacoras = entradas.iter_mut().find(|e| e.0 == "data/bitacoras.csv").unwrap();
    *bitacoras.1.last_mut().unwrap() ^= 1;
    let sin_tabla: Entradas = {
        let con = variante(&espera().1, |_, s| s, |m| m["files"].as_array_mut().unwrap().retain(|f| f["table"] != "registros"));
        abrir(&con).into_iter().filter(|e| e.0 != "data/registros.csv").collect()
    };
    let i = importar(&[
        ("alterado.zip".into(), cerrar(&entradas)),
        ("sin tabla.zip".into(), cerrar(&sin_tabla)),
        cumplimiento(),
    ]);
    assert_eq!(ingresos(&i), ["ingreso-A2", "ingreso-B1"]);
    assert!(i.tramites().is_empty(), "la fuente rechazada no aporta nada");
    let motivo = |n: &str| &i.rechazadas.iter().find(|r| r.nombre == n).unwrap().motivo;
    assert!(motivo("alterado.zip").contains("data/bitacoras.csv"), "{}", motivo("alterado.zip"));
    assert!(motivo("sin tabla.zip").contains("tabla obligatoria"), "{}", motivo("sin tabla.zip"));
}

#[test]
fn distingue_el_zip_de_entrega_de_lote_y_un_archivo_ajeno() {
    let lote = cerrar(&vec![("MANIFIESTO.json".into(), b"{}".to_vec())]);
    let i = importar(&[("lote.zip".into(), lote), ("nota.txt".into(), b"hola".to_vec())]);
    assert!(i.fuentes.is_empty());
    let producto: Vec<_> = i.rechazadas.iter().map(|r| (r.nombre.as_str(), r.producto)).collect();
    assert_eq!(producto, [("lote.zip", Producto::EntregaDeLote), ("nota.txt", Producto::Desconocido)]);
}

#[test]
fn dos_contenidos_distintos_con_la_misma_identidad_de_captura_quedan_fuera() {
    let otra = variante(&espera().1, |_, s| s.replace("Persona Ficticia A", "Persona Cambiada"), |_| {});
    let i = importar(&[espera(), ("otra version.zip".into(), otra), cumplimiento()]);
    assert_eq!(ingresos(&i), ["ingreso-A2", "ingreso-B1"]);
    assert_eq!(i.rechazadas.len(), 2);
    assert!(i.rechazadas.iter().all(|r| r.motivo.contains("misma identidad de captura")));
}

// ── Índices y procedencia ───────────────────────────────────────────────────

#[test]
fn un_evento_repetido_entre_capturas_conserva_ambas_procedencias_y_el_discordante_se_marca() {
    let segunda = |texto: &str| {
        variante(
            &espera().1,
            |_, s| s.replace("residencia-ficticia-espera-20261031", "segunda").replace("Respecto de Persona Ficticia A", texto),
            |m| m["capture_id"] = json!("segunda"),
        )
    };
    let igual = importar(&[espera(), ("segunda.zip".into(), segunda("Respecto de Persona Ficticia A"))]);
    assert_eq!(igual.tramites().len(), 1);
    assert_eq!(igual.tramites()[0].procedencias.len(), 2);
    assert!(!igual.tramites()[0].discordante);

    let distinta = importar(&[espera(), ("segunda.zip".into(), segunda("Respecto de otra persona"))]);
    assert_eq!(distinta.tramites().len(), 2);
    assert!(distinta.tramites().iter().all(|t| t.discordante));
}

// ── P03 ─────────────────────────────────────────────────────────────────────

#[test]
fn sugiere_el_fin_de_periodo_comun_y_si_no_la_captura_y_muestra_las_divergencias() {
    let i = importar(&[espera(), cumplimiento()]);
    assert_eq!(i.sugerir_corte(), Corte::Periodo(dia("2026-10-31")));
    assert_eq!(importar(&[cumplimiento()]).sugerir_corte(), Corte::Captura(dia("2026-10-31")));
    let otra = cambiar_consulta(
        &espera().1, "q-historia",
        "\"\"hasta\"\":\"\"2026-10-31\"\"", "\"\"hasta\"\":\"\"2026-10-20\"\"",
        "filters_json",
        r#"{"historia_causa":{"source_system":"RUS","court_code":"FICTICIO","cause_id":"causa-C1"},"ventana":{"criterio":"FICTICIO","desde":"2026-01-01","hasta":"2026-10-20"}}"#,
        "otra",
    );
    let Corte::Divergente(fechas) = importar(&[espera(), ("otra.zip".into(), otra)]).sugerir_corte() else {
        panic!("debía pedir una elección");
    };
    assert_eq!(fechas.keys().copied().collect::<Vec<_>>(), [dia("2026-10-20"), dia("2026-10-31")]);
    assert_eq!(importar(&[]).sugerir_corte(), Corte::SinDatos);
}

#[test]
fn explica_la_cobertura_por_pregunta_y_recalcula_al_cambiar_el_corte() {
    let i = importar(&[espera(), cumplimiento()]);
    let listado = |tab: &str| Pregunta::Listado { sistema: "RUS".into(), tribunal: "FICTICIO".into(), pestana: tab.into() };
    let corte = dia("2026-10-31");
    assert_eq!(i.cobertura(&listado("Espera"), corte).estado, Cobertura::Completa);
    assert_eq!(i.cobertura(&listado("Egresados"), corte).estado, Cobertura::NoConsultada);
    let historia = Pregunta::Historia { sistema: "RUS".into(), tribunal: "FICTICIO".into(), causa: "causa-C1".into() };
    let r = i.cobertura(&historia, corte);
    assert_eq!(r.estado, Cobertura::Completa);
    assert!(r.motivos.iter().any(|m| m.contains("ventana acotada")), "{:?}", r.motivos);
    // Una captura posterior no acredita por sí sola el estado a una fecha anterior.
    let antes = i.cobertura(&listado("Espera"), dia("2026-10-30"));
    assert_eq!(antes.estado, Cobertura::Parcial);
    assert!(antes.motivos.iter().any(|m| m.contains("posterior al corte")), "{:?}", antes.motivos);
    // Y una historia cuya ventana termina antes del corte no lo cubre.
    let despues = i.cobertura(&historia, dia("2026-11-15"));
    assert_eq!(despues.estado, Cobertura::Parcial);
    assert!(despues.motivos.iter().any(|m| m.contains("termina el 31-10-2026")), "{:?}", despues.motivos);
}

#[test]
fn un_listado_con_filtros_no_cubre_el_listado_completo() {
    let filtrado = cambiar_consulta(
        &espera().1, "q-espera", ",{},", ",\"{\"\"programa\"\":\"\"X\"\"}\",", "filters_json", r#"{"programa":"X"}"#, "filtrada",
    );
    let i = importar(&[("filtrado.zip".into(), filtrado)]);
    assert!(i.rechazadas.is_empty(), "{:?}", i.rechazadas);
    let listado = Pregunta::Listado { sistema: "RUS".into(), tribunal: "FICTICIO".into(), pestana: "Espera".into() };
    let r = i.cobertura(&listado, dia("2026-10-31"));
    assert_eq!(r.estado, Cobertura::Parcial);
    assert!(r.motivos.iter().any(|m| m.contains("filtros")), "{:?}", r.motivos);

    let ambito_waffle = cambiar_consulta(
        &espera().1,
        "q-espera",
        ",{},",
        ",\"{\"\"screen\"\":\"\"seguimiento\"\",\"\"tab\"\":\"\"Espera\"\",\"\"tribunal\"\":\"\"FICTICIO\"\",\"\"modality\"\":\"\"1\"\"}\",",
        "filters_json",
        r#"{"screen":"seguimiento","tab":"Espera","tribunal":"FICTICIO","modality":"1"}"#,
        "ambito",
    );
    let i2 = importar(&[("ambito.zip".into(), ambito_waffle)]);
    assert!(i2.rechazadas.is_empty(), "{:?}", i2.rechazadas);
    assert_eq!(i2.cobertura(&listado, dia("2026-10-31")).estado, Cobertura::Completa);
}

#[test]
fn la_misma_causa_de_otro_sistema_no_responde_la_pregunta() {
    let i = importar(&[espera()]);
    let corte = dia("2026-10-31");
    let otro = || "OTRO".to_owned();
    for pregunta in [
        Pregunta::Listado { sistema: otro(), tribunal: "FICTICIO".into(), pestana: "Espera".into() },
        Pregunta::Historia { sistema: otro(), tribunal: "FICTICIO".into(), causa: "causa-C1".into() },
        Pregunta::Historico { sistema: otro(), tribunal: "FICTICIO".into(), persona: "persona-A".into() },
    ] {
        assert_eq!(i.cobertura(&pregunta, corte).estado, Cobertura::NoConsultada);
    }
}

#[test]
fn una_historia_parcial_se_declara_parcial() {
    let parcial = variante(
        &espera().1,
        |n, s| match n {
            "data/consultas.csv" | "data/historia_tramites.csv" => s
                .lines()
                .map(|l| if l.contains("q-historia") { l.replace("COMPLETA", "PARCIAL") } else { l.to_owned() } + "\n")
                .collect(),
            _ => s,
        },
        |m| {
            m["table_states"]["historia_tramites"] = json!("PARCIAL");
            m["queries"].as_array_mut().unwrap().iter_mut().find(|q| q["query_id"] == "q-historia").unwrap()["coverage"] = json!("PARCIAL");
        },
    );
    let i = importar(&[("parcial.zip".into(), parcial)]);
    assert!(i.rechazadas.is_empty(), "{:?}", i.rechazadas);
    let historia = Pregunta::Historia { sistema: "RUS".into(), tribunal: "FICTICIO".into(), causa: "causa-C1".into() };
    assert_eq!(i.cobertura(&historia, dia("2026-10-31")).estado, Cobertura::Parcial);
}

#[test]
fn dice_que_falto_para_cada_dato_de_cada_ingreso() {
    let i = importar(&[espera(), cumplimiento()]);
    let faltantes = i.faltantes(dia("2026-10-31"));
    let de = |ingreso: &str| {
        faltantes.iter().filter(|f| f.ingreso.ingreso == ingreso).map(|f| f.campo).collect::<Vec<_>>()
    };
    // Q siempre queda condicionada mientras la historia sea una ventana acotada; V falta sin histórico de B.
    assert_eq!(de("ingreso-A1"), [Campo::Q]);
    assert_eq!(de("ingreso-A2"), [Campo::Q]);
    assert_eq!(de("ingreso-B1"), [Campo::Q, Campo::V]);
    assert!(faltantes.iter().all(|f| !f.motivo.is_empty()));
    // Sin la captura de Espera tampoco hay historia ni histórico de A.
    let solo = importar(&[cumplimiento()]);
    let f = solo.faltantes(dia("2026-10-31"));
    assert!(f.iter().any(|f| f.ingreso.ingreso == "ingreso-A2" && f.campo == Campo::V && f.cobertura == Cobertura::NoConsultada));
}

#[test]
fn el_corte_es_la_fecha_del_paquete_y_con_varias_manda_la_mas_reciente() {
    let uno = importar(&[espera(), cumplimiento()]).fecha_paquete().unwrap();
    assert_eq!((uno.corte, uno.distintas), (dia("2026-10-31"), false));
    let despues = variante(&espera().1, |_, s| s, |m| m["captured_at"] = json!("2026-11-02T09:00:00-03:00"));
    let dos = importar(&[("despues.zip".into(), despues), cumplimiento()]).fecha_paquete().unwrap();
    assert_eq!((dos.corte, dos.distintas), (dia("2026-11-02"), true));
    assert_eq!(dos.detalle, ["captura_cumplimiento.zip: 31-10-2026", "despues.zip: 02-11-2026"]);
    assert!(importar(&[]).fecha_paquete().is_none());
}
