mod client;
mod noise_http;
mod remote;
mod tui;

use clap::{Parser, Subcommand};
use dping::params::*;

/// Expand YAML merge keys (`<<`) in place.
///
/// `serde_yaml` (dtolnay) does not implement YAML 1.1 merge keys, so a document
/// using `<<: *anchor` to factor out shared blocks (e.g. endpoint/encrypt lists)
/// would otherwise silently drop those fields. This recursively folds every
/// `<<` entry into its parent mapping, honoring the standard rule that an
/// explicitly-present key always wins — a merged key never overrides an
/// already-present key, and among multiple merge sources earlier ones take
/// precedence.
fn apply_merge_keys(value: &mut serde_yaml::Value) {
    match value {
        serde_yaml::Value::Mapping(map) => {
            // Recurse into existing entries first so nested merges resolve.
            let keys: Vec<serde_yaml::Value> = map.keys().cloned().collect();
            for k in keys {
                if let Some(v) = map.get_mut(&k) {
                    apply_merge_keys(v);
                }
            }
            // Fold `<<` entries into this mapping.
            if let Some(merge) = map.remove(serde_yaml::Value::String("<<".into())) {
                let sources: Vec<serde_yaml::Value> = match merge {
                    serde_yaml::Value::Sequence(seq) => seq,
                    other => vec![other],
                };
                for src in sources {
                    if let serde_yaml::Value::Mapping(src_map) = src {
                        for (k, v) in src_map {
                            if !map.contains_key(&k) {
                                map.insert(k, v);
                            }
                        }
                    }
                }
            }
        }
        serde_yaml::Value::Sequence(seq) => {
            for item in seq {
                apply_merge_keys(item);
            }
        }
        _ => {}
    }
}

/// dping-cli - Distributed Network Probing Client
#[derive(Parser, Debug)]
#[command(name = "dping-cli", version = env!("CARGO_PKG_VERSION"), about = "Distributed network probing client")]
struct Cli {
    /// Configuration file (YAML)
    #[arg(short = 'c', long = "config")]
    config: Option<String>,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Run network probes (ping, tcping, httping, httpcheck, dns, mtr, sslinfo, httpload)
    Probe(Box<ProbeArgs>),
    /// Run speedtest
    Speedtest(SpeedtestArgs),
    /// Run media unlock detection
    Unlock(UnlockArgs),
    /// Execute shell command on remote servers
    Shell(ShellArgs),
    /// Remote file transfer (download/upload)
    Remote(RemoteArgs),
}

#[derive(Parser, Debug)]
struct ProbeArgs {
    /// Probe type as subcommand: `dping-cli probe <TYPE> <TARGET> [options]`.
    /// Takes priority over the legacy --type/--target flags.
    #[command(subcommand)]
    probe_type: Option<ProbeType>,

    // ---- Legacy flags (kept for backward compatibility, hidden from help) ----
    /// Legacy: probe type (prefer subcommand form, e.g. `probe ping <target>`)
    #[arg(long, hide = true)]
    r#type: Option<String>,

    /// Legacy: target (prefer positional form, e.g. `probe ping <target>`)
    #[arg(long, hide = true)]
    target: Option<String>,

    /// Legacy: port number (prefer subcommand-specific flag)
    #[arg(long, hide = true)]
    port: Option<u16>,

    /// Legacy: TCP mode for tcping
    #[arg(long, hide = true)]
    tcping_mode: Option<String>,

    /// Legacy: ping mode
    #[arg(long, hide = true)]
    ping_mode: Option<String>,

    /// Legacy: HTTP method
    #[arg(long, hide = true)]
    method: Option<String>,

    /// Legacy: HTTP domain for Host header
    #[arg(long, hide = true)]
    http_domain: Option<String>,

    /// Legacy: HTTP path
    #[arg(long, hide = true)]
    path: Option<String>,

    /// Legacy: user agent preset
    #[arg(long, hide = true)]
    ua: Option<String>,

    /// Legacy: use SSL/TLS
    #[arg(long, hide = true, num_args = 0..=1, default_missing_value = "true")]
    ssl: Option<bool>,

    /// Legacy: DNS query type
    #[arg(long, hide = true)]
    qtype: Option<String>,

    /// Legacy: DNS server address
    #[arg(long, hide = true)]
    dns: Option<String>,

    /// Legacy: load type for httpload
    #[arg(long, hide = true)]
    load_type: Option<String>,

    /// Legacy: concurrent connections for httpload
    #[arg(long, hide = true)]
    coroutine: Option<u32>,

    /// Legacy: httpload preset URLs
    #[arg(long, hide = true)]
    httpload_preset: Option<String>,

    // ---- Common options (global: usable before or after the subcommand) ----
    /// Probe server endpoint(s) (comma separated)
    #[arg(long, value_delimiter = ',', global = true)]
    endpoint: Vec<String>,

    /// IP version: ipv4, ipv6, or auto
    #[arg(long, global = true)]
    inet: Option<String>,

    /// Timeout in milliseconds (default: 1000)
    #[arg(long, global = true)]
    timeout: Option<u64>,

    /// Number of probes (default: 10)
    #[arg(long, global = true)]
    count: Option<u32>,

    /// Interval between probes in ms (default: 500)
    #[arg(long, global = true)]
    interval: Option<u64>,

    /// Execution order: order or parallel
    #[arg(long, global = true)]
    sequence: Option<String>,

    /// Filter endpoints by tags (comma-separated, AND logic)
    #[arg(long, value_delimiter = ',', global = true)]
    tags: Option<Vec<String>>,

    /// Encryption key for secure communication (optional)
    #[arg(long, global = true)]
    enc: Option<String>,

    /// Request method for probe API: get or post (forced to post when encryption is enabled)
    #[arg(long = "request-method", global = true)]
    request_method: Option<String>,

    /// View mode: simple (default), tui, or json
    #[arg(long, global = true)]
    view: Option<String>,

    /// Enable debug output (print request/response details)
    #[arg(long, global = true)]
    debug: bool,
}

/// Probe type subcommands: `dping-cli probe <TYPE> <TARGET> [type-specific options]`
#[derive(Subcommand, Debug)]
enum ProbeType {
    /// ICMP ping
    Ping(PingProbeArgs),
    /// TCP connect ping
    Tcping(TcpingProbeArgs),
    /// HTTP(S) request timing
    Httping(HttpProbeArgs),
    /// HTTP(S) availability/content check
    Httpcheck(HttpProbeArgs),
    /// DNS query
    Dns(DnsProbeArgs),
    /// My traceroute (ping + traceroute combined)
    Mtr(MtrProbeArgs),
    /// TLS certificate information
    Sslinfo(SslinfoProbeArgs),
    /// HTTP(S) throughput load test
    Httpload(HttploadProbeArgs),
}

