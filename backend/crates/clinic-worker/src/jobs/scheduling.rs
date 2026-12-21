//! Scheduling Background Worker Jobs:
//! - `payment_hold_expiry_sweeper` (1-min interval, canonical `appointments -> invoices` lock order)
//! - `waitlist_auto_backfill_and_expiry` (`scheduling.slot.released` consumer + offer expiry cascade)

use super::WORKER_BATCH_LIMIT;
use chrono::{DateTime, Utc};
use clinic_domain::shared::{
    outbox::{topics, OutboxPayloadEnvelope},
    ports::CacheStore,
};
use clinic_infra::{adapters::AdapterRegistry, repos::slot_cache};
use serde_json::{json, Value};
use sqlx::{PgPool, Row};
use tracing::{info, warn};
use uuid::Uuid;

/// 1-minute sweeper (`payment_hold_expiry_sweeper`):
/// Cancels expired `PendingPayment` holds (`FOR UPDATE SKIP LOCKED` via partial index
/// `idx_appointments_pending_payment_timeout`), voids unpaid invoices in canonical lock order
/// (`appointments -> invoices`), queues `scheduling.slot.released`, and invalidates doctor caches.
pub async fn sweep_expired_payment_holds(pool: &PgPool, cache: &dyn CacheStore) {
    let mut tx = match pool.begin().await {
        Ok(tx) => tx,
        Err(err) => {
            warn!(error = %err, "payment_hold_expiry_sweeper failed to begin tx");
            return;
        }
    };

    let expired_rows = match sqlx::query(
        r#"
        SELECT id, clinic_id, branch_id, doctor_id,
               visit_type::TEXT AS visit_type, scheduled_start_at, scheduled_end_at
        FROM appointments
        WHERE status = 'PendingPayment'::appointment_status
          AND payment_hold_expires_at <= now()
        ORDER BY payment_hold_expires_at ASC
        FOR UPDATE SKIP LOCKED
        LIMIT $1
        "#,
    )
    .bind(WORKER_BATCH_LIMIT)
    .fetch_all(&mut *tx)
    .await
    {
        Ok(rows) => rows,
        Err(err) => {
            warn!(error = %err, "payment_hold_expiry_sweeper query failed");
            return;
        }
    };

    if expired_rows.is_empty() {
        let _ = tx.rollback().await;
        return;
    }

    let mut affected_doctors: Vec<Uuid> = Vec::with_capacity(expired_rows.len());
    let now = Utc::now();

    for row in expired_rows {
        let appt_id: Uuid = row.get("id");
        let clinic_id: Uuid = row.get("clinic_id");
        let branch_id: Uuid = row.get("branch_id");
        let doctor_id: Uuid = row.get("doctor_id");
        let visit_type: String = row.get("visit_type");
        let start_at: DateTime<Utc> = row.get("scheduled_start_at");
        let end_at: DateTime<Utc> = row.get("scheduled_end_at");

        if let Err(err) = sqlx::query(
            r#"
            UPDATE appointments
            SET status = 'Cancelled'::appointment_status, cancelled_at = now(),
                cancellation_reason = 'Payment hold expired', payment_hold_expires_at = NULL
            WHERE id = $1
            "#,
        )
        .bind(appt_id)
        .execute(&mut *tx)
        .await
        {
            warn!(%appt_id, error = %err, "failed to cancel expired payment hold appointment");
            continue;
        }

        let _ = sqlx::query(
            r#"
            UPDATE invoices
            SET status = 'Voided'::invoice_status, voided_at = now(), void_reason = 'Payment hold expired'
            WHERE id IN (
                SELECT id FROM invoices
                WHERE appointment_id = $1
                  AND status IN ('Draft'::invoice_status, 'Issued'::invoice_status)
                  AND amount_paid = 0
                FOR UPDATE
            )
            "#,
        )
        .bind(appt_id)
        .execute(&mut *tx)
        .await;

        if start_at > now {
            enqueue_worker_slot_released(
                &mut tx,
                clinic_id,
                branch_id,
                doctor_id,
                &visit_type,
                start_at,
                Some(end_at),
                Some(appt_id),
                "payment_hold_expired",
                &format!("slot-released:hold-expired:{appt_id}"),
            )
            .await;
        }
        affected_doctors.push(doctor_id);
    }

    if let Err(err) = tx.commit().await {
        warn!(error = %err, "payment_hold_expiry_sweeper failed to commit tx");
        return;
    }

    let swept_count = affected_doctors.len();
    affected_doctors.sort_unstable();
    affected_doctors.dedup();
    for doc_id in affected_doctors {
        slot_cache::invalidate_doctor_slots_cache(cache, doc_id).await;
    }
    info!(
        swept = swept_count,
        "swept expired payment hold appointments"
    );
}

