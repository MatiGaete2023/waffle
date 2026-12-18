//! Configuración del usuario: umbrales, textos de observaciones, contactos y plantillas de correo.
//! Se guarda solo en este equipo (%APPDATA%\FlowRust).

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

pub const CC_OBLIGATORIO: &str = "ucc_concepcion@pjud.cl";
pub const RETENCION_DIAS: i64 = 60;
pub const SESIONES_ANTERIORES: usize = 10;

/// (clave, valor por defecto, etiqueta)
pub const UMBRALES: [(&str, i64, &str); 16] = [
    ("espera_dce", 0, "Espera DCE: consultar ingreso desde"),
    ("espera_laja", 30, "Espera Laja: proyecto y correo desde"),
    ("espera_mulchen", 30, "Espera Mulchén: proyecto y correo desde"),
    ("espera_tome", 60, "Espera Tomé: correo desde"),
    ("proyecto_tome", 60, "Espera Tomé: proyecto desde"),
    ("mayoria", 60, "Avisar mayoría de edad dentro de"),
    ("oido", 45, "Oído: considerar reciente hasta"),
    ("resolucion_reciente", 30, "Resolución reciente: menos de"),
    ("ingreso_reciente", 30, "Ingreso reciente: hasta"),
    ("medida", 45, "Avisar medida por vencer dentro de"),
    ("informe", 30, "Avisar informe por vencer dentro de"),
    ("ficha_antigua", 180, "Ficha individual antigua: más de"),
    ("ficha_reciente", 30, "Ficha individual reciente: hasta"),
    ("ficha_fae", 120, "Ficha FAE ausente: ingreso hace más de"),
    ("prorroga_reciente", 90, "Prórroga reciente (marcar para revisión): hasta"),
    ("ventana_busqueda", 60, "Órdenes de búsqueda: solo la historia de los últimos"),
];

