mod probes;
mod speedtest;

use axum::{
    extract::{Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Json},
    routing::get,
    Router,
};
use clap::Parser;
use dping::{
    config::ServerConfig,
    env_check::check_environment,
    proto::{ApiData, ApiResponse, ClientInfo, ServerInfo},
};
use probes::{execute_probe, ProbeParams};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpListener;

/// dping-server - Distributed Network Probing Server
#[derive(Parser, Debug)]
#[command(name = "dping-server", version = "2026.6.22", about = "Distributed network probing server")]
struct Cli {
    #[arg(short = 'c', long = "config")]
    config: Option<String>,

    #[arg(long = "api-server-port", value_delimiter = ',')]
    api_server_port: Option<Vec<u16>>,

    #[arg(long = "speedtest-server-port", value_delimiter = ',')]
    speedtest_server_port: Option<Vec<u16>>,

    #[arg(long = "network-bind-ip", value_delimiter = ',')]
    network_bind_ip: Option<Vec<String>>,

    #[arg(long = "network-bind-interface", value_delimiter = ',')]
    network_bind_interface: Option<Vec<String>>,
}

#[derive(Clone)]
struct AppState {
    config: ServerConfig,
    server_info: ServerInfo,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Install rustls crypto provider (required by rustls 0.23)
    let _ = rustls::crypto::ring::default_provider().install_default();

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "dping=info".into()),
        )
        .init();

    let _env_info = check_environment();

    // Check raw socket capability (required for native ICMP ping, mtr, etc.)
    check_raw_socket_capability();

    let cli = Cli::parse();

    let mut config = if let Some(path) = &cli.config {
        let content = std::fs::read_to_string(path)?;
        if content.trim().is_empty() {
            ServerConfig::default()
        } else {
            serde_yaml::from_str::<ServerConfig>(&content)?
        }
    } else {
        ServerConfig::default()
    };

    // CLI overrides
    if let Some(ports) = cli.api_server_port {
        config.api_server.port = ports;
    }
    if let Some(ports) = cli.speedtest_server_port {
        config.speedtest_server.port = ports;
    }
    if let Some(ips) = cli.network_bind_ip {
        config.network.bind_ip = ips;
    }
    if let Some(ifaces) = cli.network_bind_interface {
        config.network.bind_interface = ifaces;
    }

    // Detect server network info
    let hostname = hostname::get()
        .map(|h| h.to_string_lossy().to_string())
        .unwrap_or_else(|_| "unknown".into());

    let (lan_v4, lan_v6, wan_v4, wan_v6) = detect_network_info().await;

    let state = AppState {
        config: config.clone(),
        server_info: ServerInfo {
            hostname,
            wan_ipv4: wan_v4,
            wan_ipv6: wan_v6,
            lan_ipv4: lan_v4,
            lan_ipv6: lan_v6,
        },
    };

    let app_state = Arc::new(state);

    let app = Router::new()
        .route("/api", get(handle_probe))
        .route("/", get(handle_probe))
        .route("/health", get(handle_health))
        .with_state(app_state);

    // Bind to configured ports and IPs
    let ports = if config.api_server.port.is_empty() {
        vec![6666u16]
    } else {
        config.api_server.port.clone()
    };

    // Build bind addresses: if bind_ip is empty, use 0.0.0.0 and [::] for dual-stack
    let bind_addrs: Vec<SocketAddr> = if config.network.bind_ip.is_empty() {
        // Default: dual-stack — bind both 0.0.0.0 and [::]
        let mut addrs = Vec::new();
        for port in &ports {
            addrs.push(SocketAddr::from(([0, 0, 0, 0], *port)));
            addrs.push(SocketAddr::from(([0, 0, 0, 0, 0, 0, 0, 0], *port)));
        }
        addrs
    } else {
        // Bind to specified IPs
        let mut addrs = Vec::new();
        for ip_str in &config.network.bind_ip {
            let ip: std::net::IpAddr = ip_str.parse()
                .map_err(|e| anyhow::anyhow!("Invalid bind IP '{}': {}", ip_str, e))?;
            for port in &ports {
                addrs.push(SocketAddr::new(ip, *port));
            }
        }
        addrs
    };

    let mut handles = Vec::new();
    for bind_addr in &bind_addrs {
        let bind_addr = *bind_addr;
        let app = app.clone();

        let handle = tokio::spawn(async move {
            // For IPv6, set IPV6_V6ONLY=false to allow dual-stack on a single socket
            let socket = if bind_addr.is_ipv6() {
                let s = socket2::Socket::new(socket2::Domain::IPV6, socket2::Type::STREAM, None)?;
                // Allow dual-stack (accept both IPv4 and IPv6)
                let _ = s.set_only_v6(false);
                s.set_reuse_address(true)?;
                s.bind(&socket2::SockAddr::from(bind_addr))?;
                s.listen(1024)?;
                s
            } else {
                let s = socket2::Socket::new(socket2::Domain::IPV4, socket2::Type::STREAM, None)?;
                s.set_reuse_address(true)?;
                s.bind(&socket2::SockAddr::from(bind_addr))?;
                s.listen(1024)?;
                s
            };
            // Convert socket2::Socket to std TcpListener then tokio TcpListener
            let std_listener: std::net::TcpListener = socket.into();
            std_listener.set_nonblocking(true)?;
            let listener = TcpListener::from_std(std_listener)?;
            tracing::info!("API server listening on {}", bind_addr);
            axum::serve(listener, app).await?;
            Ok::<_, anyhow::Error>(())
        });
        handles.push(handle);
    }

    tracing::info!("dping-server v{} started", config.version);
    tracing::info!("API ports: {:?}", ports);

    // Start speedtest servers
    let speedtest_config = Arc::new(config.speedtest_server.clone());
    tokio::spawn(async move {
        if let Err(e) = speedtest::start_speedtest_servers(speedtest_config).await {
            tracing::error!("Speedtest server error: {}", e);
        }
    });

    // Wait for shutdown signal
    tokio::signal::ctrl_c().await?;
    tracing::info!("Shutting down...");

    Ok(())
}

