//! Escaneo por red con eSCL (AirScan). Funciona igual en Linux, Windows y macOS
//! sin instalar controladores, si la impresora lo admite.

use crate::http;
use std::time::Duration;

#[derive(Clone, Debug, Default)]
pub struct Capabilities {
    pub model: String,
    pub sources: Vec<String>, // "Platen", "Feeder"
    pub resolutions: Vec<u32>,
    pub color_modes: Vec<String>,
    pub duplex: bool,
    pub max_width: u32,  // 1/300 pulgadas
    pub max_height: u32, // 1/300 pulgadas
    /// Menor compresión JPEG que admite (mejor calidad), si la anuncia.
    pub compression_min: Option<u32>,
}

fn tag_values(xml: &str, tag: &str) -> Vec<String> {
    // Busca <prefijo:tag>valor</prefijo:tag> sin importar el prefijo.
    let mut out = Vec::new();
    let mut rest = xml;
    while let Some(pos) = rest.find(&format!(":{tag}>")) {
        let start = pos + tag.len() + 2;
        let before = &rest[..pos];
        let is_open = before.rfind('<').map(|lt| !rest[lt..pos].starts_with("</")).unwrap_or(false);
        rest = &rest[start..];
        if !is_open {
            continue;
        }
        if let Some(end) = rest.find('<') {
            out.push(rest[..end].trim().to_string());
        }
    }
    out
}

pub fn base_url(host: &str) -> String {
    format!("http://{host}/eSCL")
}

pub fn capabilities(host: &str) -> Result<Capabilities, String> {
    let r = http::request("GET", &format!("{}/ScannerCapabilities", base_url(host)), None, &[], Duration::from_millis(2500))?;
    if r.status != 200 {
        return Err(format!("El escáner respondió HTTP {}", r.status));
    }
    let xml = r.text();
    let mut c = Capabilities {
        model: tag_values(&xml, "MakeAndModel").into_iter().next().unwrap_or_default(),
        ..Default::default()
    };
    if xml.contains("Platen>") {
        c.sources.push("Platen".into());
    }
    if xml.contains("Adf>") {
        c.sources.push("Feeder".into());
    }
    c.duplex = xml.contains("AdfDuplexInputCaps");
    let mut res: Vec<u32> = tag_values(&xml, "XResolution").iter().filter_map(|s| s.parse().ok()).collect();
    res.sort();
    res.dedup();
    c.resolutions = res;
    let mut modes = tag_values(&xml, "ColorMode");
    modes.sort();
    modes.dedup();
    c.color_modes = modes;
    c.max_width = tag_values(&xml, "MaxWidth").first().and_then(|s| s.parse().ok()).unwrap_or(2550);
    c.max_height = tag_values(&xml, "MaxHeight").first().and_then(|s| s.parse().ok()).unwrap_or(3508);
    if let Some(i) = xml.find("CompressionFactorSupport") {
        let part = &xml[i..];
        c.compression_min = tag_values(part, "Min").first().and_then(|s| s.parse().ok());
    }
    Ok(c)
}

pub fn status(host: &str) -> Result<String, String> {
    let r = http::request("GET", &format!("{}/ScannerStatus", base_url(host)), None, &[], Duration::from_millis(2500))?;
    let xml = r.text();
    let st = tag_values(&xml, "State").into_iter().next().unwrap_or_else(|| "Desconocido".into());
    let adf = tag_values(&xml, "AdfState").into_iter().next().unwrap_or_default();
    Ok(match (st.as_str(), adf.as_str()) {
        ("Idle", "ScannerAdfLoaded") => "Libre · hojas en el alimentador".into(),
        ("Idle", _) => "Libre".into(),
        ("Processing", _) => "Escaneando".into(),
        ("Stopped", _) => "Detenido".into(),
        (s, _) => s.to_string(),
    })
}

pub struct ScanRequest {
    pub source: String, // Platen | Feeder
    pub color: String,  // RGB24 | Grayscale8 | BlackAndWhite1
    pub dpi: u32,
    pub duplex: bool,
    pub width: u32,  // 1/300 pulgadas
    pub height: u32, // 1/300 pulgadas
    /// Compresión JPEG pedida al escáner (más baja = más calidad).
    pub compression: Option<u32>,
}

