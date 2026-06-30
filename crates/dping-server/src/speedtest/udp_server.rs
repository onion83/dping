use dping::config::SpeedtestServerConfig;
use dping::config::SpeedtestParams;
use dping::params::{UDP_CTRL_PROG, UDP_CTRL_RESULT, UDP_CTRL_DONE, UDP_CTRL_MAX_LEN};
use std::sync::Arc;
use std::time::Duration;
use tokio::net::UdpSocket;

/// Default test duration (seconds) when the client does not specify one.
const DEFAULT_DURATION_SECS: u64 = 10;
/// Hard upper bound on test duration to prevent abuse.
const MAX_DURATION_SECS: u64 = 120;

pub async fn run_udp_speedtest(config: Arc<SpeedtestServerConfig>, addr: &str) -> anyhow::Result<()> {
    let socket = Arc::new(UdpSocket::bind(addr).await?);
    tracing::info!("UDP speedtest server listening on {}", addr);

    let params = SpeedtestParams::from_tweak(&config.tweak);

    // Apply socket tuning
    let sock_ref = socket2::SockRef::from(&socket);
    if let Some(val) = params.udp_recv_buffer {
        let _ = sock_ref.set_recv_buffer_size(val);
    }
    if let Some(val) = params.udp_send_buffer {
        let _ = sock_ref.set_send_buffer_size(val);
    }

    tracing::info!(
        "UDP speedtest params: packet_size={}, recv_buf={:?}, send_buf={:?}",
        params.udp_packet_size,
        params.udp_recv_buffer,
        params.udp_send_buffer,
    );

    let use_random = config.data == "random";
    let recv_buf_size = std::cmp::max(65536, params.udp_packet_size + 4);
    let mut buf = vec![0u8; recv_buf_size];

    loop {
        let (n, peer) = socket.recv_from(&mut buf).await?;
        let request = String::from_utf8_lossy(&buf[..n]).trim().to_string();

        let parts: Vec<&str> = request.split_whitespace().collect();
        let cmd = parts.first().copied().unwrap_or("");
        let duration_secs: u64 = parts
            .get(1)
            .and_then(|s| s.parse().ok())
            .unwrap_or(DEFAULT_DURATION_SECS)
            .clamp(1, MAX_DURATION_SECS);

        match cmd {
            "DOWNLOAD" => {
                let socket_clone = socket.clone();
                let use_random_clone = use_random;
                let pkt_size = params.udp_packet_size;
                tokio::spawn(async move {
                    send_udp_data(&socket_clone, peer, use_random_clone, duration_secs, pkt_size).await;
                });
            }
            "UPLOAD" => {
                let socket_clone = socket.clone();
                let recv_sz = recv_buf_size;
                tokio::spawn(async move {
                    receive_udp_upload(&socket_clone, peer, duration_secs, recv_sz).await;
                });
            }
            _ => {
                let _ = socket.send_to(b"OK", peer).await;
            }
        }
    }
}

async fn send_udp_data(socket: &UdpSocket, peer: std::net::SocketAddr, use_random: bool, duration_secs: u64, packet_size: usize) {
    let mut rng = fastrand::Rng::new();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(duration_secs);

    let mut chunk = vec![0u8; packet_size];
    if use_random {
        for byte in chunk.iter_mut() {
            *byte = rng.u8(..);
        }
    }

    let mut packet = vec![0u8; 4 + packet_size];
    let mut seq: u32 = 0;
    let mut bytes_sent: u64 = 0;

    let mut prog_interval = tokio::time::interval(Duration::from_secs(1));
    prog_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    prog_interval.tick().await; // skip immediate

    loop {
        packet[..4].copy_from_slice(&seq.to_be_bytes());
        packet[4..].copy_from_slice(&chunk);

        tokio::select! {
            biased;
            _ = tokio::time::sleep_until(deadline) => {
                break;
            }
            _ = prog_interval.tick() => {
                // 下载方向服务端无丢包，PROG 形如 `PROG <bytes> 0 0 0.00`
                let ctrl = format!("{} {} 0 0 0.00\n", UDP_CTRL_PROG, bytes_sent);
                let _ = socket.send_to(ctrl.as_bytes(), peer).await;
                // 不发送数据包此轮，下一轮重发同 seq
                continue;
            }
            res = socket.send_to(&packet, peer) => {
                match res {
                    Ok(_) => {
                        bytes_sent += packet.len() as u64;
                        seq = seq.wrapping_add(1);
                    }
                    Err(_) => break,
                }
            }
        }
    }

    // 发送 RESULT（下载方向丢包统计为 0）然后 DONE
    let result = format!("{} {} 0 0 0.00\n", UDP_CTRL_RESULT, bytes_sent);
    let _ = socket.send_to(result.as_bytes(), peer).await;
    let _ = socket.send_to(UDP_CTRL_DONE, peer).await;
    tracing::debug!("UDP download: sent {} bytes, {} packets", bytes_sent, seq);
}

