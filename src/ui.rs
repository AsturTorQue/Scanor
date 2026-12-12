//! Estilo, barra lateral, Inicio y avisos.

use crate::app::{App, Page};
use crate::picker::Purpose;
use crate::system;
use eframe::egui::{self, Color32, RichText, Vec2};
use std::path::Path;

pub use crate::theme::accent;
pub const OK: Color32 = Color32::from_rgb(52, 180, 120);
pub const WARN: Color32 = Color32::from_rgb(235, 160, 50);
pub const BAD: Color32 = Color32::from_rgb(230, 85, 80);

pub fn is_image(p: &Path) -> bool {
    matches!(
        p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref(),
        Some("jpg" | "jpeg" | "png" | "tif" | "tiff" | "bmp")
    )
}

pub fn file_icon(p: &Path) -> &'static str {
    match p.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
        Some("pdf") => "📕",
        Some("jpg" | "jpeg" | "png" | "tif" | "tiff" | "bmp") => "🖼",
        Some("txt") => "📝",
        _ => "📄",
    }
}

/// Añade fuentes del sistema como respaldo para que ningún carácter salga como un cuadrado
/// (nombres de impresoras, mensajes del sistema, símbolos…).
pub fn setup_fonts(ctx: &egui::Context) {
    let candidates: &[&str] = &[
        // Linux
        "/usr/share/fonts/google-noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
        "/usr/share/fonts/google-noto/NotoSansSymbols2-Regular.ttf",
        "/usr/share/fonts/truetype/noto/NotoSansSymbols2-Regular.ttf",
        "/usr/share/fonts/noto/NotoSansSymbols2-Regular.ttf",
        // Windows
        "C:\\Windows\\Fonts\\segoeui.ttf",
        "C:\\Windows\\Fonts\\seguisym.ttf",
        // macOS
        "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
        "/Library/Fonts/Arial Unicode.ttf",
        "/System/Library/Fonts/Apple Symbols.ttf",
    ];
    let mut defs = egui::FontDefinitions::default();
    let mut n = 0;
    for path in candidates {
        if let Ok(data) = std::fs::read(path) {
            let name = format!("sistema{n}");
            n += 1;
            defs.font_data.insert(name.clone(), std::sync::Arc::new(egui::FontData::from_owned(data)));
            for fam in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                defs.families.entry(fam).or_default().push(name.clone());
            }
        }
    }
    if n > 0 {
        ctx.set_fonts(defs);
    }
}

pub fn apply_theme(ctx: &egui::Context, theme_id: &str, scale: f32) {
    crate::theme::apply(ctx, theme_id, scale);
}

pub fn card<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let fill = ui.visuals().faint_bg_color;
    egui::Frame::default()
        .fill(fill)
        .corner_radius(10.0)
        .inner_margin(14.0)
        .stroke(egui::Stroke::new(1.0, ui.visuals().widgets.noninteractive.bg_stroke.color))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner
}

pub fn title(ui: &mut egui::Ui, t: &str) {
    ui.label(RichText::new(t).size(15.0).strong());
}

pub fn header(ui: &mut egui::Ui, t: &str, sub: &str) {
    ui.label(RichText::new(t).size(24.0).strong());
    if !sub.is_empty() {
        ui.label(RichText::new(sub).weak());
    }
    ui.add_space(8.0);
}

