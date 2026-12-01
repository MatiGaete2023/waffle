//! T05 · Corrida completa: caso del §8, identidad y cotejo (P04, P14) y cuadres.

mod comun;

use comun::*;
use informe_residencia::corrida::{self, Color, Corrida, Fuentes, Operador, Vinculo};
use informe_residencia::decision::Accion;
use informe_residencia::entrada::plantilla::{Columna, Estado};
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
    let fila_a = fila("Persona Ficticia A", "11111111-2", "P-1-2026", "Aurora");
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
    let fila_a = fila("Persona Ficticia A", "11111111-2", "P-1-2026", "Aurora");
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
            fila("Persona Ficticia Traslado", "11111111-2", "P-1-2026", "Aurora Austral"),
            fila("Persona Ficticia Ausente", "55555555-6", "P-1-2026", "Aurora Austral"),
        ],
        vec![
            fila("MARIA ANTONIETA PEREZ SOTO", "22222222-3", "P-1-2026", "Aurora Austral"),
            fila("Persona Ficticia Repetida", "33333333-4", "P-1-2026", "Aurora Austral"),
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
    // Ausencia no es baja: se conserva y se marca.
    assert_eq!(de("Ausente")[0].color, Some(Color::SoloInforme));
    // La repetida sigue presente en la fuente: no se marca «solo en informe».
    assert_eq!(de("Repetida")[0].color, None);
}

#[test]
fn p14_bajo_el_95_por_ciento_queda_ambiguo_y_sin_alta() {
    let dir = temporal("limite");
    let ruta = dir.join("base.xlsx");
    base(&ruta, vec![fila("JUAN PEREZ SOTO A", "22222222-3", "P-1-2026", "Aurora")], vec![], &["Aurora"]);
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
    let mut con_ficha = fila("Persona Ficticia A", "11111111-2", "P-1-2026", "Aurora");
    con_ficha[8] = "01-02-2026";
    base(&ruta, vec![con_ficha], vec![], &["Aurora"]);
    let exportado = dir.join("consolidado.xlsx");
    let titulos = vec!["RIT", "TRIBUNAL", "RUT", "NOMBRE", "DERIVACIÓN"];
    let dato = vec!["P-1-2026", "Juzgado de Concepción", "11111111-2", "Persona Ficticia A", "Aurora"];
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
        vec![fila("Persona Sin Rut Uno", "0-0", "P-1-2026", "CTD Lactantes Arrullo"), fila("Persona Sin Celda", "", "P-1-2026", "CTD Lactantes Arrullo")],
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
        let mut fila = fila(nombre, rut, "P-1-2026", residencia);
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
    assert_eq!(c.filas.len(), 4);
    assert_eq!(fila("Persona Traslado").estado, Estado::Espera);
    for nombre in ["Persona Traslado", "Persona Alta", "Persona Conservada"] {
        let f = fila(nombre);
        assert_eq!(f.valores[&Columna::Codigo].texto(), "000012", "{nombre}");
        assert_eq!(f.valores[&Columna::Rut].texto(), "0-0", "{nombre}");
    }
    assert_eq!(fila("Persona Conflicto").valores[&Columna::Codigo].texto(), "303");
    assert!(c.alertas.iter().any(|a| a.codigo == "RESIDENCIA_SIN_EQUIVALENCIA"));
    let resumen = informe_residencia::salida::control::resumen(&c, "ENTREGA", "Informe.xlsx", None, "base");
    let total = |campo: &str| resumen.iter().find(|f| f[0].texto() == campo).unwrap()[1].texto();
    assert_eq!(total("Personas distintas (RUT) en el operativo"), "1");
    assert_eq!(total("Filas sin RUT utilizable"), "3");
}

#[test]
fn los_nombres_del_informe_final_no_llevan_parentesis() {
    let dir = temporal("parentesis");
    let ruta = dir.join("base.xlsx");
    base(&ruta, vec![fila("Persona Con (Alias) Base", "11111111-2", "P-1-2026", "Aurora")], vec![], &["Aurora"]);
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
    let mut con_si = fila("Persona Antigua", "55555555-6", "P-9-2026", "Aurora");
    con_si[7] = "SI";
    base(&ruta, vec![fila("Persona Uno", "11111111-2", "P-1-2026", "Aurora"), fila("Persona Dos", "22222222-3", "P-2-2026", "Aurora"), con_si], vec![], &["Aurora"]);
    let exportado = dir.join("consolidado.xlsx");
    let titulos = vec!["RIT", "TRIBUNAL", "RUT", "NOMBRE", "DERIVACIÓN"];
    libro(&exportado, &[
        ("Espera", vec![titulos.clone()]),
        ("Cumplimiento", vec![titulos, vec!["P-1-2026", "Juzgado de Concepción", "11111111-2", "Persona Uno", "Aurora"], vec!["P-2-2026", "Juzgado de Concepción", "22222222-3", "Persona Dos", "Aurora"]]),
    ]);
    let c = correr(&Fuentes { base: ruta, capturas: vec![], legado: Some(exportado), control_previo: None });
    assert_eq!(c.alertas.iter().filter(|a| a.codigo == "FUENTE_SIN_COLUMNA").count(), 1);
    let heredado = c.alertas.iter().find(|a| a.mensaje.contains("heredado")).expect("explicación del SI");
    for parte in ["planilla", "no se pudo vincular", "Qué hacer"] {
        assert!(heredado.mensaje.contains(parte), "{parte}: {}", heredado.mensaje);
    }
}
