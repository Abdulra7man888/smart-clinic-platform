mod common;

use axum::http::{Method, StatusCode};
use chrono::{Duration, Utc};
use common::{unique_suffix, TestHarness, TEST_PASSWORD};
use serde_json::json;
use uuid::Uuid;

/// End-to-end PG16 (`NOBYPASSRLS`) integration test covering Milestone 3 Slice 4:
/// All 11 Lab & Diagnostic endpoints + Lab PDF AI OCR worker + CarePlan adherence reminder worker.
#[tokio::test]
async fn m3_s4_lab_orders_results_ocr_webhook_and_adherence_reminders_e2e() {
    let Some(h) = TestHarness::connect_if_configured().await else {
        eprintln!("Skipping PG16 integration test (TEST_DATABASE_URL not set)");
        return;
    };

    let fix = h.create_clinic_fixture("m3s4").await;
    let suffix = unique_suffix();
    let clinic_hdr = fix.clinic_id.to_string();

    let doctor_token = h.login(&fix.doctor_email, TEST_PASSWORD).await["access_token"]
        .as_str()
        .unwrap()
        .to_string();

    let pat_auth = h
        .register_and_verify_patient(
            Some(&format!("m3s4.pat.{suffix}@test.local")),
            None,
            "Nora Al-Otaibi",
        )
        .await;
    let pat_token = pat_auth["access_token"].as_str().unwrap().to_string();
    let patient_id = Uuid::parse_str(pat_auth["user"]["patient_id"].as_str().unwrap()).unwrap();
    let patient_user_id = Uuid::parse_str(pat_auth["user"]["id"].as_str().unwrap()).unwrap();
    h.sign_all_pending_consents(&pat_token, patient_id).await;

    let appt_start = Utc::now() + Duration::hours(1);
    let appt_end = appt_start + Duration::minutes(30);
    let appt_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO appointments (
            clinic_id, branch_id, department_id, patient_id, doctor_id,
            booked_by_user_id, appointment_number, visit_type, status, booking_channel,
            scheduled_start_at, scheduled_end_at, buffer_end_at, occupied_range
        )
        VALUES (
            $1, $2, $3, $4, $5,
            $6, $7, 'Video'::visit_type, 'InProgress'::appointment_status, 'PatientPortal'::booking_channel,
            $8, $9, $9, tstzrange($8, $9, '[)')
        )
        RETURNING id
        "#,
    )
    .bind(fix.clinic_id)
    .bind(fix.branch_id)
    .bind(fix.department_id)
    .bind(patient_id)
    .bind(fix.doctor_id)
    .bind(fix.doctor_user_id)
    .bind(format!("APT-S4-{suffix}"))
    .bind(appt_start)
    .bind(appt_end)
    .fetch_one(&h.owner_pool)
    .await
    .expect("seed appointment");

    let enc_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO encounters (
            clinic_id, branch_id, patient_id, doctor_id, appointment_id,
            encounter_number, encounter_type, status
        )
        VALUES ($1, $2, $3, $4, $5, $6, 'LiveVideo'::encounter_type, 'Open'::encounter_status)
        RETURNING id
        "#,
    )
    .bind(fix.clinic_id)
    .bind(fix.branch_id)
    .bind(patient_id)
    .bind(fix.doctor_id)
    .bind(appt_id)
    .bind(format!("ENC-S4-{suffix}"))
    .fetch_one(&h.owner_pool)
    .await
    .expect("seed encounter");

    // 1. Place two lab orders (POST /encounters/{id}/lab-orders)
    let o1_resp = h
        .request(
            Method::POST,
            &format!("/api/v1/encounters/{enc_id}/lab-orders"),
            Some(&doctor_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({
                "order_category": "Laboratory",
                "test_code": "24331-1",
                "test_name": "Lipid Panel",
                "priority": "Urgent",
                "clinical_indication": "Cardiovascular screening",
                "fasting_required": true
            })),
        )
        .await;
    assert_eq!(o1_resp.status, StatusCode::CREATED, "{:?}", o1_resp.body);
    let o1_id = o1_resp.body["id"].as_str().unwrap().to_string();
    assert_eq!(o1_resp.body["status"].as_str(), Some("Ordered"));

    let o2_resp = h
        .request(
            Method::POST,
            &format!("/api/v1/encounters/{enc_id}/lab-orders"),
            Some(&doctor_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({
                "order_category": "Laboratory",
                "test_code": "58410-2",
                "test_name": "Complete Blood Count",
                "priority": "Routine",
                "fasting_required": false
            })),
        )
        .await;
    assert_eq!(o2_resp.status, StatusCode::CREATED, "{:?}", o2_resp.body);
    let o2_id = o2_resp.body["id"].as_str().unwrap().to_string();

    // 2. List encounter lab orders (GET /encounters/{id}/lab-orders)
    let enc_list = h
        .request(
            Method::GET,
            &format!("/api/v1/encounters/{enc_id}/lab-orders"),
            Some(&doctor_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(enc_list.status, StatusCode::OK, "{:?}", enc_list.body);
    assert_eq!(enc_list.body["data"].as_array().unwrap().len(), 2);

    // 3. Cancel order 2 while Ordered (POST /lab-orders/{id}/cancel)
    let cancel_o2 = h
        .request(
            Method::POST,
            &format!("/api/v1/lab-orders/{o2_id}/cancel"),
            Some(&doctor_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({ "cancellation_reason": "Duplicate blood count order" })),
        )
        .await;
    assert_eq!(cancel_o2.status, StatusCode::OK, "{:?}", cancel_o2.body);
    assert_eq!(cancel_o2.body["status"].as_str(), Some("Cancelled"));

    // 4. Mark sample collected on order 1 (Ordered -> SampleCollected)
    let sc_o1 = h
        .request(
            Method::POST,
            &format!("/api/v1/lab-orders/{o1_id}/sample-collected"),
            Some(&doctor_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({
                "external_lab_name": "Al-Borg Central Lab",
                "external_order_ref": "ALB-9001"
            })),
        )
        .await;
    assert_eq!(sc_o1.status, StatusCode::OK, "{:?}", sc_o1.body);
    assert_eq!(sc_o1.body["status"].as_str(), Some("SampleCollected"));

    // Cancelling after SampleCollected must fail with 422 FSM violation
    let cancel_after_sc = h
        .request(
            Method::POST,
            &format!("/api/v1/lab-orders/{o1_id}/cancel"),
            Some(&doctor_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({ "cancellation_reason": "Too late to cancel" })),
        )
        .await;
    assert_eq!(
        cancel_after_sc.status,
        StatusCode::UNPROCESSABLE_ENTITY,
        "{:?}",
        cancel_after_sc.body
    );

    // 5. Ingest structured biomarkers (POST /lab-orders/{id}/results -> 201 Created)
    let ingest_resp = h
        .request(
            Method::POST,
            &format!("/api/v1/lab-orders/{o1_id}/results"),
            Some(&doctor_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({
                "results": [
                    {
                        "biomarker_code": "2089-1",
                        "biomarker_name": "LDL Cholesterol",
                        "value_numeric": 146.5,
                        "unit": "mg/dL",
                        "reference_range_low": 0.0,
                        "reference_range_high": 100.0,
                        "reference_range_text": "< 100 mg/dL",
                        "abnormal_flag": "High"
                    },
                    {
                        "biomarker_code": "2085-9",
                        "biomarker_name": "HDL Cholesterol",
                        "value_numeric": 58.0,
                        "unit": "mg/dL",
                        "reference_range_low": 40.0,
                        "reference_range_high": 90.0,
                        "abnormal_flag": "Normal"
                    }
                ]
            })),
        )
        .await;
    assert_eq!(
        ingest_resp.status,
        StatusCode::CREATED,
        "{:?}",
        ingest_resp.body
    );
    assert_eq!(
        ingest_resp.body["lab_order"]["status"].as_str(),
        Some("ResultReceived")
    );
    assert_eq!(
        ingest_resp.body["lab_order"]["has_abnormal_results"].as_bool(),
        Some(true)
    );
    assert_eq!(ingest_resp.body["results"].as_array().unwrap().len(), 2);

    // 6. Doctor Priority Abnormal Review Queue (GET /lab-orders?abnormal_only=true)
    let abn_queue = h
        .request(
            Method::GET,
            "/api/v1/lab-orders?abnormal_only=true",
            Some(&doctor_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(abn_queue.status, StatusCode::OK, "{:?}", abn_queue.body);
    let q_items = abn_queue.body["data"].as_array().unwrap();
    assert_eq!(q_items.len(), 1);
    assert_eq!(q_items[0]["id"].as_str(), Some(o1_id.as_str()));

    // 7. Doctor sign-off review (POST /lab-orders/{id}/review -> ReviewedByDoctor)
    let review_resp = h
        .request(
            Method::POST,
            &format!("/api/v1/lab-orders/{o1_id}/review"),
            Some(&doctor_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({ "doctor_comment": "LDL slightly elevated; start dietary plan." })),
        )
        .await;
    assert_eq!(review_resp.status, StatusCode::OK, "{:?}", review_resp.body);
    assert_eq!(
        review_resp.body["status"].as_str(),
        Some("ReviewedByDoctor")
    );
    assert!(review_resp.body["reviewed_at"].as_str().is_some());

    // 8. Patient views lab orders & structured biomarker results (SCR-023)
    let pat_orders = h
        .request(
            Method::GET,
            &format!("/api/v1/patients/{patient_id}/lab-orders"),
            Some(&pat_token),
            &[],
            None,
        )
        .await;
    assert_eq!(pat_orders.status, StatusCode::OK, "{:?}", pat_orders.body);
    assert_eq!(pat_orders.body["data"].as_array().unwrap().len(), 2);

    let pat_results = h
        .request(
            Method::GET,
            &format!("/api/v1/lab-orders/{o1_id}/results"),
            Some(&pat_token),
            &[],
            None,
        )
        .await;
    assert_eq!(pat_results.status, StatusCode::OK, "{:?}", pat_results.body);
    let res_arr = pat_results.body["data"].as_array().unwrap();
    assert_eq!(res_arr.len(), 2);
    assert_eq!(res_arr[0]["is_abnormal"].as_bool(), Some(true));

    // 9. External Lab PDF upload + AI OCR worker (`POST /patients/{patientId}/external-lab-uploads`)
    let o3_resp = h
        .request(
            Method::POST,
            &format!("/api/v1/encounters/{enc_id}/lab-orders"),
            Some(&doctor_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({
                "order_category": "Laboratory",
                "test_code": "4548-4",
                "test_name": "External Comprehensive Panel",
                "priority": "Routine"
            })),
        )
        .await;
    assert_eq!(o3_resp.status, StatusCode::CREATED);
    let o3_id = o3_resp.body["id"].as_str().unwrap().to_string();

    let presign = h
        .request(
            Method::POST,
            "/api/v1/attachments/presign-upload",
            Some(&pat_token),
            &[],
            Some(json!({
                "category": "LabReportPDF",
                "file_name": "external_panel.pdf",
                "mime_type": "application/pdf",
                "file_size_bytes": 4096,
                "sha256_checksum": "a".repeat(64),
                "patient_id": patient_id
            })),
        )
        .await;
    assert_eq!(presign.status, StatusCode::OK, "{:?}", presign.body);
    let att_id = presign.body["attachment_id"].as_str().unwrap().to_string();

    let confirm = h
        .request(
            Method::POST,
            &format!("/api/v1/attachments/{att_id}/confirm-upload"),
            Some(&pat_token),
            &[],
            None,
        )
        .await;
    assert_eq!(confirm.status, StatusCode::ACCEPTED, "{:?}", confirm.body);

    // Run ClamAV worker pass so attachment promotes PendingScan -> Clean
    clinic_worker::jobs::drain_outbox_batch(&h.worker_pool, &h.state.adapters, &h.state.config)
        .await;

    let ext_upload = h
        .request(
            Method::POST,
            &format!("/api/v1/patients/{patient_id}/external-lab-uploads"),
            Some(&pat_token),
            &[],
            Some(json!({
                "attachment_id": att_id,
                "lab_order_id": o3_id,
                "trigger_ai_ocr": true
            })),
        )
        .await;
    assert_eq!(
        ext_upload.status,
        StatusCode::ACCEPTED,
        "{:?}",
        ext_upload.body
    );
    assert_eq!(ext_upload.body["ocr_status"].as_str(), Some("Pending"));

    // Run AI OCR worker pass -> marks ocr_status = Completed + inserts extracted lab_results!
    clinic_worker::jobs::drain_outbox_batch(&h.worker_pool, &h.state.adapters, &h.state.config)
        .await;

    let o3_results = h
        .request(
            Method::GET,
            &format!("/api/v1/lab-orders/{o3_id}/results"),
            Some(&doctor_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            None,
        )
        .await;
    assert_eq!(o3_results.status, StatusCode::OK, "{:?}", o3_results.body);
    let ocr_rows = o3_results.body["data"].as_array().unwrap();
    assert!(
        !ocr_rows.is_empty(),
        "AI OCR worker should insert lab_results"
    );
    assert_eq!(ocr_rows[0]["extracted_by_ai_ocr"].as_bool(), Some(true));

    // 10. Signed external lab webhook (`POST /webhooks/labs/{provider}/{clinicId}`)
    let o4_resp = h
        .request(
            Method::POST,
            &format!("/api/v1/encounters/{enc_id}/lab-orders"),
            Some(&doctor_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({
                "order_category": "Laboratory",
                "test_code": "2345-7",
                "test_name": "Fasting Glucose",
                "priority": "Routine",
                "fasting_required": true
            })),
        )
        .await;
    assert_eq!(o4_resp.status, StatusCode::CREATED);
    let o4_num = o4_resp.body["order_number"].as_str().unwrap().to_string();

    let wh_payload = json!({
        "order_number": o4_num,
        "external_order_ref": "QUEST-7788",
        "results": [{
            "biomarker_code": "2345-7",
            "biomarker_name": "Glucose",
            "value_numeric": 134.0,
            "unit": "mg/dL",
            "reference_range_low": 70.0,
            "reference_range_high": 99.0,
            "abnormal_flag": "High"
        }]
    });
    let bad_wh = h
        .request(
            Method::POST,
            &format!("/api/v1/webhooks/labs/quest/{}", fix.clinic_id),
            None,
            &[("X-Webhook-Signature", "invalid-signature")],
            Some(wh_payload.clone()),
        )
        .await;
    assert_eq!(bad_wh.status, StatusCode::UNAUTHORIZED, "{:?}", bad_wh.body);

    let wh_body = serde_json::to_string(&wh_payload).unwrap();
    let good_sig = h
        .state
        .adapters
        .cipher
        .blind_index_hmac(&format!("lab_wh:quest:{}:{wh_body}", fix.clinic_id))
        .unwrap();
    let good_wh = h
        .request(
            Method::POST,
            &format!("/api/v1/webhooks/labs/quest/{}", fix.clinic_id),
            None,
            &[("X-Webhook-Signature", &good_sig)],
            Some(wh_payload),
        )
        .await;
    assert_eq!(good_wh.status, StatusCode::OK, "{:?}", good_wh.body);
    assert_eq!(good_wh.body["status"].as_str(), Some("ResultReceived"));
    assert_eq!(good_wh.body["has_abnormal_results"].as_bool(), Some(true));

    // 11. CarePlan adherence reminder dispatcher worker (Job #6 — idempotent bilingual notifications)
    let cp_resp = h
        .request(
            Method::POST,
            &format!("/api/v1/encounters/{enc_id}/care-plan"),
            Some(&doctor_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({
                "title": "Lipid Management Plan",
                "goals": [{ "title": "Take evening statin dose", "cadence": "Daily" }],
                "lifestyle_instructions": "Daily 30 min brisk walk"
            })),
        )
        .await;
    assert_eq!(cp_resp.status, StatusCode::CREATED, "{:?}", cp_resp.body);
    let task_id = Uuid::parse_str(cp_resp.body["tasks"][0]["id"].as_str().unwrap()).unwrap();

    // Ensure task due_at sits inside the 24h reminder sweep window
    sqlx::query("UPDATE care_plan_tasks SET due_at = now() + INTERVAL '2 hours' WHERE id = $1")
        .bind(task_id)
        .execute(&h.owner_pool)
        .await
        .expect("update task due_at");

    // Run twice to verify strict 24h deduplication idempotency
    clinic_worker::jobs::sweep_care_plan_adherence_reminders(&h.worker_pool, &h.state.adapters)
        .await;
    clinic_worker::jobs::sweep_care_plan_adherence_reminders(&h.worker_pool, &h.state.adapters)
        .await;

    let notif_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM notifications WHERE user_id = $1 AND reference_entity_type = 'CarePlanTask' AND reference_entity_id = $2",
    )
    .bind(patient_user_id)
    .bind(task_id)
    .fetch_one(&h.owner_pool)
    .await
    .expect("count adherence notifications");
    assert_eq!(
        notif_count, 1,
        "expected exactly 1 idempotent reminder notification"
    );
}
