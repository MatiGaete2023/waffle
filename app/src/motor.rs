//! Motor de observaciones: reglas tradicionales de Espera, Cumplimiento e Informes (Laja, Mulchén y Tomé).
//! Reescrito desde la hoja de reglas (MECHANICS.md). No escribe en RUS ni envía nada.

use crate::captura_trabajo::ContextoFila;
use crate::config::Config;
use crate::util::*;
use chrono::{Duration, NaiveDate};
use regex::Regex;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::OnceLock;
pub(crate) use historia::ESPERA_INGRESO_EFECTIVO_SIS;

mod historia;
pub(crate) use historia::{formato_fecha_sis, leer_fecha_sis};
#[cfg(test)]
mod decisiones_obs;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Mode {
    Espera,
    Cumplimiento,
    Informes,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Espera, Mode::Cumplimiento, Mode::Informes];
    pub fn label(self) -> &'static str {
        match self {
            Mode::Espera => "Espera",
            Mode::Cumplimiento => "Cumplimiento",
            Mode::Informes => "Informes",
        }
    }
    pub fn key(self) -> &'static str {
        match self {
            Mode::Espera => "espera",
            Mode::Cumplimiento => "cumplimiento",
            Mode::Informes => "informes",
        }
    }
}

/// Columna lógica → índice de columna del libro.
pub type Cols = HashMap<&'static str, usize>;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Marca {
    pub nivel: u8,
    pub codigo: String,
    pub texto: String,
}

#[derive(Clone, Debug, Default)]
pub struct Resultado {
    pub observacion: String,
    pub eventos: Vec<String>,
    pub marcas: Vec<Marca>,
    pub avisos: Vec<String>,
    /// Programas vigentes que la propuesta afirma con `HISTORIA.OTRO_PROGRAMA`, para consignarlos en Trabajo.
    pub otros_programas: Vec<String>,
    /// Decisión 62: fundamentos de inclusión u omisión que se muestran a pedido, nunca dentro de la observación.
    pub explicaciones: Vec<String>,
    /// Constancia SIS (III-A) agregada al final de la observación, para conservarla al reiterar.
    pub sufijo_sis: Option<String>,
    /// La observación usa el texto R9 del correo al Tribunal: no se reitera.
    pub correo_medidas: bool,
}

/// Datos de toda la nómina que las reglas usan por fila.
#[derive(Clone, Debug, Default)]
pub struct Prepaso {
    /// "MISMO_PROGRAMA" u "OTRO_REGISTRO" por fila.
    pub duplicidad: HashMap<usize, &'static str>,
    /// Informes vencidos acumulados del mismo ingreso: (cantidad, el más antiguo).
    pub acumulado: HashMap<usize, (usize, NaiveDate)>,
    /// Claves (`clave_texto`) de los otros programas que el usuario marcó como consignados, por fila (P1).
    pub consignados: HashMap<usize, Vec<String>>,
    /// El paquete se descargó sin bitácoras: las reglas no concluyen nada de que falten.
    pub sin_bitacoras: bool,
    /// I-B: fecha en que el Tribunal pidió cuenta del informe, indicada expresamente por el revisor, por fila.
    pub peticion_cuenta: HashMap<usize, NaiveDate>,
    /// Filas descargadas con el filtro de medidas por vencer (45 días) o vencidas (R9).
    pub correo_medidas: HashSet<usize>,
}

#[derive(Clone, Debug)]
struct Frag {
    partes: Vec<(String, char)>,
    dato: Option<&'static str>,
}

impl Frag {
    fn texto(&self) -> String {
        self.partes.iter().map(|p| p.0.as_str()).collect::<Vec<_>>().join(" ")
    }
}

fn estructura(key: &str) -> &'static str {
    match key {
        "ESPERA.E05_SOLO_CORREO" | "ESPERA.E05_PROYECTO_Y_CORREO" => "CA",
        "INFORMES.I01_VENCIDO_DCE" | "INFORMES.I01_VENCIDO_GENERAL" | "INFORMES.I02_MARGEN_DCE" | "HISTORIA.C10_ESCRITO" => "CA",
        "INFORMES.I02_POR_VENCER_DCE" | "INFORMES.I02_POR_VENCER_GENERAL" => "A",
        "COMUN.CURADOR" | "CUMPLIMIENTO.C07_SIN_FICHA" | "CUMPLIMIENTO.C07_FICHA_ANTIGUA" | "CUMPLIMIENTO.C08_FICHA_FAE" | "HISTORIA.T5_INSTITUCIONES" => "T",
        "COMUN.MAYORIA_EDAD" => "CT",
        "ESPERA.E07_PROYECCION_FUTURA" | "ESPERA.E07_PROYECCION_MES" | "ESPERA.E07_VENCIDA_SOLO_CORREO"
        | "ESPERA.E07_VENCIDA_PROYECTO_Y_CORREO" => "CCA",
        "INFORMES.I01_REITERA_GENERAL" | "INFORMES.I01_REITERA_DCE" => "CA",
        "REGISTRO.T5_INSTITUCIONES" => "T",
        _ => "C",
    }
}

fn dato(key: &str) -> Option<&'static str> {
    match key {
        "CUMPLIMIENTO.C03_INGRESO_RECIENTE" => Some("ingreso_efectivo"),
        "CUMPLIMIENTO.C04_VENCIDA" | "CUMPLIMIENTO.C05_VENCE_HOY" | "CUMPLIMIENTO.C05_POR_VENCER" | "HISTORIA.MEDIDA_SIN_VIGENCIA" | "HISTORIA.EGRESO_PROYECTADO" => Some("vencimiento"),
        _ => None,
    }
}

fn oraciones(t: &str) -> Vec<String> {
    static R: OnceLock<Regex> = OnceLock::new();
    let r = R.get_or_init(|| Regex::new(r"\.\s+").unwrap());
    let mut out = Vec::new();
    let mut last = 0;
    for m in r.find_iter(t.trim()) {
        out.push(t.trim()[last..m.start() + 1].to_string());
        last = m.end();
    }
    let rest = &t.trim()[last..];
    if !rest.is_empty() {
        out.push(rest.to_string());
    }
    out
}

fn format_map(plantilla: &str, vars: &[(&str, String)]) -> String {
    let mut s = plantilla.to_string();
    for (k, v) in vars {
        s = s.replace(&format!("{{{k}}}"), v);
    }
    s
}

struct Ctx<'a> {
    cfg: &'a Config,
    hoy: NaiveDate,
    eventos: Vec<String>,
    invalidas: BTreeSet<String>,
    marcas: Vec<Marca>,
    avisos: Vec<String>,
    duplicidad: Option<&'static str>,
    acumulado: Option<(usize, NaiveDate)>,
    captura: Option<&'a ContextoFila>,
    consignados: &'a [String],
    otros_programas: Vec<String>,
    sin_bitacoras: bool,
    peticion_cuenta: Option<NaiveDate>,
    explicaciones: Vec<String>,
    sis: Option<String>,
    /// R9: la fila viene de la descarga de medidas por vencer o vencidas.
    correo_medidas: bool,
    correo_usado: bool,
}

impl<'a> Ctx<'a> {
    fn p(&self, k: &str) -> i64 {
        self.cfg.umbral(k)
    }

    fn render(&mut self, key: &str, vars: &[(&str, String)]) -> Option<Frag> {
        self.render_como(key, key, vars)
    }

    /// Reglas OBS del 18-dic-2026 activas.
    fn obs(&self) -> bool {
        self.cfg.obs_dic2026()
    }

    fn explicar(&mut self, t: impl Into<String>) {
        let t = t.into();
        if !self.explicaciones.contains(&t) {
            self.explicaciones.push(t);
        }
    }

    /// Registra el evento `key` (activación, acciones, reiteración) con el texto de `texto` (decisiones del 18-dic).
    fn render_como(&mut self, key: &str, texto: &str, vars: &[(&str, String)]) -> Option<Frag> {
        if self.cfg.desactivadas.contains(key) || self.invalidas.contains(key) {
            return None;
        }
        self.eventos.push(key.to_string());
        let correo = self.correo_medidas.then(|| crate::config::clave_correo(key)).flatten();
        self.correo_usado |= correo.is_some();
        let plantilla = self.cfg.texto(correo.unwrap_or(texto));
        let letras: Vec<char> = estructura(if key == texto { key } else { texto }).chars().collect();
        let partes = if letras.len() == 1 {
            vec![(format_map(&plantilla, vars), letras[0])]
        } else {
            let ors = oraciones(&plantilla);
            if ors.len() != letras.len() {
                vec![(format_map(&plantilla, vars), letras[0])]
            } else {
                ors.iter().zip(letras).map(|(o, l)| (format_map(o, vars), l)).collect()
            }
        };
        Some(Frag { partes, dato: dato(key) })
    }

    fn marcar(&mut self, nivel: u8, codigo: &str, texto: &str) {
        self.marcas.push(Marca { nivel, codigo: codigo.into(), texto: texto.into() });
    }

    fn aviso(&mut self, t: impl Into<String>) {
        self.avisos.push(t.into());
    }
}

fn normalizar_fragmento(t: &str) -> String {
    static D: OnceLock<Regex> = OnceLock::new();
    let s = t.split_whitespace().collect::<Vec<_>>().join(" ");
    if s.is_empty() {
        return s;
    }
    let s = s.trim_end_matches(['.', ' ']).to_string() + ".";
    D.get_or_init(|| Regex::new(r"\.{2,}").unwrap()).replace_all(&s, ".").to_string()
}

/// Ordena por grupo (constancia, acción del Centro, Tribunal, cierre), dice cada dato una vez y no repite oraciones.
fn componer(pfx: &str, frags: &[Frag]) -> String {
    let orden = |g: char| match g {
        'C' => 0,
        'A' => 1,
        'T' => 2,
        _ => 3,
    };
    let mut piezas: Vec<(u8, usize, String)> = Vec::new();
    let mut dichos = BTreeSet::new();
    for f in frags {
        if let Some(d) = f.dato {
            if !dichos.insert(d) {
                continue;
            }
        }
        for (t, g) in &f.partes {
            let n = piezas.len();
            piezas.push((orden(*g), n, t.clone()));
        }
    }
    piezas.sort_by_key(|p| (p.0, p.1));
    let mut vistas = 0;
    let mut textos = Vec::new();
    for (_, _, t) in piezas {
        let t = if let Some(resto) = t.strip_prefix("Se hace presente que ") {
            vistas += 1;
            if vistas > 1 { format!("Asimismo, se hace presente que {resto}") } else { t }
        } else {
            t
        };
        let n = normalizar_fragmento(&t);
        if !n.is_empty() {
            textos.push(n);
        }
    }
    if textos.is_empty() {
        return String::new();
    }
    let texto = textos.join(" ").replace("..", ".");
    let mut vistas_or: Vec<String> = Vec::new();
    for o in oraciones(&texto) {
        if !vistas_or.contains(&o) {
            vistas_or.push(o);
        }
    }
    format!("{pfx}{}", vistas_or.join(" "))
}

