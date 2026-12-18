//! Trabajo en curso: el libro abierto, la observación propuesta de cada fila y las decisiones del usuario.

use crate::captura_trabajo::{self, PaqueteTrabajo};
use crate::config::{self, Config};
use crate::lectura::{self, Sheet};
use crate::motor::{self, Cols, Fila, Marca, Mode};
use crate::util::*;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub struct Registro {
    pub fila_excel: usize,
    pub values: Vec<Cell>,
    pub propuesta: String,
    pub eventos: Vec<String>,
    pub acciones: Vec<&'static str>,
    pub marcas: Vec<Marca>,
    pub avisos: Vec<String>,
    pub excluido: bool,
    pub fecha_hoja2: Option<NaiveDate>,
    // Decisiones del usuario
    pub editada: Option<String>,
    pub revisada: bool,
    pub seleccionada: bool,
    pub res: String,
    pub(crate) res_sis_automatica: bool,
    /// Programas que la propuesta afirma como otro programa vigente (botón «Marcar como consignada»).
    pub otros_programas: Vec<String>,
    /// Campos de revisión que solo viven en Excel (`FECHA_OBS`, `TT`, `CC`).
    pub campos: BTreeMap<String, String>,
    /// Gestión de correo por fila (`decisions.mail`): tipo de correo → `include` u `omit`; sin entrada es `auto`.
    pub gestiones_correo: BTreeMap<String, String>,
    /// Gestiones de correo que tenía la última copia de Excel guardada o importada (línea base de `NURUS_DECISIONES`).
    pub sync_correo: Option<String>,
    /// Anulaciones de columnas de origen por fila (`overrides`): clave lógica (`w.cols`) → texto editado a mano.
    pub anulaciones: BTreeMap<String, String>,
    /// Anulaciones de origen que tenía la última copia de Excel guardada o importada (línea base de `NURUS_DECISIONES`).
    pub sync_anulaciones: Option<String>,
    /// Estado completo de `NURUS_DECISIONES` en la última copia de Excel guardada o importada (`sync_state` de Python).
    pub sync_decisiones: Option<String>,
    /// Resolución del registro en `decisions["resolution"]` (`auto`, `review`, `none`, `PC_IE`, `PC_INFO`, `NOMENCL`).
    pub resolucion: String,
    /// Identificador de la fila en la última copia de Excel que se guardó (`NURUS_ID_REGISTRO`).
    pub id_excel: String,
    /// Revisión que tenía la copia de Excel al guardarla o al importarla, y la local en ese momento (`sync_base`, `sync_local`).
    pub sync_base: Option<BTreeMap<String, String>>,
    pub sync_local: Option<BTreeMap<String, String>>,
    /// Decisión 16 (I-B): fecha en que el Tribunal pidió cuenta de este informe, indicada por el revisor.
    pub peticion_cuenta: Option<NaiveDate>,
    /// Decisión 62: fundamentos de inclusión u omisión del motor (se muestran a pedido; no van a la observación).
    pub explicaciones: Vec<String>,
}

impl Default for Registro {
    fn default() -> Self {
        Self {
            fila_excel: 0,
            values: Vec::new(),
            propuesta: String::new(),
            eventos: Vec::new(),
            acciones: Vec::new(),
            marcas: Vec::new(),
            avisos: Vec::new(),
            excluido: false,
            fecha_hoja2: None,
            editada: None,
            revisada: false,
            seleccionada: false,
            res: String::new(),
            res_sis_automatica: false,
            otros_programas: Vec::new(),
            campos: BTreeMap::new(),
            gestiones_correo: BTreeMap::new(),
            sync_correo: None,
            anulaciones: BTreeMap::new(),
            sync_anulaciones: None,
            sync_decisiones: None,
            resolucion: "auto".to_string(),
            id_excel: String::new(),
            sync_base: None,
            sync_local: None,
            peticion_cuenta: None,
            explicaciones: Vec::new(),
        }
    }
}

impl Registro {
    pub(crate) fn res_manual(&self) -> &str {
        if self.res_sis_automatica && self.res == "NOMENCL" { "" } else { &self.res }
    }

    pub(crate) fn marcar_res_sis(&mut self) {
        if self.res_sis_automatica {
            if self.res == "NOMENCL" {
                self.res.clear();
            }
            self.res_sis_automatica = false;
        }
        if !self.excluido && self.res.is_empty() && matches!(self.resolucion.as_str(), "" | "auto")
            && self.eventos.iter().any(|e| e == motor::ESPERA_INGRESO_EFECTIVO_SIS)
        {
            self.res = "NOMENCL".into();
            self.res_sis_automatica = true;
        }
    }

    pub fn observacion(&self) -> &str {
        self.editada.as_deref().unwrap_or(&self.propuesta)
    }
    pub fn estado(&self) -> Estado {
        if self.excluido {
            Estado::Excluido
        } else if self.revisada {
            Estado::Revisada
        } else if self.propuesta.is_empty() && self.editada.is_none() {
            Estado::SinObservacion
        } else if !self.avisos.is_empty() || self.marcas.iter().any(|m| m.nivel >= 2) {
            Estado::Atencion
        } else {
            Estado::Propuesta
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Estado {
    Propuesta,
    Atencion,
    Revisada,
    Excluido,
    SinObservacion,
}

impl Estado {
    pub fn label(self) -> &'static str {
        match self {
            Estado::Propuesta => "Propuesta",
            Estado::Atencion => "Revisar",
            Estado::Revisada => "Revisada",
            Estado::Excluido => "Excluido",
            Estado::SinObservacion => "Sin observación",
        }
    }

    /// Rótulo de los chips y la leyenda. `label()` sigue siendo la clave de `conteos()` y de las exportaciones.
    pub fn rotulo(self) -> &'static str {
        match self {
            Estado::Atencion => "Tu criterio",
            Estado::Revisada => "Visada",
            otro => otro.label(),
        }
    }
}

/// Lo editable de una fila antes de una edición masiva o una anulación de origen (`record_edits.undo`).
#[derive(Clone, Debug)]
pub struct InstantaneaFila {
    pub fila: usize,
    pub anterior: Registro,
}

/// Edición que se aplica a varias filas a la vez. La observación se edita fila por fila.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AccionMasiva {
    Revisada(bool),
    /// Tipo de resolución (`PC_IE`, `PC_INFO`, `NOMENCL`) o vacío para dejar el automático.
    Res(String),
}

#[derive(Default)]
pub struct Trabajo {
    pub path: PathBuf,
    pub nombre: String,
    pub hash: String,
    pub bytes: Vec<u8>,
    pub sheets: Vec<Sheet>,
    pub sheet: usize,
    pub header_row: usize,
    pub mode: Option<Mode>,
    pub modos_posibles: Vec<Mode>,
    pub headers: Vec<String>,
    pub cols: Cols,
    pub registros: Vec<Registro>,
    pub corte: Option<NaiveDate>,
    pub avisos: Vec<String>,
    pub cruce: Option<String>,
    pub analisis_ms: u128,
    pub paquete: Option<PaqueteTrabajo>,
    /// Última copia de Excel que se guardó desde este trabajo (para «Actualizar desde Excel»).
    pub copia: Option<PathBuf>,
    /// Comparación con la captura anterior cuando este trabajo continúa otro (`capture_changes`).
    pub cambios: Option<crate::conciliar::Cambios>,
    /// Correos y proyectos preparados, con sus recibos, para recuperarlos al reabrir la sesión.
    pub preparados: crate::preparados::Preparados,
    /// Estado previo de las filas tocadas por cada edición masiva, para «Deshacer» (no se guarda en la sesión).
    pub historial: Vec<Vec<InstantaneaFila>>,
    /// P1: otros programas consignados por el funcionario, por identificador de registro del paquete. Se guardan en
    /// la sesión y sobreviven al recálculo; la propuesta deja de repetir esa constancia.
    pub consignaciones: BTreeMap<String, Vec<String>>,
    /// D04: sesiones del mismo archivo y etapa guardadas con otros cortes (corte, cuándo se guardó), cuando hay más de
    /// una y la persona debe elegir cuál retomar. Vacío si no hay que elegir.
    pub sesiones_otros_cortes: Vec<(NaiveDate, String)>,
}

#[derive(Serialize, Deserialize, Default, Clone)]
struct Decision {
    editada: Option<String>,
    revisada: bool,
    seleccionada: bool,
    res: String,
    propuesta: String,
    #[serde(default)]
    campos: BTreeMap<String, String>,
    #[serde(default)]
    gestiones_correo: BTreeMap<String, String>,
    #[serde(default)]
    sync_correo: Option<String>,
    #[serde(default)]
    anulaciones: BTreeMap<String, String>,
    #[serde(default)]
    sync_anulaciones: Option<String>,
    #[serde(default)]
    sync_decisiones: Option<String>,
    #[serde(default)]
    resolucion: String,
    #[serde(default)]
    id_excel: String,
    #[serde(default)]
    sync_base: Option<BTreeMap<String, String>>,
    #[serde(default)]
    sync_local: Option<BTreeMap<String, String>>,
    #[serde(default)]
    peticion_cuenta: Option<NaiveDate>,
}

#[derive(Serialize, Deserialize, Default)]
struct Sesion {
    archivo: String,
    hash: String,
    modo: String,
    corte: String,
    guardada: String,
    decisiones: BTreeMap<usize, Decision>,
    #[serde(default)]
    consignaciones: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    preparados: crate::preparados::Preparados,
    /// Última copia de Excel vinculada (D04). Las sesiones anteriores no la traen.
    #[serde(default)]
    copia: Option<PathBuf>,
}

impl Trabajo {
    pub fn abrir_archivo(path: PathBuf, pedida: Option<Mode>, corte: NaiveDate, cfg: &Config) -> Result<Self, String> {
        let bytes = if captura_trabajo::es_zip(&path) {
            flow_rust::captura::leer_archivo(&path)?
        } else {
            std::fs::read(&path).map_err(|e| format!("No se pudo leer el archivo: {e}"))?
        };
        Self::abrir(path, bytes, pedida, corte, cfg)
    }

    pub fn abrir(path: PathBuf, bytes: Vec<u8>, pedida: Option<Mode>, corte: NaiveDate, cfg: &Config) -> Result<Trabajo, String> {
        let hash = hex(&Sha256::digest(&bytes));
        let (paquete, sheets, sheet, header_row, mode, modos_posibles) = if captura_trabajo::es_zip(&path) {
            let (paquete, hojas) = captura_trabajo::abrir(&bytes)?;
            let modos = paquete.modos.clone();
            let modo = pedida
                .filter(|m| modos.contains(m))
                .or_else(|| modos.first().copied())
                .ok_or_else(|| "El paquete no contiene etapas válidas.".to_string())?;
            let sheet = modos
                .iter()
                .position(|&m| m == modo)
                .ok_or_else(|| "No se encontró la etapa seleccionada en el paquete.".to_string())?;
            (Some(paquete), hojas, sheet, 0, modo, modos)
        } else {
            let sheets = lectura::read_sheets(&bytes)?;
            let tablas = lectura::detectar(&sheets);
            if tablas.is_empty() {
                return Err("No se identifica una tabla de Espera, Cumplimiento o Informes en el archivo. Revisa sus encabezados (deben estar DERIVACION, TRIBUNAL y T ESPERA, DIAS DE CUMPLIMIENTO/DIAS PARA EGRESAR o FECHA VENCIMIENTO).".into());
            }
            let (ti, mode) = lectura::elegir(&sheets, &tablas, pedida).ok_or("La etapa elegida no corresponde a las columnas del archivo.")?;
            let t = &tablas[ti];
            (None, sheets, t.sheet, t.header_row, mode, t.modes.clone())
        };
        let mut w = Trabajo {
            nombre: path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default(),
            path,
            hash,
            bytes,
            sheet,
            header_row,
            mode: Some(mode),
            modos_posibles,
            sheets,
            paquete,
            corte: Some(corte),
            ..Default::default()
        };
        w.headers = w
            .sheets
            .get(w.sheet)
            .and_then(|s| s.rows.get(w.header_row))
            .map(|r| lectura::headers_of(r))
            .ok_or_else(|| "No se encontró la fila de encabezados en la hoja.".to_string())?;
        w.analizar(cfg);
        w.restaurar(cfg);
        Ok(w)
    }

    pub fn cambiar_etapa_paquete(&mut self, modo: Mode, corte: NaiveDate, cfg: &Config) {
        let Some(sheet) = self.paquete.as_ref().and_then(|p| p.modos.iter().position(|&m| m == modo)) else { return; };
        if sheet == self.sheet {
            return;
        }
        let Some(row) = self.sheets.get(sheet).and_then(|s| s.rows.get(self.header_row)) else {
            return;
        };
        self.sheet = sheet;
        self.mode = Some(modo);
        self.corte = Some(corte);
        self.headers = lectura::headers_of(row);
        self.registros.clear();
        self.analizar(cfg);
        self.restaurar(cfg);
    }

