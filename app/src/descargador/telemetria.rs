//! Telemetría anónima de cada descarga de paquete (`telemetria_descarga.json`, junto al ZIP).
//!
//! Reúne, al terminar o fallar el flujo, lo que permite saber cómo trabajó el Descargador: fases y su duración,
//! consultas de la Fase 1 por pestaña, qué pestaña leyó cada parte de la Fase 2 y cuánto tardó, las lecturas lentas
//! o fallidas y las veces que la protección bajó una pestaña a una sola lectura, el tamaño de las historias y la
//! cobertura final del paquete. Solo lleva conteos, tiempos, tamaños, códigos de tribunal y códigos de error:
//! ningún RIT, RUT, nombre ni texto de SITFA. Nunca detiene el flujo: si algo no se puede leer, se omite.

use super::bitacoras::{MANIFIESTO, TELEMETRIA_LECTURAS};
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Telemetría del reparto de la Fase 2 (en `respaldo/`): qué pestaña leyó cada parte.
pub const REPARTO: &str = "telemetria_reparto.json";
/// Telemetría completa de la descarga, en la carpeta del paquete.
pub const ARCHIVO: &str = "telemetria_descarga.json";

// 17-dic-2026: sin «informes», que no es tabla del paquete (`paquete::TABLAS`).
const TABLAS: [&str; 8] = [
    "consultas", "registros", "bitacoras", "calendarios", "historico_proteccion", "historia_tramites", "escritos",
    "incidencias",
];

fn leer(ruta: &Path) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(ruta).ok()?).ok()
}

fn relativa(raiz: &Path, texto: &str) -> PathBuf {
    raiz.join(texto.replace('\\', "/"))
}

fn redondear(s: f64) -> f64 {
    (s * 10.0).round() / 10.0
}

/// Quita de un texto libre la ruta del paquete y la del perfil del usuario (pueden llevar su nombre).
fn sin_rutas(texto: &str, raiz: &Path) -> String {
    let mut t = texto.to_string();
    let perfil = std::env::var("USERPROFILE").or_else(|_| std::env::var("HOME")).unwrap_or_default();
    for (ruta, marca) in [(raiz.display().to_string(), "<paquete>"), (perfil, "<perfil>")] {
        if ruta.len() > 3 {
            t = t.replace(&ruta, marca).replace(&ruta.replace('\\', "/"), marca);
        }
    }
    t
}

/// `"2026-12-03T16:25:39-03:00 fase paquete"` → (instante, texto).
fn evento(linea: &str) -> Option<(chrono::DateTime<chrono::FixedOffset>, &str)> {
    let (hora, texto) = linea.split_once(' ')?;
    Some((chrono::DateTime::parse_from_rfc3339(hora).ok()?, texto))
}

/// Fases del `historial` del control con su duración (hasta el evento siguiente o el cierre).
fn fases(raiz: &Path, proceso: &Value, cierre: chrono::DateTime<chrono::FixedOffset>) -> Value {
    let eventos: Vec<_> = proceso["historial"].as_array().into_iter().flatten().filter_map(|l| l.as_str()).filter_map(evento).collect();
    let mut fases = Vec::new();
    for (i, (inicio, texto)) in eventos.iter().enumerate() {
        let Some(nombre) = texto.strip_prefix("fase ") else { continue };
        let fin = eventos[i + 1..].iter().find(|(_, t)| t.starts_with("fase ")).map_or(cierre, |(f, _)| *f);
        fases.push(json!({
            "fase": nombre, "inicio": inicio.format("%H:%M:%S").to_string(),
            "duracion_s": redondear((fin - *inicio).num_milliseconds() as f64 / 1000.0),
        }));
    }
    let eventos: Vec<Value> = eventos.iter().map(|(h, t)| json!({"hora": h.format("%H:%M:%S").to_string(), "evento": sin_rutas(t, raiz)})).collect();
    json!({"fases": fases, "eventos": eventos})
}

