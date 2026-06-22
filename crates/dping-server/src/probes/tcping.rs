use super::ProbeParams;
use dping::proto::{PingContent, ProbeContent};
use dping::stats::calculate_ping_stats;
use std::net::{SocketAddr, TcpStream};
use std::time::{Duration, Instant};
use tokio::time::timeout;

pub async fn probe(params: &ProbeParams) -> anyhow::Result<ProbeContent> {
    let addr = resolve_addr(&params.host, params.port, params.inet.as_deref()).await?;
    let mut results: Vec<Option<f64>> = Vec::with_capacity(params.count as usize);

    for i in 0..params.count {
        let result = timeout(
            Duration::from_millis(params.timeout_ms),
            do_tcping(&addr, params),
        )
        .await;

        match result {
            Ok(Ok(ms)) => {
                tracing::debug!("tcping {} seq={}: {}ms", addr, i, ms);
                results.push(Some(ms));
            }
            Ok(Err(e)) => {
                tracing::debug!("tcping {} seq={}: error: {}", addr, i, e);
                results.push(None);
            }
            Err(_) => {
                tracing::debug!("tcping {} seq={}: timeout", addr, i);
                results.push(None);
            }
        }

        if i < params.count - 1 {
            tokio::time::sleep(Duration::from_millis(params.interval_ms)).await;
        }
    }

    let stats = calculate_ping_stats(&results, params.count as usize);

    Ok(ProbeContent::Ping(PingContent {
        avg: stats.avg,
        min: stats.min,
        max: stats.max,
        p50: stats.p50,
        p95: stats.p95,
        p99: stats.p99,
        stddev: stats.stddev,
        jitter: stats.jitter,
        loss: stats.loss,
    }))
}

async fn do_tcping(addr: &SocketAddr, params: &ProbeParams) -> anyhow::Result<f64> {
    let start = Instant::now();
    let timeout_dur = Duration::from_millis(params.timeout_ms);

    if params.tcp_syn {
        // TCP SYN mode: just check if we can establish a connection
        // In practice on macOS, we use connect() with short timeout
        let stream = TcpStream::connect_timeout(addr, timeout_dur)?;
        let elapsed = start.elapsed().as_secs_f64() * 1000.0;
        // We don't need the stream anymore, just measuring connect time
        drop(stream);
        Ok(elapsed)
    } else {
        // Full handshake: connect + close
        let stream = TcpStream::connect_timeout(addr, timeout_dur)?;
        let elapsed = start.elapsed().as_secs_f64() * 1000.0;
        drop(stream);
        Ok(elapsed)
    }
}

async fn resolve_addr(host: &str, port: u16, inet: Option<&str>) -> anyhow::Result<SocketAddr> {
    let addr_str = format!("{}:{}", host, port);
    let addrs: Vec<_> = tokio::net::lookup_host(&addr_str).await?.collect();

    let addr = match inet {
        Some("ipv4") | Some("v4") => addrs.iter().find(|a| a.is_ipv4()),
        Some("ipv6") | Some("v6") => addrs.iter().find(|a| a.is_ipv6()),
        _ => addrs.first(),
    };

    match addr {
        Some(a) => Ok(*a),
        None => anyhow::bail!("Failed to resolve: {}:{}", host, port),
    }
}
