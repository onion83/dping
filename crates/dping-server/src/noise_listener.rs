//! Unified HTTP listener that auto-detects, per connection, whether the client
//! wants the HTTP exchange encrypted inside a Noise_NN_psk0 tunnel or sent as
//! plaintext HTTP/1.1.
//!
//! Detection protocol: a client that wants the tunnel sends the 4-byte magic
//! `NOIS` *before* the Noise handshake message 1. Per connection we read exactly
//! 4 bytes:
//! * `NOIS` -> perform the 1-RTT Noise handshake, then wrap the socket in a
//!   [`NoiseStream`] and serve HTTP over the ciphertext.
//! * anything else -> treat as a plaintext HTTP/1.1 connection, replaying the
//!   already-read 4 bytes back into the stream so axum sees the genuine
//!   request line.
//!
//! The magic is collision-free with real HTTP/1.1: request lines always start
//! with a method token (GET/POST/PUT/HEAD/DELETE/OPTIONS/PATCH/CONNECT/TRACE),
//! none of which begins with the bytes `N O I S`. This is far more reliable
//! than sniffing the first byte of the Noise ephemeral key, which is uniformly
//! random and could otherwise masquerade as an HTTP method ~6% of the time.
//!
//! The classification/handshake runs lazily *inside* the accepted connection's
//! first I/O poll ([`Conn::Handshaking`]), NOT inside the accept loop. A client
//! that connects and then stays silent therefore cannot stall the acceptance of
//! subsequent connections (slowloris on the accept loop). The handshake itself
//! is additionally bounded by [`CLASSIFY_TIMEOUT`].
//!
//! Each accepted connection is tagged with [`ConnInfo`] (whether it arrived via
//! the tunnel) so a single axum `Router` can enforce encryption uniformly
//! through the `inject_noise_tunnel` middleware.

use std::future::Future;
use std::io;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Duration;

use axum::extract::connect_info::Connected;
use axum::serve::{IncomingStream, Listener};
use dping::noise::{open_transport, NoiseStream, TUNNEL_MAGIC};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf};
use tokio::net::TcpListener;
use tokio::net::TcpStream;

/// Maximum time a single connection may take to send its magic bytes and (for
/// tunnel connections) complete the Noise handshake. Prevents idle connections
/// from lingering forever.
const CLASSIFY_TIMEOUT: Duration = Duration::from_secs(10);

/// Per-connection info exposed to axum handlers/middleware.
///
/// `tunnel` is a shared flag because the handshake may still be in flight when
/// axum asks for the connection info: the accepted I/O object starts in the
/// [`Conn::Handshaking`] state and only settles into Noise/Plain on the first
/// read/write poll. By the time hyper has parsed a request (which requires
/// reading it), the flag is guaranteed to be set.
#[derive(Clone, Debug)]
pub struct ConnInfo {
    tunnel: Arc<AtomicBool>,
}

impl ConnInfo {
    /// Whether this connection arrived through the Noise tunnel.
    pub fn is_tunnel(&self) -> bool {
        self.tunnel.load(Ordering::Relaxed)
    }
}

/// The concrete future type created per accepted connection: drives the magic
/// detection + Noise handshake, and carries the shared tunnel flag so axum's
/// connection info can observe the outcome.
pub struct ClassifyFut {
    flag: Arc<AtomicBool>,
    inner: Pin<Box<dyn Future<Output = io::Result<Conn>> + Send>>,
}

impl Future for ClassifyFut {
    type Output = io::Result<Conn>;
    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        self.inner.as_mut().poll(cx)
    }
}

/// The three states a connection can be in.
pub enum Conn {
    /// Handshake still in progress; resolves to one of the other variants.
    Handshaking(ClassifyFut),
    Noise(NoiseStream<TcpStream>),
    Plain(ReplayStream<TcpStream>),
}

impl Conn {
    /// Poll the pending handshake to completion, replacing `self` with the
    /// resolved connection on success.
    fn drive_handshake(this: &mut Conn, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        loop {
            match this {
                Conn::Handshaking(fut) => match Pin::new(fut).poll(cx) {
                    Poll::Ready(Ok(conn)) => *this = conn,
                    Poll::Ready(Err(e)) => return Poll::Ready(Err(e)),
                    Poll::Pending => return Poll::Pending,
                },
                _ => return Poll::Ready(Ok(())),
            }
        }
    }
}

impl AsyncRead for Conn {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        match Self::drive_handshake(this, cx) {
            Poll::Ready(Ok(())) => {}
            other => return other.map(|r| r.map(|_| ())),
        }
        match this {
            Conn::Noise(stream) => Pin::new(stream).poll_read(cx, buf),
            Conn::Plain(stream) => Pin::new(stream).poll_read(cx, buf),
            Conn::Handshaking(_) => unreachable!("handshake resolved above"),
        }
    }
}

