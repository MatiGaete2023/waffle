//! Utilidades de texto y fechas compartidas por el motor, la lectura y los productos.

use chrono::{Datelike, Duration, NaiveDate};
use regex::Regex;
use std::sync::OnceLock;
use unicode_normalization::UnicodeNormalization;

/// Valor de una celda ya leído del libro.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Cell {
    #[default]
    Empty,
    Text(String),
    Number(f64),
    Date(NaiveDate),
    Bool(bool),
}

impl Cell {
    /// Texto visible de la celda (fechas como dd/mm/aaaa, enteros sin decimales).
    pub fn display(&self) -> String {
        match self {
            Cell::Empty => String::new(),
            Cell::Text(s) => s.clone(),
            Cell::Number(n) => {
                if n.fract() == 0.0 && n.abs() < 1e15 {
                    format!("{}", *n as i64)
                } else {
                    format!("{}", n)
                }
            }
            Cell::Date(d) => d.format("%d/%m/%Y").to_string(),
            Cell::Bool(b) => if *b { "VERDADERO".into() } else { "FALSO".into() },
        }
    }

    pub fn is_empty(&self) -> bool {
        match self {
            Cell::Empty => true,
            Cell::Text(s) => is_empty_text(s),
            _ => false,
        }
    }
}

const EMPTY_VALUES: [&str; 6] = ["", "---", "-", "nan", "nat", "none"];

pub fn is_empty_text(s: &str) -> bool {
    let t = s.trim().to_lowercase();
    EMPTY_VALUES.contains(&t.as_str())
}

fn re(cell: &'static OnceLock<Regex>, pat: &str) -> &'static Regex {
    cell.get_or_init(|| Regex::new(pat).expect("regex válida"))
}

/// Sin tildes, minúscula, guiones/paréntesis/puntos como espacio, espacios colapsados.
pub fn normalizar(txt: &str) -> String {
    static G: OnceLock<Regex> = OnceLock::new();
    static S: OnceLock<Regex> = OnceLock::new();
    let ascii: String = txt.nfkd().filter(|c| c.is_ascii()).collect();
    let low = ascii.to_lowercase();
    let low = low.trim();
    let sin = re(&G, r"[-().]+").replace_all(low, " ");
    re(&S, r"\s+").replace_all(&sin, " ").trim().to_string()
}

/// Clave de comparación: normalizado y con espacios únicos.
pub fn clave(txt: &str) -> String {
    normalizar(txt)
}

/// Sin tildes y en mayúscula (para siglas).
pub fn ascii_upper(txt: &str) -> String {
    txt.nfkd().filter(|c| c.is_ascii()).collect::<String>().to_uppercase()
}

/// Primera letra en mayúscula y el resto en minúscula.
pub fn capitalize(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(f) => f.to_uppercase().collect::<String>() + &chars.as_str().to_lowercase(),
        None => String::new(),
    }
}

/// Quita paréntesis y lo escrito en ellos, colapsa espacios y deja cada palabra en Title Case.
pub fn limpiar_nombre(txt: &str) -> String {
    sin_parentesis(txt).split_whitespace().map(capitalize).collect::<Vec<_>>().join(" ")
}

