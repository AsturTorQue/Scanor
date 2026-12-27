//! Ajustes, perfiles de escaneo e historial guardados en la carpeta de configuración del usuario.

use crate::pdf::PageFit;
use crate::system::Duplex;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ColorMode {
    Color,
    Gris,
    BlancoNegro,
}

impl ColorMode {
    pub const ALL: [ColorMode; 3] = [ColorMode::Color, ColorMode::Gris, ColorMode::BlancoNegro];
    pub fn label(&self) -> &'static str {
        crate::i18n::tr(match self {
            ColorMode::Color => "Color",
            ColorMode::Gris => "Escala de grises",
            ColorMode::BlancoNegro => "Blanco y negro",
        })
    }
    pub fn escl(&self) -> &'static str {
        match self {
            ColorMode::Color => "RGB24",
            ColorMode::Gris => "Grayscale8",
            ColorMode::BlancoNegro => "BlackAndWhite1",
        }
    }
    pub fn sane(&self) -> &'static str {
        match self {
            ColorMode::Color => "Color",
            ColorMode::Gris => "Gray",
            ColorMode::BlancoNegro => "Lineart",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
    Cristal,
    Alimentador,
    AlimentadorDobleCara,
}

impl Source {
    pub const ALL: [Source; 3] = [Source::Cristal, Source::Alimentador, Source::AlimentadorDobleCara];
    pub fn label(&self) -> &'static str {
        crate::i18n::tr(match self {
            Source::Cristal => "Cristal (plano)",
            Source::Alimentador => "Alimentador (ADF)",
            Source::AlimentadorDobleCara => "Alimentador a doble cara manual",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum OutFormat {
    PdfMulti,
    PdfPorPagina,
    Jpeg,
    Png,
    Tiff,
}

impl OutFormat {
    pub const ALL: [OutFormat; 5] =
        [OutFormat::PdfMulti, OutFormat::PdfPorPagina, OutFormat::Jpeg, OutFormat::Png, OutFormat::Tiff];
    pub fn label(&self) -> &'static str {
        crate::i18n::tr(match self {
            OutFormat::PdfMulti => "PDF (un archivo con todas las páginas)",
            OutFormat::PdfPorPagina => "PDF (un archivo por página)",
            OutFormat::Jpeg => "Imágenes JPG",
            OutFormat::Png => "Imágenes PNG",
            OutFormat::Tiff => "Imágenes TIFF",
        })
    }
    pub fn short(&self) -> &'static str {
        crate::i18n::tr(match self {
            OutFormat::PdfMulti => "PDF",
            OutFormat::PdfPorPagina => "PDF x pág.",
            OutFormat::Jpeg => "JPG",
            OutFormat::Png => "PNG",
            OutFormat::Tiff => "TIFF",
        })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub name: String,
    pub dpi: u32,
    pub color: ColorMode,
    pub source: Source,
    pub format: OutFormat,
    pub subfolder: String,
    pub auto_levels: bool,
    pub auto_crop: bool,
    pub remove_blank: bool,
    pub split_on_blank: bool,
    pub fit: PageFit,
    pub save_immediately: bool,
    pub area: String,
    /// Color al guardar.
    pub out_tone: OutTone,
    /// Resolución al guardar (0 = la del escaneo).
    pub out_dpi: u32,
    /// Tamaño / calidad del archivo.
    pub out_size: OutSize,
    /// Margen del PDF en mm.
    pub pdf_margin: f32,
    /// Ampliar las imágenes pequeñas para llenar la hoja.
    pub pdf_fill: bool,
    pub pdf_orient: crate::pdf::Orient,
    /// Qué hacer al terminar de guardar.
    pub after_save: AfterSave,
    /// Mandar también a imprimir lo guardado.
    pub print_after_save: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OutTone {
    /// Como se escaneó.
    #[default]
    Igual,
    Gris,
    BlancoNegro,
}

impl OutTone {
    pub const ALL: [OutTone; 3] = [OutTone::Igual, OutTone::Gris, OutTone::BlancoNegro];
    pub fn label(&self) -> &'static str {
        crate::i18n::tr(match self {
            OutTone::Igual => "Como se escaneó",
            OutTone::Gris => "Escala de grises",
            OutTone::BlancoNegro => "Blanco y negro",
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum OutSize {
    /// Calidad de Ajustes.
    #[default]
    Normal,
    Maxima,
    Compacto,
}

impl OutSize {
    pub const ALL: [OutSize; 3] = [OutSize::Maxima, OutSize::Normal, OutSize::Compacto];
    pub fn label(&self) -> &'static str {
        crate::i18n::tr(match self {
            OutSize::Maxima => "Máxima calidad",
            OutSize::Normal => "Normal",
            OutSize::Compacto => "Compacto",
        })
    }
    pub fn quality(&self, normal: u8) -> u8 {
        match self {
            OutSize::Maxima => 98,
            OutSize::Normal => normal,
            OutSize::Compacto => 70,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum AfterSave {
    #[default]
    Nada,
    AbrirArchivo,
    AbrirCarpeta,
}

impl AfterSave {
    pub const ALL: [AfterSave; 3] = [AfterSave::Nada, AfterSave::AbrirArchivo, AfterSave::AbrirCarpeta];
    pub fn label(&self) -> &'static str {
        crate::i18n::tr(match self {
            AfterSave::Nada => "Nada",
            AfterSave::AbrirArchivo => "Abrir el archivo",
            AfterSave::AbrirCarpeta => "Abrir la carpeta",
        })
    }
}

pub const AREAS: [&str; 4] = ["A4", "Carta", "Oficio", "Máximo"];

/// Tamaño del área de escaneo en 1/300 de pulgada.
pub fn area_300(area: &str) -> (u32, u32) {
    match area {
        "Carta" => (2550, 3300),
        "Oficio" => (2550, 4200),
        "Máximo" => (2550, 4200),
        _ => (2480, 3508),
    }
}

impl Default for Profile {
    fn default() -> Self {
        Profile {
            name: "Documento".into(),
            dpi: 300,
            color: ColorMode::Color,
            source: Source::Cristal,
            format: OutFormat::PdfMulti,
            subfolder: "Documentos".into(),
            auto_levels: true,
            auto_crop: false,
            remove_blank: true,
            split_on_blank: false,
            fit: PageFit::A4,
            save_immediately: false,
            area: "A4".into(),
            out_tone: OutTone::Igual,
            out_dpi: 0,
            out_size: OutSize::Normal,
            pdf_margin: 5.0,
            pdf_fill: true,
            pdf_orient: crate::pdf::Orient::Auto,
            after_save: AfterSave::Nada,
            print_after_save: false,
        }
    }
}

pub fn default_profiles() -> Vec<Profile> {
    vec![
        Profile::default(),
        Profile {
            name: "Varias hojas (ADF)".into(),
            source: Source::Alimentador,
            subfolder: "Documentos".into(),
            ..Profile::default()
        },
        Profile {
            name: "Foto".into(),
            dpi: 600,
            color: ColorMode::Color,
            format: OutFormat::Jpeg,
            subfolder: "Fotos".into(),
            auto_levels: false,
            auto_crop: true,
            remove_blank: false,
            fit: PageFit::Natural,
            ..Profile::default()
        },
        Profile {
            name: "Recibo / ticket".into(),
            dpi: 200,
            color: ColorMode::BlancoNegro,
            subfolder: "Recibos".into(),
            auto_crop: true,
            fit: PageFit::Natural,
            save_immediately: true,
            ..Profile::default()
        },
        Profile {
            name: "Lote con separadores".into(),
            dpi: 200,
            source: Source::Alimentador,
            subfolder: "Lotes".into(),
            split_on_blank: true,
            remove_blank: false,
            save_immediately: true,
            ..Profile::default()
        },
    ]
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub printer_host: String,
    pub default_queue: String,
    pub output_dir: PathBuf,
    pub name_pattern: String,
    pub date_subfolders: bool,
    pub open_after_save: bool,
    pub dark: bool,
    pub jpeg_quality: u8,
    /// Escanear al doble de resolución y reducir (menos artefactos).
    pub scan_detail: bool,
    /// Ya se pasaron los perfiles en grises a color (por defecto desde esta versión).
    #[serde(default)]
    pub color_default_done: bool,
    pub blank_threshold: f32,
    pub profiles: Vec<Profile>,
    pub direct_ipp: bool,
    pub print_duplex: Duplex,
    pub print_color: bool,
    pub print_paper: String,
    pub reverse_order: bool,
    pub ui_scale: f32,
    pub theme: String,
    pub lang: String,
}

impl Default for Settings {
    fn default() -> Self {
        let base = dirs::document_dir()
            .or_else(dirs::home_dir)
            .unwrap_or_else(|| PathBuf::from("."))
            .join("Escaneos");
        Settings {
            printer_host: String::new(),
            default_queue: String::new(),
            output_dir: base,
            name_pattern: "{perfil}_{fecha}_{hora}".into(),
            date_subfolders: true,
            open_after_save: false,
            dark: true,
            jpeg_quality: 95,
            scan_detail: true,
            color_default_done: true,
            blank_threshold: 0.4,
            profiles: default_profiles(),
            direct_ipp: false,
            print_duplex: Duplex::Simple,
            print_color: false,
            print_paper: "A4".into(),
            reverse_order: false,
            ui_scale: 1.0,
            theme: "oscuro".into(),
            lang: "es".into(),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub when: String,
    pub kind: String,
    pub detail: String,
    pub path: String,
    pub ok: bool,
}

pub fn config_dir() -> PathBuf {
    dirs::config_dir().unwrap_or_else(|| PathBuf::from(".")).join("estudio-impresion")
}

pub fn temp_dir() -> PathBuf {
    std::env::temp_dir().join("estudio-impresion")
}

pub fn load_settings() -> Settings {
    std::fs::read_to_string(config_dir().join("ajustes.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
        .map(|mut s| {
            // el antiguo valor por defecto (85) dejaba artefactos visibles a 600 ppp
            if s.jpeg_quality == 85 {
                s.jpeg_quality = 95;
            }
            if !s.color_default_done {
                for p in s.profiles.iter_mut().filter(|p| p.color == ColorMode::Gris) {
                    p.color = ColorMode::Color;
                }
                s.color_default_done = true;
            }
            s
        })
        .unwrap_or_default()
}

pub fn save_settings(s: &Settings) {
    let _ = std::fs::create_dir_all(config_dir());
    if let Ok(t) = serde_json::to_string_pretty(s) {
        let _ = std::fs::write(config_dir().join("ajustes.json"), t);
    }
}

pub fn load_history() -> Vec<HistoryEntry> {
    std::fs::read_to_string(config_dir().join("historial.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_history(h: &[HistoryEntry]) {
    let _ = std::fs::create_dir_all(config_dir());
    let keep = if h.len() > 1000 { &h[h.len() - 1000..] } else { h };
    if let Ok(t) = serde_json::to_string_pretty(keep) {
        let _ = std::fs::write(config_dir().join("historial.json"), t);
    }
}

/// Aplica la plantilla de nombre: {perfil} {fecha} {hora} {n} {año} {mes} {dia}
pub fn apply_pattern(pattern: &str, profile: &str, n: usize) -> String {
    let now = chrono::Local::now();
    let s = pattern
        .replace("{perfil}", profile)
        .replace("{fecha}", &now.format("%Y-%m-%d").to_string())
        .replace("{hora}", &now.format("%H-%M-%S").to_string())
        .replace("{año}", &now.format("%Y").to_string())
        .replace("{mes}", &now.format("%m").to_string())
        .replace("{dia}", &now.format("%d").to_string())
        .replace("{n}", &format!("{n:03}"));
    s.chars()
        .map(|c| if "/\\:*?\"<>|".contains(c) { '_' } else { c })
        .collect::<String>()
        .trim()
        .to_string()
}
