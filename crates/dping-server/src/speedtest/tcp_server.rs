use dping::config::SpeedtestParams;
use dping::config::SpeedtestServerConfig;
use dping::params::{CTRL_PROG, CTRL_RESULT, TCP_CTRL_MAGIC, TCP_CTRL_MSG_LEN};
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Semaphore;

const MAX_CONNECTIONS: usize = 100;

/// Maximum time a client may take to send its initial command after
/// connecting. Without this, a client that connects and stays silent holds a
/// semaphore slot forever — 100 such clients would exhaust MAX_CONNECTIONS.
const COMMAND_TIMEOUT: Duration = Duration::from_secs(5);

/// Default test duration (seconds) when the client does not specify one.
const DEFAULT_DURATION_SECS: u64 = 10;
/// Hard upper bound on test duration to prevent abuse.
const MAX_DURATION_SECS: u64 = 120;

pub async fn run_tcp_speedtest(
    config: Arc<SpeedtestServerConfig>,
    addr: &str,
) -> anyhow::Result<()> {
    let addr: std::net::SocketAddr = addr.parse()?;
    let params = SpeedtestParams::from_tweak(&config.tweak);

    // Use socket2 for SO_REUSEPORT/SO_REUSEADDR support
    let listener = if config.tweak.tcp_reuseport == Some(true) {
        let domain = if addr.is_ipv6() {
            socket2::Domain::IPV6
        } else {
            socket2::Domain::IPV4
        };
        let socket =
            socket2::Socket::new(domain, socket2::Type::STREAM, Some(socket2::Protocol::TCP))?;
        if addr.is_ipv6() {
            let _ = socket.set_only_v6(false); // dual-stack
        }
        socket.set_reuse_address(true)?;
        socket.set_nonblocking(true)?;
        socket.bind(&addr.into())?;
        socket.listen(1024)?;
        TcpListener::from_std(socket.into())?
    } else {
        TcpListener::bind(&addr).await?
    };
    tracing::info!(
        "TCP speedtest server listening on {} (reuseport={}, packet_size={}, nodelay={})",
        addr,
        config.tweak.tcp_reuseport.unwrap_or(false),
        params.tcp_packet_size,
        params.tcp_nodelay,
    );

    let semaphore = Arc::new(Semaphore::new(MAX_CONNECTIONS));
    let use_random = config.data == "random";

    loop {
        // A transient accept error (e.g. fd exhaustion under load) must not
        // kill the whole speedtest server.
        let (stream, peer) = match listener.accept().await {
            Ok(pair) => pair,
            Err(e) => {
                tracing::warn!("TCP speedtest accept error: {}", e);
                tokio::time::sleep(Duration::from_millis(100)).await;
                continue;
            }
        };
        let permit = match semaphore.clone().acquire_owned().await {
            Ok(p) => p,
            Err(_) => break, // semaphore closed — server shutting down
        };
        let config = config.clone();
        let params = params.clone();

        tokio::spawn(async move {
            let _permit = permit;
            if let Err(e) = handle_tcp_connection(stream, peer, config, use_random, &params).await {
                tracing::debug!("TCP speedtest connection {} error: {}", peer, e);
            }
        });
    }
    Ok(())
}

