//! Selector de archivos y carpetas integrado (igual en los tres sistemas).

use eframe::egui::{self, RichText};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Purpose {
    AddToPrint,
    ImportImages,
    ChooseOutputDir,
}

pub struct Picker {
    pub open: bool,
    pub purpose: Purpose,
    pub dir: PathBuf,
    path_text: String,
    entries: Vec<(PathBuf, bool, u64)>,
    selected: BTreeSet<PathBuf>,
    filter: String,
    error: String,
}

pub enum PickResult {
    Files(Purpose, Vec<PathBuf>),
    Folder(PathBuf),
}

const PRINTABLE: [&str; 9] = ["pdf", "jpg", "jpeg", "png", "txt", "tif", "tiff", "bmp", "ps"];
const IMAGES: [&str; 6] = ["jpg", "jpeg", "png", "tif", "tiff", "bmp"];

impl Picker {
    pub fn new() -> Self {
        Picker {
            open: false,
            purpose: Purpose::AddToPrint,
            dir: dirs::home_dir().unwrap_or_else(|| PathBuf::from(".")),
            path_text: String::new(),
            entries: Vec::new(),
            selected: BTreeSet::new(),
            filter: String::new(),
            error: String::new(),
        }
    }

    pub fn show_for(&mut self, purpose: Purpose, start: &Path) {
        self.purpose = purpose;
        self.open = true;
        self.selected.clear();
        let start = if start.is_dir() { start.to_path_buf() } else { dirs::home_dir().unwrap_or_default() };
        self.go(start);
    }

    fn go(&mut self, dir: PathBuf) {
        self.error.clear();
        match std::fs::read_dir(&dir) {
            Ok(rd) => {
                let allowed: &[&str] = match self.purpose {
                    Purpose::AddToPrint => &PRINTABLE,
                    Purpose::ImportImages => &IMAGES,
                    Purpose::ChooseOutputDir => &[],
                };
                let mut v: Vec<(PathBuf, bool, u64)> = rd
                    .filter_map(|e| e.ok())
                    .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
                    .filter_map(|e| {
                        let p = e.path();
                        let md = e.metadata().ok()?;
                        if md.is_dir() {
                            return Some((p, true, 0));
                        }
                        if self.purpose == Purpose::ChooseOutputDir {
                            return None;
                        }
                        let ext = p.extension()?.to_str()?.to_ascii_lowercase();
                        allowed.contains(&ext.as_str()).then_some((p, false, md.len()))
                    })
                    .collect();
                v.sort_by(|a, b| {
                    b.1.cmp(&a.1).then_with(|| {
                        a.0.file_name()
                            .map(|n| n.to_string_lossy().to_lowercase())
                            .cmp(&b.0.file_name().map(|n| n.to_string_lossy().to_lowercase()))
                    })
                });
                self.entries = v;
                self.path_text = dir.display().to_string();
                self.dir = dir;
            }
            Err(e) => self.error = format!("No se puede abrir la carpeta: {e}"),
        }
    }

    pub fn ui(&mut self, ctx: &egui::Context, output_dir: &Path) -> Option<PickResult> {
        if !self.open {
            return None;
        }
        let mut result = None;
        let mut open = self.open;
        let title = match self.purpose {
            Purpose::AddToPrint => "Añadir archivos para imprimir",
            Purpose::ImportImages => "Importar imágenes a la mesa de escaneo",
            Purpose::ChooseOutputDir => "Elegir carpeta de salida",
        };
        let mut go_to: Option<PathBuf> = None;
        egui::Window::new(title)
            .open(&mut open)
            .collapsible(false)
            .default_size([640.0, 460.0])
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    if ui.button(crate::i18n::tr("⬆ Subir")).clicked() {
                        if let Some(p) = self.dir.parent() {
                            go_to = Some(p.to_path_buf());
                        }
                    }
                    let r = ui.add(egui::TextEdit::singleline(&mut self.path_text).desired_width(ui.available_width() - 60.0));
                    if (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter))) || ui.button(crate::i18n::tr("Ir")).clicked() {
                        go_to = Some(PathBuf::from(self.path_text.clone()));
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    let mut places: Vec<(&str, Option<PathBuf>)> = vec![
                        ("🏠 Inicio", dirs::home_dir()),
                        ("📄 Documentos", dirs::document_dir()),
                        ("⬇ Descargas", dirs::download_dir()),
                        ("🖥 Escritorio", dirs::desktop_dir()),
                        ("🖼 Imágenes", dirs::picture_dir()),
                    ];
                    places.push(("📂 Salidas", Some(output_dir.to_path_buf())));
                    for (label, p) in places {
                        if let Some(p) = p {
                            if ui.small_button(crate::i18n::tr(label)).clicked() {
                                go_to = Some(p);
                            }
                        }
                    }
                    ui.separator();
                    ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text(crate::i18n::tr("🔍 Filtrar")).desired_width(140.0));
                });
                if !self.error.is_empty() {
                    ui.colored_label(egui::Color32::from_rgb(230, 90, 80), &self.error);
                }
                ui.separator();
                let filter = self.filter.to_lowercase();
                egui::ScrollArea::vertical().max_height(300.0).auto_shrink([false, false]).show(ui, |ui| {
                    for (p, is_dir, size) in &self.entries {
                        let name = p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
                        if !filter.is_empty() && !name.to_lowercase().contains(&filter) {
                            continue;
                        }
                        ui.horizontal(|ui| {
                            if *is_dir {
                                if ui.selectable_label(false, tf!("📁  {name}", name)).double_clicked() {
                                    go_to = Some(p.clone());
                                }
                                if ui.small_button(crate::i18n::tr("Abrir")).clicked() {
                                    go_to = Some(p.clone());
                                }
                            } else {
                                let mut sel = self.selected.contains(p);
                                if ui.checkbox(&mut sel, tf!("{}  {name}", crate::ui::file_icon(p), name)).changed() {
                                    if sel {
                                        self.selected.insert(p.clone());
                                    } else {
                                        self.selected.remove(p);
                                    }
                                }
                                ui.weak(crate::system::human_size(*size));
                            }
                        });
                    }
                    if self.entries.is_empty() {
                        ui.weak(crate::i18n::tr("Carpeta vacía (o sin archivos compatibles)."));
                    }
                });
                ui.separator();
                ui.horizontal(|ui| {
                    match self.purpose {
                        Purpose::ChooseOutputDir => {
                            ui.label(RichText::new(self.dir.display().to_string()).weak());
                            if ui.button(RichText::new(crate::i18n::tr("✔ Usar esta carpeta")).strong()).clicked() {
                                result = Some(PickResult::Folder(self.dir.clone()));
                            }
                        }
                        _ => {
                            if ui.button(crate::i18n::tr("Seleccionar todo")).clicked() {
                                for (p, d, _) in &self.entries {
                                    if !d {
                                        self.selected.insert(p.clone());
                                    }
                                }
                            }
                            ui.label(tf!("{} seleccionados", self.selected.len()));
                            let ok = ui.add_enabled(
                                !self.selected.is_empty(),
                                egui::Button::new(RichText::new(crate::i18n::tr("✔ Añadir")).strong()),
                            );
                            if ok.clicked() {
                                result = Some(PickResult::Files(self.purpose, self.selected.iter().cloned().collect()));
                            }
                        }
                    }
                });
            });
        if let Some(p) = go_to {
            self.go(p);
        }
        self.open = open && result.is_none();
        result
    }
}
