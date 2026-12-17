//! Conexión de hasta seis pestañas (U10). El contexto de las bitácoras y la evidencia
//! visible permanecen en el puente principal; cada lote compatible reparte consultas enteras.
use super::{
    flujo_csmp, lote, paquete, piloto, Alcance, Catalogo, Edicion, ExtensionDetectada, Pantalla,
    Perfil, PlanLote, Puente, Seleccion, TODAS_LAS_MEDIDAS,
};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

/// D13: todas las pestañas leen con el mismo tope, `max(1, global / pestañas)` acotado por el elegido en la principal;
/// así el total en vuelo no supera el límite global. Devuelve el tope aplicado.
pub fn aplicar_tope_global(principal: &Puente, adicionales: &[Arc<Puente>], pestanas: usize) -> usize {
    let tope = super::preferencias::tope_por_pestana(principal.concurrencia(), pestanas);
    principal.configurar_concurrencia(tope);
    for adicional in adicionales {
        adicional.configurar_concurrencia(tope);
    }
    tope
}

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
                aplicar_tope_global(&self.principal, &self.adicionales, canales.len());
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

    fn admite_reparto_lite(&self) -> bool {
        self.principal.extension_detectada() == Some(ExtensionDetectada::Integral) && !self.adicionales.is_empty()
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
                Some(ejecutar_dinamico(&canales, solicitud, emitir))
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

/// Conexión de una pestaña que comparte con las demás el turno búsqueda→Excel.
pub(super) struct ConTurno<'a> {
    pub interior: &'a (dyn lote::Conexion + Sync),
    pub turnos: &'a lote::Turnos,
}

impl lote::Conexion for ConTurno<'_> {
    fn llamar(&self, comando: &str, payload: Value, plazo: Duration) -> Result<Value, String> {
        self.interior.llamar(comando, payload, plazo)
    }
    fn habilitar_lecturas(&self, integral: bool) {
        self.interior.habilitar_lecturas(integral);
    }
    fn soporta_search_and_download(&self) -> bool {
        self.interior.soporta_search_and_download()
    }
    fn turnos(&self) -> Option<&lote::Turnos> {
        Some(self.turnos)
    }
}

/// Separación entre los inicios de las pestañas: evita varias búsquedas simultáneas con la misma sesión.
pub(super) const ESCALON: Duration = Duration::from_millis(300);

/// Espera el turno de inicio de la pestaña `i`; una cancelación la corta (el lote la detecta enseguida).
pub(super) fn escalonar(i: usize, cancelar: &AtomicBool) {
    let _ = lote::pausa(ESCALON * i as u32, cancelar, "Descarga cancelada.");
}

/// Tiempo que se espera a una pestaña adicional que dejó de consultar antes de repartir sin ella.
const ESPERA_RECONEXION: Duration = Duration::from_secs(15);

/// Lo que `preparar` necesita de una conexión de pestaña. `Puente` en producción; ficticia en pruebas.
pub(super) trait Pestana: Sync {
    fn conexion(&self) -> &(dyn lote::Conexion + Sync);
    fn conectada(&self) -> bool;
    fn catalogo_de(&self, pantalla: Pantalla) -> Result<Catalogo, String>;
    /// 17-dic-2026: el lote la admitió (`None`) o la dejó fuera (`Some(motivo)`); la extensión lo muestra.
    fn anotar_admision(&self, _motivo: Option<String>) {}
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
    fn anotar_admision(&self, motivo: Option<String>) {
        self.marcar_excluida(motivo);
    }
}

pub(super) type Canal<'a> = (&'a (dyn lote::Conexion + Sync), Catalogo);

#[cfg(test)]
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
            Ok(catalogo) => {
                p.anotar_admision(None);
                canales.push((p.conexion(), catalogo));
            }
            Err(e) if i == 0 => return Err(e),
            Err(e) => {
                p.anotar_admision(Some(e.clone()));
                emitir(lote::Evento::Aviso(format!("{e} Se reparte sin esa pestaña.")));
            }
        }
    }
    if solicitud.cancelar.load(Ordering::SeqCst) {
        return Err("Descarga cancelada.".into());
    }
    Ok(canales)
}

#[cfg(test)]
struct Fase {
    carpeta: Option<PathBuf>,
    resultado: Result<Vec<Value>, String>,
}
#[cfg(test)]
enum Mensaje {
    Estado(String),
    Aviso(String),
}

