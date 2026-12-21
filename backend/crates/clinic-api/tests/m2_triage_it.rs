mod common;

use axum::http::{Method, StatusCode};
use chrono::{Duration, Utc};
use common::{unique_suffix, TestHarness, TEST_PASSWORD};
use serde_json::json;
use uuid::Uuid;

async fn setup_nurse(
    h: &TestHarness,
    clinic_id: Uuid,
    branch_id: Uuid,
    tag: &str,
) -> (String, Uuid) {
    let suffix = unique_suffix();
    let email = format!("nurse.{tag}.{suffix}@test.local");
    let pw_hash = h
        .state
        .passwords
        .hash_password(TEST_PASSWORD)
        .await
        .expect("hash");

    let user_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO users (email, password_hash, role, full_name, account_status)
        VALUES ($1::citext, $2, 'Nurse'::user_role, 'Triage Nurse', 'Active'::account_status)
        RETURNING id
        "#,
    )
    .bind(&email)
    .bind(&pw_hash)
    .fetch_one(&h.owner_pool)
    .await
    .expect("insert nurse user");

    let staff_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO staff_members (user_id, clinic_id, branch_id, staff_role, employee_code, job_title)
        VALUES ($1, $2, $3, 'Nurse'::staff_role, $4, 'Registered Triage Nurse')
        RETURNING id
        "#,
    )
    .bind(user_id)
    .bind(clinic_id)
    .bind(branch_id)
    .bind(format!("NUR-{suffix}"))
    .fetch_one(&h.owner_pool)
    .await
    .expect("insert nurse staff_member");

    let auth = h.login(&email, TEST_PASSWORD).await;
    let token = auth["access_token"].as_str().expect("token").to_string();
    (token, staff_id)
}

async fn book_patient_appointment(
    h: &TestHarness,
    fix: &common::ClinicFixture,
    tag: &str,
) -> (String, Uuid, Uuid) {
    let suffix = unique_suffix();
    let target_date = (Utc::now() + Duration::days(4)).date_naive();
    h.seed_daily_template(fix, target_date).await;

    let auth = h
        .register_and_verify_patient(
            Some(&format!("pat.{tag}.{suffix}@test.local")),
            None,
            &format!("Patient {tag}"),
        )
        .await;
    let token = auth["access_token"].as_str().expect("token").to_string();
    let patient_id =
        Uuid::parse_str(auth["user"]["patient_id"].as_str().expect("pid")).expect("uuid");
    h.sign_all_pending_consents(&token, patient_id).await;

    let slots_url = format!(
        "/api/v1/discovery/doctors/{}/slots?branch_id={}&visit_type=Video&date_from={target_date}&date_to={target_date}",
        fix.doctor_id, fix.branch_id
    );
    let slots_resp = h.request(Method::GET, &slots_url, None, &[], None).await;
    assert_eq!(slots_resp.status, StatusCode::OK);
    let start_at = slots_resp.body["slots"][0]["start_at"]
        .as_str()
        .expect("slot start_at")
        .to_string();

    let idem = format!("it-triage-book-{}", Uuid::now_v7());
    let ck = h
        .request(
            Method::POST,
            "/api/v1/appointments/checkout",
            Some(&token),
            &[("Idempotency-Key", idem.as_str())],
            Some(json!({
                "clinic_id": fix.clinic_id,
                "branch_id": fix.branch_id,
                "department_id": fix.department_id,
                "doctor_id": fix.doctor_id,
                "visit_type": "Video",
                "scheduled_start_at": start_at
            })),
        )
        .await;
    assert_eq!(ck.status, StatusCode::CREATED, "checkout: {}", ck.body);
    let appt_id =
        Uuid::parse_str(ck.body["appointment"]["id"].as_str().expect("appt id")).expect("uuid");
    (token, patient_id, appt_id)
}

