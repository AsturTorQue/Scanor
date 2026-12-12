//! Integración con el sistema operativo: colas de impresión, trabajos y escáneres locales.
//! Linux/macOS: CUPS (lp, lpstat, cancel) y SANE (scanimage).
//! Windows: PowerShell (Get-Printer, Get-PrintJob) y WIA para escanear.

use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Clone, Debug, Default)]
pub struct SysPrinter {
    pub name: String,
    pub default: bool,
    pub status: String,
}

#[derive(Clone, Debug, Default)]
pub struct SysJob {
    pub id: String,
    pub printer: String,
    pub title: String,
    pub owner: String,
    pub size: String,
    pub status: String,
}

#[derive(Clone, Debug, Default)]
pub struct SysScanner {
    pub id: String,
    pub label: String,
    pub sources: Vec<String>,
    pub modes: Vec<String>,
}

#[allow(unused_mut)]
fn cmd(program: &str) -> Command {
    let mut c = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000); // sin ventana de consola
    }
    c
}

fn run(program: &str, args: &[&str]) -> Result<String, String> {
    let out = cmd(program)
        .args(args)
        .env("LC_ALL", if cfg!(target_os = "macos") { "en_US.UTF-8" } else { "C.UTF-8" })
        .output()
        .map_err(|e| format!("No se pudo ejecutar {program}: {e}"))?;
    if !out.status.success() && out.stdout.is_empty() {
        let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
        return Err(if err.is_empty() { format!("{program} terminó con error") } else { err });
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(windows)]
fn powershell(script: &str) -> Result<String, String> {
    // Fuerza UTF-8 para que los nombres con acentos no lleguen desfigurados.
    let script = format!("[Console]::OutputEncoding = [System.Text.Encoding]::UTF8; $OutputEncoding = [System.Text.Encoding]::UTF8; {script}");
    run("powershell", &["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &script])
}

pub fn os_name() -> &'static str {
    if cfg!(windows) {
        "Windows"
    } else if cfg!(target_os = "macos") {
        "macOS"
    } else {
        "Linux"
    }
}

// ---------------------------------------------------------------- impresoras

pub fn list_printers() -> Result<Vec<SysPrinter>, String> {
    #[cfg(windows)]
    {
        let s = powershell(
            "Get-CimInstance Win32_Printer | ForEach-Object { \"$($_.Name)`t$($_.Default)`t$($_.PrinterStatus)`t$($_.WorkOffline)\" }",
        )?;
        return Ok(s
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| {
                let p: Vec<&str> = l.split('\t').collect();
                let status = match p.get(2).copied().unwrap_or("") {
                    "3" => "Lista",
                    "4" => "Imprimiendo",
                    "5" => "Calentando",
                    "7" => "Sin conexión",
                    _ => "Desconocido",
                };
                let offline = p.get(3).copied() == Some("True");
                SysPrinter {
                    name: p[0].trim().to_string(),
                    default: p.get(1).copied() == Some("True"),
                    status: if offline { "Sin conexión".into() } else { status.into() },
                }
            })
            .collect());
    }
    #[cfg(not(windows))]
    {
        let default = run("lpstat", &["-d"]).unwrap_or_default();
        let default = default.split(':').nth(1).map(|s| s.trim().to_string()).unwrap_or_default();
        let s = run("lpstat", &["-p"])?;
        let mut v = Vec::new();
        for l in s.lines() {
            if let Some(rest) = l.strip_prefix("printer ") {
                let name = rest.split_whitespace().next().unwrap_or("").to_string();
                let status = if rest.contains("disabled") {
                    "Pausada"
                } else if rest.contains("now printing") {
                    "Imprimiendo"
                } else if rest.contains("idle") {
                    "Lista"
                } else {
                    "Desconocido"
                };
                v.push(SysPrinter { default: name == default, name, status: status.into() });
            }
        }
        Ok(v)
    }
}

pub fn list_jobs() -> Result<Vec<SysJob>, String> {
    #[cfg(windows)]
    {
        let s = powershell(
            "Get-Printer | ForEach-Object { $p=$_.Name; Get-PrintJob -PrinterName $p -ErrorAction SilentlyContinue | ForEach-Object { \"$($_.Id)`t$p`t$($_.DocumentName)`t$($_.UserName)`t$($_.Size)`t$($_.JobStatus)\" } }",
        )?;
        return Ok(s
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| {
                let p: Vec<&str> = l.split('\t').collect();
                let g = |i: usize| p.get(i).map(|s| s.trim().to_string()).unwrap_or_default();
                SysJob { id: g(0), printer: g(1), title: g(2), owner: g(3), size: g(4), status: g(5) }
            })
            .collect());
    }
    #[cfg(not(windows))]
    {
        let s = run("lpstat", &["-o"])?;
        Ok(s
            .lines()
            .filter(|l| !l.trim().is_empty() && !l.starts_with(' ') && !l.starts_with('\t'))
            .map(|l| {
                let p: Vec<&str> = l.split_whitespace().collect();
                let id = p.first().copied().unwrap_or("").to_string();
                let printer = id.rsplit_once('-').map(|(a, _)| a.to_string()).unwrap_or_default();
                SysJob {
                    id,
                    printer,
                    title: String::new(),
                    owner: p.get(1).copied().unwrap_or("").to_string(),
                    size: p.get(2).map(|s| human_size(s.parse().unwrap_or(0))).unwrap_or_default(),
                    status: "En cola".into(),
                }
            })
            .collect())
    }
}

