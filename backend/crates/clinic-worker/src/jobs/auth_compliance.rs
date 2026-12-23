//! Identity, Auth OTP, Break-Glass Compliance & Doctor License Expiry Worker Handlers.

use clinic_domain::consultations_media::realtime::{event_types, WsChannel, WsEventEnvelope};
use clinic_infra::{adapters::AdapterRegistry, config::AppConfig, realtime_broker::RealtimeBroker};
use serde_json::{json, Value};
use sqlx::{PgPool, Row};
use tracing::{debug, info, warn};
use uuid::Uuid;

pub(super) async fn handle_otp_dispatch(
    adapters: &AdapterRegistry,
    cfg: &AppConfig,
    event_id: Uuid,
    data: &Value,
) -> Result<(), String> {
    let channel = data
        .get("channel")
        .and_then(Value::as_str)
        .unwrap_or("Email");
    let recipient = data
        .get("recipient")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing recipient in auth.otp.dispatch".to_string())?;
    let otp_code = data
        .get("otp_code")
        .and_then(Value::as_str)
        .ok_or_else(|| "missing otp_code in auth.otp.dispatch".to_string())?;
    let purpose = data
        .get("purpose")
        .and_then(Value::as_str)
        .unwrap_or("SignupOTP");
    let locale = data.get("locale").and_then(Value::as_str).unwrap_or("en");

    let (title, body) = if locale == "ar" {
        (
            "رمز التحقق — عيادات الشفاء الذكية",
            format!("رمز التحقق الخاص بك ({purpose}) هو: {otp_code}. صالح لمدة 10 دقائق."),
        )
    } else {
        (
            "Verification Code — Al-Shifa Smart Clinic",
            format!("Your verification code ({purpose}) is: {otp_code}. It expires in 10 minutes."),
        )
    };

    if cfg.app_env == "development" {
        debug!(%event_id, %channel, %purpose, "dispatching local dev OTP via adapter");
    }

    adapters
        .notifications
        .dispatch(channel, recipient, title, &body)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

pub(super) async fn handle_break_glass_alert(
    pool: &PgPool,
    adapters: &AdapterRegistry,
    event_id: Uuid,
    clinic_id: Option<Uuid>,
    data: &Value,
) -> Result<(), String> {
    let Some(clinic_id) = clinic_id else {
        return Ok(());
    };
    let bg_id = data
        .get("break_glass_event_id")
        .and_then(Value::as_str)
        .and_then(|s| Uuid::parse_str(s).ok());
    let expires_at = data
        .get("expires_at")
        .and_then(Value::as_str)
        .unwrap_or("30 minutes");

    let admin_rows = sqlx::query(
        r#"
        SELECT u.id, u.email::TEXT AS email
        FROM staff_members sm
        JOIN users u ON u.id = sm.user_id
        WHERE sm.clinic_id = $1 AND sm.staff_role = 'Admin'::staff_role
          AND sm.is_active = TRUE AND u.account_status = 'Active'::account_status
        "#,
    )
    .bind(clinic_id)
    .fetch_all(pool)
    .await
    .map_err(|e| format!("failed to query clinic admins for break-glass alert: {e}"))?;

    let title = "CRITICAL: Emergency Break-Glass Override Activated";
    let title_ar = "تنبيه حرج: تفعيل الوصول الطارئ للسجل الطبي";
    let body = format!(
        "A clinician activated Read-Only Break-Glass emergency EHR access (valid until {expires_at}). Mandatory post-incident review required on /admin/break-glass."
    );
    let body_ar = format!(
        "قام أحد الممارسين الصحيين بتفعيل الوصول الطارئ للقراءة فقط حتى {expires_at}. يلزم مراجعة الحادثة في لوحة الإدارة."
    );

    for row in admin_rows {
        let admin_user_id: Uuid = row.get("id");
        let email: Option<String> = row.get("email");
        let _ = sqlx::query(
            r#"
            INSERT INTO notifications (
                clinic_id, user_id, channel, category, priority,
                title, title_ar, body, body_ar, deep_link_path,
                reference_entity_type, reference_entity_id, delivery_status, sent_at
            )
            VALUES (
                $1, $2, 'InApp'::notification_channel, 'BreakGlassAlert'::notification_category,
                'Urgent'::notification_priority, $3, $4, $5, $6, '/admin/break-glass',
                'BreakGlassEvent', $7, 'Sent'::notification_delivery_status, now()
            )
            "#,
        )
        .bind(clinic_id)
        .bind(admin_user_id)
        .bind(title)
        .bind(title_ar)
        .bind(&body)
        .bind(&body_ar)
        .bind(bg_id)
        .execute(pool)
        .await;

        if let Some(admin_email) = email {
            let _ = adapters
                .notifications
                .dispatch("Email", &admin_email, title, &body)
                .await;
        }
    }

    info!(%event_id, %clinic_id, "Break-Glass compliance alerts dispatched to clinic admins");
    Ok(())
}

/// Sweeps approved doctors whose medical license expired (`license_expires_at < CURRENT_DATE`),
/// using partial index `idx_doctors_license_expiry` (`O(K)` where `K` = expired rows).
pub async fn sweep_expired_doctor_licenses(
    pool: &PgPool,
    adapters: &AdapterRegistry,
    realtime: &RealtimeBroker,
) {
    let rows = match sqlx::query(
        r#"
        UPDATE doctors d
        SET verification_status = 'Expired'::doctor_verification_status,
            is_accepting_patients = FALSE,
            is_available_now = FALSE
        FROM users u
        WHERE d.user_id = u.id
          AND d.verification_status = 'Approved'::doctor_verification_status
          AND d.license_expires_at < CURRENT_DATE
        RETURNING d.id, d.user_id, d.primary_clinic_id, d.license_number, d.license_expires_at,
                  u.email::TEXT AS doctor_email, u.full_name
        "#,
    )
    .fetch_all(pool)
    .await
    {
        Ok(r) => r,
        Err(err) => {
            warn!(error = %err, "doctor_license_expiry_sweeper query failed");
            return;
        }
    };

    for row in rows {
        let doctor_id: Uuid = row.get("id");
        let doctor_user_id: Uuid = row.get("user_id");
        let clinic_id: Uuid = row.get("primary_clinic_id");
        let license_number: String = row.get("license_number");
        let expires_at: chrono::NaiveDate = row.get("license_expires_at");
        let doctor_email: Option<String> = row.get("doctor_email");
        let full_name: String = row.get("full_name");

        let _ = sqlx::query(
            r#"
            SELECT emit_audit_log(
                $1, NULL, 'System', 'LicenseSuspended'::audit_action, 'High'::audit_severity,
                'Doctor', $2, NULL, NULL::inet, NULL::text, NULL::uuid, NULL::varchar, NULL::varchar,
                'Success', jsonb_build_object('license_number', $3, 'license_expires_at', $4::text)
            )
            "#,
        )
        .bind(clinic_id)
        .bind(doctor_id)
        .bind(&license_number)
        .bind(expires_at.to_string())
        .execute(pool)
        .await;

        let alert = WsEventEnvelope::new(
            WsChannel::ClinicComplianceAlerts { clinic_id },
            event_types::COMPLIANCE_DOCTOR_LICENSE_SUSPENDED,
            None,
            json!({
                "doctor_id": doctor_id,
                "license_number": license_number,
                "license_expires_at": expires_at.to_string(),
            }),
        );
        realtime.publish(alert).await;

        let title = "Medical License Expired — Booking Suspended";
        let title_ar = "انتهت صلاحية الترخيص الطبي — تم تعليق الحجوزات";
        let body = format!(
            "License {license_number} for Dr. {full_name} expired on {expires_at}. Please submit renewed credentials for Clinic Admin verification."
        );
        let body_ar = format!(
            "انتهت صلاحية الترخيص {license_number} للطبيب {full_name} بتاريخ {expires_at}. يرجى تقديم وثيقة الترخيص المجددة."
        );

        notify_license_expiry(
            pool,
            adapters,
            clinic_id,
            doctor_user_id,
            doctor_email.as_deref(),
            doctor_id,
            title,
            title_ar,
            &body,
            &body_ar,
            "/doctor/credentials",
        )
        .await;

        if let Ok(admins) = sqlx::query(
            r#"
            SELECT u.id, u.email::TEXT AS email
            FROM staff_members sm
            JOIN users u ON u.id = sm.user_id
            WHERE sm.clinic_id = $1 AND sm.staff_role = 'Admin'::staff_role
              AND sm.is_active = TRUE AND u.account_status = 'Active'::account_status
            "#,
        )
        .bind(clinic_id)
        .fetch_all(pool)
        .await
        {
            for admin in admins {
                let admin_id: Uuid = admin.get("id");
                let admin_email: Option<String> = admin.get("email");
                notify_license_expiry(
                    pool,
                    adapters,
                    clinic_id,
                    admin_id,
                    admin_email.as_deref(),
                    doctor_id,
                    title,
                    title_ar,
                    &body,
                    &body_ar,
                    "/admin/doctor-verification",
                )
                .await;
            }
        }
        info!(%doctor_id, %clinic_id, %license_number, "suspended expired doctor license");
    }
}

#[allow(clippy::too_many_arguments)]
async fn notify_license_expiry(
    pool: &PgPool,
    adapters: &AdapterRegistry,
    clinic_id: Uuid,
    user_id: Uuid,
    email: Option<&str>,
    doctor_id: Uuid,
    title: &str,
    title_ar: &str,
    body: &str,
    body_ar: &str,
    deep_link: &str,
) {
    let _ = sqlx::query(
        r#"
        INSERT INTO notifications (
            clinic_id, user_id, channel, category, priority,
            title, title_ar, body, body_ar, deep_link_path,
            reference_entity_type, reference_entity_id, delivery_status, sent_at
        )
        VALUES (
            $1, $2, 'InApp'::notification_channel, 'LicenseExpiry'::notification_category,
            'High'::notification_priority, $3, $4, $5, $6, $7,
            'Doctor', $8, 'Sent'::notification_delivery_status, now()
        )
        "#,
    )
    .bind(clinic_id)
    .bind(user_id)
    .bind(title)
    .bind(title_ar)
    .bind(body)
    .bind(body_ar)
    .bind(deep_link)
    .bind(doctor_id)
    .execute(pool)
    .await;

    if let Some(addr) = email {
        let _ = adapters
            .notifications
            .dispatch("Email", addr, title, body)
            .await;
    }
}
