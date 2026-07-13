mod noise_listener;
mod probes;
mod remote;
mod shell;
mod speedtest;
mod unlock;

use axum::{
    body::{Body, Bytes},
    extract::{Query, State},
    http::{header, HeaderMap, HeaderValue, StatusCode},
    response::{IntoResponse, Json, Response},
    middleware::{self, Next},
    extract::Request,
    routing::{get, post, put},
    Router,
};
use clap::Parser;
use dping::{
    config::ServerConfig,
    env_check::check_environment,
    noise,
    proto::{ApiData, ApiResponse, ClientInfo, ServerInfo},
};
use probes::{execute_probe, ProbeParams};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpListener;

/// dping-server - Distributed Network Probing Server
#[derive(Parser, Debug)]
#[command(name = "dping-server", version, about = "Distributed network probing server")]
struct Cli {
    #[arg(short = 'c', long = "config")]
    config: Option<String>,

    #[arg(short = 'p', long = "port", value_delimiter = ',')]
    network_port: Option<Vec<u16>>,

    #[arg(long = "speedtest-port", value_delimiter = ',')]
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
    shell_manager: shell::ShellManager,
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

    // Config file priority: CLI -c > env DPING_SERVER_CONF > defaults
    let config_path = cli.config.clone().or_else(|| {
        std::env::var("DPING_SERVER_CONF").ok().filter(|p| !p.is_empty() && std::path::Path::new(p).exists())
    });
    if let Some(path) = &config_path {
        tracing::info!("Loading config from: {}", path);
    }

    let mut config = if let Some(path) = &config_path {
        let content = std::fs::read_to_string(path)?;
        if content.trim().is_empty() {
            ServerConfig::default()
        } else {
            // Try parsing as Config enum first (handles dping-server: wrapper)
            match serde_yaml::from_str::<dping::config::Config>(&content) {
                Ok(dping::config::Config::Server { server }) => {
                    tracing::debug!("Parsed config as dping-server wrapper");
                    *server
                },
                Ok(_) => {
                    eprintln!("Warning: config file is not a server config, using defaults");
                    ServerConfig::default()
                }
                Err(e) => {
                    tracing::debug!("Config enum parse failed: {}, trying direct ServerConfig", e);
                    // Try direct ServerConfig parsing
                    serde_yaml::from_str::<ServerConfig>(&content)?
                }
            }
        }
    } else {
        ServerConfig::default()
    };

    // CLI overrides
    if let Some(ports) = cli.network_port {
        config.network.port = ports;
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

    // Log encryption configuration
    if let Some(ref key) = config.probe_server.encrypt.key {
        tracing::info!("Encryption configured: algorithm={}, require_enc={:?}", 
            config.probe_server.encrypt.algorithm, config.probe_server.encrypt.require_enc);
        // Log first 8 chars of key for debugging (don't log full key)
        let key_preview = if key.len() > 8 { &key[..8] } else { key };
        tracing::info!("Encryption key: {}...", key_preview);
    } else {
        tracing::info!("Encryption not configured (no key set)");
    }

    // Detect server network info
    let hostname = hostname::get()
        .map(|h| h.to_string_lossy().to_string())
        .unwrap_or_else(|_| "unknown".into());

    let (lan_v4, lan_v6, wan_v4, wan_v6) = detect_network_info().await;

    let shell_manager = shell::ShellManager::new();

    let state = AppState {
        config: config.clone(),
        server_info: ServerInfo {
            hostname,
            version: config.version.clone(),
            wan_ipv4: wan_v4,
            wan_ipv6: wan_v6,
            lan_ipv4: lan_v4,
            lan_ipv6: lan_v6,
        },
        shell_manager: shell_manager.clone(),
    };

    let app_state = Arc::new(state);

    let app = Router::new()
        .route("/probe", get(handle_probe).post(handle_probe_encrypted))
        .route("/unlock", get(handle_unlock).post(handle_unlock_encrypted))
        .route("/shell", get(handle_shell).post(handle_shell_encrypted))
        .route("/health", get(handle_health))
        .route("/remote/get", get(remote::handle_remote_get))
        .route("/remote/get", post(remote::handle_remote_get))
        .route("/remote/put", put(remote::handle_remote_put))
        .fallback(|| async {
            // Reject any unregistered path to avoid info leakage
            (StatusCode::FORBIDDEN, "403 Forbidden")
        })
        .with_state(app_state);

    // Bind to configured ports and IPs
    let ports = if config.network.port.is_empty() {
        vec![6666u16]
    } else {
        config.network.port.clone()
    };

    // Build bind addresses: if bind_ip is empty, try [::] dual-stack first, fallback to 0.0.0.0
    let bind_addrs: Vec<SocketAddr> = if config.network.bind_ip.is_empty() {
        // Try IPv6 dual-stack first ([::] with IPV6_V6ONLY=false handles both v4 and v6).
        // If IPv6 is unavailable, fall back to IPv4-only.
        let mut addrs = Vec::new();
        for port in &ports {
            if is_ipv6_supported() {
                addrs.push(SocketAddr::from(([0, 0, 0, 0, 0, 0, 0, 0], *port)));
            } else {
                tracing::warn!("IPv6 not available, falling back to IPv4-only for port {}", port);
                addrs.push(SocketAddr::from(([0, 0, 0, 0], *port)));
            }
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
            tracing::info!("Probe server listening on {}", bind_addr);
            axum::serve(listener, app).await?;
            Ok::<_, anyhow::Error>(())
        });
        handles.push(handle);
    }

