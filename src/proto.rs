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
    Unlock,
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
            ProbeType::Unlock => "unlock",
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

/// Single media unlock test result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnlockItem {
    /// Platform name (e.g., "Netflix", "TikTok", "ChatGPT")
    pub name: String,
    /// Unlock status: "ok", "no", "banned", "restricted", "error", "failed", "unexpected"
    pub status: String,
    /// Region code (e.g., "us", "jp", "hk") - empty if not applicable
    pub region: String,
    /// Additional information (e.g., "Originals Only", "VPN Blocked")
    pub info: String,
}

/// Single shell command execution result per server
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShellItem {
    /// Server endpoint (e.g., "192.168.1.1:6666")
    pub endpoint: String,
    /// The command that was executed
    pub command: String,
    /// Standard output
    pub stdout: String,
    /// Standard error
    pub stderr: String,
    /// Process exit code (-1 if failed to execute)
    pub exit_code: i32,
    /// Execution duration in milliseconds
    pub duration_ms: u64,
}

/// Content for shell command execution results
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShellContent {
    /// The command that was executed
    pub command: String,
    /// Per-server execution results
    pub items: Vec<ShellItem>,
    /// Total number of servers
    pub total: u32,
    /// Number of servers with exit_code == 0
    pub success_count: u32,
    /// Number of servers with exit_code != 0
    pub fail_count: u32,
}

/// Content for media unlock detection results
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnlockContent {
    /// List of unlock test results
    pub items: Vec<UnlockItem>,
    /// Total duration in milliseconds
    pub duration_ms: u64,
    /// Number of platforms tested
    pub total: u32,
    /// Number of platforms with status "ok"
    pub ok_count: u32,
    /// Number of platforms with status "no" (not supported)
    pub no_count: u32,
    /// Number of platforms with errors
    pub error_count: u32,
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
    Unlock(UnlockContent),
    Shell(ShellContent),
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