#[derive(clap::Args, Debug)]
struct PingProbeArgs {
    /// Target hostname or IP
    target: Option<String>,

    /// Ping mode: os (system ping command) or native (raw ICMP, requires root) (default: native)
    #[arg(long)]
    ping_mode: Option<String>,
}

#[derive(clap::Args, Debug)]
struct TcpingProbeArgs {
    /// Target hostname or IP
    target: Option<String>,

    /// Port number (default: 80)
    #[arg(long)]
    port: Option<u16>,

    /// TCP mode: syn or full (default: full)
    #[arg(long)]
    tcping_mode: Option<String>,
}

/// Shared by httping and httpcheck (identical parameter sets)
#[derive(clap::Args, Debug)]
struct HttpProbeArgs {
    /// Target hostname, IP, or URL
    target: Option<String>,

    /// Port number (default: 80)
    #[arg(long)]
    port: Option<u16>,

    /// HTTP method: GET or POST
    #[arg(long)]
    method: Option<String>,

    /// HTTP domain for Host header
    #[arg(long)]
    http_domain: Option<String>,

    /// HTTP path
    #[arg(long)]
    path: Option<String>,

    /// User agent preset: chrome, safari, ie
    #[arg(long)]
    ua: Option<String>,

    /// Use SSL/TLS. Use `--ssl` or `--ssl true` to enable, `--ssl false` to disable.
    #[arg(long, num_args = 0..=1, default_missing_value = "true")]
    ssl: Option<bool>,
}

#[derive(clap::Args, Debug)]
struct DnsProbeArgs {
    /// Domain name to query
    target: Option<String>,

    /// DNS query type (A, AAAA, CNAME, MX, TXT, NS, ...)
    #[arg(long)]
    qtype: Option<String>,

    /// DNS server address
    #[arg(long)]
    dns: Option<String>,
}

#[derive(clap::Args, Debug)]
struct MtrProbeArgs {
    /// Target hostname or IP
    target: Option<String>,

    /// Port number (default: 80)
    #[arg(long)]
    port: Option<u16>,
}

#[derive(clap::Args, Debug)]
struct SslinfoProbeArgs {
    /// Target hostname or IP
    target: Option<String>,

    /// Port number (default: 443)
    #[arg(long)]
    port: Option<u16>,
}

#[derive(clap::Args, Debug)]
struct HttploadProbeArgs {
    /// Target URL (optional: falls back to a random URL from --httpload-preset)
    target: Option<String>,

    /// Port number (default: 80)
    #[arg(long)]
    port: Option<u16>,

    /// Load type: download or upload (default: download)
    #[arg(long)]
    load_type: Option<String>,

    /// Concurrent connections (default: 5)
    #[arg(long)]
    coroutine: Option<u32>,

    /// User agent preset: chrome, safari, ie
    #[arg(long)]
    ua: Option<String>,

    /// Preset URLs: cn (domestic, default) or cb (overseas)
    #[arg(long)]
    httpload_preset: Option<String>,
}

/// Type-specific parameters flattened out of a `ProbeType` subcommand.
/// Used to merge subcommand form with legacy flags and config file values.
#[derive(Debug, Default)]
struct ProbeSubParams {
    type_name: &'static str,
    target: Option<String>,
    port: Option<u16>,
    tcping_mode: Option<String>,
    ping_mode: Option<String>,
    method: Option<String>,
    http_domain: Option<String>,
    path: Option<String>,
    ua: Option<String>,
    ssl: Option<bool>,
    qtype: Option<String>,
    dns: Option<String>,
    load_type: Option<String>,
    coroutine: Option<u32>,
    httpload_preset: Option<String>,
}

impl ProbeSubParams {
    fn new(type_name: &'static str, target: Option<String>) -> Self {
        Self {
            type_name,
            target,
            ..Default::default()
        }
    }
}

#[derive(Parser, Debug)]
struct SpeedtestArgs {
    /// Speedtest server endpoint(s) (comma separated)
    #[arg(long, value_delimiter = ',')]
    endpoint: Vec<String>,

    /// Test mode: tcp or udp
    #[arg(long)]
    mode: Option<String>,

    /// Direction: dl, ul, both, pair (both=dl then ul sequential; pair=ul+dl simultaneous)
    #[arg(long)]
    bidir: Option<String>,

    /// Download concurrency
    #[arg(long)]
    dl_concurrency: Option<u32>,

    /// Upload concurrency
    #[arg(long)]
    ul_concurrency: Option<u32>,

    /// Download test duration in seconds (time-driven throughput test)
    #[arg(long)]
    dl_timeout: Option<u64>,

    /// Upload test duration in seconds (time-driven throughput test)
    #[arg(long)]
    ul_timeout: Option<u64>,

    /// Execution order: order or parallel
    #[arg(long)]
    sequence: Option<String>,

    /// IP version for domain resolution: ipv4, ipv6 (affects domain name resolution only)
    #[arg(long)]
    inet: Option<String>,

    /// Data pattern: random or zero (random avoids network compression optimization)
    #[arg(long)]
    data: Option<String>,

    /// Filter endpoints by tags (comma-separated, AND logic)
    #[arg(long, value_delimiter = ',')]
    tags: Option<Vec<String>>,

    /// TCP packet/chunk size (e.g. 64KB, 1MB, or raw bytes like 65536)
    #[arg(long)]
    tcp_packet_size: Option<String>,

    /// UDP packet payload size (e.g. 1472 for MTU-safe, 8KB default)
    #[arg(long)]
    udp_packet_size: Option<String>,

    /// Enable debug output (print tuning diagnostics, etc.)
    #[arg(long)]
    debug: bool,
}

#[derive(Parser, Debug)]
struct UnlockArgs {
    /// Probe server endpoint(s) (comma separated)
    #[arg(long, value_delimiter = ',')]
    endpoint: Vec<String>,

    /// Platforms to check (comma separated, e.g., "Netflix,TikTok,ChatGPT")
    #[arg(long)]
    platform: Option<String>,

