use super::ProbeParams;
use dping::proto::{PingContent, ProbeContent};
use dping::stats::calculate_ping_stats;
use std::process::Command;
use std::time::Duration;
use tokio::time::timeout;

pub async fn probe(params: &ProbeParams) -> anyhow::Result<ProbeContent> {
    // Resolve target to IP
    let addr = resolve_host(&params.target, params.inet.as_deref()).await?;

    let mut results: Vec<Option<f64>> = Vec::with_capacity(params.count as usize);

    for i in 0..params.count {
        let result = timeout(
            Duration::from_millis(params.timeout_ms),
            do_ping(&addr, params),
        )
        .await;

        match result {
            Ok(Ok(ms)) => {
                tracing::debug!("ping {} seq={}: {}ms", addr, i, ms);
                results.push(Some(ms));
            }
            Ok(Err(e)) => {
                tracing::debug!("ping {} seq={}: error: {}", addr, i, e);
                results.push(None);
            }
            Err(_) => {
                tracing::debug!("ping {} seq={}: timeout", addr, i);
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

async fn do_ping(addr: &str, params: &ProbeParams) -> anyhow::Result<f64> {
    // Use system ping command (portable, no root needed on macOS)
    let inet_flag = match params.inet.as_deref() {
        Some("ipv4") | Some("v4") => "-4",
        Some("ipv6") | Some("v6") => "-6",
        _ => "",
    };

    let start = std::time::Instant::now();

    let mut cmd = Command::new("ping");
    cmd.arg("-c").arg("1");
    cmd.arg("-W").arg("1000"); // 1 second deadline
    if !inet_flag.is_empty() {
        cmd.arg(inet_flag);
    }
    cmd.arg(addr);

    let output = cmd.output()?;
    let elapsed = start.elapsed().as_secs_f64() * 1000.0;

    if output.status.success() {
        Ok(elapsed)
    } else {
        anyhow::bail!("ping failed")
    }
}

async fn resolve_host(host: &str, inet: Option<&str>) -> anyhow::Result<String> {
    // Use tokio's DNS resolution
    let addr_str = format!("{}:0", host);
    let addrs: Vec<_> = tokio::net::lookup_host(&addr_str).await?.collect();

    let ip = match inet {
        Some("ipv4") | Some("v4") => addrs.iter().find(|a| a.is_ipv4()),
        Some("ipv6") | Some("v6") => addrs.iter().find(|a| a.is_ipv6()),
        _ => addrs.first(),
    };

    match ip {
        Some(addr) => Ok(addr.ip().to_string()),
        None => anyhow::bail!("Failed to resolve host: {}", host),
    }
}
