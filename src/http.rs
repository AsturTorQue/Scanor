//! Cliente HTTP mínimo (sin TLS) para hablar con la impresora por la red local:
//! eSCL (escaneo AirScan) e IPP (estado, consumibles e impresión directa).

use std::io::{Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::time::Duration;

pub struct Response {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Response {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

/// Separa "http://host:puerto/ruta" en (host, puerto, ruta).
pub fn split_url(url: &str) -> Result<(String, u16, String), String> {
    let rest = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("ipp://"))
        .ok_or_else(|| format!("URL no soportada: {url}"))?;
    let default_port = if url.starts_with("ipp://") { 631 } else { 80 };
    let (hostport, path) = match rest.find('/') {
        Some(i) => (&rest[..i], rest[i..].to_string()),
        None => (rest, "/".to_string()),
    };
    let (host, port) = match hostport.rfind(':') {
        Some(i) if !hostport[i + 1..].is_empty() && hostport[i + 1..].chars().all(|c| c.is_ascii_digit()) => {
            (hostport[..i].to_string(), hostport[i + 1..].parse().unwrap_or(default_port))
        }
        _ => (hostport.to_string(), default_port),
    };
    Ok((host, port, path))
}

pub fn request(
    method: &str,
    url: &str,
    content_type: Option<&str>,
    body: &[u8],
    timeout: Duration,
) -> Result<Response, String> {
    let (host, port, path) = split_url(url)?;
    let addr = resolve(&host, port)?;
    let mut stream = TcpStream::connect_timeout(&addr, timeout)
        .map_err(|e| format!("No se puede conectar con {host}:{port}: {e}"))?;
    stream.set_read_timeout(Some(Duration::from_secs(120))).ok();
    stream.set_write_timeout(Some(timeout.max(Duration::from_secs(20)))).ok();

    let mut head = format!(
        "{method} {path} HTTP/1.1\r\nHost: {host}:{port}\r\nUser-Agent: Scanor/0.1\r\nAccept: */*\r\nConnection: close\r\n"
    );
    if let Some(ct) = content_type {
        head.push_str(&format!("Content-Type: {ct}\r\n"));
    }
    if method != "GET" || !body.is_empty() {
        head.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes()).map_err(|e| e.to_string())?;
    if !body.is_empty() {
        stream.write_all(body).map_err(|e| e.to_string())?;
    }
    stream.flush().ok();

    // Lee solo lo necesario: muchas impresoras ignoran "Connection: close" y dejan la
    // conexión abierta, así que no se puede esperar al cierre.
    let mut raw: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 65536];
    loop {
        if response_complete(&raw, method == "HEAD") {
            break;
        }
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => raw.extend_from_slice(&chunk[..n]),
            Err(e) => {
                if raw.is_empty() {
                    return Err(format!("Sin respuesta de {host}: {e}"));
                }
                break;
            }
        }
    }
    // Salta respuestas provisionales "100 Continue".
    while raw.starts_with(b"HTTP/1.1 100") || raw.starts_with(b"HTTP/1.0 100") {
        match raw.windows(4).position(|w| w == b"\r\n\r\n") {
            Some(p) => raw.drain(..p + 4),
            None => break,
        };
    }
    parse_response(&raw)
}

fn response_complete(raw: &[u8], head_only: bool) -> bool {
    let Some(split) = raw.windows(4).position(|w| w == b"\r\n\r\n") else { return false };
    let head = String::from_utf8_lossy(&raw[..split]).to_ascii_lowercase();
    if head.starts_with("http/1.1 100") || head.starts_with("http/1.0 100") {
        return response_complete(&raw[split + 4..], head_only);
    }
    let body = &raw[split + 4..];
    if head_only || head.split_whitespace().nth(1).map(|s| s == "204" || s == "304").unwrap_or(false) {
        return true;
    }
    for line in head.lines() {
        if let Some(v) = line.strip_prefix("content-length:") {
            return v.trim().parse::<usize>().map(|n| body.len() >= n).unwrap_or(false);
        }
        if line.starts_with("transfer-encoding:") && line.contains("chunked") {
            return body.ends_with(b"0\r\n\r\n");
        }
    }
    false // sin longitud: hasta que cierre la conexión
}