/// Fase 1: consultas por estado, registros y páginas del `resumen.json`, y consultas por pestaña de Chrome.
fn fase_consultas(raiz: &Path, proceso: &Value) -> Value {
    let Some(carpeta) = proceso["carpetas"]["consultas"].as_str().map(|c| relativa(raiz, c)) else { return Value::Null };
    let resumen = leer(&carpeta.join("resumen.json")).unwrap_or(Value::Null);
    let consultas = resumen["consultas"].as_array().map(Vec::as_slice).unwrap_or(&[]);
    let mut por_estado = BTreeMap::<String, u64>::new();
    let mut mayores: Vec<Value> = Vec::new();
    for q in consultas {
        *por_estado.entry(q["estado"].as_str().unwrap_or("").to_string()).or_default() += 1;
        let s = &q["seleccion"];
        mayores.push(json!({
            "tribunal": s["tribunal"], "pestana": s["tab"], "modalidad": s["modality"],
            "registros": q["registros"].as_u64().unwrap_or(0), "paginas": q["paginas"].as_u64().unwrap_or(0),
        }));
    }
    mayores.sort_by_key(|q| std::cmp::Reverse(q["registros"].as_u64()));
    let mut por_pestana = BTreeMap::<String, u64>::new();
    for e in std::fs::read_dir(&carpeta).into_iter().flatten().flatten() {
        let nombre = e.file_name().to_string_lossy().to_string();
        if nombre.starts_with("Pestana-") && e.path().is_dir() {
            let n = std::fs::read_dir(e.path()).into_iter().flatten().flatten().filter(|q| q.path().is_dir()).count();
            por_pestana.insert(nombre, n as u64);
        }
    }
    json!({
        "estado": resumen["estado"], "pestanas_conectadas": resumen["pestanas_conectadas"],
        "consultas": consultas.len(), "consultas_por_estado": por_estado,
        "registros": consultas.iter().filter_map(|q| q["registros"].as_u64()).sum::<u64>(),
        "paginas": consultas.iter().filter_map(|q| q["paginas"].as_u64()).sum::<u64>(),
        "consultas_por_pestana_chrome": por_pestana,
        "consultas_con_mas_registros": mayores.into_iter().take(5).collect::<Vec<_>>(),
    })
}

/// Tamaño de los HTML de historia de una parte (KB): cantidad, total, mediana y máximo.
fn historias(carpeta: &Path) -> Value {
    let mut kb: Vec<u64> = std::fs::read_dir(carpeta.join("historia")).into_iter().flatten().flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".html"))
        .filter_map(|e| e.metadata().ok().map(|m| m.len() / 1024))
        .collect();
    if kb.is_empty() {
        return Value::Null;
    }
    kb.sort_unstable();
    json!({"html": kb.len(), "kb_total": kb.iter().sum::<u64>(), "kb_mediana": kb[kb.len() / 2], "kb_max": kb[kb.len() - 1]})
}

/// Una parte de la Fase 2: su alcance y peso, la telemetría de su sesión y el tamaño de sus historias.
fn parte(raiz: &Path, numero: usize, declarada: &Value) -> Value {
    let carpeta = declarada["carpeta"].as_str().map(|c| relativa(raiz, c));
    let mut v = json!({
        "parte": numero, "tribunales": declarada["alcance"]["tribunals"], "pestanas_sitfa": declarada["alcance"]["tabs"],
        "peso_estimado": declarada["peso"], "paginas": declarada.get("paginas").cloned().unwrap_or(Value::Null),
    });
    if let Some(c) = carpeta {
        if let Some(m) = leer(&c.join(MANIFIESTO)) {
            v["estado"] = m["estado"].clone();
            v["registros"] = json!(m["registros"].as_array().map_or(0, Vec::len));
        }
        v["sesion"] = leer(&c.join(TELEMETRIA_LECTURAS)).unwrap_or(Value::Null);
        v["historias"] = historias(&c);
    }
    v
}

/// Por pestaña de Chrome: partes, registros leídos y segundos ocupados (de `telemetria_reparto.json`).
fn por_pestana(reparto: &Value) -> Value {
    let mut m: BTreeMap<u64, (u64, u64, f64)> = BTreeMap::new();
    for t in reparto["trabajo"].as_array().into_iter().flatten() {
        let e = m.entry(t["pestana"].as_u64().unwrap_or(0)).or_default();
        e.0 += 1;
        e.1 += t["leidas"].as_u64().unwrap_or(0);
        e.2 += t["duracion_s"].as_f64().unwrap_or(0.0);
    }
    json!(m.into_iter().map(|(p, (partes, leidas, s))| json!({
        "pestana": p, "partes": partes, "registros_leidos": leidas, "segundos_ocupada": redondear(s),
    })).collect::<Vec<_>>())
}

/// Cobertura y filas por tabla del ZIP publicado, e incidencias por código.
fn paquete(raiz: &Path) -> Value {
    let zip = raiz.join("Captura_CSMP.zip");
    let Ok(bytes) = std::fs::read(&zip) else { return json!({"zip": false}) };
    let mut v = json!({"zip": true, "kb": bytes.len() / 1024});
    match crate::captura::leer_captura(&bytes) {
        Ok(c) => {
            let mut tablas = Map::new();
            for t in TABLAS {
                tablas.insert(t.into(), json!({"cobertura": c.estado(t), "filas": c.filas(t).count()}));
            }
            let mut codigos = BTreeMap::<String, u64>::new();
            // D3 (17-dic-2026): el paquete conserva una incidencia por registro (contrato Python); aquí también se
            // cuentan las consultas distintas de cada código (p. ej. IDENTIDAD_INCIERTA del calendario: una por consulta).
            let mut consultas = BTreeMap::<String, std::collections::BTreeSet<String>>::new();
            for f in c.filas("incidencias") {
                *codigos.entry(f.get("code").to_string()).or_default() += 1;
                consultas.entry(f.get("code").to_string()).or_default().insert(f.get("query_id").to_string());
            }
            v["tablas"] = Value::Object(tablas);
            v["incidencias_por_codigo"] = json!(codigos);
            v["consultas_por_codigo"] = json!(consultas.into_iter().map(|(k, q)| (k, q.len())).collect::<BTreeMap<_, _>>());
        }
        Err(e) => v["contrato"] = json!(sin_rutas(&e.to_string(), raiz)),
    }
    v
}

