use super::{ProbeParams, ProbeResult};
use dping::proto::{PingContent, ProbeContent};
use dping::stats::calculate_ping_stats;
use std::process::Command;
use std::time::Duration;
use tokio::time::timeout;

pub async fn probe(params: &ProbeParams) -> anyhow::Result<ProbeResult> {
    // Resolve target to IP using DNS
    let dns_result = super::resolve_host_with_dns(
        &params.target,
        params.dns.as_deref(),
        params.inet.as_deref(),
    ).await?;
    
    let addr = dns_result.resolve_ips.first()
        .ok_or_else(|| anyhow::anyhow!("No IP resolved for '{}'", params.target))?
        .clone();

    let mut results: Vec<Option<f64>> = Vec::with_capacity(params.count as usize);

    for i in 0..params.count {
        let result = timeout(
            Duration::from_millis(params.timeout_ms),
            do_ping(&addr, params),
        )
        .await;

        match result {
            Ok(Ok(ms)) => {
                tracing::debug!("ping {} seq={}: {}ms", addr, i, ms);
                results.push(Some(ms));
            }
            Ok(Err(e)) => {
                tracing::debug!("ping {} seq={}: error: {}", addr, i, e);
                results.push(None);
            }
            Err(_) => {
                tracing::debug!("ping {} seq={}: timeout", addr, i);
                results.push(None);
            }
        }

        if i < params.count - 1 {
            tokio::time::sleep(Duration::from_millis(params.interval_ms)).await;
        }
    }

    let stats = calculate_ping_stats(&results, params.count as usize);

    Ok(ProbeResult {
        content: ProbeContent::Ping(PingContent {
            avg: stats.avg,
            min: stats.min,
            max: stats.max,
            p50: stats.p50,
            p95: stats.p95,
            p99: stats.p99,
            stddev: stats.stddev,
            jitter: stats.jitter,
            loss: stats.loss,
        }),
        dns_server: dns_result.dns_server,
        resolve_ip: dns_result.resolve_ips.join(" "),
        target_ip: addr,
        ping_mode: Some(params.ping_mode.clone()),
        tcping_mode: None,
    })
}

/// Dispatch to native ICMP or system ping based on params.ping_mode
async fn do_ping(addr: &str, params: &ProbeParams) -> anyhow::Result<f64> {
    match params.ping_mode.as_str() {
        "os" => do_ping_system(addr, params).await,
        "native" | _ => do_ping_native(addr, params).await,
    }
}

/// Native ICMP implementation using libc raw sockets (requires root / CAP_NET_RAW)
///
/// Uses SOCK_RAW instead of SOCK_DGRAM because on Linux, the kernel overrides
/// the ICMP identifier for SOCK_DGRAM sockets, causing reply ID mismatch → 100% loss.
async fn do_ping_native(addr: &str, params: &ProbeParams) -> anyhow::Result<f64> {
    use std::net::IpAddr;

    let ip: IpAddr = addr.parse().map_err(|_| anyhow::anyhow!("Invalid IP: {}", addr))?;
    let identifier = std::process::id() as u16;
    let timeout = Duration::from_millis(params.timeout_ms);
    let seq = fastrand::u16(..);

    let rtt = match ip {
        IpAddr::V4(v4) => {
            // SOCK_RAW + IPPROTO_ICMP: kernel does NOT override our identifier
            let sock = unsafe { libc::socket(libc::AF_INET, libc::SOCK_RAW, libc::IPPROTO_ICMP) };
            if sock < 0 {
                let err = std::io::Error::last_os_error();
                anyhow::bail!("socket(SOCK_RAW, ICMP) failed: {} (hint: requires root or CAP_NET_RAW)", err);
            }
            set_socket_timeout(sock, timeout)?;
            let result = icmp4_ping_raw(sock, v4, identifier, seq, timeout);
            unsafe { libc::close(sock); }
            result?
        }
        IpAddr::V6(v6) => {
            let sock = unsafe { libc::socket(libc::AF_INET6, libc::SOCK_RAW, libc::IPPROTO_ICMPV6) };
            if sock < 0 {
                let err = std::io::Error::last_os_error();
                anyhow::bail!("socket(SOCK_RAW, ICMPV6) failed: {} (hint: requires root or CAP_NET_RAW)", err);
            }
            set_socket_timeout(sock, timeout)?;
            let result = icmp6_ping_raw(sock, v6, identifier, seq, timeout);
            unsafe { libc::close(sock); }
            result?
        }
    };

    Ok(rtt)
}

/// Set SO_RCVTIMEO on socket
fn set_socket_timeout(sock: libc::c_int, timeout: Duration) -> anyhow::Result<()> {
    let tv = libc::timeval {
        tv_sec: timeout.as_secs() as _,
        tv_usec: timeout.subsec_micros() as _,
    };
    let ret = unsafe {
        libc::setsockopt(
            sock,
            libc::SOL_SOCKET,
            libc::SO_RCVTIMEO,
            &tv as *const _ as *const libc::c_void,
            std::mem::size_of_val(&tv) as libc::socklen_t,
        )
    };
    if ret < 0 {
        anyhow::bail!("setsockopt failed: {}", std::io::Error::last_os_error());
    }
    Ok(())
}

