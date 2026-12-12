//! Generador de PDF propio: une páginas escaneadas o imágenes en un PDF.

use image::{DynamicImage, ImageEncoder};
use std::io::Write;
use std::path::Path;

#[derive(Clone, Copy, PartialEq, Eq, Debug, serde::Serialize, serde::Deserialize)]
pub enum PageFit {
    /// Tamaño real según la resolución del escaneo.
    Natural,
    /// Centrar en una hoja A4.
    A4,
    /// Centrar en una hoja Carta.
    Letter,
    /// Centrar en una hoja A5.
    A5,
    /// Centrar en una hoja Oficio (Legal).
    Legal,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, serde::Serialize, serde::Deserialize)]
pub enum Orient {
    /// Según la forma de cada página.
    #[default]
    Auto,
    Vertical,
    Horizontal,
}

/// Cómo se coloca cada imagen en la hoja del PDF.
#[derive(Clone, Copy, Debug)]
pub struct Layout {
    /// Margen alrededor de la imagen, en milímetros.
    pub margin_mm: f32,
    /// Ampliar las imágenes pequeñas para llenar la hoja.
    pub fill: bool,
    pub orient: Orient,
}

impl Default for Layout {
    fn default() -> Self {
        Layout { margin_mm: 5.0, fill: true, orient: Orient::Auto }
    }
}

pub struct PdfPage<'a> {
    pub image: &'a DynamicImage,
    pub dpi: f32,
    pub gray: bool,
}

fn jpeg(img: &DynamicImage, gray: bool, quality: u8) -> Result<(Vec<u8>, u32, u32, bool), String> {
    let mut out = Vec::new();
    let enc = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut out, quality);
    if gray {
        let g = img.to_luma8();
        enc.write_image(g.as_raw(), g.width(), g.height(), image::ExtendedColorType::L8)
            .map_err(|e| e.to_string())?;
        Ok((out, g.width(), g.height(), true))
    } else {
        let c = img.to_rgb8();
        enc.write_image(c.as_raw(), c.width(), c.height(), image::ExtendedColorType::Rgb8)
            .map_err(|e| e.to_string())?;
        Ok((out, c.width(), c.height(), false))
    }
}

/// Texto PDF en UTF-16BE (admite acentos, ñ y cualquier idioma).
fn esc(s: &str) -> String {
    let mut hex = String::from("<FEFF");
    for u in s.encode_utf16() {
        hex.push_str(&format!("{u:04X}"));
    }
    hex.push('>');
    hex
}

pub fn write_pdf(path: &Path, pages: &[PdfPage], fit: PageFit, quality: u8, title: &str) -> Result<(), String> {
    write_pdf_ex(path, pages, fit, quality, title, Layout::default())
}

