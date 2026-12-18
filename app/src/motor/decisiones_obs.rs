//! Reglas OBS del 18-dic-2026 (64 decisiones y precisiones I-B, II-B, III-A, IV-A) sobre datos ficticios.
//! Cada caso cita sus decisiones; `DECISIONES_CUBIERTAS` falla si se pierde alguno.

use super::*;
use crate::captura_trabajo::{EscritoCausa, NotaCentro, ResumenEscritos, ResumenHistorico, TramiteCausa};
use std::cell::RefCell;
use std::sync::Arc;

const CORTE: &str = "2026-12-18";

thread_local! {
    static CUBIERTAS: RefCell<BTreeSet<u8>> = const { RefCell::new(BTreeSet::new()) };
}

fn cubre(decisiones: &[u8]) {
    CUBIERTAS.with(|c| c.borrow_mut().extend(decisiones.iter().copied()));
}

fn d(s: &str) -> NaiveDate {
    s.parse().unwrap()
}

fn nota(fecha: &str, texto: &str) -> NotaCentro {
    NotaCentro { fecha: d(fecha), texto: texto.into() }
}

fn tramite(fecha: &str, desc: &str, folio: &str) -> TramiteCausa {
    TramiteCausa {
        fecha: d(fecha),
        descripcion: desc.into(),
        folio: folio.into(),
        referencia: String::new(),
        tipo: "resolucion".into(),
        contexto: false,
    }
}

fn sis(programas: &[(&str, Option<&str>)]) -> Option<ResumenHistorico> {
    Some(ResumenHistorico {
        cobertura: "COMPLETA".into(),
        verificada: true,
        vigentes: programas.iter().map(|(p, _)| p.to_string()).collect(),
        ingresos_vigentes: programas.iter().filter_map(|(p, f)| f.map(|f| (p.to_string(), d(f)))).collect(),
        ..Default::default()
    })
}

struct Caso {
    mode: Mode,
    campos: Vec<(&'static str, Cell)>,
    captura: ContextoFila,
    hoja2: Option<NaiveDate>,
    peticion: Option<NaiveDate>,
    cfg: Config,
}

impl Caso {
    fn nuevo(mode: Mode, programa: &str) -> Self {
        Caso {
            mode,
            campos: vec![
                ("tribunal", Cell::Text("Juzgado de Letras de Laja".into())),
                ("programa", Cell::Text(programa.into())),
                ("nombre", Cell::Text("Ana Ficticia".into())),
            ],
            captura: ContextoFila::default(),
            hoja2: None,
            peticion: None,
            cfg: Config::default(),
        }
    }

    fn campo(mut self, k: &'static str, v: Cell) -> Self {
        self.campos.push((k, v));
        self
    }

    fn evaluar(&self) -> Resultado {
        let cols: Cols = self.campos.iter().enumerate().map(|(i, (k, _))| (*k, i)).collect();
        let values: Vec<Cell> = self.campos.iter().map(|(_, v)| v.clone()).collect();
        let mut pre = Prepaso::default();
        if let Some(p) = self.peticion {
            pre.peticion_cuenta.insert(0, p);
        }
        evaluar_con_captura(&self.cfg, self.mode, &Fila { values: &values, cols: &cols }, d(CORTE), (&pre, 0), self.hoja2, Some(&self.captura))
    }
}

fn espera(programa: &str, notas: Vec<NotaCentro>) -> Caso {
    let mut c = Caso::nuevo(Mode::Espera, programa).campo("espera", Cell::Number(40.0));
    c.captura.notas_centro = notas.into();
    c
}

fn acciones_de(r: &Resultado) -> Vec<&'static str> {
    acciones(&r.eventos, None, d(CORTE))
}

