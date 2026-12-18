//! T06 y T07 · Reglas puras Q, V, W, H e I (P05–P13).

use chrono::NaiveDate;
use flow_residencia::decision::{Accion, Resultado};
use flow_residencia::reglas::ambulatoria::{self, Historico, Programa};
use flow_residencia::reglas::bitacora::{self, Intervencion};
use flow_residencia::reglas::edad;
use flow_residencia::reglas::orden::{self, Contexto, Estado, Historia, Inventario, Persona, Tramite};
use flow_residencia::valor::Valor;

fn d(s: &str) -> NaiveDate {
    s.parse().unwrap()
}
fn t(s: &str) -> Valor {
    Valor::Texto(s.into())
}
fn f(s: &str) -> Valor {
    Valor::Fecha(d(s))
}
const CORTE: &str = "2026-10-31";

// ── Q ───────────────────────────────────────────────────────────────────────

const ORDEN: &str = "Orden de Búsqueda";
const TERMINO: &str = "Término de Búsqueda";
const SIN_EFECTO: &str = "Deja sin efecto Búsqueda";
const PIDE_CUENTA: &str = "Pide cuenta Búsqueda";

fn tr(fecha: &str, folio: &str, descripcion: &str, referencia: &str) -> Tramite {
    Tramite { fecha: d(fecha), folio: folio.into(), descripcion: descripcion.into(), referencia: referencia.into(), fuente: format!("h:{fecha}:{folio}") }
}

fn historia(integral: bool, tramites: Vec<Tramite>) -> Historia {
    Historia { tramites, integral, completa: true, desde: Some(d("2026-01-01")), hasta: Some(d(CORTE)), motivo: String::new() }
}

fn personas(n: usize) -> Vec<Persona> {
    [("A", "Persona Ficticia A"), ("B", "Persona Ficticia B")]
        .iter()
        .take(n)
        .map(|(id, nombre)| Persona { id: (*id).into(), nombre: (*nombre).into() })
        .collect()
}

const DE_A: &str = "Respecto de Persona Ficticia A";

fn q_con(h: Historia, persona: &str, base: &str, cambiar: impl FnOnce(&mut Contexto)) -> Resultado {
    let mut c = Contexto { corte: d(CORTE), historia: h, personas: personas(2), unica_confirmada: None, inventario: None };
    cambiar(&mut c);
    let analisis = orden::analizar(&c);
    orden::resolver(&c, &analisis, persona, &t(base), false)
}

fn q(h: Historia, persona: &str, base: &str) -> Resultado {
    q_con(h, persona, base, |_| {})
}

fn es(r: &Resultado, accion: Accion, aplicado: &str) {
    assert_eq!((r.accion, r.aplicado.texto().as_str()), (accion, aplicado), "{} · {:?}", r.motivo, r.alertas);
}

#[test]
fn p05_orden_atribuida_en_causa_compartida_marca_si_solo_a_quien_corresponde() {
    let h = historia(false, vec![tr("2026-10-15", "10", ORDEN, DE_A)]);
    es(&q(h.clone(), "A", "NO"), Accion::Escribir, "SI");
    es(&q(h, "B", "NO"), Accion::Conservar, "NO");
}

#[test]
fn p05_orden_al_unico_nna_visible_atribuye_automaticamente_y_compartida_sin_mencion_revisa() {
    let h = historia(false, vec![tr("2026-10-15", "10", ORDEN, "Sin referencia.")]);
    let unico_visible = q_con(h.clone(), "A", "NO", |c| c.personas = personas(1));
    es(&unico_visible, Accion::Escribir, "SI");
    let compartida = q(h, "A", "NO");
    es(&compartida, Accion::Revisar, "NO");
    assert!(!compartida.alertas.is_empty());
}

