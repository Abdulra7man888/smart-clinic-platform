use clinic_domain::shared::ports::TotpService;
use data_encoding::BASE32_NOPAD;
use hmac::{Hmac, Mac};
use rand::RngCore;
use sha1::Sha1;

type HmacSha1 = Hmac<Sha1>;

const TOTP_STEP_SECONDS: u64 = 30;
const TOTP_DIGITS: u32 = 6;

/// Pure RFC 6238 TOTP service (30s period, 6-digit SHA-1, ±1 step clock-drift tolerance).
/// Complexity: O(1) time, O(1) space.
#[derive(Clone)]
pub struct Rfc6238TotpService {
    issuer: String,
}

impl Rfc6238TotpService {
    pub fn new(issuer: impl Into<String>) -> Self {
        Self {
            issuer: issuer.into(),
        }
    }

    pub fn compute_code(secret: &[u8], counter: u64) -> String {
        let mut mac =
            <HmacSha1 as Mac>::new_from_slice(secret).expect("HMAC-SHA1 accepts any key size");
        mac.update(&counter.to_be_bytes());
        let digest = mac.finalize().into_bytes();
        let offset = (digest[19] & 0x0f) as usize;
        let binary = (((digest[offset] & 0x7f) as u32) << 24)
            | ((digest[offset + 1] as u32) << 16)
            | ((digest[offset + 2] as u32) << 8)
            | (digest[offset + 3] as u32);
        let otp = binary % 10u32.pow(TOTP_DIGITS);
        format!("{otp:06}")
    }
}

impl TotpService for Rfc6238TotpService {
    fn generate_secret(&self) -> Vec<u8> {
        let mut secret = vec![0u8; 20];
        rand::rngs::OsRng.fill_bytes(&mut secret);
        secret
    }

    fn provisioning_uri(&self, secret: &[u8], account_label: &str) -> String {
        let b32 = BASE32_NOPAD.encode(secret);
        let issuer = url_encode(&self.issuer);
        let label = url_encode(account_label);
        format!(
            "otpauth://totp/{issuer}:{label}?secret={b32}&issuer={issuer}&algorithm=SHA1&digits={TOTP_DIGITS}&period={TOTP_STEP_SECONDS}"
        )
    }

    fn mask_secret(&self, secret: &[u8]) -> String {
        let b32 = BASE32_NOPAD.encode(secret);
        if b32.len() <= 8 {
            return b32;
        }
        format!("{}****{}", &b32[..4], &b32[b32.len() - 4..])
    }

    fn verify_code(&self, secret: &[u8], code: &str, now_unix: u64) -> bool {
        let candidate = code.trim();
        if candidate.len() != 6 || !candidate.chars().all(|c| c.is_ascii_digit()) {
            return false;
        }
        let step = now_unix / TOTP_STEP_SECONDS;
        for delta in [-1i64, 0, 1] {
            let shifted = (step as i64 + delta).max(0) as u64;
            let expected = Self::compute_code(secret, shifted);
            if constant_time_eq(expected.as_bytes(), candidate.as_bytes()) {
                return true;
            }
        }
        false
    }

    fn generate_backup_codes(&self, count: usize) -> Vec<String> {
        let mut codes = Vec::with_capacity(count);
        for _ in 0..count {
            let mut buf = [0u8; 5];
            rand::rngs::OsRng.fill_bytes(&mut buf);
            let encoded = BASE32_NOPAD.encode(&buf);
            codes.push(format!("{}-{}", &encoded[..4], &encoded[4..8]));
        }
        codes
    }
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc6238_totp_verifies_current_and_adjacent_window() {
        let svc = Rfc6238TotpService::new("Al-Shifa Clinic");
        let secret = b"12345678901234567890";
        let ts = 1_766_300_010u64;
        let code = Rfc6238TotpService::compute_code(secret, ts / 30);
        assert!(svc.verify_code(secret, &code, ts));
        assert!(svc.verify_code(secret, &code, ts + 30));
        assert!(!svc.verify_code(secret, &code, ts + 90));
        assert!(svc
            .provisioning_uri(secret, "dr@alshifa.sa")
            .starts_with("otpauth://totp/"));
    }
}