#[test]
fn proyeccion_futura_actual_y_vencida_con_constancia_sis() {
    let futura = || vec![nota("2026-11-20", "Ana AFT: El programa proyecta ingreso para marzo de 2027.")];
    let mut c = espera("AFT Ejemplo", futura());
    c.captura.historico = sis(&[("AFT EJEMPLO", Some("2026-12-15"))]);
    let r = c.evaluar();
    assert_eq!(r.observacion, "Ana AFT: Medida revisada, a la espera de ingreso efectivo. El programa proyecta el ingreso para marzo de 2027. Por parte de este Centro solamente se remite correo electrónico al programa consultando la fecha estimada de ingreso. (En SIS consta ingreso efectivo con fecha 15 de diciembre de 2026).");
    assert_eq!(acciones_de(&r), ["programa_espera"], "Laja con 40 días: sin proyecto de petición de cuenta");
    assert_eq!(r.sufijo_sis.as_deref(), Some("(En SIS consta ingreso efectivo con fecha 15 de diciembre de 2026)."));
    assert_eq!(r.observacion.matches("En SIS consta").count(), 1);
    cubre(&[1, 6, 7]);

    let mes = espera("AFT Ejemplo", vec![nota("2026-11-20", "Programa proyecta fecha de ingreso para diciembre de 2026.")]);
    let r = mes.evaluar();
    assert_eq!(r.observacion, "Ana AFT: Medida revisada, a la espera de ingreso efectivo. El programa proyectó el ingreso para diciembre de 2026. Se remite correo electrónico al programa consultando la fecha de ingreso efectivo.");
    assert_eq!(acciones_de(&r), ["programa_espera"]);
    cubre(&[2]);

    let vencida = espera("AFT Ejemplo", vec![nota("2026-10-20", "El programa proyecta ingreso para noviembre de 2026.")]);
    let r = vencida.evaluar();
    assert_eq!(r.observacion, "Ana AFT: El programa proyectó el ingreso efectivo para noviembre de 2026. Al 18 de diciembre de 2026, RUS mantiene la intervención en espera. Se remite proyecto de resolución pidiendo cuenta del ingreso efectivo y correo electrónico al programa consultando al respecto.");
    assert_eq!(acciones_de(&r), ["programa_espera", "PC_IE"]);
    cubre(&[3]);

    let r = espera("DCE Ejemplo", futura()).evaluar();
    assert!(r.eventos.contains(&"ESPERA.E05_SOLO_CORREO".to_string()) && !r.eventos.iter().any(|e| e.starts_with("ESPERA.E07")), "{:?}", r.eventos);
    cubre(&[4]);

    // Una reiteración íntegra posterior no reactiva el proyecto de ingreso (1–4, 7 y 51).
    let mut notas = futura();
    notas.push(nota("2026-12-01", "Ana AFT: Se reitera observación anterior del 20 de noviembre de 2026."));
    let r = espera("AFT Ejemplo", notas).evaluar();
    assert!(r.eventos.contains(&"ESPERA.E07_PROYECCION_FUTURA".to_string()));
    assert_eq!(acciones_de(&r), ["programa_espera"]);
    cubre(&[51]);

    // Bandera desactivada: redacción del 20-nov (paridad).
    let mut previa = espera("AFT Ejemplo", futura());
    previa.cfg.reglas_obs_dic2026 = false;
    assert_eq!(previa.evaluar().eventos, ["ESPERA.E07_PROYECCION"]);
    cubre(&[61]);
}

#[test]
fn fecha_ingreso_sis_se_lee_con_valores_inequivocos() {
    let valores = ["2/10/2026", "11/25/2025"];
    let formato = formato_fecha_sis(valores.iter().copied());
    assert_eq!(formato, Some(true), "11/25 solo admite mes/día");
    assert_eq!(leer_fecha_sis("2/10/2026", formato), Some(d("2026-02-10")));
    assert_eq!(formato_fecha_sis(["2/10/2026", "3/4/2026"].into_iter()), None);
    assert_eq!(leer_fecha_sis("2/10/2026", None), None, "sin formato comprobable no se inventa la fecha");
    assert_eq!(leer_fecha_sis("2026-02-10", None), Some(d("2026-02-10")));
    cubre(&[55]);
}

