use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Configuration priority: CLI args > Config file > Defaults
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    pub name: String,
    pub version: String,
    pub network: NetworkConfig,
    pub api_server: ApiServerConfig,
    pub speedtest_server: SpeedtestServerConfig,
    #[serde(default)]
    pub nattest_server: NattestServerConfig,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            name: "dping-server".into(),
            version: "2026.06.22".into(),
            network: NetworkConfig::default(),
            api_server: ApiServerConfig::default(),
            speedtest_server: SpeedtestServerConfig::default(),
            nattest_server: NattestServerConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkConfig {
    #[serde(default, rename = "bind-ip")]
    pub bind_ip: Vec<String>,
    #[serde(default, rename = "bind-interface")]
    pub bind_interface: Vec<String>,
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self {
            bind_ip: vec![],
            bind_interface: vec![],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiServerConfig {
    #[serde(default = "default_api_ports")]
    pub port: Vec<u16>,
    #[serde(default)]
    pub encrypt: EncryptConfig,
}

fn default_api_ports() -> Vec<u16> {
    vec![6666]
}

impl Default for ApiServerConfig {
    fn default() -> Self {
        Self {
            port: default_api_ports(),
            encrypt: EncryptConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncryptConfig {
    #[serde(default = "default_always_enc")]
    pub always_enc: String, // follow | yes | no
    #[serde(default)]
    pub algorithm: String,
    #[serde(default)]
    pub key: String,
}

fn default_always_enc() -> String {
    "follow".into()
}

impl Default for EncryptConfig {
    fn default() -> Self {
        Self {
            always_enc: default_always_enc(),
            algorithm: String::new(),
            key: String::new(),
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NattestServerConfig {
    #[serde(default)]
    pub port: Vec<u16>,
}

impl Default for NattestServerConfig {
    fn default() -> Self {
        Self {
            port: vec![7000, 7001],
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

// --- Client Config ---

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientConfig {
    pub api: ApiClientConfig,
    pub speedtest: SpeedtestClientConfig,
    #[serde(default)]
    pub nattest: NattestClientConfig,
}

impl Default for ClientConfig {
    fn default() -> Self {
        Self {
            api: ApiClientConfig::default(),
            speedtest: SpeedtestClientConfig::default(),
            nattest: NattestClientConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ApiClientConfig {
    #[serde(default)]
    pub endpoint: Vec<String>,
    #[serde(default = "default_probe_type")]
    pub r#type: String,
    #[serde(default = "default_sequence")]
    pub sequence: String,
}

fn default_probe_type() -> String {
    "ping".into()
}

fn default_sequence() -> String {
    "order".into()
}

impl Default for ApiClientConfig {
    fn default() -> Self {
        Self {
            endpoint: vec!["127.0.0.1:6666".into()],
            r#type: default_probe_type(),
            sequence: default_sequence(),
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

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NattestClientConfig {
    #[serde(default)]
    pub endpoint: Vec<String>,
}

/// Top-level config (either server or client, determined by context)
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Config {
    Server {
        #[serde(rename = "dping-server")]
        server: ServerConfig,
    },
    Client {
        #[serde(rename = "dping-cli")]
        client: ClientConfig,
    },
}

/// Merge strategy: CLI args override config file, which overrides defaults
pub fn merge_config<T: Clone>(cli_val: Option<T>, config_val: Option<T>, default_val: T) -> T {
    cli_val.or(config_val).unwrap_or(default_val)
}

/// A generic key-value merge helper for CLI overrides
pub type ConfigOverrides = HashMap<String, String>;