/// Botón-tarjeta de tamaño fijo: icono a la izquierda, título y subtítulo alineados.
pub fn tile(ui: &mut egui::Ui, icon: &str, text: &str, sub: &str, w: f32, accent: Color32) -> bool {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w, 62.0), egui::Sense::click());
    let v = ui.visuals();
    // fondo teñido con el color de la acción para distinguir cada botón
    let base = v.panel_fill;
    let mix = |a: Color32, b: Color32, t: f32| {
        let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
        Color32::from_rgb(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()))
    };
    let (t, stroke_w) = if resp.is_pointer_button_down_on() {
        (0.30, 2.0)
    } else if resp.hovered() {
        (0.20, 2.0)
    } else {
        (0.11, 1.2)
    };
    let bg = mix(base, accent, t);
    let text_col = v.text_color();
    let weak = v.weak_text_color();
    let p = ui.painter().with_clip_rect(rect);
    p.rect_filled(rect, 10.0, bg);
    p.rect_stroke(rect, 10.0, egui::Stroke::new(stroke_w, accent.gamma_multiply(if resp.hovered() { 1.0 } else { 0.55 })), egui::StrokeKind::Inside);
    p.rect_filled(egui::Rect::from_min_size(rect.min, Vec2::new(4.0, rect.height())), egui::CornerRadius { nw: 10, sw: 10, ne: 0, se: 0 }, accent);
    let c = egui::pos2(rect.left() + 28.0, rect.center().y);
    p.circle_filled(c, 17.0, accent);
    p.text(c, egui::Align2::CENTER_CENTER, icon, egui::FontId::proportional(17.0), Color32::WHITE);
    let x = rect.left() + 54.0;
    p.text(egui::pos2(x, rect.center().y - 9.0), egui::Align2::LEFT_CENTER, text, egui::FontId::proportional(14.5), text_col);
    p.text(egui::pos2(x, rect.center().y + 11.0), egui::Align2::LEFT_CENTER, sub, egui::FontId::proportional(12.0), weak);
    resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

pub fn level_bar(ui: &mut egui::Ui, name: &str, level: i32) {
    ui.horizontal(|ui| {
        ui.add_sized([150.0, 18.0], egui::Label::new(name).truncate());
        let (txt, frac, col) = match level {
            l if l >= 0 => {
                let col = if l <= 10 { BAD } else if l <= 25 { WARN } else { OK };
                (format!("{l} %"), l as f32 / 100.0, col)
            }
            -3 => (crate::i18n::tr("Queda algo").to_string(), 0.5, OK),
            -2 => (crate::i18n::tr("Desconocido").to_string(), 0.0, Color32::GRAY),
            _ => (crate::i18n::tr("Sin dato").to_string(), 0.0, Color32::GRAY),
        };
        if frac <= 0.0 {
            let w = ui.available_width().min(260.0);
            let (r, _) = ui.allocate_exact_size(Vec2::new(w, 18.0), egui::Sense::hover());
            ui.painter().rect_filled(r, 9.0, ui.visuals().extreme_bg_color);
            ui.painter().text(r.left_center() + Vec2::new(10.0, 0.0), egui::Align2::LEFT_CENTER, txt, egui::FontId::proportional(13.0), Color32::GRAY);
        } else {
            ui.add(egui::ProgressBar::new(frac).fill(col).text(txt).desired_width(ui.available_width().min(260.0)));
        }
    });
}

/// Punto de color dibujado (no depende de la fuente) seguido de un texto.
pub fn dot_label(ui: &mut egui::Ui, text: &str, col: Color32) {
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::new(10.0, 16.0), egui::Sense::hover());
        ui.painter().circle_filled(r.center(), 4.5, col);
        if !text.is_empty() {
            ui.label(RichText::new(text).color(col));
        }
    });
}

pub fn translate_reason(r: &str) -> String {
    let base = r.trim_end_matches("-report").trim_end_matches("-warning").trim_end_matches("-error");
    let sev = if r.ends_with("-error") { " (error)" } else if r.ends_with("-warning") { " (aviso)" } else { "" };
    let t = match base {
        "none" => "Sin incidencias",
        "toner-low" | "marker-supply-low" => "Tóner bajo",
        "toner-empty" | "marker-supply-empty" => "Tóner agotado",
        "developer-low" | "opc-near-eol" => "Tambor cerca del fin de su vida",
        "developer-empty" | "opc-life-over" => "Cambiar tambor",
        "media-empty" | "media-needed" => "Sin papel",
        "media-low" => "Queda poco papel",
        "media-jam" => "Atasco de papel",
        "door-open" | "cover-open" => "Tapa abierta",
        "input-tray-missing" => "Falta la bandeja",
        "output-area-full" => "Bandeja de salida llena",
        "paused" => "En pausa",
        "offline" => "Sin conexión",
        "shutdown" => "Apagada",
        "sleep" | "power-saver" => "Modo ahorro",
        "other" => "Otra incidencia",
        x => x,
    };
    format!("{}{}", crate::i18n::tr_dyn(t), crate::i18n::tr_dyn(sev))
}