fn cumplimiento(programa: &str) -> Caso {
    Caso::nuevo(Mode::Cumplimiento, programa)
        .campo("egreso_proy", Cell::Date(d("2027-06-10")))
        .campo("dias_egresar", Cell::Number(174.0))
        .campo("dias_cumpl", Cell::Number(200.0))
}

#[test]
fn prorroga_con_termino_del_egreso_de_rus() {
    let mut c = cumplimiento("PRM Ejemplo");
    c.captura.tramites = Some(vec![tramite("2026-12-10", "Prorroga", "125")].into());
    c.hoja2 = Some(d("2027-03-15"));
    let r = c.evaluar();
    assert_eq!(r.observacion, "Ana PRM: Próximo informe de avance de PRM Ejemplo vence el 15 de marzo de 2027. Por resolución de fecha 10 de diciembre de 2026 (folio 125) se prorroga la vigencia de la medida hasta el 10 de junio de 2027.");
    assert!(r.explicaciones.iter().any(|e| e.contains("egreso proyectado registrado en RUS")));
    cubre(&[8, 62]);

    c.hoja2 = Some(d("2027-06-10"));
    let r = c.evaluar();
    assert_eq!(r.observacion, "Ana PRM: Próximo informe de avance de PRM Ejemplo vence el 10 de junio de 2027. Por resolución de fecha 10 de diciembre de 2026 (folio 125) se prorroga la vigencia de la medida.");

    // Prórroga nueva y medida próxima a vencer: ambas y alerta interna (10).
    let mut por_vencer = Caso::nuevo(Mode::Cumplimiento, "PRM Ejemplo")
        .campo("egreso_proy", Cell::Date(d("2027-01-10")))
        .campo("dias_egresar", Cell::Number(23.0))
        .campo("dias_cumpl", Cell::Number(200.0));
    por_vencer.captura.tramites = Some(vec![tramite("2026-12-10", "Prorroga", "125")].into());
    let r = por_vencer.evaluar();
    assert_eq!(r.observacion, "Ana PRM: Medida próxima a vencer en RUS el 10 de enero de 2027. Por resolución de fecha 10 de diciembre de 2026 (folio 125) se prorroga la vigencia de la medida.");
    assert!(r.marcas.iter().any(|m| m.codigo == "PRORROGA_REVISAR"));
    cubre(&[10]);

    // Egreso de RUS anterior a la prórroga: sin término y el egreso aparte (9).
    let mut inconsistente = Caso::nuevo(Mode::Cumplimiento, "PRM Ejemplo")
        .campo("egreso_proy", Cell::Date(d("2026-12-05")))
        .campo("dias_egresar", Cell::Number(200.0))
        .campo("dias_cumpl", Cell::Number(200.0));
    inconsistente.captura.tramites = Some(vec![tramite("2026-12-10", "Prorroga", "125")].into());
    let r = inconsistente.evaluar();
    assert!(r.observacion.contains("se prorroga la vigencia de la medida. RUS registra como fecha de egreso proyectado el 5 de diciembre de 2026."), "{}", r.observacion);
    cubre(&[9]);
}

