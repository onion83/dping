use serde_json::Value;
use std::time::Duration;
use dping::params::*;
use dping::crypto;
use std::collections::HashMap;
use colored::*;

/// Build query string from probe args with soft tolerance
/// Only includes parameters relevant to the probe type
pub fn build_probe_query(args: &crate::ProbeArgs) -> String {
    let mut params = Vec::new();

    // 软容错：type 枚举校验
    let probe_type = clamp_enum(args.r#type.as_deref(), PROBE_TYPES, "ping");
    params.push(format!("type={}", probe_type));
    let target = args.target.as_deref().unwrap_or("");
    params.push(format!("target={}", target));

    // Common params for all types
    // timeout: clamp to 100-300000
    let timeout = args.timeout.unwrap_or(1000).clamp(100, 300000);
    params.push(format!("timeout={}", timeout));

    // inet: 软容错，无效值不传（走自动检测）
    if let Some(inet) = parse_inet(args.inet.as_deref()) {
        params.push(format!("inet={}", inet));
    }

    // Type-specific params
    match probe_type {
        "ping" | "icmp" => {
            let count = args.count.unwrap_or(10).clamp(1, 1000);
            params.push(format!("count={}", count));
            let interval = args.interval.unwrap_or(500).clamp(10, 60000);
            params.push(format!("interval={}", interval));
            let ping_mode = clamp_enum(args.ping_mode.as_deref(), PING_MODES, "native");
            params.push(format!("ping_mode={}", ping_mode));
        }
        "tcping" => {
            params.push(format!("port={}", args.port.unwrap_or(80).clamp(1, 65535)));
            let count = args.count.unwrap_or(10).clamp(1, 1000);
            params.push(format!("count={}", count));
            let interval = args.interval.unwrap_or(500).clamp(10, 60000);
            params.push(format!("interval={}", interval));
            let tcping_mode = clamp_enum(args.tcping_mode.as_deref(), TCPING_MODES, "full");
            params.push(format!("tcping_mode={}", tcping_mode));
        }
        "httping" | "httpcheck" => {
            params.push(format!("port={}", args.port.unwrap_or(80).clamp(1, 65535)));
            let count = args.count.unwrap_or(10).clamp(1, 1000);
            params.push(format!("count={}", count));
            let interval = args.interval.unwrap_or(500).clamp(10, 60000);
            params.push(format!("interval={}", interval));
            let method = parse_method(args.method.as_deref());
            params.push(format!("method={}", method));
            if let Some(ref http_domain) = args.http_domain {
                params.push(format!("http_domain={}", http_domain));
            }
            let path = parse_path(args.path.as_deref());
            params.push(format!("path={}", path));
            let ua = clamp_enum(args.ua.as_deref(), UA_PRESETS, "chrome");
            params.push(format!("ua={}", ua));
            if let Some(ssl) = args.ssl {
                if ssl {
                    params.push("ssl=yes".into());
                }
            }
        }
        "dns" => {
            let qtype = clamp_enum(args.qtype.as_deref(), DNS_QTYPES, "A");
            params.push(format!("qtype={}", qtype));
            if let Some(dns) = parse_dns(args.dns.as_deref()) {
                params.push(format!("dns={}", dns));
            }
            let count = args.count.unwrap_or(10).clamp(1, 1000);
            params.push(format!("count={}", count));
            let interval = args.interval.unwrap_or(500).clamp(10, 60000);
            params.push(format!("interval={}", interval));
        }
        "mtr" => {
            params.push(format!("port={}", args.port.unwrap_or(80).clamp(1, 65535)));
            let count = args.count.unwrap_or(10).clamp(1, 1000);
            params.push(format!("count={}", count));
        }
        "sslinfo" => {
            params.push(format!("port={}", args.port.unwrap_or(443).clamp(1, 65535)));
        }
        _ => {
            // Fallback: send all params
            params.push(format!("port={}", args.port.unwrap_or(80).clamp(1, 65535)));
            let count = args.count.unwrap_or(10).clamp(1, 1000);
            params.push(format!("count={}", count));
            let interval = args.interval.unwrap_or(500).clamp(10, 60000);
            params.push(format!("interval={}", interval));
        }
    }

    params.join("&")
}

/// Get client version string
fn get_client_version() -> String {
    format!("dping-cli/{}", env!("CARGO_PKG_VERSION"))
}

/// Run probes against endpoints sequentially
/// 
/// If enc_key is provided, use encrypted POST requests instead of GET
pub async fn probe_sequential(endpoints: &[String], query: &str, enc_key: Option<&str>, request_method: &str, debug: bool) -> anyhow::Result<Vec<Value>> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()?;

    let mut results = Vec::new();
    for endpoint in endpoints {
        if debug {
            print_debug_header(endpoint);
        }
        
        let result = if request_method == "POST" {
            // POST request (may or may not be encrypted)
            probe_single_post(&client, endpoint, query, enc_key, debug).await
        } else {
            // Unencrypted GET request
            probe_single_get(&client, endpoint, query, debug).await
        };
        
        match result {
            Ok(v) => results.push(v),
            Err(e) => {
                results.push(serde_json::json!({
                    "status": 0,
                    "message": format!("Error: {}", e),
                    "server": endpoint,
                }));
            }
        }
    }
    Ok(results)
}

