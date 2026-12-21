//! Trait-based external integration boundaries (AD-14).
//! Primary v1.0 payment gateway: Moyasar (KSA Mada/ApplePay/STCPay/Cards).
//! Local dev/CI uses deterministic mocks/emulators for KMS, ZATCA, NPHIES, Pharmacy, Comms & AI.

use clinic_domain::shared::error::DomainError;

pub trait FieldCipher: Send + Sync {
    fn encrypt(&self, plaintext: &[u8], key_version: i16) -> Result<Vec<u8>, DomainError>;
    fn decrypt(&self, ciphertext: &[u8], key_version: i16) -> Result<Vec<u8>, DomainError>;
    fn blind_index_hmac(&self, normalized_value: &str) -> Result<String, DomainError>;
}

pub trait PaymentGatewayAdapter: Send + Sync {
    fn provider_name(&self) -> &'static str;
}