/// Lanza un escaneo y devuelve cada página como imagen (JPEG/PNG en bytes).
pub fn scan(
    host: &str,
    req: &ScanRequest,
    cancel: &std::sync::atomic::AtomicBool,
    mut progress: impl FnMut(usize),
) -> Result<Vec<Vec<u8>>, String> {
    let body = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scan:ScanSettings xmlns:scan="http://schemas.hp.com/imaging/escl/2011/05/03" xmlns:pwg="http://www.pwg.org/schemas/2010/12/sm">
  <pwg:Version>2.6</pwg:Version>
  <scan:Intent>{intent}</scan:Intent>
  <pwg:ScanRegions>
    <pwg:ScanRegion>
      <pwg:ContentRegionUnits>escl:ThreeHundredthsOfInches</pwg:ContentRegionUnits>
      <pwg:XOffset>0</pwg:XOffset>
      <pwg:YOffset>0</pwg:YOffset>
      <pwg:Width>{w}</pwg:Width>
      <pwg:Height>{h}</pwg:Height>
    </pwg:ScanRegion>
  </pwg:ScanRegions>
  <pwg:InputSource>{src}</pwg:InputSource>
  <scan:ColorMode>{color}</scan:ColorMode>
  <scan:XResolution>{dpi}</scan:XResolution>
  <scan:YResolution>{dpi}</scan:YResolution>
  <pwg:DocumentFormat>image/jpeg</pwg:DocumentFormat>
  <scan:DocumentFormatExt>image/jpeg</scan:DocumentFormatExt>
  <scan:Duplex>{duplex}</scan:Duplex>{comp}
</scan:ScanSettings>"#,
        intent = if req.color == "RGB24" { "Photo" } else { "Document" },
        comp = req.compression.map(|c| format!("\n  <scan:CompressionFactor>{c}</scan:CompressionFactor>")).unwrap_or_default(),
        w = req.width,
        h = req.height,
        src = req.source,
        color = req.color,
        dpi = req.dpi,
        duplex = if req.duplex && req.source == "Feeder" { "true" } else { "false" }
    );
    let post = |b: &str| http::request("POST", &format!("{}/ScanJobs", base_url(host)), Some("text/xml"), b.as_bytes(), Duration::from_secs(5));
    let mut r = post(&body)?;
    // si el escáner no acepta el factor de compresión, se repite sin él
    if req.compression.is_some() && !matches!(r.status, 201 | 409 | 503) {
        let plain: String = body.lines().filter(|l| !l.contains("CompressionFactor")).collect::<Vec<_>>().join("\n");
        r = post(&plain)?;
    }
    if r.status == 409 || r.status == 503 {
        return Err("El escáner está ocupado o no tiene papel en el alimentador.".into());
    }
    if r.status != 201 {
        return Err(format!("El escáner rechazó el trabajo (HTTP {}).", r.status));
    }
    let loc = r.header("Location").ok_or("El escáner no devolvió la ubicación del trabajo")?.to_string();
    let job_url = if loc.starts_with("http") {
        loc
    } else {
        format!("http://{host}{loc}")
    };
    let next = format!("{}/NextDocument", job_url.trim_end_matches('/'));
    let mut pages = Vec::new();
    let mut retries = 0;
    loop {
        if cancel.load(std::sync::atomic::Ordering::Relaxed) {
            let _ = http::request("DELETE", &job_url, None, &[], Duration::from_secs(3));
            return Err("Escaneo cancelado.".into());
        }
        let r = http::request("GET", &next, None, &[], Duration::from_secs(10))?;
        match r.status {
            200 => {
                pages.push(r.body);
                progress(pages.len());
                retries = 0;
                if req.source == "Platen" {
                    break;
                }
            }
            404 | 410 => break,
            503 if retries < 120 => {
                retries += 1;
                std::thread::sleep(Duration::from_millis(500));
            }
            s => {
                if pages.is_empty() {
                    return Err(format!("Error al recibir la página (HTTP {s})."));
                }
                break;
            }
        }
    }
    let _ = http::request("DELETE", &job_url, None, &[], Duration::from_secs(3));
    if pages.is_empty() {
        return Err("No se recibió ninguna página.".into());
    }
    Ok(pages)
}
