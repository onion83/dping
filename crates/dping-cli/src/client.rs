use colored::*;
use dping::config::SpeedtestParams;
use dping::noise;
use dping::params::*;
use serde_json::Value;
use std::collections::HashMap;
use std::time::Duration;

use crate::noise_http;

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
        "ping" => {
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

/// Build the plaintext HTTP client (used when no PSK / transport tunnel is active).
fn build_http_client() -> anyhow::Result<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(|e| anyhow::anyhow!("failed to build HTTP client: {}", e))
}

/// Resolve the `host:port` to connect to when transport (Noise tunnel) mode is
/// enabled.
///
/// The tunnel shares the server's regular API port — the server auto-detects the
/// tunnel per connection via the `NOIS` magic prefix, so no separate port is
/// needed. `noise_port` is retained only for backward compatibility with existing
/// CLI invocations and is intentionally ignored here.
pub(crate) fn tunnel_endpoint(endpoint: &str, _noise_port: u16) -> String {
    endpoint.to_string()
}

/// Run probes against endpoints sequentially.
///
/// When `enc_key` is set the whole HTTP exchange is tunneled through Noise (transport
/// mode) — the request line, headers and body are all encrypted, so packet capture
/// sees only the handshake plus ciphertext frames. `noise_port` is the server's
/// Noise listener port used in that case.
pub async fn probe_sequential(
    endpoints: &[String],
    query: &str,
    enc_key: Option<&str>,
    request_method: &str,
    noise_port: u16,
    debug: bool,
) -> anyhow::Result<Vec<Value>> {
    let transport = enc_key.is_some();
    let client = if !transport {
        Some(build_http_client()?)
    } else {
        None
    };

    let mut results = Vec::new();
    for endpoint in endpoints {
        if debug {
            print_debug_header(endpoint);
        }

        let ep = if transport {
            tunnel_endpoint(endpoint, noise_port)
        } else {
            endpoint.clone()
        };

        let result = if transport {
            probe_single_tunnel(&ep, query, enc_key.unwrap(), request_method, debug).await
        } else if request_method == "POST" {
            probe_single_post(client.as_ref().unwrap(), &ep, query, debug).await
        } else {
            probe_single_get(client.as_ref().unwrap(), &ep, query, debug).await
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

/// Determine API path from query string
/// - unlock: /unlock
/// - shell: /shell (has command= parameter without type=)
/// - others: /probe
fn api_path_from_query(query: &str) -> &str {
    if query.contains("type=unlock") {
        "/unlock"
    } else if query.contains("command=") && !query.contains("type=") {
        "/shell"
    } else {
        "/probe"
    }
}

/// Single unencrypted GET request
async fn probe_single_get(
    client: &reqwest::Client,
    endpoint: &str,
    query: &str,
    debug: bool,
) -> anyhow::Result<Value> {
    let path = api_path_from_query(query);
    let url = format!("http://{}{}?{}", endpoint, path, query);

    if debug {
        print_debug_request(endpoint, "GET", &format!("{}?{}", path, query), None);
    }

    let resp = client
        .get(&url)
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

/// Single request tunneled through the Noise transport session.
///
/// The whole HTTP exchange is encrypted; the server sees a normal plaintext HTTP
/// request inside the tunnel. `enc_key` is the PSK passphrase; `ep` must already
/// point at the Noise listener port (see [`tunnel_endpoint`]).
async fn probe_single_tunnel(
    ep: &str,
    query: &str,
    enc_key: &str,
    request_method: &str,
    debug: bool,
) -> anyhow::Result<Value> {
    let psk = noise::derive_psk(enc_key);
    let path = api_path_from_query(query);
    let ua = get_client_version();

    let (status, body) = if request_method == "POST" {
        let params: HashMap<String, String> = url::form_urlencoded::parse(query.as_bytes())
            .into_owned()
            .collect();
        let json = serde_json::to_vec(&params)?;
        noise_http::tunnel_request(&noise_http::TunnelRequest {
            endpoint: ep,
            psk: &psk,
            method: "POST",
            path_and_query: path,
            body: Some(json),
            content_type: Some("application/json"),
            extra_headers: &[],
            user_agent: &ua,
            on_progress: None,
        })
        .await?
    } else {
        let uri = format!("{}?{}", path, query);
        noise_http::tunnel_request(&noise_http::TunnelRequest {
            endpoint: ep,
            psk: &psk,
            method: "GET",
            path_and_query: &uri,
            body: None,
            content_type: None,
            extra_headers: &[],
            user_agent: &ua,
            on_progress: None,
        })
        .await?
    };

    let body_str = String::from_utf8_lossy(&body);
    if debug {
        print_debug_response(
            ep,
            status,
            true,
            &reqwest::header::HeaderMap::new(),
            &body_str,
        );
    }

    if status != 200 {
        if let Ok(v) = serde_json::from_str::<Value>(&body_str) {
            return Ok(v);
        }
        anyhow::bail!(
            "Noise tunnel request to {} failed with status {}",
            ep,
            status
        );
    }

    let value: Value = serde_json::from_str(&body_str)?;
    Ok(value)
}

/// Single POST request (plaintext JSON).
///
/// When an encryption key is configured the caller uses the Noise transport
/// tunnel instead of this plain-HTTP path, so no application-layer encryption
/// happens here.
async fn probe_single_post(
    client: &reqwest::Client,
    endpoint: &str,
    query: &str,
    debug: bool,
) -> anyhow::Result<Value> {
    // Parse query string into HashMap
    let params: std::collections::HashMap<String, String> =
        url::form_urlencoded::parse(query.as_bytes())
            .into_owned()
            .collect();

    let path = api_path_from_query(query);

    if debug {
        let original_params = format!("{}?{}", path, query);
        let encoded_params = serde_json::to_string_pretty(&params)?;
        print_debug_request(endpoint, "POST", &original_params, Some(&encoded_params));
    }

    let resp = client
        .post(format!("http://{}{}", endpoint, path))
        .header("User-Agent", get_client_version())
        .header("Content-Type", "application/json")
        .json(&serde_json::json!(params))
        .send()
        .await?;

    let status = resp.status();
    let headers = resp.headers().clone();
    let body_text = resp.text().await?;

    if debug {
        print_debug_response(endpoint, status.as_u16(), false, &headers, &body_text);
    }

    let value: Value = serde_json::from_str(&body_text)?;
    Ok(value)
}

/// Run probes against endpoints in parallel.
///
/// See [`probe_sequential`] for the transport-mode (Noise tunnel) semantics.
pub async fn probe_parallel(
    endpoints: &[String],
    query: &str,
    enc_key: Option<&str>,
    request_method: &str,
    noise_port: u16,
    debug: bool,
) -> anyhow::Result<Vec<Value>> {
    let transport = enc_key.is_some();
    let client = if !transport {
        Some(build_http_client()?)
    } else {
        None
    };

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

            let ep = if transport {
                tunnel_endpoint(&endpoint, noise_port)
            } else {
                endpoint.clone()
            };

            if transport {
                match probe_single_tunnel(
                    &ep,
                    &query,
                    enc_key.as_deref().unwrap(),
                    &request_method,
                    debug,
                )
                .await
                {
                    Ok(v) => v,
                    Err(e) => serde_json::json!({
                        "status": 0,
                        "message": format!("{}", e),
                        "server": endpoint,
                    }),
                }
            } else if request_method == "POST" {
                // POST request (may or may not be encrypted)
                match probe_single_post(client.as_ref().unwrap(), &ep, &query, debug).await {
                    Ok(v) => v,
                    Err(e) => serde_json::json!({
                        "status": 0,
                        "message": format!("{}", e),
                        "server": endpoint,
                    }),
                }
            } else {
                // Unencrypted GET request
                match probe_single_get(client.as_ref().unwrap(), &ep, &query, debug).await {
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
    pub download_recv_mbps: f64, // 客户端接收速率（权威）
    pub download_send_mbps: f64, // 服务端发送速率（对比，0 表示无回报）
    // 上传
    pub upload_send_mbps: f64, // 客户端发送速率
    pub upload_recv_mbps: f64, // 服务端接收速率（权威，0 表示无回报）
    // UDP 统计（仅 UDP 模式有效，TCP 为 0）
    pub udp_lost: u64,         // 丢失数据包数
    pub udp_total: u64,        // 发送数据包总数
    pub udp_out_of_order: u64, // 乱序包数
    pub udp_duplicate: u64,    // 重复包数
    pub udp_jitter_ms: f64,    // 抖动（毫秒）
    // 延迟
    pub latency_ms: f64,
}

// ====== 集中式实时进度报告 ======

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// 共享进度状态——各任务写入，报告器读取。
/// 全部使用原子计数：高速路径上每个数据包都会更新这些计数器，
/// 互斥锁不仅有竞争开销，poison 后 `.unwrap()` 还会直接 panic。
#[derive(Default)]
struct ProgressState {
    // 累计字节（由各任务更新）
    dl_recv: AtomicU64,        // 客户端下载接收
    ul_send: AtomicU64,        // 客户端上传发送
    ul_server_recv: AtomicU64, // 服务端上传接收（来自 PROG/RESULT）
    // UDP 统计（来自服务端 PROG/RESULT）
    lost: AtomicU64,
    total: AtomicU64,
    /// f64 位模式（AtomicU64::from_bits / to_bits）
    jitter_bits: AtomicU64,
}

/// 报告器读取用的一致性快照
#[derive(Default, Clone, Copy)]
struct ProgressSnapshot {
    dl_recv: u64,
    ul_send: u64,
    ul_server_recv: u64,
    lost: u64,
    total: u64,
    jitter: f64,
}

impl ProgressState {
    fn snapshot(&self) -> ProgressSnapshot {
        ProgressSnapshot {
            dl_recv: self.dl_recv.load(Ordering::Relaxed),
            ul_send: self.ul_send.load(Ordering::Relaxed),
            ul_server_recv: self.ul_server_recv.load(Ordering::Relaxed),
            lost: self.lost.load(Ordering::Relaxed),
            total: self.total.load(Ordering::Relaxed),
            jitter: f64::from_bits(self.jitter_bits.load(Ordering::Relaxed)),
        }
    }

    fn set_udp_stats(&self, lost: u64, total: u64, jitter: f64) {
        self.lost.store(lost, Ordering::Relaxed);
        self.total.store(total, Ordering::Relaxed);
        self.jitter_bits.store(jitter.to_bits(), Ordering::Relaxed);
    }
}

/// 启动集中式进度报告器：每秒打印一行，用 \r 原地刷新
/// 返回 JoinHandle，调用方在测试结束后 set done 并 await
fn spawn_progress_reporter(
    endpoint: String,
    progress: Arc<ProgressState>,
    done: Arc<std::sync::atomic::AtomicBool>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        let mut prev = ProgressSnapshot::default();
        let mut elapsed: u64 = 0;
        let mut interval = tokio::time::interval(Duration::from_secs(1));
        interval.tick().await; // 跳过首次立即触发

        loop {
            tokio::select! {
                _ = interval.tick() => {
                    if done.load(Ordering::Relaxed) {
                        break;
                    }
                    elapsed += 1;
                    let cur = progress.snapshot();

                    let dl_delta = cur.dl_recv.saturating_sub(prev.dl_recv);
                    let ul_send_delta = cur.ul_send.saturating_sub(prev.ul_send);
                    let ul_srv_delta = cur.ul_server_recv.saturating_sub(prev.ul_server_recv);

                    let dl_mbps = (dl_delta as f64 * 8.0) / 1_000_000.0;
                    let ul_send_mbps = (ul_send_delta as f64 * 8.0) / 1_000_000.0;
                    let ul_srv_mbps = (ul_srv_delta as f64 * 8.0) / 1_000_000.0;

                    // 构建各段
                    let mut parts: Vec<String> = Vec::new();
                    if ul_send_delta > 0 || ul_srv_delta > 0 {
                        if ul_srv_delta > 0 {
                            parts.push(format!("Upload: {:.2} Mbps (server-recv)", ul_srv_mbps));
                        } else {
                            parts.push(format!("Upload: {:.2} Mbps (client-send)", ul_send_mbps));
                        }
                    }
                    if dl_delta > 0 {
                        parts.push(format!("Download: {:.2} Mbps (client-recv)", dl_mbps));
                    }
                    if cur.total > 0 {
                        parts.push(format!("jitter: {:.2} ms", cur.jitter));
                        let loss_pct = (cur.lost as f64 / cur.total as f64) * 100.0;
                        parts.push(format!("lost: {:.2}%", loss_pct));
                    }

                    let line = format!("[{}s] [{}] {}", elapsed, endpoint, parts.join(", "));
                    // \r 回到行首，\x1b[K 清除行尾残留
                    eprint!("\r{}\x1b[K", line);

                    prev = cur;
                }
            }
        }
        // 确保最后有换行
        eprintln!();
    })
}

/// Run speedtest against endpoints
pub async fn run_speedtest(
    endpoints: &[String],
    args: &crate::SpeedtestArgs,
    params: &SpeedtestParams,
    inet: Option<&str>,
    debug: bool,
) -> anyhow::Result<Vec<SpeedtestResult>> {
    // Auto-tune system UDP buffer limits (restore on drop at end of function)
    let desired_buf = params
        .udp_recv_buffer
        .or(params.udp_send_buffer)
        .unwrap_or(dping::config::DEFAULT_UDP_BUFFER_SIZE);
    let _tuning_guard = dping::system_tuning::SystemTuningGuard::try_new(desired_buf, debug);

    // Print buffer limit diagnostics
    if debug && args.mode.as_deref() == Some("udp") {
        for w in dping::system_tuning::check_buffer_limits(desired_buf, desired_buf) {
            eprintln!("[warn] {}", w);
        }
    }

    let mut results = Vec::new();

    for endpoint in endpoints {
        // Use normalize_addr to get a consistent host:port string.
        // If it's a hostname (not a raw IP), resolve DNS with inet filtering.
        let normalized = dping::endpoint::normalize_addr(endpoint, 6667);
        let addr = if let Ok(sa) = normalized.parse::<std::net::SocketAddr>() {
            // Already a valid IP:port — no DNS needed
            sa.to_string()
        } else if normalized.contains('.') && !normalized.starts_with('[') {
            // hostname:port — resolve DNS with inet filtering
            let (host_part, port_str) = normalized
                .rsplit_once(':')
                .ok_or_else(|| anyhow::anyhow!("invalid endpoint format: '{}'", endpoint))?;
            let port: u16 = port_str.parse().unwrap_or(6667);
            resolve_endpoint_addr(host_part, port, inet, debug).await?
        } else {
            normalized
        };

        if debug {
            eprintln!(
                "[debug] Resolved endpoint '{}' -> addr '{}'",
                endpoint, addr
            );
        }

        let result = if args.mode.as_deref() == Some("udp") {
            run_udp_speedtest_single(&addr, endpoint, args, params).await
        } else {
            run_tcp_speedtest_single(&addr, endpoint, args, params).await
        };

        match result {
            Ok(r) => results.push(r),
            Err(e) => {
                eprintln!("[warn] speedtest failed for '{}': {}", endpoint, e);
            }
        }
    }

    Ok(results)
}

/// Resolve endpoint address with optional inet (ipv4/ipv6) filtering.
/// For domain names, resolves DNS and filters by address family.
/// For IP addresses, returns as-is with port appended.
async fn resolve_endpoint_addr(
    host: &str,
    default_port: u16,
    inet: Option<&str>,
    debug: bool,
) -> anyhow::Result<String> {
    // If it's already an IP address, just add port
    if let Ok(ip) = host.parse::<std::net::IpAddr>() {
        return Ok(dping::endpoint::format_socket_addr(
            &ip.to_string(),
            default_port,
        ));
    }

    // Domain name: resolve with inet filtering
    let addrs: Vec<std::net::SocketAddr> =
        tokio::net::lookup_host(format!("{}:{}", host, default_port))
            .await?
            .collect();

    if debug {
        eprintln!("[debug] DNS resolution for '{}': {:?}", host, addrs);
    }

    if addrs.is_empty() {
        anyhow::bail!("DNS resolution returned no addresses for '{}'", host);
    }

    // Filter by inet (ipv4/ipv6)
    let filtered: Vec<std::net::SocketAddr> = match inet {
        Some("ipv4") | Some("v4") => addrs.into_iter().filter(|a| a.is_ipv4()).collect(),
        Some("ipv6") | Some("v6") => addrs.into_iter().filter(|a| a.is_ipv6()).collect(),
        _ => addrs, // No filter: use all addresses
    };

    if debug {
        eprintln!("[debug] After inet filter ({:?}): {:?}", inet, filtered);
    }

    if filtered.is_empty() {
        anyhow::bail!(
            "DNS resolution for '{}' returned no {} addresses",
            host,
            match inet {
                Some("ipv4") | Some("v4") => "IPv4",
                Some("ipv6") | Some("v6") => "IPv6",
                _ => "valid",
            }
        );
    }

    // Use the first resolved address
    let addr = filtered[0];
    Ok(format!("{}", addr))
}

async fn run_tcp_speedtest_single(
    addr: &str,
    endpoint_label: &str,
    args: &crate::SpeedtestArgs,
    params: &SpeedtestParams,
) -> anyhow::Result<SpeedtestResult> {
    use std::time::{Duration, Instant};
    use tokio::net::TcpStream;

    let pkt_size = params.tcp_packet_size;

    // 集中式进度报告
    let progress = Arc::new(ProgressState::default());
    let done = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let reporter =
        spawn_progress_reporter(endpoint_label.to_string(), progress.clone(), done.clone());

    let bidir = args.bidir.as_deref().unwrap_or("dl");
    let dl_concurrency = args.dl_concurrency.unwrap_or(5);
    let ul_concurrency = args.ul_concurrency.unwrap_or(5);
    let dl_dur = args.dl_timeout.unwrap_or(10);
    let ul_dur = args.ul_timeout.unwrap_or(10);

    let (dl_recv_mbps, dl_send_mbps, ul_send_mbps, ul_recv_mbps) = match bidir {
        "dl" => {
            // Concurrent download, time-driven by dl_timeout seconds.
            let concurrency = dl_concurrency.max(1) as usize;
            let mut handles = Vec::new();
            for _ in 0..concurrency {
                let addr = addr.to_string();
                let label = endpoint_label.to_string();
                let p = params.clone();
                let prog = progress.clone();
                handles.push(tokio::spawn(async move {
                    tcp_download(&addr, &label, dl_dur, pkt_size, &p, &prog).await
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
            let recv_mbps = if elapsed > 0.0 {
                (recv_sum as f64 * 8.0) / (elapsed * 1_000_000.0)
            } else {
                0.0
            };
            let send_mbps = if elapsed > 0.0 {
                (send_sum as f64 * 8.0) / (elapsed * 1_000_000.0)
            } else {
                0.0
            };
            (recv_mbps, send_mbps, 0.0, 0.0)
        }
        "ul" => {
            // Concurrent upload, time-driven by ul_timeout seconds.
            let concurrency = ul_concurrency.max(1) as usize;
            let mut handles = Vec::new();
            for _ in 0..concurrency {
                let addr = addr.to_string();
                let label = endpoint_label.to_string();
                let p = params.clone();
                let prog = progress.clone();
                handles.push(tokio::spawn(async move {
                    tcp_upload(&addr, &label, ul_dur, pkt_size, &p, &prog).await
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
            let send_mbps = if elapsed > 0.0 {
                (send_sum as f64 * 8.0) / (elapsed * 1_000_000.0)
            } else {
                0.0
            };
            let recv_mbps = if elapsed > 0.0 {
                (recv_sum as f64 * 8.0) / (elapsed * 1_000_000.0)
            } else {
                0.0
            };
            (0.0, 0.0, send_mbps, recv_mbps)
        }
        "both" => {
            // Sequential: download first, then upload.
            let mut dl_handles = Vec::new();
            for _ in 0..dl_concurrency {
                let addr = addr.to_string();
                let label = endpoint_label.to_string();
                let p = params.clone();
                let prog = progress.clone();
                dl_handles.push(tokio::spawn(async move {
                    tcp_download(&addr, &label, dl_dur, pkt_size, &p, &prog).await
                }));
            }
            let dl_start = Instant::now();
            let mut dl_recv_sum: u64 = 0;
            let mut dl_send_sum: u64 = 0;
            for handle in dl_handles {
                if let Ok(Ok((recv, send))) = handle.await {
                    dl_recv_sum += recv;
                    dl_send_sum += send;
                }
            }
            let dl_elapsed = dl_start.elapsed().as_secs_f64();
            let dl_recv_mbps = if dl_elapsed > 0.0 {
                (dl_recv_sum as f64 * 8.0) / (dl_elapsed * 1_000_000.0)
            } else {
                0.0
            };
            let dl_send_mbps = if dl_elapsed > 0.0 {
                (dl_send_sum as f64 * 8.0) / (dl_elapsed * 1_000_000.0)
            } else {
                0.0
            };

            let mut ul_handles = Vec::new();
            for _ in 0..ul_concurrency {
                let addr = addr.to_string();
                let label = endpoint_label.to_string();
                let p = params.clone();
                let prog = progress.clone();
                ul_handles.push(tokio::spawn(async move {
                    tcp_upload(&addr, &label, ul_dur, pkt_size, &p, &prog).await
                }));
            }
            let ul_start = Instant::now();
            let mut ul_send_sum: u64 = 0;
            let mut ul_recv_sum: u64 = 0;
            for handle in ul_handles {
                if let Ok(Ok((send, recv))) = handle.await {
                    ul_send_sum += send;
                    ul_recv_sum += recv;
                }
            }
            let ul_elapsed = ul_start.elapsed().as_secs_f64();
            let ul_send_mbps = if ul_elapsed > 0.0 {
                (ul_send_sum as f64 * 8.0) / (ul_elapsed * 1_000_000.0)
            } else {
                0.0
            };
            let ul_recv_mbps = if ul_elapsed > 0.0 {
                (ul_recv_sum as f64 * 8.0) / (ul_elapsed * 1_000_000.0)
            } else {
                0.0
            };

            (dl_recv_mbps, dl_send_mbps, ul_send_mbps, ul_recv_mbps)
        }
        _ => {
            // Pair: download and upload concurrently (simultaneous bidirectional).

            // 返回 (dl_recv, dl_send, ul_send, ul_recv)
            type TcpPairResult = anyhow::Result<(u64, u64, u64, u64)>;
            let mut handles: Vec<tokio::task::JoinHandle<TcpPairResult>> =
                Vec::with_capacity((dl_concurrency + ul_concurrency) as usize);

            for _ in 0..dl_concurrency {
                let addr = addr.to_string();
                let label = endpoint_label.to_string();
                let p = params.clone();
                let prog = progress.clone();
                handles.push(tokio::spawn(async move {
                    let (r, s) = tcp_download(&addr, &label, dl_dur, pkt_size, &p, &prog).await?;
                    Ok::<_, anyhow::Error>((r, s, 0u64, 0u64))
                }));
            }
            for _ in 0..ul_concurrency {
                let addr = addr.to_string();
                let label = endpoint_label.to_string();
                let p = params.clone();
                let prog = progress.clone();
                handles.push(tokio::spawn(async move {
                    let (s, r) = tcp_upload(&addr, &label, ul_dur, pkt_size, &p, &prog).await?;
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
            let dl_recv_mbps = if elapsed > 0.0 {
                (dl_recv_sum as f64 * 8.0) / (elapsed * 1_000_000.0)
            } else {
                0.0
            };
            let dl_send_mbps = if elapsed > 0.0 {
                (dl_send_sum as f64 * 8.0) / (elapsed * 1_000_000.0)
            } else {
                0.0
            };
            let ul_send_mbps = if elapsed > 0.0 {
                (ul_send_sum as f64 * 8.0) / (elapsed * 1_000_000.0)
            } else {
                0.0
            };
            let ul_recv_mbps = if elapsed > 0.0 {
                (ul_recv_sum as f64 * 8.0) / (elapsed * 1_000_000.0)
            } else {
                0.0
            };

            (dl_recv_mbps, dl_send_mbps, ul_send_mbps, ul_recv_mbps)
        }
    };

    // 停止进度报告器
    done.store(true, std::sync::atomic::Ordering::Relaxed);
    let _ = reporter.await;

    // Measure latency via TCP connect time
    let latency_ms = match tokio::time::timeout(Duration::from_secs(2), async {
        let start = std::time::Instant::now();
        let _ = TcpStream::connect(addr).await?;
        Ok::<_, std::io::Error>(start.elapsed().as_secs_f64() * 1000.0)
    })
    .await
    {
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
        data[9], data[10], data[11], data[12], data[13], data[14], data[15], data[16],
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
async fn tcp_download(
    addr: &str,
    _endpoint: &str,
    duration_secs: u64,
    chunk_size: usize,
    params: &SpeedtestParams,
    progress: &Arc<ProgressState>,
) -> anyhow::Result<(u64, u64)> {
    use dping::params::TCP_CTRL_MSG_LEN;
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpStream;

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

    loop {
        match tokio::time::timeout_at(hard_deadline, stream.read(&mut buf)).await {
            Ok(Ok(0)) => break, // server half-closed (after RESULT + shutdown)
            Ok(Ok(n)) => {
                received += n as u64;
                // 更新共享进度
                progress.dl_recv.fetch_add(n as u64, Ordering::Relaxed);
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
            Err(_) => break, // hard deadline reached
        }
    }

    // Try to extract the server's sent-byte count from the trailing RESULT frame.
    let server_sent = find_ctrl_msg(&tail)
        .filter(|(t, _)| *t == dping::params::CTRL_RESULT)
        .map(|(_, c)| c)
        .unwrap_or(0);
    // The 17-byte control frame is counted in `received`; subtract it if found.
    let actual_received = if server_sent > 0 {
        received.saturating_sub(TCP_CTRL_MSG_LEN as u64)
    } else {
        received
    };

    Ok((actual_received, server_sent))
}

/// Single TCP upload connection — streams data for `duration_secs` seconds.
/// Returns `(bytes_sent, server_bytes_received)`. The server reports its
/// authoritative received count via PROG/RESULT control frames on the reverse
/// channel; the final RESULT value is returned.
async fn tcp_upload(
    addr: &str,
    _endpoint: &str,
    duration_secs: u64,
    chunk_size: usize,
    params: &SpeedtestParams,
    progress: &Arc<ProgressState>,
) -> anyhow::Result<(u64, u64)> {
    use dping::params::{CTRL_RESULT, TCP_CTRL_MSG_LEN};
    use std::time::Duration;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpStream;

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
    let writer_progress = progress.clone();
    let writer_handle: tokio::task::JoinHandle<anyhow::Result<u64>> = tokio::spawn(async move {
        let mut sent: u64 = 0;
        loop {
            match tokio::time::timeout_at(deadline, writer.write_all(&chunk)).await {
                Ok(Ok(())) => {
                    sent += chunk.len() as u64;
                    writer_progress
                        .ul_send
                        .fetch_add(chunk.len() as u64, Ordering::Relaxed);
                }
                Ok(Err(_)) => break,
                Err(_) => break, // time's up
            }
        }
        let _ = writer.flush().await;
        let _ = writer.shutdown().await;
        Ok(sent)
    });

    // Reader task: collect PROG/RESULT control frames from the reverse channel.
    let reader_progress = progress.clone();
    let reader_handle: tokio::task::JoinHandle<anyhow::Result<u64>> = tokio::spawn(async move {
        let mut ctrl_buf = vec![0u8; TCP_CTRL_MSG_LEN];
        let mut accum: Vec<u8> = Vec::with_capacity(TCP_CTRL_MSG_LEN * 2);
        let mut last_report: u64 = 0;
        let mut final_result: u64 = 0;

        let read_deadline = deadline + Duration::from_secs(5);
        loop {
            match tokio::time::timeout_at(read_deadline, reader.read(&mut ctrl_buf)).await {
                Ok(Ok(0)) => break,
                Ok(Ok(n)) => {
                    accum.extend_from_slice(&ctrl_buf[..n]);
                    while accum.len() >= TCP_CTRL_MSG_LEN {
                        if let Some((mt, bc)) = parse_ctrl_msg(&accum[..TCP_CTRL_MSG_LEN]) {
                            if mt == CTRL_RESULT {
                                final_result = bc;
                            } else if mt == dping::params::CTRL_PROG {
                                last_report = bc;
                                reader_progress.ul_server_recv.store(bc, Ordering::Relaxed);
                            }
                            accum.drain(..TCP_CTRL_MSG_LEN);
                        } else {
                            accum.remove(0);
                        }
                    }
                    if final_result > 0 {
                        break;
                    }
                }
                Ok(Err(_)) => break,
                Err(_) => break,
            }
        }
        Ok(if final_result > 0 {
            final_result
        } else {
            last_report
        })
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
    use dping::params::{UDP_CTRL_MAX_LEN, UDP_CTRL_PROG, UDP_CTRL_RESULT};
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

/// Pick the right wildcard bind address for a UDP socket by resolving the
/// target (falls back to IPv4 wildcard when resolution fails).
async fn udp_wildcard_for(addr: &str) -> &'static str {
    match tokio::net::lookup_host(addr)
        .await
        .ok()
        .and_then(|mut it| it.next())
    {
        Some(sa) if sa.is_ipv6() => "[::]:0",
        _ => "0.0.0.0:0",
    }
}

/// Perform the (mandatory) anti-amplification challenge handshake on a
/// *connected* UDP socket: send `<cmd> <duration>`, and when the server
/// replies CHALLENGE, resend with the token. Returns when the server has
/// accepted the command.
///
/// For DOWNLOAD the first non-control packet received is returned to the
/// caller so its bytes are not lost; for UPLOAD the server's READY ack ends
/// the handshake with `None`.
async fn udp_challenge_handshake(
    socket: &tokio::net::UdpSocket,
    cmd: &str,
    duration_secs: u64,
) -> anyhow::Result<Option<Vec<u8>>> {
    use dping::params::{
        UDP_CTRL_CHALLENGE, UDP_CTRL_DONE, UDP_CTRL_PROG, UDP_CTRL_READY, UDP_CTRL_RESULT,
    };
    use std::time::Duration;

    let mut token: Option<String> = None;
    let mut retries = 0u32;
    loop {
        let req = match &token {
            Some(t) => format!("{} {} {}", cmd, duration_secs, t),
            None => format!("{} {}", cmd, duration_secs),
        };
        socket.send(req.as_bytes()).await?;

        let mut wait_buf = [0u8; 2048];
        match tokio::time::timeout(Duration::from_millis(1200), socket.recv(&mut wait_buf)).await {
            Ok(Ok(n)) => {
                let pkt = &wait_buf[..n];
                // Small text packet => control message
                if n <= 64 {
                    let text = std::str::from_utf8(pkt).unwrap_or("").trim().to_string();
                    if let Some(rest) = text.strip_prefix(UDP_CTRL_CHALLENGE) {
                        let t = rest.trim();
                        if t.len() == 16 && t.bytes().all(|b| b.is_ascii_hexdigit()) {
                            token = Some(t.to_string());
                            continue; // resend with token
                        }
                    }
                    if text.starts_with("BUSY") {
                        anyhow::bail!("UDP speedtest server is busy (too many sessions)");
                    }
                    if text.starts_with(UDP_CTRL_READY)
                        || text.starts_with(UDP_CTRL_PROG)
                        || text.starts_with(UDP_CTRL_RESULT)
                        || pkt == UDP_CTRL_DONE
                    {
                        return Ok(None);
                    }
                }
                // Non-control packet: the test has started (DOWNLOAD data).
                // Hand it to the caller so those bytes are counted.
                return Ok(Some(pkt.to_vec()));
            }
            Ok(Err(e)) => return Err(e.into()),
            Err(_) => {
                // No reply within 1.2s: packet loss or the server's per-peer
                // challenge rate limiter (1/s) dropped our request. Resend a
                // few times; if still nothing, the server is unreachable or
                // does not implement the (mandatory) challenge handshake.
                retries += 1;
                if retries >= 4 {
                    if token.is_some() {
                        anyhow::bail!("UDP speedtest server did not accept the challenge token");
                    }
                    anyhow::bail!(
                        "UDP speedtest server did not respond (unreachable, or does not support the challenge handshake)"
                    );
                }
            }
        }
    }
}

/// UDP 下载：服务端发送数据，客户端接收并维护 seq 状态机。
/// 返回 `(bytes_received, server_bytes_sent, lost, total, jitter_ms, out_of_order, duplicate)`。
async fn udp_download(
    addr: &str,
    _endpoint: &str,
    duration_secs: u64,
    params: &SpeedtestParams,
    progress: &Arc<ProgressState>,
) -> anyhow::Result<(u64, u64, u64, u64, f64, u64, u64)> {
    use dping::params::UDP_CTRL_DONE;
    use std::time::Duration;
    use tokio::net::UdpSocket;

    // Auto-detect IPv6: bind to [::]:0 if target is IPv6, else 0.0.0.0:0
    let bind_addr = udp_wildcard_for(addr).await;
    let socket = UdpSocket::bind(bind_addr).await?;
    socket.connect(addr).await?;

    // Apply client-side socket buffer tuning
    let sock_ref = socket2::SockRef::from(&socket);
    if let Some(val) = params.udp_recv_buffer {
        let _ = sock_ref.set_recv_buffer_size(val);
    }
    if let Some(val) = params.udp_send_buffer {
        let _ = sock_ref.set_send_buffer_size(val);
    }

    // Anti-amplification handshake (returns the first data packet, if the
    // server started streaming before we entered the receive loop).
    let first_pkt = udp_challenge_handshake(&socket, "DOWNLOAD", duration_secs).await?;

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

    // Process the packet captured during the handshake, if any.
    if let Some(pkt) = first_pkt {
        let n = pkt.len();
        if let Some((kind, b, l, t, _j)) = parse_udp_ctrl(&pkt) {
            if kind == "RESULT" {
                server_sent = b;
                server_lost = l;
                server_total = t;
            }
        } else if n >= 4 {
            let seq = u32::from_be_bytes([pkt[0], pkt[1], pkt[2], pkt[3]]);
            received += n as u64;
            tracker.on_packet(seq, std::time::Instant::now());
            progress.dl_recv.fetch_add(n as u64, Ordering::Relaxed);
            progress.set_udp_stats(tracker.lost, tracker.packets + tracker.lost, tracker.jitter);
        }
    }

    while let Ok(Ok(n)) = tokio::time::timeout_at(hard_deadline, socket.recv(&mut buf)).await {
        if n == UDP_CTRL_DONE.len() && &buf[..n] == UDP_CTRL_DONE {
            break;
        }
        if let Some((kind, b, l, t, _j)) = parse_udp_ctrl(&buf[..n]) {
            if kind == "RESULT" {
                server_sent = b;
                server_lost = l;
                server_total = t;
            }
            continue;
        }
        if n >= 4 {
            let seq = u32::from_be_bytes([buf[0], buf[1], buf[2], buf[3]]);
            received += n as u64;
            tracker.on_packet(seq, std::time::Instant::now());
            progress.dl_recv.fetch_add(n as u64, Ordering::Relaxed);
            progress.set_udp_stats(tracker.lost, tracker.packets + tracker.lost, tracker.jitter);
        }
    }

    // 下载方向以客户端统计为准；服务端回报用于对比。
    let lost = if tracker.lost > 0 {
        tracker.lost
    } else {
        server_lost
    };
    let total = if tracker.packets > 0 {
        tracker.packets + lost
    } else {
        server_total
    };
    Ok((
        received,
        server_sent,
        lost,
        total,
        tracker.jitter,
        tracker.out_of_order,
        tracker.duplicate,
    ))
}

/// UDP 上传：客户端发送数据（含 seq），服务端接收并回报丢包统计。
/// 返回 `(bytes_sent, server_bytes_received, lost, total, jitter_ms)`。
async fn udp_upload(
    addr: &str,
    _endpoint: &str,
    duration_secs: u64,
    params: &SpeedtestParams,
    progress: &Arc<ProgressState>,
) -> anyhow::Result<(u64, u64, u64, u64, f64)> {
    use dping::params::UDP_CTRL_DONE;
    use std::time::Duration;
    use tokio::net::UdpSocket;

    // Auto-detect IPv6: bind to [::]:0 if target is IPv6, else 0.0.0.0:0
    let bind_addr = udp_wildcard_for(addr).await;
    let socket = UdpSocket::bind(bind_addr).await?;
    socket.connect(addr).await?;

    // Apply client-side socket buffer tuning
    let sock_ref = socket2::SockRef::from(&socket);
    if let Some(val) = params.udp_recv_buffer {
        let _ = sock_ref.set_recv_buffer_size(val);
    }
    if let Some(val) = params.udp_send_buffer {
        let _ = sock_ref.set_send_buffer_size(val);
    }

    // Anti-amplification handshake: the server only starts accepting our data
    // after we've proven ownership of this address (or immediately, for
    // pre-challenge servers).
    udp_challenge_handshake(&socket, "UPLOAD", duration_secs).await?;

    let deadline = tokio::time::Instant::now() + Duration::from_secs(duration_secs);
    let pkt_size = params.udp_packet_size;
    let payload = vec![0u8; pkt_size];
    let mut packet = vec![0u8; 4 + pkt_size];

    let socket = std::sync::Arc::new(socket);

    // Sender 任务
    // Use kernel backpressure (like iperf3): send() blocks naturally when
    // socket buffer is full. No explicit pacing or timeout — the kernel
    // paces sends at the NIC rate via buffer backpressure.
    let sender_socket = socket.clone();
    let sender_progress = progress.clone();
    let sender_handle: tokio::task::JoinHandle<anyhow::Result<(u64, u32)>> =
        tokio::spawn(async move {
            let mut local_seq: u32 = 0;
            let mut local_sent: u64 = 0;
            // Check deadline every 4096 packets to reduce Instant::now() overhead
            let check_mask: u32 = 4096 - 1;
            loop {
                // Check deadline only every 4096 packets (seq bits 0..11 == 0)
                if (local_seq & check_mask) == 0 && tokio::time::Instant::now() >= deadline {
                    break;
                }
                packet[..4].copy_from_slice(&local_seq.to_be_bytes());
                packet[4..].copy_from_slice(&payload);
                match sender_socket.send(&packet).await {
                    Ok(_) => {
                        local_sent += packet.len() as u64;
                        sender_progress
                            .ul_send
                            .fetch_add(packet.len() as u64, Ordering::Relaxed);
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
    let receiver_progress = progress.clone();
    let receiver_handle: tokio::task::JoinHandle<anyhow::Result<(u64, u64, u64, f64)>> =
        tokio::spawn(async move {
            let recv_buf_size = std::cmp::max(65536, pkt_size + 4);
            let mut rbuf = vec![0u8; recv_buf_size];
            let mut server_recv: u64 = 0;
            let mut lost: u64 = 0;
            let mut total: u64 = 0;
            let mut jitter: f64 = 0.0;
            let read_deadline = deadline + Duration::from_secs(5);

            while let Ok(Ok(n)) =
                tokio::time::timeout_at(read_deadline, receiver_socket.recv(&mut rbuf)).await
            {
                if let Some((kind, b, l, t, j)) = parse_udp_ctrl(&rbuf[..n]) {
                    if kind == "RESULT" {
                        server_recv = b;
                        lost = l;
                        total = t;
                        jitter = j;
                        receiver_progress.ul_server_recv.store(b, Ordering::Relaxed);
                        receiver_progress.set_udp_stats(l, t, j);
                        break;
                    } else if kind == "PROG" {
                        lost = l;
                        total = t;
                        jitter = j;
                        receiver_progress.ul_server_recv.store(b, Ordering::Relaxed);
                        receiver_progress.set_udp_stats(l, t, j);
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
    endpoint_label: &str,
    args: &crate::SpeedtestArgs,
    params: &SpeedtestParams,
) -> anyhow::Result<SpeedtestResult> {
    use std::sync::atomic::Ordering;
    use std::time::Instant;

    // 集中式进度报告
    let progress = Arc::new(ProgressState::default());
    let done = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let reporter =
        spawn_progress_reporter(endpoint_label.to_string(), progress.clone(), done.clone());

    let bidir = args.bidir.as_deref().unwrap_or("dl");
    let dl_concurrency = args.dl_concurrency.unwrap_or(5);
    let ul_concurrency = args.ul_concurrency.unwrap_or(5);
    let dl_dur = args.dl_timeout.unwrap_or(10);
    let ul_dur = args.ul_timeout.unwrap_or(10);

    let (
        dl_recv,
        dl_send,
        dl_lost,
        dl_total,
        dl_jitter,
        ul_send,
        ul_recv,
        ul_lost,
        ul_total,
        ul_jitter,
        udp_ooo,
        udp_dup,
    ) = match bidir {
        "dl" => {
            let concurrency = dl_concurrency.max(1) as usize;
            let mut handles = Vec::new();
            for _ in 0..concurrency {
                let addr = addr.to_string();
                let label = endpoint_label.to_string();
                let p = params.clone();
                let prog = progress.clone();
                handles.push(tokio::spawn(async move {
                    udp_download(&addr, &label, dl_dur, &p, &prog).await
                }));
            }
            let total_start = Instant::now();
            let mut recv_sum: u64 = 0;
            let mut send_sum: u64 = 0;
            let mut lost_sum: u64 = 0;
            let mut total_sum: u64 = 0;
            let mut jitter_max: f64 = 0.0;
            let mut ooo_sum: u64 = 0;
            let mut dup_sum: u64 = 0;
            for h in handles {
                if let Ok(Ok((r, s, l, t, j, ooo, dup))) = h.await {
                    recv_sum += r;
                    send_sum += s;
                    lost_sum += l;
                    total_sum += t;
                    if j > jitter_max {
                        jitter_max = j;
                    }
                    ooo_sum += ooo;
                    dup_sum += dup;
                }
            }
            let elapsed = total_start.elapsed().as_secs_f64();
            let dl_mbps = if elapsed > 0.0 {
                (recv_sum as f64 * 8.0) / (elapsed * 1_000_000.0)
            } else {
                0.0
            };
            let dl_send_mbps = if elapsed > 0.0 {
                (send_sum as f64 * 8.0) / (elapsed * 1_000_000.0)
            } else {
                0.0
            };
            (
                dl_mbps,
                dl_send_mbps,
                lost_sum,
                total_sum,
                jitter_max,
                0.0,
                0.0,
                0u64,
                0u64,
                0.0,
                ooo_sum,
                dup_sum,
            )
        }
        "ul" => {
            let concurrency = ul_concurrency.max(1) as usize;
            let mut handles = Vec::new();
            for _ in 0..concurrency {
                let addr = addr.to_string();
                let label = endpoint_label.to_string();
                let p = params.clone();
                let prog = progress.clone();
                handles.push(tokio::spawn(async move {
                    udp_upload(&addr, &label, ul_dur, &p, &prog).await
                }));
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
                    if j > jitter_max {
                        jitter_max = j;
                    }
                }
            }
            let elapsed = total_start.elapsed().as_secs_f64();
            let ul_send_mbps = if elapsed > 0.0 {
                (send_sum as f64 * 8.0) / (elapsed * 1_000_000.0)
            } else {
                0.0
            };
            let ul_recv_mbps = if elapsed > 0.0 {
                (recv_sum as f64 * 8.0) / (elapsed * 1_000_000.0)
            } else {
                0.0
            };
            (
                0.0,
                0.0,
                0u64,
                0u64,
                0.0,
                ul_send_mbps,
                ul_recv_mbps,
                lost_sum,
                total_sum,
                jitter_max,
                0u64,
                0u64,
            )
        }
        "both" => {
            // Sequential: download first, then upload
            let mut dl_handles = Vec::new();
            for _ in 0..dl_concurrency {
                let addr = addr.to_string();
                let label = endpoint_label.to_string();
                let p = params.clone();
                let prog = progress.clone();
                dl_handles.push(tokio::spawn(async move {
                    udp_download(&addr, &label, dl_dur, &p, &prog).await
                }));
            }
            let dl_start = Instant::now();
            let mut dl_recv_sum: u64 = 0;
            let mut dl_send_sum: u64 = 0;
            let mut dl_lost_sum: u64 = 0;
            let mut dl_total_sum: u64 = 0;
            let mut dl_jitter_max: f64 = 0.0;
            let mut dl_ooo_sum: u64 = 0;
            let mut dl_dup_sum: u64 = 0;
            for h in dl_handles {
                if let Ok(Ok((r, s, l, t, j, ooo, dup))) = h.await {
                    dl_recv_sum += r;
                    dl_send_sum += s;
                    dl_lost_sum += l;
                    dl_total_sum += t;
                    if j > dl_jitter_max {
                        dl_jitter_max = j;
                    }
                    dl_ooo_sum += ooo;
                    dl_dup_sum += dup;
                }
            }
            let dl_elapsed = dl_start.elapsed().as_secs_f64();
            let dl_recv_mbps = if dl_elapsed > 0.0 {
                (dl_recv_sum as f64 * 8.0) / (dl_elapsed * 1_000_000.0)
            } else {
                0.0
            };
            let dl_send_mbps = if dl_elapsed > 0.0 {
                (dl_send_sum as f64 * 8.0) / (dl_elapsed * 1_000_000.0)
            } else {
                0.0
            };

            let mut ul_handles = Vec::new();
            for _ in 0..ul_concurrency {
                let addr = addr.to_string();
                let label = endpoint_label.to_string();
                let p = params.clone();
                let prog = progress.clone();
                ul_handles.push(tokio::spawn(async move {
                    udp_upload(&addr, &label, ul_dur, &p, &prog).await
                }));
            }
            let ul_start = Instant::now();
            let mut ul_send_sum: u64 = 0;
            let mut ul_recv_sum: u64 = 0;
            let mut ul_lost_sum: u64 = 0;
            let mut ul_total_sum: u64 = 0;
            let mut ul_jitter_max: f64 = 0.0;
            for h in ul_handles {
                if let Ok(Ok((s, r, l, t, j))) = h.await {
                    ul_send_sum += s;
                    ul_recv_sum += r;
                    ul_lost_sum += l;
                    ul_total_sum += t;
                    if j > ul_jitter_max {
                        ul_jitter_max = j;
                    }
                }
            }
            let ul_elapsed = ul_start.elapsed().as_secs_f64();
            let ul_send_mbps = if ul_elapsed > 0.0 {
                (ul_send_sum as f64 * 8.0) / (ul_elapsed * 1_000_000.0)
            } else {
                0.0
            };
            let ul_recv_mbps = if ul_elapsed > 0.0 {
                (ul_recv_sum as f64 * 8.0) / (ul_elapsed * 1_000_000.0)
            } else {
                0.0
            };

            (
                dl_recv_mbps,
                dl_send_mbps,
                dl_lost_sum,
                dl_total_sum,
                dl_jitter_max,
                ul_send_mbps,
                ul_recv_mbps,
                ul_lost_sum,
                ul_total_sum,
                ul_jitter_max,
                dl_ooo_sum,
                dl_dup_sum,
            )
        }
        _ => {
            // pair: 并发下载 + 上传（同时进行）
            // (a, b, c, d, jitter, ooo, dup, "dl"|"ul") — a/b 是收发字节，c/d 是丢包/总数
            type UdpPairResult = anyhow::Result<(u64, u64, u64, u64, f64, u64, u64, &'static str)>;
            let mut handles: Vec<tokio::task::JoinHandle<UdpPairResult>> = Vec::new();
            for _ in 0..dl_concurrency {
                let addr = addr.to_string();
                let label = endpoint_label.to_string();
                let p = params.clone();
                let prog = progress.clone();
                handles.push(tokio::spawn(async move {
                    let (r, s, l, t, j, ooo, dup) =
                        udp_download(&addr, &label, dl_dur, &p, &prog).await?;
                    Ok::<_, anyhow::Error>((r, s, l, t, j, ooo, dup, "dl"))
                }));
            }
            for _ in 0..ul_concurrency {
                let addr = addr.to_string();
                let label = endpoint_label.to_string();
                let p = params.clone();
                let prog = progress.clone();
                handles.push(tokio::spawn(async move {
                    let (s, r, l, t, j) = udp_upload(&addr, &label, ul_dur, &p, &prog).await?;
                    Ok::<_, anyhow::Error>((s, r, l, t, j, 0u64, 0u64, "ul"))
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
            let mut ooo_sum: u64 = 0;
            let mut dup_sum: u64 = 0;
            for h in handles {
                if let Ok(Ok((a, b, c, d, j, ooo, dup, dir))) = h.await {
                    if dir == "dl" {
                        dl_recv_sum += a;
                        dl_send_sum += b;
                        dl_lost += c;
                        dl_total += d;
                        if j > dl_jitter {
                            dl_jitter = j;
                        }
                        ooo_sum += ooo;
                        dup_sum += dup;
                    } else {
                        ul_send_sum += a;
                        ul_recv_sum += b;
                        ul_lost += c;
                        ul_total += d;
                        if j > ul_jitter {
                            ul_jitter = j;
                        }
                    }
                }
            }
            let elapsed = total_start.elapsed().as_secs_f64();
            let dl_recv_mbps = if elapsed > 0.0 {
                (dl_recv_sum as f64 * 8.0) / (elapsed * 1_000_000.0)
            } else {
                0.0
            };
            let dl_send_mbps = if elapsed > 0.0 {
                (dl_send_sum as f64 * 8.0) / (elapsed * 1_000_000.0)
            } else {
                0.0
            };
            let ul_send_mbps = if elapsed > 0.0 {
                (ul_send_sum as f64 * 8.0) / (elapsed * 1_000_000.0)
            } else {
                0.0
            };
            let ul_recv_mbps = if elapsed > 0.0 {
                (ul_recv_sum as f64 * 8.0) / (elapsed * 1_000_000.0)
            } else {
                0.0
            };
            (
                dl_recv_mbps,
                dl_send_mbps,
                dl_lost,
                dl_total,
                dl_jitter,
                ul_send_mbps,
                ul_recv_mbps,
                ul_lost,
                ul_total,
                ul_jitter,
                ooo_sum,
                dup_sum,
            )
        }
    };

    // 停止进度报告器
    done.store(true, Ordering::Relaxed);
    let _ = reporter.await;

    Ok(SpeedtestResult {
        download_recv_mbps: dl_recv,
        download_send_mbps: dl_send,
        upload_send_mbps: ul_send,
        upload_recv_mbps: ul_recv,
        udp_lost: ul_lost.max(dl_lost),
        udp_total: ul_total.max(dl_total),
        udp_out_of_order: udp_ooo,
        udp_duplicate: udp_dup,
        udp_jitter_ms: ul_jitter.max(dl_jitter),
        latency_ms: 0.0,
    })
}

// ====== Debug Output with Colored Formatting ======

/// Print debug header for endpoint
fn print_debug_header(endpoint: &str) {
    println!();
    println!(
        "{}",
        format!("--- Endpoint: {} ---", endpoint).bright_yellow()
    );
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
fn print_debug_request(
    endpoint: &str,
    method: &str,
    original_params: &str,
    encoded_params: Option<&str>,
) {
    println!("{}", "REQUEST:".bright_yellow());
    println!("{}", "-------------".bright_yellow());
    println!(
        "{}  {}",
        "Endpoint:".white().underline(),
        endpoint.bright_white()
    );
    println!(
        "{}  {}",
        "Method:".white().underline(),
        method.bright_white()
    );
    println!(
        "{}  {}",
        "Raw params:".white().underline(),
        original_params.bright_white()
    );

    if let Some(encoded) = encoded_params {
        println!("{}:", "Encoded params".white().underline());
        print_json_highlighted(encoded);
    }
    println!();
}

/// Print debug response information
fn print_debug_response(
    endpoint: &str,
    status_code: u16,
    is_encrypted: bool,
    headers: &reqwest::header::HeaderMap,
    body: &str,
) {
    println!("{}", "RESPONSE:".bright_yellow());
    println!("{}", "-------------".bright_yellow());
    println!(
        "{}  {}",
        "Endpoint:".white().underline(),
        endpoint.bright_white()
    );
    println!(
        "{}  {}",
        "Status code:".white().underline(),
        if status_code == 200 {
            status_code.to_string().green()
        } else {
            status_code.to_string().red()
        }
    );
    println!(
        "{}  {}",
        "Encrypted:".white().underline(),
        if is_encrypted {
            "YES".green()
        } else {
            "NO".yellow()
        }
    );

    // Print headers
    println!("{}:", "Headers".white().underline());
    let headers_json: HashMap<String, String> = headers
        .iter()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_udp_ctrl_prog() {
        let pkt = b"PROG 12345 10 100 1.5\n";
        let (kind, bytes, lost, total, jitter) = parse_udp_ctrl(pkt).unwrap();
        assert_eq!(kind, "PROG");
        assert_eq!(bytes, 12345);
        assert_eq!(lost, 10);
        assert_eq!(total, 100);
        assert!((jitter - 1.5).abs() < 0.001);
    }

    #[test]
    fn test_parse_udp_ctrl_result() {
        let pkt = b"RESULT 99999 5 50 0.0";
        let (kind, bytes, lost, total, jitter) = parse_udp_ctrl(pkt).unwrap();
        assert_eq!(kind, "RESULT");
        assert_eq!(bytes, 99999);
        assert_eq!(lost, 5);
        assert_eq!(total, 50);
        assert!((jitter - 0.0).abs() < 0.001);
    }

    #[test]
    fn test_parse_udp_ctrl_no_prefix() {
        // Data packet (seq + payload) — should not parse as control
        let pkt = [0u8, 0, 0, 1, 0xAA, 0xBB, 0xCC];
        assert!(parse_udp_ctrl(&pkt).is_none());
    }

    #[test]
    fn test_parse_udp_ctrl_too_long() {
        // Exceeds UDP_CTRL_MAX_LEN — should be rejected
        let pkt = vec![b'P'; 65];
        assert!(parse_udp_ctrl(&pkt).is_none());
    }

    #[test]
    fn test_parse_udp_ctrl_malformed_numbers() {
        // Missing numbers — defaults to 0
        let pkt = b"PROG\n";
        let (kind, bytes, lost, total, jitter) = parse_udp_ctrl(pkt).unwrap();
        assert_eq!(kind, "PROG");
        assert_eq!(bytes, 0);
        assert_eq!(lost, 0);
        assert_eq!(total, 0);
        assert!((jitter - 0.0).abs() < 0.001);
    }

    #[test]
    fn test_udp_seq_tracker_basic() {
        let mut tracker = UdpSeqTracker::new();
        let now = std::time::Instant::now();

        // In-order packets
        tracker.on_packet(0, now);
        tracker.on_packet(1, now);
        tracker.on_packet(2, now);
        assert_eq!(tracker.lost, 0);
        assert_eq!(tracker.out_of_order, 0);
        assert_eq!(tracker.duplicate, 0);
        assert_eq!(tracker.packets, 3);
    }

    #[test]
    fn test_udp_seq_tracker_loss() {
        let mut tracker = UdpSeqTracker::new();
        let now = std::time::Instant::now();

        tracker.on_packet(0, now);
        tracker.on_packet(5, now); // gap of 4 (seq 1,2,3,4 lost)
        assert_eq!(tracker.lost, 4);
        assert_eq!(tracker.packets, 2);
    }

    #[test]
    fn test_udp_seq_tracker_duplicate() {
        let mut tracker = UdpSeqTracker::new();
        let now = std::time::Instant::now();

        tracker.on_packet(0, now);
        tracker.on_packet(1, now);
        tracker.on_packet(1, now); // duplicate of seq 1 (last received)
        assert!(tracker.duplicate >= 1);
    }
}
