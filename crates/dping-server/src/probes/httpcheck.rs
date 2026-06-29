use super::{ProbeParams, ProbeResult};
use dping::proto::{HttpcheckContent, ProbeContent};
use std::time::Duration;

/// Maximum body bytes to read (configurable constant)
const HTTPCHECK_BODY_MAX_BYTES: usize = 128;

pub async fn probe(params: &ProbeParams) -> anyhow::Result<ProbeResult> {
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

    // Resolve host using DNS (target is already parsed to pure hostname)
    let dns_result = super::resolve_host_with_dns(
        &params.target,
        params.dns.as_deref(),
        params.inet.as_deref(),
    ).await?;

    let target_ip = dns_result.resolve_ips.first()
        .ok_or_else(|| anyhow::anyhow!("No IP resolved for '{}'", params.target))?
        .clone();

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
        let parsed_url = url::Url::parse(&target_url)?;
        let port = parsed_url.port_or_known_default().unwrap_or(443);
        for ip_str in &dns_result.resolve_ips {
            if let Ok(ip) = ip_str.parse::<std::net::IpAddr>() {
                let socket_addr = std::net::SocketAddr::new(ip, port);
                builder = builder.resolve(&params.target, socket_addr);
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

    let mut request = client.get(&request_url);
    if let Some(ref host_val) = host_header {
        request = request.header("host", host_val.as_str());
    }

    let response = request.send().await?;

    let status = response.status().as_u16();

    let headers: String = response
        .headers()
        .iter()
        .map(|(k, v)| format!("{}: {}", k, v.to_str().unwrap_or("")))
        .collect::<Vec<_>>()
        .join("\n");

    let body_bytes = response.bytes().await?;
    let body = String::from_utf8_lossy(&body_bytes[..body_bytes.len().min(HTTPCHECK_BODY_MAX_BYTES)])
        .to_string();

    Ok(ProbeResult {
        content: Some(ProbeContent::Httpcheck(HttpcheckContent {
            status,
            headers,
            body,
        })),
        dns_server: dns_result.dns_server,
        resolve_ip: dns_result.resolve_ips.join(" "),
        target_ip,
        ping_mode: None,
        tcping_mode: None,
    })
}
