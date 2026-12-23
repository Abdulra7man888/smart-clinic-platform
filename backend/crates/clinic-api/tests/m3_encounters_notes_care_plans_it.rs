mod common;

use axum::http::{header, Method, StatusCode};
use chrono::{Duration, Utc};
use common::{unique_suffix, TestHarness, TEST_PASSWORD};
use serde_json::json;
use uuid::Uuid;

/// End-to-end PG16 (`NOBYPASSRLS`) integration test covering Milestone 3 Slice 2 (14 endpoints):
/// 1. `GET /encounters/{id}`, `POST /encounters/{id}/clinical-notes`, `PATCH /clinical-notes/{id}` (If-Match 412 + 200)
/// 2. `POST /clinical-notes/{id}/sign` (SHA-256 + HMAC signature + immutability `422` guard)
/// 3. `GET/POST /clinical-notes/{id}/amendments` (`422` on unsigned draft, sequential `1, 2` on signed note)
/// 4. `POST /encounters/{id}/diagnoses` (ICD-10 normalization)
/// 5. `POST/PATCH /encounters/{id}/care-plan`, `GET /patients/{patientId}/care-plans`, `GET /care-plan-tasks`,
///    `PATCH /care-plan-tasks/{taskId}` (Patient & Nurse), cross-clinic nurse rejection
/// 6. `POST /encounters/{id}/referrals` (Internal cross-clinic rejection + External valid)
/// 7. `POST /encounters/{id}/finalize` (Encounter `Open -> Finalized`, Appointment `InProgress -> Completed`, `422` duplicate)
#[tokio::test]
async fn m3_s2_encounters_notes_amendments_care_plans_referrals_e2e() {
    let Some(h) = TestHarness::connect_if_configured().await else {
        eprintln!("Skipping PG16 integration test (TEST_DATABASE_URL not set)");
        return;
    };

    let fix_a = h.create_clinic_fixture("m3s2a").await;
    let fix_b = h.create_clinic_fixture("m3s2b").await;
    let suffix = unique_suffix();

    let pw_hash = h
        .state
        .passwords
        .hash_password(TEST_PASSWORD)
        .await
        .expect("hash pw");

    // Seed Nurse in Clinic A and Nurse in Clinic B for care-plan & task queue testing
    let nurse_a_email = format!("nurse.a.{suffix}@test.local");
    let nurse_a_user_id: Uuid = sqlx::query_scalar(
        "INSERT INTO users (email, email_verified_at, password_hash, role, full_name, account_status) VALUES ($1, now(), $2, 'Nurse'::user_role, 'Nurse Sara', 'Active'::account_status) RETURNING id",
    )
    .bind(&nurse_a_email)
    .bind(&pw_hash)
    .fetch_one(&h.owner_pool)
    .await
    .expect("seed nurse a user");
    let nurse_a_staff_id: Uuid = sqlx::query_scalar(
        "INSERT INTO staff_members (user_id, clinic_id, branch_id, staff_role, employee_code, is_active) VALUES ($1, $2, $3, 'Nurse'::staff_role, $4, TRUE) RETURNING id",
    )
    .bind(nurse_a_user_id)
    .bind(fix_a.clinic_id)
    .bind(fix_a.branch_id)
    .bind(format!("NUR-A-{suffix}"))
    .fetch_one(&h.owner_pool)
    .await
    .expect("seed nurse a staff");

    let nurse_b_user_id: Uuid = sqlx::query_scalar(
        "INSERT INTO users (email, email_verified_at, password_hash, role, full_name, account_status) VALUES ($1, now(), $2, 'Nurse'::user_role, 'Nurse B', 'Active'::account_status) RETURNING id",
    )
    .bind(format!("nurse.b.{suffix}@test.local"))
    .bind(&pw_hash)
    .fetch_one(&h.owner_pool)
    .await
    .expect("seed nurse b user");
    let nurse_b_staff_id: Uuid = sqlx::query_scalar(
        "INSERT INTO staff_members (user_id, clinic_id, branch_id, staff_role, employee_code, is_active) VALUES ($1, $2, $3, 'Nurse'::staff_role, $4, TRUE) RETURNING id",
    )
    .bind(nurse_b_user_id)
    .bind(fix_b.clinic_id)
    .bind(fix_b.branch_id)
    .bind(format!("NUR-B-{suffix}"))
    .fetch_one(&h.owner_pool)
    .await
    .expect("seed nurse b staff");

    let doctor_a_token = h.login(&fix_a.doctor_email, TEST_PASSWORD).await["access_token"]
        .as_str()
        .unwrap()
        .to_string();
    let nurse_a_token = h.login(&nurse_a_email, TEST_PASSWORD).await["access_token"]
        .as_str()
        .unwrap()
        .to_string();
    let clinic_a_hdr = fix_a.clinic_id.to_string();

    let pat_auth = h
        .register_and_verify_patient(
            Some(&format!("m3s2.pat.{suffix}@test.local")),
            None,
            "Encounter Test Patient",
        )
        .await;
    let pat_token = pat_auth["access_token"].as_str().unwrap().to_string();
    let patient_id = Uuid::parse_str(pat_auth["user"]["patient_id"].as_str().unwrap()).unwrap();
    h.sign_all_pending_consents(&pat_token, patient_id).await;

    // Seed InProgress Appointment + Open Encounter in Clinic A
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
    .bind(fix_a.clinic_id)
    .bind(fix_a.branch_id)
    .bind(fix_a.department_id)
    .bind(patient_id)
    .bind(fix_a.doctor_id)
    .bind(fix_a.doctor_user_id)
    .bind(format!("APT-S2-{suffix}"))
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
    .bind(fix_a.clinic_id)
    .bind(fix_a.branch_id)
    .bind(patient_id)
    .bind(fix_a.doctor_id)
    .bind(appt_id)
    .bind(format!("ENC-S2-{suffix}"))
    .fetch_one(&h.owner_pool)
    .await
    .expect("seed encounter");

    // 1. GET /encounters/{id} (Doctor & Patient)
    let get_enc = h
        .request(
            Method::GET,
            &format!("/api/v1/encounters/{enc_id}"),
            Some(&doctor_a_token),
            &[("X-Clinic-Id", &clinic_a_hdr)],
            None,
        )
        .await;
    assert_eq!(get_enc.status, StatusCode::OK, "{:?}", get_enc.body);
    assert_eq!(get_enc.body["status"].as_str(), Some("Open"));

    // 2. POST /encounters/{id}/clinical-notes + PATCH with weak ETag If-Match 412 / 200
    let draft_resp = h
        .request(
            Method::POST,
            &format!("/api/v1/encounters/{enc_id}/clinical-notes"),
            Some(&doctor_a_token),
            &[("X-Clinic-Id", &clinic_a_hdr)],
            Some(json!({
                "note_type": "SOAP",
                "subjective": "Patient reports mild fatigue for 2 weeks.",
                "objective": "BP 122/78 mmHg, HR 72 bpm.",
                "assessment": "Hyperlipidemia follow-up",
                "plan": "Continue Atorvastatin 20 mg nightly",
                "ai_draft_applied": true
            })),
        )
        .await;
    assert_eq!(
        draft_resp.status,
        StatusCode::CREATED,
        "{:?}",
        draft_resp.body
    );
    let note_id = draft_resp.body["id"].as_str().unwrap().to_string();
    let note_etag = draft_resp
        .headers
        .get(header::ETAG)
        .and_then(|v| v.to_str().ok())
        .expect("ETag on clinical note")
        .to_string();

    // Stale If-Match rejected with 412
    let stale_patch = h
        .request(
            Method::PATCH,
            &format!("/api/v1/clinical-notes/{note_id}"),
            Some(&doctor_a_token),
            &[("X-Clinic-Id", &clinic_a_hdr), ("If-Match", "W/\"1\"")],
            Some(json!({ "note_type": "SOAP", "subjective": "Stale edit" })),
        )
        .await;
    assert_eq!(stale_patch.status, StatusCode::PRECONDITION_FAILED);

    // Valid If-Match updates draft
    let ok_patch = h
        .request(
            Method::PATCH,
            &format!("/api/v1/clinical-notes/{note_id}"),
            Some(&doctor_a_token),
            &[("X-Clinic-Id", &clinic_a_hdr), ("If-Match", &note_etag)],
            Some(json!({
                "note_type": "SOAP",
                "subjective": "Patient reports improved energy and tolerating statin.",
                "objective": "BP 120/76 mmHg, HR 70 bpm.",
                "assessment": "Controlled hyperlipidemia",
                "plan": "Repeat fasting lipid panel in 12 weeks"
            })),
        )
        .await;
    assert_eq!(ok_patch.status, StatusCode::OK, "{:?}", ok_patch.body);
    assert_eq!(ok_patch.body["ai_draft_applied"].as_bool(), Some(true));

    // Cannot append amendment to unsigned draft -> 422
    let early_amend = h
        .request(
            Method::POST,
            &format!("/api/v1/clinical-notes/{note_id}/amendments"),
            Some(&doctor_a_token),
            &[("X-Clinic-Id", &clinic_a_hdr)],
            Some(json!({
                "section_amended": "General",
                "reason": "Early test reason",
                "amendment_text": "Should fail while unsigned"
            })),
        )
        .await;
    assert_eq!(early_amend.status, StatusCode::UNPROCESSABLE_ENTITY);

    // 3. POST /clinical-notes/{id}/sign -> immutable + SHA-256 + HMAC
    let sign_resp = h
        .request(
            Method::POST,
            &format!("/api/v1/clinical-notes/{note_id}/sign"),
            Some(&doctor_a_token),
            &[("X-Clinic-Id", &clinic_a_hdr)],
            None,
        )
        .await;
    assert_eq!(sign_resp.status, StatusCode::OK, "{:?}", sign_resp.body);
    assert_eq!(sign_resp.body["is_signed"].as_bool(), Some(true));
    assert_eq!(
        sign_resp.body["content_sha256"].as_str().map(str::len),
        Some(64)
    );
    assert!(sign_resp.body["signature_hash"].as_str().is_some());

    // Direct PATCH on signed note is blocked -> 422
    let blocked_patch = h
        .request(
            Method::PATCH,
            &format!("/api/v1/clinical-notes/{note_id}"),
            Some(&doctor_a_token),
            &[("X-Clinic-Id", &clinic_a_hdr)],
            Some(json!({ "note_type": "SOAP", "subjective": "Tamper after sign" })),
        )
        .await;
    assert_eq!(blocked_patch.status, StatusCode::UNPROCESSABLE_ENTITY);

    // Append two sequential amendments -> sequence 1 and 2
    for (expected_seq, text) in [
        (1, "Late lipid panel showed LDL 92 mg/dL."),
        (2, "Patient notified via portal of normal lab range."),
    ] {
        let am = h
            .request(
                Method::POST,
                &format!("/api/v1/clinical-notes/{note_id}/amendments"),
                Some(&doctor_a_token),
                &[("X-Clinic-Id", &clinic_a_hdr)],
                Some(json!({
                    "section_amended": "Plan",
                    "reason": "Late diagnostic lab result update",
                    "amendment_text": text
                })),
            )
            .await;
        assert_eq!(am.status, StatusCode::CREATED, "{:?}", am.body);
        assert_eq!(am.body["amendment_sequence"].as_i64(), Some(expected_seq));
    }

    let list_am = h
        .request(
            Method::GET,
            &format!("/api/v1/clinical-notes/{note_id}/amendments"),
            Some(&pat_token),
            &[],
            None,
        )
        .await;
    assert_eq!(list_am.status, StatusCode::OK, "{:?}", list_am.body);
    assert_eq!(list_am.body["data"].as_array().unwrap().len(), 2);

    // 4. POST /encounters/{id}/diagnoses
    let diag = h
        .request(
            Method::POST,
            &format!("/api/v1/encounters/{enc_id}/diagnoses"),
            Some(&doctor_a_token),
            &[("X-Clinic-Id", &clinic_a_hdr)],
            Some(json!({
                "icd10_code": "e78.5",
                "icd10_description": "Hyperlipidemia, unspecified",
                "diagnosis_type": "Primary",
                "clinical_status": "Active"
            })),
        )
        .await;
    assert_eq!(diag.status, StatusCode::CREATED, "{:?}", diag.body);
    assert_eq!(diag.body["icd10_code"].as_str(), Some("E78.5"));

    // 5. Care Plans & Tasks (cross-clinic nurse rejection, create, patch materializes new task, patient & nurse update)
    let bad_nurse_cp = h
        .request(
            Method::POST,
            &format!("/api/v1/encounters/{enc_id}/care-plan"),
            Some(&doctor_a_token),
            &[("X-Clinic-Id", &clinic_a_hdr)],
            Some(json!({
                "title": "Cross-clinic Nurse Test",
                "assigned_nurse_staff_id": nurse_b_staff_id,
                "goals": [{ "title": "Walk 30 min daily" }]
            })),
        )
        .await;
    assert_eq!(bad_nurse_cp.status, StatusCode::BAD_REQUEST);

    // Receptionist staff_id in same clinic cannot be assigned as assigned_nurse_staff_id
    let recep_staff_id: Uuid =
        sqlx::query_scalar("SELECT id FROM staff_members WHERE user_id = $1 AND clinic_id = $2")
            .bind(fix_a.receptionist_user_id)
            .bind(fix_a.clinic_id)
            .fetch_one(&h.owner_pool)
            .await
            .expect("fetch recep staff id");
    let non_nurse_cp = h
        .request(
            Method::POST,
            &format!("/api/v1/encounters/{enc_id}/care-plan"),
            Some(&doctor_a_token),
            &[("X-Clinic-Id", &clinic_a_hdr)],
            Some(json!({
                "title": "Non-Nurse Role Test",
                "assigned_nurse_staff_id": recep_staff_id,
                "goals": [{ "title": "Check vitals" }]
            })),
        )
        .await;
    assert_eq!(non_nurse_cp.status, StatusCode::BAD_REQUEST);

    let cp_create = h
        .request(
            Method::POST,
            &format!("/api/v1/encounters/{enc_id}/care-plan"),
            Some(&doctor_a_token),
            &[("X-Clinic-Id", &clinic_a_hdr)],
            Some(json!({
                "title": "Heart Health Care Plan",
                "assigned_nurse_staff_id": nurse_a_staff_id,
                "goals": [{ "title": "Log morning blood pressure", "cadence": "Daily" }],
                "lifestyle_instructions": "Low-sodium Mediterranean diet"
            })),
        )
        .await;
    assert_eq!(
        cp_create.status,
        StatusCode::CREATED,
        "{:?}",
        cp_create.body
    );
    let task1_id = cp_create.body["tasks"][0]["id"]
        .as_str()
        .expect("derived task 1")
        .to_string();

    // PATCH care-plan adds a second goal and materializes a 2nd CarePlanTask without duplicating the 1st
    let cp_patch = h
        .request(
            Method::PATCH,
            &format!("/api/v1/encounters/{enc_id}/care-plan"),
            Some(&doctor_a_token),
            &[("X-Clinic-Id", &clinic_a_hdr)],
            Some(json!({
                "title": "Heart Health Care Plan v2",
                "assigned_nurse_staff_id": nurse_a_staff_id,
                "goals": [
                    { "title": "Log morning blood pressure", "cadence": "Daily" },
                    { "title": "30-minute brisk walk", "cadence": "5 days/week" }
                ],
                "status": "Active"
            })),
        )
        .await;
    assert_eq!(cp_patch.status, StatusCode::OK, "{:?}", cp_patch.body);
    assert_eq!(cp_patch.body["tasks"].as_array().unwrap().len(), 2);

    // Patient lists care plans and marks task 1 Completed (RLS patient-writable policy!)
    let pat_plans = h
        .request(
            Method::GET,
            &format!("/api/v1/patients/{patient_id}/care-plans"),
            Some(&pat_token),
            &[],
            None,
        )
        .await;
    assert_eq!(pat_plans.status, StatusCode::OK, "{:?}", pat_plans.body);
    assert_eq!(pat_plans.body["data"].as_array().unwrap().len(), 1);

    let pat_task_done = h
        .request(
            Method::PATCH,
            &format!("/api/v1/care-plan-tasks/{task1_id}"),
            Some(&pat_token),
            &[],
            Some(json!({ "status": "Completed", "outcome_notes": "BP 118/76 at home" })),
        )
        .await;
    assert_eq!(
        pat_task_done.status,
        StatusCode::OK,
        "{:?}",
        pat_task_done.body
    );
    assert_eq!(pat_task_done.body["status"].as_str(), Some("Completed"));

    // Nurse fetches assigned queue via GET /care-plan-tasks?status=Pending
    let nurse_queue = h
        .request(
            Method::GET,
            "/api/v1/care-plan-tasks?status=Pending&limit=20",
            Some(&nurse_a_token),
            &[("X-Clinic-Id", &clinic_a_hdr)],
            None,
        )
        .await;
    assert_eq!(nurse_queue.status, StatusCode::OK, "{:?}", nurse_queue.body);
    assert!(!nurse_queue.body["data"].as_array().unwrap().is_empty());

    // 6. Referrals: cross-clinic Internal department rejected, External valid
    let bad_ref = h
        .request(
            Method::POST,
            &format!("/api/v1/encounters/{enc_id}/referrals"),
            Some(&doctor_a_token),
            &[("X-Clinic-Id", &clinic_a_hdr)],
            Some(json!({
                "referral_type": "Internal",
                "target_department_id": fix_b.department_id,
                "urgency": "Routine",
                "clinical_summary": "Cross clinic department test summary",
                "reason_for_referral": "Should fail clinic check"
            })),
        )
        .await;
    assert_eq!(bad_ref.status, StatusCode::BAD_REQUEST);

    let ok_ref = h
        .request(
            Method::POST,
            &format!("/api/v1/encounters/{enc_id}/referrals"),
            Some(&doctor_a_token),
            &[("X-Clinic-Id", &clinic_a_hdr)],
            Some(json!({
                "referral_type": "External",
                "external_facility_name": "King Faisal Cardiac Center",
                "external_specialist_name": "Dr. Tariq Al-Mansoor",
                "urgency": "Urgent",
                "clinical_summary": "Elevated LDL with family history of premature CAD",
                "reason_for_referral": "Preventive cardiology lipid clinic evaluation"
            })),
        )
        .await;
    assert_eq!(ok_ref.status, StatusCode::CREATED, "{:?}", ok_ref.body);
    assert_eq!(ok_ref.body["status"].as_str(), Some("Issued"));

    // 7. POST /encounters/{id}/finalize -> Encounter Finalized + Appointment Completed + duplicate 422
    let fin = h
        .request(
            Method::POST,
            &format!("/api/v1/encounters/{enc_id}/finalize"),
            Some(&doctor_a_token),
            &[("X-Clinic-Id", &clinic_a_hdr)],
            Some(json!({ "follow_up_window_days": 7, "follow_up_message_limit": 10 })),
        )
        .await;
    assert_eq!(fin.status, StatusCode::OK, "{:?}", fin.body);
    assert_eq!(fin.body["status"].as_str(), Some("Finalized"));
    assert_eq!(fin.body["follow_up_message_limit"].as_i64(), Some(10));

    let appt_status: String =
        sqlx::query_scalar("SELECT status::TEXT FROM appointments WHERE id = $1")
            .bind(appt_id)
            .fetch_one(&h.owner_pool)
            .await
            .expect("check appointment completed");
    assert_eq!(appt_status, "Completed");

    let dup_fin = h
        .request(
            Method::POST,
            &format!("/api/v1/encounters/{enc_id}/finalize"),
            Some(&doctor_a_token),
            &[("X-Clinic-Id", &clinic_a_hdr)],
            Some(json!({ "follow_up_window_days": 7, "follow_up_message_limit": 10 })),
        )
        .await;
    assert_eq!(dup_fin.status, StatusCode::UNPROCESSABLE_ENTITY);
}