/// Nombre sin paréntesis ni su contenido (para nóminas, correos y proyectos), sin cambiar mayúsculas.
pub fn sin_parentesis(txt: &str) -> String {
    static P: OnceLock<Regex> = OnceLock::new();
    let a = re(&P, r"\([^()]*\)").replace_all(txt, " ");
    a.replace(['(', ')'], " ").split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn primer_nombre(nombre: &str) -> String {
    limpiar_nombre(nombre).split_whitespace().next().unwrap_or("").to_string()
}

const PREPOSICIONES: [&str; 11] = ["de", "del", "los", "las", "y", "en", "el", "la", "por", "con", "a"];

/// Nombre de programa legible: siglas en mayúscula, preposiciones en minúscula, el resto capitalizado.
pub fn titulo_programa(txt: &str) -> String {
    static SEP: OnceLock<Regex> = OnceLock::new();
    let colapsado = txt.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut out = Vec::new();
    for (i, t) in re(&SEP, r"[\s\-]+").split(colapsado.trim()).enumerate() {
        if t.is_empty() {
            continue;
        }
        let solo: String = t.chars().filter(|c| c.is_alphabetic()).collect();
        let low = normalizar(t);
        let prep = PREPOSICIONES.contains(&low.as_str());
        if i > 0 && prep {
            out.push(t.to_lowercase());
        } else if !solo.is_empty() && solo.chars().count() <= 4 && !prep {
            out.push(t.to_uppercase());
        } else {
            out.push(capitalize(t));
        }
    }
    out.join(" ")
}

/// Siglas que se escriben siempre en mayúscula dentro del nombre de un programa.
const SIGLAS: [&str; 30] = [
    "AFT", "PRM", "PIE", "DCE", "FAE", "FAS", "RTT", "RTA", "PDE", "OPD", "PEE", "PPF", "PLA", "PLE", "RLP", "RPM",
    "REM", "RVA", "CTD", "SAL", "HOS", "LRPA", "ADRA", "NNA", "DAM", "CREAD", "PER", "PRO", "RDG", "RDD",
];
/// Tildes que el usuario restituye en sus registros (R6, observadas en NOVIEMBRE). Otras se agregan con evidencia.
const TILDES: [(&str, &str); 2] = [("tome", "Tomé"), ("ayun", "Ayún")];
const CONECTORES: [&str; 12] = ["de", "del", "los", "las", "y", "en", "el", "la", "por", "con", "a", "para"];

/// Nombre de programa como lo registra el usuario (R6): siglas en mayúscula, artículo inicial del nombre con
/// mayúscula, conectores en minúscula, el resto en tipo título y tildes restituidas.
pub fn titulo_programa_registro(txt: &str) -> String {
    let palabras: Vec<&str> = txt.split_whitespace().collect();
    let mut out: Vec<String> = Vec::with_capacity(palabras.len());
    for (i, t) in palabras.iter().enumerate() {
        let low = normalizar(t);
        let mayus = ascii_upper(t);
        let siguiente = palabras.get(i + 1).map(|s| normalizar(s)).unwrap_or_default();
        let palabra = if !t.chars().any(char::is_alphabetic) {
            t.to_string()
        } else if SIGLAS.contains(&mayus.as_str()) || (i == 0 && t.chars().filter(|c| c.is_alphabetic()).count() <= 4) {
            t.to_uppercase()
        } else if let Some((_, con_tilde)) = TILDES.iter().find(|(k, _)| *k == low) {
            con_tilde.to_string()
        } else if CONECTORES.contains(&low.as_str()) && !(i == 1 && ["el", "la", "los", "las"].contains(&low.as_str())) && siguiente != "angeles" {
            t.to_lowercase()
        } else {
            capitalize(&t.to_lowercase())
        };
        out.push(palabra);
    }
    out.join(" ")
}

/// Prefijo de la observación: «PrimerNombre XXX: ».
pub fn prefijo_observacion(nombre: &str, programa: &str) -> String {
    let primer = primer_nombre(nombre);
    let tres: String = ascii_upper(programa).chars().take(3).collect();
    match (primer.is_empty(), tres.is_empty()) {
        (false, false) => format!("{primer} {tres}: "),
        (false, true) => format!("{primer}: "),
        (true, false) => format!("{tres}: "),
        _ => String::new(),
    }
}

const MESES: [&str; 13] = [
    "", "enero", "febrero", "marzo", "abril", "mayo", "junio", "julio", "agosto", "septiembre", "octubre",
    "noviembre", "diciembre",
];

/// «13 de mayo de 2026».
pub fn fecha_es(d: NaiveDate) -> String {
    format!("{} de {} de {}", d.day(), MESES[d.month() as usize], d.year())
}

/// `outputs.number_in_words` de Flow Python: cardinal para días y años (0 a 9999).
pub fn numero_en_palabras(n: u32) -> String {
    const UNIDADES: [&str; 10] = ["cero", "uno", "dos", "tres", "cuatro", "cinco", "seis", "siete", "ocho", "nueve"];
    const ESPECIALES: [&str; 20] = [
        "diez", "once", "doce", "trece", "catorce", "quince", "dieciséis", "diecisiete", "dieciocho", "diecinueve",
        "veinte", "veintiuno", "veintidós", "veintitrés", "veinticuatro", "veinticinco", "veintiséis", "veintisiete",
        "veintiocho", "veintinueve",
    ];
    const DECENAS: [&str; 10] = ["", "", "", "treinta", "cuarenta", "cincuenta", "sesenta", "setenta", "ochenta", "noventa"];
    const CENTENAS: [&str; 10] = [
        "", "cien", "doscientos", "trescientos", "cuatrocientos", "quinientos", "seiscientos", "setecientos", "ochocientos",
        "novecientos",
    ];
    match n {
        0..=9 => UNIDADES[n as usize].into(),
        10..=29 => ESPECIALES[(n - 10) as usize].into(),
        30..=99 => {
            let u = n % 10;
            let cola = if u > 0 { format!(" y {}", UNIDADES[u as usize]) } else { String::new() };
            format!("{}{cola}", DECENAS[(n / 10) as usize])
        }
        100..=999 => {
            let resto = n % 100;
            let cabeza = if n / 100 == 1 && resto > 0 { "ciento" } else { CENTENAS[(n / 100) as usize] };
            if resto > 0 {
                format!("{cabeza} {}", numero_en_palabras(resto))
            } else {
                cabeza.into()
            }
        }
        _ => {
            let n = n.min(9999);
            let (miles, resto) = (n / 1000, n % 1000);
            let cabeza = if miles == 1 { "mil".to_string() } else { format!("{} mil", numero_en_palabras(miles)) };
            if resto > 0 {
                format!("{cabeza} {}", numero_en_palabras(resto))
            } else {
                cabeza
            }
        }
    }
}

/// `outputs.date_in_words`: «catorce de septiembre de dos mil veintiséis».
pub fn fecha_en_palabras(d: NaiveDate) -> String {
    format!(
        "{} de {} de {}",
        numero_en_palabras(d.day()),
        MESES[d.month() as usize],
        numero_en_palabras(d.year().max(0) as u32)
    )
}

/// «el A», «el A y el B», «el A, el B y el C».
pub fn lista_fechas_es(fechas: &[NaiveDate]) -> String {
    let partes: Vec<String> = fechas.iter().map(|f| format!("el {}", fecha_es(*f))).collect();
    lista_y(&partes)
}

/// «A», «A y B», «A, B y C».
pub fn lista_y(partes: &[String]) -> String {
    match partes.len() {
        0 => String::new(),
        1 => partes[0].clone(),
        n => format!("{} y {}", partes[..n - 1].join(", "), partes[n - 1]),
    }
}

pub fn excel_serial(n: f64) -> Option<NaiveDate> {
    if !(0.0 < n && n < 100000.0) {
        return None;
    }
    NaiveDate::from_ymd_opt(1899, 12, 30).map(|b| b + Duration::days(n.floor() as i64))
}

/// Lectura determinista de una fecha: fecha nativa, número de serie Excel, ISO o dd/mm/aaaa.
pub fn get_date(c: &Cell) -> Option<NaiveDate> {
    match c {
        Cell::Date(d) => Some(*d),
        Cell::Number(n) if *n > 30000.0 && *n < 60000.0 => excel_serial(*n),
        Cell::Text(s) => parse_date_text(s),
        _ => None,
    }
}

pub fn parse_date_text(s: &str) -> Option<NaiveDate> {
    let t = s.trim().trim_end_matches('\u{a0}').trim();
    if is_empty_text(t) {
        return None;
    }
    // Fecha con hora («2026-11-19 00:00:00»): se toma solo la fecha. Otra cosa tras un espacio no es una fecha única.
    static HORA: OnceLock<Regex> = OnceLock::new();
    let base = match t.split_once(['T', ' ']) {
        Some((d, resto)) if re(&HORA, r"^\d{1,2}:\d{2}(:\d{2}(\.\d+)?)?(Z|[+-]\d{2}:?\d{2})?$").is_match(resto.trim()) => d,
        Some(_) => return None,
        None => t,
    };
    for fmt in ["%Y-%m-%d", "%d/%m/%Y", "%d-%m-%Y", "%d.%m.%Y", "%Y/%m/%d"] {
        if let Ok(d) = NaiveDate::parse_from_str(base, fmt) {
            return Some(d);
        }
    }
    for fmt in ["%d/%m/%y", "%d-%m-%y"] {
        if let Ok(d) = NaiveDate::parse_from_str(base, fmt) {
            return Some(d);
        }
    }
    if let Ok(n) = base.replace(',', ".").parse::<f64>() {
        if n > 30000.0 && n < 60000.0 {
            return excel_serial(n);
        }
    }
    None
}

/// Celda con una o varias fechas separadas por coma, punto y coma o salto de línea.
/// Devuelve (fechas legibles, partes ilegibles).
pub fn fechas_varias(c: &Cell) -> (Vec<NaiveDate>, usize) {
    if let Some(d) = get_date(c) {
        return (vec![d], 0);
    }
    let txt = match c {
        Cell::Text(s) => s.clone(),
        Cell::Empty => return (vec![], 0),
        other => other.display(),
    };
    if is_empty_text(&txt) {
        return (vec![], 0);
    }
    let mut fechas = Vec::new();
    let mut ilegibles = 0;
    for parte in txt.split([',', ';', '\n']) {
        let p = parte.trim();
        if is_empty_text(p) {
            continue;
        }
        match parse_date_text(p) {
            Some(d) => fechas.push(d),
            None => ilegibles += 1,
        }
    }
    (fechas, ilegibles)
}

/// Entero exacto o nada (los decimales no se aceptan).
pub fn get_int(c: &Cell) -> Option<i64> {
    match c {
        Cell::Number(n) if n.is_finite() && n.fract() == 0.0 => Some(*n as i64),
        Cell::Text(s) => {
            let t = s.trim().trim_end_matches('\u{a0}').trim();
            if is_empty_text(t) {
                return None;
            }
            let n: f64 = t.replace(',', ".").parse().ok()?;
            (n.is_finite() && n.fract() == 0.0).then_some(n as i64)
        }
        _ => None,
    }
}

pub fn fecha_mayoria(nac: NaiveDate) -> NaiveDate {
    NaiveDate::from_ymd_opt(nac.year() + 18, nac.month(), nac.day())
        .or_else(|| NaiveDate::from_ymd_opt(nac.year() + 18, nac.month(), 28))
        .unwrap_or(nac)
}

pub fn edad(nac: NaiveDate, hoy: NaiveDate) -> i32 {
    let mut e = hoy.year() - nac.year();
    if (hoy.month(), hoy.day()) < (nac.month(), nac.day()) {
        e -= 1;
    }
    e
}

pub fn es_dce(programa: &str) -> bool {
    let t = normalizar(programa).to_uppercase();
    t.contains("DCE") || t.contains("DIAGNOSTICO")
}

/// Derivaciones que este Centro no sigue (OPD, DAM, salud, colegio…).
pub fn es_derivacion_sin_seguimiento(programa: &str) -> bool {
    static P: OnceLock<Regex> = OnceLock::new();
    let r = re(
        &P,
        r"^(opd|dam|salud privada|hospital|unidad de salud mental|cesfam|red salud|consulta externa|colegio|chile crece contigo)\b",
    );
    r.is_match(&normalizar(programa))
}

/// Curador efectivamente asignado: un RUT o una institución.
pub fn tiene_curador_real(txt: &str) -> bool {
    static R: OnceLock<Regex> = OnceLock::new();
    re(&R, r"\d{6,8}-[\dkK]").is_match(txt) || txt.contains("Institución:")
}

/// Instituciones distintas en una celda «(RUT)NOMBRE - Institución: X#(RUT)…».
pub fn instituciones(celda: &str) -> usize {
    static R: OnceLock<Regex> = OnceLock::new();
    let r = re(&R, r"(?i)Instituci[oó]n:\s*(.+)$");
    let mut set = std::collections::BTreeSet::new();
    for entrada in celda.split('#') {
        if let Some(m) = r.captures(entrada.trim()) {
            set.insert(clave(&m[1]));
        }
    }
    set.len()
}

pub fn contiene_token(texto: &str, tokens: &[&str]) -> bool {
    let norm = normalizar(texto);
    let palabras: Vec<&str> = norm.split(|c: char| !c.is_ascii_alphanumeric()).filter(|s| !s.is_empty()).collect();
    tokens.iter().any(|t| palabras.contains(&normalizar(t).as_str()))
}

const MARCADORES_AUSENCIA_TRIBUNAL: &[&str] = &[
    "nan", "nat", "none", "null", "na", "n a", "s i", "s d", "s n", "sd", "sn",
    "sin dato", "sin datos", "sin informacion", "sin tribunal", "sin asignar",
    "sin especificar", "sin registro", "no informado", "no aplica", "no indica",
    "no especificado", "no identificado", "no disponible", "no registra",
    "ninguno", "ninguna", "desconocido", "desconocida", "indeterminado",
    "pendiente", "por definir", "por confirmar", "otro", "otros", "varios",
    "multiple", "todos", "total",
];

fn es_compuesto_ambiguo(bruto: &str) -> bool {
    if !bruto.contains(['/', '|', ';']) {
        return false;
    }
    bruto
        .split(['/', '|', ';'])
        .filter(|p| normalizar(p).bytes().any(|b| b.is_ascii_alphabetic()))
        .count()
        >= 2
}

fn normalizar_tribunal(bruto: &str) -> String {
    let sin_acentos: String = bruto
        .nfkd()
        .filter(|c| c.is_ascii())
        .map(|c| {
            let b = c.to_ascii_lowercase();
            if matches!(b, '-' | '(' | ')' | '.' | '_' | ',' | ':' | '/' | '\\' | '|' | ';') {
                ' '
            } else {
                b
            }
        })
        .collect();
    sin_acentos.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Tribunal reconocido inequívocamente (Laja, Mulchén o Tomé).
pub fn tribunal(txt: &str) -> Option<&'static str> {
    let bruto = txt.trim();
    if bruto.is_empty() || es_compuesto_ambiguo(bruto) {
        return None;
    }
    let norm = normalizar_tribunal(bruto);
    let palabras: Vec<&str> = norm
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    let mut conocido: Option<&'static str> = None;
    for (tok, nombre) in [("mulchen", "MULCHEN"), ("laja", "LAJA"), ("tome", "TOME")] {
        if palabras.contains(&tok) {
            if conocido.is_some() {
                return None;
            }
            conocido = Some(nombre);
        }
    }
    conocido
}

/// Perfil de reglas del tribunal (`LAJA`, `MULCHEN` o `TOME`), idéntico a `motor/utilidades.py::perfil_tribunal`.
/// Otros tribunales válidos usan el perfil `TOME`; vacíos, marcadores de ausencia y rótulos ambiguos devuelven `None`.
pub fn perfil_tribunal(txt: &str) -> Option<&'static str> {
    let bruto = txt.trim();
    if bruto.is_empty() || es_compuesto_ambiguo(bruto) {
        return None;
    }
    let norm = normalizar_tribunal(bruto);
    if norm.bytes().filter(|b| b.is_ascii_alphabetic()).count() < 3 {
        return None;
    }
    if MARCADORES_AUSENCIA_TRIBUNAL.contains(&norm.as_str()) {
        return None;
    }
    let palabras: Vec<&str> = norm
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    let mut conocido: Option<&'static str> = None;
    for (tok, nombre) in [("mulchen", "MULCHEN"), ("laja", "LAJA"), ("tome", "TOME")] {
        if palabras.contains(&tok) {
            if conocido.is_some() {
                return None;
            }
            conocido = Some(nombre);
        }
    }
    Some(conocido.unwrap_or("TOME"))
}

