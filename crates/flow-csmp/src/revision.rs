//! Clasificación por período a partir de evidencia nativa V1 o del Descargador Python V2.

use super::{json, Captura, Fila};
use chrono::NaiveDate;
use serde::Serialize;
use serde_json::Value;
use std::collections::{BTreeSet, HashMap, HashSet};

mod v1;

const METODO: &str = "SITFA_TABLA_INFORME_INGRESO_V1";
const CAMPOS_ID: [&str; 4] = ["source_system", "court_code", "cause_id", "ingreso_id"];
type Identidad = [String; 4];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Clase {
    ConObservacion,
    SinObservacion,
    NoVerificable,
}

impl Clase {
    pub fn etiqueta(self) -> &'static str {
        match self {
            Self::ConObservacion => "Con observación",
            Self::SinObservacion => "Sin observación",
            Self::NoVerificable => "No verificable",
        }
    }
}

/// Motivos que la revisión da a las filas que piden atención del usuario (la interfaz los destaca).
pub const MOTIVO_SIN_BITACORA: &str = "Sin bitácora asociada a una identidad verificada en el paquete.";
pub const MOTIVO_ADVERTENCIAS: &str = "La lectura tiene advertencias o carece de evidencia válida de cobertura.";
pub const MOTIVO_BITACORAS_OMITIDAS: &str = "Sin dato de bitácora: el paquete se descargó sin bitácoras.";

/// Texto de la advertencia de lectura que solo afecta la respuesta del tribunal (`lecturas.rs`).
pub const ADVERTENCIA_RESPUESTA: &str = "respuesta y fecha del tribunal no concuerdan";
/// Código estable equivalente para paquetes nuevos.
pub const CODIGO_TRIBUNAL_RESPUESTA: &str = "TRIBUNAL_RESPUESTA";

/// B6 (D10): una advertencia es material salvo que solo diga que la respuesta y la fecha del tribunal no concuerdan.
/// Las no materiales no anulan la existencia de observaciones del Centro; la ausencia sigue exigiendo cero
/// advertencias. Se clasifica por el texto, así que los paquetes ya descargados se corrigen sin volver a descargar.
pub fn advertencia_material(mensaje: &str) -> bool {
    !(mensaje.contains(ADVERTENCIA_RESPUESTA) || mensaje.contains(CODIGO_TRIBUNAL_RESPUESTA))
}

/// B6 (D10): autor del Centro con contenido: no vacío y distinto de marcadores sin contenido («-», «---», «—»).
pub fn autor_centro_valido(autor: &str) -> bool {
    let t = autor.trim();
    !t.is_empty() && !t.chars().all(|c| matches!(c, '-' | '—' | '–' | '_' | '.'))
}

/// Advertencias de bitácora de una consulta: cuántas hay y si alguna es material.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Advertencias {
    pub total: usize,
    pub material: bool,
}

impl Advertencias {
    /// Hay advertencias y todas son de la respuesta del tribunal.
    pub fn solo_respuesta(self) -> bool {
        self.total > 0 && !self.material
    }
}

/// Advertencias `BITACORA_ADVERTENCIA` por `query_id`, clasificadas por su mensaje.
pub fn advertencias_por_consulta(captura: &Captura) -> HashMap<String, Advertencias> {
    let mut m: HashMap<String, Advertencias> = HashMap::new();
    for i in captura.filas("incidencias").filter(|i| i.get("code") == "BITACORA_ADVERTENCIA") {
        let a = m.entry(i.get("query_id").to_owned()).or_default();
        a.total += 1;
        a.material |= advertencia_material(i.get("message"));
    }
    m
}

#[derive(Debug, Serialize)]
pub struct Resultado {
    pub clase: Clase,
    pub motivo: String,
}

#[derive(Default, PartialEq)]
struct Evidencia {
    leida: bool,
    recortada: bool,
    alcance_declarado: bool,
    intervalo: Option<(NaiveDate, NaiveDate)>,
    centro: BTreeSet<NaiveDate>,
    inciertas: BTreeSet<NaiveDate>,
    contradictoria: bool,
}