fn mayuscula_inicial(t: &str) -> String {
    let mut c = t.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// Decisión 47: constancias de trámites de la misma resolución (tipo, fecha y folio) en una oración.
fn unir_misma_resolucion(piezas: Vec<(u8, usize, String)>, plantilla: &str) -> Vec<(u8, usize, String)> {
    static T: OnceLock<Regex> = OnceLock::new();
    let re = T.get_or_init(|| {
        Regex::new(r"^Se hace presente que en (resolución|escrito|actuación) de fecha (.+?) \(folio ([^)]+)\), consta el trámite «(.+)»\.?$").unwrap()
    });
    let clave = |t: &str| re.captures(t).map(|c| (c[1].to_string(), c[2].to_string(), c[3].to_string(), c[4].to_string()));
    let mut grupos: Vec<((String, String, String), Vec<String>)> = Vec::new();
    for (_, _, t) in &piezas {
        if let Some((tipo, fecha, folio, desc)) = clave(t).filter(|c| c.2 != "s/f") {
            match grupos.iter_mut().find(|(k, _)| *k == (tipo.clone(), fecha.clone(), folio.clone())) {
                Some((_, l)) if !l.contains(&desc) => l.push(desc),
                Some(_) => {}
                None => grupos.push(((tipo, fecha, folio), vec![desc])),
            }
        }
    }
    let mut hechos: Vec<(String, String, String)> = Vec::new();
    let mut salida = Vec::new();
    for (g, n, t) in piezas {
        let Some((tipo, fecha, folio, _)) = clave(&t) else {
            salida.push((g, n, t));
            continue;
        };
        let k = (tipo.clone(), fecha.clone(), folio.clone());
        let Some((_, descs)) = grupos.iter().find(|(x, _)| *x == k).filter(|(_, d)| d.len() >= 2) else {
            salida.push((g, n, t));
            continue;
        };
        if hechos.contains(&k) {
            continue;
        }
        hechos.push(k);
        let lista = crate::util::lista_y(&descs.iter().map(|d| format!("«{d}»")).collect::<Vec<_>>());
        let texto = format_map(plantilla, &[("FECHA", fecha), ("FOLIO", folio), ("LISTA", lista)])
            .replacen("En resolución de fecha", &format!("En {tipo} de fecha"), 1);
        salida.push((g, n, texto));
    }
    salida
}

/// `componer` con las decisiones del 18-dic-2026: «Se hace presente que» una sola vez (45), sin «Asimismo» (46),
/// trámites de una misma resolución en una oración (47) y la constancia SIS una vez al final (III-A).
fn componer_registro(pfx: &str, frags: &[Frag], misma_resolucion: &str, sis: Option<&str>) -> String {
    let orden = |g: char| match g {
        'C' => 0,
        'A' => 1,
        'T' => 2,
        _ => 3,
    };
    let mut piezas: Vec<(u8, usize, String)> = Vec::new();
    let mut dichos = BTreeSet::new();
    for f in frags {
        if let Some(d) = f.dato {
            if !dichos.insert(d) {
                continue;
            }
        }
        for (t, g) in &f.partes {
            let n = piezas.len();
            piezas.push((orden(*g), n, t.clone()));
        }
    }
    piezas.sort_by_key(|p| (p.0, p.1));
    let piezas = unir_misma_resolucion(piezas, misma_resolucion);
    let mut vista = false;
    let mut textos = Vec::new();
    for (_, _, t) in piezas {
        let resto = t.strip_prefix("Asimismo, se hace presente que ").or_else(|| t.strip_prefix("Se hace presente que "));
        let t = match resto {
            Some(r) if vista => mayuscula_inicial(r),
            Some(_) => {
                vista = true;
                t
            }
            None => t,
        };
        let n = normalizar_fragmento(&t);
        if !n.is_empty() {
            textos.push(n);
        }
    }
    if textos.is_empty() {
        return String::new();
    }
    let texto = textos.join(" ").replace("..", ".");
    let mut vistas_or: Vec<String> = Vec::new();
    for o in oraciones(&texto) {
        if !vistas_or.contains(&o) {
            vistas_or.push(o);
        }
    }
    let mut cuerpo = vistas_or.join(" ");
    if let Some(s) = sis.map(str::trim).filter(|s| !s.is_empty()) {
        if !cuerpo.contains(s) {
            cuerpo = format!("{cuerpo} {s}");
        }
    }
    format!("{pfx}{cuerpo}")
}

/// Cierra la observación con el compositor que corresponda a la configuración.
fn cerrar(ctx: &Ctx, pfx: &str, frags: &[Frag]) -> String {
    if ctx.obs() {
        componer_registro(pfx, frags, &ctx.cfg.texto("REGISTRO.TRAMITES_MISMA_RESOLUCION"), ctx.sis.as_deref())
    } else {
        componer(pfx, frags)
    }
}

/// Decisión 61: texto con variables completadas con datos ficticios, para la vista previa de Ajustes.
pub fn vista_previa_ficticia(plantilla: &str) -> String {
    const EJEMPLO: [(&str, &str); 31] = [
        ("PNOMBRE", "Ana"), ("PROGRAMA", "PRM Ejemplo"), ("OTRO_PROGRAMA", "AFT Ejemplo"),
        ("PROGRAMAS", "al programa AFT Ejemplo desde el 12 de octubre de 2026"), ("FECHA", "10 de diciembre de 2026"),
        ("FOLIO", "125"), ("DESC", "Designa abogado"), ("EGRESO", "10 de junio de 2027"),
        ("FECHA_VENCIMIENTO", "15 de marzo de 2027"), ("FECHA_EGRESO_PROYECTADO", "10 de junio de 2027"),
        ("FECHA_MAYORIA", "15 de enero de 2027"), ("FECHA_OIDO", "3 de diciembre de 2026"),
        ("FECHA_AUDIENCIA", "20 de enero de 2027"), ("FECHAS_AUDIENCIA", "el 20 y el 27 de enero de 2027"),
        ("FECHA_RESOLUCION", "1 de diciembre de 2026"), ("FECHA_INGRESO", "15 de diciembre de 2026"),
        ("FECHA_FICHA_INDIVIDUAL", "2 de marzo de 2026"), ("FECHA_OBSERVACION_ANTERIOR", "6 de octubre de 2026"),
        ("FECHA_ANTERIOR", "6 de octubre de 2026"), ("MATERIA", "No registra curador ad litem en RUS"),
        ("N", "2"), ("MES_PROYECTADO", "marzo de 2027"), ("FECHA_CORTE", "18 de diciembre de 2026"),
        ("FECHA_PETICION", "10 de noviembre de 2026"), ("DIAS", "30"), ("INFORME", "Informe de avance"),
        ("CIERRE", "se dejó sin efecto"), ("FECHA_CIERRE", "8 de diciembre de 2026"), ("FOLIO_CIERRE", "131"),
        ("LISTA", "«Designa abogado» y «Derecho a ser oído»"), ("FECHA_LIMITE", "25 de diciembre de 2026"),
    ];
    format_map(plantilla, &EJEMPLO.iter().map(|(k, v)| (*k, v.to_string())).collect::<Vec<_>>())
}

/// Decisión 62: fundamento breve de una regla aplicada (se muestra a pedido, fuera de la observación).
pub fn fundamento(evento: &str) -> String {
    let d = match evento {
        e if e.starts_with("ESPERA.E07_PROYECCION_FUTURA") => "Proyección futura vigente del programa: solo correo al programa; sin proyecto de petición de cuenta (decisión 1).",
        e if e.starts_with("ESPERA.E07_PROYECCION_MES") => "Mes proyectado en curso: se mantiene la proyección y solo se consulta el ingreso efectivo (decisión 2).",
        e if e.starts_with("ESPERA.E07_VENCIDA") || e == "ESPERA.E07_PROYECCION_VENCIDA" => "Mes proyectado ya transcurrido y RUS mantiene la espera: rigen las gestiones ordinarias del tribunal (decisión 3).",
        "REGISTRO.SIS_INGRESO_EFECTIVO" => "«Fecha Ingreso» de «Ingreso Histórico Protección» (SIS) para la misma intervención que RUS mantiene en espera (decisiones 6 y 7, III-A).",
        "REGISTRO.PRORROGA" => "Trámite «Prorroga» acreditado en la historia; el término es el egreso proyectado de RUS, que el revisor debe verificar (decisión 8, II-B).",
        "HISTORIA.OTRO_PROGRAMA" => "Ingreso efectivo vigente en SIS a otro programa no consignado por el Centro (decisiones 21 a 23 y 28).",
        "HISTORIA.T5_INSTITUCIONES" => "RUS registra varias instituciones como curador ad litem (decisiones 19 y 20).",
        "HISTORIA.REITERA" => "Materia persistente ya observada: se reitera con la fecha de la primera observación (decisiones 18, 20 y 30).",
        "HISTORIA.P_FINALIZADA" => "Causa finalizada sin egreso de servicio: prioridad y proyecto de nomenclatura (decisiones 42 y 43).",
        e if e.starts_with("REGISTRO.I01_PENDIENTE") => "Informe vencido con escrito pendiente atribuible: no se pide cuenta del mismo informe (decisiones 13 y 14).",
        "REGISTRO.I01_CUENTA_EN_PLAZO" => "El revisor indicó la fecha de petición de cuenta y el plazo sigue en curso (decisión 16, I-B).",
        e if e.starts_with("INFORMES.I01_REITERA") => "Cumplido el plazo desde la petición de cuenta indicada por el revisor: se reitera la gestión (decisión 16, I-B).",
        e if e.starts_with("HISTORIA.R11") => "Último ciclo de búsqueda con sus actuaciones nuevas (decisiones 25 y 26).",
        "COMUN.REITERA_OBSERVACION" => "La observación propuesta repetía la anterior: se reitera íntegramente (decisión 50).",
        _ => "",
    };
    if d.is_empty() { format!("{evento}: regla aplicada según su texto configurado.") } else { format!("{evento}: {d}") }
}

/// E-04 declara «no requiere gestión del Tribunal»: sobra si la observación trae una acción del Centro o del Tribunal.
fn sin_parentesis_admin(frags: Vec<Frag>) -> Vec<Frag> {
    static R: OnceLock<Regex> = OnceLock::new();
    let r = R.get_or_init(|| Regex::new(r"\s*\(Observación administrativa[^)]*\)\.?").unwrap());
    let con_gestion = frags.iter().any(|f| f.partes.iter().any(|p| p.1 == 'A' || p.1 == 'T'));
    if !con_gestion {
        return frags;
    }
    frags
        .into_iter()
        .map(|mut f| {
            if f.partes.len() == 1 && r.is_match(&f.partes[0].0) {
                f.partes[0].0 = r.replace_all(&f.partes[0].0, "").trim().to_string();
            }
            f
        })
        .collect()
}

/// Acceso a las celdas de una fila por columna lógica.
pub struct Fila<'a> {
    pub values: &'a [Cell],
    pub cols: &'a Cols,
}