/// Textos aprobados de las observaciones (clave «MODO.ID» → texto con variables {VAR}).
pub const TEXTOS: [(&str, &str); 58] = [
    ("COMUN.NO_SEGUIMIENTO", "La derivación {PROGRAMA} no se encuentra sujeta a seguimiento por este Centro."),
    ("COMUN.MAYORIA_EDAD", "{PNOMBRE} alcanzó la mayoría de edad el {FECHA_MAYORIA}. Se sugiere egresar la medida."),
    ("COMUN.PROXIMA_MAYORIA", "{PNOMBRE} alcanzará la mayoría de edad el {FECHA_MAYORIA}."),
    ("COMUN.CURADOR", "No registra curador ad litem en RUS. Se sugiere asociarlo informáticamente."),
    ("COMUN.CURADOR_SIN_DESIGNACION", "No registra curador ad litem en RUS."),
    ("COMUN.OIDO", "Oído el {FECHA_OIDO}."),
    ("COMUN.PROX_AUDIENCIA", "Audiencia decretada para el {FECHA_AUDIENCIA}."),
    ("COMUN.PROX_AUDIENCIAS", "Audiencias decretadas para {FECHAS_AUDIENCIA}."),
    ("COMUN.REITERA_OBSERVACION", "Se reitera observación anterior del {FECHA_OBSERVACION_ANTERIOR}."),
    ("ESPERA.E04_RESOLUCION_RECIENTE", "Medida revisada, a la espera de ingreso efectivo. Ingreso al programa {PROGRAMA} ordenado el {FECHA_RESOLUCION}. (Observación administrativa; no requiere gestión del Tribunal)."),
    ("HISTORIA.E04_CON_FOLIO", "Medida revisada, a la espera de ingreso efectivo. Ingreso al programa {PROGRAMA} ordenado en resolución de fecha {FECHA_RESOLUCION} (folio {FOLIO}). (Observación administrativa; no requiere gestión del Tribunal)."),
    ("ESPERA.E05_SOLO_CORREO", "Medida revisada, a la espera de ingreso efectivo. Se remite correo al programa consultando fecha estimada de ingreso."),
    ("ESPERA.E05_PROYECTO_Y_CORREO", "Medida revisada, a la espera de ingreso efectivo. Se remite proyecto de resolución pidiendo cuenta del ingreso efectivo y correo al programa consultando fecha estimada de ingreso."),
    ("ESPERA.E06_SIN_RESOLUCION", "Medida revisada, a la espera de ingreso efectivo al programa {PROGRAMA}."),
    ("CUMPLIMIENTO.C03_INGRESO_RECIENTE", "Ingreso efectivo al programa {PROGRAMA} registrado el {FECHA_INGRESO}."),
    ("CUMPLIMIENTO.C04_VENCIDA", "Medida vencida en RUS desde el {FECHA_EGRESO_PROYECTADO}."),
    ("CUMPLIMIENTO.C05_VENCE_HOY", "Medida con vencimiento en RUS hoy, {FECHA_EGRESO_PROYECTADO}."),
    ("CUMPLIMIENTO.C05_POR_VENCER", "Medida próxima a vencer en RUS el {FECHA_EGRESO_PROYECTADO}."),
    ("CUMPLIMIENTO.C07_SIN_FICHA", "No registra ficha individual en RUS. Se sugiere confeccionarla."),
    ("CUMPLIMIENTO.C07_FICHA_ANTIGUA", "Ficha individual actualizada por última vez el {FECHA_FICHA_INDIVIDUAL}. Se sugiere actualizarla."),
    ("CUMPLIMIENTO.C07_FICHA_RECIENTE", "Ficha individual actualizada el {FECHA_FICHA_INDIVIDUAL}."),
    ("CUMPLIMIENTO.C08_FICHA_FAE", "{PNOMBRE} no registra ficha FAE en RUS. Se sugiere confeccionarla."),
    ("CUMPLIMIENTO.C09_SIN_OBSERVACIONES", "Medida revisada, sin observaciones."),
    ("CUMPLIMIENTO.C10_HOJA2", "Próximo informe de avance de {PROGRAMA} vence el {FECHA_VENCIMIENTO}."),
    ("INFORMES.I01_VENCIDO_DCE", "Informe diagnóstico vencido desde el {FECHA_VENCIMIENTO}. Se deja constancia de que se remite proyecto de resolución pidiendo cuenta del informe y, de igual manera, correo al programa {PROGRAMA} requiriendo su envío."),
    ("INFORMES.I01_VENCIDO_GENERAL", "Informe de avance vencido desde el {FECHA_VENCIMIENTO}. Se deja constancia de que se remite proyecto de resolución pidiendo cuenta del informe y, de igual manera, correo al programa {PROGRAMA} requiriendo su envío."),
    ("INFORMES.I02_POR_VENCER_DCE", "Se remite correo al programa {PROGRAMA} informando que el informe diagnóstico debe ser remitido a más tardar el {FECHA_VENCIMIENTO}."),
    ("INFORMES.I02_POR_VENCER_GENERAL", "Se remite correo al programa {PROGRAMA} informando que el próximo informe de avance vence el {FECHA_VENCIMIENTO}."),
    ("INFORMES.I02_MARGEN_DCE", "Informe diagnóstico vencido en RUS desde el {FECHA_VENCIMIENTO}. Se remite correo al programa {PROGRAMA} requiriendo su envío a más tardar el {FECHA_LIMITE}."),
    ("HISTORIA.MEDIDA_SIN_VIGENCIA", "Medida sin vigencia en RUS desde el {FECHA_EGRESO_PROYECTADO}."),
    ("HISTORIA.EGRESO_PROYECTADO", "RUS registra como fecha de egreso proyectado el {FECHA_EGRESO_PROYECTADO}."),
    ("HISTORIA.EGRESO_POSTERIOR_MAYORIA", "El egreso proyectado es posterior a la mayoría de edad."),
    ("HISTORIA.EGRESO_POSTERIOR_MAYORIA_FECHA", "El egreso proyectado es posterior a la mayoría de edad, que se alcanza el {FECHA_MAYORIA}."),
    ("HISTORIA.T5_INSTITUCIONES", "Atendido que en sistema de seguimiento RUS se visualizan {N} instituciones distintas como curadores ad litem de {PNOMBRE}, se sugiere eliminar aquellas designaciones que no se encuentren vigentes."),
    ("HISTORIA.J2_ACUMULADOS", "Registra {N} informes vencidos en RUS; el más antiguo venció el {FECHA}."),
    ("HISTORIA.MEDIDA_REVISADA", "Medida revisada."),
    ("HISTORIA.SERVICIO_INGRESO", "Tribunal dispone ingreso a {PROGRAMA}, en resolución de fecha {FECHA} (folio {FOLIO})."),
    ("HISTORIA.OTRO_PROGRAMA", "Se hace presente que {PNOMBRE} cuenta con ingreso efectivo al programa {OTRO_PROGRAMA}."),
    ("HISTORIA.INFORME_AVANCE_PENDIENTE", "Pendiente de resolver, informe de avance."),
    ("HISTORIA.BASE_TRAMITE", "Se hace presente que en resolución de fecha {FECHA} (folio {FOLIO}), consta el trámite «{DESC}»."),
    ("HISTORIA.R11_ORDEN", "Se hace presente que en resolución de fecha {FECHA} (folio {FOLIO}), se decretó orden de búsqueda."),
    ("HISTORIA.R11_PIDE_CUENTA", "Posteriormente, en resolución de fecha {FECHA} (folio {FOLIO}), se pidió cuenta de la búsqueda."),
    ("HISTORIA.R11_SIN_EFECTO", "Luego, en resolución de fecha {FECHA} (folio {FOLIO}), se dejó sin efecto la búsqueda."),
    ("HISTORIA.R11_TERMINO", "Luego, en resolución de fecha {FECHA} (folio {FOLIO}), se dispuso el término de la búsqueda."),
    ("HISTORIA.CONTINUIDAD_ATENCION", "Se hace presente que en resolución de fecha {FECHA} (folio {FOLIO}), consta respuesta sobre la continuidad de atención."),
    ("HISTORIA.SOLICITUD_DCE", "Informe clínico diagnóstico ordenado en autos, se encuentra en la causa en resolución de fecha {FECHA} (folio {FOLIO}), a la espera de lo que se resuelva en la audiencia respectiva."),
    ("HISTORIA.REITERA", "{MATERIA}; se reitera la sugerencia formulada en la observación del {FECHA_ANTERIOR}."),
    ("HISTORIA.MATERIA_CURADOR", "No registra curador ad litem en RUS"),
    ("HISTORIA.MATERIA_SIN_FICHA", "No registra ficha individual en RUS"),
    ("HISTORIA.MATERIA_SIN_FAE", "No registra ficha FAE en RUS"),
    ("HISTORIA.P_FINALIZADA", "La causa se encuentra finalizada, se deja constancia de que se remite proyecto de resolución que aplica nomenclatura «Egreso de servicio protección especializada y otras redes» a fin de regularizar informáticamente la causa."),
    ("HISTORIA.C10_ESCRITO", "Informe de avance recepcionado en resolución de fecha {FECHA_ESCRITO} (folio {FOLIO_ESCRITO}). Se deja constancia de que se remite proyecto de resolución que aplica la nomenclatura «Ingreso Informe de Cumplimiento X» a fin de regularizar informáticamente la causa."),
    ("HISTORIA.I01_SIN_ENVIO_GENERAL", "Informe de avance vencido desde el {FECHA_VENCIMIENTO}."),
    ("HISTORIA.I01_SIN_ENVIO_DCE", "Informe diagnóstico vencido desde el {FECHA_VENCIMIENTO}."),
    ("HISTORIA.INFORME_REVISAR_ASOCIACION", "Se hace presente que el informe de {PROGRAMA} registra ingreso a folio {FOLIO} y figura pendiente en el calendario. Se sugiere revisar su asociación con la fecha proyectada {FECHA_PROYECTADA}."),
    ("HISTORIA.INFORME_INGRESADO", "Se hace presente que en resolución de fecha {FECHA} (folio {FOLIO}), se ingresa el informe de cumplimiento."),
    ("CUMPLIMIENTO.C09_BASE_BREVE", "Medida revisada."),
    ("ESPERA.E07_PROYECCION", "Medida revisada, a la espera de ingreso efectivo. {PROYECCION}"),
];

/// Umbrales propios de las reglas OBS del 18-dic-2026 (sin equivalente en Flow Python; el verificador de paridad no los lee).
pub const UMBRALES_REGISTRO: [(&str, i64, &str); 2] = [
    ("peticion_cuenta", 30, "Petición de cuenta indicada por el revisor: reiterar desde"),
    ("similitud_programas", 80, "Programas equivalentes: similitud mínima (%)"),
];

