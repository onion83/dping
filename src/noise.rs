//! Noise protocol (Noise_NN_psk0_25519_ChaChaPoly_SHA256-inspired) encryption layer.
//!
//! NOTE: this is *inspired by* Noise_NN_psk0 but is intentionally NOT
//! wire-compatible with standard Noise libraries (e.g. the `snow` crate):
//! `mix_key` uses the second HKDF output as the cipher key instead of the
//! first. Both peers run this same code, so the protocol is self-consistent.
//!
//! Benefits of the Noise handshake:
//!   * **Forward secrecy**: application data is protected by per-session keys
//!     derived from a fresh ephemeral X25519 DH, so a leaked PSK cannot decrypt
//!     recorded traffic. (Handshake-message-1 payloads — always empty in this
//!     codebase — would be protected by the PSK alone.)
//!   * **Mutual PSK authentication**: the PSK is mixed into the chaining key at the
//!     very start of the handshake, so a wrong/absent PSK makes decryption fail.
//!   * **Transcript binding**: every handshake byte is folded into `h` (MixHash),
//!     binding the authenticated transcript to the encrypted payloads.
//!   * **No certificates / PKI**: the only trust anchor is the pre-shared `encrypt.key`.
//!
//! The handshake is exactly 1 round-trip (2 messages), so it fits a single
//! HTTP request/response:
//!   * message 1 (client -> server): `e_pub(32) || ChaChaPoly(ct_request)`
//!   * message 2 (server -> client): `e_pub(32) || ChaChaPoly(ct_response)`
//!
//! The PSK is derived from the user's `encrypt.key` via HKDF-SHA256.

use anyhow::Result;
use chacha20poly1305::{
    aead::{Aead, KeyInit, Payload},
    ChaCha20Poly1305, Nonce,
};
use getrandom::getrandom;
use hkdf::Hkdf;
use sha2::{Digest, Sha256};
use x25519_dalek::{PublicKey, StaticSecret};

/// Noise protocol name (without the PSK token — PSK is applied via MixKey).
const PROTOCOL_NAME: &[u8] = b"Noise_NN_25519_ChaChaPoly_SHA256";

/// 4-byte magic the client prepends to a Noise-tunnel handshake so the server
/// can auto-detect a tunnel connection on a shared port. Collision-free with
/// real HTTP/1.1 method tokens (`NOIS` ≠ `GET `/`POST `/...).
pub const TUNNEL_MAGIC: &[u8; 4] = b"NOIS";

/// Derive a 32-byte Noise PSK from the user-provided pre-shared key string.
///
/// HKDF-SHA256 with a domain-separation salt so the same passphrase is never
/// reused verbatim as a raw key anywhere else.
pub fn derive_psk(key: &str) -> [u8; 32] {
    let hk = Hkdf::<Sha256>::new(Some(b"dping-noise-v1"), key.as_bytes());
    let mut okm = [0u8; 32];
    hk.expand(b"psk", &mut okm)
        .expect("HKDF expand to 32 bytes is always valid");
    okm
}

#[inline]
fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update(data);
    h.finalize().into()
}

/// `h = SHA256(h || data)`
#[inline]
fn mix_hash(h: &[u8; 32], data: &[u8]) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(h);
    hasher.update(data);
    hasher.finalize().into()
}

/// `MixKey(ikm)`: `(out1, out2) = HKDF(ck, ikm); ck = out2`.
#[inline]
fn mix_key(ck: &[u8; 32], ikm: &[u8]) -> [u8; 32] {
    let hk = Hkdf::<Sha256>::new(Some(ck), ikm);
    let mut okm = [0u8; 64];
    hk.expand(&[], &mut okm)
        .expect("HKDF expand to 64 bytes is always valid");
    let mut out2 = [0u8; 32];
    out2.copy_from_slice(&okm[32..64]);
    out2
}

/// Handshake message seal: `ChaChaPoly(key, nonce=0, ad=h, plaintext)`.
#[inline]
fn seal(key: &[u8; 32], ad: &[u8; 32], plaintext: &[u8]) -> Result<Vec<u8>> {
    let cipher = ChaCha20Poly1305::new_from_slice(key)
        .map_err(|e| anyhow::anyhow!("Noise cipher init failed: {}", e))?;
    let nonce = Nonce::from([0u8; 12]);
    cipher
        .encrypt(
            &nonce,
            Payload {
                msg: plaintext,
                aad: ad,
            },
        )
        .map_err(|e| anyhow::anyhow!("Noise seal failed: {}", e))
}