    /// Platform groups: catalog (video,tv,music,anime,sports,gaming,ai), region (hk,tw,jp,kr,na,sa,eu,af,sea,oceania), or "all"
    #[arg(long)]
    platform_group: Option<String>,

    /// Regions to check (comma separated, e.g., "hk,tw,jp")
    #[arg(long)]
    region: Option<String>,

    /// Number of concurrent coroutines (default: 10)
    #[arg(long)]
    coroutine: Option<u32>,

    /// Timeout for each test in seconds (default: 15)
    #[arg(long)]
    timeout: Option<u64>,

    /// Filter endpoints by tags (comma-separated, AND logic)
    #[arg(long, value_delimiter = ',')]
    tags: Option<Vec<String>>,

    /// Encryption key for secure communication (optional)
    #[arg(long)]
    enc: Option<String>,

    /// View mode: simple (default), tui, or json
    #[arg(long)]
    view: Option<String>,

    /// Enable debug output (print request/response details)
    #[arg(long)]
    debug: bool,

    /// List all supported platforms grouped by catalog and region
    #[arg(long)]
    list_platform: bool,
}

#[derive(Parser, Debug)]
struct ShellArgs {
    /// Command to execute on remote servers
    command: String,

    /// Probe server endpoint(s) (comma separated)
    #[arg(long, value_delimiter = ',')]
    endpoint: Vec<String>,

    /// Filter endpoints by tags (comma-separated, AND logic)
    #[arg(long, value_delimiter = ',')]
    tags: Option<Vec<String>>,

    /// Encryption key for secure communication (optional)
    #[arg(long)]
    enc: Option<String>,

    /// View mode: simple (default), tui, or json
    #[arg(long)]
    view: Option<String>,

    /// Enable debug output (print request/response details)
    #[arg(long)]
    debug: bool,
}

#[derive(Parser, Debug)]
struct RemoteArgs {
    /// Action: --get or --put (mutually exclusive)
    #[command(subcommand)]
    action: RemoteAction,
}

#[derive(Subcommand, Debug)]
enum RemoteAction {
    /// Download a file from the server (supports URL or server-local path)
    Get {
        /// Source: URL or server-local path (falls back to config src-path)
        source: Option<String>,
        /// Local destination directory (falls back to config dst-path)
        dest: Option<String>,
        /// Server endpoint(s) (comma separated, e.g. 127.0.0.1:6666)
        #[arg(long, value_delimiter = ',')]
        endpoint: Vec<String>,
        /// Filter endpoints by tags (comma separated)
        #[arg(long, value_delimiter = ',')]
        tags: Vec<String>,
        /// Endpoint selector: random or order (default: random)
        #[arg(long)]
        selector: Option<String>,
        /// Concurrency for future multi-stream support (default: 1)
        #[arg(long, default_value = "1")]
        concurrency: u32,
        /// Suppress progress bar output
        #[arg(long)]
        silent: bool,
        /// Enable debug output
        #[arg(long)]
        debug: bool,
        /// Encryption key (Noise PSK) for secure transfer (optional)
        #[arg(long)]
        enc: Option<String>,
    },
    /// Upload a local file to the server
    Put {
        /// Local file path to upload (falls back to config src-path)
        source: Option<String>,
        /// Destination path on the server: directory or file path (falls back to config dst-path)
        dest: Option<String>,
        /// Server endpoint(s) (comma separated, e.g. 127.0.0.1:6666)
        #[arg(long, value_delimiter = ',')]
        endpoint: Vec<String>,
        /// Filter endpoints by tags (comma separated)
        #[arg(long, value_delimiter = ',')]
        tags: Vec<String>,
        /// Endpoint selector: random or order (default: random)
        #[arg(long)]
        selector: Option<String>,
        /// Upload sequence: parallel or order (default: parallel)
        #[arg(long)]
        sequence: Option<String>,
        /// Suppress progress bar output
        #[arg(long)]
        silent: bool,
        /// Enable debug output
        #[arg(long)]
        debug: bool,
        /// Encryption key (Noise PSK) for secure transfer (optional)
        #[arg(long)]
        enc: Option<String>,
    },
}

/// Resolve endpoints: CLI args > config > default.
/// Returns (raw_endpoints, tags_filter) tuple.
fn resolve_endpoints(
    cli_endpoints: &[String],
    cfg_endpoint: Option<&[String]>,
    cli_tags: &[String],
    cfg_tags: Option<&[String]>,
    default_port: u16,
) -> (Vec<String>, Vec<String>) {
    let raw_endpoints = if !cli_endpoints.is_empty() {
        cli_endpoints.to_vec()
    } else if let Some(cfg) = cfg_endpoint {
        if !cfg.is_empty() {
            cfg.to_vec()
        } else {
            vec![format!("127.0.0.1:{}", default_port)]
        }
    } else {
        vec![format!("127.0.0.1:{}", default_port)]
    };

    let tags_filter: Vec<String> = if !cli_tags.is_empty() {
        cli_tags.to_vec()
    } else if let Some(cfg) = cfg_tags {
        cfg.to_vec()
    } else {
        Vec::new()
    };

    (raw_endpoints, tags_filter)
}

/// Built-in httpload preset URLs (used as base, merged with config file presets)
fn builtin_httpload_presets() -> std::collections::HashMap<String, Vec<String>> {
    let mut m = std::collections::HashMap::new();
    m.insert("cn".into(), vec![
        "https://issuecdn.baidupcs.com/issue/netdisk/apk/BaiduNetdiskSetup_wap_share.apk".into(),
        "https://wwwstatic.vivo.com.cn/vivoportal/files/resource/funtouch/1651200648928/images/os2-jude-video.mp4".into(),
    ]);
    m.insert(
        "cb".into(),
        vec![
            "https://cachefly.cachefly.net/100mb.test".into(),
            "https://speed.cloudflare.com/__down?bytes=1000000".into(),
        ],
    );
    m
}

/// Merge config presets over built-in presets.
/// Config presets take priority: if a key exists in config, it replaces the built-in.
/// Built-in keys not in config are preserved.
fn merge_presets(
    config_presets: &std::collections::HashMap<String, Vec<String>>,
) -> std::collections::HashMap<String, Vec<String>> {
    let mut merged = builtin_httpload_presets();
    for (k, v) in config_presets {
        merged.insert(k.clone(), v.clone());
    }
    merged
}

