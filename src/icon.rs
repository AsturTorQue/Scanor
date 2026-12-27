//! Icono de la aplicación (dibujado en código) e integración con el escritorio.

/// Icono RGBA cuadrado: impresora blanca sobre un cuadrado redondeado azul.
pub fn rgba(size: u32) -> Vec<u8> {
    let s = size as f32;
    let mut px = vec![0u8; (size * size * 4) as usize];
    // cobertura con suavizado (4x4 muestras por píxel)
    let inside_round = |x: f32, y: f32, x0: f32, y0: f32, x1: f32, y1: f32, r: f32| -> bool {
        if x < x0 || x > x1 || y < y0 || y > y1 {
            return false;
        }
        let cx = x.clamp(x0 + r, x1 - r);
        let cy = y.clamp(y0 + r, y1 - r);
        (x - cx).powi(2) + (y - cy).powi(2) <= r * r
    };
    // (color, rectángulo relativo, radio relativo)
    let shapes: [([u8; 3], [f32; 4], f32); 5] = [
        ([59, 130, 246], [0.04, 0.04, 0.96, 0.96], 0.22),  // fondo
        ([200, 220, 255], [0.32, 0.20, 0.68, 0.40], 0.03), // bandeja de papel
        ([255, 255, 255], [0.18, 0.36, 0.82, 0.72], 0.07), // cuerpo
        ([59, 130, 246], [0.26, 0.46, 0.44, 0.54], 0.02),  // piloto
        ([255, 255, 255], [0.30, 0.66, 0.70, 0.84], 0.03), // hoja que sale
    ];
    for y in 0..size {
        for x in 0..size {
            let mut acc = [0f32; 4];
            for sy in 0..4 {
                for sx in 0..4 {
                    let fx = (x as f32 + (sx as f32 + 0.5) / 4.0) / s;
                    let fy = (y as f32 + (sy as f32 + 0.5) / 4.0) / s;
                    let mut col: Option<[u8; 3]> = None;
                    for (c, r, rad) in shapes.iter() {
                        if inside_round(fx, fy, r[0], r[1], r[2], r[3], *rad) {
                            col = Some(*c);
                        }
                    }
                    if let Some(c) = col {
                        acc[0] += c[0] as f32;
                        acc[1] += c[1] as f32;
                        acc[2] += c[2] as f32;
                        acc[3] += 1.0;
                    }
                }
            }
            let i = ((y * size + x) * 4) as usize;
            if acc[3] > 0.0 {
                px[i] = (acc[0] / acc[3]) as u8;
                px[i + 1] = (acc[1] / acc[3]) as u8;
                px[i + 2] = (acc[2] / acc[3]) as u8;
                px[i + 3] = (acc[3] / 16.0 * 255.0) as u8;
            }
        }
    }
    px
}

pub fn icon_data() -> eframe::egui::IconData {
    eframe::egui::IconData { rgba: rgba(256), width: 256, height: 256 }
}

/// En Linux (sobre todo Wayland) el icono de la ventana sale del archivo .desktop
/// cuyo nombre coincide con el identificador de la aplicación. Se crea o actualiza
/// en la carpeta del usuario para que el escritorio muestre el icono de Scanor.
#[cfg(all(unix, not(target_os = "macos")))]
pub fn install_desktop_entry() {
    let Some(data) = dirs::data_dir() else { return };
    let Ok(exe) = std::env::current_exe() else { return };
    let icon_dir = data.join("icons/hicolor/256x256/apps");
    let icon_path = icon_dir.join("scanor.png");
    if !icon_path.exists() {
        let _ = std::fs::create_dir_all(&icon_dir);
        if let Some(img) = image::RgbaImage::from_raw(256, 256, rgba(256)) {
            let _ = img.save(&icon_path);
        }
    }
    let app_dir = data.join("applications");
    let desktop = app_dir.join("scanor.desktop");
    let exec = exe.display().to_string().replace('\\', "\\\\").replace('"', "\\\"");
    let content = format!(
        "[Desktop Entry]\nType=Application\nName=Scanor\nComment=Impresoras y escáneres\nExec=\"{exec}\"\nIcon={}\nTerminal=false\nCategories=Graphics;Scanning;Office;\nStartupWMClass=scanor\n",
        icon_path.display()
    );
    if std::fs::read_to_string(&desktop).ok().as_deref() != Some(content.as_str()) {
        let _ = std::fs::create_dir_all(&app_dir);
        let _ = std::fs::write(&desktop, content);
    }
}

#[cfg(not(all(unix, not(target_os = "macos"))))]
pub fn install_desktop_entry() {}
