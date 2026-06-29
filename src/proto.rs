use serde::{Deserialize, Serialize};

/// Probe types supported by dping
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ProbeType {
    Ping,
    Tcping,
    Httpping,
    Httpcheck,
    Dns,
    Mtr,
    Sslinfo,
}

impl ProbeType {
    pub fn as_str(&self) -> &'static str {
        match self {
            ProbeType::Ping => "ping",
            ProbeType::Tcping => "tcping",
            ProbeType::Httpping => "httping",
            ProbeType::Httpcheck => "httpcheck",
            ProbeType::Dns => "dns",
            ProbeType::Mtr => "mtr",
            ProbeType::Sslinfo => "sslinfo",
        }
    }
}

/// Content for ping/tcping/httping results
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PingContent {
    pub avg: f64,
    pub min: f64,
    pub max: f64,
    pub p50: f64,
    pub p95: f64,
    pub p99: f64,
    pub stddev: f64,
    pub jitter: f64,
    pub loss: f64,
}

/// Content for httpcheck results
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HttpcheckContent {
    pub status: u16,
    pub headers: String,
    pub body: String,
}

/// Content for DNS results
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsContent {
    #[serde(rename = "type")]
    pub qtype: String,
    pub ttl: u32,
    pub cname: String,
    pub answer: String,
}

/// Content for MTR results
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MtrContent {
    pub report: serde_json::Value,
}

/// Content for SSL info results
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SslinfoContent {
    pub issuer: String,
    pub domains: String,
    pub valid_from: String,
    pub valid_to: String,
    pub valid_days: i64,
}

/// Content for httpload (download/upload) results
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HttploadContent {
    pub load_type: String,       // "download" or "upload"
    pub coroutine: u32,          // number of concurrent connections
    pub duration_ms: u64,        // actual test duration in ms
    pub total_bytes: u64,        // total bytes transferred
    pub avg_mbps: f64,           // average speed in Mbps
    pub p95_mbps: f64,           // P95 speed in Mbps (per-second throughput samples)
    pub p99_mbps: f64,           // P99 speed in Mbps
}

/// Enum wrapping all possible probe content types
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum ProbeContent {
    Ping(PingContent),
    Httpcheck(HttpcheckContent),
    Dns(DnsContent),
    Mtr(MtrContent),
    Sslinfo(SslinfoContent),
    Httpload(HttploadContent),
}

/// Server information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerInfo {
    pub hostname: String,
    pub version: String,
    pub wan_ipv4: String,
    pub wan_ipv6: String,
    pub lan_ipv4: String,
    pub lan_ipv6: String,
}

/// Client information
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientInfo {
    pub request: String,
    pub version: String,
}

/// API version constant
pub const API_VERSION: u32 = 2;

/// Standard API response format
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiResponse {
    pub status: u16,
    pub message: String,
    pub version: u32,
    pub timestamp: i64,
    pub server: ServerInfo,
    pub client: ClientInfo,
    pub data: ApiData,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiData {
    #[serde(rename = "type")]
    pub probe_type: String,
    pub dns_server: String,
    pub resolve_ip: String,
    pub target_ip: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ping_mode: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tcping_mode: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub content: Option<ProbeContent>,
}
