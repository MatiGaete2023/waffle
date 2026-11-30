//! Conexión de hasta cuatro pestañas. El contexto de las bitácoras y la evidencia
//! visible permanecen en el puente principal; cada lote compatible reparte consultas enteras.
use super::{
    flujo_csmp, lote, paquete, piloto, Alcance, Catalogo, Edicion, Pantalla, Perfil, PlanLote,
    Puente, Seleccion, TODAS_LAS_MEDIDAS,
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

pub struct Conexion {
    pub principal: Arc<Puente>,
    /// Hasta `piloto::PESTANAS - 1` conexiones adicionales.
    pub adicionales: Vec<Arc<Puente>>,
}

impl lote::Conexion for Conexion {
    fn llamar(&self, comando: &str, payload: Value, plazo: Duration) -> Result<Value, String> {
        self.principal.llamar(comando, payload, plazo)
    }

    fn habilitar_lecturas(&self, integral: bool) {
        self.principal.habilitar_lecturas(integral);
    }

    fn soporta_search_and_download(&self) -> bool {
        self.principal.soporta_search_and_download()
    }

    fn pestanas_bitacoras(
        &self,
        solicitud: &lote::Solicitud<'_>,
        emitir: &mut dyn FnMut(lote::Evento),
    ) -> Vec<Canal<'_>> {
        let puentes: Vec<&Arc<Puente>> = std::iter::once(&self.principal)
            .chain(&self.adicionales)
            .take(piloto::PESTANAS)
            .collect();
        match preparar(&puentes, solicitud, ESPERA_RECONEXION, emitir) {
            Ok(canales) if canales.len() > 1 => {
                // Cada pestaña adicional lee con el mismo tope que la principal.
                let tope = self.principal.concurrencia();
                for adicional in &self.adicionales {
                    adicional.configurar_concurrencia(tope);
                }
                canales
            }
            Ok(_) => Vec::new(),
            Err(e) => {
                emitir(lote::Evento::Aviso(format!(
                    "{e} Las bitácoras se leen en la pestaña principal."
                )));
                Vec::new()
            }
        }
    }

    fn ejecutar_distribuido(
        &self,
        solicitud: &lote::Solicitud<'_>,
        emitir: &mut dyn FnMut(lote::Evento),
    ) -> Option<Result<Vec<Value>, String>> {
        let puentes: Vec<&Arc<Puente>> = std::iter::once(&self.principal)
            .chain(&self.adicionales)
            .take(piloto::PESTANAS.min(solicitud.plan.consultas.len()))
            .collect();
        match preparar(&puentes, solicitud, ESPERA_RECONEXION, emitir) {
            Ok(canales) if canales.len() > 1 => {
                let planes = repartir(solicitud.plan, canales.len());
                Some(ejecutar_preparado(&canales, &planes, solicitud, emitir))
            }
            Ok(_) => {
                emitir(lote::Evento::Aviso(
                    "Ninguna pestaña adicional respondió. Se continúa con la pestaña principal."
                        .into(),
                ));
                None
            }
            Err(e) if solicitud.cancelar.load(Ordering::SeqCst) => Some(Err(e)),
            Err(e) => {
                emitir(lote::Evento::Aviso(format!(
                    "{e} Se continúa con la pestaña principal."
                )));
                None
            }
        }
    }
}

/// Tiempo que se espera a una pestaña adicional que dejó de consultar antes de repartir sin ella.
const ESPERA_RECONEXION: Duration = Duration::from_secs(15);

/// Lo que `preparar` necesita de una conexión de pestaña. `Puente` en producción; ficticia en pruebas.
pub(super) trait Pestana: Sync {
    fn conexion(&self) -> &(dyn lote::Conexion + Sync);
    fn conectada(&self) -> bool;
    fn catalogo_de(&self, pantalla: Pantalla) -> Result<Catalogo, String>;
}