async fn handle_probe(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> impl IntoResponse {
    use dping::params::*;

    // Parse query parameters
    let probe_type = clamp_enum(params.get("type").map(|s| s.as_str()), PROBE_TYPES, "ping").to_string();
    let target_raw = params.get("target").cloned().unwrap_or_default();
    let port_param: u16 = params.get("port").and_then(|p| p.parse().ok()).unwrap_or(80).clamp(1, 65535);
    let count: u32 = params.get("count").and_then(|c| c.parse().ok()).unwrap_or(10).clamp(1, 1000);
    let interval_ms: u64 = params.get("interval").and_then(|i| i.parse().ok()).unwrap_or(500).clamp(10, 60000);
    let timeout_ms: u64 = params.get("timeout").and_then(|t| t.parse().ok()).unwrap_or(1000).clamp(100, 300000);
    let inet = parse_inet(params.get("inet").map(|s| s.as_str()));
    let tcping_mode = clamp_enum(params.get("tcping_mode").map(|s| s.as_str()), TCPING_MODES, "full").to_string();
    let localdns = params.get("localdns").map(|v| v == "yes" || v == "1").unwrap_or(false);
    let http_method = parse_method(params.get("method").map(|s| s.as_str()));
    let http_domain = params.get("http_domain").cloned();
    let http_path_param = parse_path(params.get("path").map(|s| s.as_str()));
    let ua = clamp_enum(params.get("ua").map(|s| s.as_str()), UA_PRESETS, "chrome").to_string();
    let ssl_param = params.get("ssl").map(|v| v == "yes" || v == "1").unwrap_or(false);
    let qtype = clamp_enum(params.get("qtype").map(|s| s.as_str()), DNS_QTYPES, "A").to_string();
    let dns = parse_dns(params.get("dns").map(|s| s.as_str()));
    let ping_mode = clamp_enum(params.get("ping_mode").map(|s| s.as_str()), PING_MODES, "native").to_string();

    // Parse target: auto-detect URL, extract host/port/ssl/path
    let parsed = dping::parse_target(&target_raw, &http_path_param);

    // Use parsed values, falling back to explicit params
    let target = parsed.host.clone();
    let port = parsed.port.unwrap_or(port_param);
    let ssl = parsed.ssl.unwrap_or(ssl_param);
    let http_path = if parsed.http_path == "/" && http_path_param != "/" {
        http_path_param.clone()
    } else {
        parsed.http_path.clone()
    };

    // Build probe params
    let probe_params = ProbeParams {
        probe_type: probe_type.clone(),
        target,
        target_raw: target_raw.clone(),
        port,
        count,
        interval_ms,
        timeout_ms,
        inet,
        tcping_mode,
        localdns,
        http_method,
        http_domain,
        http_path,
        ua,
        ssl,
        qtype,
        dns,
        ping_mode,
    };

    // Reconstruct client request for response
    let client_request: String = params.iter()
        .map(|(k, v)| format!("{}={}", k, v))
        .collect::<Vec<_>>()
        .join("&");

    // Get User-Agent from request headers
    let client_version = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("dping-client/unknown")
        .to_string();

    // Execute probe
    let (status, message, probe_result) = match execute_probe(&probe_params).await {
        Ok(result) => (200u16, "ok".to_string(), result),
        Err(e) => (500u16, format!("Error: {}", e), probes::ProbeResult {
            content: dping::proto::ProbeContent::Ping(
                dping::proto::PingContent {
                    avg: 0.0, min: 0.0, max: 0.0,
                    p50: 0.0, p95: 0.0, p99: 0.0,
                    stddev: 0.0, jitter: 0.0, loss: 100.0,
                }
            ),
            dns_server: String::new(),
            resolve_ip: String::new(),
            target_ip: String::new(),
            ping_mode: None,
            tcping_mode: None,
        }),
    };

    let response = ApiResponse {
        status,
        message,
        server: state.server_info.clone(),
        client: ClientInfo {
            request: format!("/?{}", client_request),
            version: client_version,
        },
        version: dping::proto::API_VERSION,
        timestamp: chrono::Utc::now().timestamp(),
        data: ApiData {
            probe_type,
            dns_server: probe_result.dns_server,
            resolve_ip: probe_result.resolve_ip,
            target_ip: probe_result.target_ip,
            ping_mode: probe_result.ping_mode,
            tcping_mode: probe_result.tcping_mode,
            content: probe_result.content,
        },
    };

    let mut headers = HeaderMap::new();
    headers.insert(
        header::SERVER,
        format!("dping-server/{}", state.config.version).parse().unwrap(),
    );

    (StatusCode::OK, headers, Json(response))
}

async fn handle_health(State(state): State<Arc<AppState>>) -> impl IntoResponse {
    Json(serde_json::json!({
        "status": "ok",
        "server": state.server_info.hostname,
        "version": state.config.version,
    }))
}

/// Check if the process has raw socket capability (root or CAP_NET_RAW).
/// Prints a yellow warning if not, since native ICMP ping and mtr require it.
fn check_raw_socket_capability() {
    let has_cap = unsafe { libc::getuid() == 0 };
    if !has_cap {
        // Yellow ANSI escape: \x1b[33m ... \x1b[0m
        eprintln!("\x1b[33mWARNING: Not running as root (uid=0). Native ICMP ping and mtr probe may not work.\x1b[0m");
        eprintln!("\x1b[33m  Tip: Run with sudo or use ping_mode=os for system ping command.\x1b[0m");
    }
}

async fn detect_network_info() -> (String, String, String, String) {
    let lan_v4 = get_local_ip_v4().unwrap_or_default();
    let lan_v6 = get_local_ip_v6().unwrap_or_default();

    // Try to detect WAN IP via external service
    let (wan_v4, wan_v6) = tokio::join!(
        detect_wan_ip_v4(),
        detect_wan_ip_v6(),
    );

    (lan_v4, lan_v6, wan_v4, wan_v6)
}

fn get_local_ip_v4() -> Option<String> {
    use std::net::UdpSocket;
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("8.8.8.8:80").ok()?;
    socket.local_addr().ok().map(|a| a.ip().to_string())
}

fn get_local_ip_v6() -> Option<String> {
    use std::net::UdpSocket;
    let socket = UdpSocket::bind("[::]:0").ok()?;
    socket.connect("[2001:4860:4860::8888]:80").ok()?;
    socket.local_addr().ok().map(|a| a.ip().to_string())
}

async fn detect_wan_ip_v4() -> String {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(3))
        .build()
        .ok();

    if let Some(client) = client {
        for url in &[
            "https://api.ipify.org",
            "https://ifconfig.me/ip",
            "https://icanhazip.com",
        ] {
            if let Ok(resp) = client.get(*url).send().await {
                if let Ok(ip) = resp.text().await {
                    return ip.trim().to_string();
                }
            }
        }
    }
    String::new()
}

async fn detect_wan_ip_v6() -> String {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(3))
        .build()
        .ok();

    if let Some(client) = client {
        for url in &[
            "https://api6.ipify.org",
        ] {
            if let Ok(resp) = client.get(*url)
                .header("Accept", "text/plain")
                .send().await
            {
                if let Ok(ip) = resp.text().await {
                    let ip = ip.trim().to_string();
                    if ip.contains(':') {
                        return ip;
                    }
                }
            }
        }
    }
    String::new()
}
