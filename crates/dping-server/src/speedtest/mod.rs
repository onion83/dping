mod tcp_server;
mod udp_server;

use dping::config::SpeedtestServerConfig;
use std::sync::Arc;

/// Start speedtest servers on configured ports (non-blocking spawn)
pub async fn start_speedtest_servers(config: Arc<SpeedtestServerConfig>) -> anyhow::Result<()> {
    for port in &config.port {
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