    // --- Noise transport tunnel listeners (HTTP-over-Noise) ---
    let noise_psk = config.probe_server.encrypt.key.as_ref().map(|k| noise::derive_psk(k));
    let noise_ports = config.network.noise_port.clone();
    if !noise_ports.is_empty() {
        match noise_psk {
            Some(psk) => {
                // Bind addresses for the noise ports (same bind-ip logic as plaintext).
                let noise_bind_addrs: Vec<SocketAddr> = if config.network.bind_ip.is_empty() {
                    let mut addrs = Vec::new();
                    for port in &noise_ports {
                        if is_ipv6_supported() {
                            addrs.push(SocketAddr::from(([0, 0, 0, 0, 0, 0, 0, 0], *port)));
                        } else {
                            addrs.push(SocketAddr::from(([0, 0, 0, 0], *port)));
                        }
                    }
                    addrs
                } else {
                    let mut addrs = Vec::new();
                    for ip_str in &config.network.bind_ip {
                        if let Ok(ip) = ip_str.parse::<std::net::IpAddr>() {
                            for port in &noise_ports {
                                addrs.push(SocketAddr::new(ip, *port));
                            }
                        }
                    }
                    addrs
                };

                // Wrap the router so every request arriving through the tunnel carries
                // an internal marker header consumed by the encryption-enforcement logic.
                let noise_app = app
                    .clone()
                    .layer(middleware::from_fn(inject_noise_tunnel));

                for addr in &noise_bind_addrs {
                    let addr = *addr;
                    let listener = match tokio::net::TcpListener::bind(addr).await {
                        Ok(l) => l,
                        Err(e) => {
                            tracing::error!("Failed to bind Noise listener on {}: {}", addr, e);
                            continue;
                        }
                    };
                    let nl = noise_listener::NoiseListener::new(listener, psk);
                    let svc = noise_app.clone();
                    tokio::spawn(async move {
                        if let Err(e) = axum::serve(nl, svc).await {
                            tracing::error!("Noise listener on {} error: {}", addr, e);
                        }
                    });
                    tracing::info!("Noise (HTTP-over-Noise) tunnel listening on {}", addr);
                }
            }
            None => {
                tracing::warn!("noise-port configured but no encryption key set; skipping Noise listener");
            }
        }
    }

    tracing::info!("dping-server v{} started", config.version);
    tracing::info!("Probe ports: {:?}", ports);

    // Start speedtest servers if enabled
    let speedtest_config = Arc::new(config.speedtest_server.clone());
    let speedtest_enabled = speedtest_config.enable;

