mod common;

use axum::http::{Method, StatusCode};
use clinic_infra::adapters::clamav::EICAR_STANDARD_SHA256;
use clinic_worker::jobs;
use common::{unique_suffix, TestHarness};
use serde_json::json;
use sqlx::Row;
use uuid::Uuid;

#[tokio::test]
async fn quarantined_attachment_presign_confirm_clamav_promotion_and_eicar_rejection() {
    let Some(h) = TestHarness::connect_if_configured().await else {
        return;
    };

    let fix = h.create_clinic_fixture("att").await;
    let suffix = unique_suffix();
    let auth = h
        .register_and_verify_patient(
            Some(&format!("att.{suffix}@test.local")),
            None,
            "Attachment Patient",
        )
        .await;
    let patient_token = auth["access_token"].as_str().expect("token").to_string();
    let patient_id =
        Uuid::parse_str(auth["user"]["patient_id"].as_str().expect("pid")).expect("uuid");
    let patient_user_id = Uuid::parse_str(auth["user"]["id"].as_str().expect("uid")).expect("uuid");
    h.sign_all_pending_consents(&patient_token, patient_id)
        .await;

    let cid = fix.clinic_id.to_string();
    let clean_sha = "a".repeat(64);

    // 1. Disallowed executable/HTML MIME rejected with 400
    let bad_mime = h
        .request(
            Method::POST,
            "/api/v1/attachments/presign-upload",
            Some(&patient_token),
            &[("X-Clinic-Id", cid.as_str())],
            Some(json!({
                "category": "SymptomPhoto",
                "file_name": "script.html",
                "mime_type": "text/html",
                "file_size_bytes": 512,
                "sha256_checksum": clean_sha,
                "patient_id": patient_id
            })),
        )
        .await;
    assert_eq!(bad_mime.status, StatusCode::BAD_REQUEST);
    assert_eq!(bad_mime.body["code"], json!("VALIDATION_ERROR"));

    // 2. Presign clean PDF into quarantine/
    let presign = h
        .request(
            Method::POST,
            "/api/v1/attachments/presign-upload",
            Some(&patient_token),
            &[("X-Clinic-Id", cid.as_str())],
            Some(json!({
                "category": "LabReportPDF",
                "file_name": "cbc-report.pdf",
                "mime_type": "application/pdf",
                "file_size_bytes": 4096,
                "sha256_checksum": clean_sha,
                "patient_id": patient_id
            })),
        )
        .await;
    assert_eq!(presign.status, StatusCode::OK, "presign: {}", presign.body);
    let clean_id =
        Uuid::parse_str(presign.body["attachment_id"].as_str().expect("att id")).expect("uuid");
    assert!(presign.body["storage_key"]
        .as_str()
        .expect("key")
        .starts_with("quarantine/"));

    // 3. Download MUST be blocked while PendingScan
    let blocked_dl = h
        .request(
            Method::GET,
            &format!("/api/v1/attachments/{clean_id}/download-url"),
            Some(&patient_token),
            &[],
            None,
        )
        .await;
    assert_eq!(blocked_dl.status, StatusCode::UNPROCESSABLE_ENTITY);

    // 4. Confirm upload -> 202 + outbox event -> run worker -> Clean + promoted to clinical/
    let confirm = h
        .request(
            Method::POST,
            &format!("/api/v1/attachments/{clean_id}/confirm-upload"),
            Some(&patient_token),
            &[],
            None,
        )
        .await;
    assert_eq!(
        confirm.status,
        StatusCode::ACCEPTED,
        "confirm: {}",
        confirm.body
    );

    jobs::drain_outbox_batch(&h.worker_pool, &h.state.adapters, &h.state.config).await;

    let status = h
        .request(
            Method::GET,
            &format!("/api/v1/attachments/{clean_id}"),
            Some(&patient_token),
            &[],
            None,
        )
        .await;
    assert_eq!(status.status, StatusCode::OK);
    assert_eq!(status.body["scan_status"], json!("Clean"));
    assert_eq!(status.body["ocr_status"], json!("Pending"));

    let promoted_key: String =
        sqlx::query_scalar("SELECT storage_key FROM medical_attachments WHERE id = $1")
            .bind(clean_id)
            .fetch_one(&h.owner_pool)
            .await
            .expect("storage_key");
    assert!(
        promoted_key.starts_with("clinical/"),
        "expected clinical/ key, got {promoted_key}"
    );

    // 5. Download now succeeds with 3m presigned GET URL + PHIRead audit log
    let dl = h
        .request(
            Method::GET,
            &format!("/api/v1/attachments/{clean_id}/download-url"),
            Some(&patient_token),
            &[],
            None,
        )
        .await;
    assert_eq!(dl.status, StatusCode::OK, "download: {}", dl.body);
    assert!(dl.body["download_url"]
        .as_str()
        .expect("url")
        .contains("clinical/"));

    let audit_cnt: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM audit_logs WHERE target_entity_id = $1 AND action = 'PHIRead'::audit_action",
    )
    .bind(clean_id)
    .fetch_one(&h.owner_pool)
    .await
    .expect("audit count");
    assert!(
        audit_cnt >= 1,
        "expected PHIRead audit log for attachment download"
    );

    // 6. EICAR infected file -> quarantined as Infected, download permanently blocked, SecurityAlert sent
    let bad_presign = h
        .request(
            Method::POST,
            "/api/v1/attachments/presign-upload",
            Some(&patient_token),
            &[("X-Clinic-Id", cid.as_str())],
            Some(json!({
                "category": "ExternalRecord",
                "file_name": "eicar-test.pdf",
                "mime_type": "application/pdf",
                "file_size_bytes": 68,
                "sha256_checksum": EICAR_STANDARD_SHA256,
                "patient_id": patient_id
            })),
        )
        .await;
    assert_eq!(bad_presign.status, StatusCode::OK);
    let infected_id =
        Uuid::parse_str(bad_presign.body["attachment_id"].as_str().expect("id")).expect("uuid");

    let bad_confirm = h
        .request(
            Method::POST,
            &format!("/api/v1/attachments/{infected_id}/confirm-upload"),
            Some(&patient_token),
            &[],
            None,
        )
        .await;
    assert_eq!(bad_confirm.status, StatusCode::ACCEPTED);

    jobs::drain_outbox_batch(&h.worker_pool, &h.state.adapters, &h.state.config).await;

    let infected_status = h
        .request(
            Method::GET,
            &format!("/api/v1/attachments/{infected_id}"),
            Some(&patient_token),
            &[],
            None,
        )
        .await;
    assert_eq!(infected_status.body["scan_status"], json!("Infected"));

    let infected_dl = h
        .request(
            Method::GET,
            &format!("/api/v1/attachments/{infected_id}/download-url"),
            Some(&patient_token),
            &[],
            None,
        )
        .await;
    assert_eq!(infected_dl.status, StatusCode::UNPROCESSABLE_ENTITY);

    let notif = sqlx::query(
        r#"
        SELECT category::TEXT AS category
        FROM notifications
        WHERE user_id = $1 AND reference_entity_id = $2
        "#,
    )
    .bind(patient_user_id)
    .bind(infected_id)
    .fetch_one(&h.owner_pool)
    .await
    .expect("security alert notification");
    assert_eq!(notif.get::<String, _>("category"), "SecurityAlert");

    // 7. ScanFailed retry via confirm-upload mints a fresh outbox idempotency key and succeeds
    let retry_presign = h
        .request(
            Method::POST,
            "/api/v1/attachments/presign-upload",
            Some(&patient_token),
            &[("X-Clinic-Id", cid.as_str())],
            Some(json!({
                "category": "Other",
                "file_name": "scanfail-transient.pdf",
                "mime_type": "application/pdf",
                "file_size_bytes": 1024,
                "sha256_checksum": clean_sha,
                "patient_id": patient_id
            })),
        )
        .await;
    assert_eq!(retry_presign.status, StatusCode::OK);
    let retry_id =
        Uuid::parse_str(retry_presign.body["attachment_id"].as_str().expect("id")).expect("uuid");
    let first_confirm = h
        .request(
            Method::POST,
            &format!("/api/v1/attachments/{retry_id}/confirm-upload"),
            Some(&patient_token),
            &[],
            None,
        )
        .await;
    assert_eq!(first_confirm.status, StatusCode::ACCEPTED);
    jobs::drain_outbox_batch(&h.worker_pool, &h.state.adapters, &h.state.config).await;

    let failed_status = h
        .request(
            Method::GET,
            &format!("/api/v1/attachments/{retry_id}"),
            Some(&patient_token),
            &[],
            None,
        )
        .await;
    assert_eq!(failed_status.body["scan_status"], json!("ScanFailed"));

    // Simulate transient scanner recovery by renaming file_name to a clean fixture, then re-confirm
    sqlx::query("UPDATE medical_attachments SET file_name = 'recovered.pdf' WHERE id = $1")
        .bind(retry_id)
        .execute(&h.owner_pool)
        .await
        .expect("update file_name for retry");
    let second_confirm = h
        .request(
            Method::POST,
            &format!("/api/v1/attachments/{retry_id}/confirm-upload"),
            Some(&patient_token),
            &[],
            None,
        )
        .await;
    assert_eq!(second_confirm.status, StatusCode::ACCEPTED);
    assert_eq!(second_confirm.body["scan_status"], json!("PendingScan"));

    jobs::drain_outbox_batch(&h.worker_pool, &h.state.adapters, &h.state.config).await;
    let recovered = h
        .request(
            Method::GET,
            &format!("/api/v1/attachments/{retry_id}"),
            Some(&patient_token),
            &[],
            None,
        )
        .await;
    assert_eq!(recovered.body["scan_status"], json!("Clean"));
}
