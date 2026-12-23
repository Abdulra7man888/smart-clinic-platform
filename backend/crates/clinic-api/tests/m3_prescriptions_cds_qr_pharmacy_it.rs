mod common;

use axum::http::{Method, StatusCode};
use chrono::{Duration, Utc};
use common::{unique_suffix, TestHarness, TEST_PASSWORD};
use serde_json::json;
use uuid::Uuid;

/// End-to-end PG16 (`NOBYPASSRLS`) integration test covering Milestone 3 Slice 3 (all 11 endpoints):
/// 1. `POST /prescriptions/cds-check` (Drug-Allergy & cross-reactivity detection)
/// 2. `POST /encounters/{id}/prescriptions` + `POST /prescriptions/{id}/items`
/// 3. `POST /prescriptions/{id}/sign` (blocks empty Rx, blocks high-severity CDS without override, signs with override + locks items)
/// 4. `GET /public/prescriptions/verify/{qrHash}` (unauthenticated minimal non-PHI verification + 404 on invalid)
/// 5. `GET /prescriptions/{id}/pdf-url` (short-lived presigned PDF URL for signed Rx)
/// 6. `PATCH /prescriptions/{id}/pharmacy` (Patient selects pharmacy under 0012 RLS)
/// 7. `POST /prescriptions/{id}/revoke` (`Signed -> Revoked` + linked replacement Draft + public QR reflects Revoked)
/// 8. `GET /patients/{patientId}/prescriptions` (cursor-paginated list)
/// 9. `POST /webhooks/pharmacy/dispensed/{clinicId}` (401 bad signature, 200 valid HMAC, idempotent replay, blocks revoke after Dispensed)
/// 10. `POST /prescriptions/{id}/dispense` (direct clinician/staff dispense confirmation)
#[tokio::test]
async fn m3_s3_prescriptions_cds_qr_pdf_revoke_and_pharmacy_webhook_e2e() {
    let Some(h) = TestHarness::connect_if_configured().await else {
        eprintln!("Skipping PG16 integration test (TEST_DATABASE_URL not set)");
        return;
    };

    let fix = h.create_clinic_fixture("m3s3").await;
    let suffix = unique_suffix();
    let clinic_hdr = fix.clinic_id.to_string();

    let admin_token = h.login(&fix.admin_email, TEST_PASSWORD).await["access_token"]
        .as_str()
        .unwrap()
        .to_string();
    let doctor_token = h.login(&fix.doctor_email, TEST_PASSWORD).await["access_token"]
        .as_str()
        .unwrap()
        .to_string();

    // Seed 2 formulary drugs: Amoxicillin (Penicillin allergy trigger) & Atorvastatin (safe)
    let amox_resp = h
        .request(
            Method::POST,
            "/api/v1/admin/formulary-drugs",
            Some(&admin_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({
                "generic_name": "Amoxicillin",
                "brand_name": "Amoxil",
                "active_ingredients": ["Amoxicillin"],
                "rxnorm_code": "723",
                "atc_code": "J01CA04",
                "strength": "500 mg",
                "dosage_form": "Capsule",
                "drug_class": "Penicillin",
                "allergy_cross_reactivity_classes": ["Penicillin", "Beta-Lactam"],
                "is_active": true
            })),
        )
        .await;
    assert_eq!(
        amox_resp.status,
        StatusCode::CREATED,
        "{:?}",
        amox_resp.body
    );
    let amox_id = amox_resp.body["id"].as_str().unwrap().to_string();

    let atorva_resp = h
        .request(
            Method::POST,
            "/api/v1/admin/formulary-drugs",
            Some(&admin_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({
                "generic_name": "Atorvastatin",
                "brand_name": "Lipitor",
                "active_ingredients": ["Atorvastatin"],
                "rxnorm_code": "83367",
                "atc_code": "C10AA05",
                "strength": "20 mg",
                "dosage_form": "Tablet",
                "drug_class": "Statin",
                "is_active": true
            })),
        )
        .await;
    assert_eq!(
        atorva_resp.status,
        StatusCode::CREATED,
        "{:?}",
        atorva_resp.body
    );
    let atorva_id = atorva_resp.body["id"].as_str().unwrap().to_string();

    // Register Patient + sign consents + seed InProgress Appointment & Open Encounter
    let pat_auth = h
        .register_and_verify_patient(
            Some(&format!("m3s3.pat.{suffix}@test.local")),
            None,
            "Sara Al-Mansour",
        )
        .await;
    let pat_token = pat_auth["access_token"].as_str().unwrap().to_string();
    let patient_id = Uuid::parse_str(pat_auth["user"]["patient_id"].as_str().unwrap()).unwrap();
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
    .bind(format!("APT-S3-{suffix}"))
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
    .bind(format!("ENC-S3-{suffix}"))
    .fetch_one(&h.owner_pool)
    .await
    .expect("seed encounter");

    // Record Severe Penicillin allergy on patient
    let al_resp = h
        .request(
            Method::POST,
            &format!("/api/v1/patients/{patient_id}/allergies"),
            Some(&doctor_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({
                "allergen_name": "Penicillin",
                "allergen_type": "Drug",
                "reaction": "Anaphylaxis",
                "severity": "Severe"
            })),
        )
        .await;
    assert_eq!(al_resp.status, StatusCode::CREATED);

    // 1. Real-time CDS Check catches Penicillin allergy on Amoxicillin
    let cds_resp = h
        .request(
            Method::POST,
            "/api/v1/prescriptions/cds-check",
            Some(&doctor_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({ "patient_id": patient_id, "formulary_drug_ids": [amox_id] })),
        )
        .await;
    assert_eq!(cds_resp.status, StatusCode::OK, "{:?}", cds_resp.body);
    assert_eq!(
        cds_resp.body["has_high_severity_alerts"].as_bool(),
        Some(true)
    );

    // 2. Create empty Draft Rx -> signing empty Rx blocked (422)
    let draft1 = h
        .request(
            Method::POST,
            &format!("/api/v1/encounters/{enc_id}/prescriptions"),
            Some(&doctor_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({})),
        )
        .await;
    assert_eq!(draft1.status, StatusCode::CREATED, "{:?}", draft1.body);
    let rx1_id = draft1.body["id"].as_str().unwrap().to_string();

    let empty_sign = h
        .request(
            Method::POST,
            &format!("/api/v1/prescriptions/{rx1_id}/sign"),
            Some(&doctor_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({})),
        )
        .await;
    assert_eq!(empty_sign.status, StatusCode::UNPROCESSABLE_ENTITY);

    // Add Amoxicillin item to Draft Rx 1
    let item1 = h
        .request(
            Method::POST,
            &format!("/api/v1/prescriptions/{rx1_id}/items"),
            Some(&doctor_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({
                "formulary_drug_id": amox_id,
                "dosage_instruction": "1 capsule by mouth every 8 hours",
                "frequency": "TID",
                "duration_days": 7,
                "quantity": 21
            })),
        )
        .await;
    assert_eq!(item1.status, StatusCode::CREATED, "{:?}", item1.body);
    assert!(!item1.body["cds_alerts_detected"]
        .as_array()
        .unwrap()
        .is_empty());

    // 3. Signing without override reason blocked (422); signing WITH override succeeds (200)
    let blocked_sign = h
        .request(
            Method::POST,
            &format!("/api/v1/prescriptions/{rx1_id}/sign"),
            Some(&doctor_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({ "cds_override_logged": false })),
        )
        .await;
    assert_eq!(blocked_sign.status, StatusCode::UNPROCESSABLE_ENTITY);

    let signed1 = h
        .request(
            Method::POST,
            &format!("/api/v1/prescriptions/{rx1_id}/sign"),
            Some(&doctor_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({
                "cds_override_logged": true,
                "cds_override_reason": "Desensitization protocol cleared by immunology consult"
            })),
        )
        .await;
    assert_eq!(signed1.status, StatusCode::OK, "{:?}", signed1.body);
    assert_eq!(signed1.body["status"].as_str(), Some("Signed"));
    let qr1 = signed1.body["qr_verification_hash"]
        .as_str()
        .expect("qr hash")
        .to_string();

    // Adding items after Signed is blocked (422)
    let locked_item = h
        .request(
            Method::POST,
            &format!("/api/v1/prescriptions/{rx1_id}/items"),
            Some(&doctor_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({
                "formulary_drug_id": atorva_id,
                "dosage_instruction": "1 tablet nightly",
                "frequency": "Daily",
                "duration_days": 30,
                "quantity": 30
            })),
        )
        .await;
    assert_eq!(locked_item.status, StatusCode::UNPROCESSABLE_ENTITY);

    // 4. Public unauthenticated QR verification (SCR-005)
    let pub_verify = h
        .request(
            Method::GET,
            &format!("/api/v1/public/prescriptions/verify/{qr1}"),
            None,
            &[],
            None,
        )
        .await;
    assert_eq!(pub_verify.status, StatusCode::OK, "{:?}", pub_verify.body);
    assert_eq!(pub_verify.body["status"].as_str(), Some("Signed"));
    assert_eq!(pub_verify.body["item_count"].as_i64(), Some(1));

    let bad_verify = h
        .request(
            Method::GET,
            "/api/v1/public/prescriptions/verify/nonexistenthash123",
            None,
            &[],
            None,
        )
        .await;
    assert_eq!(bad_verify.status, StatusCode::NOT_FOUND);

    // 5. Patient downloads signed PDF URL + selects pharmacy (0012 Patient-writable RLS)
    let pdf_resp = h
        .request(
            Method::GET,
            &format!("/api/v1/prescriptions/{rx1_id}/pdf-url"),
            Some(&pat_token),
            &[],
            None,
        )
        .await;
    assert_eq!(pdf_resp.status, StatusCode::OK, "{:?}", pdf_resp.body);
    assert!(pdf_resp.body["download_url"].as_str().is_some());

    let pharm_resp = h
        .request(
            Method::PATCH,
            &format!("/api/v1/prescriptions/{rx1_id}/pharmacy"),
            Some(&pat_token),
            &[],
            Some(json!({
                "selected_pharmacy_name": "Al-Nahdi Pharmacy Olaya",
                "selected_pharmacy_external_id": "NAHDI-RUH-04",
                "dispatch_e_dispensing": true
            })),
        )
        .await;
    assert_eq!(pharm_resp.status, StatusCode::OK, "{:?}", pharm_resp.body);
    assert_eq!(
        pharm_resp.body["selected_pharmacy_name"].as_str(),
        Some("Al-Nahdi Pharmacy Olaya")
    );

    // 6. Revoke Rx 1 with linked replacement Draft -> Public QR immediately reflects Revoked
    let revoke_resp = h
        .request(
            Method::POST,
            &format!("/api/v1/prescriptions/{rx1_id}/revoke"),
            Some(&doctor_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({
                "revocation_reason": "Switching to non-beta-lactam alternative therapy",
                "create_replacement_draft": true
            })),
        )
        .await;
    assert_eq!(revoke_resp.status, StatusCode::OK, "{:?}", revoke_resp.body);
    assert_eq!(
        revoke_resp.body["revoked_prescription"]["status"].as_str(),
        Some("Revoked")
    );
    let rx2_id = revoke_resp.body["replacement_draft"]["id"]
        .as_str()
        .expect("replacement draft id")
        .to_string();
    assert_eq!(
        revoke_resp.body["replacement_draft"]["replaces_prescription_id"].as_str(),
        Some(rx1_id.as_str())
    );

    let revoked_qr = h
        .request(
            Method::GET,
            &format!("/api/v1/public/prescriptions/verify/{qr1}"),
            None,
            &[],
            None,
        )
        .await;
    assert_eq!(revoked_qr.body["status"].as_str(), Some("Revoked"));

    // 7. Complete replacement Draft Rx 2 (Atorvastatin — safe) & sign cleanly without override
    let add_atorva = h
        .request(
            Method::POST,
            &format!("/api/v1/prescriptions/{rx2_id}/items"),
            Some(&doctor_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({
                "formulary_drug_id": atorva_id,
                "dosage_instruction": "1 tablet by mouth nightly",
                "frequency": "Once daily",
                "duration_days": 30,
                "quantity": 30,
                "refills_allowed": 2
            })),
        )
        .await;
    assert_eq!(add_atorva.status, StatusCode::CREATED);

    let signed2 = h
        .request(
            Method::POST,
            &format!("/api/v1/prescriptions/{rx2_id}/sign"),
            Some(&doctor_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({})),
        )
        .await;
    assert_eq!(signed2.status, StatusCode::OK, "{:?}", signed2.body);
    let rx2_number = signed2.body["prescription_number"]
        .as_str()
        .unwrap()
        .to_string();

    // 8. List patient prescriptions (returns both Revoked Rx 1 and Signed Rx 2)
    let pat_list = h
        .request(
            Method::GET,
            &format!("/api/v1/patients/{patient_id}/prescriptions?limit=10"),
            Some(&pat_token),
            &[],
            None,
        )
        .await;
    assert_eq!(pat_list.status, StatusCode::OK, "{:?}", pat_list.body);
    assert_eq!(pat_list.body["data"].as_array().unwrap().len(), 2);

    // 9. Signed Pharmacy Dispense Webhook (401 bad sig, 200 valid sig, 200 idempotent replay)
    let wh_body = json!({
        "prescription_number": rx2_number,
        "dispensed_by_pharmacy_ref": "NAHDI-DISP-88412",
        "dispensed_at": Utc::now().to_rfc3339()
    });
    let bad_wh = h
        .request(
            Method::POST,
            &format!("/api/v1/webhooks/pharmacy/dispensed/{}", fix.clinic_id),
            None,
            &[("X-Pharmacy-Signature", "deadbeef")],
            Some(wh_body.clone()),
        )
        .await;
    assert_eq!(bad_wh.status, StatusCode::UNAUTHORIZED);

    let wh_body_str = serde_json::to_string(&wh_body).unwrap();
    let valid_sig = h
        .state
        .adapters
        .cipher
        .blind_index_hmac(&format!("pharmacy_wh:{}:{wh_body_str}", fix.clinic_id))
        .expect("compute webhook hmac");
    let ok_wh = h
        .request(
            Method::POST,
            &format!("/api/v1/webhooks/pharmacy/dispensed/{}", fix.clinic_id),
            None,
            &[("X-Pharmacy-Signature", &valid_sig)],
            Some(wh_body.clone()),
        )
        .await;
    assert_eq!(ok_wh.status, StatusCode::OK, "{:?}", ok_wh.body);
    assert_eq!(ok_wh.body["status"].as_str(), Some("Dispensed"));

    // Idempotent replay succeeds with 200
    let replay_wh = h
        .request(
            Method::POST,
            &format!("/api/v1/webhooks/pharmacy/dispensed/{}", fix.clinic_id),
            None,
            &[("X-Pharmacy-Signature", &valid_sig)],
            Some(wh_body),
        )
        .await;
    assert_eq!(replay_wh.status, StatusCode::OK);

    // Revoking an already Dispensed Rx is blocked (422)
    let revoke_dispensed = h
        .request(
            Method::POST,
            &format!("/api/v1/prescriptions/{rx2_id}/revoke"),
            Some(&doctor_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({ "revocation_reason": "Too late after dispensing" })),
        )
        .await;
    assert_eq!(revoke_dispensed.status, StatusCode::UNPROCESSABLE_ENTITY);

    // 10. Direct POST /prescriptions/{id}/dispense on a 3rd Rx
    let rx3 = h
        .request(
            Method::POST,
            &format!("/api/v1/encounters/{enc_id}/prescriptions"),
            Some(&doctor_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({
                "items": [{
                    "formulary_drug_id": atorva_id,
                    "dosage_instruction": "1 tablet nightly",
                    "frequency": "Once daily",
                    "duration_days": 14,
                    "quantity": 14
                }]
            })),
        )
        .await;
    assert_eq!(rx3.status, StatusCode::CREATED);
    let rx3_id = rx3.body["id"].as_str().unwrap().to_string();
    let sign3 = h
        .request(
            Method::POST,
            &format!("/api/v1/prescriptions/{rx3_id}/sign"),
            Some(&doctor_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({})),
        )
        .await;
    assert_eq!(sign3.status, StatusCode::OK);
    let disp3 = h
        .request(
            Method::POST,
            &format!("/api/v1/prescriptions/{rx3_id}/dispense"),
            Some(&doctor_token),
            &[("X-Clinic-Id", &clinic_hdr)],
            Some(json!({ "dispensed_by_pharmacy_ref": "CLINIC-PHARM-01" })),
        )
        .await;
    assert_eq!(disp3.status, StatusCode::OK, "{:?}", disp3.body);
    assert_eq!(disp3.body["status"].as_str(), Some("Dispensed"));
}
