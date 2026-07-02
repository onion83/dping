use dping::config::SpeedtestServerConfig;
use dping::config::SpeedtestParams;
use dping::params::{UDP_CTRL_PROG, UDP_CTRL_RESULT, UDP_CTRL_DONE, UDP_CTRL_MAX_LEN};
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::net::UdpSocket;
use tokio::sync::mpsc;

/// Default test duration (seconds) when the client does not specify one.
const DEFAULT_DURATION_SECS: u64 = 10;
/// Hard upper bound on test duration to prevent abuse.
const MAX_DURATION_SECS: u64 = 120;

/// A per-peer upload session. The main dispatch loop forwards raw packets
/// here via an mpsc channel, so only ONE task ever calls recv on the socket.
struct UploadSession {
    tx: mpsc::Sender<(usize, Vec<u8>)>,
}

pub async fn run_udp_speedtest(config: Arc<SpeedtestServerConfig>, addr: &str) -> anyhow::Result<()> {
    let socket = Arc::new(UdpSocket::bind(addr).await?);
    tracing::info!("UDP speedtest server listening on {}", addr);

    let params = SpeedtestParams::from_tweak(&config.tweak);

    // Apply socket tuning with diagnostic logging
    let sock_ref = socket2::SockRef::from(&socket);
    if let Some(val) = params.udp_recv_buffer {
        let _ = sock_ref.set_recv_buffer_size(val);
        let actual = sock_ref.recv_buffer_size().unwrap_or(0);
        if actual < val {
            tracing::warn!(
                "UDP recv buffer: requested {} bytes, got {} bytes (kernel limit?). \
                 Try: sysctl -w net.core.rmem_max={}",
                val, actual, val
            );
        } else {
            tracing::info!("UDP recv buffer: {} bytes", actual);
        }
    }
    if let Some(val) = params.udp_send_buffer {
        let _ = sock_ref.set_send_buffer_size(val);
        let actual = sock_ref.send_buffer_size().unwrap_or(0);
        if actual < val {
            tracing::warn!(
                "UDP send buffer: requested {} bytes, got {} bytes (kernel limit?). \
                 Try: sysctl -w net.core.wmem_max={}",
                val, actual, val
            );
        } else {
            tracing::info!("UDP send buffer: {} bytes", actual);
        }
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

    // Active upload sessions, keyed by peer address.
    // Only the main loop calls recv_from on the socket; data packets are
    // forwarded to the appropriate session via mpsc channel.
    let mut upload_sessions: HashMap<SocketAddr, UploadSession> = HashMap::new();

    loop {
        let (n, peer) = socket.recv_from(&mut buf).await?;

        // If this peer has an active upload session, forward the raw packet.
        if let Some(session) = upload_sessions.get(&peer) {
            // Forward raw packet data to the upload task
            let packet_data = buf[..n].to_vec();
            if session.tx.try_send((n, packet_data)).is_err() {
                // Channel full or closed — session ended, remove it
                upload_sessions.remove(&peer);
            }
            continue;
        }

        // Not an active upload session — parse as a command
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
                // Create a channel for this upload session
                let (tx, rx) = mpsc::channel::<(usize, Vec<u8>)>(8192);
                upload_sessions.insert(peer, UploadSession { tx });

                let socket_clone = socket.clone();
                let recv_sz = recv_buf_size;
                tokio::spawn(async move {
                    receive_udp_upload(&socket_clone, peer, duration_secs, recv_sz, rx).await;
                });
            }
            _ => {
                let _ = socket.send_to(b"OK", peer).await;
            }
        }
    }
}

async fn send_udp_data(socket: &UdpSocket, peer: SocketAddr, use_random: bool, duration_secs: u64, packet_size: usize) {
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
    let mut send_errors: u64 = 0;

    // Progress tracking — non-blocking: check elapsed time inline in send loop
    let start = tokio::time::Instant::now();
    let mut last_prog_sec: u64 = 0;

    // Pacing: rely on kernel backpressure (socket buffer) to pace sends naturally.
    // When the send buffer is full, send_to blocks until the kernel drains it —
    // this is the same strategy iperf3 uses for maximum throughput.
    // Do NOT wrap in timeout or add artificial sleeps — they destroy throughput.

    loop {
        if tokio::time::Instant::now() >= deadline {
            break;
        }

        packet[..4].copy_from_slice(&seq.to_be_bytes());
        packet[4..].copy_from_slice(&chunk);

        // Direct send — kernel backpressure paces naturally
        match socket.send_to(&packet, peer).await {
            Ok(_) => {
                bytes_sent += packet.len() as u64;
                seq = seq.wrapping_add(1);
            }
            Err(_) => {
                send_errors += 1;
                if send_errors > 100 {
                    break; // too many errors, abort
                }
            }
        }

        // Inline progress reporting every second (non-blocking check)
        let elapsed = start.elapsed().as_secs();
        if elapsed > last_prog_sec {
            last_prog_sec = elapsed;
            let ctrl = format!("{} {} 0 0 0.00\n", UDP_CTRL_PROG, bytes_sent);
            let _ = socket.send_to(ctrl.as_bytes(), peer).await;
        }
    }

    // 发送 RESULT（下载方向丢包统计为 0）然后 DONE
    let result = format!("{} {} 0 0 0.00\n", UDP_CTRL_RESULT, bytes_sent);
    let _ = socket.send_to(result.as_bytes(), peer).await;
    let _ = socket.send_to(UDP_CTRL_DONE, peer).await;
    tracing::debug!("UDP download: sent {} bytes, {} packets, {} send errors", bytes_sent, seq, send_errors);
}

