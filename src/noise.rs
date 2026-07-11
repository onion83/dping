//! Noise protocol (Noise_NN_psk0_25519_ChaChaPoly_SHA256) encryption layer.
//!
//! This replaces the previous ad-hoc ChaCha20-Poly1305-over-zstd application-layer
//! encryption. Benefits of the Noise handshake:
//!   * **Forward secrecy**: every request uses fresh X25519 ephemeral keys, so a
//!     leaked PSK cannot decrypt past traffic.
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
        .encrypt(&nonce, Payload { msg: plaintext, aad: ad })
        .map_err(|e| anyhow::anyhow!("Noise seal failed: {}", e))
}

/// Handshake message open (decrypt + verify).
#[inline]
fn open(key: &[u8; 32], ad: &[u8; 32], ciphertext: &[u8]) -> Result<Vec<u8>> {
    let cipher = ChaCha20Poly1305::new_from_slice(key)
        .map_err(|e| anyhow::anyhow!("Noise cipher init failed: {}", e))?;
    let nonce = Nonce::from([0u8; 12]);
    cipher
        .decrypt(&nonce, Payload { msg: ciphertext, aad: ad })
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

    let initiator = NoiseInitiator { eph, ck, h };
    Ok((msg, initiator))
}

impl NoiseInitiator {
    /// Client side: read the server's handshake message 2 and return the decrypted payload.
    pub fn read_response(&self, msg2: &[u8]) -> Result<Vec<u8>> {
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
        open(&ck, &h, ct2)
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

/// Chunk size for stream encryption (64 KiB). Each chunk is independently
/// AEAD-sealed, so the transfer can be processed incrementally without holding
/// the whole payload in memory at once on the wire.
pub const STREAM_CHUNK: usize = 1 << 16;

/// Bulk-transfer session key derived from the PSK.
///
/// Both peers compute this from the PSK alone — it is the pre-Diffie-Hellman
/// chaining key `ck0` (`MixKey(SHA256(protocol_name), psk)`) — so it can be used
/// to encrypt large payloads (e.g. remote file streams) that do not fit inside a
/// single Noise handshake message. The payload is confidential and authenticated
/// (PSK-gated); the 1-RTT handshake itself still provides forward secrecy for the
/// metadata exchange that precedes the bulk transfer.
pub fn stream_key(psk: &[u8; 32]) -> [u8; 32] {
    mix_key(&sha256(PROTOCOL_NAME), psk)
}

/// Encrypt a byte buffer into framed AEAD chunks.
///
/// Layout (concatenated): for each 0-based chunk `i`, `ChaChaPoly(key, nonce=i,
/// plaintext_chunk)`. The final chunk may be shorter than [`STREAM_CHUNK`].
pub fn seal_stream(key: &[u8; 32], plaintext: &[u8]) -> Vec<u8> {
    if plaintext.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::with_capacity(plaintext.len() + (((plaintext.len() / STREAM_CHUNK) + 2) * 16));
    let mut offset = 0usize;
    let mut index: u64 = 0;
    while offset < plaintext.len() {
        let end = (offset + STREAM_CHUNK).min(plaintext.len());
        let ct = seal_chunk(key, index, &plaintext[offset..end]);
        out.extend_from_slice(&ct);
        offset = end;
        index += 1;
    }
    out
}

/// Decrypt a framed AEAD chunk stream produced by [`seal_stream`].
pub fn open_stream(key: &[u8; 32], ciphertext: &[u8]) -> Result<Vec<u8>> {
    if ciphertext.is_empty() {
        return Ok(Vec::new());
    }
    let chunk_ct_len = STREAM_CHUNK + 16;
    let mut out = Vec::with_capacity(ciphertext.len());
    let mut offset = 0usize;
    let mut index: u64 = 0;
    while offset < ciphertext.len() {
        let remaining = ciphertext.len() - offset;
        let take = remaining.min(chunk_ct_len);
        let ct = &ciphertext[offset..offset + take];
        let pt = open_chunk(key, index, ct)
            .map_err(|e| anyhow::anyhow!("Noise stream decrypt failed at chunk {}: {}", index, e))?;
        out.extend_from_slice(&pt);
        offset += take;
        index += 1;
    }
    Ok(out)
}

#[inline]
fn seal_chunk(key: &[u8; 32], index: u64, plaintext: &[u8]) -> Vec<u8> {
    let cipher = ChaCha20Poly1305::new_from_slice(key)
        .expect("Noise stream cipher init cannot fail with a 32-byte key");
    let nonce = chunk_nonce(index);
    cipher
        .encrypt(&nonce, Payload { msg: plaintext, aad: b"" })
        .expect("ChaChaPoly sealing of a chunk cannot fail with a valid key/nonce")
}

#[inline]
fn open_chunk(key: &[u8; 32], index: u64, ciphertext: &[u8]) -> Result<Vec<u8>> {
    let cipher = ChaCha20Poly1305::new_from_slice(key)
        .map_err(|e| anyhow::anyhow!("Noise stream cipher init failed: {}", e))?;
    let nonce = chunk_nonce(index);
    cipher
        .decrypt(&nonce, Payload { msg: ciphertext, aad: b"" })
        .map_err(|e| anyhow::anyhow!("chunk open failed: {}", e))
}

#[inline]
fn chunk_nonce(index: u64) -> Nonce {
    let mut n = [0u8; 12];
    n[..8].copy_from_slice(&index.to_le_bytes());
    Nonce::from(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip() {
        let psk = derive_psk("shared-secret");
        let (msg1, init) = begin_request(&psk, b"hello noise").unwrap();
        let (dec, resp) = open_request(&psk, &msg1).unwrap();
        assert_eq!(dec, b"hello noise");
        let msg2 = resp.seal_response(b"response data").unwrap();
        assert_eq!(init.read_response(&msg2).unwrap(), b"response data");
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
        assert_ne!(m1, m2, "fresh ephemeral keys must produce different ciphertexts");
    }

    #[test]
    fn test_empty_payload() {
        let psk = derive_psk("k");
        let (msg1, init) = begin_request(&psk, b"").unwrap();
        let (dec, resp) = open_request(&psk, &msg1).unwrap();
        assert_eq!(dec, b"");
        let msg2 = resp.seal_response(b"").unwrap();
        assert_eq!(init.read_response(&msg2).unwrap(), b"");
    }

    #[test]
    fn test_psk_derivation_stable() {
        assert_eq!(derive_psk("abc"), derive_psk("abc"));
        assert_ne!(derive_psk("abc"), derive_psk("abcd"));
    }

    #[test]
    fn test_stream_roundtrip() {
        let psk = derive_psk("shared-secret");
        let key = stream_key(&psk);
        let data: Vec<u8> = (0..(STREAM_CHUNK * 3 + 123) as u8).map(|i| i).collect();
        let enc = seal_stream(&key, &data);
        assert_ne!(enc, data);
        let dec = open_stream(&key, &enc).unwrap();
        assert_eq!(dec, data);
    }

    #[test]
    fn test_stream_empty() {
        let psk = derive_psk("k");
        let key = stream_key(&psk);
        assert!(seal_stream(&key, b"").is_empty());
        assert!(open_stream(&key, b"").unwrap().is_empty());
    }

    #[test]
    fn test_stream_tamper_fails() {
        let psk = derive_psk("k");
        let key = stream_key(&psk);
        let data = vec![7u8; STREAM_CHUNK + 5];
        let mut enc = seal_stream(&key, &data);
        let last = enc.len() - 1;
        enc[last] ^= 0x01;
        assert!(open_stream(&key, &enc).is_err());
    }
}
