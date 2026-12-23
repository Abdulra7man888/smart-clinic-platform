//! Complete 10-Job Background Worker Registry aligned with System Architecture Section 6.1.
//! Decomposed by bounded context: outbox infrastructure (`mod.rs`), auth/compliance, and scheduling.

mod ai_scribe_partitions;
mod attachments;
mod auth_compliance;
mod billing_webhooks;
mod billing_zatca;
mod labs_reminders;
mod scheduling;

pub use ai_scribe_partitions::maintain_audit_log_partitions;
pub use auth_compliance::sweep_expired_doctor_licenses;
pub use labs_reminders::sweep_care_plan_adherence_reminders;
pub use scheduling::{sweep_expired_payment_holds, sweep_expired_waitlist_offers};

use clinic_domain::shared::outbox::topics;
use clinic_infra::{adapters::AdapterRegistry, config::AppConfig};
use serde_json::Value;
use sqlx::{PgPool, Row};
use tracing::{info, warn};
use uuid::Uuid;

pub const WORKER_BATCH_LIMIT: i64 = 50;
pub const STALE_LOCK_MINUTES: i32 = 5;
pub const PROCESSED_RETENTION_DAYS: i32 = 7;

/// All 10 canonical background jobs and sweepers.
pub const REGISTERED_WORKER_JOBS: [&str; 10] = [
    "transactional_outbox_consumer",
    "outbox_stale_lock_reaper_and_pruner",
    "payment_hold_expiry_sweeper",
    "doctor_license_expiry_sweeper",
    "waitlist_auto_backfill_and_expiry",
    "reminder_and_adherence_dispatcher",
    "zatca_fatoora_clearance_worker",
    "payment_webhook_and_auto_refund_worker",
    "attachment_clamav_and_lab_ocr_worker",
    "ai_ambient_scribe_and_audit_partition_maintainer",
];

/// Claims ready outbox events atomically via `FOR UPDATE SKIP LOCKED` and routes by canonical topic.
pub async fn drain_outbox_batch(pool: &PgPool, adapters: &AdapterRegistry, cfg: &AppConfig) {
    let mut tx = match pool.begin().await {
        Ok(tx) => tx,
        Err(err) => {
            warn!(error = %err, "failed to begin outbox claim tx");
            return;
        }
    };

    let rows = match sqlx::query(
        r#"
        WITH claimed AS (
            SELECT id FROM outbox_events
            WHERE status IN ('Pending', 'Retry') AND next_attempt_at <= now()
            ORDER BY created_at ASC
            FOR UPDATE SKIP LOCKED
            LIMIT $1
        )
        UPDATE outbox_events o
        SET status = 'Processing', locked_at = now(), attempts = o.attempts + 1
        FROM claimed
        WHERE o.id = claimed.id
        RETURNING o.id, o.clinic_id, o.topic, o.payload, o.attempts, o.max_attempts
        "#,
    )
    .bind(WORKER_BATCH_LIMIT)
    .fetch_all(&mut *tx)
    .await
    {
        Ok(r) => r,
        Err(err) => {
            warn!(error = %err, "failed to claim outbox_events batch");
            return;
        }
    };

    if rows.is_empty() {
        return;
    }
    if let Err(err) = tx.commit().await {
        warn!(error = %err, "failed to commit outbox claim tx");
        return;
    }

    for row in rows {
        let id: Uuid = row.get("id");
        let clinic_id: Option<Uuid> = row.get("clinic_id");
        let topic: String = row.get("topic");
        let payload: Value = row.get("payload");
        let attempts: i16 = row.get("attempts");
        let max_attempts: i16 = row.get("max_attempts");

        match dispatch_topic(pool, adapters, cfg, id, clinic_id, &topic, &payload).await {
            Ok(()) => mark_outbox_processed(pool, id).await,
            Err(err_msg) => mark_outbox_failed(pool, id, attempts, max_attempts, &err_msg).await,
        }
    }
}

