use bytesize::ByteSize;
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
    #[serde(default, rename = "unlock")]
    pub unlock: UnlockServerConfig,
    #[serde(default, rename = "shell")]
    pub shell: ShellServerConfig,
    #[serde(default, rename = "remote")]
    pub remote: RemoteServerConfig,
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
            unlock: UnlockServerConfig::default(),
            shell: ShellServerConfig::default(),
            remote: RemoteServerConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NetworkConfig {
    /// Default port for probe/unlock/shell/remote (default: [6666])
    #[serde(default = "default_network_ports")]
    pub port: Vec<u16>,
    /// Port(s) for the Noise *transport* tunnel (HTTP-over-Noise). When set and a
    /// PSK is configured, the server also listens here and serves the same API over
    /// an encrypted Noise channel — hiding the request line, headers and body from
    /// packet capture. Off (empty) by default.
    #[serde(default, rename = "noise-port")]
    pub noise_port: Vec<u16>,
    #[serde(default = "default_bind_ips", rename = "bind-ip")]
    pub bind_ip: Vec<String>,
    #[serde(default, rename = "bind-interface")]
    pub bind_interface: Vec<String>,
}

fn default_bind_ips() -> Vec<String> {
    vec!["127.0.0.1".into()]
}

fn default_network_ports() -> Vec<u16> {
    vec![6666]
}

