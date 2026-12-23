mod common;

use axum::http::{Method, StatusCode};
use chrono::{Duration, Utc};
use common::{unique_suffix, TestHarness, TEST_PASSWORD};
use serde_json::json;
use uuid::Uuid;

/// End-to-end PG16 (`NOBYPASSRLS`) integration test covering the final 7 endpoints (M4-S4):
/// Admin Analytics KPIs, Immutable AuditLog Explorer & Export, Break-Glass Forensics Detail,
/// and Admin GDPR/PDPL Privacy Processing (including live `patient_anonymize_pii(...)`).
#[tokio::test]
async fn m4_s4_admin_kpis_audit_logs_break_glass_forensics_and_anonymization_e2e() {
    let Some(h) = TestHarness::connect_if_configured().await else {
        eprintln!("Skipping PG16 integration test (TEST_DATABASE_URL not set)");
        return;
    };

    let fix = h.create_clinic_fixture("m4s4").await;
    let suffix = unique_suffix();
    let clinic_hdr = fix.clinic_id.to_string();
    let today = Utc::now().date_naive();

    let admin_tok = h.login(&fix.admin_email, TEST_PASSWORD).await["access_token"]
        .as_str()
        .unwrap()
        .to_string();
    let dr_tok = h.login(&fix.doctor_email, TEST_PASSWORD).await["access_token"]
        .as_str()
        .unwrap()
        .to_string();

    // Register a patient + establish clinic care relationship (appointment + paid invoice)
    let pat_auth = h
        .register_and_verify_patient(
            Some(&format!("m4s4.pat.{suffix}@test.local")),
            None,
            "Tariq Al-Otaibi",
        )
        .await;
    let pat_tok = pat_auth["access_token"].as_str().unwrap().to_string();
    let patient_id = Uuid::parse_str(pat_auth["user"]["patient_id"].as_str().unwrap()).unwrap();
    h.sign_all_pending_consents(&pat_tok, patient_id).await;

    let start_at = Utc::now() - Duration::hours(3);
    let end_at = start_at + Duration::hours(1);
    let buf_at = end_at + Duration::minutes(5);
    let appt_id: Uuid = sqlx::query_scalar(
        "INSERT INTO appointments (
            clinic_id, branch_id, department_id, doctor_id, patient_id,
            booked_by_user_id, appointment_number, visit_type, status,
            scheduled_start_at, scheduled_end_at, buffer_end_at, occupied_range
         )
         VALUES ($1, $2, $3, $4, $5, $6, $7, 'Video'::visit_type, 'Completed'::appointment_status,
                 $8, $9, $10, tstzrange($8, $10, '[)'))
         RETURNING id",
    )
    .bind(fix.clinic_id)
    .bind(fix.branch_id)
    .bind(fix.department_id)
    .bind(fix.doctor_id)
    .bind(patient_id)
    .bind(fix.admin_user_id)
    .bind(format!("APT-{suffix}"))
    .bind(start_at)
    .bind(end_at)
    .bind(buf_at)
    .fetch_one(&h.owner_pool)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO invoices (
            clinic_id, branch_id, patient_id, appointment_id, invoice_type,
            invoice_number, idempotency_key, status, currency,
            subtotal_amount, discount_amount, taxable_amount, vat_rate_applied,
            vat_amount, total_amount, insurance_covered_amount, patient_responsibility_amount,
            amount_paid, issued_at, paid_at
         )
         VALUES (
            $1, $2, $3, $4, 'SimplifiedTaxInvoice'::invoice_type,
            $5, $6, 'Paid'::invoice_status, 'SAR',
            300.00, 0.00, 300.00, 0.00,
            0.00, 300.00, 0.00, 300.00,
            300.00, now(), now()
         )",
    )
    .bind(fix.clinic_id)
    .bind(fix.branch_id)
    .bind(patient_id)
    .bind(appt_id)
    .bind(format!("INV-{suffix}"))
    .bind(format!("idem-inv-{suffix}"))
    .execute(&h.owner_pool)
    .await
    .unwrap();

    // Trigger a Break-Glass override as doctor -> creates 1:1 Critical AuditLog + PendingReview event
    let bg_create = h
        .request(
            Method::POST,
            "/api/v1/compliance/break-glass",
            Some(&dr_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({
                "patient_id": patient_id,
                "clinical_justification": "Emergency chest pain triage review required immediately"
            })),
        )
        .await;
    assert_eq!(
        bg_create.status,
        StatusCode::CREATED,
        "{:?}",
        bg_create.body
    );
    let bg_id = bg_create.body["id"].as_str().unwrap().to_string();

    // 1. Admin Analytics KPIs
    let from_s = (today - Duration::days(7)).to_string();
    let to_s = (today + Duration::days(1)).to_string();
    let kpis = h
        .request(
            Method::GET,
            &format!("/api/v1/admin/analytics/kpis?date_from={from_s}&date_to={to_s}"),
            Some(&admin_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(kpis.status, StatusCode::OK, "{:?}", kpis.body);
    assert_eq!(kpis.body["completed_visits"].as_i64(), Some(1));
    assert_eq!(kpis.body["total_revenue"].as_f64(), Some(300.0));
    assert_eq!(kpis.body["active_branches_count"].as_i64(), Some(1));
    assert_eq!(kpis.body["pending_break_glass_reviews"].as_i64(), Some(1));

    // Non-admin blocked (403)
    let dr_kpi = h
        .request(
            Method::GET,
            &format!("/api/v1/admin/analytics/kpis?date_from={from_s}&date_to={to_s}"),
            Some(&dr_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(dr_kpi.status, StatusCode::FORBIDDEN);

    // 2. AuditLog Search & Export
    let audit_search = h
        .request(
            Method::GET,
            "/api/v1/admin/audit-logs?action=BreakGlassOverride&severity=Critical",
            Some(&admin_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(
        audit_search.status,
        StatusCode::OK,
        "{:?}",
        audit_search.body
    );
    assert!(!audit_search.body["data"].as_array().unwrap().is_empty());

    // Verify hybrid keyset cursor pagination on GET /admin/audit-logs
    let audit_cursor = h
        .request(
            Method::GET,
            "/api/v1/admin/audit-logs?limit=1",
            Some(&admin_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(
        audit_cursor.status,
        StatusCode::OK,
        "{:?}",
        audit_cursor.body
    );
    assert_eq!(audit_cursor.body["meta"]["limit"].as_i64(), Some(1));

    let from_ts = (Utc::now() - Duration::hours(24)).to_rfc3339();
    let to_ts = (Utc::now() + Duration::hours(1)).to_rfc3339();
    let audit_export = h
        .request(
            Method::GET,
            &format!(
                "/api/v1/admin/audit-logs/export?from={}&to={}&format=csv",
                urlencoding(&from_ts),
                urlencoding(&to_ts)
            ),
            Some(&admin_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(
        audit_export.status,
        StatusCode::OK,
        "{:?}",
        audit_export.body
    );
    assert_eq!(audit_export.body["content_type"].as_str(), Some("text/csv"));

    // 3. Break-Glass List & Forensics Detail
    let bg_list = h
        .request(
            Method::GET,
            "/api/v1/admin/break-glass-events?review_status=PendingReview",
            Some(&admin_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(bg_list.status, StatusCode::OK, "{:?}", bg_list.body);
    assert!(bg_list.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .any(|e| e["id"] == bg_id));

    let bg_detail = h
        .request(
            Method::GET,
            &format!("/api/v1/admin/break-glass-events/{bg_id}"),
            Some(&admin_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(bg_detail.status, StatusCode::OK, "{:?}", bg_detail.body);
    assert_eq!(bg_detail.body["event"]["id"].as_str(), Some(bg_id.as_str()));
    assert_eq!(
        bg_detail.body["trigger_audit_log"]["action"].as_str(),
        Some("BreakGlassOverride")
    );
    assert!(bg_detail.body["session_phi_reads"].is_array());

    // 4. Admin Privacy Requests Queue & Processing (`DataExport` -> Completed, `RightToErasure` -> `patient_anonymize_pii`)
    let exp_req = h
        .request(
            Method::POST,
            "/api/v1/privacy/requests",
            Some(&pat_tok),
            &[],
            Some(json!({ "request_type": "DataExport" })),
        )
        .await;
    assert_eq!(exp_req.status, StatusCode::CREATED);
    let exp_req_id = exp_req.body["id"].as_str().unwrap().to_string();

    let era_req = h
        .request(
            Method::POST,
            "/api/v1/privacy/requests",
            Some(&pat_tok),
            &[],
            Some(json!({ "request_type": "RightToErasure" })),
        )
        .await;
    assert_eq!(era_req.status, StatusCode::CREATED);
    let era_req_id = era_req.body["id"].as_str().unwrap().to_string();

    let priv_list = h
        .request(
            Method::GET,
            "/api/v1/admin/privacy-requests?status=Requested",
            Some(&admin_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(priv_list.status, StatusCode::OK, "{:?}", priv_list.body);
    assert!(priv_list.body["data"].as_array().unwrap().len() >= 2);

    // Approve DataExport -> Completed with export_expires_at
    let proc_exp = h
        .request(
            Method::POST,
            &format!("/api/v1/admin/privacy-requests/{exp_req_id}/process"),
            Some(&admin_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({ "decision": "ExecuteAnonymization" })),
        )
        .await;
    assert_eq!(proc_exp.status, StatusCode::OK, "{:?}", proc_exp.body);
    assert_eq!(proc_exp.body["status"].as_str(), Some("Completed"));

    // Execute RightToErasure -> invokes `patient_anonymize_pii(...)` -> PartiallyRetained + PII scrubbed
    let proc_era = h
        .request(
            Method::POST,
            &format!("/api/v1/admin/privacy-requests/{era_req_id}/process"),
            Some(&admin_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({ "decision": "ExecuteAnonymization" })),
        )
        .await;
    assert_eq!(proc_era.status, StatusCode::OK, "{:?}", proc_era.body);
    assert_eq!(proc_era.body["status"].as_str(), Some("PartiallyRetained"));

    let anon_name: String = sqlx::query_scalar("SELECT first_name FROM patients WHERE id = $1")
        .bind(patient_id)
        .fetch_one(&h.owner_pool)
        .await
        .unwrap();
    assert_eq!(anon_name, "Anonymized");
}

fn urlencoding(s: &str) -> String {
    s.replace(':', "%3A").replace('+', "%2B")
}