    /// Vuelve a aplicar las reglas a todas las filas. Conserva las decisiones del usuario por fila.
    pub fn analizar(&mut self, cfg: &Config) {
        let t0 = std::time::Instant::now();
        let mode = self.mode.unwrap_or(Mode::Espera);
        let corte = self.corte.unwrap_or_else(crate::util::hoy);
        self.cols = lectura::map_columns(&self.headers, mode);
        self.avisos.clear();
        if let Some(paquete) = &mut self.paquete {
            paquete.actualizar_contextos(corte);
            if paquete.fuente.estado("registros") != "COMPLETA" {
                self.avisos.push(format!("Cobertura de registros del paquete: {}.", paquete.fuente.estado("registros")));
            }
            if paquete.fuente.bitacoras_omitidas() {
                self.avisos.push("Paquete sin bitácoras (omitidas al descargar).".into());
            }
            if paquete.omitidos > 0 {
                self.avisos.push(format!("{} filas de Egresados u Otros están fuera de las etapas de Trabajo.", paquete.omitidos));
            }
        } else if self.modos_posibles.len() > 1 {
            self.avisos.push(format!(
                "El archivo sirve para varias etapas ({}); se analiza como {}. Puedes cambiarla arriba.",
                self.modos_posibles.iter().map(|m| m.label()).collect::<Vec<_>>().join(", "),
                mode.label()
            ));
        }
        // Cruce (hoja 2) para C-10: identidad completa, fecha futura, la última fila gana.
        let mut cruce: HashMap<Vec<String>, NaiveDate> = HashMap::new();
        self.cruce = None;
        if mode == Mode::Cumplimiento && self.paquete.is_none() {
            if let Some((si, hr, cc)) = lectura::buscar_cruce(&self.sheets, self.sheet) {
                for row in self.sheets[si].rows.iter().skip(hr + 1) {
                    let f = Fila { values: row, cols: &cc };
                    if let Some(due) = f.date("vencimiento") {
                        if due > corte {
                            let k: Vec<String> = ["rit", "rut", "nombre", "tribunal", "programa"].iter().map(|k| historical_match(&f.text(k))).collect();
                            cruce.insert(k, due);
                        }
                    }
                }
                self.cruce = Some(self.sheets[si].name.clone());
            } else {
                self.avisos.push("Sin hoja de cruce utilizable: no se evalúa el próximo informe (C-10). El resto del análisis continúa.".into());
            }
        }
        let viejos: HashMap<usize, Registro> = std::mem::take(&mut self.registros).into_iter().map(|r| (r.fila_excel, r)).collect();
        let Some(sheet) = self.sheets.get(self.sheet) else { return; };
        let mapped: Vec<usize> = self.cols.values().copied().collect();
        let columnas_por_fila = self.paquete.as_ref().and_then(|p| p.columnas_por_fila.get(self.sheet));
        let mut filas_idx = Vec::new();
        for (i, row) in sheet.rows.iter().enumerate().skip(self.header_row + 1) {
            if columnas_por_fila.is_none() && row.iter().all(|c| c.is_empty()) {
                continue;
            }
            // Totales, pies y notas no son registros: solo filas con algún dato de columna reconocida.
            if columnas_por_fila.is_none() && !mapped.iter().any(|c| row.get(*c).is_some_and(|v| !v.is_empty())) {
                continue;
            }
            filas_idx.push(i);
        }
        let filas_datos: Vec<(Vec<Cell>, Cols)> = filas_idx
            .iter()
            .map(|i| {
                let cols_base = columnas_por_fila
                    .and_then(|cols| i.checked_sub(self.header_row + 1).and_then(|idx| cols.get(idx)))
                    .unwrap_or(&self.cols);
                let anul = viejos.get(&(i + 1)).map(|v| &v.anulaciones);
                let row = sheet.rows.get(*i).map(Vec::as_slice).unwrap_or(&[]);
                Self::aplicar_overrides_a_fila(cols_base, &self.cols, row, anul)
            })
            .collect();
        let filas: Vec<Fila> = filas_datos.iter().map(|(values, cols)| Fila { values, cols }).collect();
        let columna_id = self.paquete.as_ref().and_then(|_| {
            self.headers.iter().position(|h| h == "ID_REGISTRO_CAPTURA")
        });
        let ingresos = self.paquete.as_ref().filter(|_| mode == Mode::Informes)
            .map(PaqueteTrabajo::identidades_ingresos).unwrap_or_default();
        let mut pre = motor::prepaso(mode, &filas, corte, |f| {
            let id = f.values.get(columna_id?)?.display();
            ingresos.get(id.as_str()).copied()
        });
        pre.sin_bitacoras = self.paquete.as_ref().is_some_and(|p| p.fuente.bitacoras_omitidas());
        for (n, i) in filas_idx.iter().enumerate() {
            if let Some(fecha) = viejos.get(&(i + 1)).and_then(|v| v.peticion_cuenta) {
                pre.peticion_cuenta.insert(n, fecha);
            }
        }
        if let Some(col) = columna_id {
            for (n, f) in filas.iter().enumerate() {
                let Some(id) = f.values.get(col).map(Cell::display) else { continue };
                if let Some(programas) = self.consignaciones.get(&id) {
                    pre.consignados.insert(n, programas.iter().map(|p| captura_trabajo::clave_texto(p)).collect());
                }
                if self.paquete.as_ref().is_some_and(|p| p.correo_medidas.contains(&id)) {
                    pre.correo_medidas.insert(n);
                }
            }
        }
        let mut registros = Vec::with_capacity(filas.len());
        for (n, (f, i)) in filas.iter().zip(&filas_idx).enumerate() {
            let contexto = columna_id
                .and_then(|col| f.values.get(col))
                .and_then(|id| self.paquete.as_ref()?.contextos.get(&id.display()));
            let fecha_calendario_91 = contexto.and_then(|ctx| ctx.vencimiento_calendario_91);
            let calendario = contexto.and_then(|ctx| ctx.calendario.as_ref());
            let fecha_hoja2 = if mode == Mode::Cumplimiento {
                if self.paquete.is_some() {
                    fecha_calendario_91.inspect(|_| {
                        self.cruce = Some("Hoja2 (calendario 91)".into());
                    }).or_else(|| {
                        let fecha = calendario?.proxima_pendiente(corte)?;
                        self.cruce.get_or_insert_with(|| "Calendario del ingreso".into());
                        Some(fecha)
                    })
                } else {
                    let k: Vec<String> = ["rit", "rut", "nombre", "tribunal", "programa"].iter().map(|k| historical_match(&f.text(k))).collect();
                    cruce.get(&k).copied()
                }
            } else {
                None
            };
            let (r, excluido, acciones) = Self::evaluar_fila(cfg, mode, f, corte, &pre, n, fecha_hoja2, contexto);
            let mut reg = Registro {
                fila_excel: i + 1,
                values: sheet.rows[*i].to_vec(),
                propuesta: r.observacion,
                eventos: r.eventos,
                acciones,
                marcas: r.marcas,
                avisos: r.avisos,
                excluido,
                fecha_hoja2,
                otros_programas: r.otros_programas,
                explicaciones: r.explicaciones,
                ..Default::default()
            };
            if let Some(res) = self.cols.get("res").and_then(|c| f.values.get(*c)) {
                reg.res = res.display().trim().to_uppercase();
            }
            if let Some(v) = viejos.get(&reg.fila_excel) {
                reg.editada = v.editada.clone();
                reg.revisada = v.revisada;
                reg.seleccionada = v.seleccionada;
                reg.campos = v.campos.clone();
                reg.gestiones_correo = v.gestiones_correo.clone();
                reg.sync_correo = v.sync_correo.clone();
                reg.anulaciones = v.anulaciones.clone();
                reg.sync_anulaciones = v.sync_anulaciones.clone();
                reg.id_excel = v.id_excel.clone();
                reg.sync_base = v.sync_base.clone();
                reg.sync_local = v.sync_local.clone();
                reg.sync_decisiones = v.sync_decisiones.clone();
                reg.resolucion = v.resolucion.clone();
                reg.peticion_cuenta = v.peticion_cuenta;
                if !v.res_manual().is_empty() {
                    reg.res = v.res.clone();
                }
            }
            reg.marcar_res_sis();
            registros.push(reg);
        }
        self.registros = registros;
        self.analisis_ms = t0.elapsed().as_millis();
    }

    fn aplicar_overrides_a_fila(
        cols_base: &Cols,
        global_cols: &Cols,
        row: &[Cell],
        anulaciones: Option<&BTreeMap<String, String>>,
    ) -> (Vec<Cell>, Cols) {
        let mut vals = row.to_vec();
        let mut cols = cols_base.clone();
        if let Some(anul) = anulaciones {
            for (k, v) in anul {
                if let Some((&k_static, &idx)) = global_cols.get_key_value(k.as_str()) {
                    cols.insert(k_static, idx);
                    if idx >= vals.len() {
                        vals.resize(idx + 1, Cell::Empty);
                    }
                    vals[idx] = Cell::Text(v.clone());
                }
            }
        }
        (vals, cols)
    }

    fn evaluar_fila(
        cfg: &Config,
        mode: Mode,
        f: &Fila,
        corte: NaiveDate,
        pre: &motor::Prepaso,
        n: usize,
        fecha_hoja2: Option<NaiveDate>,
        contexto: Option<&captura_trabajo::ContextoFila>,
    ) -> (motor::Resultado, bool, Vec<&'static str>) {
        let mut r = motor::evaluar_con_captura(cfg, mode, f, corte, (pre, n), fecha_hoja2, contexto);
        let fecha_calendario_91 = contexto.and_then(|ctx| ctx.vencimiento_calendario_91);
        if let Some(calendario) = contexto.and_then(|ctx| ctx.calendario.as_ref()).filter(|_| matches!(mode, Mode::Cumplimiento | Mode::Informes)) {
            let vencimiento_informes = (mode == Mode::Informes).then(|| f.date("vencimiento")).flatten();
            r.avisos.extend(calendario.avisos_cotejo(corte, vencimiento_informes, fecha_calendario_91));
        }
        if let Some(cronologia) = contexto.and_then(|ctx| ctx.cronologia.as_ref()) {
            cronologia.aplicar_reiteracion(&mut r, cfg);
        }
        let excluido = r.eventos.iter().any(|e| e == "COMUN.NO_SEGUIMIENTO");
        let acciones = if excluido { vec![] } else { motor::acciones(&r.eventos, fecha_hoja2, corte) };
        (r, excluido, acciones)
    }

    /// Descarta las ediciones y marcas (por elección del usuario) y vuelve a analizar.
    pub fn reiniciar(&mut self, cfg: &Config) {
        self.consignaciones.clear();
        self.historial.clear();
        for r in &mut self.registros {
            r.editada = None;
            r.revisada = false;
            r.seleccionada = false;
            r.res.clear();
            r.resolucion = "auto".into();
            r.gestiones_correo.clear();
            r.campos.clear();
            r.anulaciones.clear();
            r.sync_anulaciones = None;
            r.sync_base = None;
            r.sync_local = None;
            r.sync_decisiones = None;
            r.sync_correo = None;
        }
        self.analizar(cfg);
    }

    /// `record_edits.apply` sobre varias filas: todo o nada y con la posibilidad de deshacer. Las filas excluidas no
    /// se revisan. Devuelve cuántas filas cambiaron.
    pub fn aplicar_masivo(&mut self, filas: &[usize], accion: &AccionMasiva) -> Result<usize, String> {
        if filas.is_empty() || filas.iter().any(|i| *i >= self.registros.len()) {
            return Err("Selecciona registros del trabajo actual.".into());
        }
        if let AccionMasiva::Res(r) = accion {
            if !r.is_empty() && !["PC_IE", "PC_INFO", "NOMENCL"].contains(&r.as_str()) {
                return Err("Tipo de resolución no válido.".into());
            }
        }
        let mut previas = Vec::new();
        for &i in filas {
            let r = &self.registros[i];
            let cambia = match accion {
                AccionMasiva::Revisada(v) => !r.excluido && r.revisada != *v,
                AccionMasiva::Res(res) => r.res != *res || r.resolucion != if res.is_empty() { "auto" } else { res.as_str() },
            };
            if cambia && !previas.iter().any(|p: &InstantaneaFila| p.fila == i) {
                previas.push(InstantaneaFila { fila: i, anterior: r.clone() });
            }
        }
        for p in &previas {
            let r = &mut self.registros[p.fila];
            match accion {
                AccionMasiva::Revisada(v) => r.revisada = *v,
                // D07: la decisión estructurada y la celda quedan coherentes; vacío vuelve a «Automático».
                AccionMasiva::Res(res) => {
                    r.res = res.clone();
                    r.resolucion = if res.is_empty() { "auto".into() } else { res.clone() };
                    r.res_sis_automatica = false;
                }
            }
        }
        let n = previas.len();
        if n > 0 {
            self.historial.push(previas);
            if self.historial.len() > 20 {
                self.historial.remove(0);
            }
        }
        Ok(n)
    }