/// Textos de las reglas OBS del 18-dic-2026 (64 decisiones del usuario). Solo rigen con `reglas_obs_dic2026` y la
/// redacción del registro; con la bandera desactivada el motor usa `TEXTOS` (paridad con Flow Python).
pub const TEXTOS_REGISTRO: [(&str, &str); 24] = [
    ("ESPERA.E07_PROYECCION_FUTURA", "Medida revisada, a la espera de ingreso efectivo. El programa proyecta el ingreso para {MES_PROYECTADO}. Por parte de este Centro solamente se remite correo electrónico al programa consultando la fecha estimada de ingreso."),
    ("ESPERA.E07_PROYECCION_MES", "Medida revisada, a la espera de ingreso efectivo. El programa proyectó el ingreso para {MES_PROYECTADO}. Se remite correo electrónico al programa consultando la fecha de ingreso efectivo."),
    ("ESPERA.E07_PROYECCION_VENCIDA", "El programa proyectó el ingreso efectivo para {MES_PROYECTADO}. Al {FECHA_CORTE}, RUS mantiene la intervención en espera."),
    ("ESPERA.E07_VENCIDA_SOLO_CORREO", "El programa proyectó el ingreso efectivo para {MES_PROYECTADO}. Al {FECHA_CORTE}, RUS mantiene la intervención en espera. Se remite correo electrónico al programa consultando al respecto."),
    ("ESPERA.E07_VENCIDA_PROYECTO_Y_CORREO", "El programa proyectó el ingreso efectivo para {MES_PROYECTADO}. Al {FECHA_CORTE}, RUS mantiene la intervención en espera. Se remite proyecto de resolución pidiendo cuenta del ingreso efectivo y correo electrónico al programa consultando al respecto."),
    ("REGISTRO.SIS_INGRESO_EFECTIVO", "(En SIS consta ingreso efectivo con fecha {FECHA_INGRESO})."),
    ("REGISTRO.PRORROGA", "Por resolución de fecha {FECHA} (folio {FOLIO}) se prorroga la vigencia de la medida hasta el {EGRESO}."),
    ("REGISTRO.PRORROGA_SIN_TERMINO", "Por resolución de fecha {FECHA} (folio {FOLIO}) se prorroga la vigencia de la medida."),
    ("REGISTRO.T5_INSTITUCIONES", "{PNOMBRE} registra {N} instituciones distintas como curadores ad litem en RUS. Se sugiere regularizar dicha situación."),
    ("REGISTRO.MATERIA_INSTITUCIONES", "{PNOMBRE} registra {N} instituciones distintas como curadores ad litem en RUS"),
    ("REGISTRO.MATERIA_FICHA_ANTIGUA", "Ficha individual actualizada por última vez el {FECHA_FICHA_INDIVIDUAL}"),
    ("REGISTRO.PROXIMA_MAYORIA_EGRESO", "{PNOMBRE} alcanzará la mayoría de edad el {FECHA_MAYORIA}, con anterioridad a la fecha de egreso proyectado registrada en RUS."),
    ("REGISTRO.P_FINALIZADA", "Atendido que la causa se encuentra finalizada, se remite proyecto de resolución que aplica nomenclatura “Egreso de servicio protección especializada y otras redes”, a fin de regularizar informáticamente la causa."),
    ("REGISTRO.OTRO_PROGRAMA_SIS", "Se hace presente que {PNOMBRE} cuenta con ingreso efectivo {PROGRAMAS}, según consta en SIS."),
    ("REGISTRO.I01_PENDIENTE_GENERAL", "Informe de avance vencido en RUS desde el {FECHA_VENCIMIENTO}."),
    ("REGISTRO.I01_PENDIENTE_DCE", "Informe diagnóstico vencido en RUS desde el {FECHA_VENCIMIENTO}."),
    ("REGISTRO.I01_CUENTA_EN_PLAZO", "{INFORME} vencido desde el {FECHA_VENCIMIENTO}. El Tribunal pidió cuenta del informe el {FECHA_PETICION}; el plazo de {DIAS} días para su entrega se encuentra en curso."),
    ("REGISTRO.I01_REITERA_GENERAL", "Informe de avance vencido desde el {FECHA_VENCIMIENTO}. Habiéndose pedido cuenta del informe el {FECHA_PETICION} sin que conste su entrega, se remite proyecto de resolución reiterando lo pedido y correo al programa {PROGRAMA} requiriendo su envío."),
    ("REGISTRO.I01_REITERA_DCE", "Informe diagnóstico vencido desde el {FECHA_VENCIMIENTO}. Habiéndose pedido cuenta del informe el {FECHA_PETICION} sin que conste su entrega, se remite proyecto de resolución reiterando lo pedido y correo al programa {PROGRAMA} requiriendo su envío."),
    ("REGISTRO.R11_ORDEN", "Por resolución de fecha {FECHA} (folio {FOLIO}) se decretó orden de búsqueda."),
    ("REGISTRO.R11_ORDEN_Y_CIERRE", "Por resolución de fecha {FECHA} (folio {FOLIO}) se decretó orden de búsqueda, que {CIERRE} por resolución de fecha {FECHA_CIERRE} (folio {FOLIO_CIERRE})."),
    ("REGISTRO.R11_CIERRE", "Por resolución de fecha {FECHA_CIERRE} (folio {FOLIO_CIERRE}) {CIERRE} la orden de búsqueda decretada el {FECHA}."),
    ("REGISTRO.R11_PIDE_CUENTA", "Por resolución de fecha {FECHA} (folio {FOLIO}) se pidió cuenta de la orden de búsqueda."),
    ("REGISTRO.TRAMITES_MISMA_RESOLUCION", "En resolución de fecha {FECHA} (folio {FOLIO}), constan los trámites {LISTA}."),
];

pub fn texto_base(key: &str) -> &'static str {
    TEXTOS.iter().chain(&TEXTOS_CORREO).chain(&TEXTOS_REGISTRO).find(|(k, _)| *k == key).map(|(_, t)| *t).unwrap_or("")
}

/// Decisión R9 del 04-dic-2026: en las filas descargadas con el filtro de medidas «Por vencer (a 45 días)» (reporte 4)
/// o «Vencidos» (reporte 5), la observación deja constancia del correo al Tribunal. Son textos propios y editables;
/// la regla (el evento) sigue siendo la de Flow Python, y en toda otra fila rige su texto de `TEXTOS`.
pub const TEXTOS_CORREO: [(&str, &str); 2] = [
    ("CUMPLIMIENTO.C04_VENCIDA_CORREO", "Se remite correo electrónico al Tribunal informando que la medida se encuentra vencida en RUS desde el {FECHA_EGRESO_PROYECTADO}."),
    ("CUMPLIMIENTO.C05_POR_VENCER_CORREO", "Se remite correo electrónico al Tribunal a fin de informar que la medida se encuentra próxima a vencer en RUS el {FECHA_EGRESO_PROYECTADO}."),
];

