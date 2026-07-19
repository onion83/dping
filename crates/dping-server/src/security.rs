//! Security gate: disable dangerous features (shell/remote) when they
//! would be exposed without encryption on a non-loopback address.

use dping::config::ServerConfig;

/// Disable the shell/remote endpoints when they would be exposed without any
/// authentication: they permit arbitrary command execution and arbitrary file
/// read/write, so serving them on a non-loopback address with no encryption
/// key configured is an open door. Loopback-only deployments are exempt (the
/// threat model there is local-only).
pub fn enforce_dangerous_feature_gate(config: &mut ServerConfig) {
    if config.probe_server.encrypt.key.is_some() {
        return;
    }
    let loopback_only = !config.network.bind_ip.is_empty()
        && config.network.bind_ip.iter().all(|ip| is_loopback(ip));
    if loopback_only {
        return;
    }
    if config.shell.enable {
        config.shell.enable = false;
        tracing::error!(
            "shell.enable force-DISABLED for safety: no encrypt.key configured and not bound to loopback only. \
             Set probe-server.encrypt.key (or bind to 127.0.0.1) to enable remote command execution."
        );
    }
    if config.remote.enable {
        config.remote.enable = false;
        tracing::error!(
            "remote.enable force-DISABLED for safety: no encrypt.key configured and not bound to loopback only. \
             Set probe-server.encrypt.key (or bind to 127.0.0.1) to enable remote file transfer."
        );
    }
}

/// Check whether a given bind address is loopback.
pub fn is_loopback(addr: &str) -> bool {
    matches!(addr.trim(), "127.0.0.1" | "::1" | "localhost")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gate_with_encrypt_key() {
        let mut cfg = ServerConfig::default();
        cfg.probe_server.encrypt.key = Some("secret".to_string());
        cfg.shell.enable = true;
        cfg.remote.enable = true;
        enforce_dangerous_feature_gate(&mut cfg);
        // With encrypt key, shell/remote should remain enabled
        assert!(cfg.shell.enable);
        assert!(cfg.remote.enable);
    }

    #[test]
    fn test_gate_loopback_exempt() {
        let mut cfg = ServerConfig::default();
        cfg.network.bind_ip = vec!["127.0.0.1".to_string()];
        cfg.shell.enable = true;
        cfg.remote.enable = true;
        enforce_dangerous_feature_gate(&mut cfg);
        // Loopback-only binding is exempt
        assert!(cfg.shell.enable);
        assert!(cfg.remote.enable);
    }

    #[test]
    fn test_gate_disables_on_non_loopback() {
        let mut cfg = ServerConfig::default();
        cfg.network.bind_ip = vec!["0.0.0.0".to_string()];
        cfg.shell.enable = true;
        cfg.remote.enable = true;
        enforce_dangerous_feature_gate(&mut cfg);
        // Non-loopback without encrypt key → disabled
        assert!(!cfg.shell.enable);
        assert!(!cfg.remote.enable);
    }

    #[test]
    fn test_gate_mixed_bind_ips() {
        let mut cfg = ServerConfig::default();
        // One loopback + one non-loopback → not loopback-only
        cfg.network.bind_ip = vec!["127.0.0.1".to_string(), "0.0.0.0".to_string()];
        cfg.shell.enable = true;
        enforce_dangerous_feature_gate(&mut cfg);
        assert!(!cfg.shell.enable);
    }

    #[test]
    fn test_gate_empty_bind_ips() {
        let mut cfg = ServerConfig::default();
        // Empty bind_ip → binds to 0.0.0.0 (all interfaces) → not loopback
        cfg.shell.enable = true;
        cfg.remote.enable = true;
        enforce_dangerous_feature_gate(&mut cfg);
        assert!(!cfg.shell.enable);
        assert!(!cfg.remote.enable);
    }

    #[test]
    fn test_is_loopback() {
        assert!(is_loopback("127.0.0.1"));
        assert!(is_loopback("::1"));
        assert!(is_loopback("localhost"));
        assert!(is_loopback(" 127.0.0.1 ")); // trimmed
        assert!(!is_loopback("0.0.0.0"));
        assert!(!is_loopback("192.168.1.1"));
    }
}