/// Resuelve un nombre; los nombres ".local" se resuelven también por mDNS propio
/// (útil en Linux sin nss-mdns).
pub fn resolve(host: &str, port: u16) -> Result<std::net::SocketAddr, String> {
    let sys = (host, port).to_socket_addrs().ok().and_then(|mut a| a.find(|x| x.is_ipv4()));
    if let Some(a) = sys {
        return Ok(a);
    }
    if host.to_ascii_lowercase().ends_with(".local") {
        if let Some(ip) = mdns_resolve(host) {
            return Ok(std::net::SocketAddr::from((ip, port)));
        }
    }
    Err(format!("No se encuentra «{host}» en la red (¿impresora apagada o en otra red?)"))
}

fn mdns_resolve(host: &str) -> Option<std::net::Ipv4Addr> {
    use std::net::{Ipv4Addr, UdpSocket};
    let sock = UdpSocket::bind("0.0.0.0:0").ok()?;
    sock.set_read_timeout(Some(Duration::from_millis(400))).ok()?;
    let mut q = vec![0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    for label in host.trim_end_matches('.').split('.') {
        q.push(label.len() as u8);
        q.extend_from_slice(label.as_bytes());
    }
    q.push(0);
    q.extend_from_slice(&[0, 1, 0x80, 1]); // tipo A, clase IN con bit "respuesta unicast"
    let mut buf = [0u8; 1500];
    for _ in 0..5 {
        let _ = sock.send_to(&q, (Ipv4Addr::new(224, 0, 0, 251), 5353));
        let start = std::time::Instant::now();
        while start.elapsed() < Duration::from_millis(400) {
            let Ok((n, _)) = sock.recv_from(&mut buf) else { break };
            if let Some(ip) = parse_a_record(&buf[..n]) {
                return Some(ip);
            }
        }
    }
    None
}

fn skip_name(d: &[u8], mut i: usize) -> Option<usize> {
    loop {
        let l = *d.get(i)? as usize;
        if l == 0 {
            return Some(i + 1);
        }
        if l & 0xC0 == 0xC0 {
            return Some(i + 2);
        }
        i += l + 1;
    }
}

fn parse_a_record(d: &[u8]) -> Option<std::net::Ipv4Addr> {
    if d.len() < 12 {
        return None;
    }
    let qd = u16::from_be_bytes([d[4], d[5]]) as usize;
    let an = u16::from_be_bytes([d[6], d[7]]) as usize + u16::from_be_bytes([d[10], d[11]]) as usize;
    let mut i = 12;
    for _ in 0..qd {
        i = skip_name(d, i)? + 4;
    }
    for _ in 0..an {
        i = skip_name(d, i)?;
        let typ = u16::from_be_bytes([*d.get(i)?, *d.get(i + 1)?]);
        let len = u16::from_be_bytes([*d.get(i + 8)?, *d.get(i + 9)?]) as usize;
        i += 10;
        if typ == 1 && len == 4 {
            return Some(std::net::Ipv4Addr::new(d[i], d[i + 1], d[i + 2], d[i + 3]));
        }
        i += len;
    }
    None
}

fn parse_response(raw: &[u8]) -> Result<Response, String> {
    let split = raw
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .ok_or("Respuesta HTTP incompleta")?;
    let head = String::from_utf8_lossy(&raw[..split]).into_owned();
    let mut lines = head.split("\r\n");
    let status_line = lines.next().unwrap_or_default();
    let status: u16 = status_line
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .ok_or("Estado HTTP inválido")?;
    let headers: Vec<(String, String)> = lines
        .filter_map(|l| l.split_once(':'))
        .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
        .collect();
    let mut body = raw[split + 4..].to_vec();
    let chunked = headers
        .iter()
        .any(|(k, v)| k.eq_ignore_ascii_case("transfer-encoding") && v.to_ascii_lowercase().contains("chunked"));
    if chunked {
        body = dechunk(&body);
    }
    Ok(Response { status, headers, body })
}

fn dechunk(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len());
    let mut i = 0;
    while i < data.len() {
        let Some(rel) = data[i..].windows(2).position(|w| w == b"\r\n") else { break };
        let size_str = String::from_utf8_lossy(&data[i..i + rel]).into_owned();
        let size = usize::from_str_radix(size_str.split(';').next().unwrap_or("0").trim(), 16).unwrap_or(0);
        i += rel + 2;
        if size == 0 {
            break;
        }
        let end = (i + size).min(data.len());
        out.extend_from_slice(&data[i..end]);
        i = end + 2;
    }
    out
}