async fn receive_udp_upload(socket: &UdpSocket, peer: std::net::SocketAddr, duration_secs: u64, recv_buf_size: usize) {
    let mut buf = vec![0u8; recv_buf_size];
    let deadline = tokio::time::Instant::now() + Duration::from_secs(duration_secs);
    let mut received: u64 = 0;

    // seq 状态机
    let mut expected_seq: u32 = 0;
    let mut last_max_seq: u32 = 0;
    let mut lost: u64 = 0;
    let mut out_of_order: u64 = 0;
    let mut duplicate: u64 = 0;
    let mut packets: u64 = 0;
    let mut last_recv: Option<std::time::Instant> = None;
    let mut last_transit: f64 = 0.0;
    let mut jitter: f64 = 0.0;

    let mut prog_interval = tokio::time::interval(Duration::from_secs(1));
    prog_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    prog_interval.tick().await;

    loop {
        tokio::select! {
            biased;
            _ = prog_interval.tick() => {
                let total = expected_seq as u64;
                let ctrl = format!("{} {} {} {} {:.2}\n", UDP_CTRL_PROG, received, lost, total, jitter);
                let _ = socket.send_to(ctrl.as_bytes(), peer).await;
            }
            r = socket.recv_from(&mut buf) => {
                match r {
                    Ok((n, from)) if from == peer => {
                        // DONE marker
                        if n == UDP_CTRL_DONE.len() && &buf[..n] == UDP_CTRL_DONE {
                            break;
                        }
                        // 控制包判断（长度 <= 阈值且文本前缀匹配）
                        if n <= UDP_CTRL_MAX_LEN {
                            let s = String::from_utf8_lossy(&buf[..n]);
                            let t = s.trim();
                            if t.starts_with(UDP_CTRL_PROG) || t.starts_with(UDP_CTRL_RESULT) {
                                continue;
                            }
                        }
                        // 数据包: 前 4 字节为 seq
                        if n >= 4 {
                            let seq = u32::from_be_bytes([buf[0], buf[1], buf[2], buf[3]]);
                            packets += 1;
                            received += n as u64;

                            // seq 状态机
                            if seq == expected_seq {
                                expected_seq = seq.wrapping_add(1);
                                if seq > last_max_seq || (last_max_seq == 0 && seq == 0) {
                                    last_max_seq = seq;
                                }
                            } else {
                                // 使用回绕安全比较
                                let gap = seq.wrapping_sub(expected_seq);
                                if gap > 0 && gap < u32::MAX / 2 {
                                    // 丢包
                                    lost += gap as u64;
                                    expected_seq = seq.wrapping_add(1);
                                    last_max_seq = seq;
                                } else if seq <= last_max_seq {
                                    // 重复或乱序回退
                                    if seq < expected_seq.wrapping_sub(1) {
                                        out_of_order += 1;
                                    } else {
                                        duplicate += 1;
                                    }
                                } else {
                                    out_of_order += 1;
                                }
                            }

                            // jitter (RFC 3550 简化版)
                            let now = std::time::Instant::now();
                            if let Some(prev) = last_recv {
                                let transit = now.duration_since(prev).as_secs_f64() * 1000.0;
                                let delta = (transit - last_transit).abs();
                                jitter += delta - (jitter / 16.0);
                                last_transit = transit;
                            }
                            last_recv = Some(now);
                        }
                    }
                    _ => {}
                }
            }
            _ = tokio::time::sleep_until(deadline) => {
                break;
            }
        }
    }

    // 最终 RESULT（含丢包统计 + jitter）
    let total = expected_seq as u64;
    let result = format!("{} {} {} {} {:.2}\n", UDP_CTRL_RESULT, received, lost, total, jitter);
    let _ = socket.send_to(result.as_bytes(), peer).await;
    let _ = socket.send_to(UDP_CTRL_DONE, peer).await;
    tracing::debug!(
        "UDP upload: received {} bytes, {} packets, lost {}, ooo {}, dup {}, jitter {:.2}ms",
        received, packets, lost, out_of_order, duplicate, jitter
    );
}
