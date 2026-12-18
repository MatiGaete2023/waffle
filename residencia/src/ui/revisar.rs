//! Paso 2: altas, traslados y diferencias; antes, propuesta, resultado y evidencia de cada caso.

use super::theme::Pal;
use super::{App, FilaIndice, Filtro, Paso, VistaRevision};
use crate::catalogo::Catalogo;
use crate::corrida::{self, Color, FilaSalida, Vinculo};
use crate::decision::Accion;
use crate::entrada::plantilla::{Columna, Estado};
use crate::texto::normalizar;
use crate::valor::Valor;
use egui::{Context, RichText, Ui};
use egui_extras::{Column, TableBuilder};
use std::collections::BTreeMap;

fn texto(f: &FilaSalida, c: Columna) -> String {
    f.valores.get(&c).map(|v| v.texto()).unwrap_or_default()
}

fn extraer_entre_comillas(s: &str) -> Option<String> {
    let inicio = s.find('«')? + '«'.len_utf8();
    let resto = &s[inicio..];
    let fin = resto.find('»')?;
    let val = resto[..fin].trim();
    (!val.is_empty()).then(|| val.to_owned())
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
fn situacion_orden(indice: &BTreeMap<(Estado, u32), FilaIndice>, f: &FilaSalida) -> &'static str {
    let revisar = indice.get(&destino(f)).is_some_and(|x| x.q_revisar);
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

impl App {
    /// Índices de las filas que pasan los filtros.
    pub fn filas_visibles(&self) -> Vec<usize> {
        let Some(c) = &self.corrida else { return Vec::new() };
        let busqueda = normalizar(&self.revision.texto);
        let indice = &self.revision.indice;
        c.filas
            .iter()
            .enumerate()
            .filter(|(_, f)| self.revision.hoja.is_none_or(|h| h == f.estado))
            .filter(|(_, f)| busqueda.is_empty() || normalizar(&f.etiqueta).contains(&busqueda))
            .filter(|(_, f)| {
                let info = indice.get(&destino(f));
                match self.revision.filtro {
                    Filtro::Todas => true,
                    Filtro::RequierenDecision => info.is_some_and(|x| x.requiere_decision),
                    Filtro::CambiosClave => info.is_some_and(|x| x.cambio_clave),
                    Filtro::Rutinarios => info.is_some_and(|x| x.rutinario),
                    Filtro::Altas => movimiento(f) == "Alta",
                    Filtro::Traslados => movimiento(f) == "Traslado",
                    Filtro::ConCambios => info.is_some_and(|x| x.cambia),
                    Filtro::ConAlertas => info.is_some_and(|x| x.con_alerta),
                    Filtro::OrdenVigente => situacion_orden(indice, f) == "Orden vigente",
                    Filtro::CierrePorRevisar => situacion_orden(indice, f) == "Orden por revisar",
                    Filtro::SinAntecedentes => info.is_some_and(|x| x.incompleta),
                    Filtro::SoloInforme => f.color == Some(Color::SoloInforme),
                }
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
            self.barra_salud_paquetes(ui, p);
            let Some(c) = &self.corrida else { return };
            let n_decision = c.filas.iter().filter(|f| self.revision.indice.get(&destino(f)).is_some_and(|x| x.requiere_decision)).count();
            let n_clave = c.filas.iter().filter(|f| self.revision.indice.get(&destino(f)).is_some_and(|x| x.cambio_clave)).count();
            let n_rutinarios = c.filas.iter().filter(|f| self.revision.indice.get(&destino(f)).is_some_and(|x| x.rutinario)).count();
            let n_ordenes = c.ordenes.as_ref().map_or(0, |(a, _)| a.filas.len().saturating_sub(1));
            let n_eliminados = c.eliminados.len();
            ui.horizontal_wrapped(|ui| {
                for r in &c.recuentos {
                    let elim_txt = if r.eliminadas > 0 { format!(" − {} elim.", r.eliminadas) } else { String::new() };
                    ui.label(RichText::new(format!(
                        "{}: {} = {} + {} altas + {} entran − {} salen{elim_txt}",
                        r.estado.titulo(), r.finales, r.base, r.altas, r.entrantes, r.salientes
                    )).strong());
                    ui.separator();
                }
                ui.label(format!("{} alertas · {} sin vincular", c.alertas.len(), c.pendientes.len()));
            });
            ui.horizontal_wrapped(|ui| {
                if ui.selectable_label(self.revision.vista == VistaRevision::Filas && self.revision.filtro == Filtro::RequierenDecision, RichText::new(format!("Requieren decisión ({n_decision})")).color(if n_decision > 0 { p.amber } else { p.text })).clicked() {
                    self.revision.vista = VistaRevision::Filas;
                    self.revision.filtro = Filtro::RequierenDecision;
                    self.revision.seleccion = 0;
                }
                if ui.selectable_label(self.revision.vista == VistaRevision::Filas && self.revision.filtro == Filtro::CambiosClave, format!("Cambios clave ({n_clave})")).clicked() {
                    self.revision.vista = VistaRevision::Filas;
                    self.revision.filtro = Filtro::CambiosClave;
                    self.revision.seleccion = 0;
                }
                if ui.selectable_label(self.revision.vista == VistaRevision::Filas && self.revision.filtro == Filtro::Rutinarios, format!("Rutinarios automáticos ({n_rutinarios})")).clicked() {
                    self.revision.vista = VistaRevision::Filas;
                    self.revision.filtro = Filtro::Rutinarios;
                    self.revision.seleccion = 0;
                }
                ui.separator();
                if ui.selectable_label(self.revision.vista == VistaRevision::Filas && self.revision.filtro == Filtro::Todas, format!("Filas del informe ({})", c.filas.len())).clicked() {
                    self.revision.vista = VistaRevision::Filas;
                    self.revision.filtro = Filtro::Todas;
                    self.revision.seleccion = 0;
                }
                if ui.selectable_label(self.revision.vista == VistaRevision::Ordenes, format!("NNA con Orden de Busqueda ({n_ordenes})")).clicked() {
                    self.revision.vista = VistaRevision::Ordenes;
                }
                if ui.selectable_label(self.revision.vista == VistaRevision::Eliminados, format!("Registros Eliminados ({n_eliminados})")).clicked() {
                    self.revision.vista = VistaRevision::Eliminados;
                }
            });
            if self.revision.vista == VistaRevision::Filas {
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
            }
        });
        match self.revision.vista {
            VistaRevision::Filas => {
                egui::SidePanel::right("detalle").resizable(true).default_width(480.0).min_width(360.0).show(ctx, |ui| {
                    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| self.detalle(ui, elegida, p));
                });
                egui::CentralPanel::default().show(ctx, |ui| self.tabla(ui, &visibles, p));
            }
            VistaRevision::Ordenes => {
                egui::CentralPanel::default().show(ctx, |ui| self.tabla_ordenes(ui, p));
            }
            VistaRevision::Eliminados => {
                egui::CentralPanel::default().show(ctx, |ui| self.tabla_eliminados_ui(ui, p));
            }
        }
    }

    fn tabla_ordenes(&self, ui: &mut Ui, p: &Pal) {
        let Some(c) = &self.corrida else { return };
        let Some((aux, _)) = &c.ordenes else {
            ui.label(RichText::new("No hay hoja «NNA con Orden de Busqueda» disponible en las fuentes.").color(p.muted));
            return;
        };
        if aux.filas.is_empty() {
            ui.label("La hoja de órdenes está vacía.");
            return;
        }
        let encabezados = &aux.filas[0];
        let datos = &aux.filas[1..];
        ui.label(RichText::new(format!("{} · {} registros activos con Q=SI", aux.nombre, datos.len())).strong());
        ui.add_space(4.0);
        egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
            let mut tabla = TableBuilder::new(ui).striped(true).resizable(true);
            for _ in 0..encabezados.len() {
                tabla = tabla.column(Column::initial(130.0).clip(true));
            }
            tabla
                .header(24.0, |mut h| {
                    for tit in encabezados {
                        h.col(|ui| {
                            ui.strong(tit.texto());
                        });
                    }
                })
                .body(|cuerpo| {
                    cuerpo.rows(22.0, datos.len(), |mut row| {
                        let fila = &datos[row.index()];
                        for col_idx in 0..encabezados.len() {
                            row.col(|ui| {
                                ui.label(fila.get(col_idx).map(Valor::texto).unwrap_or_default());
                            });
                        }
                    });
                });
        });
    }

    fn tabla_eliminados_ui(&self, ui: &mut Ui, p: &Pal) {
        let Some(c) = &self.corrida else { return };
        if c.eliminados.is_empty() {
            ui.label(RichText::new("No hay registros eliminados en este corte.").color(p.muted));
            return;
        }
        ui.label(RichText::new(format!(
            "Registros eliminados ({}) — se exportan completos en la pestaña «Registros Eliminados» para reincorporar si corresponde.",
            c.eliminados.len()
        )).strong());
        ui.add_space(4.0);
        egui::ScrollArea::both().auto_shrink(false).show(ui, |ui| {
            TableBuilder::new(ui)
                .striped(true)
                .resizable(true)
                .column(Column::initial(160.0))
                .column(Column::initial(65.0))
                .column(Column::initial(260.0).clip(true))
                .column(Column::remainder().at_least(280.0))
                .header(22.0, |mut h| {
                    for t in ["Hoja origen", "Fila base", "Motivo", "Resumen del registro"] {
                        h.col(|ui| {
                            ui.strong(t);
                        });
                    }
                })
                .body(|cuerpo| {
                    cuerpo.rows(22.0, c.eliminados.len(), |mut row| {
                        let item = &c.eliminados[row.index()];
                        let resumen = item
                            .celdas
                            .iter()
                            .map(Valor::texto)
                            .filter(|s| !s.trim().is_empty())
                            .take(6)
                            .collect::<Vec<_>>()
                            .join(" · ");
                        row.col(|ui| { ui.label(&item.hoja_origen); });
                        row.col(|ui| { ui.label(item.fila_base.to_string()); });
                        row.col(|ui| { ui.label(&item.motivo); });
                        row.col(|ui| { ui.label(resumen); });
                    });
                });
        });
    }

    fn tabla(&mut self, ui: &mut Ui, visibles: &[usize], p: &Pal) {
        let Some(c) = &self.corrida else { return };
        let mut pulsada = None;
        egui::ScrollArea::horizontal().show(ui, |ui| {
            let mut tabla = TableBuilder::new(ui)
                .striped(true)
                .resizable(true)
                .sense(egui::Sense::click())
                .column(Column::initial(100.0))
                .column(Column::initial(30.0))
                .column(Column::initial(55.0))
                .column(Column::initial(150.0).clip(true))
                .column(Column::initial(155.0).clip(true))
                .column(Column::initial(100.0))
                .column(Column::initial(30.0))
                .column(Column::initial(30.0))
                .column(Column::initial(85.0))
                .column(Column::remainder().at_least(150.0));
            if std::mem::take(&mut self.revision.desplazar) {
                tabla = tabla.scroll_to_row(self.revision.seleccion, None);
            }
            tabla
                .header(22.0, |mut h| {
                    for t in ["Hoja", "Fila", "Cambio", "Nombre", "Residencia", "Orden", "Q", "V", "Revisión (W)", "Antes → Después"] {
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
                        let situacion = situacion_orden(&self.revision.indice, f);
                        let color = match situacion {
                            "Orden vigente" => p.red,
                            "" => p.text,
                            _ => p.amber,
                        };
                        let diff = self.revision.indice.get(&destino(f)).map_or_else(String::new, |x| x.resumen_cambio.clone());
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
                            diff,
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
            if !f.regla_alerta.is_empty() {
                ui.label(RichText::new(format!("Regla color: {}", f.regla_alerta)).color(p.muted));
            }
            let alertas: Vec<_> = c.alertas.iter().filter(|a| a.destino == Some(destino(f))).collect();
            if !alertas.is_empty() {
                ui.add_space(6.0);
                ui.strong("Alertas");
                for a in alertas {
                    ui.label(RichText::new(format!("• {}", a.mensaje)).color(p.amber));
                }
            }
            if let Some(extractos) = c.extractos_evidencia.get(&destino(f)) {
                if !extractos.is_empty() {
                    ui.add_space(6.0);
                    ui.strong("Evidencia textual acreditada");
                    for ex in extractos {
                        ui.label(RichText::new(format!("«{ex}»")).color(p.muted));
                    }
                }
            }
            let gestion_fila: Vec<_> = c.gestion.iter().filter(|g| g.destino == destino(f)).collect();
            let senales_fila = c.senales_bitacora.get(&destino(f));
            if !gestion_fila.is_empty() || senales_fila.is_some_and(|s| !s.is_empty()) {
                ui.add_space(6.0);
                ui.strong("Gestión y señales");
                for g in gestion_fila {
                    let col = if g.prioridad == 1 { p.red } else { p.amber };
                    ui.label(RichText::new(format!("• [{}] {}", g.categoria, g.detalle)).color(col));
                }
                if let Some(senales) = senales_fila {
                    for s in senales.iter().take(4) {
                        ui.label(RichText::new(format!("• {} ({}) · {}", s.etiqueta, s.fecha.format("%d-%m-%Y"), s.extracto)).color(p.muted));
                    }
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
        // Acciones rápidas 1-clic sobre Q, V y N para la fila seleccionada.
        let mut ajuste_accion: Option<(String, String, Option<Valor>)> = None;
        if let Some(f) = elegida.map(|i| &c.filas[i]) {
            let id_aj = corrida::id_ajuste_fila(f);
            ui.separator();
            ui.strong("Acciones rápidas (1 clic)");
            ui.horizontal(|ui| {
                ui.label("Motivo:");
                ui.add(egui::TextEdit::singleline(&mut self.revision.motivo_ajuste).hint_text("Opcional (ej. revisado en causa)").desired_width(220.0));
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("Q:");
                if ui.button("Confirmar Q=SI").clicked() {
                    ajuste_accion = Some((id_aj.clone(), "Q".into(), Some(Valor::Texto("SI".into()))));
                }
                if ui.button("Cambiar Q=NO").clicked() {
                    ajuste_accion = Some((id_aj.clone(), "Q".into(), Some(Valor::Texto("NO".into()))));
                }
                if self.operador.ajustes.contains_key(&(id_aj.clone(), "Q".into())) && ui.button("Quitar Q").clicked() {
                    ajuste_accion = Some((id_aj.clone(), "Q".into(), None));
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("V:");
                if ui.button("Confirmar V=SI").clicked() {
                    ajuste_accion = Some((id_aj.clone(), "V".into(), Some(Valor::Texto("SI".into()))));
                }
                if ui.button("Cambiar V=NO").clicked() {
                    ajuste_accion = Some((id_aj.clone(), "V".into(), Some(Valor::Texto("NO".into()))));
                }
                if self.operador.ajustes.contains_key(&(id_aj.clone(), "V".into())) && ui.button("Quitar V").clicked() {
                    ajuste_accion = Some((id_aj.clone(), "V".into(), None));
                }
            });
            ui.horizontal_wrapped(|ui| {
                ui.label("N:");
                if ui.button("Confirmar CAUTELAR").clicked() {
                    ajuste_accion = Some((id_aj.clone(), "N".into(), Some(Valor::Texto("CAUTELAR".into()))));
                }
                if ui.button("Confirmar DEFINITIVA").clicked() {
                    ajuste_accion = Some((id_aj.clone(), "N".into(), Some(Valor::Texto("DEFINITIVA".into()))));
                }
                if self.operador.ajustes.contains_key(&(id_aj.clone(), "N".into())) && ui.button("Quitar N").clicked() {
                    ajuste_accion = Some((id_aj.clone(), "N".into(), None));
                }
            });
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
        let mut nueva_equivalencia: Option<(String, String)> = None;
        let generales: Vec<_> = c.alertas.iter().filter(|a| a.destino.is_none()).collect();
        if !generales.is_empty() {
            ui.separator();
            ui.heading("Alertas generales");
            let residencias_catalogo = self.insumos.as_ref().map(|ins| {
                let cat = Catalogo::nuevo_con_equivalencias(
                    c.catalogo.as_ref().map(|(a, _)| a),
                    &ins.base,
                    &c.equivalencias,
                );
                cat.nombres_residencias()
            }).unwrap_or_default();
            for (idx_al, a) in generales.iter().enumerate() {
                ui.label(RichText::new(format!("• {}", a.mensaje)).color(p.amber));
                if a.codigo == "RESIDENCIA_SIN_EQUIVALENCIA" && !residencias_catalogo.is_empty() {
                    if let Some(variante) = extraer_entre_comillas(&a.mensaje) {
                        let elegida_eq = self.revision.equivalencia_elegida.entry(variante.clone()).or_default();
                        ui.horizontal(|ui| {
                            egui::ComboBox::from_id_salt(("eq_res", idx_al, &variante))
                                .selected_text(if elegida_eq.is_empty() { "Elegir residencia…" } else { elegida_eq.as_str() })
                                .show_ui(ui, |ui| {
                                    for nombre_res in &residencias_catalogo {
                                        ui.selectable_value(elegida_eq, nombre_res.clone(), nombre_res);
                                    }
                                });
                            if ui.add_enabled(!elegida_eq.is_empty(), egui::Button::new("Guardar equivalencia")).clicked() {
                                nueva_equivalencia = Some((variante.clone(), elegida_eq.clone()));
                            }
                        });
                    }
                }
            }
        }
        if !self.operador.vinculos.is_empty()
            || !self.operador.unicos.is_empty()
            || !self.operador.ajustes.is_empty()
            || !self.operador.equivalencias_sesion.is_empty()
        {
            ui.separator();
            if ui.button("Deshacer mis confirmaciones").clicked() {
                self.operador.vinculos.clear();
                self.operador.unicos.clear();
                self.operador.ajustes.clear();
                self.operador.equivalencias_sesion.clear();
                self.evaluar();
                return;
            }
        }
        if let Some((id_aj, campo, val_opt)) = ajuste_accion {
            match val_opt {
                Some(v) => {
                    self.operador.ajustes.insert((id_aj, campo), (v, self.revision.motivo_ajuste.trim().to_owned()));
                }
                None => {
                    self.operador.ajustes.remove(&(id_aj, campo));
                }
            }
            self.evaluar();
            self.paso = Paso::Revisar;
            return;
        }
        if let Some((variante, equivalente)) = nueva_equivalencia {
            self.operador.equivalencias_sesion.push((variante.clone(), equivalente.clone()));
            if let Some(carpeta) = self.insumos.as_ref().and_then(|i| i.base.ruta.parent()) {
                if let Err(e) = crate::entrada::control::guardar_equivalencia_archivo(carpeta, &variante, &equivalente) {
                    self.error = Some(e);
                } else {
                    self.aviso = Some(format!("Equivalencia guardada: «{variante}» → «{equivalente}»."));
                }
            }
            self.evaluar();
            self.paso = Paso::Revisar;
            return;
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