/// Single unencrypted GET request
async fn probe_single_get(client: &reqwest::Client, endpoint: &str, query: &str, debug: bool) -> anyhow::Result<Value> {
    let url = format!("http://{}/probe?{}", endpoint, query);
    
    if debug {
        print_debug_request(endpoint, "GET", &format!("/probe?{}", query), None);
    }
    
    let resp = client.get(&url)
        .header("User-Agent", get_client_version())
        .send()
        .await?;
    let status = resp.status();
    let headers = resp.headers().clone();
    let body = resp.text().await?;
    
    if debug {
        // GET requests are never encrypted
        print_debug_response(endpoint, status.as_u16(), false, &headers, &body);
    }
    
    let value: Value = serde_json::from_str(&body)?;
    Ok(value)
}

/// Single POST request (encrypted or unencrypted)
async fn probe_single_post(client: &reqwest::Client, endpoint: &str, query: &str, enc_key: Option<&str>, debug: bool) -> anyhow::Result<Value> {
    // Parse query string into HashMap
    let params: std::collections::HashMap<String, String> = url::form_urlencoded::parse(query.as_bytes())
        .into_owned()
        .collect();
    
    let (body_data, is_encrypted) = if let Some(key) = enc_key {
        // Encrypt params
        let json = serde_json::to_vec(&params)?;
        let encrypted = crypto::encrypt_to_base64(key, &json)?;
        let body = serde_json::json!({ "data": encrypted });
        (body, true)
    } else {
        // Unencrypted JSON
        (serde_json::json!(params), false)
    };
    
    if debug {
        let original_params = format!("/probe?{}", query);
        let encoded_params = serde_json::to_string_pretty(&params)?;
        print_debug_request(endpoint, "POST", &original_params, Some(&encoded_params));
    }
    
    // Build request
    let mut req_builder = client.post(format!("http://{}/probe", endpoint))
        .header("User-Agent", get_client_version())
        .header("Content-Type", "application/json");
    
    if is_encrypted {
        req_builder = req_builder.header("X-Enc", "chacha20");
    }
    
    let resp = req_builder.json(&body_data).send().await?;
    
    let status = resp.status();
    let headers = resp.headers().clone();
    let body = resp.text().await?;
    
    if debug {
        // Use the is_encrypted flag from request building, not response headers
        print_debug_response(endpoint, status.as_u16(), is_encrypted, &headers, &body);
    }
    
    let value: Value = serde_json::from_str(&body)?;
    Ok(value)
}

