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
    Speedtest,
    Nattest,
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
            ProbeType::Speedtest => "speedtest",
            ProbeType::Nattest => "nattest",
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
    #[serde(rename = "server-ip")]
    pub server_ip: String,
    pub headers: String,
    pub body: String,
}

/// Content for DNS results
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DnsContent {
    #[serde(rename = "type")]
    pub qtype: String,
    #[serde(rename = "server-ip")]
    pub server_ip: String,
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
    pub resolve_ip: String,
    pub issuer: String,
    pub domains: String,
    pub valid_from: String,
    pub valid_to: String,
    pub valid_days: i64,
}

/// Content for speedtest results
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeedtestContent {
    pub download_mbps: f64,
    pub upload_mbps: f64,
    pub latency_ms: f64,
    pub jitter_ms: f64,
    pub connections: u32,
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
    Speedtest(SpeedtestContent),
}

/// Standard API response format
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiResponse {
    pub status: u16,
    pub message: String,
    pub server: String,
    pub server_wan_ipv4: String,
    pub server_wan_ipv6: String,
    pub server_lan_ipv4: String,
    pub server_lan_ipv6: String,
    pub version: u32,
    pub timestamp: i64,
    pub client_request: String,
    pub client_version: String,
    pub data: ApiData,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiData {
    #[serde(rename = "type")]
    pub probe_type: String,
    pub content: ProbeContent,
}
