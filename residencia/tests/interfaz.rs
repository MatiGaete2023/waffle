//! T09 · Flujo de la interfaz: Importar → Revisar → Exportar con los datos ficticios.

mod comun;

use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use informe_residencia::corrida::Fuentes;
use informe_residencia::ui::{App, Paso};

fn arnes() -> Harness<'static, App> {
    Harness::builder()
        .with_size(egui::Vec2::new(1400.0, 900.0))
        .with_max_steps(40)
        .build_state(|ctx, app: &mut App| app.mostrar(ctx), App::default())
}

fn esperar(h: &mut Harness<'static, App>) {
    for _ in 0..600 {
        h.step();
        if !h.state().ocupado() {
            h.step();
            h.step();
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    panic!("la tarea no terminó");
}

fn pulsar(h: &mut Harness<'static, App>, etiqueta: &str) {
    h.get_by_label(etiqueta).click();
    h.step();
    esperar(h);
}

fn demo() -> Harness<'static, App> {
    let mut h = arnes();
    h.step();
    pulsar(&mut h, "Cargar demostración ficticia");
    assert!(h.state().error().is_none(), "{:?}", h.state().error());
    h
}

/// Ruta Excel: sin paquete no hay fecha, así que se escribe y se confirma.
fn excel() -> Harness<'static, App> {
    let dir = comun::temporal("ui_excel");
    let exportado = dir.join("consolidado.xlsx");
    comun::consolidado(&exportado, &[["Persona Ficticia B", "22222222-3", "RESIDENCIA FICTICIA UNO", "15-03-2012", ""]], &[]);
    let mut h = arnes();
    h.state_mut().usar_fuentes(Fuentes { base: comun::dato("plantilla_ficticia.xlsx"), capturas: vec![], legado: Some(exportado), control_previo: None });
    h.step();
    pulsar(&mut h, "Cargar y comprobar");
    assert!(h.state().cargado(), "{:?}", h.state().error());
    h
}

#[test]
fn con_paquetes_el_corte_es_su_fecha_y_no_se_edita() {
    let mut h = demo();
    assert_eq!(h.state().corte_texto(), "31-10-2026");
    assert!(h.state().confirmado());
    assert!(h.query_by_label("Confirmo el corte").is_none());
    h.state_mut().cambiar_corte("15-10-2026");
    h.step();
    assert_eq!(h.state().corte_texto(), "31-10-2026");
    pulsar(&mut h, "Calcular vista previa");
    assert_eq!(h.state().corrida().unwrap().corte.to_string(), "2026-10-31");
}

#[test]
fn paquetes_de_fechas_distintas_usan_la_mas_reciente_y_lo_avisan() {
    let dir = comun::temporal("ui_fechas");
    let fuentes = informe_residencia::demo::preparar(&dir).unwrap();
    let mut zip = zip::ZipArchive::new(std::fs::File::open(&fuentes.capturas[1]).unwrap()).unwrap();
    let destino = dir.join("posterior.zip");
    let mut nuevo = zip::ZipWriter::new(std::fs::File::create(&destino).unwrap());
    for i in 0..zip.len() {
        let mut e = zip.by_index(i).unwrap();
        let nombre = e.name().to_owned();
        let mut b = Vec::new();
        std::io::Read::read_to_end(&mut e, &mut b).unwrap();
        if nombre == "manifest.json" {
            let mut m: serde_json::Value = serde_json::from_slice(&b).unwrap();
            m["captured_at"] = "2026-11-02T09:00:00-03:00".into();
            b = serde_json::to_vec(&m).unwrap();
        }
        nuevo.start_file(nombre, zip::write::SimpleFileOptions::default()).unwrap();
        std::io::Write::write_all(&mut nuevo, &b).unwrap();
    }
    nuevo.finish().unwrap();
    let mut h = arnes();
    h.state_mut().usar_fuentes(Fuentes { capturas: vec![fuentes.capturas[0].clone(), destino], ..fuentes });
    h.step();
    pulsar(&mut h, "Cargar y comprobar");
    assert_eq!(h.state().corte_texto(), "02-11-2026");
    h.get_by_label_contains("fechas distintas");
}

