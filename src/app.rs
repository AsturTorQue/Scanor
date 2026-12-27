//! Estado de la aplicación y operaciones en segundo plano.

use crate::picker::{PickResult, Picker, Purpose};
use crate::store::{self, ColorMode, HistoryEntry, OutFormat, Profile, Settings, Source};
use crate::{escl, imaging, ipp, pdf, system};
use eframe::egui;
use image::DynamicImage;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Inicio,
    Escanear,
    Imprimir,
    Trabajos,
    Archivos,
    Historial,
    Mantenimiento,
    Ajustes,
}

pub enum Msg {
    Printers(Result<Vec<system::SysPrinter>, String>),
    Scanners(Result<Vec<system::SysScanner>, String>),
    Jobs(Result<Vec<system::SysJob>, String>),
    Ipp(Result<ipp::PrinterInfo, String>),
    Escl(Result<escl::Capabilities, String>, Option<String>),
    ScanProgress(usize),
    Scanned(u64, Result<Vec<(DynamicImage, f32)>, String>),
    Saved(Result<Vec<PathBuf>, String>, String),
    PrintItem(usize, Result<String, String>),
    PrintFinished,
    DiscoverProgress(usize),
    Discovered(Vec<(String, String)>),
    Toast(String, bool),
    AutoHost(Option<String>),
}

pub struct ScanPage {
    pub id: u64,
    pub img: DynamicImage,
    pub dpi: f32,
    pub ink: f32,
    pub thumb: Option<egui::TextureHandle>,
    /// Imagen tal como salió del escáner (o se importó), antes de cualquier retoque.
    pub original: std::sync::Arc<DynamicImage>,
    /// Versiones anteriores para «Deshacer».
    pub undo: Vec<DynamicImage>,
    /// La imagen actual es distinta de la original.
    pub differs: bool,
}

impl ScanPage {
    /// La página tiene retoques respecto a como salió del escáner.
    pub fn is_modified(&self) -> bool {
        self.differs
    }

    fn update_differs(&mut self) {
        self.differs = self.img.width() != self.original.width()
            || self.img.height() != self.original.height()
            || self.img.as_bytes() != self.original.as_bytes();
    }
}

#[derive(Clone, PartialEq)]
pub enum ItemStatus {
    Pendiente,
    Enviando,
    Enviado(String),
    Error(String),
}

pub struct PrintItem {
    pub path: PathBuf,
    pub name: String,
    pub ext: String,
    pub size: u64,
    pub modified: std::time::SystemTime,
    pub pages: Option<usize>,
    pub copies: u32,
    pub enabled: bool,
    pub status: ItemStatus,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ScanDev {
    Net(String),
    Local(usize),
}

pub struct Toast {
    pub text: String,
    pub ok: bool,
    pub until: f64,
}

pub struct FileEntry {
    pub path: PathBuf,
    pub is_dir: bool,
    pub size: u64,
    pub modified: std::time::SystemTime,
}

pub struct App {
    pub page: Page,
    pub settings: Settings,
    pub history: Vec<HistoryEntry>,
    pub tx: Sender<Msg>,
    rx: Receiver<Msg>,
    pub ctx: egui::Context,

    // dispositivos
    pub printers: Vec<system::SysPrinter>,
    pub printers_err: String,
    pub scanners: Vec<system::SysScanner>,
    pub scanners_err: String,
    pub scanners_loading: bool,
    pub jobs: Vec<system::SysJob>,
    pub jobs_err: String,
    pub jobs_last: f64,
    pub ipp_info: Option<ipp::PrinterInfo>,
    pub ipp_err: String,
    pub ipp_loading: bool,
    pub escl_caps: Option<escl::Capabilities>,
    pub escl_status: String,
    pub escl_err: String,
    pub host_edit: String,
    pub discovering: bool,
    pub discover_progress: usize,
    pub discovered: Vec<(String, String)>,

    // escaneo
    pub scan_dev: Option<ScanDev>,
    pub profile_idx: usize,
    pub cur: Profile,
    pub pages: Vec<ScanPage>,
    pub selected_page: Option<usize>,
    pub preview_tex: Option<(u64, egui::TextureHandle)>,
    pub scanning: bool,
    pub scan_progress: usize,
    pub scan_cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    pub scan_gen: u64,
    pub scan_started: f64,
    pub scan_error: String,
    pub duplex_front: Option<Vec<ScanPage>>,
    pub copy_pending: bool,
    pub saving: bool,
    pub last_saved: Vec<PathBuf>,
    pub next_id: u64,
    pub brightness: i32,
    pub contrast: f32,
    pub save_name: String,

    // impresión
    pub queue: Vec<PrintItem>,
    pub print_target: String, // nombre de cola o "" = directa IPP
    pub opts: system::PrintOptions,
    pub printing: bool,

    // archivos
    pub files_dir: PathBuf,
    /// Modo demostración para capturas: sin datos personales.
    pub demo: bool,
    pub files: Vec<FileEntry>,
    pub files_filter: String,
    pub files_sort: u8,
    pub rename: Option<(PathBuf, String)>,
    pub confirm_delete: Option<PathBuf>,

    // historial
    pub history_filter: String,

    // ajustes
    pub profile_edit: usize,