#[test]
fn p05_orden_generica_en_compartida_revisa_y_vigencia_parcial_marca_si_con_alerta() {
    let generica = q(historia(false, vec![tr("2026-10-15", "10", ORDEN, "")]), "A", "");
    es(&generica, Accion::Revisar, "");
    // Ventana que no llega al corte, lectura parcial u orden de contexto anterior: marca SI con alerta de cobertura.
    let mut corta = historia(false, vec![tr("2026-10-15", "10", ORDEN, DE_A)]);
    corta.hasta = Some(d("2026-10-20"));
    let r_corta = q(corta.clone(), "A", "NO");
    es(&r_corta, Accion::Escribir, "SI");
    assert!(r_corta.alertas.iter().any(|a| a.contains("precaución")), "{:?}", r_corta.alertas);
    corta.hasta = Some(d(CORTE));
    corta.completa = false;
    let r_parcial = q(corta, "A", "NO");
    es(&r_parcial, Accion::Escribir, "SI");
    assert!(r_parcial.alertas.iter().any(|a| a.contains("precaución")), "{:?}", r_parcial.alertas);
    let r_contexto = q(historia(false, vec![tr("2025-12-01", "3", ORDEN, DE_A)]), "A", "NO");
    es(&r_contexto, Accion::Escribir, "SI");
    assert!(r_contexto.alertas.iter().any(|a| a.contains("precaución")), "{:?}", r_contexto.alertas);
}

#[test]
fn p05_un_nombre_contenido_en_otro_no_atribuye() {
    let h = historia(false, vec![tr("2026-10-15", "10", ORDEN, "Respecto de Persona Ficticia Ana")]);
    es(&q(h, "A", "NO"), Accion::Revisar, "NO");
}

#[test]
fn p06_no_solo_con_cobertura_suficiente() {
    let tramites = vec![tr("2026-10-01", "10", ORDEN, DE_A), tr("2026-10-20", "12", TERMINO, DE_A)];
    let pleno = q(historia(true, tramites.clone()), "A", "SI");
    es(&pleno, Accion::Escribir, "NO");
    assert!(pleno.alertas.iter().any(|a| a.contains("revisar el cambio")), "{:?}", pleno.alertas);
    // Ventana acotada o parcial con cierre registrado: aplica NO y deja alerta para revisar el cambio.
    let acotada = q(historia(false, tramites.clone()), "A", "SI");
    es(&acotada, Accion::Escribir, "NO");
    assert!(acotada.alertas.iter().any(|a| a.contains("revisar el cambio")), "{:?}", acotada.alertas);
    let mut parcial = historia(true, tramites);
    parcial.completa = false;
    let r_parcial = q(parcial, "A", "SI");
    es(&r_parcial, Accion::Escribir, "NO");
    assert!(r_parcial.alertas.iter().any(|a| a.contains("revisar el cambio")), "{:?}", r_parcial.alertas);
    let pide = historia(true, vec![tr("2026-10-01", "10", ORDEN, DE_A), tr("2026-10-20", "12", PIDE_CUENTA, DE_A)]);
    es(&q(pide, "A", "NO"), Accion::Escribir, "SI");
}

#[test]
fn p06_un_inventario_verificado_y_periodos_continuos_permiten_no() {
    let mut h = historia(false, vec![tr("2026-10-20", "12", SIN_EFECTO, DE_A)]);
    h.desde = Some(d("2026-10-01"));
    let inventario = Inventario { fecha: d("2026-09-30"), abiertas: vec![("A".into(), tr("2026-09-10", "4", ORDEN, DE_A))] };
    es(&q_con(h.clone(), "A", "SI", |c| c.inventario = Some(inventario.clone())), Accion::Escribir, "NO");
    // Con un hueco entre el inventario y la ventana, igualmente aplica NO con alerta para revisar el cambio.
    h.desde = Some(d("2026-10-05"));
    let con_hueco = q_con(h, "A", "SI", |c| c.inventario = Some(inventario));
    es(&con_hueco, Accion::Escribir, "NO");
    assert!(con_hueco.alertas.iter().any(|a| a.contains("sin cobertura integral")), "{:?}", con_hueco.alertas);
}

