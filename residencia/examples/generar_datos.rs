//! Genera los datos ficticios de T01 en `tests/datos/`: plantilla y dos capturas del caso del §8.
//! Uso: `cargo run --offline --example generar_datos`. No usa ningún dato real.
//! Los resultados esperados (`esperado_s8.json`) se escriben a mano y este programa no los toca.

use rust_xlsxwriter::{Color, DocProperties, ExcelDateTime, Format, FormatBorder, Note, Workbook, Worksheet};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::io::Write;
use std::path::Path;
use zip::{write::SimpleFileOptions, ZipWriter};

type R<T> = Result<T, Box<dyn std::error::Error>>;

// ── Plantilla ────────────────────────────────────────────────────────────────

/// Columnas A..X comunes. Solo H, I, Q, R, V, W e Y están fijadas por el plan; el resto del orden es supuesto
/// (ver docs/residencia/EJECUCION_20261201.md, resoluciones sobre la plantilla).
const COMUNES: [&str; 24] = [
    "N°", "JURISDICCIÓN", "NOMBRE RESIDENCIA", "CÓDIGO MEJOR NIÑEZ", "NOMBRE NNA", "RUT NNA", "RIT CAUSA",
    "FECHA NACIMIENTO", "EDAD", "SEXO", "NACIONALIDAD", "TIPO RESIDENCIA", "UBICACIÓN", "TRIBUNAL COMPETENTE",
    "80 BIS", "CURADOR", "ORDEN DE BÚSQUEDA", "FECHA FICHA INDIVIDUAL", "TIPO MEDIDA", "ADOPCIÓN / SUSCEPTIBILIDAD",
    "RIT CAUSA A", "MEDIDA AMBULATORIA", "ÚLTIMA REVISIÓN CSMP", "FICHA",
];

