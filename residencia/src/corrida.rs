//! Orquestación: importar → confirmar corte → evaluar → revisar → exportar (plan §6.1).
//! `evaluar` es puro respecto de los insumos: cambiar el corte, las fuentes o una decisión obliga a recalcular.

use crate::catalogo::Catalogo;
use crate::cotejo::{self, Enlace, IdFila, Identidad};
use crate::decision::{Accion, Decision, Resultado};
use crate::entrada::control::{self, CampoSinDestino, ControlPrevio, EntradaInventario, Identificadores, VinculoPrevio};
use crate::entrada::plantilla::{self, Auxiliar, Base, Columna, Estado, FilaBase, Hoja};
use crate::entrada::waffle::{self, ClaveIngreso, Cobertura, Importacion, Pregunta};
use crate::entrada::{legado, Registro};
use crate::evidencia::{self, Causa};
use crate::reglas::{ambulatoria, bitacora, edad, orden};
use crate::texto::{self, normalizar};
use crate::valor::Valor;
use chrono::{Datelike, NaiveDate};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

#[derive(Clone, Debug, Default)]
pub struct Fuentes {
    pub base: PathBuf,
    pub capturas: Vec<PathBuf>,
    /// Carpeta de exportaciones META4 o consolidado Excel (modo alternativo a los paquetes).
    pub legado: Option<PathBuf>,
    pub control_previo: Option<PathBuf>,
}

pub struct Insumos {
    pub fuentes: Fuentes,
    pub base: Base,
    pub importacion: Importacion,
    pub legado: Option<legado::Consolidado>,
    pub previo: Option<ControlPrevio>,
    pub equivalencias: Vec<(String, String)>,
    /// SHA-256 de la base tal como se cargó.
    pub huella_base: String,
}

/// Vínculo confirmado por el operador (plan §6.2): requiere antecedente y autoría.
#[derive(Clone, Debug)]
pub struct Vinculo {
    pub registro: String,
    pub fila: IdFila,
    pub autor: String,
    pub antecedente: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origen {
    Base,
    Control,
}

#[derive(Clone, Debug, Default)]
pub struct Operador {
    pub vinculos: Vec<Vinculo>,
    /// Causas en las que el operador confirmó que hay un único NNA.
    pub unicos: BTreeSet<Causa>,
    /// Versión de las hojas auxiliares cuando la base y el control difieren.
    pub auxiliares: Option<Origen>,
    /// Confirmaciones o cambios explícitos del operador: `(id_ajuste_fila, campo) -> (valor, motivo)`.
    pub ajustes: BTreeMap<(String, String), (Valor, String)>,
    /// Equivalencias agregadas en la sesión: `(variante, residencia canónica)`.
    pub equivalencias_sesion: Vec<(String, String)>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlertaGestion {
    pub prioridad: u8,
    pub destino: IdFila,
    pub referencia: String,
    pub categoria: &'static str,
    pub fecha: Option<NaiveDate>,
    pub detalle: String,
    pub fuente: String,
}

fn calcular_id_ajuste(
    clave: Option<&ClaveIngreso>,
    origen: Option<(Estado, u32)>,
    estado: Estado,
    fila: u32,
    etiqueta: &str,
) -> String {
    if let Some(k) = clave {
        format!("K|{}|{}|{}|{}", k.sistema, k.tribunal, k.causa, k.ingreso)
    } else if let Some((e, n)) = origen {
        format!("O|{}|{n}", e.titulo())
    } else {
        format!("F|{}|{fila}|{}", estado.titulo(), etiqueta)
    }
}

pub fn id_ajuste_fila(f: &FilaSalida) -> String {
    calcular_id_ajuste(f.clave.as_ref(), f.origen, f.estado, f.fila, &f.etiqueta)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Color {
    /// Orden de búsqueda vigente (rojo claro, prioritario).
    Orden,
    /// Solo en el informe (amarillo).
    SoloInforme,
}

#[derive(Clone, Debug)]
pub struct FilaSalida {
    pub origen: Option<IdFila>,
    pub estado: Estado,
    /// Fila final en la hoja de destino.
    pub fila: u32,
    pub etiqueta: String,
    pub clave: Option<ClaveIngreso>,
    /// Valores finales de las columnas reconocidas de la hoja de destino.
    pub valores: BTreeMap<Columna, Valor>,
    /// Celdas que cambian respecto de la fila de origen (o todas, en un alta).
    pub cambios: BTreeMap<Columna, Valor>,
    /// Campos recuperados del control anterior: (índice de columna, valor).
    pub restaurados: Vec<(usize, Valor)>,
    pub color: Option<Color>,
    pub motivos_color: Vec<String>,
    pub regla_alerta: String,
}

#[derive(Clone, Debug)]
pub struct Alerta {
    pub codigo: &'static str,
    pub mensaje: String,
    pub destino: Option<IdFila>,
    pub referencia: String,
    pub causa: Option<Causa>,
}

#[derive(Clone, Debug)]
pub struct Cotejo {
    pub tipo: &'static str,
    pub detalle: String,
    pub origen: Option<IdFila>,
    pub destino: Option<IdFila>,
}

/// Registro fuente sin enlace automático, con sus filas candidatas.
#[derive(Clone, Debug)]
pub struct Pendiente {
    pub registro: String,
    pub etiqueta: String,
    pub motivo: String,
    pub candidatas: Vec<IdFila>,
}

#[derive(Clone, Debug)]
pub struct Recuento {
    pub estado: Estado,
    pub base: usize,
    pub altas: usize,
    pub entrantes: usize,
    pub salientes: usize,
    pub eliminadas: usize,
    pub finales: usize,
}

#[derive(Clone, Debug)]
pub struct FilaEliminada {
    pub hoja_origen: String,
    pub estado_origen: Option<Estado>,
    pub fila_base: u32,
    pub motivo: String,
    pub encabezados: Vec<String>,
    pub celdas: Vec<Valor>,
}

/// Hallazgo automático sobre una orden, para el control.
#[derive(Clone, Debug)]
pub struct Hallazgo {
    pub causa: Causa,
    pub rit: String,
    pub persona: String,
    pub nombre: String,
    pub orden: String,
    pub estado: String,
    pub cierre: String,
    pub detalle: String,
    pub fuentes: String,
}

pub struct Corrida {
    pub corte: NaiveDate,
    pub filas: Vec<FilaSalida>,
    pub decisiones: Vec<Decision>,
    pub alertas: Vec<Alerta>,
    pub cotejos: Vec<Cotejo>,
    pub pendientes: Vec<Pendiente>,
    pub recuentos: Vec<Recuento>,
    pub hallazgos: Vec<Hallazgo>,
    pub inventario: Vec<EntradaInventario>,
    pub vinculos: Vec<(VinculoPrevio, IdFila)>,
    pub sin_destino: Vec<CampoSinDestino>,
    pub ordenes: Option<(Auxiliar, Origen)>,
    pub catalogo: Option<(Auxiliar, Origen)>,
    pub equivalencias: Vec<(String, String)>,
    /// Consultas de cada paquete (o archivos del circuito anterior) para la hoja Cobertura.
    pub cobertura: Vec<Vec<String>>,
    pub fuentes: Vec<String>,
    pub extractos_evidencia: BTreeMap<IdFila, Vec<String>>,
    pub senales_bitacora: BTreeMap<IdFila, Vec<evidencia::SenalBitacora>>,
    pub gestion: Vec<AlertaGestion>,
    pub eliminados: Vec<FilaEliminada>,
}

fn nombre_archivo(ruta: &std::path::Path) -> String {
    ruta.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| ruta.display().to_string())
}

pub fn cargar(f: &Fuentes) -> Result<Insumos, String> {
    if !f.capturas.is_empty() && f.legado.is_some() {
        return Err("Elige una sola clase de fuente: paquetes de Waffle o exportaciones Excel.".into());
    }
    if f.capturas.is_empty() && f.legado.is_none() {
        return Err("Agrega al menos un paquete de Waffle o una exportación Excel.".into());
    }
    let bytes = std::fs::read(&f.base).map_err(|e| format!("No se pudo leer la base (¿está abierta en otro programa?): {e}"))?;
    let huella_base = format!("{:x}", Sha256::digest(&bytes));
    let base = plantilla::leer(&f.base)?;
    let mut entradas = Vec::new();
    for ruta in &f.capturas {
        let datos = flow_csmp::leer_archivo(ruta).map_err(|e| format!("{}: {e}", nombre_archivo(ruta)))?;
        let mut nombre = nombre_archivo(ruta);
        while entradas.iter().any(|(n, d): &(String, Vec<u8>)| *n == nombre && *d != datos) {
            nombre.push_str(" (otro)");
        }
        entradas.push((nombre, datos));
    }
    let importacion = waffle::importar(&entradas);
    if !importacion.rechazadas.is_empty() {
        let lista = importacion.rechazadas.iter().map(|r| format!("{}: {}", r.nombre, r.motivo)).collect::<Vec<_>>();
        return Err(format!("Hay archivos que no se pueden usar. Retíralos y vuelve a cargar.\n{}", lista.join("\n")));
    }
    let legado = match &f.legado {
        Some(r) if r.is_dir() => Some(legado::consolidar(r).map_err(|e| e.join("\n"))?),
        Some(r) => Some(legado::leer_consolidado(r)?),
        None => None,
    };
    let previo = f.control_previo.as_deref().map(control::leer).transpose()?;
    let mut equivalencias = Vec::new();
    if let Some(p) = &previo {
        equivalencias.extend(p.equivalencias.iter().cloned());
    }
    if let Some(dir) = f.base.parent() {
        for par in control::leer_equivalencias_archivo(dir) {
            if !equivalencias.contains(&par) {
                equivalencias.push(par);
            }
        }
    }
    Ok(Insumos { fuentes: f.clone(), base, importacion, legado, previo, equivalencias, huella_base })
}

// ── Registros fuente ────────────────────────────────────────────────────────

fn registros_waffle(i: &Importacion) -> Vec<Registro> {
    i.ingresos()
        .into_iter()
        .map(|g| {
            let mut datos: BTreeMap<String, Valor> = g
                .datos
                .as_object()
                .into_iter()
                .flatten()
                .map(|(k, v)| {
                    let valor = match v {
                        Value::Null => Valor::Vacio,
                        Value::String(s) if s.is_empty() => Valor::Vacio,
                        Value::String(s) => Valor::Texto(s.clone()),
                        otro => Valor::Texto(otro.to_string()),
                    };
                    (normalizar(k), valor)
                })
                .collect();
            for (k, v) in [("RIT", &g.rit), ("TRIBUNAL", &g.tribunal)] {
                if datos.get(k).is_none_or(Valor::es_vacio) && !v.is_empty() {
                    datos.insert(k.into(), Valor::Texto(v.clone()));
                }
            }
            Registro {
                estado: if g.estado == "ESPERA" { Estado::Espera } else { Estado::Cumplimiento },
                clave: g.identidad_verificada.then_some(g.clave),
                persona: g.persona,
                datos,
                origen: g
                    .procedencias
                    .iter()
                    .map(|p| format!("{} · {} · {} {}", p.archivo, p.consulta, p.tabla, p.fila))
                    .collect(),
            }
        })
        .collect()
}

fn texto_clave(k: &ClaveIngreso) -> String {
    format!("{}/{}/{}/{}", k.sistema, k.tribunal, k.causa, k.ingreso)
}

fn id_registro(r: &Registro) -> String {
    match &r.clave {
        Some(k) => texto_clave(k),
        None => r.origen.first().cloned().unwrap_or_default(),
    }
}

fn es_fae(r: &Registro) -> bool {
    normalizar(&r.derivacion()).strip_prefix("FAE ").is_some_and(|x| !x.is_empty())
}

fn identidad_registro(r: &Registro, catalogo: &Catalogo) -> Identidad {
    let derivacion = r.derivacion();
    Identidad {
        nombre: texto::nombre(&r.nombre()),
        rut: texto::rut_utilizable(&r.rut()),
        tribunal: texto::tribunal(&r.tribunal()),
        rit: normalizar(&r.rit()),
        residencia: catalogo.clave_canonica(catalogo.resolver(&derivacion).map_or(derivacion.as_str(), |x| &x.nombre)),
        clave: r.clave.as_ref().map(texto_clave),
    }
}

fn identidad_fila(h: &Hoja, f: &FilaBase, catalogo: &Catalogo) -> Identidad {
    let residencia = f.texto(h, Columna::Residencia);
    Identidad {
        nombre: texto::nombre(&f.texto(h, Columna::Nombre)),
        rut: texto::rut_utilizable(&f.texto(h, Columna::Rut)),
        tribunal: texto::tribunal(&f.texto(h, Columna::Tribunal)),
        rit: normalizar(&f.texto(h, Columna::Rit)),
        residencia: catalogo.clave_canonica(catalogo.resolver(&residencia).map_or(residencia.as_str(), |x| &x.nombre)),
        clave: None,
    }
}

fn identificadores(nombre: &str, rut: &str, rit: &str, residencia: &str) -> Identificadores {
    Identificadores { nombre: nombre.into(), rut: rut.into(), rit: rit.into(), residencia: residencia.into() }
}

fn mismos(a: &Identificadores, b: &Identificadores, catalogo: &Catalogo) -> bool {
    let n = |x: &Identificadores| (texto::nombre(&x.nombre), texto::rut_utilizable(&x.rut), normalizar(&x.rit), catalogo.clave_canonica(&x.residencia));
    n(a) == n(b)
}

/// Columnas de origen que corresponden a cada columna de destino: mismo significado o mismo título.
pub fn mapa_columnas(origen: &Hoja, destino: &Hoja) -> Vec<(usize, usize)> {
    let mut usadas = BTreeSet::new();
    let mut mapa = Vec::new();
    for (&c, &d) in &destino.columnas {
        if let Some(&o) = origen.columnas.get(&c) {
            mapa.push((o, d));
            usadas.insert(o);
        }
    }
    for (d, titulo) in destino.titulos.iter().enumerate() {
        if titulo.is_empty() || mapa.iter().any(|(_, x)| *x == d) {
            continue;
        }
        let hallada = origen
            .titulos
            .iter()
            .enumerate()
            .find(|(o, t)| !usadas.contains(o) && normalizar(t) == normalizar(titulo));
        if let Some((o, _)) = hallada {
            mapa.push((o, d));
            usadas.insert(o);
        }
    }
    mapa.sort_by_key(|(_, d)| *d);
    mapa
}

fn auxiliar(
    base: Option<&Auxiliar>,
    previo: Option<&Auxiliar>,
    elegido: Option<Origen>,
    nombre: &str,
) -> Result<Option<(Auxiliar, Origen)>, String> {
    let contenido = |a: &Auxiliar| -> Vec<Vec<String>> {
        a.filas
            .iter()
            .map(|f| {
                let mut v: Vec<String> = f.iter().map(Valor::texto).collect();
                while v.last().is_some_and(String::is_empty) {
                    v.pop();
                }
                v
            })
            .filter(|f| !f.is_empty())
            .collect()
    };
    Ok(match (base, previo) {
        (Some(b), Some(p)) if contenido(b) != contenido(p) => match elegido {
            Some(Origen::Base) => Some((b.clone(), Origen::Base)),
            Some(Origen::Control) => Some((p.clone(), Origen::Control)),
            None => {
                return Err(format!(
                    "La hoja «{nombre}» difiere entre la base y el control anterior. Elige cuál versión conservar."
                ))
            }
        },
        (Some(b), _) => Some((b.clone(), Origen::Base)),
        (None, Some(p)) => Some((p.clone(), Origen::Control)),
        (None, None) => None,
    })
}

// ── Evaluación ──────────────────────────────────────────────────────────────

struct Plan {
    estado: Estado,
    origen: Option<IdFila>,
    registro: Option<usize>,
    orden: (u8, String),
}

pub fn evaluar(insumos: &Insumos, corte: NaiveDate, operador: &Operador) -> Result<Corrida, String> {
    let base = &insumos.base;
    let previo = insumos.previo.as_ref();
    let ordenes = auxiliar(base.ordenes.as_ref(), previo.and_then(|p| p.ordenes.as_ref()), operador.auxiliares, "NNA con Orden de Busqueda")?;
    let catalogo_aux = auxiliar(base.catalogo.as_ref(), previo.and_then(|p| p.catalogo.as_ref()), operador.auxiliares, "RES-CUPOS-M.EDAD-EMB. PEND")?;
    let mut equivalencias_totales = insumos.equivalencias.clone();
    for (v, e) in &operador.equivalencias_sesion {
        if !v.trim().is_empty()
            && !e.trim().is_empty()
            && !equivalencias_totales.iter().any(|(ov, _)| texto::residencia(ov) == texto::residencia(v))
        {
            equivalencias_totales.push((v.clone(), e.clone()));
        }
    }
    let catalogo = Catalogo::nuevo_con_equivalencias(catalogo_aux.as_ref().map(|(a, _)| a), base, &equivalencias_totales);
    let paquetes = insumos.legado.is_none();
    let mut c = Corrida {
        corte,
        filas: Vec::new(),
        decisiones: Vec::new(),
        alertas: Vec::new(),
        cotejos: Vec::new(),
        pendientes: Vec::new(),
        recuentos: Vec::new(),
        hallazgos: Vec::new(),
        inventario: Vec::new(),
        vinculos: Vec::new(),
        sin_destino: Vec::new(),
        ordenes,
        catalogo: catalogo_aux,
        equivalencias: equivalencias_totales,
        cobertura: Vec::new(),
        fuentes: Vec::new(),
        extractos_evidencia: BTreeMap::new(),
        senales_bitacora: BTreeMap::new(),
        gestion: Vec::new(),
        eliminados: Vec::new(),
    };
    let alerta = |c: &mut Corrida, codigo: &'static str, mensaje: String, destino: Option<IdFila>, referencia: &str| {
        c.alertas.push(Alerta { codigo, mensaje, destino, referencia: referencia.into(), causa: None });
    };
    for clave_conflicto in catalogo.conflictos() {
        alerta(
            &mut c,
            "CATALOGO_CONFLICTO",
            format!("El catálogo de cupos tiene códigos Mejor Niñez contradictorios para «{clave_conflicto}»; no se asigna código automático."),
            None,
            &clave_conflicto,
        );
    }
    if c.ordenes.is_none() || c.catalogo.is_none() {
        alerta(&mut c, "FALTAN_AUXILIARES", "Falta el listado de órdenes o el catálogo de cupos. Agrega el control anterior o la última base que los contiene antes de exportar.".into(), None, "");
    }
    for hoja in &base.hojas {
        let faltan = hoja.faltantes();
        if !faltan.is_empty() {
            let lista = faltan.iter().map(|x| x.titulo()).collect::<Vec<_>>().join(", ");
            alerta(&mut c, "COLUMNA_AUSENTE", format!("La hoja {} no tiene columnas reconocibles para: {lista}. No se escriben.", hoja.nombre), None, &hoja.nombre);
        }
    }

