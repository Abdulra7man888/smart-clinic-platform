//! SQL Repository for User Notification Center (`SCR-009`) & Encounter Reviews (`FR-7.1`).
//! Uses UUIDv7 keyset cursor pagination (`O(log N + K)`) and zero N+1 queries.

use crate::db::map_sqlx_error;
use chrono::Utc;
use clinic_domain::engagement_compliance::engagement::{
    ListNotificationsQuery, NotificationListResponse, NotificationView, ReviewView,
    SubmitReviewRequest,
};
use clinic_domain::shared::{error::DomainError, pagination::CursorPageMeta};
use sqlx::{Postgres, Row, Transaction};
use uuid::Uuid;

const NOTIF_COLS: &str = r#"
    id, clinic_id, user_id, channel::TEXT AS channel, category::TEXT AS category,
    priority::TEXT AS priority, title, title_ar, body, body_ar,
    deep_link_path, reference_entity_type, reference_entity_id,
    delivery_status::TEXT AS delivery_status, sent_at, read_at, created_at
"#;

pub struct CreatedReviewResult {
    pub review: ReviewView,
    pub clinic_id: Uuid,
    pub patient_id: Uuid,
    pub doctor_user_id: Uuid,
    pub notification: NotificationView,
}

/// Keyset cursor listing of the authenticated user's notifications plus live unread badge count.
pub async fn list_user_notifications(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    query: &ListNotificationsQuery,
    cursor_id: Option<Uuid>,
    limit: i64,
) -> Result<NotificationListResponse, DomainError> {
    let unread_only = query.unread_only.unwrap_or(false);

    let unread_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM notifications WHERE user_id = $1 AND read_at IS NULL",
    )
    .bind(user_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let sql = format!(
        r#"
        SELECT {NOTIF_COLS} FROM notifications
        WHERE user_id = $1
          AND ($2::text IS NULL OR category = $2::notification_category)
          AND (NOT $3 OR read_at IS NULL)
          AND ($4::uuid IS NULL OR id < $4)
        ORDER BY id DESC
        LIMIT $5
        "#
    );
    let rows = sqlx::query(&sql)
        .bind(user_id)
        .bind(query.category.as_deref())
        .bind(unread_only)
        .bind(cursor_id)
        .bind(limit + 1)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    let mut data: Vec<NotificationView> = rows.into_iter().map(row_to_notification).collect();
    let meta = CursorPageMeta::from_items(&mut data, limit, |n| n.id);
    Ok(NotificationListResponse {
        unread_count,
        data,
        meta,
    })
}

