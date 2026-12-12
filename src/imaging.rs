//! Retoque de páginas: girar, recortar bordes, blanco y negro, contraste,
//! detección de páginas en blanco.

use image::{DynamicImage, GrayImage, Luma};

pub fn rotate(img: &DynamicImage, quarter_turns: i32) -> DynamicImage {
    match quarter_turns.rem_euclid(4) {
        1 => img.rotate90(),
        2 => img.rotate180(),
        3 => img.rotate270(),
        _ => img.clone(),
    }
}

/// Estira el histograma para que el fondo quede blanco y el texto negro.
pub fn auto_levels(img: &DynamicImage) -> DynamicImage {
    let g = img.to_luma8();
    let mut hist = [0u64; 256];
    for p in g.pixels() {
        hist[p[0] as usize] += 1;
    }
    let total: u64 = hist.iter().sum();
    let cut = total / 100;
    let mut lo = 0usize;
    let mut acc = 0;
    while lo < 255 && acc + hist[lo] < cut {
        acc += hist[lo];
        lo += 1;
    }
    let mut hi = 255usize;
    acc = 0;
    while hi > 0 && acc + hist[hi] < cut {
        acc += hist[hi];
        hi -= 1;
    }
    if hi <= lo + 10 {
        return img.clone();
    }
    let (lo, hi) = (lo as f32, hi as f32);
    let mut rgb = img.to_rgb8();
    for p in rgb.pixels_mut() {
        for c in p.0.iter_mut() {
            *c = (((*c as f32 - lo) / (hi - lo)) * 255.0).clamp(0.0, 255.0) as u8;
        }
    }
    DynamicImage::ImageRgb8(rgb)
}

pub fn grayscale(img: &DynamicImage) -> DynamicImage {
    DynamicImage::ImageLuma8(img.to_luma8())
}

/// Blanco y negro con umbral automático (Otsu).
pub fn black_white(img: &DynamicImage) -> DynamicImage {
    let g = img.to_luma8();
    let t = otsu(&g);
    let bw = GrayImage::from_fn(g.width(), g.height(), |x, y| {
        if g.get_pixel(x, y)[0] > t { Luma([255]) } else { Luma([0]) }
    });
    DynamicImage::ImageLuma8(bw)
}

fn otsu(g: &GrayImage) -> u8 {
    let mut hist = [0f64; 256];
    for p in g.pixels() {
        hist[p[0] as usize] += 1.0;
    }
    let total: f64 = hist.iter().sum();
    let sum: f64 = hist.iter().enumerate().map(|(i, h)| i as f64 * h).sum();
    let (mut sum_b, mut w_b, mut best, mut thr) = (0.0, 0.0, 0.0, 128u8);
    for (t, h) in hist.iter().enumerate() {
        w_b += h;
        if w_b == 0.0 {
            continue;
        }
        let w_f = total - w_b;
        if w_f == 0.0 {
            break;
        }
        sum_b += t as f64 * h;
        let m_b = sum_b / w_b;
        let m_f = (sum - sum_b) / w_f;
        let between = w_b * w_f * (m_b - m_f).powi(2);
        if between > best {
            best = between;
            thr = t as u8;
        }
    }
    thr
}

pub fn adjust(img: &DynamicImage, brightness: i32, contrast: f32) -> DynamicImage {
    let mut out = img.clone();
    if contrast != 0.0 {
        out = out.adjust_contrast(contrast);
    }
    if brightness != 0 {
        out = out.brighten(brightness);
    }
    out
}

