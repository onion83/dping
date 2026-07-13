//! Noise *transport* listener: serves the dping HTTP API over an encrypted
//! Noise_NN_psk0 channel instead of plaintext HTTP.
//!
//! On every accepted TCP connection we perform the 1-RTT Noise handshake, derive
//! the two transport session keys, and wrap the socket in a [`NoiseStream`]. The
//! entire HTTP request line, headers and body then travel as ciphertext frames, so
//! packet capture only sees the handshake bytes plus opaque frames — no certificate
//! infrastructure required.

use std::io;
use std::net::SocketAddr;

use axum::serve::Listener;
use dping::noise::{open_transport, NoiseStream};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// axum [`Listener`] that upgrades each connection to a Noise-encrypted tunnel.
pub struct NoiseListener {
    inner: TcpListener,
    psk: [u8; 32],
}

impl NoiseListener {
    pub fn new(inner: TcpListener, psk: [u8; 32]) -> Self {
        Self { inner, psk }
    }
}

impl Listener for NoiseListener {
    type Io = NoiseStream<tokio::net::TcpStream>;
    type Addr = SocketAddr;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        loop {
            match self.try_accept().await {
                Ok(pair) => return pair,
                // A failed handshake means a malformed/forged client; drop the
                // connection and accept the next one. (The `Listener` trait does not
                // surface `Result`, so we loop internally.)
                Err(e) => {
                    tracing::warn!("Noise tunnel handshake failed: {}", e);
                    continue;
                }
            }
        }
    }

    fn local_addr(&self) -> io::Result<Self::Addr> {
        self.inner.local_addr()
    }
}

impl NoiseListener {
    async fn try_accept(&mut self) -> io::Result<(NoiseStream<tokio::net::TcpStream>, SocketAddr)> {
        let (mut sock, addr) = self.inner.accept().await?;

        // Message 1 has a fixed length of 48 bytes for an empty handshake payload
        // (32-byte ephemeral public key + 16-byte ChaChaPoly tag).
        let mut msg1 = vec![0u8; 48];
        sock.read_exact(&mut msg1).await?;

        let (msg2, responder) = open_transport(&self.psk, &msg1)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))?;

        sock.write_all(&msg2).await?;
        sock.flush().await?;

        let session = responder.into_transport_session();
        let ns = NoiseStream::new(sock, session);
        Ok((ns, addr))
    }
}
