use crate::adapters::{
    AiClinicalAdapter, AiScribeDraftOutput, BoxFuture, LiveKitAdapter, NotificationAdapter,
    NphiesAdapter, ObjectStorageAdapter, PaymentGatewayAdapter, ZatcaAdapter,
};
use clinic_domain::shared::{
    error::DomainError,
    ports::{DomainFuture, SsoExchangeAdapter, VerifiedSsoIdentity},
};
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
use sha2::{Digest, Sha256};
use tracing::{info, warn};
use uuid::Uuid;

/// Multi-channel notification adapter: real SMTP delivery (Mailpit at localhost:1025 in local dev)
/// for Email, plus structured mock dispatch for SMS / Push / WhatsApp.
pub struct MailpitNotificationAdapter {
    smtp_host: String,
    smtp_port: u16,
    from_email: String,
}

impl MailpitNotificationAdapter {
    pub fn new(smtp_host: String, smtp_port: u16) -> Self {
        Self {
            smtp_host,
            smtp_port,
            from_email: "noreply@alshifa-clinic.local".to_string(),
        }
    }
}

impl NotificationAdapter for MailpitNotificationAdapter {
    fn dispatch<'a>(
        &'a self,
        channel: &'a str,
        recipient: &'a str,
        title: &'a str,
        body: &'a str,
    ) -> BoxFuture<'a, Result<String, DomainError>> {
        Box::pin(async move {
            let msg_id = Uuid::now_v7().to_string();
            if channel.eq_ignore_ascii_case("Email") && recipient.contains('@') {
                let email_res =
                    Message::builder()
                        .from(self.from_email.parse().map_err(|e| {
                            DomainError::Internal(format!("invalid smtp from: {e}"))
                        })?)
                        .to(recipient.parse().map_err(|e| {
                            DomainError::Validation(format!("invalid recipient email: {e}"))
                        })?)
                        .subject(title)
                        .body(body.to_string());

                match email_res {
                    Ok(email) => {
                        let mailer = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(
                            &self.smtp_host,
                        )
                        .port(self.smtp_port)
                        .build();

                        match mailer.send(email).await {
                            Ok(_) => {
                                info!(%msg_id, channel = "Email", "email dispatched via SMTP");
                                return Ok(msg_id);
                            }
                            Err(err) => {
                                warn!(
                                    %msg_id,
                                    smtp_host = %self.smtp_host,
                                    smtp_port = self.smtp_port,
                                    error = %err,
                                    "SMTP transport unavailable; logged notification in local dev mode"
                                );
                                return Ok(msg_id);
                            }
                        }
                    }
                    Err(err) => {
                        return Err(DomainError::Internal(format!(
                            "failed to construct email message: {err}"
                        )));
                    }
                }
            }

            info!(%msg_id, %channel, "mock notification dispatched");
            Ok(msg_id)
        })
    }
}

/// Deterministic local/test SSO PKCE adapter (`SSO_ADAPTER_MODE=mock`).
/// Accepts `authorization_code` formatted as `dev:<email>` (or `dev:<email>:<Full Name>`)
/// with non-empty `code_verifier`, so OIDC flows can be exercised cleanly without live IdPs.
pub struct MockSsoExchangeAdapter {
    mode: String,
}

impl MockSsoExchangeAdapter {
    pub fn new(mode: String) -> Self {
        Self { mode }
    }
}

impl SsoExchangeAdapter for MockSsoExchangeAdapter {
    fn exchange_pkce<'a>(
        &'a self,
        provider: &'a str,
        authorization_code: &'a str,
        code_verifier: &'a str,
        _redirect_uri: &'a str,
    ) -> DomainFuture<'a, Result<VerifiedSsoIdentity, DomainError>> {
        Box::pin(async move {
            if !matches!(provider, "Apple" | "Google" | "Microsoft" | "ClinicSSO") {
                return Err(DomainError::validation_field(
                    "provider",
                    "INVALID_SSO_PROVIDER",
                    "Unsupported SSO provider",
                ));
            }
            if code_verifier.trim().len() < 16 {
                return Err(DomainError::Unauthorized(
                    "Invalid PKCE code_verifier".to_string(),
                ));
            }
            if self.mode != "mock" {
                return Err(DomainError::Unauthorized(
                    "Live OIDC provider configuration is not enabled in this environment"
                        .to_string(),
                ));
            }
            let Some(rest) = authorization_code.strip_prefix("dev:") else {
                return Err(DomainError::Unauthorized(
                    "Invalid SSO authorization code".to_string(),
                ));
            };
            let mut parts = rest.splitn(2, ':');
            let email = parts.next().unwrap_or_default().trim().to_ascii_lowercase();
            if !email.contains('@') {
                return Err(DomainError::Unauthorized(
                    "Invalid SSO identity email".to_string(),
                ));
            }
            let full_name = parts
                .next()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| {
                    email
                        .split('@')
                        .next()
                        .unwrap_or("SSO User")
                        .replace('.', " ")
                });

            Ok(VerifiedSsoIdentity {
                provider: provider.to_string(),
                subject_id: format!("mock-{provider}-{email}"),
                email: Some(email),
                full_name,
            })
        })
    }
}

