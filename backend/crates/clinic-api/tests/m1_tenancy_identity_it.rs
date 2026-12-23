mod common;

use axum::http::{Method, StatusCode};
use chrono::{Duration, Utc};
use common::{unique_suffix, TestHarness, TEST_PASSWORD};
use serde_json::json;
use uuid::Uuid;

#[tokio::test]
async fn cross_clinic_tenant_isolation_enforced_under_nobypassrls() {
    let Some(h) = TestHarness::connect_if_configured().await else {
        return;
    };

    let clinic_a = h.create_clinic_fixture("isoa").await;
    let clinic_b = h.create_clinic_fixture("isob").await;

    let admin_a = h.login(&clinic_a.admin_email, TEST_PASSWORD).await;
    let token_a = admin_a["access_token"].as_str().expect("admin a token");
    let hdr_a = clinic_a.clinic_id.to_string();
    let hdr_b = clinic_b.clinic_id.to_string();

    // 1. Admin A listing branches sees ONLY Clinic A's branch (never Clinic B)
    let branches = h
        .request(
            Method::GET,
            "/api/v1/admin/branches",
            Some(token_a),
            &[("X-Clinic-Id", hdr_a.as_str())],
            None,
        )
        .await;
    assert_eq!(branches.status, StatusCode::OK);
    let branch_ids: Vec<&str> = branches.body["data"]
        .as_array()
        .expect("branches array")
        .iter()
        .filter_map(|b| b["id"].as_str())
        .collect();
    assert!(branch_ids.contains(&clinic_a.branch_id.to_string().as_str()));
    assert!(!branch_ids.contains(&clinic_b.branch_id.to_string().as_str()));

    // 2. Spoofing X-Clinic-Id to Clinic B is rejected by RBAC/JWT clinic_ids check
    let spoofed = h
        .request(
            Method::GET,
            "/api/v1/admin/branches",
            Some(token_a),
            &[("X-Clinic-Id", hdr_b.as_str())],
            None,
        )
        .await;
    assert_eq!(spoofed.status, StatusCode::FORBIDDEN);

    // 3. Attempting to mutate Clinic B's room under Clinic A's context fails under RLS (404)
    let cross_mutate = h
        .request(
            Method::PATCH,
            &format!("/api/v1/admin/rooms/{}", clinic_b.room_id),
            Some(token_a),
            &[("X-Clinic-Id", hdr_a.as_str())],
            Some(json!({
                "branch_id": clinic_a.branch_id,
                "room_number": "HIJACK-01",
                "name": "Unauthorized Hijack"
            })),
        )
        .await;
    assert_eq!(cross_mutate.status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn doctor_verification_approval_and_license_expiry_sweeper() {
    let Some(h) = TestHarness::connect_if_configured().await else {
        return;
    };

    let fix = h.create_clinic_fixture("docver").await;
    let suffix = unique_suffix();
    let pw_hash = h
        .state
        .passwords
        .hash_password(TEST_PASSWORD)
        .await
        .expect("hash");

    // Seed a Pending doctor in Clinic A
    let pending_doc_email = format!("pending.doc.{suffix}@test.local");
    let doc_user_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO users (email, email_verified_at, password_hash, role, full_name, full_name_ar, account_status)
        VALUES ($1, now(), $2, 'Doctor'::user_role, 'Dr. Pending Verification', 'د. قيد التحقق', 'Active'::account_status)
        RETURNING id
        "#,
    )
    .bind(&pending_doc_email)
    .bind(&pw_hash)
    .fetch_one(&h.owner_pool)
    .await
    .expect("insert pending doctor user");

    let doc_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO doctors (
            user_id, primary_clinic_id, license_number, license_expires_at,
            verification_status, is_accepting_patients
        )
        VALUES ($1, $2, $3, $4, 'Pending'::doctor_verification_status, TRUE)
        RETURNING id
        "#,
    )
    .bind(doc_user_id)
    .bind(fix.clinic_id)
    .bind(format!("PEND-{suffix}"))
    .bind(Utc::now().date_naive() + Duration::days(180))
    .fetch_one(&h.owner_pool)
    .await
    .expect("insert pending doctor");

    sqlx::query(
        "INSERT INTO clinic_doctors (clinic_id, branch_id, doctor_id, is_primary_branch) VALUES ($1, $2, $3, TRUE)",
    )
    .bind(fix.clinic_id)
    .bind(fix.branch_id)
    .bind(doc_id)
    .execute(&h.owner_pool)
    .await
    .expect("assign clinic_doctors");

    // 1. Doctor submits credentials
    let doc_login = h.login(&pending_doc_email, TEST_PASSWORD).await;
    let doc_token = doc_login["access_token"].as_str().expect("doc token");
    let clinic_hdr = fix.clinic_id.to_string();

    let submit = h
        .request(
            Method::POST,
            "/api/v1/doctors/me/credentials/submit",
            Some(doc_token),
            &[("X-Clinic-Id", clinic_hdr.as_str())],
            Some(json!({
                "license_number": format!("SCFHS-VER-{suffix}"),
                "license_issuing_authority": "SCFHS",
                "license_expires_at": (Utc::now().date_naive() + Duration::days(365)).to_string(),
                "license_document_storage_key": format!("licenses/{doc_id}.pdf")
            })),
        )
        .await;
    assert_eq!(submit.status, StatusCode::OK, "submit: {}", submit.body);

    // 2. Admin approves doctor from verification queue
    let admin_login = h.login(&fix.admin_email, TEST_PASSWORD).await;
    let admin_token = admin_login["access_token"].as_str().expect("admin token");

    let approved = h
        .request(
            Method::POST,
            &format!("/api/v1/admin/doctors/{doc_id}/approve"),
            Some(admin_token),
            &[("X-Clinic-Id", clinic_hdr.as_str())],
            None,
        )
        .await;
    assert_eq!(approved.status, StatusCode::OK);
    assert_eq!(approved.body["verification_status"], json!("Approved"));

    // 3. Doctor is now visible in public discovery
    let disc = h
        .request(
            Method::GET,
            &format!("/api/v1/discovery/doctors/{doc_id}"),
            None,
            &[],
            None,
        )
        .await;
    assert_eq!(disc.status, StatusCode::OK);
    assert_eq!(disc.body["id"], json!(doc_id.to_string()));

    // 4. Expire license date & invoke doctor_license_expiry_sweeper -> auto-Suspended
    sqlx::query("UPDATE doctors SET license_expires_at = CURRENT_DATE - 1 WHERE id = $1")
        .bind(doc_id)
        .execute(&h.owner_pool)
        .await
        .expect("backdate license expiry");

    clinic_worker::jobs::sweep_expired_doctor_licenses(
        &h.worker_pool,
        &h.state.adapters,
        &h.state.realtime,
    )
    .await;

    let (status_after, accepting_after): (String, bool) = sqlx::query_as(
        "SELECT verification_status::TEXT, is_accepting_patients FROM doctors WHERE id = $1",
    )
    .bind(doc_id)
    .fetch_one(&h.owner_pool)
    .await
    .expect("read verification_status");
    assert_eq!(status_after, "Expired");
    assert!(!accepting_after);
}

