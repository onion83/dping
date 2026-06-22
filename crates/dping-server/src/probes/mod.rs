pub mod ping;
pub mod tcping;
pub mod httping;
pub mod httpcheck;
pub mod dns;
pub mod mtr;
pub mod sslinfo;
pub mod icmp;
pub mod tcp_syn;

use dping::proto::ProbeContent;

/// Parameters passed from the HTTP query string
#[derive(Debug, Clone)]
pub struct ProbeParams {
    pub probe_type: String,
    pub host: String,
    pub port: u16,
    pub count: u32,
    pub interval_ms: u64,
    pub timeout_ms: u64,
    pub inet: Option<String>,
    pub tcp_syn: bool,
    pub localdns: bool,
    pub url: Option<String>,
    pub http_method: String,
    pub http_domain: Option<String>,
    pub http_path: String,
    pub http_ua: String,
    pub ssl: bool,
    pub qtype: String,
    pub dns_server: Option<String>,
    pub domain: Option<String>,
}

impl Default for ProbeParams {
    fn default() -> Self {
        Self {
            probe_type: "ping".into(),
            host: String::new(),
            port: 80,
            count: 10,
            interval_ms: 500,
            timeout_ms: 1000,
            inet: None,
            tcp_syn: false,
            localdns: false,
            url: None,
            http_method: "GET".into(),
            http_domain: None,
            http_path: "/".into(),
            http_ua: "chrome".into(),
            ssl: false,
            qtype: "A".into(),
            dns_server: None,
            domain: None,
        }
    }
}

/// Dispatch to the correct probe handler
pub async fn execute_probe(params: &ProbeParams) -> anyhow::Result<ProbeContent> {
    match params.probe_type.as_str() {
        "ping" => ping::probe(params).await,
        "icmp" => icmp::probe(params).await.map_err(|e| anyhow::anyhow!(e)),
        "tcp_syn" => tcp_syn::probe(params).await.map_err(|e| anyhow::anyhow!(e)),
        "tcping" => tcping::probe(params).await,
        "httping" => httping::probe(params).await,
        "httpcheck" => httpcheck::probe(params).await,
        "dns" => dns::probe(params).await,
        "mtr" => mtr::probe(params).await,
        "sslinfo" => sslinfo::probe(params).await,
        _ => anyhow::bail!("Unknown probe type: {}", params.probe_type),
    }
}
