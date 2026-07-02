pub mod config;
pub mod crypto;
pub mod endpoint;
pub mod proto;
pub mod env_check;
pub mod stats;
pub mod target;
pub mod params;
pub mod system_tuning;
pub mod unlock_platforms;

/// Get list of all supported unlock platforms (shared between CLI and server)
pub fn get_unlock_supported_platforms() -> Vec<String> {
    unlock_platforms::all_platform_names().iter().map(|s| s.to_string()).collect()
}

/// Resolve platforms from individual names and group names, with deduplication.
/// Returns (resolved_platforms, invalid_names).
pub fn resolve_unlock_platforms(
    platforms: &[String],
    platform_groups: &[String],
) -> (Vec<String>, Vec<String>) {
    unlock_platforms::resolve_platform_groups(platforms, platform_groups)
}

/// Resolve platforms from individual names and group names (legacy API).
/// Invalid platform names are silently ignored.
pub fn resolve_unlock_platforms_compat(
    platforms: &[String],
    platform_groups: &[String],
) -> Vec<String> {
    unlock_platforms::resolve_platform_groups_compat(platforms, platform_groups)
}

// Re-export commonly used types
pub use proto::{ApiResponse, ProbeType, ProbeContent};
pub use config::{Config, ServerConfig, ClientConfig, ProbeServerConfig, UnlockClientConfig, SocketTweak, SpeedtestParams};
pub use target::{ParsedTarget, parse_target};
pub use endpoint::{ParsedEndpoint, parse_endpoint, parse_endpoints, filter_by_tags, parse_tags};
