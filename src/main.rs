#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[macro_use]
mod i18n;
mod app;
mod escl;
mod http;
mod imaging;
mod ipp;
mod pdf;
mod picker;
mod store;
mod system;
mod theme;
mod ui;
mod view_more;
mod view_print;
mod view_scan;

use eframe::egui;
use std::path::PathBuf;

struct Shell {
    app: app::App,
    shot: Option<PathBuf>,
    frames: u32,
    requested: bool,
}

impl Shell {
    /// Atajos: F5 escanear · Ctrl+S guardar · Ctrl+P imprimir la cola · Ctrl+O añadir archivos · Esc cancelar escaneo
    fn shortcuts(&mut self, ctx: &egui::Context) {
        use egui::{Key, Modifiers};
        let (f5, save, print, open, esc) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::NONE, Key::F5),
                i.consume_key(Modifiers::COMMAND, Key::S),
                i.consume_key(Modifiers::COMMAND, Key::P),
                i.consume_key(Modifiers::COMMAND, Key::O),
                i.key_pressed(Key::Escape),
            )
        });
        let a = &mut self.app;
        if f5 {
            a.page = app::Page::Escanear;
            a.start_scan(false);
        }
        if save {
            a.save_pages();
        }
        if print {
            a.page = app::Page::Imprimir;
            a.start_printing();
        }
        if open {
            a.page = app::Page::Imprimir;
            let d = a.settings.output_dir.clone();
            a.picker.show_for(picker::Purpose::AddToPrint, &d);
        }
        if esc && a.scanning {
            a.cancel_scan();
        }
    }
}

impl eframe::App for Shell {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.app.pump();
        let dropped: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().filter_map(|f| f.path.clone()).collect());
        self.app.handle_dropped(dropped);
        self.shortcuts(ctx);
        self.app.draw(ctx);

        if let Some(path) = self.shot.clone() {
            self.frames += 1;
            ctx.request_repaint();
            if self.frames >= 120 && !self.requested {
                self.requested = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(egui::UserData::default()));
            }
            let img = ctx.input(|i| {
                i.raw.events.iter().find_map(|e| match e {
                    egui::Event::Screenshot { image, .. } => Some(image.clone()),
                    _ => None,
                })
            });
            if let Some(img) = img {
                let [w, h] = img.size;
                let mut buf = Vec::with_capacity(w * h * 4);
                for p in &img.pixels {
                    buf.extend_from_slice(&p.to_array());
                }
                if let Some(dir) = path.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                match image::RgbaImage::from_raw(w as u32, h as u32, buf) {
                    Some(im) => {
                        if let Err(e) = im.save(&path) {
                            eprintln!("No se pudo guardar la captura: {e}");
                        }
                    }
                    None => eprintln!("Captura inválida"),
                }
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }
}

fn main() -> eframe::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let shot = args
        .iter()
        .position(|a| a == "--screenshot")
        .and_then(|i| args.get(i + 1))
        .map(PathBuf::from);

    // Diagnóstico en consola (solo lectura): --diagnostico [host]
    if let Some(i) = args.iter().position(|a| a == "--diagnostico") {
        let host = args.get(i + 1).cloned().or_else(system::detect_network_host).unwrap_or_default();
        println!("Sistema: {} · host: {host}", system::os_name());
        println!("Colas: {:?}", system::list_printers());
        match ipp::query_printer(&host) {
            Ok(p) => println!(
                "IPP OK: {} · {} · {:?} · consumibles: {:?} · formatos: {:?}",
                p.model,
                p.state,
                p.state_reasons,
                p.markers.iter().map(|m| (m.name.clone(), m.level)).collect::<Vec<_>>(),
                p.formats
            ),
            Err(e) => println!("IPP error: {e}"),
        }
        match escl::capabilities(&host) {
            Ok(c) => println!("eSCL OK: {} · {:?} · {:?} · {:?} · estado: {:?}", c.model, c.sources, c.resolutions, c.color_modes, escl::status(&host)),
            Err(e) => println!("eSCL error: {e}"),
        }
        return Ok(());
    }

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Scanor")
        .with_inner_size([1280.0, 800.0])
        .with_min_inner_size([900.0, 600.0])
        .with_drag_and_drop(true);
    if shot.is_some() {
        viewport = viewport.with_active(false);
        #[cfg(windows)]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }
    #[allow(unused_mut)]
    let mut options = eframe::NativeOptions { viewport, run_and_return: false, ..Default::default() };
    #[cfg(target_os = "macos")]
    if shot.is_some() {
        options.event_loop_builder = Some(Box::new(|b| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            b.with_activate_ignoring_other_apps(false);
        }));
    }
    eframe::run_native(
        "Scanor",
        options,
        Box::new(move |cc| {
            let mut app = app::App::new(&cc.egui_ctx, shot.is_some());
            // Solo para revisar pantallas: --pagina escanear|imprimir|... [--ejemplo]
            if let Some(p) = args.iter().position(|a| a == "--pagina").and_then(|i| args.get(i + 1)) {
                app.page = match p.as_str() {
                    "escanear" => app::Page::Escanear,
                    "imprimir" => app::Page::Imprimir,
                    "trabajos" => app::Page::Trabajos,
                    "archivos" => app::Page::Archivos,
                    "historial" => app::Page::Historial,
                    "mantenimiento" => app::Page::Mantenimiento,
                    "ajustes" => app::Page::Ajustes,
                    _ => app::Page::Inicio,
                };
            }
            if args.iter().any(|a| a == "--ejemplo") {
                app.add_sample_pages();
                let dir = store::temp_dir().join("ejemplo");
                let imgs: Vec<_> = (0..3).map(imaging::sample_page).collect();
                let pages: Vec<pdf::PdfPage> = imgs.iter().map(|i| pdf::PdfPage { image: i, dpi: 100.0, gray: true }).collect();
                let a = dir.join("informe_ejemplo.pdf");
                let b = dir.join("foto_ejemplo.jpg");
                if pdf::write_pdf(&a, &pages, pdf::PageFit::A4, 85, "Ejemplo").is_ok() && imgs[1].to_rgb8().save(&b).is_ok() {
                    app.add_to_queue(vec![a, b]);
                }
            }
            // Solo para revisar: --idioma en|pt|fr  --tema claro|noche|...
            if let Some(l) = args.iter().position(|a| a == "--idioma").and_then(|i| args.get(i + 1)) {
                app.settings.lang = l.clone();
            }
            if let Some(t) = args.iter().position(|a| a == "--tema").and_then(|i| args.get(i + 1)) {
                app.settings.theme = t.clone();
            }
            ui::setup_fonts(&cc.egui_ctx);
            crate::i18n::set_lang(&app.settings.lang);
            ui::apply_theme(&cc.egui_ctx, &app.settings.theme, app.settings.ui_scale);
            Ok(Box::new(Shell { app, shot, frames: 0, requested: false }))
        }),
    )
}
