use super::ProbeResult;
use dping::proto::{PingContent, ProbeContent};
use dping::stats::calculate_ping_stats;
use std::mem::MaybeUninit;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::time::{Duration, Instant};

/// ICMP Echo Request packet (20 bytes header + 32 bytes payload)
const ICMP_ECHO_REQUEST: u8 = 8;
const ICMP_ECHO_REPLY: u8 = 0;
const ICMP6_ECHO_REQUEST: u8 = 128;
const ICMP6_ECHO_REPLY: u8 = 129;

/// Resolve host to IP address
async fn resolve_host(host: &str, inet: Option<&str>) -> Result<IpAddr, String> {
    let addr_str = format!("{}:0", host);
    let addrs: Vec<_> = tokio::net::lookup_host(&addr_str)
        .await
        .map_err(|e| format!("Failed to resolve host: {}", e))?
        .collect();

    let ip = match inet {
        Some("ipv4") | Some("v4") => addrs.iter().find(|a| a.is_ipv4()).map(|a| a.ip()),
        Some("ipv6") | Some("v6") => addrs.iter().find(|a| a.is_ipv6()).map(|a| a.ip()),
        _ => addrs.first().map(|a| a.ip()),
    };

    ip.ok_or_else(|| format!("Failed to resolve host: {}", host))
}

/// Build ICMPv4 echo request packet
fn build_icmp4_packet(identifier: u16, seq: u16) -> Vec<u8> {
    let mut pkt = vec![0u8; 64]; // 8 header + 56 payload
    pkt[0] = ICMP_ECHO_REQUEST; // type
    pkt[1] = 0; // code
    // checksum at [2..4] — filled below
    pkt[4..6].copy_from_slice(&identifier.to_be_bytes());
    pkt[6..8].copy_from_slice(&seq.to_be_bytes());

    // payload: timestamp (ms since epoch)
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    pkt[8..16].copy_from_slice(&(ts as u64).to_be_bytes());

    let csum = ipv4_checksum(&pkt);
    pkt[2..4].copy_from_slice(&csum.to_be_bytes());
    pkt
}

/// Build ICMPv6 echo request packet (checksum is computed by kernel)
fn build_icmp6_packet(identifier: u16, seq: u16) -> Vec<u8> {
    let mut pkt = vec![0u8; 64];
    pkt[0] = ICMP6_ECHO_REQUEST;
    pkt[1] = 0;
    // checksum at [2..4] — kernel fills it
    pkt[4..6].copy_from_slice(&identifier.to_be_bytes());
    pkt[6..8].copy_from_slice(&seq.to_be_bytes());

    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis();
    pkt[8..16].copy_from_slice(&(ts as u64).to_be_bytes());
    pkt
}

