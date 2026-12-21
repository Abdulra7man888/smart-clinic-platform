mod common;

use axum::http::{Method, StatusCode};
use chrono::{Duration, Utc};
use common::{TestHarness, TEST_PASSWORD};
use serde_json::json;
use uuid::Uuid;

#[tokio::test]
async fn auth_signup_mfa_and_refresh_reuse_revokes_session_family() {
    let Some(h) = TestHarness::connect_if_configured().await else {
        return;
    };

    let suffix = &Uuid::now_v7().simple().to_string()[..8];
    let email = format!("auth.it.{suffix}@test.local");

    // 1. Register -> OTP outbox -> verify OTP -> active tokens
    let auth = h
        .register_and_verify_patient(Some(&email), None, "Auth Integration Patient")
        .await;
    let access_1 = auth["access_token"].as_str().expect("access_token");
    let refresh_1 = auth["refresh_token"].as_str().expect("refresh_token");

    // Drain outbox OTP worker job to verify worker processes auth.otp.dispatch cleanly
    clinic_worker::jobs::drain_outbox_batch(&h.worker_pool, &h.state.adapters, &h.state.config)
        .await;

    // 2. Enroll & confirm TOTP MFA
    let setup = h
        .request(
            Method::POST,
            "/api/v1/auth/mfa/setup",
            Some(access_1),
            &[],
            None,
        )
        .await;
    assert_eq!(setup.status, StatusCode::OK, "mfa setup: {}", setup.body);
    let uri = setup.body["otpauth_uri"].as_str().expect("otpauth_uri");
    let totp_code = TestHarness::totp_code_from_uri(uri);

    let confirm = h
        .request(
            Method::POST,
            "/api/v1/auth/mfa/confirm",
            Some(access_1),
            &[],
            Some(json!({ "totp_code": totp_code })),
        )
        .await;
    assert_eq!(confirm.status, StatusCode::OK);
    assert_eq!(confirm.body["mfa_enabled"], json!(true));

    // 3. Re-login now requires MFA challenge -> verify TOTP -> fresh session
    let challenge_resp = h.login(&email, TEST_PASSWORD).await;
    assert_eq!(challenge_resp["mfa_required"], json!(true));
    let challenge_token = challenge_resp["mfa_challenge_token"]
        .as_str()
        .expect("mfa_challenge_token");

    let mfa_login = h
        .request(
            Method::POST,
            "/api/v1/auth/mfa/verify",
            None,
            &[],
            Some(json!({
                "mfa_challenge_token": challenge_token,
                "code": TestHarness::totp_code_from_uri(uri)
            })),
        )
        .await;
    assert_eq!(mfa_login.status, StatusCode::OK);
    let access_mfa = mfa_login.body["access_token"].as_str().expect("mfa access");

    // 4. Refresh token rotation -> replaying rotated token revokes entire session family!
    let rotated = h
        .request(
            Method::POST,
            "/api/v1/auth/refresh",
            None,
            &[],
            Some(json!({ "refresh_token": refresh_1 })),
        )
        .await;
    assert_eq!(rotated.status, StatusCode::OK);
    let refresh_2 = rotated.body["refresh_token"]
        .as_str()
        .expect("rotated refresh");

    // Replay stale refresh_1 -> 401 + family-wide revocation
    let replay = h
        .request(
            Method::POST,
            "/api/v1/auth/refresh",
            None,
            &[],
            Some(json!({ "refresh_token": refresh_1 })),
        )
        .await;
    assert_eq!(replay.status, StatusCode::UNAUTHORIZED);

    // Subsequent refresh with refresh_2 must now fail because the entire family was revoked
    let after_revoke = h
        .request(
            Method::POST,
            "/api/v1/auth/refresh",
            None,
            &[],
            Some(json!({ "refresh_token": refresh_2 })),
        )
        .await;
    assert_eq!(after_revoke.status, StatusCode::UNAUTHORIZED);

    // Even the sibling MFA session access token is immediately rejected via Redis session revocation
    let me_after = h
        .request(Method::GET, "/api/v1/users/me", Some(access_mfa), &[], None)
        .await;
    assert_eq!(me_after.status, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn mandatory_consent_gate_blocks_until_signed() {
    let Some(h) = TestHarness::connect_if_configured().await else {
        return;
    };

    h.ensure_global_mandatory_consent().await;
    let fix = h.create_clinic_fixture("consent").await;
    let suffix = &Uuid::now_v7().simple().to_string()[..8];
    let email = format!("consent.{suffix}@test.local");
    let auth = h
        .register_and_verify_patient(Some(&email), None, "Consent Gate Patient")
        .await;
    let token = auth["access_token"].as_str().expect("access_token");
    let patient_id =
        Uuid::parse_str(auth["user"]["patient_id"].as_str().expect("patient_id")).expect("uuid");

    let d1 = (Utc::now() + Duration::days(2)).date_naive();
    let d2 = (Utc::now() + Duration::days(4)).date_naive();
    let waitlist_payload = json!({
        "clinic_id": fix.clinic_id,
        "branch_id": fix.branch_id,
        "doctor_id": fix.doctor_id,
        "preferred_visit_type": "Video",
        "preferred_date_from": d1,
        "preferred_date_to": d2
    });

    // Blocked with 403 CONSENT_REQUIRED + pending_templates before signing
    let blocked = h
        .request(
            Method::POST,
            "/api/v1/waitlist",
            Some(token),
            &[],
            Some(waitlist_payload.clone()),
        )
        .await;
    assert_eq!(blocked.status, StatusCode::FORBIDDEN);
    assert_eq!(blocked.body["code"], json!("CONSENT_REQUIRED"));
    assert!(
        blocked.body["pending_templates"]
            .as_array()
            .map(|a| !a.is_empty())
            .unwrap_or(false),
        "expected pending_templates in 403 payload: {}",
        blocked.body
    );

    // Sign all mandatory consents -> request succeeds
    h.sign_all_pending_consents(token, patient_id).await;
    let allowed = h
        .request(
            Method::POST,
            "/api/v1/waitlist",
            Some(token),
            &[],
            Some(waitlist_payload),
        )
        .await;
    assert_eq!(
        allowed.status,
        StatusCode::CREATED,
        "post-consent waitlist failed: {}",
        allowed.body
    );
}

#[tokio::test]
async fn walk_in_patient_claimed_via_phone_otp_preserves_mrn() {
    let Some(h) = TestHarness::connect_if_configured().await else {
        return;
    };

    let fix = h.create_clinic_fixture("walkin").await;
    let recep_login = h.login(&fix.receptionist_email, TEST_PASSWORD).await;
    let recep_token = recep_login["access_token"].as_str().expect("recep token");
    let clinic_hdr = fix.clinic_id.to_string();

    let suffix_num = (Uuid::now_v7().as_u128() % 10_000_000) as u32;
    let phone = format!("+96650{suffix_num:07}");

    let created = h
        .request(
            Method::POST,
            "/api/v1/patients/walk-in",
            Some(recep_token),
            &[("X-Clinic-Id", clinic_hdr.as_str())],
            Some(json!({
                "first_name": "Tariq",
                "last_name": "Walkin",
                "date_of_birth": "1991-05-14",
                "biological_sex": "Male",
                "nationality_code": "SA",
                "is_vat_exempt_citizen": true,
                "contact_phone": phone
            })),
        )
        .await;
    assert_eq!(
        created.status,
        StatusCode::CREATED,
        "walk-in failed: {}",
        created.body
    );
    let walkin_patient_id = created.body["id"].as_str().expect("walk-in patient id");

    // Patient later self-registers with matching phone + verifies OTP -> claims exact walk-in record
    let claimed = h
        .register_and_verify_patient(None, Some(&phone), "Tariq Walkin")
        .await;
    assert_eq!(
        claimed["user"]["patient_id"].as_str(),
        Some(walkin_patient_id),
        "OTP verification must claim existing walk-in patient record"
    );
}

#[tokio::test]
async fn break_glass_permits_audited_read_blocks_writes_and_honors_early_revoke() {
    let Some(h) = TestHarness::connect_if_configured().await else {
        return;
    };

    let fix = h.create_clinic_fixture("bg").await;
    let suffix = &Uuid::now_v7().simple().to_string()[..8];
    let patient_auth = h
        .register_and_verify_patient(
            Some(&format!("bg.patient.{suffix}@test.local")),
            None,
            "Emergency Patient",
        )
        .await;
    let patient_id =
        Uuid::parse_str(patient_auth["user"]["patient_id"].as_str().expect("pid")).expect("uuid");
    let patient_token = patient_auth["access_token"].as_str().expect("ptoken");

    let patient_profile = h
        .request(
            Method::GET,
            &format!("/api/v1/patients/{patient_id}"),
            Some(patient_token),
            &[],
            None,
        )
        .await;
    assert_eq!(patient_profile.status, StatusCode::OK);
    let mrn = patient_profile.body["mrn"].as_str().expect("patient mrn");

    let doc_login = h.login(&fix.doctor_email, TEST_PASSWORD).await;
    let doc_token = doc_login["access_token"].as_str().expect("doc token");
    let clinic_hdr = fix.clinic_id.to_string();

    // Without care relationship, Doctor is denied with break_glass_eligible = true
    let denied = h
        .request(
            Method::GET,
            &format!("/api/v1/patients/{patient_id}"),
            Some(doc_token),
            &[("X-Clinic-Id", clinic_hdr.as_str())],
            None,
        )
        .await;
    assert_eq!(denied.status, StatusCode::FORBIDDEN);
    assert_eq!(denied.body["break_glass_eligible"], json!(true));

    // Audited emergency lookup by MRN
    let lookup = h
        .request(
            Method::POST,
            "/api/v1/compliance/break-glass/lookup",
            Some(doc_token),
            &[("X-Clinic-Id", clinic_hdr.as_str())],
            Some(json!({ "mrn": mrn })),
        )
        .await;
    assert_eq!(lookup.status, StatusCode::OK);
    assert_eq!(lookup.body["patient_id"], json!(patient_id.to_string()));

    // Activate Break-Glass override
    let activated = h
        .request(
            Method::POST,
            "/api/v1/compliance/break-glass",
            Some(doc_token),
            &[("X-Clinic-Id", clinic_hdr.as_str())],
            Some(json!({
                "patient_id": patient_id,
                "clinical_justification": "Emergency ER triage for unresponsive patient presenting with acute chest pain."
            })),
        )
        .await;
    assert_eq!(
        activated.status,
        StatusCode::CREATED,
        "break-glass activate failed: {}",
        activated.body
    );
    let bg_id = activated.body["id"].as_str().expect("bg_id");

    // Read succeeds with X-Break-Glass-Id and returns X-Break-Glass-Expires-At header
    let read_ok = h
        .request(
            Method::GET,
            &format!("/api/v1/patients/{patient_id}"),
            Some(doc_token),
            &[
                ("X-Clinic-Id", clinic_hdr.as_str()),
                ("X-Break-Glass-Id", bg_id),
            ],
            None,
        )
        .await;
    assert_eq!(read_ok.status, StatusCode::OK);
    assert!(read_ok.headers.contains_key("x-break-glass-expires-at"));
    let etag = read_ok
        .headers
        .get("etag")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("*");

    // Write under Break-Glass MUST be rejected with 403 BREAK_GLASS_READ_ONLY
    let write_blocked = h
        .request(
            Method::PATCH,
            &format!("/api/v1/patients/{patient_id}"),
            Some(doc_token),
            &[
                ("X-Clinic-Id", clinic_hdr.as_str()),
                ("X-Break-Glass-Id", bg_id),
                ("If-Match", etag),
            ],
            Some(json!({ "blood_type": "O+" })),
        )
        .await;
    assert_eq!(write_blocked.status, StatusCode::FORBIDDEN);
    assert_eq!(write_blocked.body["code"], json!("BREAK_GLASS_READ_ONLY"));

    // Early revoke immediately invalidates the override
    let revoked = h
        .request(
            Method::POST,
            &format!("/api/v1/compliance/break-glass/{bg_id}/revoke"),
            Some(doc_token),
            &[("X-Clinic-Id", clinic_hdr.as_str())],
            None,
        )
        .await;
    assert_eq!(revoked.status, StatusCode::OK);

    let after_revoke = h
        .request(
            Method::GET,
            &format!("/api/v1/patients/{patient_id}"),
            Some(doc_token),
            &[
                ("X-Clinic-Id", clinic_hdr.as_str()),
                ("X-Break-Glass-Id", bg_id),
            ],
            None,
        )
        .await;
    assert_eq!(after_revoke.status, StatusCode::FORBIDDEN);
}
