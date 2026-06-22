use super::ProbeParams;
use dping::proto::{HttpcheckContent, ProbeContent};
use std::time::Duration;

/// Maximum body bytes to read (configurable constant)
const HTTPCHECK_BODY_MAX_BYTES: usize = 128;

pub async fn probe(params: &ProbeParams) -> anyhow::Result<ProbeContent> {
    // Target can be a full URL or just a hostname
    let url = if params.target.contains("://") {
        params.target.clone()
    } else {
        format!("http://{}", params.target)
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

    let client = builder.build()?;

    let response = client.get(url).send().await?;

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

    Ok(ProbeContent::Httpcheck(HttpcheckContent {
        status,
        server_ip,
        headers,
        body,
    }))
}


