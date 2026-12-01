//! Paso 2: altas, traslados y diferencias; antes, propuesta, resultado y evidencia de cada caso.

use super::theme::Pal;
use super::{App, Filtro, Paso};
use crate::corrida::{Color, Corrida, FilaSalida, Vinculo};
use crate::decision::Accion;
use crate::entrada::plantilla::{Columna, Estado};
use crate::texto::normalizar;
use egui::{Context, RichText, Ui};
use egui_extras::{Column, TableBuilder};

fn texto(f: &FilaSalida, c: Columna) -> String {
    f.valores.get(&c).map(|v| v.texto()).unwrap_or_default()
}

fn movimiento(f: &FilaSalida) -> &'static str {
    match f.origen {
        None => "Alta",
        Some((e, _)) if e != f.estado => "Traslado",
        _ => "",
    }
}

fn destino(f: &FilaSalida) -> (Estado, u32) {
    (f.estado, f.fila)
}

/// Estado de la orden en palabras: el color nunca es la única señal.
fn situacion_orden(c: &Corrida, f: &FilaSalida) -> &'static str {
    let revisar = c.decisiones.iter().any(|d| d.destino == destino(f) && d.campo == "Q" && d.resultado.accion == Accion::Revisar);
    if revisar {
        "Orden por revisar"
    } else if f.motivos_color.iter().any(|m| m == "ORDEN VIGENTE") {
        "Orden vigente"
    } else if f.color == Some(Color::Orden) {
        "SI heredado"
    } else if f.color == Some(Color::SoloInforme) {
        "Solo en informe"
    } else {
        ""
    }
}

fn incompleta(c: &Corrida, f: &FilaSalida) -> bool {
    c.decisiones.iter().any(|d| {
        d.destino == destino(f)
            && matches!(d.campo.as_str(), "Q" | "V" | "W")
            && (d.resultado.cobertura.contains("insuficiente")
                || d.resultado.motivo.contains("Ninguna fuente")
                || d.resultado.motivo.contains("no está completa")
                || d.resultado.alertas.iter().any(|a| a.contains("cobertura")))
    })
}

impl App {
    /// Índices de las filas que pasan los filtros.
    pub fn filas_visibles(&self) -> Vec<usize> {
        let Some(c) = &self.corrida else { return Vec::new() };
        let busqueda = normalizar(&self.revision.texto);
        c.filas
            .iter()
            .enumerate()
            .filter(|(_, f)| self.revision.hoja.is_none_or(|h| h == f.estado))
            .filter(|(_, f)| busqueda.is_empty() || normalizar(&f.etiqueta).contains(&busqueda))
            .filter(|(_, f)| match self.revision.filtro {
                Filtro::Todas => true,
                Filtro::Altas => movimiento(f) == "Alta",
                Filtro::Traslados => movimiento(f) == "Traslado",
                Filtro::ConCambios => c.decisiones.iter().any(|d| d.destino == destino(f) && d.resultado.cambia()),
                Filtro::ConAlertas => c.alertas.iter().any(|a| a.destino == Some(destino(f))),
                Filtro::OrdenVigente => situacion_orden(c, f) == "Orden vigente",
                Filtro::CierrePorRevisar => situacion_orden(c, f) == "Orden por revisar",
                Filtro::SinAntecedentes => incompleta(c, f),
                Filtro::SoloInforme => f.color == Some(Color::SoloInforme),
            })
            .map(|(i, _)| i)
            .collect()
    }