pub struct Revision {
    por_ingreso: HashMap<Identidad, Evidencia>,
    eventos_centro: HashSet<String>,
    omitidas: bool,
}

fn dia(s: &str) -> Option<NaiveDate> {
    s.get(..10)?.parse().ok()
}

fn identidad(fila: Fila<'_>) -> Identidad {
    CAMPOS_ID.map(|k| fila.get(k).to_owned())
}

fn texto<'a>(obj: &'a Value, clave: &str) -> &'a str {
    obj[clave].as_str().unwrap_or("")
}

impl Revision {
    pub fn nueva(captura: &Captura) -> Self {
        Self::leer(captura, None)
    }

    pub fn al_corte(captura: &Captura, corte: NaiveDate) -> Self {
        Self::leer(captura, Some(corte))
    }

    pub fn acredita_centro(&self, evento: Fila<'_>) -> bool {
        self.eventos_centro.contains(evento.get("event_id"))
            && self
                .por_ingreso
                .get(&identidad(evento))
                .is_some_and(|e| !e.contradictoria)
    }

    fn leer(captura: &Captura, corte: Option<NaiveDate>) -> Self {
        let disponible = |f: Fila<'_>| {
            corte.is_none_or(|corte| dia(f.get("captured_at")).is_some_and(|d| d <= corte))
        };
        let mut por_ingreso: HashMap<Identidad, Evidencia> = HashMap::new();
        let mut eventos_centro = HashSet::new();
        let mut consultas = HashMap::new();
        let mut nativas = HashMap::new();
        let mut entradas_sin_consulta = HashSet::new();
        let advertidas = advertencias_por_consulta(captura);
        for q in captura
            .filas("consultas")
            .filter(|q| q.get("screen") == "bitacoras" && disponible(*q))
        {
            let Ok(filtros) = json::objeto(q.get("filters_json")) else {
                continue;
            };
            let Some(scope) = filtros.get("remote_identity").and_then(Value::as_object) else {
                continue;
            };
            let id = CAMPOS_ID.map(|k| {
                scope
                    .get(k)
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_owned()
            });
            if id.iter().any(String::is_empty) {
                continue;
            }
            let alcance = filtros.get("revision_bitacoras").unwrap_or(&Value::Null);
            let version = alcance["version"].as_u64();
            if version == Some(1) {
                nativas.insert(
                    q.get("query_id"),
                    (
                        id,
                        v1::Lectura::nueva(q, alcance, advertidas.get(q.get("query_id")).copied().unwrap_or_default()),
                    ),
                );
                continue;
            }
            let avisos = advertidas.get(q.get("query_id")).copied().unwrap_or_default();
            let declaradas = alcance.get("warnings").map_or(0, |v| v.as_u64().unwrap_or(u64::MAX));
            let advertencia = avisos.total > 0 || declaradas != 0;
            // Solo advertencias de la respuesta del tribunal: cada advertencia declarada tiene su incidencia no material.
            let solo_respuesta = avisos.solo_respuesta() && declaradas <= avisos.total as u64;
            let lectura = q.get("coverage");
            let leida = matches!(lectura, "COMPLETA" | "PARCIAL" | "VACIA_COMPROBADA");
            let cobertura = texto(alcance, "coverage");
            let alcance_declarado = matches!(cobertura, "COMPLETA" | "VACIA_COMPROBADA");
            let rango = intervalo_v2(alcance, q, advertencia);
            let base_fiable = version == Some(2) && leida;
            consultas.insert(
                q.get("query_id"),
                (id.clone(), base_fiable && !advertencia, base_fiable && (!advertencia || solo_respuesta)),
            );
            por_ingreso
                .entry(id)
                .and_modify(|e| {
                    e.leida |= leida;
                    e.recortada |= cobertura == "PARCIAL";
                    e.intervalo = None;
                })
                .or_insert(Evidencia {
                    leida,
                    recortada: cobertura == "PARCIAL",
                    alcance_declarado,
                    intervalo: rango,
                    ..Default::default()
                });
        }
        for evento in captura.filas("bitacoras").filter(|f| disponible(*f)) {
            if let Some((consultada, lectura)) = nativas.get_mut(evento.get("query_id")) {
                if consultada == &identidad(evento) {
                    lectura.confirmar(evento);
                } else {
                    lectura.invalidar();
                }
                continue;
            }
            let Some(dia) = dia(evento.get("event_at")) else {
                continue;
            };
            // D10: una entrada del Centro con autor válido acredita existencia aunque no tenga texto (no su contenido).
            let con_autor = evento.get("origin") == "CENTRO" && autor_centro_valido(evento.get("author"));
            if evento.get("text").trim().is_empty() && !con_autor {
                continue;
            }
            let id = identidad(evento);
            let verificada = consultas
                .get(evento.get("query_id"))
                .is_some_and(|(consultada, fiable, fiable_centro)| {
                    consultada == &id && (*fiable || (con_autor && *fiable_centro))
                });
            let Some(e) = por_ingreso.get_mut(&id) else {
                entradas_sin_consulta.insert(id);
                continue;
            };
            if !verificada
                || evento.get("identity_status") != "VERIFICADA"
                || evento.get("origin_verified") != "true"
                || evento.get("origin") == "DESCONOCIDO"
            {
                e.inciertas.insert(dia);
            } else if evento.get("origin") == "CENTRO" {
                e.centro.insert(dia);
                eventos_centro.insert(evento.get("event_id").to_owned());
            }
        }
        let mut pruebas_nativas: HashMap<Identidad, (String, Evidencia)> = HashMap::new();
        for (id, lectura) in nativas.into_values() {
            let (firma, evidencia, centros) = lectura.finalizar();
            eventos_centro.extend(centros);
            match pruebas_nativas.entry(id) {
                std::collections::hash_map::Entry::Vacant(v) => {
                    v.insert((firma, evidencia));
                }
                std::collections::hash_map::Entry::Occupied(mut o) => {
                    let (anterior, datos) = o.get_mut();
                    if anterior != &firma || *datos != evidencia {
                        datos.contradictoria = true;
                    }
                }
            }
        }
        for (id, (_, mut evidencia)) in pruebas_nativas {
            evidencia.contradictoria |= entradas_sin_consulta.contains(&id);
            por_ingreso
                .entry(id)
                .and_modify(|e| e.contradictoria = true)
                .or_insert(evidencia);
        }
        Self {
            por_ingreso,
            eventos_centro,
            omitidas: captura.bitacoras_omitidas(),
        }
    }

    pub fn clasificar(
        &self,
        registro: Fila<'_>,
        desde: NaiveDate,
        hasta: NaiveDate,
    ) -> Result<Resultado, String> {
        if desde > hasta {
            return Err("La fecha desde es posterior a hasta.".into());
        }
        let no = |motivo: &str| {
            Ok(Resultado {
                clase: Clase::NoVerificable,
                motivo: motivo.into(),
            })
        };
        if self.omitidas {
            return no(MOTIVO_BITACORAS_OMITIDAS);
        }
        let disponible = (registro.get("identity_status") == "VERIFICADA")
            .then(|| self.por_ingreso.get(&identidad(registro)))
            .flatten();
        let Some(e) = disponible else {
            return no(MOTIVO_SIN_BITACORA);
        };
        if e.contradictoria {
            return no("Las lecturas o las entradas normalizadas se contradicen.");
        }
        let mut dias = e.centro.range(desde..=hasta);
        if let Some(ultimo) = dias.next_back() {
            let n = dias.count() + 1;
            let cantidad = if n == 1 {
                "1 día".into()
            } else {
                format!("{n} días")
            };
            return Ok(Resultado {
                clase: Clase::ConObservacion,
                motivo: format!(
                    "Observaciones del centro en {cantidad} del período. Último día {ultimo}."
                ),
            });
        }
        if e.inciertas.range(desde..=hasta).next().is_some() {
            return no("Hay entradas en el período sin procedencia o autoría comprobadas.");
        }
        if !e.leida {
            return no("La bitácora no se pudo leer.");
        }
        let Some((inicio, fin)) = e.intervalo else {
            if e.recortada {
                return no("La ventana mostró indicios de recorte.");
            }
            if e.alcance_declarado {
                return no(MOTIVO_ADVERTENCIAS);
            }
            return no("Lectura sin evidencia de alcance verificable.");
        };
        if hasta > fin {
            return no("La bitácora se leyó antes del fin del período.");
        }
        if desde < inicio {
            return no("El período comienza antes del intervalo conservado en el paquete.");
        }
        Ok(Resultado {
            clase: Clase::SinObservacion,
            motivo: "Bitácora leída completa, sin observaciones del centro en el período.".into(),
        })
    }
}

