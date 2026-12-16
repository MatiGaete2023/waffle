//! Actualización en el lugar (E-I2): una corrección llega como un `flow_rust.exe` nuevo y reemplaza al que corre, sin
//! reinstalar nada más. Flow vigila `%LOCALAPPDATA%\FlowRust\actualizaciones`; si ahí hay un `flow_rust.exe` distinto del
//! que está corriendo, avisa, y solo con el botón verifica su huella SHA-256 contra `SHA256.txt` (el que entrega la CI),
//! deja el programa en uso como `flow_rust.exe.anterior` (Windows permite renombrar un ejecutable en uso), copia el nuevo
//! en su lugar y se reinicia. La extensión de Chrome, los datos, la sesión y la configuración no se tocan: viven en otras
//! carpetas y la extensión solo cambia cuando cambia su propio código. Nada se descarga: el archivo lo deja la persona.

use sha2::{Digest, Sha256};
use std::{io::{self, Read}, path::{Path, PathBuf}};

const MAX_EXE: u64 = 256 * 1024 * 1024;
const MAX_SHA: u64 = 64 * 1024;
const MAX_SIG: u64 = 4 * 1024;

pub const NOMBRE: &str = "flow_rust.exe";
pub const NOMBRE_FIRMA: &str = "SHA256.txt.sig";

/// Estado de la firma separada (`SHA256.txt.sig`), preparada para verificación Ed25519.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EstadoFirma {
    /// No existe `SHA256.txt.sig` (modo actual sin firma).
    Ausente,
    /// Existe `SHA256.txt.sig` con formato Ed25519 válido (64 bytes crudos o 128 hex), sin clave pública configurada.
    PresenteSinClave { firma_hex: String },
    /// Verificada con la clave pública proporcionada.
    Verificada,
}

pub const AVISO_SINCRONIZANDO: &str =
    "La actualización de la carpeta adicional todavía se está sincronizando; vuelve a intentar en unos minutos.";

pub const PAUSA_SINCRONIZACION: std::time::Duration = std::time::Duration::from_secs(2);

/// Una versión nueva lista para aplicar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pendiente {
    pub ruta: PathBuf,
    pub huella: String,
    /// El commit que declara `SHA256.txt`, si lo trae.
    pub commit: String,
    /// U13/D12: por qué esta entrega íntegra no se anuncia como nueva (anterior, de otro repositorio o canal, Debug o
    /// sin secuencia). `None`: es posterior y se anuncia. Se lista en Ajustes y se puede aplicar a mano.
    pub ignorada: Option<String>,
    /// Hay `SHA256.txt.sig`, pero se lee sin verificación criptográfica (no hay clave configurada).
    pub firma_sin_verificar: bool,
}

/// Repositorio de las entregas de Flow Rust.
pub const REPO: &str = "MatiGaete2023/waffle";

/// D12: identidad ordenable de una compilación. La CI la incrusta (`GITHUB_RUN_NUMBER`, `GITHUB_REF_NAME`,
/// `GITHUB_REPOSITORY`, `GITHUB_SHA` y la fecha del commit en `FLOW_BUILD_FECHA`); una compilación local queda con
/// secuencia 0 y no ofrece ni bloquea por orden.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Identidad {
    pub repo: String,
    pub canal: String,
    pub secuencia: u64,
    pub commit: String,
    pub fecha: String,
    pub release: bool,
}

/// Identidad del programa en uso.
pub fn identidad_propia() -> Identidad {
    Identidad {
        repo: option_env!("GITHUB_REPOSITORY").unwrap_or("").into(),
        canal: option_env!("GITHUB_REF_NAME").unwrap_or("").into(),
        secuencia: option_env!("GITHUB_RUN_NUMBER").and_then(|n| n.parse().ok()).unwrap_or(0),
        commit: option_env!("GITHUB_SHA").unwrap_or("").into(),
        fecha: option_env!("FLOW_BUILD_FECHA").unwrap_or("").into(),
        release: !cfg!(debug_assertions),
    }
}

/// `SHA256.txt`: huella, commit y, desde B8, `repo=`, `canal=`, `secuencia=`, `modalidad=` y `fecha=`. El programa
/// anterior ignora esas líneas (no empiezan con una huella), así la entrega nueva se aplica sin reinstalar.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Manifiesto {
    pub huella: Option<String>,
    pub commit: String,
    pub repo: Option<String>,
    pub canal: Option<String>,
    pub secuencia: Option<u64>,
    /// `release` o `debug`; también `debug` si la huella declara `flow_rust.exe (debug)`.
    pub modalidad: Option<String>,
}

impl Manifiesto {
    pub fn debug(&self) -> bool {
        self.modalidad.as_deref() == Some("debug")
    }
}

/// Qué entregas se anuncian: la identidad del programa en uso y si la persona pidió en Ajustes ver también las de
/// desarrollo (Debug, sin secuencia o de otro canal), como antes de B8.
#[derive(Clone, Debug, Default)]
pub struct Politica {
    pub propia: Identidad,
    pub desarrollo: bool,
}

impl Politica {
    pub fn de_este_programa(desarrollo: bool) -> Self {
        Self { propia: identidad_propia(), desarrollo }
    }
}

/// D12: motivo para no anunciar una entrega íntegra, o `None` si es posterior a la instalada. Nunca se anuncia una
/// regresión: la novedad la da la secuencia, no que la huella sea distinta.
pub fn motivo_para_ignorar(m: &Manifiesto, politica: &Politica) -> Option<String> {
    if politica.desarrollo {
        return None;
    }
    if let Some(repo) = m.repo.as_deref().filter(|r| *r != REPO) {
        return Some(format!("es de otro repositorio ({repo})."));
    }
    if m.debug() {
        return Some("es una compilación de depuración (Debug).".into());
    }
    let Some(secuencia) = m.secuencia else {
        return Some("entrega no ordenable: su SHA256.txt no declara secuencia (entrega anterior a esta versión).".into());
    };
    let propia = &politica.propia;
    if let Some(canal) = m.canal.as_deref().filter(|c| !propia.canal.is_empty() && *c != propia.canal) {
        return Some(format!("es de otro canal ({canal})."));
    }
    if propia.secuencia == 0 {
        return Some("el programa en uso es una compilación local sin secuencia; no se puede ordenar.".into());
    }
    if secuencia <= propia.secuencia {
        return Some(format!("es anterior o igual a la instalada (secuencia {secuencia}, instalada {}).", propia.secuencia));
    }
    None
}

/// Carpeta donde se deja el ejecutable nuevo.
pub fn carpeta() -> PathBuf {
    flow_rust::descargador::extension::carpeta_base().join("actualizaciones")
}

pub fn huella(ruta: &Path) -> Result<String, String> {
    huella_archivo(ruta, false)
}