    // Auto-tune system UDP buffer limits when speedtest is enabled (restore on drop)
    let _tuning_guard = if speedtest_enabled {
        let desired_buf = speedtest_config
            .tweak
            .udp_recv_buffer
            .map(|s| s.as_u64() as usize)
            .unwrap_or(dping::config::DEFAULT_UDP_BUFFER_SIZE);
        dping::system_tuning::SystemTuningGuard::try_new(desired_buf, false)
    } else {
        None
    };

    let speedtest_bind_ips = config.network.bind_ip.clone();
    tokio::spawn(async move {
        if let Err(e) = speedtest::start_speedtest_servers(speedtest_config, speedtest_bind_ips).await {
            tracing::error!("Speedtest server error: {}", e);
        }
    });

    // Log iperf3 server status
    let iperf3_config = &config.speedtest_server.iperf3;
    if !iperf3_config.enable {
        tracing::info!("iperf3 server is disabled (enable: false)");
    } else if iperf3_config.port.is_empty() {
        tracing::warn!("iperf3 server is enabled but no ports configured");
    } else {
        if speedtest::iperf3_server::is_iperf3_supported() {
            tracing::info!("iperf3 server configured on ports: {:?}", iperf3_config.port);
        } else {
            tracing::warn!("iperf3 server configured but not supported on this platform");
        }
    }

    // Keep ShellManager alive in a background task so its Drop (process cleanup)
    // is triggered when the tokio runtime shuts down.
    if config.shell.enable {
        tokio::spawn(async move {
            let _shell_manager = shell_manager;
            futures::future::pending::<()>().await;
        });
    }

    // Wait for shutdown signal (SIGINT or SIGTERM)
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        let mut sigterm = signal(SignalKind::terminate())
            .expect("Failed to register SIGTERM handler");
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {
                tracing::info!("Received SIGINT (Ctrl+C), shutting down...");
            }
            _ = sigterm.recv() => {
                tracing::info!("Received SIGTERM, shutting down...");
            }
        }
    }
    #[cfg(not(unix))]
    {
        tokio::signal::ctrl_c().await?;
        tracing::info!("Received shutdown signal...");
    }
    // _tuning_guard dropped here → restores original sysctl values

    Ok(())
}

async fn handle_probe(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    if let Some(reject) = enforce_encryption(&state, &headers) {
        return reject;
    }
    let probe_params = build_probe_params(&params);
    let response = build_probe_response(&state, &headers, &params, probe_params).await;

    let mut resp_headers = HeaderMap::new();
    resp_headers.insert(
        header::SERVER,
        format!("dping-server/{}", state.config.version).parse().unwrap(),
    );
    (StatusCode::from_u16(response.status).unwrap_or(StatusCode::OK), resp_headers, Json(response)).into_response()
}

/// Shared implementation for encrypted POST handlers.
///
/// Validates the encryption header/mode, performs the Noise_NN_psk0 handshake to
/// decrypt the request body into a parameter map, invokes `build_response` to produce
/// the `ApiResponse`, then — if the request arrived encrypted — seals the response
/// inside the Noise handshake reply and returns it as raw `application/octet-stream`.
/// All three endpoints (probe/unlock/shell) funnel through this single helper; only
/// `build_response` differs.
///
/// Wire format (1-RTT Noise handshake over HTTP):
///   * request body = `e_pub(32) || ChaChaPoly(ct_request)`  (X-Enc: noise)
///   * response body = `e_pub(32) || ChaChaPoly(ct_response)` (X-Enc: noise)

/// Build a JSON error response as `(StatusCode, HeaderMap, Body)`.
fn json_err(status: u16, msg: &str) -> (StatusCode, HeaderMap, Body) {
    let json = serde_json::json!({"status": status, "message": msg});
    let mut h = HeaderMap::new();
    h.insert(header::CONTENT_TYPE, "application/json".parse().unwrap());
    (StatusCode::from_u16(status).unwrap(), h, Body::from(json.to_string().into_bytes()))
}