#[test]
fn orden_cierre_cercano_aplica_no_con_alerta_y_v_sugiere_no_sin_programas_vigentes() {
    // Una sola orden con cierre por cercanía (sin mención de persona en causa compartida con única orden previa).
    let tramites = vec![tr("2026-10-05", "11", ORDEN, DE_A), tr("2026-10-20", "12", TERMINO, "")];
    let r = q(historia(true, tramites), "A", "SI");
    es(&r, Accion::Escribir, "NO");
    assert!(r.alertas.iter().any(|a| a.contains("cierre cercano") && a.contains("revisar el cambio")), "{:?}", r.alertas);

    // V: histórico completo y verificado sin programas vigentes y base SI → propone NO en Revisar.
    let h_vacio = Historico { cobertura: "VACIA_COMPROBADA".into(), discordante: false, programas: vec![] };
    let rv = ambulatoria::evaluar(&ambulatoria::Entrada {
        base: &t("SI"),
        es_alta: false,
        ficha_ambulatoria: None,
        historico: Some(&h_vacio),
        programa_actual: "Residencia Ficticia",
    });
    assert_eq!(rv.accion, Accion::Revisar);
    assert_eq!(rv.aplicado.texto(), "SI");
    assert_eq!(rv.propuesto.texto(), "NO");
}

#[test]
fn p07_la_cercania_es_solo_propuesta_y_los_cierres_explicitos_permiten_no_y_reabrir() {
    let mut tramites = vec![
        tr("2026-10-01", "10", ORDEN, DE_A),
        tr("2026-10-05", "11", ORDEN, DE_A),
        tr("2026-10-20", "12", TERMINO, ""),
    ];
    let dudoso = q(historia(true, tramites.clone()), "A", "SI");
    // La orden 10 sigue abierta y es independiente de la duda: sostiene el SI (tabla del §5.2) con la alerta.
    es(&dudoso, Accion::Conservar, "SI");
    assert!(dudoso.alertas.iter().any(|a| a.contains("cercanía")), "{:?}", dudoso.alertas);
    // La propuesta apunta a la orden anterior más cercana (folio 11).
    let c = Contexto { corte: d(CORTE), historia: historia(true, tramites.clone()), personas: personas(2), unica_confirmada: None, inventario: None };
    let propuestas: Vec<_> = orden::analizar(&c)
        .ordenes
        .into_iter()
        .filter(|o| matches!(o.estado, Estado::Propuesta { .. }))
        .map(|o| o.orden.folio)
        .collect();
    assert_eq!(propuestas, ["11"]);

    tramites[2] = tr("2026-10-20", "12", TERMINO, "Orden de folio 10");
    tramites.push(tr("2026-10-21", "13", SIN_EFECTO, "Se deja sin efecto la orden de folio 11"));
    es(&q(historia(true, tramites.clone()), "A", "SI"), Accion::Escribir, "NO");
    tramites.push(tr("2026-10-30", "20", ORDEN, DE_A));
    es(&q(historia(true, tramites), "A", "NO"), Accion::Escribir, "SI");
}

#[test]
fn p07_un_solo_orden_y_un_cierre_atribuido_es_inequivoco() {
    let h = historia(true, vec![tr("2026-10-01", "10", ORDEN, DE_A), tr("2026-10-20", "12", TERMINO, DE_A)]);
    let r = q(h, "A", "SI");
    es(&r, Accion::Escribir, "NO");
    assert!(r.motivo.contains("10") && r.motivo.contains("12"), "{}", r.motivo);
}

#[test]
fn p08_mismo_dia_se_ordena_por_folio_y_sin_folio_no_cierra() {
    let con_folio = vec![tr("2026-10-01", "10", ORDEN, DE_A), tr("2026-10-01", "11", TERMINO, DE_A)];
    es(&q(historia(true, con_folio), "A", "SI"), Accion::Escribir, "NO");
    let sin_folio = vec![tr("2026-10-01", "", ORDEN, DE_A), tr("2026-10-01", "", TERMINO, DE_A)];
    es(&q(historia(true, sin_folio), "A", "NO"), Accion::Revisar, "NO");
}

#[test]
fn p08_cronologia_contradictoria_y_cierre_anterior_quedan_documentados() {
    // El folio dice posterior y la fecha dice anterior.
    let contradictorio = vec![tr("2026-10-10", "10", ORDEN, DE_A), tr("2026-10-01", "15", TERMINO, DE_A)];
    let r = q(historia(true, contradictorio), "A", "SI");
    es(&r, Accion::Revisar, "SI");
    assert!(r.alertas.iter().any(|a| a.contains("contradice")), "{:?}", r.alertas);
    let previo = vec![tr("2026-10-01", "5", TERMINO, DE_A), tr("2026-10-10", "10", ORDEN, DE_A)];
    let r = q(historia(true, previo), "A", "NO");
    es(&r, Accion::Escribir, "SI");
    assert!(r.alertas.iter().any(|a| a.contains("sin orden anterior")), "{:?}", r.alertas);
}

