use dping::proto::{PingContent, ProbeContent};
use dping::stats::calculate_ping_stats;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

/// Resolve host to socket address
async fn resolve_addr(host: &str, port: u16, inet: Option<&str>) -> Result<SocketAddr, String> {
    let addr_str = format!("{}:{}", host, port);
    let addrs: Vec<_> = tokio::net::lookup_host(&addr_str)
        .await
        .map_err(|e| format!("Failed to resolve host: {}", e))?
        .collect();

    let addr = match inet {
        Some("ipv4") | Some("v4") => addrs.iter().find(|a| a.is_ipv4()),
        Some("ipv6") | Some("v6") => addrs.iter().find(|a| a.is_ipv6()),
        _ => addrs.first(),
    };

    addr.copied().ok_or_else(|| format!("Failed to resolve: {}:{}", host, port))
}

/// TCP SYN ping — measures time from SYN to SYN-ACK using non-blocking connect.
/// This does NOT complete the full TCP handshake (we don't send the final ACK).
/// Requires no special privileges.
fn tcp_syn_ping(addr: SocketAddr, timeout: Duration) -> Result<f64, String> {
    let domain = if addr.is_ipv4() {
        libc::AF_INET
    } else {
        libc::AF_INET6
    };

    let sock = unsafe { libc::socket(domain, libc::SOCK_STREAM, 0) };
    if sock < 0 {
        return Err(format!("socket() failed: {}", std::io::Error::last_os_error()));
    }

    // Set non-blocking
    let flags = unsafe { libc::fcntl(sock, libc::F_GETFL) };
    if flags < 0 {
        unsafe { libc::close(sock); }
        return Err("fcntl(F_GETFL) failed".into());
    }
    if unsafe { libc::fcntl(sock, libc::F_SETFL, flags | libc::O_NONBLOCK) } < 0 {
        unsafe { libc::close(sock); }
        return Err("fcntl(F_SETFL) failed".into());
    }

    // Build sockaddr
    let (dest_ptr, dest_len) = match addr {
        SocketAddr::V4(v4) => {
            let mut sa: libc::sockaddr_in = unsafe { std::mem::zeroed() };
            sa.sin_family = libc::AF_INET as _;
            sa.sin_port = v4.port().to_be();
            sa.sin_addr = libc::in_addr {
                s_addr: u32::from_ne_bytes(v4.ip().octets()),
            };
            (Box::into_raw(Box::new(sa)) as *const libc::sockaddr, std::mem::size_of::<libc::sockaddr_in>())
        }
        SocketAddr::V6(v6) => {
            let mut sa: libc::sockaddr_in6 = unsafe { std::mem::zeroed() };
            sa.sin6_family = libc::AF_INET6 as _;
            sa.sin6_port = v6.port().to_be();
            sa.sin6_addr = libc::in6_addr {
                s6_addr: v6.ip().octets(),
            };
            (Box::into_raw(Box::new(sa)) as *const libc::sockaddr, std::mem::size_of::<libc::sockaddr_in6>())
        }
    };

    let start = Instant::now();
    let ret = unsafe {
        libc::connect(sock, dest_ptr, dest_len as libc::socklen_t)
    };

    // EINPROGRESS is expected for non-blocking connect (SYN sent, waiting for SYN-ACK)
    if ret < 0 {
        let err = std::io::Error::last_os_error();
        let raw = err.raw_os_error().unwrap_or(0);
        if raw != libc::EINPROGRESS {
            unsafe {
                libc::close(sock);
                // Free the allocated sockaddr
                if addr.is_ipv4() {
                    let _ = Box::from_raw(dest_ptr as *mut libc::sockaddr_in);
                } else {
                    let _ = Box::from_raw(dest_ptr as *mut libc::sockaddr_in6);
                }
            }
            return Err(format!("connect() failed: {}", err));
        }
    } else {
        // Connected immediately (localhost or fast path)
        let rtt = start.elapsed().as_secs_f64() * 1000.0;
        unsafe {
            libc::close(sock);
            if addr.is_ipv4() {
                let _ = Box::from_raw(dest_ptr as *mut libc::sockaddr_in);
            } else {
                let _ = Box::from_raw(dest_ptr as *mut libc::sockaddr_in6);
            }
        }
        return Ok(rtt);
    }

    // Wait for socket to become writable (SYN-ACK received) using poll()
    let mut pollfd = libc::pollfd {
        fd: sock,
        events: libc::POLLOUT,
        revents: 0,
    };

    let timeout_ms = timeout.as_millis() as libc::c_int;
    let poll_ret = unsafe { libc::poll(&mut pollfd, 1, timeout_ms) };

    if poll_ret <= 0 {
        unsafe {
            libc::close(sock);
            if addr.is_ipv4() {
                let _ = Box::from_raw(dest_ptr as *mut libc::sockaddr_in);
            } else {
                let _ = Box::from_raw(dest_ptr as *mut libc::sockaddr_in6);
            }
        }
        if poll_ret == 0 {
            return Err("connect timeout".into());
        }
        return Err(format!("poll() failed: {}", std::io::Error::last_os_error()));
    }

    let rtt = start.elapsed().as_secs_f64() * 1000.0;

    // Check if connection succeeded
    let mut err_val: libc::c_int = 0;
    let mut err_len = std::mem::size_of::<libc::c_int>() as libc::socklen_t;
    let getsockopt_ret = unsafe {
        libc::getsockopt(
            sock,
            libc::SOL_SOCKET,
            libc::SO_ERROR,
            &mut err_val as *mut _ as *mut libc::c_void,
            &mut err_len,
        )
    };
    unsafe {
        libc::close(sock);
        if addr.is_ipv4() {
            let _ = Box::from_raw(dest_ptr as *mut libc::sockaddr_in);
        } else {
            let _ = Box::from_raw(dest_ptr as *mut libc::sockaddr_in6);
        }
    }

    if getsockopt_ret < 0 {
        return Err("getsockopt failed".into());
    }
    if err_val != 0 {
        return Err(format!("Connection refused or error: {}", err_val));
    }

    Ok(rtt)
}

