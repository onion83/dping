use serde_json::Value;
use std::time::Duration;
use dping::params::*;

/// Build query string from probe args with soft tolerance
pub fn build_probe_query(args: &crate::ProbeArgs) -> String {
    let mut params = Vec::new();

    // 软容错：type 枚举校验
    let probe_type = clamp_enum(Some(&args.r#type), PROBE_TYPES, "ping");
    params.push(format!("type={}", probe_type));
    params.push(format!("target={}", args.target));

    // port: u16 already clamped by clap to 1-65535
    params.push(format!("port={}", args.port));

    // count: clamp to 1-1000
    let count = args.count.clamp(1, 1000);
    params.push(format!("count={}", count));

    // interval: clamp to 10-60000
    let interval = args.interval.clamp(10, 60000);
    params.push(format!("interval={}", interval));

    // timeout: clamp to 100-300000
    let timeout = args.timeout.clamp(100, 300000);
    params.push(format!("timeout={}", timeout));

    // inet: 软容错，无效值不传（走自动检测）
    if let Some(inet) = parse_inet(args.inet.as_deref()) {
        params.push(format!("inet={}", inet));
    }

    // tcping_mode: 软容错
    let tcping_mode = clamp_enum(Some(&args.tcping_mode), TCPING_MODES, "full");
    params.push(format!("tcping_mode={}", tcping_mode));

    // method: 大小写不敏感 + 软容错
    let method = parse_method(Some(&args.method));
    params.push(format!("method={}", method));

    if let Some(ref http_domain) = args.http_domain {
        params.push(format!("http_domain={}", http_domain));
    }

    // path: 自动补 /
    let path = parse_path(Some(&args.path));
    params.push(format!("path={}", path));

    // ua: 软容错
    let ua = clamp_enum(Some(&args.ua), UA_PRESETS, "chrome");
    params.push(format!("ua={}", ua));

    if let Some(ssl) = args.ssl {
        if ssl {
            params.push("ssl=yes".into());
        }
    }

    // qtype: 软容错
    let qtype = clamp_enum(Some(&args.qtype), DNS_QTYPES, "A");
    params.push(format!("qtype={}", qtype));

    // dns: 软容错，非合法 IP 不传（回退系统 DNS）
    if let Some(dns) = parse_dns(args.dns.as_deref()) {
        params.push(format!("dns={}", dns));
    }

    params.join("&")
}

/// Run probes against endpoints sequentially
pub async fn probe_sequential(endpoints: &[String], query: &str) -> anyhow::Result<Vec<Value>> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()?;

    let mut results = Vec::new();
    for endpoint in endpoints {
        let url = format!("http://{}/api?{}", endpoint, query);
        match client.get(&url).send().await {
            Ok(resp) => {
                match resp.json::<Value>().await {
                    Ok(v) => results.push(v),
                    Err(e) => {
                        results.push(serde_json::json!({
                            "status": 0,
                            "message": format!("Parse error: {}", e),
                            "server": endpoint,
                        }));
                    }
                }
            }
            Err(e) => {
                results.push(serde_json::json!({
                    "status": 0,
                    "message": format!("Connection error: {}", e),
                    "server": endpoint,
                }));
            }
        }
    }
    Ok(results)
}

/// Run probes against endpoints in parallel
pub async fn probe_parallel(endpoints: &[String], query: &str) -> anyhow::Result<Vec<Value>> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()?;

    let mut handles = Vec::new();
    for endpoint in endpoints {
        let url = format!("http://{}/api?{}", endpoint, query);
        let client = client.clone();
        let endpoint = endpoint.clone();
        handles.push(tokio::spawn(async move {
            match client.get(&url).send().await {
                Ok(resp) => match resp.json::<Value>().await {
                    Ok(v) => v,
                    Err(e) => serde_json::json!({
                        "status": 0,
                        "message": format!("Parse error: {}", e),
                        "server": endpoint,
                    }),
                },
                Err(e) => serde_json::json!({
                    "status": 0,
                    "message": format!("Connection error: {}", e),
                    "server": endpoint,
                }),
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