/// Texto R9 de una regla, si lo tiene.
pub fn clave_correo(regla: &str) -> Option<&'static str> {
    match regla {
        "CUMPLIMIENTO.C04_VENCIDA" => Some("CUMPLIMIENTO.C04_VENCIDA_CORREO"),
        "CUMPLIMIENTO.C05_POR_VENCER" => Some("CUMPLIMIENTO.C05_POR_VENCER_CORREO"),
        _ => None,
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlantillaCorreo {
    pub nombre: String,
    pub asunto: String,
    pub cuerpo: String,
    /// Destinatario: "programa" o "tribunal".
    pub destino: String,
    pub adjunto: bool,
    pub usa_modalidades: bool,
    /// Una plantilla archivada no se ofrece para preparar correos (`archivada`).
    #[serde(default)]
    pub archivada: bool,
    /// Comportamiento operativo cuando la plantilla es una copia (`categoria`); vacío: el de su clave.
    #[serde(default)]
    pub categoria: String,
}

pub fn plantillas_base() -> BTreeMap<String, PlantillaCorreo> {
    let mut m = BTreeMap::new();
    let mut add = |k: &str, nombre: &str, asunto: &str, cuerpo: &str, destino: &str, adjunto: bool, modal: bool| {
        m.insert(
            k.to_string(),
            PlantillaCorreo {
                nombre: nombre.into(),
                asunto: asunto.into(),
                cuerpo: cuerpo.into(),
                destino: destino.into(),
                adjunto,
                usa_modalidades: modal,
                archivada: false,
                categoria: String::new(),
            },
        );
    };
    for (k, etapa, low) in [("espera", "Espera", "espera"), ("cumplimiento", "Cumplimiento", "cumplimiento"), ("informes", "Informes", "informes")] {
        add(
            k,
            &format!("{etapa} — informativo al tribunal"),
            &format!("Revisión pestaña \"{etapa}\" del módulo RUS — {{TRIBUNAL}}"),
            &format!("Buen día:\n\nJunto con saludar, se informa que pestaña {low} del módulo RUS en SITFA, se revisaron todos los registros pertenecientes a {{ALCANCE_MODALIDADES}} y se registraron observaciones en bitácora.\n\nAtte. a Ud.,"),
            "tribunal",
            false,
            true,
        );
    }
    add(
        "medidas",
        "Medidas sin vigencia y por vencer",
        "Medidas sin vigencia y por vencer — {TRIBUNAL} — {FECHA}",
        "Buen día:\n\nJunto con saludar, se remite archivo Excel adjunto con nomina de medidas sin vigencia y por vencer al día {FECHA} en {ALCANCE_MODALIDADES}.\n\nAtte. a Ud.,",
        "tribunal",
        true,
        true,
    );
    add(
        "proyectos",
        "Reporte de proyectos de resolución",
        "Reporte de proyectos de resolución — {TRIBUNAL} — {PERIODO}",
        "Buen día:\n\nJunto con saludar, se remite reporte de proyectos de resolución elaborados durante {PERIODO}, para su conocimiento y gestión.\n\nAtte. a Ud.,",
        "tribunal",
        true,
        false,
    );
    add(
        "especial",
        "Gestión particular / situación especial",
        "Gestión particular RUS — {TRIBUNAL} — {FECHA}",
        "Buen día:\n\nJunto con saludar, se remiten antecedentes para revisión y gestión particular del Tribunal.\n\nAtte. a Ud.,",
        "tribunal",
        false,
        false,
    );
    add(
        "programa_espera",
        "Lista de espera · programa",
        "Lista de espera — {PROGRAMA} — {TRIBUNAL}",
        "Buen día:\n\nJunto con saludar, se acompaña nómina de registros en lista de espera de {PROGRAMA}, correspondientes a {TRIBUNAL}. Se solicita informar la fecha estimada de ingreso efectivo y el estado de las gestiones realizadas.\n\nAtentamente,",
        "programa",
        true,
        false,
    );
    add(
        "programa_vencido",
        "Informes pendientes · programa",
        "Informes pendientes — {PROGRAMA} — {TRIBUNAL}",
        "Buen día:\n\nJunto con saludar, se acompaña nómina de informes que figuran pendientes de entrega en RUS, correspondientes a {PROGRAMA} y {TRIBUNAL}. Se solicita informar su estado y remitir los antecedentes que correspondan, o precisar si ya fueron presentados.\n\nAtentamente,",
        "programa",
        true,
        false,
    );
    add(
        "programa_por_vencer",
        "Informes por vencer · programa",
        "Informes por vencer — {PROGRAMA} — {TRIBUNAL}",
        "Buen día:\n\nJunto con saludar, se envía planilla con RIT de causas en las cuales, informes de avances se encuentran pronto a vencer. Se ruega acusar recibo de la información.\n\nAtte. a Ud.,",
        "programa",
        true,
        false,
    );
    m
}

#[derive(Clone, Debug, Serialize, Deserialize, Default)]
pub struct Tribunal {
    pub nombre: String,
    pub para: String,
}

/// U07 (D16): saludo de los correos, elegido por lote en Correos.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Saludo {
    /// El de cada plantilla, sin cambios (comportamiento anterior).
    #[default]
    MantenerPlantilla,
    BuenosDias,
    BuenasTardes,
    /// «Estimados:» (decisión del usuario, 17-dic-2026).
    Neutro,
}

impl Saludo {
    pub const TODOS: [Saludo; 4] = [Saludo::MantenerPlantilla, Saludo::BuenosDias, Saludo::BuenasTardes, Saludo::Neutro];

