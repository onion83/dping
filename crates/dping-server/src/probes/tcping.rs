use super::{ProbeParams, ProbeResult};
use dping::proto::{PingContent, ProbeContent};
use dping::stats::calculate_ping_stats;
use std::net::SocketAddr;
use std::time::{Duration, Instant};
use tokio::net::TcpStream;
use tokio::time::timeout;

pub async fn probe(params: &ProbeParams) -> anyhow::Result<ProbeResult> {
    // Resolve target to IP using DNS
    let dns_result = super::resolve_host_with_dns(
        &params.target,
        params.dns.as_deref(),
        params.inet.as_deref(),
    )
    .await?;

    let target_ip = dns_result
        .resolve_ips
        .first()
        .ok_or_else(|| anyhow::anyhow!("No IP resolved for '{}'", params.target))?
        .clone();

    let addr_str = dping::endpoint::format_socket_addr(&target_ip, params.port);
    let addr: SocketAddr = addr_str.parse()?;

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

    Ok(ProbeResult {
        content: Some(ProbeContent::Ping(PingContent {
            avg: stats.avg,
            min: stats.min,
            max: stats.max,
            p50: stats.p50,
            p95: stats.p95,
            p99: stats.p99,
            stddev: stats.stddev,
            jitter: stats.jitter,
            loss: stats.loss,
        })),
        dns_server: dns_result.dns_server,
        resolve_ip: dns_result.resolve_ips.join(" "),
        target_ip,
        ping_mode: None,
        tcping_mode: Some(params.tcping_mode.clone()),
    })
}

async fn do_tcping(addr: &SocketAddr, params: &ProbeParams) -> anyhow::Result<f64> {
    let start = Instant::now();

    // Both modes use connect() on macOS (no raw socket needed)
    // SYN mode and Full mode are functionally identical here
    tracing::debug!("tcping mode: {}", params.tcping_mode);

    // Use tokio's async connect so we never block a runtime worker thread.
    // The caller in `probe()` already wraps this in an outer timeout.
    let _stream = TcpStream::connect(addr)
        .await
        .map_err(|e| anyhow::anyhow!("tcping connect failed: {}", e))?;
    let elapsed = start.elapsed().as_secs_f64() * 1000.0;
    Ok(elapsed)
}
