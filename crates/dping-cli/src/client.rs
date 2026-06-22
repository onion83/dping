use serde_json::Value;
use std::time::Duration;

/// Build query string from API args
pub fn build_api_query(args: &crate::ApiArgs) -> String {
    let mut params = Vec::new();
    params.push(format!("type={}", args.r#type));
    params.push(format!("host={}", args.host));
    params.push(format!("port={}", args.port));
    params.push(format!("count={}", args.count));
    params.push(format!("interval={}", args.interval));
    params.push(format!("timeout={}", args.timeout));

    if let Some(ref inet) = args.inet {
        params.push(format!("inet={}", inet));
    }
    if let Some(tcp_syn) = args.tcp_syn {
        if tcp_syn {
            params.push("tcp_syn=yes".into());
        }
    }
    if let Some(ref url) = args.url {
        params.push(format!("url={}", url));
    }
    params.push(format!("http_method={}", args.http_method));
    if let Some(ref http_domain) = args.http_domain {
        params.push(format!("http_domain={}", http_domain));
    }
    params.push(format!("http_path={}", args.http_path));
    params.push(format!("http_ua={}", args.http_ua));
    if let Some(ssl) = args.ssl {
        if ssl {
            params.push("ssl=yes".into());
        }
    }
    params.push(format!("qtype={}", args.qtype));
    if let Some(ref server) = args.server {
        params.push(format!("server={}", server));
    }
    if let Some(ref domain) = args.domain {
        params.push(format!("domain={}", domain));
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
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpStream;
    use std::time::Instant;

    let mut stream = TcpStream::connect(addr).await?;

    let (dl_mbps, ul_mbps) = match args.bidir.as_str() {
        "dl" => {
            // Download test
            stream.write_all(b"DOWNLOAD").await?;

            // Read size header
            let mut size_buf = [0u8; 8];
            stream.read_exact(&mut size_buf).await?;
            let total_bytes = u64::from_be_bytes(size_buf);

            let start = Instant::now();
            let mut buf = vec![0u8; 65536];
            let mut received: u64 = 0;
            while received < total_bytes {
                let n = stream.read(&mut buf).await?;
                if n == 0 {
                    break;
                }
                received += n as u64;
            }
            let elapsed = start.elapsed().as_secs_f64();

            let dl_mbps = if elapsed > 0.0 {
                (received as f64 * 8.0) / (elapsed * 1_000_000.0)
            } else {
                0.0
            };
            (dl_mbps, 0.0)
        }
        "ul" => {
            // Upload test
            stream.write_all(b"UPLOAD").await?;

            let total_bytes: u64 = 10 * 1024 * 1024; // 10 MB upload
            stream.write_all(&total_bytes.to_be_bytes()).await?;

            let start = Instant::now();
            let chunk = vec![0u8; 65536];
            let mut sent: u64 = 0;
            while sent < total_bytes {
                let remaining = (total_bytes - sent) as usize;
                let to_send = std::cmp::min(65536, remaining);
                stream.write_all(&chunk[..to_send]).await?;
                sent += to_send as u64;
            }
            let elapsed = start.elapsed().as_secs_f64();

            let ul_mbps = if elapsed > 0.0 {
                (sent as f64 * 8.0) / (elapsed * 1_000_000.0)
            } else {
                0.0
            };
            (0.0, ul_mbps)
        }
        _ => {
            // Both: download then upload
            // Download
            stream.write_all(b"DOWNLOAD").await?;
            let mut size_buf = [0u8; 8];
            stream.read_exact(&mut size_buf).await?;
            let total_bytes = u64::from_be_bytes(size_buf);
            let start = Instant::now();
            let mut buf = vec![0u8; 65536];
            let mut received: u64 = 0;
            while received < total_bytes {
                let n = stream.read(&mut buf).await?;
                if n == 0 {
                    break;
                }
                received += n as u64;
            }
            let dl_elapsed = start.elapsed().as_secs_f64();
            let dl_mbps = if dl_elapsed > 0.0 {
                (received as f64 * 8.0) / (dl_elapsed * 1_000_000.0)
            } else { 0.0 };

            // Upload (new connection)
            drop(stream);
            let mut stream2 = TcpStream::connect(addr).await?;
            stream2.write_all(b"UPLOAD").await?;
            let total_bytes: u64 = 10 * 1024 * 1024;
            stream2.write_all(&total_bytes.to_be_bytes()).await?;
            let start = Instant::now();
            let chunk = vec![0u8; 65536];
            let mut sent: u64 = 0;
            while sent < total_bytes {
                let remaining = (total_bytes - sent) as usize;
                let to_send = std::cmp::min(65536, remaining);
                stream2.write_all(&chunk[..to_send]).await?;
                sent += to_send as u64;
            }
            let ul_elapsed = start.elapsed().as_secs_f64();
            let ul_mbps = if ul_elapsed > 0.0 {
                (sent as f64 * 8.0) / (ul_elapsed * 1_000_000.0)
            } else { 0.0 };

            (dl_mbps, ul_mbps)
        }
    };

    Ok(SpeedtestResult {
        download_mbps: dl_mbps,
        upload_mbps: ul_mbps,
        latency_ms: 0.0, // TCP connect time would be better
    })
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