#[test]
fn busqueda_solo_ultimo_ciclo_en_una_oracion() {
    let tramites = vec![
        tramite("2026-11-02", "Orden de búsqueda", "100"),
        tramite("2026-11-05", "Termino de búsqueda", "102"),
        tramite("2026-12-03", "Orden de búsqueda", "125"),
        tramite("2026-12-08", "Deja sin efecto búsqueda", "131"),
    ];
    let mut c = espera("AFT Ejemplo", vec![nota("2026-10-20", "Ana AFT: Medida revisada.")]);
    c.captura.tramites = Some(tramites.clone().into());
    let r = c.evaluar();
    assert!(r.observacion.contains("Por resolución de fecha 3 de diciembre de 2026 (folio 125) se decretó orden de búsqueda, que se dejó sin efecto por resolución de fecha 8 de diciembre de 2026 (folio 131)."), "{}", r.observacion);
    assert!(!r.observacion.contains("folio 100"), "solo el último ciclo");
    cubre(&[25, 26]);

    let mut c = espera("AFT Ejemplo", vec![nota("2026-12-04", "Ana AFT: Se hace presente que a folio 125 se decretó orden de búsqueda.")]);
    c.captura.tramites = Some(tramites.into());
    let r = c.evaluar();
    assert!(r.observacion.contains("Por resolución de fecha 8 de diciembre de 2026 (folio 131) se dejó sin efecto la orden de búsqueda decretada el 3 de diciembre de 2026."), "{}", r.observacion);
    assert!(!r.observacion.contains("se decretó orden de búsqueda,"));
}

#[test]
fn otros_programas_sis_en_una_oracion_sin_dce_y_con_reingreso() {
    let mut c = cumplimiento("PRM Ejempo");
    c.captura.historico = sis(&[
        ("PRM EJEMPLO", Some("2026-01-05")),
        ("AFT Ejemplo", Some("2026-10-12")),
        ("Residencia Ejemplo", Some("2026-12-05")),
        ("DCE Ejemplo", Some("2026-11-01")),
    ]);
    let r = c.evaluar();
    assert!(r.observacion.contains("Se hace presente que Ana cuenta con ingreso efectivo al programa AFT Ejemplo desde el 12 de octubre de 2026 y al programa Residencia Ejemplo desde el 5 de diciembre de 2026, según consta en SIS."), "{}", r.observacion);
    assert!(!r.observacion.contains("DCE Ejemplo") && !r.observacion.contains("PRM EJEMPLO"), "{}", r.observacion);
    assert_eq!(r.otros_programas, ["AFT Ejemplo", "Residencia Ejemplo"]);
    assert!(r.explicaciones.iter().any(|e| e.contains("similitud")), "PRM Ejempo ≈ PRM EJEMPLO (IV-A)");
    cubre(&[21, 22, 23, 24, 27]);

    let constancia = |fecha| vec![Arc::from(vec![nota(fecha, "Ana PRM: Se hace presente que Ana cuenta con ingreso efectivo al programa AFT Ejemplo.")])].into();
    c.captura.historico = sis(&[("AFT Ejemplo", Some("2026-10-12"))]);
    c.captura.notas_persona = constancia("2026-09-01");
    assert!(c.evaluar().observacion.contains("AFT Ejemplo desde el 12 de octubre de 2026"), "reingreso posterior a la constancia (28)");
    c.captura.notas_persona = constancia("2026-10-20");
    assert!(!c.evaluar().observacion.contains("AFT Ejemplo"), "ya consignado");
    cubre(&[28]);

    // Códigos de proyecto distintos: no se fusionan aunque el nombre supere el 80 % (IV-A).
    let mut codigos = cumplimiento("PPF Talca 101");
    codigos.captura.historico = sis(&[("PPF Talca 102", Some("2026-11-01"))]);
    assert!(codigos.evaluar().observacion.contains("al programa PPF Talca 102 desde el 1 de noviembre de 2026"));
    cubre(&[53]);
}