/// Clave de identidad para cruces: sin paréntesis, minúscula, espacios únicos.
pub fn historical_match(txt: &str) -> String {
    static P: OnceLock<Regex> = OnceLock::new();
    let s = re(&P, r"\(.*?\)|[()]").replace_all(txt, "");
    s.trim().to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn rut_clave(rut: &str) -> String {
    rut.to_uppercase().chars().filter(|c| c.is_ascii_digit() || *c == 'K').collect()
}

/// Conserva exclusivamente caracteres admitidos por XML 1.0 (quinta edición).
pub fn sanitizar_xml_10(txt: &str) -> String {
    txt.chars().filter(|&c| matches!(c as u32, 0x9 | 0xA | 0xD | 0x20..=0xD7FF | 0xE000..=0xFFFD | 0x10000..=0x10FFFF)).collect()
}

/// Nombre de archivo seguro.
pub fn safe_filename(txt: &str) -> String {
    let s: String = txt
        .chars()
        .map(|c| if c.is_alphanumeric() || " -_.".contains(c) { c } else { '_' })
        .collect();
    let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let s: String = s.trim_matches(['.', ' ']).chars().take(80).collect();
    let s = s.trim_end_matches(['.', ' ']);
    let base = s.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    let reservado = matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (base.len() == 4 && (base.starts_with("COM") || base.starts_with("LPT")) && matches!(base.as_bytes()[3], b'1'..=b'9'));
    if s.is_empty() { "archivo".into() }
    else if reservado { format!("_{}", s.chars().take(79).collect::<String>()) }
    else { s.to_string() }
}

/// Guardado atómico: escribe un archivo temporal único, sincroniza a disco y renombra con reintentos en Windows.
pub fn guardar_atomico(ruta: &std::path::Path, datos: &[u8]) -> Result<(), String> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};
    static CONTADOR: AtomicU64 = AtomicU64::new(0);
    if let Some(p) = ruta.parent() {
        if !p.as_os_str().is_empty() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
    }
    let seq = CONTADOR.fetch_add(1, Ordering::Relaxed);
    let ns = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let nombre = ruta.file_name().and_then(|s| s.to_str()).unwrap_or("archivo");
    let tmp = ruta.with_file_name(format!(".{nombre}.{}.{ns}.{seq}.tmp", std::process::id()));
    let escribir = (|| -> std::io::Result<()> {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(datos)?;
        f.sync_all()?;
        Ok(())
    })();
    if let Err(e) = escribir {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    con_reintentos(|| std::fs::rename(&tmp, ruta)).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })
}