fn intervalo_v2(v: &Value, q: Fila<'_>, advertencia: bool) -> Option<(NaiveDate, NaiveDate)> {
    let lectura = q.get("coverage");
    let cobertura = texto(v, "coverage");
    if advertencia
        || v["version"].as_u64() != Some(2)
        || texto(v, "metodo") != METODO
        || v["completa"].as_bool() != Some(true)
        || v["warnings"].as_u64() != Some(0)
        || !matches!(lectura, "COMPLETA" | "PARCIAL" | "VACIA_COMPROBADA")
        || !matches!(cobertura, "COMPLETA" | "VACIA_COMPROBADA")
        || (lectura == "VACIA_COMPROBADA" && cobertura != "VACIA_COMPROBADA")
    {
        return None;
    }
    let desde: NaiveDate = texto(v, "desde").parse().ok()?;
    let hasta: NaiveDate = texto(v, "hasta").parse().ok()?;
    (desde <= hasta
        && texto(v, "desde") == desde.to_string()
        && texto(v, "hasta") == hasta.to_string()
        && dia(texto(v, "captured_at")) == Some(hasta)
        && dia(q.get("captured_at")) == Some(hasta))
    .then_some((desde, hasta))
}

#[cfg(test)]
mod pruebas {
    //! T12 (U08, D10): matriz de evidencia del Centro con advertencias de lectura, en V2 y V1.
    use super::*;
    use crate::tablas::Tabla;
    use serde_json::json;