impl<'a> Fila<'a> {
    pub fn has(&self, k: &str) -> bool {
        self.cols.contains_key(k)
    }
    pub fn cell(&self, k: &str) -> &Cell {
        static EMPTY: Cell = Cell::Empty;
        self.cols.get(k).and_then(|i| self.values.get(*i)).unwrap_or(&EMPTY)
    }
    pub fn text(&self, k: &str) -> String {
        self.cell(k).display().trim().to_string()
    }
    pub fn date(&self, k: &str) -> Option<NaiveDate> {
        if self.has(k) { get_date(self.cell(k)) } else { None }
    }
    pub fn int(&self, k: &str) -> Option<i64> {
        if self.has(k) { get_int(self.cell(k)) } else { None }
    }
}

fn audiencia(ctx: &mut Ctx, f: &Fila) -> Option<Frag> {
    if !f.has("prox_aud") {
        return None;
    }
    let (fechas, ilegibles) = fechas_varias(f.cell("prox_aud"));
    if ilegibles > 0 {
        ctx.aviso("próxima audiencia con fecha ilegible (G-05)");
    }
    let mut futuras: Vec<NaiveDate> = fechas.into_iter().filter(|d| *d >= ctx.hoy).collect();
    futuras.sort();
    futuras.dedup();
    if futuras.len() == 1 {
        return ctx.render("COMUN.PROX_AUDIENCIA", &[("FECHA_AUDIENCIA", fecha_es(futuras[0]))]);
    }
    if !futuras.is_empty() && !ctx.cfg.desactivadas.contains("COMUN.PROX_AUDIENCIA") {
        return ctx.render("COMUN.PROX_AUDIENCIAS", &[("FECHAS_AUDIENCIA", lista_fechas_es(&futuras))]);
    }
    None
}

/// `_oido(...) or _oido_historia(...)`: sin fecha de oído en RUS se consulta la historia.
fn oido(ctx: &mut Ctx, f: &Fila) -> Vec<Frag> {
    if let Some(fo) = f.date("oido") {
        let d = (ctx.hoy - fo).num_days();
        if 0 <= d && d <= ctx.p("oido") && ctx.sin_bitacoras {
            ctx.marcar(
                2,
                "SIN_DATO_BITACORA",
                &format!("Sin dato de bitácora: no se verificó si el oído del {} ya está consignado", fecha_es(fo)),
            );
            return vec![];
        }
        if 0 <= d && d <= ctx.p("oido") && !historia::oido_en_bitacora(ctx, fo) {
            return ctx.render("COMUN.OIDO", &[("FECHA_OIDO", fecha_es(fo))]).into_iter().collect();
        }
        return vec![];
    }
    historia::derecho_oido(ctx).into_iter().collect()
}

fn curador(ctx: &mut Ctx, f: &Fila) -> Vec<Frag> {
    if !f.has("curador") {
        return vec![];
    }
    let celda = f.text("curador");
    if !tiene_curador_real(&celda) {
        // Designación dejada sin efecto (causa de un registro): no hay a quién asociar; se dice sin sugerencia.
        if historia::curador_sin_efecto(ctx, true) && !ctx.cfg.desactivadas.contains("COMUN.CURADOR") {
            return ctx.render("COMUN.CURADOR_SIN_DESIGNACION", &[]).into_iter().collect();
        }
        if let Some(frag) = historia::reitera(ctx, historia::Materia::Curador) {
            return vec![frag];
        }
        return ctx.render("COMUN.CURADOR", &[]).into_iter().collect();
    }
    let n = instituciones(&celda);
    if n >= 2 {
        ctx.marcar(1, "T5_INSTITUCIONES", "Curador con varias instituciones en RUS");
        let pn = primer_nombre(&f.text("nombre"));
        let vars = [("N", n.to_string()), ("PNOMBRE", pn)];
        if ctx.obs() {
            // Decisiones 19 y 20: fórmula nueva; si la situación persiste, se reitera con la fecha original.
            if ctx.cfg.desactivadas.contains("HISTORIA.T5_INSTITUCIONES") {
                return vec![];
            }
            let materia = format_map(&ctx.cfg.texto("REGISTRO.MATERIA_INSTITUCIONES"), &vars);
            if let Some(frag) = historia::reitera_texto(ctx, "HISTORIA.T5_INSTITUCIONES", "instituciones distintas como curadores", materia) {
                return vec![frag];
            }
            return ctx.render_como("HISTORIA.T5_INSTITUCIONES", "REGISTRO.T5_INSTITUCIONES", &vars).into_iter().collect();
        }
        return ctx.render("HISTORIA.T5_INSTITUCIONES", &vars).into_iter().collect();
    }
    vec![]
}

fn marcar_duplicidad(ctx: &mut Ctx) {
    if ctx.duplicidad == Some("MISMO_PROGRAMA") {
        ctx.marcar(1, "R6_DUPLICIDAD", "Más de un ingreso del mismo NNA al mismo programa");
    }
}

fn espera(ctx: &mut Ctx, f: &Fila, trib: &str) -> String {
    let programa = f.text("programa");
    let nombre = f.text("nombre");
    let pfx = prefijo_observacion(&nombre, &programa);
    let pn = primer_nombre(&nombre);
    let prog = if ctx.cfg.redaccion_registro { titulo_programa_registro(&programa) } else { titulo_programa(&programa) };
    if es_derivacion_sin_seguimiento(&programa) {
        let fr: Vec<Frag> = ctx.render("COMUN.NO_SEGUIMIENTO", &[("PROGRAMA", prog)]).into_iter().collect();
        return cerrar(ctx, &pfx, &fr);
    }
    if ctx.obs() {
        historia::constancia_sis(ctx, &programa);
    }
    let mut frags: Vec<Frag> = Vec::new();
    let nac = f.date("nacimiento");
    if let Some(fnac) = nac {
        if edad(fnac, ctx.hoy) >= 18 {
            frags.extend(ctx.render("COMUN.MAYORIA_EDAD", &[("PNOMBRE", pn.clone()), ("FECHA_MAYORIA", fecha_es(fecha_mayoria(fnac)))]));
            ctx.marcar(3, "REVISAR_MAYORIA", "Mayoría de edad");
            return cerrar(ctx, &pfx, &frags);
        }
    }
    if let Some(finalizada) = historia::causa_finalizada(ctx, &f.text("rit")) {
        return cerrar(ctx, &pfx, &[finalizada]);
    }
    // Decisión del usuario (18-dic-2026): la decisión 7 y III-A prevalecen sobre MOT-01. Con las reglas OBS, el ingreso efectivo
    // en SIS solo agrega su constancia al final y no cambia la gestión base de Espera.
    if ctx.obs() {
        if ctx.sis.is_some() {
            ctx.explicar("SIS registra ingreso efectivo: se conserva la gestión de Espera y se agrega la constancia al final (decisión 7, III-A); no se propone el proyecto de nomenclatura de MOT-01.");
        }
    } else if let Some(texto) = historia::ingreso_efectivo_sis(ctx, programa.trim()) {
        marcar_duplicidad(ctx);
        return format!("{pfx}{texto}");
    }
    if let Some(fnac) = nac {
        let dm = (fecha_mayoria(fnac) - ctx.hoy).num_days();
        if 1 <= dm && dm <= ctx.p("mayoria") {
            frags.extend(ctx.render("COMUN.PROXIMA_MAYORIA", &[("PNOMBRE", pn.clone()), ("FECHA_MAYORIA", fecha_es(fecha_mayoria(fnac)))]));
        }
    }
    let mut principal = false;
    marcar_duplicidad(ctx);
    let espera = f.int("espera");
    historia::advertir_ingreso_efectivo(ctx, espera);
    historia::marcas_sin_efecto(ctx);
    // Proyección de ingreso informada por el programa (11-nov-2026): se copia la oración de la última observación
    // mientras el mes proyectado no llegue; no se repiten correo ni proyecto.
    let mut proyeccion = false;
    let dce = es_dce(&programa);
    // Decisiones 1 a 4 (18-dic-2026): la proyección se clasifica respecto del mes del corte; DCE conserva su
    // tratamiento ordinario.
    let mut proyeccion_vencida: Option<String> = None;
    if ctx.obs() {
        match historia::proyeccion_registro(ctx).filter(|_| !dce) {
            Some((estado, mes)) if estado != std::cmp::Ordering::Less => {
                let key = if estado == std::cmp::Ordering::Greater { "ESPERA.E07_PROYECCION_FUTURA" } else { "ESPERA.E07_PROYECCION_MES" };
                if let Some(frag) = ctx.render(key, &[("MES_PROYECTADO", mes)]) {
                    frags.push(frag);
                    principal = true;
                    proyeccion = true;
                    ctx.explicar("Proyección de ingreso vigente: se omiten el proyecto de petición de cuenta del ingreso y la resolución reciente (decisiones 1 y 2).");
                }
            }
            Some((_, mes)) => proyeccion_vencida = Some(mes),
            None => {}
        }
        if dce && historia::proyeccion_registro(ctx).is_some() {
            ctx.explicar("Derivación DCE: la proyección de ingreso no altera su tratamiento ordinario (decisión 4).");
        }
    } else if let Some(oracion) = historia::proyeccion_ingreso(ctx) {
        if let Some(frag) = ctx.render("ESPERA.E07_PROYECCION", &[("PROYECCION", oracion)]) {
            frags.push(frag);
            principal = true;
            proyeccion = true;
        }
    }
    let mut resolucion_reciente = false;
    if let Some(fres) = f.date("resolucion").filter(|_| !proyeccion) {
        let d = (ctx.hoy - fres).num_days();
        if 0 <= d && d < ctx.p("resolucion_reciente") {
            frags.extend(historia::resolucion(ctx, &prog, fres));
            resolucion_reciente = true;
            principal = true;
        }
    }
    if f.has("espera") && espera.map_or(true, |e| e < 0) {
        ctx.aviso("tiempo de espera ausente o inválido (G-05)");
    }
    let umbral = if dce {
        ctx.p("espera_dce")
    } else if ["LAJA", "MULCHEN", "TOME"].contains(&trib) {
        ctx.p(&format!("espera_{}", trib.to_lowercase()))
    } else {
        30
    };
    if let Some(e) = espera.filter(|_| !proyeccion) {
        if e >= umbral {
            let key = if dce {
                Some("ESPERA.E05_SOLO_CORREO")
            } else if trib == "LAJA" || trib == "MULCHEN" {
                Some("ESPERA.E05_PROYECTO_Y_CORREO")
            } else if trib == "TOME" {
                Some(if e >= ctx.p("proyecto_tome") { "ESPERA.E05_PROYECTO_Y_CORREO" } else { "ESPERA.E05_SOLO_CORREO" })
            } else {
                ctx.aviso("tribunal no reconocido — regla omitida (G-06)");
                None
            };
            if let Some(k) = key {
                if let Some(mes) = &proyeccion_vencida {
                    let k = if k == "ESPERA.E05_SOLO_CORREO" { "ESPERA.E07_VENCIDA_SOLO_CORREO" } else { "ESPERA.E07_VENCIDA_PROYECTO_Y_CORREO" };
                    let vars = [("MES_PROYECTADO", mes.clone()), ("FECHA_CORTE", fecha_es(ctx.hoy))];
                    frags.extend(ctx.render(k, &vars));
                    proyeccion_vencida = None;
                } else {
                    frags.extend(ctx.render(k, &[]));
                }
                principal = true;
            }
        }
    }
    if let Some(mes) = proyeccion_vencida {
        let vars = [("MES_PROYECTADO", mes), ("FECHA_CORTE", fecha_es(ctx.hoy))];
        if let Some(frag) = ctx.render("ESPERA.E07_PROYECCION_VENCIDA", &vars) {
            frags.push(frag);
            principal = true;
        }
    }
    if !principal {
        frags.extend(ctx.render("ESPERA.E06_SIN_RESOLUCION", &[("PROGRAMA", prog.clone())]));
    }
    if !resolucion_reciente {
        frags.extend(historia::servicio_ingreso(ctx, &prog));
    }
    frags.extend(historia::busqueda_historia(ctx));
    frags.extend(historia::continuidad(ctx));
    let rus_sin_curador = f.has("curador") && !tiene_curador_real(&f.text("curador"));
    frags.extend(historia::curador_designaciones(ctx, rus_sin_curador));
    frags.extend(oido(ctx, f));
    frags.extend(audiencia(ctx, f));
    frags.extend(curador(ctx, f));
    frags.extend(historia::otro_programa(ctx, &programa, &pn, &nombre));
    cerrar(ctx, &pfx, &sin_parentesis_admin(frags))
}