#[tokio::test]
async fn dependent_profile_header_scoping_and_patient_isolation() {
    let Some(h) = TestHarness::connect_if_configured().await else {
        return;
    };

    let suffix = unique_suffix();
    let guardian_auth = h
        .register_and_verify_patient(
            Some(&format!("guardian.{suffix}@test.local")),
            None,
            "Guardian Parent",
        )
        .await;
    let guardian_token = guardian_auth["access_token"].as_str().expect("gtoken");

    let other_auth = h
        .register_and_verify_patient(
            Some(&format!("stranger.{suffix}@test.local")),
            None,
            "Other Patient",
        )
        .await;
    let other_token = other_auth["access_token"].as_str().expect("otoken");

    // 1. Guardian creates dependent profile
    let dep = h
        .request(
            Method::POST,
            "/api/v1/patients/me/dependents",
            Some(guardian_token),
            &[],
            Some(json!({
                "guardian_relationship": "Child",
                "first_name": "Lina",
                "last_name": "Guardian",
                "date_of_birth": "2018-09-10",
                "biological_sex": "Female",
                "nationality_code": "SA"
            })),
        )
        .await;
    assert_eq!(
        dep.status,
        StatusCode::CREATED,
        "create dependent: {}",
        dep.body
    );
    let dep_id = dep.body["id"].as_str().expect("dependent id");

    // 2. Guardian switches active profile via X-Patient-Profile-Id -> dashboard & profile succeed
    let dash = h
        .request(
            Method::GET,
            "/api/v1/patients/me/dashboard",
            Some(guardian_token),
            &[("X-Patient-Profile-Id", dep_id)],
            None,
        )
        .await;
    assert_eq!(dash.status, StatusCode::OK);

    let dep_get = h
        .request(
            Method::GET,
            &format!("/api/v1/patients/{dep_id}"),
            Some(guardian_token),
            &[("X-Patient-Profile-Id", dep_id)],
            None,
        )
        .await;
    assert_eq!(dep_get.status, StatusCode::OK);
    assert_eq!(dep_get.body["first_name"], json!("Lina"));

    // 3. Unrelated patient cannot read dependent or spoof X-Patient-Profile-Id
    let stranger_get = h
        .request(
            Method::GET,
            &format!("/api/v1/patients/{dep_id}"),
            Some(other_token),
            &[],
            None,
        )
        .await;
    assert_eq!(stranger_get.status, StatusCode::FORBIDDEN);

    let stranger_hdr = h
        .request(
            Method::GET,
            "/api/v1/patients/me/dashboard",
            Some(other_token),
            &[("X-Patient-Profile-Id", dep_id)],
            None,
        )
        .await;
    assert_eq!(stranger_hdr.status, StatusCode::FORBIDDEN);
}
