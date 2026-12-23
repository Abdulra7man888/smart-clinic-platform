//! Complete 8-Adapter External Integration Boundary (AD-14).
//! Every external provider sits behind an async trait so `clinic-domain` & `clinic-api`
//! stay 100% decoupled from vendor SDKs and run deterministically with local dev mocks.

pub mod clamav;
pub mod livekit;
pub mod mocks;

use crate::adapters::clamav::{ClamAvOrMockScannerAdapter, MalwareScannerAdapter};
use crate::adapters::livekit::HmacLiveKitAdapter;
use crate::config::AppConfig;
use crate::security::cipher::LocalDevFieldCipher;
use clinic_domain::shared::error::DomainError;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use uuid::Uuid;

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// 1. Cloud KMS AEAD Envelope Encryption + HMAC-SHA256 Blind Indexing (AD-4, AD-11).
pub trait FieldCipher: Send + Sync {
    fn encrypt(&self, plaintext: &[u8], key_version: i16) -> Result<Vec<u8>, DomainError>;
    fn decrypt(&self, ciphertext: &[u8], key_version: i16) -> Result<Vec<u8>, DomainError>;
    fn blind_index_hmac(&self, normalized_value: &str) -> Result<String, DomainError>;
}

/// 2. Payment Gateway Adapter — Primary v1.0: Moyasar (KSA Mada/ApplePay/STCPay/Cards).
pub trait PaymentGatewayAdapter: Send + Sync {
    fn provider_name(&self) -> &'static str;
    fn capture_or_hold<'a>(
        &'a self,
        idempotency_key: &'a str,
        amount_minor_units: i64,
        currency: &'a str,
        source_token: &'a str,
    ) -> BoxFuture<'a, Result<String, DomainError>>;
    fn refund<'a>(
        &'a self,
        idempotency_key: &'a str,
        gateway_tx_id: &'a str,
        amount_minor_units: i64,
    ) -> BoxFuture<'a, Result<String, DomainError>>;
}

/// 3. Private S3-Compatible Object Storage (MinIO locally / KSA S3 in prod).
pub trait ObjectStorageAdapter: Send + Sync {
    fn presign_put<'a>(
        &'a self,
        storage_key: &'a str,
        content_type: &'a str,
        ttl_seconds: u64,
    ) -> BoxFuture<'a, Result<String, DomainError>>;
    fn presign_get<'a>(
        &'a self,
        storage_key: &'a str,
        ttl_seconds: u64,
    ) -> BoxFuture<'a, Result<String, DomainError>>;
    fn promote_from_quarantine<'a>(
        &'a self,
        quarantine_key: &'a str,
        clinical_key: &'a str,
    ) -> BoxFuture<'a, Result<(), DomainError>>;
    fn delete_object<'a>(&'a self, storage_key: &'a str) -> BoxFuture<'a, Result<(), DomainError>>;
}

/// 4. LiveKit WebRTC SFU Adapter (DTLS-SRTP rooms, scoped <=15m JWTs, Webhook verification, Egress).
pub trait LiveKitAdapter: Send + Sync {
    fn mint_room_token(
        &self,
        room_name: &str,
        identity: &str,
        display_name: &str,
        can_publish: bool,
        ttl_seconds: u64,
    ) -> Result<String, DomainError>;

    fn verify_webhook_token(
        &self,
        authorization_header: &str,
        raw_body: &[u8],
    ) -> Result<(), DomainError>;

    fn end_room<'a>(&'a self, room_name: &'a str) -> BoxFuture<'a, Result<(), DomainError>>;
}

/// 5. Multi-Channel Notification Adapter (Email/Mailpit, SMS, Push, WhatsApp).
pub trait NotificationAdapter: Send + Sync {
    fn dispatch<'a>(
        &'a self,
        channel: &'a str,
        recipient: &'a str,
        title: &'a str,
        body: &'a str,
    ) -> BoxFuture<'a, Result<String, DomainError>>;
}

