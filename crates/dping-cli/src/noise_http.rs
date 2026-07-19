//! HTTP-over-Noise transport client.
//!
//! Sends a single HTTP/1.1 request through an established Noise_NN_psk0 tunnel.
//! The entire HTTP exchange (request line, headers, body) is encrypted, so no
//! plaintext HTTP ever touches the wire. No certificates / PKI are involved — the
//! PSK is the sole trust anchor.

use anyhow::{anyhow, Context, Result};
use bytes::{Bytes, BytesMut};
use dping::noise::{begin_transport, NoiseStream, TUNNEL_MAGIC};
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

/// Overall timeout for TCP connect + the Noise handshake. Without it a peer
/// that accepts the connection but never answers would stall the CLI forever.
const HANDSHAKE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

// The 4-byte tunnel magic is defined in `dping::noise::TUNNEL_MAGIC`
// (re-exported via the import above).

/// Parameters for one HTTP request over the Noise transport tunnel.
///
/// * `endpoint` — `host:port` of the server's API (the Noise tunnel shares
///   the same port as plaintext HTTP; the server detects it via the `NOIS`
///   magic prefix and upgrades the connection).
/// * `psk` — 32-byte Noise PSK derived from the user passphrase.
/// * `method` — `"GET"` / `"POST"` / ...
/// * `path_and_query` — origin-form target, e.g. `/probe?target=1.2.3.4`.
/// * `body` — optional request body (JSON or raw bytes).
/// * `content_type` — content type for the body, if any.
/// * `extra_headers` — additional request headers (e.g. `X-File-Name`).
/// * `user_agent` — `User-Agent` header value.
/// * `on_progress` — optional callback `(downloaded_bytes, total_bytes)`
///   invoked once per received chunk. Used to drive a progress bar for large
///   downloads; pass `None` when no feedback is needed.
pub struct TunnelRequest<'a> {
    pub endpoint: &'a str,
    pub psk: &'a [u8; 32],
    pub method: &'a str,
    pub path_and_query: &'a str,
    pub body: Option<Vec<u8>>,
    pub content_type: Option<&'a str>,
    pub extra_headers: &'a [(&'a str, &'a str)],
    pub user_agent: &'a str,
    pub on_progress: Option<&'a (dyn Fn(u64, Option<u64>) + Send + Sync)>,
}

/// Perform one HTTP request over a Noise transport tunnel.
///
/// Returns `(status_code, response_body)`.
pub async fn tunnel_request(req: &TunnelRequest<'_>) -> Result<(u16, Bytes)> {
    let &TunnelRequest {
        endpoint,
        psk,
        method,
        path_and_query,
        ref body,
        content_type,
        extra_headers,
        user_agent,
        on_progress,
    } = req;
    // TCP connect + Noise handshake, bounded by HANDSHAKE_TIMEOUT so a peer
    // that never answers cannot stall the CLI indefinitely.
    let (tcp, session) = tokio::time::timeout(HANDSHAKE_TIMEOUT, async {
        let mut tcp = TcpStream::connect(endpoint)
            .await
            .with_context(|| format!("Noise tunnel: failed to connect to {}", endpoint))?;

        // 1-RTT Noise handshake: send the tunnel magic + message 1, read message 2.
        let (msg1, mut init) = begin_transport(psk)?;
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
        Ok::<_, anyhow::Error>((tcp, session))
    })
    .await
    .map_err(|_| {
        anyhow!(
            "Noise tunnel: handshake with {} timed out after {:?}",
            endpoint,
            HANDSHAKE_TIMEOUT
        )
    })??;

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
            Full::new(Bytes::copy_from_slice(b))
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

    // Stream the response body so callers can report progress incrementally
    // (e.g. a download progress bar) instead of buffering the whole payload.
    let total = resp
        .headers()
        .get(hyper::header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok());

    let mut body_stream = resp.into_body();
    let mut downloaded: u64 = 0;
    let mut out = BytesMut::new();
    while let Some(frame) = body_stream.frame().await {
        let frame = frame.context("Noise tunnel: failed to read response body")?;
        if let Some(data) = frame.data_ref() {
            downloaded += data.len() as u64;
            out.extend_from_slice(data);
            if let Some(cb) = on_progress {
                cb(downloaded, total);
            }
        }
    }
    let bytes = out.freeze();

    Ok((status, bytes))
}

/// Download a file over a Noise tunnel, streaming directly to `writer`
/// instead of buffering the entire body in memory. Use this for large file
/// downloads to avoid OOM.
///
/// * Returns `Ok(())` on HTTP 200 (body written to `writer`).
/// * Returns `Err` on non-200 status (body buffered for error message) or
///   transport errors.
pub async fn tunnel_download<W: tokio::io::AsyncWrite + Unpin + Send>(
    req: &TunnelRequest<'_>,
    writer: &mut W,
) -> Result<()> {
    let &TunnelRequest {
        endpoint,
        psk,
        method,
        path_and_query,
        ref body,
        content_type,
        extra_headers,
        user_agent,
        on_progress,
    } = req;
    // TCP connect + Noise handshake (same as tunnel_request).
    let (tcp, session) = tokio::time::timeout(HANDSHAKE_TIMEOUT, async {
        let mut tcp = TcpStream::connect(endpoint)
            .await
            .with_context(|| format!("Noise tunnel: failed to connect to {}", endpoint))?;
        let (msg1, mut init) = begin_transport(psk)?;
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
        Ok::<_, anyhow::Error>((tcp, session))
    })
    .await
    .map_err(|_| {
        anyhow!(
            "Noise tunnel: handshake with {} timed out after {:?}",
            endpoint,
            HANDSHAKE_TIMEOUT
        )
    })??;

    let ns = NoiseStream::new(tcp, session);
    let (mut sender, conn) = http1::Builder::new()
        .handshake::<TokioIo<NoiseStream<TcpStream>>, Full<Bytes>>(TokioIo::new(ns))
        .await
        .context("Noise tunnel: HTTP handshake failed")?;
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
            Full::new(Bytes::copy_from_slice(b))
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
    let total = resp
        .headers()
        .get(hyper::header::CONTENT_LENGTH)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse::<u64>().ok());

    let mut body_stream = resp.into_body();

    if status != 200 {
        // Buffer error body (typically small JSON) for error reporting.
        let mut buf = BytesMut::new();
        while let Some(frame) = body_stream.frame().await {
            let frame = frame.context("Noise tunnel: failed to read error body")?;
            if let Some(data) = frame.data_ref() {
                buf.extend_from_slice(data);
            }
        }
        let msg = serde_json::from_slice::<serde_json::Value>(&buf)
            .ok()
            .and_then(|v| {
                v.get("message")
                    .map(|m| m.as_str().unwrap_or("").to_string())
            })
            .filter(|m| !m.is_empty())
            .unwrap_or_else(|| String::from_utf8_lossy(&buf).chars().take(200).collect());
        anyhow::bail!("Server returned error ({}): {}", status, msg);
    }

    // Stream body directly to writer — no full-body buffering.
    let mut downloaded: u64 = 0;
    while let Some(frame) = body_stream.frame().await {
        let frame = frame.context("Noise tunnel: failed to read response body")?;
        if let Some(data) = frame.data_ref() {
            downloaded += data.len() as u64;
            writer
                .write_all(data)
                .await
                .context("Noise tunnel: failed to write downloaded data")?;
            if let Some(cb) = on_progress {
                cb(downloaded, total);
            }
        }
    }

    Ok(())
}