#[test]
fn p08_un_cierre_duplicado_nunca_extingue_dos_ordenes() {
    let tramites = vec![
        tr("2026-10-01", "10", ORDEN, DE_A),
        tr("2026-10-05", "11", ORDEN, DE_A),
        tr("2026-10-20", "12", TERMINO, "folio 11"),
        tr("2026-10-21", "13", TERMINO, "folio 11"),
    ];
    let c = Contexto { corte: d(CORTE), historia: historia(true, tramites), personas: personas(2), unica_confirmada: None, inventario: None };
    let a = orden::analizar(&c);
    let abierta = a.ordenes.iter().find(|o| o.orden.folio == "10").unwrap();
    assert!(!matches!(abierta.estado, Estado::Cerrada { .. }), "{:?}", abierta.estado);
    assert!(a.alertas.iter().any(|x| x.contains("ya cerrada")), "{:?}", a.alertas);
    assert_ne!(orden::resolver(&c, &a, "A", &t("SI"), false).aplicado.texto(), "NO");
}

#[test]
fn p08_ignora_hechos_posteriores_al_corte() {
    let h = historia(true, vec![tr("2026-10-01", "10", ORDEN, DE_A), tr("2026-11-02", "12", TERMINO, DE_A)]);
    es(&q(h, "A", "NO"), Accion::Escribir, "SI");
}

#[test]
fn p06_sin_antecedente_ni_previo_queda_vacio_y_un_si_heredado_se_alerta() {
    es(&q(historia(true, vec![]), "A", ""), Accion::Conservar, "");
    let r = q(historia(false, vec![]), "A", "SI");
    es(&r, Accion::Conservar, "SI");
    assert!(r.alertas.iter().any(|a| a.contains("heredado")), "{:?}", r.alertas);
}

// ── V ───────────────────────────────────────────────────────────────────────

fn programa(nombre: &str, fecha: &str, causal: &str) -> Programa {
    Programa { nombre: nombre.into(), egreso_fecha: fecha.into(), egreso_causal: causal.into(), pertenencia_verificada: true, fuente: "hp".into() }
}

fn historico(programas: Vec<Programa>) -> Historico {
    Historico { cobertura: "COMPLETA".into(), discordante: false, programas }
}

fn v(h: Option<Historico>, base: &str, actual: &str) -> Resultado {
    ambulatoria::evaluar(&ambulatoria::Entrada { base: &t(base), es_alta: false, ficha_ambulatoria: None, historico: h.as_ref(), programa_actual: actual })
}

#[test]
fn p09_cada_sigla_inicial_completa_acredita_si() {
    for sigla in ["AFT", "PRM", "PRI", "PDC", "PEE", "PPF", "PIE"] {
        for nombre in [format!("{sigla} Ejemplo"), format!("{sigla}-PF Ejemplo"), sigla.to_lowercase() + " ejemplo"] {
            es(&v(Some(historico(vec![programa(&nombre, "--", "SIN INFORMACIÓN")])), "", "Residencia X"), Accion::Escribir, "SI");
            // Un NO registrado no pasa solo a SI (brecha con la planilla final): queda propuesto.
            let r = v(Some(historico(vec![programa(&nombre, "--", "SIN INFORMACIÓN")])), "NO", "Residencia X");
            es(&r, Accion::Revisar, "NO");
            assert_eq!(r.propuesto.texto(), "SI");
        }
    }
    // Guiones tipográficos también reconocidos.
    es(&v(Some(historico(vec![programa("PRM E", "\u{2014}\u{2013}", "Sin Informacion")])), "", "Residencia X"), Accion::Escribir, "SI");
}