/// Outbox consumer for `scheduling.slot.released` (`waitlist_auto_backfill_and_expiry`):
/// Uses partial B-Tree index `idx_waitlist_active_match` + `FOR UPDATE SKIP LOCKED` (`O(log W)`).
pub(super) async fn handle_scheduling_slot_released(
    pool: &PgPool,
    adapters: &AdapterRegistry,
    event_id: Uuid,
    clinic_id: Option<Uuid>,
    data: &Value,
) -> Result<(), String> {
    let Some(doctor_id) = data
        .get("doctor_id")
        .and_then(Value::as_str)
        .and_then(|s| Uuid::parse_str(s).ok())
    else {
        return Ok(());
    };
    let Some(branch_id) = data
        .get("branch_id")
        .and_then(Value::as_str)
        .and_then(|s| Uuid::parse_str(s).ok())
    else {
        return Ok(());
    };
    let Some(released_start_at) = data
        .get("released_start_at")
        .and_then(Value::as_str)
        .and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|dt| dt.with_timezone(&Utc))
    else {
        return Ok(());
    };
    let visit_type = data
        .get("visit_type")
        .and_then(Value::as_str)
        .unwrap_or("Video");

    if released_start_at <= Utc::now() {
        return Ok(());
    }
    let released_date = released_start_at.date_naive();

    let mut tx = pool
        .begin()
        .await
        .map_err(|e| format!("failed to begin waitlist backfill tx: {e}"))?;

    let candidate = sqlx::query(
        r#"
        WITH next_entry AS (
            SELECT id FROM waitlist_entries
            WHERE doctor_id = $1 AND branch_id = $2
              AND status = 'Active'::waitlist_status
              AND preferred_visit_type = $3::visit_type
              AND preferred_date_from <= $4 AND preferred_date_to >= $4
            ORDER BY priority DESC, created_at ASC
            FOR UPDATE SKIP LOCKED
            LIMIT 1
        )
        UPDATE waitlist_entries w
        SET status = 'Notified'::waitlist_status, notified_at = now(),
            offer_expires_at = now() + INTERVAL '30 minutes', offered_slot_start_at = $5
        FROM next_entry
        WHERE w.id = next_entry.id
        RETURNING w.id, w.clinic_id, w.patient_id, w.offer_expires_at
        "#,
    )
    .bind(doctor_id)
    .bind(branch_id)
    .bind(visit_type)
    .bind(released_date)
    .bind(released_start_at)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| format!("waitlist backfill match failed: {e}"))?;

    let Some(wl_row) = candidate else {
        let _ = tx.rollback().await;
        return Ok(());
    };

    let wl_id: Uuid = wl_row.get("id");
    let wl_clinic_id: Uuid = clinic_id.unwrap_or_else(|| wl_row.get("clinic_id"));
    let patient_id: Uuid = wl_row.get("patient_id");
    let offer_expires_at: DateTime<Utc> = wl_row.get("offer_expires_at");

    let patient_contact = sqlx::query(
        r#"
        SELECT p.user_id, COALESCE(u.email::TEXT, p.contact_email::TEXT) AS email
        FROM patients p LEFT JOIN users u ON u.id = p.user_id
        WHERE p.id = $1
        "#,
    )
    .bind(patient_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| format!("failed to load waitlisted patient contact: {e}"))?;

    let title = "Waitlist Slot Available — Claim Within 30 Minutes";
    let title_ar = "توفر موعد في قائمة الانتظار — قم بالتأكيد خلال 30 دقيقة";
    let body = format!(
        "A slot opened on {} UTC. Accept your waitlist offer before {} UTC to confirm.",
        released_start_at.to_rfc3339(),
        offer_expires_at.to_rfc3339()
    );
    let body_ar = format!(
        "توفر موعد جديد بتاريخ {} UTC. يرجى تأكيد العرض قبل {} UTC.",
        released_start_at.to_rfc3339(),
        offer_expires_at.to_rfc3339()
    );

    let mut email_to_send: Option<String> = None;
    if let Some(pc) = patient_contact {
        let user_id: Option<Uuid> = pc.get("user_id");
        email_to_send = pc.get("email");
        if let Some(uid) = user_id {
            let _ = sqlx::query(
                r#"
                INSERT INTO notifications (
                    clinic_id, user_id, channel, category, priority,
                    title, title_ar, body, body_ar, deep_link_path,
                    reference_entity_type, reference_entity_id, delivery_status, sent_at
                )
                VALUES (
                    $1, $2, 'InApp'::notification_channel, 'WaitlistOffer'::notification_category,
                    'High'::notification_priority, $3, $4, $5, $6, '/patient/appointments',
                    'WaitlistEntry', $7, 'Sent'::notification_delivery_status, now()
                )
                "#,
            )
            .bind(wl_clinic_id)
            .bind(uid)
            .bind(title)
            .bind(title_ar)
            .bind(&body)
            .bind(&body_ar)
            .bind(wl_id)
            .execute(&mut *tx)
            .await;
        }
    }

    tx.commit()
        .await
        .map_err(|e| format!("failed to commit waitlist backfill tx: {e}"))?;

    if let Some(addr) = email_to_send {
        let _ = adapters
            .notifications
            .dispatch("Email", &addr, title, &body)
            .await;
    }
    info!(%event_id, %wl_id, %doctor_id, "auto-offered released slot to next waitlisted patient");
    Ok(())
}