    if let Some(huella) = previo.and_then(|p| p.resumen.get("Huella SHA-256 del operativo")) {
        if *huella != insumos.huella_base {
            alerta(&mut c, "OPERATIVO_EDITADO", "La base no es idéntica al operativo emitido con ese control: se revalidan los vínculos por los datos de cada fila.".into(), None, "");
        }
    }

    // 1. Registros fuente, exclusiones y conflictos.
    let todos: Vec<Registro> = match &insumos.legado {
        Some(l) => l.registros().cloned().collect(),
        None => registros_waffle(&insumos.importacion),
    };
    let mut excluidos: BTreeSet<usize> = BTreeSet::new();
    if let Some(l) = &insumos.legado {
        // Los pares repetidos se cuentan antes de excluir FAE (comportamiento anterior).
        let repetidos: BTreeSet<(String, String)> =
            l.duplicados.iter().map(|r| (texto::rut_utilizable(&r.rut()), texto::nombre(&r.nombre()))).collect();
        for (i, r) in todos.iter().enumerate() {
            let par = (texto::rut_utilizable(&r.rut()), texto::nombre(&r.nombre()));
            if es_fae(r) {
                excluidos.insert(i);
                c.cotejos.push(Cotejo { tipo: "FAE EXCLUIDO", detalle: format!("{} · {}", r.etiqueta(), r.origen.join("; ")), origen: None, destino: None });
            } else if !par.0.is_empty() && repetidos.contains(&par) {
                excluidos.insert(i);
                c.cotejos.push(Cotejo { tipo: "DUPLICADO OMITIDO", detalle: format!("{} · {}", r.etiqueta(), r.origen.join("; ")), origen: None, destino: None });
                alerta(&mut c, "DUPLICADO", format!("RUT y nombre repetidos en las fuentes; no se actualiza: {}.", r.etiqueta()), None, &r.nombre());
            }
        }
    } else {
        let mut por_clave: BTreeMap<&ClaveIngreso, Vec<usize>> = BTreeMap::new();
        for (i, r) in todos.iter().enumerate() {
            if es_fae(r) {
                excluidos.insert(i);
                c.cotejos.push(Cotejo { tipo: "FAE EXCLUIDO", detalle: format!("{} · {}", r.etiqueta(), r.origen.join("; ")), origen: None, destino: None });
            } else if let Some(k) = &r.clave {
                por_clave.entry(k).or_default().push(i);
            }
        }
        for grupo in por_clave.values().filter(|g| g.len() > 1) {
            let estados: BTreeSet<Estado> = grupo.iter().map(|&i| todos[i].estado).collect();
            let (codigo, que) = if estados.len() > 1 {
                ("ESTADOS_INCOMPATIBLES", "figura en Espera y en Cumplimiento al mismo corte")
            } else {
                ("INGRESO_DISCORDANTE", "llegó con datos distintos entre fuentes")
            };
            let r = &todos[grupo[0]];
            let origen = grupo.iter().flat_map(|&i| todos[i].origen.clone()).collect::<Vec<_>>().join("; ");
            alerta(&mut c, codigo, format!("El ingreso {que}; se conserva la base: {} · {origen}.", r.etiqueta()), None, &r.nombre());
            excluidos.extend(grupo.iter().copied());
        }
    }

