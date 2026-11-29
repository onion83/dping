use super::{ProbeParams, ProbeResult};
use dping::proto::{HttploadContent, ProbeContent};
use std::time::{Duration, Instant};

/// Sample window for per-second throughput calculation (1 second)
const SAMPLE_INTERVAL: Duration = Duration::from_secs(1);

pub async fn probe(params: &ProbeParams) -> anyhow::Result<ProbeResult> {
    // Build URL: use target_raw if it's a full URL, otherwise construct from params
    let (target_url, is_https) = if params.target_raw.contains("://") {
        let parsed = url::Url::parse(&params.target_raw)?;
        (params.target_raw.clone(), parsed.scheme() == "https")
    } else {
        let scheme = if params.ssl { "https" } else { "http" };
        let domain = params.http_domain.as_deref().unwrap_or(&params.target);
        let actual_port: u16 = if params.ssl && params.port == 80 {
            443
        } else {
            params.port
        };
        let default_port: u16 = if params.ssl { 443 } else { 80 };
        let port_str = if actual_port == default_port {
            String::new()
        } else {
            format!(":{}", actual_port)
        };
        let url = format!("{}://{}{}{}", scheme, domain, port_str, params.http_path);
        (url, params.ssl)
    };

    // Resolve host using DNS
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

    // Build reqwest client with inet filter and DNS resolve
    let mut builder = reqwest::Client::builder()
        .user_agent(super::get_ua(&params.ua))
        .timeout(Duration::from_millis(params.timeout_ms));

    match params.inet.as_deref() {
        Some("ipv4") => {
            builder =
                builder.local_address("0.0.0.0".parse::<std::net::IpAddr>().expect("valid IPv4"));
        }
        Some("ipv6") => {
            builder = builder.local_address("::".parse::<std::net::IpAddr>().expect("valid IPv6"));
        }
        _ => {}
    }

    if is_https {
        let parsed = url::Url::parse(&target_url)?;
        let domain = parsed.host_str().unwrap_or_default().to_string();
        let port = parsed.port_or_known_default().unwrap_or(443);
        for ip_str in &dns_result.resolve_ips {
            if let Ok(ip) = ip_str.parse::<std::net::IpAddr>() {
                builder = builder.resolve(&domain, std::net::SocketAddr::new(ip, port));
            }
        }
    }

    let client = builder.build()?;
    let coroutine = params.coroutine.max(1);

    // Run the load test
    let (total_bytes, duration_ms, per_second_mbps) = if params.load_type == "upload" {
        // Upload not implemented yet
        return Err(anyhow::anyhow!("Upload not yet implemented"));
    } else {
        run_download_test(&client, &target_url, coroutine, params.timeout_ms).await?
    };

    // Calculate statistics
    let avg_mbps = if duration_ms > 0 {
        (total_bytes as f64 * 8.0) / (duration_ms as f64 / 1000.0) / 1_000_000.0
    } else {
        0.0
    };

    let mut sorted_samples = per_second_mbps.clone();
    sorted_samples.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let p95_mbps = dping::stats::percentile(&sorted_samples, 95.0);
    let p99_mbps = dping::stats::percentile(&sorted_samples, 99.0);

    Ok(ProbeResult {
        content: Some(ProbeContent::Httpload(HttploadContent {
            load_type: params.load_type.clone(),
            coroutine,
            duration_ms,
            total_bytes,
            avg_mbps,
            p95_mbps,
            p99_mbps,
        })),
        dns_server: dns_result.dns_server,
        resolve_ip: dns_result.resolve_ips.join(" "),
        target_ip,
        ping_mode: None,
        tcping_mode: None,
    })
}

