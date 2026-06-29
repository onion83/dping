use super::{ProbeParams, ProbeResult};
use dping::proto::{PingContent, ProbeContent};
use dping::stats::calculate_ping_stats;
use std::time::{Duration, Instant};
use tokio::time::timeout;

pub async fn probe(params: &ProbeParams) -> anyhow::Result<ProbeResult> {
    // Resolve host using DNS (target is already parsed to pure hostname)
    let dns_result = super::resolve_host_with_dns(
        &params.target,
        params.dns.as_deref(),
        params.inet.as_deref(),
    ).await?;
    
    let target_ip = dns_result.resolve_ips.first()
        .ok_or_else(|| anyhow::anyhow!("No IP resolved for '{}'", params.target))?
        .clone();

    // Build URL: use target_raw if it's a full URL, otherwise construct from params
    let (target_url, is_https) = if params.target_raw.contains("://") {
        // Original target was a full URL, use it directly
        let parsed = url::Url::parse(&params.target_raw)?;
        (params.target_raw.clone(), parsed.scheme() == "https")
    } else {
        // Construct URL from parsed params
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

    if is_https {
        // HTTPS: use builder.resolve() to preserve domain for TLS SNI
        let parsed = url::Url::parse(&target_url)?;
        let domain = parsed.host_str().unwrap_or_default().to_string();
        let port = parsed.port_or_known_default().unwrap_or(443);
        for ip_str in &dns_result.resolve_ips {
            if let Ok(ip) = ip_str.parse::<std::net::IpAddr>() {
                let socket_addr = std::net::SocketAddr::new(ip, port);
                builder = builder.resolve(&domain, socket_addr);
            }
        }
    }
    // HTTP: no resolve() needed — we'll replace host with IP in the request URL

    let client = builder.build()?;

    // For HTTP: replace host with IP and set Host header
    let (request_url, host_header) = if is_https {
        (target_url.clone(), None)
    } else {
        let parsed = url::Url::parse(&target_url)?;
        let original_host = parsed.host_str().unwrap_or_default().to_string();
        let port = parsed.port_or_known_default().unwrap_or(80);
        let scheme = parsed.scheme();
        let path = parsed.path();
        let query = parsed.query().map(|q| format!("?{}", q)).unwrap_or_default();
        // IPv6 addresses need brackets in URLs
        let host_str = if target_ip.contains(':') {
            format!("[{}]", target_ip)
        } else {
            target_ip.clone()
        };
        let port_str = if port == 80 || port == 443 {
            String::new()
        } else {
            format!(":{}", port)
        };
        let url = format!("{}://{}{}{}{}", scheme, host_str, port_str, path, query);
        (url, Some(original_host))
    };

    let mut results: Vec<Option<f64>> = Vec::with_capacity(params.count as usize);

    for i in 0..params.count {
        let url_clone = request_url.clone();
        let client_clone = client.clone();
        let method_str = params.http_method.clone();
        let host_hdr = host_header.clone();

        let result = timeout(
            Duration::from_millis(params.timeout_ms),
            async move {
                let start = Instant::now();
                let method = reqwest::Method::from_bytes(method_str.as_bytes())?;
                let mut request = client_clone
                    .request(method, &url_clone);

                // Set Host header for HTTP (IP-based URL needs original domain)
                if let Some(ref host_val) = host_hdr {
                    request = request.header("host", host_val.as_str());
                }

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
                tracing::debug!("httping {} seq={}: error: {:#}", target_url, i, e);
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
        target_ip: target_ip,
        ping_mode: None,
        tcping_mode: None,
    })
}