const RESIDENCIAS: [&str; 5] = ["rta", "rtt", "res", "rfa", "rva"];

fn cumplimiento(ctx: &mut Ctx, f: &Fila, fecha_hoja2: Option<NaiveDate>) -> String {
    let hoy = ctx.hoy;
    let programa = f.text("programa");
    let nombre = f.text("nombre");
    let pfx = prefijo_observacion(&nombre, &programa);
    let pn = primer_nombre(&nombre);
    let prog = if ctx.cfg.redaccion_registro { titulo_programa_registro(&programa) } else { titulo_programa(&programa) };
    let fegr = f.date("egreso_proy");
    let dpe = f.int("dias_egresar");
    let dc = f.int("dias_cumpl");
    let negativos = dpe.is_some_and(|d| d < 0) || dc.is_some_and(|d| d < 0);
    let vencida = fegr.is_some() && negativos;
    let vence_txt = fegr.map(fecha_es).unwrap_or_default();
    let medida = ctx.p("medida");
    if es_derivacion_sin_seguimiento(&programa) {
        let mut fr: Vec<Frag> = ctx.render("COMUN.NO_SEGUIMIENTO", &[("PROGRAMA", prog)]).into_iter().collect();
        if vencida {
            fr.extend(ctx.render("HISTORIA.MEDIDA_SIN_VIGENCIA", &[("FECHA_EGRESO_PROYECTADO", vence_txt)]));
        }
        return cerrar(ctx, &pfx, &fr);
    }
    let c05 = fegr.is_some() && dpe.is_some_and(|d| 0 <= d && d <= medida) && !vencida;
    let c05_key = if dpe == Some(0) { "CUMPLIMIENTO.C05_VENCE_HOY" } else { "CUMPLIMIENTO.C05_POR_VENCER" };
    let nac = f.date("nacimiento");
    if let Some(fnac) = nac {
        if edad(fnac, hoy) >= 18 {
            ctx.marcar(3, "REVISAR_MAYORIA", "Mayoría de edad");
            let mut fr: Vec<Frag> = ctx
                .render("COMUN.MAYORIA_EDAD", &[("PNOMBRE", pn.clone()), ("FECHA_MAYORIA", fecha_es(fecha_mayoria(fnac)))])
                .into_iter()
                .collect();
            if vencida && !ctx.invalidas.contains("CUMPLIMIENTO.C04_VENCIDA") {
                fr.extend(ctx.render("CUMPLIMIENTO.C04_VENCIDA", &[("FECHA_EGRESO_PROYECTADO", vence_txt.clone())]));
            } else if c05 {
                fr.extend(ctx.render(c05_key, &[("FECHA_EGRESO_PROYECTADO", vence_txt.clone())]));
            }
            return cerrar(ctx, &pfx, &fr);
        }
    }
    if let Some(finalizada) = historia::causa_finalizada(ctx, &f.text("rit")) {
        return cerrar(ctx, &pfx, &[finalizada]);
    }
    marcar_duplicidad(ctx);
    historia::marcas_sin_efecto(ctx);
    let mut frags: Vec<Frag> = Vec::new();
    let mut principal = false;
    let mut c03 = false;
    if let Some(fnac) = nac {
        let dm = (fecha_mayoria(fnac) - hoy).num_days();
        let proxima = 1 <= dm && dm <= ctx.p("mayoria");
        if proxima {
            frags.extend(ctx.render("COMUN.PROXIMA_MAYORIA", &[("PNOMBRE", pn.clone()), ("FECHA_MAYORIA", fecha_es(fecha_mayoria(fnac)))]));
        }
        if let Some(e) = fegr {
            let may = fecha_mayoria(fnac);
            if e > may && proxima && ctx.obs() {
                // Decisión 36: una sola frase con la fecha de mayoría de edad.
                if let Some(i) = frags.iter().rposition(|f| f.texto().contains(&fecha_es(may))) {
                    frags.remove(i);
                    ctx.eventos.retain(|e| e != "COMUN.PROXIMA_MAYORIA");
                }
                frags.extend(ctx.render_como(
                    "COMUN.PROXIMA_MAYORIA",
                    "REGISTRO.PROXIMA_MAYORIA_EGRESO",
                    &[("PNOMBRE", pn.clone()), ("FECHA_MAYORIA", fecha_es(may))],
                ));
            } else if e > may {
                if proxima {
                    frags.extend(ctx.render("HISTORIA.EGRESO_POSTERIOR_MAYORIA", &[]));
                } else {
                    frags.extend(ctx.render("HISTORIA.EGRESO_POSTERIOR_MAYORIA_FECHA", &[("FECHA_MAYORIA", fecha_es(may))]));
                }
            }
        }
    }
    if f.has("dias_cumpl") && dc.is_none() {
        ctx.aviso("días de cumplimiento ausentes o inválidos (G-05)");
    }
    let fing = f.date("ingreso");
    if dc.is_some_and(|d| 0 <= d && d <= ctx.p("ingreso_reciente")) {
        if let Some(fi) = fing {
            frags.extend(ctx.render("CUMPLIMIENTO.C03_INGRESO_RECIENTE", &[("PROGRAMA", prog.clone()), ("FECHA_INGRESO", fecha_es(fi))]));
            principal = true;
            c03 = true;
            if fegr.is_some() && !(vencida || c05) {
                frags.extend(ctx.render("HISTORIA.EGRESO_PROYECTADO", &[("FECHA_EGRESO_PROYECTADO", vence_txt.clone())]));
            }
        } else {
            ctx.aviso("sin fecha de ingreso — regla omitida (G-05)");
        }
    }
    if f.has("dias_egresar") && dpe.is_none() {
        ctx.aviso("días para egresar ausentes o inválidos (G-05)");
    }
    if vencida {
        frags.extend(ctx.render("CUMPLIMIENTO.C04_VENCIDA", &[("FECHA_EGRESO_PROYECTADO", vence_txt.clone())]));
        principal = true;
    } else if negativos && fegr.is_none() {
        ctx.aviso("sin egreso proyectado (G-05)");
    }
    if c05 {
        frags.extend(ctx.render(c05_key, &[("FECHA_EGRESO_PROYECTADO", vence_txt.clone())]));
        principal = true;
    }
    let antes_del_egreso = c05 && fecha_hoja2.zip(fegr).is_some_and(|(h, e)| h <= e);
    if let Some(h2) = fecha_hoja2 {
        if (!vencida && !c05) || c03 || antes_del_egreso {
            let frag = ctx.render("CUMPLIMIENTO.C10_HOJA2", &[("PROGRAMA", prog.clone()), ("FECHA_VENCIMIENTO", fecha_es(h2))]);
            // R1 (20-nov-2026): con la medida por vencer, el registro omite la oración del próximo informe; la regla
            // sigue activa para preparar el correo al programa.
            if !(ctx.cfg.redaccion_registro && c05 && c05_key == "CUMPLIMIENTO.C05_POR_VENCER") {
                frags.extend(frag);
                principal = true;
            }
        }
    }
    // El egreso se dice una sola vez (decisión x): lo dice la frase de la medida o la de ingreso reciente.
    let egreso_dicho = vencida || c05 || (c03 && fegr.is_some());
    let vencida_valida = vencida && !ctx.invalidas.contains("CUMPLIMIENTO.C04_VENCIDA");
    let egreso_visible = fegr.is_some_and(|e| frags.iter().any(|f| f.texto().contains(&fecha_es(e))));
    frags.extend(historia::prorroga(ctx, fegr, vencida_valida, c05, egreso_dicho, egreso_visible));
    frags.extend(historia::solicitud_dce(ctx, &programa, vencida_valida));
    let evidencia = Default::default();
    frags.extend(historia::escrito_sin_ingreso(ctx, &programa, None, &evidencia));
    if historia::informe_pendiente(ctx, &programa, None, &evidencia) {
        frags.extend(ctx.render("HISTORIA.INFORME_AVANCE_PENDIENTE", &[]));
    }
    frags.extend(historia::otro_programa(ctx, &programa, &pn, &nombre));
    frags.extend(historia::busqueda_historia(ctx));
    frags.extend(historia::continuidad(ctx));
    let rus_sin_curador = f.has("curador") && !tiene_curador_real(&f.text("curador"));
    frags.extend(historia::curador_designaciones(ctx, rus_sin_curador));
    frags.extend(oido(ctx, f));
    frags.extend(audiencia(ctx, f));
    frags.extend(curador(ctx, f));
    let pnrm = normalizar(&programa);
    if RESIDENCIAS.iter().any(|r| pnrm.starts_with(r)) && f.has("ficha_ind") {
        match f.date("ficha_ind") {
            None => {
                let reiterada = historia::reitera(ctx, historia::Materia::SinFicha);
                frags.extend(reiterada.or_else(|| ctx.render("CUMPLIMIENTO.C07_SIN_FICHA", &[])));
            }
            Some(fi) => {
                let dd = (hoy - fi).num_days();
                let vars = [("FECHA_FICHA_INDIVIDUAL", fecha_es(fi))];
                if dd > ctx.p("ficha_antigua") {
                    // Decisión 30: la misma ficha desactualizada ya observada se reitera solo en su materia.
                    let reiterada = if ctx.obs() && !ctx.cfg.desactivadas.contains("CUMPLIMIENTO.C07_FICHA_ANTIGUA") {
                        let materia = format_map(&ctx.cfg.texto("REGISTRO.MATERIA_FICHA_ANTIGUA"), &vars);
                        let patron = format!("ficha individual actualizada por ultima vez el {}", crate::captura_trabajo::clave_texto(&fecha_es(fi)));
                        historia::reitera_texto(ctx, "CUMPLIMIENTO.C07_FICHA_ANTIGUA", &patron, materia)
                    } else {
                        None
                    };
                    frags.extend(reiterada.or_else(|| ctx.render("CUMPLIMIENTO.C07_FICHA_ANTIGUA", &vars)));
                } else if 0 <= dd && dd <= ctx.p("ficha_reciente") {
                    // Decisión 31: la actualización reciente se informa solo si antes se observó su falta.
                    if !ctx.obs() || historia::ficha_observada(ctx, fi) {
                        frags.extend(ctx.render("CUMPLIMIENTO.C07_FICHA_RECIENTE", &vars));
                    } else {
                        ctx.explicar("Ficha individual actualizada recientemente: se omite porque el Centro no observó antes su falta de actualización o confección (decisión 31).");
                    }
                }
            }
        }
    }
    if contiene_token(&programa, &["fae", "fas"]) {
        if !f.has("ficha_fae") {
            ctx.aviso("ficha FAE no evaluable: sin columna disponible (G-05)");
        } else if let Some(fi) = fing {
            if (hoy - fi).num_days() > ctx.p("ficha_fae") && f.date("ficha_fae").is_none() {
                let reiterada = historia::reitera(ctx, historia::Materia::SinFae);
                frags.extend(reiterada.or_else(|| ctx.render("CUMPLIMIENTO.C08_FICHA_FAE", &[("PNOMBRE", pn.clone())])));
            }
        }
    }
    if !principal && frags.is_empty() {
        let fr: Vec<Frag> = ctx.render("CUMPLIMIENTO.C09_SIN_OBSERVACIONES", &[]).into_iter().collect();
        return cerrar(ctx, &pfx, &fr);
    }
    // `solo_historia`: todo lo emitido en la fila proviene de reglas de historia.
    if !principal && !ctx.eventos.is_empty() && ctx.eventos.iter().all(|e| e.starts_with("HISTORIA.")) {
        if let Some(base) = ctx.render("HISTORIA.MEDIDA_REVISADA", &[]) {
            frags.insert(0, base);
        }
    }
    cerrar(ctx, &pfx, &frags)
}