/// Run multi-coroutine download test.
/// Returns (total_bytes, duration_ms, per_second_throughput_mbps_samples)
async fn run_download_test(
    client: &reqwest::Client,
    url: &str,
    coroutine: u32,
    timeout_ms: u64,
) -> anyhow::Result<(u64, u64, Vec<f64>)> {
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    let start = Instant::now();

    // Spawn coroutine download tasks, each reports bytes downloaded per second
    let (tx, mut rx) = tokio::sync::mpsc::channel::<u64>(coroutine as usize * 4);

    for _ in 0..coroutine {
        let client = client.clone();
        let url = url.to_string();
        let tx = tx.clone();
        let worker_deadline = deadline;
        tokio::spawn(async move {
            download_worker(&client, &url, tx, worker_deadline).await;
        });
    }
    drop(tx); // close original sender so rx ends when all workers finish

    // Collect bytes per second until deadline or all workers done
    let mut total_bytes: u64 = 0;
    let mut per_second_bytes: u64 = 0;
    let mut per_second_samples: Vec<f64> = Vec::new();
    let mut last_sample = Instant::now();

    loop {
        let remaining = deadline.saturating_duration_since(Instant::now());
        if remaining.is_zero() {
            break;
        }

        tokio::select! {
            // Receive byte count from a worker
            Some(bytes) = rx.recv() => {
                per_second_bytes += bytes;
                total_bytes += bytes;
            }
            // Tick every 1 second to record throughput sample
            _ = tokio::time::sleep(SAMPLE_INTERVAL) => {
                let elapsed = last_sample.elapsed().as_secs_f64();
                if elapsed > 0.0 {
                    let mbps = (per_second_bytes as f64 * 8.0) / (elapsed * 1_000_000.0);
                    per_second_samples.push(mbps);
                }
                per_second_bytes = 0;
                last_sample = Instant::now();
            }
            // Deadline reached
            _ = tokio::time::sleep(remaining) => {
                break;
            }
        }
    }

    // Record final partial-second sample
    let elapsed = last_sample.elapsed().as_secs_f64();
    if elapsed > 0.1 && per_second_bytes > 0 {
        let mbps = (per_second_bytes as f64 * 8.0) / (elapsed * 1_000_000.0);
        per_second_samples.push(mbps);
    }

    let duration_ms = start.elapsed().as_millis() as u64;

    Ok((total_bytes, duration_ms, per_second_samples))
}

/// Single download worker: keeps downloading in a loop until the channel is
/// closed or `deadline` is reached. The deadline check ensures workers stop
/// hammering the target promptly when the test ends — without it a worker
/// could keep retrying slow requests for the full reqwest timeout (up to
/// 300 s) after the client already received its result.
async fn download_worker(
    client: &reqwest::Client,
    url: &str,
    tx: tokio::sync::mpsc::Sender<u64>,
    deadline: Instant,
) {
    let report_interval = Duration::from_millis(200);
    let mut last_report = Instant::now();
    let mut accumulated: u64 = 0;

    loop {
        if tx.is_closed() || Instant::now() >= deadline {
            break;
        }

        let resp = match client.get(url).send().await {
            Ok(r) => r,
            Err(_) => {
                // Brief pause before retry
                tokio::time::sleep(Duration::from_millis(500)).await;
                continue;
            }
        };

        let mut resp = resp;

        loop {
            if Instant::now() >= deadline {
                return;
            }
            match tokio::time::timeout(report_interval, resp.chunk()).await {
                Ok(Ok(Some(chunk))) => {
                    accumulated += chunk.len() as u64;
                    // Report periodically
                    if last_report.elapsed() >= report_interval {
                        if tx.send(accumulated).await.is_err() {
                            return; // channel closed, stop immediately
                        }
                        accumulated = 0;
                        last_report = Instant::now();
                    }
                }
                Ok(Ok(None)) => break, // EOF
                Ok(Err(_)) => break,   // Read error, try new connection
                Err(_) => {
                    // Timeout on read — report accumulated and check channel
                    if accumulated > 0 {
                        if tx.send(accumulated).await.is_err() {
                            return;
                        }
                        accumulated = 0;
                    }
                    last_report = Instant::now();
                }
            }
        }

        // Connection ended, flush remaining
        if accumulated > 0 {
            if tx.send(accumulated).await.is_err() {
                return;
            }
            accumulated = 0;
        }
    }
}