pub fn cancel_job(job: &SysJob) -> Result<(), String> {
    #[cfg(windows)]
    {
        powershell(&format!("Remove-PrintJob -PrinterName '{}' -ID {}", job.printer.replace('\'', "''"), job.id))?;
        return Ok(());
    }
    #[cfg(not(windows))]
    {
        run("cancel", &[&job.id])?;
        Ok(())
    }
}

pub fn cancel_all(printer: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        powershell(&format!(
            "Get-PrintJob -PrinterName '{0}' | ForEach-Object {{ Remove-PrintJob -PrinterName '{0}' -ID $_.Id }}",
            printer.replace('\'', "''")
        ))?;
        return Ok(());
    }
    #[cfg(not(windows))]
    {
        run("cancel", &["-a", printer])?;
        Ok(())
    }
}

pub fn set_paused(printer: &str, paused: bool) -> Result<(), String> {
    #[cfg(windows)]
    {
        let _ = (printer, paused);
        return Err("En Windows, pausa la impresora desde Configuración > Impresoras.".into());
    }
    #[cfg(not(windows))]
    {
        run(if paused { "cupsdisable" } else { "cupsenable" }, &[printer])?;
        Ok(())
    }
}

#[derive(Clone, Debug)]
pub struct PrintOptions {
    pub copies: u32,
    pub duplex: Duplex,
    pub color: bool,
    pub paper: String,
    pub pages: String,
    pub per_sheet: u32,
    pub landscape: bool,
    pub collate: bool,
    pub reverse: bool,
    pub fit: bool,
    pub quality_high: bool,
    /// 0 = todas, 1 = solo impares, 2 = solo pares
    pub page_set: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Duplex {
    Simple,
    LongEdge,
    ShortEdge,
}

impl Duplex {
    pub fn label(&self) -> &'static str {
        crate::i18n::tr(match self {
            Duplex::Simple => "Una cara",
            Duplex::LongEdge => "Doble cara (borde largo)",
            Duplex::ShortEdge => "Doble cara (borde corto)",
        })
    }
    pub fn ipp(&self) -> &'static str {
        match self {
            Duplex::Simple => "one-sided",
            Duplex::LongEdge => "two-sided-long-edge",
            Duplex::ShortEdge => "two-sided-short-edge",
        }
    }
}

pub fn paper_ipp(paper: &str) -> &'static str {
    match paper {
        "Carta" => "na_letter_8.5x11in",
        "Oficio" => "na_legal_8.5x14in",
        "A5" => "iso_a5_148x210mm",
        "Ejecutivo" => "na_executive_7.25x10.5in",
        "Sobre DL" => "iso_dl_110x220mm",
        _ => "iso_a4_210x297mm",
    }
}

fn paper_cups(paper: &str) -> &'static str {
    match paper {
        "Carta" => "Letter",
        "Oficio" => "Legal",
        "A5" => "A5",
        "Ejecutivo" => "Executive",
        "Sobre DL" => "DL",
        _ => "A4",
    }
}