impl Pestana for Arc<Puente> {
    fn conexion(&self) -> &(dyn lote::Conexion + Sync) {
        self.as_ref()
    }
    fn conectada(&self) -> bool {
        self.conectado()
    }
    fn catalogo_de(&self, pantalla: Pantalla) -> Result<Catalogo, String> {
        self.catalogo(Edicion::Integral, pantalla)
    }
}

pub(super) type Canal<'a> = (&'a (dyn lote::Conexion + Sync), Catalogo);

pub(super) fn repartir(plan: &PlanLote, n: usize) -> Vec<PlanLote> {
    let mut partes = vec![
        PlanLote {
            consultas: Vec::new(),
            fechas: plan.fechas
        };
        n
    ];
    for (i, consulta) in plan.consultas.iter().enumerate() {
        partes[i % n].consultas.push(consulta.clone());
    }
    partes
}

fn seleccion(p: &Perfil) -> Seleccion {
    let mut s = Seleccion {
        tribunal: p.tribunal.clone(),
        ..Default::default()
    };
    match &p.alcance {
        Alcance::Seguimiento {
            pestana,
            modalidad,
            reporte,
        } => {
            s.pestana.clone_from(pestana);
            s.modalidad.clone_from(modalidad);
            s.reporte = reporte.clone().unwrap_or_else(|| TODAS_LAS_MEDIDAS.into());
        }
        Alcance::Litigantes { estado } => s.estado.clone_from(estado),
        Alcance::Calendario { mes, anio } => {
            s.mes.clone_from(mes);
            s.anio.clone_from(anio);
        }
        Alcance::Carga { desde, hasta } => {
            s.desde = Some(*desde);
            s.hasta = Some(*hasta);
        }
    }
    s
}

