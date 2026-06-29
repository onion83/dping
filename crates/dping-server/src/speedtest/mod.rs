mod tcp_server;
mod udp_server;

use dping::config::SpeedtestServerConfig;
use std::sync::Arc;

/// Start speedtest servers on configured ports (non-blocking spawn)
/// Port 0 means disabled — skip that port entirely.
/// `bind_ips`: if empty, binds to 0.0.0.0; otherwise binds to each specified IP.
pub async fn start_speedtest_servers(config: Arc<SpeedtestServerConfig>, bind_ips: Vec<String>) -> anyhow::Result<()> {
    let active_ports: Vec<u16> = config.port.iter().copied().filter(|p| *p != 0).collect();
    if active_ports.is_empty() {
        tracing::info!("Speedtest server disabled (all ports are 0)");
        return Ok(());
    }

    // Determine bind addresses: if empty, use 0.0.0.0
    let bind_addrs: Vec<String> = if bind_ips.is_empty() {
        vec!["0.0.0.0".to_string()]
    } else {
        bind_ips
    };

    for port in &active_ports {
        for ip_str in &bind_addrs {
            let addr = format!("{}:{}", ip_str, port);

            let tcp_config = config.clone();
            let tcp_addr = addr.clone();
            tokio::spawn(async move {
                if let Err(e) = tcp_server::run_tcp_speedtest(tcp_config, &tcp_addr).await {
                    tracing::error!("TCP speedtest server on {} error: {}", tcp_addr, e);
                }
            });

            let udp_config = config.clone();
            let udp_addr = addr.clone();
            tokio::spawn(async move {
                if let Err(e) = udp_server::run_udp_speedtest(udp_config, &udp_addr).await {
                    tracing::error!("UDP speedtest server on {} error: {}", udp_addr, e);
                }
            });
        }
    }

    // This function returns immediately; servers run in background
    Ok(())
}
