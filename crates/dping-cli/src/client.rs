use serde_json::Value;
use std::time::Duration;
use dping::params::*;
use dping::config::SpeedtestParams;
use dping::crypto;
use std::collections::HashMap;
use colored::*;

/// Build query string from probe args with soft tolerance
/// Only includes parameters relevant to the probe type
pub fn build_probe_query(args: &crate::ProbeArgs) -> String {
    use url::form_urlencoded::Serializer;

    let probe_type = clamp_enum(args.r#type.as_deref(), PROBE_TYPES, "ping");
    let mut encoder = Serializer::new(String::new());
    encoder.append_pair("type", probe_type);
    encoder.append_pair("target", args.target.as_deref().unwrap_or(""));

    let timeout = args.timeout.unwrap_or(1000).clamp(100, 300000);
    encoder.append_pair("timeout", &timeout.to_string());

    if let Some(inet) = parse_inet(args.inet.as_deref()) {
        encoder.append_pair("inet", &inet);
    }

    // Type-specific params (append_pair automatically URL-encodes values)
    match probe_type {
        "ping" | "icmp" => {
            let count = args.count.unwrap_or(10).clamp(1, 1000);
            encoder.append_pair("count", &count.to_string());
            let interval = args.interval.unwrap_or(500).clamp(10, 60000);
            encoder.append_pair("interval", &interval.to_string());
            let ping_mode = clamp_enum(args.ping_mode.as_deref(), PING_MODES, "native");
            encoder.append_pair("ping_mode", ping_mode);
        }
        "tcping" => {
            let port = args.port.unwrap_or(80).clamp(1, 65535);
            encoder.append_pair("port", &port.to_string());
            let count = args.count.unwrap_or(10).clamp(1, 1000);
            encoder.append_pair("count", &count.to_string());
            let interval = args.interval.unwrap_or(500).clamp(10, 60000);
            encoder.append_pair("interval", &interval.to_string());
            let tcping_mode = clamp_enum(args.tcping_mode.as_deref(), TCPING_MODES, "full");
            encoder.append_pair("tcping_mode", tcping_mode);
        }
        "httping" | "httpcheck" => {
            let port = args.port.unwrap_or(80).clamp(1, 65535);
            encoder.append_pair("port", &port.to_string());
            let count = args.count.unwrap_or(10).clamp(1, 1000);
            encoder.append_pair("count", &count.to_string());
            let interval = args.interval.unwrap_or(500).clamp(10, 60000);
            encoder.append_pair("interval", &interval.to_string());
            let method = parse_method(args.method.as_deref());
            encoder.append_pair("method", &method);
            if let Some(ref http_domain) = args.http_domain {
                encoder.append_pair("http_domain", http_domain);
            }
            let path = parse_path(args.path.as_deref());
            encoder.append_pair("path", &path);
            let ua = clamp_enum(args.ua.as_deref(), UA_PRESETS, "chrome");
            encoder.append_pair("ua", ua);
            if let Some(ssl) = args.ssl {
                if ssl {
                    encoder.append_pair("ssl", "yes");
                }
            }
        }
        "dns" => {
            let qtype = clamp_enum(args.qtype.as_deref(), DNS_QTYPES, "A");
            encoder.append_pair("qtype", qtype);
            if let Some(dns) = parse_dns(args.dns.as_deref()) {
                encoder.append_pair("dns", &dns);
            }
            let count = args.count.unwrap_or(10).clamp(1, 1000);
            encoder.append_pair("count", &count.to_string());
            let interval = args.interval.unwrap_or(500).clamp(10, 60000);
            encoder.append_pair("interval", &interval.to_string());
        }
        "mtr" => {
            let port = args.port.unwrap_or(80).clamp(1, 65535);
            encoder.append_pair("port", &port.to_string());
            let count = args.count.unwrap_or(10).clamp(1, 1000);
            encoder.append_pair("count", &count.to_string());
        }
        "sslinfo" => {
            let port = args.port.unwrap_or(443).clamp(1, 65535);
            encoder.append_pair("port", &port.to_string());
        }
        "httpload" => {
            let port = args.port.unwrap_or(80).clamp(1, 65535);
            encoder.append_pair("port", &port.to_string());
            let load_type = clamp_enum(args.load_type.as_deref(), LOAD_TYPES, "download");
            encoder.append_pair("load_type", load_type);
            let coroutine = args.coroutine.unwrap_or(5).clamp(1, 100);
            encoder.append_pair("coroutine", &coroutine.to_string());
            let ua = clamp_enum(args.ua.as_deref(), UA_PRESETS, "chrome");
            encoder.append_pair("ua", ua);
            let timeout = args.timeout.unwrap_or(15000).clamp(1000, 60000);
            encoder.append_pair("timeout", &timeout.to_string());
        }
        _ => {
            let port = args.port.unwrap_or(80).clamp(1, 65535);
            encoder.append_pair("port", &port.to_string());
            let count = args.count.unwrap_or(10).clamp(1, 1000);
            encoder.append_pair("count", &count.to_string());
            let interval = args.interval.unwrap_or(500).clamp(10, 60000);
            encoder.append_pair("interval", &interval.to_string());
        }
    }

    encoder.finish()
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
                let msg = format!("{}", e);
                results.push(serde_json::json!({
                    "status": 0,
                    "message": msg,
                    "server": endpoint,
                }));
            }
        }
    }
    Ok(results)
}

/// Determine API path from query string (unlock uses /unlock, others use /probe)
fn api_path_from_query(query: &str) -> &str {
    if query.contains("type=unlock") {
        "/unlock"
    } else {
        "/probe"
    }
}