/// 1-minute sweeper expiring unclaimed `Notified` waitlist offers and cascading to next patient.
pub async fn sweep_expired_waitlist_offers(pool: &PgPool) {
    let mut tx = match pool.begin().await {
        Ok(tx) => tx,
        Err(err) => {
            warn!(error = %err, "waitlist_offer_expiry sweeper failed to begin tx");
            return;
        }
    };

    let rows = match sqlx::query(
        r#"
        WITH expired AS (
            SELECT id FROM waitlist_entries
            WHERE status = 'Notified'::waitlist_status AND offer_expires_at <= now()
            ORDER BY offer_expires_at ASC
            FOR UPDATE SKIP LOCKED
            LIMIT $1
        )
        UPDATE waitlist_entries w
        SET status = 'Expired'::waitlist_status
        FROM expired
        WHERE w.id = expired.id
        RETURNING w.id, w.clinic_id, w.branch_id, w.doctor_id,
                  w.preferred_visit_type::TEXT AS visit_type, w.offered_slot_start_at
        "#,
    )
    .bind(WORKER_BATCH_LIMIT)
    .fetch_all(&mut *tx)
    .await
    {
        Ok(r) => r,
        Err(err) => {
            warn!(error = %err, "waitlist_offer_expiry query failed");
            return;
        }
    };

    if rows.is_empty() {
        let _ = tx.rollback().await;
        return;
    }

    let now = Utc::now();
    let count = rows.len();
    for row in rows {
        let wl_id: Uuid = row.get("id");
        let clinic_id: Uuid = row.get("clinic_id");
        let branch_id: Uuid = row.get("branch_id");
        let doctor_id: Uuid = row.get("doctor_id");
        let visit_type: String = row.get("visit_type");
        let offered_start: Option<DateTime<Utc>> = row.get("offered_slot_start_at");

        if let Some(start_at) = offered_start.filter(|s| *s > now) {
            enqueue_worker_slot_released(
                &mut tx,
                clinic_id,
                branch_id,
                doctor_id,
                &visit_type,
                start_at,
                None,
                None,
                "waitlist_offer_expired",
                &format!("slot-released:offer-expired:{wl_id}"),
            )
            .await;
        }
    }

    if let Err(err) = tx.commit().await {
        warn!(error = %err, "waitlist_offer_expiry failed to commit tx");
        return;
    }
    info!(
        expired = count,
        "expired unclaimed waitlist offers and queued cascade backfill"
    );
}

#[allow(clippy::too_many_arguments)]
async fn enqueue_worker_slot_released(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    clinic_id: Uuid,
    branch_id: Uuid,
    doctor_id: Uuid,
    visit_type: &str,
    start_at: DateTime<Utc>,
    end_at: Option<DateTime<Utc>>,
    appointment_id: Option<Uuid>,
    reason: &str,
    idempotency_key: &str,
) {
    let payload = serde_json::to_value(OutboxPayloadEnvelope::v1(
        None,
        json!({
            "clinic_id": clinic_id,
            "branch_id": branch_id,
            "doctor_id": doctor_id,
            "visit_type": visit_type,
            "released_start_at": start_at.to_rfc3339(),
            "released_end_at": end_at.map(|e| e.to_rfc3339()),
            "appointment_id": appointment_id,
            "reason": reason,
        }),
    ))
    .unwrap_or_else(|_| json!({}));

    let _ = sqlx::query(
        r#"
        INSERT INTO outbox_events (clinic_id, topic, payload, idempotency_key)
        VALUES ($1, $2, $3, $4)
        ON CONFLICT (idempotency_key) DO NOTHING
        "#,
    )
    .bind(clinic_id)
    .bind(topics::SCHEDULING_SLOT_RELEASED)
    .bind(payload)
    .bind(idempotency_key)
    .execute(&mut **tx)
    .await;
}
