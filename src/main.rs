#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[macro_use]
mod i18n;
mod app;
mod escl;
mod http;
mod icon;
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
    /// Se marca al dibujar el primer fotograma (el motor gráfico funciona).
    started: std::sync::Arc<std::sync::atomic::AtomicBool>,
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
        self.started.store(true, std::sync::atomic::Ordering::SeqCst);
        self.app.pump();
        if self.app.demo {
            // capturas sin datos personales: sin trabajos ni archivos reales
            self.app.jobs.clear();
            self.app.files.clear();
        }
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

    // --exportar-icono <archivo.png>: guarda el icono de la aplicación
    if let Some(p) = args.iter().position(|a| a == "--exportar-icono").and_then(|i| args.get(i + 1)) {
        if let Some(img) = image::RgbaImage::from_raw(256, 256, icon::rgba(256)) {
            let _ = img.save(p);
        }
        return Ok(());
    }
    if shot.is_none() {
        icon::install_desktop_entry();
    }

    // Motor de dibujo: se prueba en orden y, si uno no arranca, se relanza el
    // programa con el siguiente (una ventana nativa solo se puede crear una vez por proceso).
    let arg_val = |k: &str| args.iter().position(|a| a == k).and_then(|i| args.get(i + 1)).cloned();
    let order = render::order();
    let tried: Vec<String> = arg_val("--probados").map(|s| s.split(',').filter(|x| !x.is_empty()).map(String::from).collect()).unwrap_or_default();
    let current = arg_val("--render")
        .or_else(|| if tried.is_empty() { render::saved() } else { None })
        .filter(|r| order.contains(&r.as_str()))
        .unwrap_or_else(|| order.iter().find(|r| !tried.iter().any(|t| t == *r)).unwrap_or(&order[0]).to_string());

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("Scanor")
        .with_app_id("scanor")
        .with_icon(std::sync::Arc::new(icon::icon_data()))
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
    let mut options = eframe::NativeOptions { viewport, run_and_return: true, ..Default::default() };
    #[cfg(target_os = "macos")]
    if shot.is_some() {
        options.event_loop_builder = Some(Box::new(|b| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            b.with_activate_ignoring_other_apps(false);
        }));
    }
    render::configure(&mut options, &current);
    let started = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let started2 = started.clone();
    let is_shot = shot.is_some();
    let args2 = args.clone();
    let current2 = current.clone();
    if std::env::var("SCANOR_DEBUG").is_ok() { eprintln!("render={current}"); }
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || {
        eframe::run_native(
        "Scanor",
        options,
        Box::new(move |cc| {

            if !is_shot {
                render::save(&current2);
            }
            let args = args2;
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
            // Solo para capturas del README: --anonimo (sin rutas ni datos personales)
            if args.iter().any(|a| a == "--anonimo") {
                app.demo = true;
                app.settings.output_dir = PathBuf::from("~/Documentos/Escaneos");
                app.files_dir = app.settings.output_dir.clone();
                app.jobs.clear();
                app.files.clear();
            }
            ui::setup_fonts(&cc.egui_ctx);
            crate::i18n::set_lang(&app.settings.lang);
            ui::apply_theme(&cc.egui_ctx, &app.settings.theme, app.settings.ui_scale);
            Ok(Box::new(Shell { app, shot, frames: 0, requested: false, started: started2 }))
        }),
        )
    }));

    if std::env::var("SCANOR_DEBUG").is_ok() { eprintln!("started={} ok={}", started.load(std::sync::atomic::Ordering::SeqCst), matches!(result, Ok(Ok(())))); }
    let error = match result {
        Ok(Ok(())) if started.load(std::sync::atomic::Ordering::SeqCst) => return Ok(()),
        // algunos motores terminan sin error pero sin haber abierto la ventana
        Ok(Ok(())) => "la ventana no llegó a abrirse".to_string(),
        Ok(Err(e)) => e.to_string(),
        Err(p) => p
            .downcast_ref::<String>()
            .cloned()
            .or_else(|| p.downcast_ref::<&str>().map(|s| s.to_string()))
            .unwrap_or_else(|| "error desconocido".into()),
    };
    // Si la ventana ya funcionaba, no es un problema del motor de dibujo.
    if started.load(std::sync::atomic::Ordering::SeqCst) {
        render::log(&format!("Error durante la ejecución con {current}: {error}"));
        return Ok(());
    }
    render::log(&format!("No arrancó con {current}: {error}"));
    render::forget();
    let mut tried = tried;
    tried.push(current.clone());
    if let Some(next) = order.iter().find(|r| !tried.iter().any(|t| t == *r)) {
        // relanzar con el siguiente motor
        let mut rest: Vec<String> = Vec::new();
        let mut it = args.iter().skip(1);
        while let Some(a) = it.next() {
            if a == "--render" || a == "--probados" {
                it.next();
                continue;
            }
            rest.push(a.clone());
        }
        if let Ok(exe) = std::env::current_exe() {
            let status = std::process::Command::new(exe)
                .args(&rest)
                .arg("--render")
                .arg(next)
                .arg("--probados")
                .arg(tried.join(","))
                .status();
            if let Ok(s) = status {
                std::process::exit(s.code().unwrap_or(0));
            }
        }
    }
    render::fatal(&format!(
        "Scanor no ha podido abrir la ventana con ningún motor gráfico ({}).\n\nÚltimo error: {error}\n\nActualiza el controlador de la tarjeta gráfica e inténtalo de nuevo.",
        tried.join(", ")
    ));
    Ok(())
}