    const CONSULTAS: &[&str] = &[
        "query_id", "source_system", "screen", "tab", "court_code", "court_name", "modality_code", "coverage", "captured_at",
        "filters_json", "expected_pages", "saved_pages", "period_from", "period_to", "time_zone", "history_complete",
        "institutional_verified", "error",
    ];
    const REGISTROS: &[&str] = &[
        "capture_id", "query_id", "source_system", "court_code", "court_name", "rit_original", "cause_id", "ingreso_id",
        "person_id", "program_id", "modality_raw", "modality_code", "tab", "captured_at", "original_file", "original_sheet",
        "original_row", "source_sha256", "coverage", "record_id", "record_type", "identity_status", "raw_json",
        "normalized_json",
    ];
    const BITACORAS: &[&str] = &[
        "capture_id", "query_id", "source_system", "court_code", "court_name", "rit_original", "cause_id", "ingreso_id",
        "person_id", "program_id", "modality_raw", "modality_code", "tab", "captured_at", "original_file", "original_sheet",
        "original_row", "source_sha256", "coverage", "event_id", "event_at", "time_precision", "time_zone", "origin",
        "origin_verified", "author", "event_type", "text", "response", "response_at", "identity_status",
    ];
    const INCIDENCIAS: &[&str] =
        &["capture_id", "query_id", "record_id", "incident_id", "phase", "code", "severity", "message", "recoverable"];
    const ID: [(&str, &str); 4] =
        [("source_system", "RUS"), ("court_code", "901"), ("cause_id", "C1"), ("ingreso_id", "I1")];
    const RESPUESTA: &str = "Entrada 7: respuesta y fecha del tribunal no concuerdan.";

    fn tabla(nombre: &str, columnas: &[&str], filas: &[Vec<(&str, String)>]) -> Tabla {
        let mut w = csv::Writer::from_writer(Vec::new());
        w.write_record(columnas).unwrap();
        for f in filas {
            let m: HashMap<&str, &String> = f.iter().map(|(k, v)| (*k, v)).collect();
            w.write_record(columnas.iter().map(|c| m.get(c).map_or("", |v| v.as_str()))).unwrap();
        }
        Tabla::leer(nombre, &w.into_inner().unwrap(), filas.len()).unwrap()
    }

