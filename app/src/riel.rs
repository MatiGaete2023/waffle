//! Riel de jornada: las cinco estaciones del día (Descargar → Revisar → Comunicar → Resolver → Cerrar), con lo
//! pendiente de cada una. Función pura de los hechos de la sesión: no lee archivos ni la interfaz.

use crate::iconos::Icono;
use crate::ui::Vista;

/// Lo que el riel necesita saber de la sesión; se arma en `ui.rs` con datos que ya están en memoria.
#[derive(Clone, Debug, Default)]
pub struct Hechos {
    pub descarga_activa: bool,
    pub hay_trabajo: bool,
    /// Filas en «Propuesta» o «Revisar» (aún sin visar).
    pub por_revisar: usize,
    pub revisadas: usize,
    pub borradores: usize,
    pub borradores_guardados: usize,
    pub proyectos: usize,
    pub productos: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum EstadoEstacion {
    Hecha,
    Actual,
    Pendiente,
}

#[derive(Clone, Debug)]
pub struct Estacion {
    pub n: u8,
    pub vista: Vista,
    pub icono: Icono,
    pub verbo: &'static str,
    pub sub: &'static str,
    pub pendiente: String,
    pub estado: EstadoEstacion,
}

/// Verbo, vista y subtítulo de cada estación, en orden. El número es el atajo Ctrl+n.
pub const ESTACIONES: [(Vista, Icono, &str, &str); 5] = [
    (Vista::Descargador, Icono::Descargar, "Descargar", "Paquete CSMP de SITFA"),
    (Vista::Trabajo, Icono::Revisar, "Revisar", "Trabajo · observaciones"),
    (Vista::Correos, Icono::Comunicar, "Comunicar", "Correos en borrador"),
    (Vista::Resoluciones, Icono::Resolver, "Resolver", "Proyectos de resolución"),
    (Vista::Resultados, Icono::Cerrar, "Cerrar", "Cierre de jornada"),
];

fn plural(n: usize, uno: &str, varios: &str) -> String {
    if n == 1 { format!("1 {uno}") } else { format!("{n} {varios}") }
}

/// Estado de las cinco estaciones. La actual es la vista abierta si es una estación; si no, la primera sin terminar.
pub fn estaciones(h: &Hechos, vista: Vista) -> [Estacion; 5] {
    let hecha = [
        h.hay_trabajo,
        h.hay_trabajo && h.por_revisar == 0 && h.revisadas > 0,
        h.borradores > 0 && h.borradores_guardados == h.borradores,
        h.proyectos > 0 && h.productos > 0,
        false,
    ];
    let pendiente = [
        if h.descarga_activa { "en curso".to_string() } else if h.hay_trabajo { "listo".into() } else { String::new() },
        if h.hay_trabajo { if h.por_revisar > 0 { plural(h.por_revisar, "por revisar", "por revisar") } else { "al día".into() } } else { String::new() },
        if h.borradores > h.borradores_guardados { plural(h.borradores - h.borradores_guardados, "por guardar", "por guardar") } else { String::new() },
        if h.proyectos > 0 { plural(h.proyectos, "proyecto", "proyectos") } else { String::new() },
        if h.productos > 0 { plural(h.productos, "producto", "productos") } else { String::new() },
    ];
    let actual = ESTACIONES
        .iter()
        .position(|e| e.0 == vista)
        .or_else(|| hecha.iter().position(|x| !x))
        .unwrap_or(4);
    std::array::from_fn(|i| {
        let (v, ico, verbo, sub) = ESTACIONES[i];
        let estado = if i == actual {
            EstadoEstacion::Actual
        } else if hecha[i] {
            EstadoEstacion::Hecha
        } else {
            EstadoEstacion::Pendiente
        };
        Estacion { n: i as u8 + 1, vista: v, icono: ico, verbo, sub, pendiente: pendiente[i].clone(), estado }
    })
}

/// Hasta qué estación llega el tramo lleno del hilo: la actual.
pub fn hilo_hasta(est: &[Estacion; 5]) -> usize {
    est.iter().position(|e| e.estado == EstadoEstacion::Actual).unwrap_or(0)
}

/// Total de pendientes visibles en el riel (para el saludo de Inicio).
pub fn resumen(h: &Hechos) -> String {
    if !h.hay_trabajo {
        return "Aún no abres el trabajo de hoy: parte por descargar un paquete o abrir un Excel.".into();
    }
    let mut partes = Vec::new();
    if h.por_revisar > 0 {
        partes.push(plural(h.por_revisar, "caso por revisar", "casos por revisar"));
    }
    if h.borradores > h.borradores_guardados {
        partes.push(plural(h.borradores - h.borradores_guardados, "borrador por guardar", "borradores por guardar"));
    }
    if h.proyectos > 0 && h.productos == 0 {
        partes.push(plural(h.proyectos, "proyecto por generar", "proyectos por generar"));
    }
    if partes.is_empty() {
        "Todo al día. Revisa el cierre antes de terminar la jornada.".into()
    } else {
        format!("Tienes {}.", unir(&partes))
    }
}

fn unir(p: &[String]) -> String {
    match p {
        [] => String::new(),
        [a] => a.clone(),
        [a, b] => format!("{a} y {b}"),
        _ => format!("{} y {}", p[..p.len() - 1].join(", "), p[p.len() - 1]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sin_trabajo_la_actual_es_descargar() {
        let e = estaciones(&Hechos::default(), Vista::Inicio);
        assert_eq!(e[0].estado, EstadoEstacion::Actual);
        assert!(e[1..].iter().all(|x| x.estado == EstadoEstacion::Pendiente));
        assert_eq!(hilo_hasta(&e), 0);
    }

    #[test]
    fn con_trabajo_cuenta_lo_que_falta_revisar() {
        let h = Hechos { hay_trabajo: true, por_revisar: 15, ..Default::default() };
        let e = estaciones(&h, Vista::Inicio);
        assert_eq!(e[0].estado, EstadoEstacion::Hecha);
        assert_eq!(e[1].estado, EstadoEstacion::Actual);
        assert_eq!(e[1].pendiente, "15 por revisar");
        assert_eq!(hilo_hasta(&e), 1);
    }

    #[test]
    fn la_vista_abierta_manda_sobre_el_avance() {
        let h = Hechos { hay_trabajo: true, por_revisar: 3, borradores: 4, borradores_guardados: 1, ..Default::default() };
        let e = estaciones(&h, Vista::Correos);
        assert_eq!(e[2].estado, EstadoEstacion::Actual);
        assert_eq!(e[2].pendiente, "3 por guardar");
        assert_eq!(e[1].estado, EstadoEstacion::Pendiente, "Revisar sigue pendiente aunque se mire Correos");
    }

    #[test]
    fn jornada_completa_llega_a_cerrar() {
        let h = Hechos { hay_trabajo: true, revisadas: 9, borradores: 2, borradores_guardados: 2, proyectos: 1, productos: 3, ..Default::default() };
        let e = estaciones(&h, Vista::Ajustes);
        assert!(e[..4].iter().all(|x| x.estado == EstadoEstacion::Hecha));
        assert_eq!(e[4].estado, EstadoEstacion::Actual);
        assert_eq!(e[4].pendiente, "3 productos");
        assert_eq!(resumen(&h), "Todo al día. Revisa el cierre antes de terminar la jornada.");
    }

    #[test]
    fn numeros_y_vistas_en_el_orden_de_los_atajos() {
        let e = estaciones(&Hechos::default(), Vista::Inicio);
        let n: Vec<u8> = e.iter().map(|x| x.n).collect();
        assert_eq!(n, [1, 2, 3, 4, 5]);
        for (i, x) in e.iter().enumerate() {
            assert_eq!(crate::ui::VISTAS[i].0, x.vista, "Ctrl+{} debe abrir {}", i + 1, x.verbo);
        }
        let h = Hechos { hay_trabajo: true, por_revisar: 2, borradores: 1, ..Default::default() };
        assert_eq!(resumen(&h), "Tienes 2 casos por revisar y 1 borrador por guardar.");
    }
}