#[tokio::test]
async fn triage_questionnaires_patient_submit_nurse_vitals_etag_and_break_glass() {
    let Some(h) = TestHarness::connect_if_configured().await else {
        return;
    };

    let fix_a = h.create_clinic_fixture("trga").await;
    let fix_b = h.create_clinic_fixture("trgb").await;
    let (nurse_token, nurse_staff_id) =
        setup_nurse(&h, fix_a.clinic_id, fix_a.branch_id, "trga").await;
    let (patient_token, patient_id, appt_id) = book_patient_appointment(&h, &fix_a, "trga").await;

    let q_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO triage_questionnaires (clinic_id, department_id, name, name_ar, version, questions_schema, is_active)
        VALUES ($1, $2, 'Cardiology Intake', 'Ø§Ø³ØªØ¨ÙŠØ§Ù† Ø§Ù„Ù‚Ù„Ø¨', 1,
                '[{"id":"chest_pain","label":"Chest pain?","type":"boolean"}]'::jsonb, TRUE)
        RETURNING id
        "#,
    )
    .bind(fix_a.clinic_id)
    .bind(fix_a.department_id)
    .fetch_one(&h.owner_pool)
    .await
    .expect("seed triage questionnaire");

    // 1. Fetch active questionnaires for department
    let cid_a = fix_a.clinic_id.to_string();
    let q_resp = h
        .request(
            Method::GET,
            &format!(
                "/api/v1/triage/questionnaires?department_id={}",
                fix_a.department_id
            ),
            Some(&patient_token),
            &[("X-Clinic-Id", cid_a.as_str())],
            None,
        )
        .await;
    assert_eq!(
        q_resp.status,
        StatusCode::OK,
        "questionnaires: {}",
        q_resp.body
    );
    let q_ids: Vec<&str> = q_resp.body["data"]
        .as_array()
        .expect("data")
        .iter()
        .filter_map(|x| x["id"].as_str())
        .collect();
    assert!(q_ids.contains(&q_id.to_string().as_str()));

    // 2. Reject invalid physiological BP ordering (systolic <= diastolic)
    let bad_bp = h
        .request(
            Method::POST,
            &format!("/api/v1/appointments/{appt_id}/triage"),
            Some(&patient_token),
            &[],
            Some(json!({
                "questionnaire_id": q_id,
                "chief_complaint": "Dizziness and fatigue",
                "symptom_severity": "Moderate",
                "bp_systolic": 80,
                "bp_diastolic": 95
            })),
        )
        .await;
    assert_eq!(bad_bp.status, StatusCode::BAD_REQUEST);
    assert_eq!(bad_bp.body["code"], json!("VALIDATION_ERROR"));

    // 3. Patient submits valid pre-visit triage
    let submit = h
        .request(
            Method::POST,
            &format!("/api/v1/appointments/{appt_id}/triage"),
            Some(&patient_token),
            &[],
            Some(json!({
                "questionnaire_id": q_id,
                "chief_complaint": "Intermittent chest tightness on stairs",
                "symptom_severity": "Moderate",
                "questionnaire_responses": { "chest_pain": true },
                "bp_systolic": 134,
                "bp_diastolic": 86,
                "heart_rate_bpm": 88,
                "spo2_percent": 97
            })),
        )
        .await;
    assert_eq!(
        submit.status,
        StatusCode::CREATED,
        "submit: {}",
        submit.body
    );
    assert_eq!(submit.body["vitals_source"], json!("PatientSelfReported"));
    let initial_etag = submit
        .headers
        .get("etag")
        .expect("ETag header")
        .to_str()
        .expect("etag str")
        .to_string();

    // 4. Nurse PATCH with stale ETag -> 412 CONCURRENT_MODIFICATION + current_etag
    let stale = h
        .request(
            Method::PATCH,
            &format!("/api/v1/appointments/{appt_id}/triage"),
            Some(&nurse_token),
            &[("X-Clinic-Id", cid_a.as_str()), ("If-Match", "W/\"1\"")],
            Some(json!({
                "chief_complaint": "Updated by nurse",
                "symptom_severity": "Severe",
                "bp_systolic": 185,
                "bp_diastolic": 110,
                "urgent_flag": true
            })),
        )
        .await;
    assert_eq!(
        stale.status,
        StatusCode::PRECONDITION_FAILED,
        "stale: {}",
        stale.body
    );
    assert_eq!(stale.body["code"], json!("CONCURRENT_MODIFICATION"));
    assert_eq!(stale.body["current_etag"], json!(initial_etag));

    // 5. Nurse PATCH with valid If-Match -> 200 NurseVerified + reviewed_by_staff_id
    let verified = h
        .request(
            Method::PATCH,
            &format!("/api/v1/appointments/{appt_id}/triage"),
            Some(&nurse_token),
            &[
                ("X-Clinic-Id", cid_a.as_str()),
                ("If-Match", initial_etag.as_str()),
            ],
            Some(json!({
                "chief_complaint": "Intermittent chest tightness â€” verified elevated BP",
                "symptom_severity": "Severe",
                "bp_systolic": 182,
                "bp_diastolic": 108,
                "heart_rate_bpm": 104,
                "spo2_percent": 96,
                "urgent_flag": true,
                "urgent_notes": "Hypertensive urgency â€” prioritize cardiology review"
            })),
        )
        .await;
    assert_eq!(
        verified.status,
        StatusCode::OK,
        "verified: {}",
        verified.body
    );
    assert_eq!(verified.body["vitals_source"], json!("NurseVerified"));
    assert_eq!(
        verified.body["reviewed_by_staff_id"],
        json!(nurse_staff_id.to_string())
    );
    assert_eq!(verified.body["urgent_flag"], json!(true));

    // 6. Cross-clinic Doctor denied normally (404/403 under RLS), allowed read-only under Break-Glass
    let doc_b_auth = h.login(&fix_b.doctor_email, TEST_PASSWORD).await;
    let doc_b_token = doc_b_auth["access_token"]
        .as_str()
        .expect("doc b token")
        .to_string();
    let cid_b = fix_b.clinic_id.to_string();
    let denied = h
        .request(
            Method::GET,
            &format!("/api/v1/appointments/{appt_id}/triage"),
            Some(&doc_b_token),
            &[("X-Clinic-Id", cid_b.as_str())],
            None,
        )
        .await;
    assert!(matches!(
        denied.status,
        StatusCode::FORBIDDEN | StatusCode::NOT_FOUND
    ));

    let bg = h
        .request(
            Method::POST,
            "/api/v1/compliance/break-glass",
            Some(&doc_b_token),
            &[("X-Clinic-Id", cid_b.as_str())],
            Some(json!({
                "patient_id": patient_id,
                "clinical_justification": "Emergency cardiac escalation requiring triage vitals review."
            })),
        )
        .await;
    assert_eq!(bg.status, StatusCode::CREATED, "bg: {}", bg.body);
    let bg_id = bg.body["id"].as_str().expect("bg id");

    let bg_read = h
        .request(
            Method::GET,
            &format!("/api/v1/appointments/{appt_id}/triage"),
            Some(&doc_b_token),
            &[("X-Clinic-Id", cid_b.as_str()), ("X-Break-Glass-Id", bg_id)],
            None,
        )
        .await;
    assert_eq!(bg_read.status, StatusCode::OK, "bg read: {}", bg_read.body);
    assert!(bg_read.headers.contains_key("x-break-glass-expires-at"));

    let bg_write = h
        .request(
            Method::PATCH,
            &format!("/api/v1/appointments/{appt_id}/triage"),
            Some(&doc_b_token),
            &[("X-Clinic-Id", cid_b.as_str()), ("X-Break-Glass-Id", bg_id)],
            Some(json!({
                "chief_complaint": "Attempted write under break-glass",
                "symptom_severity": "Mild"
            })),
        )
        .await;
    assert_eq!(bg_write.status, StatusCode::FORBIDDEN);
    assert_eq!(bg_write.body["code"], json!("BREAK_GLASS_READ_ONLY"));
}