/// Enforce `require_enc` for the plaintext GET handlers.
///
/// Returns `Some(response)` when the request must be rejected: encryption required
/// but absent, or encryption forbidden but present. `transport_enc` covers requests
/// that arrived over the Noise *tunnel* listener (already encrypted on the wire).
fn enforce_encryption(state: &AppState, headers: &HeaderMap) -> Option<Response> {
    use dping::config::EncryptMode;

    let transport_enc = headers
        .get("x-noise-tunnel")
        .map(|v| v.to_str().unwrap_or("") == "1")
        .unwrap_or(false);
    let is_encrypted = headers
        .get("X-Enc")
        .map(|v| v.to_str().unwrap_or("") == "noise")
        .unwrap_or(false);
    let encrypted = is_encrypted || transport_enc;

    let reject = match &state.config.probe_server.encrypt.require_enc {
        EncryptMode::Yes if !encrypted => Some((403u16, "Encryption required")),
        EncryptMode::No if is_encrypted => Some((403u16, "Encryption not allowed")),
        _ => None,
    };
    reject.map(|(s, m)| json_err(s, m).into_response())
}

/// axum middleware used by the Noise *tunnel* listener: tag every request that
/// arrived through the encrypted tunnel so the encryption-enforcement logic treats
/// it as already confidential/authenticated (the HTTP bytes are plaintext but were
/// carried inside the Noise session).
async fn inject_noise_tunnel(mut req: Request, next: Next) -> Response {
    req.headers_mut()
        .insert("x-noise-tunnel", HeaderValue::from_static("1"));
    next.run(req).await
}

async fn handle_encrypted_post<F>(
    state: Arc<AppState>,
    headers: HeaderMap,
    body: Bytes,
    build_response: F,
) -> impl IntoResponse
where
    F: for<'a> FnOnce(
        &'a AppState,
        &'a HeaderMap,
        &'a HashMap<String, String>,
    ) -> futures::future::BoxFuture<'a, ApiResponse>,
{
    use dping::config::EncryptMode;

    // Check if request is encrypted (application-layer Noise header).
    let enc_header = headers.get("X-Enc").map(|v| v.to_str().unwrap_or(""));
    let is_encrypted = enc_header.map(|v| v == "noise").unwrap_or(false);

    // Transport-layer encryption: the request arrived over the Noise *tunnel*
    // listener, which injects this internal header. The HTTP bytes are plaintext
    // but are already confidential/authenticated on the wire.
    let transport_enc = headers
        .get("x-noise-tunnel")
        .map(|v| v.to_str().unwrap_or("") == "1")
        .unwrap_or(false);

    let encrypted = is_encrypted || transport_enc;

    // Validate encryption algorithm if X-Enc header is present
    if let Some(algo) = enc_header {
        if !algo.is_empty() && algo != "noise" {
            return json_err(400, "Unsupported encryption algorithm (only 'noise' is supported)");
        }
    }

    // Validate encryption mode
    match &state.config.probe_server.encrypt.require_enc {
        EncryptMode::Yes => {
            if !encrypted {
                return json_err(403, "Encryption required");
            }
        }
        EncryptMode::No => {
            if is_encrypted {
                return json_err(403, "Encryption not allowed");
            }
        }
        EncryptMode::Follow => {
            // Follow client: accept both
        }
    }

    // Transport tunnel: body is already plaintext JSON (protected by the tunnel).
    if transport_enc {
        let params: HashMap<String, String> = match serde_json::from_slice::<HashMap<String, String>>(&body) {
            Ok(p) => p,
            Err(e) => return json_err(400, &format!("Invalid JSON: {}", e)),
        };
        let response = build_response(&*state, &headers, &params).await;
        return build_json_response(&state, response);
    }

    // Parse body based on encryption
    if !is_encrypted {
        let params: HashMap<String, String> = match serde_json::from_slice::<HashMap<String, String>>(&body) {
            Ok(p) => p,
            Err(e) => {
                return json_err(400, &format!("Invalid JSON: {}", e));
            }
        };
        let response = build_response(&*state, &headers, &params).await;
        return build_json_response(&state, response);
    }

    // Encrypted path: Noise_NN_psk0 handshake.
    let enc_key = match &state.config.probe_server.encrypt.key {
        Some(k) => k.clone(),
        None => return json_err(500, "Encryption key not configured"),
    };
    let psk = noise::derive_psk(&enc_key);
    let (decrypted, responder) = match noise::open_request(&psk, &body) {
        Ok(r) => r,
        Err(e) => return json_err(401, &format!("Handshake failed: {}", e)),
    };
    let params: HashMap<String, String> = match serde_json::from_slice::<HashMap<String, String>>(&decrypted) {
        Ok(p) => p,
        Err(e) => return json_err(400, &format!("Invalid decrypted params: {}", e)),
    };

    let response = build_response(&*state, &headers, &params).await;

    let response_json = serde_json::to_vec(&response).unwrap_or_default();
    match responder.seal_response(&response_json) {
        Ok(encrypted_data) => {
            let mut resp_headers = HeaderMap::new();
            resp_headers.insert(
                header::SERVER,
                format!("dping-server/{}", state.config.version).parse().unwrap(),
            );
            resp_headers.insert("X-Enc", "noise".parse().unwrap());
            resp_headers.insert(header::CONTENT_TYPE, "application/octet-stream".parse().unwrap());
            (
                StatusCode::from_u16(response.status).unwrap_or(StatusCode::OK),
                resp_headers,
                Body::from(encrypted_data),
            )
        }
        Err(e) => json_err(500, &format!("Response encryption failed: {}", e)),
    }
}