fn huella_archivo(ruta: &Path, mz: bool) -> Result<String, String> {
    let mut f = std::fs::File::open(ruta).map_err(|e| format!("No se pudo leer {}: {e}", ruta.display()))?;
    let mut sha = Sha256::new();
    let prefijo = if mz {
        let mut bytes = [0; 2];
        if f.read_exact(&mut bytes).is_err() || &bytes != b"MZ" {
            return Err(format!("{NOMBRE} no parece un ejecutable de Windows; vuelve a copiarlo desde la entrega de la CI."));
        }
        sha.update(bytes);
        2
    } else { 0 };
    let n = io::copy(&mut f.take(MAX_EXE - prefijo + 1), &mut sha)
        .map_err(|e| format!("No se pudo calcular la huella: {e}"))?;
    if n + prefijo > MAX_EXE {
        return Err("El ejecutable supera el límite de 256 MiB.".into());
    }
    Ok(crate::trabajo::hex(&sha.finalize()))
}

/// `SHA256.txt` de la CI: «<huella>  flow_rust.exe (…)» y una línea «commit <sha>».
fn declarada_archivo(ruta: &Path) -> (Option<String>, String) {
    let m = manifiesto_archivo(ruta);
    (m.huella, m.commit)
}

/// `SHA256.txt` completo (D12). Dos huellas distintas lo invalidan entero.
pub fn manifiesto_archivo(ruta: &Path) -> Manifiesto {
    let mut texto = String::new();
    let Ok(f) = std::fs::File::open(ruta) else { return Manifiesto::default() };
    if f.take(MAX_SHA + 1).read_to_string(&mut texto).is_err() || texto.len() as u64 > MAX_SHA {
        return Manifiesto::default();
    }
    let mut m = Manifiesto::default();
    let mut debug_nombre = false;
    for linea in texto.trim_start_matches('\u{feff}').lines() {
        if let Some((clave, valor)) = linea.trim().split_once('=').filter(|(k, _)| !k.contains(char::is_whitespace)) {
            let valor = valor.trim().to_string();
            match clave {
                "repo" => m.repo = Some(valor),
                "canal" => m.canal = Some(valor),
                "secuencia" => m.secuencia = valor.parse().ok(),
                "modalidad" => m.modalidad = Some(valor.to_lowercase()),
                _ => {}
            }
            continue;
        }
        let mut partes = linea.split_whitespace();
        let Some(h) = partes.next() else { continue };
        if h.len() != 64 || !h.bytes().all(|b| b.is_ascii_hexdigit()) { continue; }
        let resto = partes.collect::<Vec<_>>().join(" ");
        if !resto.is_empty() && !matches!(resto.trim_start_matches('*'), "flow_rust.exe" | "flow_rust.exe (debug)") {
            continue;
        }
        debug_nombre |= resto.ends_with("(debug)");
        let h = h.to_lowercase();
        if m.huella.as_ref().is_some_and(|previa| previa != &h) { return Manifiesto::default(); }
        m.huella = Some(h);
    }
    m.commit = texto.lines().find_map(|l| l.strip_prefix("commit ")).map(|c| c.trim().to_string()).unwrap_or_default();
    if m.modalidad.is_none() && debug_nombre {
        m.modalidad = Some("debug".into());
    }
    m
}

fn declarada(carpeta: &Path) -> (Option<String>, String) {
    declarada_archivo(&carpeta.join("SHA256.txt"))
}

fn rechazar_enlace_o_especial(ruta: &Path, permitir_ausente: bool) -> Result<bool, String> {
    match std::fs::symlink_metadata(ruta) {
        Ok(meta) => {
            #[cfg(windows)]
            let es_reparse = {
                use std::os::windows::fs::MetadataExt;
                meta.file_attributes() & 0x0400 != 0
            };
            #[cfg(not(windows))]
            let es_reparse = false;
            if meta.file_type().is_symlink() || es_reparse || !meta.file_type().is_file() {
                return Err(format!(
                    "Se rechazó la actualización porque {} es un enlace o no es un archivo regular.",
                    ruta.display()
                ));
            }
            Ok(true)
        }
        Err(e) if permitir_ausente && e.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(format!("No se pudo inspeccionar {}: {e}", ruta.display())),
    }
}

fn decodificar_firma_ed25519(crudo: &[u8]) -> Result<[u8; 64], String> {
    if crudo.len() == 64 {
        let mut out = [0u8; 64];
        out.copy_from_slice(crudo);
        return Ok(out);
    }
    let texto = std::str::from_utf8(crudo)
        .map_err(|_| "SHA256.txt.sig no tiene un formato de firma Ed25519 válido.".to_string())?
        .trim_start_matches('\u{feff}')
        .trim();
    if texto.len() != 128 || !texto.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("SHA256.txt.sig no tiene un formato de firma Ed25519 válido (64 bytes o 128 hex).".into());
    }
    let mut out = [0u8; 64];
    for i in 0..64 {
        out[i] = u8::from_str_radix(&texto[i * 2..i * 2 + 2], 16)
            .map_err(|_| "SHA256.txt.sig contiene caracteres hexadecimales inválidos.".to_string())?;
    }
    Ok(out)
}

/// Gancho de verificación de firma separada (`SHA256.txt.sig`) preparado para Ed25519.
/// Valida tipo de archivo regular, tamaño acotado y formato (64 bytes crudos o 128 hex); si se entrega un verificador
/// criptográfico, valida la firma contra el contenido de `SHA256.txt`.
pub fn verificar_firma_opcional(
    carpeta: &Path,
    verificador: Option<&dyn Fn(&[u8], &[u8; 64]) -> bool>,
) -> Result<EstadoFirma, String> {
    let ruta_firma = carpeta.join(NOMBRE_FIRMA);
    if !rechazar_enlace_o_especial(&ruta_firma, true)? {
        return Ok(EstadoFirma::Ausente);
    }
    let f = std::fs::File::open(&ruta_firma)
        .map_err(|e| format!("No se pudo leer {}: {e}", ruta_firma.display()))?;
    let mut crudo = Vec::new();
    f.take(MAX_SIG + 1)
        .read_to_end(&mut crudo)
        .map_err(|e| format!("No se pudo leer {}: {e}", ruta_firma.display()))?;
    if crudo.len() as u64 > MAX_SIG {
        return Err("SHA256.txt.sig supera el tamaño permitido.".into());
    }
    let firma = decodificar_firma_ed25519(&crudo)?;
    if let Some(verificar) = verificador {
        let ruta_sha = carpeta.join("SHA256.txt");
        rechazar_enlace_o_especial(&ruta_sha, false)?;
        let f_sha = std::fs::File::open(&ruta_sha)
            .map_err(|e| format!("No se pudo leer {}: {e}", ruta_sha.display()))?;
        let mut sha_bytes = Vec::new();
        f_sha
            .take(MAX_SHA + 1)
            .read_to_end(&mut sha_bytes)
            .map_err(|e| format!("No se pudo leer {}: {e}", ruta_sha.display()))?;
        if sha_bytes.len() as u64 > MAX_SHA {
            return Err("SHA256.txt supera el tamaño permitido.".into());
        }
        if !verificar(&sha_bytes, &firma) {
            return Err("La firma criptográfica en SHA256.txt.sig no es válida.".into());
        }
        return Ok(EstadoFirma::Verificada);
    }
    Ok(EstadoFirma::PresenteSinClave { firma_hex: crate::trabajo::hex(&firma) })
}