/// Handshake message open (decrypt + verify).
#[inline]
fn open(key: &[u8; 32], ad: &[u8; 32], ciphertext: &[u8]) -> Result<Vec<u8>> {
    let cipher = ChaCha20Poly1305::new_from_slice(key)
        .map_err(|e| anyhow::anyhow!("Noise cipher init failed: {}", e))?;
    let nonce = Nonce::from([0u8; 12]);
    cipher
        .decrypt(
            &nonce,
            Payload {
                msg: ciphertext,
                aad: ad,
            },
        )
        .map_err(|e| anyhow::anyhow!("Noise open failed (wrong key or tampered): {}", e))
}

fn random_bytes() -> Result<[u8; 32]> {
    let mut b = [0u8; 32];
    getrandom(&mut b).map_err(|e| anyhow::anyhow!("failed to generate random bytes: {}", e))?;
    Ok(b)
}

/// Client (initiator) handshake state, persisted across the HTTP request/response.
pub struct NoiseInitiator {
    eph: [u8; 32],
    ck: [u8; 32],
    h: [u8; 32],
    /// Responder's ephemeral public key, recorded after reading message 2 so a
    /// per-session [`NoiseInitiator::bulk_key`] can be derived.
    peer: [u8; 32],
}

/// Server (responder) handshake state, persisted between reading the request
/// and writing the response within a single HTTP exchange.
pub struct NoiseResponder {
    eph: [u8; 32],
    ck: [u8; 32],
    h: [u8; 32],
    peer: [u8; 32],
}

/// Client side: begin a Noise_NN_psk0 handshake.
///
/// Returns the wire-format handshake message 1 (`e_pub || ciphertext`) to send as
/// the request body, plus the initiator state needed to read the response.
pub fn begin_request(psk: &[u8; 32], payload: &[u8]) -> Result<(Vec<u8>, NoiseInitiator)> {
    let mut ck = sha256(PROTOCOL_NAME);
    let mut h = ck; // h = SHA256(name) initially
                    // SetPSK(0): MixKey(psk)
    ck = mix_key(&ck, psk);

    let eph = random_bytes()?;
    let e_pub: [u8; 32] = PublicKey::from(&StaticSecret::from(eph)).to_bytes();

    h = mix_hash(&h, &e_pub);
    let ct = seal(&ck, &h, payload)?;
    h = mix_hash(&h, &ct);

    let mut msg = Vec::with_capacity(32 + ct.len());
    msg.extend_from_slice(&e_pub);
    msg.extend_from_slice(&ct);

    let initiator = NoiseInitiator {
        eph,
        ck,
        h,
        peer: [0u8; 32],
    };
    Ok((msg, initiator))
}

impl NoiseInitiator {
    /// Shared message-2 parser: validate, compute the ephemeral DH, and open the
    /// (normally empty) payload. Returns the decrypted payload and the responder's
    /// ephemeral public key (needed to derive the transport session keys).
    fn open_msg2(&self, msg2: &[u8]) -> Result<(Vec<u8>, [u8; 32])> {
        if msg2.len() < 32 {
            anyhow::bail!("Noise response too short");
        }
        let (e_r_pub_bytes, ct2) = msg2.split_at(32);
        let e_r_pub = PublicKey::from(
            <[u8; 32]>::try_from(e_r_pub_bytes)
                .map_err(|_| anyhow::anyhow!("Noise response ephemeral key has wrong length"))?,
        );

        let h = mix_hash(&self.h, e_r_pub_bytes);
        let shared = StaticSecret::from(self.eph).diffie_hellman(&e_r_pub);
        let ck = mix_key(&self.ck, shared.as_bytes());
        let payload = open(&ck, &h, ct2)?;
        Ok((payload, e_r_pub.to_bytes()))
    }
}