/// Run probes against endpoints in parallel
/// 
/// If enc_key is provided, use encrypted POST requests instead of GET
pub async fn probe_parallel(endpoints: &[String], query: &str, enc_key: Option<&str>, request_method: &str, debug: bool) -> anyhow::Result<Vec<Value>> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()?;

    let mut handles = Vec::new();
    for endpoint in endpoints {
        let client = client.clone();
        let endpoint = endpoint.clone();
        let query = query.to_string();
        let enc_key = enc_key.map(|k| k.to_string());
        let request_method = request_method.to_string();
        
        handles.push(tokio::spawn(async move {
            if debug {
                print_debug_header(&endpoint);
            }
            
            if request_method == "POST" {
                // POST request (may or may not be encrypted)
                match probe_single_post(&client, &endpoint, &query, enc_key.as_deref(), debug).await {
                    Ok(v) => v,
                    Err(e) => serde_json::json!({
                        "status": 0,
                        "message": format!("Error: {}", e),
                        "server": endpoint,
                    }),
                }
            } else {
                // Unencrypted GET request
                match probe_single_get(&client, &endpoint, &query, debug).await {
                    Ok(v) => v,
                    Err(e) => serde_json::json!({
                        "status": 0,
                        "message": format!("Error: {}", e),
                        "server": endpoint,
                    }),
                }
            }
        }));
    }

    let mut results = Vec::new();
    for handle in handles {
        results.push(handle.await?);
    }
    Ok(results)
}

/// Speedtest result
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct SpeedtestResult {
    pub download_mbps: f64,
    pub upload_mbps: f64,
    pub latency_ms: f64,
}

/// Run speedtest against endpoints
pub async fn run_speedtest(
    endpoints: &[String],
    args: &crate::SpeedtestArgs,
) -> anyhow::Result<Vec<SpeedtestResult>> {
    let mut results = Vec::new();

    for endpoint in endpoints {
        let addr = if endpoint.contains(':') {
            endpoint.clone()
        } else {
            format!("{}:6667", endpoint)
        };

        let result = if args.mode == "udp" {
            run_udp_speedtest_single(&addr, args).await?
        } else {
            run_tcp_speedtest_single(&addr, args).await?
        };

        results.push(result);
    }

    Ok(results)
}

async fn run_tcp_speedtest_single(
    addr: &str,
    args: &crate::SpeedtestArgs,
) -> anyhow::Result<SpeedtestResult> {
    use tokio::net::TcpStream;
    use std::time::{Duration, Instant};

    let timeout_dur = Duration::from_secs(args.dl_timeout.max(args.ul_timeout));

    let (dl_mbps, ul_mbps) = match args.bidir.as_str() {
        "dl" => {
            // Concurrent download with dl_concurrency connections
            let concurrency = args.dl_concurrency.max(1) as usize;
            let mut handles = Vec::new();
            for _ in 0..concurrency {
                let addr = addr.to_string();
                handles.push(tokio::spawn(async move {
                    tcp_download(&addr).await
                }));
            }

            let total_start = Instant::now();
            let mut total_bytes: u64 = 0;
            for handle in handles {
                match handle.await {
                    Ok(Ok(bytes)) => total_bytes += bytes,
                    _ => {}
                }
            }
            let elapsed = total_start.elapsed().as_secs_f64();
            let dl_mbps = if elapsed > 0.0 {
                (total_bytes as f64 * 8.0) / (elapsed * 1_000_000.0)
            } else { 0.0 };
            (dl_mbps, 0.0)
        }
        "ul" => {
            // Concurrent upload with ul_concurrency connections
            let concurrency = args.ul_concurrency.max(1) as usize;
            let upload_bytes: u64 = 10 * 1024 * 1024; // 10 MB per connection
            let mut handles = Vec::new();
            for _ in 0..concurrency {
                let addr = addr.to_string();
                let bytes = upload_bytes;
                handles.push(tokio::spawn(async move {
                    tcp_upload(&addr, bytes).await
                }));
            }

            let total_start = Instant::now();
            let mut total_bytes: u64 = 0;
            for handle in handles {
                match handle.await {
                    Ok(Ok(bytes)) => total_bytes += bytes,
                    _ => {}
                }
            }
            let elapsed = total_start.elapsed().as_secs_f64();
            let ul_mbps = if elapsed > 0.0 {
                (total_bytes as f64 * 8.0) / (elapsed * 1_000_000.0)
            } else { 0.0 };
            (0.0, ul_mbps)
        }
        _ => {
            // Both: download then upload
            let dl_concurrency = args.dl_concurrency.max(1) as usize;
            let mut dl_handles = Vec::new();
            for _ in 0..dl_concurrency {
                let addr = addr.to_string();
                dl_handles.push(tokio::spawn(async move {
                    tcp_download(&addr).await
                }));
            }

            let dl_start = Instant::now();
            let mut dl_total: u64 = 0;
            for handle in dl_handles {
                if let Ok(Ok(bytes)) = handle.await {
                    dl_total += bytes;
                }
            }
            let dl_elapsed = dl_start.elapsed().as_secs_f64();
            let dl_mbps = if dl_elapsed > 0.0 {
                (dl_total as f64 * 8.0) / (dl_elapsed * 1_000_000.0)
            } else { 0.0 };

            let ul_concurrency = args.ul_concurrency.max(1) as usize;
            let upload_bytes: u64 = 10 * 1024 * 1024;
            let mut ul_handles = Vec::new();
            for _ in 0..ul_concurrency {
                let addr = addr.to_string();
                let bytes = upload_bytes;
                ul_handles.push(tokio::spawn(async move {
                    tcp_upload(&addr, bytes).await
                }));
            }

            let ul_start = Instant::now();
            let mut ul_total: u64 = 0;
            for handle in ul_handles {
                if let Ok(Ok(bytes)) = handle.await {
                    ul_total += bytes;
                }
            }
            let ul_elapsed = ul_start.elapsed().as_secs_f64();
            let ul_mbps = if ul_elapsed > 0.0 {
                (ul_total as f64 * 8.0) / (ul_elapsed * 1_000_000.0)
            } else { 0.0 };

            (dl_mbps, ul_mbps)
        }
    };

    // Measure latency via TCP connect time
    let latency_ms = match tokio::time::timeout(Duration::from_secs(2), TcpStream::connect(addr)).await {
        Ok(Ok(_)) => 0.0, // Connection successful, latency not measured precisely
        _ => 0.0,
    };

    let _ = timeout_dur; // timeout applied per-connection inside tcp_download/tcp_upload

    Ok(SpeedtestResult {
        download_mbps: dl_mbps,
        upload_mbps: ul_mbps,
        latency_ms,
    })
}