impl Default for NetworkConfig {
    fn default() -> Self {
        Self {
            port: default_network_ports(),
            noise_port: Vec::new(),
            bind_ip: default_bind_ips(),
            bind_interface: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProbeServerConfig {
    /// Enable or disable probe server (default: true)
    #[serde(default = "default_true")]
    pub enable: bool,
    #[serde(default)]
    pub encrypt: EncryptConfig,
}

fn default_true() -> bool {
    true
}

impl Default for ProbeServerConfig {
    fn default() -> Self {
        Self {
            enable: true,
            encrypt: EncryptConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeedtestServerConfig {
    /// Enable or disable speedtest server (default: true)
    #[serde(default = "default_true")]
    pub enable: bool,
    #[serde(default = "default_speedtest_ports")]
    pub port: Vec<u16>,
    #[serde(default = "default_data_type")]
    pub data: String,
    #[serde(default)]
    pub tweak: SocketTweak,
    #[serde(default)]
    pub iperf3: Iperf3Config,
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
            enable: true,
            port: default_speedtest_ports(),
            data: default_data_type(),
            tweak: SocketTweak::default(),
            iperf3: Iperf3Config::default(),
        }
    }
}

/// Media unlock detection server configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnlockServerConfig {
    /// Enable or disable unlock detection server (default: true)
    #[serde(default = "default_true")]
    pub enable: bool,
    /// Number of concurrent coroutines for unlock tests
    #[serde(default = "default_unlock_coroutine")]
    pub coroutine: u32,
    /// Timeout for each unlock test in seconds
    #[serde(default = "default_unlock_timeout")]
    pub timeout: u64,
    /// List of platforms to test (e.g., ["Netflix", "TikTok", "ChatGPT"])
    #[serde(default)]
    pub platforms: Vec<String>,
    /// List of platform groups to test (e.g., ["AI", "media", "global"])
    #[serde(default, rename = "platforms-groups")]
    pub platforms_groups: Vec<String>,
    /// List of regions to test (e.g., ["hk", "tw", "jp"])
    #[serde(default, rename = "regeions", alias = "regions")]
    pub regeions: Vec<String>,
}

fn default_unlock_coroutine() -> u32 {
    10
}

fn default_unlock_timeout() -> u64 {
    15
}

impl Default for UnlockServerConfig {
    fn default() -> Self {
        Self {
            enable: true,
            coroutine: default_unlock_coroutine(),
            timeout: default_unlock_timeout(),
            platforms: Vec::new(),
            platforms_groups: Vec::new(),
            regeions: Vec::new(),
        }
    }
}

/// Shell command execution server configuration
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ShellServerConfig {
    /// Enable or disable shell command execution (default: false)
    #[serde(default)]
    pub enable: bool,
    /// Maximum command execution timeout in seconds (default: 30)
    #[serde(default)]
    pub timeout: Option<u64>,
    /// User to run shell commands as (default: root)
    /// Only works when dping-server runs as root
    #[serde(default)]
    pub user: Option<String>,
}

/// Remote file transfer server configuration
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RemoteServerConfig {
    /// Enable or disable remote file transfer (default: false)
    #[serde(default)]
    pub enable: bool,
    /// Encryption configuration (TODO)
    #[serde(default)]
    pub encrypt: EncryptConfig,
    /// GET (download) configuration
    #[serde(default)]
    pub get: RemoteGetConfig,
    /// PUT (upload) configuration
    #[serde(default)]
    pub put: RemotePutConfig,
}

/// Remote GET (download) configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteGetConfig {
    /// Enable or disable GET (download) (default: true)
    #[serde(default = "default_true")]
    pub enable: bool,
    /// Exclude patterns (rsync-like glob): paths/URLs that are blocked
    #[serde(default)]
    pub filter: Vec<String>,
}

impl Default for RemoteGetConfig {
    fn default() -> Self {
        Self {
            enable: true,
            filter: Vec::new(),
        }
    }
}

/// Remote PUT (upload) configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemotePutConfig {
    /// Enable or disable PUT (upload) (default: true)
    #[serde(default = "default_true")]
    pub enable: bool,
    /// Overwrite existing files (default: false, auto-rename with timestamp)
    #[serde(default)]
    pub overwrite: bool,
    /// Exclude patterns (rsync-like glob): destination paths that are blocked
    #[serde(default)]
    pub filter: Vec<String>,
}

impl Default for RemotePutConfig {
    fn default() -> Self {
        Self {
            enable: true,
            overwrite: false,
            filter: Vec::new(),
        }
    }
}

/// iperf3 server configuration
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct Iperf3Config {
    /// Enable or disable iperf3 server (default: false)
    #[serde(default)]
    pub enable: bool,
    /// List of ports for iperf3 servers.
    #[serde(default)]
    pub port: Vec<u16>,
}

/// Socket tuning parameters for speedtest.
///
/// All size fields accept human-readable strings (e.g. `"4KB"`, `"1MB"`) or
/// plain integers (bytes). Uses `ByteSize` for parsing and display.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "kebab-case")]
pub struct SocketTweak {
    pub tcp_recv_buffer: Option<ByteSize>,
    pub tcp_send_buffer: Option<ByteSize>,
    pub tcp_nodelay: Option<bool>,
    pub tcp_reuseport: Option<bool>,
    pub tcp_packet_size: Option<ByteSize>,
    pub udp_recv_buffer: Option<ByteSize>,
    pub udp_send_buffer: Option<ByteSize>,
    pub udp_packet_size: Option<ByteSize>,
}

/// Default TCP data chunk size (64 KiB).
pub const DEFAULT_TCP_PACKET_SIZE: usize = 65536;
/// Default UDP payload size (1400 bytes, MTU-safe for 1500 MTU).
/// Values > 1472 will cause IP fragmentation on standard MTU networks,
/// dramatically increasing loss rate when any fragment is dropped.
pub const DEFAULT_UDP_PACKET_SIZE: usize = 1400;
/// Default UDP socket buffer size (64 MiB) — must be large enough to absorb bursts.
/// On Linux, requires `sysctl -w net.core.rmem_max=67108864` and wmem_max likewise.
/// On macOS, requires root or `sudo sysctl -w kern.ipc.maxsockbuf=67108864`.
pub const DEFAULT_UDP_BUFFER_SIZE: usize = 64 * 1024 * 1024;

/// Resolved speedtest socket parameters (CLI > config > default).
///
/// Produced by merging CLI args, config file values, and built-in defaults.
/// Passed to both server and client speedtest functions at runtime.
#[derive(Debug, Clone)]
pub struct SpeedtestParams {
    pub tcp_packet_size: usize,
    pub udp_packet_size: usize,
    pub tcp_recv_buffer: Option<usize>,
    pub tcp_send_buffer: Option<usize>,
    pub udp_recv_buffer: Option<usize>,
    pub udp_send_buffer: Option<usize>,
    pub tcp_nodelay: bool,
}

impl Default for SpeedtestParams {
    fn default() -> Self {
        Self {
            tcp_packet_size: DEFAULT_TCP_PACKET_SIZE,
            udp_packet_size: DEFAULT_UDP_PACKET_SIZE,
            tcp_recv_buffer: None,
            tcp_send_buffer: None,
            udp_recv_buffer: Some(DEFAULT_UDP_BUFFER_SIZE),
            udp_send_buffer: Some(DEFAULT_UDP_BUFFER_SIZE),
            tcp_nodelay: true,
        }
    }
}

impl SpeedtestParams {
    /// Build from a `SocketTweak` (config file), falling back to defaults
    /// for any field that is `None`.
    pub fn from_tweak(tweak: &SocketTweak) -> Self {
        Self {
            tcp_packet_size: tweak
                .tcp_packet_size
                .map(|s| s.as_u64() as usize)
                .unwrap_or(DEFAULT_TCP_PACKET_SIZE),
            udp_packet_size: tweak
                .udp_packet_size
                .map(|s| s.as_u64() as usize)
                .unwrap_or(DEFAULT_UDP_PACKET_SIZE),
            tcp_recv_buffer: tweak.tcp_recv_buffer.map(|s| s.as_u64() as usize),
            tcp_send_buffer: tweak.tcp_send_buffer.map(|s| s.as_u64() as usize),
            udp_recv_buffer: tweak.udp_recv_buffer.map(|s| s.as_u64() as usize),
            udp_send_buffer: tweak.udp_send_buffer.map(|s| s.as_u64() as usize),
            tcp_nodelay: tweak.tcp_nodelay.unwrap_or(true),
        }
    }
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

/// Encryption configuration.
///
/// The only encryption mechanism is the Noise transport tunnel
/// (Noise_NN_psk0-inspired, 25519 + ChaChaPoly + SHA256): the whole HTTP
/// exchange runs inside the encrypted stream. (The legacy `X-Enc`
/// application-layer encryption has been removed; the `algorithm` field is no
/// longer used and is ignored when present in old config files.)
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EncryptConfig {
    /// Pre-shared key for encryption (required when accepting encrypted requests)
    #[serde(default)]
    pub key: Option<String>,
    /// Encryption requirement mode (default: follow)
    #[serde(default, rename = "require-enc")]
    pub require_enc: EncryptMode,
}

// --- Client Config ---

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ClientConfig {
    #[serde(default)]
    pub probe: ProbeClientConfig,
    #[serde(default)]
    pub speedtest: SpeedtestClientConfig,
    #[serde(default, rename = "unlock")]
    pub unlock: UnlockClientConfig,
    #[serde(default)]
    pub remote: RemoteClientConfig,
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
    pub tags: Vec<String>,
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
            tags: Vec::new(),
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
#[serde(rename_all = "kebab-case")]
pub struct SpeedtestClientConfig {
    #[serde(default)]
    pub endpoint: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default = "default_speedtest_port")]
    pub port: u16,
    #[serde(default = "default_speedtest_mode")]
    pub mode: String,
    #[serde(default = "default_sequence")]
    pub sequence: String,
    #[serde(default = "default_data_type")]
    pub data: String,
    /// IP version: ipv4, ipv6, or auto (for domain name resolution)
    #[serde(default)]
    pub inet: Option<String>,
    /// Direction: dl (download only), ul (upload only), both (dl then ul sequential), pair (ul+dl simultaneous)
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

fn default_speedtest_port() -> u16 {
    6667
}
fn default_speedtest_mode() -> String {
    "tcp".into()
}
fn default_bidir() -> String {
    "dl".into()
}
fn default_concurrency() -> u32 {
    5
}
fn default_timeout() -> u64 {
    10
}

impl Default for SpeedtestClientConfig {
    fn default() -> Self {
        Self {
            endpoint: vec![],
            tags: Vec::new(),
            port: default_speedtest_port(),
            mode: default_speedtest_mode(),
            sequence: default_sequence(),
            data: default_data_type(),
            inet: None,
            bidir: default_bidir(),
            dl_concurrency: default_concurrency(),
            ul_concurrency: default_concurrency(),
            dl_timeout: default_timeout(),
            ul_timeout: default_timeout(),
            tweak: SocketTweak::default(),
        }
    }
}

/// Client-side unlock check configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnlockClientConfig {
    /// Endpoint list for unlock check (supports addr|tags|label format)
    #[serde(default)]
    pub endpoint: Vec<String>,
    /// Filter endpoints by tags
    #[serde(default)]
    pub tags: Vec<String>,
    /// Number of concurrent coroutines
    #[serde(default = "default_unlock_coroutine")]
    pub coroutine: u32,
    /// Timeout for each test in seconds
    #[serde(default = "default_unlock_timeout")]
    pub timeout: u64,
    /// List of platforms to test
    #[serde(default)]
    pub platforms: Vec<String>,
    /// List of platform groups to test
    #[serde(default, rename = "platforms-groups")]
    pub platforms_groups: Vec<String>,
    /// List of regions to test
    #[serde(default, rename = "regeions", alias = "regions")]
    pub regeions: Vec<String>,
    /// Encryption key
    #[serde(default)]
    pub enc: Option<String>,
    /// View mode
    #[serde(default)]
    pub view: Option<String>,
}

impl Default for UnlockClientConfig {
    fn default() -> Self {
        Self {
            endpoint: Vec::new(),
            tags: Vec::new(),
            coroutine: default_unlock_coroutine(),
            timeout: default_unlock_timeout(),
            platforms: Vec::new(),
            platforms_groups: Vec::new(),
            regeions: Vec::new(),
            enc: None,
            view: None,
        }
    }
}

/// Client-side remote file transfer configuration
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RemoteClientConfig {
    /// GET (download) configuration
    #[serde(default)]
    pub get: RemoteGetClientConfig,
    /// PUT (upload) configuration
    #[serde(default)]
    pub put: RemotePutClientConfig,
}

/// Client-side remote GET (download) configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemoteGetClientConfig {
    /// Endpoint list for download (supports addr|tags|label format)
    #[serde(default)]
    pub endpoint: Vec<String>,
    /// Filter endpoints by tags (only effective for endpoints with tags)
    #[serde(default)]
    pub tags: Vec<String>,
    /// Endpoint selector: random or order (default: random)
    #[serde(default = "default_selector")]
    pub selector: String,
    /// Remote source path (URL or server-local path)
    #[serde(rename = "src-path", default)]
    pub src_path: Option<String>,
    /// Local destination directory
    #[serde(rename = "dst-path", default)]
    pub dst_path: Option<String>,
}