/// Marks a single user notification as read and returns the updated unread badge count.
pub async fn mark_notification_read(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
    notification_id: Uuid,
) -> Result<Option<i64>, DomainError> {
    let found: Option<Uuid> = sqlx::query_scalar(
        r#"
        UPDATE notifications
        SET read_at = COALESCE(read_at, now()),
            delivery_status = 'Read'::notification_delivery_status
        WHERE id = $1 AND user_id = $2
        RETURNING id
        "#,
    )
    .bind(notification_id)
    .bind(user_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    if found.is_none() {
        return Ok(None);
    }

    let unread_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM notifications WHERE user_id = $1 AND read_at IS NULL",
    )
    .bind(user_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    Ok(Some(unread_count))
}

/// Marks all unread notifications for the authenticated user as read.
pub async fn mark_all_notifications_read(
    tx: &mut Transaction<'_, Postgres>,
    user_id: Uuid,
) -> Result<u64, DomainError> {
    let res = sqlx::query(
        r#"
        UPDATE notifications
        SET read_at = now(),
            delivery_status = 'Read'::notification_delivery_status
        WHERE user_id = $1 AND read_at IS NULL
        "#,
    )
    .bind(user_id)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    Ok(res.rows_affected())
}

/// Inserts a patient rating/review for a finalized encounter (`trg_50_reviews_refresh_doctor_rating`
/// atomically recalculates `doctors.average_rating` & `review_count`) and creates a doctor notification.
pub async fn submit_encounter_review(
    tx: &mut Transaction<'_, Postgres>,
    encounter_id: Uuid,
    req: &SubmitReviewRequest,
) -> Result<CreatedReviewResult, DomainError> {
    let enc = sqlx::query(
        r#"
        SELECT e.id, e.clinic_id, e.patient_id, e.doctor_id, e.status::TEXT AS status,
               d.user_id AS doctor_user_id,
               TRIM(COALESCE(p.first_name, '') || ' ' || COALESCE(p.last_name, '')) AS patient_name
        FROM encounters e
        JOIN doctors d ON d.id = e.doctor_id
        LEFT JOIN patients p ON p.id = e.patient_id
        WHERE e.id = $1
        "#,
    )
    .bind(encounter_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?
    .ok_or_else(|| DomainError::NotFound("Encounter not found".to_string()))?;

    let enc_status: String = enc.get("status");
    if enc_status != "Finalized" {
        return Err(DomainError::StateMachineViolation {
            public_detail: "Reviews can only be submitted after the consultation is finalized"
                .to_string(),
            internal_detail: format!("encounter {encounter_id} in {enc_status}"),
        });
    }

    let clinic_id: Uuid = enc.get("clinic_id");
    let patient_id: Uuid = enc.get("patient_id");
    let doctor_id: Uuid = enc.get("doctor_id");
    let doctor_user_id: Uuid = enc.get("doctor_user_id");
    let raw_name: String = enc.get("patient_name");

    let already_exists: bool =
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM reviews WHERE encounter_id = $1)")
            .bind(encounter_id)
            .fetch_one(&mut **tx)
            .await
            .map_err(map_sqlx_error)?;
    if already_exists {
        return Err(DomainError::IdempotencyConflict(
            "A review has already been submitted for this encounter".to_string(),
        ));
    }

    let comment = req
        .comment
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty());

    let row = sqlx::query(
        r#"
        INSERT INTO reviews (clinic_id, encounter_id, patient_id, doctor_id, rating, comment, is_anonymous, is_published)
        VALUES ($1, $2, $3, $4, $5, $6, $7, TRUE)
        RETURNING id, encounter_id, doctor_id, rating, comment, is_anonymous, is_published, created_at
        "#,
    )
    .bind(clinic_id)
    .bind(encounter_id)
    .bind(patient_id)
    .bind(doctor_id)
    .bind(req.rating)
    .bind(comment)
    .bind(req.is_anonymous)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let review_id: Uuid = row.get("id");
    let patient_display_name = if req.is_anonymous || raw_name.trim().is_empty() {
        None
    } else {
        Some(raw_name.trim().to_string())
    };
    let review = ReviewView {
        id: review_id,
        encounter_id: row.get("encounter_id"),
        doctor_id: row.get("doctor_id"),
        rating: row.get("rating"),
        comment: row.get("comment"),
        is_anonymous: row.get("is_anonymous"),
        is_published: row.get("is_published"),
        patient_display_name,
        created_at: row.get("created_at"),
    };

    // Create in-app notification for the doctor (avoid RETURNING so Patient INSERT does not trigger rls_notifications_select)
    let notif_id = Uuid::now_v7();
    let now = Utc::now();
    let title = format!("New {}-Star Patient Review", req.rating);
    let title_ar = format!("تقييم جديد من مريض ({} نجوم)", req.rating);
    let body = comment
        .map(ToString::to_string)
        .unwrap_or_else(|| "A patient submitted feedback for a completed visit.".to_string());
    let body_ar = "أضاف أحد المرضى تقييماً لزيارة مكتملة.".to_string();

    sqlx::query(
        r#"
        INSERT INTO notifications (
            id, clinic_id, user_id, channel, category, priority,
            title, title_ar, body, body_ar, deep_link_path,
            reference_entity_type, reference_entity_id, delivery_status, sent_at, created_at
        )
        VALUES (
            $1, $2, $3, 'InApp'::notification_channel, 'System'::notification_category,
            'Normal'::notification_priority,
            $4, $5, $6, $7, '/doctor/payouts',
            'Review', $8, 'Delivered'::notification_delivery_status, $9, $9
        )
        "#,
    )
    .bind(notif_id)
    .bind(clinic_id)
    .bind(doctor_user_id)
    .bind(&title)
    .bind(&title_ar)
    .bind(&body)
    .bind(&body_ar)
    .bind(review_id)
    .bind(now)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let notification = NotificationView {
        id: notif_id,
        clinic_id: Some(clinic_id),
        user_id: doctor_user_id,
        channel: "InApp".to_string(),
        category: "System".to_string(),
        priority: "Normal".to_string(),
        title,
        title_ar: Some(title_ar),
        body,
        body_ar: Some(body_ar),
        deep_link_path: Some("/doctor/payouts".to_string()),
        reference_entity_type: Some("Review".to_string()),
        reference_entity_id: Some(review_id),
        delivery_status: "Delivered".to_string(),
        sent_at: Some(now),
        read_at: None,
        created_at: now,
    };

    Ok(CreatedReviewResult {
        review,
        clinic_id,
        patient_id,
        doctor_user_id,
        notification,
    })
}

fn row_to_notification(r: sqlx::postgres::PgRow) -> NotificationView {
    NotificationView {
        id: r.get("id"),
        clinic_id: r.get("clinic_id"),
        user_id: r.get("user_id"),
        channel: r.get("channel"),
        category: r.get("category"),
        priority: r.get("priority"),
        title: r.get("title"),
        title_ar: r.get("title_ar"),
        body: r.get("body"),
        body_ar: r.get("body_ar"),
        deep_link_path: r.get("deep_link_path"),
        reference_entity_type: r.get("reference_entity_type"),
        reference_entity_id: r.get("reference_entity_id"),
        delivery_status: r.get("delivery_status"),
        sent_at: r.get("sent_at"),
        read_at: r.get("read_at"),
        created_at: r.get("created_at"),
    }
}