    pub picker: Picker,
    pub toasts: Vec<Toast>,
    pub show_raw: bool,
}

pub const DIRECT: &str = "";

impl App {
    pub fn new(ctx: &egui::Context, screenshot: bool) -> Self {
        let (tx, rx) = channel();
        let settings = if screenshot { Settings::default() } else { store::load_settings() };
        let history = if screenshot { Vec::new() } else { store::load_history() };
        let cur = settings.profiles.first().cloned().unwrap_or_default();
        let opts = system::PrintOptions {
            copies: 1,
            duplex: settings.print_duplex,
            color: settings.print_color,
            paper: settings.print_paper.clone(),
            pages: String::new(),
            per_sheet: 1,
            landscape: false,
            collate: true,
            reverse: false,
            fit: true,
            quality_high: false,
            page_set: 0,
        };
        let files_dir = settings.output_dir.clone();
        let mut app = App {
            page: Page::Inicio,
            host_edit: settings.printer_host.clone(),
            settings,
            history,
            tx,
            rx,
            ctx: ctx.clone(),
            printers: Vec::new(),
            printers_err: String::new(),
            scanners: Vec::new(),
            scanners_err: String::new(),
            scanners_loading: false,
            jobs: Vec::new(),
            jobs_err: String::new(),
            jobs_last: -100.0,
            ipp_info: None,
            ipp_err: String::new(),
            ipp_loading: false,
            escl_caps: None,
            escl_status: String::new(),
            escl_err: String::new(),
            discovering: false,
            discover_progress: 0,
            discovered: Vec::new(),
            scan_dev: None,
            profile_idx: 0,
            cur,
            pages: Vec::new(),
            selected_page: None,
            preview_tex: None,
            scanning: false,
            scan_progress: 0,
            scan_cancel: Default::default(),
            scan_gen: 0,
            scan_started: 0.0,
            scan_error: String::new(),
            duplex_front: None,
            copy_pending: false,
            saving: false,
            last_saved: Vec::new(),
            next_id: 1,
            brightness: 0,
            contrast: 0.0,
            save_name: String::new(),
            queue: Vec::new(),
            print_target: String::new(),
            opts,
            printing: false,
            files_dir,
            demo: false,
            files: Vec::new(),
            files_filter: String::new(),
            files_sort: 0,
            rename: None,
            confirm_delete: None,
            history_filter: String::new(),
            profile_edit: 0,
            picker: Picker::new(),
            toasts: Vec::new(),
            show_raw: false,
        };
        app.refresh_printers();
        if !screenshot {
            app.refresh_scanners();
            if app.settings.printer_host.is_empty() {
                app.spawn(|| Msg::AutoHost(system::detect_network_host()));
            } else {
                app.refresh_network();
            }
        }
        app.refresh_files();
        app
    }