/// RFC 1071 Internet checksum
fn ipv4_checksum(data: &[u8]) -> u16 {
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

/// Send one ICMPv4 echo and wait for echo reply. Returns RTT in ms.
fn icmp4_ping(addr: Ipv4Addr, identifier: u16, seq: u16, timeout: Duration) -> Result<f64, String> {
    // Use SOCK_RAW so the kernel does NOT override our ICMP identifier
    let sock = unsafe { libc::socket(libc::AF_INET, libc::SOCK_RAW, libc::IPPROTO_ICMP) };
    if sock < 0 {
        return Err(format!("socket() failed: {}", std::io::Error::last_os_error()));
    }
    // Set receive timeout
    let tv = libc::timeval {
        tv_sec: timeout.as_secs() as _,
        tv_usec: timeout.subsec_micros() as _,
    };
    unsafe {
        libc::setsockopt(
            sock,
            libc::SOL_SOCKET,
            libc::SO_RCVTIMEO,
            &tv as *const _ as *const libc::c_void,
            std::mem::size_of_val(&tv) as libc::socklen_t,
        );
    }

    let pkt = build_icmp4_packet(identifier, seq);

    // destination sockaddr_in
    let mut dest: libc::sockaddr_in = unsafe { std::mem::zeroed() };
    dest.sin_family = libc::AF_INET as _;
    dest.sin_port = 0;
    dest.sin_addr = libc::in_addr {
        s_addr: u32::from_ne_bytes(addr.octets()),
    };

    let start = Instant::now();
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
        unsafe { libc::close(sock); }
        return Err(format!("sendto() failed: {}", std::io::Error::last_os_error()));
    }

    // receive reply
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
    unsafe { libc::close(sock); }

    if received < 0 {
        return Err(format!("recvfrom() failed: {}", std::io::Error::last_os_error()));
    }

    let rtt = start.elapsed().as_secs_f64() * 1000.0;
    let data: Vec<u8> = recv_buf[..received as usize]
        .iter()
        .map(|m| unsafe { m.assume_init() })
        .collect();

    // On macOS, SOCK_DGRAM+IPPROTO_ICMP may include the IP header.
    // Detect by checking if first byte looks like IPv4 header (version=4, IHL=5 → 0x45=69).
    let icmp_start = if data.len() >= 20 && (data[0] >> 4) == 4 {
        let ihl = (data[0] & 0x0F) as usize * 4;
        if ihl >= 20 && data.len() > ihl {
            ihl
        } else {
            0
        }
    } else {
        0
    };
    let data = &data[icmp_start..];

    if data.len() < 8 {
        return Err(format!("ICMP reply too short ({} bytes, start={})", data.len(), icmp_start));
    }

    if data[0] != ICMP_ECHO_REPLY {
        return Err(format!("Unexpected ICMP type: {} (start={})", data[0], icmp_start));
    }
    let reply_id = u16::from_be_bytes([data[4], data[5]]);
    if reply_id != identifier {
        return Err(format!("ICMP ID mismatch: expected {}, got {}", identifier, reply_id));
    }
    let reply_seq = u16::from_be_bytes([data[6], data[7]]);
    if reply_seq != seq {
        return Err(format!("ICMP seq mismatch: expected {}, got {}", seq, reply_seq));
    }

    Ok(rtt)
}

/// Send one ICMPv6 echo and wait for echo reply. Returns RTT in ms.
fn icmp6_ping(addr: Ipv6Addr, identifier: u16, seq: u16, timeout: Duration) -> Result<f64, String> {
    // Use SOCK_RAW so the kernel does NOT override our ICMP identifier
    let sock = unsafe { libc::socket(libc::AF_INET6, libc::SOCK_RAW, libc::IPPROTO_ICMPV6) };
    if sock < 0 {
        return Err(format!("socket(IPV6) failed: {}", std::io::Error::last_os_error()));
    }
    let tv = libc::timeval {
        tv_sec: timeout.as_secs() as _,
        tv_usec: timeout.subsec_micros() as _,
    };
    unsafe {
        libc::setsockopt(
            sock,
            libc::SOL_SOCKET,
            libc::SO_RCVTIMEO,
            &tv as *const _ as *const libc::c_void,
            std::mem::size_of_val(&tv) as libc::socklen_t,
        );
    }

    let pkt = build_icmp6_packet(identifier, seq);

    let mut dest: libc::sockaddr_in6 = unsafe { std::mem::zeroed() };
    dest.sin6_family = libc::AF_INET6 as _;
    dest.sin6_addr = libc::in6_addr {
        s6_addr: addr.octets(),
    };

    let start = Instant::now();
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
        unsafe { libc::close(sock); }
        return Err(format!("sendto(v6) failed: {}", std::io::Error::last_os_error()));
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
    unsafe { libc::close(sock); }

    if received < 0 {
        return Err(format!("recvfrom(v6) failed: {}", std::io::Error::last_os_error()));
    }

    let rtt = start.elapsed().as_secs_f64() * 1000.0;
    let data: Vec<u8> = recv_buf[..received as usize]
        .iter()
        .map(|m| unsafe { m.assume_init() })
        .collect();

    if data.len() < 8 {
        return Err("ICMPv6 reply too short".into());
    }
    if data[0] != ICMP6_ECHO_REPLY {
        return Err(format!("Unexpected ICMPv6 type: {}", data[0]));
    }
    let reply_id = u16::from_be_bytes([data[4], data[5]]);
    if reply_id != identifier {
        return Err(format!("ICMPv6 ID mismatch: expected {}, got {}", identifier, reply_id));
    }

    Ok(rtt)
}

