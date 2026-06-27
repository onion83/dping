mod tcp_server;
mod udp_server;

use dping::config::SpeedtestServerConfig;
use std::sync::Arc;

/// Start speedtest servers on configured ports (non-blocking spawn)
/// Port 0 means disabled — skip that port entirely.
pub async fn start_speedtest_servers(config: Arc<SpeedtestServerConfig>) -> anyhow::Result<()> {
    let active_ports: Vec<u16> = config.port.iter().copied().filter(|p| *p != 0).collect();
    if active_ports.is_empty() {
        tracing::info!("Speedtest server disabled (all ports are 0)");
        return Ok(());
    }

    for port in &active_ports {
        let port = *port;
        let tcp_config = config.clone();
        tokio::spawn(async move {
            if let Err(e) = tcp_server::run_tcp_speedtest(tcp_config, port).await {
                tracing::error!("TCP speedtest server on port {} error: {}", port, e);
            }
        });

        let udp_config = config.clone();
        tokio::spawn(async move {
            if let Err(e) = udp_server::run_udp_speedtest(udp_config, port).await {
                tracing::error!("UDP speedtest server on port {} error: {}", port, e);
            }
        });
    }

    // This function returns immediately; servers run in background
    // The caller should use ctrl_c or other mechanism to shut down
    Ok(())
}
