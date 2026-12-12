//! Pantallas «Imprimir» y «Trabajos».

use crate::app::{App, ItemStatus, DIRECT};
use crate::picker::Purpose;
use crate::system;
use crate::ui::{card, file_icon, header, short_formats, title, accent, BAD, OK, WARN};
use eframe::egui::{self, Color32, RichText, Vec2};

impl App {
    pub fn view_print(&mut self, ui: &mut egui::Ui) {
        egui::SidePanel::right("print_opts")
            .exact_width(300.0)
            .resizable(false)
            .frame(egui::Frame::default().inner_margin(egui::Margin { left: 14, right: 0, top: 0, bottom: 0 }))
            .show_inside(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| self.print_options(ui));
            });
        egui::CentralPanel::default().frame(egui::Frame::default()).show_inside(ui, |ui| self.print_queue(ui));
    }

    fn print_queue(&mut self, ui: &mut egui::Ui) {
        header(ui, crate::i18n::tr("Imprimir"), crate::i18n::tr("Añade archivos, ordénalos como quieras y envíalos todos de una vez."));
        ui.horizontal_wrapped(|ui| {
            if ui.button(RichText::new(crate::i18n::tr("➕ Añadir archivos")).strong()).clicked() {
                let d = self.settings.output_dir.clone();
                self.picker.show_for(Purpose::AddToPrint, &d);
            }
            if ui.button(crate::i18n::tr("🖼 Unir imágenes en un PDF")).clicked() {
                self.merge_images_to_pdf();
            }
            ui.menu_button(crate::i18n::tr("↕ Ordenar"), |ui| {
                for (k, l) in [
                    ("nombre", "Por nombre"),
                    ("fecha", "Por fecha"),
                    ("tipo", "Por tipo"),
                    ("tamaño", "Por tamaño"),
                    ("paginas", "Por nº de páginas"),
                    ("invertir", "Invertir orden"),
                ] {
                    if ui.button(crate::i18n::tr(l)).clicked() {
                        self.sort_queue(k);
                        ui.close_menu();
                    }
                }
            });
            if ui.button(crate::i18n::tr("Quitar enviados")).clicked() {
                self.queue.retain(|q| !matches!(q.status, ItemStatus::Enviado(_)));
            }
            if ui.add_enabled(!self.queue.is_empty() && !self.printing, egui::Button::new(crate::i18n::tr("🗑 Vaciar"))).clicked() {
                self.queue.clear();
            }
        });
        ui.add_space(6.0);
        if self.queue.is_empty() {
            ui.add_space(40.0);
            ui.vertical_centered(|ui| {
                ui.label(RichText::new("🖶").size(48.0));
                ui.label(RichText::new(crate::i18n::tr("La cola está vacía")).size(18.0).strong());
                ui.label(RichText::new(crate::i18n::tr("Arrastra aquí archivos PDF, imágenes o texto, o pulsa «Añadir archivos».")).weak());
            });
            return;
        }
        let total_pages: usize = self
            .queue
            .iter()
            .filter(|q| q.enabled)
            .map(|q| q.pages.unwrap_or(1) * q.copies as usize)
            .sum::<usize>()
            * self.opts.copies.max(1) as usize;
        let per = self.opts.per_sheet.max(1) as usize * if self.opts.duplex == system::Duplex::Simple { 1 } else { 2 };
        ui.weak(tf!("{} archivo(s) marcados · ~{} página(s) · ~{} hoja(s) de papel", self.queue.iter().filter(|q| q.enabled).count(), total_pages, total_pages.div_ceil(per)));
        let mut remove: Option<usize> = None;
        let mut open: Option<usize> = None;
        let mut moved: Option<(usize, usize)> = None;
        let fill = ui.visuals().faint_bg_color;
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            let n = self.queue.len();
            for i in 0..n {
                let it = &mut self.queue[i];
                let resp = egui::Frame::default()
                    .fill(fill)
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin::symmetric(10, 6))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            ui.dnd_drag_source(egui::Id::new(("q", i)), i, |ui| {
                                ui.label(RichText::new("☰").size(16.0).weak());
                            })
                            .response
                            .on_hover_text(crate::i18n::tr("Arrastra para reordenar"));
                            ui.label(RichText::new(format!("{}", i + 1)).strong());
                            ui.checkbox(&mut it.enabled, "");
                            ui.label(RichText::new(file_icon(&it.path)).size(18.0));
                            ui.vertical(|ui| {
                                ui.set_max_width(320.0);
                                ui.add(egui::Label::new(RichText::new(&it.name).strong()).truncate());
                                let pages = it.pages.map(|p| format!("{p} pág.")).unwrap_or_else(|| "? pág.".into());
                                ui.weak(format!("{} · {} · {}", it.ext.to_uppercase(), pages, system::human_size(it.size)));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("✖").on_hover_text(crate::i18n::tr("Quitar de la cola")).clicked() {
                                    remove = Some(i);
                                }
                                if ui.small_button("⏬").on_hover_text(crate::i18n::tr("Al final")).clicked() {
                                    moved = Some((i, n - 1));
                                }
                                if ui.small_button("⬇").on_hover_text(crate::i18n::tr("Bajar")).clicked() && i + 1 < n {
                                    moved = Some((i, i + 1));
                                }
                                if ui.small_button("⬆").on_hover_text(crate::i18n::tr("Subir")).clicked() && i > 0 {
                                    moved = Some((i, i - 1));
                                }
                                if ui.small_button("⏫").on_hover_text(crate::i18n::tr("Al principio")).clicked() {
                                    moved = Some((i, 0));
                                }
                                if ui.small_button("👁").on_hover_text(crate::i18n::tr("Abrir")).clicked() {
                                    open = Some(i);
                                }
                                ui.add(egui::DragValue::new(&mut it.copies).range(1..=99).prefix(crate::i18n::tr("Copias: ")));
                                match &it.status {
                                    ItemStatus::Pendiente => {
                                        ui.weak(crate::i18n::tr("Pendiente"));
                                    }
                                    ItemStatus::Enviando => {
                                        ui.spinner();
                                    }
                                    ItemStatus::Enviado(id) => {
                                        ui.label(RichText::new(crate::i18n::tr("✔ Enviado")).color(OK)).on_hover_text(tf!("Trabajo {id}", id));
                                    }
                                    ItemStatus::Error(e) => {
                                        ui.label(RichText::new(crate::i18n::tr("✖ Error")).color(BAD)).on_hover_text(e);
                                    }
                                }
                            });
                        });
                    })
                    .response;
                if let Some(from) = resp.dnd_release_payload::<usize>() {
                    moved = Some((*from, i));
                }
                if resp.dnd_hover_payload::<usize>().is_some() {
                    ui.painter().hline(resp.rect.x_range(), resp.rect.top() - 2.0, egui::Stroke::new(2.0, accent()));
                }
                ui.add_space(4.0);
            }
        });
        if let Some((from, to)) = moved {
            if from < self.queue.len() && to < self.queue.len() && from != to && !self.printing {
                let it = self.queue.remove(from);
                self.queue.insert(to, it);
            }
        }
        if let Some(i) = remove {
            if !self.printing {
                self.queue.remove(i);
            }
        }
        if let Some(i) = open {
            system::open_path(&self.queue[i].path.display().to_string());
        }
    }

    fn print_options(&mut self, ui: &mut egui::Ui) {
        title(ui, crate::i18n::tr("Impresora"));
        let label = if self.print_target == DIRECT { crate::i18n::tr("Directa por red (IPP)").to_string() } else { self.print_target.clone() };
        egui::ComboBox::from_id_salt("target").width(280.0).selected_text(label).show_ui(ui, |ui| {
            for p in &self.printers {
                let l = format!("{}{} · {}", p.name, if p.default { crate::i18n::tr(" (predeterminada)") } else { "" }, crate::i18n::tr_dyn(&p.status));
                ui.selectable_value(&mut self.print_target, p.name.clone(), l);
            }
            ui.selectable_value(&mut self.print_target, DIRECT.to_string(), crate::i18n::tr("Directa por red (IPP, sin controlador)"));
        });
        if self.print_target == DIRECT {
            match &self.ipp_info {
                Some(i) => {
                    ui.weak(tf!("{} · acepta: {}", i.model, short_formats(&i.formats)));
                }
                None => {
                    ui.label(RichText::new(crate::i18n::tr("Necesita la IP de la impresora (Inicio o Ajustes).")).color(WARN).small());
                }
            }
        } else if cfg!(windows) {
            ui.label(
                RichText::new(crate::i18n::tr("En Windows la cola del sistema usa las opciones del controlador. Para aplicar estas opciones usa «Directa por red»."))
                    .small()
                    .weak(),
            );
        }
        if !self.printers_err.is_empty() {
            ui.label(RichText::new(tf!("Colas del sistema: {}", self.printers_err)).small().color(WARN));
        }
        ui.add_space(8.0);
        title(ui, crate::i18n::tr("Opciones"));
        egui::Grid::new("popts").num_columns(2).spacing([8.0, 7.0]).show(ui, |ui| {
            ui.label(crate::i18n::tr("Copias"));
            ui.add(egui::DragValue::new(&mut self.opts.copies).range(1..=999));
            ui.end_row();
            ui.label(crate::i18n::tr("Caras"));
            egui::ComboBox::from_id_salt("dup").width(180.0).selected_text(self.opts.duplex.label()).show_ui(ui, |ui| {
                for d in [system::Duplex::Simple, system::Duplex::LongEdge, system::Duplex::ShortEdge] {
                    ui.selectable_value(&mut self.opts.duplex, d, d.label());
                }
            });
            ui.end_row();
            ui.label(crate::i18n::tr("Papel"));
            egui::ComboBox::from_id_salt("paper").selected_text(self.opts.paper.clone()).show_ui(ui, |ui| {
                for p in ["A4", "Carta", "Oficio", "A5", "Ejecutivo", "Sobre DL"] {
                    ui.selectable_value(&mut self.opts.paper, p.to_string(), p);
                }
            });
            ui.end_row();
            ui.label(crate::i18n::tr("Páginas"));
            ui.add(egui::TextEdit::singleline(&mut self.opts.pages).hint_text(crate::i18n::tr("Todas (ej. 1-3,5)")).desired_width(150.0));
            ui.end_row();
            ui.label(crate::i18n::tr("Por hoja"));
            egui::ComboBox::from_id_salt("nup").selected_text(self.opts.per_sheet.to_string()).show_ui(ui, |ui| {
                for n in [1, 2, 4, 6, 9, 16] {
                    ui.selectable_value(&mut self.opts.per_sheet, n, n.to_string());
                }
            });
            ui.end_row();
            ui.label(crate::i18n::tr("Imprimir"));
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.opts.page_set, 0, crate::i18n::tr("Todas"));
                ui.selectable_value(&mut self.opts.page_set, 1, crate::i18n::tr("Impares"));
                ui.selectable_value(&mut self.opts.page_set, 2, crate::i18n::tr("Pares"));
            });
            ui.end_row();
            ui.label(crate::i18n::tr("Orientación"));
            ui.horizontal(|ui| {
                ui.selectable_value(&mut self.opts.landscape, false, crate::i18n::tr("Vertical"));
                ui.selectable_value(&mut self.opts.landscape, true, crate::i18n::tr("Horizontal"));
            });
            ui.end_row();
        });
        ui.checkbox(&mut self.opts.color, crate::i18n::tr("Color (si la impresora lo admite)"));
        ui.checkbox(&mut self.opts.collate, crate::i18n::tr("Intercalar copias"));
        ui.checkbox(&mut self.opts.reverse, crate::i18n::tr("Orden inverso dentro de cada archivo"));
        ui.checkbox(&mut self.opts.fit, crate::i18n::tr("Ajustar a la página"));
        ui.checkbox(&mut self.opts.quality_high, crate::i18n::tr("Alta calidad"));
        ui.add_space(10.0);
        let pending = self.queue.iter().filter(|q| q.enabled && !matches!(q.status, ItemStatus::Enviado(_))).count();
        let b = egui::Button::new(RichText::new(tf!("🖶  Imprimir {pending} archivo(s)", pending)).size(16.0).strong().color(crate::theme::on_accent()))
            .fill(accent())
            .min_size(Vec2::new(280.0, 42.0));
        if ui.add_enabled(pending > 0 && !self.printing, b).clicked() {
            self.start_printing();
        }
        if self.printing {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label(crate::i18n::tr("Enviando en orden…"));
            });
        }
        if ui.small_button(crate::i18n::tr("Recordar estas opciones")).clicked() {
            self.settings.print_duplex = self.opts.duplex;
            self.settings.print_color = self.opts.color;
            self.settings.print_paper = self.opts.paper.clone();
            if !self.print_target.is_empty() {
                self.settings.default_queue = self.print_target.clone();
            }
            self.save_settings();
            self.toast(crate::i18n::tr("Opciones de impresión guardadas"), true);
        }
    }

    pub fn view_jobs(&mut self, ui: &mut egui::Ui) {
        let now = ui.input(|i| i.time);
        if now - self.jobs_last > 5.0 {
            self.refresh_jobs();
        }
        ui.ctx().request_repaint_after(std::time::Duration::from_secs(5));
        header(ui, crate::i18n::tr("Trabajos en cola"), crate::i18n::tr("Lo que el sistema está enviando a las impresoras. Se actualiza cada 5 segundos."));
        ui.horizontal(|ui| {
            if ui.button(crate::i18n::tr("⟳ Actualizar")).clicked() {
                self.refresh_jobs();
                self.refresh_printers();
            }
            if !self.print_target.is_empty() {
                let t = self.print_target.clone();
                if ui.button(tf!("✖ Cancelar todos en {t}", t)).clicked() {
                    match system::cancel_all(&t) {
                        Ok(()) => self.toast(crate::i18n::tr("Trabajos cancelados"), true),
                        Err(e) => self.toast(e, false),
                    }
                    self.refresh_jobs();
                }
            }
        });
        ui.add_space(6.0);
        let printers = self.printers.clone();
        let printers_err = self.printers_err.clone();
        let mut pause: Option<(String, bool)> = None;
        card(ui, |ui| {
            title(ui, crate::i18n::tr("Impresoras del sistema"));
            if printers.is_empty() {
                ui.weak(if printers_err.is_empty() { crate::i18n::tr("No hay colas de impresión instaladas.").to_string() } else { printers_err.clone() });
            }
            for p in &printers {
                ui.horizontal(|ui| {
                    let col = match p.status.as_str() {
                        "Lista" => OK,
                        "Imprimiendo" => accent(),
                        "Pausada" | "Sin conexión" => WARN,
                        _ => Color32::GRAY,
                    };
                    crate::ui::dot_label(ui, "", col);
                    ui.label(RichText::new(&p.name).strong());
                    if p.default {
                        ui.weak(crate::i18n::tr("(predeterminada)"));
                    }
                    ui.weak(crate::i18n::tr_dyn(&p.status));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if p.status == "Pausada" {
                            if ui.small_button(crate::i18n::tr("▶ Reanudar")).clicked() {
                                pause = Some((p.name.clone(), false));
                            }
                        } else if ui.small_button(crate::i18n::tr("⏸ Pausar")).clicked() {
                            pause = Some((p.name.clone(), true));
                        }
                    });
                });
            }
        });
        if let Some((name, paused)) = pause {
            if let Err(e) = system::set_paused(&name, paused) {
                self.toast(e, false);
            }
            self.refresh_printers();
        }
        ui.add_space(8.0);
        let jobs = self.jobs.clone();
        let jobs_err = self.jobs_err.clone();
        let mut cancel = None;
        card(ui, |ui| {
            title(ui, crate::i18n::tr("Trabajos pendientes"));
            if !jobs_err.is_empty() {
                ui.label(RichText::new(&jobs_err).color(WARN));
            }
            if jobs.is_empty() {
                ui.weak(crate::i18n::tr("No hay trabajos pendientes. ✔"));
                return;
            }
            egui::Grid::new("jobs").num_columns(6).striped(true).spacing([16.0, 6.0]).show(ui, |ui| {
                for h in ["Trabajo", "Impresora", "Documento", "Usuario", "Tamaño", ""] {
                    ui.label(RichText::new(crate::i18n::tr(h)).strong());
                }
                ui.end_row();
                for j in &jobs {
                    ui.label(&j.id);
                    ui.label(&j.printer);
                    ui.label(&j.title);
                    ui.label(&j.owner);
                    ui.label(&j.size);
                    if ui.small_button(crate::i18n::tr("✖ Cancelar")).clicked() {
                        cancel = Some(j.clone());
                    }
                    ui.end_row();
                }
            });
        });
        if let Some(j) = cancel {
            match system::cancel_job(&j) {
                Ok(()) => self.toast(tf!("Trabajo {} cancelado", j.id), true),
                Err(e) => self.toast(e, false),
            }
            self.refresh_jobs();
        }
    }
}