    // 2. Correspondencia con la base.
    let hoja_de = |e: Estado| base.hojas.iter().find(|h| h.estado == e).expect("la base tiene ambas hojas");
    let filas: Vec<(IdFila, Identidad)> = base
        .hojas
        .iter()
        .flat_map(|h| h.filas.iter().map(|f| ((h.estado, f.numero), identidad_fila(h, f, &catalogo))))
        .collect();
    let activos: Vec<usize> = (0..todos.len()).filter(|i| !excluidos.contains(i)).collect();
    let identidades: Vec<Identidad> = activos.iter().map(|&i| identidad_registro(&todos[i], &catalogo)).collect();
    let originales = |id: IdFila| {
        let h = hoja_de(id.0);
        h.filas.iter().find(|f| f.numero == id.1).map(|f| {
            identificadores(&f.texto(h, Columna::Nombre), &f.texto(h, Columna::Rut), &f.texto(h, Columna::Rit), &f.texto(h, Columna::Residencia))
        })
    };
    let mut fijos: BTreeMap<usize, Enlace> = BTreeMap::new();
    let mut tomadas: BTreeSet<IdFila> = BTreeSet::new();
    for v in &operador.vinculos {
        if v.autor.trim().is_empty() || v.antecedente.trim().is_empty() {
            return Err("Para confirmar un vínculo indica quién lo decide y el antecedente revisado.".into());
        }
        let j = activos
            .iter()
            .position(|&i| id_registro(&todos[i]) == v.registro)
            .ok_or("El registro del vínculo ya no está entre las fuentes.")?;
        if originales(v.fila).is_none() || !tomadas.insert(v.fila) || fijos.insert(j, Enlace::Manual(v.fila)).is_some() {
            return Err("El vínculo apunta a una fila inexistente o ya usada.".into());
        }
        c.cotejos.push(Cotejo {
            tipo: "VÍNCULO CONFIRMADO",
            detalle: format!("{} · decidido por {} · antecedente: {}", todos[activos[j]].etiqueta(), v.autor.trim(), v.antecedente.trim()),
            origen: Some(v.fila),
            destino: None,
        });
    }
    if let Some(p) = previo {
        for (j, &i) in activos.iter().enumerate() {
            let Some(k) = &todos[i].clave else { continue };
            if fijos.contains_key(&j) {
                continue;
            }
            // El número de fila no basta: se revalida por los campos identificadores.
            for v in p.vinculos.iter().filter(|v| v.clave == *k) {
                let halladas: Vec<IdFila> = filas
                    .iter()
                    .map(|(id, _)| *id)
                    .filter(|id| !tomadas.contains(id) && originales(*id).is_some_and(|o| mismos(&o, &v.ids, &catalogo)))
                    .collect();
                let [unica] = halladas[..] else { continue };
                // Una contradicción de causa con la fuente actual impide reutilizar el vínculo.
                let rit = normalizar(&todos[i].rit());
                if !rit.is_empty() && !v.ids.rit.is_empty() && rit != normalizar(&v.ids.rit) {
                    continue;
                }
                tomadas.insert(unica);
                fijos.insert(j, Enlace::Previo(unica));
                break;
            }
        }
    }
    let enlaces = cotejo::cotejar(&filas, &identidades, &fijos);

    // 3. Qué filas habrá y dónde.
    let mut asignado: BTreeMap<IdFila, usize> = BTreeMap::new();
    let mut altas: Vec<usize> = Vec::new();
    for (j, enlace) in enlaces.iter().enumerate() {
        let i = activos[j];
        let r = &todos[i];
        if let Some(id) = enlace.fila() {
            asignado.insert(id, i);
            let (tipo, extra) = match enlace {
                Enlace::Ortografico(_, s) => ("ORTOGRÁFICO", format!(" · similitud {:.1} %", s * 100.0)),
                Enlace::Previo(_) => ("VÍNCULO ANTERIOR", String::new()),
                Enlace::Manual(_) => ("VÍNCULO MANUAL", String::new()),
                _ => ("EXACTO", String::new()),
            };
            let destino = Some((r.estado, 0));
            c.cotejos.push(Cotejo { tipo, detalle: format!("{}{extra} · {}", r.etiqueta(), r.origen.join("; ")), origen: Some(id), destino });
            continue;
        }
        match enlace {
            Enlace::Ambiguo(candidatas, motivo) => {
                let lista = candidatas.iter().map(|(e, n)| format!("{} fila {n}", e.titulo())).collect::<Vec<_>>().join(", ");
                alerta(&mut c, "COTEJO_AMBIGUO", format!("{}: {motivo}. Candidatas: {lista}.", r.etiqueta()), candidatas.first().copied(), &r.nombre());
                c.pendientes.push(Pendiente { registro: id_registro(r), etiqueta: r.etiqueta(), motivo: motivo.clone(), candidatas: candidatas.clone() });
            }
            _ => {
                if (paquetes && r.clave.is_none()) || identidades[j].nombre.is_empty() || (identidades[j].rut.is_empty() && identidades[j].rit.is_empty()) {
                    alerta(&mut c, "IDENTIDAD_INSUFICIENTE", format!("No se agrega: identidad insuficiente en {} · {}.", r.etiqueta(), r.origen.join("; ")), None, &r.nombre());
                } else if catalogo.resolver(&r.derivacion()).is_none() {
                    alerta(&mut c, "RESIDENCIA_SIN_EQUIVALENCIA", format!("No se agrega {}: la derivación «{}» no tiene una residencia equivalente única.", r.nombre(), r.derivacion()), None, &r.nombre());
                } else {
                    altas.push(i);
                }
            }
        }
    }
    let imp = &insumos.importacion;
    let mut planes: Vec<Plan> = Vec::new();
    for h in &base.hojas {
        for f in &h.filas {
            let id = (h.estado, f.numero);
            let registro = asignado.get(&id).copied();
            if registro.is_none() {
                let identidad = identidad_fila(h, f, &catalogo);
                let presente = identidades.iter().any(|x| {
                    if identidad.rut.is_empty() {
                        x.nombre == identidad.nombre && x.tribunal == identidad.tribunal
                    } else {
                        x.rut == identidad.rut
                    }
                }) || excluidos.iter().filter(|&&i| !es_fae(&todos[i])).any(|&i| {
                    let x = identidad_registro(&todos[i], &catalogo);
                    if identidad.rut.is_empty() { x.nombre == identidad.nombre && x.tribunal == identidad.tribunal } else { x.rut == identidad.rut }
                });
                if !presente && (!paquetes || comparable(imp, &identidad.tribunal, corte)) {
                    let referencia = format!("{} · {}", f.texto(h, Columna::Nombre), f.texto(h, Columna::Rit));
                    c.eliminados.push(FilaEliminada {
                        hoja_origen: h.nombre.clone(),
                        estado_origen: Some(h.estado),
                        fila_base: f.numero,
                        motivo: "Ausente en paquete/consolidado comparable al corte".into(),
                        encabezados: h.titulos.clone(),
                        celdas: f.celdas.clone(),
                    });
                    c.cotejos.push(Cotejo {
                        tipo: "ELIMINADO (SOLO EN BASE)",
                        detalle: format!("{referencia}: no aparece en el listado comparable; eliminado de {} y trasladado a Registros Eliminados.", h.nombre),
                        origen: Some(id),
                        destino: None,
                    });
                    continue;
                }
            }
            let estado = registro.map_or(h.estado, |i| todos[i].estado);
            // Conservadas en su orden, luego trasladadas por origen y al final las altas.
            let grupo = if estado == h.estado { 0 } else { 1 };
            planes.push(Plan { estado, origen: Some(id), registro, orden: (grupo, format!("{:?} {:010}", h.estado, f.numero)) });
        }
    }
    for &i in &altas {
        let r = &todos[i];
        let orden = format!("{}|{}|{}|{}", texto::tribunal(&r.tribunal()), texto::rut(&r.rut()), normalizar(&r.derivacion()), id_registro(r));
        planes.push(Plan { estado: r.estado, origen: None, registro: Some(i), orden: (2, orden) });
    }
    planes.sort_by(|a, b| (a.estado, &a.orden).cmp(&(b.estado, &b.orden)));

    // 4. Antecedentes al corte.
    let personas = evidencia::personas(imp);
    let claves: Vec<ClaveIngreso> = todos.iter().filter_map(|r| r.clave.clone()).collect();
    let bitacoras = evidencia::bitacoras(imp, &claves, corte);
    let calendarios = evidencia::calendarios_pendientes(imp, &claves, corte);
    let mut analisis: BTreeMap<Causa, Option<(orden::Contexto, orden::Analisis)>> = BTreeMap::new();
    let discordantes: BTreeSet<Causa> = imp.tramites().into_iter().filter(|e| e.discordante).map(|e| (e.objeto[0].clone(), e.objeto[1].clone(), e.objeto[2].clone())).collect();
    let mut analisis_bitacora: BTreeMap<(Causa, String), (orden::Contexto, orden::Analisis)> = BTreeMap::new();
    let mut grafias: BTreeMap<String, BTreeMap<String, usize>> = BTreeMap::new();
    for h in &base.hojas {
        for f in &h.filas {
            let t = f.texto(h, Columna::Tribunal);
            *grafias.entry(texto::tribunal(&t)).or_default().entry(t).or_default() += 1;
        }
    }