/// contexto_excel.py::VENTANA_INFORME_AUDIENCIA (ev_78c4c6e4).
pub const VENTANA_INFORME_AUDIENCIA: i64 = 30;
/// reglas_informes.py::MARGEN_DCE (ev_097a02df).
pub const MARGEN_DCE: i64 = 10;
/// work.py::VENTANA_POR_VENCER_DIAS (ev_5960f6f7).
pub const VENTANA_POR_VENCER_DIAS: i64 = 60;

fn informes(ctx: &mut Ctx, f: &Fila) -> String {
    let programa = f.text("programa");
    let nombre = f.text("nombre");
    let pfx = prefijo_observacion(&nombre, &programa);
    let prog = if ctx.cfg.redaccion_registro { titulo_programa_registro(&programa) } else { titulo_programa(&programa) };
    if es_derivacion_sin_seguimiento(&programa) {
        let fr: Vec<Frag> = ctx.render("COMUN.NO_SEGUIMIENTO", &[("PROGRAMA", prog)]).into_iter().collect();
        return cerrar(ctx, &pfx, &fr);
    }
    let Some(fv) = f.date("vencimiento") else {
        ctx.aviso("sin fecha de vencimiento (G-05)");
        return String::new();
    };
    let dias = (fv - ctx.hoy).num_days();
    if dias >= 0 && dias > ctx.p("informe") {
        return String::new();
    }
    if let Some(finalizada) = historia::causa_finalizada(ctx, &f.text("rit")) {
        return cerrar(ctx, &pfx, &[finalizada]);
    }
    let dce = es_dce(&programa);
    let vencido = dias < 0;
    let margen = dce && -MARGEN_DCE <= dias && vencido;
    let evidencia = ctx.captura.map(|c| c.evidencia_informe(fv)).unwrap_or_default();
    let mut frags = Vec::new();
    if vencido && historia::informe_pendiente(ctx, &programa, Some(fv), &evidencia) {
        ctx.marcar(2, "I01_ESCRITO_PENDIENTE", "Informe vencido en RUS con escrito de informe pendiente de resolver: no se pide cuenta");
        if ctx.obs() {
            // Decisiones 13 y 14: vencimiento de RUS y bandeja; sin correo ni proyecto que pidan cuenta del mismo informe.
            let k = if dce { "REGISTRO.I01_PENDIENTE_DCE" } else { "REGISTRO.I01_PENDIENTE_GENERAL" };
            frags.extend(ctx.render(k, &[("FECHA_VENCIMIENTO", fecha_es(fv))]));
            ctx.explicar("Informe vencido con escrito pendiente atribuible al mismo informe: se omiten el correo y el proyecto que piden cuenta de ese informe (decisión 14).");
        }
        frags.extend(ctx.render("HISTORIA.INFORME_AVANCE_PENDIENTE", &[]));
    } else {
        let desde = vencido.then_some(fv);
        let atribuible = historia::informe_atribuible(ctx);
        let ingreso = historia::informe_historia(ctx, desde, &prog, &evidencia);
        let escrito = if atribuible || evidencia.escrito.is_some() {
            historia::escrito_sin_ingreso(ctx, &programa, desde, &evidencia)
        } else {
            None
        };
        let con_historia = ingreso.is_some() || escrito.is_some();
        let atribuida = atribuible || evidencia.resolucion.is_some() || evidencia.escrito.is_some();
        if vencido && !atribuida && ingreso.is_some() {
            ctx.marcar(2, "INFORME_SIN_ATRIBUIR", "Ingreso de informe en la causa que no se puede atribuir a este informe: se conservan las acciones");
        }
        if vencido && !con_historia && historia::informe_previo(ctx, &programa, fv) {
            ctx.marcar(2, "ENTREGA_ANTERIOR", "Posible entrega anterior al vencimiento: no se acredita su período; se conservan las acciones para revisión");
        }
        let mut vars = vec![("PROGRAMA", prog), ("FECHA_VENCIMIENTO", fecha_es(fv))];
        let llave = if vencido && atribuida && con_historia {
            ctx.marcar(2, "I01_CONTRADICHA", "Informe vencido en RUS contradicho por la historia");
            if dce { "HISTORIA.I01_SIN_ENVIO_DCE" } else { "HISTORIA.I01_SIN_ENVIO_GENERAL" }
        } else if margen {
            vars.push(("FECHA_LIMITE", fecha_es(fv + Duration::days(MARGEN_DCE))));
            "INFORMES.I02_MARGEN_DCE"
        } else if vencido {
            if dce { "INFORMES.I01_VENCIDO_DCE" } else { "INFORMES.I01_VENCIDO_GENERAL" }
        } else if dce {
            "INFORMES.I02_POR_VENCER_DCE"
        } else {
            "INFORMES.I02_POR_VENCER_GENERAL"
        };
        let peticion = ctx.peticion_cuenta.filter(|p| ctx.obs() && *p <= ctx.hoy);
        if let Some(fp) = peticion.filter(|_| matches!(llave, "INFORMES.I01_VENCIDO_DCE" | "INFORMES.I01_VENCIDO_GENERAL")) {
            // Decisiones 15 y 16 (I-B): plazo desde la petición de cuenta indicada por el revisor para este informe.
            let plazo = ctx.p("peticion_cuenta");
            vars.push(("FECHA_PETICION", fecha_es(fp)));
            if (ctx.hoy - fp).num_days() < plazo {
                vars.push(("DIAS", plazo.to_string()));
                vars.push(("INFORME", if dce { "Informe diagnóstico" } else { "Informe de avance" }.into()));
                frags.extend(ctx.render("REGISTRO.I01_CUENTA_EN_PLAZO", &vars));
                ctx.explicar(format!("Petición de cuenta del {} indicada por el revisor: el plazo de {plazo} días sigue en curso; no se propone nueva gestión (decisión 16).", fecha_es(fp)));
            } else {
                let (k, t) = if dce { ("INFORMES.I01_REITERA_DCE", "REGISTRO.I01_REITERA_DCE") } else { ("INFORMES.I01_REITERA_GENERAL", "REGISTRO.I01_REITERA_GENERAL") };
                frags.extend(ctx.render_como(k, t, &vars));
            }
        } else {
            frags.extend(ctx.render(llave, &vars));
        }
        frags.extend(ingreso);
        frags.extend(escrito);
    }
    if let Some((n, antiguo)) = ctx.acumulado {
        if n >= 2 {
            frags.extend(ctx.render("HISTORIA.J2_ACUMULADOS", &[("N", n.to_string()), ("FECHA", fecha_es(antiguo))]));
        }
    }
    cerrar(ctx, &pfx, &frags)
}