    /// `record_edits.apply(..., overrides=…)` y `_prepass_peers`: aplica anulaciones de columnas de origen a una fila,
    /// recalcula esa fila y las de su causa cuya duplicidad o acumulado cambió, y deja todo en el historial de deshacer.
    /// Devuelve los índices de las filas pares recalculadas además de `fila`.
    pub fn aplicar_anulaciones(
        &mut self,
        fila: usize,
        anulaciones: BTreeMap<String, String>,
        cfg: &Config,
    ) -> Result<Vec<usize>, String> {
        if fila >= self.registros.len() {
            return Err("Selecciona registros del trabajo actual.".into());
        }
        if anulaciones.keys().any(|k| !self.cols.contains_key(k.as_str())) {
            return Err("Columna de origen no reconocida.".into());
        }
        if self.registros[fila].anulaciones == anulaciones {
            return Ok(Vec::new());
        }
        let mode = self.mode();
        let corte = self.corte.unwrap_or_else(crate::util::hoy);
        let cols_por_fila = self.paquete.as_ref().and_then(|p| p.columnas_por_fila.get(self.sheet));
        let datos = |con_nueva: bool| -> Vec<(Vec<Cell>, Cols)> {
            self.registros
                .iter()
                .enumerate()
                .map(|(n, r)| {
                    let cols_base = cols_por_fila
                        .and_then(|c| r.fila_excel.checked_sub(self.header_row + 2).and_then(|idx| c.get(idx)))
                        .unwrap_or(&self.cols);
                    let anul = if con_nueva && n == fila { &anulaciones } else { &r.anulaciones };
                    Self::aplicar_overrides_a_fila(cols_base, &self.cols, &r.values, Some(anul))
                })
                .collect()
        };
        let antes_datos = datos(false);
        let despues_datos = datos(true);
        let filas_antes: Vec<Fila> = antes_datos.iter().map(|(values, cols)| Fila { values, cols }).collect();
        let filas_despues: Vec<Fila> = despues_datos.iter().map(|(values, cols)| Fila { values, cols }).collect();
        let columna_id = self.paquete.as_ref().and_then(|_| self.headers.iter().position(|h| h == "ID_REGISTRO_CAPTURA"));
        let ingresos = self
            .paquete
            .as_ref()
            .filter(|_| mode == Mode::Informes)
            .map(PaqueteTrabajo::identidades_ingresos)
            .unwrap_or_default();
        let pre_antes = motor::prepaso(mode, &filas_antes, corte, |f| {
            let id = f.values.get(columna_id?)?.display();
            ingresos.get(id.as_str()).copied()
        });
        let mut pre_despues = motor::prepaso(mode, &filas_despues, corte, |f| {
            let id = f.values.get(columna_id?)?.display();
            ingresos.get(id.as_str()).copied()
        });
        pre_despues.sin_bitacoras = self.paquete.as_ref().is_some_and(|p| p.fuente.bitacoras_omitidas());
        for (n, r) in self.registros.iter().enumerate() {
            if let Some(fecha) = r.peticion_cuenta {
                pre_despues.peticion_cuenta.insert(n, fecha);
            }
        }
        if let Some(col) = columna_id {
            for (n, f) in filas_despues.iter().enumerate() {
                let Some(id) = f.values.get(col).map(Cell::display) else { continue };
                if let Some(programas) = self.consignaciones.get(&id) {
                    pre_despues.consignados.insert(n, programas.iter().map(|p| captura_trabajo::clave_texto(p)).collect());
                }
                if self.paquete.as_ref().is_some_and(|p| p.correo_medidas.contains(&id)) {
                    pre_despues.correo_medidas.insert(n);
                }
            }
        }
        let peers: Vec<usize> = (0..self.registros.len())
            .filter(|&j| {
                j != fila
                    && (pre_antes.duplicidad.get(&j) != pre_despues.duplicidad.get(&j)
                        || pre_antes.acumulado.get(&j) != pre_despues.acumulado.get(&j))
            })
            .collect();
        let mut previas = vec![InstantaneaFila { fila, anterior: self.registros[fila].clone() }];
        for &p in &peers {
            previas.push(InstantaneaFila { fila: p, anterior: self.registros[p].clone() });
        }
        self.historial.push(previas);
        if self.historial.len() > 20 {
            self.historial.remove(0);
        }
        self.registros[fila].anulaciones = anulaciones;
        for idx in std::iter::once(fila).chain(peers.iter().copied()) {
            let f = &filas_despues[idx];
            let contexto = columna_id
                .and_then(|col| f.values.get(col))
                .and_then(|id| self.paquete.as_ref()?.contextos.get(&id.display()));
            let fecha_hoja2 = self.registros[idx].fecha_hoja2;
            let (r, excluido, acciones) = Self::evaluar_fila(cfg, mode, f, corte, &pre_despues, idx, fecha_hoja2, contexto);
            let reg = &mut self.registros[idx];
            reg.propuesta = r.observacion;
            reg.eventos = r.eventos;
            reg.acciones = acciones;
            reg.marcas = r.marcas;
            reg.avisos = r.avisos;
            reg.excluido = excluido;
            reg.otros_programas = r.otros_programas;
            reg.explicaciones = r.explicaciones;
            reg.marcar_res_sis();
        }
        Ok(peers)
    }

    /// `record_edits.undo`: devuelve las filas de la última edición masiva o anulación de origen a como estaban.
    pub fn deshacer(&mut self) -> bool {
        let Some(previas) = self.historial.pop() else { return false };
        for p in previas {
            if let Some(r) = self.registros.get_mut(p.fila) {
                *r = p.anterior;
            }
        }
        true
    }

    pub fn mode(&self) -> Mode {
        self.mode.unwrap_or(Mode::Espera)
    }

    /// Valor original de la celda en el libro o paquete, sin anulaciones manuales (para asociar filas al sincronizar).
    pub fn raw_value(&self, r: &Registro, key: &str) -> String {
        let v = self.cols.get(key).and_then(|c| r.values.get(*c)).map(|c| c.display().trim().to_string()).unwrap_or_default();
        if key == "nombre" { sin_parentesis(&v) } else { v }
    }

    pub fn value(&self, r: &Registro, key: &str) -> String {
        if let Some(v) = r.anulaciones.get(key) {
            let v = v.trim().to_string();
            return if key == "nombre" { sin_parentesis(&v) } else { v };
        }
        self.raw_value(r, key)
    }

    pub fn date(&self, r: &Registro, key: &str) -> Option<NaiveDate> {
        if let Some(v) = r.anulaciones.get(key) {
            return get_date(&Cell::Text(v.clone()));
        }
        self.cols.get(key).and_then(|c| r.values.get(*c)).and_then(get_date)
    }

    pub fn tribunal_clave(&self, r: &Registro) -> String {
        let t = self.value(r, "tribunal");
        tribunal(&t).map(|s| s.to_string()).unwrap_or_else(|| normalizar(&t).to_uppercase())
    }

    fn sesion_path(&self) -> PathBuf {
        let corte = self.corte.map(|c| c.to_string()).unwrap_or_default();
        let key = format!("{}-{}-{}", &self.hash[..16.min(self.hash.len())], self.mode().key(), corte);
        config::data_dir().join("sesiones").join(format!("{key}.json"))
    }

    /// Sustituye las marcas por registros elegibles de la etapa actual.
    pub fn reemplazar_seleccion(&mut self, filas: &[usize]) -> Vec<usize> {
        let ids: std::collections::BTreeSet<_> = filas.iter().copied()
            .filter(|&i| self.registros.get(i).is_some_and(|r| !r.excluido))
            .collect();
        if !ids.is_empty() {
            for (i, r) in self.registros.iter_mut().enumerate() {
                r.seleccionada = ids.contains(&i);
            }
        }
        ids.into_iter().collect()
    }

    /// Guarda las decisiones del usuario (ediciones, revisadas, selección, RES).
    /// Identificador del registro en el paquete (`ID_REGISTRO_CAPTURA`); sin paquete no hay consignación.
    pub fn id_registro(&self, r: &Registro) -> Option<String> {
        self.paquete.as_ref()?;
        let col = self.headers.iter().position(|h| h == "ID_REGISTRO_CAPTURA")?;
        Some(r.values.get(col)?.display()).filter(|id| !id.trim().is_empty())
    }

    /// Programas consignados de la fila, tal como se mostraron al marcarlos.
    pub fn consignados(&self, r: &Registro) -> Vec<String> {
        self.id_registro(r).and_then(|id| self.consignaciones.get(&id).cloned()).unwrap_or_default()
    }

    /// Decisión 16 (I-B): fija o quita la fecha en que el Tribunal pidió cuenta del informe de la fila y recalcula.
    /// Solo en Informes; una fecha posterior al corte se rechaza.
    pub fn fijar_peticion_cuenta(&mut self, fila: usize, fecha: Option<NaiveDate>, cfg: &Config) -> Result<(), String> {
        if self.mode() != Mode::Informes {
            return Err("La fecha de petición de cuenta solo se indica en Informes.".into());
        }
        let corte = self.corte.unwrap_or_else(crate::util::hoy);
        if fecha.is_some_and(|f| f > corte) {
            return Err("La fecha de petición de cuenta no puede ser posterior al corte.".into());
        }
        let r = self.registros.get_mut(fila).ok_or("Selecciona registros del trabajo actual.")?;
        if r.peticion_cuenta == fecha {
            return Ok(());
        }
        r.peticion_cuenta = fecha;
        self.analizar(cfg);
        Ok(())
    }

    /// P1: marca (o deshace) la constancia de otro programa como consignada y recalcula. Idempotente.
    pub fn consignar(&mut self, fila: usize, programa: &str, consignar: bool, cfg: &Config) -> Option<String> {
        let id = self.id_registro(self.registros.get(fila)?)?;
        let clave = captura_trabajo::clave_texto(programa);
        let lista = self.consignaciones.entry(id.clone()).or_default();
        let ya = lista.iter().any(|p| captura_trabajo::clave_texto(p) == clave);
        let mensaje = match (consignar, ya) {
            (true, false) => {
                lista.push(programa.to_owned());
                format!("«{programa}» quedó como consignada: la propuesta ya no repite esa constancia.")
            }
            (false, true) => {
                lista.retain(|p| captura_trabajo::clave_texto(p) != clave);
                format!("Se deshizo la consignación de «{programa}»: la constancia vuelve a proponerse si corresponde.")
            }
            _ => return None,
        };
        if lista.is_empty() {
            self.consignaciones.remove(&id);
        }
        self.analizar(cfg);
        Some(mensaje)
    }

    pub fn guardar_sesion(&self) -> Result<(), String> {
        self.escribir_sesion(&self.sesion_path())?;
        limpiar_sesiones();
        Ok(())
    }

    fn escribir_sesion(&self, ruta: &std::path::Path) -> Result<(), String> {
        let mut s = Sesion {
            archivo: self.nombre.clone(),
            hash: self.hash.clone(),
            modo: self.mode().key().into(),
            corte: self.corte.map(|c| c.to_string()).unwrap_or_default(),
            guardada: chrono::Local::now().to_rfc3339(),
            consignaciones: self.consignaciones.clone(),
            preparados: self.preparados.clone(),
            copia: self.copia.clone(),
            ..Default::default()
        };
        for r in &self.registros {
            if r.editada.is_some()
                || r.revisada
                || r.seleccionada
                || !r.res_manual().is_empty()
                || !r.campos.is_empty()
                || !r.gestiones_correo.is_empty()
                || !r.anulaciones.is_empty()
                || r.sync_base.is_some()
                || r.sync_correo.is_some()
                || r.sync_anulaciones.is_some()
                || r.sync_decisiones.is_some()
                || !r.id_excel.is_empty()
                || (!r.resolucion.is_empty() && r.resolucion != "auto")
                || r.peticion_cuenta.is_some()
            {
                s.decisiones.insert(
                    r.fila_excel,
                    Decision {
                        editada: r.editada.clone(), revisada: r.revisada, seleccionada: r.seleccionada, res: r.res_manual().into(), propuesta: r.propuesta.clone(),
                        campos: r.campos.clone(), gestiones_correo: r.gestiones_correo.clone(), sync_correo: r.sync_correo.clone(),
                        anulaciones: r.anulaciones.clone(), sync_anulaciones: r.sync_anulaciones.clone(), sync_decisiones: r.sync_decisiones.clone(),
                        resolucion: r.resolucion.clone(),
                        id_excel: r.id_excel.clone(), sync_base: r.sync_base.clone(), sync_local: r.sync_local.clone(),
                        peticion_cuenta: r.peticion_cuenta,
                    },
                );
            }
        }
        let data = serde_json::to_vec_pretty(&s).map_err(|e| e.to_string())?;
        config::atomic_write(ruta, &data).map_err(|e| e.to_string())
    }