    fn spawn(&self, f: impl FnOnce() -> Msg + Send + 'static) {
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(f());
            ctx.request_repaint();
        });
    }

    pub fn toast(&mut self, text: impl Into<String>, ok: bool) {
        let now = self.ctx.input(|i| i.time);
        self.toasts.push(Toast { text: text.into(), ok, until: now + 5.0 });
    }

    pub fn log(&mut self, kind: &str, detail: impl Into<String>, path: impl Into<String>, ok: bool) {
        self.history.push(HistoryEntry {
            when: chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
            kind: kind.into(),
            detail: detail.into(),
            path: path.into(),
            ok,
        });
        store::save_history(&self.history);
    }

    pub fn save_settings(&self) {
        store::save_settings(&self.settings);
    }

    // ------------------------------------------------------------ dispositivos

    pub fn refresh_printers(&mut self) {
        self.spawn(|| Msg::Printers(system::list_printers()));
    }

    pub fn refresh_scanners(&mut self) {
        self.scanners_loading = true;
        self.spawn(|| Msg::Scanners(system::list_scanners()));
    }

    pub fn refresh_jobs(&mut self) {
        self.jobs_last = self.ctx.input(|i| i.time);
        if self.demo {
            return;
        }
        self.spawn(|| Msg::Jobs(system::list_jobs()));
    }

    pub fn refresh_network(&mut self) {
        let host = self.settings.printer_host.trim().to_string();
        if host.is_empty() {
            return;
        }
        self.ipp_loading = true;
        let h = host.clone();
        self.spawn(move || Msg::Ipp(ipp::query_printer(&h)));
        self.spawn(move || {
            let caps = escl::capabilities(&host);
            let st = caps.as_ref().ok().and_then(|_| escl::status(&host).ok());
            Msg::Escl(caps, st)
        });
    }

    pub fn set_host(&mut self, host: &str) {
        self.settings.printer_host = host.trim().to_string();
        self.host_edit = self.settings.printer_host.clone();
        self.ipp_info = None;
        self.escl_caps = None;
        self.ipp_err.clear();
        self.escl_err.clear();
        self.save_settings();
        self.refresh_network();
        if !self.settings.printer_host.is_empty() {
            self.scan_dev = Some(ScanDev::Net(self.settings.printer_host.clone()));
        }
    }

    pub fn discover(&mut self) {
        self.discovering = true;
        self.discover_progress = 0;
        self.discovered.clear();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            let tx2 = tx.clone();
            let ctx2 = ctx.clone();
            let hosts = system::discover_network(move |n| {
                if n % 16 == 0 {
                    let _ = tx2.send(Msg::DiscoverProgress(n));
                    ctx2.request_repaint();
                }
            });
            let found = hosts
                .into_iter()
                .map(|h| {
                    let model = ipp::query_printer(&h).map(|i| i.model).unwrap_or_else(|_| "Equipo IPP".into());
                    (h, model)
                })
                .collect();
            let _ = tx.send(Msg::Discovered(found));
            ctx.request_repaint();
        });
    }

    pub fn scan_devices(&self) -> Vec<(ScanDev, String)> {
        let mut v = Vec::new();
        if !self.settings.printer_host.is_empty() {
            let model = self
                .escl_caps
                .as_ref()
                .map(|c| c.model.clone())
                .filter(|m| !m.is_empty())
                .unwrap_or_else(|| "Escáner de red".into());
            v.push((ScanDev::Net(self.settings.printer_host.clone()), format!("{model} · red ({})", self.settings.printer_host)));
        }
        for (i, s) in self.scanners.iter().enumerate() {
            v.push((ScanDev::Local(i), s.label.clone()));
        }
        v
    }

    pub fn printer_title(&self) -> String {
        if let Some(i) = &self.ipp_info {
            if !i.model.is_empty() {
                return i.model.chars().filter(|c| !c.is_control()).collect::<String>().trim().to_string();
            }
        }
        if let Some(c) = &self.escl_caps {
            if !c.model.is_empty() {
                return c.model.chars().filter(|c| !c.is_control()).collect::<String>().trim().to_string();
            }
        }
        crate::i18n::tr("MFC-L2730DW (sin conectar)").to_string()
    }

    // ------------------------------------------------------------ mensajes

    pub fn pump(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Printers(r) => match r {
                    Ok(v) => {
                        self.printers_err.clear();
                        if self.print_target.is_empty() || !v.iter().any(|p| p.name == self.print_target) {
                            let pref = self.settings.default_queue.clone();
                            self.print_target = v
                                .iter()
                                .find(|p| p.name == pref)
                                .or_else(|| v.iter().find(|p| p.name.to_lowercase().contains("brother")))
                                .or_else(|| v.iter().find(|p| p.default))
                                .or(v.first())
                                .map(|p| p.name.clone())
                                .unwrap_or_default();
                        }
                        self.printers = v;
                    }
                    Err(e) => self.printers_err = e,
                },
                Msg::Scanners(r) => {
                    self.scanners_loading = false;
                    match r {
                        Ok(v) => {
                            self.scanners_err.clear();
                            self.scanners = v;
                            if self.scan_dev.is_none() && !self.scanners.is_empty() {
                                self.scan_dev = Some(ScanDev::Local(0));
                            }
                        }
                        Err(e) => self.scanners_err = e,
                    }
                }
                Msg::Jobs(r) => match r {
                    Ok(v) => {
                        self.jobs = v;
                        self.jobs_err.clear();
                    }
                    Err(e) => self.jobs_err = e,
                },
                Msg::Ipp(r) => {
                    self.ipp_loading = false;
                    match r {
                        Ok(i) => {
                            self.ipp_err.clear();
                            self.ipp_info = Some(i);
                        }
                        Err(e) => self.ipp_err = e,
                    }
                }
                Msg::Escl(r, st) => match r {
                    Ok(c) => {
                        self.escl_err.clear();
                        self.escl_caps = Some(c);
                        self.escl_status = st.unwrap_or_default();
                        if self.scan_dev.is_none() || matches!(self.scan_dev, Some(ScanDev::Local(_))) && self.scanners.is_empty() {
                            self.scan_dev = Some(ScanDev::Net(self.settings.printer_host.clone()));
                        }
                    }
                    Err(e) => self.escl_err = e,
                },
                Msg::ScanProgress(n) => self.scan_progress = n,
                Msg::Scanned(gen, r) => {
                    if gen != self.scan_gen {
                        continue; // resultado de un escaneo cancelado
                    }
                    self.scanning = false;
                    match r {
                        Ok(imgs) => self.on_scanned(imgs),
                        Err(e) => {
                            self.copy_pending = false;
                            self.scan_error = e.clone();
                            self.log("Escaneo", format!("Error: {e}"), "", false);
                            self.toast(tf!("Error al escanear: {e}", e), false);
                        }
                    }
                }
                Msg::Saved(r, profile) => {
                    self.saving = false;
                    match r {
                        Ok(paths) => {
                            let first = paths.first().map(|p| p.display().to_string()).unwrap_or_default();
                            self.log(
                                "Guardado",
                                format!("{} · {} archivo(s)", profile, paths.len()),
                                first.clone(),
                                true,
                            );
                            self.toast(tf!("Guardado: {} archivo(s) en {}", paths.len(), parent_of(&first)), true);
                            match self.cur.after_save {
                                store::AfterSave::AbrirArchivo => system::open_path(&first),
                                store::AfterSave::AbrirCarpeta => system::open_path(&parent_of(&first)),
                                store::AfterSave::Nada => {
                                    if self.settings.open_after_save {
                                        system::open_path(&parent_of(&first));
                                    }
                                }
                            }
                            if self.cur.print_after_save {
                                self.add_to_queue(paths.clone());
                                self.toast(crate::i18n::tr("Añadido a la cola de impresión"), true);
                            }
                            self.last_saved = paths;
                            self.refresh_files();
                        }
                        Err(e) => {
                            self.log("Guardado", format!("Error: {e}"), "", false);
                            self.toast(tf!("No se pudo guardar: {e}", e), false);
                        }
                    }
                }
                Msg::PrintItem(i, r) => {
                    if let Some(it) = self.queue.get_mut(i) {
                        let name = it.name.clone();
                        let path = it.path.display().to_string();
                        match r {
                            Ok(id) => {
                                it.status = ItemStatus::Enviado(id.clone());
                                let target = if self.print_target.is_empty() { "red (IPP)".to_string() } else { self.print_target.clone() };
                                self.log("Impresión", format!("{name} › {target} (trabajo {id})"), path, true);
                            }
                            Err(e) => {
                                it.status = ItemStatus::Error(e.clone());
                                self.log("Impresión", format!("{name}: {e}"), path, false);
                            }
                        }
                    }
                }
                Msg::PrintFinished => {
                    self.printing = false;
                    let errs = self.queue.iter().filter(|i| matches!(i.status, ItemStatus::Error(_))).count();
                    if errs == 0 {
                        self.toast(crate::i18n::tr("Todos los trabajos se enviaron a la impresora"), true);
                    } else {
                        self.toast(tf!("{errs} trabajo(s) con error. Revisa la cola.", errs), false);
                    }
                    self.refresh_jobs();
                }
                Msg::DiscoverProgress(n) => self.discover_progress = n,
                Msg::Discovered(v) => {
                    self.discovering = false;
                    self.discover_progress = 254;
                    if v.is_empty() {
                        self.toast(crate::i18n::tr("No se encontraron impresoras en la red local"), false);
                    }
                    self.discovered = v;
                }
                Msg::Toast(t, ok) => self.toast(t, ok),
                Msg::AutoHost(h) => {
                    if let Some(h) = h {
                        if self.settings.printer_host.is_empty() {
                            self.toast(tf!("Impresora de red detectada: {h}", h), true);
                            self.set_host(&h);
                        }
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------ escaneo

    pub fn select_profile(&mut self, i: usize) {
        if let Some(p) = self.settings.profiles.get(i) {
            self.profile_idx = i;
            self.cur = p.clone();
        }
    }

    pub fn start_scan(&mut self, copy: bool) {
        if self.scanning {
            return;
        }
        let Some(dev) = self.scan_dev.clone().or_else(|| self.scan_devices().first().map(|d| d.0.clone())) else {
            self.toast(crate::i18n::tr("No hay escáner disponible. Configura la dirección de la impresora en Ajustes."), false);
            self.page = Page::Ajustes;
            return;
        };
        self.copy_pending = copy;
        self.scanning = true;
        self.scan_progress = 0;
        self.scan_error.clear();
        self.scan_gen += 1;
        let gen = self.scan_gen;
        self.scan_started = self.ctx.input(|i| i.time);
        self.scan_cancel = Default::default();
        let cancel = self.scan_cancel.clone();
        let prof = self.cur.clone();
        let dpi = prof.dpi;
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let feeder = prof.source != Source::Cristal;
        match dev {
            ScanDev::Net(host) => {
                let (mut w, mut h) = store::area_300(&prof.area);
                if let Some(c) = &self.escl_caps {
                    w = w.min(c.max_width.max(1));
                    h = h.min(c.max_height.max(1));
                }
                // menor compresión posible: la que anuncie el escáner o 0
                let comp = Some(self.escl_caps.as_ref().and_then(|c| c.compression_min).unwrap_or(0));
                // más detalle: escanea al doble y reduce, lo que suaviza los bloques del JPEG del escáner
                let supports2 = self.escl_caps.as_ref().map(|c| c.resolutions.contains(&(dpi * 2))).unwrap_or(dpi * 2 <= 600);
                let over = self.settings.scan_detail && supports2 && dpi <= 300 && prof.color.escl() != "BlackAndWhite1";
                let req_dpi = if over { dpi * 2 } else { dpi };
                std::thread::spawn(move || {
                    let req = escl::ScanRequest {
                        source: if feeder { "Feeder".into() } else { "Platen".into() },
                        color: prof.color.escl().into(),
                        dpi: req_dpi,
                        duplex: false,
                        width: w,
                        height: h,
                        compression: comp,
                    };
                    let tx2 = tx.clone();
                    let ctx2 = ctx.clone();
                    let r = escl::scan(&host, &req, &cancel, move |n| {
                        let _ = tx2.send(Msg::ScanProgress(n));
                        ctx2.request_repaint();
                    })
                    .and_then(|bufs| {
                        bufs.iter()
                            .map(|b| {
                                image::load_from_memory(b)
                                    .map(|i| {
                                        // resolución real según los píxeles recibidos y el área pedida
                                        // (algunos escáneres ignoran la resolución solicitada)
                                        let real = if w > 0 { i.width() as f32 * 300.0 / w as f32 } else { req_dpi as f32 };
                                        let real = if (real - req_dpi as f32).abs() / (req_dpi as f32) < 0.15 { req_dpi as f32 } else { real };
                                        if over && real >= dpi as f32 * 1.5 {
                                            let i = i.resize_exact((i.width() / 2).max(1), (i.height() / 2).max(1), image::imageops::FilterType::Lanczos3);
                                            (i, real / 2.0)
                                        } else {
                                            (i, real)
                                        }
                                    })
                                    .map_err(|e| e.to_string())
                            })
                            .collect()
                    });
                    let _ = tx.send(Msg::Scanned(gen, r));
                    ctx.request_repaint();
                });
            }
            ScanDev::Local(i) => {
                let Some(sc) = self.scanners.get(i).cloned() else {
                    self.scanning = false;
                    return;
                };
                let source = sc
                    .sources
                    .iter()
                    .find(|s| {
                        let l = s.to_lowercase();
                        if feeder {
                            l.contains("adf") || l.contains("feeder") || l.contains("automatic") || l.contains("alimentador")
                        } else {
                            l.contains("flatbed") || l.contains("platen") || l.contains("cristal")
                        }
                    })
                    .or(sc.sources.first())
                    .cloned()
                    .unwrap_or_default();
                let mode = sc
                    .modes
                    .iter()
                    .find(|m| m.to_lowercase().contains(&prof.color.sane().to_lowercase()))
                    .cloned()
                    .unwrap_or_else(|| prof.color.sane().to_string());
                std::thread::spawn(move || {
                    let tmp = store::temp_dir().join("escaneo");
                    let r = system::scan_local(&sc, &source, &mode, dpi, &tmp, &cancel).and_then(|files| {
                        files
                            .iter()
                            .map(|f| {
                                let i = image::open(f).map_err(|e| e.to_string());
                                let _ = std::fs::remove_file(f);
                                i.map(|i| (i, dpi as f32))
                            })
                            .collect()
                    });
                    let _ = tx.send(Msg::Scanned(gen, r));
                    ctx.request_repaint();
                });
            }
        }
    }

    pub fn cancel_scan(&mut self) {
        self.scan_cancel.store(true, std::sync::atomic::Ordering::Relaxed);
        self.scan_gen += 1;
        self.scanning = false;
        self.copy_pending = false;
        self.duplex_front = None;
        self.toast(crate::i18n::tr("Escaneo cancelado"), false);
    }

    fn new_page(&mut self, img: DynamicImage, dpi: f32) -> ScanPage {
        let ink = imaging::ink_ratio(&img);
        self.next_id += 1;
        let original = std::sync::Arc::new(img.clone());
        ScanPage { id: self.next_id, img, dpi, ink, thumb: None, original, undo: Vec::new(), differs: false }
    }

    /// Página procesada que recuerda la imagen original sin retocar.
    fn new_page_from(&mut self, img: DynamicImage, original: DynamicImage, dpi: f32) -> ScanPage {
        let mut p = self.new_page(img, dpi);
        p.original = std::sync::Arc::new(original);
        p.update_differs();
        p
    }

    fn process(&self, img: DynamicImage) -> DynamicImage {
        let mut img = img;
        if self.cur.auto_crop {
            img = imaging::auto_crop(&img);
        }
        if self.cur.auto_levels {
            img = imaging::auto_levels(&img);
        }
        match self.cur.color {
            ColorMode::Color => img,
            ColorMode::Gris => imaging::grayscale(&img),
            ColorMode::BlancoNegro => imaging::black_white(&img),
        }
    }

    fn on_scanned(&mut self, imgs: Vec<(DynamicImage, f32)>) {
        let mut new: Vec<ScanPage> = Vec::new();
        for (raw, dpi) in imgs {
            let img = self.process(raw.clone());
            let p = self.new_page_from(img, raw, dpi);
            new.push(p);
        }
        if self.cur.source == Source::AlimentadorDobleCara {
            match self.duplex_front.take() {
                None => {
                    self.toast(
                        tf!("{} anverso(s) escaneados. Da la vuelta al taco y pulsa «Escanear reversos».", new.len()),
                        true,
                    );
                    self.duplex_front = Some(new);
                    return;
                }
                Some(front) => {
                    let mut backs = new;
                    backs.reverse();
                    let mut merged = Vec::new();
                    let mut b = backs.into_iter();
                    for f in front {
                        merged.push(f);
                        if let Some(x) = b.next() {
                            merged.push(x);
                        }
                    }
                    merged.extend(b);
                    new = merged;
                }
            }
        }
        let count = new.len();
        let mut removed = 0;
        if self.cur.remove_blank && !self.cur.split_on_blank {
            let thr = self.settings.blank_threshold;
            let before = new.len();
            new.retain(|p| p.ink >= thr);
            removed = before - new.len();
        }
        self.log(
            "Escaneo",
            format!("{} · {} página(s) · {} ppp{}", self.cur.name, count, self.cur.dpi, if removed > 0 { format!(" · {removed} en blanco quitadas") } else { String::new() }),
            "",
            true,
        );
        let start = self.pages.len();
        self.pages.extend(new);
        if !self.pages.is_empty() {
            self.selected_page = Some(start.min(self.pages.len() - 1));
        }
        if removed > 0 {
            self.toast(tf!("Se quitaron {removed} página(s) en blanco", removed), true);
        }
        if self.copy_pending {
            self.copy_pending = false;
            let pages: Vec<usize> = (start..self.pages.len()).collect();
            self.send_pages_to_print(&pages, true);
        } else if self.cur.save_immediately {
            self.save_pages();
        }
    }

    pub fn add_sample_pages(&mut self) {
        for n in 0..3 {
            let img = imaging::sample_page(self.pages.len() + n);
            let p = self.new_page(img, 100.0);
            self.pages.push(p);
        }
        self.selected_page = Some(self.pages.len() - 1);
    }

    pub fn import_images(&mut self, files: Vec<PathBuf>) {
        let mut n = 0;
        for f in files {
            match image::open(&f) {
                Ok(img) => {
                    let p = self.new_page(img, 200.0);
                    self.pages.push(p);
                    n += 1;
                }
                Err(e) => self.toast(format!("{}: {e}", f.display()), false),
            }
        }
        if n > 0 {
            self.selected_page = Some(self.pages.len() - 1);
            self.toast(tf!("{n} imagen(es) añadidas a la mesa de escaneo", n), true);
        }
    }

    pub fn edit_page(&mut self, i: usize, f: impl Fn(&DynamicImage) -> DynamicImage) {
        if i >= self.pages.len() {
            return;
        }
        let img = f(&self.pages[i].img);
        self.replace_image(i, img, true);
    }

    /// Cambia la imagen de una página conservando su original y su historial.
    fn replace_image(&mut self, i: usize, img: DynamicImage, keep_previous: bool) {
        let ink = imaging::ink_ratio(&img);
        self.next_id += 1;
        let id = self.next_id;
        let p = &mut self.pages[i];
        let old = std::mem::replace(&mut p.img, img);
        if keep_previous {
            p.undo.push(old);
            if p.undo.len() > 15 {
                p.undo.drain(..1);
            }
        }
        p.ink = ink;
        p.id = id;
        p.thumb = None;
        p.update_differs();
    }

    pub fn undo_page(&mut self, i: usize) {
        if let Some(prev) = self.pages.get_mut(i).and_then(|p| p.undo.pop()) {
            self.replace_image(i, prev, false);
        }
    }

    /// Vuelve la página a como salió del escáner, sin ningún retoque.
    pub fn restore_page(&mut self, i: usize) {
        if let Some(p) = self.pages.get_mut(i) {
            let orig = (*p.original).clone();
            p.undo.clear();
            self.replace_image(i, orig, false);
        }
    }

    pub fn restore_all(&mut self) {
        for i in 0..self.pages.len() {
            self.restore_page(i);
        }
        self.toast(crate::i18n::tr("Todas las páginas han vuelto a su forma original"), true);
    }

    pub fn edit_all(&mut self, f: impl Fn(&DynamicImage) -> DynamicImage) {
        for i in 0..self.pages.len() {
            self.edit_page(i, &f);
        }
    }

    pub fn remove_blank_now(&mut self) {
        let thr = self.settings.blank_threshold;
        let before = self.pages.len();
        self.pages.retain(|p| p.ink >= thr);
        let n = before - self.pages.len();
        self.selected_page = if self.pages.is_empty() { None } else { Some(0) };
        self.toast(tf!("{n} página(s) en blanco eliminadas", n), true);
    }

    fn output_dir(&self, prof: &Profile) -> PathBuf {
        let mut d = self.settings.output_dir.clone();
        if !prof.subfolder.trim().is_empty() {
            d = d.join(prof.subfolder.trim());
        }
        if self.settings.date_subfolders {
            let now = chrono::Local::now();
            d = d.join(now.format("%Y").to_string()).join(now.format("%m").to_string());
        }
        d
    }

    pub fn save_pages(&mut self) {
        let all: Vec<usize> = (0..self.pages.len()).collect();
        self.save_indices(all);
    }

    /// Une la página i y la siguiente en una sola hoja A4.
    pub fn two_on_one(&mut self, i: usize) {
        if i + 1 >= self.pages.len() {
            return;
        }
        let dpi = self.pages[i].dpi.max(self.pages[i + 1].dpi);
        let img = imaging::two_on_one(&self.pages[i].img, &self.pages[i + 1].img, dpi);
        let np = self.new_page(img, dpi);
        self.pages.remove(i + 1);
        self.pages[i] = np;
        self.selected_page = Some(i);
        self.toast(crate::i18n::tr("Dos páginas unidas en una hoja"), true);
    }

    pub fn save_indices(&mut self, idx: Vec<usize>) {
        if idx.is_empty() || self.saving {
            return;
        }
        self.saving = true;
        let prof = self.cur.clone();
        let dir = self.output_dir(&prof);
        let base = if self.save_name.trim().is_empty() {
            store::apply_pattern(&self.settings.name_pattern, &prof.name, 1)
        } else {
            store::apply_pattern(self.save_name.trim(), &prof.name, 1)
        };
        let quality = self.settings.jpeg_quality;
        let thr = self.settings.blank_threshold;
        let pages: Vec<(DynamicImage, f32, f32)> =
            idx.iter().filter_map(|&i| self.pages.get(i)).map(|p| (p.img.clone(), p.dpi, p.ink)).collect();
        let pname = prof.name.clone();
        self.spawn(move || Msg::Saved(save_job(&dir, &base, &prof, pages, quality, thr), pname));
    }

    /// Convierte páginas de la mesa en un PDF temporal y lo manda a la cola de impresión.
    pub fn send_pages_to_print(&mut self, idx: &[usize], print_now: bool) {
        let pages: Vec<pdf::PdfPage> = idx
            .iter()
            .filter_map(|&i| self.pages.get(i))
            .map(|p| pdf::PdfPage { image: &p.img, dpi: p.dpi, gray: self.cur.color != ColorMode::Color })
            .collect();
        if pages.is_empty() {
            return;
        }
        let name = format!("copia_{}.pdf", chrono::Local::now().format("%H%M%S"));
        let path = store::temp_dir().join("imprimir").join(&name);
        match pdf::write_pdf(&path, &pages, pdf::PageFit::A4, 85, "Copia") {
            Ok(()) => {
                self.add_to_queue(vec![path]);
                if print_now {
                    let i = self.queue.len() - 1;
                    for (j, it) in self.queue.iter_mut().enumerate() {
                        it.enabled = j == i;
                    }
                    self.start_printing();
                } else {
                    self.page = Page::Imprimir;
                }
            }
            Err(e) => self.toast(tf!("No se pudo preparar la impresión: {e}", e), false),
        }
    }

    // ------------------------------------------------------------ impresión

    pub fn add_to_queue(&mut self, files: Vec<PathBuf>) {
        for f in files {
            if f.is_dir() || self.queue.iter().any(|q| q.path == f && q.status == ItemStatus::Pendiente) {
                continue;
            }
            let md = std::fs::metadata(&f).ok();
            let ext = f.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            let pages = if ext == "pdf" { pdf::count_pages(&f) } else if ext.is_empty() { None } else { Some(1) };
            self.queue.push(PrintItem {
                name: f.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                ext,
                size: md.as_ref().map(|m| m.len()).unwrap_or(0),
                modified: md.and_then(|m| m.modified().ok()).unwrap_or(std::time::SystemTime::UNIX_EPOCH),
                pages,
                copies: 1,
                enabled: true,
                status: ItemStatus::Pendiente,
                path: f,
            });
        }
    }

    pub fn merge_images_to_pdf(&mut self) {
        let idx: Vec<usize> = self
            .queue
            .iter()
            .enumerate()
            .filter(|(_, q)| q.enabled && ["jpg", "jpeg", "png", "tif", "tiff", "bmp"].contains(&q.ext.as_str()))
            .map(|(i, _)| i)
            .collect();
        if idx.len() < 1 {
            self.toast(crate::i18n::tr("No hay imágenes marcadas en la cola"), false);
            return;
        }
        let imgs: Vec<DynamicImage> = idx.iter().filter_map(|&i| image::open(&self.queue[i].path).ok()).collect();
        let pages: Vec<pdf::PdfPage> = imgs.iter().map(|im| pdf::PdfPage { image: im, dpi: 150.0, gray: false }).collect();
        let path = store::temp_dir()
            .join("imprimir")
            .join(format!("imagenes_{}.pdf", chrono::Local::now().format("%H%M%S")));
        match pdf::write_pdf(&path, &pages, pdf::PageFit::A4, 90, "Imagenes") {
            Ok(()) => {
                let first = idx[0];
                for &i in idx.iter().rev() {
                    self.queue.remove(i);
                }
                self.add_to_queue(vec![path]);
                let it = self.queue.pop().unwrap();
                self.queue.insert(first.min(self.queue.len()), it);
                self.toast(tf!("{} imágenes unidas en un PDF (una por hoja)", imgs.len()), true);
            }
            Err(e) => self.toast(e, false),
        }
    }

    pub fn sort_queue(&mut self, mode: &str) {
        match mode {
            "nombre" => self.queue.sort_by_key(|q| q.name.to_lowercase()),
            "fecha" => self.queue.sort_by_key(|q| q.modified),
            "tipo" => self.queue.sort_by(|a, b| a.ext.cmp(&b.ext).then(a.name.cmp(&b.name))),
            "tamaño" => self.queue.sort_by_key(|q| q.size),
            "paginas" => self.queue.sort_by_key(|q| q.pages.unwrap_or(0)),
            "invertir" => self.queue.reverse(),
            _ => {}
        }
    }

    pub fn start_printing(&mut self) {
        if self.printing {
            return;
        }
        let items: Vec<(usize, PathBuf, String, u32)> = self
            .queue
            .iter()
            .enumerate()
            .filter(|(_, q)| q.enabled && !matches!(q.status, ItemStatus::Enviado(_)))
            .map(|(i, q)| (i, q.path.clone(), q.name.clone(), q.copies))
            .collect();
        if items.is_empty() {
            self.toast(crate::i18n::tr("No hay archivos pendientes marcados para imprimir"), false);
            return;
        }
        let direct = self.print_target.is_empty();
        let uri = self.ipp_info.as_ref().map(|i| i.uri.clone());
        let formats = self.ipp_info.as_ref().map(|i| i.formats.clone()).unwrap_or_default();
        if direct && uri.is_none() {
            self.toast(crate::i18n::tr("La impresión directa necesita la impresora conectada por red (Ajustes › dirección IP)."), false);
            return;
        }
        if self.printers.is_empty() && !direct {
            self.toast(crate::i18n::tr("No hay colas de impresión en el sistema. Usa «Directa por red»."), false);
            return;
        }
        for (i, ..) in &items {
            self.queue[*i].status = ItemStatus::Enviando;
        }
        self.printing = true;
        let target = self.print_target.clone();
        let opts = self.opts.clone();
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        std::thread::spawn(move || {
            for (i, path, name, copies) in items {
                let mut o = opts.clone();
                o.copies = copies.max(1) * opts.copies.max(1);
                let r = if direct {
                    print_direct(uri.as_deref().unwrap_or_default(), &formats, &path, &name, &o)
                } else {
                    system::print_file(&target, &path, &name, &o)
                };
                let _ = tx.send(Msg::PrintItem(i, r));
                ctx.request_repaint();
            }
            let _ = tx.send(Msg::PrintFinished);
            ctx.request_repaint();
        });
    }

    pub fn print_test_page(&mut self) {
        let img = imaging::sample_page(0);
        let path = store::temp_dir().join("imprimir").join("pagina_de_prueba.pdf");
        match pdf::write_pdf(&path, &[pdf::PdfPage { image: &img, dpi: 100.0, gray: true }], pdf::PageFit::A4, 85, "Prueba") {
            Ok(()) => {
                self.add_to_queue(vec![path]);
                let n = self.queue.len() - 1;
                for (j, it) in self.queue.iter_mut().enumerate() {
                    it.enabled = j == n;
                }
                self.start_printing();
            }
            Err(e) => self.toast(e, false),
        }
    }

    // ------------------------------------------------------------ archivos

    pub fn refresh_files(&mut self) {
        if self.demo {
            return;
        }
        let mut v = Vec::new();
        if let Ok(rd) = std::fs::read_dir(&self.files_dir) {
            for e in rd.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if name.starts_with('.') {
                    continue;
                }
                if let Ok(md) = e.metadata() {
                    v.push(FileEntry {
                        path: e.path(),
                        is_dir: md.is_dir(),
                        size: md.len(),
                        modified: md.modified().unwrap_or(std::time::SystemTime::UNIX_EPOCH),
                    });
                }
            }
        }
        self.files = v;
        self.sort_files();
    }

    pub fn sort_files(&mut self) {
        let mode = self.files_sort;
        self.files.sort_by(|a, b| {
            b.is_dir.cmp(&a.is_dir).then_with(|| match mode {
                1 => b.modified.cmp(&a.modified),
                2 => b.size.cmp(&a.size),
                3 => a.path.extension().cmp(&b.path.extension()),
                _ => a.path.file_name().map(|s| s.to_ascii_lowercase()).cmp(&b.path.file_name().map(|s| s.to_ascii_lowercase())),
            })
        });
    }

    pub fn handle_pick(&mut self, r: PickResult) {
        match r {
            PickResult::Files(Purpose::AddToPrint, f) => {
                let n = f.len();
                self.add_to_queue(f);
                self.toast(tf!("{n} archivo(s) añadidos a la cola", n), true);
            }
            PickResult::Files(_, f) => self.import_images(f),
            PickResult::Folder(d) => {
                self.settings.output_dir = d.clone();
                self.files_dir = d;
                self.save_settings();
                self.refresh_files();
            }
        }
    }

    pub fn handle_dropped(&mut self, files: Vec<PathBuf>) {
        if files.is_empty() {
            return;
        }
        let images: Vec<PathBuf> = files.iter().filter(|f| crate::ui::is_image(f)).cloned().collect();
        if self.page == Page::Escanear && images.len() == files.len() {
            self.import_images(images);
        } else {
            let n = files.len();
            self.add_to_queue(files);
            self.page = Page::Imprimir;
            self.toast(tf!("{n} archivo(s) añadidos a la cola de impresión", n), true);
        }
    }
}

fn parent_of(p: &str) -> String {
    Path::new(p).parent().map(|d| d.display().to_string()).unwrap_or_default()
}

fn unique(path: PathBuf) -> PathBuf {
    if !path.exists() {
        return path;
    }
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let ext = path.extension().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let dir = path.parent().map(|p| p.to_path_buf()).unwrap_or_default();
    for n in 2.. {
        let p = dir.join(format!("{stem} ({n}).{ext}"));
        if !p.exists() {
            return p;
        }
    }
    path
}

fn save_job(
    dir: &Path,
    base: &str,
    prof: &Profile,
    pages: Vec<(DynamicImage, f32, f32)>,
    quality: u8,
    blank_thr: f32,
) -> Result<Vec<PathBuf>, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("No se puede crear la carpeta {}: {e}", dir.display()))?;
    // agrupar: separar documentos en cada hoja en blanco
    let mut groups: Vec<Vec<(DynamicImage, f32)>> = vec![Vec::new()];
    for (img, dpi, ink) in pages {
        if prof.split_on_blank && ink < blank_thr {
            if !groups.last().unwrap().is_empty() {
                groups.push(Vec::new());
            }
            continue;
        }
        groups.last_mut().unwrap().push((img, dpi));
    }
    groups.retain(|g| !g.is_empty());
    if groups.is_empty() {
        return Err("Todas las páginas están en blanco".into());
    }
    // color y resolución al guardar
    let target_dpi = prof.out_dpi as f32;
    for g in groups.iter_mut() {
        for (img, dpi) in g.iter_mut() {
            if target_dpi > 0.0 && *dpi > target_dpi * 1.05 {
                let k = target_dpi / *dpi;
                let (nw, nh) = (((img.width() as f32) * k).round().max(1.0) as u32, ((img.height() as f32) * k).round().max(1.0) as u32);
                *img = img.resize_exact(nw, nh, image::imageops::FilterType::Lanczos3);
                *dpi = target_dpi;
            }
            match prof.out_tone {
                store::OutTone::Igual => {}
                store::OutTone::Gris => *img = DynamicImage::ImageLuma8(img.to_luma8()),
                store::OutTone::BlancoNegro => {
                    let mut l = img.to_luma8();
                    for p in l.pixels_mut() {
                        p.0[0] = if p.0[0] < 160 { 0 } else { 255 };
                    }
                    *img = DynamicImage::ImageLuma8(l);
                }
            }
        }
    }
    let quality = prof.out_size.quality(quality);
    let lay = pdf::Layout { margin_mm: prof.pdf_margin, fill: prof.pdf_fill, orient: prof.pdf_orient };
    let multi = groups.len() > 1;
    let gray = match prof.out_tone {
        store::OutTone::Igual => prof.color != ColorMode::Color,
        _ => true,
    };
    let mut out = Vec::new();
    for (gi, g) in groups.iter().enumerate() {
        let name = if multi { format!("{base}_doc{:02}", gi + 1) } else { base.to_string() };
        match prof.format {
            OutFormat::PdfMulti => {
                let pp: Vec<pdf::PdfPage> = g.iter().map(|(i, d)| pdf::PdfPage { image: i, dpi: *d, gray }).collect();
                let p = unique(dir.join(format!("{name}.pdf")));
                pdf::write_pdf_ex(&p, &pp, prof.fit, quality, &name, lay)?;
                out.push(p);
            }
            OutFormat::PdfPorPagina => {
                for (pi, (i, d)) in g.iter().enumerate() {
                    let p = unique(dir.join(format!("{name}_p{:03}.pdf", pi + 1)));
                    pdf::write_pdf_ex(&p, &[pdf::PdfPage { image: i, dpi: *d, gray }], prof.fit, quality, &name, lay)?;
                    out.push(p);
                }
            }
            OutFormat::Jpeg | OutFormat::Png | OutFormat::Tiff => {
                let ext = match prof.format {
                    OutFormat::Jpeg => "jpg",
                    OutFormat::Png => "png",
                    _ => "tif",
                };
                for (pi, (i, _)) in g.iter().enumerate() {
                    let fname = if g.len() == 1 { format!("{name}.{ext}") } else { format!("{name}_p{:03}.{ext}", pi + 1) };
                    let p = unique(dir.join(fname));
                    if prof.format == OutFormat::Jpeg {
                        let f = std::fs::File::create(&p).map_err(|e| e.to_string())?;
                        let mut w = std::io::BufWriter::new(f);
                        let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut w, quality);
                        if gray {
                            i.to_luma8().write_with_encoder(enc).map_err(|e| e.to_string())?;
                        } else {
                            i.to_rgb8().write_with_encoder(enc).map_err(|e| e.to_string())?;
                        }
                    } else if gray {
                        i.to_luma8().save(&p).map_err(|e| e.to_string())?;
                    } else {
                        i.to_rgb8().save(&p).map_err(|e| e.to_string())?;
                    }
                    out.push(p);
                }
            }
        }
    }
    Ok(out)
}

