//! Pantalla «Escanear»: opciones, mesa de páginas y vista previa.

use crate::app::{App, ScanPage};
use crate::i18n::tr;
use crate::picker::Purpose;
use crate::store::{self, ColorMode, OutFormat, Source};
use crate::theme::{accent, on_accent};
use crate::ui::{BAD, OK, WARN};
use crate::{imaging, pdf, system};
use eframe::egui::{self, RichText, Vec2};

const CARD_W: f32 = 136.0;

/// Bloque con título pequeño en mayúsculas y contenido.
fn section<R>(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let fill = ui.visuals().faint_bg_color;
    let stroke = ui.visuals().widgets.noninteractive.bg_stroke.color;
    egui::Frame::default()
        .fill(fill)
        .corner_radius(10.0)
        .inner_margin(egui::Margin::symmetric(12, 10))
        .stroke(egui::Stroke::new(1.0, stroke))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(RichText::new(title.to_uppercase()).size(11.5).strong().color(ui.visuals().weak_text_color()));
            ui.add_space(4.0);
            add(ui)
        })
        .inner
}

/// Fila «etiqueta — control» con la etiqueta en una columna fija.
fn row(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal(|ui| {
        fixed_label(ui, 82.0, RichText::new(label));
        add(ui);
    });
}

/// Etiqueta alineada a la izquierda con ancho fijo (para que los controles queden en columna).
fn fixed_label(ui: &mut egui::Ui, w: f32, text: RichText) {
    ui.allocate_ui_with_layout(Vec2::new(w, 24.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
        ui.set_min_width(w);
        ui.add(egui::Label::new(text).truncate());
    });
}

/// Grupo de herramientas con un rótulo a la izquierda.
fn tool_group(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    ui.horizontal_top(|ui| {
        fixed_label(ui, 66.0, RichText::new(label).small().weak());
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
            add(ui);
        });
    });
}