pub fn write_pdf_ex(path: &Path, pages: &[PdfPage], fit: PageFit, quality: u8, title: &str, lay: Layout) -> Result<(), String> {
    if pages.is_empty() {
        return Err("No hay páginas para guardar".into());
    }
    let mut objects: Vec<Vec<u8>> = Vec::new(); // objeto n = índice + 1
    // 1: catálogo, 2: árbol de páginas, 3: info. Después, por página: page, contents, image.
    objects.push(Vec::new());
    objects.push(Vec::new());
    let now = chrono::Local::now().format("D:%Y%m%d%H%M%S").to_string();
    objects.push(
        format!("<< /Title {} /Producer {} /CreationDate ({now}) >>", esc(title), esc("Scanor")).into_bytes(),
    );
    let mut kids = Vec::new();
    for (i, p) in pages.iter().enumerate() {
        let (data, w, h, gray) = jpeg(p.image, p.gray, quality)?;
        let base = 4 + i * 3;
        let (page_id, content_id, img_id) = (base, base + 1, base + 2);
        kids.push(format!("{page_id} 0 R"));
        let iw = w as f32 / p.dpi.max(1.0) * 72.0;
        let ih = h as f32 / p.dpi.max(1.0) * 72.0;
        let sheet = match fit {
            PageFit::Natural => None,
            PageFit::A4 => Some((595.28, 841.89)),
            PageFit::Letter => Some((612.0, 792.0)),
            PageFit::A5 => Some((419.53, 595.28)),
            PageFit::Legal => Some((612.0, 1008.0)),
        };
        let m = lay.margin_mm.max(0.0) * 72.0 / 25.4;
        let (pw, ph, scale) = match sheet {
            None => (iw + 2.0 * m, ih + 2.0 * m, 1.0),
            Some((sw, sh)) => {
                let land = match lay.orient {
                    Orient::Auto => iw > ih,
                    Orient::Vertical => false,
                    Orient::Horizontal => true,
                };
                let (pw, ph) = if land { (sh, sw) } else { (sw, sh) };
                let (aw, ah) = ((pw - 2.0 * m).max(10.0), (ph - 2.0 * m).max(10.0));
                let full = (aw / iw).min(ah / ih);
                let scale = if lay.fill { full } else { full.min(1.0) };
                (pw, ph, scale)
            }
        };
        let (dw, dh) = (iw * scale, ih * scale);
        let (x, y) = ((pw - dw) / 2.0, (ph - dh) / 2.0);
        objects.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {pw:.2} {ph:.2}] /Resources << /XObject << /Im{i} {img_id} 0 R >> >> /Contents {content_id} 0 R >>"
            )
            .into_bytes(),
        );
        let stream = format!("q {dw:.3} 0 0 {dh:.3} {x:.3} {y:.3} cm /Im{i} Do Q");
        objects.push(format!("<< /Length {} >>\nstream\n{stream}\nendstream", stream.len()).into_bytes());
        let mut img = format!(
            "<< /Type /XObject /Subtype /Image /Width {w} /Height {h} /ColorSpace /{} /BitsPerComponent 8 /Filter /DCTDecode /Length {} >>\nstream\n",
            if gray { "DeviceGray" } else { "DeviceRGB" },
            data.len()
        )
        .into_bytes();
        img.extend_from_slice(&data);
        img.extend_from_slice(b"\nendstream");
        objects.push(img);
    }
    objects[0] = b"<< /Type /Catalog /Pages 2 0 R >>".to_vec();
    objects[1] = format!("<< /Type /Pages /Kids [{}] /Count {} >>", kids.join(" "), pages.len()).into_bytes();

    let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
    let mut offsets = Vec::new();
    for (i, o) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        out.extend_from_slice(o);
        out.extend_from_slice(b"\nendobj\n");
    }
    let xref = out.len();
    out.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).as_bytes());
    for off in offsets {
        out.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    out.extend_from_slice(
        format!("trailer\n<< /Size {} /Root 1 0 R /Info 3 0 R >>\nstartxref\n{xref}\n%%EOF\n", objects.len() + 1).as_bytes(),
    );
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let mut f = std::fs::File::create(path).map_err(|e| format!("No se puede crear {}: {e}", path.display()))?;
    f.write_all(&out).map_err(|e| e.to_string())?;
    Ok(())
}

/// Cuenta páginas de un PDF de forma aproximada (sin descomprimir).
pub fn count_pages(path: &Path) -> Option<usize> {
    let data = std::fs::read(path).ok()?;
    let needle = b"/Type";
    let mut n = 0;
    let mut i = 0;
    while i + 12 < data.len() {
        if &data[i..i + 5] == needle {
            let mut j = i + 5;
            while j < data.len() && (data[j] == b' ' || data[j] == b'\n' || data[j] == b'\r') {
                j += 1;
            }
            if data[j..].starts_with(b"/Page") && !data[j..].starts_with(b"/Pages") {
                n += 1;
            }
        }
        i += 1;
    }
    if n == 0 { None } else { Some(n) }
}