enum V {
    T(&'static str),
    N(f64),
    F(&'static str),
    Vacio,
}

struct Ingreso {
    ficha: &'static str,
    residencia: &'static str,
    codigo: &'static str,
    persona: (&'static str, &'static str),
    nacimiento: V,
    edad: f64,
    revision: V,
    manual: &'static str,
    justificacion: Option<&'static str>,
    nota: Option<&'static str>,
}

const PERSONA_A: (&str, &str) = ("Persona Ficticia A", "11111111-2");
const PERSONA_B: (&str, &str) = ("Persona Ficticia B", "22222222-3");

fn fecha(iso: &str) -> R<ExcelDateTime> {
    Ok(ExcelDateTime::parse_from_str(iso)?)
}

fn hoja(h: &mut Worksheet, nombre: &str, titulos: &[&str], filas: &[Ingreso]) -> R<()> {
    let cabecera = Format::new()
        .set_bold()
        .set_background_color(Color::RGB(0x1F4E78))
        .set_font_color(Color::White)
        .set_border(FormatBorder::Thin)
        .set_text_wrap();
    let texto = Format::new().set_border(FormatBorder::Thin).set_num_format("@");
    let entero = Format::new().set_border(FormatBorder::Thin).set_num_format("0");
    let dia = Format::new().set_border(FormatBorder::Thin).set_num_format("dd-mm-yyyy");
    h.set_name(nombre)?;
    h.set_row_height(0, 32)?;
    h.set_freeze_panes(1, 0)?;
    for (c, t) in titulos.iter().enumerate() {
        h.write_string_with_format(0, c as u16, *t, &cabecera)?;
        h.set_column_width(c as u16, if c == 0 { 5.0 } else { 18.0 })?;
    }
    for (i, f) in filas.iter().enumerate() {
        let r = i as u32 + 1;
        let mut celdas: Vec<V> = vec![
            V::N(r as f64), V::T("CONCEPCION"), V::T(f.residencia), V::T(f.codigo), V::T(f.persona.0),
            V::T(f.persona.1), V::T("P-1-2026"),
        ];
        celdas.push(match f.nacimiento { V::F(d) => V::F(d), _ => V::Vacio });
        celdas.extend([
            V::N(f.edad), V::T("FEMENINO"), V::T("CHILENA"), V::T("RESIDENCIA"), V::T("CONCEPCION"),
            V::T("Juzgado Ficticio"), V::T("NO"), V::T("PROGRAMA FICTICIO"), V::T("NO"), V::Vacio, V::Vacio,
            V::Vacio, V::Vacio, V::T("NO"),
        ]);
        celdas.push(match f.revision { V::F(d) => V::F(d), _ => V::Vacio });
        celdas.push(V::T(f.ficha));
        if let Some(j) = f.justificacion {
            celdas.push(V::T(j));
        }
        celdas.push(V::T(f.manual));
        assert_eq!(celdas.len(), titulos.len(), "{nombre}: columnas");
        for (c, v) in celdas.into_iter().enumerate() {
            let c = c as u16;
            match v {
                V::T(s) => h.write_string_with_format(r, c, s, &texto)?,
                V::N(n) => h.write_number_with_format(r, c, n, &entero)?,
                V::F(d) => h.write_datetime_with_format(r, c, &fecha(d)?, &dia)?,
                V::Vacio => h.write_blank(r, c, if c == 7 || c == 22 { &dia } else { &texto })?,
            };
        }
        if let Some(n) = f.nota {
            h.insert_note(r, 22, &Note::new(n).add_author_prefix(false))?;
        }
    }
    Ok(())
}

fn tabla(h: &mut Worksheet, nombre: &str, titulos: &[&str], filas: &[&[&str]]) -> R<()> {
    let negrita = Format::new().set_bold().set_border(FormatBorder::Thin).set_text_wrap();
    let texto = Format::new().set_border(FormatBorder::Thin).set_num_format("@");
    h.set_name(nombre)?;
    for (c, t) in titulos.iter().enumerate() {
        h.write_string_with_format(0, c as u16, *t, &negrita)?;
        h.set_column_width(c as u16, 20.0)?;
    }
    for (r, fila) in filas.iter().enumerate() {
        assert_eq!(fila.len(), titulos.len(), "{nombre}: columnas");
        for (c, v) in fila.iter().enumerate() {
            h.write_string_with_format(r as u32 + 1, c as u16, *v, &texto)?;
        }
    }
    Ok(())
}

fn plantilla(ruta: &Path) -> R<()> {
    let mut libro = Workbook::new();
    libro.set_properties(&DocProperties::new().set_creation_datetime(&fecha("2026-10-01")?));
    let uno = "RESIDENCIA FICTICIA UNO";
    let dos = "RESIDENCIA FICTICIA DOS";
    let cumplimiento = [
        Ingreso {
            ficha: "FICHA-ingreso-A2", residencia: dos, codigo: "000002", persona: PERSONA_A, nacimiento: V::Vacio,
            edad: 16.0, revision: V::F("2026-10-30"), manual: "Dato manual de A2: ñandú", justificacion: None,
            nota: Some("Nota ficticia de A2"),
        },
        Ingreso {
            ficha: "FICHA-ingreso-B1", residencia: uno, codigo: "000001", persona: PERSONA_B,
            nacimiento: V::F("2012-03-15"), edad: 14.0, revision: V::Vacio, manual: "Dato manual de B1",
            justificacion: None, nota: None,
        },
    ];
    let espera = [Ingreso {
        ficha: "FICHA-ingreso-A1", residencia: uno, codigo: "000001", persona: PERSONA_A, nacimiento: V::Vacio,
        edad: 16.0, revision: V::Vacio, manual: "Dato manual de A1", justificacion: Some("Justificación ficticia de espera de A1"),
        nota: Some("Nota ficticia de A1"),
    }];
    let con = |extra: &[&'static str]| [&COMUNES[..], extra].concat();
    hoja(libro.add_worksheet(), "CUMPLIMIENTO", &con(&["OBSERVACIÓN MANUAL"]), &cumplimiento)?;
    hoja(libro.add_worksheet(), "ESPERA", &con(&["JUSTIFICACIÓN ESPERA", "OBSERVACIÓN MANUAL"]), &espera)?;
    let ordenes = [
        "N°", "JURISDICCIÓN", "TRIBUNAL", "NOMBRE NNA", "RUT NNA", "EDAD", "SEXO", "RIT P", "RIT X",
        "NOMBRE RESIDENCIA", "CÓDIGO MEJOR NIÑEZ", "FECHA INICIAL", "FECHA REITERACIÓN", "QUIÉN DILIGENCIA",
        "PIDE CUENTA", "FECHA PIDE CUENTA", "CAUSAL", "ESTADO", "FECHA TÉRMINO", "OBSERVACIONES",
    ];
    // Más de 255 caracteres: algunas copias de hoja en Excel recortan los textos largos.
    let largo = "Registro manual ficticio con texto largo que debe conservarse sin recortes. ".repeat(6) + "FIN";
    tabla(libro.add_worksheet(), "NNA con Orden de Busqueda", &ordenes, &[&[
        "1", "CONCEPCION", "Juzgado Ficticio", "Persona Ficticia A", "11111111-2", "15", "FEMENINO", "P-1-2026",
        "X-1-2026", uno, "000001", "15-10-2026", "", "Unidad Ficticia", "NO", "", "Causal ficticia con tilde: búsqueda",
        "VIGENTE", "", &largo,
    ]])?;
    tabla(
        libro.add_worksheet(),
        "RES-CUPOS-M.EDAD-EMB. PEND",
        &["NOMBRE RESIDENCIA", "CÓDIGO MEJOR NIÑEZ", "TIPO RESIDENCIA", "UBICACIÓN", "JURISDICCIÓN", "CUPOS", "MAYORES DE EDAD", "EMBARAZOS / PENDIENTES"],
        &[
            &[uno, "000001", "RESIDENCIA", "CONCEPCION", "CONCEPCION", "20", "0", "0"],
            &[dos, "000002", "RESIDENCIA", "CONCEPCION", "CONCEPCION", "12", "1", "0"],
        ],
    )?;
    libro.save(ruta)?;
    Ok(())
}

// ── Capturas CSMP_CAPTURE ────────────────────────────────────────────────────

const CAPTURADA: &str = "2026-10-31T15:00:00-03:00";
const TRIBUNAL: &str = "FICTICIO";

const CONSULTAS: &str = "query_id,source_system,screen,tab,court_code,court_name,modality_code,coverage,captured_at,filters_json,expected_pages,saved_pages,period_from,period_to,time_zone,history_complete,institutional_verified,error";
const BASE: &str = "capture_id,query_id,source_system,court_code,court_name,rit_original,cause_id,ingreso_id,person_id,program_id,modality_raw,modality_code,tab,captured_at,original_file,original_sheet,original_row,source_sha256,coverage";
const REGISTROS: &str = "record_id,record_type,identity_status,raw_json,normalized_json";
const BITACORAS: &str = "event_id,event_at,time_precision,time_zone,origin,origin_verified,author,event_type,text,response,response_at,identity_status";
const HISTORIA: &str = "event_id,event_at,time_precision,time_zone,scope,event_type,description,reference,status,document_id,identity_status,folio,stage";
const HISTORICO: &str = "historico_id,program_name,egreso_date,egreso_cause,ownership,raw_json";
const INCIDENCIAS: &str = "capture_id,query_id,record_id,incident_id,phase,code,severity,message,recoverable";

fn campo(v: &str) -> String {
    if v.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", v.replace('"', "\"\""))
    } else {
        v.into()
    }
}

#[derive(Clone, Copy)]
struct Sujeto {
    persona: &'static str,
    ingreso: &'static str,
    programa: &'static str,
}

const A1: Sujeto = Sujeto { persona: "persona-A", ingreso: "ingreso-A1", programa: "programa-1" };
const A2: Sujeto = Sujeto { persona: "persona-A", ingreso: "ingreso-A2", programa: "programa-2" };
const B1: Sujeto = Sujeto { persona: "persona-B", ingreso: "ingreso-B1", programa: "programa-1" };

#[derive(Default)]
struct Captura {
    id: &'static str,
    consultas: Vec<Map<String, Value>>,
    tablas: Vec<(&'static str, String, Vec<Vec<String>>)>,
}

impl Captura {
    fn consulta(&mut self, id: &str, pantalla: &str, tab: &str, filtros: Value) {
        let filtros = filtros.to_string();
        let valores = [
            id, "RUS", pantalla, tab, TRIBUNAL, "Juzgado Ficticio", "1", "COMPLETA", CAPTURADA, &filtros, "1", "1",
            "", "", "America/Santiago", "false", "false", "",
        ];
        self.consultas.push(CONSULTAS.split(',').zip(valores).map(|(k, v)| (k.into(), v.into())).collect());
    }

    /// Columnas comunes de procedencia. `sujeto = None` deja vacíos ingreso, persona y programa (alcance de causa).
    fn base(&self, consulta: &str, tab: &str, sujeto: Option<Sujeto>) -> Vec<String> {
        let [ingreso, persona, programa] = sujeto.map_or([""; 3], |s| [s.ingreso, s.persona, s.programa]);
        let huella = format!("{:x}", Sha256::digest(b"fuente-ficticia"));
        [
            self.id, consulta, "RUS", TRIBUNAL, "Juzgado Ficticio", "P-1-2026", "causa-C1", ingreso, persona,
            programa, "1", "1", tab, CAPTURADA, "fuente-ficticia.xls", "Hoja1", "2", &huella, "COMPLETA",
        ]
        .map(String::from)
        .to_vec()
    }

    fn fila(&mut self, tabla: &'static str, encabezado: String, fila: Vec<String>) {
        match self.tablas.iter_mut().find(|t| t.0 == tabla) {
            Some(t) => t.2.push(fila),
            None => self.tablas.push((tabla, encabezado, vec![fila])),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn registro(&mut self, consulta: &str, tab: &str, tipo: &str, s: Sujeto, persona: (&str, &str), nacimiento: &str, edad: &str, derivacion: &str) {
        let crudo = json!({
            "RIT": "P-1-2026", "TRIBUNAL": "Juzgado Ficticio", "RUT": persona.1, "NOMBRE": persona.0,
            "DERIVACIÓN": derivacion, "FEC. NACIMIENTO": nacimiento, "EDAD": edad,
        })
        .to_string();
        let mut fila = self.base(consulta, tab, Some(s));
        fila.extend([format!("r-{}-{tipo}", s.ingreso), tipo.into(), "VERIFICADA".into(), crudo.clone(), crudo]);
        self.fila("registros", format!("{BASE},{REGISTROS}"), fila);
    }

    /// Una consulta de bitácora por ingreso y pestaña, con la evidencia de lectura V2 que exige la acreditación.
    fn bitacora(&mut self, consulta: &str, tab: &str, s: Sujeto, eventos: &[(&str, &str)]) {
        self.consulta(consulta, "bitacoras", tab, json!({
            "remote_identity": {"source_system": "RUS", "court_code": TRIBUNAL, "cause_id": "causa-C1", "ingreso_id": s.ingreso},
            "revision_bitacoras": {"version": 2, "metodo": "SITFA_TABLA_INFORME_INGRESO_V1", "completa": true,
                "warnings": 0, "coverage": "COMPLETA", "desde": "2026-10-01", "hasta": "2026-10-31", "captured_at": CAPTURADA},
        }));
        for (dia, origen) in eventos {
            let mut fila = self.base(consulta, tab, Some(s));
            let id = format!("b-{}-{dia}", s.ingreso);
            fila.extend(
                [&id, *dia, "DIA", "America/Santiago", *origen, "true", "Autor ficticio", "Observación",
                    "Texto sintético sin datos institucionales.", "", "", "VERIFICADA"]
                .map(String::from),
            );
            self.fila("bitacoras", format!("{BASE},{BITACORAS}"), fila);
        }
    }

    fn escribir(&self, ruta: &Path, version: &str) -> R<()> {
        let csv = |encabezado: &str, filas: &[Vec<String>]| {
            let mut s = format!("{encabezado}\n");
            for f in filas {
                assert_eq!(f.len(), encabezado.split(',').count(), "{encabezado}");
                s += &(f.iter().map(|v| campo(v)).collect::<Vec<_>>().join(",") + "\n");
            }
            s.into_bytes()
        };
        let consultas: Vec<Vec<String>> = self
            .consultas
            .iter()
            .map(|q| CONSULTAS.split(',').map(|k| q[k].as_str().unwrap_or_default().into()).collect())
            .collect();
        let mut tablas = vec![("consultas", csv(CONSULTAS, &consultas), consultas.len())];
        for (nombre, encabezado, filas) in &self.tablas {
            tablas.push((nombre, csv(encabezado, filas), filas.len()));
        }
        tablas.push(("incidencias", csv(INCIDENCIAS, &[]), 0));

        let mut estados: Map<String, Value> = ["consultas", "registros", "incidencias", "bitacoras", "calendarios", "historia_tramites", "documentos"]
            .into_iter()
            .map(|t| (t.into(), "NO_SOLICITADA".into()))
            .collect();
        if version == "1.2.0" {
            estados.insert("escritos".into(), "NO_SOLICITADA".into());
            estados.insert("historico_proteccion".into(), "NO_SOLICITADA".into());
        }
        for (nombre, _, _) in &tablas {
            estados.insert((*nombre).into(), "COMPLETA".into());
        }
        let archivos: Vec<Value> = tablas
            .iter()
            .map(|(t, b, n)| json!({"path": format!("data/{t}.csv"), "bytes": b.len(), "rows": n,
                "sha256": format!("{:x}", Sha256::digest(b)), "table": t, "type": "normalized_table"}))
            .collect();
        let manifiesto = json!({
            "schema_id": "CSMP_CAPTURE", "schema_version": version, "capture_id": self.id, "captured_at": CAPTURADA,
            "contains_sensitive_data": false, "downloader": {"version": "2.12.0", "commit": "FIXTURE_SINTETICA"},
            "mapping_version": "fixture-residencia-v1", "originals_authorized": false, "required_features": [],
            "table_states": estados, "queries": self.consultas, "files": archivos,
        });
        let mut zip = ZipWriter::new(std::fs::File::create(ruta)?);
        let opciones = SimpleFileOptions::default();
        for (t, bytes, _) in &tablas {
            zip.start_file(format!("data/{t}.csv"), opciones)?;
            zip.write_all(bytes)?;
        }
        zip.start_file("manifest.json", opciones)?;
        zip.write_all(&serde_json::to_vec_pretty(&manifiesto)?)?;
        zip.finish()?;
        Ok(())
    }
}

fn captura_espera(ruta: &Path) -> R<()> {
    let mut c = Captura { id: "residencia-ficticia-espera-20261031", ..Default::default() };
    c.consulta("q-espera", "seguimiento", "Espera", json!({}));
    c.registro("q-espera", "Espera", "ESPERA", A1, PERSONA_A, "01-11-2010", "16", "RESIDENCIA FICTICIA UNO");
    c.consulta("q-informes", "seguimiento", "Informes", json!({}));
    c.registro("q-informes", "Informes", "INFORMES", A1, PERSONA_A, "01-11-2010", "16", "RESIDENCIA FICTICIA UNO");
    c.bitacora("q-bit-A1-espera", "Espera", A1, &[("2026-10-12", "CENTRO"), ("2026-10-26", "OTRO")]);
    c.bitacora("q-bit-A1-informes", "Informes", A1, &[("2026-10-22", "CENTRO")]);

    c.consulta("q-historia", "historia_tramites", "", json!({
        "historia_causa": {"source_system": "RUS", "court_code": TRIBUNAL, "cause_id": "causa-C1"},
        "ventana": {"criterio": "FICTICIO", "desde": "2026-01-01", "hasta": "2026-10-31"},
    }));
    let mut fila = c.base("q-historia", "", None);
    fila.extend(
        ["h-orden-A-1", "2026-10-15", "DIA", "America/Santiago", "CAUSA", "Resolución", "Orden de Búsqueda",
            "Respecto de Persona Ficticia A", "FIRMADO", "", "CAUSA", "10", "Ejecución"]
        .map(String::from),
    );
    c.fila("historia_tramites", format!("{BASE},{HISTORIA}"), fila);

    c.consulta("q-historico-A", "historico_proteccion", "", json!({
        "historico_persona": {"source_system": "RUS", "court_code": TRIBUNAL, "person_id": "persona-A"},
    }));
    let mut fila = c.base("q-historico-A", "", Some(A1));
    fila.extend(["hp-A-1", "PRM Ejemplo", "--", "SIN INFORMACIÓN", "VERIFICADA", "{}"].map(String::from));
    c.fila("historico_proteccion", format!("{BASE},{HISTORICO}"), fila);
    c.escribir(ruta, "1.2.0")
}

fn captura_cumplimiento(ruta: &Path) -> R<()> {
    let mut c = Captura { id: "residencia-ficticia-cumplimiento-20261031", ..Default::default() };
    c.consulta("q-cumplimiento", "seguimiento", "Cumplimiento", json!({}));
    c.registro("q-cumplimiento", "Cumplimiento", "CUMPLIMIENTO", A2, PERSONA_A, "01-11-2010", "16", "RESIDENCIA FICTICIA DOS");
    c.registro("q-cumplimiento", "Cumplimiento", "CUMPLIMIENTO", B1, PERSONA_B, "15-03-2012", "14", "RESIDENCIA FICTICIA UNO");
    c.bitacora("q-bit-A2", "Cumplimiento", A2, &[("2026-10-28", "CENTRO")]);
    c.bitacora("q-bit-B1", "Cumplimiento", B1, &[("2026-10-29", "CENTRO")]);
    c.escribir(ruta, "1.0.0")
}

fn main() -> R<()> {
    let datos = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/datos");
    std::fs::create_dir_all(&datos)?;
    plantilla(&datos.join("plantilla_ficticia.xlsx"))?;
    captura_espera(&datos.join("captura_espera.zip"))?;
    captura_cumplimiento(&datos.join("captura_cumplimiento.zip"))?;
    println!("Datos ficticios en {}", datos.display());
    Ok(())
}