/// Server side: open a Noise_NN_psk0 handshake message 1.
///
/// Returns the decrypted request payload and a responder state used to seal the response.
pub fn open_request(psk: &[u8; 32], msg1: &[u8]) -> Result<(Vec<u8>, NoiseResponder)> {
    if msg1.len() < 32 {
        anyhow::bail!("Noise request too short");
    }
    let (e_i_pub_bytes, ct1) = msg1.split_at(32);
    let e_i_pub = PublicKey::from(
        <[u8; 32]>::try_from(e_i_pub_bytes)
            .map_err(|_| anyhow::anyhow!("Noise request ephemeral key has wrong length"))?,
    );

    let mut ck = sha256(PROTOCOL_NAME);
    let mut h = ck;
    ck = mix_key(&ck, psk);

    h = mix_hash(&h, e_i_pub_bytes);
    let payload = open(&ck, &h, ct1)?;
    h = mix_hash(&h, ct1);

    let eph = random_bytes()?;
    let responder = NoiseResponder {
        eph,
        ck,
        h,
        peer: e_i_pub.to_bytes(),
    };
    Ok((payload, responder))
}

impl NoiseResponder {
    /// Server side: seal the response payload into handshake message 2 (`e_pub || ciphertext`).
    pub fn seal_response(&self, payload: &[u8]) -> Result<Vec<u8>> {
        let e_pub: [u8; 32] = PublicKey::from(&StaticSecret::from(self.eph)).to_bytes();
        let h = mix_hash(&self.h, &e_pub);
        let shared = StaticSecret::from(self.eph).diffie_hellman(&PublicKey::from(self.peer));
        let ck = mix_key(&self.ck, shared.as_bytes());
        let ct = seal(&ck, &h, payload)?;

        let mut msg = Vec::with_capacity(32 + ct.len());
        msg.extend_from_slice(&e_pub);
        msg.extend_from_slice(&ct);
        Ok(msg)
    }
}

#[inline]
fn seal_chunk(key: &[u8; 32], index: u64, plaintext: &[u8]) -> Vec<u8> {
    let cipher = ChaCha20Poly1305::new_from_slice(key)
        .expect("Noise stream cipher init cannot fail with a 32-byte key");
    let nonce = chunk_nonce(index);
    cipher
        .encrypt(
            &nonce,
            Payload {
                msg: plaintext,
                aad: b"",
            },
        )
        .expect("ChaChaPoly sealing of a chunk cannot fail with a valid key/nonce")
}

#[inline]
fn open_chunk(key: &[u8; 32], index: u64, ciphertext: &[u8]) -> Result<Vec<u8>> {
    let cipher = ChaCha20Poly1305::new_from_slice(key)
        .map_err(|e| anyhow::anyhow!("Noise stream cipher init failed: {}", e))?;
    let nonce = chunk_nonce(index);
    cipher
        .decrypt(
            &nonce,
            Payload {
                msg: ciphertext,
                aad: b"",
            },
        )
        .map_err(|e| anyhow::anyhow!("chunk open failed: {}", e))
}

#[inline]
fn chunk_nonce(index: u64) -> Nonce {
    let mut n = [0u8; 12];
    n[..8].copy_from_slice(&index.to_le_bytes());
    Nonce::from(n)
}

// ===== Transport mode: tunnel an entire byte stream (e.g. HTTP) through Noise =====
//
// After the 1-RTT handshake both peers call `Split(ck)` and derive two independent
// ChaCha20-Poly1305 session keys. All subsequent bytes travel as length-prefixed
// AEAD frames. This lets the *full* HTTP conversation (request line, headers, body)
// flow inside the encrypted tunnel — so packet capture sees only the handshake plus
// a stream of ciphertext frames. No certificates / PKI are involved; the PSK is the
// sole trust anchor (same as the application-layer mode).

/// Transport session keys. `send_key` encrypts bytes this peer writes; `recv_key`
/// decrypts bytes the peer writes.
pub struct NoiseSession {
    send_key: [u8; 32],
    recv_key: [u8; 32],
}

/// `Split(ck)` → two 32-byte keys. Key 1 is for initiator→responder, key 2 for the
/// reverse direction (per the Noise spec).
fn split_keys(ck: &[u8; 32]) -> ([u8; 32], [u8; 32]) {
    let hk = Hkdf::<Sha256>::new(Some(ck), &[]);
    let mut okm = [0u8; 64];
    hk.expand(&[], &mut okm)
        .expect("HKDF expand to 64 bytes is always valid");
    let mut k1 = [0u8; 32];
    k1.copy_from_slice(&okm[..32]);
    let mut k2 = [0u8; 32];
    k2.copy_from_slice(&okm[32..]);
    (k1, k2)
}