/// Build a plaintext JSON response (used for unencrypted requests).
fn build_json_response(state: &AppState, response: ApiResponse) -> (StatusCode, HeaderMap, Body) {
    let mut resp_headers = HeaderMap::new();
    resp_headers.insert(
        header::SERVER,
        format!("dping-server/{}", state.config.version).parse().unwrap(),
    );
    let response_json = serde_json::to_string(&response).unwrap_or_else(|_| {
        r#"{"status":500,"message":"Failed to serialize response"}"#.to_string()
    });
    resp_headers.insert(header::CONTENT_TYPE, "application/json".parse().unwrap());
    (
        StatusCode::from_u16(response.status).unwrap_or(StatusCode::OK),
        resp_headers,
        Body::from(response_json.into_bytes()),
    )
}

/// Handle encrypted POST requests to /probe
async fn handle_probe_encrypted(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Bytes,
) -> impl IntoResponse {
    handle_encrypted_post(state, headers, body, |s, h, p| {
        Box::pin(async move {
            let probe_params = build_probe_params(p);
            build_probe_response(s, h, p, probe_params).await
        })
    }).await
}

/// Handle GET requests to /unlock
async fn handle_unlock(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    if let Some(reject) = enforce_encryption(&state, &headers) {
        return reject;
    }
    let response = build_unlock_response(&state, &headers, &params).await;

    let mut resp_headers = HeaderMap::new();
    resp_headers.insert(
        header::SERVER,
        format!("dping-server/{}", state.config.version).parse().unwrap(),
    );
    (StatusCode::from_u16(response.status).unwrap_or(StatusCode::OK), resp_headers, Json(response)).into_response()
}

/// Handle encrypted POST requests to /unlock
async fn handle_unlock_encrypted(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Bytes,
) -> impl IntoResponse {
    handle_encrypted_post(state, headers, body, |s, h, p| {
        Box::pin(build_unlock_response(s, h, p))
    }).await
}

