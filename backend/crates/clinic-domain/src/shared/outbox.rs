use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Canonical PostgreSQL `outbox_events` topics (AD-10: LISTEN/NOTIFY + SKIP LOCKED).
pub mod topics {
    pub const AUTH_OTP_DISPATCH: &str = "auth.otp.dispatch";
    pub const SCHEDULING_SLOT_RELEASED: &str = "scheduling.slot.released";
    pub const PRESCRIPTION_SIGNED_RENDER_PDF: &str = "prescription.signed.render_pdf";
    pub const BILLING_INVOICE_ISSUED: &str = "billing.invoice.issued";
    pub const BILLING_PAYMENT_WEBHOOK: &str = "billing.payment.webhook";
    pub const BILLING_PAYMENT_AUTO_REFUND_EXPIRED_HOLD: &str =
        "billing.payment.auto_refund_expired_hold";
    pub const ATTACHMENT_UPLOAD_CONFIRMED: &str = "attachment.upload.confirmed";
    pub const AI_SCRIBE_TRANSCRIBE: &str = "ai.scribe.transcribe";
    pub const COMPLIANCE_BREAK_GLASS_TRIGGERED: &str = "compliance.break_glass.triggered";
    pub const NOTIFICATION_DISPATCH: &str = "notification.dispatch";
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NewOutboxEvent {
    pub clinic_id: Option<Uuid>,
    pub topic: String,
    pub payload: serde_json::Value,
    pub idempotency_key: Option<String>,
}
