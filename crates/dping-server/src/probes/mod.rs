pub mod ping;
pub mod tcping;
pub mod httping;
pub mod httpcheck;
pub mod dns;
pub mod mtr;
pub mod sslinfo;
pub mod httpload;

use dping::proto::ProbeContent;
use hickory_resolver::config::{NameServerConfig, ResolverConfig};
use hickory_resolver::net::runtime::TokioRuntimeProvider;
use hickory_resolver::proto::rr::{RData, RecordType};
use hickory_resolver::TokioResolver;

/// Probe result with metadata separated from content.
/// `content` is `None` when the probe failed (used for error responses).
#[derive(Debug, Clone)]
pub struct ProbeResult {
    pub content: Option<ProbeContent>,
    pub dns_server: String,
    pub resolve_ip: String,
    pub target_ip: String,
    pub ping_mode: Option<String>,
    pub tcping_mode: Option<String>,
}

/// Build an empty error result (no content) for failed probes
pub fn empty_error_result() -> ProbeResult {
    ProbeResult {
        content: None,
        dns_server: String::new(),
        resolve_ip: String::new(),
        target_ip: String::new(),
        ping_mode: None,
        tcping_mode: None,
    }
}

/// Get user agent string from preset name
pub(crate) fn get_ua(preset: &str) -> String {
    match preset.to_lowercase().as_str() {
        "chrome" => "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36".into(),
        "safari" => "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Safari/605.1.15".into(),
        "ie" => "Mozilla/5.0 (Windows NT 10.0; Trident/7.0; rv:11.0) like Gecko".into(),
        _ => "dping/2026.06.22".into(),
    }
}

/// Parameters passed from the HTTP query string
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct ProbeParams {
    pub probe_type: String,
    pub target: String,          // 解析后的纯主机名/IP
    pub target_raw: String,      // 原始 target 字符串（可能是完整 URL）
    pub port: u16,
    pub count: u32,
    pub interval_ms: u64,
    pub timeout_ms: u64,
    pub inet: Option<String>,
    pub tcping_mode: String,  // "syn" or "full", default "full"
    pub localdns: bool,
    pub http_method: String,
    pub http_domain: Option<String>,
    pub http_path: String,
    pub ua: String,
    pub ssl: bool,
    pub qtype: String,
    pub dns: Option<String>,
    pub ping_mode: String,  // "os" or "native", default "native"
    pub load_type: String,  // "download" or "upload", default "download" (httpload)
    pub coroutine: u32,     // concurrent connections for httpload, default 5
}

impl Default for ProbeParams {
    fn default() -> Self {
        Self {
            probe_type: "ping".into(),
            target: String::new(),
            target_raw: String::new(),
            port: 80,
            count: 10,
            interval_ms: 500,
            timeout_ms: 1000,
            inet: None,
            tcping_mode: "full".into(),
            localdns: false,
            http_method: "GET".into(),
            http_domain: None,
            http_path: "/".into(),
            ua: "chrome".into(),
            ssl: false,
            qtype: "A".into(),
            dns: None,
            ping_mode: "native".into(),
            load_type: "download".into(),
            coroutine: 5,
        }
    }
}

/// Dispatch to the correct probe handler
pub async fn execute_probe(params: &ProbeParams) -> anyhow::Result<ProbeResult> {
    match params.probe_type.as_str() {
        "ping" => ping::probe(params).await,
        // "icmp" is an alias for "ping" with forced native mode
        "icmp" => {
            let mut icmp_params = params.clone();
            icmp_params.probe_type = "ping".into();
            icmp_params.ping_mode = "native".into();
            ping::probe(&icmp_params).await
        },
        "tcping" => tcping::probe(params).await,
        "httping" => httping::probe(params).await,
        "httpcheck" => httpcheck::probe(params).await,
        "dns" => dns::probe(params).await,
        "mtr" => mtr::probe(params).await,
        "sslinfo" => sslinfo::probe(params).await,
        "httpload" => httpload::probe(params).await,
        _ => anyhow::bail!("Unknown probe type: {}", params.probe_type),
    }
}

/// DNS resolution result
#[derive(Debug, Clone)]
pub struct DnsResolveResult {
    pub dns_server: String,
    pub resolve_ips: Vec<String>,
}

/// Resolve host using custom DNS server or system DNS
/// Returns DnsResolveResult with DNS server info and resolved IPs
pub async fn resolve_host_with_dns(
    host: &str,
    dns_server: Option<&str>,
    inet: Option<&str>,
) -> anyhow::Result<DnsResolveResult> {
    // Short-circuit IP literals: skip the system resolver (and its search-domain
    // appending) so probes targeting an explicit IP are deterministic and never
    // leak the query to DNS (e.g. "127.0.0.1" must not resolve via search domains).
    if let Ok(ip) = host.parse::<std::net::IpAddr>() {
        return Ok(DnsResolveResult {
            dns_server: "literal".to_string(),
            resolve_ips: vec![ip.to_string()],
        });
    }

    if let Some(dns) = dns_server {
        // Use custom DNS server
        let ip: std::net::IpAddr = dns.parse()
            .map_err(|e| anyhow::anyhow!("Invalid DNS server IP '{}': {}", dns, e))?;
        let config = ResolverConfig::from_parts(None, vec![], vec![NameServerConfig::udp_and_tcp(ip)]);
        let resolver = TokioResolver::builder_with_config(config, TokioRuntimeProvider::default()).build()?;
        
        // Determine query type based on inet parameter
        let qtype = match inet {
            Some("ipv6") => RecordType::AAAA,
            _ => RecordType::A,
        };
        
        let lookup = resolver.lookup(host, qtype).await?;
        
        let mut ips = Vec::new();
        for record in lookup.answers() {
            match &record.data {
                RData::A(a) => {
                    ips.push(a.0.to_string());
                }
                RData::AAAA(aaaa) => {
                    ips.push(aaaa.0.to_string());
                }
                _ => {}
            }
        }
        
        if ips.is_empty() {
            return Err(anyhow::anyhow!("DNS resolution returned no results for '{}'", host));
        }
        
        Ok(DnsResolveResult {
            dns_server: dns.to_string(),
            resolve_ips: ips,
        })
    } else {
        // Use system DNS
        let addr_str = format!("{}:0", host);
        let addrs: Vec<_> = tokio::net::lookup_host(&addr_str).await?.collect();
        
        let ips: Vec<String> = match inet {
            Some("ipv4") | Some("v4") => addrs
                .iter()
                .filter(|a| a.is_ipv4())
                .map(|a| a.ip().to_string())
                .collect(),
            Some("ipv6") | Some("v6") => addrs
                .iter()
                .filter(|a| a.is_ipv6())
                .map(|a| a.ip().to_string())
                .collect(),
            _ => addrs.iter().map(|a| a.ip().to_string()).collect(),
        };
        
        if ips.is_empty() {
            return Err(anyhow::anyhow!("Failed to resolve host: {}", host));
        }
        
        Ok(DnsResolveResult {
            dns_server: "system".to_string(),
            resolve_ips: ips,
        })
    }
}
