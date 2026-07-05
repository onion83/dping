mod tui;
mod client;

use clap::{Parser, Subcommand};
use dping::params::*;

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
    /// Run network probes (ping, tcping, httping, httpcheck, dns, mtr, sslinfo)
    Probe(Box<ProbeArgs>),
    /// Run speedtest
    Speedtest(SpeedtestArgs),
    /// Run media unlock detection
    Unlock(UnlockArgs),
    /// Execute shell command on remote servers
    Shell(ShellArgs),
}

#[derive(Parser, Debug)]
struct ProbeArgs {
    /// Probe server endpoint(s) (comma separated)
    #[arg(long, value_delimiter = ',')]
    endpoint: Vec<String>,

    /// Probe type: ping, tcping, httping, httpcheck, dns, mtr, sslinfo
    #[arg(long)]
    r#type: Option<String>,

    /// Target (hostname, IP, or URL)
    #[arg(long)]
    target: Option<String>,

    /// Port number (default: 80)
    #[arg(long)]
    port: Option<u16>,

    /// IP version: ipv4, ipv6, or auto
    #[arg(long)]
    inet: Option<String>,

    /// Timeout in milliseconds (default: 1000)
    #[arg(long)]
    timeout: Option<u64>,

    /// Number of probes (default: 10)
    #[arg(long)]
    count: Option<u32>,

    /// Interval between probes in ms (default: 500)
    #[arg(long)]
    interval: Option<u64>,

    /// Execution order: order or parallel
    #[arg(long)]
    sequence: Option<String>,

    /// TCP mode for tcping: syn or full (default: full)
    #[arg(long)]
    tcping_mode: Option<String>,

    /// Ping mode: os (system ping command) or native (raw ICMP, requires root) (default: native)
    #[arg(long)]
    ping_mode: Option<String>,

    /// HTTP method (httping only): GET or POST
    #[arg(long)]
    method: Option<String>,

    /// HTTP domain for Host header (httping only)
    #[arg(long)]
    http_domain: Option<String>,

    /// HTTP path (httping only)
    #[arg(long)]
    path: Option<String>,

    /// User agent preset: chrome, safari, ie
    #[arg(long)]
    ua: Option<String>,

    /// Use SSL/TLS (httping only)
    #[arg(long)]
    ssl: Option<bool>,

    /// DNS query type (dns only)
    #[arg(long)]
    qtype: Option<String>,

    /// DNS server address (dns only)
    #[arg(long)]
    dns: Option<String>,

    /// Load type for httpload: download or upload (default: download)
    #[arg(long)]
    load_type: Option<String>,

    /// Concurrent connections for httpload (default: 5)
    #[arg(long)]
    coroutine: Option<u32>,

    /// Httpload preset URLs: cn (domestic, default) or cb (overseas)
    #[arg(long)]
    httpload_preset: Option<String>,

    /// Filter endpoints by tags (comma-separated, AND logic)
    #[arg(long, value_delimiter = ',')]
    tags: Option<Vec<String>>,

    /// Encryption key for secure communication (optional)
    #[arg(long)]
    enc: Option<String>,

    /// Request method for probe API: get or post (forced to post when encryption is enabled)
    #[arg(long = "request-method")]
    request_method: Option<String>,

    /// View mode: simple (default), tui, or json
    #[arg(long)]
    view: Option<String>,