impl AsyncWrite for Conn {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<io::Result<usize>> {
        let this = self.get_mut();
        match Self::drive_handshake(this, cx) {
            Poll::Ready(Ok(())) => {}
            Poll::Ready(Err(e)) => return Poll::Ready(Err(e)),
            Poll::Pending => return Poll::Pending,
        }
        match this {
            Conn::Noise(stream) => Pin::new(stream).poll_write(cx, buf),
            Conn::Plain(stream) => Pin::new(stream).poll_write(cx, buf),
            Conn::Handshaking(_) => unreachable!("handshake resolved above"),
        }
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        match Self::drive_handshake(this, cx) {
            Poll::Ready(Ok(())) => {}
            other => return other,
        }
        match this {
            Conn::Noise(stream) => Pin::new(stream).poll_flush(cx),
            Conn::Plain(stream) => Pin::new(stream).poll_flush(cx),
            Conn::Handshaking(_) => unreachable!("handshake resolved above"),
        }
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        let this = self.get_mut();
        match Self::drive_handshake(this, cx) {
            Poll::Ready(Ok(())) => {}
            other => return other,
        }
        match this {
            Conn::Noise(stream) => Pin::new(stream).poll_shutdown(cx),
            Conn::Plain(stream) => Pin::new(stream).poll_shutdown(cx),
            Conn::Handshaking(_) => unreachable!("handshake resolved above"),
        }
    }
}

impl Connected<IncomingStream<'_, UnifiedListener>> for ConnInfo {
    fn connect_info(stream: IncomingStream<'_, UnifiedListener>) -> Self {
        stream.io().conn_info()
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

    /// Detect the connection mode and (for tunnel connections) perform the
    /// Noise handshake. `tunnel_flag` is set before returning so the
    /// [`ConnInfo`] handed to axum reflects the final mode.
    async fn classify(
        mut sock: TcpStream,
        psk: Option<[u8; 32]>,
        tunnel_flag: Arc<AtomicBool>,
    ) -> io::Result<Conn> {
        // Read the leading 4 bytes used to decide the connection mode.
        let mut magic = [0u8; 4];
        sock.read_exact(&mut magic).await?;

        if &magic == TUNNEL_MAGIC {
            let psk = match psk {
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
            tunnel_flag.store(true, Ordering::Relaxed);
            Ok(Conn::Noise(ns))
        } else {
            // Plaintext HTTP/1.1: replay the 4 peeked bytes so axum sees the
            // genuine request line, then forward the rest of the socket.
            Ok(Conn::Plain(ReplayStream::new(magic.to_vec(), sock)))
        }
    }
}

impl Conn {
    fn conn_info(&self) -> ConnInfo {
        match self {
            Conn::Handshaking(fut) => ConnInfo {
                tunnel: fut.flag.clone(),
            },
            _ => ConnInfo {
                tunnel: Arc::new(AtomicBool::new(matches!(self, Conn::Noise(..)))),
            },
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

            // Return immediately with a lazily-driven handshake. This keeps the
            // accept loop responsive even if a peer connects and then sends
            // nothing (slowloris): the idle peer occupies only its own future.
            let flag = Arc::new(AtomicBool::new(false));
            let psk = self.psk;
            let fut_flag = flag.clone();
            let inner = Box::pin(async move {
                match tokio::time::timeout(CLASSIFY_TIMEOUT, Self::classify(sock, psk, fut_flag))
                    .await
                {
                    Ok(Ok(conn)) => Ok(conn),
                    Ok(Err(e)) => {
                        // An immediate EOF (peer connected then closed without
                        // sending the 4-byte magic) is normal for TCP pings,
                        // health checks or port scans — log at debug level only.
                        if e.kind() == io::ErrorKind::UnexpectedEof {
                            tracing::debug!("connection closed before classification");
                        } else {
                            tracing::warn!("connection handshake failed: {}", e);
                        }
                        Err(e)
                    }
                    Err(_) => {
                        tracing::debug!("connection handshake timed out");
                        Err(io::Error::new(
                            io::ErrorKind::TimedOut,
                            "connection handshake timed out",
                        ))
                    }
                }
            });
            return (
                Conn::Handshaking(ClassifyFut {
                    flag: flag.clone(),
                    inner,
                }),
                ConnInfo { tunnel: flag },
            );
        }
    }

    fn local_addr(&self) -> io::Result<Self::Addr> {
        // The concrete address is only used for logging; the connection-info
        // exposed to handlers is the per-connection `tunnel` flag.
        let _ = self.inner.local_addr()?;
        Ok(ConnInfo {
            tunnel: Arc::new(AtomicBool::new(false)),
        })
    }
}