/// ICMPv4 echo request/reply on existing socket
fn icmp4_ping_raw(sock: libc::c_int, addr: std::net::Ipv4Addr, identifier: u16, seq: u16, _timeout: Duration) -> anyhow::Result<f64> {
    use std::mem::MaybeUninit;

    // Build ICMP packet
    let mut pkt = vec![0u8; 64];
    pkt[0] = 8; // ICMP_ECHO_REQUEST
    pkt[1] = 0;
    pkt[4..6].copy_from_slice(&identifier.to_be_bytes());
    pkt[6..8].copy_from_slice(&seq.to_be_bytes());
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    pkt[8..16].copy_from_slice(&(ts as u64).to_be_bytes());
    let csum = icmp_checksum(&pkt);
    pkt[2..4].copy_from_slice(&csum.to_be_bytes());

    let mut dest: libc::sockaddr_in = unsafe { std::mem::zeroed() };
    dest.sin_family = libc::AF_INET as _;
    dest.sin_addr = libc::in_addr {
        s_addr: u32::from_ne_bytes(addr.octets()),
    };

    let start = std::time::Instant::now();
    let sent = unsafe {
        libc::sendto(
            sock,
            pkt.as_ptr() as *const libc::c_void,
            pkt.len(),
            0,
            &dest as *const _ as *const libc::sockaddr,
            std::mem::size_of_val(&dest) as libc::socklen_t,
        )
    };
    if sent < 0 {
        anyhow::bail!("sendto() failed: {}", std::io::Error::last_os_error());
    }

    let mut recv_buf = [MaybeUninit::<u8>::uninit(); 1024];
    let mut from_len = std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t;
    let mut from: libc::sockaddr_in = unsafe { std::mem::zeroed() };
    let received = unsafe {
        libc::recvfrom(
            sock,
            recv_buf.as_mut_ptr() as *mut libc::c_void,
            recv_buf.len(),
            0,
            &mut from as *mut _ as *mut libc::sockaddr,
            &mut from_len,
        )
    };
    if received < 0 {
        anyhow::bail!("recvfrom() failed: {}", std::io::Error::last_os_error());
    }

    let rtt = start.elapsed().as_secs_f64() * 1000.0;
    let data: Vec<u8> = recv_buf[..received as usize]
        .iter()
        .map(|m| unsafe { m.assume_init() })
        .collect();

    // SOCK_RAW always includes the IP header; parse IHL to find ICMP start
    let icmp_start = if data.len() >= 20 && (data[0] >> 4) == 4 {
        let ihl = (data[0] & 0x0F) as usize * 4;
        if ihl >= 20 && data.len() > ihl { ihl } else { 0 }
    } else {
        0 // Shouldn't happen with SOCK_RAW, but fallback gracefully
    };
    let data = &data[icmp_start..];

    if data.len() < 8 {
        anyhow::bail!("ICMP reply too short");
    }
    if data[0] != 0 {
        anyhow::bail!("Unexpected ICMP type: {}", data[0]);
    }
    let reply_id = u16::from_be_bytes([data[4], data[5]]);
    if reply_id != identifier {
        anyhow::bail!("ICMP ID mismatch: expected {}, got {}", identifier, reply_id);
    }
    let reply_seq = u16::from_be_bytes([data[6], data[7]]);
    if reply_seq != seq {
        anyhow::bail!("ICMP seq mismatch: expected {}, got {}", seq, reply_seq);
    }

    Ok(rtt)
}

