use super::{ProbeParams, ProbeResult};
use dping::proto::{PingContent, ProbeContent};
use dping::stats::calculate_ping_stats;
use std::time::{Duration, Instant};
use tokio::time::timeout;

pub async fn probe(params: &ProbeParams) -> anyhow::Result<ProbeResult> {
    // Extract host from target for DNS resolution
    let host = if params.target.contains("://") {
        let parsed = url::Url::parse(&params.target)?;
        parsed.host_str().unwrap_or("").to_string()
    } else {
        params.target.clone()
    };

    // Resolve host using DNS
    let dns_result = super::resolve_host_with_dns(
        &host,
        params.dns.as_deref(),
        params.inet.as_deref(),
    ).await?;
    
    let target_ip = dns_result.resolve_ips.first()
        .ok_or_else(|| anyhow::anyhow!("No IP resolved for '{}'", host))?
        .clone();

    // Build URL using original domain (not IP) for proper TLS SNI
    let (target_url, resolve_domain, resolve_port) = if params.target.contains("://") {
        // Full URL provided - use as-is
        let parsed = url::Url::parse(&params.target)?;
        let original_host = parsed.host_str().unwrap_or("").to_string();
        let port = parsed.port_or_known_default().unwrap_or(80);
        (params.target.clone(), original_host, port)
    } else {
        // Hostname provided, build URL with original domain
        let scheme = if params.ssl { "https" } else { "http" };
        let domain = params.http_domain.as_deref().unwrap_or(&params.target);
        let port_str = if (params.ssl && params.port == 443) || (!params.ssl && params.port == 80) {
            String::new()
        } else {
            format!(":{}", params.port)
        };
        let url = format!("{}://{}{}{}", scheme, domain, port_str, params.http_path);
        (url, domain.to_string(), params.port)
    };

    let mut builder = reqwest::Client::builder()
        .timeout(Duration::from_millis(params.timeout_ms))
        .user_agent(super::get_ua(&params.ua));

    // Apply inet filter: bind to specific IP family
    match params.inet.as_deref() {
        Some("ipv4") => {
            builder = builder.local_address("0.0.0.0".parse::<std::net::IpAddr>().unwrap());
        }
        Some("ipv6") => {
            builder = builder.local_address("::".parse::<std::net::IpAddr>().unwrap());
        }
        _ => {} // auto: no restriction
    }

    // Resolve domain to IP for proper TLS SNI
    // Use resolve() to map ALL resolved IPs to domain
    for ip_str in &dns_result.resolve_ips {
        if let Ok(ip) = ip_str.parse::<std::net::IpAddr>() {
            let socket_addr = std::net::SocketAddr::new(ip, resolve_port);
            builder = builder.resolve(&resolve_domain, socket_addr);
        }
    }

    let client = builder.build()?;

    let mut results: Vec<Option<f64>> = Vec::with_capacity(params.count as usize);

    for i in 0..params.count {
        let url_clone = target_url.clone();
        let client_clone = client.clone();
        let method_str = params.http_method.clone();

        let result = timeout(
            Duration::from_millis(params.timeout_ms),
            async move {
                let start = Instant::now();
                let method = reqwest::Method::from_bytes(method_str.as_bytes())?;
                let request = client_clone
                    .request(method, &url_clone);

                // send() completes when response headers are received (TTFB)
                let response = request.send().await?;
                let ttfb = start.elapsed().as_secs_f64() * 1000.0;

                // Consume the response body to complete the request
                let _ = response.bytes().await;

                Ok::<f64, anyhow::Error>(ttfb)
            },
        )
        .await;

        match result {
            Ok(Ok(ms)) => {
                tracing::debug!("httping {} seq={}: {}ms", target_url, i, ms);
                results.push(Some(ms));
            }
            Ok(Err(e)) => {
                tracing::debug!("httping {} seq={}: error: {}", target_url, i, e);
                results.push(None);
            }
            Err(_) => {
                tracing::debug!("httping {} seq={}: timeout", target_url, i);
                results.push(None);
            }
        }

        if i < params.count - 1 {
            tokio::time::sleep(Duration::from_millis(params.interval_ms)).await;
        }
    }

    let stats = calculate_ping_stats(&results, params.count as usize);

    Ok(ProbeResult {
        content: ProbeContent::Ping(PingContent {
            avg: stats.avg,
            min: stats.min,
            max: stats.max,
            p50: stats.p50,
            p95: stats.p95,
            p99: stats.p99,
            stddev: stats.stddev,
            jitter: stats.jitter,
            loss: stats.loss,
        }),
        dns_server: dns_result.dns_server,
        resolve_ip: dns_result.resolve_ips.join(" "),
        target_ip: target_ip,
        ping_mode: None,
        tcping_mode: None,
    })
}


