mod tui;
mod client;

use clap::{Parser, Subcommand};
use dping::params::*;

/// dping-cli - Distributed Network Probing Client
#[derive(Parser, Debug)]
#[command(name = "dping-cli", version = "2026.6.25", about = "Distributed network probing client")]
struct Cli {
    /// Configuration file (YAML)
    #[arg(short = 'c', long = "config")]
    config: Option<String>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Run network probes (ping, tcping, httping, httpcheck, dns, mtr, sslinfo)
    Probe(ProbeArgs),
    /// Run speedtest
    Speedtest(SpeedtestArgs),
}

#[derive(Parser, Debug)]
struct ProbeArgs {
    /// Probe server endpoint(s) (comma separated)
    #[arg(long, value_delimiter = ',')]
    endpoint: Vec<String>,

    /// Probe type: ping, tcping, httping, httpcheck, dns, mtr, sslinfo
    #[arg(long)]
    r#type: Option<String>,

    /// Target (hostname, IP, or URL)
    #[arg(long)]
    target: Option<String>,

    /// Port number (default: 80)
    #[arg(long)]
    port: Option<u16>,

    /// IP version: ipv4, ipv6, or auto
    #[arg(long)]
    inet: Option<String>,

    /// Timeout in milliseconds (default: 1000)
    #[arg(long)]
    timeout: Option<u64>,

    /// Number of probes (default: 10)
    #[arg(long)]
    count: Option<u32>,

    /// Interval between probes in ms (default: 500)
    #[arg(long)]
    interval: Option<u64>,

    /// Execution order: order or parallel
    #[arg(long)]
    sequence: Option<String>,

    /// TCP mode for tcping: syn or full (default: full)
    #[arg(long)]
    tcping_mode: Option<String>,

    /// Ping mode: icmp or os (default: icmp)
    #[arg(long)]
    ping_mode: Option<String>,

    /// HTTP method (httping only): GET or POST
    #[arg(long)]
    method: Option<String>,

    /// HTTP domain for Host header (httping only)
    #[arg(long)]
    http_domain: Option<String>,

    /// HTTP path (httping only)
    #[arg(long)]
    path: Option<String>,

    /// User agent preset: chrome, safari, ie
    #[arg(long)]
    ua: Option<String>,

    /// Use SSL/TLS (httping only)
    #[arg(long)]
    ssl: Option<bool>,

    /// DNS query type (dns only)
    #[arg(long)]
    qtype: Option<String>,

    /// DNS server address (dns only)
    #[arg(long)]
    dns: Option<String>,

    /// Encryption key for secure communication (optional)
    #[arg(long)]
    enc: Option<String>,

    /// Request method for probe API: get or post (forced to post when encryption is enabled)
    #[arg(long = "request-method")]
    request_method: Option<String>,

    /// View mode: simple (default) or tui
    #[arg(long)]
    view: Option<String>,

    /// Enable debug output (print request/response details)
    #[arg(long)]
    debug: bool,
}

#[derive(Parser, Debug)]
struct SpeedtestArgs {
    /// Speedtest server endpoint(s) (comma separated)
    #[arg(long, value_delimiter = ',')]
    endpoint: Vec<String>,

    /// Test mode: tcp or udp
    #[arg(long, default_value = "tcp")]
    mode: String,

    /// Direction: dl, ul, both
    #[arg(long, default_value = "dl")]
    bidir: String,

    /// Download concurrency
    #[arg(long, default_value = "5")]
    dl_concurrency: u32,

    /// Upload concurrency
    #[arg(long, default_value = "5")]
    ul_concurrency: u32,

    /// Download timeout in seconds
    #[arg(long, default_value = "10")]
    dl_timeout: u64,

    /// Upload timeout in seconds
    #[arg(long, default_value = "10")]
    ul_timeout: u64,