impl NoiseInitiator {
    /// Finish the handshake and derive transport keys.
    ///
    /// Returns the decrypted message-2 payload (normally empty for the tunnel
    /// handshake) and the [`NoiseSession`] used to wrap the byte stream.
    ///
    /// Crucially, the session keys are split from the *post-message-2* chaining key
    /// `MixKey(ck0, DH(e_i, e_r))`, identical to what the responder derives in
    /// [`NoiseResponder::into_transport_session`].
    pub fn read_response_session(&mut self, msg2: &[u8]) -> Result<(Vec<u8>, NoiseSession)> {
        let (payload, peer) = self.open_msg2(msg2)?;
        self.peer = peer;
        let shared = StaticSecret::from(self.eph).diffie_hellman(&PublicKey::from(self.peer));
        let ck = mix_key(&self.ck, shared.as_bytes());
        let (k1, k2) = split_keys(&ck);
        // Initiator transmits with k1, receives with k2.
        Ok((
            payload,
            NoiseSession {
                send_key: k1,
                recv_key: k2,
            },
        ))
    }
}

impl NoiseResponder {
    /// Derive transport keys after sealing message 2.
    ///
    /// Reciprocally, the responder transmits with k2 and receives with k1.
    pub fn into_transport_session(&self) -> NoiseSession {
        let shared = StaticSecret::from(self.eph).diffie_hellman(&PublicKey::from(self.peer));
        let ck = mix_key(&self.ck, shared.as_bytes());
        let (k1, k2) = split_keys(&ck);
        NoiseSession {
            send_key: k2,
            recv_key: k1,
        }
    }
}

/// Client: begin a transport-mode handshake (no application payload in message 1).
pub fn begin_transport(psk: &[u8; 32]) -> Result<(Vec<u8>, NoiseInitiator)> {
    begin_request(psk, &[])
}

/// Server: open a transport-mode handshake message 1; returns the *sealed* message
/// 2 (the `e_pub || ChaChaPoly` bytes the client must read) and the responder state.
///
/// Unlike the application-layer [`open_request`] (which returns the *decrypted*
/// request payload), the transport handshake sends the client a Noise message 2
/// carrying an empty payload; the interesting data flows later, inside the tunnel.
pub fn open_transport(psk: &[u8; 32], msg1: &[u8]) -> Result<(Vec<u8>, NoiseResponder)> {
    let (_payload, responder) = open_request(psk, msg1)?;
    let msg2 = responder.seal_response(&[])?;
    Ok((msg2, responder))
}

use std::pin::Pin;
use std::task::{Context, Poll};
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};

/// Maximum plaintext carried in a single Noise transport frame (64 KiB).
const NOISE_FRAME_PLAIN: usize = 1 << 16;

/// AEAD tag length appended to every frame's ciphertext.
const AEAD_TAG_LEN: usize = 16;

/// A bidirectional Noise-encrypted stream wrapping any `AsyncRead + AsyncWrite` I/O
/// (typically a `tokio::net::TcpStream`).
///
/// Wire framing (per direction, independent nonce counter):
///   * `len: u32 BE` — ciphertext length (length itself is not encrypted; it leaks
///     frame sizes exactly like TLS record lengths do, which is acceptable).
///   * `ct` — `ChaChaPoly(send_key, nonce=counter, plaintext)` (includes 16-byte tag).
pub struct NoiseStream<S> {
    inner: S,
    session: NoiseSession,
    send_nonce: u64,
    recv_nonce: u64,
    /// Ciphertext bytes still pending to be written into `inner`.
    out: Vec<u8>,
    out_pos: usize,
    /// Raw ciphertext received from `inner`, not yet parsed into frames.
    in_buf: Vec<u8>,
    in_pos: usize,
    /// Decrypted plaintext ready to be read out.
    dec: Vec<u8>,
    dec_pos: usize,
}

impl<S: AsyncRead + AsyncWrite + Unpin> NoiseStream<S> {
    /// Wrap `inner` with an established [`NoiseSession`].
    pub fn new(inner: S, session: NoiseSession) -> Self {
        Self {
            inner,
            session,
            send_nonce: 0,
            recv_nonce: 0,
            out: Vec::with_capacity(8),
            out_pos: 0,
            in_buf: Vec::with_capacity(8),
            in_pos: 0,
            dec: Vec::with_capacity(NOISE_FRAME_PLAIN),
            dec_pos: 0,
        }
    }