/// Avisos que solo se muestran (no cambian la observación): N-01 y N-02.
fn avisos_fila(ctx: &mut Ctx, f: &Fila, mode: Mode, fecha_hoja2: Option<NaiveDate>) {
    if mode == Mode::Cumplimiento {
        if let (Some(n), Some(e)) = (f.date("nacimiento"), f.date("egreso_proy")) {
            let may = fecha_mayoria(n);
            if ctx.hoy < may && may < e {
                ctx.aviso(format!(
                    "N-01: la medida se proyecta hasta el {}, posterior a la mayoría de edad ({}).",
                    fecha_es(e),
                    fecha_es(may)
                ));
            }
        }
    }
    let venc = if mode == Mode::Informes { f.date("vencimiento") } else { fecha_hoja2 };
    if let Some(v) = venc {
        if f.has("prox_aud") {
            let (mut auds, _) = fechas_varias(f.cell("prox_aud"));
            auds.sort();
            auds.dedup();
            for a in auds {
                if ctx.hoy <= a && a < v && v <= a + Duration::days(VENTANA_INFORME_AUDIENCIA) {
                    ctx.aviso(format!(
                        "N-02: audiencia el {} y el informe vence el {}; se sugiere solicitarlo antes de la audiencia.",
                        fecha_es(a),
                        fecha_es(v)
                    ));
                    break;
                }
            }
        }
    }
}

/// Evalúa una fila. `idx` identifica la fila en el pre-paso.
#[cfg(test)]
pub fn evaluar(cfg: &Config, mode: Mode, f: &Fila, hoy: NaiveDate, pre: &Prepaso, idx: usize, fecha_hoja2: Option<NaiveDate>) -> Resultado {
    evaluar_con_captura(cfg, mode, f, hoy, (pre, idx), fecha_hoja2, None)
}

pub(crate) fn evaluar_con_captura(
    cfg: &Config, mode: Mode, f: &Fila, hoy: NaiveDate, fila_preparada: (&Prepaso, usize),
    fecha_hoja2: Option<NaiveDate>, captura: Option<&ContextoFila>,
) -> Resultado {
    let (pre, idx) = fila_preparada;
    let mut ctx = Ctx {
        cfg,
        hoy,
        eventos: vec![],
        invalidas: BTreeSet::new(),
        marcas: vec![],
        avisos: vec![],
        duplicidad: pre.duplicidad.get(&idx).copied(),
        acumulado: pre.acumulado.get(&idx).copied(),
        captura,
        consignados: pre.consignados.get(&idx).map_or(&[], Vec::as_slice),
        otros_programas: Vec::new(),
        sin_bitacoras: pre.sin_bitacoras,
        peticion_cuenta: pre.peticion_cuenta.get(&idx).copied(),
        explicaciones: Vec::new(),
        sis: None,
        correo_medidas: cfg.redaccion_registro && pre.correo_medidas.contains(&idx),
        correo_usado: false,
    };
    if mode == Mode::Cumplimiento {
        if let Some(e) = f.date("egreso_proy") {
            let neg = f.int("dias_cumpl").is_some_and(|d| d < 0) || f.int("dias_egresar").is_some_and(|d| d < 0);
            if e > hoy && neg {
                ctx.aviso("Días negativos y egreso futuro: verifica la contradicción; no se afirma que la medida esté vencida.");
                ctx.invalidas.insert("CUMPLIMIENTO.C04_VENCIDA".into());
            }
        }
    }
    let trib = perfil_tribunal(&f.text("tribunal"));
    let observacion = match trib {
        None => {
            ctx.aviso("Tribunal sin identificar o ambiguo: sin reglas configuradas; requiere revisión manual.");
            String::new()
        }
        Some(t) => match mode {
            Mode::Espera => espera(&mut ctx, f, t),
            Mode::Cumplimiento => cumplimiento(&mut ctx, f, fecha_hoja2),
            Mode::Informes => informes(&mut ctx, f),
        },
    };
    if !observacion.is_empty() && !ctx.eventos.iter().any(|e| e == "COMUN.NO_SEGUIMIENTO") {
        avisos_fila(&mut ctx, f, mode, fecha_hoja2);
    }
    let mut eventos = Vec::new();
    for e in ctx.eventos {
        if !eventos.contains(&e) {
            eventos.push(e);
        }
    }
    let sufijo_sis = ctx.sis.filter(|s| !observacion.is_empty() && observacion.contains(s.as_str()));
    Resultado {
        observacion,
        eventos,
        marcas: ctx.marcas,
        avisos: ctx.avisos,
        otros_programas: ctx.otros_programas,
        explicaciones: ctx.explicaciones,
        sufijo_sis,
        correo_medidas: ctx.correo_usado,
    }
}

/// Acciones (correos y proyectos) según las reglas aplicadas, nunca por palabras de la observación.
pub fn acciones(eventos: &[String], vence_hoja2: Option<NaiveDate>, hoy: NaiveDate) -> Vec<&'static str> {
    let has = |p: &str| eventos.iter().any(|e| e.starts_with(p));
    let mut a = Vec::new();
    if has("ESPERA.E05_") {
        a.push("programa_espera");
    }
    let es = |k: &str| eventos.iter().any(|e| e == k);
    if !a.contains(&"programa_espera")
        && (es("ESPERA.E07_PROYECCION_FUTURA")
            || es("ESPERA.E07_PROYECCION_MES")
            || es("ESPERA.E07_VENCIDA_SOLO_CORREO")
            || es("ESPERA.E07_VENCIDA_PROYECTO_Y_CORREO"))
    {
        a.push("programa_espera");
    }
    if has("ESPERA.E05_PROYECTO_Y_CORREO") || es("ESPERA.E07_VENCIDA_PROYECTO_Y_CORREO") {
        a.push("PC_IE");
    }
    if has("INFORMES.I01_") {
        a.push("programa_vencido");
        a.push("PC_INFO");
    }
    if has("INFORMES.I02_") {
        a.push("programa_por_vencer");
    }
    if has("CUMPLIMIENTO.C04_") || has("CUMPLIMIENTO.C05_") {
        a.push("medidas");
    }
    if has("CUMPLIMIENTO.C10_HOJA2") && !a.contains(&"programa_por_vencer") && vence_hoja2.map_or(true, |v| (v - hoy).num_days() <= VENTANA_POR_VENCER_DIAS) {
        a.push("programa_por_vencer");
    }
    // Observaciones que remiten un proyecto para aplicar una nomenclatura (informe ingresado, causa finalizada).
    if eventos.iter().any(|e| matches!(e.as_str(), "HISTORIA.C10_ESCRITO" | "HISTORIA.P_FINALIZADA" | ESPERA_INGRESO_EFECTIVO_SIS)) {
        a.push("NOMENCL");
    }
    a
}