#[test]
fn p09_las_demas_variantes_conservan_el_previo() {
    for p in [
        programa("PRMA Ejemplo", "--", "SIN INFORMACIÓN"),
        programa("PIEA Ejemplo", "--", "SIN INFORMACIÓN"),
        programa("Centro PRM Ejemplo", "--", "SIN INFORMACIÓN"),
        programa("Centro PIE Ejemplo", "--", "SIN INFORMACIÓN"),
        programa("PRM Actual", "--", "SIN INFORMACIÓN"),
        programa("PRM Ejemplo", "01-10-2026", "SIN INFORMACIÓN"),
        programa("PRM Ejemplo", "", "SIN INFORMACIÓN"),
        programa("PRM Ejemplo", "---", "SIN INFORMACIÓN"),
        programa("PRM Ejemplo", "--", "EGRESO"),
        programa("", "--", "SIN INFORMACIÓN"),
    ] {
        es(&v(Some(historico(vec![p])), "NO", "prm  actual"), Accion::Conservar, "NO");
    }
}

#[test]
fn p10_ficha_en_altas_historico_parcial_pertenencia_y_discordancia() {
    let alta = ambulatoria::evaluar(&ambulatoria::Entrada {
        base: &Valor::Vacio, es_alta: true, ficha_ambulatoria: Some(d("2026-09-01")), historico: None, programa_actual: "R",
    });
    es(&alta, Accion::Escribir, "SI");
    assert!(alta.regla.contains("ficha"), "{}", alta.regla);
    // En una fila existente la ficha no sobrescribe.
    let existente = ambulatoria::evaluar(&ambulatoria::Entrada {
        base: &t("NO"), es_alta: false, ficha_ambulatoria: Some(d("2026-09-01")), historico: None, programa_actual: "R",
    });
    es(&existente, Accion::Conservar, "NO");
    let bueno = programa("PRM E", "--", "SIN INFORMACIÓN");
    let mut parcial = historico(vec![bueno.clone()]);
    parcial.cobertura = "PARCIAL".into();
    es(&v(Some(parcial.clone()), "", "R"), Accion::Escribir, "SI");
    es(&v(Some(parcial), "NO", "R"), Accion::Revisar, "NO");
    let mut ajeno = programa("OTRO", "--", "x");
    ajeno.pertenencia_verificada = false;
    es(&v(Some(historico(vec![bueno.clone(), ajeno])), "NO", "R"), Accion::Revisar, "NO");
    let mut discordante = historico(vec![bueno.clone()]);
    discordante.discordante = true;
    es(&v(Some(discordante), "NO", "R"), Accion::Revisar, "NO");
    // Programa actual desconocido: el hallazgo podría ser el propio programa.
    es(&v(Some(historico(vec![bueno])), "NO", ""), Accion::Revisar, "NO");
}

// ── W ───────────────────────────────────────────────────────────────────────

fn i(fecha: &str) -> Intervencion {
    Intervencion { fecha: d(fecha), fuente: format!("b:{fecha}") }
}

fn w(base: Valor, propios: &[&str], otros: &[&str]) -> Resultado {
    let propios: Vec<_> = propios.iter().map(|s| i(s)).collect();
    let otros: Vec<_> = otros.iter().map(|s| i(s)).collect();
    bitacora::evaluar(&bitacora::Entrada { corte: d(CORTE), base: &base, propias: &propios, otros_ingresos: &otros, completa: true, inciertas: &[], con_fuente: true })
}

#[test]
fn p11_toma_la_ultima_del_ingreso_y_no_la_de_otro_ingreso() {
    let r = w(Valor::Vacio, &["2026-10-12", "2026-10-22"], &["2026-10-30"]);
    es(&r, Accion::Escribir, "22-10-2026");
    assert!(r.alertas.iter().any(|a| a.contains("otro ingreso")), "{:?}", r.alertas);
}