/// Repite hasta 5 veces, cada 30 ms, una operación que Windows rechaza mientras otro proceso tiene el archivo
/// (errores 5, 32 y 33: antivirus, indexador o sincronización).
pub fn con_reintentos<T>(mut operacion: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    let mut intento = 0;
    loop {
        match operacion() {
            Err(e) if intento < 4
                && (matches!(e.kind(), std::io::ErrorKind::PermissionDenied | std::io::ErrorKind::WouldBlock)
                    || matches!(e.raw_os_error(), Some(5 | 32 | 33))) =>
            {
                intento += 1;
                std::thread::sleep(std::time::Duration::from_millis(30));
            }
            resultado => return resultado,
        }
    }
}

/// Mensaje de `mover_sin_reemplazar` cuando el destino ya existe.
pub const DESTINO_EXISTE: &str = "El archivo de destino ya existe; vuelve a guardar.";

/// Mueve `origen` a `destino` sin sobrescribir nunca: enlace duro (falla si el destino existe) y borrado del origen;
/// si el volumen no admite enlaces, copia a un archivo creado en exclusiva.
pub fn mover_sin_reemplazar(origen: &std::path::Path, destino: &std::path::Path) -> Result<(), String> {
    use std::io::ErrorKind::AlreadyExists;
    let fallo = |e: std::io::Error| {
        if e.kind() == AlreadyExists {
            DESTINO_EXISTE.to_string()
        } else {
            format!("No se pudo dejar el archivo en la carpeta: {e}")
        }
    };
    match con_reintentos(|| std::fs::hard_link(origen, destino)) {
        Ok(()) => {}
        Err(e) if e.kind() == AlreadyExists => return Err(fallo(e)),
        Err(_) => copiar_en_exclusiva(origen, destino).map_err(fallo)?,
    }
    // El destino ya quedó completo; un origen que no se deja borrar no invalida la copia.
    let _ = con_reintentos(|| std::fs::remove_file(origen));
    Ok(())
}