    fn restaurar(&mut self, cfg: &Config) {
        self.sesiones_otros_cortes.clear();
        let ruta = self.sesion_path();
        if ruta.is_file() {
            self.restaurar_desde(&ruta);
        } else {
            // D04: sin sesión de este corte, se busca la del mismo archivo y etapa con otro corte.
            let otras = self.sesiones_de_otros_cortes();
            match otras.as_slice() {
                [] => {}
                [(corte, _)] => return self.retomar_corte(*corte, cfg),
                _ => {
                    self.avisos.push(format!(
                        "Hay {} sesiones guardadas de este archivo con otros cortes. Elige en Trabajo cuál retomar; mientras tanto no se aplicó ninguna.",
                        otras.len()
                    ));
                    self.sesiones_otros_cortes = otras;
                }
            }
        }
        if !self.consignaciones.is_empty() || self.registros.iter().any(|r| !r.anulaciones.is_empty()) {
            self.analizar(cfg);
        }
    }

    /// Sesiones legibles del mismo archivo (hash completo) y etapa con un corte distinto del actual, más reciente primero.
    fn sesiones_de_otros_cortes(&self) -> Vec<(NaiveDate, String)> {
        let prefijo = format!("{}-{}-", &self.hash[..16.min(self.hash.len())], self.mode().key());
        let Ok(rd) = std::fs::read_dir(config::data_dir().join("sesiones")) else { return Vec::new() };
        let mut otras: Vec<(NaiveDate, String)> = rd
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with(&prefijo))
            .filter_map(|e| serde_json::from_str::<Sesion>(&std::fs::read_to_string(e.path()).ok()?).ok())
            .filter(|s| s.hash == self.hash && s.modo == self.mode().key())
            .filter_map(|s| Some((NaiveDate::parse_from_str(&s.corte, "%Y-%m-%d").ok()?, s.guardada)))
            .filter(|(c, _)| Some(*c) != self.corte)
            .collect();
        otras.sort_by(|a, b| b.1.cmp(&a.1));
        otras.dedup_by_key(|o| o.0);
        otras
    }

    /// D04: reabre el trabajo con el corte de una sesión guardada y aplica sus decisiones. Cambiar después a otro corte
    /// es una acción explícita de la persona.
    pub fn retomar_corte(&mut self, corte: NaiveDate, cfg: &Config) {
        self.sesiones_otros_cortes.clear();
        self.corte = Some(corte);
        self.analizar(cfg);
        self.restaurar_desde(&self.sesion_path());
        if !self.consignaciones.is_empty()
            || self.registros.iter().any(|r| !r.anulaciones.is_empty() || r.peticion_cuenta.is_some())
        {
            self.analizar(cfg);
        }
        self.avisos.push(format!(
            "Se recuperó tu trabajo del corte {}; para analizar con otro corte, cámbialo y vuelve a abrir.",
            corte.format("%d/%m/%Y")
        ));
    }

    fn restaurar_desde(&mut self, ruta: &std::path::Path) {
        let Ok(t) = std::fs::read_to_string(ruta) else { return };
        let Ok(s) = serde_json::from_str::<Sesion>(&t) else {
            self.avisos.push("La sesión anterior de este archivo no se pudo leer; se conserva sin cambios.".into());
            return;
        };
        // H27: solo se aplican decisiones del mismo archivo (hash completo) y la misma etapa.
        if s.hash != self.hash || s.modo != self.mode().key() {
            self.avisos.push("La sesión guardada corresponde a otro archivo o etapa; no se aplicó.".into());
            return;
        }
        self.consignaciones = s.consignaciones;
        self.preparados = s.preparados;
        if self.copia.is_none() {
            self.copia = s.copia;
        }
        let mut n = 0;
        for r in &mut self.registros {
            if let Some(d) = s.decisiones.get(&r.fila_excel) {
                r.editada = d.editada.clone();
                r.revisada = d.revisada;
                r.seleccionada = d.seleccionada;
                r.campos = d.campos.clone();
                r.gestiones_correo = d.gestiones_correo.clone();
                r.sync_correo = d.sync_correo.clone();
                r.anulaciones = d.anulaciones.clone();
                r.sync_anulaciones = d.sync_anulaciones.clone();
                r.sync_decisiones = d.sync_decisiones.clone();
                if !d.resolucion.is_empty() {
                    r.resolucion = d.resolucion.clone();
                }
                r.id_excel = d.id_excel.clone();
                r.sync_base = d.sync_base.clone();
                r.sync_local = d.sync_local.clone();
                r.peticion_cuenta = d.peticion_cuenta;
                if !d.res.is_empty() {
                    r.res = d.res.clone();
                    r.res_sis_automatica = false;
                }
                r.marcar_res_sis();
                n += 1;
            }
        }
        if n > 0 {
            self.avisos.push(format!("Se recuperaron las decisiones guardadas de {n} filas (mismo archivo, etapa y corte)."));
        }
    }

    pub fn conteos(&self) -> BTreeMap<&'static str, usize> {
        let mut m = BTreeMap::new();
        for r in &self.registros {
            *m.entry(r.estado().label()).or_insert(0) += 1;
        }
        m
    }
}