/// La versión que espera en `carpeta`, si la hay y difiere del programa que corre (`actual`), con la política del
/// programa en uso (sin la opción de desarrollo).
#[cfg(test)]
pub fn buscar(carpeta: &Path, actual: &Path) -> Result<Option<Pendiente>, String> {
    buscar_con(carpeta, actual, &Politica::de_este_programa(false))
}

/// `buscar` con una política explícita. Una entrega íntegra que no es posterior vuelve con `ignorada` (no se anuncia).
pub fn buscar_con(carpeta: &Path, actual: &Path, politica: &Politica) -> Result<Option<Pendiente>, String> {
    let nuevo = carpeta.join(NOMBRE);
    if !nuevo.is_file() {
        return Ok(None);
    }
    let h = huella_archivo(&nuevo, true)?;
    let m = manifiesto_archivo(&carpeta.join("SHA256.txt"));
    if m.huella.as_deref() != Some(h.as_str()) {
        return Err("Falta SHA256.txt válido o la huella de la actualización no coincide: no se aplicó.".into());
    }
    // La firma opcional se lee sin clave: no autentica la entrega (sin verificación criptográfica).
    let firma = verificar_firma_opcional(carpeta, None)?;
    if huella(actual).is_ok_and(|a| a == h) {
        return Ok(None);
    }
    let ignorada = motivo_para_ignorar(&m, politica);
    Ok(Some(Pendiente {
        ruta: nuevo,
        huella: h,
        commit: m.commit,
        ignorada,
        firma_sin_verificar: matches!(firma, EstadoFirma::PresenteSinClave { .. }),
    }))
}

/// Comprueba si el archivo está disponible localmente (no es un marcador de solo nube de OneDrive)
/// y se puede abrir para lectura.
#[cfg(windows)]
fn archivo_disponible_localmente(ruta: &Path) -> bool {
    use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
    if let Ok(meta) = std::fs::metadata(ruta) {
        let attrs = meta.file_attributes();
        // FILE_ATTRIBUTE_OFFLINE (0x1000)
        // FILE_ATTRIBUTE_RECALL_ON_OPEN (0x00040000)
        // FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS (0x00400000)
        if attrs & (0x1000 | 0x0004_0000 | 0x0040_0000) != 0 {
            return false;
        }
    }
    std::fs::OpenOptions::new().read(true).share_mode(0).open(ruta).is_ok()
}

#[cfg(not(windows))]
fn archivo_disponible_localmente(ruta: &Path) -> bool {
    std::fs::File::open(ruta).is_ok()
}

/// Comprueba que el tamaño y la fecha de modificación del archivo permanezcan estables entre dos lecturas.
fn verificar_estabilidad(ruta: &Path, pausa: std::time::Duration) -> bool {
    let Ok(m1) = std::fs::metadata(ruta) else { return false };
    let len1 = m1.len();
    let mod1 = m1.modified().ok();
    if !pausa.is_zero() {
        std::thread::sleep(pausa);
    }
    let Ok(m2) = std::fs::metadata(ruta) else { return false };
    let len2 = m2.len();
    let mod2 = m2.modified().ok();
    len1 == len2 && mod1 == mod2
}

/// Copia `flow_rust.exe` y `SHA256.txt` desde la carpeta adicional a la carpeta fija
/// usando archivos temporales y renombrado atómico para no sobrescribir a medias.
fn copiar_de_adicional_a_fija(
    fija: &Path,
    exe_origen: &Path,
    sha_origen: &Path,
    huella_esperada: &str,
) -> Result<(), String> {
    std::fs::create_dir_all(fija)
        .map_err(|e| format!("No se pudo crear la carpeta fija de actualizaciones {}: {e}", fija.display()))?;

    // Directorio exclusivo en el mismo volumen; no borrar temporales de otros procesos.
    let mut nonce = [0u8; 16];
    getrandom::fill(&mut nonce).map_err(|e| format!("No se pudo generar un temporal: {e}"))?;
    let transaccion = fija.join(format!(".flow-actualizacion-{}", crate::trabajo::hex(&nonce)));
    std::fs::create_dir(&transaccion).map_err(|e| format!("No se pudo crear el temporal: {e}"))?;
    let tmp_exe = transaccion.join("nuevo.exe");
    let tmp_sha = transaccion.join("nuevo.sha");
    let copia = (|| -> Result<(), String> {
        copiar_limitado(exe_origen, &tmp_exe, MAX_EXE)?;
        if huella_archivo(&tmp_exe, true)? != huella_esperada {
            return Err(AVISO_SINCRONIZANDO.into());
        }
        copiar_limitado(sha_origen, &tmp_sha, MAX_SHA)?;
        if declarada_archivo(&tmp_sha).0.as_deref() != Some(huella_esperada) {
            return Err(AVISO_SINCRONIZANDO.into());
        }
        publicar_pareja(fija, &transaccion, |a, b| std::fs::rename(a, b))
    })();
    // Si la restauración falla, conservar respaldos y su ubicación para recuperación manual.
    for p in [&tmp_exe, &tmp_sha] {
        let _ = std::fs::remove_file(p);
    }
    let _ = std::fs::remove_dir(&transaccion);
    copia
}

fn copiar_limitado(origen: &Path, destino: &Path, max: u64) -> Result<(), String> {
    let f = std::fs::File::open(origen).map_err(|e| format!("No se pudo abrir {}: {e}", origen.display()))?;
    let mut out = std::fs::OpenOptions::new().write(true).create_new(true).open(destino)
        .map_err(|e| format!("No se pudo crear {}: {e}", destino.display()))?;
    let n = io::copy(&mut f.take(max + 1), &mut out).map_err(|e| format!("No se pudo copiar: {e}"))?;
    if n > max { return Err("La actualización excede el límite de tamaño.".into()); }
    out.sync_all().map_err(|e| format!("No se pudo guardar la copia: {e}"))
}