    /// Execution order: order or parallel
    #[arg(long, default_value = "order")]
    sequence: String,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "dping=info".into()),
        )
        .with_target(false)
        .init();

    let cli = Cli::parse();

    // Config file priority: CLI -c > env DPING_CLI_CONF > none
    let config_path = cli.config.clone().or_else(|| {
        std::env::var("DPING_CLI_CONF").ok().filter(|p| !p.is_empty() && std::path::Path::new(p).exists())
    });
    if let Some(path) = &config_path {
        tracing::debug!("Loading config from: {}", path);
    }

    // Load client config file if specified
    let client_config: Option<dping::config::ClientConfig> = if let Some(path) = &config_path {
        match std::fs::read_to_string(path) {
            Ok(content) => {
                // Try parsing as full config wrapper, then as direct ClientConfig
                match serde_yaml::from_str::<dping::config::Config>(&content) {
                    Ok(dping::config::Config::Client { client }) => Some(*client),
                    Ok(dping::config::Config::Server { .. }) => {
                        eprintln!("Warning: config file appears to be a server config, ignoring");
                        None
                    }
                    Err(_) => {
                        // Try direct client config
                        serde_yaml::from_str::<dping::config::ClientConfig>(&content).ok()
                    }
                }
            }
            Err(e) => {
                eprintln!("Warning: failed to read config '{}': {}", path, e);
                None
            }
        }
    } else {
        None
    };

    match cli.command {
        Commands::Probe(args) => {
            let cfg_probe = client_config.as_ref().map(|c| &c.probe);

            // Resolve endpoints: CLI > config > default
            let raw_endpoints = if !args.endpoint.is_empty() {
                args.endpoint.clone()
            } else if let Some(cfg) = cfg_probe {
                if !cfg.endpoint.is_empty() {
                    cfg.endpoint.clone()
                } else {
                    vec!["127.0.0.1:6666".to_string()]
                }
            } else {
                vec!["127.0.0.1:6666".to_string()]
            };

            // Parse endpoints: split "addr|label" and auto-append port
            let (endpoints, labels): (Vec<String>, Vec<String>) = raw_endpoints.into_iter().map(|ep| {
                let (addr, label) = if let Some(pos) = ep.find('|') {
                    (ep[..pos].to_string(), ep[pos + 1..].to_string())
                } else {
                    (ep.clone(), ep)
                };
                // Auto-append default port if missing
                let addr = if !addr.contains(':') {
                    format!("{}:6666", addr)
                } else {
                    addr
                };
                (addr, label)
            }).unzip();

            // Resolve all params: CLI > config > default
            let probe_type_str = args.r#type.clone()
                .or_else(|| cfg_probe.map(|c| c.r#type.clone()))
                .unwrap_or_else(|| "ping".into());
            let probe_type = clamp_enum(Some(&probe_type_str), PROBE_TYPES, "ping").to_string();

            let sequence = args.sequence.clone()
                .or_else(|| cfg_probe.map(|c| c.sequence.clone()))
                .unwrap_or_else(|| "order".into());

            let target = args.target.clone()
                .or_else(|| cfg_probe.and_then(|c| c.target.clone()))
                .unwrap_or_default();

            // Get encryption key from CLI args or config file
            let enc_key = args.enc.clone()
                .or_else(|| client_config.as_ref().and_then(|c| c.probe.encrypt.key.clone()));

            // Determine request method: if encryption is enabled, force POST
            let use_encryption = enc_key.is_some();
            let request_method_str = args.request_method.clone()
                .or_else(|| cfg_probe.and_then(|c| c.request_method.clone()))
                .unwrap_or_else(|| "GET".into());
            let request_method = if use_encryption {
                "POST".to_string()
            } else {
                parse_method(Some(&request_method_str))
            };

            // Resolve view mode: CLI > config > default
            let view = args.view.clone()
                .or_else(|| cfg_probe.and_then(|c| c.view.clone()))
                .unwrap_or_else(|| "simple".into());

            // Build resolved ProbeArgs for build_probe_query
            let resolved_args = crate::ProbeArgs {
                endpoint: args.endpoint.clone(),
                r#type: Some(probe_type.clone()),
                target: Some(target.clone()),
                port: args.port.or(cfg_probe.and_then(|c| c.port)),
                inet: args.inet.clone().or_else(|| cfg_probe.and_then(|c| c.inet.clone())),
                timeout: args.timeout.or(cfg_probe.and_then(|c| c.timeout)),
                count: args.count.or(cfg_probe.and_then(|c| c.count)),
                interval: args.interval.or(cfg_probe.and_then(|c| c.interval)),
                sequence: Some(sequence.clone()),
                tcping_mode: args.tcping_mode.clone().or_else(|| cfg_probe.and_then(|c| c.tcping_mode.clone())),
                ping_mode: args.ping_mode.clone().or_else(|| cfg_probe.and_then(|c| c.ping_mode.clone())),
                method: args.method.clone().or_else(|| cfg_probe.and_then(|c| c.method.clone())),
                http_domain: args.http_domain.clone().or_else(|| cfg_probe.and_then(|c| c.http_domain.clone())),
                path: args.path.clone().or_else(|| cfg_probe.and_then(|c| c.path.clone())),
                ua: args.ua.clone().or_else(|| cfg_probe.and_then(|c| c.ua.clone())),
                ssl: args.ssl.or(cfg_probe.and_then(|c| c.ssl)),
                qtype: args.qtype.clone().or_else(|| cfg_probe.and_then(|c| c.qtype.clone())),
                dns: args.dns.clone().or_else(|| cfg_probe.and_then(|c| c.dns.clone())),
                enc: args.enc.clone(),
                request_method: Some(request_method.clone()),
                view: Some(view.clone()),
                debug: args.debug,
            };

            let query_params = client::build_probe_query(&resolved_args);
            let results = if sequence == "parallel" {
                client::probe_parallel(&endpoints, &query_params, enc_key.as_deref(), &request_method, args.debug).await?
            } else {
                client::probe_sequential(&endpoints, &query_params, enc_key.as_deref(), &request_method, args.debug).await?
            };

            // Render results based on view mode
            match view.as_str() {
                "tui" => tui::render_probe_results(&probe_type, &target, &labels, &results)?,
                _ => tui::render_simple_results(&probe_type, &target, &labels, &results)?,
            }
        }
        Commands::Speedtest(args) => {
            let cfg_endpoints = client_config.as_ref().map(|c| c.speedtest.endpoint.clone()).unwrap_or_default();
            let endpoints = if !args.endpoint.is_empty() {
                args.endpoint.clone()
            } else if !cfg_endpoints.is_empty() {
                cfg_endpoints
            } else {
                vec!["127.0.0.1:6667".to_string()]
            };

            let results = client::run_speedtest(&endpoints, &args).await?;
            tui::render_speedtest_results(&endpoints, &results)?;
        }
    }

    Ok(())
}
