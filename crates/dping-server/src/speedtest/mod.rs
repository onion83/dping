pub mod iperf3_server;
mod tcp_server;
mod udp_server;

use dping::config::SpeedtestServerConfig;
use std::sync::Arc;

/// Check if IPv6 is supported on this system (same logic as main.rs).
fn is_ipv6_supported() -> bool {
    use socket2::{Domain, Socket, Type};
    match Socket::new(Domain::IPV6, Type::DGRAM, None) {
        Ok(s) => {
            let _ = s.set_only_v6(true);
            let addr: std::net::SocketAddr = ([0u16; 8], 0u16).into();
            s.bind(&addr.into()).is_ok()
        }
        Err(_) => false,
    }
}

/// Start speedtest servers on configured ports (non-blocking spawn)
/// Both speedtest and iperf3 use `enable` field to control activation.
/// `bind_ips`: if empty, tries IPv6 dual-stack [::] first, falls back to 0.0.0.0.
pub async fn start_speedtest_servers(
    config: Arc<SpeedtestServerConfig>,
    bind_ips: Vec<String>,
) -> anyhow::Result<()> {
    let active_ports: Vec<u16> = config.port.iter().copied().filter(|p| *p != 0).collect();
    if active_ports.is_empty() {
        tracing::info!("Speedtest server disabled (no active ports)");
        return Ok(());
    }

    // Determine bind addresses: if empty, try [::] dual-stack first, fallback to 0.0.0.0
    let bind_addrs: Vec<String> = if bind_ips.is_empty() {
        if is_ipv6_supported() {
            vec!["[::]".to_string()]
        } else {
            tracing::warn!("IPv6 not available, falling back to IPv4-only for speedtest");
            vec!["0.0.0.0".to_string()]
        }
    } else {
        bind_ips
    };

    for port in &active_ports {
        for ip_str in &bind_addrs {
            let addr = dping::endpoint::format_socket_addr(ip_str, *port);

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

    // Start iperf3 servers if enabled
    if config.iperf3.enable {
        let iperf3_ports = config.iperf3.port.clone();
        if iperf3_ports.is_empty() {
            tracing::warn!("iperf3 is enabled but no ports configured");
        } else {
            let ipv6_supported = is_ipv6_supported();
            let manager = iperf3_server::Iperf3Manager::new();
            if let Err(e) = manager.start_servers(&iperf3_ports, ipv6_supported).await {
                tracing::error!("Failed to start iperf3 servers: {}", e);
            }
            // Keep manager alive in a background task so child processes aren't killed on drop.
            // The manager's Drop impl sends SIGTERM → SIGKILL to all children.
            tokio::spawn(async move {
                let _manager = manager;
                futures::future::pending::<()>().await;
            });
        }
    }

    // This function returns immediately; servers run in background
    Ok(())
}