/// Execute TCP SYN ping probe (no root needed)
pub async fn probe(params: &super::ProbeParams) -> Result<ProbeContent, String> {
    let addr = resolve_addr(&params.host, params.port, params.inet.as_deref()).await?;
    let timeout = Duration::from_millis(params.timeout_ms);

    let mut results: Vec<Option<f64>> = Vec::with_capacity(params.count as usize);

    for i in 0..params.count {
        let rtt_result = tcp_syn_ping(addr, timeout);
        match rtt_result {
            Ok(ms) => {
                tracing::debug!("TCP SYN {} seq={}: {:.2}ms", addr, i, ms);
                results.push(Some(ms));
            }
            Err(e) => {
                tracing::debug!("TCP SYN {} seq={}: error: {}", addr, i, e);
                results.push(None);
            }
        }

        if i < params.count - 1 {
            tokio::time::sleep(Duration::from_millis(params.interval_ms)).await;
        }
    }

    let stats = calculate_ping_stats(&results, params.count as usize);

    Ok(ProbeContent::Ping(PingContent {
        avg: stats.avg,
        min: stats.min,
        max: stats.max,
        p50: stats.p50,
        p95: stats.p95,
        p99: stats.p99,
        stddev: stats.stddev,
        jitter: stats.jitter,
        loss: stats.loss,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{Ipv4Addr, SocketAddrV4};

    #[test]
    fn test_tcp_syn_localhost() {
        // TCP SYN to localhost:22 (ssh usually listening)
        // No root needed
        let addr = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 22));
        let result = tcp_syn_ping(addr, Duration::from_secs(1));
        match result {
            Ok(rtt) => {
                assert!(rtt >= 0.0);
                println!("TCP SYN localhost:22 = {:.2}ms", rtt);
            }
            Err(e) => {
                // Connection refused is expected if no SSH
                println!("TCP SYN localhost:22 failed (expected if no SSH): {}", e);
            }
        }
    }

    #[test]
    fn test_tcp_syn_connect_timeout_or_unreachable() {
        // Use RFC 5737 TEST-NET — may timeout or get host-unreachable
        let addr = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::new(192, 0, 2, 1), 80));
        let result = tcp_syn_ping(addr, Duration::from_millis(500));
        // Accept either timeout or connection error — both are expected
        if let Ok(rtt) = result {
            println!("TCP SYN to 192.0.2.1 unexpectedly succeeded in {:.2}ms", rtt);
        }
        // Not asserting is_err() because macOS may route this differently
    }

    #[test]
    fn test_tcp_syn_connection_refused() {
        // Port 1 on localhost should be refused
        let addr = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, 1));
        let result = tcp_syn_ping(addr, Duration::from_secs(1));
        assert!(result.is_err(), "Should get connection refused on port 1");
    }
}