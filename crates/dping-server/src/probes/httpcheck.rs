use super::{ProbeParams, ProbeResult};
use dping::proto::{HttpcheckContent, ProbeContent};
use std::time::Duration;

/// Maximum body bytes to read (configurable constant)
const HTTPCHECK_BODY_MAX_BYTES: usize = 128;

pub async fn probe(params: &ProbeParams) -> anyhow::Result<ProbeResult> {
    // Target can be a full URL or just a hostname
    let url = if params.target.contains("://") {
        params.target.clone()
    } else {
        format!("http://{}", params.target)
    };

    // Parse URL to extract host
    let parsed_url = url::Url::parse(&url)?;
    let host = parsed_url.host_str().unwrap_or_default().to_string();

    // Resolve host using DNS
    let dns_result = super::resolve_host_with_dns(
        &host,
        params.dns.as_deref(),
        params.inet.as_deref(),
    ).await?;
    
    let target_ip = dns_result.resolve_ips.first()
        .ok_or_else(|| anyhow::anyhow!("No IP resolved for '{}'", host))?
        .clone();

    // Build URL with resolved IP
    let request_url = url.replace(&host, &target_ip);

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

    let client = builder.build()?;

    // Build request with custom Host header
    let mut request = client.get(&request_url);
    request = request.header("Host", &host);

    let response = request.send().await?;

    let status = response.status().as_u16();
    let server_ip = response
        .remote_addr()
        .map(|a| a.ip().to_string())
        .unwrap_or_default();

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
        content: ProbeContent::Httpcheck(HttpcheckContent {
            status,
            server_ip,
            headers,
            body,
        }),
        dns_server: dns_result.dns_server,
        resolve_ip: dns_result.resolve_ips.join(" "),
        target_ip,
        ping_mode: None,
        tcping_mode: None,
    })
}


