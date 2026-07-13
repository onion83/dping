//! HTTP-over-Noise transport client.
//!
//! Sends a single HTTP/1.1 request through an established Noise_NN_psk0 tunnel.
//! The entire HTTP exchange (request line, headers, body) is encrypted, so no
//! plaintext HTTP ever touches the wire. No certificates / PKI are involved — the
//! PSK is the sole trust anchor.

use anyhow::{anyhow, Context, Result};
use bytes::Bytes;
use dping::noise::{begin_transport, NoiseStream};
use http::Method;
use http_body_util::{BodyExt, Full};
use hyper::client::conn::http1;
use hyper::Request;
use hyper_util::rt::TokioIo;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

/// Fixed length of a Noise_NN_psk0 handshake message with an empty payload:
/// `e_pub(32) || ChaChaPoly_tag(16)`.
const NOISE_MSG_LEN: usize = 48;

/// 4-byte magic prepended to the handshake so the server can auto-detect a
/// tunnel connection on a shared port. Collides with no HTTP/1.1 method token.
const TUNNEL_MAGIC: &[u8; 4] = b"NOIS";

/// Perform one HTTP request over a Noise transport tunnel.
///
/// * `endpoint`     — `host:port` of the server's API (the Noise tunnel shares
///                     the same port as plaintext HTTP; the server detects it via
///                     the `NOIS` magic prefix and upgrades the connection).
/// * `psk`          — 32-byte Noise PSK derived from the user passphrase.
/// * `method`       — `"GET"` / `"POST"` / ...
/// * `path_and_query` — origin-form target, e.g. `/probe?target=1.2.3.4`.
/// * `body`         — optional request body (JSON or raw bytes).
/// * `content_type` — content type for the body, if any.
/// * `extra_headers` — additional request headers (e.g. `X-File-Name`).
///
/// Returns `(status_code, response_body)`.
pub async fn tunnel_request(
    endpoint: &str,
    psk: &[u8; 32],
    method: &str,
    path_and_query: &str,
    body: Option<Vec<u8>>,
    content_type: Option<&str>,
    extra_headers: &[(&str, &str)],
    user_agent: &str,
) -> Result<(u16, Bytes)> {
    let mut tcp = TcpStream::connect(endpoint)
        .await
        .with_context(|| format!("Noise tunnel: failed to connect to {}", endpoint))?;

    // 1-RTT Noise handshake: send the tunnel magic + message 1, read message 2.
    let (msg1, init) = begin_transport(psk)?;
    let mut handshake = Vec::with_capacity(4 + msg1.len());
    handshake.extend_from_slice(TUNNEL_MAGIC);
    handshake.extend_from_slice(&msg1);
    tcp.write_all(&handshake)
        .await
        .context("Noise tunnel: handshake write failed")?;
    tcp.flush().await?;

    let mut msg2 = vec![0u8; NOISE_MSG_LEN];
    tcp.read_exact(&mut msg2)
        .await
        .context("Noise tunnel: handshake read failed")?;

    let (_payload, session) = init.read_response_session(&msg2)?;
    let ns = NoiseStream::new(tcp, session);

    // HTTP/1.1 over the encrypted stream. `TokioIo` adapts our tokio-based
    // `NoiseStream` to hyper's I/O traits.
    let (mut sender, conn) = http1::Builder::new()
        .handshake::<TokioIo<NoiseStream<TcpStream>>, Full<Bytes>>(TokioIo::new(ns))
        .await
        .context("Noise tunnel: HTTP handshake failed")?;

    // Drive the connection to completion in the background.
    tokio::spawn(async move {
        let _ = conn.await;
    });

    let method = Method::from_bytes(method.to_uppercase().as_bytes())
        .map_err(|e| anyhow!("Noise tunnel: invalid method {}: {}", method, e))?;

    let mut builder = Request::builder()
        .method(method)
        .uri(path_and_query)
        .header("Host", endpoint)
        .header("User-Agent", user_agent)
        .header("Accept", "*/*")
        .header("Connection", "close");

    for (k, v) in extra_headers {
        builder = builder.header(*k, *v);
    }

    let req_body: Full<Bytes> = match body {
        Some(b) => {
            if let Some(ct) = content_type {
                builder = builder.header("Content-Type", ct);
            }
            Full::new(Bytes::from(b))
        }
        None => Full::new(Bytes::new()),
    };

    let req = builder
        .body(req_body)
        .map_err(|e| anyhow!("Noise tunnel: failed to build request: {}", e))?;

    let resp = sender
        .send_request(req)
        .await
        .context("Noise tunnel: request send failed")?;

    let status = resp.status().as_u16();
    let bytes = resp
        .into_body()
        .collect()
        .await
        .context("Noise tunnel: failed to read response body")?
        .to_bytes();

    Ok((status, bytes))
}
