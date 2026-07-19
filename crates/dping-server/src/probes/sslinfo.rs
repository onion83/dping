use super::{ProbeParams, ProbeResult};
use dping::proto::{ProbeContent, SslinfoContent};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use x509_parser::extensions::GeneralName;
use x509_parser::parse_x509_certificate;

pub async fn probe(params: &ProbeParams) -> anyhow::Result<ProbeResult> {
    let domain = &params.target;
    let port = if params.port == 80 { 443 } else { params.port };

    // Resolve host using DNS
    let dns_result =
        super::resolve_host_with_dns(domain, params.dns.as_deref(), params.inet.as_deref()).await?;

    let ips = dns_result.resolve_ips.clone();
    let target_ip = ips
        .first()
        .ok_or_else(|| anyhow::anyhow!("No IP resolved for '{}'", domain))?
        .clone();

    tracing::debug!("sslinfo: resolved {} -> {:?}", domain, ips);
    let resolve_ip = ips.join(" ");

    // Try each IP until one works
    let cert_info = if !ips.is_empty() {
        tracing::debug!("sslinfo: resolved {} -> {:?}", domain, ips);
        let mut last_err = None;
        let mut result = None;
        for ip in &ips {
            tracing::debug!("sslinfo: trying {}:{}", ip, port);
            match get_ssl_cert_info(ip, domain, port, params.timeout_ms).await {
                Ok(info) => {
                    result = Some(info);
                    break;
                }
                Err(e) => {
                    tracing::debug!("sslinfo: failed for {}: {}", ip, e);
                    last_err = Some(e);
                }
            }
        }
        match result {
            Some(info) => info,
            None => return Err(last_err.unwrap_or_else(|| anyhow::anyhow!("No IPs resolved"))),
        }
    } else {
        SslCertInfo {
            issuer: "N/A".into(),
            domains: String::new(),
            valid_from: String::new(),
            valid_to: String::new(),
            valid_days: 0,
        }
    };

    Ok(ProbeResult {
        content: Some(ProbeContent::Sslinfo(SslinfoContent {
            issuer: cert_info.issuer,
            domains: cert_info.domains,
            valid_from: cert_info.valid_from,
            valid_to: cert_info.valid_to,
            valid_days: cert_info.valid_days,
        })),
        dns_server: dns_result.dns_server,
        resolve_ip,
        target_ip,
        ping_mode: None,
        tcping_mode: None,
    })
}

struct SslCertInfo {
    issuer: String,
    domains: String,
    valid_from: String,
    valid_to: String,
    valid_days: i64,
}

async fn get_ssl_cert_info(
    ip: &str,
    domain: &str,
    port: u16,
    timeout_ms: u64,
) -> anyhow::Result<SslCertInfo> {
    let addr = dping::endpoint::format_socket_addr(ip, port);

    // Build root cert store
    let mut root_store = rustls::RootCertStore::empty();
    let native_certs = rustls_native_certs::load_native_certs();
    let certs: Vec<rustls::pki_types::CertificateDer> = native_certs.certs.into_iter().collect();
    if certs.is_empty() {
        tracing::warn!("No native root certificates found");
    }
    for cert in certs {
        root_store.add(cert).ok();
    }

    let config = rustls::ClientConfig::builder()
        .with_root_certificates(root_store)
        .with_no_client_auth();

    let server_name = rustls::pki_types::ServerName::try_from(domain.to_string())
        .map_err(|_| anyhow::anyhow!("Invalid domain: {}", domain))?;

    let connector = tokio_rustls::TlsConnector::from(Arc::new(config));

    // TCP connect (bounded by timeout_ms to avoid an indefinite hang)
    let tcp = tokio::time::timeout(Duration::from_millis(timeout_ms), TcpStream::connect(&addr))
        .await
        .map_err(|_| anyhow::anyhow!("SSL connection to {}:{} timed out", ip, port))?
        .map_err(|e| anyhow::anyhow!("SSL connect to {}:{} failed: {}", ip, port, e))?;
    tcp.set_nodelay(true)?;

    // TLS connect (full handshake completes here)
    let mut tls = connector.connect(server_name, tcp).await?;

    // Send minimal HTTP request to ensure data flows
    let http_req = format!(
        "GET / HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\r\n",
        domain
    );
    tls.write_all(http_req.as_bytes()).await?;

    // Read at least 1 byte to confirm server responded
    let mut buf = [0u8; 1];
    let _ = tls.read(&mut buf).await;

    // Get peer certificates
    let (_, session) = tls.get_ref();
    let certs = session.peer_certificates();
    let first_cert = certs
        .and_then(|c| c.first())
        .ok_or_else(|| anyhow::anyhow!("No peer certificate"))?;

    let (issuer, domains, valid_from, valid_to, valid_days) = parse_x509_cert(first_cert)?;

    Ok(SslCertInfo {
        issuer,
        domains,
        valid_from,
        valid_to,
        valid_days,
    })
}

fn parse_x509_cert(
    cert: &rustls::pki_types::CertificateDer,
) -> anyhow::Result<(String, String, String, String, i64)> {
    let der = cert.as_ref();
    let (_, parsed) = parse_x509_certificate(der)
        .map_err(|e| anyhow::anyhow!("Failed to parse X.509 certificate: {}", e))?;

    // Extract issuer CN
    let issuer: String = parsed
        .issuer()
        .iter_common_name()
        .next()
        .and_then(|cn| cn.as_str().ok().map(|s| s.to_string()))
        .unwrap_or_else(|| parsed.issuer().to_string());

    // Extract SAN domains
    let mut domains: Vec<String> = Vec::new();
    if let Ok(Some(san_ext)) = parsed.subject_alternative_name() {
        for name in &san_ext.value.general_names {
            if let GeneralName::DNSName(dns) = name {
                let dns_string = dns.to_string();
                if !domains.contains(&dns_string) {
                    domains.push(dns_string);
                }
            }
        }
    }
    if domains.is_empty() {
        if let Some(cn) = parsed.subject().iter_common_name().next() {
            if let Ok(s) = cn.as_str() {
                domains.push(s.to_string());
            }
        }
    }
    let domains_str = domains.join(" ");

    // Extract validity period
    let validity = parsed.validity();
    let valid_from = format_datetime(validity.not_before.timestamp());
    let valid_to = format_datetime(validity.not_after.timestamp());

    let now = chrono::Utc::now().timestamp();
    let valid_days = ((validity.not_after.timestamp() - now) / 86400).max(0);

    Ok((issuer, domains_str, valid_from, valid_to, valid_days))
}

fn format_datetime(ts: i64) -> String {
    use chrono::TimeZone;
    chrono::Utc
        .timestamp_opt(ts, 0)
        .single()
        .map(|dt| dt.format("%Y-%m-%d %H:%M:%S").to_string())
        .unwrap_or_default()
}
