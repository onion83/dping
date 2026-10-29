use dping::config::SpeedtestParams;
use dping::config::SpeedtestServerConfig;
use dping::params::{
    UDP_CTRL_CHALLENGE, UDP_CTRL_DONE, UDP_CTRL_PROG, UDP_CTRL_READY, UDP_CTRL_RESULT,
};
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

/// Maximum concurrent upload sessions. Without a cap, a flood of (possibly
/// spoofed) UPLOAD requests would grow the session table and task count
/// without bound.
const MAX_SESSIONS: usize = 256;
/// Upload sessions with no packet activity for this long are evicted.
const SESSION_IDLE_TIMEOUT: Duration = Duration::from_secs(30);
/// Minimum interval between challenge replies to the same peer, so the
/// challenge mechanism itself cannot be used as a small-scale reflector.
const CHALLENGE_MIN_INTERVAL: Duration = Duration::from_secs(1);
/// Upper bound for the challenge bookkeeping map before forced pruning.
const MAX_CHALLENGE_ENTRIES: usize = 4096;

/// A per-peer upload session. The main dispatch loop forwards raw packets
/// here via an mpsc channel, so only ONE task ever calls recv on the socket.
struct UploadSession {
    tx: mpsc::Sender<Vec<u8>>,
    last_activity: tokio::time::Instant,
}

/// Derive the anti-amplification challenge token for a peer address:
/// `SHA-256(secret || "dping-udp-challenge-v1" || addr)` truncated to 16 hex
/// chars. The token is bound to the full socket address, so an attacker who
/// spoofs a victim's source IP cannot learn the victim's token (they never
/// receive the challenge) and the server never streams bulk data their way.
fn make_token(secret: &[u8; 16], peer: &SocketAddr) -> String {
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(secret);
    h.update(b"dping-udp-challenge-v1");
    h.update(peer.to_string().as_bytes());
    let digest = h.finalize();
    digest[..8].iter().map(|b| format!("{:02x}", b)).collect()
}

fn verify_token(secret: &[u8; 16], peer: &SocketAddr, token: Option<&str>) -> bool {
    match token {
        Some(t) if t.len() == 16 && t.bytes().all(|b| b.is_ascii_hexdigit()) => {
            t == make_token(secret, peer)
        }
        _ => false,
    }
}