fn esperar_conexion(p: &dyn Pestana, espera: Duration, cancelar: &AtomicBool) -> bool {
    let limite = Instant::now() + espera;
    loop {
        if p.conectada() {
            return true;
        }
        if cancelar.load(Ordering::SeqCst) || Instant::now() >= limite {
            return false;
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

fn comprobar(
    p: &dyn Pestana,
    n: usize,
    solicitud: &lote::Solicitud<'_>,
    espera: Duration,
    documentos: &mut BTreeSet<String>,
) -> Result<Catalogo, String> {
    if !esperar_conexion(p, espera, solicitud.cancelar) {
        return Err(format!("La pestaña {n} está desconectada."));
    }
    // Comprobar documentos distintos antes de navegar en una pestaña auxiliar.
    p.conexion()
        .llamar("catalog", json!({}), Duration::from_secs(10))
        .map_err(|e| format!("Pestaña {n} · catálogo · {e}"))?;
    let caps = p
        .conexion()
        .llamar(
            "capabilities",
            json!({"documento_piloto": true}),
            Duration::from_secs(10),
        )
        .map_err(|e| format!("Pestaña {n} · capacidades · {e}"))?;
    piloto::registrar_documento(&caps, documentos).map_err(|e| format!("Pestaña {n} · {e}"))?;
    let catalogo = p
        .catalogo_de(solicitud.catalogo.pantalla)
        .map_err(|e| format!("Pestaña {n} · {e}"))?;
    // Cada pestaña admitida debe poder ejecutar cualquier consulta del plan: el reparto
    // depende de cuántas respondan.
    if solicitud.plan.consultas.iter().any(|q| {
        catalogo
            .preparar(Edicion::Integral, &seleccion(q))
            .as_ref()
            .ok()
            != Some(q)
    }) {
        return Err(format!(
            "La pestaña {n} no tiene el mismo alcance disponible."
        ));
    }
    Ok(catalogo)
}

/// Comprueba las pestañas. La principal es obligatoria; una adicional que no responde se
/// excluye con un aviso y el lote se reparte entre las que quedan.
pub(super) fn preparar<'a, P: Pestana>(
    puentes: &[&'a P],
    solicitud: &lote::Solicitud<'_>,
    espera: Duration,
    emitir: &mut dyn FnMut(lote::Evento),
) -> Result<Vec<Canal<'a>>, String> {
    let mut documentos = BTreeSet::new();
    let mut canales = Vec::with_capacity(puentes.len());
    for (i, &p) in puentes.iter().enumerate() {
        if solicitud.cancelar.load(Ordering::SeqCst) {
            return Err("Descarga cancelada.".into());
        }
        let espera = if i == 0 { Duration::ZERO } else { espera };
        match comprobar(p, i + 1, solicitud, espera, &mut documentos) {
            Ok(catalogo) => canales.push((p.conexion(), catalogo)),
            Err(e) if i == 0 => return Err(e),
            Err(e) => emitir(lote::Evento::Aviso(format!(
                "{e} Se reparte sin esa pestaña."
            ))),
        }
    }
    if solicitud.cancelar.load(Ordering::SeqCst) {
        return Err("Descarga cancelada.".into());
    }
    Ok(canales)
}

struct Fase {
    carpeta: Option<PathBuf>,
    resultado: Result<Vec<Value>, String>,
}
enum Mensaje {
    Estado(String),
    Aviso(String),
}

fn correr_fases(
    canales: &[Canal<'_>],
    planes: &[PlanLote],
    solicitud: &lote::Solicitud<'_>,
    raiz: &Path,
    emitir: &mut dyn FnMut(lote::Evento),
) -> Vec<Fase> {
    let (tx, rx) = mpsc::channel();
    std::thread::scope(|grupo| {
        let trabajos: Vec<_> = canales
            .iter()
            .zip(planes)
            .enumerate()
            .map(|(i, (canal, parte))| {
                let tx = tx.clone();
                grupo.spawn(move || {
                    let mut carpeta = None;
                    let mut relé = |evento| {
                        let estado = match evento {
                            lote::Evento::Carpeta(c) => {
                                carpeta = Some(c);
                                return;
                            }
                            lote::Evento::Consulta {
                                indice,
                                total,
                                etiqueta,
                            } => format!("Consulta {indice} de {total} · {etiqueta}"),
                            lote::Evento::Pagina { pagina, total, .. } => {
                                format!("Página {pagina} de {total} verificada")
                            }
                            lote::Evento::Aviso(t) => {
                                let _ = tx.send(Mensaje::Aviso(format!("Pestaña {} · {t}", i + 1)));
                                return;
                            }
                            _ => return,
                        };
                        let _ = tx.send(Mensaje::Estado(format!("Pestaña {} · {estado}", i + 1)));
                    };
                    let resultado = lote::ejecutar(
                        canal.0,
                        &canal.1,
                        Edicion::Integral,
                        parte,
                        &raiz.join(format!("Pestana-{}", i + 1)),
                        solicitud.opciones,
                        solicitud.cancelar,
                        &mut relé,
                    );
                    Fase { carpeta, resultado }
                })
            })
            .collect();
        drop(tx);
        for mensaje in rx {
            emitir(match mensaje {
                Mensaje::Estado(t) => lote::Evento::Estado(t),
                Mensaje::Aviso(t) => lote::Evento::Aviso(t),
            });
        }
        trabajos
            .into_iter()
            .map(|t| {
                t.join().unwrap_or_else(|_| Fase {
                    carpeta: None,
                    resultado: Err("Se interrumpió el trabajo en una pestaña.".into()),
                })
            })
            .collect()
    })
}

fn clave(seleccion: &Value) -> String {
    paquete::json_python(&lote::sin_fecha_descarga(seleccion), true)
}

fn incorporar(
    raiz: &Path,
    origen: &paquete::Lote,
    indice: usize,
    consulta: &Value,
    control: &Value,
) -> Result<Value, String> {
    let mut control = control.clone();
    if let Some(archivos) = control["archivos"].as_array_mut() {
        for item in archivos.iter_mut().filter(|v| v["estado"] == "OK") {
            flujo_csmp::copiar_original(&origen.carpeta, raiz, indice, item)?;
        }
    }
    if control.get("evidencia").is_some_and(|v| !v.is_null()) {
        flujo_csmp::copiar_original(&origen.carpeta, raiz, indice, &mut control["evidencia"])?;
    }
    let nombre = format!("verificacion {indice:03}.json");
    lote::escribir_json(raiz, &nombre, &control)?;
    let mut consulta = consulta.clone();
    consulta["verificacion"] = json!(nombre);
    if consulta.get("evidencia").is_some() {
        consulta["evidencia"] = control["evidencia"].clone();
    }
    Ok(consulta)
}

pub(super) fn ejecutar_preparado(
    canales: &[Canal<'_>],
    planes: &[PlanLote],
    solicitud: &lote::Solicitud<'_>,
    emitir: &mut dyn FnMut(lote::Evento),
) -> Result<Vec<Value>, String> {
    if solicitud.cancelar.load(Ordering::SeqCst) {
        return Err("Descarga cancelada.".into());
    }
    let planificadas =
        lote::selecciones_plan(solicitud.plan, solicitud.catalogo, Edicion::Integral);
    let posiciones: BTreeMap<_, _> = planificadas
        .iter()
        .enumerate()
        .map(|(i, s)| (clave(s), i))
        .collect();
    if posiciones.len() != planificadas.len() {
        return Err("El plan tiene consultas repetidas.".into());
    }
    let raiz = lote::carpeta_nueva(solicitud.destino)?;
    let mut resumen = json!({
        "version_contrato": 1, "estado": "EN_CURSO", "fecha_hora": lote::ahora(),
        "plan": planificadas, "consultas": [], "consultas_esperadas": posiciones.len(),
        "consultas_completadas": 0, "otros_filtros": "todos los registros",
        "filtro_fecha": solicitud.plan.fechas.map(|(a, b)| json!({"desde": lote::fecha_sitfa(a), "hasta": lote::fecha_sitfa(b)})),
        "pestanas_conectadas": canales.len(),
    });
    lote::escribir_json(&raiz, "resumen.json", &resumen)?;
    emitir(lote::Evento::Carpeta(raiz.clone()));
    emitir(lote::Evento::Plan(posiciones.len()));
    emitir(lote::Evento::Estado(format!(
        "Repartiendo consultas en {} pestañas…",
        canales.len()
    )));
    let fases = correr_fases(canales, planes, solicitud, &raiz, emitir);
    let mut completas = BTreeMap::new();
    let mut parciales = BTreeSet::new();
    let mut diagnosticos = Vec::new();
    let mut errores = Vec::new();
    for (i, (fase, parte)) in fases.iter().zip(planes).enumerate() {
        if let Err(e) = &fase.resultado {
            errores.push(format!("Pestaña {} · {e}", i + 1));
        }
        let Some(carpeta) = &fase.carpeta else {
            continue;
        };
        let datos = match paquete::cargar_lote_con(carpeta, true) {
            Ok(lote) => lote,
            Err(e) => {
                errores.push(format!("Pestaña {} · {e}", i + 1));
                continue;
            }
        };
        let esperadas: BTreeSet<_> =
            lote::selecciones_plan(parte, &canales[i].1, Edicion::Integral)
                .iter()
                .map(clave)
                .collect();
        for (q, control) in &datos.consultas {
            let k = clave(&q["seleccion"]);
            let Some(&pos) = posiciones.get(&k).filter(|_| esperadas.contains(&k)) else {
                errores.push(format!(
                    "Pestaña {} devolvió una consulta fuera de alcance.",
                    i + 1
                ));
                continue;
            };
            if completas.contains_key(&pos) || parciales.contains(&pos) {
                errores.push("Una consulta aparece en más de una fase.".into());
                continue;
            }
            match incorporar(&raiz, &datos, pos + 1, q, control) {
                Ok(consulta) if q["estado"] != "INCOMPLETA" => {
                    resumen["plan"][pos] = consulta["seleccion"].clone();
                    completas.insert(pos, consulta);
                }
                Ok(consulta) => {
                    resumen["plan"][pos] = consulta["seleccion"].clone();
                    parciales.insert(pos);
                }
                Err(e) => errores.push(e),
            }
        }
        let diag = carpeta.join("diagnostico_columnas_html_xls.json");
        if let Ok(v) = paquete::leer_json(&diag) {
            if let Some(items) = v["consultas"].as_array() {
                diagnosticos.extend(items.iter().cloned());
            }
        }
    }
    let completas: Vec<_> = completas.into_values().collect();
    if !diagnosticos.is_empty() {
        if let Err(e) = lote::escribir_json(
            &raiz,
            "diagnostico_columnas_html_xls.json",
            &json!({"version": 1, "pantalla": "seguimiento", "consultas": diagnosticos}),
        ) {
            emitir(lote::Evento::Aviso(format!(
                "No se guardó el diagnóstico de encabezados: {e}"
            )));
        }
    }
    let validada = errores.is_empty() && completas.len() == posiciones.len();
    resumen["consultas_completadas"] = json!(completas.len());
    resumen["consultas"] = json!(completas);
    resumen["estado"] = json!(if validada { "VALIDADA" } else { "INCOMPLETA" });
    lote::escribir_json(&raiz, "resumen.json", &resumen)?;
    if !validada {
        return Err(format!(
            "Descarga incompleta ({}/{} consultas). Los archivos verificados se conservan. {}",
            completas.len(),
            posiciones.len(),
            errores.join(" · ")
        ));
    }
    for (i, q) in completas.iter().enumerate() {
        let etiqueta = q["consulta"].as_str().unwrap_or("").to_owned();
        let estado = q["estado"].as_str().unwrap_or("").to_owned();
        emitir(lote::Evento::Consulta {
            indice: i + 1,
            total: completas.len(),
            etiqueta: etiqueta.clone(),
        });
        if estado == "SIN_RESULTADOS" {
            emitir(lote::Evento::Vacia {
                consulta: etiqueta.clone(),
            });
        } else {
            emitir(lote::Evento::Total(
                q["paginas"].as_u64().unwrap_or(0) as usize
            ));
        }
        emitir(lote::Evento::ConsultaLista {
            consulta: etiqueta,
            estado,
        });
    }
    let sumar = |campo| {
        completas
            .iter()
            .filter_map(|q| q[campo].as_u64())
            .sum::<u64>() as usize
    };
    emitir(lote::Evento::Fin(lote::Fin {
        carpeta: raiz,
        consultas: completas.len(),
        archivos: sumar("paginas"),
        pdfs: 0,
        vacias: completas
            .iter()
            .filter(|q| q["estado"] == "SIN_RESULTADOS")
            .count(),
        registros: sumar("registros"),
    }));
    Ok(completas)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::descargador::{flujo_paquete, sitfa_ficticio, SeleccionLote};
    use std::sync::atomic::AtomicBool;
    use std::sync::Mutex;

    struct Ficticio {
        sitio: Mutex<sitfa_ficticio::SitfaFicticio>,
        fallar: bool,
        conectada: bool,
        documento: &'static str,
    }
    impl Ficticio {
        fn nuevo(pantalla: &'static str, conectada: bool, documento: &'static str) -> Self {
            Ficticio {
                sitio: Mutex::new(sitfa_ficticio::SitfaFicticio::nuevo(pantalla, &[])),
                fallar: false,
                conectada,
                documento,
            }
        }
    }
    impl lote::Conexion for Ficticio {
        fn llamar(&self, comando: &str, payload: Value, plazo: Duration) -> Result<Value, String> {
            if self.fallar && comando == "lock" {
                return Err("Falla sintética de conexión.".into());
            }
            match comando {
                "catalog" => return Ok(json!({})),
                "capabilities" => {
                    return Ok(json!({
                        "tipo": "CSMP_RUS_CAPACIDADES", "version": "2.9.0", "escritura_rus": false,
                        "protocolos": { "bitacoras_lectura": 1, "descarga_conjunta": 1, "pdf_seleccion": 1,
                            "pdf_copia_fija": 1, "calendario_lectura": 1, "historia_lectura": 1,
                            "historico_lectura": 2, "search_and_download": 1 },
                        "flow_rust_version": "2.11.1", "documento_piloto": self.documento
                    }))
                }
                _ => {}
            }
            self.sitio.lock().unwrap().llamar(comando, payload, plazo)
        }
    }
    impl Pestana for Ficticio {
        fn conexion(&self) -> &(dyn lote::Conexion + Sync) {
            self
        }
        fn conectada(&self) -> bool {
            self.conectada
        }
        fn catalogo_de(&self, pantalla: Pantalla) -> Result<Catalogo, String> {
            Ok(sitfa_ficticio::catalogo(pantalla.codigo()))
        }
    }

    fn descargar(
        pantalla: &'static str,
        base: &Path,
        fallar: bool,
    ) -> (PathBuf, PlanLote, Result<Vec<Value>, String>) {
        let catalogo = sitfa_ficticio::catalogo(pantalla);
        let fechas = Some(("2026-10-01".parse().unwrap(), "2026-10-30".parse().unwrap()));
        let seleccion = SeleccionLote {
            tribunales: vec!["901".into(), "902".into()],
            modalidades: vec!["1".into(), "2".into()],
            pestanas: vec!["Espera".into()],
            estados: vec!["1".into(), "2".into()],
            anio: "2026".into(),
            meses: vec!["11".into(), "12".into()],
            fechas: if pantalla.starts_with("calendario") {
                None
            } else {
                fechas
            },
            ..Default::default()
        };
        let plan = catalogo.planificar(Edicion::Integral, &seleccion).unwrap();
        let n = plan.consultas.len().min(piloto::PESTANAS);
        let sesiones: Vec<_> = (0..n)
            .map(|i| Ficticio {
                fallar: fallar && i == 0,
                ..Ficticio::nuevo(pantalla, true, "ficticio")
            })
            .collect();
        let canales: Vec<Canal<'_>> = sesiones
            .iter()
            .map(|s| (s as &(dyn lote::Conexion + Sync), catalogo.clone()))
            .collect();
        let cancelar = AtomicBool::new(false);
        let opciones = lote::Opciones {
            evidencia: false,
            ..Default::default()
        };
        let solicitud = lote::Solicitud {
            catalogo: &catalogo,
            edicion: Edicion::Integral,
            plan: &plan,
            destino: base,
            opciones: &opciones,
            cancelar: &cancelar,
        };
        let mut carpeta = None;
        let resultado = ejecutar_preparado(&canales, &repartir(&plan, n), &solicitud, &mut |e| {
            if let lote::Evento::Carpeta(ruta) = e {
                carpeta = Some(ruta);
            }
        });
        (carpeta.unwrap(), plan, resultado)
    }

    #[test]
    fn multiventana_genera_lotes_normales_de_las_cinco_pantallas_y_conserva_pendientes() {
        let raiz =
            lote::carpeta_nueva(&std::env::temp_dir().join("flow-sintetico-multiventana")).unwrap();
        for (pantalla, n) in [
            ("seguimiento", 4),
            ("litigantes", 4),
            ("calendario_informes", 4),
            ("calendario_medidas", 4),
            ("carga", 2),
        ] {
            let (carpeta, plan, salida) = descargar(pantalla, &raiz.join(pantalla), false);
            assert_eq!(salida.unwrap().len(), n, "{pantalla}");
            let lote = paquete::cargar_lote(&carpeta).unwrap();
            assert_eq!(
                lote.resumen["pestanas_conectadas"],
                n.min(piloto::PESTANAS),
                "{pantalla}"
            );
            assert_eq!(lote.consultas.len(), n);
            assert_eq!(
                flujo_paquete::rango_comprobado_lote(&carpeta, &lote.resumen).unwrap(),
                plan.fechas
            );
            assert!(lote
                .consultas
                .iter()
                .all(|(_, m)| m["archivos"].as_array().is_some_and(|v| !v.is_empty())));
        }
        let (carpeta, _, salida) = descargar("seguimiento", &raiz.join("parcial"), true);
        // Cuatro pestañas, una consulta cada una; falla la primera.
        assert!(salida.unwrap_err().contains("3/4 consultas"));
        assert!(paquete::cargar_lote(&carpeta).is_err());
        assert_eq!(
            paquete::cargar_lote_con(&carpeta, true)
                .unwrap()
                .consultas
                .len(),
            3
        );
        assert_eq!(lote::pendientes(&carpeta).unwrap().selecciones.len(), 1);
        let _ = std::fs::remove_dir_all(raiz);
    }

    #[test]
    fn pestana_adicional_sin_respuesta_se_excluye_y_el_lote_se_reparte_entre_las_demas() {
        let pantalla = "seguimiento";
        let catalogo = sitfa_ficticio::catalogo(pantalla);
        let seleccion = SeleccionLote {
            tribunales: vec!["901".into(), "902".into()],
            modalidades: vec!["1".into(), "2".into()],
            pestanas: vec!["Espera".into()],
            fechas: Some(("2026-10-01".parse().unwrap(), "2026-10-30".parse().unwrap())),
            ..Default::default()
        };
        let plan = catalogo.planificar(Edicion::Integral, &seleccion).unwrap();
        assert_eq!(plan.consultas.len(), 4);
        let raiz = lote::carpeta_nueva(
            &std::env::temp_dir().join("flow-sintetico-multiventana-exclusion"),
        )
        .unwrap();
        let cancelar = AtomicBool::new(false);
        let opciones = lote::Opciones {
            evidencia: false,
            ..Default::default()
        };
        let solicitud = lote::Solicitud {
            catalogo: &catalogo,
            edicion: Edicion::Integral,
            plan: &plan,
            destino: &raiz,
            opciones: &opciones,
            cancelar: &cancelar,
        };
        let principal = Ficticio::nuevo(pantalla, true, "doc-1");
        let caida = Ficticio::nuevo(pantalla, false, "doc-2");
        let tercera = Ficticio::nuevo(pantalla, true, "doc-3");
        let mut avisos = Vec::new();
        let canales = preparar(
            &[&principal, &caida, &tercera],
            &solicitud,
            Duration::ZERO,
            &mut |e| {
                if let lote::Evento::Aviso(t) = e {
                    avisos.push(t);
                }
            },
        )
        .unwrap();
        assert_eq!(canales.len(), 2);
        assert_eq!(avisos.len(), 1);
        assert!(
            avisos[0].contains("pestaña 2 está desconectada")
                && avisos[0].contains("sin esa pestaña"),
            "{avisos:?}"
        );
        let mut carpeta = None;
        let salida = ejecutar_preparado(
            &canales,
            &repartir(&plan, canales.len()),
            &solicitud,
            &mut |e| {
                if let lote::Evento::Carpeta(ruta) = e {
                    carpeta = Some(ruta);
                }
            },
        );
        assert_eq!(salida.unwrap().len(), 4);
        let lote = paquete::cargar_lote(&carpeta.unwrap()).unwrap();
        assert_eq!(lote.resumen["pestanas_conectadas"], 2);
        assert_eq!(lote.consultas.len(), 4);

        // La misma pestaña SITFA conectada con dos códigos se excluye igual que una caída.
        let repetida = Ficticio::nuevo(pantalla, true, "doc-1");
        let mut avisos = Vec::new();
        let canales = preparar(
            &[&principal, &repetida, &tercera],
            &solicitud,
            Duration::ZERO,
            &mut |e| {
                if let lote::Evento::Aviso(t) = e {
                    avisos.push(t);
                }
            },
        )
        .unwrap();
        assert_eq!(canales.len(), 2);
        assert!(avisos[0].contains("misma pestaña"), "{avisos:?}");

        // Sin la principal no hay reparto: el llamador vuelve a la conexión principal o informa el error.
        let principal_caida = Ficticio::nuevo(pantalla, false, "doc-1");
        let error = preparar(
            &[&principal_caida, &tercera],
            &solicitud,
            Duration::ZERO,
            &mut |_| {},
        )
        .err()
        .unwrap();
        assert!(error.contains("pestaña 1 está desconectada"), "{error}");
        let _ = std::fs::remove_dir_all(raiz);
    }
}
