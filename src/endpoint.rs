use std::net::{IpAddr, SocketAddr};

/// Parsed endpoint with metadata
#[derive(Debug, Clone)]
pub struct ParsedEndpoint {
    pub addr: String, // host:port
    pub tags: Vec<String>,
    pub label: String,
}

// ---------------------------------------------------------------------------
// Unified address formatting helpers
// ---------------------------------------------------------------------------

/// Format an IP address with a port into a socket address string.
///
/// - IPv4: `"1.2.3.4:80"`
/// - IPv6: `"[::1]:80"`
/// - Already bracketed IPv6: `"[::1]:80"` (unchanged)
pub fn format_socket_addr(ip: &str, port: u16) -> String {
    // If already bracketed (e.g., "[::]"), don't add brackets again
    if ip.starts_with('[') && ip.ends_with(']') {
        format!("{}:{}", ip, port)
    } else if ip.contains(':') {
        format!("[{}]:{}", ip, port)
    } else {
        format!("{}:{}", ip, port)
    }
}

/// Wrap an IPv6 address in brackets for use in URLs / `Host:` headers.
///
/// - IPv4 / hostname → returned as-is
/// - IPv6            → `"[::1]"`
pub fn ipv6_bracket(ip: &str) -> String {
    if ip.contains(':') {
        format!("[{}]", ip)
    } else {
        ip.to_string()
    }
}

/// Quick heuristic check: does `addr` contain a colon? Returns true for IPv6
/// literals — but also for `host:port` / `ip:port` strings, so this is NOT a
/// strict IPv6 test. Use only where both readings are acceptable; prefer
/// `str::parse::<IpAddr>()` when correctness matters.
pub fn is_ipv6(addr: &str) -> bool {
    addr.contains(':')
}

/// Parse a raw address string into a `host:port` socket address string,
/// applying default port when the port is missing.
///
/// Handles all common input forms:
/// - Bare IPv4 / hostname            → `"1.2.3.4:6667"` / `"example.com:6667"`
/// - IPv4 with port                  → `"1.2.3.4:6666"` (unchanged)
/// - Bare IPv6                       → `"[::1]:6667"`
/// - IPv6 with brackets, no port     → `"[::1]:6667"`
/// - IPv6 with brackets and port     → `"[::1]:6666"` (unchanged)
/// - hostname:port                   → `"gz.ning.zone:6667"` (unchanged)
pub fn normalize_addr(raw: &str, default_port: u16) -> String {
    if raw.is_empty() {
        return raw.to_string();
    }

    // Bare IP without port
    if let Ok(ip) = raw.parse::<IpAddr>() {
        return format_socket_addr(&ip.to_string(), default_port);
    }

    // Already starts with '[' — bracketed IPv6
    if raw.starts_with('[') {
        if raw.contains("]:") {
            return raw.to_string(); // already has port
        }
        return format!("{}:{}", raw, default_port);
    }

    // Contains ':' — could be IPv4:port, hostname:port, or bare IPv6
    if raw.contains(':') {
        if raw.parse::<SocketAddr>().is_ok() {
            return raw.to_string(); // valid IP:port
        }
        // hostname:port — a single colon separator, a non-empty host part with
        // no further colons, and (usually) a numeric port. Handles dotless
        // hostnames too ("localhost:6667"), which the old `contains('.')`
        // heuristic mis-classified as bare IPv6.
        if let Some((host, port)) = raw.rsplit_once(':') {
            if !host.is_empty()
                && !host.contains(':')
                && (port.parse::<u16>().is_ok() || host.contains('.'))
            {
                return raw.to_string(); // hostname:port like "gz.ning.zone:6667"
            }
        }
        // Bare IPv6 like "::1"
        return format_socket_addr(raw, default_port);
    }

    // Bare IPv4 or hostname
    format!("{}:{}", raw, default_port)
}

