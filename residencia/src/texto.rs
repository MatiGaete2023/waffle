//! Normalizaciones y similitudes. Las del comparador anterior se portan desde `Analisis_Codex.md`.

use chrono::NaiveDate;
use std::collections::BTreeSet;
use unicode_normalization::UnicodeNormalization;

/// `normalize` del comparador: sin tildes, mayúsculas, `_X000D_` como separador y signos compactados.
pub fn normalizar(s: &str) -> String {
    let base: String = s.nfkd().filter(|c| c.is_ascii()).collect::<String>().to_ascii_uppercase();
    base.replace("_X000D_", " ")
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Equivale a `clave_texto` de Waffle (`util::normalizar`): minúsculas; solo guiones, paréntesis y puntos separan.
pub fn clave_waffle(s: &str) -> String {
    let ascii: String = s.replace('\u{a0}', " ").nfkd().filter(|c| c.is_ascii()).collect();
    ascii
        .to_lowercase()
        .replace(['-', '(', ')', '.'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Nombre para cotejo: sin bloques entre paréntesis.
pub fn nombre(s: &str) -> String {
    normalizar(&sin_parentesis(s))
}

pub fn rut(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_digit() || matches!(c, 'k' | 'K')).collect::<String>().to_ascii_uppercase()
}

/// RUT apto para cotejar: al menos siete caracteres y no solo ceros. No verifica el dígito.
pub fn rut_utilizable(s: &str) -> String {
    let r = rut(s);
    if r.len() >= 7 && r.chars().any(|c| c != '0') {
        r
    } else {
        String::new()
    }
}

/// Localidades reconocidas en el nombre de un tribunal. Lista propia: la del comparador no está disponible.
const LOCALIDADES: [&str; 27] = [
    "CONCEPCION", "TALCAHUANO", "LOS ANGELES", "CHILLAN", "CORONEL", "LOTA", "TOME", "PENCO", "LAJA", "MULCHEN",
    "NACIMIENTO", "SANTA JUANA", "SANTA BARBARA", "YUMBEL", "FLORIDA", "HUALQUI", "LEBU", "ARAUCO", "CANETE",
    "CURANILAHUE", "ANGOL", "SAN CARLOS", "BULNES", "COELEMU", "QUIRIHUE", "YUNGAY", "HUALPEN",
];

/// La clave sin una comuna al final («RVA CASA CENTRAL HUALPEN» → «RVA CASA CENTRAL»), si la trae y algo queda.
pub fn sin_localidad_final(clave: &str) -> Option<String> {
    LOCALIDADES.iter().find_map(|l| {
        let resto = clave.strip_suffix(l)?.strip_suffix(' ')?.trim();
        (resto.split(' ').count() >= 2).then(|| resto.to_owned())
    })
}

/// Nacionalidad en el femenino institucional de la planilla («VENEZOLANO» → «VENEZOLANA»). `None` si el texto
/// es un sexo (FEMENINO, MASCULINO, F, M), que no corresponde a la columna L. Lo vacío queda vacío.
pub fn nacionalidad_institucional(s: &str) -> Option<String> {
    let n = normalizar(s);
    if matches!(n.as_str(), "F" | "M" | "FEMENINO" | "MASCULINO" | "MUJER" | "HOMBRE") {
        return None;
    }
    let t = s.trim().to_uppercase();
    let letras = t.chars().count();
    let femenina = if t.is_empty() {
        String::new()
    } else if n.ends_with("ES") && letras > 4 {
        // FRANCÉS → FRANCESA, INGLÉS → INGLESA, JAPONÉS → JAPONESA.
        format!("{}ESA", t.strip_suffix("ÉS").or_else(|| t.strip_suffix("ES")).unwrap_or(&t))
    } else if t.ends_with('O') && letras > 3 {
        format!("{}A", &t[..t.len() - 1])
    } else {
        t
    };
    Some(femenina)
}

pub fn tribunal(s: &str) -> String {
    let n = format!(" {} ", normalizar(s)).replace(" STA ", " SANTA ");
    LOCALIDADES
        .iter()
        .find(|l| n.contains(&format!(" {l} ")))
        .map_or_else(|| n.trim().to_owned(), |l| (*l).to_owned())
}

/// `SequenceMatcher(None, a, b).ratio()` de Python para cadenas de menos de 200 caracteres (sin *autojunk*).
pub fn similitud(a: &str, b: &str) -> f64 {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    fn coincidentes(a: &[char], b: &[char]) -> usize {
        // Bloque común más largo; ante empate, el que empieza antes en `a` y luego en `b`.
        let (mut i, mut j, mut k) = (0, 0, 0);
        let mut previo = vec![0usize; b.len() + 1];
        for (x, &ca) in a.iter().enumerate() {
            let mut actual = vec![0usize; b.len() + 1];
            for (y, &cb) in b.iter().enumerate() {
                if ca == cb {
                    let n = previo[y] + 1;
                    actual[y + 1] = n;
                    if n > k {
                        (i, j, k) = (x + 1 - n, y + 1 - n, n);
                    }
                }
            }
            previo = actual;
        }
        if k == 0 {
            return 0;
        }
        k + coincidentes(&a[..i], &b[..j]) + coincidentes(&a[i + k..], &b[j + k..])
    }
    2.0 * coincidentes(&a, &b) as f64 / (a.len() + b.len()) as f64
}

/// Palabras que no distinguen una residencia. Lista propia (la del comparador no está disponible).
const VACIAS: [&str; 8] = ["RESIDENCIA", "DE", "LA", "EL", "LOS", "LAS", "DEL", "Y"];

/// Intersección sobre unión de las palabras significativas.
pub fn similitud_palabras(a: &str, b: &str) -> f64 {
    let conjunto = |s: &str| -> BTreeSet<String> {
        normalizar(s).split(' ').filter(|p| !p.is_empty() && !VACIAS.contains(p)).map(String::from).collect()
    };
    let (a, b) = (conjunto(a), conjunto(b));
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    a.intersection(&b).count() as f64 / a.union(&b).count() as f64
}

/// Fecha civil en `DD-MM-AAAA`, `DD/MM/AA` o ISO (con o sin hora).
pub fn fecha(s: &str) -> Option<NaiveDate> {
    let s = s.trim();
    let dia = s.split(['T', ' ']).next()?;
    let partes: Vec<&str> = dia.split(['-', '/']).collect();
    let [a, b, c] = partes[..] else { return None };
    if partes.iter().any(|p| p.is_empty() || !p.bytes().all(|x| x.is_ascii_digit())) {
        return None;
    }
    let n = |p: &str| p.parse::<u32>().ok();
    let (anio, mes, d) = match (a.len(), c.len()) {
        (4, 1 | 2) => (n(a)?, n(b)?, n(c)?),
        (1 | 2, 4) => (n(c)?, n(b)?, n(a)?),
        // Año de dos cifras: la convención de `strptime` (69–99 → 1900).
        (1 | 2, 2) => (n(c)? + if n(c)? >= 69 { 1900 } else { 2000 }, n(b)?, n(a)?),
        _ => return None,
    };
    NaiveDate::from_ymd_opt(anio as i32, mes, d)
}

/// Vacío, guiones y fórmulas habituales de «sin dato».
pub fn es_marcador(s: &str) -> bool {
    matches!(
        normalizar(s).as_str(),
        "" | "SIN DATOS" | "SIN DATO" | "SIN INFORMACION" | "NO POSEE" | "NO REGISTRA" | "NO APLICA" | "N A" | "S I"
    )
}

/// Equivalencias integradas en código (para mostrarlas en la hoja `Equivalencias` del control).
pub const EQUIVALENCIAS_INTEGRADAS: &[(&str, &str)] = &[
    ("CREAD Lactantes Arrullo", "CTD Lactantes Arrullo"),
    ("RFA- Residencia Familiar AADD Chacabuco", "RFA Chacabuco"),
    ("RFA Residencia Familiar ADD Chacabuco", "RFA Chacabuco"),
    ("RFA residencia Familiar AADD Adolescencia Maipu", "RFA Maipú"),
    (
        "RTA - RESIDENCIA DE VIDA FAMILIAR PARA ADOLESCENTE",
        "RTA - RESIDENCIA DE VIDA FAMILIAR PARA ADOLESCENTES",
    ),
];

/// Clave de una residencia con las equivalencias de nombres: CREAD = CTD, las variantes de RFA
/// («RFA Residencia Familiar AADD Chacabuco» = «RFA Chacabuco») y RTA («... ADOLESCENTE» = «... ADOLESCENTES»).
pub fn residencia(s: &str) -> String {
    let n = normalizar(s);
    let mut t: Vec<&str> = n.split(' ').filter(|p| !p.is_empty()).collect();
    match t.first().copied() {
        Some("CREAD") => t[0] = "CTD",
        Some("RFA") => {
            let resto = t[1..].iter().copied().filter(|p| !matches!(*p, "RESIDENCIA" | "FAMILIAR" | "AADD" | "ADD" | "ADOLESCENCIA"));
            return std::iter::once("RFA").chain(resto).collect::<Vec<_>>().join(" ");
        }
        Some("RTA") => {
            for token in &mut t[1..] {
                if *token == "ADOLESCENTE" {
                    *token = "ADOLESCENTES";
                }
            }
        }
        _ => {}
    }
    t.join(" ")
}

/// El nombre sin los bloques entre paréntesis (con su contenido) y con espacios simples.
pub fn sin_parentesis(s: &str) -> String {
    let mut fuera = String::new();
    let mut nivel = 0usize;
    let mut abre = 0;
    for (i, c) in s.char_indices() {
        match c {
            '(' => {
                if nivel == 0 {
                    abre = i;
                    fuera.push(' ');
                }
                nivel += 1;
            }
            ')' if nivel > 0 => nivel -= 1,
            ')' => fuera.push(' '),
            _ if nivel == 0 => fuera.push(c),
            _ => {}
        }
    }
    if nivel > 0 {
        fuera.push_str(&s[abre..].replace(['(', ')'], " "));
    }
    fuera.split_whitespace().collect::<Vec<_>>().join(" ")
}