/// Single unencrypted GET request
async fn probe_single_get(client: &reqwest::Client, endpoint: &str, query: &str, debug: bool) -> anyhow::Result<Value> {
    let path = api_path_from_query(query);
    let url = format!("http://{}{}?{}", endpoint, path, query);
    
    if debug {
        print_debug_request(endpoint, "GET", &format!("{}?{}", path, query), None);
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
    
    let is_encrypted = enc_key.is_some();

    let path = api_path_from_query(query);

    if debug {
        let original_params = format!("{}?{}", path, query);
        let encoded_params = serde_json::to_string_pretty(&params)?;
        print_debug_request(endpoint, "POST", &original_params, Some(&encoded_params));
    }

    // Build request
    let mut req_builder = client.post(format!("http://{}{}", endpoint, path))
        .header("User-Agent", get_client_version());

    let resp = if is_encrypted {
        // Encrypted: JSON → zstd compress → encrypt → raw bytes as body
        let key = enc_key.unwrap();
        let json = serde_json::to_vec(&params)?;
        let encrypted = crypto::encrypt_bytes(key, &json)?;
        req_builder = req_builder
            .header("Content-Type", "application/octet-stream")
            .header("X-Enc", "chacha20");
        req_builder.body(encrypted).send().await?
    } else {
        // Unencrypted: JSON body
        req_builder = req_builder.header("Content-Type", "application/json");
        req_builder.json(&serde_json::json!(params)).send().await?
    };
    
    let status = resp.status();
    let headers = resp.headers().clone();

    // Check if response is encrypted (raw octet-stream)
    let resp_encrypted = headers.get("X-Enc").and_then(|v| v.to_str().ok()) == Some("chacha20");

    // Get body as text (unencrypted) or raw bytes (encrypted)
    let decrypted_body = if resp_encrypted {
        if let Some(key) = enc_key {
            let body_bytes = resp.bytes().await?;
            match crypto::decrypt_bytes(key, &body_bytes) {
                Ok(decrypted) => String::from_utf8(decrypted).unwrap_or_default(),
                Err(_) => String::new(),
            }
        } else {
            String::new()
        }
    } else {
        resp.text().await?
    };
    
    if debug {
        // Use the response encryption flag for debug output
        print_debug_response(endpoint, status.as_u16(), resp_encrypted, &headers, &decrypted_body);
    }
    
    let value: Value = serde_json::from_str(&decrypted_body)?;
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
                        "message": format!("{}", e),
                        "server": endpoint,
                    }),
                }
            } else {
                // Unencrypted GET request
                match probe_single_get(&client, &endpoint, &query, debug).await {
                    Ok(v) => v,
                    Err(e) => serde_json::json!({
                        "status": 0,
                        "message": format!("{}", e),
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

/// Speedtest result — 接收方权威测量 + 收发双方对比 + UDP 统计
#[derive(Debug, Clone, Default)]
#[allow(dead_code)]
pub struct SpeedtestResult {
    // 下载
    pub download_recv_mbps: f64,  // 客户端接收速率（权威）
    pub download_send_mbps: f64,  // 服务端发送速率（对比，0 表示无回报）
    // 上传
    pub upload_send_mbps: f64,    // 客户端发送速率
    pub upload_recv_mbps: f64,    // 服务端接收速率（权威，0 表示无回报）
    // UDP 统计（仅 UDP 模式有效，TCP 为 0）
    pub udp_lost: u64,            // 丢失数据包数
    pub udp_total: u64,           // 发送数据包总数
    pub udp_out_of_order: u64,    // 乱序包数
    pub udp_duplicate: u64,       // 重复包数
    pub udp_jitter_ms: f64,       // 抖动（毫秒）
    // 延迟
    pub latency_ms: f64,
}

/// Run speedtest against endpoints
pub async fn run_speedtest(
    endpoints: &[String],
    args: &crate::SpeedtestArgs,
    params: &SpeedtestParams,
) -> anyhow::Result<Vec<SpeedtestResult>> {
    let mut results = Vec::new();

    for endpoint in endpoints {
        let addr = if endpoint.contains(':') {
            endpoint.clone()
        } else {
            format!("{}:6667", endpoint)
        };

        let result = if args.mode == "udp" {
            run_udp_speedtest_single(&addr, args, params).await?
        } else {
            run_tcp_speedtest_single(&addr, args, params).await?
        };

        results.push(result);
    }

    Ok(results)
}

async fn run_tcp_speedtest_single(
    addr: &str,
    args: &crate::SpeedtestArgs,
    params: &SpeedtestParams,
) -> anyhow::Result<SpeedtestResult> {
    use tokio::net::TcpStream;
    use std::time::{Duration, Instant};

    let pkt_size = params.tcp_packet_size;

    let (dl_recv_mbps, dl_send_mbps, ul_send_mbps, ul_recv_mbps) = match args.bidir.as_str() {
        "dl" => {
            // Concurrent download, time-driven by dl_timeout seconds.
            let concurrency = args.dl_concurrency.max(1) as usize;
            let dl_dur = args.dl_timeout;
            let mut handles = Vec::new();
            for _ in 0..concurrency {
                let addr = addr.to_string();
                let p = params.clone();
                handles.push(tokio::spawn(async move {
                    tcp_download(&addr, dl_dur, pkt_size, &p).await
                }));
            }

            let total_start = Instant::now();
            let mut recv_sum: u64 = 0;
            let mut send_sum: u64 = 0;
            for handle in handles {
                if let Ok(Ok((recv, send))) = handle.await {
                    recv_sum += recv;
                    send_sum += send;
                }
            }
            let elapsed = total_start.elapsed().as_secs_f64();
            let recv_mbps = if elapsed > 0.0 { (recv_sum as f64 * 8.0) / (elapsed * 1_000_000.0) } else { 0.0 };
            let send_mbps = if elapsed > 0.0 { (send_sum as f64 * 8.0) / (elapsed * 1_000_000.0) } else { 0.0 };
            (recv_mbps, send_mbps, 0.0, 0.0)
        }
        "ul" => {
            // Concurrent upload, time-driven by ul_timeout seconds.
            let concurrency = args.ul_concurrency.max(1) as usize;
            let ul_dur = args.ul_timeout;
            let mut handles = Vec::new();
            for _ in 0..concurrency {
                let addr = addr.to_string();
                let p = params.clone();
                handles.push(tokio::spawn(async move {
                    tcp_upload(&addr, ul_dur, pkt_size, &p).await
                }));
            }

            let total_start = Instant::now();
            let mut send_sum: u64 = 0;
            let mut recv_sum: u64 = 0;
            for handle in handles {
                if let Ok(Ok((send, recv))) = handle.await {
                    send_sum += send;
                    recv_sum += recv;
                }
            }
            let elapsed = total_start.elapsed().as_secs_f64();
            let send_mbps = if elapsed > 0.0 { (send_sum as f64 * 8.0) / (elapsed * 1_000_000.0) } else { 0.0 };
            let recv_mbps = if elapsed > 0.0 { (recv_sum as f64 * 8.0) / (elapsed * 1_000_000.0) } else { 0.0 };
            (0.0, 0.0, send_mbps, recv_mbps)
        }
        _ => {
            // Both: download and upload concurrently (simultaneous bidirectional).
            let dl_concurrency = args.dl_concurrency.max(1) as usize;
            let ul_concurrency = args.ul_concurrency.max(1) as usize;
            let dl_dur = args.dl_timeout;
            let ul_dur = args.ul_timeout;

            // 返回 (dl_recv, dl_send, ul_send, ul_recv)
            type TcpBothResult = anyhow::Result<(u64, u64, u64, u64)>;
            let mut handles: Vec<tokio::task::JoinHandle<TcpBothResult>>
                = Vec::with_capacity(dl_concurrency + ul_concurrency);

            for _ in 0..dl_concurrency {
                let addr = addr.to_string();
                let p = params.clone();
                handles.push(tokio::spawn(async move {
                    let (r, s) = tcp_download(&addr, dl_dur, pkt_size, &p).await?;
                    Ok::<_, anyhow::Error>((r, s, 0u64, 0u64))
                }));
            }
            for _ in 0..ul_concurrency {
                let addr = addr.to_string();
                let p = params.clone();
                handles.push(tokio::spawn(async move {
                    let (s, r) = tcp_upload(&addr, ul_dur, pkt_size, &p).await?;
                    Ok::<_, anyhow::Error>((0u64, 0u64, s, r))
                }));
            }

            let total_start = Instant::now();
            let mut dl_recv_sum: u64 = 0;
            let mut dl_send_sum: u64 = 0;
            let mut ul_send_sum: u64 = 0;
            let mut ul_recv_sum: u64 = 0;
            for handle in handles {
                if let Ok(Ok((dr, ds, us, ur))) = handle.await {
                    dl_recv_sum += dr;
                    dl_send_sum += ds;
                    ul_send_sum += us;
                    ul_recv_sum += ur;
                }
            }
            let elapsed = total_start.elapsed().as_secs_f64();
            let dl_recv_mbps = if elapsed > 0.0 { (dl_recv_sum as f64 * 8.0) / (elapsed * 1_000_000.0) } else { 0.0 };
            let dl_send_mbps = if elapsed > 0.0 { (dl_send_sum as f64 * 8.0) / (elapsed * 1_000_000.0) } else { 0.0 };
            let ul_send_mbps = if elapsed > 0.0 { (ul_send_sum as f64 * 8.0) / (elapsed * 1_000_000.0) } else { 0.0 };
            let ul_recv_mbps = if elapsed > 0.0 { (ul_recv_sum as f64 * 8.0) / (elapsed * 1_000_000.0) } else { 0.0 };

            (dl_recv_mbps, dl_send_mbps, ul_send_mbps, ul_recv_mbps)
        }
    };

    // Measure latency via TCP connect time
    let latency_ms = match tokio::time::timeout(Duration::from_secs(2), async {
        let start = std::time::Instant::now();
        let _ = TcpStream::connect(addr).await?;
        Ok::<_, std::io::Error>(start.elapsed().as_secs_f64() * 1000.0)
    }).await {
        Ok(Ok(ms)) => ms,
        _ => 0.0,
    };

    Ok(SpeedtestResult {
        download_recv_mbps: dl_recv_mbps,
        download_send_mbps: dl_send_mbps,
        upload_send_mbps: ul_send_mbps,
        upload_recv_mbps: ul_recv_mbps,
        udp_lost: 0,
        udp_total: 0,
        udp_out_of_order: 0,
        udp_duplicate: 0,
        udp_jitter_ms: 0.0,
        latency_ms,
    })
}

/// Parse a TCP control message from a byte slice. Returns (type, byte_count) if
/// the magic prefix is found at the start of `data` (which must be >= 17 bytes).
fn parse_ctrl_msg(data: &[u8]) -> Option<(u8, u64)> {
    use dping::params::{TCP_CTRL_MAGIC, TCP_CTRL_MSG_LEN};
    if data.len() < TCP_CTRL_MSG_LEN || &data[..8] != TCP_CTRL_MAGIC.as_slice() {
        return None;
    }
    let msg_type = data[8];
    let byte_count = u64::from_be_bytes([
        data[9], data[10], data[11], data[12],
        data[13], data[14], data[15], data[16],
    ]);
    Some((msg_type, byte_count))
}

/// Search a byte buffer for the TCP control message magic, returning the last
/// match's (type, byte_count). Scanning from the end biases toward the final
/// RESULT frame appended by the server.
fn find_ctrl_msg(data: &[u8]) -> Option<(u8, u64)> {
    use dping::params::{TCP_CTRL_MAGIC, TCP_CTRL_MSG_LEN};
    if data.len() < TCP_CTRL_MSG_LEN {
        return None;
    }
    // Scan from the end; the RESULT frame is the last thing the server sends.
    let start = data.len() - TCP_CTRL_MSG_LEN;
    for i in (0..=start).rev() {
        if &data[i..i + 8] == TCP_CTRL_MAGIC.as_slice() {
            return parse_ctrl_msg(&data[i..]);
        }
    }
    None
}

/// Single TCP download connection — streams data for `duration_secs` seconds
/// (or until the server closes). Returns `(bytes_received, server_bytes_sent)`.
/// `server_bytes_sent` is the authoritative sender-side count reported by the
/// server via a RESULT control frame; 0 if unavailable (old server).
async fn tcp_download(addr: &str, duration_secs: u64, chunk_size: usize, params: &SpeedtestParams) -> anyhow::Result<(u64, u64)> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpStream;
    use std::time::Duration;
    use dping::params::TCP_CTRL_MSG_LEN;

    let mut stream = TcpStream::connect(addr).await?;
    stream.set_nodelay(params.tcp_nodelay).ok();

    // Apply client-side socket buffer tuning
    let sock_ref = socket2::SockRef::from(&stream);
    if let Some(val) = params.tcp_recv_buffer {
        let _ = sock_ref.set_recv_buffer_size(val);
    }
    if let Some(val) = params.tcp_send_buffer {
        let _ = sock_ref.set_send_buffer_size(val);
    }

    let req = format!("DOWNLOAD {}", duration_secs);
    stream.write_all(req.as_bytes()).await?;
    stream.flush().await?;

    let test_deadline = tokio::time::Instant::now() + Duration::from_secs(duration_secs);
    // Grace period beyond the test deadline to collect the trailing RESULT frame.
    let hard_deadline = test_deadline + Duration::from_secs(2);
    let mut buf = vec![0u8; chunk_size];
    let mut received: u64 = 0;

    // Rolling tail buffer to capture the RESULT control frame (17 bytes)
    // that the server appends after the data stream.
    let tail_cap = TCP_CTRL_MSG_LEN * 2;
    let mut tail: Vec<u8> = Vec::with_capacity(tail_cap);

    let mut prog_interval = tokio::time::interval(Duration::from_secs(1));
    prog_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    prog_interval.tick().await; // skip immediate
    let mut last_prog_received: u64 = 0;
    let mut elapsed_secs: u64 = 0;

    loop {
        tokio::select! {
            biased;
            _ = prog_interval.tick() => {
                if tokio::time::Instant::now() < test_deadline {
                    elapsed_secs += 1;
                    let rate = ((received - last_prog_received) as f64 * 8.0) / 1_000_000.0;
                    eprintln!("[{}s] Download: {:.2} Mbps (recv)", elapsed_secs, rate);
                    last_prog_received = received;
                }
            }
            r = tokio::time::timeout_at(hard_deadline, stream.read(&mut buf)) => {
                match r {
                    Ok(Ok(0)) => break,        // server half-closed (after RESULT + shutdown)
                    Ok(Ok(n)) => {
                        received += n as u64;
                        // Append to tail buffer, trimming to tail_cap.
                        let take = n.min(tail_cap);
                        let src = &buf[n - take..n];
                        if tail.len() + take > tail_cap {
                            let overflow = tail.len() + take - tail_cap;
                            tail.drain(..overflow);
                        }
                        tail.extend_from_slice(src);
                    }
                    Ok(Err(_)) => break,
                    Err(_) => break,           // hard deadline reached
                }
            }
        }
    }

    // Try to extract the server's sent-byte count from the trailing RESULT frame.
    let server_sent = find_ctrl_msg(&tail)
        .filter(|(t, _)| *t == dping::params::CTRL_RESULT)
        .map(|(_, c)| c)
        .unwrap_or(0);
    // The 17-byte control frame is counted in `received`; subtract it if found.
    let actual_received = if server_sent > 0 { received.saturating_sub(TCP_CTRL_MSG_LEN as u64) } else { received };

    Ok((actual_received, server_sent))
}

/// Single TCP upload connection — streams data for `duration_secs` seconds.
/// Returns `(bytes_sent, server_bytes_received)`. The server reports its
/// authoritative received count via PROG/RESULT control frames on the reverse
/// channel; the final RESULT value is returned.
async fn tcp_upload(addr: &str, duration_secs: u64, chunk_size: usize, params: &SpeedtestParams) -> anyhow::Result<(u64, u64)> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpStream;
    use std::time::Duration;
    use dping::params::{TCP_CTRL_MSG_LEN, CTRL_RESULT};

    let stream = TcpStream::connect(addr).await?;
    stream.set_nodelay(params.tcp_nodelay).ok();

    // Apply client-side socket buffer tuning
    let sock_ref = socket2::SockRef::from(&stream);
    if let Some(val) = params.tcp_recv_buffer {
        let _ = sock_ref.set_recv_buffer_size(val);
    }
    if let Some(val) = params.tcp_send_buffer {
        let _ = sock_ref.set_send_buffer_size(val);
    }

    let (mut reader, mut writer) = stream.into_split();

    // Send UPLOAD request on the writer half first.
    let req = format!("UPLOAD {}", duration_secs);
    writer.write_all(req.as_bytes()).await?;
    writer.flush().await?;

    let deadline = tokio::time::Instant::now() + Duration::from_secs(duration_secs);
    let chunk = vec![0u8; chunk_size];

    // Writer task: pump data until deadline, then shutdown write half.
    let writer_handle: tokio::task::JoinHandle<anyhow::Result<u64>> = tokio::spawn(async move {
        let mut sent: u64 = 0;
        loop {
            match tokio::time::timeout_at(deadline, writer.write_all(&chunk)).await {
                Ok(Ok(())) => sent += chunk.len() as u64,
                Ok(Err(_)) => break,
                Err(_) => break, // time's up
            }
        }
        let _ = writer.flush().await;
        let _ = writer.shutdown().await;
        Ok(sent)
    });

    // Reader task: collect PROG/RESULT control frames from the reverse channel.
    let reader_handle: tokio::task::JoinHandle<anyhow::Result<u64>> = tokio::spawn(async move {
        let mut ctrl_buf = vec![0u8; TCP_CTRL_MSG_LEN];
        let mut accum: Vec<u8> = Vec::with_capacity(TCP_CTRL_MSG_LEN * 2);
        let mut last_report: u64 = 0;
        let mut final_result: u64 = 0;
        let mut elapsed_secs: u64 = 0;
        let mut prog_interval = tokio::time::interval(Duration::from_secs(1));
        prog_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        prog_interval.tick().await;

        // Read until EOF or a generous grace period after the test deadline.
        let read_deadline = deadline + Duration::from_secs(5);
        loop {
            tokio::select! {
                biased;
                _ = prog_interval.tick() => {
                    if tokio::time::Instant::now() < deadline {
                        elapsed_secs += 1;
                        let rate = (last_report as f64 * 8.0) / 1_000_000.0;
                        eprintln!("[{}s] Upload: {:.2} Mbps (server-recv)", elapsed_secs, rate);
                    }
                }
                r = tokio::time::timeout_at(read_deadline, reader.read(&mut ctrl_buf)) => {
                    match r {
                        Ok(Ok(0)) => break, // server closed
                        Ok(Ok(n)) => {
                            accum.extend_from_slice(&ctrl_buf[..n]);
                            // Scan accum for any complete control frames.
                            while accum.len() >= TCP_CTRL_MSG_LEN {
                                if let Some((mt, bc)) = parse_ctrl_msg(&accum[..TCP_CTRL_MSG_LEN]) {
                                    if mt == CTRL_RESULT {
                                        final_result = bc;
                                    } else if mt == dping::params::CTRL_PROG {
                                        last_report = bc;
                                    }
                                    accum.drain(..TCP_CTRL_MSG_LEN);
                                } else {
                                    // Not a control frame at offset 0; drop one byte and rescan.
                                    accum.remove(0);
                                }
                            }
                            if final_result > 0 {
                                break;
                            }
                        }
                        Ok(Err(_)) => break,
                        Err(_) => break, // read deadline
                    }
                }
            }
        }
        // Prefer final RESULT; fall back to last PROG.
        Ok(if final_result > 0 { final_result } else { last_report })
    });

    let sent = writer_handle.await??;
    let server_recv = reader_handle.await??;
    Ok((sent, server_recv))
}

/// UDP 丢包/乱序/jitter 统计状态机
struct UdpSeqTracker {
    expected_seq: u32,
    last_max_seq: u32,
    lost: u64,
    out_of_order: u64,
    duplicate: u64,
    packets: u64,
    last_recv: Option<std::time::Instant>,
    last_transit: f64,
    jitter: f64,
}

impl UdpSeqTracker {
    fn new() -> Self {
        Self {
            expected_seq: 0,
            last_max_seq: 0,
            lost: 0,
            out_of_order: 0,
            duplicate: 0,
            packets: 0,
            last_recv: None,
            last_transit: 0.0,
            jitter: 0.0,
        }
    }

    /// 处理一个数据包的 seq，更新丢包/乱序/jitter 统计。
    fn on_packet(&mut self, seq: u32, now: std::time::Instant) {
        self.packets += 1;

        if seq == self.expected_seq {
            self.expected_seq = seq.wrapping_add(1);
            if seq >= self.last_max_seq || self.last_max_seq == 0 {
                self.last_max_seq = seq;
            }
        } else {
            let gap = seq.wrapping_sub(self.expected_seq);
            if gap > 0 && gap < u32::MAX / 2 {
                // 丢包
                self.lost += gap as u64;
                self.expected_seq = seq.wrapping_add(1);
                self.last_max_seq = seq;
            } else if seq <= self.last_max_seq {
                // 重复或乱序回退
                if seq < self.expected_seq.wrapping_sub(1) {
                    self.out_of_order += 1;
                } else {
                    self.duplicate += 1;
                }
            } else {
                self.out_of_order += 1;
            }
        }

        // jitter (RFC 3550 简化版 EWMA)
        if let Some(prev) = self.last_recv {
            let transit = now.duration_since(prev).as_secs_f64() * 1000.0;
            let delta = (transit - self.last_transit).abs();
            self.jitter += delta - (self.jitter / 16.0);
            self.last_transit = transit;
        }
        self.last_recv = Some(now);
    }
}

/// 解析 UDP 控制包文本。返回 `(bytes, lost, total, jitter_ms)`。
/// 控制包格式: `PROG <bytes> <lost> <total> <jitter>\n` 或 `RESULT <bytes> <lost> <total> <jitter>\n`
fn parse_udp_ctrl(packet: &[u8]) -> Option<(&'static str, u64, u64, u64, f64)> {
    use dping::params::{UDP_CTRL_PROG, UDP_CTRL_RESULT, UDP_CTRL_MAX_LEN};
    if packet.len() > UDP_CTRL_MAX_LEN {
        return None;
    }
    let s = std::str::from_utf8(packet).ok()?.trim();
    let (kind, rest) = if let Some(r) = s.strip_prefix(UDP_CTRL_PROG) {
        ("PROG", r)
    } else {
        let r = s.strip_prefix(UDP_CTRL_RESULT)?;
        ("RESULT", r)
    };
    let parts: Vec<&str> = rest.split_whitespace().collect();
    let bytes: u64 = parts.first().and_then(|x| x.parse().ok()).unwrap_or(0);
    let lost: u64 = parts.get(1).and_then(|x| x.parse().ok()).unwrap_or(0);
    let total: u64 = parts.get(2).and_then(|x| x.parse().ok()).unwrap_or(0);
    let jitter: f64 = parts.get(3).and_then(|x| x.parse().ok()).unwrap_or(0.0);
    Some((kind, bytes, lost, total, jitter))
}

/// UDP 下载：服务端发送数据，客户端接收并维护 seq 状态机。
/// 返回 `(bytes_received, server_bytes_sent, lost, total, jitter_ms)`。
async fn udp_download(addr: &str, duration_secs: u64, params: &SpeedtestParams) -> anyhow::Result<(u64, u64, u64, u64, f64)> {
    use tokio::net::UdpSocket;
    use std::time::Duration;
    use dping::params::UDP_CTRL_DONE;

    let socket = UdpSocket::bind("0.0.0.0:0").await?;
    socket.connect(addr).await?;

    // Apply client-side socket buffer tuning
    let sock_ref = socket2::SockRef::from(&socket);
    if let Some(val) = params.udp_recv_buffer {
        let _ = sock_ref.set_recv_buffer_size(val);
    }
    if let Some(val) = params.udp_send_buffer {
        let _ = sock_ref.set_send_buffer_size(val);
    }

    let req = format!("DOWNLOAD {}", duration_secs);
    socket.send(req.as_bytes()).await?;

    let start = tokio::time::Instant::now();
    let test_deadline = start + Duration::from_secs(duration_secs);
    let hard_deadline = test_deadline + Duration::from_secs(2);
    let recv_buf_size = std::cmp::max(65536, params.udp_packet_size + 4);
    let mut buf = vec![0u8; recv_buf_size];
    let mut received: u64 = 0;
    let mut tracker = UdpSeqTracker::new();
    let mut server_sent: u64 = 0;
    let mut server_lost: u64 = 0;
    let mut server_total: u64 = 0;

    let mut prog_interval = tokio::time::interval(Duration::from_secs(1));
    prog_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    prog_interval.tick().await;
    let mut last_prog_received: u64 = 0;
    let mut elapsed_secs: u64 = 0;

    loop {
        tokio::select! {
            biased;
            _ = prog_interval.tick() => {
                if tokio::time::Instant::now() < test_deadline {
                    elapsed_secs += 1;
                    let rate = ((received - last_prog_received) as f64 * 8.0) / 1_000_000.0;
                    eprintln!("[{}s] Download: {:.2} Mbps (recv)", elapsed_secs, rate);
                    last_prog_received = received;
                }
            }
            r = tokio::time::timeout_at(hard_deadline, socket.recv(&mut buf)) => {
                match r {
                    Ok(Ok(n)) => {
                        // DONE marker
                        if n == UDP_CTRL_DONE.len() && &buf[..n] == UDP_CTRL_DONE {
                            break;
                        }
                        // 控制包判断
                        if let Some((kind, b, l, t, _j)) = parse_udp_ctrl(&buf[..n]) {
                            if kind == "RESULT" {
                                server_sent = b;
                                server_lost = l;
                                server_total = t;
                            }
                            continue;
                        }
                        // 数据包: 前 4 字节 seq
                        if n >= 4 {
                            let seq = u32::from_be_bytes([buf[0], buf[1], buf[2], buf[3]]);
                            received += n as u64;
                            tracker.on_packet(seq, std::time::Instant::now());
                        }
                    }
                    _ => break,
                }
            }
        }
    }

    // 下载方向以客户端统计为准；服务端回报用于对比。
    let lost = if tracker.lost > 0 { tracker.lost } else { server_lost };
    let total = if tracker.packets > 0 { tracker.packets + lost } else { server_total };
    Ok((received, server_sent, lost, total, tracker.jitter))
}

/// UDP 上传：客户端发送数据（含 seq），服务端接收并回报丢包统计。
/// 返回 `(bytes_sent, server_bytes_received, lost, total, jitter_ms)`。
async fn udp_upload(addr: &str, duration_secs: u64, params: &SpeedtestParams) -> anyhow::Result<(u64, u64, u64, u64, f64)> {
    use tokio::net::UdpSocket;
    use std::time::Duration;
    use dping::params::UDP_CTRL_DONE;

    let socket = UdpSocket::bind("0.0.0.0:0").await?;
    socket.connect(addr).await?;

    // Apply client-side socket buffer tuning
    let sock_ref = socket2::SockRef::from(&socket);
    if let Some(val) = params.udp_recv_buffer {
        let _ = sock_ref.set_recv_buffer_size(val);
    }
    if let Some(val) = params.udp_send_buffer {
        let _ = sock_ref.set_send_buffer_size(val);
    }

    let req = format!("UPLOAD {}", duration_secs);
    socket.send(req.as_bytes()).await?;

    let deadline = tokio::time::Instant::now() + Duration::from_secs(duration_secs);
    let pkt_size = params.udp_packet_size;
    let payload = vec![0u8; pkt_size];
    let mut packet = vec![0u8; 4 + pkt_size];

    let socket = std::sync::Arc::new(socket);

    // Sender 任务
    let sender_socket = socket.clone();
    let sender_handle: tokio::task::JoinHandle<anyhow::Result<(u64, u32)>> = tokio::spawn(async move {
        let mut local_seq: u32 = 0;
        let mut local_sent: u64 = 0;
        loop {
            if tokio::time::Instant::now() >= deadline {
                break;
            }
            packet[..4].copy_from_slice(&local_seq.to_be_bytes());
            packet[4..].copy_from_slice(&payload);
            match sender_socket.send(&packet).await {
                Ok(_) => {
                    local_sent += packet.len() as u64;
                    local_seq = local_seq.wrapping_add(1);
                }
                Err(_) => break,
            }
        }
        // 发送 DONE 标记
        let _ = sender_socket.send(UDP_CTRL_DONE).await;
        Ok((local_sent, local_seq))
    });

    // Receiver 任务：接收服务端 PROG/RESULT 控制包
    let receiver_socket = socket.clone();
    let receiver_handle: tokio::task::JoinHandle<anyhow::Result<(u64, u64, u64, f64)>> = tokio::spawn(async move {
        let recv_buf_size = std::cmp::max(65536, pkt_size + 4);
        let mut rbuf = vec![0u8; recv_buf_size];
        let mut server_recv: u64 = 0;
        let mut lost: u64 = 0;
        let mut total: u64 = 0;
        let mut jitter: f64 = 0.0;
        let mut last_prog: u64 = 0;
        let read_deadline = deadline + Duration::from_secs(5);

        let mut prog_interval = tokio::time::interval(Duration::from_secs(1));
        prog_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        prog_interval.tick().await;
        let mut elapsed_secs: u64 = 0;

        loop {
            tokio::select! {
                biased;
                _ = prog_interval.tick() => {
                    if tokio::time::Instant::now() < deadline {
                        elapsed_secs += 1;
                        let rate = (last_prog as f64 * 8.0) / 1_000_000.0;
                        let loss_pct = if total > 0 { (lost as f64 / total as f64) * 100.0 } else { 0.0 };
                        eprintln!("[{}s] Upload: {:.2} Mbps (server-recv), lost: {}/{} ({:.2}%)",
                            elapsed_secs, rate, lost, total, loss_pct);
                    }
                }
                r = tokio::time::timeout_at(read_deadline, receiver_socket.recv(&mut rbuf)) => {
                    match r {
                        Ok(Ok(n)) => {
                            if let Some((kind, b, l, t, j)) = parse_udp_ctrl(&rbuf[..n]) {
                                if kind == "RESULT" {
                                    server_recv = b;
                                    lost = l;
                                    total = t;
                                    jitter = j;
                                    break;
                                } else if kind == "PROG" {
                                    last_prog = b;
                                    lost = l;
                                    total = t;
                                    jitter = j;
                                }
                            }
                            // 忽略其他包（如回环的数据包）
                        }
                        _ => break,
                    }
                }
            }
        }
        Ok((server_recv, lost, total, jitter))
    });

    let (sent, _final_seq) = sender_handle.await??;
    let (server_recv, lost, total, jitter) = receiver_handle.await??;
    Ok((sent, server_recv, lost, total, jitter))
}

async fn run_udp_speedtest_single(
    addr: &str,
    args: &crate::SpeedtestArgs,
    params: &SpeedtestParams,
) -> anyhow::Result<SpeedtestResult> {
    use std::time::Instant;

    let (dl_recv, dl_send, dl_lost, dl_total, dl_jitter, ul_send, ul_recv, ul_lost, ul_total, ul_jitter) = match args.bidir.as_str() {
        "dl" => {
            let dur = args.dl_timeout;
            let concurrency = args.dl_concurrency.max(1) as usize;
            let mut handles = Vec::new();
            for _ in 0..concurrency {
                let addr = addr.to_string();
                let p = params.clone();
                handles.push(tokio::spawn(async move { udp_download(&addr, dur, &p).await }));
            }
            let total_start = Instant::now();
            let mut recv_sum: u64 = 0;
            let mut send_sum: u64 = 0;
            let mut lost_sum: u64 = 0;
            let mut total_sum: u64 = 0;
            let mut jitter_max: f64 = 0.0;
            for h in handles {
                if let Ok(Ok((r, s, l, t, j))) = h.await {
                    recv_sum += r;
                    send_sum += s;
                    lost_sum += l;
                    total_sum += t;
                    if j > jitter_max { jitter_max = j; }
                }
            }
            let elapsed = total_start.elapsed().as_secs_f64();
            let dl_mbps = if elapsed > 0.0 { (recv_sum as f64 * 8.0) / (elapsed * 1_000_000.0) } else { 0.0 };
            let dl_send_mbps = if elapsed > 0.0 { (send_sum as f64 * 8.0) / (elapsed * 1_000_000.0) } else { 0.0 };
            (dl_mbps, dl_send_mbps, lost_sum, total_sum, jitter_max, 0.0, 0.0, 0u64, 0u64, 0.0)
        }
        "ul" => {
            let dur = args.ul_timeout;
            let concurrency = args.ul_concurrency.max(1) as usize;
            let mut handles = Vec::new();
            for _ in 0..concurrency {
                let addr = addr.to_string();
                let p = params.clone();
                handles.push(tokio::spawn(async move { udp_upload(&addr, dur, &p).await }));
            }
            let total_start = Instant::now();
            let mut send_sum: u64 = 0;
            let mut recv_sum: u64 = 0;
            let mut lost_sum: u64 = 0;
            let mut total_sum: u64 = 0;
            let mut jitter_max: f64 = 0.0;
            for h in handles {
                if let Ok(Ok((s, r, l, t, j))) = h.await {
                    send_sum += s;
                    recv_sum += r;
                    lost_sum += l;
                    total_sum += t;
                    if j > jitter_max { jitter_max = j; }
                }
            }
            let elapsed = total_start.elapsed().as_secs_f64();
            let ul_send_mbps = if elapsed > 0.0 { (send_sum as f64 * 8.0) / (elapsed * 1_000_000.0) } else { 0.0 };
            let ul_recv_mbps = if elapsed > 0.0 { (recv_sum as f64 * 8.0) / (elapsed * 1_000_000.0) } else { 0.0 };
            (0.0, 0.0, 0u64, 0u64, 0.0, ul_send_mbps, ul_recv_mbps, lost_sum, total_sum, jitter_max)
        }
        _ => {
            // both: 并发下载 + 上传
            let dl_concurrency = args.dl_concurrency.max(1) as usize;
            let ul_concurrency = args.ul_concurrency.max(1) as usize;
            let dl_dur = args.dl_timeout;
            let ul_dur = args.ul_timeout;
            // (a, b, c, d, jitter, "dl"|"ul") — a/b 是收发字节，c/d 是丢包/总数
            type UdpBothResult = anyhow::Result<(u64, u64, u64, u64, f64, &'static str)>;
            let mut handles: Vec<tokio::task::JoinHandle<UdpBothResult>> = Vec::new();
            for _ in 0..dl_concurrency {
                let addr = addr.to_string();
                let p = params.clone();
                handles.push(tokio::spawn(async move {
                    let (r, s, l, t, j) = udp_download(&addr, dl_dur, &p).await?;
                    Ok::<_, anyhow::Error>((r, s, l, t, j, "dl"))
                }));
            }
            for _ in 0..ul_concurrency {
                let addr = addr.to_string();
                let p = params.clone();
                handles.push(tokio::spawn(async move {
                    let (s, r, l, t, j) = udp_upload(&addr, ul_dur, &p).await?;
                    Ok::<_, anyhow::Error>((s, r, l, t, j, "ul"))
                }));
            }
            let total_start = Instant::now();
            let mut dl_recv_sum: u64 = 0;
            let mut dl_send_sum: u64 = 0;
            let mut ul_send_sum: u64 = 0;
            let mut ul_recv_sum: u64 = 0;
            let mut dl_lost: u64 = 0;
            let mut dl_total: u64 = 0;
            let mut ul_lost: u64 = 0;
            let mut ul_total: u64 = 0;
            let mut dl_jitter: f64 = 0.0;
            let mut ul_jitter: f64 = 0.0;
            for h in handles {
                if let Ok(Ok((a, b, c, d, j, dir))) = h.await {
                    if dir == "dl" {
                        dl_recv_sum += a;
                        dl_send_sum += b;
                        dl_lost += c;
                        dl_total += d;
                        if j > dl_jitter { dl_jitter = j; }
                    } else {
                        ul_send_sum += a;
                        ul_recv_sum += b;
                        ul_lost += c;
                        ul_total += d;
                        if j > ul_jitter { ul_jitter = j; }
                    }
                }
            }
            let elapsed = total_start.elapsed().as_secs_f64();
            let dl_recv_mbps = if elapsed > 0.0 { (dl_recv_sum as f64 * 8.0) / (elapsed * 1_000_000.0) } else { 0.0 };
            let dl_send_mbps = if elapsed > 0.0 { (dl_send_sum as f64 * 8.0) / (elapsed * 1_000_000.0) } else { 0.0 };
            let ul_send_mbps = if elapsed > 0.0 { (ul_send_sum as f64 * 8.0) / (elapsed * 1_000_000.0) } else { 0.0 };
            let ul_recv_mbps = if elapsed > 0.0 { (ul_recv_sum as f64 * 8.0) / (elapsed * 1_000_000.0) } else { 0.0 };
            (dl_recv_mbps, dl_send_mbps, dl_lost, dl_total, dl_jitter, ul_send_mbps, ul_recv_mbps, ul_lost, ul_total, ul_jitter)
        }
    };

    Ok(SpeedtestResult {
        download_recv_mbps: dl_recv,
        download_send_mbps: dl_send,
        upload_send_mbps: ul_send,
        upload_recv_mbps: ul_recv,
        udp_lost: ul_lost.max(dl_lost),
        udp_total: ul_total.max(dl_total),
        udp_out_of_order: 0,
        udp_duplicate: 0,
        udp_jitter_ms: ul_jitter.max(dl_jitter),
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

/// Pretty-print JSON string with jq-compatible syntax highlighting
fn print_json_highlighted(json_str: &str) {
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(json_str) {
        if let Ok(pretty) = serde_json::to_string_pretty(&value) {
            for line in pretty.lines() {
                let indent_len = line.len() - line.trim_start().len();
                let trimmed = line.trim_start();

                // Detect key-value pattern: "key": value
                if trimmed.starts_with('"') && trimmed.contains("\":") {
                    if let Some(colon_pos) = trimmed.find("\":") {
                        let key_part = &trimmed[..colon_pos + 1]; // "key"
                        let after_key = &trimmed[colon_pos + 1..]; // : value
                        let value_trimmed = after_key.trim_start_matches(':').trim_start();

                        // Determine value color
                        let colored_value = color_json_value(value_trimmed);

                        print!("{}", " ".repeat(indent_len));
                        print!("{}", key_part.blue());
                        print!(": ");
                        println!("{}", colored_value);
                        continue;
                    }
                }

                // Standalone value (array elements, etc.)
                let colored = color_json_line(trimmed);
                print!("{}", " ".repeat(indent_len));
                println!("{}", colored);
            }
            return;
        }
    }
    println!("{}", json_str);
}

/// Color a JSON value string (jq-compatible colors)
fn color_json_value(val: &str) -> String {
    let val = val.trim_end_matches(',');

    if val.starts_with('"') {
        // String value
        val.green().to_string()
    } else if val == "true" || val == "false" || val == "null" {
        // Boolean/null
        val.yellow().to_string()
    } else if val.starts_with(|c: char| c.is_ascii_digit() || c == '-') {
        // Number — jq uses default color (no color)
        val.normal().to_string()
    } else {
        // Object/array start or other
        val.normal().to_string()
    }
}

/// Color a full JSON line (for non key-value lines)
fn color_json_line(line: &str) -> String {
    if line.starts_with('"') {
        // String value (array element)
        line.green().to_string()
    } else if line == "true" || line == "false" || line == "null" {
        line.yellow().to_string()
    } else if line.starts_with(|c: char| c.is_ascii_digit() || c == '-') {
        // Number — default color
        line.normal().to_string()
    } else {
        // Brackets, braces, etc. — default
        line.normal().to_string()
    }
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