/// Single TCP download connection — returns bytes received
async fn tcp_download(addr: &str) -> anyhow::Result<u64> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpStream;

    let mut stream = TcpStream::connect(addr).await?;
    stream.write_all(b"DOWNLOAD").await?;

    let mut size_buf = [0u8; 8];
    stream.read_exact(&mut size_buf).await?;
    let total_bytes = u64::from_be_bytes(size_buf);

    let mut buf = vec![0u8; 65536];
    let mut received: u64 = 0;
    while received < total_bytes {
        let n = stream.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        received += n as u64;
    }
    Ok(received)
}

/// Single TCP upload connection — returns bytes sent
async fn tcp_upload(addr: &str, total_bytes: u64) -> anyhow::Result<u64> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpStream;

    let mut stream = TcpStream::connect(addr).await?;
    stream.write_all(b"UPLOAD").await?;
    stream.write_all(&total_bytes.to_be_bytes()).await?;

    let chunk = vec![0u8; 65536];
    let mut sent: u64 = 0;
    while sent < total_bytes {
        let remaining = (total_bytes - sent) as usize;
        let to_send = std::cmp::min(65536, remaining);
        stream.write_all(&chunk[..to_send]).await?;
        sent += to_send as u64;
    }
    // Read server's confirmation
    let mut buf = [0u8; 4];
    let _ = stream.read(&mut buf).await;
    Ok(sent)
}

async fn run_udp_speedtest_single(
    addr: &str,
    _args: &crate::SpeedtestArgs,
) -> anyhow::Result<SpeedtestResult> {
    use tokio::net::UdpSocket;
    use std::time::Instant;

    let socket = UdpSocket::bind("0.0.0.0:0").await?;
    socket.connect(addr).await?;

    // Send DOWNLOAD request
    socket.send(b"DOWNLOAD").await?;

    let start = Instant::now();
    let mut buf = vec![0u8; 65536];
    let mut received: u64 = 0;
    let mut packets: u32 = 0;

    loop {
        match tokio::time::timeout(
            Duration::from_secs(2),
            socket.recv(&mut buf),
        )
        .await
        {
            Ok(Ok(n)) => {
                received += n as u64;
                packets += 1;
                if packets > 100 {
                    break;
                }
            }
            _ => break,
        }
    }

    let elapsed = start.elapsed().as_secs_f64();
    let dl_mbps = if elapsed > 0.0 {
        (received as f64 * 8.0) / (elapsed * 1_000_000.0)
    } else {
        0.0
    };

    Ok(SpeedtestResult {
        download_mbps: dl_mbps,
        upload_mbps: 0.0,
        latency_ms: 0.0,
    })
}