    pub(super) fn vista_revisar(&mut self, ctx: &Context, p: &Pal) {
        if self.corrida.is_none() {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.label("No hay vista previa. Carga las fuentes, confirma el corte y calcula en «1 · Importar».");
                if ui.button("Ir a Importar").clicked() {
                    self.paso = Paso::Importar;
                }
            });
            return;
        }
        let visibles = self.filas_visibles();
        self.revision.seleccion = self.revision.seleccion.min(visibles.len().saturating_sub(1));
        let elegida = visibles.get(self.revision.seleccion).copied();
        egui::TopBottomPanel::top("filtros").show(ctx, |ui| {
            let Some(c) = &self.corrida else { return };
            ui.horizontal_wrapped(|ui| {
                for r in &c.recuentos {
                    ui.label(RichText::new(format!(
                        "{}: {} = {} + {} altas + {} entran − {} salen",
                        r.estado.titulo(), r.finales, r.base, r.altas, r.entrantes, r.salientes
                    )).strong());
                    ui.separator();
                }
                ui.label(format!("{} alertas · {} sin vincular", c.alertas.len(), c.pendientes.len()));
            });
            ui.horizontal_wrapped(|ui| {
                for (valor, titulo) in [(None, "Ambas hojas"), (Some(Estado::Cumplimiento), "Cumplimiento"), (Some(Estado::Espera), "Espera")] {
                    ui.selectable_value(&mut self.revision.hoja, valor, titulo);
                }
                ui.separator();
                egui::ComboBox::from_id_salt("motivo").selected_text(self.revision.filtro.titulo()).show_ui(ui, |ui| {
                    for f in Filtro::TODOS {
                        ui.selectable_value(&mut self.revision.filtro, f, f.titulo());
                    }
                });
                ui.add(egui::TextEdit::singleline(&mut self.revision.texto).hint_text("Buscar nombre, RIT, tribunal o residencia").desired_width(320.0));
                ui.label(format!("{} filas · flechas arriba/abajo para recorrerlas", visibles.len()));
            });
        });
        egui::SidePanel::right("detalle").resizable(true).default_width(480.0).min_width(360.0).show(ctx, |ui| {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.detalle(ui, elegida, p));
        });
        egui::CentralPanel::default().show(ctx, |ui| self.tabla(ui, &visibles, p));
    }

    fn tabla(&mut self, ui: &mut Ui, visibles: &[usize], p: &Pal) {
        let Some(c) = &self.corrida else { return };
        let mut pulsada = None;
        egui::ScrollArea::horizontal().show(ui, |ui| {
            let mut tabla = TableBuilder::new(ui)
                .striped(true)
                .resizable(true)
                .sense(egui::Sense::click())
                .column(Column::initial(105.0))
                .column(Column::initial(30.0))
                .column(Column::initial(55.0))
                .column(Column::initial(160.0).clip(true))
                .column(Column::initial(170.0).clip(true))
                .column(Column::initial(105.0))
                .column(Column::initial(35.0))
                .column(Column::initial(35.0))
                .column(Column::remainder().at_least(90.0));
            if std::mem::take(&mut self.revision.desplazar) {
                tabla = tabla.scroll_to_row(self.revision.seleccion, None);
            }
            tabla
                .header(22.0, |mut h| {
                    for t in ["Hoja", "Fila", "Cambio", "Nombre", "Residencia", "Orden", "Q", "V", "Revisión (W)"] {
                        h.col(|ui| {
                            ui.strong(t);
                        });
                    }
                })
                .body(|cuerpo| {
                    cuerpo.rows(22.0, visibles.len(), |mut fila| {
                        let posicion = fila.index();
                        let f = &c.filas[visibles[posicion]];
                        fila.set_selected(posicion == self.revision.seleccion);
                        let situacion = situacion_orden(c, f);
                        let color = match situacion {
                            "Orden vigente" => p.red,
                            "" => p.text,
                            _ => p.amber,
                        };
                        for (n, v) in [
                            f.estado.titulo().to_owned(),
                            f.fila.to_string(),
                            movimiento(f).to_owned(),
                            texto(f, Columna::Nombre),
                            texto(f, Columna::Residencia),
                            situacion.to_owned(),
                            texto(f, Columna::Orden),
                            texto(f, Columna::Ambulatoria),
                            texto(f, Columna::Revision),
                        ]
                        .into_iter()
                        .enumerate()
                        {
                            fila.col(|ui| {
                                ui.add(egui::Label::new(RichText::new(v).color(if n == 5 { color } else { p.text })).selectable(false));
                            });
                        }
                        if fila.response().clicked() {
                            pulsada = Some(posicion);
                        }
                    });
                });
        });
        if let Some(i) = pulsada {
            self.revision.seleccion = i;
        }
    }

    fn detalle(&mut self, ui: &mut Ui, elegida: Option<usize>, p: &Pal) {
        let Some(c) = &self.corrida else { return };
        if let Some(f) = elegida.map(|i| &c.filas[i]) {
            ui.heading(format!("{} · fila {}", f.estado.titulo(), f.fila));
            ui.label(format!("{} · {} · {}", texto(f, Columna::Nombre), texto(f, Columna::Rit), texto(f, Columna::Tribunal)));
            ui.label(match f.origen {
                Some((e, n)) => format!("Viene de {} fila {n}.", e.titulo()),
                None => "Fila nueva (alta).".into(),
            });
            for m in &f.motivos_color {
                ui.label(RichText::new(m).strong().color(p.amber));
            }
            let alertas: Vec<_> = c.alertas.iter().filter(|a| a.destino == Some(destino(f))).collect();
            if !alertas.is_empty() {
                ui.add_space(6.0);
                ui.strong("Alertas");
                for a in alertas {
                    ui.label(RichText::new(format!("• {}", a.mensaje)).color(p.amber));
                }
            }
            ui.add_space(6.0);
            for d in c.decisiones.iter().filter(|d| d.destino == destino(f)) {
                let r = &d.resultado;
                let titulo = format!("{} · {} · «{}» a «{}»", d.campo, r.accion.titulo(), r.previo.texto(), r.aplicado.texto());
                egui::CollapsingHeader::new(titulo)
                    .id_salt((d.destino.1, d.destino.0.titulo(), &d.campo))
                    .default_open(r.accion != Accion::Conservar)
                    .show(ui, |ui| {
                        ui.label(format!("Antes: «{}»   Propuesta: «{}»   Resultado: «{}»", r.previo.texto(), r.propuesto.texto(), r.aplicado.texto()));
                        ui.label(format!("{}: {}", r.regla, r.motivo));
                        if !r.cobertura.is_empty() {
                            ui.label(RichText::new(format!("Cobertura: {}", r.cobertura)).color(p.muted));
                        }
                        for fuente in &r.fuentes {
                            ui.label(RichText::new(format!("Evidencia: {fuente}")).color(p.muted));
                        }
                    });
            }
        } else {
            ui.label("Ninguna fila cumple el filtro.");
        }
        // Confirmación de NNA único para la causa de la fila.
        let mut confirmar_unico = None;
        if let Some(f) = elegida.map(|i| &c.filas[i]) {
            let causa = f.clave.as_ref().map(|k| (k.sistema.clone(), k.tribunal.clone(), k.causa.clone()));
            let sin_atribuir = c.alertas.iter().any(|a| a.causa == causa && a.mensaje.contains("sin atribución"));
            if let (Some(causa), true) = (causa, sin_atribuir) {
                let personas = self.insumos.as_ref().map(|i| crate::evidencia::personas(&i.importacion)).unwrap_or_default();
                if personas.get(&causa).is_some_and(|p| p.len() == 1) && !self.operador.unicos.contains(&causa) {
                    ui.add_space(8.0);
                    ui.label("Las fuentes muestran un solo NNA en esta causa, pero eso no prueba que sea el único.");
                    if ui.button("Confirmo que la causa tiene un único NNA").clicked() {
                        confirmar_unico = Some(causa);
                    }
                }
            }
        }
        // Registros de las fuentes sin enlace.
        let mut vinculo = None;
        if !c.pendientes.is_empty() {
            ui.separator();
            ui.heading("Registros sin vincular");
            ui.label("Pueden quedar pendientes: la exportación conserva la base y los deja en Alertas.");
            for pendiente in &c.pendientes {
                egui::CollapsingHeader::new(&pendiente.etiqueta).id_salt(&pendiente.registro).show(ui, |ui| {
                    ui.label(&pendiente.motivo);
                    for (n, (estado, fila)) in pendiente.candidatas.iter().enumerate() {
                        let elegido = self.revision.candidata.as_ref() == Some(&(pendiente.registro.clone(), n));
                        if ui.radio(elegido, format!("{} fila {fila} de la base", estado.titulo())).clicked() {
                            self.revision.candidata = Some((pendiente.registro.clone(), n));
                        }
                    }
                    ui.horizontal(|ui| {
                        ui.label("Quién decide:");
                        ui.text_edit_singleline(&mut self.revision.autor);
                    });
                    ui.horizontal(|ui| {
                        ui.label("Antecedente revisado:");
                        ui.text_edit_singleline(&mut self.revision.antecedente);
                    });
                    let seleccion = self.revision.candidata.as_ref().filter(|(r, _)| *r == pendiente.registro).map(|(_, n)| *n);
                    let completo = seleccion.is_some() && !self.revision.autor.trim().is_empty() && !self.revision.antecedente.trim().is_empty();
                    if ui.add_enabled(completo, egui::Button::new("Confirmar vínculo")).clicked() {
                        if let Some(fila) = seleccion.and_then(|n| pendiente.candidatas.get(n)) {
                            vinculo = Some(Vinculo {
                                registro: pendiente.registro.clone(),
                                fila: *fila,
                                autor: self.revision.autor.clone(),
                                antecedente: self.revision.antecedente.clone(),
                            });
                        }
                    }
                });
            }
        }
        let generales: Vec<_> = c.alertas.iter().filter(|a| a.destino.is_none()).collect();
        if !generales.is_empty() {
            ui.separator();
            ui.heading("Alertas generales");
            for a in generales {
                ui.label(RichText::new(format!("• {}", a.mensaje)).color(p.amber));
            }
        }
        if !self.operador.vinculos.is_empty() || !self.operador.unicos.is_empty() {
            ui.separator();
            if ui.button("Deshacer mis confirmaciones").clicked() {
                self.operador.vinculos.clear();
                self.operador.unicos.clear();
                self.evaluar();
                return;
            }
        }
        if let Some(causa) = confirmar_unico {
            self.operador.unicos.insert(causa);
            self.evaluar();
            self.paso = Paso::Revisar;
        }
        if let Some(v) = vinculo {
            self.operador.vinculos.push(v);
            self.evaluar();
            if self.corrida.is_none() {
                // El vínculo no era aplicable: se retira y se vuelve a la vista anterior.
                let error = self.error.take();
                self.operador.vinculos.pop();
                self.evaluar();
                self.error = error;
            }
        }
    }
}