fn print_direct(uri: &str, formats: &[String], path: &Path, name: &str, o: &system::PrintOptions) -> Result<String, String> {
    let mut mime = ipp::mime_for(path).to_string();
    let mut data = std::fs::read(path).map_err(|e| e.to_string())?;
    let supports = |m: &str| formats.is_empty() || formats.iter().any(|f| f == m.split(';').next().unwrap_or(m).trim());
    if !supports(&mime) {
        if mime.starts_with("image/") || path.extension().map(|e| e == "tif" || e == "tiff" || e == "bmp").unwrap_or(false) {
            if supports("image/jpeg") {
                let img = image::open(path).map_err(|e| e.to_string())?;
                let mut buf = Vec::new();
                img.to_rgb8()
                    .write_with_encoder(image::codecs::jpeg::JpegEncoder::new_with_quality(&mut buf, 92))
                    .map_err(|e| e.to_string())?;
                data = buf;
                mime = "image/jpeg".into();
            } else if supports("application/pdf") {
                let img = image::open(path).map_err(|e| e.to_string())?;
                let tmp = store::temp_dir().join("imprimir").join("conv.pdf");
                pdf::write_pdf(&tmp, &[pdf::PdfPage { image: &img, dpi: 150.0, gray: !o.color }], pdf::PageFit::A4, 90, name)?;
                data = std::fs::read(&tmp).map_err(|e| e.to_string())?;
                mime = "application/pdf".into();
            }
        }
        if !supports(&mime) {
            return Err(format!(
                "La impresora no acepta «{mime}» por red. Imprime este archivo con la cola del sistema."
            ));
        }
    }
    let range = o.pages.split(',').next().and_then(|r| {
        let mut it = r.split('-');
        let a: u32 = it.next()?.trim().parse().ok()?;
        let b: u32 = it.next().and_then(|x| x.trim().parse().ok()).unwrap_or(a);
        Some((a, b))
    });
    let job = ipp::DirectJob {
        copies: o.copies,
        sides: o.duplex.ipp().into(),
        color: if o.color { "color".into() } else { "monochrome".into() },
        media: system::paper_ipp(&o.paper).into(),
        page_ranges: range,
        orientation: if o.landscape { Some(4) } else { None },
        quality: if o.quality_high { Some(5) } else { None },
    };
    ipp::print_job(uri, name, &mime, &data, &job).map(|id| id.to_string())
}