pub async fn run_udp_speedtest(
    config: Arc<SpeedtestServerConfig>,
    addr: &str,
) -> anyhow::Result<()> {
    let socket = Arc::new(UdpSocket::bind(addr).await?);
    tracing::info!("UDP speedtest server listening on {}", addr);

    let params = SpeedtestParams::from_tweak(&config.tweak);
    anyhow::ensure!(
        (1..=65_503).contains(&params.udp_packet_size),
        "UDP payload size must be between 1 and 65503 bytes"
    );

    // Apply socket tuning with diagnostic logging
    let sock_ref = socket2::SockRef::from(&socket);
    if let Some(val) = params.udp_recv_buffer {
        let _ = sock_ref.set_recv_buffer_size(val);
        let actual = sock_ref.recv_buffer_size().unwrap_or(0);
        if actual < val {
            tracing::warn!(
                "UDP recv buffer: requested {} bytes, got {} bytes (kernel limit?). \
                 Try: sysctl -w net.core.rmem_max={}",
                val,
                actual,
                val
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
                val,
                actual,
                val
            );
        } else {
            tracing::info!("UDP send buffer: {} bytes", actual);
        }
    }

    tracing::info!(
        "UDP speedtest params: packet_size={}, recv_buf={:?}, send_buf={:?} (challenge handshake mandatory)",
        params.udp_packet_size,
        params.udp_recv_buffer,
        params.udp_send_buffer,
    );

    let use_random = config.data == "random";
    let recv_buf_size = std::cmp::max(65536, params.udp_packet_size + 4);
    let mut buf = vec![0u8; recv_buf_size];

    // Per-server-start secret for challenge tokens. Rotating on restart is
    // fine: in-flight tests just re-handshake.
    let secret: [u8; 16] = fastrand::Rng::new().u128(..).to_be_bytes();

    // Active upload sessions, keyed by peer address.
    // Only the main loop calls recv_from on the socket; data packets are
    // forwarded to the appropriate session via mpsc channel.
    let mut upload_sessions: HashMap<SocketAddr, UploadSession> = HashMap::new();
    // Rate limiter for challenge replies, keyed by peer address.
    let mut last_challenge: HashMap<SocketAddr, tokio::time::Instant> = HashMap::new();

    let mut downloads: HashMap<SocketAddr, tokio::task::JoinHandle<()>> = HashMap::new();
    loop {
        let (n, peer) = match socket.recv_from(&mut buf).await {
            Ok(r) => r,
            Err(e) => {
                // A transient socket error (e.g. ICMP port-unreachable from a
                // previously contacted peer) must not take down the server.
                tracing::warn!("UDP speedtest recv error: {}", e);
                continue;
            }
        };

        // If this peer has an active upload session, forward the raw packet.
        if let Some(session) = upload_sessions.get_mut(&peer) {
            if buf[..n].starts_with(b"UPLOAD ") && n < 128 {
                // A lost READY triggers a retry; do not interpret it as sequence data.
                let _ = socket.send_to(UDP_CTRL_READY.as_bytes(), peer).await;
                continue;
            }
            session.last_activity = tokio::time::Instant::now();
            let packet_data = buf[..n].to_vec();
            match session.tx.try_send(packet_data) {
                Ok(()) => {}
                Err(mpsc::error::TrySendError::Closed(_)) => {
                    // Receiver task finished — session really ended.
                    upload_sessions.remove(&peer);
                }
                Err(mpsc::error::TrySendError::Full(_)) => {
                    // Receiver task is draining slower than the client sends.
                    // Drop this packet: the resulting seq gap is correctly
                    // counted as lost by the session's SeqStats. Keep the
                    // session alive — a temporary backlog must not kill it.
                }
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
        let token = parts.get(2).copied();

        match cmd {
            "DOWNLOAD" | "UPLOAD" => {
                // Anti-amplification gate (mandatory): before streaming bulk
                // data to an address, require proof that the peer can actually
                // receive at that address (i.e. it saw the challenge token).
                // A spoofed source address cannot answer, so we never become
                // a reflector.
                if !verify_token(&secret, &peer, token) {
                    let now = tokio::time::Instant::now();
                    let allowed = last_challenge
                        .get(&peer)
                        .is_none_or(|t| now.duration_since(*t) >= CHALLENGE_MIN_INTERVAL);
                    if allowed {
                        let reply =
                            format!("{} {}\n", UDP_CTRL_CHALLENGE, make_token(&secret, &peer));
                        let _ = socket.send_to(reply.as_bytes(), peer).await;
                        last_challenge.insert(peer, now);
                        if last_challenge.len() > MAX_CHALLENGE_ENTRIES {
                            last_challenge
                                .retain(|_, t| now.duration_since(*t) < Duration::from_secs(60));
                        }
                    }
                    continue;
                }

                match cmd {
                    "DOWNLOAD" => {
                        downloads.retain(|_, task| !task.is_finished());
                        if downloads.contains_key(&peer) {
                            continue;
                        }
                        if downloads.len() >= MAX_SESSIONS {
                            let _ = socket.send_to(b"BUSY\n", peer).await;
                            continue;
                        }
                        let socket_clone = socket.clone();
                        let use_random_clone = use_random;
                        let pkt_size = params.udp_packet_size;
                        let task = tokio::spawn(async move {
                            send_udp_data(
                                &socket_clone,
                                peer,
                                use_random_clone,
                                duration_secs,
                                pkt_size,
                            )
                            .await;
                        });
                        downloads.insert(peer, task);
                    }
                    "UPLOAD" => {
                        // Enforce the session cap; evict idle sessions first.
                        let now = tokio::time::Instant::now();
                        upload_sessions.retain(|_, s| {
                            !s.tx.is_closed()
                                && now.duration_since(s.last_activity) < SESSION_IDLE_TIMEOUT
                        });
                        if upload_sessions.len() >= MAX_SESSIONS {
                            let _ = socket.send_to(b"BUSY\n", peer).await;
                            continue;
                        }

                        // Create a channel for this upload session
                        let (tx, rx) = mpsc::channel::<Vec<u8>>(8192);
                        upload_sessions.insert(
                            peer,
                            UploadSession {
                                tx,
                                last_activity: tokio::time::Instant::now(),
                            },
                        );
                        // Acknowledge so the client can start sending immediately.
                        let _ = socket.send_to(UDP_CTRL_READY.as_bytes(), peer).await;

                        let socket_clone = socket.clone();
                        tokio::spawn(async move {
                            receive_udp_upload(&socket_clone, peer, duration_secs, rx).await;
                        });
                    }
                    _ => unreachable!(),
                }
            }
            _ => {
                let _ = socket.send_to(b"OK", peer).await;
            }
        }
    }
}

async fn send_udp_data(
    socket: &UdpSocket,
    peer: SocketAddr,
    use_random: bool,
    duration_secs: u64,
    packet_size: usize,
) {
    let mut rng = fastrand::Rng::new();
    let deadline = tokio::time::Instant::now() + Duration::from_secs(duration_secs);

    // packet 布局: [seq:4][payload]。payload 在循环外填充一次（随机或零），
    // 循环内只更新前 4 字节 seq——避免每包 packet_size 的白 memcpy。
    let mut packet = vec![0u8; 4 + packet_size];
    if use_random {
        for byte in packet[4..].iter_mut() {
            *byte = rng.u8(..);
        }
    }

    let mut seq: u32 = 0;
    let mut packets_sent: u64 = 0;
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
        // 单次时钟调用同时服务 deadline 检查与 progress 间隔计算
        let now = tokio::time::Instant::now();
        if now >= deadline {
            break;
        }

        packet[..4].copy_from_slice(&seq.to_be_bytes());

        // Direct send — kernel backpressure paces naturally
        match socket.send_to(&packet, peer).await {
            Ok(_) => {
                bytes_sent += packet.len() as u64;
                seq = seq.wrapping_add(1);
                packets_sent += 1;
            }
            Err(_) => {
                send_errors += 1;
                if send_errors > 100 {
                    break; // too many errors, abort
                }
            }
        }

        // Inline progress reporting every second (non-blocking check)
        let elapsed = now.duration_since(start).as_secs();
        if elapsed > last_prog_sec {
            last_prog_sec = elapsed;
            let ctrl = format!("{} {} 0 {} 0.00\n", UDP_CTRL_PROG, bytes_sent, packets_sent);
            let _ = socket.send_to(ctrl.as_bytes(), peer).await;
        }
    }

    // 发送 RESULT（下载方向丢包统计为 0）然后 DONE
    let result = format!(
        "{} {} 0 {} 0.00\n",
        UDP_CTRL_RESULT, bytes_sent, packets_sent
    );
    let _ = socket.send_to(result.as_bytes(), peer).await;
    let _ = socket.send_to(UDP_CTRL_DONE, peer).await;
    tracing::debug!(
        "UDP download: sent {} bytes, {} packets, {} send errors",
        bytes_sent,
        seq,
        send_errors
    );
}

/// Receive accounting uses the same sequence rules as the download client.
#[derive(Default)]
struct SeqStats {
    tracker: dping::udp_stats::UdpSeqTracker,
    received: u64,
}
impl std::ops::Deref for SeqStats {
    type Target = dping::udp_stats::UdpSeqTracker;
    fn deref(&self) -> &Self::Target {
        &self.tracker
    }
}
impl SeqStats {
    fn on_packet(&mut self, buf: &[u8]) -> bool {
        if buf == UDP_CTRL_DONE {
            return true;
        }
        if buf.len() >= 4 {
            let seq = u32::from_be_bytes(buf[..4].try_into().unwrap());
            self.tracker.on_packet(seq);
            self.received += buf.len() as u64;
        }
        false
    }

    fn result_line(&self) -> String {
        format!(
            "{} {} {} {} {:.2}\n",
            UDP_CTRL_RESULT,
            self.received,
            self.lost,
            self.total(),
            self.jitter
        )
    }
}

/// UDP upload receiver — receives packets forwarded by the main dispatch loop
/// via an mpsc channel. Does NOT call recv_from on the shared socket.
async fn receive_udp_upload(
    socket: &UdpSocket,
    peer: SocketAddr,
    duration_secs: u64,
    mut rx: mpsc::Receiver<Vec<u8>>,
) {
    let deadline = tokio::time::Instant::now()
        + Duration::from_secs(duration_secs)
        + Duration::from_millis(250);
    let mut stats = SeqStats::default();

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
            let ctrl = format!(
                "{} {} {} {} {:.2}\n",
                UDP_CTRL_PROG,
                stats.received,
                stats.lost,
                stats.total(),
                stats.jitter
            );
            let _ = socket.send_to(ctrl.as_bytes(), peer).await;
        }

        // Drain all available packets from the channel without yielding
        let mut batch_count = 0u32;
        while batch_count < 256 {
            match rx.try_recv() {
                Ok(buf) => {
                    if stats.on_packet(&buf) {
                        let _ = socket.send_to(stats.result_line().as_bytes(), peer).await;
                        let _ = socket.send_to(UDP_CTRL_DONE, peer).await;
                        tracing::debug!(
                            "UDP upload: received {} bytes, {} packets, lost {}, ooo {}, dup {}, jitter {:.2}ms",
                            stats.received, stats.packets, stats.lost, stats.out_of_order, stats.duplicate, stats.jitter
                        );
                        return;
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
            tokio::select! {
                biased;
                _ = tokio::time::sleep_until(deadline) => { break; }
                msg = rx.recv() => {
                    match msg {
                        Some(buf) => {
                            if stats.on_packet(&buf) { break; }
                        }
                        None => { break; } // Channel closed
                    }
                }
            }
        }
    }

    // 最终 RESULT（含丢包统计 + jitter）
    let _ = socket.send_to(stats.result_line().as_bytes(), peer).await;
    let _ = socket.send_to(UDP_CTRL_DONE, peer).await;
    tracing::debug!(
        "UDP upload: received {} bytes, {} packets, lost {}, ooo {}, dup {}, jitter {:.2}ms",
        stats.received,
        stats.packets,
        stats.lost,
        stats.out_of_order,
        stats.duplicate,
        stats.jitter
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn upload_result_repairs_reordering_and_excludes_control_bytes() {
        let server = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let client = UdpSocket::bind("127.0.0.1:0").await.unwrap();
        let (tx, rx) = mpsc::channel(16);
        for seq in [0u32, 3, 1, 2, 1] {
            let mut packet = vec![0u8; 104];
            packet[..4].copy_from_slice(&seq.to_be_bytes());
            tx.send(packet).await.unwrap();
        }
        tx.send(UDP_CTRL_DONE.to_vec()).await.unwrap();
        receive_udp_upload(&server, client.local_addr().unwrap(), 1, rx).await;
        let mut buf = [0; 128];
        let (n, _) = tokio::time::timeout(Duration::from_secs(1), client.recv_from(&mut buf))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(
            std::str::from_utf8(&buf[..n]).unwrap(),
            "RESULT 520 0 4 0.00\n"
        );
    }
}
