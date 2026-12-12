//! Protocolo IPP mínimo: estado de la impresora, niveles de tóner/tambor
//! e impresión directa por red sin controladores (Linux, Windows y macOS).

use crate::http;
use std::collections::BTreeMap;
use std::time::Duration;

#[derive(Clone, Debug)]
pub enum Val {
    Int(i32),
    Bool(bool),
    Text(String),
    Other,
}

impl Val {
    pub fn as_text(&self) -> String {
        match self {
            Val::Int(i) => i.to_string(),
            Val::Bool(b) => b.to_string(),
            Val::Text(s) => s.clone(),
            Val::Other => "?".into(),
        }
    }
    pub fn as_int(&self) -> Option<i32> {
        match self {
            Val::Int(i) => Some(*i),
            _ => None,
        }
    }
}

pub type Attrs = BTreeMap<String, Vec<Val>>;

#[derive(Clone, Debug, Default)]
pub struct Marker {
    pub name: String,
    pub level: i32, // -1 desconocido, -3 "queda algo"
    pub color: String,
    pub kind: String,
}

#[derive(Clone, Debug, Default)]
pub struct PrinterInfo {
    pub uri: String,
    pub model: String,
    pub name: String,
    pub location: String,
    pub state: String,
    pub state_reasons: Vec<String>,
    pub message: String,
    pub markers: Vec<Marker>,
    pub formats: Vec<String>,
    pub sides: Vec<String>,
    pub media: Vec<String>,
    pub color_modes: Vec<String>,
    pub firmware: String,
    pub admin_url: String,
    pub raw: Vec<(String, String)>,
}

fn put_attr(buf: &mut Vec<u8>, tag: u8, name: &str, value: &[u8]) {
    buf.push(tag);
    buf.extend_from_slice(&(name.len() as u16).to_be_bytes());
    buf.extend_from_slice(name.as_bytes());
    buf.extend_from_slice(&(value.len() as u16).to_be_bytes());
    buf.extend_from_slice(value);
}

fn header(op: u16, req_id: u32, printer_uri: &str) -> Vec<u8> {
    let mut b = vec![0x02, 0x00];
    b.extend_from_slice(&op.to_be_bytes());
    b.extend_from_slice(&req_id.to_be_bytes());
    b.push(0x01); // operation-attributes
    put_attr(&mut b, 0x47, "attributes-charset", b"utf-8");
    put_attr(&mut b, 0x48, "attributes-natural-language", b"es");
    put_attr(&mut b, 0x45, "printer-uri", printer_uri.as_bytes());
    b
}

fn parse(body: &[u8]) -> Result<(u16, Attrs), String> {
    if body.len() < 9 {
        return Err("Respuesta IPP vacía".into());
    }
    let status = u16::from_be_bytes([body[2], body[3]]);
    let mut attrs: Attrs = BTreeMap::new();
    let mut i = 8;
    let mut last = String::new();
    while i < body.len() {
        let tag = body[i];
        i += 1;
        if tag == 0x03 {
            break;
        }
        if tag < 0x10 {
            continue;
        }
        if i + 2 > body.len() {
            break;
        }
        let nl = u16::from_be_bytes([body[i], body[i + 1]]) as usize;
        i += 2;
        if i + nl > body.len() {
            break;
        }
        let name = String::from_utf8_lossy(&body[i..i + nl]).into_owned();
        i += nl;
        if i + 2 > body.len() {
            break;
        }
        let vl = u16::from_be_bytes([body[i], body[i + 1]]) as usize;
        i += 2;
        if i + vl > body.len() {
            break;
        }
        let v = &body[i..i + vl];
        i += vl;
        let val = match tag {
            0x21 | 0x23 if vl == 4 => Val::Int(i32::from_be_bytes([v[0], v[1], v[2], v[3]])),
            0x22 if vl == 1 => Val::Bool(v[0] != 0),
            // textWithLanguage / nameWithLanguage: [len idioma][idioma][len texto][texto]
            0x35 | 0x36 if vl >= 4 => {
                let ll = u16::from_be_bytes([v[0], v[1]]) as usize;
                let rest = &v[(2 + ll).min(vl)..];
                if rest.len() >= 2 {
                    let tl = (u16::from_be_bytes([rest[0], rest[1]]) as usize).min(rest.len() - 2);
                    Val::Text(String::from_utf8_lossy(&rest[2..2 + tl]).into_owned())
                } else {
                    Val::Text(String::from_utf8_lossy(v).into_owned())
                }
            }
            0x30 | 0x35 | 0x36 | 0x41 | 0x42 | 0x44 | 0x45 | 0x46 | 0x47 | 0x48 | 0x49 => {
                Val::Text(String::from_utf8_lossy(v).into_owned())
            }
            _ => Val::Other,
        };
        if !name.is_empty() {
            last = name;
        }
        attrs.entry(last.clone()).or_default().push(val);
    }
    Ok((status, attrs))
}