impl Default for RemoteGetClientConfig {
    fn default() -> Self {
        Self {
            endpoint: Vec::new(),
            tags: Vec::new(),
            selector: default_selector(),
            src_path: None,
            dst_path: None,
        }
    }
}

/// Client-side remote PUT (upload) configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RemotePutClientConfig {
    /// Endpoint list for upload (supports addr|tags|label format)
    #[serde(default)]
    pub endpoint: Vec<String>,
    /// Filter endpoints by tags (only effective for endpoints with tags)
    #[serde(default)]
    pub tags: Vec<String>,
    /// Endpoint selector: random or order (default: random)
    #[serde(default = "default_selector")]
    pub selector: String,
    /// Upload sequence: parallel (default) or order
    #[serde(default = "default_put_sequence")]
    pub sequence: String,
    /// Local source file path
    #[serde(rename = "src-path", default)]
    pub src_path: Option<String>,
    /// Remote destination path
    #[serde(rename = "dst-path", default)]
    pub dst_path: Option<String>,
}

fn default_put_sequence() -> String {
    "parallel".into()
}

fn default_selector() -> String {
    "random".into()
}

impl Default for RemotePutClientConfig {
    fn default() -> Self {
        Self {
            endpoint: Vec::new(),
            tags: Vec::new(),
            selector: default_selector(),
            sequence: default_put_sequence(),
            src_path: None,
            dst_path: None,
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_server_config_default() {
        let cfg = ServerConfig::default();
        assert_eq!(cfg.name, "dping-server");
        assert_eq!(cfg.network.port, vec![6666]);
        assert!(cfg.network.noise_port.is_empty());
        assert!(cfg.probe_server.enable);
        assert!(!cfg.shell.enable); // shell disabled by default
    }

    #[test]
    fn test_server_config_yaml_basic() {
        let yaml = r#"
name: test-server
network:
  port: [7000, 7001]
  noise-port: [8000]
probe:
  enable: true
shell:
  enable: true
  timeout: 60
"#;
        let cfg: ServerConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(cfg.name, "test-server");
        assert_eq!(cfg.network.port, vec![7000, 7001]);
        assert_eq!(cfg.network.noise_port, vec![8000]);
        assert!(cfg.shell.enable);
        assert_eq!(cfg.shell.timeout, Some(60));
    }

    #[test]
    fn test_unlock_config_regeions_alias() {
        // "regeions" (legacy typo) should still work
        let yaml_regeions = r#"
unlock:
  regeions: [hk, jp]
"#;
        let cfg: ServerConfig = serde_yaml::from_str(yaml_regeions).unwrap();
        assert_eq!(cfg.unlock.regeions, vec!["hk", "jp"]);

        // "regions" (correct spelling) should also work via alias
        let yaml_regions = r#"
unlock:
  regions: [hk, jp]
"#;
        let cfg: ServerConfig = serde_yaml::from_str(yaml_regions).unwrap();
        assert_eq!(cfg.unlock.regeions, vec!["hk", "jp"]);
    }

    #[test]
    fn test_client_config_default() {
        let cfg = ClientConfig::default();
        // Default endpoint is 127.0.0.1:6666 (see default_probe_endpoint)
        assert_eq!(cfg.probe.endpoint, vec!["127.0.0.1:6666"]);
        assert!(cfg.unlock.platforms.is_empty());
    }

    #[test]
    fn test_client_config_yaml() {
        let yaml = r#"
probe:
  endpoint: ["192.0.2.1:6666|tag1|Label1"]
  type: ping
  count: 5
unlock:
  platforms: [Netflix, YouTube]
  coroutine: 20
"#;
        let cfg: ClientConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(cfg.probe.endpoint, vec!["192.0.2.1:6666|tag1|Label1"]);
        assert_eq!(cfg.probe.r#type, "ping");
        assert_eq!(cfg.probe.count, Some(5));
        assert_eq!(cfg.unlock.platforms, vec!["Netflix", "YouTube"]);
        assert_eq!(cfg.unlock.coroutine, 20);
    }

    #[test]
    fn test_config_enum_server() {
        let yaml = r#"
dping-server:
  name: via-enum
"#;
        let cfg: Config = serde_yaml::from_str(yaml).unwrap();
        match cfg {
            Config::Server { server } => assert_eq!(server.name, "via-enum"),
            _ => panic!("expected Server variant"),
        }
    }

    #[test]
    fn test_config_enum_client() {
        let yaml = r#"
dping-cli:
  probe:
    type: tcping
"#;
        let cfg: Config = serde_yaml::from_str(yaml).unwrap();
        match cfg {
            Config::Client { client } => assert_eq!(client.probe.r#type, "tcping"),
            _ => panic!("expected Client variant"),
        }
    }

    #[test]
    fn test_encrypt_config() {
        let yaml = r#"
key: my-secret
require-enc: yes
"#;
        let cfg: EncryptConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(cfg.key.as_deref(), Some("my-secret"));
        assert_eq!(cfg.require_enc, EncryptMode::Yes);
    }

    #[test]
    fn test_encrypt_config_legacy_algorithm_ignored() {
        // Old configs with `algorithm` field should still parse (field is ignored)
        let yaml = r#"
key: my-secret
algorithm: chacha20
"#;
        let cfg: EncryptConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(cfg.key.as_deref(), Some("my-secret"));
    }
}
