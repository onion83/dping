use dping::config::SpeedtestServerConfig;
use std::sync::Arc;
use tokio::net::UdpSocket;

const UDP_CHUNK_SIZE: usize = 8192;

pub async fn run_udp_speedtest(config: Arc<SpeedtestServerConfig>, port: u16) -> anyhow::Result<()> {
    let addr = format!("0.0.0.0:{}", port);
    let socket = UdpSocket::bind(&addr).await?;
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

        let use_random = use_random;
        tokio::spawn(async move {
            // Re-bind to send back (UDP is connectionless)
            let send_socket = UdpSocket::bind("0.0.0.0:0").await.ok();
            if let Some(send_socket) = send_socket {
                match request.as_str() {
                    "DOWNLOAD" => {
                        send_udp_data(&send_socket, peer, use_random).await;
                    }
                    "UPLOAD" => {
                        receive_udp_data(&send_socket).await;
                    }
                    _ => {
                        let _ = send_socket.send_to(b"OK", peer).await;
                    }
                }
            }
        });
    }
}

async fn send_udp_data(socket: &UdpSocket, peer: std::net::SocketAddr, use_random: bool) {
    let total_packets: u32 = 1000;
    let mut rng = fastrand::Rng::new();

    if use_random {
        let mut chunk = vec![0u8; UDP_CHUNK_SIZE];
        for seq in 0..total_packets {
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
        for seq in 0..total_packets {
            let mut packet = vec![0u8; 4 + UDP_CHUNK_SIZE];
            packet[..4].copy_from_slice(&seq.to_be_bytes());
            packet[4..].copy_from_slice(&chunk);
            if socket.send_to(&packet, peer).await.is_err() {
                break;
            }
        }
    }
}

async fn receive_udp_data(socket: &UdpSocket) {
    let mut buf = vec![0u8; 65536];
    for _ in 0..1000 {
        match tokio::time::timeout(
            std::time::Duration::from_secs(10),
            socket.recv_from(&mut buf),
        )
        .await
        {
            Ok(Ok(_)) => continue,
            _ => break,
        }
    }
}