    /// Enable debug output (print request/response details)
    #[arg(long)]
    debug: bool,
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

/// Built-in httpload preset URLs (used as base, merged with config file presets)
fn builtin_httpload_presets() -> std::collections::HashMap<String, Vec<String>> {
    let mut m = std::collections::HashMap::new();
    m.insert("cn".into(), vec![
        "https://issuecdn.baidupcs.com/issue/netdisk/apk/BaiduNetdiskSetup_wap_share.apk".into(),
        "https://wwwstatic.vivo.com.cn/vivoportal/files/resource/funtouch/1651200648928/images/os2-jude-video.mp4".into(),
    ]);
    m.insert("cb".into(), vec![
        "https://cachefly.cachefly.net/100mb.test".into(),
        "https://speed.cloudflare.com/__down?bytes=1000000".into(),
    ]);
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

    let urls = presets.get(preset_name)
        .ok_or_else(|| anyhow::anyhow!(
            "httpload preset '{}' not found. Available: {}",
            preset_name,
            presets.keys().cloned().collect::<Vec<_>>().join(", ")
        ))?;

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
        std::env::var("DPING_CLI_CONF").ok().filter(|p| !p.is_empty() && std::path::Path::new(p).exists())
    });
    if let Some(path) = &config_path {
        tracing::debug!("Loading config from: {}", path);
    }

    // Load client config file if specified
    let client_config: Option<dping::config::ClientConfig> = if let Some(path) = &config_path {
        match std::fs::read_to_string(path) {
            Ok(content) => {
                // Try parsing as full config wrapper, then as direct ClientConfig
                match serde_yaml::from_str::<dping::config::Config>(&content) {
                    Ok(dping::config::Config::Client { client }) => Some(*client),
                    Ok(dping::config::Config::Server { .. }) => {
                        eprintln!("Warning: config file appears to be a server config, ignoring");
                        None
                    }
                    Err(_) => {
                        // Try direct client config
                        serde_yaml::from_str::<dping::config::ClientConfig>(&content).ok()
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

            // Resolve endpoints: CLI > config > default
            let raw_endpoints = if !args.endpoint.is_empty() {
                args.endpoint.clone()
            } else if let Some(cfg) = cfg_probe {
                if !cfg.endpoint.is_empty() {
                    cfg.endpoint.clone()
                } else {
                    vec!["127.0.0.1:6666".to_string()]
                }
            } else {
                vec!["127.0.0.1:6666".to_string()]
            };

            // Parse endpoints using public method (supports addr|tags|label format)
            let parsed = dping::parse_endpoints(&raw_endpoints, 6666);

            // Resolve tags filter: CLI > config > empty
            let tags_filter: Vec<String> = args.tags.clone()
                .or_else(|| cfg_probe.map(|c| c.tags.clone()))
                .unwrap_or_default();

            // Filter endpoints by tags (AND logic)
            let filtered = dping::filter_by_tags(&parsed, &tags_filter);

            let (endpoints, labels): (Vec<String>, Vec<String>) = filtered.iter()
                .map(|ep| (ep.addr.clone(), ep.label.clone()))
                .unzip();

            // Resolve all params: CLI > config > default
            let probe_type_str = args.r#type.clone()
                .or_else(|| cfg_probe.map(|c| c.r#type.clone()))
                .unwrap_or_else(|| "ping".into());
            let probe_type = clamp_enum(Some(&probe_type_str), PROBE_TYPES, "ping").to_string();

            let sequence = args.sequence.clone()
                .or_else(|| cfg_probe.map(|c| c.sequence.clone()))
                .unwrap_or_else(|| "order".into());

            let target = {
                // Priority: CLI --target > config target > httpload preset (httpload only)
                let cli_target = args.target.clone();
                let cfg_target = cfg_probe.and_then(|c| c.target.clone()).filter(|t| !t.is_empty());

                if let Some(t) = cli_target.or(cfg_target) {
                    t
                } else if probe_type == "httpload" {
                    // No explicit target: use httpload preset
                    let preset_name = args.httpload_preset.as_deref().unwrap_or("cn");
                    let config_presets = cfg_probe
                        .map(|c| c.httpload_preset.clone())
                        .unwrap_or_default();
                    pick_httpload_preset(preset_name, &config_presets)?
                } else {
                    String::new()
                }
            };

            // Get encryption key from CLI args or config file
            let enc_key = args.enc.clone()
                .or_else(|| client_config.as_ref().and_then(|c| c.probe.encrypt.key.clone()));

            // Determine request method: if encryption is enabled, force POST
            let use_encryption = enc_key.is_some();
            let request_method_str = args.request_method.clone()
                .or_else(|| cfg_probe.and_then(|c| c.request_method.clone()))
                .unwrap_or_else(|| "GET".into());
            let request_method = if use_encryption {
                "POST".to_string()
            } else {
                parse_method(Some(&request_method_str))
            };

            // Resolve view mode: CLI > config > default
            let view = args.view.clone()
                .or_else(|| cfg_probe.and_then(|c| c.view.clone()))
                .unwrap_or_else(|| "simple".into());

            // Build resolved ProbeArgs for build_probe_query
            let resolved_args = crate::ProbeArgs {
                endpoint: args.endpoint.clone(),
                r#type: Some(probe_type.clone()),
                target: Some(target.clone()),
                port: args.port.or(cfg_probe.and_then(|c| c.port)),
                inet: args.inet.clone().or_else(|| cfg_probe.and_then(|c| c.inet.clone())),
                timeout: args.timeout.or(cfg_probe.and_then(|c| c.timeout)),
                count: args.count.or(cfg_probe.and_then(|c| c.count)),
                interval: args.interval.or(cfg_probe.and_then(|c| c.interval)),
                sequence: Some(sequence.clone()),
                tcping_mode: args.tcping_mode.clone().or_else(|| cfg_probe.and_then(|c| c.tcping_mode.clone())),
                ping_mode: args.ping_mode.clone().or_else(|| cfg_probe.and_then(|c| c.ping_mode.clone())),
                method: args.method.clone().or_else(|| cfg_probe.and_then(|c| c.method.clone())),
                http_domain: args.http_domain.clone().or_else(|| cfg_probe.and_then(|c| c.http_domain.clone())),
                path: args.path.clone().or_else(|| cfg_probe.and_then(|c| c.path.clone())),
                ua: args.ua.clone().or_else(|| cfg_probe.and_then(|c| c.ua.clone())),
                ssl: args.ssl.or(cfg_probe.and_then(|c| c.ssl)),
                qtype: args.qtype.clone().or_else(|| cfg_probe.and_then(|c| c.qtype.clone())),
                dns: args.dns.clone().or_else(|| cfg_probe.and_then(|c| c.dns.clone())),
                load_type: args.load_type.clone(),
                coroutine: args.coroutine,
                httpload_preset: args.httpload_preset.clone(),
                tags: args.tags.clone(),
                enc: args.enc.clone(),
                request_method: Some(request_method.clone()),
                view: Some(view.clone()),
                debug: args.debug,
            };

            let query_params = client::build_probe_query(&resolved_args);
            let results = if sequence == "parallel" {
                client::probe_parallel(&endpoints, &query_params, enc_key.as_deref(), &request_method, args.debug).await?
            } else {
                client::probe_sequential(&endpoints, &query_params, enc_key.as_deref(), &request_method, args.debug).await?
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
            let raw_endpoints = if !args.endpoint.is_empty() {
                args.endpoint.clone()
            } else if let Some(cfg) = cfg_speedtest {
                if !cfg.endpoint.is_empty() {
                    cfg.endpoint.clone()
                } else {
                    vec!["127.0.0.1:6667".to_string()]
                }
            } else {
                vec!["127.0.0.1:6667".to_string()]
            };

            // Parse and filter endpoints by tags
            let parsed = dping::parse_endpoints(&raw_endpoints, 6667);
            let tags_filter: Vec<String> = args.tags.clone()
                .or_else(|| cfg_speedtest.map(|c| c.tags.clone()))
                .unwrap_or_default();
            let filtered = dping::filter_by_tags(&parsed, &tags_filter);

            let endpoints: Vec<String> = filtered.iter().map(|ep| ep.addr.clone()).collect();
            let labels: Vec<String> = filtered.iter().map(|ep| ep.label.clone()).collect();

            // Resolve all params: CLI > config > default
            let mode = args.mode.clone()
                .or_else(|| cfg_speedtest.map(|c| c.mode.clone()))
                .unwrap_or_else(|| "tcp".into());
            let bidir = args.bidir.clone()
                .or_else(|| cfg_speedtest.map(|c| c.bidir.clone()))
                .unwrap_or_else(|| "dl".into());
            let dl_concurrency = args.dl_concurrency
                .or_else(|| cfg_speedtest.map(|c| c.dl_concurrency))
                .unwrap_or(5);
            let ul_concurrency = args.ul_concurrency
                .or_else(|| cfg_speedtest.map(|c| c.ul_concurrency))
                .unwrap_or(5);
            let dl_timeout = args.dl_timeout
                .or_else(|| cfg_speedtest.map(|c| c.dl_timeout))
                .unwrap_or(10);
            let ul_timeout = args.ul_timeout
                .or_else(|| cfg_speedtest.map(|c| c.ul_timeout))
                .unwrap_or(10);
            let sequence = args.sequence.clone()
                .or_else(|| cfg_speedtest.map(|c| c.sequence.clone()))
                .unwrap_or_else(|| "order".into());
            let inet = args.inet.clone()
                .or_else(|| cfg_speedtest.and_then(|c| c.inet.clone()));
            let data = args.data.clone()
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
                use dping::config::{SpeedtestParams, DEFAULT_TCP_PACKET_SIZE, DEFAULT_UDP_PACKET_SIZE};

                let cfg_tweak = cfg_speedtest.map(|c| &c.tweak);

                let tcp_packet_size = args.tcp_packet_size.as_deref()
                    .and_then(|s| s.parse::<ByteSize>().ok())
                    .or_else(|| cfg_tweak.and_then(|t| t.tcp_packet_size))
                    .map(|s| s.as_u64() as usize)
                    .unwrap_or(DEFAULT_TCP_PACKET_SIZE);

                let udp_packet_size = args.udp_packet_size.as_deref()
                    .and_then(|s| s.parse::<ByteSize>().ok())
                    .or_else(|| cfg_tweak.and_then(|t| t.udp_packet_size))
                    .map(|s| s.as_u64() as usize)
                    .unwrap_or(DEFAULT_UDP_PACKET_SIZE);

                // Buffer sizes come from config only (no CLI override)
                let tcp_recv_buffer = cfg_tweak.and_then(|t| t.tcp_recv_buffer).map(|s| s.as_u64() as usize);
                let tcp_send_buffer = cfg_tweak.and_then(|t| t.tcp_send_buffer).map(|s| s.as_u64() as usize);
                let udp_recv_buffer = cfg_tweak.and_then(|t| t.udp_recv_buffer).map(|s| s.as_u64() as usize);
                let udp_send_buffer = cfg_tweak.and_then(|t| t.udp_send_buffer).map(|s| s.as_u64() as usize);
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

            let results = client::run_speedtest(&endpoints, &resolved_args, &params, inet.as_deref(), &data, args.debug).await?;
            tui::render_speedtest_results(
                &labels, &results, &mode, &bidir,
                dl_concurrency, ul_concurrency,
                dl_timeout, ul_timeout,
            )?;
        }
        Commands::Unlock(args) => {
            // --list-platform: print platform list and exit
            if args.list_platform {
                dping::unlock_platforms::print_platform_list();
                return Ok(());
            }

            let cfg_unlock = client_config.as_ref().map(|c| &c.unlock);

            // Resolve endpoints: CLI > config > default
            let raw_endpoints = if !args.endpoint.is_empty() {
                args.endpoint.clone()
            } else if let Some(cfg) = cfg_unlock {
                if !cfg.endpoint.is_empty() {
                    cfg.endpoint.clone()
                } else {
                    vec!["127.0.0.1:6666".to_string()]
                }
            } else {
                vec!["127.0.0.1:6666".to_string()]
            };

            // Parse endpoints and filter by tags
            let parsed = dping::parse_endpoints(&raw_endpoints, 6666);
            let tags_filter: Vec<String> = args.tags.clone()
                .or_else(|| cfg_unlock.map(|c| c.tags.clone()))
                .unwrap_or_default();
            let filtered = dping::filter_by_tags(&parsed, &tags_filter);

            let endpoints: Vec<String> = filtered.iter().map(|ep| ep.addr.clone()).collect();
            let labels: Vec<String> = filtered.iter().map(|ep| ep.label.clone()).collect();

            // Get encryption key: CLI > config > probe config
            let enc_key = args.enc.clone()
                .or_else(|| cfg_unlock.and_then(|c| c.enc.clone()))
                .or_else(|| client_config.as_ref().and_then(|c| c.probe.encrypt.key.clone()));

            // Determine request method: if encryption is enabled, force POST
            let use_encryption = enc_key.is_some();
            let request_method = if use_encryption { "POST" } else { "GET" };

            // Resolve view mode: CLI > config > default
            let view = args.view.clone()
                .or_else(|| cfg_unlock.and_then(|c| c.view.clone()))
                .unwrap_or_else(|| "simple".into());

            // Build unlock parameters: CLI > config > default
            let coroutine = args.coroutine
                .or_else(|| cfg_unlock.map(|c| c.coroutine))
                .unwrap_or(10)
                .clamp(1, 100);
            let timeout = args.timeout
                .or_else(|| cfg_unlock.map(|c| c.timeout))
                .unwrap_or(15)
                .clamp(5, 300);

            // Build platforms list with deduplication
            // CLI --platform and --platform-group override config; if both empty, use config
            let cli_platforms: Vec<String> = if let Some(platform_str) = &args.platform {
                platform_str.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
            } else {
                Vec::new()
            };
            let cli_groups: Vec<String> = if let Some(group_str) = &args.platform_group {
                group_str.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
            } else {
                Vec::new()
            };

            let (platforms, platform_groups) = if !cli_platforms.is_empty() || !cli_groups.is_empty() {
                // CLI overrides config
                (cli_platforms, cli_groups)
            } else if let Some(cfg) = cfg_unlock {
                // Use config values
                (cfg.platforms.clone(), cfg.platforms_groups.clone())
            } else {
                (Vec::new(), Vec::new())
            };

            // Resolve and deduplicate platforms with validation
            let (resolved_platforms, invalid_platforms) = if platforms.is_empty() && platform_groups.is_empty() {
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
                        eprintln!("Warning: unknown platform '{}'. Did you mean: {}?", 
                            invalid, suggestions.join(", "));
                    }
                }
                eprintln!("Use --list-platform to see all supported platforms.");
            }

            if resolved_platforms.is_empty() {
                eprintln!("No platforms to check. Use --platform or --platform-group to specify.");
                return Ok(());
            }

            // Build query string with proper URL encoding
            let platforms_encoded = resolved_platforms.iter()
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
            let region_str = args.region.clone()
                .or_else(|| cfg_unlock.and_then(|c| {
                    if c.regeions.is_empty() { None } else { Some(c.regeions.join(",")) }
                }));
            if let Some(region) = &region_str {
                let region_encoded: String = url::form_urlencoded::byte_serialize(region.as_bytes()).collect();
                query_parts.push(format!("regeions={}", region_encoded));
            }

            let query_string = query_parts.join("&");

            let results = client::probe_parallel(
                &endpoints,
                &query_string,
                enc_key.as_deref(),
                request_method,
                args.debug,
            ).await?;

            // Render results
            match view.as_str() {
                "json" => tui::render_json_results(&labels, &endpoints, &results)?,
                "tui" => tui::render_unlock_results(&labels, &results)?,
                _ => tui::render_simple_unlock_results(&labels, &results)?,
            }
        }
        Commands::Shell(args) => {
            // Resolve endpoints: CLI > config > default
            let raw_endpoints = if !args.endpoint.is_empty() {
                args.endpoint.clone()
            } else if let Some(cfg) = client_config.as_ref().map(|c| &c.probe) {
                if !cfg.endpoint.is_empty() {
                    cfg.endpoint.clone()
                } else {
                    vec!["127.0.0.1:6666".to_string()]
                }
            } else {
                vec!["127.0.0.1:6666".to_string()]
            };

            // Parse endpoints and filter by tags
            let parsed = dping::parse_endpoints(&raw_endpoints, 6666);
            let tags_filter: Vec<String> = args.tags.clone().unwrap_or_default();
            let filtered = dping::filter_by_tags(&parsed, &tags_filter);

            let endpoints: Vec<String> = filtered.iter().map(|ep| ep.addr.clone()).collect();
            let labels: Vec<String> = filtered.iter().map(|ep| ep.label.clone()).collect();

            // Get encryption key: CLI > config
            let enc_key = args.enc.clone()
                .or_else(|| client_config.as_ref().and_then(|c| c.probe.encrypt.key.clone()));

            // Determine request method: if encryption is enabled, force POST
            let use_encryption = enc_key.is_some();
            let request_method = if use_encryption { "POST" } else { "GET" };

            // Resolve view mode: CLI > config > default
            let view = args.view.clone().unwrap_or_else(|| "simple".into());

            // Build query string
            let command_encoded: String = url::form_urlencoded::byte_serialize(args.command.as_bytes()).collect();
            let query_string = format!("command={}", command_encoded);

            let results = client::probe_parallel(
                &endpoints,
                &query_string,
                enc_key.as_deref(),
                request_method,
                args.debug,
            ).await?;

            // Render results
            match view.as_str() {
                "json" => tui::render_json_results(&labels, &endpoints, &results)?,
                "tui" => tui::render_shell_results(&labels, &results)?,
                _ => tui::render_simple_shell_results(&labels, &results)?,
            }
        }
    }

    Ok(())
}