/// Build unlock response (shared by GET and POST handlers)
async fn build_unlock_response(
    state: &AppState,
    headers: &HeaderMap,
    params: &HashMap<String, String>,
) -> ApiResponse {
    use crate::unlock::UnlockChecker;
    use dping::proto::ProbeContent;

    let client_request: String = params.iter()
        .map(|(k, v)| format!("{}={}", k, v))
        .collect::<Vec<_>>()
        .join("&");

    let client_version = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("dping-client/unknown")
        .to_string();

    // Parse unlock parameters
    let platforms_param = params.get("platforms").cloned().unwrap_or_default();
    let coroutine: u32 = params.get("coroutine").and_then(|c| c.parse().ok()).unwrap_or(10).clamp(1, 100);
    let timeout: u64 = params.get("timeout").and_then(|t| t.parse().ok()).unwrap_or(15).clamp(5, 300);

    // Parse platform list
    let platform_names: Vec<String> = if platforms_param.is_empty() {
        // Default: resolve from config platforms + groups, or all supported
        let cfg_platforms = &state.config.unlock.platforms;
        let cfg_groups = &state.config.unlock.platforms_groups;
        if cfg_platforms.is_empty() && cfg_groups.is_empty() {
            crate::unlock::get_supported_platforms()
        } else {
            dping::resolve_unlock_platforms_compat(cfg_platforms, cfg_groups)
        }
    } else {
        platforms_param.split(',').map(|s| s.trim().to_string()).collect()
    };

    // Create unlock config
    let unlock_config = dping::config::UnlockServerConfig {
        enable: true,
        coroutine,
        timeout,
        platforms: platform_names.clone(),
        platforms_groups: Vec::new(),
        regeions: Vec::new(),
    };

    // Execute unlock check
    let (status, message, content) = match UnlockChecker::new(&unlock_config) {
        Ok(checker) => {
            match checker.check_platforms(&platform_names).await {
                Ok(unlock_content) => {
                    (200u16, "ok".to_string(), Some(ProbeContent::Unlock(unlock_content)))
                }
                Err(e) => {
                    (500u16, format!("Error: {}", e), None)
                }
            }
        }
        Err(e) => {
            (500u16, format!("Error: {}", e), None)
        }
    };

    ApiResponse {
        status,
        message,
        server: state.server_info.clone(),
        client: ClientInfo {
            request: format!("/unlock?{}", client_request),
            version: client_version,
        },
        version: dping::proto::API_VERSION,
        timestamp: chrono::Utc::now().timestamp(),
        data: ApiData {
            probe_type: "unlock".to_string(),
            dns_server: String::new(),
            resolve_ip: String::new(),
            target_ip: String::new(),
            ping_mode: None,
            tcping_mode: None,
            content,
        },
    }
}

/// Build ProbeParams from a parameter HashMap (shared by GET and POST handlers)
fn build_probe_params(params: &HashMap<String, String>) -> ProbeParams {
    use dping::params::*;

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
    let load_type = clamp_enum(params.get("load_type").map(|s| s.as_str()), LOAD_TYPES, "download").to_string();
    let coroutine: u32 = params.get("coroutine").and_then(|c| c.parse().ok()).unwrap_or(5).clamp(1, 100);

    let parsed = dping::parse_target(&target_raw, &http_path_param);
    let target = parsed.host.clone();
    let port = parsed.port.unwrap_or(port_param);
    let ssl = parsed.ssl.unwrap_or(ssl_param);
    let http_path = if parsed.http_path == "/" && http_path_param != "/" {
        http_path_param.clone()
    } else {
        parsed.http_path.clone()
    };

    ProbeParams {
        probe_type, target, target_raw, port, count, interval_ms, timeout_ms,
        inet, tcping_mode, localdns, http_method, http_domain, http_path,
        ua, ssl, qtype, dns, ping_mode, load_type, coroutine,
    }
}

/// Execute probe and build ApiResponse (shared by GET and POST handlers)
async fn build_probe_response(
    state: &AppState,
    headers: &HeaderMap,
    params: &HashMap<String, String>,
    probe_params: ProbeParams,
) -> ApiResponse {
    let probe_type = probe_params.probe_type.clone();

    let client_request: String = params.iter()
        .map(|(k, v)| format!("{}={}", k, v))
        .collect::<Vec<_>>()
        .join("&");

    let client_version = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("dping-client/unknown")
        .to_string();

    let (status, message, probe_result) = match execute_probe(&probe_params).await {
        Ok(result) => (200u16, "ok".to_string(), result),
        Err(e) => (500u16, format!("Error: {}", e), probes::empty_error_result()),
    };

    ApiResponse {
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
    }
}