#[test]
fn p12_conserva_la_fecha_previa_cuando_corresponde() {
    es(&w(f("2026-10-30"), &["2026-10-28"], &[]), Accion::Conservar, "30-10-2026");
    es(&w(f("2026-10-01"), &["2026-10-28"], &[]), Accion::Escribir, "28-10-2026");
    es(&w(t("01-10-2026"), &["2026-10-28"], &[]), Accion::Escribir, "28-10-2026");
    es(&w(t("pendiente"), &["2026-10-28"], &[]), Accion::Revisar, "pendiente");
    es(&w(f("2026-11-15"), &["2026-10-28"], &[]), Accion::Revisar, "15-11-2026");
    es(&w(Valor::Vacio, &["2026-11-01"], &[]), Accion::Conservar, "");
    let solo_otro = w(Valor::Vacio, &[], &["2026-10-28"]);
    es(&solo_otro, Accion::Revisar, "");
    let empate = w(Valor::Vacio, &["2026-10-28", "2026-10-28"], &[]);
    es(&empate, Accion::Escribir, "28-10-2026");
    assert_eq!(empate.fuentes.len(), 2);
}

#[test]
fn p12_sin_tabla_o_con_origen_incierto_queda_constancia() {
    let base = f("2026-10-01");
    let sin = bitacora::evaluar(&bitacora::Entrada { corte: d(CORTE), base: &base, propias: &[], otros_ingresos: &[], completa: false, inciertas: &[], con_fuente: false });
    es(&sin, Accion::Conservar, "01-10-2026");
    assert!(sin.motivo.contains("fuente"), "{}", sin.motivo);
    // Brecha con la planilla final: la última bitácora del mes cuenta aunque su autoría no esté acreditada.
    let dudosas = [i("2026-10-12"), i("2026-10-25")];
    let incierta = bitacora::evaluar(&bitacora::Entrada { corte: d(CORTE), base: &base, propias: &[], otros_ingresos: &[], completa: true, inciertas: &dudosas, con_fuente: true });
    es(&incierta, Accion::Escribir, "25-10-2026");
    assert_eq!(incierta.alertas.len(), 1, "{:?}", incierta.alertas);
    let acreditada_antes = [i("2026-10-20")];
    let mixta = bitacora::evaluar(&bitacora::Entrada { corte: d(CORTE), base: &base, propias: &acreditada_antes, otros_ingresos: &[], completa: true, inciertas: &dudosas, con_fuente: true });
    es(&mixta, Accion::Escribir, "25-10-2026");
    let acreditada_despues = [i("2026-10-30")];
    let gana_propia = bitacora::evaluar(&bitacora::Entrada { corte: d(CORTE), base: &base, propias: &acreditada_despues, otros_ingresos: &[], completa: true, inciertas: &dudosas, con_fuente: true });
    es(&gana_propia, Accion::Escribir, "30-10-2026");
    assert!(gana_propia.alertas.is_empty(), "{:?}", gana_propia.alertas);
    let propia = [i("2026-10-20")];
    let parcial = bitacora::evaluar(&bitacora::Entrada { corte: d(CORTE), base: &base, propias: &propia, otros_ingresos: &[], completa: false, inciertas: &[], con_fuente: true });
    es(&parcial, Accion::Escribir, "20-10-2026");
    // Esta limitación afectaría a todas las filas: no se emite como alerta.
    assert!(parcial.alertas.is_empty(), "{:?}", parcial.alertas);
}

// ── H e I ───────────────────────────────────────────────────────────────────

fn hi(corte: &str, fuente: &[Valor], base_h: Valor, base_i: Valor, informada: &str) -> (Resultado, Resultado) {
    edad::evaluar(&edad::Entrada { corte: d(corte), fuente, base_nacimiento: &base_h, base_edad: &base_i, edad_informada: informada })
}

#[test]
fn p13_anios_cumplidos_alrededor_del_cumpleanos_y_29_de_febrero() {
    let edad_a = |corte: &str, nac: &str| hi(corte, &[t(nac)], Valor::Vacio, Valor::Vacio, "").1.aplicado.texto();
    assert_eq!(edad_a("2026-10-31", "01-11-2010"), "15");
    assert_eq!(edad_a("2026-11-01", "01-11-2010"), "16");
    assert_eq!(edad_a("2027-02-28", "29-02-2012"), "14");
    assert_eq!(edad_a("2027-03-01", "29-02-2012"), "15");
    assert_eq!(edad_a("2028-02-29", "29-02-2012"), "16");
}

