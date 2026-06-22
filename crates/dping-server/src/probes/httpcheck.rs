use super::ProbeParams;
use dping::proto::{HttpcheckContent, ProbeContent};
use std::time::Duration;

/// Maximum body bytes to read (configurable constant)
const HTTPCHECK_BODY_MAX_BYTES: usize = 128;

pub async fn probe(params: &ProbeParams) -> anyhow::Result<ProbeContent> {
    let url = params.url.as_deref().unwrap_or(&params.host);

    let mut builder = reqwest::Client::builder()
        .timeout(Duration::from_millis(params.timeout_ms))
        .user_agent(get_ua(&params.http_ua));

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

fn get_ua(preset: &str) -> String {
    match preset.to_lowercase().as_str() {
        "chrome" => "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36".into(),
        "safari" => "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Safari/605.1.15".into(),
        "ie" => "Mozilla/5.0 (Windows NT 10.0; Trident/7.0; rv:11.0) like Gecko".into(),
        _ => "dping/2026.06.22".into(),
    }
}