    pub fn etiqueta(self) -> &'static str {
        match self {
            Saludo::MantenerPlantilla => "Mantener plantilla",
            Saludo::BuenosDias => "Buenos días:",
            Saludo::BuenasTardes => "Buenas tardes:",
            Saludo::Neutro => "Estimados:",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub umbrales: BTreeMap<String, i64>,
    /// Textos editados por el usuario (solo los que difieren del texto base).
    pub textos: BTreeMap<String, String>,
    pub desactivadas: BTreeSet<String>,
    /// Programa → correos (separados por «;»).
    pub contactos: BTreeMap<String, String>,
    pub contactos_python_migrados: bool,
    pub catastro_python_migrado: bool,
    pub configuracion_python_migrada: bool,
    pub tribunales: BTreeMap<String, Tribunal>,
    pub cc_adicional: String,
    pub firma: String,
    pub plantillas: BTreeMap<String, PlantillaCorreo>,
    /// Alias → nombre del contacto (programa) al que apuntan.
    pub aliases: BTreeMap<String, String>,
    /// Versión anterior de cada plantilla editada, para «Restaurar» (`template_backups`).
    pub plantillas_anteriores: BTreeMap<String, PlantillaCorreo>,
    pub carpeta_productos: String,
    /// Carpeta adicional de actualizaciones (por ejemplo, en OneDrive institucional); vacía: solo la fija.
    pub carpeta_actualizaciones_adicional: String,
    /// U07: saludo de los correos; se recuerda la última elección.
    pub saludo: Saludo,
    /// U13: ofrecer también entregas de desarrollo (Debug, sin secuencia o de otro canal). Por defecto, no.
    pub actualizaciones_desarrollo: bool,
    pub tema_oscuro: bool,
    /// Apaga las transiciones de la interfaz (paneles, desplegables, resaltados).
    pub reducir_movimiento: bool,
    pub periodo: String,
    /// true: guardar en Borradores de Outlook; false: archivos .eml.
    pub destino_outlook: bool,
    /// Cuenta de Outlook (dirección SMTP o nombre visible exactos) donde se guardan los borradores; vacío: la predeterminada.
    pub cuenta_outlook: String,
    /// Guarda en este equipo solo conteos y marcas de tiempo de cada ciclo (nunca datos de casos).
    pub metricas_locales: bool,
    /// Redacción del registro mensual del usuario (decisiones R1–R6 del 20-nov-2026). false: textos de Flow Python.
    pub redaccion_registro: bool,
    /// Reglas OBS del 18-dic-2026 (64 decisiones y precisiones I-B, II-B, III-A, IV-A). Solo rige con
    /// `redaccion_registro`; desmarcada, el motor conserva la redacción del 20-nov.
    pub reglas_obs_dic2026: bool,
}

impl Default for Config {
    fn default() -> Self {
        let mut tribunales = BTreeMap::new();
        tribunales.insert("LAJA".into(), Tribunal { nombre: "Jgdo. L. y G. de Laja".into(), para: String::new() });
        tribunales.insert("MULCHEN".into(), Tribunal { nombre: "Jgdo. L. y G. de Mulchén".into(), para: String::new() });
        tribunales.insert("TOME".into(), Tribunal { nombre: "Juzgado de Familia de Tomé".into(), para: String::new() });
        Config {
            umbrales: UMBRALES.iter().chain(UMBRALES_REGISTRO.iter()).map(|(k, v, _)| (k.to_string(), *v)).collect(),
            textos: BTreeMap::new(),
            desactivadas: BTreeSet::new(),
            contactos: BTreeMap::new(),
            contactos_python_migrados: false,
            catastro_python_migrado: false,
            configuracion_python_migrada: false,
            tribunales,
            cc_adicional: String::new(),
            firma: String::new(),
            plantillas: plantillas_base(),
            aliases: BTreeMap::new(),
            plantillas_anteriores: BTreeMap::new(),
            carpeta_productos: String::new(),
            carpeta_actualizaciones_adicional: String::new(),
            saludo: Saludo::MantenerPlantilla,
            actualizaciones_desarrollo: false,
            tema_oscuro: false,
            reducir_movimiento: false,
            periodo: "el período revisado".into(),
            destino_outlook: false,
            cuenta_outlook: String::new(),
            metricas_locales: false,
            redaccion_registro: true,
            reglas_obs_dic2026: true,
        }
    }
}

impl Config {
    pub fn umbral(&self, k: &str) -> i64 {
        self.umbrales
            .get(k)
            .copied()
            .unwrap_or_else(|| {
                UMBRALES.iter().chain(UMBRALES_REGISTRO.iter()).find(|(n, _, _)| *n == k).map(|(_, v, _)| *v).unwrap_or(30)
            })
    }

    /// Reglas OBS del 18-dic-2026 activas (requieren la redacción del registro).
    pub fn obs_dic2026(&self) -> bool {
        self.redaccion_registro && self.reglas_obs_dic2026
    }

    pub fn texto(&self, k: &str) -> String {
        self.textos.get(k).cloned().unwrap_or_else(|| texto_base(k).to_string())
    }

    /// Completa lo que una configuración anterior no tiene, sin cambiar lo existente.
    pub fn completar(&mut self) {
        for (k, v, _) in UMBRALES.into_iter().chain(UMBRALES_REGISTRO) {
            self.umbrales.entry(k.to_string()).or_insert(v);
        }
        for (k, p) in plantillas_base() {
            self.plantillas.entry(k).or_insert(p);
        }
        let base = Config::default();
        for (k, t) in base.tribunales {
            self.tribunales.entry(k).or_insert(t);
        }
    }

    pub fn tribunal_nombre(&self, clave_trib: &str, original: &str) -> String {
        let exact = self
            .tribunales
            .get(clave_trib)
            .filter(|t| !t.nombre.is_empty())
            .map(|t| t.nombre.clone());
        exact
            .or_else(|| {
                let k = crate::util::clave(clave_trib);
                if k.is_empty() {
                    return None;
                }
                self.tribunales
                    .iter()
                    .find(|(tk, t)| {
                        !t.nombre.is_empty()
                            && (crate::util::clave(tk) == k || crate::util::clave(&t.nombre) == k)
                    })
                    .map(|(_, t)| t.nombre.clone())
            })
            .unwrap_or_else(|| original.to_string())
    }

    fn buscar_contacto_clave(&self, k: &str) -> Option<String> {
        if k.is_empty() {
            return None;
        }
        let mut directos: BTreeSet<String> = self
            .contactos
            .iter()
            .filter(|(n, v)| !v.trim().is_empty() && crate::util::clave(n) == k)
            .map(|(_, v)| v.clone())
            .collect();
        if directos.len() == 1 {
            return directos.pop_first();
        }
        if directos.len() > 1 {
            return None;
        }
        let mut por_alias: BTreeSet<String> = BTreeSet::new();
        for (a, destino) in &self.aliases {
            if crate::util::clave(a) == k {
                let dk = crate::util::clave(destino);
                for (n, v) in &self.contactos {
                    if !v.trim().is_empty() && crate::util::clave(n) == dk {
                        por_alias.insert(v.clone());
                    }
                }
            }
        }
        if por_alias.len() == 1 {
            por_alias.pop_first()
        } else {
            None
        }
    }

    /// Correos de un programa (comparación sin tildes ni mayúsculas):
    /// 1) coincidencia exacta por `clave()` en `contactos` o `aliases`;
    /// 2) coincidencia tras `sin_parentesis(programa)`, solo si produce una única dirección inequívoca.
    pub fn contacto_programa(&self, programa: &str) -> String {
        let k_exacta = crate::util::clave(programa);
        if let Some(v) = self.buscar_contacto_clave(&k_exacta) {
            return v;
        }
        let limpio = crate::util::sin_parentesis(programa);
        let k_limpia = crate::util::clave(&limpio);
        if !k_limpia.is_empty() && k_limpia != k_exacta {
            if let Some(v) = self.buscar_contacto_clave(&k_limpia) {
                return v;
            }
        }
        String::new()
    }