/// Envía un archivo a una cola de impresión del sistema.
pub fn print_file(printer: &str, file: &Path, title: &str, o: &PrintOptions) -> Result<String, String> {
    #[cfg(windows)]
    {
        let _ = (title, o);
        let script = format!(
            "Start-Process -FilePath '{}' -Verb PrintTo -ArgumentList '\"{}\"' -WindowStyle Hidden",
            file.display().to_string().replace('\'', "''"),
            printer.replace('\'', "''")
        );
        powershell(&script)?;
        return Ok("enviado".into());
    }
    #[cfg(not(windows))]
    {
        let mut args: Vec<String> = vec![
            "-d".into(),
            printer.into(),
            "-n".into(),
            o.copies.max(1).to_string(),
            "-t".into(),
            title.into(),
            "-o".into(),
            format!("sides={}", o.duplex.ipp()),
            "-o".into(),
            format!("media={}", paper_cups(&o.paper)),
            "-o".into(),
            format!("print-color-mode={}", if o.color { "color" } else { "monochrome" }),
        ];
        if !o.pages.trim().is_empty() {
            args.push("-o".into());
            args.push(format!("page-ranges={}", o.pages.replace(' ', "")));
        }
        if o.page_set == 1 || o.page_set == 2 {
            args.push("-o".into());
            args.push(format!("page-set={}", if o.page_set == 1 { "odd" } else { "even" }));
        }
        if o.per_sheet > 1 {
            args.push("-o".into());
            args.push(format!("number-up={}", o.per_sheet));
        }
        if o.landscape {
            args.push("-o".into());
            args.push("landscape".into());
        }
        if o.collate {
            args.push("-o".into());
            args.push("collate=true".into());
        }
        if o.reverse {
            args.push("-o".into());
            args.push("outputorder=reverse".into());
        }
        if o.fit {
            args.push("-o".into());
            args.push("fit-to-page".into());
        }
        if o.quality_high {
            args.push("-o".into());
            args.push("print-quality=5".into());
        }
        args.push("--".into());
        args.push(file.display().to_string());
        let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        let out = run("lp", &refs)?;
        // "request id is Brother-12 (1 file(s))"
        Ok(out.split_whitespace().nth(3).unwrap_or("enviado").to_string())
    }
}

// ---------------------------------------------------------------- escáneres locales

pub fn list_scanners() -> Result<Vec<SysScanner>, String> {
    #[cfg(windows)]
    {
        let s = powershell(
            "$dm = New-Object -ComObject WIA.DeviceManager; foreach ($d in $dm.DeviceInfos) { if ($d.Type -eq 1) { \"$($d.DeviceID)`t$($d.Properties.Item('Name').Value)\" } }",
        )?;
        return Ok(s
            .lines()
            .filter_map(|l| l.split_once('\t'))
            .map(|(id, name)| SysScanner {
                id: id.trim().into(),
                label: format!("{} (WIA)", name.trim()),
                sources: vec!["Cristal".into(), "Alimentador".into()],
                modes: vec!["Color".into(), "Gray".into(), "Lineart".into()],
            })
            .collect());
    }
    #[cfg(not(windows))]
    {
        let s = run("scanimage", &["-L"])?;
        let mut v = Vec::new();
        for l in s.lines() {
            // device `brother5:net1;dev0' is a Brother MFC-L2730DW
            if let Some(start) = l.find('`') {
                if let Some(end) = l[start + 1..].find('\'') {
                    let id = l[start + 1..start + 1 + end].to_string();
                    let label = l[start + 1 + end + 1..].trim().trim_start_matches("is a ").to_string();
                    let (sources, modes) = scanner_options(&id);
                    v.push(SysScanner { id, label: format!("{label} (SANE)"), sources, modes });
                }
            }
        }
        Ok(v)
    }
}

#[cfg(not(windows))]
fn scanner_options(id: &str) -> (Vec<String>, Vec<String>) {
    let s = run("scanimage", &["-d", id, "-A"]).unwrap_or_default();
    let grab = |key: &str| -> Vec<String> {
        s.lines()
            .find(|l| l.trim_start().starts_with(key))
            .map(|l| {
                let t = l.trim_start()[key.len()..].trim();
                let t = t.split(" [").next().unwrap_or(t);
                t.split('|').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()
            })
            .unwrap_or_default()
    };
    let mut sources = grab("--source");
    let mut modes = grab("--mode");
    if sources.is_empty() {
        sources.push("Flatbed".into());
    }
    if modes.is_empty() {
        modes = vec!["Color".into(), "Gray".into(), "Lineart".into()];
    }
    (sources, modes)
}