    fn seal_frame(&mut self, plaintext: &[u8]) -> Vec<u8> {
        let ct = seal_chunk(&self.session.send_key, self.send_nonce, plaintext);
        self.send_nonce += 1;
        let mut frame = Vec::with_capacity(4 + ct.len());
        frame.extend_from_slice(&(ct.len() as u32).to_be_bytes());
        frame.extend_from_slice(&ct);
        frame
    }

    fn open_frame(&mut self, ct: &[u8]) -> Result<Vec<u8>> {
        let pt = open_chunk(&self.session.recv_key, self.recv_nonce, ct)
            .map_err(|e| anyhow::anyhow!("Noise transport frame decrypt failed: {}", e))?;
        self.recv_nonce += 1;
        Ok(pt)
    }

    /// Try to flush pending ciphertext to `inner`.
    fn poll_flush_out(&mut self, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        while self.out_pos < self.out.len() {
            match Pin::new(&mut self.inner).poll_write(cx, &self.out[self.out_pos..]) {
                Poll::Ready(Ok(0)) => {
                    return Poll::Ready(Err(std::io::Error::new(
                        std::io::ErrorKind::WriteZero,
                        "failed to write to underlying stream",
                    )))
                }
                Poll::Ready(Ok(n)) => self.out_pos += n,
                Poll::Ready(Err(e)) => return Poll::Ready(Err(e)),
                Poll::Pending => return Poll::Pending,
            }
        }
        self.out.clear();
        self.out_pos = 0;
        Poll::Ready(Ok(()))
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin> AsyncRead for NoiseStream<S> {
    fn poll_read(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &mut ReadBuf<'_>,
    ) -> Poll<std::io::Result<()>> {
        let this = self.get_mut();

        loop {
            // 1. Serve already-decrypted plaintext first.
            if this.dec_pos < this.dec.len() {
                let remaining = &this.dec[this.dec_pos..];
                let n = remaining.len().min(buf.remaining());
                buf.put_slice(&remaining[..n]);
                this.dec_pos += n;
                return Poll::Ready(Ok(()));
            }

            // 2. Parse as many complete frames as are buffered.
            if this.in_pos + 4 <= this.in_buf.len() {
                let len = u32::from_be_bytes([
                    this.in_buf[this.in_pos],
                    this.in_buf[this.in_pos + 1],
                    this.in_buf[this.in_pos + 2],
                    this.in_buf[this.in_pos + 3],
                ]) as usize;
                // Bound the frame size so a hostile peer cannot announce a huge
                // length and make us buffer gigabytes (memory DoS).
                if !(AEAD_TAG_LEN..=NOISE_FRAME_PLAIN + AEAD_TAG_LEN).contains(&len) {
                    return Poll::Ready(Err(std::io::Error::new(
                        std::io::ErrorKind::InvalidData,
                        format!("invalid Noise transport frame length: {} bytes", len),
                    )));
                }
                if this.in_buf.len() >= this.in_pos + 4 + len {
                    let ct_start = this.in_pos + 4;
                    // Copy the frame out to avoid borrowing `in_buf` across the
                    // `&mut self` call to `open_frame`.
                    let ct = this.in_buf[ct_start..ct_start + len].to_vec();
                    match this.open_frame(&ct) {
                        Ok(pt) => {
                            this.in_pos = ct_start + len;
                            this.dec.extend_from_slice(&pt);
                        }
                        Err(e) => {
                            return Poll::Ready(Err(std::io::Error::new(
                                std::io::ErrorKind::InvalidData,
                                e.to_string(),
                            )))
                        }
                    }
                    continue;
                }
                // Incomplete frame — need more bytes.
            }

            // 3. Need more ciphertext from `inner`.
            if this.in_pos > 0 {
                this.in_buf.drain(..this.in_pos);
                this.in_pos = 0;
            }
            if this.dec_pos > 0 {
                this.dec.drain(..this.dec_pos);
                this.dec_pos = 0;
            }
            if this.out_pos > 0 {
                // Flush any pending output while we wait for input.
                if let Poll::Ready(Err(e)) = this.poll_flush_out(cx) {
                    return Poll::Ready(Err(e));
                }
            }

            let mut tmp = [0u8; 8192];
            let mut rb = ReadBuf::new(&mut tmp);
            match Pin::new(&mut this.inner).poll_read(cx, &mut rb) {
                Poll::Ready(Ok(())) => {
                    let n = rb.filled().len();
                    if n == 0 {
                        // EOF: a trailing partial frame is an error.
                        if this.in_pos < this.in_buf.len() {
                            return Poll::Ready(Err(std::io::Error::new(
                                std::io::ErrorKind::UnexpectedEof,
                                "truncated Noise transport frame",
                            )));
                        }
                        return Poll::Ready(Ok(()));
                    }
                    this.in_buf.extend_from_slice(rb.filled());
                    continue;
                }
                Poll::Ready(Err(e)) => return Poll::Ready(Err(e)),
                Poll::Pending => return Poll::Pending,
            }
        }
    }
}

impl<S: AsyncRead + AsyncWrite + Unpin> AsyncWrite for NoiseStream<S> {
    fn poll_write(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        let this = self.get_mut();

        if buf.is_empty() {
            return Poll::Ready(Ok(0));
        }

        // If ciphertext is still buffered, drive it out before accepting more
        // plaintext. CRITICAL: return `Pending` *without* consuming `buf` — the
        // caller will re-poll with the same slice, and sealing it here would
        // duplicate the frame on the next poll (corrupting the nonce stream).
        if this.out_pos < this.out.len() {
            match this.poll_flush_out(cx) {
                Poll::Ready(Ok(())) => {}
                Poll::Ready(Err(e)) => return Poll::Ready(Err(e)),
                Poll::Pending => return Poll::Pending,
            }
        }

        // The output buffer is empty now. Frame the plaintext (chunked to the
        // negotiated maximum) and report it consumed immediately; `poll_flush` /
        // `poll_shutdown` (and `poll_read` while waiting) drive the buffered
        // ciphertext out. Returning `Ok(n)` here — never `Pending` after
        // buffering — is what guarantees the caller won't re-submit `buf`.
        for chunk in buf.chunks(NOISE_FRAME_PLAIN) {
            let frame = this.seal_frame(chunk);
            this.out.extend_from_slice(&frame);
        }

        // Opportunistically start writing; a `Pending` here is fine because the
        // data is already safely queued in `out`.
        match this.poll_flush_out(cx) {
            Poll::Ready(Ok(())) | Poll::Pending => Poll::Ready(Ok(buf.len())),
            Poll::Ready(Err(e)) => Poll::Ready(Err(e)),
        }
    }

    fn poll_flush(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        let this = self.get_mut();
        match this.poll_flush_out(cx) {
            Poll::Ready(Ok(())) => Pin::new(&mut this.inner).poll_flush(cx),
            other => other,
        }
    }

    fn poll_shutdown(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        let this = self.get_mut();
        match this.poll_flush_out(cx) {
            Poll::Ready(Ok(())) => Pin::new(&mut this.inner).poll_shutdown(cx),
            Poll::Ready(Err(e)) => Poll::Ready(Err(e)),
            Poll::Pending => Poll::Pending,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip() {
        let psk = derive_psk("shared-secret");
        let (msg1, mut init) = begin_request(&psk, b"hello noise").unwrap();
        let (dec, resp) = open_request(&psk, &msg1).unwrap();
        assert_eq!(dec, b"hello noise");
        let msg2 = resp.seal_response(b"response data").unwrap();
        let (payload, _session) = init.read_response_session(&msg2).unwrap();
        assert_eq!(payload, b"response data");
    }

    #[test]
    fn test_wrong_psk_fails() {
        let psk = derive_psk("shared-secret");
        let wrong = derive_psk("other-key");
        let (msg1, _init) = begin_request(&psk, b"payload").unwrap();
        assert!(
            open_request(&wrong, &msg1).is_err(),
            "server must reject a request sealed with the wrong PSK"
        );
    }

    #[test]
    fn test_tampered_ciphertext_fails() {
        let psk = derive_psk("shared-secret");
        let (mut msg1, _init) = begin_request(&psk, b"payload").unwrap();
        let last = msg1.len() - 1;
        msg1[last] ^= 0x01;
        assert!(
            open_request(&psk, &msg1).is_err(),
            "tampered ciphertext must fail authentication"
        );
    }

    #[test]
    fn test_ephemeral_unique_per_request() {
        let psk = derive_psk("k");
        let (m1, _) = begin_request(&psk, b"same").unwrap();
        let (m2, _) = begin_request(&psk, b"same").unwrap();
        assert_ne!(
            m1, m2,
            "fresh ephemeral keys must produce different ciphertexts"
        );
    }

    #[test]
    fn test_empty_payload() {
        let psk = derive_psk("k");
        let (msg1, mut init) = begin_request(&psk, b"").unwrap();
        let (dec, resp) = open_request(&psk, &msg1).unwrap();
        assert_eq!(dec, b"");
        let msg2 = resp.seal_response(b"").unwrap();
        let (payload, _session) = init.read_response_session(&msg2).unwrap();
        assert_eq!(payload, b"");
    }

    #[test]
    fn test_psk_derivation_stable() {
        assert_eq!(derive_psk("abc"), derive_psk("abc"));
        assert_ne!(derive_psk("abc"), derive_psk("abcd"));
    }

    #[tokio::test]
    async fn test_transport_tunnel_roundtrip() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let psk = derive_psk("tunnel-secret");

        // Two connected in-memory streams standing in for the TCP sockets.
        let (client_sock, mut server_sock) = tokio::io::duplex(16 * 1024);

        let server_task = tokio::spawn(async move {
            let mut msg1 = vec![0u8; 48];
            server_sock.read_exact(&mut msg1).await.unwrap();
            let (msg2, responder) = open_transport(&psk, &msg1).unwrap();
            let mut s = server_sock; // move
            s.write_all(&msg2).await.unwrap();
            let session = responder.into_transport_session();
            let mut ns = NoiseStream::new(s, session);
            let mut buf = Vec::new();
            ns.read_to_end(&mut buf).await.unwrap();
            // The plaintext HTTP request must arrive intact inside the tunnel.
            assert_eq!(
                buf,
                b"GET /probe?target=1.2.3.4 HTTP/1.1\r\nHost: x\r\n\r\n"
            );
            ns.write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nhi")
                .await
                .unwrap();
            ns.flush().await.unwrap();
            // Half-close the write side so the peer's read_to_end returns.
            ns.shutdown().await.unwrap();
        });

        let (msg1, mut init) = begin_transport(&psk).unwrap();
        let mut c = client_sock;
        c.write_all(&msg1).await.unwrap();
        let mut msg2 = vec![0u8; 48];
        c.read_exact(&mut msg2).await.unwrap();
        let (_payload, session) = init.read_response_session(&msg2).unwrap();
        let mut ns = NoiseStream::new(c, session);
        ns.write_all(b"GET /probe?target=1.2.3.4 HTTP/1.1\r\nHost: x\r\n\r\n")
            .await
            .unwrap();
        ns.flush().await.unwrap();
        // Half-close the write side so the server's read_to_end returns.
        ns.shutdown().await.unwrap();

        let mut buf = Vec::new();
        ns.read_to_end(&mut buf).await.unwrap();
        assert_eq!(buf, b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nhi");

        server_task.await.unwrap();
    }

    #[tokio::test]
    async fn test_transport_large_payload_chunked() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let psk = derive_psk("tunnel-secret");
        // Small duplex buffer forces partial writes / back-pressure, exercising
        // the `poll_write` Pending path that previously duplicated frames.
        let (client_sock, mut server_sock) = tokio::io::duplex(8 * 1024);
        let payload: Vec<u8> = (0..300_000u32).map(|i| (i % 251) as u8).collect();
        let expected = payload.clone();

        let server_task = tokio::spawn(async move {
            let mut msg1 = vec![0u8; 48];
            server_sock.read_exact(&mut msg1).await.unwrap();
            let (msg2, responder) = open_transport(&psk, &msg1).unwrap();
            server_sock.write_all(&msg2).await.unwrap();
            let session = responder.into_transport_session();
            let mut ns = NoiseStream::new(server_sock, session);
            let mut buf = Vec::new();
            ns.read_to_end(&mut buf).await.unwrap();
            assert_eq!(buf, expected, "large payload must survive chunking intact");
        });

        let (msg1, mut init) = begin_transport(&psk).unwrap();
        let mut c = client_sock;
        c.write_all(&msg1).await.unwrap();
        let mut msg2 = vec![0u8; 48];
        c.read_exact(&mut msg2).await.unwrap();
        let (_payload, session) = init.read_response_session(&msg2).unwrap();
        let mut ns = NoiseStream::new(c, session);
        ns.write_all(&payload).await.unwrap();
        ns.shutdown().await.unwrap();

        server_task.await.unwrap();
    }
}
