use dping::config::SpeedtestServerConfig;
use std::sync::Arc;
use tokio::net::UdpSocket;

const UDP_CHUNK_SIZE: usize = 8192;
const UDP_TOTAL_PACKETS: u32 = 1000;

pub async fn run_udp_speedtest(config: Arc<SpeedtestServerConfig>, addr: &str) -> anyhow::Result<()> {
    let socket = Arc::new(UdpSocket::bind(addr).await?);
    tracing::info!("UDP speedtest server listening on {}", addr);

    // Apply socket tuning
    let sock_ref = socket2::SockRef::from(&socket);
    if let Some(val) = config.tweak.udp_recv_buffer {
        let _ = sock_ref.set_recv_buffer_size(val as usize);
    }
    if let Some(val) = config.tweak.udp_send_buffer {
        let _ = sock_ref.set_send_buffer_size(val as usize);
    }

    let use_random = config.data == "random";
    let mut buf = vec![0u8; 65536];

    loop {
        let (n, peer) = socket.recv_from(&mut buf).await?;
        let request = String::from_utf8_lossy(&buf[..n]).trim().to_string();

        match request.as_str() {
            "DOWNLOAD" => {
                // Send data from the SAME socket the client contacted,
                // so the client (which connected to this port) receives the packets.
                let socket_clone = socket.clone();
                let use_random_clone = use_random;
                tokio::spawn(async move {
                    send_udp_data(&socket_clone, peer, use_random_clone).await;
                });
            }
            "UPLOAD" => {
                // Receive upload data on the same socket.
                // Spawn a task to handle it; main loop continues accepting new requests.
                let socket_clone = socket.clone();
                tokio::spawn(async move {
                    receive_udp_upload(&socket_clone, peer).await;
                });
            }
            _ => {
                let _ = socket.send_to(b"OK", peer).await;
            }
        }
    }
}

async fn send_udp_data(socket: &UdpSocket, peer: std::net::SocketAddr, use_random: bool) {
    let mut rng = fastrand::Rng::new();

    if use_random {
        let mut chunk = vec![0u8; UDP_CHUNK_SIZE];
        for seq in 0..UDP_TOTAL_PACKETS {
            for i in 0..UDP_CHUNK_SIZE {
                chunk[i] = rng.u8(..);
            }
            let mut packet = vec![0u8; 4 + UDP_CHUNK_SIZE];
            packet[..4].copy_from_slice(&seq.to_be_bytes());
            packet[4..].copy_from_slice(&chunk);
            if socket.send_to(&packet, peer).await.is_err() {
                break;
            }
        }
    } else {
        let chunk = vec![0u8; UDP_CHUNK_SIZE];
        for seq in 0..UDP_TOTAL_PACKETS {
            let mut packet = vec![0u8; 4 + UDP_CHUNK_SIZE];
            packet[..4].copy_from_slice(&seq.to_be_bytes());
            packet[4..].copy_from_slice(&chunk);
            if socket.send_to(&packet, peer).await.is_err() {
                break;
            }
        }
    }
    // Send end marker
    let _ = socket.send_to(b"DONE", peer).await;
}

async fn receive_udp_upload(socket: &UdpSocket, peer: std::net::SocketAddr) {
    let mut buf = vec![0u8; 65536];
    let mut received: u64 = 0;
    loop {
        match tokio::time::timeout(
            std::time::Duration::from_secs(10),
            socket.recv_from(&mut buf),
        )
        .await
        {
            Ok(Ok((n, from))) => {
                if from == peer {
                    received += n as u64;
                    // Check for DONE marker
                    if n == 4 && &buf[..4] == b"DONE" {
                        break;
                    }
                }
            }
            _ => break,
        }
    }
    tracing::debug!("UDP upload received {} bytes from {}", received, peer);
}
