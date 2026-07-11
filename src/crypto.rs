use chacha20poly1305::{
    aead::{Aead, KeyInit},
    ChaCha20Poly1305, Nonce,
};
use anyhow::{Context, Result};
use getrandom::getrandom;

/// ChaCha20-Poly1305 AEAD encryption/decryption
/// 
/// Data format: [12-byte nonce][encrypted ciphertext][16-byte auth tag]
/// 
/// The nonce is randomly generated for each encryption and prepended to the ciphertext.
/// This allows the receiver to extract the nonce and decrypt.
pub struct Crypto {
    cipher: ChaCha20Poly1305,
}

impl Crypto {
    /// Create a new Crypto instance with a 32-byte key
    /// 
    /// The key should be a pre-shared secret between client and server.
    /// For simplicity, we derive a 32-byte key from the user-provided key string.
    pub fn new(key: &str) -> Self {
        // Derive a 32-byte key from the user-provided key
        // Use SHA-256-like approach: pad/truncate to 32 bytes
        let key_bytes = derive_key(key);
        let cipher = ChaCha20Poly1305::new((&key_bytes).into());
        Self { cipher }
    }

    /// Encrypt plaintext, returning nonce + ciphertext + tag
    /// 
    /// Output format: [12-byte nonce][ciphertext + 16-byte tag]
    /// The nonce is prepended so the receiver can extract it.
    pub fn encrypt(&self, plaintext: &[u8]) -> Result<Vec<u8>> {
        // Generate random 12-byte nonce from a CSPRNG (OS entropy).
        // Using a cryptographically secure RNG for the nonce is essential:
        // nonce reuse with a fixed key breaks ChaCha20-Poly1305's confidentiality
        // and forgery resistance. `fastrand` is NOT sufficient here.
        let mut nonce_bytes = [0u8; 12];
        getrandom(&mut nonce_bytes)
            .map_err(|e| anyhow::anyhow!("Failed to generate nonce: {}", e))?;
        let nonce: Nonce = nonce_bytes.into();

        // Encrypt
        let ciphertext = self.cipher
            .encrypt(&nonce, plaintext)
            .map_err(|e| anyhow::anyhow!("Encryption failed: {}", e))?;

        // Combine nonce + ciphertext
        let mut result = nonce.to_vec();
        result.extend_from_slice(&ciphertext);
        Ok(result)
    }

    /// Decrypt data that was encrypted with encrypt()
    /// 
    /// Expects input format: [12-byte nonce][ciphertext + 16-byte tag]
    pub fn decrypt(&self, data: &[u8]) -> Result<Vec<u8>> {
        // Minimum size: 12 (nonce) + 16 (tag) = 28 bytes
        if data.len() < 28 {
            return Err(anyhow::anyhow!(
                "Invalid encrypted data: too short ({} bytes, minimum 28)",
                data.len()
            ));
        }

        // Split nonce and ciphertext
        let (nonce_bytes, ciphertext) = data.split_at(12);
        let nonce: Nonce = nonce_bytes.try_into()
            .map_err(|_| anyhow::anyhow!("Invalid nonce length"))?;

        // Decrypt
        let plaintext = self.cipher
            .decrypt(&nonce, ciphertext)
            .map_err(|e| anyhow::anyhow!("Decryption failed: {}", e))?;
        
        Ok(plaintext)
    }
}

/// Derive a 32-byte key from a user-provided key string
/// 
/// Simple approach: if key is shorter than 32 bytes, repeat it;
/// if longer, truncate. This is not cryptographically ideal but
/// sufficient for our use case (pre-shared key).
fn derive_key(key: &str) -> [u8; 32] {
    let key_bytes = key.as_bytes();
    let mut result = [0u8; 32];
    
    if key_bytes.len() >= 32 {
        // Truncate to 32 bytes
        result.copy_from_slice(&key_bytes[..32]);
    } else {
        // Repeat key to fill 32 bytes
        let mut pos = 0;
        while pos < 32 {
            let remaining = 32 - pos;
            let to_copy = remaining.min(key_bytes.len());
            result[pos..pos + to_copy].copy_from_slice(&key_bytes[..to_copy]);
            pos += to_copy;
        }
    }
    
    result
}

/// Compress with zstd and encrypt, returning raw bytes
///
/// Pipeline: plaintext → zstd compress → ChaCha20-Poly1305 encrypt
/// Output format: [12-byte nonce][ciphertext + 16-byte tag]
pub fn encrypt_bytes(key: &str, plaintext: &[u8]) -> Result<Vec<u8>> {
    let crypto = Crypto::new(key);
    let compressed = zstd::encode_all(plaintext, 3)
        .map_err(|e| anyhow::anyhow!("Zstd compression failed: {}", e))?;
    crypto.encrypt(&compressed)
}

/// Maximum decompressed output size. Guards against decompression bombs:
/// a tiny zstd frame could expand to a huge plaintext and exhaust memory.
const MAX_DECOMPRESSED_SIZE: usize = 64 * 1024 * 1024; // 64 MiB

