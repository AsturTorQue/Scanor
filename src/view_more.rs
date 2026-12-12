//! Pantallas «Archivos», «Historial», «Mantenimiento» y «Ajustes».

use crate::app::{App, Page};
use crate::picker::Purpose;
use crate::store::{self, ColorMode, OutFormat, Source};
use crate::system;
use crate::ui::{apply_theme, card, file_icon, header, is_image, level_bar, marker_name, short_formats, title, translate_reason, BAD, OK, WARN};
use eframe::egui::{self, Color32, RichText, Vec2};
use std::path::{Path, PathBuf};

impl App {
    pub fn view_files(&mut self, ui: &mut egui::Ui) {
        header(ui, crate::i18n::tr("Archivos"), crate::i18n::tr("Tus escaneos y salidas. Ábrelos, renómbralos, imprímelos o vuelve a editarlos."));
        ui.horizontal_wrapped(|ui| {
            let root = self.settings.output_dir.clone();
            if ui.add_enabled(self.files_dir != root, egui::Button::new(crate::i18n::tr("⬆ Subir"))).clicked() {
                if let Some(p) = self.files_dir.parent() {
                    self.files_dir = p.to_path_buf();
                    self.refresh_files();
                }
            }
            if ui.button(crate::i18n::tr("🏠 Salidas")).clicked() {
                self.files_dir = root;
                self.refresh_files();
            }
            if ui.button(crate::i18n::tr("📂 Abrir carpeta")).clicked() {
                let _ = std::fs::create_dir_all(&self.files_dir);
                system::open_path(&self.files_dir.display().to_string());
            }
            if ui.button("⟳").clicked() {
                self.refresh_files();
            }
            let old = self.files_sort;
            let labels = ["Nombre", "Más recientes", "Tamaño", "Tipo"];
            egui::ComboBox::from_id_salt("fsort").selected_text(crate::i18n::tr(labels[self.files_sort as usize])).show_ui(ui, |ui| {
                for (i, l) in labels.iter().enumerate() {
                    ui.selectable_value(&mut self.files_sort, i as u8, crate::i18n::tr(l));
                }
            });
            if old != self.files_sort {
                self.sort_files();
            }
            ui.add(egui::TextEdit::singleline(&mut self.files_filter).hint_text(crate::i18n::tr("🔍 Buscar")).desired_width(150.0));
        });
        ui.label(RichText::new(self.files_dir.display().to_string()).weak().monospace());
        ui.separator();
        if !self.files_dir.exists() {
            ui.weak(crate::i18n::tr("La carpeta de salida aún no existe. Se creará al guardar el primer escaneo."));
            return;
        }
        if self.files.is_empty() {
            ui.weak(crate::i18n::tr("Carpeta vacía."));
        }
        let filter = self.files_filter.to_lowercase();
        let mut go: Option<PathBuf> = None;
        let mut to_print = Vec::new();
        let mut to_import = Vec::new();
        let mut refresh = false;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new("files").num_columns(4).striped(true).spacing([18.0, 6.0]).show(ui, |ui| {
                for h in ["Nombre", "Modificado", "Tamaño", "Acciones"] {
                    ui.label(RichText::new(crate::i18n::tr(h)).strong());
                }
                ui.end_row();
                for f in &self.files {
                    let name = f.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                    if !filter.is_empty() && !name.to_lowercase().contains(&filter) {
                        continue;
                    }
                    if f.is_dir {
                        if ui.link(tf!("📁  {name}", name)).clicked() {
                            go = Some(f.path.clone());
                        }
                    } else if ui
                        .add(egui::Label::new(tf!("{}  {name}", file_icon(&f.path), name)).sense(egui::Sense::click()))
                        .on_hover_text(crate::i18n::tr("Doble clic para abrir"))
                        .double_clicked()
                    {
                        system::open_path(&f.path.display().to_string());
                    }
                    let dt: chrono::DateTime<chrono::Local> = f.modified.into();
                    ui.weak(dt.format("%d/%m/%Y %H:%M").to_string());
                    ui.weak(if f.is_dir { String::new() } else { system::human_size(f.size) });
                    ui.horizontal(|ui| {
                        if !f.is_dir {
                            if ui.small_button(crate::i18n::tr("Abrir")).clicked() {
                                system::open_path(&f.path.display().to_string());
                            }
                            if ui.small_button("🖶").on_hover_text(crate::i18n::tr("Añadir a la cola de impresión")).clicked() {
                                to_print.push(f.path.clone());
                            }
                            if is_image(&f.path) && ui.small_button("✏").on_hover_text(crate::i18n::tr("Editar en la mesa de escaneo")).clicked() {
                                to_import.push(f.path.clone());
                            }
                        }
                        if ui.small_button(crate::i18n::tr("Renombrar")).clicked() {
                            self.rename = Some((f.path.clone(), name.clone()));
                        }
                        if ui.small_button("🗑").on_hover_text(crate::i18n::tr("Eliminar")).clicked() {
                            self.confirm_delete = Some(f.path.clone());
                        }
                    });
                    ui.end_row();
                }
            });
        });
        if let Some(d) = go {
            self.files_dir = d;
            refresh = true;
        }
        if !to_print.is_empty() {
            self.add_to_queue(to_print);
            self.toast(crate::i18n::tr("Añadido a la cola de impresión"), true);
        }
        if !to_import.is_empty() {
            self.import_images(to_import);
            self.page = Page::Escanear;
        }
        let ctx = ui.ctx().clone();
        if let Some((path, mut name)) = self.rename.clone() {
            let mut close = false;
            egui::Window::new(crate::i18n::tr("Renombrar")).collapsible(false).resizable(false).show(&ctx, |ui| {
                ui.add(egui::TextEdit::singleline(&mut name).desired_width(320.0));
                ui.horizontal(|ui| {
                    if ui.button(crate::i18n::tr("Cancelar")).clicked() {
                        close = true;
                    }
                    if ui.button(RichText::new(crate::i18n::tr("Renombrar")).strong()).clicked() {
                        let new = path.with_file_name(name.trim());
                        if new.exists() {
                            self.toast(crate::i18n::tr("Ya existe un archivo con ese nombre"), false);
                        } else if let Err(e) = std::fs::rename(&path, &new) {
                            self.toast(tf!("No se pudo renombrar: {e}", e), false);
                        } else {
                            refresh = true;
                        }
                        close = true;
                    }
                });
            });
            self.rename = if close { None } else { Some((path, name)) };
        }
        if let Some(path) = self.confirm_delete.clone() {
            let mut close = false;
            egui::Window::new(crate::i18n::tr("¿Eliminar?")).collapsible(false).resizable(false).show(&ctx, |ui| {
                ui.label(tf!("Se eliminará «{}». Esta acción no se puede deshacer.", path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()));
                ui.horizontal(|ui| {
                    if ui.button(crate::i18n::tr("Cancelar")).clicked() {
                        close = true;
                    }
                    if ui.button(RichText::new(crate::i18n::tr("Eliminar")).color(BAD).strong()).clicked() {
                        let r = if path.is_dir() { std::fs::remove_dir(&path) } else { std::fs::remove_file(&path) };
                        if let Err(e) = r {
                            self.toast(tf!("No se pudo eliminar (las carpetas deben estar vacías): {e}", e), false);
                        }
                        refresh = true;
                        close = true;
                    }
                });
            });
            if close {
                self.confirm_delete = None;
            }
        }
        if refresh {
            self.refresh_files();
        }
    }

    pub fn view_history(&mut self, ui: &mut egui::Ui) {
        header(ui, crate::i18n::tr("Historial"), crate::i18n::tr("Todo lo que has escaneado, guardado e impreso."));
        ui.horizontal(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.history_filter).hint_text(crate::i18n::tr("🔍 Buscar")).desired_width(200.0));
            for k in ["Escaneo", "Impresión", "Guardado"] {
                if ui.selectable_label(self.history_filter == k, crate::i18n::tr(k)).clicked() {
                    self.history_filter = if self.history_filter == k { String::new() } else { k.into() };
                }
            }
            if ui.button(crate::i18n::tr("🗑 Borrar historial")).clicked() {
                self.history.clear();
                store::save_history(&self.history);
            }
        });
        ui.separator();
        if self.history.is_empty() {
            ui.weak(crate::i18n::tr("Sin actividad registrada todavía."));
            return;
        }
        let f = self.history_filter.to_lowercase();
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            egui::Grid::new("hist").num_columns(5).striped(true).spacing([16.0, 6.0]).show(ui, |ui| {
                for h in ["", "Fecha", "Tipo", "Detalle", ""] {
                    ui.label(RichText::new(crate::i18n::tr(h)).strong());
                }
                ui.end_row();
                for h in self.history.iter().rev() {
                    if !f.is_empty()
                        && !(h.kind.to_lowercase().contains(&f) || h.detail.to_lowercase().contains(&f) || h.path.to_lowercase().contains(&f))
                    {
                        continue;
                    }
                    ui.label(RichText::new(if h.ok { "✔" } else { "✖" }).color(if h.ok { OK } else { BAD }));
                    ui.weak(&h.when);
                    ui.label(crate::i18n::tr_dyn(&h.kind));
                    ui.label(&h.detail);
                    if !h.path.is_empty() && Path::new(&h.path).exists() {
                        if ui.small_button(crate::i18n::tr("Abrir")).clicked() {
                            system::open_path(&h.path);
                        }
                    } else {
                        ui.label("");
                    }
                    ui.end_row();
                }
            });
        });
    }

    pub fn view_maint(&mut self, ui: &mut egui::Ui) {
        header(ui, crate::i18n::tr("Mantenimiento"), crate::i18n::tr("Estado detallado, consumibles y herramientas de la impresora."));
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.horizontal(|ui| {
                if ui.button(crate::i18n::tr("⟳ Actualizar estado")).clicked() {
                    self.refresh_network();
                    self.refresh_printers();
                }
                if ui.button(crate::i18n::tr("🖶 Imprimir página de prueba")).clicked() {
                    self.print_test_page();
                }
                let host = self.settings.printer_host.clone();
                if ui.add_enabled(!host.is_empty(), egui::Button::new(crate::i18n::tr("🌐 Panel web de la impresora"))).clicked() {
                    let url = self.ipp_info.as_ref().map(|i| i.admin_url.clone()).unwrap_or_else(|| format!("http://{host}/"));
                    system::open_path(&url);
                }
            });
            ui.add_space(8.0);
            let Some(info) = self.ipp_info.clone() else {
                card(ui, |ui| {
                    if self.settings.printer_host.is_empty() {
                        ui.label(crate::i18n::tr("Configura la dirección IP de la impresora para ver su estado:"));
                        self.host_row(ui);
                    } else if self.ipp_loading {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.label(crate::i18n::tr("Consultando la impresora…"));
                        });
                    } else {
                        ui.label(RichText::new(tf!("No responde: {}", self.ipp_err)).color(BAD));
                        ui.weak(crate::i18n::tr("Comprueba que esté encendida y en la misma red. La IP aparece en el menú de la impresora (Red › WLAN › TCP/IP) o en la hoja de configuración de red."));
                        self.host_row(ui);
                    }
                });
                return;
            };
            card(ui, |ui| {
                title(ui, crate::i18n::tr("Estado"));
                egui::Grid::new("st").num_columns(2).spacing([16.0, 6.0]).show(ui, |ui| {
                    let rows = [
                        ("Modelo", info.model.clone()),
                        ("Nombre", info.name.clone()),
                        ("Ubicación", if info.location.is_empty() { "—".into() } else { info.location.clone() }),
                        ("Estado", crate::i18n::tr_dyn(&info.state)),
                        ("Incidencias", info.state_reasons.iter().map(|r| translate_reason(r)).collect::<Vec<_>>().join(", ")),
                        ("Mensaje", if info.message.is_empty() { "—".into() } else { info.message.clone() }),
                        ("Firmware", if info.firmware.is_empty() { "—".into() } else { info.firmware.clone() }),
                        ("Dirección", info.uri.clone()),
                    ];
                    for (k, v) in rows {
                        ui.weak(crate::i18n::tr(k));
                        ui.label(v);
                        ui.end_row();
                    }
                });
            });
            ui.add_space(8.0);
            card(ui, |ui| {
                title(ui, crate::i18n::tr("Consumibles"));
                if info.markers.is_empty() {
                    ui.weak(crate::i18n::tr("No informa niveles."));
                }
                for m in &info.markers {
                    level_bar(ui, &marker_name(&m.name), m.level);
                }
            });
            ui.add_space(8.0);
            card(ui, |ui| {
                title(ui, crate::i18n::tr("Capacidades"));
                ui.label(tf!("Formatos que acepta por red: {}", short_formats(&info.formats)));
                ui.label(tf!("Caras: {}", info.sides.join(", ")));
                ui.label(tf!("Papeles: {}", info.media.iter().take(12).cloned().collect::<Vec<_>>().join(", ")));
                if let Some(c) = &self.escl_caps {
                    ui.label(tf!("Escáner: {} · orígenes: {} · resoluciones: {} ppp · modos: {}", c.model, c.sources.join(", "), c.resolutions.iter().map(|r| r.to_string()).collect::<Vec<_>>().join("/"), c.color_modes.join(", ")));
                } else if !self.escl_err.is_empty() {
                    ui.label(RichText::new(tf!("Escáner por red no disponible: {}", self.escl_err)).color(WARN));
                }
            });
            ui.add_space(8.0);
            card(ui, |ui| {
                ui.checkbox(&mut self.show_raw, crate::i18n::tr("Ver todos los datos técnicos que devuelve la impresora"));
                if self.show_raw {
                    egui::Grid::new("raw").num_columns(2).striped(true).show(ui, |ui| {
                        for (k, v) in &info.raw {
                            ui.monospace(k);
                            ui.add(egui::Label::new(RichText::new(v).monospace().small()).wrap());
                            ui.end_row();
                        }
                    });
                }
            });
        });
    }

    pub fn view_settings(&mut self, ui: &mut egui::Ui) {
        header(ui, crate::i18n::tr("Ajustes"), "");
        let mut changed = false;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            card(ui, |ui| {
                title(ui, crate::i18n::tr("Impresora en red"));
                self.host_row(ui);
                ui.weak(crate::i18n::tr("Con la IP, la aplicación escanea por red (eSCL/AirScan), lee el tóner y puede imprimir sin controladores (IPP) en Linux, Windows y macOS."));
            });
            ui.add_space(8.0);
            card(ui, |ui| {
                title(ui, crate::i18n::tr("Salidas"));
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("Carpeta principal:"));
                    ui.label(RichText::new(self.settings.output_dir.display().to_string()).monospace());
                    if ui.button(crate::i18n::tr("Cambiar…")).clicked() {
                        let d = self.settings.output_dir.clone();
                        self.picker.show_for(Purpose::ChooseOutputDir, &d);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("Nombre de archivo:"));
                    changed |= ui.add(egui::TextEdit::singleline(&mut self.settings.name_pattern).desired_width(240.0)).changed();
                    ui.weak(tf!("Se guardará como: {}", store::apply_pattern(&self.settings.name_pattern, "Documento", 1)));
                });
                ui.weak(crate::i18n::tr("Puedes usar: {perfil} {fecha} {hora} {año} {mes} {dia} {n}"));
                changed |= ui.checkbox(&mut self.settings.date_subfolders, crate::i18n::tr("Organizar en subcarpetas por año y mes")).changed();
                changed |= ui.checkbox(&mut self.settings.open_after_save, crate::i18n::tr("Abrir la carpeta después de guardar")).changed();
                changed |= ui.checkbox(&mut self.settings.scan_detail, crate::i18n::tr("Escanear con más detalle (al doble de resolución y reduciendo; más lento, menos artefactos)")).changed();
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("Calidad JPG / PDF:"));
                    changed |= ui.add(egui::Slider::new(&mut self.settings.jpeg_quality, 40..=100)).changed();
                });
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("Umbral de página en blanco (% de tinta):"));
                    changed |= ui.add(egui::Slider::new(&mut self.settings.blank_threshold, 0.05..=3.0).fixed_decimals(2)).changed();
                });
            });
            ui.add_space(8.0);
            card(ui, |ui| {
                title(ui, crate::i18n::tr("Perfiles de escaneo"));
                ui.weak(crate::i18n::tr("Cada perfil define resolución, color, origen, formato y carpeta. Los cuatro primeros aparecen como accesos rápidos en Inicio."));
                ui.horizontal_wrapped(|ui| {
                    for (i, p) in self.settings.profiles.iter().enumerate() {
                        if ui.selectable_label(self.profile_edit == i, &p.name).clicked() {
                            self.profile_edit = i;
                        }
                    }
                    if ui.button(crate::i18n::tr("➕ Nuevo")).clicked() {
                        let p = store::Profile { name: format!("Perfil {}", self.settings.profiles.len() + 1), ..Default::default() };
                        self.settings.profiles.push(p);
                        self.profile_edit = self.settings.profiles.len() - 1;
                        changed = true;
                    }
                });
                let n = self.settings.profiles.len();
                let mut dup = None;
                let mut del = false;
                if let Some(p) = self.settings.profiles.get_mut(self.profile_edit) {
                    ui.separator();
                    egui::Grid::new("pedit").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                        ui.label(crate::i18n::tr("Nombre"));
                        changed |= ui.text_edit_singleline(&mut p.name).changed();
                        ui.end_row();
                        ui.label(crate::i18n::tr("Resolución"));
                        egui::ComboBox::from_id_salt("pdpi").selected_text(tf!("{} ppp", p.dpi)).show_ui(ui, |ui| {
                            for d in [100, 150, 200, 300, 600, 1200] {
                                changed |= ui.selectable_value(&mut p.dpi, d, tf!("{d} ppp", d)).changed();
                            }
                        });
                        ui.end_row();
                        ui.label(crate::i18n::tr("Color"));
                        egui::ComboBox::from_id_salt("pcol").selected_text(p.color.label()).show_ui(ui, |ui| {
                            for c in ColorMode::ALL {
                                changed |= ui.selectable_value(&mut p.color, c, c.label()).changed();
                            }
                        });
                        ui.end_row();
                        ui.label(crate::i18n::tr("Origen"));
                        egui::ComboBox::from_id_salt("psrc").selected_text(p.source.label()).show_ui(ui, |ui| {
                            for s in Source::ALL {
                                changed |= ui.selectable_value(&mut p.source, s, s.label()).changed();
                            }
                        });
                        ui.end_row();
                        ui.label(crate::i18n::tr("Formato"));
                        egui::ComboBox::from_id_salt("pfmt").selected_text(p.format.label()).show_ui(ui, |ui| {
                            for f in OutFormat::ALL {
                                changed |= ui.selectable_value(&mut p.format, f, f.label()).changed();
                            }
                        });
                        ui.end_row();
                        ui.label(crate::i18n::tr("Subcarpeta"));
                        changed |= ui.text_edit_singleline(&mut p.subfolder).changed();
                        ui.end_row();
                    });
                    changed |= ui.checkbox(&mut p.auto_levels, crate::i18n::tr("Mejorar contraste")).changed();
                    changed |= ui.checkbox(&mut p.auto_crop, crate::i18n::tr("Recortar bordes")).changed();
                    changed |= ui.checkbox(&mut p.remove_blank, crate::i18n::tr("Quitar páginas en blanco")).changed();
                    changed |= ui.checkbox(&mut p.split_on_blank, crate::i18n::tr("Separar documentos en cada hoja en blanco")).changed();
                    changed |= ui.checkbox(&mut p.save_immediately, crate::i18n::tr("Guardar automáticamente al escanear")).changed();
                    ui.horizontal(|ui| {
                        if ui.button(crate::i18n::tr("⎘ Duplicar")).clicked() {
                            let mut c = p.clone();
                            c.name.push_str(" (copia)");
                            dup = Some(c);
                        }
                        if n > 1 && ui.button(RichText::new(crate::i18n::tr("🗑 Eliminar perfil")).color(BAD)).clicked() {
                            del = true;
                        }
                    });
                }
                if let Some(c) = dup {
                    self.settings.profiles.push(c);
                    changed = true;
                }
                if del {
                    self.settings.profiles.remove(self.profile_edit);
                    self.profile_edit = 0;
                    self.profile_idx = 0;
                    changed = true;
                }
                if ui.small_button(crate::i18n::tr("Restaurar perfiles de fábrica")).clicked() {
                    self.settings.profiles = store::default_profiles();
                    self.profile_edit = 0;
                    self.profile_idx = 0;
                    changed = true;
                }
            });
            ui.add_space(8.0);
            card(ui, |ui| {
                title(ui, crate::i18n::tr("Atajos de teclado"));
                ui.weak(crate::i18n::tr("F5 escanear · Ctrl+S guardar escaneo · Ctrl+P imprimir la cola · Ctrl+O añadir archivos · Esc cancelar escaneo"));
                ui.add_space(6.0);
                title(ui, crate::i18n::tr("Idioma"));
                ui.horizontal_wrapped(|ui| {
                    for (code, name) in crate::i18n::LANGS {
                        if ui.selectable_label(self.settings.lang == code, name).clicked() {
                            self.settings.lang = code.to_string();
                            crate::i18n::set_lang(code);
                            changed = true;
                        }
                    }
                });
                ui.add_space(6.0);
                title(ui, crate::i18n::tr("Tema"));
                let mut theme = false;
                ui.horizontal_wrapped(|ui| {
                    for t in crate::theme::THEMES.iter() {
                        let sel = self.settings.theme == t.id;
                        let (rect, resp) = ui.allocate_exact_size(Vec2::new(118.0, 58.0), egui::Sense::click());
                        let p = ui.painter();
                        p.rect_filled(rect, 8.0, t.panel);
                        p.rect_filled(egui::Rect::from_min_size(rect.min, Vec2::new(26.0, rect.height())), egui::CornerRadius { nw: 8, sw: 8, ne: 0, se: 0 }, t.nav);
                        p.rect_filled(egui::Rect::from_min_size(rect.min + Vec2::new(34.0, 10.0), Vec2::new(74.0, 12.0)), 3.0, t.faint);
                        p.rect_filled(egui::Rect::from_min_size(rect.min + Vec2::new(34.0, 26.0), Vec2::new(40.0, 10.0)), 3.0, t.accent);
                        let txt = if t.dark { Color32::from_gray(230) } else { Color32::from_gray(30) };
                        p.text(rect.left_bottom() + Vec2::new(34.0, -8.0), egui::Align2::LEFT_BOTTOM, crate::i18n::tr(t.name), egui::FontId::proportional(11.5), txt);
                        let stroke = if sel { egui::Stroke::new(2.5, t.accent) } else if resp.hovered() { egui::Stroke::new(1.5, Color32::GRAY) } else { egui::Stroke::new(1.0, Color32::from_gray(90)) };
                        p.rect_stroke(rect, 8.0, stroke, egui::StrokeKind::Outside);
                        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                            self.settings.theme = t.id.to_string();
                            theme = true;
                        }
                    }
                });
                ui.add_space(6.0);
                ui.horizontal(|ui| {
                    ui.label(crate::i18n::tr("Tamaño:"));
                    for (l, s) in [("Pequeño", 0.9), ("Normal", 1.0), ("Grande", 1.15), ("Muy grande", 1.3)] {
                        if ui.selectable_label((self.settings.ui_scale - s).abs() < 0.01, crate::i18n::tr(l)).clicked() {
                            self.settings.ui_scale = s;
                            theme = true;
                        }
                    }
                });
                if theme {
                    apply_theme(ui.ctx(), &self.settings.theme.clone(), self.settings.ui_scale);
                    changed = true;
                }
            });
        });
        if changed {
            if self.profile_idx < self.settings.profiles.len() && self.profile_edit == self.profile_idx {
                self.cur = self.settings.profiles[self.profile_idx].clone();
            }
            self.save_settings();
        }
    }
}