    /// Sugiere hasta `max` contactos existentes por tokens compartidos o prefijo de sigla.
    pub fn sugerir_contactos(&self, programa: &str, max: usize) -> Vec<(String, String)> {
        if max == 0 || programa.trim().is_empty() {
            return Vec::new();
        }
        const STOPWORDS: &[&str] = &["de", "del", "la", "las", "el", "los", "y", "en", "a", "con", "por", "para"];
        let tokenizar = |txt: &str| -> (String, String, Vec<String>) {
            let limpio = crate::util::sin_parentesis(txt);
            let k = crate::util::clave(&limpio);
            let todos: Vec<String> = k.split_whitespace().map(str::to_string).collect();
            let sigla = todos.first().cloned().unwrap_or_default();
            let significativos: Vec<String> = todos
                .iter()
                .filter(|t| t.len() >= 2 && !STOPWORDS.contains(&t.as_str()))
                .cloned()
                .collect();
            let base = if significativos.is_empty() { todos } else { significativos };
            (k, sigla, base)
        };

        let k_exacta = crate::util::clave(programa);
        let (k_prog, sigla_q, tokens_q) = tokenizar(programa);
        if tokens_q.is_empty() {
            return Vec::new();
        }
        let q_set: BTreeSet<&str> = tokens_q.iter().map(String::as_str).collect();
        let mut candidatos: Vec<(usize, usize, usize, String, String)> = Vec::new();

        for (nombre, correo) in &self.contactos {
            if correo.trim().is_empty() {
                continue;
            }
            if crate::util::clave(nombre) == k_exacta {
                continue;
            }
            let (k_cand, sigla_c, tokens_c) = tokenizar(nombre);
            if tokens_c.is_empty() {
                continue;
            }
            let c_set: BTreeSet<&str> = tokens_c.iter().map(String::as_str).collect();
            let comunes = q_set.intersection(&c_set).count();
            let misma_sigla = !sigla_q.is_empty() && sigla_q == sigla_c;
            let prefijo_sigla = !misma_sigla
                && sigla_q.len() >= 2
                && sigla_c.len() >= 2
                && (sigla_c.starts_with(&sigla_q) || sigla_q.starts_with(&sigla_c));
            let mut score = comunes * 10;
            if misma_sigla {
                score += 8;
            } else if prefijo_sigla {
                score += 4;
            }
            if !k_prog.is_empty() && !k_cand.is_empty() && (k_cand.contains(&k_prog) || k_prog.contains(&k_cand)) {
                score += 6;
            }
            if score == 0 {
                continue;
            }
            let diff_len = tokens_q.len().abs_diff(tokens_c.len());
            candidatos.push((score, comunes, usize::MAX - diff_len, nombre.clone(), correo.clone()));
        }

        candidatos.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| b.1.cmp(&a.1))
                .then_with(|| b.2.cmp(&a.2))
                .then_with(|| a.3.cmp(&b.3))
        });
        candidatos.into_iter().take(max).map(|(_, _, _, n, c)| (n, c)).collect()
    }

    pub fn cc(&self) -> String {
        let mut v = vec![CC_OBLIGATORIO.to_string()];
        for e in emails(&self.cc_adicional) {
            if !v.iter().any(|x| x.eq_ignore_ascii_case(&e)) {
                v.push(e);
            }
        }
        cc_obligatorio(&v.join("; "))
    }
}

/// Normaliza separadores y garantiza la dirección institucional completa, no una subcadena.
pub(crate) fn cc_obligatorio(txt: &str) -> String {
    let limpio = sanitizar_cabecera(txt);
    let mut partes: Vec<&str> = limpio.split([';', ',']).map(str::trim).filter(|s| !s.is_empty()).collect();
    if !partes.iter().any(|s| s.eq_ignore_ascii_case(CC_OBLIGATORIO)) { partes.insert(0, CC_OBLIGATORIO); }
    partes.join("; ")
}

pub(crate) fn sanitizar_cabecera(txt: &str) -> String {
    txt.replace(['\r', '\n', '"'], " ")
}

pub fn emails(txt: &str) -> Vec<String> {
    txt.split([';', ',', ' ', '\n'])
        .map(|s| s.trim().to_string())
        .filter(|s| s.contains('@'))
        .collect()
}

pub fn data_dir() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".config")))
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("FlowRust")
}

pub fn config_path() -> PathBuf {
    data_dir().join("config.json")
}

fn leer_archivos_python() -> (Option<String>, Option<String>) {
    let Some(base) = std::env::var_os("LOCALAPPDATA").or_else(|| std::env::var_os("HOME")) else {
        return (None, None);
    };
    let base = PathBuf::from(base).join("CSMP_Personal");
    let catastro = std::fs::read_to_string(base.join("contactos.json")).ok();
    let configuracion = std::fs::read_to_string(base.join("configuracion.json")).ok();
    (catastro, configuracion)
}

pub fn load() -> (Config, Option<String>) {
    let path = config_path();
    let (mut c, mut aviso, persistir) = match std::fs::read_to_string(&path) {
        Ok(t) => match serde_json::from_str::<Config>(&t) {
            Ok(mut c) => {
                c.completar();
                (c, None, true)
            }
            Err(e) => (
                Config::default(),
                Some(format!("No se pudo leer la configuración guardada ({e}); se conserva el archivo y se usan los valores base.")),
                false,
            ),
        },
        Err(e) => (Config::default(), None, e.kind() == std::io::ErrorKind::NotFound),
    };
    if !c.catastro_python_migrado || !c.configuracion_python_migrada {
        let (catastro, configuracion) = leer_archivos_python();
        if catastro.is_some() || configuracion.is_some() {
            let antes = (c.catastro_python_migrado, c.configuracion_python_migrada);
            let n = c.migrar_contactos_python(catastro.as_deref(), configuracion.as_deref());
            if persistir && antes != (c.catastro_python_migrado, c.configuracion_python_migrada) {
                aviso = match save(&c) {
                    Ok(()) if n > 0 => Some(format!("Se incorporaron {n} contactos y alias de Flow Python. Revísalos en Contactos.")),
                    Ok(()) => aviso,
                    Err(e) => Some(format!("Los contactos de Flow Python están disponibles en esta sesión. No se pudo guardar la migración: {e}")),
                };
            }
        }
    }
    (c, aviso)
}

impl Config {
    /// Reinicia las banderas de migración y reimporta contactos desde Flow Python sin sobrescribir los locales existentes.
    pub fn reimportar_contactos_python(&mut self) -> usize {
        self.catastro_python_migrado = false;
        self.configuracion_python_migrada = false;
        self.contactos_python_migrados = false;
        let (catastro, configuracion) = leer_archivos_python();
        self.migrar_contactos_python(catastro.as_deref(), configuracion.as_deref())
    }

