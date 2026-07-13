//! Unified HTTP listener that auto-detects, per connection, whether the client
//! wants the HTTP exchange encrypted inside a Noise_NN_psk0 tunnel or sent as
//! plaintext HTTP/1.1.
//!
//! Detection protocol: a client that wants the tunnel sends the 4-byte magic
//! `NOIS` *before* the Noise handshake message 1. On accept we read exactly 4
//! bytes:
//!   * `NOIS` -> perform the 1-RTT Noise handshake, then wrap the socket in a
//!                [`NoiseStream`] and serve HTTP over the ciphertext.
//!   * anything else -> treat as a plaintext HTTP/1.1 connection, replaying the
//!                already-read 4 bytes back into the stream so axum sees the
//!                genuine request line.
//!
//! The magic is collision-free with real HTTP/1.1: request lines always start
//! with a method token (GET/POST/PUT/HEAD/DELETE/OPTIONS/PATCH/CONNECT/TRACE),
//! none of which begins with the bytes `N O I S`. This is far more reliable
//! than sniffing the first byte of the Noise ephemeral key, which is uniformly
//! random and could otherwise masquerade as an HTTP method ~6% of the time.
//!
//! Each accepted connection is tagged with [`ConnInfo`] (whether it arrived via
//! the tunnel) so a single axum `Router` can enforce encryption uniformly
//! through the `inject_noise_tunnel` middleware.

use std::io;
use std::pin::Pin;
use std::task::{Context, Poll};

use axum::extract::connect_info::Connected;
use axum::serve::{IncomingStream, Listener};
use dping::noise::{open_transport, NoiseStream};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf};
use tokio::net::TcpListener;
use tokio::net::TcpStream;

/// 4-byte magic the client prepends to a Noise-tunnel handshake.
const TUNNEL_MAGIC: &[u8; 4] = b"NOIS";

/// Per-connection info exposed to axum handlers/middleware.
#[derive(Clone, Copy, Debug)]
pub struct ConnInfo {
    pub tunnel: bool,
}

/// The two concrete I/O types a connection can be.
pub enum Conn {
    Noise(NoiseStream<TcpStream>),
    Plain(ReplayStream<TcpStream>),
}

impl AsyncRead for Conn {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Conn::Noise(stream) => Pin::new(stream).poll_read(cx, buf),
            Conn::Plain(stream) => Pin::new(stream).poll_read(cx, buf),
        }
    }
}

impl AsyncWrite for Conn {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        match self.get_mut() {
            Conn::Noise(stream) => Pin::new(stream).poll_write(cx, buf),
            Conn::Plain(stream) => Pin::new(stream).poll_write(cx, buf),
        }
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Conn::Noise(stream) => Pin::new(stream).poll_flush(cx),
            Conn::Plain(stream) => Pin::new(stream).poll_flush(cx),
        }
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        match self.get_mut() {
            Conn::Noise(stream) => Pin::new(stream).poll_shutdown(cx),
            Conn::Plain(stream) => Pin::new(stream).poll_shutdown(cx),
        }
    }
}

impl Connected<IncomingStream<'_, UnifiedListener>> for ConnInfo {
    fn connect_info(stream: IncomingStream<'_, UnifiedListener>) -> Self {
        ConnInfo {
            tunnel: matches!(stream.io(), Conn::Noise(..)),
        }
    }
}

/// A stream that first replays a fixed prefix (the bytes we peeked to classify
/// the connection) and then forwards to the underlying socket.
pub struct ReplayStream<S> {
    prefix: Vec<u8>,
    pos: usize,
    inner: S,
}

impl<S> ReplayStream<S> {
    pub fn new(prefix: Vec<u8>, inner: S) -> Self {
        Self {
            prefix,
            pos: 0,
            inner,
        }
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for ReplayStream<S> {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        if this.pos < this.prefix.len() {
            let remaining = &this.prefix[this.pos..];
            let n = remaining.len().min(buf.remaining());
            buf.put_slice(&remaining[..n]);
            this.pos += n;
            return Poll::Ready(Ok(()));
        }
        Pin::new(&mut this.inner).poll_read(cx, buf)
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for ReplayStream<S> {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        Pin::new(&mut this.inner).poll_write(cx, buf)
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        Pin::new(&mut this.inner).poll_flush(cx)
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        Pin::new(&mut this.inner).poll_shutdown(cx)
    }
}

/// axum [`Listener`] that serves both plaintext HTTP/1.1 and Noise-tunneled HTTP
/// on a single TCP port.
pub struct UnifiedListener {
    inner: TcpListener,
    psk: Option<[u8; 32]>,
}

impl UnifiedListener {
    pub fn new(inner: TcpListener, psk: Option<[u8; 32]>) -> Self {
        Self { inner, psk }
    }

    async fn classify(&self, mut sock: TcpStream) -> io::Result<Conn> {
        // Read the leading 4 bytes used to decide the connection mode.
        let mut magic = [0u8; 4];
        sock.read_exact(&mut magic).await?;

        if &magic == TUNNEL_MAGIC {
            let psk = match self.psk {
                Some(p) => p,
                None => {
                    // Server has no key configured; cannot upgrade. Treat the
                    // magic bytes as the start of a (doomed) plaintext request.
                    return Ok(Conn::Plain(ReplayStream::new(magic.to_vec(), sock)));
                }
            };

            // Message 1 has a fixed length of 48 bytes for an empty handshake
            // payload (32-byte ephemeral public key + 16-byte ChaChaPoly tag).
            let mut msg1 = vec![0u8; 48];
            sock.read_exact(&mut msg1).await?;

            let (msg2, responder) = open_transport(&psk, &msg1)
                .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;

            sock.write_all(&msg2).await?;
            sock.flush().await?;

            let session = responder.into_transport_session();
            let ns = NoiseStream::new(sock, session);
            Ok(Conn::Noise(ns))
        } else {
            // Plaintext HTTP/1.1: replay the 4 peeked bytes so axum sees the
            // genuine request line, then forward the rest of the socket.
            Ok(Conn::Plain(ReplayStream::new(magic.to_vec(), sock)))
        }
    }
}

impl Listener for UnifiedListener {
    type Io = Conn;
    type Addr = ConnInfo;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        loop {
            let (sock, _addr) = match self.inner.accept().await {
                Ok(pair) => pair,
                Err(e) => {
                    tracing::error!("listener accept error: {}", e);
                    // Brief yield to avoid a hot loop on persistent accept errors.
                    tokio::time::sleep(std::time::Duration::from_millis(50)).await;
                    continue;
                }
            };

            match self.classify(sock).await {
                Ok(conn) => {
                    let info = ConnInfo {
                        tunnel: matches!(conn, Conn::Noise(..)),
                    };
                    return (conn, info);
                }
                Err(e) => {
                    // An immediate EOF (peer connected then closed without
                    // sending the 4-byte magic) is normal for TCP pings, health
                    // checks or port scans — not a handshake failure worth
                    // warning about. Only warn for genuine handshake errors.
                    if e.kind() != io::ErrorKind::UnexpectedEof {
                        tracing::warn!("connection handshake failed: {}", e);
                    }
                    continue;
                }
            }
        }
    }

    fn local_addr(&self) -> io::Result<Self::Addr> {
        // The concrete address is only used for logging; the connection-info
        // exposed to handlers is the per-connection `tunnel` flag.
        let _ = self.inner.local_addr()?;
        Ok(ConnInfo { tunnel: false })
    }
}