#[test]
fn composicion_una_locucion_y_misma_resolucion() {
    let mut c = Caso::nuevo(Mode::Cumplimiento, "PRM Ejemplo")
        .campo("egreso_proy", Cell::Date(d("2027-06-10")))
        .campo("dias_egresar", Cell::Number(174.0))
        .campo("dias_cumpl", Cell::Number(200.0))
        .campo("curador", Cell::Empty);
    c.captura.tramites = Some(
        vec![
            tramite("2026-12-01", "Designa abogado", "118"),
            tramite("2026-12-01", "Derecho a ser oído", "118"),
            tramite("2026-12-02", "Resp. continuidad de atención", "120"),
        ]
        .into(),
    );
    c.captura.historico = sis(&[("AFT Ejemplo", Some("2026-10-12"))]);
    let r = c.evaluar();
    assert_eq!(r.observacion.matches("e hace presente que").count(), 1, "{}", r.observacion);
    assert!(!r.observacion.contains("Asimismo"));
    assert!(r.observacion.contains("En resolución de fecha 2 de diciembre de 2026 (folio 120), consta respuesta sobre la continuidad de atención."), "{}", r.observacion);
    assert!(r.observacion.contains("En resolución de fecha 1 de diciembre de 2026 (folio 118), constan los trámites «Designa abogado» y «Derecho a ser oído»."), "{}", r.observacion);
    cubre(&[45, 46, 47]);
}

#[test]
fn mayoria_curadores_fichas_y_causa_finalizada() {
    let mayoria = cumplimiento("PRM Ejemplo").campo("nacimiento", Cell::Date(d("2009-01-15")));
    let r = mayoria.evaluar();
    assert!(r.observacion.contains("Ana alcanzará la mayoría de edad el 15 de enero de 2027, con anterioridad a la fecha de egreso proyectado registrada en RUS."), "{}", r.observacion);
    assert!(!r.observacion.contains("El egreso proyectado es posterior"));
    cubre(&[35, 36]);

    let celda = Cell::Text("Curador Uno - Institución: Entidad A#Curador Dos - Institución: Entidad B".into());
    let mut t5 = cumplimiento("PRM Ejemplo").campo("curador", celda);
    let r = t5.evaluar();
    assert!(r.observacion.contains("Ana registra 2 instituciones distintas como curadores ad litem en RUS. Se sugiere regularizar dicha situación."), "{}", r.observacion);
    t5.captura.notas_centro = vec![nota("2026-10-06", "Ana PRM: Ana registra 2 instituciones distintas como curadores ad litem en RUS. Se sugiere regularizar dicha situación.")].into();
    let r = t5.evaluar();
    assert!(r.observacion.contains("Ana registra 2 instituciones distintas como curadores ad litem en RUS; se reitera la sugerencia formulada en la observación del 6 de octubre de 2026."), "{}", r.observacion);
    cubre(&[19, 20]);

    let mut antigua = cumplimiento("RES Ejemplo").campo("ficha_ind", Cell::Date(d("2026-03-02")));
    antigua.captura.notas_centro = vec![nota("2026-10-06", "Ana RES: Ficha individual actualizada por última vez el 2 de marzo de 2026. Se sugiere actualizarla.")].into();
    let r = antigua.evaluar();
    assert!(r.observacion.contains("Ficha individual actualizada por última vez el 2 de marzo de 2026; se reitera la sugerencia formulada en la observación del 6 de octubre de 2026."), "{}", r.observacion);
    cubre(&[29, 30]);

    let mut reciente = cumplimiento("RES Ejemplo").campo("ficha_ind", Cell::Date(d("2026-12-10")));
    assert!(!reciente.evaluar().observacion.contains("Ficha individual actualizada el"));
    reciente.captura.notas_centro = vec![nota("2026-10-06", "Ana RES: No registra ficha individual en RUS. Se sugiere confeccionarla.")].into();
    assert!(reciente.evaluar().observacion.contains("Ficha individual actualizada el 10 de diciembre de 2026."));
    cubre(&[31]);

    let mut fin = cumplimiento("PRM Ejemplo").campo("rit", Cell::Text("P-10-2099".into()));
    fin.captura.tramites = Some(vec![tramite("2026-11-30", "Dictación de sentencia", "110")].into());
    let r = fin.evaluar();
    assert_eq!(r.observacion, "Ana PRM: Atendido que la causa se encuentra finalizada, se remite proyecto de resolución que aplica nomenclatura “Egreso de servicio protección especializada y otras redes”, a fin de regularizar informáticamente la causa.");
    assert!(acciones_de(&r).contains(&"NOMENCL"));
    cubre(&[42, 43]);
}