async fn handle_tcp_connection(
    mut stream: TcpStream,
    _peer: std::net::SocketAddr,
    _config: Arc<SpeedtestServerConfig>,
    use_random: bool,
    params: &SpeedtestParams,
) -> anyhow::Result<()> {
    // Apply socket tuning via socket2
    let sock_ref = socket2::SockRef::from(&stream);
    if let Some(val) = params.tcp_recv_buffer {
        let _ = sock_ref.set_recv_buffer_size(val);
    }
    if let Some(val) = params.tcp_send_buffer {
        let _ = sock_ref.set_send_buffer_size(val);
    }
    if params.tcp_nodelay {
        stream.set_nodelay(true)?;
    }

    // Read initial request. Format: "DOWNLOAD <secs>" or "UPLOAD <secs>"
    // (secs is optional; defaults to DEFAULT_DURATION_SECS). Bounded by
    // COMMAND_TIMEOUT so idle clients can't hold semaphore slots forever.
    let mut buf = [0u8; 64];
    let n = match tokio::time::timeout(COMMAND_TIMEOUT, stream.read(&mut buf)).await {
        Ok(r) => r?,
        Err(_) => anyhow::bail!("timed out waiting for speedtest command"),
    };
    let request = String::from_utf8_lossy(&buf[..n]);
    let parts: Vec<&str> = request.split_whitespace().collect();
    let cmd = parts.first().copied().unwrap_or("");
    let duration_secs: u64 = parts
        .get(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(DEFAULT_DURATION_SECS)
        .clamp(1, MAX_DURATION_SECS);

    match cmd {
        "DOWNLOAD" => {
            send_data(
                &mut stream,
                use_random,
                duration_secs,
                params.tcp_packet_size,
            )
            .await?;
        }
        "UPLOAD" => {
            receive_data(&mut stream, duration_secs, params.tcp_packet_size).await?;
        }
        _ => {
            // Default: download then upload
            send_data(
                &mut stream,
                use_random,
                duration_secs,
                params.tcp_packet_size,
            )
            .await?;
            receive_data(&mut stream, duration_secs, params.tcp_packet_size).await?;
        }
    }

    Ok(())
}

/// Build a 17-byte TCP control message: magic(8) + type(1) + u64 BE byte count(8)
fn build_ctrl_msg(msg_type: u8, byte_count: u64) -> [u8; TCP_CTRL_MSG_LEN] {
    let mut msg = [0u8; TCP_CTRL_MSG_LEN];
    msg[..8].copy_from_slice(TCP_CTRL_MAGIC);
    msg[8] = msg_type;
    msg[9..17].copy_from_slice(&byte_count.to_be_bytes());
    msg
}

/// Stream data to the client for `duration_secs` seconds, counting bytes sent.
/// At deadline, append a RESULT control message (17 bytes) so the client can
/// compare its received count with the server's sent count. Then shutdown.
async fn send_data(
    stream: &mut TcpStream,
    use_random: bool,
    duration_secs: u64,
    chunk_size: usize,
) -> anyhow::Result<()> {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(duration_secs);
    let mut rng = fastrand::Rng::new();

    let mut chunk = vec![0u8; chunk_size];
    if use_random {
        for byte in chunk.iter_mut() {
            *byte = rng.u8(..);
        }
    }

    let mut bytes_sent: u64 = 0;
    loop {
        match tokio::time::timeout_at(deadline, stream.write_all(&chunk)).await {
            Ok(Ok(())) => bytes_sent += chunk.len() as u64,
            Ok(Err(e)) => return Err(e.into()),
            Err(_) => break, // time's up
        }
    }

    // Append RESULT control message so client knows how many bytes we sent.
    let result_msg = build_ctrl_msg(CTRL_RESULT, bytes_sent);
    let _ = stream.write_all(&result_msg).await;
    let _ = stream.flush().await;
    // Half-close the write side so the client receives EOF promptly.
    let _ = stream.shutdown().await;
    tracing::debug!("TCP download: sent {} bytes", bytes_sent);
    Ok(())
}

/// Receive upload data from the client for up to `duration_secs` seconds
/// (or until the client closes the connection). Counts bytes received and
/// sends periodic PROG control messages every 1s on the reverse channel,
/// then a final RESULT when EOF/timeout is observed.
async fn receive_data(
    stream: &mut TcpStream,
    duration_secs: u64,
    chunk_size: usize,
) -> anyhow::Result<()> {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(duration_secs);
    let mut buf = vec![0u8; chunk_size];
    let mut bytes_received: u64 = 0;

    let mut prog_interval = tokio::time::interval(Duration::from_secs(1));
    prog_interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    // Skip the first immediate tick.
    prog_interval.tick().await;

    loop {
        tokio::select! {
            biased;
            _ = prog_interval.tick() => {
                let prog_msg = build_ctrl_msg(CTRL_PROG, bytes_received);
                let _ = stream.write_all(&prog_msg).await;
            }
            r = stream.read(&mut buf) => {
                match r {
                    Ok(0) => break,        // client closed
                    Ok(n) => bytes_received += n as u64,
                    Err(_) => break,
                }
            }
            _ = tokio::time::sleep_until(deadline) => {
                break; // time's up
            }
        }
    }

    // Send final RESULT so the client knows the authoritative received count.
    let result_msg = build_ctrl_msg(CTRL_RESULT, bytes_received);
    let _ = stream.write_all(&result_msg).await;
    let _ = stream.flush().await;
    tracing::debug!("TCP upload: received {} bytes", bytes_received);
    Ok(())
}