/// 6. ZATCA Fatoora (Wave 2) (Fatoora) UBL 2.1 XML Clearance & Reporting Adapter.
pub trait ZatcaAdapter: Send + Sync {
    fn report_or_clear<'a>(
        &'a self,
        invoice_id: Uuid,
        invoice_type: &'a str,
    ) -> BoxFuture<'a, Result<String, DomainError>>;
}

/// 7. Saudi NPHIES / Insurance Eligibility & Claims Adapter.
pub trait NphiesAdapter: Send + Sync {
    fn verify_eligibility<'a>(
        &'a self,
        insurer_code: &'a str,
        member_id: &'a str,
    ) -> BoxFuture<'a, Result<bool, DomainError>>;
}

/// Structured output returned by `AiClinicalAdapter::transcribe_and_draft_soap`.
#[derive(Debug, Clone)]
pub struct AiScribeDraftOutput {
    pub language_detected: String,
    pub transcript_text: String,
    pub draft_soap_json: serde_json::Value,
    pub model_version: String,
}

/// 8. AI Clinical Engine (Consented Ambient Scribe + Lab Report PDF OCR).
pub trait AiClinicalAdapter: Send + Sync {
    fn extract_lab_ocr<'a>(
        &'a self,
        attachment_id: Uuid,
        storage_key: &'a str,
    ) -> BoxFuture<'a, Result<serde_json::Value, DomainError>>;

    fn transcribe_and_draft_soap<'a>(
        &'a self,
        video_session_id: Uuid,
        language_hint: Option<&'a str>,
    ) -> BoxFuture<'a, Result<AiScribeDraftOutput, DomainError>>;
}

/// Centralized DI container injected into `clinic-api` & `clinic-worker` state.
#[derive(Clone)]
pub struct AdapterRegistry {
    pub cipher: Arc<dyn FieldCipher>,
    pub payment: Arc<dyn PaymentGatewayAdapter>,
    pub storage: Arc<dyn ObjectStorageAdapter>,
    pub malware_scanner: Arc<dyn MalwareScannerAdapter>,
    pub livekit: Arc<dyn LiveKitAdapter>,
    pub notifications: Arc<dyn NotificationAdapter>,
    pub zatca: Arc<dyn ZatcaAdapter>,
    pub nphies: Arc<dyn NphiesAdapter>,
    pub ai_clinical: Arc<dyn AiClinicalAdapter>,
}

impl AdapterRegistry {
    pub fn from_config(cfg: &AppConfig) -> Result<Self, DomainError> {
        let cipher = Arc::new(LocalDevFieldCipher::from_hex(
            &cfg.kms_local_master_key_hex,
            &cfg.hmac_blind_index_key_hex,
        )?);
        Ok(Self {
            cipher,
            payment: Arc::new(mocks::MockPaymentGatewayAdapter::new(
                &cfg.payment_primary_provider,
            )),
            storage: Arc::new(mocks::MockObjectStorageAdapter::new(
                cfg.s3_endpoint.clone(),
                cfg.s3_bucket.clone(),
            )),
            malware_scanner: Arc::new(ClamAvOrMockScannerAdapter::new(
                cfg.clamav_mode.clone(),
                cfg.clamav_host.clone(),
                cfg.clamav_port,
            )),
            livekit: Arc::new(HmacLiveKitAdapter::new(
                cfg.livekit_api_key.clone(),
                cfg.livekit_api_secret.clone(),
            )),
            notifications: Arc::new(mocks::MailpitNotificationAdapter::new(
                cfg.smtp_host.clone(),
                cfg.smtp_port,
            )),
            zatca: Arc::new(mocks::MockZatcaAdapter),
            nphies: Arc::new(mocks::MockNphiesAdapter),
            ai_clinical: Arc::new(mocks::MockAiClinicalAdapter),
        })
    }
}