// Separa respaldo y publicación para poder inyectar fallos de renombrado en pruebas.
fn publicar_pareja(
    fija: &Path,
    transaccion: &Path,
    mut mover: impl FnMut(&Path, &Path) -> io::Result<()>,
) -> Result<(), String> {
    let destinos = [fija.join(NOMBRE), fija.join("SHA256.txt")];
    let respaldos = [transaccion.join("previo.exe"), transaccion.join("previo.sha")];
    let nuevos = [transaccion.join("nuevo.exe"), transaccion.join("nuevo.sha")];
    let mut respaldado = [false; 2];
    let mut publicado = [false; 2];
    let operacion = (|| -> io::Result<()> {
        // Retirar primero la huella: nunca ofrecer una pareja parcialmente publicada.
        for i in [1, 0] {
            match std::fs::symlink_metadata(&destinos[i]) {
                Ok(m) if m.file_type().is_file() => {
                    mover(&destinos[i], &respaldos[i])?;
                    respaldado[i] = true;
                }
                Ok(_) => return Err(io::Error::other("Destino de actualización no es un archivo regular")),
                Err(e) if e.kind() == io::ErrorKind::NotFound => {},
                Err(e) => return Err(e),
            }
        }
        for i in [0, 1] {
            mover(&nuevos[i], &destinos[i])?;
            publicado[i] = true;
        }
        Ok(())
    })();
    if let Err(e) = operacion {
        let mut fallos = Vec::new();
        for i in [1, 0] {
            if publicado[i] {
                if let Err(e) = mover(&destinos[i], &nuevos[i]) { fallos.push(e.to_string()); }
            }
        }
        for i in [0, 1] {
            if respaldado[i] {
                if destinos[i].exists() {
                    fallos.push(format!("Destino ocupado: {}", destinos[i].display()));
                } else if let Err(e) = mover(&respaldos[i], &destinos[i]) { fallos.push(e.to_string()); }
            }
        }
        if !fallos.is_empty() {
            return Err(format!("No se pudo publicar: {e}. Restauración incompleta en {}: {}", transaccion.display(), fallos.join("; ")));
        }
        return Err(format!("No se pudo publicar la actualización; se restauró el estado previo: {e}"));
    }
    for i in [0, 1] {
        if respaldado[i] { let _ = std::fs::remove_file(&respaldos[i]); }
    }
    Ok(())
}

/// Busca en la carpeta fija y, si está configurada, en la adicional con una pausa configurable para la verificación de sincronización.
#[cfg(test)]
pub fn buscar_con_adicional_pausa(
    fija: &Path,
    adicional: Option<&Path>,
    actual: &Path,
    pausa: std::time::Duration,
) -> Result<Option<Pendiente>, String> {
    buscar_con_adicional_politica(fija, adicional, actual, pausa, &Politica::de_este_programa(false))
}

/// `buscar_con_adicional_pausa` con la política de Ajustes.
pub fn buscar_con_adicional_politica(
    fija: &Path,
    adicional: Option<&Path>,
    actual: &Path,
    pausa: std::time::Duration,
    politica: &Politica,
) -> Result<Option<Pendiente>, String> {
    if let Some(adicional) = adicional.filter(|p| !p.as_os_str().is_empty()) {
        let nuevo_adicional = adicional.join(NOMBRE);
        if nuevo_adicional.is_file() {
            let h_actual = huella(actual).ok();

            // (c) Verificar si el archivo se puede abrir en lectura exclusiva y no es marcador sólo en la nube
            if !archivo_disponible_localmente(&nuevo_adicional) {
                return Err(AVISO_SINCRONIZANDO.into());
            }

            // (b) Verificar si el tamaño o fecha de modificación cambió entre dos lecturas separadas por al menos 2s
            if !verificar_estabilidad(&nuevo_adicional, pausa) {
                return Err(AVISO_SINCRONIZANDO.into());
            }

            let h_nuevo = huella_archivo(&nuevo_adicional, true)?;

            // (a) Falta SHA256.txt o no coincide
            let sha_adicional = adicional.join("SHA256.txt");
            if !sha_adicional.is_file() {
                return Err(AVISO_SINCRONIZANDO.into());
            }
            let (esperada, _) = declarada(adicional);
            if esperada.as_deref() != Some(&h_nuevo) {
                return Err(AVISO_SINCRONIZANDO.into());
            }

            if h_actual.as_deref() == Some(h_nuevo.as_str()) {
                return buscar_con(fija, actual, politica);
            }

            // Copiar a la fija (por temporal y renombrado, nunca sobrescribe a medias)
            copiar_de_adicional_a_fija(fija, &nuevo_adicional, &sha_adicional, &h_nuevo)?;
        }
    }

    buscar_con(fija, actual, politica)
}

/// Busca en la carpeta fija (%LOCALAPPDATA%\FlowRust\actualizaciones) y, si está configurada, en la adicional.
pub fn buscar_con_adicional(
    fija: &Path,
    adicional: Option<&Path>,
    actual: &Path,
    desarrollo: bool,
) -> Result<Option<Pendiente>, String> {
    buscar_con_adicional_politica(fija, adicional, actual, PAUSA_SINCRONIZACION, &Politica::de_este_programa(desarrollo))
}

fn anterior_de(actual: &Path) -> PathBuf {
    let nombre = actual.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| NOMBRE.into());
    actual.with_file_name(format!("{nombre}.anterior"))
}

fn anterior_bak_de(actual: &Path) -> PathBuf {
    let nombre = actual.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| NOMBRE.into());
    actual.with_file_name(format!("{nombre}.anterior.bak"))
}

/// La copia del programa anterior, si existe (para volver atrás).
pub fn anterior(actual: &Path) -> Option<PathBuf> {
    Some(anterior_de(actual)).filter(|p| p.is_file())
}

/// Actualización aplicada: la copia del programa anterior y, si algo secundario no se pudo hacer, un aviso.
#[derive(Debug)]
pub struct Aplicada {
    /// Copia del programa reemplazado (`volver` la recupera).
    #[allow(dead_code)]
    pub anterior: PathBuf,
    pub aviso: Option<String>,
}

/// Archivo donde queda el aviso de una actualización para mostrarlo tras reiniciar.
const AVISO_PENDIENTE: &str = "aviso.txt";

pub fn guardar_aviso(carpeta: &Path, aviso: &str) -> io::Result<()> {
    std::fs::create_dir_all(carpeta)?;
    crate::util::guardar_atomico(&carpeta.join(AVISO_PENDIENTE), aviso.as_bytes()).map_err(io::Error::other)
}

/// El aviso pendiente, una sola vez.
pub fn tomar_aviso(carpeta: &Path) -> Option<String> {
    let ruta = carpeta.join(AVISO_PENDIENTE);
    let aviso = std::fs::read_to_string(&ruta).ok()?;
    let _ = std::fs::remove_file(ruta);
    Some(aviso).filter(|a| !a.trim().is_empty())
}

/// Reemplaza `actual` por la versión pendiente. Si algo falla antes de terminar, el programa queda como estaba.
pub fn aplicar(p: &Pendiente, actual: &Path) -> Result<Aplicada, String> {
    aplicar_con(p, actual, |a, b| std::fs::rename(a, b))
}