/// Escanea con un escáner local; devuelve las rutas de las páginas obtenidas.
pub fn scan_local(
    sc: &SysScanner,
    source: &str,
    mode: &str,
    dpi: u32,
    tmp: &Path,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<Vec<PathBuf>, String> {
    std::fs::create_dir_all(tmp).map_err(|e| e.to_string())?;
    #[cfg(windows)]
    {
        let feeder = source == "Alimentador";
        let intent = match mode {
            "Gray" => 2,
            "Lineart" => 4,
            _ => 1,
        };
        let script = format!(
            r#"$dm = New-Object -ComObject WIA.DeviceManager
$info = $dm.DeviceInfos | Where-Object {{ $_.DeviceID -eq '{id}' }} | Select-Object -First 1
$dev = $info.Connect()
if ({feeder}) {{ try {{ $dev.Properties.Item('3088').Value = 1 }} catch {{}} }}
$n = 0
do {{
  $item = $dev.Items.Item(1)
  foreach ($p in $item.Properties) {{
    if ($p.PropertyID -eq 6147 -or $p.PropertyID -eq 6148) {{ $p.Value = {dpi} }}
    if ($p.PropertyID -eq 6146) {{ $p.Value = {intent} }}
  }}
  try {{ $img = $item.Transfer('{{B96B3CAF-0728-11D3-9D7B-0000F81EF32E}}') }} catch {{ break }}
  $n++
  $path = Join-Path '{tmp}' ("pagina_{{0:D3}}.png" -f $n)
  if (Test-Path $path) {{ Remove-Item $path }}
  $img.SaveFile($path)
  Write-Output $path
}} while ({feeder})"#,
            id = sc.id.replace('\'', "''"),
            feeder = if feeder { "$true" } else { "$false" },
            dpi = dpi,
            intent = intent,
            tmp = tmp.display().to_string().replace('\'', "''"),
        );
        let out = powershell(&script)?;
        let v: Vec<PathBuf> = out.lines().map(|l| PathBuf::from(l.trim())).filter(|p| p.exists()).collect();
        if v.is_empty() {
            return Err("El escáner no devolvió ninguna página.".into());
        }
        return Ok(v);
    }
    #[cfg(not(windows))]
    {
        let stamp = chrono::Local::now().format("%H%M%S").to_string();
        let pattern = tmp.join(format!("pag_{stamp}_%03d.png"));
        let is_adf = source.to_ascii_lowercase().contains("adf")
            || source.to_ascii_lowercase().contains("feeder")
            || source.to_ascii_lowercase().contains("duplex");
        let dpi_s = dpi.to_string();
        let mut args: Vec<String> = vec![
            "-d".into(),
            sc.id.clone(),
            "--format=png".into(),
            "--resolution".into(),
            dpi_s,
            "--mode".into(),
            mode.into(),
        ];
        if !source.is_empty() {
            args.push("--source".into());
            args.push(source.into());
        }
        if is_adf {
            args.push(format!("--batch={}", pattern.display()));
        } else {
            args.push("-o".into());
            args.push(tmp.join(format!("pag_{stamp}_001.png")).display().to_string());
        }
        let refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        let mut child = cmd("scanimage")
            .args(&refs)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .map_err(|e| format!("No se pudo ejecutar scanimage: {e}"))?;
        let started = std::time::Instant::now();
        loop {
            if cancel.load(std::sync::atomic::Ordering::Relaxed) {
                let _ = child.kill();
                return Err("Escaneo cancelado.".into());
            }
            if started.elapsed() > std::time::Duration::from_secs(600) {
                let _ = child.kill();
                return Err("El escáner no respondió en 10 minutos.".into());
            }
            if let Ok(Some(_)) = child.try_wait() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        let out = child.wait_with_output().map_err(|e| e.to_string())?;
        let mut files: Vec<PathBuf> = std::fs::read_dir(tmp)
            .map_err(|e| e.to_string())?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| p.file_name().and_then(|n| n.to_str()).map(|n| n.starts_with(&format!("pag_{stamp}_"))).unwrap_or(false))
            .filter(|p| std::fs::metadata(p).map(|m| m.len() > 0).unwrap_or(false))
            .collect();
        files.sort();
        if files.is_empty() {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(if err.is_empty() { "El escáner no devolvió ninguna página.".into() } else { err });
        }
        Ok(files)
    }
}

// ---------------------------------------------------------------- utilidades

/// Busca la dirección de red de una impresora ya instalada en el sistema
/// (prefiere las Brother). Devuelve el nombre de host o IP.
pub fn detect_network_host() -> Option<String> {
    #[cfg(windows)]
    let text = powershell("Get-PrinterPort | ForEach-Object { \"$($_.Name)`t$($_.PrinterHostAddress)\" }").ok()?;
    #[cfg(not(windows))]
    let text = run("lpstat", &["-v"]).ok()?;
    let mut hosts: Vec<(bool, String)> = Vec::new();
    for l in text.lines() {
        let low = l.to_lowercase();
        let brother = low.contains("brother") || low.contains("mfc") || low.contains("brw") || low.contains("brn");
        #[cfg(windows)]
        {
            if let Some((_, h)) = l.split_once('\t') {
                let h = h.trim();
                if !h.is_empty() {
                    hosts.push((brother, h.to_string()));
                }
            }
        }
        #[cfg(not(windows))]
        for scheme in ["ipp://", "ipps://", "http://", "socket://", "lpd://"] {
            if let Some(i) = l.find(scheme) {
                let rest = &l[i + scheme.len()..];
                let hp = rest.split('/').next().unwrap_or("");
                let host = if hp.starts_with('[') { hp.to_string() } else { hp.split(':').next().unwrap_or("").to_string() };
                if !host.is_empty() && host != "localhost" {
                    hosts.push((brother, host));
                }
                break;
            }
        }
    }
    hosts.sort_by_key(|(b, _)| !*b);
    hosts.into_iter().next().map(|(_, h)| h)
}

pub fn open_path(p: &str) {
    #[cfg(windows)]
    let _ = cmd("cmd").args(["/C", "start", "", p]).spawn();
    #[cfg(target_os = "macos")]
    let _ = cmd("open").arg(p).spawn();
    #[cfg(all(not(windows), not(target_os = "macos")))]
    let _ = cmd("xdg-open").arg(p).spawn();
}

pub fn human_size(bytes: u64) -> String {
    let b = bytes as f64;
    if b >= 1_048_576.0 {
        format!("{:.1} MB", b / 1_048_576.0)
    } else if b >= 1024.0 {
        format!("{:.0} KB", b / 1024.0)
    } else {
        format!("{bytes} B")
    }
}

/// Dirección IP local (para buscar impresoras en la misma red).
pub fn local_ip() -> Option<std::net::Ipv4Addr> {
    let s = std::net::UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?; // no envía nada; solo elige la interfaz
    match s.local_addr().ok()?.ip() {
        std::net::IpAddr::V4(ip) if !ip.is_loopback() => Some(ip),
        _ => None,
    }
}

/// Busca equipos con IPP (puerto 631) en la subred /24 local.
pub fn discover_network(progress: impl Fn(usize) + Send + Sync + 'static) -> Vec<String> {
    use std::net::{SocketAddr, TcpStream};
    use std::sync::{Arc, Mutex};
    use std::time::Duration;
    let Some(ip) = local_ip() else { return Vec::new() };
    let o = ip.octets();
    let found = Arc::new(Mutex::new(Vec::new()));
    let done = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let progress = Arc::new(progress);
    let mut handles = Vec::new();
    for chunk in 0..32u32 {
        let found = found.clone();
        let done = done.clone();
        let progress = progress.clone();
        handles.push(std::thread::spawn(move || {
            for last in (1..=254u32).filter(|n| n % 32 == chunk) {
                let addr = SocketAddr::from(([o[0], o[1], o[2], last as u8], 631));
                if TcpStream::connect_timeout(&addr, Duration::from_millis(350)).is_ok() {
                    found.lock().unwrap().push(format!("{}.{}.{}.{}", o[0], o[1], o[2], last));
                }
                let n = done.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
                progress(n);
            }
        }));
    }
    for h in handles {
        let _ = h.join();
    }
    let mut v = found.lock().unwrap().clone();
    v.sort_by_key(|s| s.rsplit('.').next().and_then(|x| x.parse::<u32>().ok()).unwrap_or(0));
    v
}
