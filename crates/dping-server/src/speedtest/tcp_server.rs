use dping::config::SpeedtestServerConfig;
use std::sync::Arc;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Semaphore;

const MAX_CONNECTIONS: usize = 100;
const CHUNK_SIZE: usize = 65536; // 64KB

pub async fn run_tcp_speedtest(config: Arc<SpeedtestServerConfig>, port: u16) -> anyhow::Result<()> {
    let addr: std::net::SocketAddr = format!("0.0.0.0:{}", port).parse()?;

    // Use socket2 for SO_REUSEPORT/SO_REUSEADDR support
    let listener = if config.tweak.tcp_reuseport == Some(true) {
        let socket = socket2::Socket::new(
            socket2::Domain::IPV4,
            socket2::Type::STREAM,
            Some(socket2::Protocol::TCP),
        )?;
        socket.set_reuse_address(true)?;
        socket.set_nonblocking(true)?;
        socket.bind(&addr.into())?;
        socket.listen(1024)?;
        TcpListener::from_std(socket.into())?
    } else {
        TcpListener::bind(&addr).await?
    };
    tracing::info!("TCP speedtest server listening on {} (reuseport={})", addr, config.tweak.tcp_reuseport.unwrap_or(false));

    let semaphore = Arc::new(Semaphore::new(MAX_CONNECTIONS));
    let use_random = config.data == "random";

    loop {
        let (stream, peer) = listener.accept().await?;
        let permit = semaphore.clone().acquire_owned().await?;
        let config = config.clone();

        tokio::spawn(async move {
            let _permit = permit;
            if let Err(e) = handle_tcp_connection(stream, peer, config, use_random).await {
                tracing::debug!("TCP speedtest connection {} error: {}", peer, e);
            }
        });
    }
}

async fn handle_tcp_connection(
    mut stream: TcpStream,
    _peer: std::net::SocketAddr,
    config: Arc<SpeedtestServerConfig>,
    use_random: bool,
) -> anyhow::Result<()> {
    // Apply socket tuning via socket2
    if config.tweak.tcp_recv_buffer.is_some() || config.tweak.tcp_send_buffer.is_some() {
        let sock_ref = socket2::SockRef::from(&stream);
        if let Some(val) = config.tweak.tcp_recv_buffer {
            let _ = sock_ref.set_recv_buffer_size(val as usize);
        }
        if let Some(val) = config.tweak.tcp_send_buffer {
            let _ = sock_ref.set_send_buffer_size(val as usize);
        }
    }
    if config.tweak.tcp_nodelay == Some(true) {
        stream.set_nodelay(true)?;
    }

    // Read initial request
    let mut buf = [0u8; 32];
    let n = stream.read(&mut buf).await?;
    let request = String::from_utf8_lossy(&buf[..n]);
    let mode = request.trim();

    match mode {
        "DOWNLOAD" => {
            send_data(&mut stream, use_random).await?;
        }
        "UPLOAD" => {
            receive_data(&mut stream).await?;
        }
        _ => {
            // Default: download then upload
            send_data(&mut stream, use_random).await?;
            receive_data(&mut stream).await?;
        }
    }

    Ok(())
}

async fn send_data(stream: &mut TcpStream, use_random: bool) -> anyhow::Result<()> {
    let total_bytes: u64 = 100 * 1024 * 1024; // 100 MB
    stream.write_all(&total_bytes.to_be_bytes()).await?;

    let mut sent: u64 = 0;
    let mut rng = fastrand::Rng::new();

    if use_random {
        let mut chunk = vec![0u8; CHUNK_SIZE];
        while sent < total_bytes {
            let remaining = (total_bytes - sent) as usize;
            let to_send = std::cmp::min(CHUNK_SIZE, remaining);
            for i in 0..to_send {
                chunk[i] = rng.u8(..);
            }
            stream.write_all(&chunk[..to_send]).await?;
            sent += to_send as u64;
        }
    } else {
        let chunk = vec![0u8; CHUNK_SIZE];
        while sent < total_bytes {
            let remaining = (total_bytes - sent) as usize;
            let to_send = std::cmp::min(CHUNK_SIZE, remaining);
            stream.write_all(&chunk[..to_send]).await?;
            sent += to_send as u64;
        }
    }

    stream.flush().await?;
    Ok(())
}

async fn receive_data(stream: &mut TcpStream) -> anyhow::Result<()> {
    let mut size_buf = [0u8; 8];
    stream.read_exact(&mut size_buf).await?;
    let _total_bytes = u64::from_be_bytes(size_buf);

    let mut buf = vec![0u8; CHUNK_SIZE];
    loop {
        match stream.read(&mut buf).await {
            Ok(0) => break,
            Ok(_) => continue,
            Err(_) => break,
        }
    }

    Ok(())
}