/// Parse a single endpoint string into ParsedEndpoint.
///
/// Supported formats:
/// - `addr`                          → (addr, [], addr)
/// - `addr|label`                    → (addr, [], label)
/// - `addr|tag1,tag2|label`          → (addr, [tag1, tag2], label)
///
/// Auto-appends default port if missing.
pub fn parse_endpoint(ep: &str, default_port: u16) -> ParsedEndpoint {
    let parts: Vec<&str> = ep.split('|').collect();

    let (addr, tags, label) = match parts.len() {
        0 => (String::new(), Vec::new(), String::new()),
        1 => (parts[0].to_string(), Vec::new(), parts[0].to_string()),
        2 => (parts[0].to_string(), Vec::new(), parts[1].to_string()),
        _ => {
            // 3+ parts: addr|tags|label (extra parts joined into label)
            let tags: Vec<String> = parts[1]
                .split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            let label = parts[2..].join("|");
            (parts[0].to_string(), tags, label)
        }
    };

    // Auto-append default port if missing
    let addr = normalize_addr(&addr, default_port);

    ParsedEndpoint { addr, tags, label }
}

/// Parse a list of endpoint strings into ParsedEndpoint list.
pub fn parse_endpoints(endpoints: &[String], default_port: u16) -> Vec<ParsedEndpoint> {
    endpoints
        .iter()
        .map(|ep| parse_endpoint(ep, default_port))
        .collect()
}

/// Filter endpoints by tags.
///
/// - If `tags_filter` is empty, returns all endpoints (no filtering).
/// - If non-empty, an endpoint must contain ALL specified tags (AND logic).
/// - Tags are case-insensitive.
/// - Endpoints without tags are always included (tags filter has no effect on them).
pub fn filter_by_tags<'a>(
    endpoints: &'a [ParsedEndpoint],
    tags_filter: &[String],
) -> Vec<&'a ParsedEndpoint> {
    if tags_filter.is_empty() {
        return endpoints.iter().collect();
    }

    let filter_lower: Vec<String> = tags_filter.iter().map(|t| t.to_lowercase()).collect();

    endpoints
        .iter()
        .filter(|ep| {
            // If endpoint has no tags, always include it (tags filter doesn't apply)
            if ep.tags.is_empty() {
                return true;
            }
            let ep_tags_lower: Vec<String> = ep.tags.iter().map(|t| t.to_lowercase()).collect();
            // AND logic: all filter tags must be present in endpoint tags
            filter_lower
                .iter()
                .all(|ft| ep_tags_lower.iter().any(|et| et == ft))
        })
        .collect()
}