    // Candidatos a «NNA Migrantes» (análisis §12): L distinta de CHILENA y RUT ausente de esa hoja. Solo alerta.
    let ruts_migrantes = base.migrantes.as_ref().map(plantilla::ruts_de);
    // 5. Construcción de cada fila final.
    let mut sin_columna_ficha = false;
    let mut contadores: BTreeMap<Estado, u32> = BTreeMap::new();
    let mut salientes_por_hoja: BTreeMap<Estado, Vec<u32>> = BTreeMap::new();
    for h in &base.hojas {
        let mut salen: Vec<u32> = planes
            .iter()
            .filter_map(|p| p.origen.filter(|o| o.0 == h.estado && p.estado != h.estado).map(|o| o.1))
            .chain(c.eliminados.iter().filter(|e| e.estado_origen == Some(h.estado)).map(|e| e.fila_base))
            .collect();
        salen.sort_unstable();
        contadores.insert(h.estado, h.ultima_fila() - salen.len() as u32);
        salientes_por_hoja.insert(h.estado, salen);
    }
    let mut numeros: BTreeMap<Estado, u32> = BTreeMap::new();
    for plan in &planes {
        let destino = hoja_de(plan.estado);
        let numero = match plan.origen {
            Some((e, n)) if e == plan.estado => {
                // Baja tantas filas como salgan por encima.
                let arriba = salientes_por_hoja.get(&e).map_or(0, |s| s.partition_point(|&x| x < n));
                n - arriba as u32
            }
            _ => {
                let siguiente = contadores.entry(plan.estado).or_default();
                *siguiente += 1;
                *siguiente
            }
        };
        let id_final = (plan.estado, numero);
        let correlativo = numeros.entry(plan.estado).or_default();
        *correlativo += 1;
        let registro = plan.registro.map(|i| &todos[i]);
        let mut valores: BTreeMap<Columna, Valor> = BTreeMap::new();
        let mut restaurados = Vec::new();
        let fila_origen = plan.origen.and_then(|(e, n)| {
            let h = hoja_de(e);
            h.filas.iter().find(|f| f.numero == n).map(|f| (h, f))
        });
        if let Some((origen, f)) = fila_origen {
            let mapa = mapa_columnas(origen, destino);
            for (&col, &d) in &destino.columnas {
                let valor = mapa.iter().find(|(_, x)| *x == d).and_then(|(o, _)| f.celdas.get(*o)).cloned().unwrap_or_default();
                valores.insert(col, valor);
            }
            if origen.estado != destino.estado {
                let ids = originales((origen.estado, f.numero)).unwrap_or_default();
                for (o, valor) in f.celdas.iter().enumerate().filter(|(_, v)| !v.es_vacio()) {
                    if !mapa.iter().any(|(x, _)| *x == o) {
                        let columna = origen.titulos.get(o).filter(|t| !t.is_empty()).cloned().unwrap_or_else(|| plantilla::letra_columna(o));
                        c.sin_destino.push(CampoSinDestino { ids: ids.clone(), hoja_origen: origen.nombre.clone(), columna, valor: valor.clone() });
                    }
                }
                // Lo guardado en entregas anteriores vuelve cuando la hoja de destino tiene su columna.
                if let Some(p) = previo {
                    for campo in p.sin_destino.iter().filter(|x| mismos(&x.ids, &ids, &catalogo)) {
                        let columna = destino.titulos.iter().position(|t| normalizar(t) == normalizar(&campo.columna));
                        if let Some(d) = columna.filter(|d| !mapa.iter().any(|(_, x)| x == d)) {
                            restaurados.push((d, campo.valor.clone()));
                            if let Some((&col, _)) = destino.columnas.iter().find(|(_, x)| **x == d) {
                                valores.insert(col, campo.valor.clone());
                            }
                        }
                    }
                }
            }
        } else {
            valores = destino.columnas.keys().map(|&k| (k, Valor::Vacio)).collect();
        }
        let es_alta = plan.origen.is_none();
        let referencia = match (registro, &fila_origen) {
            (_, Some((h, f))) => format!("{} · {}", f.texto(h, Columna::Nombre), f.texto(h, Columna::Rit)),
            (Some(r), None) => format!("{} · {}", r.nombre(), r.rit()),
            _ => String::new(),
        };
        let etiqueta = match &fila_origen {
            Some((h, f)) => f
                .celdas
                .iter()
                .map(Valor::texto)
                .chain([f.texto(h, Columna::Nombre)])
                .filter(|t| !t.is_empty())
                .collect::<Vec<_>>()
                .join(" · "),
            None => referencia.clone(),
        };
        let mut cambios: BTreeMap<Columna, Valor> = BTreeMap::new();
        let clave = registro.and_then(|r| r.clave.clone());
        let id_ajuste = calcular_id_ajuste(clave.as_ref(), plan.origen, plan.estado, numero, &etiqueta);
        let causa: Option<Causa> = clave.as_ref().map(|k| (k.sistema.clone(), k.tribunal.clone(), k.causa.clone()));
        let decidir = |c: &mut Corrida, campo: &str, r: Resultado| {
            for a in &r.alertas {
                let codigo = match campo {
                    "Q" => "REVISAR_Q",
                    "V" => "REVISAR_V",
                    "W" => "REVISAR_W",
                    "N" => "REVISAR_N",
                    "H" | "I" => "REVISAR_EDAD",
                    _ => "REVISAR_DATO",
                };
                c.alertas.push(Alerta { codigo, mensaje: a.clone(), destino: Some(id_final), referencia: referencia.clone(), causa: causa.clone() });
            }
            c.decisiones.push(Decision { origen: plan.origen, destino: id_final, referencia: referencia.clone(), clave: clave.clone(), campo: campo.into(), resultado: r });
        };
        let tiene = |col: Columna| destino.columnas.contains_key(&col);
        let actual = |v: &BTreeMap<Columna, Valor>, col: Columna| v.get(&col).cloned().unwrap_or_default();
        let aplicar = |c: &mut Corrida,
                           valores: &mut BTreeMap<Columna, Valor>,
                           cambios: &mut BTreeMap<Columna, Valor>,
                           col: Columna,
                           campo: &str,
                           r: Resultado| {
            if r.cambia() {
                valores.insert(col, r.aplicado.clone());
                cambios.insert(col, r.aplicado.clone());
            }
            decidir(c, campo, r);
        };
        let mut q_acreditado_si = false;
        let mut q_por_bitacora = false;
        if let Some(r) = registro {
            let origen = r.origen.clone();
            if es_alta {
                let datos = alta(r, destino, &catalogo, &grafias);
                if datos.1 {
                    alerta(&mut c, "VALOR_POR_DEFECTO", format!("Alta de {}: jurisdicción o ubicación por defecto «CONCEPCION».", r.nombre()), Some(id_final), &referencia);
                }
                for (col, valor) in datos.0 {
                    if destino.columnas.contains_key(&col) {
                        valores.insert(col, valor.clone());
                        cambios.insert(col, valor);
                    }
                }
                let mut alta = Resultado::escribir(&Valor::Vacio, Valor::Texto("ALTA".into()), "Alta", "Identidad suficiente, estado residencial y derivación resuelta por catálogo.");
                alta.fuentes = origen.clone();
                decidir(&mut c, "ALTA", alta);
            } else if plan.origen.is_some_and(|o| o.0 != plan.estado) {
                let desde = plan.origen.map_or("", |o| o.0.titulo());
                let mut t = Resultado::escribir(&Valor::Texto(desde.into()), Valor::Texto(plan.estado.titulo().into()), "Traslado", "El estado acreditado por la fuente cambió.");
                t.fuentes = origen.clone();
                decidir(&mut c, "TRASLADO", t);
            }
            // C · cambio de residencia acreditado por la fuente en una fila existente enlazada.
            if !es_alta && tiene(Columna::Residencia) {
                let previa_c = actual(&valores, Columna::Residencia);
                let canon_previa = catalogo.clave_canonica(&previa_c.texto());
                if let Some(nueva) = catalogo.resolver(&r.derivacion()).filter(|x| !x.nombre.trim().is_empty()).cloned() {
                    let canon_nueva = catalogo.clave_canonica(&nueva.nombre);
                    let previa_resuelta = catalogo.resolver(&previa_c.texto()).map(|x| catalogo.clave_canonica(&x.nombre));
                    if canon_nueva != canon_previa && previa_resuelta.as_ref() != Some(&canon_nueva) {
                        let motivo = format!("La fuente sitúa el ingreso en «{}» (derivación «{}»).", nueva.nombre, r.derivacion());
                        let res = Resultado::escribir(&previa_c, Valor::Texto(nueva.nombre.clone()), "C · residencia de la fuente", motivo.clone())
                            .con_alerta(format!("Cambio de residencia: «{}» → «{}».", previa_c.texto(), nueva.nombre))
                            .con_fuentes(origen.clone());
                        aplicar(&mut c, &mut valores, &mut cambios, Columna::Residencia, "C", res);
                        for (col, dato) in [(Columna::TipoResidencia, &nueva.tipo), (Columna::Ubicacion, &nueva.ubicacion)] {
                            let previo = actual(&valores, col);
                            if tiene(col) && !dato.trim().is_empty() && previo.texto().trim() != dato.trim() {
                                let res = Resultado::escribir(&previo, Valor::Texto(dato.clone()), "C · residencia de la fuente", motivo.clone())
                                    .con_fuentes(origen.clone());
                                aplicar(&mut c, &mut valores, &mut cambios, col, col.titulo(), res);
                            }
                        }
                    }
                }
            }
            // H e I
            let nacimiento: Vec<Valor> = r.dato(&["FEC. NACIMIENTO", "FECHA NACIMIENTO", "FECHA DE NACIMIENTO"]).cloned().into_iter().collect();
            if tiene(Columna::Nacimiento) || tiene(Columna::Edad) {
                // En un alta H se parte vacío; en una fila existente, con la base.
                let base_h = if es_alta { Valor::Vacio } else { actual(&valores, Columna::Nacimiento) };
                let base_i = if es_alta { Valor::Vacio } else { actual(&valores, Columna::Edad) };
                let informada = r.texto(&["EDAD"]);
                let (h, i) = edad::evaluar(&edad::Entrada { corte, fuente: &nacimiento, base_nacimiento: &base_h, base_edad: &base_i, edad_informada: &informada });
                if tiene(Columna::Nacimiento) {
                    aplicar(&mut c, &mut valores, &mut cambios, Columna::Nacimiento, "H", h.con_fuentes(origen.clone()));
                }
                if tiene(Columna::Edad) {
                    aplicar(&mut c, &mut valores, &mut cambios, Columna::Edad, "I", i.con_fuentes(origen.clone()));
                }
            }
            // R · ficha individual
            if tiene(Columna::FichaIndividual) {
                let previa = if es_alta { Valor::Vacio } else { actual(&valores, Columna::FichaIndividual) };
                const REGLA: &str = "R · ficha individual";
                let columna = r.dato(&["FEC. ACT. F. INDIVIDUAL", "FECHA FICHA INDIVIDUAL"]);
                let resultado = match columna {
                    None => {
                        sin_columna_ficha = true;
                        Resultado::conservar(&previa, REGLA, "La fuente no trae la columna de ficha individual.")
                    }
                    Some(v) => match v.fecha() {
                        Some(d) => Resultado::escribir(&previa, Valor::Fecha(d), REGLA, "Fecha de ficha individual de la fuente."),
                        None => {
                            if !texto::es_marcador(&v.texto()) {
                                alerta(&mut c, "FICHA_NO_INTERPRETABLE", format!("Ficha no interpretable de {}: «{}».", r.nombre(), v.texto()), Some(id_final), &referencia);
                            }
                            // `NO POSEE` es la regla de la ruta anterior y de las altas.
                            if !paquetes || es_alta {
                                Resultado::escribir(&previa, Valor::Texto("NO POSEE".into()), REGLA, "La fuente trae la columna sin una fecha interpretable.")
                            } else {
                                Resultado::conservar(&previa, REGLA, "El paquete trae la ficha sin fecha interpretable; se conserva.")
                            }
                        }
                    },
                };
                aplicar(&mut c, &mut valores, &mut cambios, Columna::FichaIndividual, "R", resultado.con_fuentes(origen.clone()));
            }
            // Q
            if tiene(Columna::Orden) {
                let previa = if es_alta { Valor::Vacio } else { actual(&valores, Columna::Orden) };
                let resultado = if let Some((val, motivo)) = operador.ajustes.get(&(id_ajuste.clone(), "Q".into())) {
                    let msg = if motivo.trim().is_empty() { "Confirmación manual del operador en Q.".to_owned() } else { motivo.clone() };
                    Resultado::escribir(&previa, val.clone(), "Q · decisión del operador", msg).con_fuentes(origen.clone())
                } else {
                    match &causa {
                        Some(k) => {
                            let entrada = analisis.entry(k.clone()).or_insert_with(|| {
                                let inventario = inventario_previo(previo, k, corte);
                                let historia = evidencia::historia(imp, k, corte, &discordantes)?;
                                let gente = personas.get(k).cloned().unwrap_or_default();
                                let unica = (operador.unicos.contains(k) && gente.len() == 1).then(|| gente[0].id.clone());
                                let ctx = orden::Contexto { corte, historia, personas: gente, unica_confirmada: unica, inventario };
                                let a = orden::analizar(&ctx);
                                Some((ctx, a))
                            });
                            match entrada {
                                Some((ctx, a)) => orden::resolver(ctx, a, &r.persona, &previa, es_alta),
                                None => {
                                    let mut tr_bit: Vec<orden::Tramite> = Vec::new();
                                    for ing in &todos {
                                        if let Some(ki) = &ing.clave {
                                            if (&ki.sistema, &ki.tribunal, &ki.causa) == (&k.0, &k.1, &k.2)
                                                && (ing.persona == r.persona || r.persona.is_empty())
                                            {
                                                if let Some(b) = bitacoras.get(ki) {
                                                    tr_bit.extend(b.ordenes_bitacora.iter().cloned());
                                                }
                                            }
                                        }
                                    }
                                    tr_bit.sort_by(|a, z| {
                                        let fa = a.folio.trim().parse::<u64>().ok();
                                        let fz = z.folio.trim().parse::<u64>().ok();
                                        (a.fecha, fa, &a.folio, orden::clave_desc(&a.descripcion))
                                            .cmp(&(z.fecha, fz, &z.folio, orden::clave_desc(&z.descripcion)))
                                    });
                                    tr_bit.dedup_by(|a, z| {
                                        a.fecha == z.fecha
                                            && a.folio.trim() == z.folio.trim()
                                            && orden::clave_desc(&a.descripcion) == orden::clave_desc(&z.descripcion)
                                    });
                                    if tr_bit.is_empty() {
                                        sin_fuente_q(&previa, "Ninguna fuente trae la historia de la causa.")
                                    } else {
                                        let persona_id = if r.persona.is_empty() {
                                            clave.as_ref().map(|x| format!("ing-{}", x.ingreso)).unwrap_or_else(|| "nna".into())
                                        } else {
                                            r.persona.clone()
                                        };
                                        let (ctx_b, a_b, res_b) = orden::resolver_desde_bitacora(corte, &persona_id, &r.nombre(), &tr_bit, &previa, es_alta);
                                        analisis_bitacora.entry((k.clone(), persona_id)).or_insert((ctx_b, a_b));
                                        q_por_bitacora = true;
                                        res_b
                                    }
                                }
                            }
                        }
                        None => sin_fuente_q(&previa, "La fuente no permite identificar la causa y la persona."),
                    }
                };
                q_acreditado_si = resultado.propuesto.texto() == "SI" && resultado.accion != Accion::Revisar;
                aplicar(&mut c, &mut valores, &mut cambios, Columna::Orden, "Q", resultado);
            }
            // V
            if tiene(Columna::Ambulatoria) {
                let previa = if es_alta { Valor::Vacio } else { actual(&valores, Columna::Ambulatoria) };
                let resultado = if let Some((val, motivo)) = operador.ajustes.get(&(id_ajuste.clone(), "V".into())) {
                    let msg = if motivo.trim().is_empty() { "Decisión manual del operador en V.".to_owned() } else { motivo.clone() };
                    Resultado::escribir(&previa, val.clone(), "V · decisión del operador", msg).con_fuentes(origen.clone())
                } else {
                    let historico = clave.as_ref().filter(|_| !r.persona.is_empty()).and_then(|k| {
                        evidencia::historico(imp, &(k.sistema.clone(), k.tribunal.clone(), r.persona.clone()), corte)
                    });
                    let ficha = r.dato(&["FEC. ACT. F. AMBULATORIA"]).and_then(Valor::fecha);
                    let programa = r.derivacion();
                    let r_v = ambulatoria::evaluar(&ambulatoria::Entrada { base: &previa, es_alta, ficha_ambulatoria: ficha, historico: historico.as_ref(), programa_actual: &programa });
                    if r_v.fuentes.is_empty() { r_v.con_fuentes(origen.clone()) } else { r_v }
                };
                aplicar(&mut c, &mut valores, &mut cambios, Columna::Ambulatoria, "V", resultado);
            }
            // W
            if tiene(Columna::Revision) {
                let previa = if es_alta { Valor::Vacio } else { actual(&valores, Columna::Revision) };
                let resultado = match &clave {
                    Some(k) => {
                        let vacia = evidencia::Bitacora::default();
                        let b = bitacoras.get(k).unwrap_or(&vacia);
                        let otros: Vec<bitacora::Intervencion> = todos
                            .iter()
                            .filter(|o| !r.persona.is_empty() && o.persona == r.persona && o.clave.as_ref().is_some_and(|x| x != k && x.sistema == k.sistema && x.tribunal == k.tribunal))
                            .filter_map(|o| bitacoras.get(o.clave.as_ref()?))
                            .flat_map(|b| b.intervenciones.clone())
                            .collect();
                        bitacora::evaluar(&bitacora::Entrada { corte, base: &previa, propias: &b.intervenciones, otros_ingresos: &otros, completa: b.completa, inciertas: &b.fechas_inciertas, con_fuente: b.con_fuente })
                    }
                    None => sin_fuente(&previa, "W · última intervención acreditada del Centro", "La fuente no trae bitácora de un ingreso identificado."),
                };
                aplicar(&mut c, &mut valores, &mut cambios, Columna::Revision, "W", resultado);
            }
            // Autocompletado rutinario silencioso en filas existentes cuando el campo base falta o es marcador.
            if !es_alta {
                let autocompletar = [
                    (Columna::Curador, "Curador", normalizar_curador(r), false, "CURADOR según la fuente, en las categorías de la planilla (PROGRAMA MI ABOGADO, NAD, NO POSEE)."),
                    (Columna::Ochenta, "80 BIS", normalizar_ochenta(r), true, "80 BIS completado o actualizado a SI desde Waffle."),
                    (Columna::Nacionalidad, "Nacionalidad", normalizar_nacionalidad(r), false, "NACIONALIDAD vacía o marcador en la base; completada desde Waffle."),
                    (Columna::Sexo, "Sexo", normalizar_sexo(r), false, "SEXO vacío o marcador en la base; completado desde Waffle."),
                ];
                for (col, campo, nuevo, mejora_no_si, motivo) in autocompletar {
                    if !tiene(col) || nuevo.is_empty() {
                        continue;
                    }
                    let prev = actual(&valores, col);
                    let elegible = vacio_o_marcador_celda(&prev)
                        || (mejora_no_si && normalizar(&prev.texto()) == "NO" && nuevo == "SI")
                        || (col == Columna::Curador && categoria_curador(&prev.texto()).as_deref() != Some(nuevo.as_str()));
                    if elegible && prev.texto().trim() != nuevo {
                        let r_auto = Resultado::escribir(&prev, Valor::Texto(nuevo), "Autocompletado desde registro", motivo)
                            .con_fuentes(origen.clone());
                        aplicar(&mut c, &mut valores, &mut cambios, col, campo, r_auto);
                    }
                }
            }
            // Y en ESPERA (17-12, análisis §13): con Q=SI se propone «OB VIGENTE»; queda en REVISAR, no se escribe.
            if !es_alta && plan.estado == Estado::Espera && tiene(Columna::Justificacion)
                && normalizar(&actual(&valores, Columna::Orden).texto()) == "SI"
            {
                let previa = actual(&valores, Columna::Justificacion);
                if normalizar(&previa.texto()) != "OB VIGENTE" {
                    let res = Resultado::revisar(&previa, Valor::Texto("OB VIGENTE".into()), "Y · justificación con orden de búsqueda",
                        "Q=SI: la planilla institucional justifica la espera con «OB VIGENTE». Confirma y cambia Y si corresponde.");
                    aplicar(&mut c, &mut valores, &mut cambios, Columna::Justificacion, "Y", res);
                }
            }
            // Altas: valores habituales de la planilla institucional para lo que la fuente no trae.
            if es_alta {
                let q_si = normalizar(&actual(&valores, Columna::Orden).texto()) == "SI";
                let justificacion = if q_si { "OB VIGENTE" } else { "FALTA APLICAR NOMENCLATURA" };
                let defectos = [
                    (Columna::Nacionalidad, "CHILENA"),
                    (Columna::Adopcion, "NO"),
                    (Columna::RitA, "N/A"),
                    (Columna::PreEgreso, "NO"),
                    (Columna::Ambulatoria, "NO"),
                    (Columna::Curador, "NO POSEE"),
                    (Columna::Justificacion, justificacion),
                ];
                let mut puestos = Vec::new();
                for (col, defecto) in defectos {
                    let previo = actual(&valores, col);
                    if !tiene(col) || !vacio_o_marcador_celda(&previo) {
                        continue;
                    }
                    let res = Resultado::escribir(&previo, Valor::Texto(defecto.into()), "Alta · valor por defecto", format!("La fuente no trae {}; se usa «{defecto}», como en la planilla institucional.", col.titulo()))
                        .con_fuentes(vec!["Planilla institucional".into()]);
                    aplicar(&mut c, &mut valores, &mut cambios, col, col.titulo(), res);
                    puestos.push(format!("{}={defecto}", col.titulo()));
                }
                if !puestos.is_empty() {
                    let vocabulario = if puestos.iter().any(|p| p.starts_with(Columna::Justificacion.titulo())) {
                        " Y admite FALTA APLICAR NOMENCLATURA, LE REAL u OB VIGENTE."
                    } else {
                        ""
                    };
                    alerta(&mut c, "VALOR_POR_DEFECTO", format!("Alta de {}: {}.{vocabulario}", r.nombre(), puestos.join(", ")), Some(id_final), &referencia);
                }
            }
            // Extractos textuales acreditados, señales de bitácora y gestión operativa de la fila.
            let mut extractos_fila: Vec<String> = Vec::new();
            let mut senales_fila: Vec<evidencia::SenalBitacora> = Vec::new();
            if let Some(k) = &clave {
                if let Some(b) = bitacoras.get(k) {
                    extractos_fila.extend(b.extractos_orden.iter().cloned());
                    senales_fila.extend(b.senales.iter().cloned());
                }
                if let Some(infs) = calendarios.get(k) {
                    for inf in infs {
                        let (prioridad, categoria) = match inf.fecha_limite {
                            Some(d) if d <= corte => (1, "Informe vencido"),
                            Some(d) if (d - corte).num_days() <= 30 => (2, "Informe próximo (<=30d)"),
                            _ => (3, "Informe pendiente"),
                        };
                        c.gestion.push(AlertaGestion {
                            prioridad,
                            destino: id_final,
                            referencia: referencia.clone(),
                            categoria,
                            fecha: inf.fecha_limite,
                            detalle: format!("{} pendiente.", inf.titulo),
                            fuente: inf.fuente.clone(),
                        });
                    }
                }
            }
            if let Some(Some((ctx, a))) = causa.as_ref().and_then(|ca| analisis.get(ca)) {
                for o in &a.ordenes {
                    if o.persona.is_none() || o.persona.as_deref() == Some(&r.persona) || ctx.unica_confirmada.is_some() {
                        let st = match &o.estado {
                            orden::Estado::Abierta => "ABIERTA",
                            orden::Estado::Cerrada { .. } => "CERRADA",
                            orden::Estado::Propuesta { .. } => "CIERRE PROPUESTO",
                            orden::Estado::Conflicto { .. } => "CONFLICTO",
                        };
                        extractos_fila.push(format!("{} · {} folio {} [{st}]", o.orden.fecha.format("%d-%m-%Y"), o.orden.descripcion, o.orden.folio));
                    }
                }
            }
            extractos_fila.sort();
            extractos_fila.dedup();
            if !extractos_fila.is_empty() {
                c.extractos_evidencia.insert(id_final, extractos_fila);
            }
            senales_fila.sort_by(|a, b| (b.fecha, &a.etiqueta, &a.extracto).cmp(&(a.fecha, &b.etiqueta, &b.extracto)));
            senales_fila.dedup_by(|a, b| a.fecha == b.fecha && a.etiqueta == b.etiqueta && a.extracto == b.extracto);
            for s in &senales_fila {
                if (corte - s.fecha).num_days() <= 60 {
                    c.gestion.push(AlertaGestion {
                        prioridad: 3,
                        destino: id_final,
                        referencia: referencia.clone(),
                        categoria: "Señal bitácora (<=60d)",
                        fecha: Some(s.fecha),
                        detalle: format!("{}: {}", s.etiqueta, s.extracto),
                        fuente: s.fuente.clone(),
                    });
                }
            }
            if !senales_fila.is_empty() {
                c.senales_bitacora.insert(id_final, senales_fila);
            }
            let fec_egreso = r.dato(&["FEC. EGRESO PROYECTADO", "FECHA EGRESO PROYECTADO"]).and_then(Valor::fecha);
            let dias_egresar = r.dato(&["DÍAS PARA EGRESAR", "DIAS PARA EGRESAR"]).and_then(|v| v.texto().trim().parse::<i64>().ok());
            if let Some(fec) = fec_egreso {
                let dias = (fec - corte).num_days();
                if dias <= 0 {
                    c.gestion.push(AlertaGestion {
                        prioridad: 1,
                        destino: id_final,
                        referencia: referencia.clone(),
                        categoria: "Medida vencida",
                        fecha: Some(fec),
                        detalle: format!("Egreso proyectado {} ({} días respecto al corte).", fec.format("%d-%m-%Y"), dias),
                        fuente: origen.join("; "),
                    });
                } else if dias <= 30 {
                    c.gestion.push(AlertaGestion {
                        prioridad: 2,
                        destino: id_final,
                        referencia: referencia.clone(),
                        categoria: "Medida por vencer (<=30d)",
                        fecha: Some(fec),
                        detalle: format!("Egreso proyectado en {dias} día(s) ({}).", fec.format("%d-%m-%Y")),
                        fuente: origen.join("; "),
                    });
                }
            } else if let Some(dias) = dias_egresar {
                if dias <= 0 {
                    c.gestion.push(AlertaGestion {
                        prioridad: 1,
                        destino: id_final,
                        referencia: referencia.clone(),
                        categoria: "Medida vencida",
                        fecha: None,
                        detalle: format!("Días para egresar reportados: {dias}."),
                        fuente: origen.join("; "),
                    });
                } else if dias <= 30 {
                    c.gestion.push(AlertaGestion {
                        prioridad: 2,
                        destino: id_final,
                        referencia: referencia.clone(),
                        categoria: "Medida por vencer (<=30d)",
                        fecha: None,
                        detalle: format!("Días para egresar reportados: {dias}."),
                        fuente: origen.join("; "),
                    });
                }
            }
        } else {
            // I es función de H y del corte: también se recalcula en filas sin enlace.
            if !es_alta && tiene(Columna::Edad) && tiene(Columna::Nacimiento) {
                let base_h = actual(&valores, Columna::Nacimiento);
                let base_i = actual(&valores, Columna::Edad);
                if base_h.fecha().is_some() {
                    let (_, i) = edad::evaluar(&edad::Entrada { corte, fuente: &[], base_nacimiento: &base_h, base_edad: &base_i, edad_informada: "" });
                    aplicar(&mut c, &mut valores, &mut cambios, Columna::Edad, "I", i.con_fuentes(vec!["Fecha de nacimiento de la planilla".into()]));
                }
            }
            if tiene(Columna::Orden) {
                if let Some((val, motivo)) = operador.ajustes.get(&(id_ajuste.clone(), "Q".into())) {
                    let previa = actual(&valores, Columna::Orden);
                    let msg = if motivo.trim().is_empty() { "Confirmación manual del operador en Q.".to_owned() } else { motivo.clone() };
                    let res = Resultado::escribir(&previa, val.clone(), "Q · decisión del operador", msg).con_fuentes(vec!["Operador".into()]);
                    q_acreditado_si = res.propuesto.texto() == "SI" && res.accion != Accion::Revisar;
                    aplicar(&mut c, &mut valores, &mut cambios, Columna::Orden, "Q", res);
                }
            }
            if tiene(Columna::Ambulatoria) {
                if let Some((val, motivo)) = operador.ajustes.get(&(id_ajuste.clone(), "V".into())) {
                    let previa = actual(&valores, Columna::Ambulatoria);
                    let msg = if motivo.trim().is_empty() { "Decisión manual del operador en V.".to_owned() } else { motivo.clone() };
                    let res = Resultado::escribir(&previa, val.clone(), "V · decisión del operador", msg).con_fuentes(vec!["Operador".into()]);
                    aplicar(&mut c, &mut valores, &mut cambios, Columna::Ambulatoria, "V", res);
                }
            }
        }
        // N · Tipo de medida (indicio según prefijo P=CAUTELAR / X=DEFINITIVA con alerta para revisión).
        if tiene(Columna::TipoMedida) {
            let previa_n = actual(&valores, Columna::TipoMedida);
            let res_n = if let Some((val, motivo)) = operador.ajustes.get(&(id_ajuste.clone(), "N".into())) {
                let msg = if motivo.trim().is_empty() { "Decisión manual del operador en N.".to_owned() } else { motivo.clone() };
                Resultado::escribir(&previa_n, val.clone(), "N · decisión del operador", msg).con_fuentes(vec!["Operador".into()])
            } else {
                let rit_actual = actual(&valores, Columna::Rit).texto();
                evaluar_tipo_medida(&previa_n, &rit_actual)
            };
            aplicar(&mut c, &mut valores, &mut cambios, Columna::TipoMedida, "N", res_n);
        }
        // Mayoría de edad (18 años en ventana [corte - 365d, corte + 90d]).
        if let Some(nac) = valores.get(&Columna::Nacimiento).and_then(Valor::fecha) {
            if let Some(cumple_18) = NaiveDate::from_ymd_opt(nac.year() + 18, nac.month(), nac.day())
                .or_else(|| NaiveDate::from_ymd_opt(nac.year() + 18, 3, 1))
            {
                let dias = (cumple_18 - corte).num_days();
                if (-365..=0).contains(&dias) {
                    c.gestion.push(AlertaGestion {
                        prioridad: 1,
                        destino: id_final,
                        referencia: referencia.clone(),
                        categoria: "Mayoría de edad alcanzada",
                        fecha: Some(cumple_18),
                        detalle: format!("Cumplió 18 años el {} ({} día(s) antes del corte).", cumple_18.format("%d-%m-%Y"), -dias),
                        fuente: "Fecha de nacimiento".into(),
                    });
                } else if (1..=90).contains(&dias) {
                    c.gestion.push(AlertaGestion {
                        prioridad: 2,
                        destino: id_final,
                        referencia: referencia.clone(),
                        categoria: "Próxima mayoría de edad (<=90d)",
                        fecha: Some(cumple_18),
                        detalle: format!("Cumple 18 años en {dias} día(s) ({}).", cumple_18.format("%d-%m-%Y")),
                        fuente: "Fecha de nacimiento".into(),
                    });
                }
            }
        }
        if !es_alta {
            let residencia = valores.get(&Columna::Residencia).map(Valor::texto).unwrap_or_default();
            let cupo = catalogo.resolver(&residencia).filter(|r| !r.codigo.is_empty());
            let grafia = catalogo
                .resolver(&residencia)
                .filter(|r| !r.codigo.is_empty() && catalogo.clave_canonica(&r.nombre) == catalogo.clave_canonica(&residencia))
                .map(|r| r.nombre.clone());
            for campo in [Columna::Residencia, Columna::Nombre, Columna::Rut, Columna::Codigo, Columna::Curador, Columna::Nacionalidad] {
                let Some(previo) = valores.get(&campo) else { continue };
                let anterior = previo.texto();
                let (nuevo, regla, fuente) = match campo {
                    Columna::Nacionalidad => match texto::nacionalidad_institucional(&anterior) {
                        Some(n) => (n, "Nacionalidad en el femenino institucional de la planilla", referencia.clone()),
                        None => {
                            alerta(&mut c, "NACIONALIDAD_CON_SEXO", format!("{referencia}: NACIONALIDAD dice «{}», que es un sexo. Corrígela a mano.", anterior.trim()), Some(id_final), &referencia);
                            continue;
                        }
                    },
                    Columna::Residencia => {
                        let Some(n) = grafia.clone() else { continue };
                        (n.clone(), "Escribir la residencia como en el catálogo de cupos", format!("RES-CUPOS-M.EDAD-EMB. PEND · {n}"))
                    }
                    Columna::Curador => {
                        let Some(n) = categoria_curador(&anterior) else { continue };
                        (n, "Curador en las categorías de la planilla (PROGRAMA MI ABOGADO, NAD, NO POSEE)", referencia.clone())
                    }
                    Columna::Nombre => (texto::sin_parentesis(&anterior), "Retirar las anotaciones entre paréntesis del nombre", referencia.clone()),
                    Columna::Rut if texto::es_marcador(&anterior) || anterior.chars().all(|c| c == '0' || !c.is_alphanumeric()) => {
                        ("0-0".into(), "Representar el RUT ausente como 0-0", referencia.clone())
                    }
                    Columna::Codigo => {
                        let Some(r) = cupo else { continue };
                        (r.codigo.clone(), "Usar el código del catálogo de cupos", format!("RES-CUPOS-M.EDAD-EMB. PEND · {}", r.nombre))
                    }
                    _ => continue,
                };
                if !nuevo.is_empty() && nuevo != anterior.trim() {
                    let valor = Valor::Texto(nuevo);
                    let resultado = Resultado::escribir(previo, valor.clone(), campo.titulo(), regla).con_fuentes(vec![fuente]);
                    decidir(&mut c, campo.titulo(), resultado);
                    cambios.insert(campo, valor.clone());
                    valores.insert(campo, valor);
                }
            }
        }
        if let Some(k) = registro.and_then(|r| r.clave.as_ref()) {
            let texto_actual = |col: Columna| valores.get(&col).map(Valor::texto).unwrap_or_default();
            let ids = identificadores(
                &texto_actual(Columna::Nombre),
                &texto_actual(Columna::Rut),
                &texto_actual(Columna::Rit),
                &texto_actual(Columna::Residencia),
            );
            c.vinculos.push((VinculoPrevio { clave: k.clone(), ids }, id_final));
        }
        // Correlativo por hoja.
        if destino.columnas.contains_key(&Columna::Numero) {
            let nuevo = Valor::Numero(f64::from(*correlativo));
            if valores.get(&Columna::Numero).map(Valor::texto) != Some(nuevo.texto()) {
                cambios.insert(Columna::Numero, nuevo.clone());
                valores.insert(Columna::Numero, nuevo);
            }
        }
        // Presencia, color y regla explicativa de alerta.
        let mut color = None;
        let mut motivos_color = Vec::new();
        let mut reglas_alerta = Vec::new();
        if let (None, Some((h, f))) = (plan.registro, &fila_origen) {
            let identidad = identidad_fila(h, f, &catalogo);
            let presente = identidades.iter().any(|x| {
                if identidad.rut.is_empty() {
                    x.nombre == identidad.nombre && x.tribunal == identidad.tribunal
                } else {
                    x.rut == identidad.rut
                }
            }) || excluidos.iter().filter(|&&i| !es_fae(&todos[i])).any(|&i| {
                let x = identidad_registro(&todos[i], &catalogo);
                if identidad.rut.is_empty() { x.nombre == identidad.nombre && x.tribunal == identidad.tribunal } else { x.rut == identidad.rut }
            });
            let id = Some((h.estado, f.numero));
            if presente {
                c.cotejos.push(Cotejo { tipo: "PRESENTE SIN ENLACE", detalle: format!("{referencia}: aparece en las fuentes pero no se pudo enlazar; se conserva."), origen: id, destino: Some(id_final) });
            } else if !paquetes || comparable(imp, &identidad.tribunal, corte) {
                color = Some(Color::SoloInforme);
                motivos_color.push("SOLO EN INFORME".to_owned());
                reglas_alerta.push("Amarillo · SOLO EN INFORME (ausente en listado comparable al corte)".to_owned());
                c.cotejos.push(Cotejo { tipo: "SOLO EN INFORME", detalle: format!("{referencia}: no aparece en el listado comparable. No acredita egreso."), origen: id, destino: Some(id_final) });
            } else {
                c.cotejos.push(Cotejo { tipo: "NO COMPARABLE", detalle: format!("{referencia}: sin listados completos de Espera y Cumplimiento para su tribunal al corte."), origen: id, destino: Some(id_final) });
            }
        }
        if let Some(ruts) = &ruts_migrantes {
            let nacionalidad = valores.get(&Columna::Nacionalidad).map(|v| normalizar(&v.texto())).unwrap_or_default();
            let rut = texto::rut_utilizable(&valores.get(&Columna::Rut).map(Valor::texto).unwrap_or_default());
            let es_nacionalidad = texto::nacionalidad_institucional(&nacionalidad).is_some();
            if es_nacionalidad && !nacionalidad.is_empty() && nacionalidad != "CHILENA" && !texto::es_marcador(&nacionalidad) && !ruts.contains(&rut) {
                alerta(&mut c, "MIGRANTE_CANDIDATO", format!("{referencia}: nacionalidad {nacionalidad} y no está en «NNA Migrantes». Revisa si corresponde agregarlo (red familiar y observación van a mano)."), Some(id_final), &referencia);
            }
        }
        if valores.get(&Columna::Orden).is_some_and(|v| normalizar(&v.texto()) == "SI") {
            if !q_acreditado_si && plan.registro.is_none() {
                alerta(&mut c, "SI_HEREDADO", "SI heredado pendiente de verificación: el SI viene de la planilla y esta fila no se pudo vincular a ningún registro de las fuentes de este mes. Se conserva el SI. Qué hacer: confirma en la causa si la orden sigue vigente; si ya no lo está, corrige Q a mano.".into(), Some(id_final), &referencia);
            }
            motivos_color.insert(0, if q_acreditado_si { "ORDEN VIGENTE" } else { "SI HEREDADO PENDIENTE DE VERIFICACIÓN" }.to_owned());
            reglas_alerta.insert(
                0,
                if q_acreditado_si && q_por_bitacora {
                    "Rojo · Q=SI (Orden de búsqueda vigente según bitácora del Centro)"
                } else if q_acreditado_si {
                    "Rojo · Q=SI (Orden de búsqueda vigente acreditada al corte)"
                } else {
                    "Rojo · Q=SI heredado (pendiente de verificación en causa)"
                }
                .to_owned(),
            );
            color = Some(Color::Orden);
        }
        let regla_alerta = reglas_alerta.join(" + ");
        if destino.columnas.contains_key(&Columna::ReglaAlerta) {
            let nuevo = if regla_alerta.is_empty() { Valor::Vacio } else { Valor::Texto(regla_alerta.clone()) };
            if valores.get(&Columna::ReglaAlerta).is_none_or(|v| v.texto().trim() != nuevo.texto().trim()) {
                cambios.insert(Columna::ReglaAlerta, nuevo.clone());
                valores.insert(Columna::ReglaAlerta, nuevo);
            }
        }
        c.filas.push(FilaSalida { origen: plan.origen, estado: plan.estado, fila: numero, etiqueta, clave, valores, cambios, restaurados, color, motivos_color, regla_alerta });
    }
    if sin_columna_ficha {
        alerta(&mut c, "FUENTE_SIN_COLUMNA", "Alguna fuente no trae la fecha de ficha individual: en esas filas se conserva R.".into(), None, "");
    }
    // Lo guardado antes y no restaurado sigue en el control.
    if let Some(p) = previo {
        for campo in &p.sin_destino {
            let restaurado = c.filas.iter().any(|f| {
                f.restaurados.iter().any(|(d, v)| {
                    *v == campo.valor && base.hojas.iter().any(|h| h.estado == f.estado && h.titulos.get(*d).is_some_and(|t| normalizar(t) == normalizar(&campo.columna)))
                })
            });
            if !restaurado && !c.sin_destino.contains(campo) {
                c.sin_destino.push(campo.clone());
            }
        }
    }

