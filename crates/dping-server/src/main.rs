use clap::Parser;
use dping::{config::ServerConfig, env_check::check_environment};

/// dping-server - Distributed Network Probing Server
#[derive(Parser, Debug)]
#[command(name = "dping-server", version = "2026.6.22", about = "Distributed network probing server")]
struct Cli {
    /// Path to server config file (YAML)
    #[arg(short = 'c', long = "config")]
    config: Option<String>,

    /// API server ports (comma separated)
    #[arg(long = "api-server-port", value_delimiter = ',')]
    api_server_port: Option<Vec<u16>>,

    /// Speedtest server ports (comma separated)
    #[arg(long = "speedtest-server-port", value_delimiter = ',')]
    speedtest_server_port: Option<Vec<u16>>,

    /// Bind IPs (comma separated)
    #[arg(long = "network-bind-ip", value_delimiter = ',')]
    network_bind_ip: Option<Vec<String>>,

    /// Bind interfaces (comma separated)
    #[arg(long = "network-bind-interface", value_delimiter = ',')]
    network_bind_interface: Option<Vec<String>>,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // Initialize tracing
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "dping=info".into()),
        )
        .init();

    // Environment self-check
    let _env_info = check_environment();

    // Parse CLI args
    let cli = Cli::parse();

    // Load config
    let mut config = if let Some(path) = &cli.config {
        let content = std::fs::read_to_string(path)?;
        serde_yaml::from_str::<ServerConfig>(&content)?
    } else {
        ServerConfig::default()
    };

    // CLI overrides (factory pattern: CLI > config > defaults)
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

    tracing::info!("dping-server starting...");
    tracing::info!("  API server ports: {:?}", config.api_server.port);
    tracing::info!("  Speedtest server ports: {:?}", config.speedtest_server.port);
    tracing::info!("  Bind IPs: {:?}", config.network.bind_ip);
    tracing::info!("  Bind interfaces: {:?}", config.network.bind_interface);

    // TODO: Start API server + speedtest server
    tracing::info!("Server running (stub - implementation in progress)");
    tokio::signal::ctrl_c().await?;
    tracing::info!("Server shutting down");

    Ok(())
}
