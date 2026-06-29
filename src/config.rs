use serde::{Deserialize, Serialize};

/// Configuration priority: CLI args > Config file > Defaults
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    #[serde(default = "default_server_name")]
    pub name: String,
    #[serde(default = "default_server_version")]
    pub version: String,
    #[serde(default)]
    pub network: NetworkConfig,
    #[serde(default, rename = "probe")]
    pub probe_server: ProbeServerConfig,
    #[serde(default, rename = "speedtest")]
    pub speedtest_server: SpeedtestServerConfig,
}

fn default_server_name() -> String {
    "dping-server".into()
}

fn default_server_version() -> String {
    env!("CARGO_PKG_VERSION").into()
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            name: default_server_name(),
            version: default_server_version(),
            network: NetworkConfig::default(),
            probe_server: ProbeServerConfig::default(),
            speedtest_server: SpeedtestServerConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct NetworkConfig {
    #[serde(default, rename = "bind-ip")]
    pub bind_ip: Vec<String>,
    #[serde(default, rename = "bind-interface")]
    pub bind_interface: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProbeServerConfig {
    #[serde(default = "default_probe_ports")]
    pub port: Vec<u16>,
    #[serde(default)]
    pub encrypt: EncryptConfig,
}

fn default_probe_ports() -> Vec<u16> {
    vec![6666]
}

impl Default for ProbeServerConfig {
    fn default() -> Self {
        Self {
            port: default_probe_ports(),
            encrypt: EncryptConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeedtestServerConfig {
    #[serde(default = "default_speedtest_ports")]
    pub port: Vec<u16>,
    #[serde(default = "default_data_type")]
    pub data: String,
    #[serde(default)]
    pub tweak: SocketTweak,
}

fn default_speedtest_ports() -> Vec<u16> {
    vec![6667]
}

fn default_data_type() -> String {
    "random".into()
}

impl Default for SpeedtestServerConfig {
    fn default() -> Self {
        Self {
            port: default_speedtest_ports(),
            data: default_data_type(),
            tweak: SocketTweak::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SocketTweak {
    pub tcp_recv_buffer: Option<u32>,
    pub tcp_send_buffer: Option<u32>,
    pub tcp_nodelay: Option<bool>,
    pub tcp_reuseport: Option<bool>,
    pub udp_recv_buffer: Option<u32>,
    pub udp_send_buffer: Option<u32>,
}

/// Encryption requirement mode
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum EncryptMode {
    /// Require encryption: reject unencrypted requests
    Yes,
    /// No encryption: reject encrypted requests
    No,
    /// Follow client: accept both encrypted and unencrypted (default)
    #[default]
    Follow,
}

/// Encryption configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncryptConfig {
    /// Encryption algorithm (currently only "chacha20" supported)
    #[serde(default = "default_encrypt_algorithm")]
    pub algorithm: String,
    /// Pre-shared key for encryption (required when accepting encrypted requests)
    #[serde(default)]
    pub key: Option<String>,
    /// Encryption requirement mode (default: follow)
    #[serde(default, rename = "require-enc")]
    pub require_enc: EncryptMode,
}

fn default_encrypt_algorithm() -> String {
    "chacha20".into()
}

impl Default for EncryptConfig {
    fn default() -> Self {
        Self {
            algorithm: default_encrypt_algorithm(),
            key: None,
            require_enc: EncryptMode::default(),
        }
    }
}

// --- Client Config ---

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ClientConfig {
    #[serde(default)]
    pub probe: ProbeClientConfig,
    #[serde(default)]
    pub speedtest: SpeedtestClientConfig,
}

/// Client-side encryption configuration
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ClientEncryptConfig {
    /// Pre-shared key for encryption (optional)
    #[serde(default)]
    pub key: Option<String>,
    /// Encryption requirement mode
    #[serde(default, rename = "require-enc")]
    pub require_enc: EncryptMode,
}

fn default_probe_endpoint() -> Vec<String> {
    vec!["127.0.0.1:6666".into()]
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProbeClientConfig {
    #[serde(default = "default_probe_endpoint")]
    pub endpoint: Vec<String>,
    #[serde(default)]
    pub target: Option<String>,
    #[serde(default = "default_probe_type")]
    pub r#type: String,
    #[serde(default = "default_sequence")]
    pub sequence: String,
    #[serde(default)]
    pub count: Option<u32>,
    #[serde(default)]
    pub interval: Option<u64>,
    #[serde(default)]
    pub timeout: Option<u64>,
    #[serde(default)]
    pub port: Option<u16>,
    #[serde(default)]
    pub inet: Option<String>,
    #[serde(default, rename = "tcping-mode")]
    pub tcping_mode: Option<String>,
    #[serde(default, rename = "ping-mode")]
    pub ping_mode: Option<String>,
    #[serde(default)]
    pub method: Option<String>,
    #[serde(default, rename = "http-domain")]
    pub http_domain: Option<String>,
    #[serde(default)]
    pub path: Option<String>,
    #[serde(default)]
    pub ua: Option<String>,
    #[serde(default)]
    pub ssl: Option<bool>,
    #[serde(default)]
    pub qtype: Option<String>,
    #[serde(default)]
    pub dns: Option<String>,
    #[serde(default, rename = "request-method")]
    pub request_method: Option<String>,
    #[serde(default)]
    pub view: Option<String>,
    /// Httpload preset URLs: map of preset name → list of URLs
    /// e.g. { cn: [...], cb: [...], sg: [...] }
    #[serde(default, rename = "httpload-preset")]
    pub httpload_preset: std::collections::HashMap<String, Vec<String>>,
    #[serde(default)]
    pub encrypt: ClientEncryptConfig,
}

fn default_probe_type() -> String {
    "ping".into()
}

fn default_sequence() -> String {
    "order".into()
}

impl Default for ProbeClientConfig {
    fn default() -> Self {
        Self {
            endpoint: default_probe_endpoint(),
            target: None,
            r#type: default_probe_type(),
            sequence: default_sequence(),
            count: None,
            interval: None,
            timeout: None,
            port: None,
            inet: None,
            tcping_mode: None,
            ping_mode: None,
            method: None,
            http_domain: None,
            path: None,
            ua: None,
            ssl: None,
            qtype: None,
            dns: None,
            request_method: None,
            view: None,
            httpload_preset: std::collections::HashMap::new(),
            encrypt: ClientEncryptConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeedtestClientConfig {
    #[serde(default)]
    pub endpoint: Vec<String>,
    #[serde(default = "default_speedtest_port")]
    pub port: u16,
    #[serde(default = "default_speedtest_mode")]
    pub mode: String,
    #[serde(default = "default_sequence")]
    pub sequence: String,
    #[serde(default = "default_data_type")]
    pub data: String,
    #[serde(default = "default_bidir")]
    pub bidir: String,
    #[serde(default = "default_concurrency")]
    pub dl_concurrency: u32,
    #[serde(default = "default_concurrency")]
    pub ul_concurrency: u32,
    #[serde(default = "default_timeout")]
    pub dl_timeout: u64,
    #[serde(default = "default_timeout")]
    pub ul_timeout: u64,
    #[serde(default)]
    pub tweak: SocketTweak,
}

fn default_speedtest_port() -> u16 { 6667 }
fn default_speedtest_mode() -> String { "tcp".into() }
fn default_bidir() -> String { "dl".into() }
fn default_concurrency() -> u32 { 5 }
fn default_timeout() -> u64 { 10 }

impl Default for SpeedtestClientConfig {
    fn default() -> Self {
        Self {
            endpoint: vec![],
            port: default_speedtest_port(),
            mode: default_speedtest_mode(),
            sequence: default_sequence(),
            data: default_data_type(),
            bidir: default_bidir(),
            dl_concurrency: default_concurrency(),
            ul_concurrency: default_concurrency(),
            dl_timeout: default_timeout(),
            ul_timeout: default_timeout(),
            tweak: SocketTweak::default(),
        }
    }
}

/// Top-level config (either server or client, determined by context)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Config {
    Server {
        #[serde(rename = "dping-server")]
        server: Box<ServerConfig>,
    },
    Client {
        #[serde(rename = "dping-cli")]
        client: Box<ClientConfig>,
    },
}

/// Request method for probe API
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum RequestMethod {
    #[default]
    Get,
    Post,
}

impl std::fmt::Display for RequestMethod {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Get => write!(f, "GET"),
            Self::Post => write!(f, "POST"),
        }
    }
}
