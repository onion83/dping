mod tui;
mod client;

use clap::{Parser, Subcommand};
use dping::env_check::check_environment;

/// dping-cli - Distributed Network Probing Client
#[derive(Parser, Debug)]
#[command(name = "dping-cli", version = "2026.6.22", about = "Distributed network probing client")]
struct Cli {
    /// Configuration file (YAML)
    #[arg(short = 'c', long = "config")]
    config: Option<String>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Run API probes (ping, tcping, httping, httpcheck, dns, mtr, ssl)
    Api(ApiArgs),
    /// Run speedtest
    Speedtest(SpeedtestArgs),
}

#[derive(Parser, Debug)]
struct ApiArgs {
    /// API server endpoint(s) (comma separated)
    #[arg(long, value_delimiter = ',')]
    endpoint: Vec<String>,

    /// Probe type: ping, tcping, httping, httpcheck, dns, mtr, sslinfo
    #[arg(long, default_value = "ping")]
    r#type: String,

    /// Target host (hostname or IP)
    #[arg(long)]
    host: String,

    /// Port number (default: 80)
    #[arg(long, default_value = "80")]
    port: u16,

    /// IP version: ipv4, ipv6, or auto
    #[arg(long)]
    inet: Option<String>,

    /// Timeout in milliseconds (default: 1000)
    #[arg(long, default_value = "1000")]
    timeout: u64,

    /// Number of probes (default: 10)
    #[arg(long, default_value = "10")]
    count: u32,

    /// Interval between probes in ms (default: 500)
    #[arg(long, default_value = "500")]
    interval: u64,

    /// Execution order: order or parallel
    #[arg(long, default_value = "order")]
    sequence: String,

    /// Use TCP SYN mode (tcping only)
    #[arg(long)]
    tcp_syn: Option<bool>,

    /// URL (highest priority, overrides host/port/ssl/path)
    #[arg(long)]
    url: Option<String>,

    /// HTTP method (httping only): GET or POST
    #[arg(long, default_value = "GET")]
    http_method: String,

    /// HTTP domain for Host header (httping only)
    #[arg(long)]
    http_domain: Option<String>,

    /// HTTP path (httping only)
    #[arg(long, default_value = "/")]
    http_path: String,

    /// User agent preset: chrome, safari, ie
    #[arg(long, default_value = "chrome")]
    http_ua: String,

    /// Use SSL/TLS (httping only)
    #[arg(long)]
    ssl: Option<bool>,

    /// DNS query type (dns only)
    #[arg(long, default_value = "A")]
    qtype: String,

    /// DNS server address (dns only)
    #[arg(long)]
    server: Option<String>,

    /// Domain name (dns, mtr, ssl)
    #[arg(long)]
    domain: Option<String>,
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

    let _env_info = check_environment();
    let cli = Cli::parse();

    // Load client config file if specified
    let client_config: Option<dping::config::ClientConfig> = if let Some(path) = &cli.config {
        match std::fs::read_to_string(path) {
            Ok(content) => {
                // Try parsing as full config wrapper, then as direct ClientConfig
                match serde_yaml::from_str::<dping::config::Config>(&content) {
                    Ok(dping::config::Config::Client { client }) => Some(client),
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
        Commands::Api(args) => {
            // Merge: CLI args override config file, which overrides defaults
            let cfg_endpoints = client_config.as_ref().map(|c| c.api.endpoint.clone()).unwrap_or_default();
            let cfg_type = client_config.as_ref().map(|c| c.api.r#type.clone());
            let _cfg_sequence = client_config.as_ref().map(|c| c.api.sequence.clone());

            let endpoints = if !args.endpoint.is_empty() {
                args.endpoint.clone()
            } else if !cfg_endpoints.is_empty() {
                cfg_endpoints
            } else {
                vec!["127.0.0.1:6666".to_string()]
            };

            let probe_type = args.r#type.clone();
            let sequence = args.sequence.clone();

            let query_params = client::build_api_query(&args);
            let results = if sequence == "parallel" {
                client::probe_parallel(&endpoints, &query_params).await?
            } else {
                client::probe_sequential(&endpoints, &query_params).await?
            };

            tui::render_api_results(&probe_type, &args.host, &endpoints, &results)?;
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