/// Retención local: sesiones de más de 60 días se eliminan; se conservan hasta 10 anteriores.
fn limpiar_sesiones() {
    let dir = config::data_dir().join("sesiones");
    let Ok(rd) = std::fs::read_dir(&dir) else { return };
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = rd
        .flatten()
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    files.sort_by_key(|a| std::cmp::Reverse(a.0));
    let limite = std::time::Duration::from_secs(config::RETENCION_DIAS as u64 * 86400);
    for (i, (t, p)) in files.iter().enumerate() {
        let viejo = t.elapsed().map(|e| e > limite).unwrap_or(false);
        if i > config::SESIONES_ANTERIORES || viejo {
            let _ = std::fs::remove_file(p);
        }
    }
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// T06 (D04, H27, I08): la sesión de otro corte se recupera con su corte; con dos, se elige; una sesión antigua sin
    /// `copia` carga; una sesión de otro archivo con el mismo prefijo de hash no se aplica.
    #[test]
    fn t06_sesion_de_otro_corte_se_recupera_con_su_corte_y_se_verifica() {
        let (_candado, _perfil) = crate::prueba_entorno::perfil_aislado();
        let cfg = Config::default();
        let fecha = |d: u32| NaiveDate::from_ymd_opt(2026, 11, d).unwrap();
        let ruta = crate::demo::libro(Mode::Espera, fecha(20)).unwrap();
        let abrir = |corte| Trabajo::abrir_archivo(ruta.clone(), Some(Mode::Espera), corte, &cfg).unwrap();
        let mut w = abrir(fecha(20));
        w.registros[0].editada = Some("Edición ficticia".into());
        w.copia = Some(PathBuf::from("copia_ficticia.xlsx"));
        w.guardar_sesion().unwrap();
        // Otro día, sin sesión de ese corte: se abre con el corte de la sesión guardada y se avisa.
        let otro = abrir(fecha(21));
        assert_eq!(otro.corte, Some(fecha(20)));
        assert_eq!(otro.registros[0].editada.as_deref(), Some("Edición ficticia"));
        assert_eq!(otro.copia.as_deref(), Some(std::path::Path::new("copia_ficticia.xlsx")));
        assert!(otro.avisos.iter().any(|a| a.contains("Se recuperó tu trabajo del corte 20/11/2026")), "{:?}", otro.avisos);
        // Una sesión antigua (sin el campo `copia`) se sigue cargando.
        let archivo = w.sesion_path();
        let mut json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&archivo).unwrap()).unwrap();
        json.as_object_mut().unwrap().remove("copia");
        std::fs::write(&archivo, serde_json::to_vec(&json).unwrap()).unwrap();
        let antigua = abrir(fecha(20));
        assert_eq!(antigua.registros[0].editada.as_deref(), Some("Edición ficticia"));
        assert!(antigua.copia.is_none());
        // Dos sesiones con otros cortes: no se aplica ninguna hasta que la persona elige.
        let mut segunda = abrir(fecha(20));
        segunda.corte = Some(fecha(22));
        segunda.registros[0].editada = Some("Otra edición ficticia".into());
        segunda.guardar_sesion().unwrap();
        let mut elegir = abrir(fecha(25));
        assert_eq!(elegir.corte, Some(fecha(25)));
        assert_eq!(elegir.sesiones_otros_cortes.iter().map(|o| o.0).collect::<std::collections::BTreeSet<_>>(), [fecha(20), fecha(22)].into());
        assert!(elegir.registros[0].editada.is_none());
        elegir.retomar_corte(fecha(22), &cfg);
        assert_eq!((elegir.corte, elegir.registros[0].editada.as_deref()), (Some(fecha(22)), Some("Otra edición ficticia")));
        assert!(elegir.sesiones_otros_cortes.is_empty());
        // H27: una sesión con el mismo prefijo de hash pero otro hash completo (u otra etapa) no se aplica.
        let mut ajena = abrir(fecha(20));
        ajena.corte = Some(fecha(26));
        let destino = ajena.sesion_path();
        let mut json: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&archivo).unwrap()).unwrap();
        json["hash"] = serde_json::json!(format!("{}ffff", &ajena.hash[..ajena.hash.len() - 4]));
        json["corte"] = serde_json::json!("2026-11-26");
        std::fs::write(&destino, serde_json::to_vec(&json).unwrap()).unwrap();
        ajena.registros[0].editada = None;
        ajena.restaurar_desde(&destino);
        assert!(ajena.registros[0].editada.is_none());
        assert!(ajena.avisos.iter().any(|a| a.contains("otro archivo o etapa")));
        let mut json_modo = json.clone();
        json_modo["hash"] = serde_json::json!(ajena.hash.clone());
        json_modo["modo"] = serde_json::json!("informes");
        std::fs::write(&destino, serde_json::to_vec(&json_modo).unwrap()).unwrap();
        ajena.restaurar_desde(&destino);
        assert!(ajena.registros[0].editada.is_none(), "otra etapa no se aplica");
        let _ = std::fs::remove_file(ruta);
    }

    #[test]
    fn conserva_el_conjunto_transferido_al_restaurar_una_sesion() {
        let mut w = Trabajo {
            registros: vec![
                Registro { fila_excel: 2, seleccionada: true, editada: Some("Edición ficticia".into()), ..Default::default() },
                Registro { fila_excel: 3, ..Default::default() },
                Registro { fila_excel: 4, excluido: true, ..Default::default() },
            ],
            ..Default::default()
        };
        assert!(w.reemplazar_seleccion(&[2, 30]).is_empty());
        assert!(w.registros[0].seleccionada);
        assert_eq!(w.reemplazar_seleccion(&[1, 2, 1, 30]), [1]);
        let carpeta = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/test_out");
        let ruta = carpeta.join(format!("seleccion_{}.json", chrono::Utc::now().timestamp_micros()));
        w.escribir_sesion(&ruta).unwrap();
        w.registros[0].editada = None;
        w.registros[1].seleccionada = false;
        w.restaurar_desde(&ruta);
        assert_eq!(w.registros.iter().map(|r| r.seleccionada).collect::<Vec<_>>(), [false, true, false]);
        assert_eq!(w.registros[0].editada.as_deref(), Some("Edición ficticia"));
    }
    /// Decisión 15: la fecha de petición de cuenta se fija solo en Informes, no después del corte, y sobrevive a la sesión.
    #[test]
    fn la_peticion_de_cuenta_se_fija_en_informes_y_sobrevive_a_la_sesion() {
        let cfg = Config::default();
        let fecha = chrono::NaiveDate::from_ymd_opt(2026, 12, 1);
        let fixture = include_bytes!("../../rust/crates/flow-trabajo/tests/datos/paquete_estructura.zip");
        let corte = chrono::NaiveDate::from_ymd_opt(2026, 12, 18).unwrap();
                let mut espera = Trabajo { registros: vec![Registro::default()], ..Default::default() };
        assert!(espera.fijar_peticion_cuenta(0, fecha, &cfg).is_err());
        let mut w = Trabajo::abrir(PathBuf::from("sintetico.zip"), fixture.to_vec(), Some(Mode::Informes), corte, &cfg).unwrap();
        assert_eq!(w.mode(), Mode::Informes);
        assert!(!w.registros.is_empty());
        assert!(w.fijar_peticion_cuenta(0, chrono::NaiveDate::from_ymd_opt(2026, 12, 19), &cfg).is_err());
        assert!(w.fijar_peticion_cuenta(w.registros.len(), fecha, &cfg).is_err());
        w.fijar_peticion_cuenta(0, fecha, &cfg).unwrap();
        assert_eq!(w.registros[0].peticion_cuenta, fecha);
        let carpeta = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/test_out");
        let ruta = carpeta.join(format!("peticion_{}.json", chrono::Utc::now().timestamp_micros()));
        w.escribir_sesion(&ruta).unwrap();
        w.registros[0].peticion_cuenta = None;
        w.restaurar_desde(&ruta);
        assert_eq!(w.registros[0].peticion_cuenta, fecha);
    }

    /// C2.5: al abrir un paquete sin bitácoras se avisa, y las reglas reciben la marca.
    #[test]
    fn un_paquete_sin_bitacoras_se_abre_con_el_aviso() {
        use std::io::{Read, Write};
        let fixture = include_bytes!("../../contracts/csmp_capture_v1/fixtures/completa.zip");
        let mut origen = zip::ZipArchive::new(std::io::Cursor::new(fixture.as_slice())).unwrap();
        let mut salida = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for i in 0..origen.len() {
            let mut entrada = origen.by_index(i).unwrap();
            let nombre = entrada.name().to_string();
            let mut datos = Vec::new();
            entrada.read_to_end(&mut datos).unwrap();
            if nombre == "manifest.json" {
                let mut manifiesto: serde_json::Value = serde_json::from_slice(&datos).unwrap();
                manifiesto["bitacoras"] = serde_json::json!({"estado": "OMITIDA_POR_USUARIO"});
                datos = serde_json::to_vec(&manifiesto).unwrap();
            }
            salida.start_file(nombre, zip::write::SimpleFileOptions::default()).unwrap();
            salida.write_all(&datos).unwrap();
        }
        let marcado = salida.finish().unwrap().into_inner();
        let cfg = Config::default();
        let corte = chrono::NaiveDate::from_ymd_opt(2026, 10, 19).unwrap();
        const AVISO: &str = "Paquete sin bitácoras (omitidas al descargar).";
        let abrir = |bytes: Vec<u8>| Trabajo::abrir(PathBuf::from("sintetico.zip"), bytes, None, corte, &cfg).unwrap();
        assert!(abrir(fixture.to_vec()).avisos.iter().all(|a| a != AVISO));
        let w = abrir(marcado);
        assert!(w.paquete.as_ref().unwrap().fuente.bitacoras_omitidas());
        assert!(w.avisos.iter().any(|a| a == AVISO), "{:?}", w.avisos);
        assert!(!w.registros.is_empty());
    }

    #[test]
    fn mot01_y_bit01_usan_la_evidencia_verificada_del_zip() {
        use std::io::{Cursor, Read, Write};
        use serde_json::{json, Value};

        let fixture = include_bytes!("../../residencia/tests/datos/captura_espera.zip");
        let mut zip = zip::ZipArchive::new(Cursor::new(fixture)).unwrap();
        let mut archivos = BTreeMap::new();
        for i in 0..zip.len() {
            let mut archivo = zip.by_index(i).unwrap();
            let mut bytes = Vec::new();
            archivo.read_to_end(&mut bytes).unwrap();
            archivos.insert(archivo.name().to_owned(), bytes);
        }
        let armar = |programa: &str, egreso: &str| {
            let mut archivos = archivos.clone();
            let mut manifiesto: Value = serde_json::from_slice(&archivos["manifest.json"]).unwrap();
            for tabla in ["registros", "bitacoras", "incidencias", "historico_proteccion"] {
                let ruta = format!("data/{tabla}.csv");
                let mut lector = csv::Reader::from_reader(archivos[&ruta].as_slice());
                let cabecera = lector.headers().unwrap().clone();
                let campo = |k| cabecera.iter().position(|h| h == k).unwrap();
                let mut filas: Vec<Vec<String>> = lector.records().map(|f| f.unwrap().iter().map(str::to_owned).collect()).collect();
                match tabla {
                    "registros" => {
                        for f in &mut filas {
                            let d = json!({"RIT":"P-1-2099","TRIBUNAL":"Laja","NOMBRE":"Persona Ficticia","DERIVACION":"PRM Ficticio","T ESPERA":"70"});
                            f[campo("raw_json")] = d.to_string();
                            f[campo("normalized_json")] = d.to_string();
                        }
                    }
                    "bitacoras" => {
                        let f = filas.first_mut().unwrap();
                        f[campo("event_type")] = "Al tribunal".into();
                        f[campo("event_at")] = "2026-10-31".into();
                        f[campo("time_precision")] = "DIA".into();
                        f[campo("origin_verified")] = "false".into();
                        f[campo("text")] = "Gestión sintética del Centro.".into();
                        f[campo("response")] = "Respuesta sintética con advertencia.".into();
                    }
                    "incidencias" => {
                        let mut f = vec![String::new(); cabecera.len()];
                        f[campo("capture_id")] = manifiesto["capture_id"].as_str().unwrap().into();
                        f[campo("query_id")] = "q-bit-A1-espera".into();
                        f[campo("incident_id")] = "bit01-sintetica".into();
                        f[campo("phase")] = "bitacoras".into();
                        f[campo("code")] = "BITACORA_ADVERTENCIA".into();
                        f[campo("severity")] = "WARNING".into();
                        f[campo("message")] = "Advertencia sintética de respuesta del tribunal.".into();
                        f[campo("recoverable")] = "true".into();
                        filas.push(f);
                    }
                    _ => {
                        let f = filas.first_mut().unwrap();
                        f[campo("program_name")] = programa.into();
                        f[campo("egreso_date")] = egreso.into();
                        f[campo("raw_json")] = json!({"Fecha Ingreso":"10/25/2026","Fecha egreso":egreso}).to_string();
                    }
                }
                let mut salida = csv::Writer::from_writer(Vec::new());
                salida.write_record(&cabecera).unwrap();
                let recuento = filas.len();
                for f in filas { salida.write_record(f).unwrap(); }
                let bytes = salida.into_inner().unwrap();
                let item = manifiesto["files"].as_array_mut().unwrap().iter_mut().find(|f| f["path"] == ruta).unwrap();
                item["bytes"] = json!(bytes.len());
                item["rows"] = json!(recuento);
                item["sha256"] = json!(format!("{:x}", Sha256::digest(&bytes)));
                archivos.insert(ruta, bytes);
            }
            archivos.insert("manifest.json".into(), serde_json::to_vec(&manifiesto).unwrap());
            let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
            for (ruta, bytes) in archivos {
                zip.start_file(ruta, zip::write::SimpleFileOptions::default()).unwrap();
                zip.write_all(&bytes).unwrap();
            }
            zip.finish().unwrap().into_inner()
        };
        // MOT-01 rige sin las reglas OBS del 18-dic; con ellas, la decisión 7 (III-A) solo agrega la constancia.
        let cfg = Config { reglas_obs_dic2026: false, ..Config::default() };
        let corte = "2026-10-31".parse().unwrap();
        let abrir = |programa, egreso| Trabajo::abrir(PathBuf::from("sis-sintetico.zip"), armar(programa, egreso), Some(Mode::Espera), corte, &cfg).unwrap();
        let mut w = abrir("  prm  ficticio  ", "");
        assert_eq!(w.registros.len(), 1);
        let r = &w.registros[0];
        let cuerpo = "Atendido que en Sistema SIS se registra ingreso efectivo a la derivación \"PRM Ficticio\", se remite proyecto de resolución a fin de aplicar nomenclatura \"Ingreso Efectivo\", a fin de regularizar informáticamente la causa.";
        assert_eq!(r.propuesta, format!("{}{cuerpo}", prefijo_observacion("Persona Ficticia", "PRM Ficticio")));
        assert_eq!(r.eventos, [motor::ESPERA_INGRESO_EFECTIVO_SIS]);
        assert_eq!(r.acciones, ["NOMENCL"]);
        assert_eq!(r.res, "NOMENCL");
        let id = w.id_registro(r).unwrap();
        let cronologia = w.paquete.as_ref().unwrap().contextos[&id].cronologia.as_ref().unwrap();
        assert!(cronologia.ultimas.iter().chain(&cronologia.posteriores).chain(&cronologia.orden_incierto)
            .any(|e| e.al_tribunal && e.texto == "Gestión sintética del Centro."));
        assert!(!cronologia.sin_autoria.iter().any(|e| e.al_tribunal));
        assert!(!abrir("PRM Otro Ficticio", "").registros[0].eventos.iter().any(|e| e == motor::ESPERA_INGRESO_EFECTIVO_SIS));
        assert!(!abrir("PRM Ficticio", "13/10/2026").registros[0].eventos.iter().any(|e| e == motor::ESPERA_INGRESO_EFECTIVO_SIS));
        let obs = Config::default();
        let con_obs = Trabajo::abrir(PathBuf::from("sis-sintetico.zip"), armar("PRM Ficticio", ""), Some(Mode::Espera), corte, &obs).unwrap();
        let r = &con_obs.registros[0];
        assert!(!r.eventos.iter().any(|e| e == motor::ESPERA_INGRESO_EFECTIVO_SIS), "{:?}", r.eventos);
        assert!(r.propuesta.ends_with("(En SIS consta ingreso efectivo con fecha 25 de octubre de 2026)."), "{}", r.propuesta);
        assert!(!r.acciones.contains(&"NOMENCL"));
        let proyectos = productos::preparar_proyectos(&w, &cfg, false);
        assert_eq!(proyectos.len(), 1);
        assert_eq!(proyectos[0].vars["NOMENCLATURA"], "Ingreso Efectivo");
        assert!(productos::texto_proyecto(&proyectos[0]).iter().any(|p| p.contains("Ingreso Efectivo")));
        let (_candado, perfil) = crate::prueba_entorno::perfil_aislado();
        let ruta = crate::producto_excel::exportar(&w, &perfil.join("mot01"), None).unwrap();
        let hojas = lectura::read_sheets(&std::fs::read(ruta).unwrap()).unwrap();
        let filas = &hojas.iter().find(|h| h.rows.first().is_some_and(|r| r.iter().any(|v| v.display() == "RES"))).unwrap().rows;
        let res = filas[0].iter().position(|v| v.display() == "RES").unwrap();
        assert_eq!(filas[1][res].display(), "NOMENCL");
        w.aplicar_masivo(&[0], &AccionMasiva::Res("PC_IE".into())).unwrap();
        w.analizar(&cfg);
        assert_eq!(w.registros[0].res, "PC_IE");
    }

    /// F08: la gestión de correo de una fila y su línea base de sincronización sobreviven a la sesión.
    #[test]
    fn la_gestion_de_correo_sobrevive_a_la_sesion() {
        let mut w = Trabajo {
            registros: vec![Registro { fila_excel: 2, ..Default::default() }, Registro { fila_excel: 3, ..Default::default() }],
            ..Default::default()
        };
        w.registros[0].gestiones_correo.insert("medidas".into(), "omit".into());
        w.registros[0].sync_correo = Some(r#"{"medidas":"omit"}"#.into());
        let carpeta = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/test_out");
        let ruta = carpeta.join(format!("gestion_correo_{}.json", chrono::Utc::now().timestamp_micros()));
        w.escribir_sesion(&ruta).unwrap();
        w.registros[0].gestiones_correo.clear();
        w.registros[0].sync_correo = None;
        w.restaurar_desde(&ruta);
        assert_eq!(w.registros[0].gestiones_correo["medidas"], "omit");
        assert_eq!(w.registros[0].sync_correo.as_deref(), Some(r#"{"medidas":"omit"}"#));
        assert!(w.registros[1].gestiones_correo.is_empty(), "una fila sin gestión no se guarda");
    }

    use crate::productos;

    fn hoy() -> NaiveDate {
        NaiveDate::from_ymd_opt(2026, 11, 19).unwrap()
    }

    #[test]
    #[ignore = "requiere FLOW_E3_PAQUETE"]
    fn cumplimiento_usa_contexto_e3_del_exportador_python_para_el_proximo_informe() {
        let ruta = crate::prueba_entorno::requerida("FLOW_E3_PAQUETE");
        let cfg = Config { reglas_obs_dic2026: false, ..Config::default() };
        let mut trabajo = Trabajo::abrir_archivo(
            ruta.into(),
            Some(Mode::Cumplimiento),
            "2026-10-19".parse().unwrap(),
            &cfg,
        ).unwrap();
        assert_eq!(trabajo.registros.len(), 2);
        assert_eq!(trabajo.registros[0].fecha_hoja2, "2026-11-01".parse().ok());
        assert!(trabajo.registros[0].eventos.iter().any(|e| e == "CUMPLIMIENTO.C10_HOJA2"));
        assert_eq!(trabajo.registros[0].propuesta, "Persona PRM: Próximo informe de avance de PRM Centro vence el 1 de noviembre de 2026. Se hace presente que Persona cuenta con ingreso efectivo al programa PRM Ficticio. Asimismo, se hace presente que Persona cuenta con ingreso efectivo al programa FAE Otro Ficticio.");
        assert!(trabajo.registros[0].eventos.iter().any(|e| e == "HISTORIA.OTRO_PROGRAMA"));
        assert!(trabajo.registros[1].fecha_hoja2.is_none());
        assert_eq!(trabajo.cruce.as_deref(), Some("Calendario del ingreso"));
        for corte in ["2026-10-18", "2026-11-01"] {
            trabajo.corte = corte.parse().ok();
            trabajo.analizar(&cfg);
            assert!(trabajo.registros.iter().all(|r| r.fecha_hoja2.is_none()));
            assert!(trabajo.cruce.is_none());
        }
    }

    #[test]
    #[ignore = "requiere FLOW_E3_PAQUETE"]
    fn a2_consignacion_p1_y_sesion() {
        let ruta = crate::prueba_entorno::requerida("FLOW_E3_PAQUETE");
        let cfg = Config { reglas_obs_dic2026: false, ..Config::default() };
        let mut trabajo = Trabajo::abrir_archivo(
            ruta.clone().into(),
            Some(Mode::Cumplimiento),
            "2026-10-19".parse().unwrap(),
            &cfg,
        ).unwrap();

        assert!(trabajo.registros[0].eventos.iter().any(|e| e == "HISTORIA.OTRO_PROGRAMA"));
        assert_eq!(trabajo.registros[0].otros_programas.len(), 2);

        // 1. Consignar retira la frase y luego deja otros_programas vacio
        let msg = trabajo.consignar(0, "PRM Ficticio", true, &cfg);
        assert!(msg.is_some());
        assert!(!trabajo.registros[0].propuesta.contains("PRM Ficticio"));
        assert!(trabajo.registros[0].propuesta.contains("FAE Otro Ficticio"));
        assert_eq!(trabajo.registros[0].otros_programas, ["FAE Otro Ficticio"]);

        let msg2 = trabajo.consignar(0, "FAE Otro Ficticio", true, &cfg);
        assert!(msg2.is_some());
        assert!(!trabajo.registros[0].eventos.iter().any(|e| e == "HISTORIA.OTRO_PROGRAMA"));
        assert!(trabajo.registros[0].otros_programas.is_empty());

        // Consignar dos veces no cambia nada (idempotencia)
        let msg_repetido = trabajo.consignar(0, "PRM Ficticio", true, &cfg);
        assert!(msg_repetido.is_none());

        // Deshacer restituye la frase
        let msg_deshacer = trabajo.consignar(0, "PRM Ficticio", false, &cfg);
        assert!(msg_deshacer.is_some());
        assert!(trabajo.registros[0].propuesta.contains("PRM Ficticio"));
        assert_eq!(trabajo.registros[0].otros_programas, ["PRM Ficticio"]);

        // La consignación sobrevive a analizar
        trabajo.analizar(&cfg);
        assert!(trabajo.registros[0].propuesta.contains("PRM Ficticio"));
        assert!(!trabajo.registros[0].propuesta.contains("FAE Otro Ficticio"));

        // La consignación sobrevive al cambio de corte
        trabajo.corte = Some("2026-10-20".parse().unwrap());
        trabajo.analizar(&cfg);
        assert!(!trabajo.registros[0].propuesta.contains("FAE Otro Ficticio"));

        // La consignación sobrevive a guardar y restaurar sesión
        let temp_sesion = std::env::temp_dir().join("test_sesion_consignacion.json");
        trabajo.escribir_sesion(&temp_sesion).unwrap();

        let mut trabajo_restaurado = Trabajo::abrir_archivo(
            ruta.into(),
            Some(Mode::Cumplimiento),
            "2026-10-19".parse().unwrap(),
            &cfg,
        ).unwrap();
        trabajo_restaurado.restaurar_desde(&temp_sesion);
        trabajo_restaurado.analizar(&cfg);
        assert_eq!(trabajo_restaurado.consignaciones, trabajo.consignaciones);
        assert!(!trabajo_restaurado.registros[0].propuesta.contains("FAE Otro Ficticio"));
        let _ = std::fs::remove_file(&temp_sesion);

        // reiniciar la borra
        trabajo.reiniciar(&cfg);
        assert!(trabajo.consignaciones.is_empty());
        assert!(trabajo.registros[0].propuesta.contains("FAE Otro Ficticio"));

        // Una sesión antigua sin el campo consignaciones se lee sin error
        let sesion_antigua = serde_json::json!({
            "archivo": "contexto-e3.zip",
            "hash": "abc",
            "modo": "cumplimiento",
            "corte": "2026-10-19",
            "guardada": "2026-10-19T10:00:00",
            "decisiones": {}
        }).to_string();
        let sesion_parsed = serde_json::from_str::<Sesion>(&sesion_antigua);
        assert!(sesion_parsed.is_ok());
        assert!(sesion_parsed.unwrap().consignaciones.is_empty());
    }

    #[test]
    fn informes_atribuyen_la_historia_y_los_escritos_segun_flow_python() {
        let raiz = crate::prueba_entorno::requerida("FLOW_REFERENCIA");
        let ruta = PathBuf::from(raiz).join("rust/crates/flow-trabajo/tests/datos/paquete_estructura.zip");
        let esperado: serde_json::Value = serde_json::from_slice(&std::fs::read(ruta.with_extension("json")).unwrap()).unwrap();
        let corte = esperado["corte"].as_str().unwrap().parse().unwrap();
        let mut cfg = Config { redaccion_registro: false, ..Config::default() };
        let mut trabajo = Trabajo::abrir_archivo(ruta, Some(Mode::Informes), corte, &cfg).unwrap();
        let filas = esperado["filas"].as_array().unwrap();
        assert_eq!(trabajo.registros.len(), filas.len());
        for (r, fila) in trabajo.registros.iter().zip(filas) {
            let id = &fila["id"];
            assert_eq!(r.propuesta, fila["observacion"].as_str().unwrap(), "{id}");
            assert_eq!(serde_json::json!(&r.eventos), fila["reglas"], "{id}");
            assert_eq!(serde_json::json!(&r.acciones), fila["acciones"], "{id}");
            assert_eq!(serde_json::json!(&r.marcas), fila["marcas"], "{id}");
        }
        let proyectos = productos::preparar_proyectos(&trabajo, &cfg, false);
        let nomencl = proyectos.iter().find(|p| p.tipo == "NOMENCL").unwrap();
        assert_eq!(nomencl.vars["NOMENCLATURA"], "Ingreso Informe de Cumplimiento X");
        assert_eq!(nomencl.registros, [2]);
        assert!(productos::texto_proyecto(nomencl).iter()
            .any(|p| p.contains("Ingreso Informe de Cumplimiento X")));
        trabajo.registros[2].editada = Some("Aplicar nomenclatura «Ingreso informe de diagnóstico».".into());
        let proyectos = productos::preparar_proyectos(&trabajo, &cfg, false);
        let nomencl = proyectos.iter().find(|p| p.tipo == "NOMENCL").unwrap();
        assert_eq!(nomencl.vars["NOMENCLATURA"], "Ingreso informe de diagnóstico");
        cfg.desactivadas.insert("HISTORIA.INFORME_AVANCE_PENDIENTE".into());
        trabajo.analizar(&cfg);
        assert!(trabajo.registros[1].acciones.is_empty());
        assert!(!trabajo.registros[1].propuesta.contains("Pendiente de resolver"));
    }

    #[test]
    #[ignore = "requiere FLOW_E3_PAQUETE"]
    fn espera_coteja_folio_y_correo_del_contexto_e3_del_exportador_python() {
        let ruta = crate::prueba_entorno::requerida("FLOW_E3_PAQUETE");
        let trabajo = Trabajo::abrir_archivo(
            PathBuf::from(ruta).with_file_name("contexto-e3-espera.zip"),
            Some(Mode::Espera),
            "2026-10-19".parse().unwrap(),
            &Config { reglas_obs_dic2026: false, ..Config::default() },
        ).unwrap();
        let registro = &trabajo.registros[0];
        assert_eq!(registro.propuesta, concat!(
            "Persona DCE: Medida revisada, a la espera de ingreso efectivo. ",
            "Ingreso al programa DCE Ficticio ordenado en resolución de fecha 13 de octubre de 2026 (folio 9120). ",
            "Se remite correo al programa consultando fecha estimada de ingreso."
        ));
        assert_eq!(registro.eventos, ["HISTORIA.E04_CON_FOLIO", "ESPERA.E05_SOLO_CORREO"]);
        assert_eq!(registro.acciones, ["programa_espera"]);
        assert!(!trabajo.registros[1].eventos.iter().any(|e| e.starts_with("HISTORIA.")));
    }

    #[test]
    fn calendario_91_conserva_precedencia_y_aviso_al_abrir_trabajo() {
        let raiz = crate::prueba_entorno::requerida("FLOW_REFERENCIA");
        let ruta = PathBuf::from(raiz).join("rust/crates/flow-trabajo/tests/datos/paquete_flujo.zip");
        let trabajo = Trabajo::abrir_archivo(
            ruta,
            Some(Mode::Cumplimiento),
            "2026-10-20".parse().unwrap(),
            &Config::default(),
        ).unwrap();
        assert_eq!(trabajo.registros[0].fecha_hoja2, "2026-11-15".parse().ok());
        assert_eq!(trabajo.cruce.as_deref(), Some("Hoja2 (calendario 91)"));
        assert_eq!(trabajo.registros[0].avisos.iter().filter(|a| a.starts_with("CAL-03")).map(String::as_str).collect::<Vec<_>>(), [
            "CAL-03: Hoja2 (calendario 91) indica el 15 de noviembre de 2026 y el calendario del ingreso no tiene un próximo informe pendiente; revisar en RUS."
        ]);
        assert!(trabajo.registros[1..].iter().all(|r| r.fecha_hoja2.is_none() && r.avisos.iter().all(|a| !a.starts_with("CAL-03"))));
    }

    #[test]
    #[ignore = "requiere FLOW_E3_PAQUETE"]
    fn informes_coteja_contexto_e3_del_exportador_python_con_una_sola_fecha() {
        let ruta = crate::prueba_entorno::requerida("FLOW_E3_PAQUETE");
        let trabajo = Trabajo::abrir_archivo(
            PathBuf::from(ruta).with_file_name("contexto-e3-informes.zip"),
            Some(Mode::Informes),
            "2026-10-19".parse().unwrap(),
            &Config { reglas_obs_dic2026: false, ..Config::default() },
        ).unwrap();
        let avisos: Vec<_> = trabajo.registros.iter().flat_map(|r| &r.avisos)
            .filter(|a| a.starts_with("CAL-03")).map(String::as_str).collect();
        assert_eq!(avisos, [
            "CAL-03: la pestaña Informes indica vencimiento el 10 de octubre de 2026 y el calendario del ingreso proyecta el informe pendiente el 1 de noviembre de 2026; revisar en RUS."
        ]);
    }

    #[test]
    #[ignore = "requiere FLOW_E3_PAQUETE"]
    fn trabajo_reitera_contexto_e3_del_exportador_python_solo_para_el_ingreso() {
        let ruta = crate::prueba_entorno::requerida("FLOW_E3_PAQUETE");
        let mut cfg = Config { reglas_obs_dic2026: false, ..Config::default() };
        let mut w = Trabajo::abrir_archivo(
            PathBuf::from(ruta).with_file_name("contexto-e3-reiteracion.zip"),
            Some(Mode::Cumplimiento),
            "2026-10-19".parse().unwrap(),
            &cfg,
        ).unwrap();
        assert_eq!(w.registros[0].propuesta, "Persona PRM: Se reitera observación anterior del 12 de agosto de 2026.");
        assert!(w.registros[0].eventos.iter().any(|r| r == "COMUN.REITERA_OBSERVACION"));
        assert!(w.registros[1].eventos.iter().all(|r| r != "COMUN.REITERA_OBSERVACION"));
        let acciones = w.registros[0].acciones.clone();
        cfg.desactivadas.insert("COMUN.REITERA_OBSERVACION".into());
        w.analizar(&cfg);
        assert!(w.registros[0].propuesta.ends_with("vence el 1 de noviembre de 2026."));
        assert_eq!(w.registros[0].acciones, acciones);
    }

    #[test]
    fn la_edicion_masiva_cambia_solo_lo_pedido_y_se_deshace() {
        use crate::trabajo::AccionMasiva::{Res, Revisada};
        let cfg = Config::default();
        let p = crate::demo::libro(Mode::Espera, hoy()).unwrap();
        let bytes = std::fs::read(&p).unwrap();
        let mut w = Trabajo::abrir(p, bytes, Some(Mode::Espera), hoy(), &cfg).unwrap();
        w.registros[1].editada = Some("Edición propia".into());
        w.registros[2].excluido = true;
        // Revisar: las filas excluidas no se tocan y la observación editada se conserva.
        assert_eq!(w.aplicar_masivo(&[0, 1, 2, 3], &Revisada(true)), Ok(3));
        assert!(w.registros[0].revisada && w.registros[1].revisada && !w.registros[2].revisada && w.registros[3].revisada);
        assert_eq!(w.registros[1].editada.as_deref(), Some("Edición propia"));
        // Repetir no cambia nada ni suma al historial.
        assert_eq!(w.aplicar_masivo(&[0, 1, 2, 3], &Revisada(true)), Ok(0));
        assert_eq!(w.historial.len(), 1);
        // RES para varias filas; un tipo inválido o una selección vacía se rechazan sin tocar nada.
        assert_eq!(w.aplicar_masivo(&[0, 1], &Res("PC_IE".into())), Ok(2));
        assert_eq!(w.aplicar_masivo(&[0], &Res("OTRO".into())), Err("Tipo de resolución no válido.".into()));
        assert_eq!(w.aplicar_masivo(&[], &Revisada(true)), Err("Selecciona registros del trabajo actual.".into()));
        assert_eq!(w.aplicar_masivo(&[10_000], &Revisada(true)), Err("Selecciona registros del trabajo actual.".into()));
        assert_eq!((w.registros[0].res.as_str(), w.registros[3].res.as_str()), ("PC_IE", ""));
        // Deshacer vuelve atrás de a una edición masiva.
        assert!(w.deshacer());
        assert!(w.registros[0].res.is_empty() && w.registros[1].res.is_empty() && w.registros[0].revisada);
        assert!(w.deshacer());
        assert!(!w.registros[0].revisada && !w.registros[3].revisada);
        assert_eq!(w.registros[1].editada.as_deref(), Some("Edición propia"));
        assert!(!w.deshacer());
    }

    #[test]
    fn flujo_completo_con_ejemplo() {
        let cfg = Config::default();
        // Salidas de prueba dentro de target/, en una carpeta nueva por ejecución.
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target").join("test_out").join(format!("{}", chrono::Local::now().timestamp_millis()));
        std::fs::create_dir_all(&dir).unwrap();
        for m in Mode::ALL {
            let p = crate::demo::libro(m, hoy()).unwrap();
            let bytes = std::fs::read(&p).unwrap();
            let w = Trabajo::abrir(p, bytes, Some(m), hoy(), &cfg).unwrap();
            assert_eq!(w.mode(), m);
            assert_eq!(w.registros.len(), 18, "{m:?}");
            assert!(w.registros.iter().filter(|r| !r.propuesta.is_empty()).count() >= 10, "{m:?}");
            let x = productos::excel_observaciones(&w, &dir).unwrap();
            let back = crate::lectura::read_sheets(&std::fs::read(&x).unwrap()).unwrap();
            let datos = back.iter().find(|h| h.name == m.label().to_uppercase()).expect("hoja de datos");
            assert!(datos.rows[0].iter().any(|c| c.display() == "OBSERVACION"));
            assert_eq!(back.len(), 6, "{m:?}: libro con las hojas de servicio");
            let o = productos::OpcionesCorreo { modalidades: &["RES", "AMB", "FAE", "DCE"], tribunales: &[], solo_seleccionadas: false };
            let bs = productos::preparar_borradores(&w, &cfg, &o);
            assert!(!bs.is_empty(), "{m:?}");
            for b in &bs {
                let e = productos::guardar_eml(b, &dir).unwrap();
                let t = std::fs::read_to_string(&e).unwrap();
                assert!(t.contains("Cc: ucc_concepcion@pjud.cl"));
                assert!(t.starts_with("X-Unsent: 1"));
            }
            let ps = productos::preparar_proyectos(&w, &cfg, false);
            if m != Mode::Cumplimiento {
                assert!(!ps.is_empty(), "{m:?}");
                let d = productos::generar_word(&ps, &dir, hoy()).unwrap();
                let docs: Vec<_> = std::fs::read_dir(&d).unwrap().filter_map(Result::ok).map(|e| e.path()).collect();
                assert_eq!(docs.len(), ps.iter().filter(|p| p.incluir).count(), "{m:?}");
                assert!(docs.iter().all(|p| p.extension().is_some_and(|x| x == "docx") && std::fs::metadata(p).unwrap().len() > 500));
            } else {
                assert!(w.cruce.is_some());
                assert!(w.registros.iter().any(|r| r.eventos.iter().any(|e| e == "CUMPLIMIENTO.C10_HOJA2")));
            }
        }
        let p = crate::demo::libro(Mode::Espera, hoy()).unwrap();
        let inf = crate::anon::ejecutar(&[p], &dir.join("anon"), &crate::anon::Opciones::default());
        assert!(inf.errores.is_empty(), "{:?}", inf.errores);
        let s = crate::lectura::read_sheets(&std::fs::read(&inf.creados[0]).unwrap()).unwrap();
        let todo: String = s[0].rows.iter().flatten().map(|c| c.display()).collect::<Vec<_>>().join("|");
        assert!(!todo.contains("Ejemplo Uno"), "{todo}");
        assert!(todo.contains("Persona Ficticia"));
        assert!(todo.contains("PRM Ficticio Laja"), "las columnas del motor se conservan");
    }

    /// Texto de una columna lógica del registro analizado (para clasificar R6 por el nombre del programa).
    fn texto_de(trabajo: &Trabajo, registro: &Registro, clave: &str) -> String {
        trabajo
            .cols
            .get(clave)
            .and_then(|indice| registro.values.get(*indice))
            .map(Cell::display)
            .unwrap_or_default()
    }

    /// Compara la observación de Python con la de Rust admitiendo solo R1 (C10 omitida) y R6 (nombre de programa).
    /// Es la misma clasificación del paquete B: `titulo_programa`/`titulo_programa_registro` y la oración C10.
    fn clasificar_observacion(
        esperada: &str,
        obtenida: &str,
        programa: &str,
        tiene_r1: bool,
    ) -> Option<&'static str> {
        if esperada == obtenida {
            return Some("identica");
        }
        let mut base = esperada.to_string();
        if tiene_r1 {
            let re_c10 = regex::Regex::new(r"\s*Próximo informe de avance de [^.]* vence el [^.]*\.").unwrap();
            if !re_c10.is_match(&base) || re_c10.is_match(obtenida) {
                return None;
            }
            base = re_c10.replace(&base, "").to_string();
        }
        let py = titulo_programa(programa);
        let rs = titulo_programa_registro(programa);
        let ajustada = if py.is_empty() || py == rs {
            base.clone()
        } else {
            base.replace(&py, &rs)
        };
        let es_r6 = ajustada != base;
        if ajustada == obtenida {
            if tiene_r1 {
                Some("R1")
            } else if es_r6 {
                Some("R6")
            } else {
                None
            }
        } else {
            None
        }
    }

    /// Compara fila a fila observación, reglas y marcas de Trabajo contra la salida de Python del paquete C.
    /// `cuenta` = [idénticas, R1, R6]; toda otra diferencia va a `fallos`.
    fn comparar_paquete_c(
        trabajo: &Trabajo,
        esperadas: &[&serde_json::Value],
        etapa: &str,
        corte: NaiveDate,
        cuenta: &mut [usize; 3],
        fallos: &mut Vec<String>,
    ) {
        for (indice, (registro, fila)) in trabajo.registros.iter().zip(esperadas).enumerate() {
            let esperada = fila["observacion"].as_str().unwrap();
            let reglas_esperadas: Vec<&str> = fila["reglas"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|r| r.as_str())
                .collect();
            let marcas_esperadas = fila["marcas"].clone();
            let reglas_ok = registro
                .eventos
                .iter()
                .map(String::as_str)
                .eq(reglas_esperadas.iter().copied());
            let marcas_ok = serde_json::to_value(&registro.marcas).unwrap() == marcas_esperadas;
            if !reglas_ok || !marcas_ok {
                fallos.push(format!(
                    "{} {etapa} {corte} fila {indice}: reglas/marcas distintas\n  esp reglas {:?} / obt {:?}\n  esp marcas {} / obt {}",
                    fila["record_id"].as_str().unwrap_or(""),
                    reglas_esperadas,
                    registro.eventos,
                    marcas_esperadas,
                    serde_json::to_value(&registro.marcas).unwrap()
                ));
                continue;
            }
            let programa = texto_de(trabajo, registro, "programa");
            let tiene_r1 = registro.eventos.iter().any(|e| e == "CUMPLIMIENTO.C05_POR_VENCER")
                && registro.eventos.iter().any(|e| e == "CUMPLIMIENTO.C10_HOJA2");
            match clasificar_observacion(esperada, &registro.propuesta, &programa, tiene_r1) {
                Some("identica") => cuenta[0] += 1,
                Some("R1") => cuenta[1] += 1,
                Some("R6") => cuenta[2] += 1,
                _ => fallos.push(format!(
                    "{} {etapa} {corte} fila {indice}: observación distinta\n  esp: {esperada}\n  obt: {}",
                    fila["record_id"].as_str().unwrap_or(""),
                    registro.propuesta
                )),
            }
        }
    }

    /// Paquete C: abre `contexto-e3-historia.zip` en Trabajo en las tres etapas y dos cortes, y compara contra la
    /// salida de `app/qa/esperado_contexto_e3.py`. Sin variables falla; no termina con `return`.
    #[test]
    #[ignore = "requiere FLOW_E3_HISTORIA y FLOW_E3_ESPERADO"]
    fn paquete_c_contexto_e3_historia_igual_a_python() {
        let (Ok(zip), Ok(esperado_ruta)) = (
            std::env::var("FLOW_E3_HISTORIA"),
            std::env::var("FLOW_E3_ESPERADO"),
        ) else {
            panic!("FLOW_E3_HISTORIA y FLOW_E3_ESPERADO son obligatorias para el paquete C");
        };
        let esperado: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&esperado_ruta).unwrap()).unwrap();
        let filas = esperado["filas"].as_array().unwrap();
        let corte_fijo: NaiveDate = esperado["corte_fijo"].as_str().unwrap().parse().unwrap();
        let corte_movido: NaiveDate = esperado["corte_movido"].as_str().unwrap().parse().unwrap();
        let cfg = Config { reglas_obs_dic2026: false, ..Config::default() };
        let mut etapas = 0usize;
        let (mut filas_total, mut identicas, mut r1, mut r6) = (0usize, 0usize, 0usize, 0usize);
        let (mut filas_corte, mut identicas_corte, mut constancias) = (0usize, 0usize, 0usize);
        let mut fallos = Vec::new();

        for etapa in ["ESPERA", "CUMPLIMIENTO", "INFORMES"] {
            let modo = match etapa {
                "ESPERA" => Mode::Espera,
                "CUMPLIMIENTO" => Mode::Cumplimiento,
                _ => Mode::Informes,
            };
            let esperadas: Vec<&serde_json::Value> = filas
                .iter()
                .filter(|f| f["etapa"] == etapa && f["corte"] == corte_fijo.to_string())
                .collect();
            if esperadas.is_empty() {
                if let Some(no_aplica) = esperado["no_aplica"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .find(|n| n["etapa"] == etapa)
                {
                    println!(
                        "PAQUETE_C_NO_APLICA: etapa {etapa}, {}",
                        no_aplica["motivo"].as_str().unwrap_or("")
                    );
                }
                continue;
            }
            etapas += 1;
            filas_total += esperadas.len();
            let trabajo = Trabajo::abrir_archivo(
                PathBuf::from(&zip),
                Some(modo),
                corte_fijo,
                &cfg,
            )
            .unwrap_or_else(|e| panic!("no se pudo abrir el paquete C en {etapa}: {e}"));
            assert_eq!(
                trabajo.registros.len(),
                esperadas.len(),
                "{etapa}: filas distintas a las de Python"
            );
            let mut cuenta = [0usize; 3];
            comparar_paquete_c(&trabajo, &esperadas, etapa, corte_fijo, &mut cuenta, &mut fallos);
            identicas += cuenta[0];
            r1 += cuenta[1];
            r6 += cuenta[2];

            let movidas: Vec<&serde_json::Value> = filas
                .iter()
                .filter(|f| f["etapa"] == etapa && f["corte"] == corte_movido.to_string())
                .collect();
            if movidas.is_empty() {
                continue;
            }
            let trabajo_corte = Trabajo::abrir_archivo(
                PathBuf::from(&zip),
                Some(modo),
                corte_movido,
                &cfg,
            )
            .unwrap_or_else(|e| panic!("no se pudo abrir el paquete C en {etapa} al corte movido: {e}"));
            assert_eq!(
                trabajo_corte.registros.len(),
                movidas.len(),
                "{etapa}: filas distintas al corte movido"
            );
            filas_corte += movidas.len();
            let mut cuenta = [0usize; 3];
            comparar_paquete_c(&trabajo_corte, &movidas, etapa, corte_movido, &mut cuenta, &mut fallos);
            identicas_corte += cuenta[0];
            constancias += trabajo_corte
                .registros
                .iter()
                .filter(|r| r.eventos.iter().any(|e| e.starts_with("HISTORIA.")))
                .count();
        }

        for no_aplica in esperado["no_aplica"].as_array().unwrap() {
            println!(
                "PAQUETE_C_NO_APLICA: etapa {}, {}",
                no_aplica["etapa"].as_str().unwrap_or(""),
                no_aplica["motivo"].as_str().unwrap_or("")
            );
        }
        for fallo in &fallos {
            println!("FALLA {fallo}");
        }
        println!(
            "PAQUETE_C: etapas {etapas}, filas {filas_total}, identicas {identicas}, R1 {r1}, R6 {r6}, fallos {}",
            fallos.len()
        );
        println!(
            "PAQUETE_C_CORTE: filas {filas_corte}, identicas {identicas_corte}, constancias_historia {constancias}, fallos {}",
            fallos.len()
        );
        assert_eq!(etapas, 3, "el paquete C debe abrir Espera, Cumplimiento e Informes");
        assert_eq!(filas_total, 6, "el paquete C debe traer seis filas en el corte fijo");
        assert_eq!(constancias, 0, "el corte movido no debe tener constancias de historia");
        assert_eq!(identicas_corte, filas_corte, "el corte movido debe coincidir con Python en todas las filas");
        assert!(fallos.is_empty(), "el paquete C tiene diferencias no admitidas");
    }

    /// Medición: 20.000 registros (el máximo operativo del original). `cargo test --release -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn velocidad_20000() {
        let cfg = Config::default();
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target").join("test_out");
        std::fs::create_dir_all(&dir).unwrap();
        let base = crate::lectura::read_sheets(&std::fs::read(crate::demo::libro(Mode::Espera, hoy()).unwrap()).unwrap()).unwrap();
        let headers: Vec<String> = base[0].rows[0].iter().map(|c| c.display()).collect();
        let mut rows = Vec::new();
        while rows.len() < 20_000 {
            for (k, r) in base[0].rows.iter().skip(1).enumerate() {
                let mut v: Vec<String> = r.iter().map(|c| c.display()).collect();
                v[0] = format!("X-{}-2099", rows.len() + k);
                rows.push(v);
            }
        }
        rows.truncate(20_000);
        let p = dir.join("velocidad_20000.xlsx");
        crate::productos::escribir_xlsx(&[("Espera", headers, rows)], &p).unwrap();
        let t0 = std::time::Instant::now();
        let w = Trabajo::abrir(p, std::fs::read(dir.join("velocidad_20000.xlsx")).unwrap(), Some(Mode::Espera), hoy(), &cfg).unwrap();
        let total = t0.elapsed();
        let t1 = std::time::Instant::now();
        let x = crate::productos::excel_observaciones(&w, &dir).unwrap();
        println!("VELOCIDAD: {} registros leídos y analizados en {:?} (reglas {} ms); Excel de observaciones en {:?} ({})", w.registros.len(), total, w.analisis_ms, t1.elapsed(), x.display());
        assert_eq!(w.registros.len(), 20_000);
    }

    /// Formatos reales de SITFA (.xls HTML, XML 2003 y BIFF): FLOW_FIXTURES apunta a una carpeta con ellos.
    #[test]
    fn formatos_sitfa() {
        let d = crate::prueba_entorno::requerida("FLOW_FIXTURES");
        let cfg = Config::default();
        for f in ["espera_html.xls", "espera_xml.xls", "espera_biff.xls"] {
            let p = std::path::Path::new(&d).join(f);
            let bytes = std::fs::read(&p).unwrap();
            let w = Trabajo::abrir(p.clone(), bytes, None, hoy(), &cfg).unwrap_or_else(|e| panic!("{f}: {e}"));
            assert_eq!(w.mode(), Mode::Espera, "{f}");
            assert!(w.registros.len() >= 2, "{f}");
            for r in &w.registros {
                println!("{f}: {} | {:?}", r.propuesta, r.avisos);
            }
            assert!(w.registros[0].propuesta.starts_with("Sofía PRM:"), "{f}: {}", w.registros[0].propuesta);
        }
    }

    fn comparar_anulacion(corte: NaiveDate, caso: &serde_json::Value) -> Vec<String> {
        let mut cfg = Config { redaccion_registro: false, ..Config::default() };
        cfg.contactos.insert("AFT EJEMPLO UNO".into(), "aft1@ejemplo.invalid".into());
        if let Some(t) = cfg.tribunales.get_mut("LAJA") {
            t.para = "laja@ejemplo.invalid".into();
        }
        let modo = match caso["modo"].as_str().unwrap() {
            "CUMPLIMIENTO" => Mode::Cumplimiento,
            "INFORMES" => Mode::Informes,
            _ => Mode::Espera,
        };
        let mut libro = rust_xlsxwriter::Workbook::new();
        let hoja = libro.add_worksheet();
        hoja.set_name("informe_1").unwrap();
        for (c, h) in caso["encabezados"].as_array().unwrap().iter().enumerate() {
            hoja.write_string(0, c as u16, h.as_str().unwrap()).unwrap();
        }
        for (i, fila) in caso["filas"].as_array().unwrap().iter().enumerate() {
            for (c, v) in fila.as_array().unwrap().iter().enumerate() {
                match v.as_f64() {
                    Some(n) => hoja.write_number(1 + i as u32, c as u16, n).unwrap(),
                    None => hoja.write_string(1 + i as u32, c as u16, v.as_str().unwrap_or("")).unwrap(),
                };
            }
        }
        let bytes = libro.save_to_buffer().unwrap();
        let mut w = Trabajo::abrir(PathBuf::from("anulaciones.xlsx"), bytes, Some(modo), corte, &cfg).unwrap();
        let mut error = None;
        for paso in caso["pasos"].as_array().unwrap() {
            match paso["op"].as_str().unwrap() {
                "apply" => {
                    let fila = paso["fila"].as_u64().unwrap() as usize;
                    let mapa: BTreeMap<String, String> = paso["overrides"]
                        .as_object()
                        .unwrap()
                        .iter()
                        .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_string()))
                        .collect();
                    if let Err(e) = w.aplicar_anulaciones(fila, mapa, &cfg) {
                        error = Some(e);
                    }
                }
                "undo" => {
                    assert!(w.deshacer(), "deshacer debe revertir la anulación");
                }
                otro => panic!("operación desconocida {otro}"),
            }
        }
        let mut d = Vec::new();
        match (error, caso.get("error").and_then(|v| v.as_str())) {
            (Some(obt), Some(esp)) if obt == esp => {}
            (None, None) => {}
            (obt, esp) => d.push(format!("error Rust {obt:?} · Python {esp:?}")),
        }
        for (i, esp) in caso["despues"].as_array().unwrap().iter().enumerate() {
            let r = &w.registros[i];
            let obs_esp = esp["observacion"].as_str().unwrap();
            if r.propuesta != obs_esp {
                d.push(format!("fila {i} obs: Rust {:?} · Python {obs_esp:?}", r.propuesta));
            }
            let reg_esp: Vec<String> = esp["reglas"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
            if r.eventos != reg_esp {
                d.push(format!("fila {i} reglas: Rust {:?} · Python {reg_esp:?}", r.eventos));
            }
            let acc_esp: Vec<String> = esp["acciones"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
            let acc_obt: Vec<String> = r.acciones.iter().map(|s| s.to_string()).collect();
            if acc_obt != acc_esp {
                d.push(format!("fila {i} acciones: Rust {acc_obt:?} · Python {acc_esp:?}"));
            }
            let mar_esp: Vec<String> = esp["marcas"].as_array().unwrap().iter().map(|v| v.as_str().unwrap().to_string()).collect();
            let mar_obt: Vec<String> = r.marcas.iter().map(|m| m.codigo.clone()).collect();
            if mar_obt != mar_esp {
                d.push(format!("fila {i} marcas: Rust {mar_obt:?} · Python {mar_esp:?}"));
            }
            let ov_esp: BTreeMap<String, String> = esp["overrides"]
                .as_object()
                .unwrap()
                .iter()
                .map(|(k, v)| (k.clone(), v.as_str().unwrap().to_string()))
                .collect();
            if r.anulaciones != ov_esp {
                d.push(format!("fila {i} overrides: Rust {:?} · Python {ov_esp:?}", r.anulaciones));
            }
        }
        if let Some(borradores_esp) = caso.get("borradores").and_then(|v| v.as_array()) {
            let borradores_obt = productos::preparar_borradores(
                &w,
                &cfg,
                &productos::OpcionesCorreo {
                    modalidades: &["RES", "AMB", "FAE", "DCE"],
                    tribunales: &[],
                    solo_seleccionadas: false,
                },
            );
            let prog_esp: Vec<_> = borradores_obt.iter().filter(|b| b.kind == "programa_espera").collect();
            if prog_esp.len() != borradores_esp.len() {
                d.push(format!("borradores len: Rust {} · Python {}", prog_esp.len(), borradores_esp.len()));
            } else if let Some((obt, esp)) = prog_esp.first().zip(borradores_esp.first()) {
                let mut filas_obt = vec![obt.nomina.as_ref().unwrap().headers.clone()];
                filas_obt.extend(obt.nomina.as_ref().unwrap().rows.clone());
                let filas_esp: Vec<Vec<String>> = esp["filas"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|f| f.as_array().unwrap().iter().map(|c| c.as_str().unwrap().to_string()).collect())
                    .collect();
                if filas_obt != filas_esp {
                    d.push(format!("nómina borrador: Rust {filas_obt:?} · Python {filas_esp:?}"));
                }
            }
        }
        d
    }

    /// E-A10 (F08): anulaciones de columnas de origen por fila (`apply(overrides=…)`, `_prepass_peers` y `undo`)
    /// contra Flow Python (`app/qa/generar_anulaciones.py`).
    #[test]
    fn anulaciones_iguales_a_python() {
        let datos: serde_json::Value = serde_json::from_str(include_str!("../tests/datos/anulaciones.json")).unwrap();
        let corte = NaiveDate::parse_from_str(datos["corte"].as_str().unwrap(), "%Y-%m-%d").unwrap();
        let casos = datos["casos"].as_array().unwrap();
        let (mut ok, mut fallos) = (0, Vec::new());
        for c in casos {
            let d = comparar_anulacion(corte, c);
            if d.is_empty() {
                ok += 1;
            } else {
                fallos.push(format!("{}:\n  {}", c["escenario"], d.join("\n  ")));
            }
        }
        for f in &fallos {
            println!("FALLA {f}");
        }
        println!("ANULACIONES: {ok}/{}, fallos {}", casos.len(), fallos.len());
        assert_eq!(casos.len(), 13, "el oráculo debe traer 13 casos");
        assert!(fallos.is_empty());
    }

    #[test]
    fn oraculo_de_anulaciones_detecta_alteraciones() {
        let datos: serde_json::Value = serde_json::from_str(include_str!("../tests/datos/anulaciones.json")).unwrap();
        let corte = NaiveDate::parse_from_str(datos["corte"].as_str().unwrap(), "%Y-%m-%d").unwrap();
        let mut caso = datos["casos"].as_array().unwrap().iter().find(|c| c["escenario"] == "espera_crea_duplicidad_en_par").unwrap().clone();
        assert!(comparar_anulacion(corte, &caso).is_empty());
        caso["despues"][0]["marcas"] = serde_json::json!([]);
        assert!(!comparar_anulacion(corte, &caso).is_empty(), "una marca esperada alterada no se detecta");
    }

    #[test]
    fn las_anulaciones_sobreviven_a_la_sesion_y_conciliacion() {
        let cfg = Config::default();
        let p = crate::demo::libro(Mode::Espera, hoy()).unwrap();
        let bytes = std::fs::read(&p).unwrap();
        let mut w = Trabajo::abrir(p.clone(), bytes.clone(), Some(Mode::Espera), hoy(), &cfg).unwrap();
        w.aplicar_anulaciones(0, BTreeMap::from([("espera".into(), "0".into())]), &cfg).unwrap();
        assert_eq!(w.registros[0].anulaciones["espera"], "0");
        assert!(!w.registros[0].acciones.contains(&"programa_espera"));

        let ruta = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/test_out")
            .join(format!("anulaciones_sesion_{}.json", chrono::Utc::now().timestamp_micros()));
        w.escribir_sesion(&ruta).unwrap();
        let mut w2 = Trabajo::abrir(p, bytes, Some(Mode::Espera), hoy(), &cfg).unwrap();
        w2.restaurar_desde(&ruta);
        w2.analizar(&cfg);
        assert_eq!(w2.registros[0].anulaciones["espera"], "0");
        assert!(!w2.registros[0].acciones.contains(&"programa_espera"));
        let _ = std::fs::remove_file(&ruta);
    }
}