    /// Completa los contactos de Rust con la configuración efectiva de Python y después con su catastro.
    fn migrar_contactos_python(&mut self, catastro: Option<&str>, configuracion: Option<&str>) -> usize {
        use crate::util::clave;
        let catastro = catastro.filter(|_| !self.catastro_python_migrado).and_then(|s| crate::personalizar::parse_contactos(s.trim_start_matches('\u{feff}')).ok());
        let cfg = configuracion.filter(|_| !self.configuracion_python_migrada).and_then(|s| serde_json::from_str::<serde_json::Value>(s.trim_start_matches('\u{feff}')).ok());
        let mut n = 0;
        if let Some(cfg) = &cfg {
            let programas = cfg["contactos"].as_object().into_iter().flatten()
                .filter_map(|(nombre, correo)| Some((nombre.clone(), correo.as_str()?.to_string())));
            let tribunales = cfg["correos"]["tribunales"].as_object().into_iter().flatten()
                .filter_map(|(nombre, t)| {
                    let para = &t["para"];
                    let correo = match para.as_str() {
                        Some(texto) => texto.to_string(),
                        None => para.as_array()?.iter().map(|v| v.as_str()).collect::<Option<Vec<_>>>()?.join("; "),
                    };
                    Some((format!("Tribunal: {nombre}"), correo))
                });
            n += self.completar_contactos_python(programas.chain(tribunales));
        }
        let catastro_valido = catastro.is_some();
        if let Some(lista) = catastro {
            n += self.completar_contactos_python(lista);
        }
        if let Some(aliases) = cfg.as_ref().and_then(|v| v["aliases"].as_object()) {
            let contactos: BTreeMap<_, _> = self.contactos.keys().map(|n| (clave(n), n.clone())).collect();
            let mut ocupadas: BTreeSet<_> = contactos.keys().cloned().chain(self.aliases.keys().map(|a| clave(a))).collect();
            for (alias, destino) in aliases {
                let Some(contacto) = destino.as_str().and_then(|d| contactos.get(&clave(d))) else { continue };
                let k = clave(alias);
                if !k.is_empty() && ocupadas.insert(k) {
                    self.aliases.insert(alias.clone(), contacto.clone());
                    n += 1;
                }
            }
        }
        self.catastro_python_migrado |= catastro_valido;
        self.configuracion_python_migrada |= cfg.as_ref().is_some_and(serde_json::Value::is_object);
        self.contactos_python_migrados |= self.catastro_python_migrado || self.configuracion_python_migrada;
        n
    }

    fn completar_contactos_python(&mut self, filas: impl IntoIterator<Item = (String, String)>) -> usize {
        use crate::util::clave;
        let mut candidatos: BTreeMap<String, Option<(String, String)>> = BTreeMap::new();
        for (nombre, direccion) in filas {
            let k = clave(&nombre);
            let Ok(correos) = crate::personalizar::correos(&direccion) else { continue };
            if k.is_empty() || correos.is_empty() {
                continue;
            }
            let correo = correos.join("; ");
            candidatos.entry(k).and_modify(|previo| {
                if previo.as_ref().is_some_and(|(_, p)| *p != correo) {
                    *previo = None;
                }
            }).or_insert(Some((nombre, correo)));
        }

        let mut n = 0;
        for (k, candidato) in candidatos {
            let Some((nombre, correo)) = candidato else { continue };
            if let Some(tribunal_raw) = k.strip_prefix("tribunal:") {
                let trib_trim = tribunal_raw.trim();
                if crate::util::perfil_tribunal(trib_trim).is_some() {
                    let nombre_trim = nombre.trim();
                    let nombre_limpio = nombre_trim
                        .get(..9)
                        .filter(|p| p.eq_ignore_ascii_case("tribunal:"))
                        .and_then(|_| nombre_trim.get(9..))
                        .map(str::trim)
                        .filter(|s| !s.is_empty())
                        .unwrap_or(trib_trim);
                    let clave_norm = crate::util::tribunal(trib_trim)
                        .map(str::to_string)
                        .unwrap_or_else(|| crate::util::normalizar(trib_trim).to_uppercase());
                    let k_norm = clave(&clave_norm);
                    let clave_trib = if self.tribunales.contains_key(&clave_norm) {
                        clave_norm
                    } else {
                        self.tribunales
                            .iter()
                            .find(|(tk, t)| clave(tk) == k_norm || clave(&t.nombre) == k_norm)
                            .map(|(tk, _)| tk.clone())
                            .unwrap_or(clave_norm)
                    };
                    let t = self.tribunales.entry(clave_trib).or_insert_with(|| Tribunal {
                        nombre: nombre_limpio.to_string(),
                        para: String::new(),
                    });
                    if t.para.trim().is_empty() {
                        t.para = correo;
                        n += 1;
                    }
                }
                continue;
            }
            if let Some((_, existente)) = self.contactos.iter_mut().find(|(nombre, _)| clave(nombre) == k) {
                if existente.trim().is_empty() {
                    *existente = correo;
                    n += 1;
                }
            } else {
                self.contactos.insert(nombre, correo);
                n += 1;
            }
        }
        n
    }
}

/// Guardado atómico: escribe un temporal y lo renombra.
pub fn atomic_write(path: &std::path::Path, data: &[u8]) -> std::io::Result<()> {
    crate::util::guardar_atomico(path, data).map_err(std::io::Error::other)
}

pub fn save(c: &Config) -> Result<(), String> {
    let data = serde_json::to_vec_pretty(c).map_err(|e| e.to_string())?;
    atomic_write(&config_path(), &data).map_err(|e| e.to_string())
}

#[cfg(test)]
mod pruebas_contactos {
    use super::*;