#[test]
fn p13_discrepancia_fecha_futura_ausencia_y_serial() {
    let (h, i) = hi(CORTE, &[t("01-11-2010")], Valor::Vacio, Valor::Numero(16.0), "16");
    es(&h, Accion::Escribir, "01-11-2010");
    assert!(matches!(h.aplicado, Valor::Fecha(_)));
    assert_eq!(i.aplicado, Valor::Numero(15.0));
    assert!(i.motivo.contains("16"), "control reproduce la edad de origen: {}", i.motivo);
    assert!(i.alertas.iter().any(|a| a.contains("difiere")));

    let (h, i) = hi(CORTE, &[t("01-11-2030")], f("2012-01-01"), Valor::Numero(14.0), "");
    es(&h, Accion::Revisar, "01-01-2012");
    es(&i, Accion::Revisar, "14");
    let (h, i) = hi(CORTE, &[t("01-01-2012"), t("02-01-2012")], Valor::Vacio, Valor::Vacio, "");
    es(&h, Accion::Revisar, "");
    es(&i, Accion::Revisar, "");
    // Sin nacimiento en la fuente: se calcula con el previo válido y se declara.
    let (h, i) = hi(CORTE, &[], f("2012-01-01"), Valor::Numero(13.0), "");
    es(&h, Accion::Conservar, "01-01-2012");
    es(&i, Accion::Escribir, "14");
    assert!(i.motivo.contains("base"), "{}", i.motivo);
    // Serial de Excel (sistema 1900): 40483 = 01-11-2010.
    let (h, _) = hi(CORTE, &[Valor::Numero(40483.0)], Valor::Vacio, Valor::Vacio, "");
    es(&h, Accion::Escribir, "01-11-2010");
    // Nacimiento base contradictorio con la fuente: manda la fuente válida y se avisa.
    let (h, _) = hi(CORTE, &[t("01-11-2010")], f("2012-01-01"), Valor::Vacio, "");
    es(&h, Accion::Escribir, "01-11-2010");
    assert!(!h.alertas.is_empty());
}

#[test]
fn un_si_acreditado_no_muestra_la_advertencia_de_cobertura_para_descartar() {
    let r = q(historia(false, vec![tr("2026-10-15", "10", ORDEN, DE_A)]), "A", "NO");
    assert!(!r.cobertura.contains("insuficiente"), "{}", r.cobertura);
    assert!(r.cobertura.contains("vigencia"), "{}", r.cobertura);
}

#[test]
fn el_si_heredado_se_explica_con_el_periodo_leido_y_que_hacer() {
    let r = q(historia(false, vec![]), "A", "SI");
    let alerta = r.alertas.join(" ");
    for parte in ["planilla", "ninguna orden de búsqueda", "01-01-2026 a 31-10-2026", "Qué hacer"] {
        assert!(alerta.contains(parte), "{parte}: {alerta}");
    }
}

#[test]
fn pide_cuenta_se_vincula_a_la_orden_sin_cerrarla_y_tolera_parentesis_y_si_con_tilde() {
    let h = historia(
        true,
        vec![tr("2026-10-01", "10", ORDEN, "Respecto de Persona Ficticia A"), tr("2026-10-18", "14", PIDE_CUENTA, "folio 10")],
    );
    let mut ctx = Contexto {
        corte: d(CORTE),
        historia: h,
        personas: vec![Persona { id: "A".into(), nombre: "Persona Ficticia A (apodo)".into() }],
        unica_confirmada: None,
        inventario: None,
    };
    let analisis = orden::analizar(&ctx);
    assert_eq!(analisis.ordenes.len(), 1);
    assert!(matches!(analisis.ordenes[0].estado, Estado::Abierta));
    assert_eq!(analisis.ordenes[0].pide_cuenta.len(), 1);
    assert_eq!(analisis.ordenes[0].pide_cuenta[0].fecha, d("2026-10-18"));
    let res = orden::resolver(&ctx, &analisis, "A", &t("Sí"), false);
    assert_eq!(res.accion, Accion::Conservar);
    assert_eq!(res.aplicado.texto(), "Sí");
    ctx.unica_confirmada = Some("A".into());
    let _ = ctx;
}