/// Arma la telemetría de la carpeta del paquete `raiz` con el desenlace del flujo.
pub fn construir(raiz: &Path, desenlace: &Result<(), String>, duracion: std::time::Duration) -> Value {
    let respaldo = raiz.join("respaldo");
    let proceso = leer(&respaldo.join(super::flujo_paquete::PROCESO)).unwrap_or(Value::Null);
    let ahora = chrono::Local::now().fixed_offset();
    let reparto = leer(&respaldo.join(REPARTO)).unwrap_or(Value::Null);
    let partes: Vec<Value> = match proceso["bitacoras_partes"].as_array() {
        Some(p) if !p.is_empty() => p.iter().enumerate().map(|(i, d)| parte(raiz, i + 1, d)).collect(),
        _ => proceso["carpetas"]["bitacoras"].as_str()
            .map(|c| vec![parte(raiz, 1, &json!({"carpeta": c, "alcance": proceso["seleccion"]}))])
            .unwrap_or_default(),
    };
    let suma = |f: &dyn Fn(&Value) -> Option<u64>| partes.iter().filter_map(f).sum::<u64>();
    json!({
        "version": 1,
        "generada": ahora.format("%Y-%m-%dT%H:%M:%S%:z").to_string(),
        "compilacion": proceso["ultima_compilacion"],
        "resultado": match desenlace { Ok(()) => json!({"ok": true}), Err(e) => json!({"ok": false, "error": sin_rutas(e, raiz)}) },
        "estado_control": proceso["estado"],
        "duracion_total_s": redondear(duracion.as_secs_f64()),
        "opciones": proceso["opciones"],
        "alcance": {"tribunales": proceso["seleccion"]["tribunals"], "modalidades": proceso["seleccion"]["modalities"],
                    "pestanas_sitfa": proceso["seleccion"]["tabs"]},
        "linea_de_tiempo": fases(raiz, &proceso, ahora),
        "fase_consultas": fase_consultas(raiz, &proceso),
        "fase_bitacoras": {
            "partes": partes.len(),
            "registros": suma(&|p| p["registros"].as_u64()),
            // Filas del listado de bitácoras de ingresos ajenos a la consulta inicial: no se leyeron.
            "filas_fuera_de_seleccion": suma(&|p| p["sesion"]["filas_fuera_de_seleccion"].as_u64()),
            "historias_html": suma(&|p| p["historias"]["html"].as_u64()),
            "lecturas_lentas_4s": suma(&|p| p["sesion"]["lecturas_bitacoras_calendario_historico"]["lentas_4s"].as_u64())
                + suma(&|p| p["sesion"]["lecturas_historia"]["lentas_4s"].as_u64()),
            "veces_a_una_lectura": suma(&|p| p["sesion"]["lecturas_bitacoras_calendario_historico"]["veces_a_una_lectura"].as_u64())
                + suma(&|p| p["sesion"]["lecturas_historia"]["veces_a_una_lectura"].as_u64()),
            "historias_leidas_por_otra_pestana": suma(&|p| p["sesion"]["lecturas_historia"]["leidas_por_otra_pestana"].as_u64()),
            "historia_ayuda_por_pestana": reparto["historia_ayuda"],
            "por_pestana_chrome": por_pestana(&reparto),
            "trabajo": reparto["trabajo"],
            "detalle_partes": partes,
        },
        "paquete": paquete(raiz),
    })
}

/// Escribe `telemetria_descarga.json` en `raiz`; nunca falla.
pub fn escribir(raiz: &Path, desenlace: &Result<(), String>, duracion: std::time::Duration) {
    if !raiz.join("respaldo").is_dir() {
        return;
    }
    if let Ok(texto) = serde_json::to_vec_pretty(&construir(raiz, desenlace, duracion)) {
        let _ = std::fs::write(raiz.join(ARCHIVO), texto);
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_error_no_lleva_la_ruta_del_paquete() {
        let raiz = std::env::temp_dir().join(format!("flow-telemetria-{}", std::process::id()));
        std::fs::create_dir_all(raiz.join("respaldo")).unwrap();
        let error = format!("No se pudo leer {}", raiz.join("respaldo").join("x.json").display());
        let v = construir(&raiz, &Err(error), std::time::Duration::from_secs(3));
        let texto = v["resultado"]["error"].as_str().unwrap();
        assert!(texto.starts_with("No se pudo leer <paquete>"), "{texto}");
        assert_eq!(v["resultado"]["ok"], false);
        assert_eq!(v["paquete"]["zip"], false);
        let _ = std::fs::remove_dir_all(&raiz);
    }
}