    #[test]
    fn migracion_independiente_y_local_prevalece() {
        let mut c = Config::default();
        let catastro = r#"[{"Nombre":"Programa Uno","Mail":"uno@example.test"}]"#;
        assert_eq!(c.migrar_contactos_python(Some(catastro),None),1);
        assert!(c.catastro_python_migrado && !c.configuracion_python_migrada);
        c.contactos.insert("Programa Uno".into(),"local@example.test".into());
        let cfg = r#"{"contactos":{"Programa Uno":"otro@example.test","Programa Dos":"dos@example.test"}}"#;
        let mut c: Config = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(c.migrar_contactos_python(Some(catastro),Some(cfg)),1);
        assert_eq!(c.contacto_programa("Programa Uno"),"local@example.test");
        assert_eq!(c.contacto_programa("Programa Dos"),"dos@example.test");
        assert!(c.catastro_python_migrado && c.configuracion_python_migrada);
        c.contactos.remove("Programa Dos");
        assert_eq!(c.migrar_contactos_python(Some(catastro),Some(cfg)),0);
        let anterior: Config = serde_json::from_str(r#"{"contactos_python_migrados":true}"#).unwrap();
        assert!(anterior.contactos_python_migrados && !anterior.configuracion_python_migrada);
    }

    #[test]
    fn cc_obligatorio_es_direccion_completa() {
        let falso = format!("otro_{CC_OBLIGATORIO}");
        let real = cc_obligatorio(&falso);
        assert_eq!(real, format!("{CC_OBLIGATORIO}; {falso}"));
        let existente = format!("a@example.test, {}",CC_OBLIGATORIO.to_uppercase());
        assert_eq!(cc_obligatorio(&existente).split(';').filter(|s| s.trim().eq_ignore_ascii_case(CC_OBLIGATORIO)).count(),1);
    }

    #[test]
    fn importa_contactos_de_flow_python_y_descarta_ambiguos_e_invalidos() {
        let mut c = Config::default();
        let raw = r#"{"Nombre": "PRM EJEMPLO UNO", "Mail": "prm.uno@example.invalid"},
            {"Nombre": "PIE EJEMPLO DOS", "Mail": "pie.dos@example.invalid"},
            {"Nombre": "PIE EJEMPLO DOS", "Mail": "otra@example.invalid"},
            {"Nombre": "FAE EJEMPLO TRES", "Mail": "sin arroba"},
            {"Nombre": "Tribunal: laja", "Mail": "laja@example.invalid; copia@example.invalid"},"#;
        assert_eq!(c.migrar_contactos_python(Some(raw), None), 2);
        assert_eq!(c.contactos.len(), 1);
        assert_eq!(c.contactos["PRM EJEMPLO UNO"], "prm.uno@example.invalid");
        assert_eq!(c.tribunales["LAJA"].para, "laja@example.invalid; copia@example.invalid");
    }

    #[test]
    fn completa_un_catastro_existente_con_contactos_y_alias_de_python() {
        let mut c = Config::default();
        c.contactos.insert("Programa Río".into(), "rust@example.invalid".into());
        c.tribunales.get_mut("LAJA").unwrap().para = "tribunal-rust@example.invalid".into();
        let catastro = r#"[
            {"Nombre":"Programa RIO","Mail":"base@example.invalid"},
            {"Nombre":"Otro programa","Mail":"otro@example.invalid"},
            {"Nombre":"Tribunal: LAJA","Mail":"tribunal-base@example.invalid"}
        ]"#;
        let cfg = r#"{
            "contactos": {"Programa Rio":"python@example.invalid", "Programa Nuevo":"nuevo@example.invalid"},
            "aliases": {"PRM NUEVO":"Programa Nuevo", "Programa RIO":"Programa Nuevo", "Sin contacto":"No existe"},
            "correos": {"tribunales":{"TOME":{"para":["tribunal@example.invalid", "copia@example.invalid"]}}}
        }"#;
        assert_eq!(c.migrar_contactos_python(Some(catastro), Some(cfg)), 4);
        assert_eq!(c.contacto_programa("programa rio"), "rust@example.invalid");
        assert_eq!(c.contacto_programa("PRM Nuevo"), "nuevo@example.invalid");
        assert_eq!(c.contacto_programa("Otro programa"), "otro@example.invalid");
        assert!(c.contacto_programa("Sin contacto").is_empty());
        assert_eq!(c.tribunales["LAJA"].para, "tribunal-rust@example.invalid");
        assert_eq!(c.tribunales["TOME"].para, "tribunal@example.invalid; copia@example.invalid");

        c.contactos.remove("Otro programa");
        let mut persistida: Config = serde_json::from_str(&serde_json::to_string(&c).unwrap()).unwrap();
        assert_eq!(persistida.migrar_contactos_python(Some(catastro), Some(cfg)), 0);
        assert!(persistida.contacto_programa("Otro programa").is_empty());
    }

    #[test]
    fn contacto_programa_resuelve_sin_parentesis_y_sugiere_candidatos() {
        let mut c = Config::default();
        c.contactos.insert("PRM Concepción".into(), "prm.conce@example.test".into());
        c.contactos.insert("PIE Concepción Sur".into(), "pie.conce@example.test".into());
        c.contactos.insert("PRM Laja".into(), "prm.laja@example.test".into());
        c.contactos.insert("FAE BioBio".into(), "fae.biobio@example.test".into());
        c.aliases.insert("PRM Talcahuano".into(), "PRM Concepción".into());

        // 1. Coincidencia exacta y alias exacto.
        assert_eq!(c.contacto_programa("PRM Concepción"), "prm.conce@example.test");
        assert_eq!(c.contacto_programa("PRM Talcahuano"), "prm.conce@example.test");

        // 2. Cascada tras `sin_parentesis`: resuelve cuando es único e inequívoco.
        assert_eq!(c.contacto_programa("PRM Concepción (Turno 2)"), "prm.conce@example.test");
        assert_eq!(c.contacto_programa("PRM Talcahuano (Sede Norte)"), "prm.conce@example.test");

        // Si `sin_parentesis` produce ambigüedad (dos contactos distintos bajo la misma clave), no adivina.
        let mut ambiguo = c.clone();
        ambiguo.contactos.insert("prm  concepcion".into(), "otra@example.test".into());
        assert!(ambiguo.contacto_programa("PRM Concepción (Turno 2)").is_empty());

        // 3. Sugerencias ordenadas por tokens compartidos y sigla, acotadas a `max`.
        let sug = c.sugerir_contactos("PRM Concepción Norte (Anexo)", 3);
        assert!(!sug.is_empty() && sug.len() <= 3);
        assert_eq!(sug[0].0, "PRM Concepción");
        assert!(sug.iter().all(|(nombre, _)| nombre != "FAE BioBio"));

        // 4. Reimportación desde Flow Python (incluyendo tribunal dinámico) sin sobrescribir locales.
        let (_candado, perfil) = crate::prueba_entorno::perfil_aislado();
        let csmp = perfil.join("CSMP_Personal");
        std::fs::create_dir_all(&csmp).unwrap();
        std::fs::write(
            csmp.join("contactos.json"),
            r#"[{"Nombre":"PRM Concepción","Mail":"python.conce@example.test"},{"Nombre":"PRM Coronel","Mail":"coronel@example.test"},{"Nombre":"Tribunal: CORONEL","Mail":"trib.coronel@example.test"}]"#,
        )
        .unwrap();
        c.catastro_python_migrado = true;
        c.configuracion_python_migrada = true;
        c.contactos_python_migrados = true;
        let agregados = c.reimportar_contactos_python();
        assert_eq!(agregados, 2);
        assert_eq!(c.contacto_programa("PRM Concepción"), "prm.conce@example.test");
        assert_eq!(c.contacto_programa("PRM Coronel"), "coronel@example.test");
        assert_eq!(c.tribunales["CORONEL"].para, "trib.coronel@example.test");
        let _ = std::fs::remove_dir_all(&csmp);

        // Clave personalizada en minúscula en `tribunales` se completa en su sitio sin duplicar en mayúsculas,
        // y un prefijo `Tríbunal:` con tilde no provoca panic por índice UTF-8.
        let mut c_lower = Config::default();
        c_lower.tribunales.insert(
            "chiguayante".into(),
            Tribunal {
                nombre: "Chiguayante".into(),
                para: String::new(),
            },
        );
        let catastro_lower = r#"[{"Nombre":"Tribunal: CHIGUAYANTE","Mail":"chiguayante@example.test"},{"Nombre":"Tríbunal: TALCAHUANO","Mail":"thno@example.test"}]"#;
        assert_eq!(c_lower.migrar_contactos_python(Some(catastro_lower), None), 2);
        assert_eq!(c_lower.tribunales["chiguayante"].para, "chiguayante@example.test");
        assert!(!c_lower.tribunales.contains_key("CHIGUAYANTE"));
        assert_eq!(c_lower.tribunales["TALCAHUANO"].para, "thno@example.test");
    }
}