#[test]
fn p03_sin_paquete_hay_que_escribir_y_confirmar_el_corte() {
    let mut h = excel();
    assert_eq!(h.state().corte_texto(), "");
    h.state_mut().cambiar_corte("31-10-2026");
    h.step();
    pulsar(&mut h, "Calcular vista previa");
    assert!(h.state().corrida().is_none());
    pulsar(&mut h, "3 · Exportar");
    assert!(h.query_by_label("Exportar los dos libros").is_none_or(|b| b.is_disabled()));
}

#[test]
fn p03_cambiar_el_corte_escrito_invalida_la_vista_previa() {
    let mut h = excel();
    h.state_mut().cambiar_corte("31-10-2026");
    h.step();
    pulsar(&mut h, "Confirmo el corte");
    pulsar(&mut h, "Calcular vista previa");
    assert!(h.state().corrida().is_some(), "{:?}", h.state().error());
    h.state_mut().cambiar_corte("30-10-2026");
    h.step();
    assert!(h.state().corrida().is_none() && !h.state().confirmado());
}

#[test]
fn el_operador_recorre_los_tres_pasos_e_inspecciona_un_caso() {
    let mut h = demo();
    pulsar(&mut h, "Calcular vista previa");
    assert_eq!(h.state().paso(), Paso::Revisar);
    assert_eq!(h.state().corrida().unwrap().filas.len(), 3);
    assert_eq!(h.state().filas_visibles().len(), 3);
    h.state_mut().filtrar_texto("Ficticia B");
    h.step();
    assert_eq!(h.state().filas_visibles().len(), 1);
    h.state_mut().filtrar_texto("");
    h.step();
    // Navegación por teclado: bajar selecciona la fila siguiente.
    let antes = h.state().seleccion();
    h.press_key(egui::Key::ArrowDown);
    h.step();
    h.step();
    assert_ne!(h.state().seleccion(), antes);
    pulsar(&mut h, "3 · Exportar");
    h.get_by_label_contains("Corte: 31-10-2026");
    assert!(!h.get_by_label("Exportar los dos libros").is_disabled());
}

#[test]
fn retirar_una_fuente_obliga_a_cargar_de_nuevo() {
    let mut h = demo();
    pulsar(&mut h, "1 · Importar");
    h.state_mut().retirar_captura(0);
    h.step();
    assert!(h.state().corrida().is_none() && !h.state().cargado());
    pulsar(&mut h, "Cargar y comprobar");
    assert!(h.state().cargado(), "{:?}", h.state().error());
}

#[test]
fn importar_resume_las_consultas_y_deja_los_botones_a_la_vista() {
    let mut h = demo();
    pulsar(&mut h, "1 · Importar");
    h.get_by_label_contains("captura_cumplimiento.zip · contrato 1.0.0 · bitacoras: 2 consultas");
    h.get_by_label_contains("captura_espera.zip · contrato 1.2.0 · bitacoras: 2 consultas");
    assert!(h.query_by_label("Calcular vista previa").is_some());
    assert!(h.query_by_label("Cargar y comprobar").is_some());
}

#[test]
fn revisar_y_exportar_muestran_vistas_nuevas_acciones_y_perfiles() {
    let mut h = demo();
    pulsar(&mut h, "Calcular vista previa");
    h.get_by_label_contains("Requieren decisión");
    h.get_by_label_contains("NNA con Orden de Busqueda");
    h.get_by_label_contains("Registros Eliminados");
    pulsar(&mut h, "NNA con Orden de Busqueda (1)");
    h.get_by_label_contains("registros activos con Q=SI");
    pulsar(&mut h, "Registros Eliminados (0)");
    h.get_by_label_contains("No hay registros eliminados");
    pulsar(&mut h, "3 · Exportar");
    h.get_by_label_contains("Perfil del libro operativo");
    h.get_by_label_contains("Envío institucional limpio");
}