pub struct MockPaymentGatewayAdapter {
    provider: &'static str,
}

impl MockPaymentGatewayAdapter {
    pub fn new(primary: &str) -> Self {
        let provider = match primary {
            "hyperpay" => "hyperpay",
            "stripe" => "stripe",
            _ => "moyasar",
        };
        Self { provider }
    }
}

impl PaymentGatewayAdapter for MockPaymentGatewayAdapter {
    fn provider_name(&self) -> &'static str {
        self.provider
    }

    fn capture_or_hold<'a>(
        &'a self,
        idempotency_key: &'a str,
        _amount_minor_units: i64,
        _currency: &'a str,
        source_token: &'a str,
    ) -> BoxFuture<'a, Result<String, DomainError>> {
        Box::pin(async move {
            if source_token.eq_ignore_ascii_case("tok_fail") {
                return Err(DomainError::StateMachineViolation {
                    public_detail: "Payment declined by card issuer".to_string(),
                    internal_detail: "mock payment decline token".to_string(),
                });
            }
            let hash = hex::encode(&Sha256::digest(idempotency_key.as_bytes())[..12]);
            Ok(format!("mock_tx_{}_{}", self.provider, hash))
        })
    }

    fn refund<'a>(
        &'a self,
        idempotency_key: &'a str,
        _gateway_tx_id: &'a str,
        _amount_minor_units: i64,
    ) -> BoxFuture<'a, Result<String, DomainError>> {
        Box::pin(async move {
            let hash = hex::encode(&Sha256::digest(idempotency_key.as_bytes())[..12]);
            Ok(format!("mock_ref_{hash}"))
        })
    }
}

pub struct MockObjectStorageAdapter {
    endpoint: String,
    bucket: String,
}

impl MockObjectStorageAdapter {
    pub fn new(endpoint: String, bucket: String) -> Self {
        Self {
            endpoint: endpoint.trim_end_matches('/').to_string(),
            bucket,
        }
    }
}

impl ObjectStorageAdapter for MockObjectStorageAdapter {
    fn presign_put<'a>(
        &'a self,
        storage_key: &'a str,
        _content_type: &'a str,
        ttl_seconds: u64,
    ) -> BoxFuture<'a, Result<String, DomainError>> {
        Box::pin(async move {
            Ok(format!(
                "{}/{}/{}?X-Amz-Expires={ttl_seconds}&sig=mock",
                self.endpoint, self.bucket, storage_key
            ))
        })
    }

    fn presign_get<'a>(
        &'a self,
        storage_key: &'a str,
        ttl_seconds: u64,
    ) -> BoxFuture<'a, Result<String, DomainError>> {
        Box::pin(async move {
            Ok(format!(
                "{}/{}/{}?X-Amz-Expires={ttl_seconds}&sig=mock",
                self.endpoint, self.bucket, storage_key
            ))
        })
    }

    fn promote_from_quarantine<'a>(
        &'a self,
        quarantine_key: &'a str,
        clinical_key: &'a str,
    ) -> BoxFuture<'a, Result<(), DomainError>> {
        Box::pin(async move {
            info!(%quarantine_key, %clinical_key, "promoted clean object from quarantine/ to clinical/");
            Ok(())
        })
    }

    fn delete_object<'a>(&'a self, storage_key: &'a str) -> BoxFuture<'a, Result<(), DomainError>> {
        Box::pin(async move {
            info!(%storage_key, "deleted quarantined object from storage");
            Ok(())
        })
    }
}

pub struct MockLiveKitAdapter;

impl LiveKitAdapter for MockLiveKitAdapter {
    fn mint_room_token(
        &self,
        room_name: &str,
        identity: &str,
        _display_name: &str,
        _can_publish: bool,
        _ttl_seconds: u64,
    ) -> Result<String, DomainError> {
        Ok(format!("mock_lk_jwt_{room_name}_{identity}"))
    }