#[test]
fn informes_pendiente_y_peticion_de_cuenta() {
    let base = || Caso::nuevo(Mode::Informes, "PRM Ejemplo").campo("vencimiento", Cell::Date(d("2026-12-10")));
    let mut pendiente = base();
    pendiente.captura.ingreso_id = "ingreso-ficticio".into();
    pendiente.captura.escritos = Some(ResumenEscritos {
        cobertura: "COMPLETA".into(),
        datos: vec![EscritoCausa { tipo: "inf cump programa ambulatorio".into(), estado: "pendiente".into(), vinculo: Some(("ingreso-ficticio".into(), Some(d("2026-12-10")))) }].into(),
        ..Default::default()
    });
    let r = pendiente.evaluar();
    assert_eq!(r.observacion, "Ana PRM: Informe de avance vencido en RUS desde el 10 de diciembre de 2026. Pendiente de resolver, informe de avance.");
    assert!(acciones_de(&r).is_empty(), "sin correo ni proyecto del mismo informe");
    cubre(&[13, 14]);

    let mut vencido = Caso::nuevo(Mode::Informes, "PRM Ejemplo").campo("vencimiento", Cell::Date(d("2026-11-01")));
    assert_eq!(acciones_de(&vencido.evaluar()), ["programa_vencido", "PC_INFO"], "sin fecha manual rige la regla actual");
    vencido.peticion = Some(d("2026-12-01"));
    let r = vencido.evaluar();
    assert!(r.observacion.contains("El Tribunal pidió cuenta del informe el 1 de diciembre de 2026; el plazo de 30 días"), "{}", r.observacion);
    assert!(acciones_de(&r).is_empty());
    vencido.peticion = Some(d("2026-11-10"));
    let r = vencido.evaluar();
    assert!(r.observacion.contains("Habiéndose pedido cuenta del informe el 10 de noviembre de 2026"), "{}", r.observacion);
    assert_eq!(acciones_de(&r), ["programa_vencido", "PC_INFO"]);
    cubre(&[15, 16]);
}

#[test]
fn textos_nuevos_tienen_vista_previa_completa() {
    for (k, t) in crate::config::TEXTOS_REGISTRO {
        let previa = vista_previa_ficticia(t);
        assert!(!previa.contains('{'), "{k}: variable sin ejemplo en la vista previa: {previa}");
    }
    assert_eq!(crate::config::TEXTOS_REGISTRO.len(), 24);
    assert_eq!(Config::default().umbral("peticion_cuenta"), 30);
    assert_eq!(Config::default().umbral("similitud_programas"), 80);
    cubre(&[11, 61]);
}

/// Decisiones con un caso en este módulo. Las demás se mantienen con las reglas vigentes (5, 12, 17, 18, 32–34, 37–41,
/// 44, 48–50, 52, 54, 56–60, 63 y 64) o se acreditan en la cronología y en Trabajo.
const DECISIONES_CUBIERTAS: usize = 39;

#[test]
fn z_conteo_de_decisiones_cubiertas() {
    proyeccion_futura_actual_y_vencida_con_constancia_sis();
    fecha_ingreso_sis_se_lee_con_valores_inequivocos();
    prorroga_con_termino_del_egreso_de_rus();
    busqueda_solo_ultimo_ciclo_en_una_oracion();
    otros_programas_sis_en_una_oracion_sin_dce_y_con_reingreso();
    composicion_una_locucion_y_misma_resolucion();
    mayoria_curadores_fichas_y_causa_finalizada();
    informes_pendiente_y_peticion_de_cuenta();
    textos_nuevos_tienen_vista_previa_completa();
    let n = CUBIERTAS.with(|c| c.borrow().len());
    println!("DECISIONES_OBS: {n} decisiones con caso");
    assert_eq!(n, DECISIONES_CUBIERTAS);
}