#[cfg(test)]
fn correr_fases(
    canales: &[Canal<'_>],
    planes: &[PlanLote],
    solicitud: &lote::Solicitud<'_>,
    raiz: &Path,
    emitir: &mut dyn FnMut(lote::Evento),
) -> Vec<Fase> {
    let (tx, rx) = mpsc::channel();
    let turnos = lote::Turnos::default();
    std::thread::scope(|grupo| {
        let turnos = &turnos;
        let trabajos: Vec<_> = canales
            .iter()
            .zip(planes)
            .enumerate()
            .map(|(i, (canal, parte))| {
                let tx = tx.clone();
                grupo.spawn(move || {
                    escalonar(i, solicitud.cancelar);
                    let conexion = ConTurno { interior: canal.0, turnos };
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
                        &conexion,
                        &canal.1,
                        solicitud.edicion,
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

/// Una consulta de una fase, con su posición en el plan completo.
struct Pieza {
    origen: usize,
    consulta: Value,
    control: Value,
}

/// Nombres de archivo del lote conjunto: Integral antepone el índice; Lite usa los mismos nombres que con una pestaña
/// (se asignan en el orden del plan sobre las bases del plan completo).
enum Nombres {
    Integral,
    Lite { bases: Vec<String>, usadas: HashMap<String, usize> },
}

impl Nombres {
    fn nuevos(solicitud: &lote::Solicitud<'_>, raiz: &Path) -> Self {
        if solicitud.edicion == Edicion::Integral {
            return Nombres::Integral;
        }
        let limite = lote::limite_nombre(raiz);
        let bases = solicitud
            .plan
            .consultas
            .iter()
            .map(|p| lote::base_archivo(p, solicitud.catalogo, solicitud.plan.fechas, limite))
            .collect();
        Nombres::Lite { bases, usadas: HashMap::new() }
    }
}

fn incorporar(
    raiz: &Path,
    origen: &paquete::Lote,
    posicion: usize,
    pieza: &Pieza,
    nombres: &mut Nombres,
) -> Result<Value, String> {
    let indice = posicion + 1;
    let mut control = pieza.control.clone();
    let mut consulta = pieza.consulta.clone();
    // Lite: la base del nombre es única para toda la consulta (XLS) y otra para su PDF.
    let lite = match nombres {
        Nombres::Integral => None,
        Nombres::Lite { bases, usadas } => {
            let base = bases[posicion].clone();
            let repetida = bases.iter().filter(|b| **b == base).count() > 1;
            let con_paginas = control["archivos"].as_array().is_some_and(|a| a.iter().any(|v| v["estado"] == "OK"));
            let con_pdf = control.get("evidencia").is_some_and(|v| !v.is_null());
            let raiz_nombre = (con_paginas || con_pdf).then(|| lote::nombre_unico(&base, repetida, usadas));
            Some((base, raiz_nombre))
        }
    };
    let mut copiados = Vec::new();
    if let Some(archivos) = control["archivos"].as_array_mut() {
        for item in archivos.iter_mut().filter(|v| v["estado"] == "OK") {
            match &lite {
                Some((_, Some(nombre))) => {
                    let numero = item["pagina"].as_u64().unwrap_or(1) as usize;
                    let total = item["total"].as_u64().unwrap_or(1) as usize;
                    let nuevo = lote::nombre_pagina_lite(nombre, numero, total);
                    flujo_csmp::copiar_como(&origen.carpeta, raiz, nuevo, item)?;
                }
                _ => flujo_csmp::copiar_original(&origen.carpeta, raiz, indice, item)?,
            }
            copiados.push(item["archivo"].clone());
        }
    }
    if control.get("evidencia").is_some_and(|v| !v.is_null()) {
        match &lite {
            Some((_, Some(nombre))) => {
                let nuevo = format!("{nombre}{}", lote::SUFIJO_SIN_REGISTROS);
                flujo_csmp::copiar_como(&origen.carpeta, raiz, nuevo, &mut control["evidencia"])?;
            }
            _ => flujo_csmp::copiar_original(&origen.carpeta, raiz, indice, &mut control["evidencia"])?,
        }
        if copiados.is_empty() {
            copiados.push(control["evidencia"]["archivo"].clone());
        }
    }
    let nombre = format!("verificacion {indice:03}.json");
    lote::escribir_json(raiz, &nombre, &control)?;
    consulta["verificacion"] = json!(nombre);
    if consulta.get("evidencia").is_some() {
        consulta["evidencia"] = control["evidencia"].clone();
    }
    if let Some((base, _)) = lite {
        // Una consulta incompleta no figura con archivos en el resumen.
        if consulta["estado"] != "INCOMPLETA" {
            consulta["consulta"] = json!(base);
            consulta["archivos"] = Value::Array(copiados);
        }
    }
    Ok(consulta)
}

#[cfg(test)]
pub(super) fn ejecutar_preparado(
    canales: &[Canal<'_>],
    planes: &[PlanLote],
    solicitud: &lote::Solicitud<'_>,
    emitir: &mut dyn FnMut(lote::Evento),
) -> Result<Vec<Value>, String> {
    if solicitud.cancelar.load(Ordering::SeqCst) {
        return Err("Descarga cancelada.".into());
    }
    let integral = solicitud.edicion == Edicion::Integral;
    let planificadas = lote::selecciones_plan(solicitud.plan, solicitud.catalogo, solicitud.edicion);
    let posiciones: BTreeMap<_, _> = planificadas
        .iter()
        .enumerate()
        .map(|(i, s)| (clave(s), i))
        .collect();
    if posiciones.len() != planificadas.len() {
        return Err("El plan tiene consultas repetidas.".into());
    }
    let raiz = lote::carpeta_nueva(solicitud.destino)?;
    let mut resumen = if integral {
        json!({
            "version_contrato": 1, "estado": "EN_CURSO", "fecha_hora": lote::ahora(),
            "plan": planificadas, "consultas": [], "consultas_esperadas": posiciones.len(),
            "consultas_completadas": 0, "otros_filtros": "todos los registros",
            "filtro_fecha": solicitud.plan.fechas.map(|(a, b)| json!({"desde": lote::fecha_sitfa(a), "hasta": lote::fecha_sitfa(b)})),
            "pestanas_conectadas": canales.len(),
        })
    } else {
        lote::resumen_lite("EN_CURSO", solicitud.plan, &planificadas, &[], false)
    };
    lote::escribir_json(&raiz, "resumen.json", &resumen)?;
    emitir(lote::Evento::Carpeta(raiz.clone()));
    emitir(lote::Evento::Plan(posiciones.len()));
    emitir(lote::Evento::Estado(format!(
        "Repartiendo consultas en {} pestañas…",
        canales.len()
    )));
    let fases = correr_fases(canales, planes, solicitud, &raiz, emitir);
    let mut piezas: BTreeMap<usize, Pieza> = BTreeMap::new();
    let mut origenes = Vec::new();
    let (mut latencia_total, mut espera_total) = (0u64, 0u64);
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
            lote::selecciones_plan(parte, &canales[i].1, solicitud.edicion)
                .iter()
                .map(clave)
                .collect();
        let origen = origenes.len();
        for (q, control) in &datos.consultas {
            let k = clave(&q["seleccion"]);
            let Some(&pos) = posiciones.get(&k).filter(|_| esperadas.contains(&k)) else {
                errores.push(format!(
                    "Pestaña {} devolvió una consulta fuera de alcance.",
                    i + 1
                ));
                continue;
            };
            if piezas.contains_key(&pos) {
                errores.push("Una consulta aparece en más de una fase.".into());
                continue;
            }
            for medidas in std::iter::once(control).chain(control["archivos"].as_array().into_iter().flatten()) {
                latencia_total += medidas["latencia_busqueda_ms"].as_u64().unwrap_or(0);
                espera_total += medidas["espera_turno_ms"].as_u64().unwrap_or(0);
            }
            piezas.insert(pos, Pieza { origen, consulta: q.clone(), control: control.clone() });
        }
        let diag = carpeta.join("diagnostico_columnas_html_xls.json");
        if let Ok(v) = paquete::leer_json(&diag) {
            if let Some(items) = v["consultas"].as_array() {
                diagnosticos.extend(items.iter().cloned());
            }
        }
        origenes.push(datos);
    }
    // En el orden del plan: así los nombres repetidos de Lite reciben el mismo número que con una pestaña.
    let mut nombres = Nombres::nuevos(solicitud, &raiz);
    let mut completas = Vec::new();
    let mut pdfs = 0;
    for (pos, pieza) in &piezas {
        match incorporar(&raiz, &origenes[pieza.origen], *pos, pieza, &mut nombres) {
            Ok(consulta) => {
                resumen["plan"][*pos] = consulta["seleccion"].clone();
                if pieza.consulta["estado"] != "INCOMPLETA" {
                    // El resumen Lite no repite la evidencia: se cuenta desde la verificación.
                    pdfs += usize::from(pieza.control.get("evidencia").is_some_and(|e| !e.is_null()));
                    completas.push(consulta);
                }
            }
            Err(e) => errores.push(e),
        }
    }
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

    // El resumen Lite conserva su esquema; las medidas quedan en cada verificación.
    if integral {
        resumen["medidas"] = json!({
            "latencia_busqueda_ms_total": latencia_total, "espera_turno_ms_total": espera_total,
            "pestanas": canales.len(),
        });
    }
    lote::escribir_json(&raiz, "resumen.json", &resumen)?;
    if validada && !integral {
        limpiar_partes_lite(&raiz, canales.len(), emitir);
    }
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
        pdfs,
        vacias: completas
            .iter()
            .filter(|q| q["estado"] == "SIN_RESULTADOS")
            .count(),
        registros: sumar("registros"),
    }));
    Ok(completas)
}

fn limpiar_partes_lite(raiz: &Path, n: usize, emitir: &mut dyn FnMut(lote::Evento)) {
    // La carpeta queda con la forma de una descarga Lite; todo lo verificado ya se copió a la raíz.
    for i in 1..=n {
        let parte = raiz.join(format!("Pestana-{i}"));
        if let Err(e) = std::fs::remove_dir_all(&parte) {
            if parte.exists() {
                emitir(lote::Evento::Aviso(format!(
                    "No se pudo quitar la carpeta de trabajo de la pestaña {i}: {e}"
                )));
            }
        }
    }
}

/// Ejecución multipestaña con cola dinámica (*work-stealing*): cada pestaña toma la siguiente consulta libre.
/// Si una pestaña falla definitivamente en medio de un lote grande, devuelve su consulta pendiente a la cola
/// (hasta un traslado) para que las pestañas sanas completen el 100 % del lote sin detenerlo.
pub(super) fn ejecutar_dinamico(
    canales: &[Canal<'_>],
    solicitud: &lote::Solicitud<'_>,
    emitir: &mut dyn FnMut(lote::Evento),
) -> Result<Vec<Value>, String> {
    use std::collections::VecDeque;
    use std::sync::atomic::AtomicUsize;
    use std::sync::Mutex;

    if solicitud.cancelar.load(Ordering::SeqCst) {
        return Err("Descarga cancelada.".into());
    }
    let integral = solicitud.edicion == Edicion::Integral;
    let planificadas = lote::selecciones_plan(solicitud.plan, solicitud.catalogo, solicitud.edicion);
    let posiciones: BTreeMap<_, _> = planificadas
        .iter()
        .enumerate()
        .map(|(i, s)| (clave(s), i))
        .collect();
    if posiciones.len() != planificadas.len() {
        return Err("El plan tiene consultas repetidas.".into());
    }
    let total_plan = posiciones.len();
    let raiz = lote::carpeta_nueva(solicitud.destino)?;
    let mut resumen = if integral {
        json!({
            "version_contrato": 1, "estado": "EN_CURSO", "fecha_hora": lote::ahora(),
            "plan": planificadas, "consultas": [], "consultas_esperadas": total_plan,
            "consultas_completadas": 0, "otros_filtros": "todos los registros",
            "filtro_fecha": solicitud.plan.fechas.map(|(a, b)| json!({"desde": lote::fecha_sitfa(a), "hasta": lote::fecha_sitfa(b)})),
            "pestanas_conectadas": canales.len(),
        })
    } else {
        lote::resumen_lite("EN_CURSO", solicitud.plan, &planificadas, &[], false)
    };
    lote::escribir_json(&raiz, "resumen.json", &resumen)?;
    emitir(lote::Evento::Carpeta(raiz.clone()));
    emitir(lote::Evento::Plan(total_plan));
    emitir(lote::Evento::Estado(format!(
        "Cola dinámica activa en {} pestañas ({total_plan} consultas)…",
        canales.len()
    )));

    struct ItemCola {
        pos: usize,
        perfil: Perfil,
        traslados: u8,
    }
    enum MsgDinamico {
        Evento(lote::Evento),
        LoteHecho { pos: usize, carpeta: PathBuf, tab: usize },
        ErrorDefinitivo { tab: usize, error: String },
    }

    let cola: Mutex<VecDeque<ItemCola>> = Mutex::new(
        solicitud
            .plan
            .consultas
            .iter()
            .enumerate()
            .map(|(pos, perfil)| ItemCola { pos, perfil: perfil.clone(), traslados: 0 })
            .collect(),
    );
    let trabajadores_vivos = AtomicUsize::new(canales.len());
    let turnos = lote::Turnos::default();
    let (tx, rx) = mpsc::channel::<MsgDinamico>();

    let mut carpetas_hechas: Vec<(usize, PathBuf, usize)> = Vec::new();
    let mut errores: Vec<String> = Vec::new();

    std::thread::scope(|grupo| {
        let turnos = &turnos;
        let cola = &cola;
        let vivos = &trabajadores_vivos;
        let raiz_ref = &raiz;
        let trabajos: Vec<_> = canales
            .iter()
            .enumerate()
            .map(|(i, canal)| {
                let tx = tx.clone();
                grupo.spawn(move || {
                    escalonar(i, solicitud.cancelar);
                    let conexion = ConTurno { interior: canal.0, turnos };
                    let mut primera_en_tab = true;
                    loop {
                        if solicitud.cancelar.load(Ordering::SeqCst) {
                            break;
                        }
                        let item = cola.lock().unwrap_or_else(|e| e.into_inner()).pop_front();
                        let Some(item) = item else { break };
                        if !primera_en_tab
                            && !solicitud.opciones.pausa.is_zero()
                            && lote::pausa(solicitud.opciones.pausa, solicitud.cancelar, "Descarga cancelada.").is_err()
                        {
                            break;
                        }
                        primera_en_tab = false;
                        let mini_plan = PlanLote {
                            consultas: vec![item.perfil.clone()],
                            fechas: solicitud.plan.fechas,
                        };
                        let destino_item = raiz_ref
                            .join(format!("Pestana-{}", i + 1))
                            .join(format!("q-{:03}", item.pos + 1));
                        let mut carpeta_item = None;
                        let pos_global = item.pos + 1;
                        let mut rele = |ev: lote::Evento| match ev {
                            lote::Evento::Carpeta(c) => carpeta_item = Some(c),
                            lote::Evento::Consulta { etiqueta, .. } => {
                                let _ = tx.send(MsgDinamico::Evento(lote::Evento::Consulta {
                                    indice: pos_global,
                                    total: total_plan,
                                    etiqueta: format!("[P{}] {etiqueta}", i + 1),
                                }));
                            }
                            lote::Evento::Pagina { consulta, pagina, total } => {
                                let _ = tx.send(MsgDinamico::Evento(lote::Evento::Pagina { consulta, pagina, total }));
                            }
                            lote::Evento::Vacia { consulta } => {
                                let _ = tx.send(MsgDinamico::Evento(lote::Evento::Vacia { consulta }));
                            }
                            lote::Evento::Evidencia { archivo } => {
                                let _ = tx.send(MsgDinamico::Evento(lote::Evento::Evidencia { archivo }));
                            }
                            lote::Evento::ConsultaLista { consulta, estado } => {
                                let _ = tx.send(MsgDinamico::Evento(lote::Evento::ConsultaLista { consulta, estado }));
                            }
                            lote::Evento::Aviso(t) => {
                                let _ = tx.send(MsgDinamico::Evento(lote::Evento::Aviso(format!("Pestaña {} · {t}", i + 1))));
                            }
                            _ => {}
                        };
                        let res = lote::ejecutar(
                            &conexion,
                            &canal.1,
                            solicitud.edicion,
                            &mini_plan,
                            &destino_item,
                            solicitud.opciones,
                            solicitud.cancelar,
                            &mut rele,
                        );
                        match res {
                            Ok(_) => {
                                if let Some(c) = carpeta_item {
                                    let _ = tx.send(MsgDinamico::LoteHecho { pos: item.pos, carpeta: c, tab: i });
                                }
                            }
                            Err(e) => {
                                let restantes_vivos = vivos.fetch_sub(1, Ordering::SeqCst).saturating_sub(1);
                                if !solicitud.cancelar.load(Ordering::SeqCst)
                                    && item.traslados < 1
                                    && restantes_vivos > 0
                                {
                                    cola.lock().unwrap_or_else(|e| e.into_inner()).push_back(ItemCola {
                                        pos: item.pos,
                                        perfil: item.perfil,
                                        traslados: item.traslados + 1,
                                    });
                                    let _ = tx.send(MsgDinamico::Evento(lote::Evento::Aviso(format!(
                                        "Pestaña {} detenida ({e}). Sus consultas pendientes pasan automáticamente a las demás pestañas.",
                                        i + 1
                                    ))));
                                    return;
                                }
                                if let Some(c) = carpeta_item {
                                    let _ = tx.send(MsgDinamico::LoteHecho { pos: item.pos, carpeta: c, tab: i });
                                }
                                let _ = tx.send(MsgDinamico::ErrorDefinitivo { tab: i, error: e });
                                return;
                            }
                        }
                    }
                    vivos.fetch_sub(1, Ordering::SeqCst);
                })
            })
            .collect();
        drop(tx);
        for msg in rx {
            match msg {
                MsgDinamico::Evento(e) => emitir(e),
                MsgDinamico::LoteHecho { pos, carpeta, tab } => carpetas_hechas.push((pos, carpeta, tab)),
                MsgDinamico::ErrorDefinitivo { tab, error } => {
                    errores.push(format!("Pestaña {} · {error}", tab + 1));
                }
            }
        }
        for t in trabajos {
            if t.join().is_err() {
                errores.push("Se interrumpió el trabajo en una pestaña.".into());
            }
        }
    });

    let mut piezas: BTreeMap<usize, Pieza> = BTreeMap::new();
    let mut origenes = Vec::new();
    let (mut latencia_total, mut espera_total) = (0u64, 0u64);
    let mut diagnosticos = Vec::new();

    for (pos_esp, carpeta, tab) in &carpetas_hechas {
        let datos = match paquete::cargar_lote_con(carpeta, true) {
            Ok(lote) => lote,
            Err(e) => {
                errores.push(format!("Pestaña {} · {e}", tab + 1));
                continue;
            }
        };
        let origen = origenes.len();
        for (q, control) in &datos.consultas {
            let k = clave(&q["seleccion"]);
            let Some(&pos) = posiciones.get(&k).filter(|&&p| p == *pos_esp) else {
                errores.push(format!("Pestaña {} devolvió una consulta fuera de alcance.", tab + 1));
                continue;
            };
            if piezas.contains_key(&pos) {
                if q["estado"] == "INCOMPLETA" {
                    continue;
                }
                errores.push("Una consulta aparece en más de una fase.".into());
                continue;
            }
            for medidas in std::iter::once(control).chain(control["archivos"].as_array().into_iter().flatten()) {
                latencia_total += medidas["latencia_busqueda_ms"].as_u64().unwrap_or(0);
                espera_total += medidas["espera_turno_ms"].as_u64().unwrap_or(0);
            }
            piezas.insert(pos, Pieza { origen, consulta: q.clone(), control: control.clone() });
        }
        let diag = carpeta.join("diagnostico_columnas_html_xls.json");
        if let Ok(v) = paquete::leer_json(&diag) {
            if let Some(items) = v["consultas"].as_array() {
                diagnosticos.extend(items.iter().cloned());
            }
        }
        origenes.push(datos);
    }

    let mut nombres = Nombres::nuevos(solicitud, &raiz);
    let mut completas = Vec::new();
    let mut pdfs = 0;
    for (pos, pieza) in &piezas {
        match incorporar(&raiz, &origenes[pieza.origen], *pos, pieza, &mut nombres) {
            Ok(consulta) => {
                resumen["plan"][*pos] = consulta["seleccion"].clone();
                if pieza.consulta["estado"] != "INCOMPLETA" {
                    pdfs += usize::from(pieza.control.get("evidencia").is_some_and(|e| !e.is_null()));
                    completas.push(consulta);
                }
            }
            Err(e) => errores.push(e),
        }
    }
    if !diagnosticos.is_empty() {
        let _ = lote::escribir_json(
            &raiz,
            "diagnostico_columnas_html_xls.json",
            &json!({"version": 1, "pantalla": "seguimiento", "consultas": diagnosticos}),
        );
    }
    let validada = errores.is_empty() && completas.len() == total_plan;
    resumen["consultas_completadas"] = json!(completas.len());
    resumen["consultas"] = json!(completas);
    resumen["estado"] = json!(if validada { "VALIDADA" } else { "INCOMPLETA" });
    if integral {
        resumen["medidas"] = json!({
            "latencia_busqueda_ms_total": latencia_total, "espera_turno_ms_total": espera_total,
            "pestanas": canales.len(),
        });
    }
    lote::escribir_json(&raiz, "resumen.json", &resumen)?;
    if validada && !integral {
        limpiar_partes_lite(&raiz, canales.len(), emitir);
    }
    if !validada {
        return Err(format!(
            "Descarga incompleta ({}/{} consultas). Los archivos verificados se conservan. {}",
            completas.len(),
            total_plan,
            errores.join(" · ")
        ));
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
        pdfs,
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

    /// Pestaña de la misma sesión SITFA: el Excel del servidor es compartido.
    struct Pestanas {
        sitio: Mutex<sitfa_ficticio::SitfaFicticio>,
        servidor: Arc<sitfa_ficticio::Servidor>,
        numero: usize,
        compuesto: bool,
        /// Marca de tiempo de cada orden: (comando, instante).
        ordenes: Mutex<Vec<(String, Instant)>>,
    }
    impl lote::Conexion for Pestanas {
        fn soporta_search_and_download(&self) -> bool {
            self.compuesto
        }
        fn llamar(&self, comando: &str, payload: Value, plazo: Duration) -> Result<Value, String> {
            self.ordenes.lock().unwrap().push((comando.into(), Instant::now()));
            self.sitio.lock().unwrap().llamar(comando, payload, plazo)
        }
    }

    /// T15 (D13): el tope por pestaña respeta el límite global con 1 a 6 pestañas; con 4 y el tope máximo nada cambia
    /// frente a hoy (4 por pestaña); con 6, 2 por pestaña. El tope elegido en la principal nunca se sube.
    #[test]
    fn t15_el_total_en_vuelo_no_supera_el_limite_global() {
        use super::super::preferencias::{tope_por_pestana, CONCURRENCIA_GLOBAL_DEFECTO, CONCURRENCIA_MAX};
        assert_eq!(piloto::PESTANAS, 6);
        for n in 1..=piloto::PESTANAS {
            for elegido in 1..=CONCURRENCIA_MAX {
                let t = tope_por_pestana(elegido, n);
                assert!(t >= 1 && t <= elegido && n * t <= CONCURRENCIA_GLOBAL_DEFECTO, "{n} pestañas, elegido {elegido}: {t}");
            }
        }
        assert_eq!(tope_por_pestana(CONCURRENCIA_MAX, 4), 4, "con cuatro pestañas, como hoy");
        assert_eq!(tope_por_pestana(CONCURRENCIA_MAX, 6), 2);
        let principal = Puente::abrir().unwrap();
        principal.configurar_concurrencia(CONCURRENCIA_MAX);
        let adicionales: Vec<Arc<Puente>> = (0..5).map(|_| Arc::new(Puente::abrir().unwrap())).collect();
        let tope = aplicar_tope_global(&principal, &adicionales, 6);
        let total = principal.concurrencia() + adicionales.iter().map(|p| p.concurrencia()).sum::<usize>();
        assert_eq!((tope, total), (2, 12));
        assert!(total <= CONCURRENCIA_GLOBAL_DEFECTO);
        principal.cerrar();
        adicionales.iter().for_each(|p| p.cerrar());
    }

    const TRIBUNALES: usize = 17;

    fn catalogo_amplio() -> Catalogo {
        let mut catalogo = sitfa_ficticio::catalogo("seguimiento");
        for t in 903..(901 + TRIBUNALES) {
            catalogo.tribunales.insert(t.to_string(), format!("Juzgado de Familia Ficticio {t}"));
        }
        catalogo
    }

    struct Corrida {
        raiz: PathBuf,
        carpeta: Option<PathBuf>,
        resultado: Result<Vec<Value>, String>,
        servidor: Arc<sitfa_ficticio::Servidor>,
        ordenes: Vec<Vec<(String, Instant)>>,
        inicio: Instant,
    }

    impl Drop for Corrida {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.raiz);
        }
    }

    /// `n` pestañas sobre un mismo servidor. `paginas(t)`: páginas de la consulta del tribunal `t` (0 = vacía).
    fn correr_compartido(
        n: usize,
        compuesto: bool,
        pestanas_sitfa: &[&str],
        tribunales: usize,
        opciones: lote::Opciones,
        ajenos: usize,
    ) -> Corrida {
        let catalogo = catalogo_amplio();
        let seleccion = SeleccionLote {
            tribunales: (901..901 + tribunales).map(|t| t.to_string()).collect(),
            modalidades: vec!["1".into()],
            pestanas: pestanas_sitfa.iter().map(|p| p.to_string()).collect(),
            medidas: vec![TODAS_LAS_MEDIDAS.into()],
            ..Default::default()
        };
        let plan = catalogo.planificar(Edicion::Integral, &seleccion).unwrap();
        // Doce consultas con registros (una de dos páginas) y cinco vacías.
        let casos: Vec<(String, usize)> = (901..901 + tribunales)
            .flat_map(|t| {
                let paginas = match t - 901 {
                    1 => 2,
                    i if i % 4 == 3 => 0,
                    14 => 0,
                    _ => 1,
                };
                [format!("{t}|Espera|1|None"), format!("{t}|Cumplimiento|1|0")].map(|k| (k, paginas))
            })
            .collect();
        let casos: Vec<(&str, usize)> = casos.iter().map(|(k, v)| (k.as_str(), *v)).collect();
        let servidor = Arc::new(sitfa_ficticio::Servidor::default());
        *servidor.ajenos.lock().unwrap() = ajenos;
        let sesiones: Vec<_> = (0..n)
            .map(|i| {
                let mut sitio =
                    sitfa_ficticio::SitfaFicticio::compartido("seguimiento", &casos, servidor.clone(), i);
                sitio.compuesto = compuesto;
                Pestanas {
                    sitio: Mutex::new(sitio),
                    servidor: servidor.clone(),
                    numero: i,
                    compuesto,
                    ordenes: Mutex::new(Vec::new()),
                }
            })
            .collect();
        assert!(sesiones.iter().enumerate().all(|(i, s)| s.numero == i && Arc::ptr_eq(&s.servidor, &servidor)));
        let canales: Vec<Canal<'_>> = sesiones
            .iter()
            .map(|s| (s as &(dyn lote::Conexion + Sync), catalogo.clone()))
            .collect();
        let raiz = std::env::temp_dir().join(format!("flow-turnos-{}", aleatorio()));
        std::fs::create_dir_all(&raiz).unwrap();
        let cancelar = AtomicBool::new(false);
        let solicitud = lote::Solicitud {
            catalogo: &catalogo,
            edicion: Edicion::Integral,
            plan: &plan,
            destino: &raiz,
            opciones: &opciones,
            cancelar: &cancelar,
        };
        let mut carpeta = None;
        let inicio = Instant::now();
        let resultado = ejecutar_preparado(&canales, &repartir(&plan, n), &solicitud, &mut |e| {
            if let lote::Evento::Carpeta(ruta) = e {
                carpeta = Some(ruta);
            }
        });
        drop(canales);
        let ordenes = sesiones.into_iter().map(|s| s.ordenes.into_inner().unwrap()).collect();
        Corrida { raiz, carpeta, resultado, servidor, ordenes, inicio }
    }

    fn solapan(a: (Instant, Instant), b: (Instant, Instant)) -> bool {
        a.0 < b.1 && b.0 < a.1
    }

    /// Tramos en turno (todo salvo las capturas); ningún par de la misma plantilla puede solaparse.
    fn tramos_en_turno(c: &Corrida) -> Vec<sitfa_ficticio::Tramo> {
        let tramos: Vec<_> = c.servidor.tramos.lock().unwrap().iter().filter(|t| t.clase != "captura").cloned().collect();
        for (i, a) in tramos.iter().enumerate() {
            for b in &tramos[i + 1..] {
                assert!(
                    a.plantilla != b.plantilla || !solapan((a.inicio, a.fin), (b.inicio, b.fin)),
                    "dos tramos en turno de {} se solapan: {a:?} / {b:?}",
                    a.plantilla
                );
            }
        }
        tramos
    }

    /// O2: solo búsqueda→Excel va en turno; pausa, cotejo y escritura de las demás pestañas siguen en paralelo.
    #[test]
    fn solo_el_tramo_busqueda_excel_se_turna_y_las_pausas_corren_en_paralelo() {
        for compuesto in [true, false] {
            let c = correr_compartido(4, compuesto, &["Espera"], TRIBUNALES, sin_pdf(80), 0);
            assert_eq!(c.resultado.as_ref().map(Vec::len), Ok(TRIBUNALES), "compuesto={compuesto}");
            let tramos = tramos_en_turno(&c);
            assert_eq!(tramos.len(), 13, "un tramo en turno por XLS");
            assert!(tramos.iter().all(|t| t.plantilla == tramos[0].plantilla));
            // Hueco de cada pestaña: desde que recibe un Excel hasta que prepara su consulta siguiente.
            let huecos: Vec<(usize, (Instant, Instant))> = tramos
                .iter()
                .filter_map(|t| {
                    c.ordenes[t.pestana]
                        .iter()
                        .find(|(orden, cuando)| orden == "prepare" && *cuando > t.fin)
                        .map(|(_, cuando)| (t.pestana, (t.fin, *cuando)))
                })
                .collect();
            assert!(
                huecos.iter().any(|a| huecos.iter().any(|b| a.0 != b.0 && solapan(a.1, b.1))),
                "pausas de pestañas distintas en paralelo"
            );
            assert!(
                huecos.iter().any(|h| tramos.iter().any(|t| t.pestana != h.0 && solapan(h.1, (t.inicio, t.fin)))),
                "una pestaña pide su Excel mientras otra está en pausa o cotejando"
            );
        }
    }

    #[test]
    fn dos_plantillas_avanzan_a_la_vez() {
        let c = correr_compartido(4, true, &["Espera", "Cumplimiento"], 8, sin_pdf(0), 0);
        assert_eq!(c.resultado.as_ref().map(Vec::len), Ok(16));
        let tramos = tramos_en_turno(&c);
        let plantillas: BTreeSet<_> = tramos.iter().map(|t| t.plantilla.clone()).collect();
        assert_eq!(plantillas.len(), 2);
        assert!(tramos.iter().any(|a| tramos
            .iter()
            .any(|b| a.plantilla != b.plantilla && solapan((a.inicio, a.fin), (b.inicio, b.fin)))));
    }

    /// A3: un Excel ajeno se vuelve a pedir una vez, bajo el turno, y queda registrado.
    #[test]
    fn un_xls_ajeno_se_repite_una_vez_con_varias_pestanas() {
        for compuesto in [true, false] {
            let c = correr_compartido(4, compuesto, &["Espera"], TRIBUNALES, sin_pdf(0), 1);
            assert_eq!(c.resultado.as_ref().map(Vec::len), Ok(TRIBUNALES), "compuesto={compuesto}");
            let carpeta = c.carpeta.as_deref().unwrap();
            let repetidas: Vec<u64> = (1..=TRIBUNALES)
                .filter_map(|i| json_de(carpeta, &format!("verificacion {i:03}.json"))["reintentos_xls"].as_u64())
                .collect();
            assert_eq!(repetidas, [1], "compuesto={compuesto}");
        }
        // Un segundo Excel ajeno seguido conserva el error.
        let c = correr_compartido(2, true, &["Espera"], 2, sin_pdf(0), 4);
        assert!(c.resultado.as_ref().unwrap_err().contains(crate::descargador::xls::XLS_NO_COINCIDE));
    }

    fn plan_espera(catalogo: &Catalogo, tribunales: &[&str]) -> PlanLote {
        catalogo
            .planificar(
                Edicion::Integral,
                &SeleccionLote {
                    tribunales: tribunales.iter().map(|t| t.to_string()).collect(),
                    modalidades: vec!["1".into()],
                    pestanas: vec!["Espera".into()],
                    ..Default::default()
                },
            )
            .unwrap()
    }

    #[test]
    fn con_una_pestana_un_xls_ajeno_no_se_repite() {
        let catalogo = sitfa_ficticio::catalogo("seguimiento");
        let plan = plan_espera(&catalogo, &["901"]);
        let servidor = Arc::new(sitfa_ficticio::Servidor::default());
        *servidor.ajenos.lock().unwrap() = 1;
        let sitio = sitfa_ficticio::SitfaFicticio::compartido("seguimiento", &[], servidor, 0);
        let raiz = std::env::temp_dir().join(format!("flow-turnos-{}", aleatorio()));
        let error = lote::ejecutar(&sitio, &catalogo, Edicion::Integral, &plan, &raiz, &sin_pdf(0), &AtomicBool::new(false), &mut |_| {})
            .unwrap_err();
        assert_eq!(error, crate::descargador::xls::XLS_NO_COINCIDE);
        assert_eq!(sitio.llamadas.borrow().iter().filter(|c| *c == "search").count(), 1);
        let carpeta = std::fs::read_dir(&raiz).unwrap().next().unwrap().unwrap().path();
        let v = json_de(&carpeta, "verificacion 001.json");
        assert_eq!((v["estado"].as_str(), v["motivo"].as_str()), (Some("INCOMPLETA"), Some("XLS_NO_COINCIDE")));
        assert!(v.get("reintentos_xls").is_none());
        let _ = std::fs::remove_dir_all(raiz);
    }

    /// A4: la falla de la extensión queda en la verificación con su código y su texto.
    #[test]
    fn una_consulta_con_xls_http_guarda_motivo_y_mensaje() {
        struct Falla(sitfa_ficticio::SitfaFicticio, &'static str);
        impl lote::Conexion for Falla {
            fn soporta_search_and_download(&self) -> bool {
                self.0.compuesto
            }
            fn llamar(&self, comando: &str, payload: Value, plazo: Duration) -> Result<Value, String> {
                if comando == self.1 {
                    return Err(crate::descargador::mensaje_codigo("XLS_HTTP").unwrap().into());
                }
                self.0.llamar(comando, payload, plazo)
            }
        }
        let catalogo = sitfa_ficticio::catalogo("seguimiento");
        let plan = plan_espera(&catalogo, &["901", "902"]);
        for (compuesto, comando) in [(true, "search_and_download"), (false, "download")] {
            let mut sitio = sitfa_ficticio::SitfaFicticio::nuevo("seguimiento", &[]);
            sitio.compuesto = compuesto;
            let raiz = std::env::temp_dir().join(format!("flow-turnos-{}", aleatorio()));
            let error = lote::ejecutar(&Falla(sitio, comando), &catalogo, Edicion::Integral, &plan, &raiz, &sin_pdf(0), &AtomicBool::new(false), &mut |_| {})
                .unwrap_err();
            assert!(error.starts_with("SITFA devolvió el Excel"), "{error}");
            let carpeta = std::fs::read_dir(&raiz).unwrap().next().unwrap().unwrap().path();
            let v = json_de(&carpeta, "verificacion 001.json");
            assert_eq!(v["estado"], "INCOMPLETA", "{comando}");
            assert_eq!(v["motivo"], "XLS_HTTP", "{comando}");
            assert_eq!(v["mensaje"], error.as_str());
            assert_eq!(v["seleccion"]["tribunal"], "901");
            let parcial = paquete::cargar_lote_con(&carpeta, true).unwrap();
            assert_eq!(parcial.consultas.len(), 1);
            assert_eq!(lote::pendientes(&carpeta).unwrap().selecciones.len(), 2);
            let _ = std::fs::remove_dir_all(raiz);
        }
    }

    /// A5 y A6: inicio escalonado y medidas numéricas.
    #[test]
    fn las_pestanas_inician_escalonadas_y_quedan_las_medidas() {
        let c = correr_compartido(4, true, &["Espera"], TRIBUNALES, sin_pdf(0), 0);
        assert!(c.resultado.is_ok());
        for (i, ordenes) in c.ordenes.iter().enumerate() {
            let primera = ordenes.iter().find(|(o, _)| o == "search_and_download").unwrap().1;
            assert!(primera - c.inicio >= ESCALON * i as u32, "pestaña {}: {:?}", i + 1, primera - c.inicio);
        }
        let carpeta = c.carpeta.as_deref().unwrap();
        let resumen = json_de(carpeta, "resumen.json");
        assert_eq!(resumen["medidas"]["pestanas"], 4);
        assert!(resumen["medidas"]["latencia_busqueda_ms_total"].as_u64().unwrap() >= 13 * 100);
        assert!(resumen["medidas"]["espera_turno_ms_total"].as_u64().unwrap() > 0);
        let mut archivos = 0;
        for i in 1..=TRIBUNALES {
            let v = json_de(carpeta, &format!("verificacion {i:03}.json"));
            let paginas = v["archivos"].as_array().unwrap();
            for medida in paginas.iter().chain(paginas.is_empty().then_some(&v)) {
                assert!(medida["latencia_busqueda_ms"].is_u64() && medida["espera_turno_ms"].is_u64(), "{medida}");
            }
            archivos += paginas.len();
        }
        assert_eq!(archivos, 13);
    }

    /// A7: con el PDF de vacías, la vista se pide en turno y las capturas no se superponen.
    #[test]
    fn pdf_de_vacias_en_cuatro_pestanas_sin_capturas_superpuestas() {
        let opciones = lote::Opciones { evidencia: true, ..Default::default() };
        let c = correr_compartido(4, true, &["Espera"], TRIBUNALES, opciones, 0);
        assert_eq!(c.resultado.as_ref().map(Vec::len), Ok(TRIBUNALES));
        let carpeta = c.carpeta.as_deref().unwrap();
        let lote = paquete::cargar_lote(carpeta).unwrap();
        let con_pdf: Vec<_> = lote.consultas.iter().filter(|(_, m)| m["evidencia"]["archivo"].is_string()).collect();
        assert_eq!(con_pdf.len(), 5);
        for (_, m) in con_pdf {
            let ruta = carpeta.join(m["evidencia"]["archivo"].as_str().unwrap());
            assert!(std::fs::read(ruta).unwrap().starts_with(b"%PDF-"));
        }
        let tramos = tramos_en_turno(&c);
        assert_eq!(tramos.iter().filter(|t| t.clase == "vista").count(), 5);
        let capturas: Vec<_> = c.servidor.tramos.lock().unwrap().iter().filter(|t| t.clase == "captura").cloned().collect();
        assert_eq!(capturas.len(), 5);
        for (i, a) in capturas.iter().enumerate() {
            for b in &capturas[i + 1..] {
                assert!(!solapan((a.inicio, a.fin), (b.inicio, b.fin)), "capturas superpuestas");
            }
        }
    }

    fn aleatorio() -> String {
        let mut id = [0u8; 8];
        getrandom::fill(&mut id).unwrap();
        id.iter().map(|b| format!("{b:02x}")).collect()
    }

    fn sin_pdf(pausa_ms: u64) -> lote::Opciones {
        lote::Opciones { evidencia: false, pausa: Duration::from_millis(pausa_ms), ..Default::default() }
    }

    /// H1/H2: cuatro pestañas de una sola plantilla comparten el Excel del servidor.
    #[test]
    fn cuatro_pestanas_una_plantilla_no_cruzan_xls() {
        for compuesto in [true, false] {
            let c = correr_compartido(4, compuesto, &["Espera"], TRIBUNALES, sin_pdf(0), 0);
            let hechas = c.resultado.as_ref().unwrap_or_else(|e| panic!("compuesto={compuesto}: {e}"));
            assert_eq!(hechas.len(), TRIBUNALES, "compuesto={compuesto}");
            assert_eq!(hechas.iter().filter(|q| q["estado"] == "VALIDADA").count(), 12);
            assert_eq!(hechas.iter().filter(|q| q["estado"] == "SIN_RESULTADOS").count(), 5);
            let lote = paquete::cargar_lote(c.carpeta.as_deref().unwrap()).unwrap();
            assert_eq!(lote.resumen["estado"], "VALIDADA");
            assert_eq!(lote.resumen["consultas_completadas"], TRIBUNALES);
            let comando = if compuesto { "search_and_download" } else { "search" };
            assert!(
                c.ordenes.iter().all(|o| o.iter().any(|(x, _)| x == comando)),
                "cada pestaña usa el camino {comando}"
            );
        }
    }

    fn json_de(carpeta: &Path, nombre: &str) -> Value {
        serde_json::from_slice(&std::fs::read(carpeta.join(nombre)).unwrap()).unwrap()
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

    /// Nombres de la carpeta, huellas de los XLS y `resumen.json` sin la hora.
    fn salida_lite(carpeta: &Path) -> (Vec<String>, BTreeMap<String, String>, Value) {
        use sha2::{Digest, Sha256};
        let mut nombres = Vec::new();
        let mut huellas = BTreeMap::new();
        for entrada in std::fs::read_dir(carpeta).unwrap().map(Result::unwrap) {
            let nombre = entrada.file_name().to_string_lossy().into_owned();
            if nombre.ends_with(".xls") {
                huellas.insert(nombre.clone(), format!("{:x}", Sha256::digest(std::fs::read(entrada.path()).unwrap())));
            }
            nombres.push(nombre);
        }
        nombres.sort();
        let mut resumen = json_de(carpeta, "resumen.json");
        resumen.as_object_mut().unwrap().remove("fecha_hora");
        (nombres, huellas, resumen)
    }

    /// C1: «Solo documentos Lite» en cuatro pestañas entrega la misma salida que en una.
    #[test]
    fn solo_lite_en_cuatro_pestanas_entrega_lo_mismo_que_en_una() {
        let mut catalogo = catalogo_amplio();
        for repetido in ["905", "906"] {
            catalogo.tribunales.insert(repetido.into(), "Juzgado de Familia Ficticio Repetido".into());
        }
        let seleccion = SeleccionLote {
            tribunales: (901..911).map(|t| t.to_string()).collect(),
            modalidades: vec!["1".into()],
            pestanas: vec!["Informes".into(), "Espera".into()],
            informes: vec!["1".into()],
            ..Default::default()
        };
        let integral = catalogo.planificar(Edicion::Integral, &seleccion).unwrap();
        let plan = integral.para_lite().unwrap();
        assert_eq!(plan, catalogo.planificar(Edicion::Lite, &seleccion).unwrap());
        assert_ne!(plan, integral, "Lite ordena las pestañas");
        let casos = [("902|Espera|1|None", 3), ("903|Informes|1|1", 0), ("905|Espera|1|None", 0), ("906|Espera|1|None", 2)];
        for evidencia in [false, true] {
            let opciones = lote::Opciones { evidencia, ..Default::default() };
            let raiz = std::env::temp_dir().join(format!("flow-lite-{}", aleatorio()));
            let cancelar = AtomicBool::new(false);
            let pestana = |servidor: &Arc<sitfa_ficticio::Servidor>, i: usize| {
                let mut s = sitfa_ficticio::SitfaFicticio::compartido("seguimiento", &casos, servidor.clone(), i);
                s.compuesto = true;
                Pestanas {
                    sitio: Mutex::new(s),
                    servidor: servidor.clone(),
                    numero: i,
                    compuesto: true,
                    ordenes: Mutex::new(Vec::new()),
                }
            };
            let sola = pestana(&Arc::new(sitfa_ficticio::Servidor::default()), 0);
            let mut carpeta_una = None;
            lote::ejecutar(&sola, &catalogo, Edicion::Lite, &plan, &raiz.join("una"), &opciones, &cancelar, &mut |e| {
                if let lote::Evento::Carpeta(c) = e {
                    carpeta_una = Some(c);
                }
            })
            .unwrap();
            let servidor = Arc::new(sitfa_ficticio::Servidor::default());
            let cuatro: Vec<_> = (0..4).map(|i| pestana(&servidor, i)).collect();
            let canales: Vec<Canal<'_>> = cuatro
                .iter()
                .map(|s| (s as &(dyn lote::Conexion + Sync), catalogo.clone()))
                .collect();
            let destino = raiz.join("cuatro");
            let solicitud = lote::Solicitud {
                catalogo: &catalogo,
                edicion: Edicion::Lite,
                plan: &plan,
                destino: &destino,
                opciones: &opciones,
                cancelar: &cancelar,
            };
            let (mut carpeta_cuatro, mut fin) = (None, None);
            ejecutar_preparado(&canales, &repartir(&plan, 4), &solicitud, &mut |e| match e {
                lote::Evento::Carpeta(c) => carpeta_cuatro = Some(c),
                lote::Evento::Fin(f) => fin = Some(f),
                _ => {}
            })
            .unwrap();
            assert!(cuatro.iter().all(|p| !p.ordenes.lock().unwrap().is_empty()), "las cuatro trabajan");
            let una = salida_lite(&carpeta_una.unwrap());
            let varias = salida_lite(&carpeta_cuatro.unwrap());
            assert_eq!(una, varias, "evidencia={evidencia}");
            assert_eq!(una.2["version"], "lite-1");
            assert_eq!(una.2["estado"], "VALIDADA");
            assert_eq!(una.2["consultas_completadas"], 20);
            assert!(una.0.iter().all(|n| !n.starts_with("Pestana-") && !n.starts_with("0")), "{:?}", una.0);
            // Dos tribunales con el mismo nombre: la numeración « (n)» sigue el orden del plan.
            // La vacía del primero solo gasta número cuando deja PDF.
            let ordinal = if evidencia { 2 } else { 1 };
            assert!(una.0.iter().any(|n| n.contains(&format!("Repetido ({ordinal}) - p2 de 2.xls"))), "{:?}", una.0);
            let pdfs = una.0.iter().filter(|n| n.ends_with(" - SIN REGISTROS.pdf")).count();
            assert_eq!(pdfs, if evidencia { 2 } else { 0 });
            assert_eq!(fin.unwrap().pdfs, pdfs);
            let _ = std::fs::remove_dir_all(raiz);
        }
    }

    /// El reparto de un lote Lite solo se pide a una conexión Integral con varias pestañas y sin PDF de vacías.
    #[test]
    fn un_lote_lite_se_reparte_solo_si_la_conexion_lo_admite() {
        struct Reparte(sitfa_ficticio::SitfaFicticio, bool, std::cell::Cell<usize>);
        impl lote::Conexion for Reparte {
            fn admite_reparto_lite(&self) -> bool {
                self.1
            }
            fn ejecutar_distribuido(&self, s: &lote::Solicitud<'_>, _: &mut dyn FnMut(lote::Evento)) -> Option<Result<Vec<Value>, String>> {
                assert_eq!(s.edicion, Edicion::Lite);
                self.2.set(self.2.get() + 1);
                Some(Ok(Vec::new()))
            }
            fn llamar(&self, comando: &str, payload: Value, plazo: Duration) -> Result<Value, String> {
                self.0.llamar(comando, payload, plazo)
            }
        }
        let catalogo = sitfa_ficticio::catalogo("seguimiento");
        let plan = plan_espera(&catalogo, &["901", "902"]);
        for (admite, evidencia, esperadas) in [(true, false, 1), (false, false, 0), (true, true, 0)] {
            let c = Reparte(sitfa_ficticio::SitfaFicticio::nuevo("seguimiento", &[]), admite, Default::default());
            let raiz = std::env::temp_dir().join(format!("flow-lite-{}", aleatorio()));
            let opciones = lote::Opciones { evidencia, ..Default::default() };
            lote::ejecutar(&c, &catalogo, Edicion::Lite, &plan, &raiz, &opciones, &AtomicBool::new(false), &mut |_| {}).unwrap();
            assert_eq!(c.2.get(), esperadas, "admite={admite} evidencia={evidencia}");
            let _ = std::fs::remove_dir_all(raiz);
        }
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

    #[test]
    fn cola_dinamica_absorbe_consultas_de_pestana_caida() {
        let catalogo = catalogo_amplio();
        let seleccion = SeleccionLote {
            tribunales: (901..913).map(|t| t.to_string()).collect(),
            modalidades: vec!["1".into()],
            pestanas: vec!["Espera".into()],
            ..Default::default()
        };
        let plan = catalogo.planificar(Edicion::Integral, &seleccion).unwrap();
        assert_eq!(plan.consultas.len(), 12);
        let servidor = Arc::new(sitfa_ficticio::Servidor::default());
        struct PestanaInestable {
            interior: Pestanas,
            fallar_despues: Option<usize>,
            locks: std::sync::atomic::AtomicUsize,
        }
        impl lote::Conexion for PestanaInestable {
            fn soporta_search_and_download(&self) -> bool {
                self.interior.soporta_search_and_download()
            }
            fn llamar(&self, comando: &str, payload: Value, plazo: Duration) -> Result<Value, String> {
                if comando == "lock" {
                    let n = self.locks.fetch_add(1, Ordering::SeqCst);
                    if self.fallar_despues.is_some_and(|lim| n >= lim) {
                        return Err("La pestaña SITFA de esa conexión se cerró o se reemplazó.".into());
                    }
                }
                self.interior.llamar(comando, payload, plazo)
            }
        }
        let pestanas: Vec<_> = (0..3)
            .map(|i| {
                let mut sitio = sitfa_ficticio::SitfaFicticio::compartido("seguimiento", &[], servidor.clone(), i);
                sitio.compuesto = true;
                PestanaInestable {
                    interior: Pestanas {
                        sitio: Mutex::new(sitio),
                        servidor: servidor.clone(),
                        numero: i,
                        compuesto: true,
                        ordenes: Mutex::new(Vec::new()),
                    },
                    // La pestaña 2 se cae tras completar su primera consulta; las otras 2 absorben el resto.
                    fallar_despues: (i == 1).then_some(1),
                    locks: std::sync::atomic::AtomicUsize::new(0),
                }
            })
            .collect();
        let canales: Vec<Canal<'_>> = pestanas
            .iter()
            .map(|p| (p as &(dyn lote::Conexion + Sync), catalogo.clone()))
            .collect();
        let raiz = std::env::temp_dir().join(format!("flow-dinamico-{}", aleatorio()));
        std::fs::create_dir_all(&raiz).unwrap();
        let cancelar = AtomicBool::new(false);
        let opciones = sin_pdf(0);
        let solicitud = lote::Solicitud {
            catalogo: &catalogo,
            edicion: Edicion::Integral,
            plan: &plan,
            destino: &raiz,
            opciones: &opciones,
            cancelar: &cancelar,
        };
        let mut avisos = Vec::new();
        let mut carpeta = None;
        let resultado = ejecutar_dinamico(&canales, &solicitud, &mut |e| match e {
            lote::Evento::Carpeta(c) => carpeta = Some(c),
            lote::Evento::Aviso(a) => avisos.push(a),
            _ => {}
        })
        .unwrap();
        assert_eq!(resultado.len(), 12);
        assert!(avisos.iter().any(|a| a.contains("pasan automáticamente a las demás pestañas")), "{avisos:?}");
        let lote = paquete::cargar_lote(&carpeta.unwrap()).unwrap();
        assert_eq!(lote.resumen["estado"], "VALIDADA");
        assert_eq!(lote.consultas.len(), 12);
        let _ = std::fs::remove_dir_all(raiz);
    }
}