/// Execute ICMP probe (requires root / CAP_NET_RAW)
pub async fn probe(params: &super::ProbeParams) -> Result<ProbeResult, String> {
    let addr = resolve_host(&params.target, params.inet.as_deref()).await?;
    let identifier = std::process::id() as u16;
    let timeout = Duration::from_millis(params.timeout_ms);

    let mut results: Vec<Option<f64>> = Vec::with_capacity(params.count as usize);

    for i in 0..params.count {
        let rtt = match addr {
            IpAddr::V4(v4) => icmp4_ping(v4, identifier, i as u16, timeout),
            IpAddr::V6(v6) => icmp6_ping(v6, identifier, i as u16, timeout),
        };

        match rtt {
            Ok(ms) => {
                tracing::debug!("ICMP ping {} seq={}: {:.2}ms", addr, i, ms);
                results.push(Some(ms));
            }
            Err(e) => {
                tracing::debug!("ICMP ping {} seq={}: error: {}", addr, i, e);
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
        dns_server: "system".to_string(),
        resolve_ip: addr.to_string(),
        target_ip: addr.to_string(),
        ping_mode: Some("native".to_string()),
        tcping_mode: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_build_icmp4_packet() {
        let pkt = build_icmp4_packet(1234, 5678);
        assert_eq!(pkt[0], ICMP_ECHO_REQUEST);
        assert_eq!(pkt[1], 0);
        let id = u16::from_be_bytes([pkt[4], pkt[5]]);
        assert_eq!(id, 1234);
        let seq = u16::from_be_bytes([pkt[6], pkt[7]]);
        assert_eq!(seq, 5678);
        // checksum should be non-zero
        let csum = u16::from_be_bytes([pkt[2], pkt[3]]);
        assert_ne!(csum, 0);
    }

    #[test]
    fn test_build_icmp6_packet() {
        let pkt = build_icmp6_packet(1234, 5678);
        assert_eq!(pkt[0], ICMP6_ECHO_REQUEST);
        assert_eq!(pkt[1], 0);
        let id = u16::from_be_bytes([pkt[4], pkt[5]]);
        assert_eq!(id, 1234);
        let seq = u16::from_be_bytes([pkt[6], pkt[7]]);
        assert_eq!(seq, 5678);
    }

    #[test]
    fn test_ipv4_checksum_roundtrip() {
        let mut pkt = build_icmp4_packet(1, 1);
        // Set checksum field to 0 before computing
        pkt[2] = 0;
        pkt[3] = 0;
        let csum = ipv4_checksum(&pkt);
        pkt[2..4].copy_from_slice(&csum.to_be_bytes());
        // Verify: checksum of the packet with correct checksum should be 0
        let verify = ipv4_checksum(&pkt);
        assert_eq!(verify, 0, "checksum verification failed");
    }

    #[test]
    fn test_icmp4_ping_localhost() {
        // Requires root — check permission error gracefully
        let result = icmp4_ping(Ipv4Addr::LOCALHOST, 9999, 0, Duration::from_secs(1));
        if let Err(e) = &result {
            // Expected: permission denied without root
            assert!(
                e.contains("Permission denied") || e.contains("Operation not permitted") || e.contains("sendto"),
                "Unexpected error: {}",
                e
            );
        }
        // If running as root, it should succeed
        if let Ok(rtt) = result {
            assert!(rtt >= 0.0);
        }
    }
}