pub fn marker_name(n: &str) -> String {
    let l = n.to_lowercase();
    if l.contains("toner") || l.contains("tóner") {
        tf!("Tóner · {}", n)
    } else if l.contains("drum") {
        tf!("Tambor · {}", n)
    } else {
        n.to_string()
    }
}

pub fn short_formats(f: &[String]) -> String {
    if f.is_empty() {
        return crate::i18n::tr("Desconocido").to_string();
    }
    f.iter()
        .filter(|x| !x.contains("octet"))
        .map(|x| match x.as_str() {
            "application/pdf" => "PDF",
            "image/jpeg" => "JPEG",
            "image/png" => "PNG",
            "image/urf" => "URF",
            "image/pwg-raster" => "PWG",
            "application/postscript" => "PostScript",
            "application/vnd.hp-PCL" => "PCL",
            "text/plain" => "Texto",
            o => o,
        })
        .collect::<Vec<_>>()
        .join(", ")
}

impl App {
    pub fn draw(&mut self, ctx: &egui::Context) {
        let nav_fill = crate::theme::nav();
        egui::SidePanel::left("nav")
            .exact_width(212.0)
            .resizable(false)
            .frame(egui::Frame::default().fill(nav_fill).inner_margin(12.0))
            .show(ctx, |ui| self.nav(ui));

        egui::CentralPanel::default()
            .frame(egui::Frame::default().fill(ctx.style().visuals.panel_fill).inner_margin(18.0))
            .show(ctx, |ui| match self.page {
                Page::Inicio => self.view_home(ui),
                Page::Escanear => self.view_scan(ui),
                Page::Imprimir => self.view_print(ui),
                Page::Trabajos => self.view_jobs(ui),
                Page::Archivos => self.view_files(ui),
                Page::Historial => self.view_history(ui),
                Page::Mantenimiento => self.view_maint(ui),
                Page::Ajustes => self.view_settings(ui),
            });

        let out = self.settings.output_dir.clone();
        if let Some(r) = self.picker.ui(ctx, &out) {
            self.handle_pick(r);
        }
        self.draw_toasts(ctx);
    }