/// Recorta los márgenes uniformes (bordes blancos u oscuros de la tapa del escáner).
pub fn auto_crop(img: &DynamicImage) -> DynamicImage {
    let g = img.to_luma8();
    let (w, h) = g.dimensions();
    if w < 20 || h < 20 {
        return img.clone();
    }
    let bg = g.get_pixel(2, 2)[0] as i32;
    let differs = |x: u32, y: u32| (g.get_pixel(x, y)[0] as i32 - bg).abs() > 40;
    let row_has = |y: u32| (0..w).step_by(2).filter(|&x| differs(x, y)).count() > (w as usize / 200).max(2);
    let col_has = |x: u32| (0..h).step_by(2).filter(|&y| differs(x, y)).count() > (h as usize / 200).max(2);
    let top = (0..h).find(|&y| row_has(y)).unwrap_or(0);
    let bottom = (0..h).rev().find(|&y| row_has(y)).unwrap_or(h - 1);
    let left = (0..w).find(|&x| col_has(x)).unwrap_or(0);
    let right = (0..w).rev().find(|&x| col_has(x)).unwrap_or(w - 1);
    if right <= left + 10 || bottom <= top + 10 {
        return img.clone();
    }
    let pad = (w.min(h) / 100).max(4);
    let l = left.saturating_sub(pad);
    let t = top.saturating_sub(pad);
    let r = (right + pad).min(w - 1);
    let b = (bottom + pad).min(h - 1);
    img.crop_imm(l, t, r - l + 1, b - t + 1)
}

/// Porcentaje aproximado de "tinta" en la página (0..100). Por debajo de ~0,3 se considera en blanco.
pub fn ink_ratio(img: &DynamicImage) -> f32 {
    let small = img.thumbnail(400, 400).to_luma8();
    let (w, h) = small.dimensions();
    // ignora un margen del 4% para no contar sombras del borde
    let mx = w / 25;
    let my = h / 25;
    let mut dark = 0u32;
    let mut n = 0u32;
    for y in my..h.saturating_sub(my) {
        for x in mx..w.saturating_sub(mx) {
            n += 1;
            if small.get_pixel(x, y)[0] < 160 {
                dark += 1;
            }
        }
    }
    if n == 0 {
        return 0.0;
    }
    dark as f32 * 100.0 / n as f32
}

/// Página de prueba para probar las herramientas sin escáner conectado.
pub fn sample_page(n: usize) -> DynamicImage {
    let (w, h) = (850u32, 1100u32);
    let mut img = image::RgbImage::from_pixel(w, h, image::Rgb([250, 250, 247]));
    let accent = [
        image::Rgb([52, 120, 220]),
        image::Rgb([40, 160, 110]),
        image::Rgb([220, 120, 40]),
        image::Rgb([150, 80, 200]),
    ][n % 4];
    for y in 70..150 {
        for x in 70..(w - 70) {
            img.put_pixel(x, y, accent);
        }
    }
    let mut seed = 17u32 + n as u32 * 31;
    let mut y = 200;
    while y < h - 120 {
        seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
        let len = 300 + (seed >> 16) % 400;
        for yy in y..y + 12 {
            for x in 70..(70 + len).min(w - 70) {
                img.put_pixel(x, yy, image::Rgb([60, 60, 66]));
            }
        }
        y += if (seed >> 8) % 7 == 0 { 54 } else { 30 };
    }
    DynamicImage::ImageRgb8(img)
}

/// Realza bordes de texto (máscara de enfoque).
pub fn sharpen(img: &DynamicImage) -> DynamicImage {
    img.unsharpen(1.2, 4)
}

pub fn invert(img: &DynamicImage) -> DynamicImage {
    let mut i = img.clone();
    i.invert();
    i
}

pub fn mirror(img: &DynamicImage) -> DynamicImage {
    img.fliph()
}

/// Coloca dos imágenes una encima de otra en una hoja A4 (p. ej. anverso y reverso
/// de un documento de identidad o de una tarjeta).
pub fn two_on_one(a: &DynamicImage, b: &DynamicImage, dpi: f32) -> DynamicImage {
    let w = (8.27 * dpi) as u32;
    let h = (11.69 * dpi) as u32;
    let mut page = image::RgbImage::from_pixel(w, h, image::Rgb([255, 255, 255]));
    let half = h / 2;
    let margin = (0.4 * dpi) as u32;
    for (i, img) in [a, b].iter().enumerate() {
        let maxw = w - 2 * margin;
        let maxh = half - 2 * margin;
        let fitted = if img.width() > maxw || img.height() > maxh { img.resize(maxw, maxh, image::imageops::FilterType::Triangle) } else { (*img).clone() };
        let x = (w - fitted.width()) / 2;
        let y = i as u32 * half + (half - fitted.height()) / 2;
        image::imageops::overlay(&mut page, &fitted.to_rgb8(), x as i64, y as i64);
    }
    DynamicImage::ImageRgb8(page)
}