/// ICMPv6 echo request/reply on existing socket
fn icmp6_ping_raw(sock: libc::c_int, addr: std::net::Ipv6Addr, identifier: u16, seq: u16, _timeout: Duration) -> anyhow::Result<f64> {
    use std::mem::MaybeUninit;

    let mut pkt = vec![0u8; 64];
    pkt[0] = 128; // ICMP6_ECHO_REQUEST
    pkt[1] = 0;
    pkt[4..6].copy_from_slice(&identifier.to_be_bytes());
    pkt[6..8].copy_from_slice(&seq.to_be_bytes());
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    pkt[8..16].copy_from_slice(&(ts as u64).to_be_bytes());

    let mut dest: libc::sockaddr_in6 = unsafe { std::mem::zeroed() };
    dest.sin6_family = libc::AF_INET6 as _;
    dest.sin6_addr = libc::in6_addr {
        s6_addr: addr.octets(),
    };

    let start = std::time::Instant::now();
    let sent = unsafe {
        libc::sendto(
            sock,
            pkt.as_ptr() as *const libc::c_void,
            pkt.len(),
            0,
            &dest as *const _ as *const libc::sockaddr,
            std::mem::size_of_val(&dest) as libc::socklen_t,
        )
    };
    if sent < 0 {
        anyhow::bail!("sendto(v6) failed: {}", std::io::Error::last_os_error());
    }

    let mut recv_buf = [MaybeUninit::<u8>::uninit(); 1024];
    let mut from_len = std::mem::size_of::<libc::sockaddr_in6>() as libc::socklen_t;
    let mut from: libc::sockaddr_in6 = unsafe { std::mem::zeroed() };
    let received = unsafe {
        libc::recvfrom(
            sock,
            recv_buf.as_mut_ptr() as *mut libc::c_void,
            recv_buf.len(),
            0,
            &mut from as *mut _ as *mut libc::sockaddr,
            &mut from_len,
        )
    };
    if received < 0 {
        anyhow::bail!("recvfrom(v6) failed: {}", std::io::Error::last_os_error());
    }

    let rtt = start.elapsed().as_secs_f64() * 1000.0;
    let data: Vec<u8> = recv_buf[..received as usize]
        .iter()
        .map(|m| unsafe { m.assume_init() })
        .collect();

    // SOCK_RAW on IPv6 includes the 40-byte IPv6 header
    let icmp_start = if data.len() >= 40 {
        40 // Fixed IPv6 header size
    } else {
        0
    };
    let data = &data[icmp_start..];

    if data.len() < 8 {
        anyhow::bail!("ICMPv6 reply too short ({} bytes)", data.len());
    }
    if data[0] != 129 {
        anyhow::bail!("Unexpected ICMPv6 type: {}", data[0]);
    }
    let reply_id = u16::from_be_bytes([data[4], data[5]]);
    if reply_id != identifier {
        anyhow::bail!("ICMPv6 ID mismatch: expected {}, got {}", identifier, reply_id);
    }
    let reply_seq = u16::from_be_bytes([data[6], data[7]]);
    if reply_seq != seq {
        anyhow::bail!("ICMPv6 seq mismatch: expected {}, got {}", seq, reply_seq);
    }

    Ok(rtt)
}

/// RFC 1071 Internet checksum
fn icmp_checksum(data: &[u8]) -> u16 {
    let mut sum: u32 = 0;
    let mut i = 0;
    while i + 1 < data.len() {
        sum += u16::from_be_bytes([data[i], data[i + 1]]) as u32;
        i += 2;
    }
    if i < data.len() {
        sum += (data[i] as u32) << 8;
    }
    while sum >> 16 != 0 {
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    !(sum as u16)
}

/// Overall timeout for system ping subprocess (4 seconds)
const PING_SUBPROCESS_TIMEOUT_MS: u64 = 4000;

/// System ping command implementation
/// Parses ping output to extract actual RTT instead of measuring wall-clock time
async fn do_ping_system(addr: &str, _params: &ProbeParams) -> anyhow::Result<f64> {
    // addr is already resolved to the correct address family by resolve_host()
    // On macOS, ping doesn't support -4/-6 flags; use ping6 for IPv6 addresses
    // Note: macOS ping6 doesn't support -W flag
    let is_ipv6 = addr.contains(':');
    let ping_cmd = if is_ipv6 { "ping6" } else { "ping" };

    let mut cmd = Command::new(ping_cmd);
    cmd.arg("-c").arg("1");
    if !is_ipv6 {
        cmd.arg("-W").arg("1000"); // 1 second deadline (only for IPv4)
    }
    cmd.arg(addr);

    // Wrap the entire subprocess in a hard timeout
    let addr_owned = addr.to_string();
    let output = tokio::time::timeout(
        Duration::from_millis(PING_SUBPROCESS_TIMEOUT_MS),
        tokio::task::spawn_blocking(move || cmd.output()),
    )
    .await
    .map_err(|_| anyhow::anyhow!("ping subprocess timed out after {}ms for {}", PING_SUBPROCESS_TIMEOUT_MS, addr_owned))?
    .map_err(|e| anyhow::anyhow!("ping task join error: {}", e))?;

    let output = output?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        anyhow::bail!("ping failed: {}", stderr.trim())
    }

    // Parse RTT from ping output
    // macOS format: "64 bytes from 8.8.8.8: icmp_seq=0 ttl=116 time=29.173 ms"
    // Linux format: "64 bytes from 8.8.8.8: icmp_seq=1 ttl=116 time=29.2 ms"
    let stdout = String::from_utf8_lossy(&output.stdout);
    parse_ping_rtt(&stdout)
}

/// Parse RTT from ping output
fn parse_ping_rtt(output: &str) -> anyhow::Result<f64> {
    for line in output.lines() {
        if let Some(rtt) = extract_rtt_from_line(line) {
            return Ok(rtt);
        }
    }
    anyhow::bail!("Failed to parse RTT from ping output")
}

/// Extract RTT value from a single ping output line
fn extract_rtt_from_line(line: &str) -> Option<f64> {
    // Look for "time=" followed by a number
    let time_pos = line.find("time=")?;
    let after_time = &line[time_pos + 5..];
    
    // Find the end of the number (space or "ms")
    let end = after_time.find(|c: char| c.is_whitespace() || c == 'm').unwrap_or(after_time.len());
    let time_str = &after_time[..end];
    
    time_str.parse::<f64>().ok()
}


