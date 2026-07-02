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
/// Port 0 means disabled — skip that port entirely.
/// `bind_ips`: if empty, tries IPv6 dual-stack [::] first, falls back to 0.0.0.0.
pub async fn start_speedtest_servers(config: Arc<SpeedtestServerConfig>, bind_ips: Vec<String>) -> anyhow::Result<()> {
    let active_ports: Vec<u16> = config.port.iter().copied().filter(|p| *p != 0).collect();
    if active_ports.is_empty() {
        tracing::info!("Speedtest server disabled (all ports are 0)");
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
            // Parse IP to determine if it's IPv6 (needs brackets for socket address format)
            let addr = if let Ok(ip) = ip_str.parse::<std::net::IpAddr>() {
                if ip.is_ipv6() {
                    format!("[{}]:{}", ip, port)
                } else {
                    format!("{}:{}", ip, port)
                }
            } else {
                // Not a bare IP — could be "[::]" or "0.0.0.0" style already
                if ip_str.contains(':') && !ip_str.contains('[') {
                    // IPv6 without brackets, add them
                    format!("[{}]:{}", ip_str, port)
                } else {
                    format!("{}:{}", ip_str, port)
                }
            };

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
