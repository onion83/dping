/// Parsed endpoint with metadata
#[derive(Debug, Clone)]
pub struct ParsedEndpoint {
    pub addr: String,    // host:port
    pub tags: Vec<String>,
    pub label: String,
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
            let tags: Vec<String> = parts[1].split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            let label = parts[2..].join("|");
            (parts[0].to_string(), tags, label)
        }
    };

    // Auto-append default port if missing
    let addr = if addr.is_empty() {
        addr
    } else if let Ok(ip) = addr.parse::<std::net::IpAddr>() {
        // Bare IP without port
        if ip.is_ipv6() {
            format!("[{}]:{}", ip, default_port)
        } else {
            format!("{}:{}", ip, default_port)
        }
    } else if addr.starts_with('[') {
        // IPv6 with brackets: "[::1]" or "[::1]:6666"
        if addr.contains("]:") {
            addr // already has port
        } else {
            format!("{}:{}", addr, default_port)
        }
    } else if addr.contains(':') {
        // Could be "1.2.3.4:6666" (IPv4 with port) or bare IPv6 "::1"
        if addr.parse::<std::net::SocketAddr>().is_ok() {
            addr // valid socket addr
        } else {
            // Likely bare IPv6 like "::1", add brackets + port
            format!("[{}]:{}", addr, default_port)
        }
    } else {
        // Bare IPv4 or hostname like "192.168.1.1" or "example.com"
        format!("{}:{}", addr, default_port)
    };

    ParsedEndpoint { addr, tags, label }
}

/// Parse a list of endpoint strings into ParsedEndpoint list.
pub fn parse_endpoints(endpoints: &[String], default_port: u16) -> Vec<ParsedEndpoint> {
    endpoints.iter()
        .map(|ep| parse_endpoint(ep, default_port))
        .collect()
}

/// Filter endpoints by tags.
///
/// - If `tags_filter` is empty, returns all endpoints (no filtering).
/// - If non-empty, an endpoint must contain ALL specified tags (AND logic).
/// - Tags are case-insensitive.
pub fn filter_by_tags<'a>(
    endpoints: &'a [ParsedEndpoint],
    tags_filter: &[String],
) -> Vec<&'a ParsedEndpoint> {
    if tags_filter.is_empty() {
        return endpoints.iter().collect();
    }

    let filter_lower: Vec<String> = tags_filter.iter()
        .map(|t| t.to_lowercase())
        .collect();

    endpoints.iter()
        .filter(|ep| {
            let ep_tags_lower: Vec<String> = ep.tags.iter()
                .map(|t| t.to_lowercase())
                .collect();
            // AND logic: all filter tags must be present in endpoint tags
            filter_lower.iter().all(|ft| ep_tags_lower.iter().any(|et| et == ft))
        })
        .collect()
}

/// Parse comma-separated tags string into Vec<String>.
pub fn parse_tags(tags_str: &str) -> Vec<String> {
    tags_str.split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn test_filter_by_tags_empty() {
        let eps = parse_endpoints(&[
            "a|home,ctc|A".into(),
            "b|office,ctc|B".into(),
        ], 6666);
        let filtered = filter_by_tags(&eps, &[]);
        assert_eq!(filtered.len(), 2);
    }

    #[test]
    fn test_filter_by_tags_single() {
        let eps = parse_endpoints(&[
            "a|home,ctc|A".into(),
            "b|office,ctc|B".into(),
            "c|home,cmc|C".into(),
        ], 6666);
        let filtered = filter_by_tags(&eps, &["home".into()]);
        assert_eq!(filtered.len(), 2);
        assert_eq!(filtered[0].label, "A");
        assert_eq!(filtered[1].label, "C");
    }

    #[test]
    fn test_filter_by_tags_and_logic() {
        let eps = parse_endpoints(&[
            "a|home,ctc,ipv4|A".into(),
            "b|home,cmc,ipv4|B".into(),
            "c|office,ctc,ipv4|C".into(),
        ], 6666);
        // home AND ctc → only A
        let filtered = filter_by_tags(&eps, &["home".into(), "ctc".into()]);
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].label, "A");
    }

    #[test]
    fn test_filter_by_tags_case_insensitive() {
        let eps = parse_endpoints(&[
            "a|Home,CTC|A".into(),
        ], 6666);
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
