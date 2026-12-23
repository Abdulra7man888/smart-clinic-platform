mod common;

use axum::http::{Method, StatusCode};
use chrono::{Duration, Utc};
use common::{unique_suffix, TestHarness, TEST_PASSWORD};
use serde_json::json;
use sqlx::Row;
use uuid::Uuid;

/// End-to-end PG16 (`NOBYPASSRLS`) + Worker Job #10 integration test covering all 10 M4-S3 endpoints:
/// Notifications + WS channel, Encounter Reviews + Doctor Rating Trigger, Consented AI Ambient Scribe
/// + Worker Transcription/Partition Maintenance, and GDPR/PDPL Privacy Rights.
#[tokio::test]
async fn m4_s3_notifications_reviews_ai_scribe_and_privacy_e2e() {
    let Some(h) = TestHarness::connect_if_configured().await else {
        eprintln!("Skipping PG16 integration test (TEST_DATABASE_URL not set)");
        return;
    };

    let fix = h.create_clinic_fixture("m4s3").await;
    let suffix = unique_suffix();
    let clinic_hdr = fix.clinic_id.to_string();

    let dr_tok = h.login(&fix.doctor_email, TEST_PASSWORD).await["access_token"]
        .as_str()
        .unwrap()
        .to_string();

    let pat_auth = h
        .register_and_verify_patient(
            Some(&format!("m4s3.pat.{suffix}@test.local")),
            None,
            "Reem Al-Subaie",
        )
        .await;
    let pat_tok = pat_auth["access_token"].as_str().unwrap().to_string();
    let pat_user_id = Uuid::parse_str(pat_auth["user"]["id"].as_str().unwrap()).unwrap();
    let patient_id = Uuid::parse_str(pat_auth["user"]["patient_id"].as_str().unwrap()).unwrap();
    h.sign_all_pending_consents(&pat_tok, patient_id).await;

    // Seed appointment + finalized encounter + live video session
    let start_at = Utc::now() - Duration::hours(2);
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

    let enc_id: Uuid = sqlx::query_scalar(
        "INSERT INTO encounters (
            clinic_id, branch_id, patient_id, doctor_id, appointment_id,
            encounter_number, encounter_type, status, started_at, ended_at
         )
         VALUES ($1, $2, $3, $4, $5, $6, 'LiveVideo'::encounter_type, 'Finalized'::encounter_status, $7, $8)
         RETURNING id",
    )
    .bind(fix.clinic_id)
    .bind(fix.branch_id)
    .bind(patient_id)
    .bind(fix.doctor_id)
    .bind(appt_id)
    .bind(format!("ENC-{suffix}"))
    .bind(start_at)
    .bind(end_at)
    .fetch_one(&h.owner_pool)
    .await
    .unwrap();

    let vs_id: Uuid = sqlx::query_scalar(
        "INSERT INTO video_sessions (
            clinic_id, appointment_id, livekit_room_name, status, started_at
         )
         VALUES ($1, $2, $3, 'Active'::video_session_status, $4)
         RETURNING id",
    )
    .bind(fix.clinic_id)
    .bind(appt_id)
    .bind(format!("clinic_{}_room_{suffix}", fix.clinic_id))
    .bind(start_at)
    .fetch_one(&h.owner_pool)
    .await
    .unwrap();

    // 1. Encounter Review + Doctor Rating Trigger + Doctor Notification
    let rev_resp = h
        .request(
            Method::POST,
            &format!("/api/v1/encounters/{enc_id}/review"),
            Some(&pat_tok),
            &[],
            Some(json!({ "rating": 5, "comment": "Very thorough and empathetic doctor", "is_anonymous": false })),
        )
        .await;
    assert_eq!(rev_resp.status, StatusCode::CREATED, "{:?}", rev_resp.body);
    assert_eq!(rev_resp.body["rating"].as_i64(), Some(5));
    assert_eq!(
        rev_resp.body["patient_display_name"].as_str(),
        Some("Reem Al-Subaie")
    );

    // Duplicate review blocked (409)
    let dup_rev = h
        .request(
            Method::POST,
            &format!("/api/v1/encounters/{enc_id}/review"),
            Some(&pat_tok),
            &[],
            Some(json!({ "rating": 4 })),
        )
        .await;
    assert_eq!(dup_rev.status, StatusCode::CONFLICT);

    // Verify trg_50_reviews_refresh_doctor_rating updated doctors.average_rating & review_count
    let doc_stats = sqlx::query(
        "SELECT average_rating::FLOAT8 AS avg_r, review_count FROM doctors WHERE id = $1",
    )
    .bind(fix.doctor_id)
    .fetch_one(&h.owner_pool)
    .await
    .unwrap();
    assert_eq!(doc_stats.get::<f64, _>("avg_r"), 5.0);
    assert_eq!(doc_stats.get::<i32, _>("review_count"), 1);

    // 2. Notification Center: List, Mark One Read, Mark All Read
    let notif_list = h
        .request(
            Method::GET,
            "/api/v1/notifications?unread_only=true",
            Some(&dr_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(notif_list.status, StatusCode::OK, "{:?}", notif_list.body);
    assert!(notif_list.body["unread_count"].as_i64().unwrap() >= 1);
    let notif_id = notif_list.body["data"][0]["id"]
        .as_str()
        .unwrap()
        .to_string();

    let mark_one = h
        .request(
            Method::POST,
            &format!("/api/v1/notifications/{notif_id}/read"),
            Some(&dr_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(mark_one.status, StatusCode::NO_CONTENT);

    let mark_all = h
        .request(
            Method::POST,
            "/api/v1/notifications/read-all",
            Some(&dr_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(mark_all.status, StatusCode::NO_CONTENT);

    let after_read = h
        .request(
            Method::GET,
            "/api/v1/notifications",
            Some(&dr_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(after_read.body["unread_count"].as_i64(), Some(0));

    // 3. AI Ambient Scribe: Blocked without two-party consent (422), then 202 -> Worker -> DraftReady -> Discard
    let no_consent = h
        .request(
            Method::POST,
            &format!("/api/v1/video-sessions/{vs_id}/ai-scribe/start"),
            Some(&dr_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(
        no_consent.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "AI Scribe MUST require two-party consent: {:?}",
        no_consent.body
    );

    // Record both patient and doctor AIScribe consents
    for signer in [pat_user_id, fix.doctor_user_id] {
        sqlx::query(
            "INSERT INTO consent_records (
                clinic_id, patient_id, signed_by_user_id, consent_type,
                policy_version, accepted, document_hash
             )
             VALUES ($1, $2, $3, 'AIScribe'::consent_type, 'v1.0', TRUE, $4)",
        )
        .bind(fix.clinic_id)
        .bind(patient_id)
        .bind(signer)
        .bind(format!("hash-{signer}"))
        .execute(&h.owner_pool)
        .await
        .unwrap();
    }

    let scribe_start = h
        .request(
            Method::POST,
            &format!("/api/v1/video-sessions/{vs_id}/ai-scribe/start"),
            Some(&dr_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(
        scribe_start.status,
        StatusCode::ACCEPTED,
        "{:?}",
        scribe_start.body
    );
    assert_eq!(scribe_start.body["status"].as_str(), Some("Transcribing"));

    // Run Worker Job #10: drain ai.scribe.transcribe outbox + partition maintainer
    clinic_worker::jobs::drain_outbox_batch(&h.worker_pool, &h.state.adapters, &h.state.config)
        .await;
    clinic_worker::jobs::maintain_audit_log_partitions(&h.worker_pool).await;

    let transcript = h
        .request(
            Method::GET,
            &format!("/api/v1/video-sessions/{vs_id}/ai-transcript"),
            Some(&dr_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(transcript.status, StatusCode::OK, "{:?}", transcript.body);
    assert_eq!(transcript.body["status"].as_str(), Some("DraftReady"));
    assert!(transcript.body["draft_soap_json"]["subjective"]
        .as_str()
        .is_some());

    // Verify transcript_encrypted is KMS ciphertext in DB (never plaintext)
    let raw_ct: Vec<u8> = sqlx::query_scalar(
        "SELECT transcript_encrypted FROM ai_transcripts WHERE video_session_id = $1",
    )
    .bind(vs_id)
    .fetch_one(&h.owner_pool)
    .await
    .unwrap();
    assert!(!String::from_utf8_lossy(&raw_ct).contains("chief complaint"));

    let discarded = h
        .request(
            Method::POST,
            &format!("/api/v1/video-sessions/{vs_id}/ai-transcript/discard"),
            Some(&dr_tok),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(discarded.status, StatusCode::OK, "{:?}", discarded.body);
    assert_eq!(discarded.body["status"].as_str(), Some("Discarded"));

    // 4. GDPR/PDPL Privacy Rights: wrong reauth -> 401, create DataExport + RightToErasure, list, download-url
    let bad_reauth = h
        .request(
            Method::POST,
            "/api/v1/privacy/requests",
            Some(&pat_tok),
            &[],
            Some(
                json!({ "request_type": "DataExport", "reauth_password_or_otp": "WrongPass!999" }),
            ),
        )
        .await;
    assert_eq!(bad_reauth.status, StatusCode::UNAUTHORIZED);

    let export_req = h
        .request(
            Method::POST,
            "/api/v1/privacy/requests",
            Some(&pat_tok),
            &[],
            Some(json!({ "request_type": "DataExport", "reauth_password_or_otp": TEST_PASSWORD })),
        )
        .await;
    assert_eq!(
        export_req.status,
        StatusCode::CREATED,
        "{:?}",
        export_req.body
    );
    let req_id = export_req.body["id"].as_str().unwrap().to_string();

    // Download URL before Completed returns 422
    let not_ready = h
        .request(
            Method::GET,
            &format!("/api/v1/privacy/requests/{req_id}/download-url"),
            Some(&pat_tok),
            &[],
            None,
        )
        .await;
    assert_eq!(not_ready.status, StatusCode::UNPROCESSABLE_ENTITY);

    // Mark export Completed with archive storage key -> download URL returns 200
    sqlx::query(
        "UPDATE data_privacy_requests
         SET status = 'Completed'::privacy_request_status,
             export_file_storage_key = $2,
             export_expires_at = now() + INTERVAL '7 days',
             completed_at = now()
         WHERE id = $1",
    )
    .bind(Uuid::parse_str(&req_id).unwrap())
    .bind(format!("privacy-exports/{pat_user_id}/{req_id}.zip"))
    .execute(&h.owner_pool)
    .await
    .unwrap();

    let dl_url = h
        .request(
            Method::GET,
            &format!("/api/v1/privacy/requests/{req_id}/download-url"),
            Some(&pat_tok),
            &[],
            None,
        )
        .await;
    assert_eq!(dl_url.status, StatusCode::OK, "{:?}", dl_url.body);
    assert!(dl_url.body["download_url"]
        .as_str()
        .unwrap()
        .contains(".zip"));

    let erasure_req = h
        .request(
            Method::POST,
            "/api/v1/privacy/requests",
            Some(&pat_tok),
            &[],
            Some(json!({ "request_type": "RightToErasure" })),
        )
        .await;
    assert_eq!(erasure_req.status, StatusCode::CREATED);

    let list_priv = h
        .request(
            Method::GET,
            "/api/v1/privacy/requests",
            Some(&pat_tok),
            &[],
            None,
        )
        .await;
    assert_eq!(list_priv.status, StatusCode::OK);
    assert_eq!(list_priv.body["data"].as_array().unwrap().len(), 2);
}