/// Decrypt raw bytes and decompress with zstd, enforcing a hard output cap.
///
/// Pipeline: [12-byte nonce][ciphertext] → decrypt → zstd decompress (bounded) → plaintext
pub fn decrypt_bytes(key: &str, data: &[u8]) -> Result<Vec<u8>> {
    let crypto = Crypto::new(key);
    let decrypted = crypto.decrypt(data)?;
    bounded_zstd_decompress(&decrypted)
}

/// Decompress a zstd stream while refusing to produce more than
/// `MAX_DECOMPRESSED_SIZE` bytes of output (decompression-bomb protection).
fn bounded_zstd_decompress(data: &[u8]) -> Result<Vec<u8>> {
    use std::io::Read;

    let mut decoder = zstd::stream::read::Decoder::new(data)
        .map_err(|e| anyhow::anyhow!("Zstd decompression failed: {}", e))?;
    let mut out = Vec::with_capacity(data.len().min(MAX_DECOMPRESSED_SIZE));
    let mut buf = [0u8; 8192];
    loop {
        let n = decoder
            .read(&mut buf)
            .map_err(|e| anyhow::anyhow!("Zstd decompression failed: {}", e))?;
        if n == 0 {
            break;
        }
        if out.len() + n > MAX_DECOMPRESSED_SIZE {
            return Err(anyhow::anyhow!(
                "Decompressed output exceeds size limit ({} bytes); possible decompression bomb",
                MAX_DECOMPRESSED_SIZE
            ));
        }
        out.extend_from_slice(&buf[..n]);
    }
    Ok(out)
}

/// Compress with zstd, encrypt, and return base64-encoded string (legacy, for backward compat)
///
/// Pipeline: plaintext → zstd compress → ChaCha20-Poly1305 encrypt → base64
pub fn encrypt_to_base64(key: &str, plaintext: &[u8]) -> Result<String> {
    let encrypted = encrypt_bytes(key, plaintext)?;
    Ok(base64::Engine::encode(
        &base64::engine::general_purpose::STANDARD,
        &encrypted,
    ))
}

/// Decrypt base64-encoded data, then decompress with zstd (legacy)
///
/// Pipeline: base64 → decrypt → zstd decompress → plaintext
pub fn decrypt_from_base64(key: &str, encoded: &str) -> Result<Vec<u8>> {
    let encrypted = base64::Engine::decode(
        &base64::engine::general_purpose::STANDARD,
        encoded,
    )
    .context("Invalid base64 encoding")?;

    decrypt_bytes(key, &encrypted)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encrypt_decrypt() {
        let key = "test-key-123";
        let plaintext = b"Hello, World!";
        
        let crypto = Crypto::new(key);
        let encrypted = crypto.encrypt(plaintext).unwrap();
        let decrypted = crypto.decrypt(&encrypted).unwrap();
        
        assert_eq!(decrypted, plaintext);
    }

    #[test]
    fn test_base64_roundtrip() {
        let key = "my-secret-key";
        let plaintext = b"Sensitive probe data";

        // encrypt_to_base64 now applies zstd compression before encryption.
        // decrypt_from_base64 reverses: decrypt → zstd decompress.
        let encoded = encrypt_to_base64(key, plaintext).unwrap();
        let decrypted = decrypt_from_base64(key, &encoded).unwrap();

        assert_eq!(decrypted, plaintext);
    }

    #[test]
    fn test_invalid_data() {
        let key = "test-key";
        let crypto = Crypto::new(key);
        
        // Too short
        assert!(crypto.decrypt(&[0u8; 10]).is_err());
        
        // Invalid nonce/ciphertext
        assert!(crypto.decrypt(&[0u8; 28]).is_err());
    }

    #[test]
    fn test_nonce_is_unique_per_encryption() {
        // Same plaintext must yield different ciphertexts across encryptions,
        // proving the nonce is freshly (and securely) randomized each time.
        let crypto = Crypto::new("nonce-uniqueness-key");
        let plaintext = b"repeated message";

        let a = crypto.encrypt(plaintext).unwrap();
        let b = crypto.encrypt(plaintext).unwrap();

        assert_ne!(a, b, "two encryptions of the same plaintext produced identical output");
        // Both still decrypt to the original plaintext.
        assert_eq!(crypto.decrypt(&a).unwrap(), plaintext);
        assert_eq!(crypto.decrypt(&b).unwrap(), plaintext);
    }

    #[test]
    fn test_key_derivation() {
        // Short key
        let key1 = derive_key("abc");
        assert_eq!(key1.len(), 32);
        
        // Long key (truncated)
        let key2 = derive_key("this-is-a-very-long-key-that-should-be-truncated-to-32-bytes");
        assert_eq!(key2.len(), 32);
        
        // Exact 32 bytes
        let key3 = derive_key("0123456789abcdef0123456789abcdef");
        assert_eq!(key3.len(), 32);
    }
}