/// Parse comma-separated tags string into Vec<String>.
pub fn parse_tags(tags_str: &str) -> Vec<String> {
    tags_str
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    // -- format_socket_addr --------------------------------------------------

    #[test]
    fn test_format_socket_addr_v4() {
        assert_eq!(format_socket_addr("1.2.3.4", 80), "1.2.3.4:80");
    }

    #[test]
    fn test_format_socket_addr_v6() {
        assert_eq!(format_socket_addr("::1", 80), "[::1]:80");
    }

    // -- ipv6_bracket --------------------------------------------------------

    #[test]
    fn test_ipv6_bracket_v4() {
        assert_eq!(ipv6_bracket("1.2.3.4"), "1.2.3.4");
    }

    #[test]
    fn test_ipv6_bracket_hostname() {
        assert_eq!(ipv6_bracket("example.com"), "example.com");
    }

    #[test]
    fn test_ipv6_bracket_v6() {
        assert_eq!(ipv6_bracket("::1"), "[::1]");
    }

    // -- is_ipv6 -------------------------------------------------------------

    #[test]
    fn test_is_ipv6_true() {
        assert!(is_ipv6("::1"));
        assert!(is_ipv6("fe80::1"));
    }

    #[test]
    fn test_is_ipv6_false() {
        assert!(!is_ipv6("1.2.3.4"));
        assert!(!is_ipv6("example.com"));
    }

    // -- normalize_addr ------------------------------------------------------

    #[test]
    fn test_normalize_bare_ipv4() {
        assert_eq!(normalize_addr("192.168.1.1", 6667), "192.168.1.1:6667");
    }

    #[test]
    fn test_normalize_ipv4_with_port() {
        assert_eq!(normalize_addr("192.168.1.1:80", 6667), "192.168.1.1:80");
    }

    #[test]
    fn test_normalize_bare_hostname() {
        assert_eq!(normalize_addr("example.com", 6667), "example.com:6667");
    }

    #[test]
    fn test_normalize_hostname_with_port() {
        assert_eq!(
            normalize_addr("gz.ning.zone:6667", 6666),
            "gz.ning.zone:6667"
        );
    }

    #[test]
    fn test_normalize_dotless_hostname_with_port() {
        // "localhost:6667" must NOT be mis-parsed as a bare IPv6 address
        assert_eq!(normalize_addr("localhost:6667", 6666), "localhost:6667");
        assert_eq!(normalize_addr("myhost:53", 6666), "myhost:53");
    }

    #[test]
    fn test_normalize_bare_ipv6() {
        assert_eq!(normalize_addr("::1", 6666), "[::1]:6666");
    }

    #[test]
    fn test_normalize_ipv6_bracketed_no_port() {
        assert_eq!(normalize_addr("[::1]", 6666), "[::1]:6666");
    }

    #[test]
    fn test_normalize_ipv6_bracketed_with_port() {
        assert_eq!(normalize_addr("[::1]:8080", 6666), "[::1]:8080");
    }

    #[test]
    fn test_parse_endpoint_no_label() {
        let ep = parse_endpoint("127.0.0.1:6666", 6666);
        assert_eq!(ep.addr, "127.0.0.1:6666");
        assert!(ep.tags.is_empty());
        assert_eq!(ep.label, "127.0.0.1:6666");
    }

    #[test]
    fn test_parse_endpoint_with_label() {
        let ep = parse_endpoint("127.0.0.1|本地", 6666);
        assert_eq!(ep.addr, "127.0.0.1:6666");
        assert!(ep.tags.is_empty());
        assert_eq!(ep.label, "本地");
    }

    #[test]
    fn test_parse_endpoint_with_tags() {
        let ep = parse_endpoint("192.168.1.1|home,ctc,ipv4|梧州-电信", 6666);
        assert_eq!(ep.addr, "192.168.1.1:6666");
        assert_eq!(ep.tags, vec!["home", "ctc", "ipv4"]);
        assert_eq!(ep.label, "梧州-电信");
    }

    #[test]
    fn test_parse_endpoint_auto_port() {
        let ep = parse_endpoint("192.168.1.1|home|node1", 6667);
        assert_eq!(ep.addr, "192.168.1.1:6667");
    }

    #[test]
    fn test_parse_endpoint_hostname_with_port() {
        // hostname:port should be kept as-is (not treated as bare IPv6)
        let ep = parse_endpoint("gz.ning.zone:6667", 6666);
        assert_eq!(ep.addr, "gz.ning.zone:6667");
    }

    #[test]
    fn test_parse_endpoint_bare_ipv6() {
        // bare IPv6 should get brackets + default port
        let ep = parse_endpoint("::1", 6666);
        assert_eq!(ep.addr, "[::1]:6666");
    }

    #[test]
    fn test_filter_by_tags_empty() {
        let eps = parse_endpoints(&["a|home,ctc|A".into(), "b|office,ctc|B".into()], 6666);
        let filtered = filter_by_tags(&eps, &[]);
        assert_eq!(filtered.len(), 2);
    }

    #[test]
    fn test_filter_by_tags_single() {
        let eps = parse_endpoints(
            &[
                "a|home,ctc|A".into(),
                "b|office,ctc|B".into(),
                "c|home,cmc|C".into(),
            ],
            6666,
        );
        let filtered = filter_by_tags(&eps, &["home".into()]);
        assert_eq!(filtered.len(), 2);
        assert_eq!(filtered[0].label, "A");
        assert_eq!(filtered[1].label, "C");
    }

    #[test]
    fn test_filter_by_tags_and_logic() {
        let eps = parse_endpoints(
            &[
                "a|home,ctc,ipv4|A".into(),
                "b|home,cmc,ipv4|B".into(),
                "c|office,ctc,ipv4|C".into(),
            ],
            6666,
        );
        // home AND ctc → only A
        let filtered = filter_by_tags(&eps, &["home".into(), "ctc".into()]);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].label, "A");
    }

    #[test]
    fn test_filter_by_tags_case_insensitive() {
        let eps = parse_endpoints(&["a|Home,CTC|A".into()], 6666);
        let filtered = filter_by_tags(&eps, &["home".into(), "ctc".into()]);
        assert_eq!(filtered.len(), 1);
    }

    #[test]
    fn test_parse_tags() {
        assert_eq!(parse_tags("home,ctc,ipv4"), vec!["home", "ctc", "ipv4"]);
        assert_eq!(parse_tags(" home , ctc "), vec!["home", "ctc"]);
        assert!(parse_tags("").is_empty());
        assert!(parse_tags(",,,").is_empty());
    }
}