fn copiar_en_exclusiva(origen: &std::path::Path, destino: &std::path::Path) -> std::io::Result<()> {
    let mut entrada = con_reintentos(|| std::fs::File::open(origen))?;
    let mut salida = std::fs::OpenOptions::new().write(true).create_new(true).open(destino)?;
    let copia = std::io::copy(&mut entrada, &mut salida).and_then(|_| salida.sync_all());
    if copia.is_err() {
        drop(salida);
        let _ = std::fs::remove_file(destino);
    }
    copia
}

/// Ruta completa a Windows PowerShell (`%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe`).
pub fn powershell_exe() -> std::path::PathBuf {
    if let Some(root) = std::env::var_os("SystemRoot").filter(|s| !s.is_empty()) {
        std::path::PathBuf::from(root)
            .join("System32")
            .join("WindowsPowerShell")
            .join("v1.0")
            .join("powershell.exe")
    } else {
        std::path::PathBuf::from("powershell.exe")
    }
}

/// Ejecuta un proceso con salida drenada en paralelo y plazo máximo. Nunca mata procesos Office ajenos.
#[cfg(target_os = "windows")]
pub(crate) fn output_timeout(cmd: &mut std::process::Command, plazo: std::time::Duration) -> std::io::Result<std::process::Output> {
    use std::{io::{self, Read}, process::{Output, Stdio}, sync::mpsc, thread, time::{Duration, Instant}};
    let mut hijo = cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let (tx, rx) = mpsc::channel();
    fn drenar<R: Read + Send + 'static>(mut r: R, tx: mpsc::Sender<io::Result<Vec<u8>>>) {
        thread::spawn(move || {
            let mut b = Vec::new();
            let res = r.read_to_end(&mut b).map(|_| b);
            let _ = tx.send(res);
        });
    }
    let (err_tx, err_rx) = mpsc::channel();
    drenar(hijo.stdout.take().expect("stdout piped"), tx);
    drenar(hijo.stderr.take().expect("stderr piped"), err_tx);
    let limite = Instant::now() + plazo;
    let timeout = || io::Error::new(io::ErrorKind::TimedOut, "PowerShell excedió el plazo; no hay confirmación suficiente.");
    let status = loop {
        match hijo.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) if Instant::now() < limite => thread::sleep(Duration::from_millis(50)),
            Ok(None) => { let _ = hijo.kill(); let _ = hijo.wait(); return Err(timeout()); }
            Err(e) => { let _ = hijo.kill(); let _ = hijo.wait(); return Err(e); }
        }
    };
    let gracia = Duration::from_secs(2);
    let stdout = rx.recv_timeout(limite.saturating_duration_since(Instant::now()).max(gracia)).map_err(|_| timeout())??;
    let stderr = err_rx.recv_timeout(limite.saturating_duration_since(Instant::now()).max(gracia)).map_err(|_| timeout())??;
    Ok(Output { status, stdout, stderr })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn xml_y_nombres_reservados() {
        assert_eq!(sanitizar_xml_10("a\u{0}\u{b}\t\n\r\u{fffe}\u{ffff}é🌳"), "a\t\n\ré🌳");
        for n in ["CON", "prn.txt", "Aux", "nul", "COM1.xlsx", "LPT9", "COM9", "LPT1.txt", "CON .docx"] {
            assert!(safe_filename(n).starts_with('_'), "{n}");
        }
        assert_eq!(safe_filename("COM10"), "COM10");
        assert_eq!(safe_filename("Nómina normal"), "Nómina normal");
    }

    #[test]
    fn textos() {
        assert_eq!(limpiar_nombre("SOFÍA (hija) PÉREZ"), "Sofía Pérez");
        assert_eq!(prefijo_observacion("SOFÍA (hija) PÉREZ", "PRM Ñuble"), "Sofía PRM: ");
        assert_eq!(titulo_programa("PRM ÑUBLE de concepcion"), "PRM Ñuble de Concepcion");
        assert_eq!(fecha_es(NaiveDate::from_ymd_opt(2026, 5, 13).unwrap()), "13 de mayo de 2026");
        assert!(es_derivacion_sin_seguimiento("OPD Laja"));
        assert_eq!(titulo_programa_registro("AFT el Faro LAJA SAN Rosendo"), "AFT El Faro Laja San Rosendo");
        assert_eq!(titulo_programa_registro("PRM Refugio Ficticio TOMÉ"), "PRM Refugio Ficticio Tomé");
        assert_eq!(titulo_programa_registro("RTA Residencia de VIDA Familiar PARA Adolescente"), "RTA Residencia de Vida Familiar para Adolescente");
        assert_eq!(titulo_programa_registro("FAE AYUN 2 los Angeles"), "FAE Ayún 2 Los Angeles");
        assert_eq!(titulo_programa_registro("FAE ADRA los ANGELES"), "FAE ADRA Los Angeles");
        assert_eq!(titulo_programa_registro("AFT MULCHEN"), "AFT Mulchen");
        let f = |a, m, d| NaiveDate::from_ymd_opt(a, m, d).unwrap();
        assert_eq!(fecha_en_palabras(f(2026, 9, 14)), "catorce de septiembre de dos mil veintiséis");
        assert_eq!(fecha_en_palabras(f(2031, 1, 1)), "uno de enero de dos mil treinta y uno");
        assert_eq!(numero_en_palabras(121), "ciento veintiuno");
        assert_eq!(numero_en_palabras(1900), "mil novecientos");
        assert!(!es_derivacion_sin_seguimiento("PRM Laja"));
        assert_eq!(get_int(&Cell::Text("45".into())), Some(45));
        assert_eq!(get_int(&Cell::Text("4.5".into())), None);
        assert_eq!(fecha_mayoria(NaiveDate::from_ymd_opt(2008, 2, 29).unwrap()), NaiveDate::from_ymd_opt(2026, 2, 28).unwrap());
    }
}