/// Pre-paso sobre toda la nómina: duplicidad por causa (Espera/Cumplimiento) e informes vencidos acumulados.
pub(crate) fn prepaso<'a>(
    mode: Mode,
    filas: &[Fila],
    hoy: NaiveDate,
    identidad_ingreso: impl Fn(&Fila) -> Option<[&'a str; 4]>,
) -> Prepaso {
    let mut pre = Prepaso::default();
    let mut causas: HashMap<(String, String), Vec<(usize, String, String)>> = HashMap::new();
    for (i, f) in filas.iter().enumerate() {
        let rit = clave(&f.text("rit"));
        if rit.is_empty() {
            continue;
        }
        causas
            .entry((clave(&f.text("tribunal")), rit))
            .or_default()
            .push((i, rut_clave(&f.text("rut")), clave(&f.text("programa"))));
    }
    for items in causas.values() {
        if mode == Mode::Informes {
            let distintos: BTreeSet<(&String, &String)> = items.iter().map(|(_, r, p)| (r, p)).collect();
            if distintos.len() > 1 {
                for (i, _, _) in items {
                    pre.duplicidad.insert(*i, "OTRO_REGISTRO");
                }
            }
            continue;
        }
        if items.len() < 2 {
            continue;
        }
        for (i, rut, prog) in items {
            let rep = !rut.is_empty() && items.iter().filter(|(_, r, p)| r == rut && p == prog).count() > 1;
            pre.duplicidad.insert(*i, if rep { "MISMO_PROGRAMA" } else { "OTRO_REGISTRO" });
        }
    }
    if mode == Mode::Informes {
        #[derive(PartialEq, Eq, Hash)]
        enum ClaveInforme<'a> {
            Captura([&'a str; 4]),
            Libro([String; 4]),
        }
        let mut grupos: HashMap<ClaveInforme<'_>, Vec<(usize, NaiveDate)>> = HashMap::new();
        for (i, f) in filas.iter().enumerate() {
            let Some(due) = f.date("vencimiento") else { continue };
            if due >= hoy {
                continue;
            }
            let ident = if let Some(ingreso) = identidad_ingreso(f) {
                ClaveInforme::Captura(ingreso)
            } else {
                let campos = ["tribunal", "rit", "rut", "programa"].map(|k| historical_match(&f.text(k)));
                if campos[1].is_empty() {
                    continue;
                }
                ClaveInforme::Libro(campos)
            };
            grupos.entry(ident).or_default().push((i, due));
        }
        for items in grupos.values() {
            let fechas: BTreeSet<NaiveDate> = items.iter().map(|(_, d)| *d).collect();
            if fechas.len() > 1 {
                let min = *fechas.iter().next().unwrap();
                for (i, _) in items {
                    pre.acumulado.insert(*i, (fechas.len(), min));
                }
            }
        }
    }
    pre
}

#[cfg(test)]
mod tests {
    use super::*;

    /// C2.5: sin bitácoras en el paquete, las reglas que miran si algo «ya está en la bitácora» informan «sin dato»
    /// en vez de concluir que no está.
    #[test]
    fn sin_bitacoras_el_oido_informa_sin_dato_en_vez_de_proponerlo() {
        let hoy = NaiveDate::from_ymd_opt(2026, 10, 20).unwrap();
        let cols: Cols = [("tribunal", 0), ("programa", 1), ("nombre", 2), ("espera", 3), ("oido", 4)].into();
        let values = [
            Cell::Text("Juzgado de Letras de Laja".into()),
            Cell::Text("PRM Ficticio".into()),
            Cell::Text("Persona Ficticia".into()),
            Cell::Number(30.0),
            Cell::Text("15/10/2026".into()),
        ];
        let fila = Fila { values: &values, cols: &cols };
        let cfg = Config::default();
        let normal = evaluar(&cfg, Mode::Espera, &fila, hoy, &Prepaso::default(), 0, None);
        assert!(normal.eventos.iter().any(|e| e == "COMUN.OIDO"), "{:?}", normal.eventos);
        assert!(normal.marcas.iter().all(|m| m.codigo != "SIN_DATO_BITACORA"));
        let pre = Prepaso { sin_bitacoras: true, ..Default::default() };
        let omitida = evaluar(&cfg, Mode::Espera, &fila, hoy, &pre, 0, None);
        assert!(omitida.eventos.iter().all(|e| e != "COMUN.OIDO"), "{:?}", omitida.eventos);
        assert_ne!(omitida.observacion, normal.observacion);
        assert!(omitida.marcas.iter().any(|m| m.codigo == "SIN_DATO_BITACORA" && m.texto.starts_with("Sin dato de bitácora")));
    }

    /// Casos de referencia del motor Python original (FLOW_CASOS = carpeta con espera/cumplimiento/informes.json).
    /// Solo los que usan datos del Excel (sin historia ni bitácora): deben coincidir exactamente.
    #[test]
    fn oraculo_python() {
        let dir = crate::prueba_entorno::requerida("FLOW_CASOS");
        let (mut total, mut ok) = (0, 0);
        let mut fallos = Vec::new();
        for (archivo, mode) in [("espera", Mode::Espera), ("cumplimiento", Mode::Cumplimiento), ("informes", Mode::Informes)] {
            let txt = std::fs::read_to_string(std::path::Path::new(&dir).join(format!("{archivo}.json"))).unwrap();
            let casos: Vec<serde_json::Value> = serde_json::from_str(&txt).unwrap();
            for c in casos {
                let sin_historia = c["historia"].is_null() && c["bitacora"].as_array().is_none_or(|a| a.is_empty());
                if !sin_historia {
                    continue;
                }
                total += 1;
                // El oráculo compara con los textos de Flow Python, sin las decisiones de redacción del registro.
                let mut cfg = Config { redaccion_registro: false, ..Config::default() };
                for d in c["desactivadas"].as_array().unwrap() {
                    cfg.desactivadas.insert(d.as_str().unwrap().to_string());
                }
                let corte = NaiveDate::parse_from_str(c["corte"].as_str().unwrap(), "%Y-%m-%d").unwrap();
                let mut cols = Cols::new();
                let mut values = Vec::new();
                for (k, v) in c["campos"].as_object().unwrap() {
                    let key: &'static str = Box::leak(k.clone().into_boxed_str());
                    cols.insert(key, values.len());
                    values.push(match v["t"].as_str().unwrap() {
                        "fecha" => Cell::Date(NaiveDate::parse_from_str(v["v"].as_str().unwrap(), "%Y-%m-%d").unwrap()),
                        "numero" => Cell::Number(v["v"].as_f64().unwrap()),
                        "vacia" => Cell::Empty,
                        _ => Cell::Text(v["v"].as_str().unwrap_or("").to_string()),
                    });
                }
                let mut pre = Prepaso::default();
                if let Some(d) = c["duplicidad"].as_str() {
                    pre.duplicidad.insert(0, if d == "MISMO_PROGRAMA" { "MISMO_PROGRAMA" } else { "OTRO_REGISTRO" });
                }
                if let Some(a) = c["acumulado"].as_array() {
                    let n = a[0].as_u64().unwrap() as usize;
                    let d = NaiveDate::parse_from_str(a[1].as_str().unwrap(), "%Y-%m-%d").unwrap();
                    pre.acumulado.insert(0, (n, d));
                }
                let h2 = c["fecha_hoja2"].as_str().and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok());
                let f = Fila { values: &values, cols: &cols };
                let r = evaluar(&cfg, mode, &f, corte, &pre, 0, h2);
                let excluido = r.eventos.iter().any(|e| e == "COMUN.NO_SEGUIMIENTO");
                let acc: Vec<String> = if excluido { vec![] } else { acciones(&r.eventos, h2, corte).iter().map(|s| s.to_string()).collect() };
                let e = &c["esperado"];
                let strs = |v: &serde_json::Value| -> Vec<String> { v.as_array().unwrap().iter().map(|x| x.as_str().unwrap_or("").to_string()).collect() };
                let marcas: Vec<String> = e["marcas"].as_array().unwrap().iter().map(|m| m["codigo"].as_str().unwrap().to_string()).collect();
                let mis_marcas: Vec<String> = r.marcas.iter().map(|m| m.codigo.clone()).collect();
                let checks = [
                    ("observacion", e["observacion"].as_str().unwrap() == r.observacion),
                    ("reglas", strs(&e["reglas"]) == r.eventos),
                    ("acciones", strs(&e["acciones"]) == acc),
                    ("avisos", strs(&e["avisos"]) == r.avisos),
                    ("marcas", marcas == mis_marcas),
                    ("excluido", e["excluido"].as_bool().unwrap() == excluido),
                ];
                if checks.iter().all(|(_, b)| *b) {
                    ok += 1;
                } else {
                    let malos: Vec<&str> = checks.iter().filter(|(_, b)| !*b).map(|(n, _)| *n).collect();
                    fallos.push(format!(
                        "{} {:?}\n  esperado: {}\n  obtenido: {}\n  reglas esp {:?} / obt {:?}\n  avisos esp {:?} / obt {:?}\n  marcas esp {:?} / obt {:?}",
                        c["id"], malos, e["observacion"], r.observacion, strs(&e["reglas"]), r.eventos, strs(&e["avisos"]), r.avisos, marcas, mis_marcas
                    ));
                }
            }
        }
        for f in fallos.iter().take(12) {
            println!("{f}");
        }
        println!("ORACULO: {ok}/{total} casos coinciden");
        assert_eq!(ok, total);
    }

    fn fila_cols(headers: &[&'static str]) -> Cols {
        headers.iter().enumerate().map(|(i, h)| (*h, i)).collect()
    }

    #[test]
    fn r1_con_medida_por_vencer_omite_el_proximo_informe_y_conserva_el_correo() {
        let cols = fila_cols(&["rit", "tribunal", "nombre", "programa", "egreso_proy", "dias_egresar", "dias_cumpl"]);
        let hoy = NaiveDate::from_ymd_opt(2026, 11, 19).unwrap();
        let vals = vec![
            Cell::Text("X-1-2099".into()),
            Cell::Text("Juzgado de Letras de Laja".into()),
            Cell::Text("Persona Ficticia".into()),
            Cell::Text("AFT el Faro LAJA".into()),
            Cell::Date(hoy + chrono::Duration::days(20)),
            Cell::Number(20.0),
            Cell::Number(200.0),
        ];
        let f = Fila { values: &vals, cols: &cols };
        let hoja2 = Some(hoy + chrono::Duration::days(10));
        let mut cfg = Config::default();
        let r = evaluar(&cfg, Mode::Cumplimiento, &f, hoy, &Prepaso::default(), 0, hoja2);
        assert!(r.observacion.contains("Medida próxima a vencer"), "{}", r.observacion);
        assert!(!r.observacion.contains("Próximo informe"), "{}", r.observacion);
        assert!(r.eventos.iter().any(|e| e == "CUMPLIMIENTO.C10_HOJA2"));
        cfg.redaccion_registro = false;
        let python = evaluar(&cfg, Mode::Cumplimiento, &f, hoy, &Prepaso::default(), 0, hoja2);
        assert!(python.observacion.contains("Próximo informe de avance de AFT el FARO LAJA"), "{}", python.observacion);
    }

    #[test]
    fn r9_solo_las_filas_de_la_descarga_de_medidas_dicen_el_correo_al_tribunal() {
        let cols = fila_cols(&["rit", "tribunal", "nombre", "programa", "egreso_proy", "dias_egresar", "dias_cumpl"]);
        let hoy = NaiveDate::from_ymd_opt(2026, 12, 4).unwrap();
        let fila = |egreso: NaiveDate, dias: f64| vec![
            Cell::Text("X-1-2099".into()),
            Cell::Text("Juzgado de Letras de Laja".into()),
            Cell::Text("Persona Ficticia".into()),
            Cell::Text("AFT el Faro LAJA".into()),
            Cell::Date(egreso),
            Cell::Number(dias),
            Cell::Number(dias),
        ];
        let de_medidas = Prepaso { correo_medidas: [0].into(), ..Default::default() };
        for (vals, regla, correo, python) in [
            (fila(hoy - chrono::Duration::days(3), -3.0), "CUMPLIMIENTO.C04_VENCIDA",
             "Se remite correo electrónico al Tribunal informando que la medida se encuentra vencida en RUS desde el 1 de diciembre de 2026.",
             "Medida vencida en RUS desde el 1 de diciembre de 2026."),
            (fila(hoy + chrono::Duration::days(45), 45.0), "CUMPLIMIENTO.C05_POR_VENCER",
             "Se remite correo electrónico al Tribunal a fin de informar que la medida se encuentra próxima a vencer en RUS el 18 de enero de 2027.",
             "Medida próxima a vencer en RUS el 18 de enero de 2027."),
        ] {
            let f = Fila { values: &vals, cols: &cols };
            let mut cfg = Config::default();
            // Descargada con el filtro de medidas 4 o 5: el correo al Tribunal, la misma regla y la acción «medidas».
            let r = evaluar(&cfg, Mode::Cumplimiento, &f, hoy, &de_medidas, 0, None);
            assert!(r.observacion.contains(correo), "{}", r.observacion);
            assert!(r.correo_medidas);
            assert!(r.eventos.iter().any(|e| e == regla), "{:?}", r.eventos);
            assert!(acciones(&r.eventos, None, hoy).contains(&"medidas"));
            // Cualquier otra fila (otra consulta, sin paquete): el texto de siempre.
            let otra = evaluar(&cfg, Mode::Cumplimiento, &f, hoy, &Prepaso::default(), 0, None);
            assert!(otra.observacion.contains(python) && !otra.observacion.contains("correo"), "{}", otra.observacion);
            assert!(!otra.correo_medidas);
            assert_eq!(otra.eventos, r.eventos);
            // El texto R9 se edita aparte y no toca el de las demás filas.
            let clave = crate::config::clave_correo(regla).unwrap();
            cfg.textos.insert(clave.into(), "Correo enviado: {FECHA_EGRESO_PROYECTADO}.".into());
            let editada = evaluar(&cfg, Mode::Cumplimiento, &f, hoy, &de_medidas, 0, None);
            assert!(editada.observacion.contains("Correo enviado: "), "{}", editada.observacion);
            assert_eq!(evaluar(&cfg, Mode::Cumplimiento, &f, hoy, &Prepaso::default(), 0, None).observacion, otra.observacion);
            // Sin la redacción del registro rige Flow Python también en la descarga de medidas.
            cfg.redaccion_registro = false;
            let sin_redaccion = evaluar(&cfg, Mode::Cumplimiento, &f, hoy, &de_medidas, 0, None);
            assert!(!sin_redaccion.observacion.contains("orreo"), "{}", sin_redaccion.observacion);
        }
    }

    #[test]
    fn espera_laja_proyecto_y_correo() {
        let cfg = Config::default();
        let cols = fila_cols(&["rit", "tribunal", "nombre", "programa", "espera", "curador"]);
        let vals = vec![
            Cell::Text("X-1-2026".into()),
            Cell::Text("Juzgado de Letras de Laja".into()),
            Cell::Text("SOFÍA (hija) PÉREZ".into()),
            Cell::Text("PRM Ñuble".into()),
            Cell::Number(45.0),
            Cell::Text("NO POSEE".into()),
        ];
        let f = Fila { values: &vals, cols: &cols };
        let hoy = NaiveDate::from_ymd_opt(2026, 11, 19).unwrap();
        let r = evaluar(&cfg, Mode::Espera, &f, hoy, &Prepaso::default(), 0, None);
        assert_eq!(
            r.observacion,
            "Sofía PRM: Medida revisada, a la espera de ingreso efectivo. Se remite proyecto de resolución pidiendo cuenta del ingreso efectivo y correo al programa consultando fecha estimada de ingreso. No registra curador ad litem en RUS. Se sugiere asociarlo informáticamente."
        );
        assert_eq!(acciones(&r.eventos, None, hoy), vec!["programa_espera", "PC_IE"]);
    }

    #[test]
    fn informes_vencido() {
        let cfg = Config::default();
        let cols = fila_cols(&["tribunal", "nombre", "programa", "vencimiento"]);
        let vals = vec![
            Cell::Text("TOME".into()),
            Cell::Text("Ana Rojas".into()),
            Cell::Text("PIE Tomé".into()),
            Cell::Text("01/10/2026".into()),
        ];
        let f = Fila { values: &vals, cols: &cols };
        let hoy = NaiveDate::from_ymd_opt(2026, 11, 19).unwrap();
        let r = evaluar(&cfg, Mode::Informes, &f, hoy, &Prepaso::default(), 0, None);
        assert!(r.observacion.starts_with("Ana PIE: Informe de avance vencido desde el 1 de octubre de 2026."), "{}", r.observacion);
    }

    #[test]
    fn otros_tribunales_validos_perfil_tome_y_ausentes_o_ambiguos_revision_manual() {
        let mut cfg = Config::default();
        cfg.umbrales.insert("espera_tome".into(), 50);
        cfg.umbrales.insert("proyecto_tome".into(), 80);
        let hoy = NaiveDate::from_ymd_opt(2026, 10, 9).unwrap();

        let cols = fila_cols(&["rit", "tribunal", "nombre", "rut", "programa", "espera"]);
        let eval_espera = |trib: &str, prog: &str, dias: f64| {
            let vals = vec![
                Cell::Text("X-1-2099".into()),
                Cell::Text(trib.into()),
                Cell::Text("Persona Ficticia".into()),
                Cell::Text("11111111-1".into()),
                Cell::Text(prog.into()),
                Cell::Number(dias),
            ];
            let f = Fila { values: &vals, cols: &cols };
            evaluar(&cfg, Mode::Espera, &f, hoy, &Prepaso::default(), 0, None)
        };

        // Otro tribunal válido en Espera (umbrales 50 y 80): 49 -> E-06, 50 -> E05 solo correo, 80 -> E05 proyecto+correo; DCE solo correo.
        let r49 = eval_espera("Juzgado de Familia de Coronel", "PRM Uno", 49.0);
        assert_eq!(r49.eventos, vec!["ESPERA.E06_SIN_RESOLUCION"]);
        assert!(acciones(&r49.eventos, None, hoy).is_empty());

        let r50 = eval_espera("Juzgado de Familia de Coronel", "PRM Uno", 50.0);
        assert_eq!(r50.eventos, vec!["ESPERA.E05_SOLO_CORREO"]);
        assert_eq!(acciones(&r50.eventos, None, hoy), vec!["programa_espera"]);

        let r80 = eval_espera("Juzgado de Familia de Coronel", "PRM Uno", 80.0);
        assert_eq!(r80.eventos, vec!["ESPERA.E05_PROYECTO_Y_CORREO"]);
        assert_eq!(acciones(&r80.eventos, None, hoy), vec!["programa_espera", "PC_IE"]);

        let rdce = eval_espera("Juzgado de Familia de Coronel", "DCE Uno", 80.0);
        assert_eq!(rdce.eventos, vec!["ESPERA.E05_SOLO_CORREO"]);
        assert_eq!(acciones(&rdce.eventos, None, hoy), vec!["programa_espera"]);

        // Vacíos, marcadores de ausencia y rótulos ambiguos quedan en revisión manual.
        for invalido in ["", "---", "N/A", "S/I", "SIN INFORMACIÓN", "Ninguno", "Laja / Mulchén", "Laja y Tomé", "Coronel / Talcahuano"] {
            let r = eval_espera(invalido, "PRM Uno", 90.0);
            assert!(r.observacion.is_empty(), "tribunal inválido {invalido:?} emitió: {}", r.observacion);
            assert!(r.eventos.is_empty() && acciones(&r.eventos, None, hoy).is_empty());
            assert!(r.avisos.iter().any(|a| a.contains("Tribunal sin identificar o ambiguo")), "{invalido:?}: {:?}", r.avisos);
        }

        // Cumplimiento: C05 en otro tribunal y contradicción días negativos + egreso futuro preservada incluso con tribunal ausente.
        let cc = fila_cols(&["rit", "tribunal", "nombre", "programa", "dias_cumpl", "dias_egresar", "ingreso", "egreso_proy"]);
        let v_c05 = vec![
            Cell::Text("X-2-2099".into()), Cell::Text("Juzgado de Familia de Coronel".into()),
            Cell::Text("Persona".into()), Cell::Text("PRM Uno".into()),
            Cell::Number(100.0), Cell::Number(10.0), Cell::Text("2026-01-01".into()), Cell::Text("2026-10-19".into()),
        ];
        let r_c05 = evaluar(&cfg, Mode::Cumplimiento, &Fila { values: &v_c05, cols: &cc }, hoy, &Prepaso::default(), 0, None);
        assert_eq!(r_c05.eventos, vec!["CUMPLIMIENTO.C05_POR_VENCER"]);
        assert_eq!(acciones(&r_c05.eventos, None, hoy), vec!["medidas"]);

        let v_neg = vec![
            Cell::Text("X-3-2099".into()), Cell::Text("SIN INFORMACIÓN".into()),
            Cell::Text("Persona".into()), Cell::Text("PRM Uno".into()),
            Cell::Number(-5.0), Cell::Number(10.0), Cell::Text("2026-01-01".into()), Cell::Text("2026-10-19".into()),
        ];
        let r_neg = evaluar(&cfg, Mode::Cumplimiento, &Fila { values: &v_neg, cols: &cc }, hoy, &Prepaso::default(), 0, None);
        assert!(r_neg.observacion.is_empty());
        assert!(r_neg.avisos.iter().any(|a| a.contains("Días negativos y egreso futuro")));
        assert!(r_neg.avisos.iter().any(|a| a.contains("Tribunal sin identificar o ambiguo")));

        // Informes: I01 y vencimiento faltante en otro tribunal válido.
        let ci = fila_cols(&["rit", "tribunal", "nombre", "programa", "vencimiento"]);
        let v_i01 = vec![
            Cell::Text("X-4-2099".into()), Cell::Text("Juzgado de Familia de Coronel".into()),
            Cell::Text("Persona".into()), Cell::Text("PRM Uno".into()), Cell::Text("2026-10-08".into()),
        ];
        let r_i01 = evaluar(&cfg, Mode::Informes, &Fila { values: &v_i01, cols: &ci }, hoy, &Prepaso::default(), 0, None);
        assert_eq!(r_i01.eventos, vec!["INFORMES.I01_VENCIDO_GENERAL"]);
        assert_eq!(acciones(&r_i01.eventos, None, hoy), vec!["programa_vencido", "PC_INFO"]);

        let v_sv = vec![
            Cell::Text("X-5-2099".into()), Cell::Text("Juzgado de Familia de Coronel".into()),
            Cell::Text("Persona".into()), Cell::Text("PRM Uno".into()), Cell::Text(String::new()),
        ];
        let r_sv = evaluar(&cfg, Mode::Informes, &Fila { values: &v_sv, cols: &ci }, hoy, &Prepaso::default(), 0, None);
        assert!(r_sv.observacion.is_empty() && r_sv.avisos.iter().any(|a| a.contains("sin fecha de vencimiento")));

        // Dos tribunales con igual RIT, persona y programa NO disparan duplicidad R6.
        let f1_v = vec![Cell::Text("X-77-2099".into()), Cell::Text("Juzgado de Familia de Coronel".into()), Cell::Text("Uno".into()), Cell::Text("11111111-1".into()), Cell::Text("PRM Uno".into()), Cell::Number(80.0)];
        let f2_v = vec![Cell::Text("X-77-2099".into()), Cell::Text("Juzgado de Familia de Talcahuano".into()), Cell::Text("Uno".into()), Cell::Text("11111111-1".into()), Cell::Text("PRM Uno".into()), Cell::Number(80.0)];
        let pre = prepaso(Mode::Espera, &[Fila { values: &f1_v, cols: &cols }, Fila { values: &f2_v, cols: &cols }], hoy, |_| None);
        assert!(pre.duplicidad.is_empty(), "dos tribunales distintos no deben cruzar R6");
    }
}