fn aplicar_con(
    p: &Pendiente,
    actual: &Path,
    mut mover: impl FnMut(&Path, &Path) -> io::Result<()>,
) -> Result<Aplicada, String> {
    rechazar_enlace_o_especial(&p.ruta, false)?;
    rechazar_enlace_o_especial(actual, false)?;
    if huella_archivo(&p.ruta, true)? != p.huella ||
        p.ruta.parent().and_then(|dir| declarada(dir).0).as_deref() != Some(p.huella.as_str()) {
        return Err("La actualización cambió después de verificarse; vuelve a buscarla.".into());
    }
    if let Some(carpeta) = p.ruta.parent() {
        verificar_firma_opcional(carpeta, None)?;
    }
    let anterior = anterior_de(actual);
    let anterior_bak = anterior_bak_de(actual);
    let habia_anterior = rechazar_enlace_o_especial(&anterior, true)?;
    if rechazar_enlace_o_especial(&anterior_bak, true)? {
        let _ = std::fs::remove_file(&anterior_bak);
    }
    let sin_permiso = |e: std::io::Error| {
        format!("No se pudo reemplazar el programa en {}: {e}. Mueve Flow a una carpeta propia, por ejemplo %LOCALAPPDATA%\\FlowRust.", actual.display())
    };
    if habia_anterior {
        mover(&anterior, &anterior_bak).map_err(sin_permiso)?;
    }
    if let Err(e) = mover(actual, &anterior) {
        if habia_anterior {
            let _ = mover(&anterior_bak, &anterior);
        }
        return Err(sin_permiso(e));
    }
    let mut restaurar = |motivo: String| {
        let _ = std::fs::remove_file(actual);
        let _ = mover(&anterior, actual);
        if habia_anterior {
            let _ = mover(&anterior_bak, &anterior);
        }
        motivo
    };
    if let Err(e) = copiar_limitado(&p.ruta, actual, MAX_EXE) {
        return Err(restaurar(format!("No se pudo copiar la actualización: {e}")));
    }
    if huella(actual).ok().as_deref() != Some(p.huella.as_str()) {
        return Err(restaurar("La copia del programa nuevo no coincide con la verificada; se conservó el anterior.".into()));
    }
    if habia_anterior {
        let _ = std::fs::remove_file(&anterior_bak);
    }
    // La actualización ya aplicada se guarda aparte para que no se vuelva a ofrecer.
    let aviso = p.ruta.parent().and_then(|carpeta| archivar(p, carpeta, &mut mover).err()).map(|e| {
        format!("La actualización se aplicó, pero no se pudo archivar en «aplicadas» ({e}). Puedes borrar ese archivo de la carpeta de actualizaciones.")
    });
    Ok(Aplicada { anterior, aviso })
}

fn archivar(p: &Pendiente, carpeta: &Path, mover: &mut impl FnMut(&Path, &Path) -> io::Result<()>) -> io::Result<()> {
    let aplicadas = carpeta.join("aplicadas");
    std::fs::create_dir_all(&aplicadas)?;
    let corto = &p.huella[..8.min(p.huella.len())];
    let mut pendientes = vec![
        (p.ruta.clone(), aplicadas.join(format!("flow_rust-{corto}.exe"))),
        (carpeta.join("SHA256.txt"), aplicadas.join(format!("SHA256-{corto}.txt"))),
    ];
    let firma = carpeta.join(NOMBRE_FIRMA);
    if firma.is_file() {
        pendientes.push((firma, aplicadas.join(format!("SHA256-{corto}.txt.sig"))));
    }
    // Se intentan todos aunque uno falle; se informa el primer error.
    let mut resultado = Ok(());
    for (origen, destino) in pendientes {
        let movido = crate::util::con_reintentos(|| mover(&origen, &destino));
        resultado = resultado.and(movido);
    }
    resultado
}

/// Intercambia el programa actual con la copia anterior.
pub fn volver(actual: &Path) -> Result<(), String> {
    let anterior = anterior_de(actual);
    if !anterior.is_file() {
        return Err("No hay una versión anterior guardada.".into());
    }
    intercambiar(actual, &anterior, |a, b| std::fs::rename(a, b))
}

fn intercambiar(actual: &Path, anterior: &Path, mut mover: impl FnMut(&Path, &Path) -> io::Result<()>) -> Result<(), String> {
    let nombre = actual.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| NOMBRE.into());
    let temporal = actual.with_file_name(format!("{nombre}.intercambio"));
    if std::fs::symlink_metadata(&temporal).is_ok() {
        return Err("Hay un intercambio previo pendiente de recuperación; no se sobrescribió.".into());
    }
    let mut paso = |a: &Path, b: &Path| mover(a, b).map_err(|e| format!("No se pudo volver a la versión anterior: {e}"));
    paso(actual, &temporal)?;
    if let Err(e) = paso(anterior, actual) {
        return match paso(&temporal, actual) {
            Ok(()) => Err(e),
            Err(r) => Err(format!("{e}; restauración fallida: {r}; respaldo en {}", temporal.display())),
        };
    }
    if let Err(e) = paso(&temporal, anterior) {
        // Deshacer en orden inverso, sin destruir ninguna de las dos versiones.
        if let Err(r) = paso(actual, anterior) {
            return Err(format!("{e}; restauración fallida: {r}; respaldo en {}", temporal.display()));
        }
        if let Err(r) = paso(&temporal, actual) {
            return Err(format!("{e}; restauración fallida: {r}; respaldo en {}", temporal.display()));
        }
        return Err(e);
    }
    Ok(())
}

