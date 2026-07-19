/// 软容错：枚举参数校验，无效值回退默认
pub fn clamp_enum<'a>(value: Option<&'a str>, allowed: &[&str], default: &'a str) -> &'a str {
    match value {
        Some(v) if allowed.contains(&v) => v,
        _ => default,
    }
}

/// 已知 probe 类型
pub const PROBE_TYPES: &[&str] = &[
    "ping",
    "tcping",
    "httping",
    "httpcheck",
    "dns",
    "mtr",
    "sslinfo",
    "httpload",
];

/// tcping_mode 枚举
pub const TCPING_MODES: &[&str] = &["syn", "full"];

/// ping_mode 枚举
pub const PING_MODES: &[&str] = &["os", "native"];

/// HTTP 方法
pub const HTTP_METHODS: &[&str] = &["GET", "POST", "PUT", "DELETE", "HEAD", "OPTIONS", "PATCH"];

/// User-Agent 预设
pub const UA_PRESETS: &[&str] = &["chrome", "safari", "ie"];

/// DNS 记录类型
pub const DNS_QTYPES: &[&str] = &[
    "A", "AAAA", "CNAME", "MX", "TXT", "NS", "SOA", "SRV", "PTR", "CAA", "HTTPS", "SVCB", "ANY",
];

/// load_type 枚举 (httpload)
pub const LOAD_TYPES: &[&str] = &["download", "upload"];

/// inet 参数解析，无效值返回 None（走自动检测）
pub fn parse_inet(value: Option<&str>) -> Option<String> {
    match value {
        Some("ipv4" | "v4") => Some("ipv4".to_string()),
        Some("ipv6" | "v6") => Some("ipv6".to_string()),
        _ => None,
    }
}

/// dns 参数解析，非合法 IP 返回 None（回退系统 DNS）
pub fn parse_dns(value: Option<&str>) -> Option<String> {
    value.and_then(|v| v.parse::<std::net::IpAddr>().ok().map(|_| v.to_string()))
}

/// path 参数解析，不以 / 开头自动补全
pub fn parse_path(value: Option<&str>) -> String {
    match value {
        Some(p) if p.starts_with('/') => p.to_string(),
        Some(p) => format!("/{}", p),
        None => "/".to_string(),
    }
}

/// method 参数解析，大小写不敏感
pub fn parse_method(value: Option<&str>) -> String {
    let upper = value.map(|s| s.to_uppercase());
    clamp_enum(upper.as_deref(), HTTP_METHODS, "GET").to_string()
}

// ===== Speedtest 协议常量 =====

/// TCP 控制消息 magic（8 字节），用于在数据流尾部识别 RESULT/PROG 帧。
pub const TCP_CTRL_MAGIC: &[u8; 8] = b"DPINGCTR";

/// TCP 控制消息类型：周期性进度
pub const CTRL_PROG: u8 = 1;
/// TCP 控制消息类型：最终结果
pub const CTRL_RESULT: u8 = 2;

/// TCP 控制消息总长度: magic(8) + type(1) + u64(8) = 17 字节
pub const TCP_CTRL_MSG_LEN: usize = 17;

/// UDP 控制包前缀（文本，长度判别用）
pub const UDP_CTRL_PROG: &str = "PROG";
pub const UDP_CTRL_RESULT: &str = "RESULT";
pub const UDP_CTRL_DONE: &[u8] = b"DONE";
/// UDP 防伪放大挑战：服务器对未验证地址只回此包（响应量 ≤ 请求量），
/// 客户端须带 token 重发命令才会启动测速。token 绑定 peer 地址，
/// 伪造源 IP 的攻击者收不到 challenge，因此拿不到 token。
pub const UDP_CTRL_CHALLENGE: &str = "CHALLENGE";
/// UDP 服务器在验证通过后对 UPLOAD 命令的确认包。
pub const UDP_CTRL_READY: &str = "READY";
/// UDP 控制包最大长度阈值（短于此值视为控制包）
pub const UDP_CTRL_MAX_LEN: usize = 64;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_clamp_enum_valid() {
        assert_eq!(clamp_enum(Some("syn"), TCPING_MODES, "full"), "syn");
        assert_eq!(clamp_enum(Some("full"), TCPING_MODES, "syn"), "full");
    }

    #[test]
    fn test_clamp_enum_invalid() {
        assert_eq!(clamp_enum(Some("invalid"), TCPING_MODES, "full"), "full");
        assert_eq!(clamp_enum(None, TCPING_MODES, "full"), "full");
    }

    #[test]
    fn test_parse_inet() {
        assert_eq!(parse_inet(Some("ipv4")), Some("ipv4".to_string()));
        assert_eq!(parse_inet(Some("v4")), Some("ipv4".to_string()));
        assert_eq!(parse_inet(Some("ipv6")), Some("ipv6".to_string()));
        assert_eq!(parse_inet(Some("v6")), Some("ipv6".to_string()));
        assert_eq!(parse_inet(Some("invalid")), None);
        assert_eq!(parse_inet(None), None);
    }

    #[test]
    fn test_parse_dns() {
        assert_eq!(parse_dns(Some("8.8.8.8")), Some("8.8.8.8".to_string()));
        assert_eq!(parse_dns(Some("::1")), Some("::1".to_string()));
        assert_eq!(parse_dns(Some("not-an-ip")), None);
        assert_eq!(parse_dns(None), None);
    }

    #[test]
    fn test_parse_path() {
        assert_eq!(parse_path(Some("/api/v1")), "/api/v1");
        assert_eq!(parse_path(Some("api/v1")), "/api/v1");
        assert_eq!(parse_path(None), "/");
    }

    #[test]
    fn test_parse_method() {
        assert_eq!(parse_method(Some("get")), "GET");
        assert_eq!(parse_method(Some("POST")), "POST");
        assert_eq!(parse_method(Some("invalid")), "GET");
        assert_eq!(parse_method(None), "GET");
    }

    #[test]
    fn test_udp_ctrl_constants() {
        assert_eq!(UDP_CTRL_PROG, "PROG");
        assert_eq!(UDP_CTRL_RESULT, "RESULT");
        assert_eq!(UDP_CTRL_DONE, b"DONE");
        assert_eq!(UDP_CTRL_CHALLENGE, "CHALLENGE");
        assert_eq!(UDP_CTRL_READY, "READY");
        assert_eq!(UDP_CTRL_MAX_LEN, 64);
    }

    #[test]
    fn test_tcp_ctrl_constants() {
        assert_eq!(TCP_CTRL_MAGIC, b"DPINGCTR");
        assert_eq!(CTRL_PROG, 1);
        assert_eq!(CTRL_RESULT, 2);
        assert_eq!(TCP_CTRL_MSG_LEN, 17);
    }
}