/// UDP upload receiver — receives packets forwarded by the main dispatch loop
/// via an mpsc channel. Does NOT call recv_from on the shared socket.
async fn receive_udp_upload(
    socket: &UdpSocket,
    peer: SocketAddr,
    duration_secs: u64,
    _recv_buf_size: usize,
    mut rx: mpsc::Receiver<(usize, Vec<u8>)>,
) {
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

    // Progress tracking — non-blocking inline check
    let start = tokio::time::Instant::now();
    let mut last_prog_sec: u64 = 0;

    loop {
        // Check deadline
        let now_instant = tokio::time::Instant::now();
        if now_instant >= deadline {
            break;
        }

        // Inline progress reporting every second
        let elapsed = now_instant.duration_since(start).as_secs();
        if elapsed > last_prog_sec {
            last_prog_sec = elapsed;
            let total = expected_seq as u64;
            let ctrl = format!("{} {} {} {} {:.2}\n", UDP_CTRL_PROG, received, lost, total, jitter);
            let _ = socket.send_to(ctrl.as_bytes(), peer).await;
        }

        // Drain all available packets from the channel without yielding
        let mut batch_count = 0u32;
        loop {
            match rx.try_recv() {
                Ok((n, buf)) => {
                    // DONE marker
                    if n == UDP_CTRL_DONE.len() && buf[..n] == *UDP_CTRL_DONE {
                        let total = expected_seq as u64;
                        let result = format!("{} {} {} {} {:.2}\n", UDP_CTRL_RESULT, received, lost, total, jitter);
                        let _ = socket.send_to(result.as_bytes(), peer).await;
                        let _ = socket.send_to(UDP_CTRL_DONE, peer).await;
                        tracing::debug!(
                            "UDP upload: received {} bytes, {} packets, lost {}, ooo {}, dup {}, jitter {:.2}ms",
                            received, packets, lost, out_of_order, duplicate, jitter
                        );
                        return;
                    }
                    // 控制包判断
                    if n <= UDP_CTRL_MAX_LEN {
                        let s = std::str::from_utf8(&buf[..n]).unwrap_or("");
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

                        // seq 状态机 — fast path for in-order packets
                        if seq == expected_seq {
                            expected_seq = seq.wrapping_add(1);
                            if seq > last_max_seq || (last_max_seq == 0 && seq == 0) {
                                last_max_seq = seq;
                            }
                        } else {
                            let gap = seq.wrapping_sub(expected_seq);
                            if gap > 0 && gap < u32::MAX / 2 {
                                lost += gap as u64;
                                expected_seq = seq.wrapping_add(1);
                                last_max_seq = seq;
                            } else if seq <= last_max_seq {
                                if seq < expected_seq.wrapping_sub(1) {
                                    out_of_order += 1;
                                } else {
                                    duplicate += 1;
                                }
                            } else {
                                out_of_order += 1;
                            }
                        }

                        // jitter (RFC 3550 simplified) — sample every 64th packet
                        if packets & 63 == 0 {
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
                    batch_count += 1;
                }
                Err(mpsc::error::TryRecvError::Empty) => {
                    break; // No more packets, yield to tokio
                }
                Err(mpsc::error::TryRecvError::Disconnected) => {
                    // Channel closed, session ended
                    break;
                }
            }
        }

        // If we processed a batch, loop immediately to check deadline + drain again.
        // If no packets were ready, yield to tokio via recv timeout.
        if batch_count == 0 {
            // Yield to tokio — wait for a packet or deadline
            tokio::select! {
                biased;
                _ = tokio::time::sleep_until(deadline) => { break; }
                msg = rx.recv() => {
                    match msg {
                        Some((n, buf)) => {
                            // DONE marker
                            if n == UDP_CTRL_DONE.len() && buf[..n] == *UDP_CTRL_DONE {
                                break;
                            }
                            // 控制包判断
                            if n <= UDP_CTRL_MAX_LEN {
                                let s = std::str::from_utf8(&buf[..n]).unwrap_or("");
                                let t = s.trim();
                                if t.starts_with(UDP_CTRL_PROG) || t.starts_with(UDP_CTRL_RESULT) {
                                    continue;
                                }
                            }
                            // 数据包
                            if n >= 4 {
                                let seq = u32::from_be_bytes([buf[0], buf[1], buf[2], buf[3]]);
                                packets += 1;
                                received += n as u64;
                                if seq == expected_seq {
                                    expected_seq = seq.wrapping_add(1);
                                    if seq > last_max_seq || (last_max_seq == 0 && seq == 0) {
                                        last_max_seq = seq;
                                    }
                                } else {
                                    let gap = seq.wrapping_sub(expected_seq);
                                    if gap > 0 && gap < u32::MAX / 2 {
                                        lost += gap as u64;
                                        expected_seq = seq.wrapping_add(1);
                                        last_max_seq = seq;
                                    } else if seq <= last_max_seq {
                                        if seq < expected_seq.wrapping_sub(1) {
                                            out_of_order += 1;
                                        } else {
                                            duplicate += 1;
                                        }
                                    } else {
                                        out_of_order += 1;
                                    }
                                }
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
                        None => { break; } // Channel closed
                    }
                }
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