#[cfg(test)]
thread_local! {
    /// Fecha de hoy fija para las pruebas que contrastan con Flow Python (su `date.today()` se fija en el generador).
    pub static HOY_FIJO: std::cell::Cell<Option<chrono::NaiveDate>> = const { std::cell::Cell::new(None) };
}

/// La fecha de hoy; en pruebas puede fijarse con `HOY_FIJO`.
pub fn hoy() -> chrono::NaiveDate {
    #[cfg(test)]
    if let Some(d) = HOY_FIJO.with(|c| c.get()) {
        return d;
    }
    chrono::Local::now().date_naive()
}

#[cfg(test)]
mod pruebas_mover {
    use super::*;

    #[test]
    fn mover_nunca_reemplaza_un_destino_aparecido_despues_de_comprobarlo() {
        let mut sal = [0u8; 8];
        getrandom::fill(&mut sal).unwrap();
        let carpeta = std::env::temp_dir().join(format!("flow-mover-{}", u64::from_ne_bytes(sal)));
        std::fs::create_dir_all(&carpeta).unwrap();
        let (origen, destino) = (carpeta.join("salida.tmp"), carpeta.join("copia.xlsx"));
        std::fs::write(&origen, b"nuevo").unwrap();
        assert!(!destino.exists());
        // Otro proceso crea el destino entre la comprobación y el movimiento.
        std::fs::write(&destino, b"ajeno").unwrap();
        assert_eq!(mover_sin_reemplazar(&origen, &destino), Err(DESTINO_EXISTE.to_string()));
        assert_eq!(std::fs::read(&destino).unwrap(), b"ajeno");
        assert_eq!(std::fs::read(&origen).unwrap(), b"nuevo");
        assert!(copiar_en_exclusiva(&origen, &destino).is_err());
        assert_eq!(std::fs::read(&destino).unwrap(), b"ajeno");
        std::fs::remove_file(&destino).unwrap();
        mover_sin_reemplazar(&origen, &destino).unwrap();
        assert_eq!(std::fs::read(&destino).unwrap(), b"nuevo");
        assert!(!origen.exists());
        std::fs::remove_dir_all(carpeta).unwrap();
    }
}