    fn fila(extra: &[(&'static str, &str)]) -> Vec<(&'static str, String)> {
        ID.iter().chain(extra).map(|(k, v)| (*k, v.to_string())).collect()
    }

    /// Una consulta de bitácora con su alcance, eventos `(autor, texto, origen)` y advertencias (mensajes).
    fn captura(alcance: Value, eventos: &[(&str, &str, &str)], avisos: &[&str]) -> Captura {
        let filtros = json!({"remote_identity": {"source_system": "RUS", "court_code": "901", "cause_id": "C1", "ingreso_id": "I1"},
            "revision_bitacoras": alcance});
        let v1 = alcance["version"] == 1;
        let consulta = vec![
            ("query_id", "q1".to_string()), ("screen", "bitacoras".into()), ("coverage", "COMPLETA".into()),
            ("captured_at", "2026-10-31T10:00:00-03:00".into()), ("filters_json", filtros.to_string()),
        ];
        let registro = fila(&[("query_id", "r"), ("record_id", "R1"), ("identity_status", "VERIFICADA")]);
        let bitacoras: Vec<_> = eventos
            .iter()
            .enumerate()
            .map(|(i, (autor, texto, origen))| {
                let id = if v1 { format!("q1-{}", i + 1) } else { format!("q1-e{i}") };
                fila(&[
                    ("query_id", "q1"), ("event_id", &id), ("event_at", "2026-10-05"), ("time_precision", "DIA"),
                    ("origin", origen), ("origin_verified", "true"), ("author", autor), ("text", texto),
                    ("identity_status", "VERIFICADA"), ("captured_at", "2026-10-31T10:00:00-03:00"),
                ])
            })
            .collect();
        let incidencias: Vec<_> = avisos
            .iter()
            .enumerate()
            .map(|(i, m)| {
                let n = i.to_string();
                vec![("query_id", "q1".to_string()), ("incident_id", n), ("code", "BITACORA_ADVERTENCIA".into()), ("message", m.to_string())]
            })
            .collect();
        let manifiesto = serde_json::from_value(json!({"schema_id": "CSMP_CAPTURE", "schema_version": "1.0.0",
            "capture_id": "c", "originals_authorized": false, "files": []}))
        .unwrap();
        let tablas = HashMap::from([
            ("consultas".to_string(), tabla("consultas", CONSULTAS, &[consulta])),
            ("registros".to_string(), tabla("registros", REGISTROS, &[registro])),
            ("bitacoras".to_string(), tabla("bitacoras", BITACORAS, &bitacoras)),
            ("incidencias".to_string(), tabla("incidencias", INCIDENCIAS, &incidencias)),
        ]);
        Captura { manifiesto, tablas }
    }

    fn v2(avisos: usize) -> Value {
        json!({"version": 2, "desde": "2026-09-01", "hasta": "2026-10-31", "metodo": METODO, "coverage": "COMPLETA",
            "completa": avisos == 0, "captured_at": "2026-10-31T10:00:00-03:00", "warnings": avisos})
    }

    fn clase(c: &Captura) -> Clase {
        let d = |m, d| NaiveDate::from_ymd_opt(2026, m, d).unwrap();
        let registro = c.filas("registros").next().unwrap();
        Revision::al_corte(c, d(10, 31)).clasificar(registro, d(10, 1), d(10, 31)).unwrap().clase
    }

    #[test]
    fn predicados_de_autor_y_advertencia() {
        for valido in ["Usuario Centro", " Ana ", "x"] {
            assert!(autor_centro_valido(valido), "{valido}");
        }
        for marcador in ["", "  ", "-", "--", "---", "—", " - "] {
            assert!(!autor_centro_valido(marcador), "{marcador:?}");
        }
        assert!(!advertencia_material(RESPUESTA));
        assert!(!advertencia_material("Entrada 9: TRIBUNAL_RESPUESTA"));
        assert!(advertencia_material("Nombre visible distinto al listado."));
    }

    #[test]
    fn t12_matriz_v2_centro_con_advertencias() {
        let centro = |autor, texto| (autor, texto, "CENTRO");
        // Sin advertencias: autor y texto ⇒ con observación; sin entradas y cobertura completa ⇒ sin observación.
        assert_eq!(clase(&captura(v2(0), &[centro("Usuario Centro", "Gestión")], &[])), Clase::ConObservacion);
        assert_eq!(clase(&captura(v2(0), &[], &[])), Clase::SinObservacion);
        // Advertencia solo de la respuesta del tribunal: un positivo con autor válido ya no sale «No verificable».
        assert_eq!(clase(&captura(v2(1), &[centro("Usuario Centro", "Gestión")], &[RESPUESTA])), Clase::ConObservacion);
        assert_eq!(clase(&captura(v2(1), &[centro("Usuario Centro", "")], &[RESPUESTA])), Clase::ConObservacion, "autor sin texto");
        // Autor marcador o vacío, o texto sin autor, con advertencia: no acredita.
        assert_eq!(clase(&captura(v2(1), &[centro("---", "")], &[RESPUESTA])), Clase::NoVerificable);
        assert_eq!(clase(&captura(v2(1), &[centro("", "")], &[RESPUESTA])), Clase::NoVerificable);
        assert_eq!(clase(&captura(v2(1), &[centro("", "Gestión")], &[RESPUESTA])), Clase::NoVerificable);
        // La ausencia nunca se concluye con advertencias.
        assert_eq!(clase(&captura(v2(1), &[], &[RESPUESTA])), Clase::NoVerificable);
        // Una advertencia material sigue anulando la acreditación.
        assert_eq!(clase(&captura(v2(1), &[centro("Usuario Centro", "Gestión")], &["Nombre visible distinto."])), Clase::NoVerificable);
        assert_eq!(
            clase(&captura(v2(2), &[centro("Usuario Centro", "Gestión")], &[RESPUESTA, "Otra advertencia."])),
            Clase::NoVerificable
        );
        // Más advertencias declaradas que incidencias clasificables: se trata como material.
        assert_eq!(clase(&captura(v2(2), &[centro("Usuario Centro", "Gestión")], &[RESPUESTA])), Clase::NoVerificable);
        // Sin autor ni texto, una entrada del tribunal no acredita al Centro.
        assert_eq!(clase(&captura(v2(1), &[("Usuario Centro", "Gestión", "TRIBUNAL")], &[RESPUESTA])), Clase::NoVerificable);
    }

    #[test]
    fn t12_matriz_v1_centro_con_advertencias() {
        let v1 = |autor: &str, avisos: &[&str]| {
            json!({"version": 1, "desde": "2026-09-01", "hasta": "2026-10-31", "coverage": "COMPLETA", "completa": true,
                "captured_at": "2026-10-31T10:00:00-03:00", "warnings": avisos,
                "entries": [{"entry_id": "1", "fecha": "2026-10-05", "texto": "Gestión", "origen": "centro", "autor": autor}]})
        };
        let c = |autor, avisos: &[&str], incidencias: &[&str]| clase(&captura(v1(autor, avisos), &[(autor, "Gestión", "CENTRO")], incidencias));
        assert_eq!(c("Usuario Centro", &[], &[]), Clase::ConObservacion);
        assert_eq!(c("Usuario Centro", &[RESPUESTA], &[]), Clase::ConObservacion, "advertencia propia de respuesta");
        assert_eq!(c("Usuario Centro", &[], &[RESPUESTA]), Clase::ConObservacion, "incidencia de respuesta");
        assert_eq!(c("---", &[RESPUESTA], &[]), Clase::NoVerificable, "autor marcador");
        assert_eq!(c("Usuario Centro", &["Nombre visible distinto."], &[]), Clase::NoVerificable);
        assert_eq!(c("Usuario Centro", &[], &["Nombre visible distinto."]), Clase::NoVerificable);
    }
}
