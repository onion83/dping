pub mod ping;
pub mod tcping;
pub mod httping;
pub mod httpcheck;
pub mod dns;
pub mod mtr;
pub mod sslinfo;
pub mod icmp;

use dping::proto::ProbeContent;

/// Get user agent string from preset name
pub(crate) fn get_ua(preset: &str) -> String {
    match preset.to_lowercase().as_str() {
        "chrome" => "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36".into(),
        "safari" => "Mozilla/5.0 (Macintosh; Intel Mac OS X 14_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Safari/605.1.15".into(),
        "ie" => "Mozilla/5.0 (Windows NT 10.0; Trident/7.0; rv:11.0) like Gecko".into(),
        _ => "dping/2026.06.22".into(),
    }
}

/// TCP connection mode for tcping
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TcpMode {
    Full,  // Full TCP handshake (default)
    Syn,   // Half-open SYN scan
}

impl TcpMode {
    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "syn" => TcpMode::Syn,
            _ => TcpMode::Full,
        }
    }
}

/// Parameters passed from the HTTP query string
#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct ProbeParams {
    pub probe_type: String,
    pub target: String,
    pub port: u16,
    pub count: u32,
    pub interval_ms: u64,
    pub timeout_ms: u64,
    pub inet: Option<String>,
    pub mode: TcpMode,
    pub localdns: bool,
    pub http_method: String,
    pub http_domain: Option<String>,
    pub http_path: String,
    pub ua: String,
    pub ssl: bool,
    pub qtype: String,
    pub dns: Option<String>,
}

impl Default for ProbeParams {
    fn default() -> Self {
        Self {
            probe_type: "ping".into(),
            target: String::new(),
            port: 80,
            count: 10,
            interval_ms: 500,
            timeout_ms: 1000,
            inet: None,
            mode: TcpMode::Full,
            localdns: false,
            http_method: "GET".into(),
            http_domain: None,
            http_path: "/".into(),
            ua: "chrome".into(),
            ssl: false,
            qtype: "A".into(),
            dns: None,
        }
    }
}

/// Dispatch to the correct probe handler
pub async fn execute_probe(params: &ProbeParams) -> anyhow::Result<ProbeContent> {
    match params.probe_type.as_str() {
        "ping" => ping::probe(params).await,
        "icmp" => icmp::probe(params).await.map_err(|e| anyhow::anyhow!(e)),
        "tcping" => tcping::probe(params).await,
        "httping" => httping::probe(params).await,
        "httpcheck" => httpcheck::probe(params).await,
        "dns" => dns::probe(params).await,
        "mtr" => mtr::probe(params).await,
        "sslinfo" => sslinfo::probe(params).await,
        _ => anyhow::bail!("Unknown probe type: {}", params.probe_type),
    }
}