/// Pick a random URL from the merged preset map.
/// Returns error if preset name not found or URL list is empty.
fn pick_httpload_preset(
    preset_name: &str,
    config_presets: &std::collections::HashMap<String, Vec<String>>,
) -> anyhow::Result<String> {
    let presets = merge_presets(config_presets);

    let urls = presets.get(preset_name).ok_or_else(|| {
        anyhow::anyhow!(
            "httpload preset '{}' not found. Available: {}",
            preset_name,
            presets.keys().cloned().collect::<Vec<_>>().join(", ")
        )
    })?;

    if urls.is_empty() {
        anyhow::bail!("httpload preset '{}' has empty URL list", preset_name);
    }

    let idx = fastrand::usize(..urls.len());
    Ok(urls[idx].clone())
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "dping=info".into()),
        )
        .with_target(false)
        .init();

    let cli = Cli::parse();

    // Config file priority: CLI -c > env DPING_CLI_CONF > none
    let config_path = cli.config.clone().or_else(|| {
        std::env::var("DPING_CLI_CONF")
            .ok()
            .filter(|p| !p.is_empty() && std::path::Path::new(p).exists())
    });
    if let Some(path) = &config_path {
        tracing::debug!("Loading config from: {}", path);
    }

    // Load client config file if specified
    let client_config: Option<dping::config::ClientConfig> = if let Some(path) = &config_path {
        match std::fs::read_to_string(path) {
            Ok(content) => {
                // Parse to a generic Value first so we can expand YAML merge keys
                // (`<<`), which `serde_yaml` does not handle natively. This lets the
                // config factor out shared blocks via anchors, e.g.
                // `<<: *endpoint` / `<<: [ *endpoint, *encrypt ]`.
                match serde_yaml::from_str::<serde_yaml::Value>(&content) {
                    Ok(mut value) => {
                        apply_merge_keys(&mut value);
                        // Try parsing as full config wrapper, then as direct ClientConfig
                        match serde_yaml::from_value::<dping::config::Config>(value.clone()) {
                            Ok(dping::config::Config::Client { client }) => Some(*client),
                            Ok(dping::config::Config::Server { .. }) => {
                                eprintln!(
                                    "Warning: config file appears to be a server config, ignoring"
                                );
                                None
                            }
                            Err(_) => {
                                // Try direct client config
                                serde_yaml::from_value::<dping::config::ClientConfig>(value).ok()
                            }
                        }
                    }
                    Err(e) => {
                        eprintln!("Warning: failed to parse config '{}': {}", path, e);
                        None
                    }
                }
            }
            Err(e) => {
                eprintln!("Warning: failed to read config '{}': {}", path, e);
                None
            }
        }
    } else {
        None
    };

    match cli.command {
        Commands::Probe(args) => {
            let cfg_probe = client_config.as_ref().map(|c| &c.probe);

            // Flatten subcommand form (if any) into type-specific params.
            // Priority: subcommand > legacy --type/--target flags > config > default.
            let sub = args.probe_type.as_ref().map(|st| match st {
                ProbeType::Ping(a) => ProbeSubParams {
                    ping_mode: a.ping_mode.clone(),
                    ..ProbeSubParams::new("ping", a.target.clone())
                },
                ProbeType::Tcping(a) => ProbeSubParams {
                    port: a.port,
                    tcping_mode: a.tcping_mode.clone(),
                    ..ProbeSubParams::new("tcping", a.target.clone())
                },
                ProbeType::Httping(a) => ProbeSubParams {
                    port: a.port,
                    method: a.method.clone(),
                    http_domain: a.http_domain.clone(),
                    path: a.path.clone(),
                    ua: a.ua.clone(),
                    ssl: a.ssl,
                    ..ProbeSubParams::new("httping", a.target.clone())
                },
                ProbeType::Httpcheck(a) => ProbeSubParams {
                    port: a.port,
                    method: a.method.clone(),
                    http_domain: a.http_domain.clone(),
                    path: a.path.clone(),
                    ua: a.ua.clone(),
                    ssl: a.ssl,
                    ..ProbeSubParams::new("httpcheck", a.target.clone())
                },
                ProbeType::Dns(a) => ProbeSubParams {
                    qtype: a.qtype.clone(),
                    dns: a.dns.clone(),
                    ..ProbeSubParams::new("dns", a.target.clone())
                },
                ProbeType::Mtr(a) => ProbeSubParams {
                    port: a.port,
                    ..ProbeSubParams::new("mtr", a.target.clone())
                },
                ProbeType::Sslinfo(a) => ProbeSubParams {
                    port: a.port,
                    ..ProbeSubParams::new("sslinfo", a.target.clone())
                },
                ProbeType::Httpload(a) => ProbeSubParams {
                    port: a.port,
                    load_type: a.load_type.clone(),
                    coroutine: a.coroutine,
                    ua: a.ua.clone(),
                    httpload_preset: a.httpload_preset.clone(),
                    ..ProbeSubParams::new("httpload", a.target.clone())
                },
            });

            // Reject explicitly empty endpoint values (e.g. `--endpoint ""`, trailing comma)
            if args.endpoint.iter().any(|e| e.trim().is_empty()) {
                anyhow::bail!(
                    "--endpoint contains an empty value (empty string or trailing comma)"
                );
            }

            // Resolve endpoints: CLI > config > default
            let (raw_endpoints, tags_filter) = resolve_endpoints(
                &args.endpoint,
                cfg_probe.map(|c| c.endpoint.as_slice()),
                args.tags.as_deref().unwrap_or(&[]),
                cfg_probe.map(|c| c.tags.as_slice()),
                6666,
            );

            // Parse endpoints using public method (supports addr|tags|label format)
            let parsed = dping::parse_endpoints(&raw_endpoints, 6666);
            let filtered = dping::filter_by_tags(&parsed, &tags_filter);

            if filtered.is_empty() {
                anyhow::bail!(
                    "No endpoint available after tag filtering (tags: [{}]). \
                     Specify --endpoint or set probe.endpoint in the config file.",
                    tags_filter.join(", ")
                );
            }

            let (endpoints, labels): (Vec<String>, Vec<String>) = filtered
                .iter()
                .map(|ep| (ep.addr.clone(), ep.label.clone()))
                .unzip();

            // Resolve probe type: subcommand > --type > config > default
            let probe_type_str = match (&sub, &args.r#type) {
                (Some(s), _) => s.type_name.to_string(),
                (None, Some(t)) => t.clone(),
                (None, None) => cfg_probe
                    .map(|c| c.r#type.clone())
                    .unwrap_or_else(|| "ping".into()),
            };
            let probe_type = clamp_enum(Some(&probe_type_str), PROBE_TYPES, "ping").to_string();

            let sequence = args
                .sequence
                .clone()
                .or_else(|| cfg_probe.map(|c| c.sequence.clone()))
                .unwrap_or_else(|| "order".into());

            let target = {
                // Priority: subcommand positional > --target > config target
                // > httpload preset (httpload only) > error
                let cli_target = sub
                    .as_ref()
                    .and_then(|s| s.target.clone())
                    .or_else(|| args.target.clone())
                    .filter(|t| !t.trim().is_empty());
                let cfg_target = cfg_probe
                    .and_then(|c| c.target.clone())
                    .filter(|t| !t.trim().is_empty());

                match cli_target.or(cfg_target) {
                    Some(t) => t,
                    None if probe_type == "httpload" => {
                        // No explicit target: use httpload preset
                        let preset_name = sub
                            .as_ref()
                            .and_then(|s| s.httpload_preset.clone())
                            .or_else(|| args.httpload_preset.clone())
                            .unwrap_or_else(|| "cn".into());
                        let config_presets = cfg_probe
                            .map(|c| c.httpload_preset.clone())
                            .unwrap_or_default();
                        pick_httpload_preset(&preset_name, &config_presets)?
                    }
                    None => anyhow::bail!(
                        "Missing target. Provide it as a positional argument, e.g. \
                         `dping-cli probe {} <target>` (or legacy --target, \
                         or probe.target in the config file).",
                        probe_type
                    ),
                }
            };

            // Get encryption key from CLI args or config file
            let enc_key = args.enc.clone().or_else(|| {
                client_config
                    .as_ref()
                    .and_then(|c| c.probe.encrypt.key.clone())
            });

            // Determine request method: if encryption is enabled, force POST
            let use_encryption = enc_key.is_some();
            let request_method_str = args
                .request_method
                .clone()
                .or_else(|| cfg_probe.and_then(|c| c.request_method.clone()))
                .unwrap_or_else(|| "GET".into());
            let request_method = if use_encryption {
                "POST".to_string()
            } else {
                parse_method(Some(&request_method_str))
            };

            // Resolve view mode: CLI > config > default
            let view = args
                .view
                .clone()
                .or_else(|| cfg_probe.and_then(|c| c.view.clone()))
                .unwrap_or_else(|| "simple".into());

            // Build resolved ProbeArgs for build_probe_query.
            // Type-specific params: subcommand > legacy flag > config > default.
            // Common params (inet/timeout/count/interval/...) are clap-global, so
            // args.* already holds values given before or after the subcommand.
            let sub_p = sub.as_ref();
            let resolved_args = crate::ProbeArgs {
                probe_type: None,
                endpoint: args.endpoint.clone(),
                r#type: Some(probe_type.clone()),
                target: Some(target.clone()),
                port: sub_p
                    .and_then(|s| s.port)
                    .or(args.port)
                    .or(cfg_probe.and_then(|c| c.port)),
                inet: args
                    .inet
                    .clone()
                    .or_else(|| cfg_probe.and_then(|c| c.inet.clone())),
                timeout: args.timeout.or(cfg_probe.and_then(|c| c.timeout)),
                count: args.count.or(cfg_probe.and_then(|c| c.count)),
                interval: args.interval.or(cfg_probe.and_then(|c| c.interval)),
                sequence: Some(sequence.clone()),
                tcping_mode: sub_p
                    .and_then(|s| s.tcping_mode.clone())
                    .or_else(|| args.tcping_mode.clone())
                    .or_else(|| cfg_probe.and_then(|c| c.tcping_mode.clone())),
                ping_mode: sub_p
                    .and_then(|s| s.ping_mode.clone())
                    .or_else(|| args.ping_mode.clone())
                    .or_else(|| cfg_probe.and_then(|c| c.ping_mode.clone())),
                method: sub_p
                    .and_then(|s| s.method.clone())
                    .or_else(|| args.method.clone())
                    .or_else(|| cfg_probe.and_then(|c| c.method.clone())),
                http_domain: sub_p
                    .and_then(|s| s.http_domain.clone())
                    .or_else(|| args.http_domain.clone())
                    .or_else(|| cfg_probe.and_then(|c| c.http_domain.clone())),
                path: sub_p
                    .and_then(|s| s.path.clone())
                    .or_else(|| args.path.clone())
                    .or_else(|| cfg_probe.and_then(|c| c.path.clone())),
                ua: sub_p
                    .and_then(|s| s.ua.clone())
                    .or_else(|| args.ua.clone())
                    .or_else(|| cfg_probe.and_then(|c| c.ua.clone())),
                ssl: sub_p
                    .and_then(|s| s.ssl)
                    .or(args.ssl)
                    .or(cfg_probe.and_then(|c| c.ssl)),
                qtype: sub_p
                    .and_then(|s| s.qtype.clone())
                    .or_else(|| args.qtype.clone())
                    .or_else(|| cfg_probe.and_then(|c| c.qtype.clone())),
                dns: sub_p
                    .and_then(|s| s.dns.clone())
                    .or_else(|| args.dns.clone())
                    .or_else(|| cfg_probe.and_then(|c| c.dns.clone())),
                load_type: sub_p
                    .and_then(|s| s.load_type.clone())
                    .or_else(|| args.load_type.clone()),
                coroutine: sub_p.and_then(|s| s.coroutine).or(args.coroutine),
                httpload_preset: sub_p
                    .and_then(|s| s.httpload_preset.clone())
                    .or_else(|| args.httpload_preset.clone()),
                tags: args.tags.clone(),
                enc: args.enc.clone(),
                request_method: Some(request_method.clone()),
                view: Some(view.clone()),
                debug: args.debug,
            };

            let query_params = client::build_probe_query(&resolved_args);
            let results = if sequence == "parallel" {
                client::probe_parallel(
                    &endpoints,
                    &query_params,
                    enc_key.as_deref(),
                    &request_method,
                    args.debug,
                )
                .await?
            } else {
                client::probe_sequential(
                    &endpoints,
                    &query_params,
                    enc_key.as_deref(),
                    &request_method,
                    args.debug,
                )
                .await?
            };

            // Render results based on view mode
            match view.as_str() {
                "json" => tui::render_json_results(&labels, &endpoints, &results)?,
                "tui" => tui::render_probe_results(&probe_type, &target, &labels, &results)?,
                _ => tui::render_simple_results(&probe_type, &target, &labels, &results)?,
            }
        }
        Commands::Speedtest(args) => {
            let cfg_speedtest = client_config.as_ref().map(|c| &c.speedtest);

            // Resolve endpoints: CLI > config > default
            let (raw_endpoints, tags_filter) = resolve_endpoints(
                &args.endpoint,
                cfg_speedtest.map(|c| c.endpoint.as_slice()),
                args.tags.as_deref().unwrap_or(&[]),
                cfg_speedtest.map(|c| c.tags.as_slice()),
                6667,
            );

            // Parse and filter endpoints by tags
            let parsed = dping::parse_endpoints(&raw_endpoints, 6667);
            let filtered = dping::filter_by_tags(&parsed, &tags_filter);

            let endpoints: Vec<String> = filtered.iter().map(|ep| ep.addr.clone()).collect();
            let labels: Vec<String> = filtered.iter().map(|ep| ep.label.clone()).collect();

            // Resolve all params: CLI > config > default
            let mode = args
                .mode
                .clone()
                .or_else(|| cfg_speedtest.map(|c| c.mode.clone()))
                .unwrap_or_else(|| "tcp".into());
            let bidir = args
                .bidir
                .clone()
                .or_else(|| cfg_speedtest.map(|c| c.bidir.clone()))
                .unwrap_or_else(|| "dl".into());
            let dl_concurrency = args
                .dl_concurrency
                .or_else(|| cfg_speedtest.map(|c| c.dl_concurrency))
                .unwrap_or(5);
            let ul_concurrency = args
                .ul_concurrency
                .or_else(|| cfg_speedtest.map(|c| c.ul_concurrency))
                .unwrap_or(5);
            let dl_timeout = args
                .dl_timeout
                .or_else(|| cfg_speedtest.map(|c| c.dl_timeout))
                .unwrap_or(10);
            let ul_timeout = args
                .ul_timeout
                .or_else(|| cfg_speedtest.map(|c| c.ul_timeout))
                .unwrap_or(10);
            let sequence = args
                .sequence
                .clone()
                .or_else(|| cfg_speedtest.map(|c| c.sequence.clone()))
                .unwrap_or_else(|| "order".into());
            let inet = args
                .inet
                .clone()
                .or_else(|| cfg_speedtest.and_then(|c| c.inet.clone()));
            let data = args
                .data
                .clone()
                .or_else(|| cfg_speedtest.map(|c| c.data.clone()))
                .unwrap_or_else(|| "random".to_string());

            // Build resolved SpeedtestArgs for run_speedtest
            let resolved_args = crate::SpeedtestArgs {
                endpoint: args.endpoint.clone(),
                mode: Some(mode.clone()),
                bidir: Some(bidir.clone()),
                dl_concurrency: Some(dl_concurrency),
                ul_concurrency: Some(ul_concurrency),
                dl_timeout: Some(dl_timeout),
                ul_timeout: Some(ul_timeout),
                sequence: Some(sequence),
                inet: args.inet.clone(),
                data: args.data.clone(),
                tags: args.tags.clone(),
                tcp_packet_size: args.tcp_packet_size.clone(),
                udp_packet_size: args.udp_packet_size.clone(),
                debug: args.debug,
            };

            // Resolve speedtest socket params: CLI > config > default
            let params = {
                use bytesize::ByteSize;
                use dping::config::{
                    SpeedtestParams, DEFAULT_TCP_PACKET_SIZE, DEFAULT_UDP_PACKET_SIZE,
                };

                let cfg_tweak = cfg_speedtest.map(|c| &c.tweak);

                let tcp_packet_size = args
                    .tcp_packet_size
                    .as_deref()
                    .and_then(|s| s.parse::<ByteSize>().ok())
                    .or_else(|| cfg_tweak.and_then(|t| t.tcp_packet_size))
                    .map(|s| s.as_u64() as usize)
                    .unwrap_or(DEFAULT_TCP_PACKET_SIZE);

                let udp_packet_size = args
                    .udp_packet_size
                    .as_deref()
                    .and_then(|s| s.parse::<ByteSize>().ok())
                    .or_else(|| cfg_tweak.and_then(|t| t.udp_packet_size))
                    .map(|s| s.as_u64() as usize)
                    .unwrap_or(DEFAULT_UDP_PACKET_SIZE);

                // Buffer sizes come from config only (no CLI override)
                let tcp_recv_buffer = cfg_tweak
                    .and_then(|t| t.tcp_recv_buffer)
                    .map(|s| s.as_u64() as usize);
                let tcp_send_buffer = cfg_tweak
                    .and_then(|t| t.tcp_send_buffer)
                    .map(|s| s.as_u64() as usize);
                let udp_recv_buffer = cfg_tweak
                    .and_then(|t| t.udp_recv_buffer)
                    .map(|s| s.as_u64() as usize);
                let udp_send_buffer = cfg_tweak
                    .and_then(|t| t.udp_send_buffer)
                    .map(|s| s.as_u64() as usize);
                let tcp_nodelay = cfg_tweak.and_then(|t| t.tcp_nodelay).unwrap_or(true);

                SpeedtestParams {
                    tcp_packet_size,
                    udp_packet_size,
                    tcp_recv_buffer,
                    tcp_send_buffer,
                    udp_recv_buffer,
                    udp_send_buffer,
                    tcp_nodelay,
                }
            };

            if args.debug {
                tracing::info!("[config] mode={} bidir={} dl/ul_conc={}/{} dl/ul_timeout={}/{}s data={} inet={:?}",
                    mode, bidir, dl_concurrency, ul_concurrency, dl_timeout, ul_timeout, data, inet);
            }

            let results = client::run_speedtest(
                &endpoints,
                &resolved_args,
                &params,
                inet.as_deref(),
                args.debug,
            )
            .await?;
            tui::render_speedtest_results(&labels, &results, &resolved_args)?;
        }
        Commands::Unlock(args) => {
            // --list-platform: print platform list and exit
            if args.list_platform {
                dping::unlock_platforms::print_platform_list();
                return Ok(());
            }

            let cfg_unlock = client_config.as_ref().map(|c| &c.unlock);

            // Resolve endpoints: CLI > config > default
            let (raw_endpoints, tags_filter) = resolve_endpoints(
                &args.endpoint,
                cfg_unlock.map(|c| c.endpoint.as_slice()),
                args.tags.as_deref().unwrap_or(&[]),
                cfg_unlock.map(|c| c.tags.as_slice()),
                6666,
            );

            // Parse endpoints and filter by tags
            let parsed = dping::parse_endpoints(&raw_endpoints, 6666);
            let filtered = dping::filter_by_tags(&parsed, &tags_filter);

            let endpoints: Vec<String> = filtered.iter().map(|ep| ep.addr.clone()).collect();
            let labels: Vec<String> = filtered.iter().map(|ep| ep.label.clone()).collect();

            // Get encryption key: CLI > config > probe config
            let enc_key = args
                .enc
                .clone()
                .or_else(|| cfg_unlock.and_then(|c| c.enc.clone()))
                .or_else(|| {
                    client_config
                        .as_ref()
                        .and_then(|c| c.probe.encrypt.key.clone())
                });

            // Determine request method: if encryption is enabled, force POST
            let use_encryption = enc_key.is_some();
            let request_method = if use_encryption { "POST" } else { "GET" };

            // Resolve view mode: CLI > config > default
            let view = args
                .view
                .clone()
                .or_else(|| cfg_unlock.and_then(|c| c.view.clone()))
                .unwrap_or_else(|| "simple".into());

            // Build unlock parameters: CLI > config > default
            let coroutine = args
                .coroutine
                .or_else(|| cfg_unlock.map(|c| c.coroutine))
                .unwrap_or(10)
                .clamp(1, 100);
            let timeout = args
                .timeout
                .or_else(|| cfg_unlock.map(|c| c.timeout))
                .unwrap_or(15)
                .clamp(5, 300);

            // Build platforms list with deduplication
            // CLI --platform and --platform-group override config; if both empty, use config
            let cli_platforms: Vec<String> = if let Some(platform_str) = &args.platform {
                platform_str
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect()
            } else {
                Vec::new()
            };
            let cli_groups: Vec<String> = if let Some(group_str) = &args.platform_group {
                group_str
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect()
            } else {
                Vec::new()
            };

            let (platforms, platform_groups) =
                if !cli_platforms.is_empty() || !cli_groups.is_empty() {
                    // CLI overrides config
                    (cli_platforms, cli_groups)
                } else if let Some(cfg) = cfg_unlock {
                    // Use config values
                    (cfg.platforms.clone(), cfg.platforms_groups.clone())
                } else {
                    (Vec::new(), Vec::new())
                };

            // Resolve and deduplicate platforms with validation
            let (resolved_platforms, invalid_platforms) =
                if platforms.is_empty() && platform_groups.is_empty() {
                    (dping::get_unlock_supported_platforms(), Vec::new())
                } else {
                    dping::resolve_unlock_platforms(&platforms, &platform_groups)
                };

            // Warn about invalid platform names with suggestions
            if !invalid_platforms.is_empty() {
                for invalid in &invalid_platforms {
                    let suggestions = dping::unlock_platforms::find_similar_platforms(invalid);
                    if suggestions.is_empty() {
                        eprintln!("Warning: unknown platform '{}'", invalid);
                    } else {
                        eprintln!(
                            "Warning: unknown platform '{}'. Did you mean: {}?",
                            invalid,
                            suggestions.join(", ")
                        );
                    }
                }
                eprintln!("Use --list-platform to see all supported platforms.");
            }

            if resolved_platforms.is_empty() {
                eprintln!("No platforms to check. Use --platform or --platform-group to specify.");
                return Ok(());
            }

            // Build query string with proper URL encoding
            let platforms_encoded = resolved_platforms
                .iter()
                .map(|p| url::form_urlencoded::byte_serialize(p.as_bytes()).collect::<String>())
                .collect::<Vec<_>>()
                .join(",");

            let mut query_parts = vec![
                "type=unlock".to_string(),
                format!("platforms={}", platforms_encoded),
                format!("coroutine={}", coroutine),
                format!("timeout={}", timeout),
            ];

            // Region: CLI > config
            let region_str = args.region.clone().or_else(|| {
                cfg_unlock.and_then(|c| {
                    if c.regeions.is_empty() {
                        None
                    } else {
                        Some(c.regeions.join(","))
                    }
                })
            });
            if let Some(region) = &region_str {
                let region_encoded: String =
                    url::form_urlencoded::byte_serialize(region.as_bytes()).collect();
                query_parts.push(format!("regeions={}", region_encoded));
            }

            let query_string = query_parts.join("&");

            let results = client::probe_parallel(
                &endpoints,
                &query_string,
                enc_key.as_deref(),
                request_method,
                args.debug,
            )
            .await?;

            // Render results
            match view.as_str() {
                "json" => tui::render_json_results(&labels, &endpoints, &results)?,
                "tui" => tui::render_unlock_results(&labels, &results)?,
                _ => tui::render_simple_unlock_results(&labels, &results)?,
            }
        }
        Commands::Shell(args) => {
            // Resolve endpoints: CLI > config (uses probe endpoints) > default
            let cfg_probe = client_config.as_ref().map(|c| &c.probe);
            let (raw_endpoints, tags_filter) = resolve_endpoints(
                &args.endpoint,
                cfg_probe.map(|c| c.endpoint.as_slice()),
                args.tags.as_deref().unwrap_or(&[]),
                None, // Shell uses probe endpoints but no config tags
                6666,
            );

            // Parse endpoints and filter by tags
            let parsed = dping::parse_endpoints(&raw_endpoints, 6666);
            let filtered = dping::filter_by_tags(&parsed, &tags_filter);

            let endpoints: Vec<String> = filtered.iter().map(|ep| ep.addr.clone()).collect();
            let labels: Vec<String> = filtered.iter().map(|ep| ep.label.clone()).collect();

            // Get encryption key: CLI > config
            let enc_key = args.enc.clone().or_else(|| {
                client_config
                    .as_ref()
                    .and_then(|c| c.probe.encrypt.key.clone())
            });

            // Determine request method: if encryption is enabled, force POST
            let use_encryption = enc_key.is_some();
            let request_method = if use_encryption { "POST" } else { "GET" };

            // Resolve view mode: CLI > config > default
            let view = args.view.clone().unwrap_or_else(|| "simple".into());

            // Build query string
            let command_encoded: String =
                url::form_urlencoded::byte_serialize(args.command.as_bytes()).collect();
            let query_string = format!("command={}", command_encoded);

            let results = client::probe_parallel(
                &endpoints,
                &query_string,
                enc_key.as_deref(),
                request_method,
                args.debug,
            )
            .await?;

            // Render results
            match view.as_str() {
                "json" => tui::render_json_results(&labels, &endpoints, &results)?,
                "tui" => tui::render_shell_results(&labels, &results)?,
                _ => tui::render_simple_shell_results(&labels, &results)?,
            }
        }
        Commands::Remote(args) => {
            let cfg_remote = client_config.as_ref().map(|c| &c.remote);

            match args.action {
                RemoteAction::Get {
                    source,
                    dest,
                    endpoint,
                    tags,
                    selector,
                    concurrency: _,
                    silent,
                    debug,
                    enc,
                } => {
                    // Resolve endpoints: CLI > config > default
                    let cfg_get = cfg_remote.map(|c| &c.get);
                    let (raw_endpoints, tags_filter) = resolve_endpoints(
                        &endpoint,
                        cfg_get.map(|c| c.endpoint.as_slice()),
                        &tags,
                        cfg_get.map(|c| c.tags.as_slice()),
                        6666,
                    );

                    // Parse and filter by tags
                    let parsed = dping::parse_endpoints(&raw_endpoints, 6666);
                    let filtered = dping::filter_by_tags(&parsed, &tags_filter);

                    if filtered.is_empty() {
                        anyhow::bail!("No endpoints available after tag filtering");
                    }

                    // Select endpoint
                    let sel = selector
                        .clone()
                        .or_else(|| cfg_get.map(|c| c.selector.clone()))
                        .unwrap_or_else(|| "random".to_string());

                    let selected = match sel.as_str() {
                        "order" => &filtered[0],
                        _ => {
                            let idx = fastrand::usize(..filtered.len());
                            &filtered[idx]
                        }
                    };

                    // Resolve source: CLI > config > error
                    let src = source
                        .clone()
                        .or_else(|| cfg_remote.and_then(|c| c.get.src_path.clone()))
                        .ok_or_else(|| {
                            anyhow::anyhow!(
                                "Missing source: provide as argument or set src-path in config"
                            )
                        })?;

                    // Resolve dest: CLI > config > error
                    let dst = dest.clone()
                        .or_else(|| cfg_remote.and_then(|c| c.get.dst_path.clone()))
                        .ok_or_else(|| anyhow::anyhow!("Missing destination: provide as argument or set dst-path in config"))?;

                    if debug {
                        eprintln!(
                            "[debug] selected endpoint: {} ({})",
                            selected.addr, selected.label
                        );
                    }
                    let enc_key = enc.clone().or_else(|| {
                        client_config
                            .as_ref()
                            .and_then(|c| c.probe.encrypt.key.clone())
                    });
                    remote::download(
                        &selected.addr,
                        &src,
                        &dst,
                        enc_key.as_deref(),
                        silent,
                        debug,
                    )
                    .await?;
                }
                RemoteAction::Put {
                    source,
                    dest,
                    endpoint,
                    tags,
                    selector: _,
                    sequence,
                    silent,
                    debug,
                    enc,
                } => {
                    // Resolve endpoints: CLI > config > default
                    let cfg_put = cfg_remote.map(|c| &c.put);
                    let (raw_endpoints, tags_filter) = resolve_endpoints(
                        &endpoint,
                        cfg_put.map(|c| c.endpoint.as_slice()),
                        &tags,
                        cfg_put.map(|c| c.tags.as_slice()),
                        6666,
                    );

                    // Parse and filter by tags
                    let parsed = dping::parse_endpoints(&raw_endpoints, 6666);
                    let filtered = dping::filter_by_tags(&parsed, &tags_filter);

                    if filtered.is_empty() {
                        anyhow::bail!("No endpoints available after tag filtering");
                    }

                    // Resolve sequence: CLI > config > default
                    let seq = sequence
                        .clone()
                        .or_else(|| cfg_put.map(|c| c.sequence.clone()))
                        .unwrap_or_else(|| "parallel".to_string());

                    // Resolve paths: CLI > config > error
                    let src_path = source
                        .clone()
                        .or_else(|| cfg_put.and_then(|c| c.src_path.clone()))
                        .ok_or_else(|| {
                            anyhow::anyhow!(
                                "Missing source: provide as argument or set src-path in config"
                            )
                        })?;
                    let dst_path = dest.clone()
                        .or_else(|| cfg_put.and_then(|c| c.dst_path.clone()))
                        .ok_or_else(|| anyhow::anyhow!("Missing destination: provide as argument or set dst-path in config"))?;

                    // Resolve encryption key (CLI > probe config)
                    let enc_key = enc.clone().or_else(|| {
                        client_config
                            .as_ref()
                            .and_then(|c| c.probe.encrypt.key.clone())
                    });
                    // Upload based on sequence mode
                    match seq.as_str() {
                        "order" => {
                            // Sequential upload to each endpoint
                            for ep in &filtered {
                                if debug {
                                    eprintln!("[debug] uploading to: {} ({})", ep.addr, ep.label);
                                }
                                remote::upload(
                                    &ep.addr,
                                    &src_path,
                                    &dst_path,
                                    enc_key.as_deref(),
                                    silent,
                                    debug,
                                )
                                .await?;
                            }
                        }
                        _ => {
                            // Parallel upload to all endpoints
                            let mut handles = Vec::new();
                            for ep in &filtered {
                                let addr = ep.addr.clone();
                                let label = ep.label.clone();
                                let src = src_path.clone();
                                let dst = dst_path.clone();
                                let enc_key_for_closure = enc_key.clone();
                                handles.push(tokio::spawn(async move {
                                    if debug {
                                        eprintln!("[debug] uploading to: {} ({})", addr, label);
                                    }
                                    remote::upload(
                                        &addr,
                                        &src,
                                        &dst,
                                        enc_key_for_closure.as_deref(),
                                        silent,
                                        debug,
                                    )
                                    .await
                                }));
                            }
                            // Wait for all uploads to complete, collecting errors
                            // instead of aborting on the first failure.
                            let mut errors = Vec::new();
                            for handle in handles {
                                match handle.await {
                                    Ok(Ok(_)) => {}
                                    Ok(Err(e)) => errors.push(e.to_string()),
                                    Err(e) => errors.push(format!("task join error: {}", e)),
                                }
                            }
                            if !errors.is_empty() {
                                eprintln!("[warn] {} upload(s) failed:", errors.len());
                                for e in &errors {
                                    eprintln!("  - {}", e);
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    Ok(())
}