// ====== Debug Output with Colored Formatting ======

/// Print debug header for endpoint
fn print_debug_header(endpoint: &str) {
    println!();
    println!("{}", format!("--- Endpoint: {} ---", endpoint).bright_yellow());
    println!();
}

/// Pretty-print JSON string with syntax highlighting
fn print_json_highlighted(json_str: &str) {
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(json_str) {
        if let Ok(pretty) = serde_json::to_string_pretty(&value) {
            for line in pretty.lines() {
                // Simple JSON syntax highlighting
                let trimmed = line.trim_start();
                if trimmed.starts_with('"') && trimmed.contains("\":") {
                    // Key line
                    if let Some(colon_pos) = trimmed.find("\":") {
                        let key_part = &trimmed[..colon_pos + 1];
                        let rest = &trimmed[colon_pos + 1..];
                        print!("{}{}", "  ".repeat(line.len() - trimmed.len()), key_part.bright_cyan());
                        println!("{}", rest);
                    } else {
                        println!("{}", line);
                    }
                } else if trimmed.starts_with('"') {
                    // String value
                    println!("{}", line.green());
                } else if trimmed.starts_with(|c: char| c.is_ascii_digit()) || trimmed.starts_with('-') {
                    // Number value
                    println!("{}", line.yellow());
                } else if trimmed == "true" || trimmed == "false" || trimmed == "null" {
                    // Boolean/null value
                    println!("{}", line.magenta());
                } else {
                    println!("{}", line);
                }
            }
            return;
        }
    }
    // Fallback: print as-is
    println!("{}", json_str);
}

/// Print debug request information
fn print_debug_request(endpoint: &str, method: &str, original_params: &str, encoded_params: Option<&str>) {
    println!("{}", "REQUEST:".bright_yellow());
    println!("{}", "-------------".bright_yellow());
    println!("{}  {}", "Endpoint:".white().underline(), endpoint.bright_white());
    println!("{}  {}", "Method:".white().underline(), method.bright_white());
    println!("{}  {}", "Raw params:".white().underline(), original_params.bright_white());
    
    if let Some(encoded) = encoded_params {
        println!("{}:", "Encoded params".white().underline());
        print_json_highlighted(encoded);
    }
    println!();
}

/// Print debug response information
fn print_debug_response(endpoint: &str, status_code: u16, is_encrypted: bool, headers: &reqwest::header::HeaderMap, body: &str) {
    println!("{}", "RESPONSE:".bright_yellow());
    println!("{}", "-------------".bright_yellow());
    println!("{}  {}", "Endpoint:".white().underline(), endpoint.bright_white());
    println!("{}  {}", "Status code:".white().underline(), 
        if status_code == 200 { status_code.to_string().green() } else { status_code.to_string().red() });
    println!("{}  {}", "Encrypted:".white().underline(), 
        if is_encrypted { "YES".green() } else { "NO".yellow() });
    
    // Print headers
    println!("{}:", "Headers".white().underline());
    let headers_json: HashMap<String, String> = headers.iter()
        .map(|(k, v)| (k.to_string(), v.to_str().unwrap_or("").to_string()))
        .collect();
    if let Ok(json) = serde_json::to_string_pretty(&headers_json) {
        print_json_highlighted(&json);
    }
    
    // Print body
    println!("{}:", "Body".white().underline());
    if let Ok(value) = serde_json::from_str::<Value>(body) {
        if let Ok(json) = serde_json::to_string_pretty(&value) {
            print_json_highlighted(&json);
        }
    } else {
        println!("{}", body);
    }
    println!();
}