    fn verify_webhook_token(
        &self,
        authorization_header: &str,
        _raw_body: &[u8],
    ) -> Result<(), DomainError> {
        if authorization_header.trim().is_empty() {
            return Err(DomainError::Unauthorized(
                "Missing LiveKit webhook authorization".to_string(),
            ));
        }
        Ok(())
    }

    fn end_room<'a>(&'a self, _room_name: &'a str) -> BoxFuture<'a, Result<(), DomainError>> {
        Box::pin(async move { Ok(()) })
    }
}

pub struct MockZatcaAdapter;

impl ZatcaAdapter for MockZatcaAdapter {
    fn report_or_clear<'a>(
        &'a self,
        invoice_id: Uuid,
        _invoice_type: &'a str,
    ) -> BoxFuture<'a, Result<String, DomainError>> {
        Box::pin(async move { Ok(format!("mock_zatca_{invoice_id}")) })
    }
}

pub struct MockNphiesAdapter;

impl NphiesAdapter for MockNphiesAdapter {
    fn verify_eligibility<'a>(
        &'a self,
        _insurer_code: &'a str,
        _member_id: &'a str,
    ) -> BoxFuture<'a, Result<bool, DomainError>> {
        Box::pin(async move { Ok(true) })
    }
}

pub struct MockAiClinicalAdapter;

impl AiClinicalAdapter for MockAiClinicalAdapter {
    fn extract_lab_ocr<'a>(
        &'a self,
        attachment_id: Uuid,
        storage_key: &'a str,
    ) -> BoxFuture<'a, Result<serde_json::Value, DomainError>> {
        Box::pin(async move {
            Ok(serde_json::json!({
                "source_attachment_id": attachment_id,
                "storage_key": storage_key,
                "model": "mock-lab-ocr-v1",
                "items": [
                    {
                        "biomarker_code": "2089-1",
                        "biomarker_name": "LDL Cholesterol",
                        "value_numeric": 138.0,
                        "unit": "mg/dL",
                        "reference_range_low": 0.0,
                        "reference_range_high": 100.0,
                        "reference_range_text": "Below 100 mg/dL",
                        "abnormal_flag": "High",
                        "ocr_confidence": 0.96
                    },
                    {
                        "biomarker_code": "4548-4",
                        "biomarker_name": "Hemoglobin A1c",
                        "value_numeric": 5.4,
                        "unit": "%",
                        "reference_range_low": 4.0,
                        "reference_range_high": 5.6,
                        "reference_range_text": "4.0 - 5.6 %",
                        "abnormal_flag": "Normal",
                        "ocr_confidence": 0.98
                    }
                ]
            }))
        })
    }

    fn transcribe_and_draft_soap<'a>(
        &'a self,
        video_session_id: Uuid,
        language_hint: Option<&'a str>,
    ) -> BoxFuture<'a, Result<AiScribeDraftOutput, DomainError>> {
        Box::pin(async move {
            let lang = language_hint.unwrap_or("en").to_string();
            Ok(AiScribeDraftOutput {
                language_detected: lang,
                transcript_text: format!(
                    "Clinician and patient reviewed chief complaint, vital signs, medication adherence, and follow-up plan for session {video_session_id}."
                ),
                draft_soap_json: serde_json::json!({
                    "subjective": "Patient reports intermittent symptoms over the past 3 days; denies acute red flags.",
                    "objective": "Alert and oriented via live video consultation; home vitals reviewed within expected range.",
                    "assessment": "Stable clinical presentation; differential reviewed with patient.",
                    "plan": "Continue prescribed regimen, complete ordered follow-up labs, and return if symptoms worsen."
                }),
                model_version: "mock-ambient-scribe-v1".to_string(),
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn mock_payment_gateway_avoids_prefix_collisions_while_staying_deterministic() {
        let gw = MockPaymentGatewayAdapter::new("moyasar");
        let k1 = "wr-pay-01a29e59-9632-7166-b53e-111111111111";
        let k2 = "wr-pay-01a29e59-9632-7166-b53e-222222222222";
        let tx1 = gw
            .capture_or_hold(k1, 10_000, "SAR", "tok_ok")
            .await
            .unwrap();
        let tx1_retry = gw
            .capture_or_hold(k1, 10_000, "SAR", "tok_ok")
            .await
            .unwrap();
        let tx2 = gw
            .capture_or_hold(k2, 10_000, "SAR", "tok_ok")
            .await
            .unwrap();
        assert_eq!(tx1, tx1_retry);
        assert_ne!(tx1, tx2);
    }
}