    // 6. Hallazgos de órdenes e inventario.
    for (causa, entrada) in &analisis {
        let Some((ctx, a)) = entrada else { continue };
        let nombre = |id: Option<&str>| ctx.personas.iter().find(|p| Some(p.id.as_str()) == id).map(|p| p.nombre.clone()).unwrap_or_default();
        let rit = todos.iter().find(|r| r.clave.as_ref().is_some_and(|k| (&k.sistema, &k.tribunal, &k.causa) == (&causa.0, &causa.1, &causa.2))).map(|r| r.rit()).unwrap_or_default();
        let cita = |t: &orden::Tramite| format!("{} {} folio {}", t.fecha.format("%d-%m-%Y"), t.descripcion, t.folio);
        for o in &a.ordenes {
            let (estado, cierre, detalle, extra) = match &o.estado {
                orden::Estado::Abierta => ("ABIERTA", String::new(), String::new(), None),
                orden::Estado::Cerrada { cierre, fundamento } => ("CERRADA", cita(cierre), fundamento.clone(), Some(&cierre.fuente)),
                orden::Estado::Propuesta { cierre } => ("CIERRE PROPUESTO (cercanía)", cita(cierre), "No modifica Q.".into(), Some(&cierre.fuente)),
                orden::Estado::Conflicto { motivo } => ("CONFLICTO", String::new(), motivo.clone(), None),
            };
            c.hallazgos.push(Hallazgo {
                causa: causa.clone(),
                rit: rit.clone(),
                persona: o.persona.clone().unwrap_or_default(),
                nombre: nombre(o.persona.as_deref()),
                orden: cita(&o.orden),
                estado: estado.into(),
                cierre,
                detalle,
                fuentes: [Some(&o.orden.fuente), extra].into_iter().flatten().cloned().collect::<Vec<_>>().join("; "),
            });
        }
        // Solo es inventario verificado si la cobertura descarta otras órdenes y todo está atribuido y sin conflicto.
        let limpio = a.suficiente
            && a.ordenes.iter().all(|o| o.persona.is_some() && !matches!(o.estado, orden::Estado::Conflicto { .. } | orden::Estado::Propuesta { .. }))
            && !a.alertas.iter().any(|x| x.contains("contradice") || x.contains("folio que no identifica"));
        if limpio {
            for p in &ctx.personas {
                let abiertas: Vec<&orden::Analizada> = a.ordenes.iter().filter(|o| o.persona.as_deref() == Some(&p.id) && matches!(o.estado, orden::Estado::Abierta)).collect();
                let entrada = |orden: Option<orden::Tramite>| EntradaInventario { causa: causa.clone(), persona: p.id.clone(), fecha: corte, orden };
                if abiertas.is_empty() {
                    c.inventario.push(entrada(None));
                } else {
                    c.inventario.extend(abiertas.iter().map(|o| entrada(Some(o.orden.clone()))));
                }
            }
        }
    }
    for ((causa, _), (ctx, a)) in &analisis_bitacora {
        let rit = todos.iter().find(|r| r.clave.as_ref().is_some_and(|k| (&k.sistema, &k.tribunal, &k.causa) == (&causa.0, &causa.1, &causa.2))).map(|r| r.rit()).unwrap_or_default();
        let nom = ctx.personas.first().map(|p| p.nombre.clone()).unwrap_or_default();
        let cita = |t: &orden::Tramite| format!("{} {} folio {}", t.fecha.format("%d-%m-%Y"), t.descripcion, t.folio);
        for o in &a.ordenes {
            let (estado, cierre, detalle, extra) = match &o.estado {
                orden::Estado::Abierta => ("ABIERTA", String::new(), "Bitácora acreditada del Centro.".into(), None),
                orden::Estado::Cerrada { cierre, fundamento } => ("CERRADA", cita(cierre), format!("Bitácora del Centro: {fundamento}"), Some(&cierre.fuente)),
                orden::Estado::Propuesta { cierre } => ("CIERRE PROPUESTO (cercanía)", cita(cierre), "No modifica Q.".into(), Some(&cierre.fuente)),
                orden::Estado::Conflicto { motivo } => ("CONFLICTO", String::new(), motivo.clone(), None),
            };
            c.hallazgos.push(Hallazgo {
                causa: causa.clone(),
                rit: rit.clone(),
                persona: o.persona.clone().unwrap_or_default(),
                nombre: nom.clone(),
                orden: cita(&o.orden),
                estado: estado.into(),
                cierre,
                detalle,
                fuentes: [Some(&o.orden.fuente), extra].into_iter().flatten().cloned().collect::<Vec<_>>().join("; "),
            });
        }
    }
    if let Some(p) = previo {
        let renovadas: BTreeSet<Causa> = c.inventario.iter().map(|e| e.causa.clone()).collect();
        c.inventario.extend(p.inventario.iter().filter(|e| !renovadas.contains(&e.causa)).cloned());
    }
    if let Some((aux, origen)) = c.ordenes.take() {
        let mut por_ingreso = BTreeMap::new();
        for r in &todos {
            if let Some(k) = &r.clave {
                if !r.persona.is_empty() {
                    por_ingreso.insert(k.clone(), r.persona.clone());
                }
            }
        }
        let res_ord =
            crate::ordenes_hoja::actualizar(&aux, &c.filas, &por_ingreso, &analisis, &analisis_bitacora, &catalogo, corte);
        for (fila_base, celdas) in res_ord.eliminadas {
            c.eliminados.push(FilaEliminada {
                hoja_origen: aux.nombre.clone(),
                estado_origen: None,
                fila_base,
                motivo: "No registra SI en columna Orden de Búsqueda de ESPERA/CUMPLIMIENTO (o ausente en paquete/consolidado)".into(),
                encabezados: res_ord.encabezados.clone(),
                celdas,
            });
        }
        c.ordenes = Some((res_ord.auxiliar, origen));
    }
    for h in &base.hojas {
        let e = h.estado;
        let base_n = h.filas.len();
        let salientes = c.filas.iter().filter(|f| f.origen.is_some_and(|o| o.0 == e) && f.estado != e).count();
        let eliminadas = c.eliminados.iter().filter(|x| x.estado_origen == Some(e)).count();
        let entrantes = c.filas.iter().filter(|f| f.origen.is_some_and(|o| o.0 != e) && f.estado == e).count();
        let altas = c.filas.iter().filter(|f| f.origen.is_none() && f.estado == e).count();
        let finales = c.filas.iter().filter(|f| f.estado == e).count();
        c.recuentos.push(Recuento { estado: e, base: base_n, altas, entrantes, salientes, eliminadas, finales });
    }
    for cotejo in &mut c.cotejos {
        if let Some((_, 0)) = cotejo.destino {
            cotejo.destino = c.filas.iter().find(|f| f.origen == cotejo.origen).map(|f| (f.estado, f.fila));
        }
    }
    c.gestion.sort_by(|a, b| {
        (a.prioridad, a.fecha, a.destino, a.categoria, &a.detalle)
            .cmp(&(b.prioridad, b.fecha, b.destino, b.categoria, &b.detalle))
    });
    describir_fuentes(insumos, &mut c);
    Ok(c)
}

fn vacio_o_marcador_celda(v: &Valor) -> bool {
    v.es_vacio() || texto::es_marcador(&v.texto())
}

fn tipo_medida_por_rit(rit: &str) -> Option<(&'static str, char)> {
    let s = rit.trim().to_ascii_uppercase();
    let mut chars = s.chars();
    let primero = chars.next()?;
    let segundo = chars.next();
    if !matches!(segundo, None | Some('-' | ' ' | '/' | '0'..='9')) {
        return None;
    }
    match primero {
        'P' => Some(("CAUTELAR", 'P')),
        'X' => Some(("DEFINITIVA", 'X')),
        _ => None,
    }
}

fn evaluar_tipo_medida(previa: &Valor, rit: &str) -> Resultado {
    const REGLA: &str = "N · tipo de medida por RIT";
    let Some((indicio, letra)) = tipo_medida_por_rit(rit) else {
        return Resultado::conservar(previa, REGLA, "RIT sin prefijo P o X reconocible.");
    };
    if vacio_o_marcador_celda(previa) {
        return Resultado::escribir(
            previa,
            Valor::Texto(indicio.into()),
            REGLA,
            format!("RIT con letra {letra} sugiere medida {indicio} (indicio automático; revisar en causa)."),
        )
        .con_alerta(format!("Indicio por RIT ({rit}): letra {letra} → se asignó {indicio}; revisar en causa."))
        .con_fuentes(vec![format!("RIT {}", rit.trim())]);
    }
    if normalizar(&previa.texto()) == indicio {
        return Resultado::conservar(previa, REGLA, format!("Coincide con el indicio del RIT ({letra} → {indicio})."));
    }
    Resultado::revisar(
        previa,
        Valor::Texto(indicio.into()),
        REGLA,
        format!(
            "El tipo actual («{}») difiere del indicio por RIT {rit} ({letra} → {indicio}); revisar antes de modificar.",
            previa.texto()
        ),
    )
    .con_fuentes(vec![format!("RIT {}", rit.trim())])
}

fn normalizar_sexo(r: &Registro) -> String {
    match normalizar(&r.texto(&["SEXO"])).as_str() {
        "F" | "FEMENINO" | "MUJER" => "FEMENINO".into(),
        "M" | "MASCULINO" | "HOMBRE" => "MASCULINO".into(),
        _ => {
            let s = r.texto(&["SEXO"]).trim().to_uppercase();
            if texto::es_marcador(&s) { String::new() } else { s }
        }
    }
}

fn normalizar_nacionalidad(r: &Registro) -> String {
    let nacionalidad = r.texto(&["NACIONALIDAD / PAÍS", "NACIONALIDAD"]);
    if texto::es_marcador(&nacionalidad) {
        String::new()
    } else {
        texto::nacionalidad_institucional(nacionalidad.split('/').next().unwrap_or_default()).unwrap_or_default()
    }
}

fn normalizar_ochenta(r: &Registro) -> String {
    match normalizar(&r.texto(&["80 BIS"])).as_str() {
        "S" | "SI" => "SI".into(),
        "N" | "NO" => "NO".into(),
        _ => String::new(),
    }
}

fn normalizar_curador(r: &Registro) -> String {
    let curador = r.texto(&["CURADOR"]);
    if texto::es_marcador(&curador) {
        String::new()
    } else {
        categoria_curador(&curador).unwrap_or_else(|| curador.trim().to_owned())
    }
}

/// Categoría de la planilla para un curador: PROGRAMA MI ABOGADO, NAD (Línea de Representación Jurídica
/// Especializada «La Niñez y Adolescencia se Defiende») o NO POSEE. Un curador persona natural, «(RUT)NOMBRE»,
/// se registra como NAD, como en la planilla institucional. `None` si el texto está vacío o no se reconoce.
pub fn categoria_curador(curador: &str) -> Option<String> {
    let n = normalizar(curador);
    if n.is_empty() {
        return None;
    }
    let persona = curador.trim_start().starts_with('(') && curador.chars().filter(char::is_ascii_digit).count() >= 7;
    let categoria = if n.contains("MI ABOGADO") {
        "PROGRAMA MI ABOGADO"
    } else if n == "NAD" || n.contains("SE DEFIENDE") || n.contains("REPRESENTACION JURIDICA ESPECIALIZADA") || persona {
        "NAD"
    } else if matches!(n.as_str(), "NO POSEE" | "NO TIENE" | "SIN CURADOR" | "NO") {
        "NO POSEE"
    } else {
        return None;
    };
    Some(categoria.to_owned())
}

/// Q sin historia: un SI heredado se conserva y se explica.
fn sin_fuente_q(previa: &Valor, motivo: &str) -> Resultado {
    let r = sin_fuente(previa, "Q · orden de búsqueda", motivo);
    if previa.texto().trim().eq_ignore_ascii_case("SI") {
        r.con_alerta(format!("SI heredado pendiente de verificación: el SI viene de la planilla o del listado manual, y {motivo} Se conserva el SI. Qué hacer: confirma en la causa si la orden sigue vigente; si ya no lo está, corrige Q a mano."))
    } else {
        r
    }
}

fn sin_fuente(previa: &Valor, regla: &str, motivo: &str) -> Resultado {
    Resultado::conservar(previa, regla, motivo)
}

fn inventario_previo(previo: Option<&ControlPrevio>, causa: &Causa, corte: NaiveDate) -> Option<orden::Inventario> {
    let entradas: Vec<&EntradaInventario> =
        previo?.inventario.iter().filter(|e| e.causa == *causa && e.fecha <= corte).collect();
    let fecha = entradas.iter().map(|e| e.fecha).max()?;
    let abiertas = entradas
        .iter()
        .filter(|e| e.fecha == fecha)
        .filter_map(|e| e.orden.clone().map(|o| (e.persona.clone(), o)))
        .collect();
    Some(orden::Inventario { fecha, abiertas })
}

/// Un listado es comparable si Espera y Cumplimiento de ese tribunal están completos al corte.
fn comparable(imp: &Importacion, tribunal: &str, corte: NaiveDate) -> bool {
    let codigos: BTreeSet<(String, String)> = imp
        .fuentes
        .iter()
        .flat_map(|f| f.captura.filas("consultas"))
        .filter(|q| q.get("screen") == "seguimiento" && texto::tribunal(q.get("court_name")) == tribunal)
        .map(|q| (q.get("source_system").to_owned(), q.get("court_code").to_owned()))
        .collect();
    !codigos.is_empty()
        && codigos.iter().all(|(sistema, codigo)| {
            ["Espera", "Cumplimiento"].iter().all(|pestana| {
                let pregunta = Pregunta::Listado { sistema: sistema.clone(), tribunal: codigo.clone(), pestana: (*pestana).into() };
                imp.cobertura(&pregunta, corte).estado >= Cobertura::VaciaComprobada
            })
        })
}

/// Valores iniciales de un alta (plan §5.1, punto 5). Devuelve además si usó valores por defecto.
fn alta(
    r: &Registro,
    hoja: &Hoja,
    catalogo: &Catalogo,
    grafias: &BTreeMap<String, BTreeMap<String, usize>>,
) -> (Vec<(Columna, Valor)>, bool) {
    use Columna::*;
    let t = |s: String| if s.is_empty() { Valor::Vacio } else { Valor::Texto(s) };
    let residencia = catalogo.resolver(&r.derivacion()).cloned().unwrap_or_default();
    let tribunal = grafias
        .get(&texto::tribunal(&r.tribunal()))
        .and_then(|g| g.iter().max_by_key(|(nombre, n)| (**n, std::cmp::Reverse((*nombre).clone()))))
        .map_or_else(|| r.tribunal(), |(nombre, _)| nombre.clone());
    let por_defecto = residencia.jurisdiccion.is_empty();
    let jurisdiccion = if residencia.jurisdiccion.is_empty() { "CONCEPCION".into() } else { residencia.jurisdiccion.clone() };
    let ubicacion = if residencia.ubicacion.is_empty() { jurisdiccion.clone() } else { residencia.ubicacion.clone() };
    let sexo = normalizar_sexo(r);
    let nacionalidad = normalizar_nacionalidad(r);
    let ochenta = normalizar_ochenta(r);
    let curador = normalizar_curador(r);
    let datos = vec![
        (Jurisdiccion, t(jurisdiccion)),
        (Residencia, t(residencia.nombre)),
        (Codigo, t(residencia.codigo)),
        (TipoResidencia, t(residencia.tipo)),
        (Ubicacion, t(ubicacion)),
        (Tribunal, t(tribunal)),
        (Nombre, t(texto::sin_parentesis(&r.nombre()))),
        (Rut, t(if texto::rut_utilizable(&r.rut()).is_empty() { "0-0".into() } else { r.rut() })),
        (Rit, t(r.rit())),
        (Sexo, t(sexo)),
        (Nacionalidad, t(nacionalidad)),
        (Ochenta, t(ochenta)),
        (Curador, t(curador)),
    ];
    (datos.into_iter().filter(|(c, v)| hoja.columnas.contains_key(c) && !v.es_vacio()).collect(), por_defecto)
}

fn describir_fuentes(insumos: &Insumos, c: &mut Corrida) {
    let f = &insumos.fuentes;
    c.fuentes.push(format!("Base: {}", nombre_archivo(&f.base)));
    if let Some(r) = &f.control_previo {
        c.fuentes.push(format!("Control anterior: {}", nombre_archivo(r)));
    }
    if let Some(l) = &insumos.legado {
        c.fuentes.extend(l.archivos.iter().map(|a| format!("Excel: {a}")));
    }
    for fuente in &insumos.importacion.fuentes {
        c.fuentes.push(format!("Paquete: {} · {} · SHA-256 {}", fuente.nombre, fuente.captura.manifiesto.schema_version, fuente.huella));
        for q in fuente.captura.filas("consultas") {
            c.cobertura.push(
                [
                    fuente.nombre.as_str(), q.get("query_id"), q.get("screen"), q.get("tab"), q.get("court_name"),
                    q.get("modality_code"), q.get("coverage"), q.get("captured_at"), q.get("period_from"),
                    q.get("period_to"), q.get("filters_json"), q.get("saved_pages"), q.get("expected_pages"), q.get("error"),
                ]
                .map(String::from)
                .to_vec(),
            );
        }
    }
    for (repetido, conservado) in &insumos.importacion.repetidas {
        c.fuentes.push(format!("Repetido: {repetido} (se usó {conservado})"));
    }
    for falta in insumos.importacion.faltantes(c.corte) {
        let destino = c.filas.iter().find(|x| x.clave.as_ref() == Some(&falta.ingreso)).map(|x| (x.estado, x.fila, x.etiqueta.clone()));
        c.cobertura.push(vec![
            "FALTANTE".into(),
            destino.as_ref().map_or_else(|| falta.ingreso.ingreso.clone(), |d| format!("{} fila {}", d.0.titulo(), d.1)),
            format!("{:?}", falta.campo),
            String::new(),
            String::new(),
            String::new(),
            format!("{:?}", falta.cobertura),
            String::new(),
            String::new(),
            String::new(),
            falta.motivo,
        ]);
    }
}