#[test]
fn orden_variantes_desc_tramite_se_reconocen() {
    let abiertas = historia(
        true,
        vec![
            tr("2026-10-01", "10", "Reitera orden de búsqueda", DE_A),
            tr("2026-10-05", "12", "Orden de búsqueda y entrega inmediata", DE_A),
            tr("2026-10-10", "15", "Pide cuenta de búsqueda", "folio 12"),
        ],
    );
    es(&q(abiertas, "A", "NO"), Accion::Escribir, "SI");

    let cerrada = historia(
        true,
        vec![
            tr("2026-10-01", "10", "Orden de búsqueda y entrega inmediata", DE_A),
            tr("2026-10-20", "14", "Deja sin efecto orden de búsqueda", "folio 10"),
        ],
    );
    es(&q(cerrada, "A", "SI"), Accion::Escribir, "NO");
}

#[test]
fn bitacora_fallback_abre_y_cierra_orden_sin_historia() {
    let fecha_nota = d("2026-11-23");
    let tr_cerrada = orden::extraer_de_bitacora(
        "Se hace presente en resolución de fecha 30 de octubre de 2026 (folio 1470), se decretó orden de búsqueda. Posteriormente, en resolución de fecha 10 de noviembre de 2026 (folio 1476), se dejó sin efecto la búsqueda.",
        fecha_nota,
        "b.zip · diary-1",
    );
    assert_eq!(tr_cerrada.len(), 2);
    let (_, a_cerrada, r_cerrada) = orden::resolver_desde_bitacora(d("2026-12-01"), "p1", "Persona Uno", &tr_cerrada, &t("SI"), false);
    assert_eq!((r_cerrada.accion, r_cerrada.aplicado.texto().as_str()), (Accion::Escribir, "NO"));
    assert_eq!(a_cerrada.ordenes.len(), 1);
    assert!(matches!(a_cerrada.ordenes[0].estado, Estado::Cerrada { .. }));

    let tr_abierta = orden::extraer_de_bitacora(
        "Se hace presente que en resolución de fecha 4 de noviembre de 2026 (folio 309), se decretó orden de búsqueda.",
        fecha_nota,
        "b.zip · diary-2",
    );
    assert_eq!(tr_abierta.len(), 1);
    let (_, a_abierta, r_abierta) = orden::resolver_desde_bitacora(d("2026-12-01"), "p2", "Persona Dos", &tr_abierta, &t("NO"), false);
    assert_eq!((r_abierta.accion, r_abierta.aplicado.texto().as_str()), (Accion::Escribir, "SI"));
    assert_eq!(a_abierta.ordenes[0].orden.fecha, d("2026-11-04"));

    let tr_solo_cierre = orden::extraer_de_bitacora(
        "Se hace presente que en resolución de fecha 9 de octubre de 2026 (folio 231), se prorroga la medida hasta el 19 de diciembre de 2026. Asimismo, se hace presente que a folio 231, se deja sin efecto búsqueda.",
        d("2026-10-29"),
        "b.zip · diary-3",
    );
    assert_eq!(tr_solo_cierre.len(), 1);
    assert_eq!(tr_solo_cierre[0].fecha, d("2026-10-09"));
    assert_eq!(tr_solo_cierre[0].folio, "231");
    let (_, a_cierre_no, r_cierre_no) = orden::resolver_desde_bitacora(d("2026-12-01"), "p3", "Persona Tres", &tr_solo_cierre, &t("NO"), false);
    assert_eq!((r_cierre_no.accion, r_cierre_no.aplicado.texto().as_str()), (Accion::Conservar, "NO"));
    assert!(a_cierre_no.alertas.is_empty(), "{:?}", a_cierre_no.alertas);
    let (_, _, r_cierre_si) = orden::resolver_desde_bitacora(d("2026-12-01"), "p3", "Persona Tres", &tr_solo_cierre, &t("SI"), false);
    assert_eq!((r_cierre_si.accion, r_cierre_si.aplicado.texto().as_str()), (Accion::Escribir, "NO"));

    let negacion = orden::extraer_de_bitacora("El NNA no registra orden de búsqueda vigente.", fecha_nota, "b.zip · diary-4");
    assert!(negacion.is_empty());
}