/// Elección del motor de dibujo con alternativas.
mod render {
    use eframe::{egui_wgpu, wgpu};

    /// Orden de prueba. En Windows: DirectX/Vulkan, OpenGL y, por último, por software.
    pub fn order() -> Vec<&'static str> {
        if cfg!(windows) {
            vec!["wgpu", "glow", "software"]
        } else {
            vec!["glow", "wgpu", "software"]
        }
    }

    pub fn configure(o: &mut eframe::NativeOptions, which: &str) {
        match which {
            "glow" => {
                o.renderer = eframe::Renderer::Glow;
                o.hardware_acceleration = eframe::HardwareAcceleration::Preferred;
            }
            "software" => {
                o.renderer = eframe::Renderer::Wgpu;
                o.wgpu_options.wgpu_setup = egui_wgpu::WgpuSetup::CreateNew(egui_wgpu::WgpuSetupCreateNew {
                    native_adapter_selector: Some(std::sync::Arc::new(|adapters: &[wgpu::Adapter], _s| {
                        adapters
                            .iter()
                            .find(|a| a.get_info().device_type == wgpu::DeviceType::Cpu)
                            .or_else(|| adapters.first())
                            .cloned()
                            .ok_or_else(|| "no hay adaptador por software".to_string())
                    })),
                    ..Default::default()
                });
            }
            _ => {
                o.renderer = eframe::Renderer::Wgpu;
            }
        }
    }

    fn file() -> std::path::PathBuf {
        crate::store::config_dir().join("motor_grafico.txt")
    }

    pub fn saved() -> Option<String> {
        std::fs::read_to_string(file()).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
    }

    pub fn save(which: &str) {
        if saved().as_deref() != Some(which) {
            let _ = std::fs::create_dir_all(crate::store::config_dir());
            let _ = std::fs::write(file(), which);
        }
    }

    pub fn forget() {
        let _ = std::fs::write(file(), "");
    }

    pub fn log(msg: &str) {
        eprintln!("{msg}");
        let _ = std::fs::create_dir_all(crate::store::config_dir());
        let p = crate::store::config_dir().join("registro_grafico.txt");
        let line = format!("{} {msg}\n", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"));
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(p) {
            let _ = f.write_all(line.as_bytes());
        }
    }

    /// Muestra el error al usuario (en Windows no hay consola).
    pub fn fatal(msg: &str) {
        log(msg);
        #[cfg(windows)]
        {
            #[link(name = "user32")]
            extern "system" {
                fn MessageBoxW(h: *mut std::ffi::c_void, text: *const u16, caption: *const u16, kind: u32) -> i32;
            }
            let w = |s: &str| s.encode_utf16().chain(std::iter::once(0)).collect::<Vec<u16>>();
            let (t, c) = (w(msg), w("Scanor"));
            unsafe {
                MessageBoxW(std::ptr::null_mut(), t.as_ptr(), c.as_ptr(), 0x10);
            }
        }
    }
}