/// Abre el programa que quedó en `actual` (el nuevo) para que continúe el trabajo.
pub fn reiniciar(actual: &Path) -> Result<(), String> {
    std::process::Command::new(actual).spawn().map(|_| ()).map_err(|e| format!("No se pudo reiniciar Flow: {e}"))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn carpeta_temporal(nombre: &str) -> PathBuf {
        let c = std::env::temp_dir().join(format!("flow-actualizacion-{}-{nombre}", std::process::id()));
        let _ = std::fs::remove_dir_all(&c);
        std::fs::create_dir_all(&c).unwrap();
        c
    }

    fn exe(ruta: &Path, contenido: &str) {
        std::fs::write(ruta, format!("MZ{contenido}")).unwrap();
    }

    /// Un archivado que falla no deshace la actualización: se informa como aviso, que se muestra una vez.
    #[test]
    fn un_archivado_que_falla_produce_el_aviso() {
        let base = carpeta_temporal("archivado");
        let (programa, nuevas) = (base.join("programa"), base.join("actualizaciones"));
        std::fs::create_dir_all(&programa).unwrap();
        std::fs::create_dir_all(&nuevas).unwrap();
        let actual = programa.join(NOMBRE);
        exe(&actual, "viejo");
        let nuevo = nuevas.join(NOMBRE);
        exe(&nuevo, "nuevo");
        std::fs::write(nuevas.join("SHA256.txt"), format!("{}  {NOMBRE}\n", huella(&nuevo).unwrap())).unwrap();
        let pendiente = buscar(&nuevas, &actual).unwrap().unwrap();
        let mut intentos = 0;
        let aplicada = aplicar_con(&pendiente, &actual, |a, b| {
            if b.components().any(|c| c.as_os_str() == "aplicadas") {
                intentos += 1;
                return Err(io::Error::from(io::ErrorKind::PermissionDenied));
            }
            std::fs::rename(a, b)
        })
        .unwrap();
        assert_eq!(std::fs::read(&actual).unwrap(), b"MZnuevo");
        assert!(aplicada.anterior.is_file());
        assert_eq!(intentos, 10, "dos archivos, cinco intentos cada uno");
        let aviso = aplicada.aviso.unwrap();
        assert!(aviso.contains("no se pudo archivar"), "{aviso}");
        guardar_aviso(&nuevas, &aviso).unwrap();
        assert_eq!(tomar_aviso(&nuevas).as_deref(), Some(aviso.as_str()));
        assert_eq!(tomar_aviso(&nuevas), None);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn la_actualizacion_reemplaza_el_programa_y_deja_el_anterior() {
        let base = carpeta_temporal("aplica");
        let (programa, nuevas) = (base.join("programa"), base.join("actualizaciones"));
        std::fs::create_dir_all(&programa).unwrap();
        std::fs::create_dir_all(&nuevas).unwrap();
        let actual = programa.join(NOMBRE);
        exe(&actual, "version vieja");
        // Sin nada en la carpeta no hay aviso.
        assert_eq!(buscar(&nuevas, &actual).unwrap(), None);
        exe(&nuevas.join(NOMBRE), "version nueva");
        let h = huella(&nuevas.join(NOMBRE)).unwrap();
        std::fs::write(nuevas.join("SHA256.txt"), format!("{h}  flow_rust.exe (debug)\ncommit abc1234\n")).unwrap();
        let pendiente = buscar(&nuevas, &actual).unwrap().expect("hay una versión nueva");
        assert_eq!((pendiente.huella.as_str(), pendiente.commit.as_str()), (h.as_str(), "abc1234"));
        // Buscar no cambia nada: solo avisa.
        assert_eq!(std::fs::read(&actual).unwrap(), b"MZversion vieja");
        let anterior = aplicar(&pendiente, &actual).unwrap().anterior;
        assert_eq!(std::fs::read(&actual).unwrap(), b"MZversion nueva");
        assert_eq!(std::fs::read(&anterior).unwrap(), b"MZversion vieja");
        assert!(!nuevas.join(NOMBRE).exists(), "la actualización aplicada no se vuelve a ofrecer");
        assert!(nuevas.join("aplicadas").is_dir());
        assert_eq!(buscar(&nuevas, &actual).unwrap(), None);
        // Volver atrás intercambia los dos y se puede repetir.
        volver(&actual).unwrap();
        assert_eq!(std::fs::read(&actual).unwrap(), b"MZversion vieja");
        volver(&actual).unwrap();
        assert_eq!(std::fs::read(&actual).unwrap(), b"MZversion nueva");
        let _ = std::fs::remove_dir_all(&base);
    }

    /// T14 (U13, D12, H30): solo se anuncia una entrega Release del mismo repositorio y canal con secuencia mayor; una
    /// anterior, igual, legada, ajena o Debug queda «ignorada» con su motivo; la integridad se verifica como antes.
    #[test]
    fn t14_solo_se_anuncian_entregas_posteriores() {
        let base = carpeta_temporal("t14");
        let nuevas = base.join("actualizaciones");
        std::fs::create_dir_all(&nuevas).unwrap();
        let actual = base.join(NOMBRE);
        exe(&actual, "instalada");
        exe(&nuevas.join(NOMBRE), "candidata");
        let h = huella(&nuevas.join(NOMBRE)).unwrap();
        let politica = Politica {
            propia: Identidad { repo: REPO.into(), canal: "estudio/x".into(), secuencia: 50, release: true, ..Default::default() },
            desarrollo: false,
        };
        let manifiesto = |extra: &str| std::fs::write(nuevas.join("SHA256.txt"), format!("{h}  flow_rust.exe\ncommit abc1234\n{extra}")).unwrap();
        let motivo = |pol: &Politica| buscar_con(&nuevas, &actual, pol).unwrap().expect("candidata íntegra").ignorada;
        manifiesto("repo=MatiGaete2023/waffle\ncanal=estudio/x\nsecuencia=51\nmodalidad=release\n");
        assert_eq!(motivo(&politica), None, "mayor ⇒ se anuncia");
        manifiesto("repo=MatiGaete2023/waffle\ncanal=estudio/x\nsecuencia=49\nmodalidad=release\n");
        assert!(motivo(&politica).unwrap().contains("anterior o igual"), "menor ⇒ regresión, no se anuncia");
        manifiesto("repo=MatiGaete2023/waffle\ncanal=estudio/x\nsecuencia=50\nmodalidad=release\n");
        assert!(motivo(&politica).unwrap().contains("anterior o igual"));
        manifiesto("");
        assert!(motivo(&politica).unwrap().contains("no ordenable"), "manifiesto legado");
        manifiesto("repo=Otro/repo\ncanal=estudio/x\nsecuencia=99\nmodalidad=release\n");
        assert!(motivo(&politica).unwrap().contains("otro repositorio"));
        manifiesto("repo=MatiGaete2023/waffle\ncanal=otra\nsecuencia=99\nmodalidad=release\n");
        assert!(motivo(&politica).unwrap().contains("otro canal"));
        manifiesto("repo=MatiGaete2023/waffle\ncanal=estudio/x\nsecuencia=99\nmodalidad=debug\n");
        assert!(motivo(&politica).unwrap().contains("Debug"));
        // Debug también por el nombre que escribe la CI («flow_rust.exe (debug)»).
        std::fs::write(nuevas.join("SHA256.txt"), format!("{h}  flow_rust.exe (debug)\ncommit abc\nsecuencia=99\n")).unwrap();
        assert!(motivo(&politica).unwrap().contains("Debug"));
        // La opción de desarrollo vuelve al comportamiento anterior; una compilación local no ordena.
        assert_eq!(motivo(&Politica { desarrollo: true, ..politica.clone() }), None);
        manifiesto("repo=MatiGaete2023/waffle\nsecuencia=99\nmodalidad=release\n");
        assert!(motivo(&Politica::default()).unwrap().contains("compilación local"));
        // El programa anterior a B8 ignora las líneas nuevas: sigue leyendo la huella y el commit.
        assert_eq!(declarada(&nuevas), (Some(h.clone()), "abc1234".to_string()));
        // Integridad como hoy: un manifiesto alterado es error, con o sin secuencia.
        std::fs::write(nuevas.join("SHA256.txt"), format!("{}  flow_rust.exe\nsecuencia=99\n", "0".repeat(64))).unwrap();
        assert!(buscar_con(&nuevas, &actual, &politica).unwrap_err().contains("no coincide"));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn una_actualizacion_igual_incompleta_o_ajena_no_se_aplica() {
        let base = carpeta_temporal("rechaza");
        let nuevas = base.join("actualizaciones");
        std::fs::create_dir_all(&nuevas).unwrap();
        let actual = base.join(NOMBRE);
        exe(&actual, "version vieja");
        // Igual al programa que corre: está al día, con huella válida.
        exe(&nuevas.join(NOMBRE), "version vieja");
        assert!(buscar(&nuevas, &actual).is_err());
        let h = huella(&nuevas.join(NOMBRE)).unwrap();
        std::fs::write(nuevas.join("SHA256.txt"), format!("{h}  flow_rust.exe\n")).unwrap();
        assert_eq!(buscar(&nuevas, &actual).unwrap(), None);
        // La huella declarada no coincide: archivo incompleto o cambiado.
        exe(&nuevas.join(NOMBRE), "version nueva");
        std::fs::write(nuevas.join("SHA256.txt"), format!("{}  flow_rust.exe\n", "0".repeat(64))).unwrap();
        assert!(buscar(&nuevas, &actual).unwrap_err().contains("no coincide"));
        // No es un ejecutable.
        std::fs::remove_file(nuevas.join("SHA256.txt")).unwrap();
        std::fs::write(nuevas.join(NOMBRE), "texto").unwrap();
        assert!(buscar(&nuevas, &actual).unwrap_err().contains("ejecutable"));
        // Cambió entre la verificación y la aplicación: el programa queda como estaba.
        exe(&nuevas.join(NOMBRE), "version nueva");
        assert!(buscar(&nuevas, &actual).is_err());
        std::fs::write(nuevas.join("SHA256.txt"), "huella corrupta").unwrap();
        assert!(buscar(&nuevas, &actual).is_err());
        let h = huella(&nuevas.join(NOMBRE)).unwrap();
        std::fs::write(nuevas.join("SHA256.txt"), format!("{h}  flow_rust.exe\n")).unwrap();
        let pendiente = buscar(&nuevas, &actual).unwrap().unwrap();
        exe(&nuevas.join(NOMBRE), "otra cosa");
        assert!(aplicar(&pendiente, &actual).unwrap_err().contains("cambió"));
        assert_eq!(std::fs::read(&actual).unwrap(), b"MZversion vieja");
        assert!(anterior(&actual).is_none());
        assert!(volver(&actual).is_err());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn la_actualizacion_de_la_carpeta_adicional_se_copia_y_aplica() {
        let base = carpeta_temporal("adicional-aplica");
        let (programa, fija, adicional) = (base.join("programa"), base.join("fija"), base.join("adicional"));
        std::fs::create_dir_all(&programa).unwrap();
        std::fs::create_dir_all(&fija).unwrap();
        std::fs::create_dir_all(&adicional).unwrap();

        let actual = programa.join(NOMBRE);
        exe(&actual, "version vieja");

        exe(&adicional.join(NOMBRE), "version nueva");
        let h = huella(&adicional.join(NOMBRE)).unwrap();
        std::fs::write(adicional.join("SHA256.txt"), format!("{h}  flow_rust.exe\ncommit def5678\n")).unwrap();

        assert!(!fija.join(NOMBRE).exists());
        let pendiente = buscar_con_adicional_pausa(&fija, Some(&adicional), &actual, std::time::Duration::ZERO)
            .unwrap()
            .expect("debe detectar la versión nueva de la carpeta adicional");

        assert_eq!((pendiente.huella.as_str(), pendiente.commit.as_str()), (h.as_str(), "def5678"));
        // Se copió a la fija antes de aplicar
        assert_eq!(std::fs::read(fija.join(NOMBRE)).unwrap(), b"MZversion nueva");
        assert!(fija.join("SHA256.txt").is_file());

        // Aplicar desde la fija
        let anterior = aplicar(&pendiente, &actual).unwrap().anterior;
        assert_eq!(std::fs::read(&actual).unwrap(), b"MZversion nueva");
        assert_eq!(std::fs::read(&anterior).unwrap(), b"MZversion vieja");
        assert!(fija.join("aplicadas").is_dir());

        // Una búsqueda posterior ve que el programa en uso ya tiene esa versión y no vuelve a ofrecerla ni a copiarla
        assert_eq!(buscar_con_adicional_pausa(&fija, Some(&adicional), &actual, std::time::Duration::ZERO).unwrap(), None);

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn una_actualizacion_a_medio_sincronizar_no_se_aplica() {
        let base = carpeta_temporal("adicional-mediosync");
        let (programa, fija, adicional) = (base.join("programa"), base.join("fija"), base.join("adicional"));
        std::fs::create_dir_all(&programa).unwrap();
        std::fs::create_dir_all(&fija).unwrap();
        std::fs::create_dir_all(&adicional).unwrap();

        let actual = programa.join(NOMBRE);
        exe(&actual, "version vieja");

        exe(&adicional.join(NOMBRE), "version parcial");
        let h = huella(&adicional.join(NOMBRE)).unwrap();
        std::fs::write(adicional.join("SHA256.txt"), format!("{h}  flow_rust.exe\n")).unwrap();

        // Simular que el tamaño cambia durante la verificación (entre dos lecturas)
        let exe_adicional = adicional.join(NOMBRE);
        let h_thread = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(50));
            let mut f = std::fs::OpenOptions::new().append(true).open(&exe_adicional).unwrap();
            use std::io::Write;
            let _ = f.write_all(b"mas datos que cambian tamano");
        });

        let res = buscar_con_adicional_pausa(&fija, Some(&adicional), &actual, std::time::Duration::from_millis(150));
        h_thread.join().unwrap();

        assert!(res.is_err());
        assert_eq!(res.unwrap_err(), AVISO_SINCRONIZANDO);
        assert!(!fija.join(NOMBRE).exists(), "no debe copiarse a la fija si está a medio sincronizar");
        assert_eq!(std::fs::read(&actual).unwrap(), b"MZversion vieja");

        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn sin_sha256_en_la_carpeta_adicional_no_se_aplica() {
        let base = carpeta_temporal("adicional-sinsha");
        let (programa, fija, adicional) = (base.join("programa"), base.join("fija"), base.join("adicional"));
        std::fs::create_dir_all(&programa).unwrap();
        std::fs::create_dir_all(&fija).unwrap();
        std::fs::create_dir_all(&adicional).unwrap();

        let actual = programa.join(NOMBRE);
        exe(&actual, "version vieja");

        exe(&adicional.join(NOMBRE), "version nueva");
        // No se crea SHA256.txt en la carpeta adicional

        let res = buscar_con_adicional_pausa(&fija, Some(&adicional), &actual, std::time::Duration::ZERO);
        assert!(res.is_err());
        assert_eq!(res.unwrap_err(), AVISO_SINCRONIZANDO);
        assert!(!fija.join(NOMBRE).exists(), "no debe copiarse a la fija si falta SHA256.txt");
        assert_eq!(std::fs::read(&actual).unwrap(), b"MZversion vieja");

        // Caso con SHA256.txt que no coincide
        std::fs::write(adicional.join("SHA256.txt"), format!("{}  flow_rust.exe\n", "1".repeat(64))).unwrap();
        let res2 = buscar_con_adicional_pausa(&fija, Some(&adicional), &actual, std::time::Duration::ZERO);
        assert!(res2.is_err());
        assert_eq!(res2.unwrap_err(), AVISO_SINCRONIZANDO);
        assert!(!fija.join(NOMBRE).exists());

        let _ = std::fs::remove_dir_all(&base);
    }
    #[test]
    fn sha_copiada_de_otra_version_no_reemplaza_pareja_previa() {
        let base = carpeta_temporal("sha-copiada-ajena");
        let fija = base.join("fija");
        let adicional = base.join("adicional");
        std::fs::create_dir_all(&fija).unwrap();
        std::fs::create_dir_all(&adicional).unwrap();
        exe(&fija.join(NOMBRE), "previo");
        let h_previa = huella(&fija.join(NOMBRE)).unwrap();
        std::fs::write(fija.join("SHA256.txt"), format!("{h_previa}  flow_rust.exe\n")).unwrap();
        exe(&adicional.join(NOMBRE), "nuevo");
        let h_nueva = huella(&adicional.join(NOMBRE)).unwrap();
        let sha = adicional.join("SHA256.txt");
        std::fs::write(&sha, format!("{h_previa}  flow_rust.exe\n")).unwrap();
        assert!(copiar_de_adicional_a_fija(&fija, &adicional.join(NOMBRE), &sha, &h_nueva).is_err());
        assert_eq!(huella(&fija.join(NOMBRE)).unwrap(), h_previa);
        assert_eq!(declarada(&fija).0.as_deref(), Some(h_previa.as_str()));
        assert_eq!(std::fs::read_dir(&fija).unwrap().count(), 2);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn falla_segunda_publicacion_restaura_pareja_previa() {
        let base = carpeta_temporal("rollback-pareja");
        let tx = base.join("tx");
        std::fs::create_dir(&tx).unwrap();
        exe(&base.join(NOMBRE), "previo");
        let previo = huella(&base.join(NOMBRE)).unwrap();
        std::fs::write(base.join("SHA256.txt"), &previo).unwrap();
        exe(&tx.join("nuevo.exe"), "nuevo");
        std::fs::write(tx.join("nuevo.sha"), "nuevo").unwrap();
        let resultado = publicar_pareja(&base, &tx, |a, b| {
            if a == tx.join("nuevo.sha").as_path() { Err(io::Error::other("fallo inyectado")) }
            else { std::fs::rename(a, b) }
        });
        assert!(resultado.is_err());
        assert_eq!(huella(&base.join(NOMBRE)).unwrap(), previo);
        assert_eq!(std::fs::read_to_string(base.join("SHA256.txt")).unwrap(), previo);
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn falla_intercambio_final_restaura_ambas_versiones() {
        let base = carpeta_temporal("rollback-intercambio");
        let actual = base.join(NOMBRE);
        let anterior = anterior_de(&actual);
        exe(&actual, "actual");
        exe(&anterior, "anterior");
        let mut pasos = 0;
        let resultado = intercambiar(&actual, &anterior, |a, b| {
            pasos += 1;
            if pasos == 3 { Err(io::Error::other("fallo inyectado")) }
            else { std::fs::rename(a, b) }
        });
        assert!(resultado.is_err());
        assert_eq!(std::fs::read(&actual).unwrap(), b"MZactual");
        assert_eq!(std::fs::read(&anterior).unwrap(), b"MZanterior");
        assert!(!base.join("flow_rust.exe.intercambio").exists());
        let _ = std::fs::remove_dir_all(base);
    }

    #[test]
    fn aplicar_preserva_anterior_si_falla_renombrado_y_rechaza_no_regular() {
        let base = carpeta_temporal("rollback-anterior");
        let (programa, nuevas) = (base.join("programa"), base.join("actualizaciones"));
        std::fs::create_dir_all(&programa).unwrap();
        std::fs::create_dir_all(&nuevas).unwrap();
        let actual = programa.join(NOMBRE);
        let anterior = anterior_de(&actual);
        exe(&actual, "version actual");
        exe(&anterior, "version previa");
        exe(&nuevas.join(NOMBRE), "version nueva");
        let h = huella(&nuevas.join(NOMBRE)).unwrap();
        std::fs::write(nuevas.join("SHA256.txt"), format!("{h}  flow_rust.exe\n")).unwrap();
        let pendiente = buscar(&nuevas, &actual).unwrap().unwrap();

        // Si falla mover `actual` a `anterior`, el respaldo previo debe restaurarse intacto.
        let res = aplicar_con(&pendiente, &actual, |a, b| {
            if a == actual.as_path() && b == anterior.as_path() {
                Err(io::Error::other("fallo inyectado"))
            } else {
                std::fs::rename(a, b)
            }
        });
        assert!(res.is_err());
        assert_eq!(std::fs::read(&actual).unwrap(), b"MZversion actual");
        assert_eq!(std::fs::read(&anterior).unwrap(), b"MZversion previa");
        assert!(!anterior_bak_de(&actual).exists());

        // Rechaza `anterior` que no sea archivo regular (p. ej. directorio o enlace).
        std::fs::remove_file(&anterior).unwrap();
        std::fs::create_dir(&anterior).unwrap();
        assert!(aplicar(&pendiente, &actual).unwrap_err().contains("enlace o no es un archivo regular"));
        assert_eq!(std::fs::read(&actual).unwrap(), b"MZversion actual");
        std::fs::remove_dir(&anterior).unwrap();

        // Gancho de firma separada SHA256.txt.sig (ausente, formato válido, inválido y verificador).
        assert_eq!(verificar_firma_opcional(&nuevas, None).unwrap(), EstadoFirma::Ausente);
        std::fs::write(nuevas.join(NOMBRE_FIRMA), "firma-invalida").unwrap();
        assert!(verificar_firma_opcional(&nuevas, None).is_err());
        let firma_hex = "ab".repeat(64);
        std::fs::write(nuevas.join(NOMBRE_FIRMA), format!("{firma_hex}\n")).unwrap();
        assert_eq!(
            verificar_firma_opcional(&nuevas, None).unwrap(),
            EstadoFirma::PresenteSinClave { firma_hex: firma_hex.clone() }
        );
        assert_eq!(
            verificar_firma_opcional(&nuevas, Some(&|_msg, sig| sig[0] == 0xab)).unwrap(),
            EstadoFirma::Verificada
        );
        assert!(verificar_firma_opcional(&nuevas, Some(&|_msg, _sig| false)).is_err());

        let _ = std::fs::remove_dir_all(base);
    }

}