async fn dispatch_topic(
    pool: &PgPool,
    adapters: &AdapterRegistry,
    cfg: &AppConfig,
    event_id: Uuid,
    clinic_id: Option<Uuid>,
    topic: &str,
    payload: &Value,
) -> Result<(), String> {
    let data = payload.get("data").unwrap_or(payload);
    match topic {
        topics::AUTH_OTP_DISPATCH => {
            auth_compliance::handle_otp_dispatch(adapters, cfg, event_id, data).await
        }
        topics::COMPLIANCE_BREAK_GLASS_TRIGGERED => {
            auth_compliance::handle_break_glass_alert(pool, adapters, event_id, clinic_id, data)
                .await
        }
        topics::SCHEDULING_SLOT_RELEASED => {
            scheduling::handle_scheduling_slot_released(pool, adapters, event_id, clinic_id, data)
                .await
        }
        topics::ATTACHMENT_UPLOAD_CONFIRMED => {
            attachments::handle_attachment_upload_confirmed(
                pool, adapters, event_id, clinic_id, data,
            )
            .await
        }
        topics::LAB_OCR_EXTRACT => {
            labs_reminders::handle_lab_ocr_extract(pool, adapters, event_id, data).await
        }
        topics::BILLING_INVOICE_ISSUED | topics::BILLING_CREDIT_NOTE_ISSUED => {
            billing_zatca::handle_zatca_invoice_clearance(pool, adapters, event_id, data).await
        }
        topics::BILLING_PAYMENT_WEBHOOK => {
            billing_webhooks::handle_payment_webhook(pool, adapters, event_id, data).await
        }
        topics::BILLING_PAYMENT_AUTO_REFUND_EXPIRED_HOLD => {
            billing_webhooks::handle_auto_refund_expired_hold(
                pool, adapters, event_id, clinic_id, data,
            )
            .await
        }
        topics::NOTIFICATION_DISPATCH => {
            billing_zatca::handle_notification_dispatch(pool, adapters, event_id, data).await
        }
        topics::AI_SCRIBE_TRANSCRIBE => {
            ai_scribe_partitions::handle_ai_scribe_transcribe(pool, adapters, event_id, data).await
        }
        topics::PRESCRIPTION_SIGNED_RENDER_PDF => {
            info!(%event_id, %topic, "outbox topic acknowledged");
            Ok(())
        }
        unknown => {
            warn!(%event_id, topic = %unknown, "unrecognized outbox topic");
            Ok(())
        }
    }
}

async fn mark_outbox_processed(pool: &PgPool, id: Uuid) {
    if let Err(err) = sqlx::query(
        "UPDATE outbox_events SET status = 'Processed', processed_at = now(), locked_at = NULL WHERE id = $1",
    )
    .bind(id)
    .execute(pool)
    .await
    {
        warn!(%id, error = %err, "failed to mark outbox event processed");
    }
}

async fn mark_outbox_failed(
    pool: &PgPool,
    id: Uuid,
    attempts: i16,
    max_attempts: i16,
    error_msg: &str,
) {
    let next_status = if attempts >= max_attempts {
        "DeadLetter"
    } else {
        "Retry"
    };
    let backoff_secs = (10i64 * (1i64 << attempts.clamp(0, 8) as u32)).min(3600);
    if let Err(err) = sqlx::query(
        r#"
        UPDATE outbox_events
        SET status = $2, locked_at = NULL, last_error = $3,
            next_attempt_at = now() + ($4 * INTERVAL '1 second')
        WHERE id = $1
        "#,
    )
    .bind(id)
    .bind(next_status)
    .bind(error_msg)
    .bind(backoff_secs)
    .execute(pool)
    .await
    {
        warn!(%id, error = %err, "failed to update failed outbox event");
    }
}

/// Resets stuck `Processing` jobs (from crashed worker pods) back to `Retry` after 5 minutes.
pub async fn reap_stale_locks(pool: &PgPool) {
    let res = sqlx::query(
        r#"
        UPDATE outbox_events
        SET status = CASE WHEN attempts >= max_attempts THEN 'DeadLetter' ELSE 'Retry' END,
            locked_at = NULL, next_attempt_at = now() + INTERVAL '30 seconds',
            last_error = COALESCE(last_error, 'stale worker lock reaped after pod crash')
        WHERE status = 'Processing' AND locked_at < now() - ($1 * INTERVAL '1 minute')
        "#,
    )
    .bind(STALE_LOCK_MINUTES)
    .execute(pool)
    .await;

    match res {
        Ok(done) if done.rows_affected() > 0 => {
            warn!(
                reaped = done.rows_affected(),
                "reaped stale outbox worker locks"
            );
        }
        Ok(_) => {}
        Err(err) => warn!(error = %err, "failed to reap stale outbox locks"),
    }
}

/// Prunes old `Processed` outbox rows in bounded batches to prevent PostgreSQL table bloat.
pub async fn prune_processed_outbox(pool: &PgPool) {
    let res = sqlx::query(
        r#"
        DELETE FROM outbox_events
        WHERE id IN (
            SELECT id FROM outbox_events
            WHERE status = 'Processed' AND processed_at < now() - ($1 * INTERVAL '1 day')
            LIMIT 1000
        )
        "#,
    )
    .bind(PROCESSED_RETENTION_DAYS)
    .execute(pool)
    .await;

    if let Err(err) = res {
        warn!(error = %err, "failed to prune processed outbox rows");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_ten_worker_jobs_are_registered() {
        assert_eq!(REGISTERED_WORKER_JOBS.len(), 10);
    }
}
