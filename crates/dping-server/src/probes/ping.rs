use super::{ProbeParams, ProbeResult};
use dping::proto::{PingContent, ProbeContent};
use dping::stats::calculate_ping_stats;
use std::net::IpAddr;
use std::time::Duration;
use surge_ping::{Client as PingClient, Config, PingIdentifier, PingSequence, ICMP};
use tokio::time::timeout;

pub async fn probe(params: &ProbeParams) -> anyhow::Result<ProbeResult> {
    // Resolve target to IP using DNS
    let dns_result = super::resolve_host_with_dns(
        &params.target,
        params.dns.as_deref(),
        params.inet.as_deref(),
    )
    .await?;

    let addr = dns_result
        .resolve_ips
        .first()
        .ok_or_else(|| anyhow::anyhow!("No IP resolved for '{}'", params.target))?
        .clone();

    // Create the native ICMP client once (opening a raw socket is expensive) and
    // reuse it across all packets. Only needed for native ping mode.
    let ip: IpAddr = addr
        .parse()
        .map_err(|_| anyhow::anyhow!("Invalid IP: {}", addr))?;
    let native_client: Option<PingClient> = if params.ping_mode == "native" {
        let client = if ip.is_ipv4() {
            PingClient::new(&Config::default())
        } else {
            PingClient::new(&Config::builder().kind(ICMP::V6).build())
        }
        .map_err(|e| {
            anyhow::anyhow!(
                "surge-ping client init failed: {} (hint: requires root or CAP_NET_RAW)",
                e
            )
        })?;
        Some(client)
    } else {
        None
    };
    let identifier = PingIdentifier(std::process::id() as u16);

    let mut results: Vec<Option<f64>> = Vec::with_capacity(params.count as usize);

    for i in 0..params.count {
        let result = timeout(
            Duration::from_millis(params.timeout_ms),
            do_ping(&addr, params, native_client.as_ref(), identifier),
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
        target_ip: addr,
        ping_mode: Some(params.ping_mode.clone()),
        tcping_mode: None,
    })
}

/// Dispatch to native ICMP or system ping based on params.ping_mode
async fn do_ping(
    addr: &str,
    params: &ProbeParams,
    native_client: Option<&PingClient>,
    identifier: PingIdentifier,
) -> anyhow::Result<f64> {
    match params.ping_mode.as_str() {
        "os" => do_ping_system(addr, params).await,
        _ => do_ping_native(addr, params, native_client, identifier).await,
    }
}

/// Native ICMP implementation using surge-ping library.
///
/// Uses a well-tested async ICMP library instead of hand-rolled libc raw sockets,
/// which avoids Linux-specific issues (IP header stripping, identifier override, etc.)
/// and works reliably across macOS and Linux.
async fn do_ping_native(
    addr: &str,
    params: &ProbeParams,
    provided: Option<&PingClient>,
    identifier: PingIdentifier,
) -> anyhow::Result<f64> {
    let ip: IpAddr = addr
        .parse()
        .map_err(|_| anyhow::anyhow!("Invalid IP: {}", addr))?;
    let timeout = Duration::from_millis(params.timeout_ms);
    let seq = fastrand::u16(..);

    // Reuse the persistent client created once by the caller; only fall back to a
    // freshly created one when none was provided (direct callers / tests).
    let owned: Option<PingClient> = if provided.is_none() {
        Some(
            if ip.is_ipv4() {
                PingClient::new(&Config::default())
            } else {
                PingClient::new(&Config::builder().kind(ICMP::V6).build())
            }
            .map_err(|e| {
                anyhow::anyhow!(
                    "surge-ping client init failed: {} (hint: requires root or CAP_NET_RAW)",
                    e
                )
            })?,
        )
    } else {
        None
    };
    let client: &PingClient = match provided {
        Some(c) => c,
        None => owned
            .as_ref()
            .expect("owned client created when provided is None"),
    };

    let mut pinger = client.pinger(ip, identifier).await;
    pinger.timeout(timeout);

    let (_packet, rtt) = pinger
        .ping(PingSequence(seq), &[])
        .await
        .map_err(|e| anyhow::anyhow!("ICMP ping failed: {}", e))?;

    Ok(rtt.as_secs_f64() * 1000.0)
}

/// System ping command implementation.
/// Parses ping output to extract actual RTT instead of measuring wall-clock time.
///
/// Uses `tokio::process::Command` with `kill_on_drop` instead of
/// `spawn_blocking(std::process::Command::output)`: with the blocking
/// approach, a timeout merely abandoned the future while the ping subprocess
/// kept running in the background (process leak); here the child is actually
/// killed when the timeout fires.
async fn do_ping_system(addr: &str, params: &ProbeParams) -> anyhow::Result<f64> {
    // addr is already resolved to the correct address family by resolve_host()
    // On macOS, ping doesn't support -4/-6 flags; use ping6 for IPv6 addresses
    // Note: macOS ping6 doesn't support -W flag
    let is_ipv6 = addr.contains(':');
    let ping_cmd = if is_ipv6 { "ping6" } else { "ping" };

    let mut cmd = tokio::process::Command::new(ping_cmd);
    cmd.arg("-c").arg("1");
    if !is_ipv6 {
        // macOS: -W is in milliseconds; Linux: -W is in seconds
        #[cfg(target_os = "linux")]
        let w_val = (params.timeout_ms / 1000).max(1).to_string();
        #[cfg(not(target_os = "linux"))]
        let w_val = params.timeout_ms.to_string();
        cmd.arg("-W").arg(w_val);
    }
    cmd.arg(addr);
    cmd.kill_on_drop(true);

    // Honor the caller's per-probe timeout (plus a grace period for process
    // startup and output collection) instead of a hard-coded 4s cap that
    // silently ignored timeout parameters > 4s.
    let hard_cap = Duration::from_millis(params.timeout_ms.saturating_add(1500));
    let output = tokio::time::timeout(hard_cap, cmd.output())
        .await
        .map_err(|_| {
            anyhow::anyhow!(
                "ping subprocess timed out after {}ms for {}",
                hard_cap.as_millis(),
                addr
            )
        })??;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("ping failed: {}", stderr.trim())
    }

    // Parse RTT from ping output
    // macOS format: "64 bytes from 8.8.8.8: icmp_seq=0 ttl=116 time=29.173 ms"
    // Linux format: "64 bytes from 8.8.8.8: icmp_seq=1 ttl=116 time=29.2 ms"
    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_ping_rtt(&stdout)
}

/// Parse RTT from ping output
fn parse_ping_rtt(output: &str) -> anyhow::Result<f64> {
    for line in output.lines() {
        if let Some(rtt) = extract_rtt_from_line(line) {
            return Ok(rtt);
        }
    }
    anyhow::bail!("Failed to parse RTT from ping output")
}

/// Extract RTT value from a single ping output line
fn extract_rtt_from_line(line: &str) -> Option<f64> {
    // Look for "time=" followed by a number
    let time_pos = line.find("time=")?;
    let after_time = &line[time_pos + 5..];

    // Find the end of the number (space or "ms")
    let end = after_time
        .find(|c: char| c.is_whitespace() || c == 'm')
        .unwrap_or(after_time.len());
    let time_str = &after_time[..end];

    time_str.parse::<f64>().ok()
}
