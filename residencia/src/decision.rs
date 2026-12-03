//! Contrato mínimo de una decisión (plan §6.1). Los recuentos, el control y la interfaz leen esta colección.

use crate::entrada::plantilla::Estado;
use crate::entrada::waffle::ClaveIngreso;
use crate::valor::Valor;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Accion {
    Escribir,
    Conservar,
    Revisar,
}

impl Accion {
    pub fn titulo(self) -> &'static str {
        match self {
            Accion::Escribir => "ESCRIBIR",
            Accion::Conservar => "CONSERVAR",
            Accion::Revisar => "REVISAR",
        }
    }
}

/// Resultado de una regla sobre una celda: valor previo, propuesto y aplicado se mantienen separados.
#[derive(Clone, Debug)]
pub struct Resultado {
    pub accion: Accion,
    pub previo: Valor,
    pub propuesto: Valor,
    pub aplicado: Valor,
    pub regla: String,
    pub motivo: String,
    pub cobertura: String,
    pub alertas: Vec<String>,
    pub fuentes: Vec<String>,
}

impl Resultado {
    pub fn conservar(previo: &Valor, regla: &str, motivo: impl Into<String>) -> Self {
        Resultado {
            accion: Accion::Conservar,
            previo: previo.clone(),
            propuesto: Valor::Vacio,
            aplicado: previo.clone(),
            regla: regla.into(),
            motivo: motivo.into(),
            cobertura: String::new(),
            alertas: Vec::new(),
            fuentes: Vec::new(),
        }
    }

    pub fn escribir(previo: &Valor, nuevo: Valor, regla: &str, motivo: impl Into<String>) -> Self {
        Resultado { accion: Accion::Escribir, propuesto: nuevo.clone(), aplicado: nuevo, ..Self::conservar(previo, regla, motivo) }
    }

    /// Conserva la celda, guarda aparte la propuesta y deja una alerta.
    pub fn revisar(previo: &Valor, propuesto: Valor, regla: &str, motivo: impl Into<String>) -> Self {
        let motivo = motivo.into();
        Resultado { accion: Accion::Revisar, propuesto, alertas: vec![motivo.clone()], ..Self::conservar(previo, regla, motivo) }
    }

    pub fn con_fuentes(mut self, fuentes: impl IntoIterator<Item = String>) -> Self {
        self.fuentes.extend(fuentes);
        self
    }

    pub fn con_alerta(mut self, alerta: impl Into<String>) -> Self {
        self.alertas.push(alerta.into());
        self
    }

    pub fn cambia(&self) -> bool {
        self.accion == Accion::Escribir && self.aplicado != self.previo
    }
}

#[derive(Clone, Debug)]
pub struct Decision {
    /// Fila de la base; `None` en altas.
    pub origen: Option<(Estado, u32)>,
    pub destino: (Estado, u32),
    /// Nombre y RIT de la fila, para ubicarla.
    pub referencia: String,
    pub clave: Option<ClaveIngreso>,
    pub campo: String,
    pub resultado: Resultado,
}
