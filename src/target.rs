/// Parsed target information extracted from URL or hostname
#[derive(Debug, Clone)]
pub struct ParsedTarget {
    pub host: String,           // 主机名、IP 或 IPv6 地址（不含括号）
    pub port: Option<u16>,      // 端口（URL 中指定时）
    pub ssl: Option<bool>,      // 是否 HTTPS（URL 中指定时）
    pub http_path: String,      // 路径（URL 中指定时，默认 "/"）
    pub is_ip: bool,            // 是否是 IP 地址（v4 或 v6）
    pub is_ipv6: bool,          // 是否是 IPv6 地址
    pub original: String,       // 原始 target 字符串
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
                host[1..host.len()-1].to_string()
            } else {
                host
            };

            return ParsedTarget {
                host: clean_host,
                port,
                ssl,
                http_path: if path.is_empty() { "/".to_string() } else { path },
                is_ip,
                is_ipv6,
                original,
            };
        }
    }

    // 不是 URL，当作裸主机名处理
    let (clean_host, is_ipv6) = if target.starts_with('[') && target.ends_with(']') {
        let inner = &target[1..target.len()-1];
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
