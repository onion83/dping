/// Parsed target information extracted from URL or hostname
#[derive(Debug, Clone)]
pub struct ParsedTarget {
    pub host: String,      // 主机名、IP 或 IPv6 地址（不含括号）
    pub port: Option<u16>, // 端口（URL 中指定时）
    pub ssl: Option<bool>, // 是否 HTTPS（URL 中指定时）
    pub http_path: String, // 路径（URL 中指定时，默认 "/"）
    pub is_ip: bool,       // 是否是 IP 地址（v4 或 v6）
    pub is_ipv6: bool,     // 是否是 IPv6 地址
    pub original: String,  // 原始 target 字符串
}

impl ParsedTarget {
    /// 检查是否是 IP 地址（v4 或 v6）
    pub fn is_ip_addr(s: &str) -> bool {
        let cleaned = s.trim_start_matches('[').trim_end_matches(']');
        cleaned.parse::<std::net::IpAddr>().is_ok()
    }

    /// 检查是否是 IPv6 地址
    pub fn is_ipv6_addr(s: &str) -> bool {
        let cleaned = s.trim_start_matches('[').trim_end_matches(']');
        if let Ok(ip) = cleaned.parse::<std::net::IpAddr>() {
            ip.is_ipv6()
        } else {
            false
        }
    }
}

/// 解析 target 参数，自动识别 URL 或主机名
///
/// 支持的格式：
/// - 完整 URL: `https://www.baidu.com/path`, `http://1.1.1.1:8080/path`
/// - IPv6 URL: `https://[2400:3200::1]/path`
/// - 裸主机名: `www.baidu.com`, `1.1.1.1`
/// - IPv6 地址: `[2400:3200::1]`, `2400:3200::1`
///
/// 参数：
/// - target: 原始 target 字符串
/// - default_path: 默认路径（如果 URL 中未指定且非 URL）
pub fn parse_target(target: &str, default_path: &str) -> ParsedTarget {
    let original = target.to_string();

    // 检查是否是完整 URL（包含 "://"）
    if target.contains("://") {
        if let Ok(parsed) = url::Url::parse(target) {
            let host = parsed.host_str().unwrap_or("").to_string();
            let port = parsed.port();
            let ssl = Some(parsed.scheme() == "https");
            let path = parsed.path().to_string();
            let is_ip = ParsedTarget::is_ip_addr(&host);
            let is_ipv6 = ParsedTarget::is_ipv6_addr(&host);

            // 清理 IPv6 地址的方括号
            let clean_host = if host.starts_with('[') && host.ends_with(']') {
                host[1..host.len() - 1].to_string()
            } else {
                host
            };

            return ParsedTarget {
                host: clean_host,
                port,
                ssl,
                http_path: if path.is_empty() {
                    "/".to_string()
                } else {
                    path
                },
                is_ip,
                is_ipv6,
                original,
            };
        }
    }

    // 不是 URL — 先尝试 host:port 形式：
    //   [::1]:8080 / example.com:8080 / 1.2.3.4:8080
    // 此前这些输入会整串被当作主机名（含端口号），导致后续解析失败。
    if target.starts_with('[') {
        if let Some(end) = target.find(']') {
            let inner = &target[1..end];
            let rest = &target[end + 1..];
            if let Some(port_str) = rest.strip_prefix(':') {
                if let Ok(port) = port_str.parse::<u16>() {
                    return ParsedTarget {
                        host: inner.to_string(),
                        port: Some(port),
                        ssl: None,
                        http_path: default_path.to_string(),
                        is_ip: ParsedTarget::is_ip_addr(inner),
                        is_ipv6: ParsedTarget::is_ipv6_addr(inner),
                        original,
                    };
                }
            }
        }
    } else if let Some((host, port_str)) = target.rsplit_once(':') {
        // host:port（host 不含冒号，避免把裸 IPv6 "::1" 切成端口）
        if !host.is_empty() && !host.contains(':') {
            if let Ok(port) = port_str.parse::<u16>() {
                return ParsedTarget {
                    host: host.to_string(),
                    port: Some(port),
                    ssl: None,
                    http_path: default_path.to_string(),
                    is_ip: ParsedTarget::is_ip_addr(host),
                    is_ipv6: false, // host 无冒号，必非 IPv6
                    original,
                };
            }
        }
    }

    // 不是 URL，当作裸主机名处理
    let (clean_host, is_ipv6) = if target.starts_with('[') && target.ends_with(']') {
        let inner = &target[1..target.len() - 1];
        (inner.to_string(), ParsedTarget::is_ipv6_addr(inner))
    } else {
        (target.to_string(), ParsedTarget::is_ipv6_addr(target))
    };

    let is_ip = ParsedTarget::is_ip_addr(&clean_host);

    ParsedTarget {
        host: clean_host,
        port: None,
        ssl: None,
        http_path: default_path.to_string(),
        is_ip,
        is_ipv6,
        original,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_full_url() {
        let t = parse_target("https://example.com:8443/path", "/");
        assert_eq!(t.host, "example.com");
        assert_eq!(t.port, Some(8443));
        assert_eq!(t.ssl, Some(true));
        assert_eq!(t.http_path, "/path");
    }

    #[test]
    fn test_bare_ipv4_with_port() {
        // 此前整串 "1.2.3.4:8080" 被当作主机名（含端口号），解析必然失败
        let t = parse_target("1.2.3.4:8080", "/");
        assert_eq!(t.host, "1.2.3.4");
        assert_eq!(t.port, Some(8080));
        assert!(t.is_ip);
    }

    #[test]
    fn test_bare_hostname_with_port() {
        let t = parse_target("example.com:8080", "/");
        assert_eq!(t.host, "example.com");
        assert_eq!(t.port, Some(8080));
        assert!(!t.is_ip);
    }

    #[test]
    fn test_bracketed_ipv6_with_port() {
        let t = parse_target("[2400:3200::1]:8080", "/");
        assert_eq!(t.host, "2400:3200::1");
        assert_eq!(t.port, Some(8080));
        assert!(t.is_ipv6);
    }

    #[test]
    fn test_bare_ipv6_unchanged() {
        // 裸 IPv6 地址不能被误切成 host:port
        let t = parse_target("2400:3200::1", "/");
        assert_eq!(t.host, "2400:3200::1");
        assert_eq!(t.port, None);
        assert!(t.is_ipv6);
    }

    #[test]
    fn test_bare_hostname_unchanged() {
        let t = parse_target("www.example.com", "/");
        assert_eq!(t.host, "www.example.com");
        assert_eq!(t.port, None);
    }
}
