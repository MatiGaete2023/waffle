//! Informe de Residencia CSMP (prototipo para pruebas de usuario). Todo el proceso es local.
//!
//! Uso sin argumentos: abre la aplicación.
//! `--demo <carpeta>`: corre el caso ficticio completo y publica la entrega allí (requiere Excel).
//! `--capturas <carpeta>`: guarda una imagen de cada paso con los datos ficticios.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use informe_residencia::corrida::{self, Operador};
use informe_residencia::salida::{self, Opciones};
use informe_residencia::ui::{App, Paso};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

fn demo(destino: &Path) -> Result<String, String> {
    let fuentes = informe_residencia::demo::preparar(&informe_residencia::demo::carpeta_temporal())?;
    let insumos = corrida::cargar(&fuentes)?;
    let corte = chrono::NaiveDate::from_ymd_opt(2026, 10, 31).ok_or("fecha")?;
    let c = corrida::evaluar(&insumos, corte, &Operador::default())?;
    let e = salida::exportar(&insumos, &c, Some(corte), destino, &Opciones::default())?;
    Ok(format!("Operativo: {}\nControl: {}\n{}", e.operativo.display(), e.control.display(), e.detalle))
}

/// Recorre los tres pasos y guarda una imagen de cada uno.
struct Capturas {
    app: App,
    destino: PathBuf,
    cuadro: u32,
    paso: usize,
    pedido: bool,
}

const VISTAS: [&str; 3] = ["1_importar", "2_revisar", "3_exportar"];

impl eframe::App for Capturas {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.app.mostrar(ctx);
        ctx.request_repaint();
        if self.app.ocupado() {
            return;
        }
        let imagen = ctx.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(imagen) = imagen {
            let datos: Vec<u8> = imagen.pixels.iter().flat_map(|p| p.to_array()).collect();
            let ruta = self.destino.join(format!("{}.png", VISTAS[self.paso]));
            if let Err(e) = image::save_buffer(&ruta, &datos, imagen.size[0] as u32, imagen.size[1] as u32, image::ColorType::Rgba8) {
                eprintln!("No se pudo guardar {}: {e}", ruta.display());
            }
            self.paso += 1;
            self.cuadro = 0;
            self.pedido = false;
            match self.paso {
                1 => self.app.confirmar_y_calcular(),
                2 => self.app.ir(Paso::Exportar),
                _ => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            }
            return;
        }
        self.cuadro += 1;
        // Unos cuadros para que la composición se estabilice.
        if self.cuadro > 20 && !self.pedido && self.paso < VISTAS.len() {
            self.pedido = true;
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
        }
    }
}

fn ventana(capturas: Option<PathBuf>) -> Result<(), String> {
    let opciones = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Informe de Residencia CSMP")
            .with_inner_size([1400.0, 880.0])
            .with_min_inner_size([900.0, 600.0]),
        ..Default::default()
    };
    let resultado = eframe::run_native(
        "informe_residencia",
        opciones,
        Box::new(move |cc| match capturas {
            None => Ok(Box::new(App::default()) as Box<dyn eframe::App>),
            Some(destino) => {
                let mut app = App::default();
                let fuentes = informe_residencia::demo::preparar(&informe_residencia::demo::carpeta_temporal())?;
                app.usar_fuentes(fuentes);
                app.cargar(&cc.egui_ctx);
                Ok(Box::new(Capturas { app, destino, cuadro: 0, paso: 0, pedido: false }))
            }
        }),
    );
    resultado.map_err(|e| e.to_string())
}

fn main() -> ExitCode {
    let argumentos: Vec<String> = std::env::args().skip(1).collect();
    let resultado = match argumentos.as_slice() {
        [] => ventana(None),
        [modo, carpeta] if modo == "--demo" => demo(Path::new(carpeta)).map(|s| println!("{s}")),
        [modo, carpeta] if modo == "--capturas" => std::fs::create_dir_all(carpeta)
            .map_err(|e| e.to_string())
            .and_then(|()| ventana(Some(PathBuf::from(carpeta)))),
        _ => Err("Uso: informe_residencia [--demo <carpeta> | --capturas <carpeta>]".into()),
    };
    match resultado {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