/// Handle GET requests to /shell
async fn handle_shell(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    if let Some(reject) = enforce_encryption(&state, &headers) {
        return reject;
    }
    let response = build_shell_response(&state, &headers, &params).await;

    let mut resp_headers = HeaderMap::new();
    resp_headers.insert(
        header::SERVER,
        format!("dping-server/{}", state.config.version).parse().unwrap(),
    );
    (StatusCode::from_u16(response.status).unwrap_or(StatusCode::OK), resp_headers, Json(response)).into_response()
}

/// Handle encrypted POST requests to /shell
async fn handle_shell_encrypted(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: Bytes,
) -> impl IntoResponse {
    handle_encrypted_post(state, headers, body, |s, h, p| {
        Box::pin(build_shell_response(s, h, p))
    }).await
}

/// Build shell response (shared by GET and POST handlers)
async fn build_shell_response(
    state: &AppState,
    headers: &HeaderMap,
    params: &HashMap<String, String>,
) -> ApiResponse {
    use dping::proto::ProbeContent;

    let client_request: String = params.iter()
        .map(|(k, v)| format!("{}={}", k, v))
        .collect::<Vec<_>>()
        .join("&");

    let client_version = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("dping-client/unknown")
        .to_string();

    // Check if shell is enabled
    if !state.config.shell.enable {
        return ApiResponse {
            status: 403,
            message: "Shell command execution is disabled on this server".to_string(),
            server: state.server_info.clone(),
            client: ClientInfo {
                request: format!("/shell?{}", client_request),
                version: client_version,
            },
            version: dping::proto::API_VERSION,
            timestamp: chrono::Utc::now().timestamp(),
            data: ApiData {
                probe_type: "shell".to_string(),
                dns_server: String::new(),
                resolve_ip: String::new(),
                target_ip: String::new(),
                ping_mode: None,
                tcping_mode: None,
                content: None,
            },
        };
    }

    // Get command from params
    let command = params.get("command").cloned().unwrap_or_default();
    if command.is_empty() {
        return ApiResponse {
            status: 400,
            message: "Missing 'command' parameter".to_string(),
            server: state.server_info.clone(),
            client: ClientInfo {
                request: format!("/shell?{}", client_request),
                version: client_version,
            },
            version: dping::proto::API_VERSION,
            timestamp: chrono::Utc::now().timestamp(),
            data: ApiData {
                probe_type: "shell".to_string(),
                dns_server: String::new(),
                resolve_ip: String::new(),
                target_ip: String::new(),
                ping_mode: None,
                tcping_mode: None,
                content: None,
            },
        };
    }

    // Execute command via ShellManager (with process group isolation & timeout)
    let (status, message, content) = match state.shell_manager.execute_command(&state.config.shell, &command, &state.server_info.hostname).await {
        Ok(shell_content) => {
            (200u16, "ok".to_string(), Some(ProbeContent::Shell(shell_content)))
        }
        Err(e) => {
            (500u16, format!("Error: {}", e), None)
        }
    };

    ApiResponse {
        status,
        message,
        server: state.server_info.clone(),
        client: ClientInfo {
            request: format!("/shell?{}", client_request),
            version: client_version,
        },
        version: dping::proto::API_VERSION,
        timestamp: chrono::Utc::now().timestamp(),
        data: ApiData {
            probe_type: "shell".to_string(),
            dns_server: String::new(),
            resolve_ip: String::new(),
            target_ip: String::new(),
            ping_mode: None,
            tcping_mode: None,
            content,
        },
    }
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

/// Probe whether IPv6 TCP sockets are supported on this system.
/// Attempts to bind a TCP socket on [::]:0; returns true if it succeeds.
fn is_ipv6_supported() -> bool {
    use socket2::{Domain, Socket, Type};
    match Socket::new(Domain::IPV6, Type::STREAM, None) {
        Ok(s) => {
            let _ = s.set_only_v6(true);
            let addr: std::net::SocketAddr = ([0u16; 8], 0u16).into();
            s.bind(&addr.into()).is_ok()
        }
        Err(_) => false,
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
            "https://4.itdog.cn",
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
            "https://6.itdog.cn",
        ] {
            if let Ok(resp) = client.get(*url).send().await {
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