    fn nav(&mut self, ui: &mut egui::Ui) {
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::new(30.0, 30.0), egui::Sense::hover());
            let p = ui.painter();
            p.rect_filled(r, 8.0, accent());
            p.rect_filled(egui::Rect::from_center_size(r.center() + Vec2::new(0.0, 2.0), Vec2::new(18.0, 9.0)), 2.0, Color32::WHITE);
            p.rect_filled(egui::Rect::from_center_size(r.center() + Vec2::new(0.0, -5.0), Vec2::new(11.0, 6.0)), 1.0, Color32::from_rgb(200, 220, 255));
            ui.add_space(4.0);
            ui.label(RichText::new("Scanor").size(21.0).strong());
        });
        ui.add_space(14.0);
        let items = [
            (Page::Inicio, "🏠  Inicio"),
            (Page::Escanear, "📠  Escanear"),
            (Page::Imprimir, "🖶  Imprimir"),
            (Page::Trabajos, "📋  Trabajos"),
            (Page::Archivos, "📁  Archivos"),
            (Page::Historial, "🕘  Historial"),
            (Page::Mantenimiento, "🔧  Mantenimiento"),
            (Page::Ajustes, "⚙  Ajustes"),
        ];
        for (p, label) in items {
            let sel = self.page == p;
            let extra = match p {
                Page::Escanear if !self.pages.is_empty() => format!("  ({})", self.pages.len()),
                Page::Imprimir if !self.queue.is_empty() => format!("  ({})", self.queue.len()),
                Page::Trabajos if !self.jobs.is_empty() => format!("  ({})", self.jobs.len()),
                _ => String::new(),
            };
            let color = if sel { crate::theme::on_accent() } else { ui.visuals().text_color() };
            let b = egui::Button::new(RichText::new(format!("{}{}", crate::i18n::tr(label), extra)).size(14.0).color(color))
                .fill(if sel { accent() } else { Color32::TRANSPARENT })
                .min_size(Vec2::new(188.0, 34.0))
                .corner_radius(7.0);
            if ui.add(b).clicked() {
                self.page = p;
                if p == Page::Trabajos {
                    self.refresh_jobs();
                }
                if p == Page::Archivos {
                    self.refresh_files();
                }
            }
        }
        ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
            ui.add_space(4.0);
            ui.weak(tf!("Sistema: {}", system::os_name()));
            let (txt, col) = if let Some(i) = &self.ipp_info {
                (crate::i18n::tr_dyn(&i.state), if i.state == "Detenida" { BAD } else { OK })
            } else if self.ipp_loading {
                (crate::i18n::tr("Conectando…").to_string(), WARN)
            } else if self.settings.printer_host.is_empty() {
                (crate::i18n::tr("Sin configurar").to_string(), Color32::GRAY)
            } else {
                (crate::i18n::tr("Sin respuesta").to_string(), BAD)
            };
            crate::ui::dot_label(ui, &txt, col);
            ui.label(RichText::new(self.printer_title()).strong());
            ui.separator();
        });
    }

    // ------------------------------------------------------------------ INICIO

    fn view_home(&mut self, ui: &mut egui::Ui) {
        header(ui, crate::i18n::tr("Inicio"), crate::i18n::tr("Tu impresora multifunción de un vistazo: estado, consumibles y accesos rápidos."));
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let w = ui.available_width();
            let two = w > 760.0;
            let colw = if two { (w - 16.0) / 2.0 } else { w };
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(colw);
                    self.home_device(ui);
                });
                if two {
                    ui.vertical(|ui| {
                        ui.set_width(colw);
                        self.home_actions(ui);
                    });
                }
            });
            if !two {
                self.home_actions(ui);
            }
            ui.add_space(8.0);
            ui.horizontal_top(|ui| {
                ui.vertical(|ui| {
                    ui.set_width(colw);
                    self.home_stats(ui);
                });
                if two {
                    ui.vertical(|ui| {
                        ui.set_width(colw);
                        self.home_recent(ui);
                    });
                }
            });
            if !two {
                self.home_recent(ui);
            }
        });
    }

    pub fn host_row(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label(crate::i18n::tr("IP:"));
            ui.add(egui::TextEdit::singleline(&mut self.host_edit).hint_text("192.168.1.50").desired_width(130.0));
            if ui.button(crate::i18n::tr("Conectar")).clicked() {
                let h = self.host_edit.clone();
                self.set_host(&h);
            }
            let label = if self.discovering {
                format!("Buscando… {}%", self.discover_progress * 100 / 254)
            } else {
                crate::i18n::tr("🔍 Buscar en la red").to_string()
            };
            if ui.add_enabled(!self.discovering, egui::Button::new(label)).clicked() {
                self.discover();
            }
            if ui.button("⟳").on_hover_text(crate::i18n::tr("Actualizar estado")).clicked() {
                self.refresh_network();
                self.refresh_printers();
            }
        });
        for (h, model) in self.discovered.clone() {
            ui.horizontal(|ui| {
                ui.label(tf!("🖶 {model}  ·  {h}", model, h));
                if ui.small_button(crate::i18n::tr("Usar esta")).clicked() {
                    self.set_host(&h);
                    self.discovered.clear();
                }
            });
        }
    }

    fn home_device(&mut self, ui: &mut egui::Ui) {
        card(ui, |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::new(86.0, 70.0), egui::Sense::hover());
                let p = ui.painter();
                let body = ui.visuals().widgets.inactive.bg_fill.gamma_multiply(1.4);
                p.rect_filled(egui::Rect::from_min_size(r.min + Vec2::new(4.0, 22.0), Vec2::new(78.0, 44.0)), 6.0, body);
                p.rect_filled(egui::Rect::from_min_size(r.min + Vec2::new(8.0, 8.0), Vec2::new(70.0, 16.0)), 4.0, body.gamma_multiply(1.3));
                p.rect_filled(egui::Rect::from_min_size(r.min + Vec2::new(18.0, 54.0), Vec2::new(50.0, 6.0)), 1.0, Color32::WHITE);
                p.rect_filled(egui::Rect::from_min_size(r.min + Vec2::new(12.0, 30.0), Vec2::new(22.0, 10.0)), 2.0, accent());
                ui.vertical(|ui| {
                    ui.label(RichText::new(self.printer_title()).size(17.0).strong());
                    let host = self.settings.printer_host.clone();
                    if host.is_empty() {
                        ui.label(RichText::new(crate::i18n::tr("Indica la dirección IP de la impresora para ver estado, tóner y escanear por red.")).weak());
                    } else if let Some(i) = &self.ipp_info {
                        let col = if i.state == "Detenida" { BAD } else { OK };
                        dot_label(ui, &format!("{}   ·   {}", crate::i18n::tr_dyn(&i.state), host), col);
                        let reasons: Vec<String> = i.state_reasons.iter().filter(|r| *r != "none").map(|r| translate_reason(r)).collect();
                        if !reasons.is_empty() {
                            ui.label(RichText::new(format!("⚠ {}", reasons.join(", "))).color(WARN));
                        }
                    } else if self.ipp_loading {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(tf!("Conectando con {host}…", host));
                        });
                    } else {
                        dot_label(ui, &tf!("Sin respuesta en {host}", host), BAD);
                        if !self.ipp_err.is_empty() {
                            ui.label(RichText::new(&self.ipp_err).weak().small());
                        }
                    }
                    if !self.escl_status.is_empty() {
                        ui.label(RichText::new(tf!("Escáner: {}", self.escl_status)).weak());
                    }
                });
            });
            ui.add_space(6.0);
            if let Some(i) = self.ipp_info.clone() {
                if i.markers.is_empty() {
                    ui.weak(crate::i18n::tr("La impresora no informa niveles de consumibles."));
                }
                for m in &i.markers {
                    level_bar(ui, &marker_name(&m.name), m.level);
                }
            } else {
                level_bar(ui, crate::i18n::tr("Tóner"), -1);
                level_bar(ui, crate::i18n::tr("Tambor"), -1);
            }
            ui.add_space(6.0);
            self.host_row(ui);
        });
    }

    fn home_actions(&mut self, ui: &mut egui::Ui) {
        card(ui, |ui| {
            title(ui, crate::i18n::tr("Acciones rápidas"));
            ui.add_space(4.0);
            let profiles: Vec<(usize, String, String)> = self
                .settings
                .profiles
                .iter()
                .enumerate()
                .take(4)
                .map(|(i, p)| (i, crate::i18n::tr_dyn(&p.name), format!("{} ppp · {} · {}", p.dpi, p.color.label(), p.format.short())))
                .collect();
            let mut tiles: Vec<(String, String, String, Color32, u8, usize)> = profiles
                .into_iter()
                .map(|(i, name, sub)| ("📠".to_string(), name, sub, accent(), 0u8, i))
                .collect();
            tiles.push(("⎘".into(), crate::i18n::tr("Fotocopiar").into(), crate::i18n::tr("Escanea e imprime al momento").into(), OK, 1, 0));
            tiles.push(("🖶".into(), crate::i18n::tr("Imprimir archivos…").into(), crate::i18n::tr("PDF, imágenes y texto en orden").into(), Color32::from_rgb(160, 110, 230), 2, 0));
            let gap = 12.0;
            let w = ((ui.available_width() - gap) / 2.0).floor().max(140.0);
            for row in tiles.chunks(2) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = gap;
                    for (icon, name, sub, col, kind, i) in row {
                        if tile(ui, icon, name, sub, w, *col) {
                            match kind {
                                0 => {
                                    self.select_profile(*i);
                                    self.page = Page::Escanear;
                                    self.start_scan(false);
                                }
                                1 => self.start_scan(true),
                                _ => {
                                    self.page = Page::Imprimir;
                                    let d = self.settings.output_dir.clone();
                                    self.picker.show_for(Purpose::AddToPrint, &d);
                                }
                            }
                        }
                    }
                });
                ui.add_space(4.0);
            }
            if self.scanning {
                ui.horizontal(|ui| {
                    ui.spinner();
                    let secs = (ui.input(|i| i.time) - self.scan_started) as u32;
                    ui.label(tf!("Escaneando… {} página(s) recibidas · {secs} s", self.scan_progress, secs));
                    if ui.button(crate::i18n::tr("Cancelar")).clicked() {
                        self.cancel_scan();
                    }
                });
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
            }
        });
    }

    fn home_stats(&mut self, ui: &mut egui::Ui) {
        card(ui, |ui| {
            title(ui, crate::i18n::tr("Este mes"));
            let month = chrono::Local::now().format("%Y-%m").to_string();
            let count = |k: &str| self.history.iter().filter(|h| h.kind == k && h.ok && h.when.starts_with(&month)).count();
            let (s, p, g) = (count("Escaneo"), count("Impresión"), count("Guardado"));
            let errs = self.history.iter().filter(|h| !h.ok && h.when.starts_with(&month)).count();
            ui.horizontal(|ui| {
                for (n, l, c) in [
                    (s, "Escaneos", accent()),
                    (p, "Impresiones", OK),
                    (g, "Guardados", Color32::from_rgb(160, 110, 230)),
                    (errs, "Errores", BAD),
                ] {
                    ui.vertical(|ui| {
                        ui.label(RichText::new(n.to_string()).size(26.0).strong().color(c));
                        ui.weak(crate::i18n::tr(l));
                    });
                    ui.add_space(14.0);
                }
            });
            ui.add_space(4.0);
            ui.weak(tf!("Salidas en: {}", self.settings.output_dir.display()));
            ui.weak(tf!("Colas del sistema: {}   ·   Escáneres locales: {}", self.printers.len(), if self.scanners_loading { crate::i18n::tr("buscando…").to_string() } else { self.scanners.len().to_string() }));
        });
    }

    fn home_recent(&mut self, ui: &mut egui::Ui) {
        card(ui, |ui| {
            title(ui, crate::i18n::tr("Actividad reciente"));
            if self.history.is_empty() {
                ui.weak(crate::i18n::tr("Todavía no hay actividad. Escanea o imprime algo y aparecerá aquí."));
            }
            let recent: Vec<_> = self.history.iter().rev().take(6).cloned().collect();
            for h in recent {
                ui.horizontal(|ui| {
                    let icon = match h.kind.as_str() {
                        "Escaneo" => "📠",
                        "Impresión" => "🖶",
                        _ => "💾",
                    };
                    ui.label(RichText::new(if h.ok { "✔" } else { "✖" }).color(if h.ok { OK } else { BAD }));
                    ui.label(icon);
                    ui.add(egui::Label::new(&h.detail).truncate());
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.weak(&h.when);
                        if !h.path.is_empty() && ui.small_button(crate::i18n::tr("Abrir")).clicked() {
                            system::open_path(&h.path);
                        }
                    });
                });
            }
        });
    }

    // ------------------------------------------------------------------ AVISOS

    fn draw_toasts(&mut self, ctx: &egui::Context) {
        let now = ctx.input(|i| i.time);
        self.toasts.retain(|t| t.until > now);
        if self.toasts.is_empty() {
            return;
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(500));
        egui::Area::new(egui::Id::new("toasts"))
            .anchor(egui::Align2::RIGHT_BOTTOM, Vec2::new(-16.0, -16.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                for t in &self.toasts {
                    egui::Frame::default()
                        .fill(if t.ok { Color32::from_rgb(30, 90, 60) } else { Color32::from_rgb(120, 40, 40) })
                        .corner_radius(8.0)
                        .inner_margin(10.0)
                        .show(ui, |ui| {
                            ui.set_max_width(380.0);
                            ui.label(RichText::new(&t.text).color(Color32::WHITE));
                        });
                    ui.add_space(6.0);
                }
            });
    }
}
