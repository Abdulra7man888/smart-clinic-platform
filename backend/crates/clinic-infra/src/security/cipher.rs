use crate::adapters::FieldCipher;
use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use clinic_domain::shared::error::DomainError;
use hmac::{Hmac, Mac};
use rand::RngCore;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::sync::RwLock;
use zeroize::Zeroizing;

type HmacSha256 = Hmac<Sha256>;

const NONCE_LEN: usize = 12;

/// Local KMS AEAD Envelope Encryption + HMAC-SHA256 Blind Indexing (AD-4, AD-11).
/// Derives per-version 256-bit DEKs cached in memory (zeroized on drop) for sub-millisecond
/// field encryption without network KMS hops per row.
/// Complexity: O(L) time for L-byte plaintext, O(1) cached DEK per key_version.
pub struct LocalDevFieldCipher {
    master_kek: Zeroizing<[u8; 32]>,
    hmac_key: Zeroizing<[u8; 32]>,
    dek_cache: RwLock<HashMap<i16, Zeroizing<[u8; 32]>>>,
}

impl LocalDevFieldCipher {
    pub fn from_hex(master_kek_hex: &str, hmac_key_hex: &str) -> Result<Self, DomainError> {
        let kek = decode_key_32(master_kek_hex, "KMS_LOCAL_MASTER_KEY_HEX")?;
        let hmac = decode_key_32(hmac_key_hex, "HMAC_BLIND_INDEX_KEY_HEX")?;
        Ok(Self {
            master_kek: Zeroizing::new(kek),
            hmac_key: Zeroizing::new(hmac),
            dek_cache: RwLock::new(HashMap::new()),
        })
    }

    fn dek_for_version(&self, key_version: i16) -> Result<Zeroizing<[u8; 32]>, DomainError> {
        if let Ok(guard) = self.dek_cache.read() {
            if let Some(dek) = guard.get(&key_version) {
                return Ok(dek.clone());
            }
        }

        let mut mac = <HmacSha256 as Mac>::new_from_slice(self.master_kek.as_ref())
            .map_err(|e| DomainError::Internal(format!("hmac init failed: {e}")))?;
        mac.update(b"smart-clinic:dek:v");
        mac.update(&key_version.to_be_bytes());
        let derived = mac.finalize().into_bytes();
        let mut dek = [0u8; 32];
        dek.copy_from_slice(&derived[..32]);
        let wrapped = Zeroizing::new(dek);

        if let Ok(mut guard) = self.dek_cache.write() {
            guard.insert(key_version, wrapped.clone());
        }
        Ok(wrapped)
    }
}

impl FieldCipher for LocalDevFieldCipher {
    fn encrypt(&self, plaintext: &[u8], key_version: i16) -> Result<Vec<u8>, DomainError> {
        let dek = self.dek_for_version(key_version)?;
        let cipher = Aes256Gcm::new_from_slice(dek.as_ref())
            .map_err(|e| DomainError::Internal(format!("aes init failed: {e}")))?;

        let mut nonce_bytes = [0u8; NONCE_LEN];
        rand::rngs::OsRng.fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);

        let ciphertext = cipher
            .encrypt(nonce, plaintext)
            .map_err(|e| DomainError::Internal(format!("aead encrypt failed: {e}")))?;

        let mut out = Vec::with_capacity(2 + NONCE_LEN + ciphertext.len());
        out.extend_from_slice(&key_version.to_be_bytes());
        out.extend_from_slice(&nonce_bytes);
        out.extend_from_slice(&ciphertext);
        Ok(out)
    }

    fn decrypt(&self, ciphertext: &[u8], key_version: i16) -> Result<Vec<u8>, DomainError> {
        if ciphertext.len() < 2 + NONCE_LEN + 16 {
            return Err(DomainError::Internal(
                "invalid encrypted payload length".to_string(),
            ));
        }
        let embedded_ver = i16::from_be_bytes([ciphertext[0], ciphertext[1]]);
        let active_ver = if embedded_ver > 0 {
            embedded_ver
        } else {
            key_version
        };

        let dek = self.dek_for_version(active_ver)?;
        let cipher = Aes256Gcm::new_from_slice(dek.as_ref())
            .map_err(|e| DomainError::Internal(format!("aes init failed: {e}")))?;
        let nonce = Nonce::from_slice(&ciphertext[2..2 + NONCE_LEN]);
        cipher
            .decrypt(nonce, &ciphertext[2 + NONCE_LEN..])
            .map_err(|_| DomainError::Internal("aead decrypt authentication failed".to_string()))
    }

    fn blind_index_hmac(&self, normalized_value: &str) -> Result<String, DomainError> {
        let normalized = normalized_value.trim().to_ascii_lowercase();
        let mut mac = <HmacSha256 as Mac>::new_from_slice(self.hmac_key.as_ref())
            .map_err(|e| DomainError::Internal(format!("hmac init failed: {e}")))?;
        mac.update(normalized.as_bytes());
        Ok(hex::encode(mac.finalize().into_bytes()))
    }
}

/// Computes lowercase hex SHA-256 digest (used for refresh tokens, OTPs, and document hashes).
pub fn sha256_hex(input: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(input.as_bytes());
    hex::encode(hasher.finalize())
}

/// Generates a 256-bit cryptographically random URL-safe hex token (64 hex chars).
pub fn generate_random_token_hex() -> String {
    let mut buf = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut buf);
    hex::encode(buf)
}

/// Generates a cryptographically secure 6-digit numeric OTP string (`000000`–`999999`).
pub fn generate_6_digit_otp() -> String {
    let mut buf = [0u8; 4];
    rand::rngs::OsRng.fill_bytes(&mut buf);
    let val = u32::from_be_bytes(buf) % 1_000_000;
    format!("{val:06}")
}

fn decode_key_32(hex_str: &str, name: &str) -> Result<[u8; 32], DomainError> {
    let bytes = hex::decode(hex_str.trim())
        .map_err(|_| DomainError::Internal(format!("{name} must be valid hex")))?;
    if bytes.len() != 32 {
        return Err(DomainError::Internal(format!(
            "{name} must be exactly 32 bytes (64 hex characters)"
        )));
    }
    let mut arr = [0u8; 32];
    arr.copy_from_slice(&bytes);
    Ok(arr)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn aead_round_trip_and_blind_index_determinism() {
        let cipher = LocalDevFieldCipher::from_hex(
            "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f",
            "f0e1d2c3b4a5968778695a4b3c2d1e0ff0e1d2c3b4a5968778695a4b3c2d1e0f",
        )
        .expect("cipher init");

        let ct = cipher.encrypt(b"1029384756", 1).expect("encrypt");
        let pt = cipher.decrypt(&ct, 1).expect("decrypt");
        assert_eq!(pt, b"1029384756");

        let h1 = cipher.blind_index_hmac("  1029384756 ").expect("hmac 1");
        let h2 = cipher.blind_index_hmac("1029384756").expect("hmac 2");
        assert_eq!(h1, h2);
        assert_eq!(h1.len(), 64);
    }
}
