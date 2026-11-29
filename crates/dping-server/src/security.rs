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
        cfg.network.bind_ip.clear();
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

/// Stamp connection state before extraction and enforce all endpoint policies.
/// The incoming header is always removed; only the listener can mark a tunnel.
pub fn authorize_request(
    config: &ServerConfig,
    path: &str,
    headers: &mut axum::http::HeaderMap,
    tunnel: bool,
) -> Result<(), (u16, &'static str)> {
    headers.remove("x-noise-tunnel");
    if tunnel {
        headers.insert("x-noise-tunnel", axum::http::HeaderValue::from_static("1"));
    }
    if path == "/health" {
        return Ok(());
    }
    let mode = match path {
        "/probe" if config.probe_server.enable => &config.probe_server.encrypt.require_enc,
        "/unlock" if config.unlock.enable => &config.probe_server.encrypt.require_enc,
        "/shell" if config.shell.enable => {
            if !tunnel {
                return Err((403, "Authenticated tunnel required for shell"));
            }
            &config.probe_server.encrypt.require_enc
        }
        "/remote/get" | "/remote/put" if config.remote.enable => {
            if !tunnel {
                return Err((403, "Authenticated tunnel required for file transfer"));
            }
            if (path == "/remote/get" && !config.remote.get.enable)
                || (path == "/remote/put" && !config.remote.put.enable)
            {
                return Err((403, "File transfer operation disabled"));
            }
            &config.remote.encrypt.require_enc
        }
        "/probe" | "/unlock" | "/shell" | "/remote/get" | "/remote/put" => {
            return Err((403, "Feature disabled"));
        }
        _ => return Ok(()),
    };
    if headers.contains_key("x-enc") {
        return Err((400, "X-Enc removed; use the transport tunnel"));
    }
    if let Some(error) = crate::enc_policy_violation(mode, tunnel) {
        return Err(error);
    }
    Ok(())
}

#[cfg(test)]
mod authorization_tests {
    use super::*;
    use axum::http::{HeaderMap, HeaderValue};
    #[test]
    fn forged_header_cannot_authorize_any_endpoint() {
        let mut cfg = ServerConfig::default();
        cfg.shell.enable = true;
        cfg.remote.enable = true;
        cfg.probe_server.encrypt.require_enc = dping::config::EncryptMode::Yes;
        for path in ["/probe", "/unlock", "/shell", "/remote/get", "/remote/put"] {
            let mut headers = HeaderMap::new();
            headers.insert("x-noise-tunnel", HeaderValue::from_static("1"));
            assert_eq!(
                authorize_request(&cfg, path, &mut headers, false)
                    .unwrap_err()
                    .0,
                403
            );
            assert!(!headers.contains_key("x-noise-tunnel"));
            assert!(authorize_request(&cfg, path, &mut headers, true).is_ok());
        }
    }
    #[test]
    fn dangerous_features_require_authentication_even_in_follow_mode() {
        let mut cfg = ServerConfig::default();
        cfg.shell.enable = true;
        cfg.remote.enable = true;
        for path in ["/shell", "/remote/get", "/remote/put"] {
            assert!(authorize_request(&cfg, path, &mut HeaderMap::new(), false).is_err());
        }
        cfg.probe_server.enable = false;
        cfg.unlock.enable = false;
        for path in ["/probe", "/unlock"] {
            assert!(authorize_request(&cfg, path, &mut HeaderMap::new(), true).is_err());
        }
    }
}