fn texts(a: &Attrs, k: &str) -> Vec<String> {
    a.get(k).map(|v| v.iter().map(|x| x.as_text()).collect()).unwrap_or_default()
}
fn text(a: &Attrs, k: &str) -> String {
    texts(a, k).into_iter().next().unwrap_or_default()
}

/// Rutas IPP típicas de las impresoras Brother y AirPrint.
pub fn candidate_uris(host: &str) -> Vec<String> {
    vec![
        format!("ipp://{host}:631/ipp/print"),
        format!("ipp://{host}:631/ipp"),
        format!("ipp://{host}:631/ipp/port1"),
    ]
}

fn http_url(ipp_uri: &str) -> String {
    ipp_uri.replacen("ipp://", "http://", 1)
}

pub fn get_attributes(uri: &str) -> Result<Attrs, String> {
    let mut b = header(0x000B, 1, uri);
    put_attr(&mut b, 0x44, "requested-attributes", b"all");
    put_attr(&mut b, 0x44, "", b"marker-names");
    put_attr(&mut b, 0x44, "", b"marker-levels");
    put_attr(&mut b, 0x44, "", b"marker-colors");
    put_attr(&mut b, 0x44, "", b"marker-types");
    b.push(0x03);
    let r = http::request("POST", &http_url(uri), Some("application/ipp"), &b, Duration::from_millis(2500))?;
    if r.status != 200 {
        return Err(format!("La impresora respondió HTTP {}", r.status));
    }
    let (st, a) = parse(&r.body)?;
    if st >= 0x0400 {
        return Err(format!("Error IPP 0x{st:04x}"));
    }
    Ok(a)
}

pub fn query_printer(host: &str) -> Result<PrinterInfo, String> {
    let mut last_err = String::from("sin respuesta");
    for uri in candidate_uris(host) {
        match get_attributes(&uri) {
            Ok(a) => return Ok(to_info(&uri, host, &a)),
            Err(e) => {
                last_err = e;
                if last_err.contains("conectar") || last_err.contains("No se encuentra") {
                    break;
                }
            }
        }
    }
    Err(last_err)
}

fn to_info(uri: &str, host: &str, a: &Attrs) -> PrinterInfo {
    let state = match a.get("printer-state").and_then(|v| v.first()).and_then(|v| v.as_int()) {
        Some(3) => "Lista".to_string(),
        Some(4) => "Imprimiendo".to_string(),
        Some(5) => "Detenida".to_string(),
        _ => "Desconocido".to_string(),
    };
    let names = texts(a, "marker-names");
    let levels: Vec<i32> = a
        .get("marker-levels")
        .map(|v| v.iter().filter_map(|x| x.as_int()).collect())
        .unwrap_or_default();
    let colors = texts(a, "marker-colors");
    let kinds = texts(a, "marker-types");
    let markers = names
        .iter()
        .enumerate()
        .map(|(i, n)| Marker {
            name: n.clone(),
            level: *levels.get(i).unwrap_or(&-1),
            color: colors.get(i).cloned().unwrap_or_default(),
            kind: kinds.get(i).cloned().unwrap_or_default(),
        })
        .collect();
    let mut raw: Vec<(String, String)> = a
        .iter()
        .map(|(k, v)| (k.clone(), v.iter().map(|x| x.as_text()).collect::<Vec<_>>().join(", ")))
        .collect();
    raw.sort();
    let admin = text(a, "printer-more-info");
    PrinterInfo {
        uri: uri.to_string(),
        model: text(a, "printer-make-and-model"),
        name: text(a, "printer-name"),
        location: text(a, "printer-location"),
        state,
        state_reasons: texts(a, "printer-state-reasons"),
        message: text(a, "printer-state-message"),
        markers,
        formats: texts(a, "document-format-supported"),
        sides: texts(a, "sides-supported"),
        media: texts(a, "media-supported"),
        color_modes: texts(a, "print-color-mode-supported"),
        firmware: texts(a, "printer-firmware-string-version").join(" "),
        admin_url: if admin.is_empty() { format!("http://{host}/") } else { admin },
        raw,
    }
}