impl App {
    pub fn view_scan(&mut self, ui: &mut egui::Ui) {
        egui::SidePanel::left("scan_opts")
            .default_width(380.0)
            .width_range(320.0..=600.0)
            .resizable(true)
            .frame(egui::Frame::default().inner_margin(egui::Margin { left: 0, right: 16, top: 0, bottom: 0 }))
            .show_inside(ui, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    // deja sitio a la barra de desplazamiento para que no tape los controles
                    ui.set_max_width(ui.available_width() - 12.0);
                    ui.spacing_mut().item_spacing.y = 8.0;
                    self.scan_options(ui);
                    ui.add_space(12.0);
                });
            });
        if let Some(i) = self.selected_page.filter(|&i| i < self.pages.len()) {
            egui::SidePanel::right("scan_preview")
                .default_width(330.0)
                .width_range(280.0..=720.0)
                .frame(egui::Frame::default().inner_margin(egui::Margin { left: 16, right: 0, top: 0, bottom: 0 }))
                .show_inside(ui, |ui| self.scan_preview(ui, i));
        }
        egui::CentralPanel::default().frame(egui::Frame::default()).show_inside(ui, |ui| self.scan_table(ui));
    }

    fn scan_options(&mut self, ui: &mut egui::Ui) {
        ui.label(RichText::new(tr("Escanear")).size(24.0).strong());
        ui.add_space(2.0);

        // ---- dispositivo y perfil
        let devs = self.scan_devices();
        let cur_label = self
            .scan_dev
            .as_ref()
            .and_then(|d| devs.iter().find(|x| &x.0 == d))
            .map(|x| x.1.clone())
            .unwrap_or_else(|| if devs.is_empty() { tr("Ninguno encontrado").into() } else { tr("Elegir…").into() });
        section(ui, tr("Dispositivo"), |ui| {
            ui.horizontal(|ui| {
                let w = ui.available_width() - 40.0;
                egui::ComboBox::from_id_salt("scandev").wrap_mode(egui::TextWrapMode::Truncate).width(w).height(400.0).selected_text(cur_label.clone()).show_ui(ui, |ui| {
                    for (d, l) in &devs {
                        let sel = self.scan_dev.as_ref() == Some(d);
                        if ui.selectable_label(sel, l).clicked() {
                            self.scan_dev = Some(d.clone());
                        }
                    }
                }).response.on_hover_text(cur_label);
                if ui.button("⟳").on_hover_text(tr("Buscar escáneres")).clicked() {
                    self.refresh_scanners();
                    self.refresh_network();
                }
            });
            if self.scanners_loading {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.weak(tr("Buscando escáneres locales…"));
                });
            }
            if devs.is_empty() && !self.scanners_loading {
                ui.label(RichText::new(tr("Configura la IP de la impresora (Inicio o Ajustes) para escanear por red sin controladores.")).color(WARN).small());
            }
            ui.add_space(2.0);
            let names: Vec<String> = self.settings.profiles.iter().map(|p| crate::i18n::tr_dyn(&p.name)).collect();
            row(ui, tr("Perfil"), |ui| {
                egui::ComboBox::from_id_salt("profile").wrap_mode(egui::TextWrapMode::Truncate).width(ui.available_width() - 6.0).selected_text(crate::i18n::tr_dyn(&self.cur.name)).show_ui(ui, |ui| {
                    for (i, n) in names.iter().enumerate() {
                        if ui.selectable_label(i == self.profile_idx, n).clicked() {
                            self.select_profile(i);
                        }
                    }
                });
            });
        });

        // ---- calidad
        section(ui, tr("Ajustes de escaneo"), |ui| {
            let w = ui.available_width() - 92.0;
            let dpis: Vec<u32> = self
                .escl_caps
                .as_ref()
                .map(|c| c.resolutions.clone())
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| vec![100, 150, 200, 300, 600, 1200]);
            row(ui, tr("Resolución"), |ui| {
                egui::ComboBox::from_id_salt("dpi").wrap_mode(egui::TextWrapMode::Truncate).width(w).selected_text(tf!("{} ppp", self.cur.dpi)).show_ui(ui, |ui| {
                    for d in dpis {
                        ui.selectable_value(&mut self.cur.dpi, d, tf!("{} ppp", d));
                    }
                });
            });
            row(ui, tr("Color"), |ui| {
                egui::ComboBox::from_id_salt("color").wrap_mode(egui::TextWrapMode::Truncate).width(w).selected_text(self.cur.color.label()).show_ui(ui, |ui| {
                    for c in ColorMode::ALL {
                        ui.selectable_value(&mut self.cur.color, c, c.label());
                    }
                });
            });
            row(ui, tr("Origen"), |ui| {
                egui::ComboBox::from_id_salt("src").wrap_mode(egui::TextWrapMode::Truncate).width(w).selected_text(self.cur.source.label()).show_ui(ui, |ui| {
                    for s in Source::ALL {
                        ui.selectable_value(&mut self.cur.source, s, s.label());
                    }
                });
            });
            row(ui, tr("Tamaño"), |ui| {
                egui::ComboBox::from_id_salt("area").wrap_mode(egui::TextWrapMode::Truncate).width(w).selected_text(tr_area(&self.cur.area)).show_ui(ui, |ui| {
                    for a in store::AREAS {
                        ui.selectable_value(&mut self.cur.area, a.to_string(), tr_area(a));
                    }
                });
            });
        });

        // ---- procesado
        section(ui, tr("Retoque automático"), |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            ui.checkbox(&mut self.cur.auto_levels, tr("Mejorar contraste automáticamente"));
            ui.checkbox(&mut self.cur.auto_crop, tr("Recortar bordes automáticamente"));
            ui.checkbox(&mut self.cur.remove_blank, tr("Quitar páginas en blanco"));
            ui.checkbox(&mut self.cur.split_on_blank, tr("Separar documentos en cada hoja en blanco"));
            ui.checkbox(&mut self.cur.save_immediately, tr("Guardar al terminar de escanear"));
            ui.add(egui::Label::new(RichText::new(tr("La imagen original se conserva: puedes volver a ella en cualquier momento.")).small().weak()).wrap());
        });

        // ---- botón principal
        if let Some(f) = &self.duplex_front {
            let n = f.len();
            section(ui, tr("Doble cara manual"), |ui| {
                ui.label(RichText::new(tf!("{} anverso(s) listos", n)).strong());
                ui.label(tr("Da la vuelta al taco de hojas (sin cambiar el orden) y escanea los reversos."));
            });
        }
        let label = if self.duplex_front.is_some() { tr("📠  Escanear reversos") } else { tr("📠  Escanear") };
        let b = egui::Button::new(RichText::new(label).size(16.0).strong().color(on_accent()))
            .fill(accent())
            .corner_radius(8.0)
            .min_size(Vec2::new(ui.available_width(), 44.0));
        if ui.add_enabled(!self.scanning, b).on_hover_text(tr("Atajo: F5")).clicked() {
            self.start_scan(false);
        }
        if self.duplex_front.is_some() && ui.button(tr("Cancelar doble cara")).clicked() {
            self.duplex_front = None;
        }
        if self.scanning {
            let secs = (ui.input(|i| i.time) - self.scan_started) as u32;
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(tf!("Escaneando… {} pág. · {} s", self.scan_progress, secs));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.button(tr("Cancelar")).clicked() {
                        self.cancel_scan();
                    }
                });
            });
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(500));
        }
        if !self.scan_error.is_empty() {
            ui.label(RichText::new(&self.scan_error).color(BAD));
        }

        // ---- salida
        section(ui, tr("Salida"), |ui| {
            let w = ui.available_width() - 92.0;
            row(ui, tr("Formato"), |ui| {
                egui::ComboBox::from_id_salt("fmt").wrap_mode(egui::TextWrapMode::Truncate).width(w).selected_text(self.cur.format.short()).show_ui(ui, |ui| {
                    for f in OutFormat::ALL {
                        ui.selectable_value(&mut self.cur.format, f, f.label());
                    }
                });
            });
            let is_pdf = matches!(self.cur.format, OutFormat::PdfMulti | OutFormat::PdfPorPagina);
            if is_pdf {
                let fit_label = |f: pdf::PageFit| match f {
                    pdf::PageFit::A4 => "A4".to_string(),
                    pdf::PageFit::A5 => "A5".to_string(),
                    pdf::PageFit::Letter => tr("Carta").to_string(),
                    pdf::PageFit::Legal => tr("Oficio").to_string(),
                    pdf::PageFit::Natural => tr("Del tamaño de la imagen").to_string(),
                };
                row(ui, tr("Hoja PDF"), |ui| {
                    egui::ComboBox::from_id_salt("fit").wrap_mode(egui::TextWrapMode::Truncate).width(w).selected_text(fit_label(self.cur.fit)).show_ui(ui, |ui| {
                        for f in [pdf::PageFit::A4, pdf::PageFit::Letter, pdf::PageFit::A5, pdf::PageFit::Legal, pdf::PageFit::Natural] {
                            ui.selectable_value(&mut self.cur.fit, f, fit_label(f));
                        }
                    });
                });
                if self.cur.fit != pdf::PageFit::Natural {
                    row(ui, tr("Orientación"), |ui| {
                        ui.selectable_value(&mut self.cur.pdf_orient, pdf::Orient::Auto, tr("Auto"));
                        ui.selectable_value(&mut self.cur.pdf_orient, pdf::Orient::Vertical, tr("Vertical"));
                        ui.selectable_value(&mut self.cur.pdf_orient, pdf::Orient::Horizontal, tr("Horizontal"));
                    });
                }
                row(ui, tr("Margen"), |ui| {
                    ui.add(egui::Slider::new(&mut self.cur.pdf_margin, 0.0..=25.0).suffix(" mm").step_by(1.0));
                });
                if self.cur.fit != pdf::PageFit::Natural {
                    ui.checkbox(&mut self.cur.pdf_fill, tr("Ampliar la imagen para llenar la hoja"));
                }
            }
            row(ui, tr("Color"), |ui| {
                egui::ComboBox::from_id_salt("tone").wrap_mode(egui::TextWrapMode::Truncate).width(w).selected_text(self.cur.out_tone.label()).show_ui(ui, |ui| {
                    for t in store::OutTone::ALL {
                        ui.selectable_value(&mut self.cur.out_tone, t, t.label());
                    }
                });
            });
            row(ui, tr("Resolución"), |ui| {
                let lbl = |d: u32| if d == 0 { tr("Como se escaneó").to_string() } else { tf!("{} ppp", d) };
                egui::ComboBox::from_id_salt("outdpi").wrap_mode(egui::TextWrapMode::Truncate).width(w).selected_text(lbl(self.cur.out_dpi)).show_ui(ui, |ui| {
                    for d in [0u32, 72, 150, 200, 300] {
                        ui.selectable_value(&mut self.cur.out_dpi, d, lbl(d));
                    }
                });
            });
            if self.cur.format != OutFormat::Png && self.cur.format != OutFormat::Tiff {
                row(ui, tr("Archivo"), |ui| {
                    for s in store::OutSize::ALL {
                        ui.selectable_value(&mut self.cur.out_size, s, s.label());
                    }
                });
            }
            row(ui, tr("Carpeta"), |ui| {
                ui.add(egui::TextEdit::singleline(&mut self.cur.subfolder).desired_width(w));
            });
            row(ui, tr("Nombre"), |ui| {
                ui.add(egui::TextEdit::singleline(&mut self.save_name).hint_text(self.settings.name_pattern.clone()).desired_width(w));
            });
            let pattern = if self.save_name.trim().is_empty() { self.settings.name_pattern.clone() } else { self.save_name.clone() };
            ui.add(egui::Label::new(RichText::new(tf!("Se guardará como: {}", store::apply_pattern(&pattern, &self.cur.name, 1))).small().weak()).wrap());
            row(ui, tr("Al terminar"), |ui| {
                egui::ComboBox::from_id_salt("after").wrap_mode(egui::TextWrapMode::Truncate).width(w).selected_text(self.cur.after_save.label()).show_ui(ui, |ui| {
                    for a in store::AfterSave::ALL {
                        ui.selectable_value(&mut self.cur.after_save, a, a.label());
                    }
                });
            });
            ui.checkbox(&mut self.cur.print_after_save, tr("Mandar también a imprimir lo guardado"));
            ui.add_space(2.0);
            ui.horizontal(|ui| {
                let half = (ui.available_width() - 8.0) / 2.0;
                let can = !self.pages.is_empty() && !self.saving;
                if ui
                    .add_enabled(can, egui::Button::new(RichText::new(tr("💾 Guardar")).strong()).min_size(Vec2::new(half, 32.0)))
                    .on_hover_text(tr("Atajo: Ctrl+S"))
                    .clicked()
                {
                    self.save_pages();
                }
                if ui.add_enabled(!self.pages.is_empty(), egui::Button::new(tr("🖶 Imprimir")).min_size(Vec2::new(half, 32.0))).clicked() {
                    let all: Vec<usize> = (0..self.pages.len()).collect();
                    self.send_pages_to_print(&all, false);
                }
            });
            if self.saving {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.weak(tr("Guardando…"));
                });
            }
            if let Some(first) = self.last_saved.first().cloned() {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("✔").color(OK));
                    let name = first.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    ui.add(egui::Label::new(RichText::new(name).small()).truncate());
                });
                ui.horizontal(|ui| {
                    if ui.small_button(tr("Abrir archivo")).clicked() {
                        system::open_path(&first.display().to_string());
                    }
                    if ui.small_button(tr("Abrir carpeta")).clicked() {
                        if let Some(d) = first.parent() {
                            system::open_path(&d.display().to_string());
                        }
                    }
                });
            }
        });
        if ui.small_button(tr("Guardar estos ajustes en el perfil")).clicked() {
            if let Some(p) = self.settings.profiles.get_mut(self.profile_idx) {
                let name = p.name.clone();
                *p = self.cur.clone();
                p.name = name;
                self.save_settings();
                self.toast(tr("Perfil actualizado"), true);
            }
        }
    }

    fn interleave(&mut self) {
        let n = self.pages.len();
        if n < 2 {
            return;
        }
        let half = n.div_ceil(2);
        let mut back: Vec<ScanPage> = self.pages.drain(half..).collect();
        back.reverse();
        let front: Vec<ScanPage> = self.pages.drain(..).collect();
        let mut b = back.into_iter();
        for f in front {
            self.pages.push(f);
            if let Some(x) = b.next() {
                self.pages.push(x);
            }
        }
        self.pages.extend(b);
    }

    fn scan_table(&mut self, ui: &mut egui::Ui) {
        // ---- cabecera
        ui.horizontal(|ui| {
            ui.label(RichText::new(tr("Mesa de escaneo")).size(20.0).strong());
            ui.label(RichText::new(tf!("{} pág.", self.pages.len())).weak());
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button(tr("➕ Importar imágenes")).clicked() {
                let d = self.settings.output_dir.clone();
                self.picker.show_for(Purpose::ImportImages, &d);
            }
            if ui.add_enabled(!self.pages.is_empty(), egui::Button::new(tr("🗑 Vaciar"))).clicked() {
                self.pages.clear();
                self.selected_page = None;
            }
        });
        ui.add_space(4.0);
        if !self.pages.is_empty() {
            let modified = self.pages.iter().filter(|p| p.is_modified()).count();
            section(ui, tr("Aplicar a todas las páginas"), |ui| {
                ui.spacing_mut().item_spacing.y = 4.0;
                tool_group(ui, tr("Girar"), |ui| {
                    if ui.small_button("⟲ 90°").clicked() {
                        self.edit_all(|i| imaging::rotate(i, 3));
                    }
                    if ui.small_button("⟳ 90°").clicked() {
                        self.edit_all(|i| imaging::rotate(i, 1));
                    }
                    if ui.small_button(tr("Recortar bordes")).clicked() {
                        self.edit_all(imaging::auto_crop);
                    }
                });
                tool_group(ui, tr("Mejorar"), |ui| {
                    if ui.small_button(tr("Contraste")).clicked() {
                        self.edit_all(imaging::auto_levels);
                    }
                    if ui.small_button(tr("Nitidez")).clicked() {
                        self.edit_all(imaging::sharpen);
                    }
                    if ui.small_button(tr("Grises")).clicked() {
                        self.edit_all(imaging::grayscale);
                    }
                    if ui.small_button(tr("B/N")).clicked() {
                        self.edit_all(imaging::black_white);
                    }
                });
                tool_group(ui, tr("Orden"), |ui| {
                    if ui.small_button(tr("Quitar en blanco")).clicked() {
                        self.remove_blank_now();
                    }
                    if ui.small_button(tr("Invertir orden")).clicked() {
                        self.pages.reverse();
                    }
                    if ui
                        .small_button(tr("Intercalar (doble cara)"))
                        .on_hover_text(tr("Convierte 1,2,3 anversos + 3,2,1 reversos en 1,1',2,2',3,3'"))
                        .clicked()
                    {
                        self.interleave();
                    }
                });
                tool_group(ui, tr("Original"), |ui| {
                    let b = egui::Button::new(tr("↺ Volver todas al original")).small();
                    if ui.add_enabled(modified > 0, b).on_hover_text(tr("Deshace todos los retoques y deja las páginas como salieron del escáner")).clicked() {
                        self.restore_all();
                    }
                    if modified > 0 {
                        ui.label(RichText::new(tf!("{} retocada(s)", modified)).small().color(WARN));
                    }
                });
            });
            ui.add_space(6.0);
        } else {
            ui.separator();
        }
        if self.pages.is_empty() {
            ui.add_space(40.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("📠").size(48.0));
                ui.label(RichText::new(tr("Aún no hay páginas")).size(18.0).strong());
                ui.label(RichText::new(tr("Pon el documento en el cristal o en el alimentador y pulsa «Escanear».\nTambién puedes arrastrar imágenes aquí.")).weak());
                ui.add_space(10.0);
                if ui.button(tr("Probar con páginas de ejemplo")).clicked() {
                    self.add_sample_pages();
                }
            });
            return;
        }
        let ctx = ui.ctx().clone();
        let thr = self.settings.blank_threshold;
        let mut action: Option<(&str, usize, usize)> = None;
        let selected_page = self.selected_page;
        let stroke_col = ui.visuals().widgets.noninteractive.bg_stroke.color;
        let fill = ui.visuals().faint_bg_color;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let gap = 12.0;
            let cell = CARD_W + 20.0;
            let cols = ((ui.available_width() + gap) / (cell + gap)).floor().max(1.0) as usize;
            let n = self.pages.len();
            for row_start in (0..n).step_by(cols) {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing = Vec2::new(gap, gap);
                    for i in row_start..(row_start + cols).min(n) {
                        let p = &mut self.pages[i];
                        if p.thumb.is_none() {
                            let t = p.img.thumbnail(240, 240).to_rgba8();
                            let ci = egui::ColorImage::from_rgba_unmultiplied([t.width() as usize, t.height() as usize], t.as_raw());
                            p.thumb = Some(ctx.load_texture(format!("thumb{}", p.id), ci, egui::TextureOptions::LINEAR));
                        }
                        let tex = p.thumb.clone().unwrap();
                        let selected = selected_page == Some(i);
                        let ink = p.ink;
                        let modified = p.is_modified();
                        egui::Frame::default()
                            .fill(fill)
                            .corner_radius(8.0)
                            .inner_margin(egui::Margin::same(9))
                            .stroke(egui::Stroke::new(if selected { 2.5 } else { 1.0 }, if selected { accent() } else { stroke_col }))
                            .show(ui, |ui| {
                                ui.set_width(CARD_W);
                                ui.vertical(|ui| {
                                    ui.spacing_mut().item_spacing.y = 5.0;
                                    // imagen centrada en un hueco fijo para que todas las tarjetas midan igual
                                    let (slot, _) = ui.allocate_exact_size(Vec2::new(CARD_W, 176.0), egui::Sense::hover());
                                    let sz = tex.size_vec2();
                                    let s = (CARD_W / sz.x).min(176.0 / sz.y);
                                    let img_rect = egui::Rect::from_center_size(slot.center(), sz * s);
                                    let ir = ui.scope_builder(egui::UiBuilder::new().max_rect(img_rect), |ui| {
                                        ui.dnd_drag_source(egui::Id::new(("page", i)), i, |ui| {
                                            ui.add(egui::Image::new(egui::load::SizedTexture::new(tex.id(), sz * s)).sense(egui::Sense::click()))
                                        })
                                    });
                                    let drag = ir.inner;
                                    if drag.inner.clicked() || drag.response.clicked() {
                                        action = Some(("select", i, 0));
                                    }
                                    if let Some(from) = drag.response.dnd_release_payload::<usize>() {
                                        action = Some(("move", *from, i));
                                    }
                                    if drag.response.dnd_hover_payload::<usize>().is_some() {
                                        ui.painter().rect_stroke(slot, 4.0, egui::Stroke::new(2.0, accent()), egui::StrokeKind::Outside);
                                    }
                                    if modified {
                                        ui.painter().circle_filled(img_rect.left_top() + Vec2::new(9.0, 9.0), 5.0, WARN);
                                    }
                                    ui.horizontal(|ui| {
                                        ui.label(RichText::new(tf!("Pág. {}", i + 1)).strong());
                                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                            if ink < thr {
                                                ui.label(RichText::new(tr("En blanco")).small().color(WARN));
                                            } else if modified {
                                                ui.label(RichText::new(tr("Retocada")).small().color(WARN));
                                            } else {
                                                ui.label(RichText::new(tf!("Tinta: {} %", format!("{ink:.1}"))).small().weak());
                                            }
                                        });
                                    });
                                    ui.horizontal(|ui| {
                                        ui.spacing_mut().item_spacing.x = 3.0;
                                        ui.spacing_mut().button_padding = Vec2::new(5.0, 2.0);
                                        if ui.small_button("◀").on_hover_text(tr("Mover antes")).clicked() && i > 0 {
                                            action = Some(("move", i, i - 1));
                                        }
                                        if ui.small_button("▶").on_hover_text(tr("Mover después")).clicked() {
                                            action = Some(("move", i, i + 1));
                                        }
                                        if ui.small_button("⟲").on_hover_text(tr("Girar a la izquierda")).clicked() {
                                            action = Some(("rotl", i, 0));
                                        }
                                        if ui.small_button("⟳").on_hover_text(tr("Girar a la derecha")).clicked() {
                                            action = Some(("rotr", i, 0));
                                        }
                                        if ui.small_button("⎘").on_hover_text(tr("Duplicar")).clicked() {
                                            action = Some(("dup", i, 0));
                                        }
                                        if ui.small_button("🗑").on_hover_text(tr("Eliminar")).clicked() {
                                            action = Some(("del", i, 0));
                                        }
                                    });
                                });
                            });
                    }
                });
                ui.add_space(gap);
            }
        });
        if let Some((a, i, j)) = action {
            match a {
                "select" => self.selected_page = Some(i),
                "move" => {
                    if j < self.pages.len() && i != j {
                        let p = self.pages.remove(i);
                        self.pages.insert(j, p);
                        self.selected_page = Some(j);
                    }
                }
                "rotl" => self.edit_page(i, |m| imaging::rotate(m, 3)),
                "rotr" => self.edit_page(i, |m| imaging::rotate(m, 1)),
                "dup" => {
                    self.next_id += 1;
                    let src = &self.pages[i];
                    let np = ScanPage {
                        id: self.next_id,
                        img: src.img.clone(),
                        dpi: src.dpi,
                        ink: src.ink,
                        thumb: None,
                        original: src.original.clone(),
                        undo: Vec::new(),
                        differs: src.differs,
                    };
                    self.pages.insert(i + 1, np);
                }
                "del" => {
                    self.pages.remove(i);
                    self.selected_page = if self.pages.is_empty() { None } else { Some(i.min(self.pages.len() - 1)) };
                }
                _ => {}
            }
        }
    }

    fn scan_preview(&mut self, ui: &mut egui::Ui, i: usize) {
        let ctx = ui.ctx().clone();
        let id = self.pages[i].id;
        if self.preview_tex.as_ref().map(|(k, _)| *k) != Some(id) {
            let t = self.pages[i].img.thumbnail(2400, 2400).to_rgba8();
            let ci = egui::ColorImage::from_rgba_unmultiplied([t.width() as usize, t.height() as usize], t.as_raw());
            self.preview_tex = Some((id, ctx.load_texture("preview", ci, egui::TextureOptions::LINEAR)));
        }
        let tex = self.preview_tex.as_ref().unwrap().1.clone();
        let (w, h) = (self.pages[i].img.width(), self.pages[i].img.height());
        let dpi = self.pages[i].dpi;
        let can_undo = !self.pages[i].undo.is_empty();
        let modified = self.pages[i].is_modified();

        ui.horizontal(|ui| {
            ui.label(RichText::new(tf!("Página {}", i + 1)).size(20.0).strong());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("✖").on_hover_text(tr("Cerrar vista previa")).clicked() {
                    self.selected_page = None;
                }
            });
        });
        ui.weak(tf!(
            "{} × {} px · {} × {} mm · {} ppp",
            w,
            h,
            format!("{:.0}", w as f32 / dpi * 25.4),
            format!("{:.0}", h as f32 / dpi * 25.4),
            dpi as u32
        ));
        ui.add_space(4.0);

        // ---- deshacer / original
        ui.horizontal(|ui| {
            let half = (ui.available_width() - 8.0) / 2.0;
            if ui.add_enabled(can_undo, egui::Button::new(tr("⟲ Deshacer")).min_size(Vec2::new(half, 30.0))).clicked() {
                self.undo_page(i);
            }
            let col = if modified { WARN } else { ui.visuals().weak_text_color() };
            let b = egui::Button::new(RichText::new(tr("↺ Volver al original")).color(col)).min_size(Vec2::new(half, 30.0));
            if ui.add_enabled(modified, b).on_hover_text(tr("Deja la página tal como salió del escáner")).clicked() {
                self.restore_page(i);
            }
        });
        ui.add_space(4.0);

        section(ui, tr("Retoques de esta página"), |ui| {
            ui.spacing_mut().item_spacing.y = 4.0;
            tool_group(ui, tr("Girar"), |ui| {
                if ui.small_button("⟲ 90°").clicked() {
                    self.edit_page(i, |m| imaging::rotate(m, 3));
                }
                if ui.small_button("⟳ 90°").clicked() {
                    self.edit_page(i, |m| imaging::rotate(m, 1));
                }
                if ui.small_button("180°").clicked() {
                    self.edit_page(i, |m| imaging::rotate(m, 2));
                }
                if ui.small_button(tr("Espejo")).clicked() {
                    self.edit_page(i, imaging::mirror);
                }
            });
            tool_group(ui, tr("Mejorar"), |ui| {
                if ui.small_button(tr("Recortar")).clicked() {
                    self.edit_page(i, imaging::auto_crop);
                }
                if ui.small_button(tr("Contraste")).clicked() {
                    self.edit_page(i, imaging::auto_levels);
                }
                if ui.small_button(tr("Nitidez")).on_hover_text(tr("Realza el texto borroso")).clicked() {
                    self.edit_page(i, imaging::sharpen);
                }
            });
            tool_group(ui, tr("Color"), |ui| {
                if ui.small_button(tr("Grises")).clicked() {
                    self.edit_page(i, imaging::grayscale);
                }
                if ui.small_button(tr("B/N")).clicked() {
                    self.edit_page(i, imaging::black_white);
                }
                if ui.small_button(tr("Invertir")).on_hover_text(tr("Negativo: útil para escanear negativos o pizarras")).clicked() {
                    self.edit_page(i, imaging::invert);
                }
            });
            ui.add_space(2.0);
            egui::Grid::new("adj").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
                ui.label(RichText::new(tr("Brillo")).small().weak());
                ui.add(egui::Slider::new(&mut self.brightness, -80..=80));
                ui.end_row();
                ui.label(RichText::new(tr("Contraste")).small().weak());
                ui.add(egui::Slider::new(&mut self.contrast, -50.0..=80.0).fixed_decimals(0));
                ui.end_row();
            });
            let pending = self.brightness != 0 || self.contrast != 0.0;
            if ui.add_enabled(pending, egui::Button::new(tr("Aplicar brillo y contraste"))).clicked() {
                let (b, c) = (self.brightness, self.contrast);
                self.edit_page(i, move |m| imaging::adjust(m, b, c));
                self.brightness = 0;
                self.contrast = 0.0;
            }
        });
        ui.add_space(4.0);
        ui.horizontal_wrapped(|ui| {
            if ui
                .add_enabled(i + 1 < self.pages.len(), egui::Button::new(tr("2 en 1 hoja")))
                .on_hover_text(tr("Une esta página y la siguiente en una sola hoja A4 (ideal para DNI o tarjetas por ambas caras)"))
                .clicked()
            {
                self.two_on_one(i);
            }
            if ui.button(tr("💾 Guardar solo esta")).clicked() {
                self.save_indices(vec![i]);
            }
            if ui.button(tr("🖶 Imprimir solo esta")).clicked() {
                self.send_pages_to_print(&[i], false);
            }
        });
        ui.add_space(6.0);
        // ---- imagen ajustada al espacio disponible
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            let sz = tex.size_vec2();
            let avail = ui.available_size();
            let s = (avail.x / sz.x).min(avail.y.max(200.0) / sz.y).min(1.0);
            ui.vertical_centered(|ui| {
                ui.add(egui::Image::new(egui::load::SizedTexture::new(tex.id(), sz * s)));
            });
        });
    }
}

fn tr_area(a: &str) -> String {
    match a {
        "A4" => "A4".into(),
        other => crate::i18n::tr_dyn(other),
    }
}
