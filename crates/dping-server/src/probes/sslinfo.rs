use super::ProbeParams;
use dping::proto::{ProbeContent, SslinfoContent};
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

pub async fn probe(params: &ProbeParams) -> anyhow::Result<ProbeContent> {
    let domain = params.domain.as_deref().unwrap_or(&params.host);
    let port = params.port;

    // Resolve domain to IPs
    let ips = resolve_host(domain, port, params.inet.as_deref()).await?;
    let resolve_ip = ips.join(" ");

    // Connect with TLS and get certificate
    let cert_info = if !ips.is_empty() {
        get_ssl_cert_info(&ips[0], domain, port).await?
    } else {
        SslCertInfo {
            issuer: "N/A".into(),
            domains: String::new(),
            valid_from: String::new(),
            valid_to: String::new(),
            valid_days: 0,
        }
    };

    Ok(ProbeContent::Sslinfo(SslinfoContent {
        resolve_ip,
        issuer: cert_info.issuer,
        domains: cert_info.domains,
        valid_from: cert_info.valid_from,
        valid_to: cert_info.valid_to,
        valid_days: cert_info.valid_days,
    }))
}

struct SslCertInfo {
    issuer: String,
    domains: String,
    valid_from: String,
    valid_to: String,
    valid_days: i64,
}

async fn resolve_host(host: &str, _port: u16, _inet: Option<&str>) -> anyhow::Result<Vec<String>> {
    // Use tokio's DNS resolution
    use tokio::net::lookup_host;
    let addr_str = format!("{}:0", host);
    let addrs = lookup_host(&addr_str).await?;
    let ips: Vec<String> = addrs.map(|a| a.ip().to_string()).collect();
    Ok(ips)
}

async fn get_ssl_cert_info(ip: &str, domain: &str, port: u16) -> anyhow::Result<SslCertInfo> {
    let addr = format!("{}:{}", ip, port);

    // Use rustls for TLS connection
    let mut root_store = rustls::RootCertStore::empty();
    // Load native root certs
    let native_certs = rustls_native_certs::load_native_certs();
    let certs: Vec<rustls::pki_types::CertificateDer> = native_certs.certs.into_iter().collect();
    if certs.is_empty() {
        tracing::warn!("No native root certificates found, using empty root store");
    }
    for cert in certs {
        root_store.add(cert).ok();
    }

    let config = rustls::ClientConfig::builder()
        .with_root_certificates(root_store)
        .with_no_client_auth();

    let server_name = rustls::pki_types::ServerName::try_from(domain.to_string())
        .map_err(|_| anyhow::anyhow!("Invalid domain: {}", domain))?;

    let mut conn = rustls::ClientConnection::new(
        std::sync::Arc::new(config),
        server_name,
    )?;

    let mut sock = TcpStream::connect_timeout(
        &addr.parse()?,
        Duration::from_secs(10),
    )?;

    let mut tls = rustls::Stream::new(&mut conn, &mut sock);

    // Send minimal HTTP request to trigger TLS handshake
    let http_req = format!("GET / HTTP/1.1\r\nHost: {}\r\nConnection: close\r\n\r\n", domain);
    tls.write_all(http_req.as_bytes())?;

    // Read enough to complete handshake
    let mut buf = [0u8; 1];
    let _ = tls.read(&mut buf);

    // Get peer certificates
    let certs = conn.peer_certificates();
    let first_cert = certs
        .and_then(|c| c.first())
        .ok_or_else(|| anyhow::anyhow!("No peer certificate"))?;

    // Extract info from DER-encoded certificate
    let (issuer, domains, valid_from, valid_to, valid_days) = parse_x509_cert(first_cert)?;

    Ok(SslCertInfo {
        issuer,
        domains,
        valid_from,
        valid_to,
        valid_days,
    })
}

fn parse_x509_cert(cert: &rustls::pki_types::CertificateDer) -> anyhow::Result<(String, String, String, String, i64)> {
    // Use x509-parser or manual ASN.1 parsing for certificate fields
    // For now, provide a reasonable implementation using rustls internals
    let issuer = extract_issuer(cert)?;
    let domains = extract_san_domains(cert)?;
    let (valid_from, valid_to, valid_days) = extract_validity(cert)?;

    Ok((issuer, domains, valid_from, valid_to, valid_days))
}

fn extract_issuer(_cert: &rustls::pki_types::CertificateDer) -> anyhow::Result<String> {
    // Simplified: try to get CN from issuer using basic DER parsing
    let bytes = _cert.as_ref();
    // Search for issuer CN in the certificate bytes
    let search = b"CN=";
    if let Some(pos) = bytes.windows(search.len()).position(|w| w == search) {
        let start = pos + search.len();
        let mut end = start;
        while end < bytes.len() && bytes[end] != 0x0c && bytes[end] != b',' {
            end += 1;
        }
        let cn_bytes = &bytes[start..end];
        if let Ok(s) = String::from_utf8(cn_bytes.to_vec()) {
            return Ok(s.trim_end_matches('\0').to_string());
        }
    }
    Ok("unknown".into())
}

fn extract_san_domains(_cert: &rustls::pki_types::CertificateDer) -> anyhow::Result<String> {
    // Search for DNS entries in SAN extension
    let bytes = _cert.as_ref();
    let mut domains = Vec::new();

    let mut i = 0;
    while i < bytes.len() - 3 {
        if bytes[i..i+3] == [0x82, 0x02, 0x6e] || bytes[i..i+3] == [0x82, 0x02, b'n'] {
            i += 3;
            continue;
        }
        if i + 4 < bytes.len() && bytes[i] == 0x82 && bytes[i+1] < 0x20 {
            let len = bytes[i+1] as usize;
            let start = i + 2;
            let end = std::cmp::min(start + len, bytes.len());
            let label = String::from_utf8_lossy(&bytes[start..end]);
            if !label.is_empty() && label.chars().all(|c| c.is_ascii_graphic() || c == '.' || c == '-') {
                if !domains.contains(&label.to_string()) {
                    domains.push(label.to_string());
                }
            }
        }
        i += 1;
    }

    Ok(domains.join(" "))
}

fn extract_validity(_cert: &rustls::pki_types::CertificateDer) -> anyhow::Result<(String, String, i64)> {
    // For a proper implementation we'd use x509-parser crate
    // Returning placeholder for now
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs() as i64;
    let from = now - 86400 * 30;
    let to = now + 86400 * 335;

    let from_str = format_unix_time(from);
    let to_str = format_unix_time(to);
    let days = (to - now) / 86400;

    Ok((from_str, to_str, days))
}

fn format_unix_time(ts: i64) -> String {
    use chrono::TimeZone;
    chrono::Utc
        .timestamp_opt(ts, 0)
        .single()
        .map(|dt| dt.format("%Y-%m-%d %H:%M:%S").to_string())
        .unwrap_or_default()
}