#[derive(Clone, Debug)]
pub struct DirectJob {
    pub copies: u32,
    pub sides: String,
    pub color: String,
    pub media: String,
    pub page_ranges: Option<(u32, u32)>,
    pub orientation: Option<i32>,
    pub quality: Option<i32>,
}

/// Envía un archivo directamente a la impresora (operación Print-Job).
pub fn print_job(uri: &str, title: &str, mime: &str, data: &[u8], opts: &DirectJob) -> Result<i32, String> {
    let mut b = header(0x0002, 2, uri);
    put_attr(&mut b, 0x42, "requesting-user-name", whoami().as_bytes());
    put_attr(&mut b, 0x42, "job-name", title.as_bytes());
    put_attr(&mut b, 0x49, "document-format", mime.as_bytes());
    b.push(0x02); // job-attributes
    put_attr(&mut b, 0x21, "copies", &(opts.copies.max(1) as i32).to_be_bytes());
    if !opts.sides.is_empty() {
        put_attr(&mut b, 0x44, "sides", opts.sides.as_bytes());
    }
    if !opts.color.is_empty() {
        put_attr(&mut b, 0x44, "print-color-mode", opts.color.as_bytes());
    }
    if !opts.media.is_empty() {
        put_attr(&mut b, 0x44, "media", opts.media.as_bytes());
    }
    if let Some(o) = opts.orientation {
        put_attr(&mut b, 0x23, "orientation-requested", &o.to_be_bytes());
    }
    if let Some(q) = opts.quality {
        put_attr(&mut b, 0x23, "print-quality", &q.to_be_bytes());
    }
    if let Some((from, to)) = opts.page_ranges {
        let mut v = Vec::new();
        v.extend_from_slice(&(from as i32).to_be_bytes());
        v.extend_from_slice(&(to as i32).to_be_bytes());
        put_attr(&mut b, 0x33, "page-ranges", &v);
    }
    b.push(0x03);
    b.extend_from_slice(data);
    let r = http::request("POST", &http_url(uri), Some("application/ipp"), &b, Duration::from_secs(5))?;
    if r.status != 200 {
        return Err(format!("La impresora respondió HTTP {}", r.status));
    }
    let (st, a) = parse(&r.body)?;
    if st >= 0x0400 {
        let msg = text(&a, "status-message");
        return Err(format!("La impresora rechazó el trabajo (0x{st:04x}) {msg}"));
    }
    Ok(a.get("job-id").and_then(|v| v.first()).and_then(|v| v.as_int()).unwrap_or(0))
}

fn whoami() -> String {
    std::env::var("USER")
        .or_else(|_| std::env::var("USERNAME"))
        .unwrap_or_else(|_| "usuario".into())
}

pub fn mime_for(path: &std::path::Path) -> &'static str {
    match path.extension().and_then(|e| e.to_str()).map(|e| e.to_ascii_lowercase()).as_deref() {
        Some("pdf") => "application/pdf",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("png") => "image/png",
        Some("txt") => "text/plain; charset=utf-8",
        Some("ps") => "application/postscript",
        Some("pcl") => "application/vnd.hp-PCL",
        Some("pwg") => "image/pwg-raster",
        Some("urf") => "image/urf",
        _ => "application/octet-stream",
    }
}
