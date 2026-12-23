mod common;

use axum::http::{Method, StatusCode};
use chrono::{Duration, Utc};
use common::{unique_suffix, ClinicFixture, TestHarness, TEST_PASSWORD};
use serde_json::{json, Value};
use sqlx::Row;
use uuid::Uuid;

struct M4S2Seed {
    comm_dr_id: Uuid,
    comm_dr_token: String,
    patient_id: Uuid,
    pat_token: String,
    inv1_id: Uuid,
    inv2_id: Uuid,
}

async fn seed_m4_s2(h: &TestHarness, fix: &ClinicFixture, suffix: &str) -> M4S2Seed {
    let today = Utc::now().date_naive();
    let pw_hash = h
        .state
        .passwords
        .hash_password(TEST_PASSWORD)
        .await
        .unwrap();
    let comm_dr_email = format!("dr.comm.{suffix}@test.local");
    let comm_dr_user_id: Uuid = sqlx::query_scalar(
        "INSERT INTO users (email, email_verified_at, password_hash, role, full_name, account_status)
         VALUES ($1, now(), $2, 'Doctor'::user_role, 'Dr. Commission Consultant', 'Active'::account_status)
         RETURNING id",
    )
    .bind(&comm_dr_email)
    .bind(&pw_hash)
    .fetch_one(&h.owner_pool)
    .await
    .unwrap();

    let comm_dr_id: Uuid = sqlx::query_scalar(
        "INSERT INTO doctors (
            user_id, primary_clinic_id, license_number, license_expires_at, verification_status,
            verified_at, compensation_model, commission_rate_percent, average_rating, is_accepting_patients
         )
         VALUES ($1, $2, $3, $4, 'Approved'::doctor_verification_status, now(),
                 'Commission'::compensation_model, 40.00, 4.85, TRUE)
         RETURNING id",
    )
    .bind(comm_dr_user_id)
    .bind(fix.clinic_id)
    .bind(format!("SCFHS-C-{suffix}"))
    .bind(today + Duration::days(365))
    .fetch_one(&h.owner_pool)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO clinic_doctors (clinic_id, branch_id, doctor_id, is_primary_branch) VALUES ($1, $2, $3, TRUE)",
    )
    .bind(fix.clinic_id)
    .bind(fix.branch_id)
    .bind(comm_dr_id)
    .execute(&h.owner_pool)
    .await
    .unwrap();

    let comm_dr_token = h.login(&comm_dr_email, TEST_PASSWORD).await["access_token"]
        .as_str()
        .unwrap()
        .to_string();

    let pat_auth = h
        .register_and_verify_patient(
            Some(&format!("m4s2.pat.{suffix}@test.local")),
            None,
            "Omar Al-Qahtani",
        )
        .await;
    let pat_token = pat_auth["access_token"].as_str().unwrap().to_string();
    let patient_id = Uuid::parse_str(pat_auth["user"]["patient_id"].as_str().unwrap()).unwrap();
    h.sign_all_pending_consents(&pat_token, patient_id).await;

    let start_at = Utc::now() - Duration::hours(5);
    let end_at = start_at + Duration::hours(1);
    let buffer_end_at = end_at + Duration::minutes(5);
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
    .bind(comm_dr_id)
    .bind(patient_id)
    .bind(fix.admin_user_id)
    .bind(format!("APT-{suffix}"))
    .bind(start_at)
    .bind(end_at)
    .bind(buffer_end_at)
    .fetch_one(&h.owner_pool)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO encounters (
            clinic_id, branch_id, patient_id, doctor_id, appointment_id,
            encounter_number, encounter_type, status, started_at, ended_at
         )
         VALUES ($1, $2, $3, $4, $5, $6, 'LiveVideo'::encounter_type, 'Finalized'::encounter_status, $7, $8)",
    )
    .bind(fix.clinic_id)
    .bind(fix.branch_id)
    .bind(patient_id)
    .bind(comm_dr_id)
    .bind(appt_id)
    .bind(format!("ENC-{suffix}"))
    .bind(start_at)
    .bind(end_at)
    .execute(&h.owner_pool)
    .await
    .unwrap();

    let inv1_id: Uuid = sqlx::query_scalar(
        "INSERT INTO invoices (
            clinic_id, branch_id, patient_id, appointment_id, invoice_type, invoice_number, idempotency_key,
            status, currency, subtotal_amount, discount_amount, taxable_amount, vat_rate_applied,
            vat_amount, total_amount, insurance_covered_amount, patient_responsibility_amount,
            zatca_clearance_status, issued_at
         )
         VALUES ($1, $2, $3, $4, 'SimplifiedTaxInvoice'::invoice_type, $5, $6, 'Issued'::invoice_status, 'SAR',
                 200.00, 0.00, 200.00, 15.00, 30.00, 230.00, 0.00, 230.00, 'Reported'::zatca_status, now())
         RETURNING id",
    )
    .bind(fix.clinic_id)
    .bind(fix.branch_id)
    .bind(patient_id)
    .bind(appt_id)
    .bind(format!("INV1-{suffix}"))
    .bind(format!("idem-inv1-{suffix}"))
    .fetch_one(&h.owner_pool)
    .await
    .unwrap();

    let inv2_id: Uuid = sqlx::query_scalar(
        "INSERT INTO invoices (
            clinic_id, branch_id, patient_id, invoice_type, invoice_number, idempotency_key,
            status, currency, subtotal_amount, discount_amount, taxable_amount, vat_rate_applied,
            vat_amount, total_amount, insurance_covered_amount, patient_responsibility_amount,
            zatca_clearance_status, issued_at
         )
         VALUES ($1, $2, $3, 'SimplifiedTaxInvoice'::invoice_type, $4, $5, 'Issued'::invoice_status, 'SAR',
                 150.00, 0.00, 150.00, 0.00, 0.00, 150.00, 0.00, 150.00, 'Cleared'::zatca_status, now())
         RETURNING id",
    )
    .bind(fix.clinic_id)
    .bind(fix.branch_id)
    .bind(patient_id)
    .bind(format!("INV2-{suffix}"))
    .bind(format!("idem-inv2-{suffix}"))
    .fetch_one(&h.owner_pool)
    .await
    .unwrap();

    M4S2Seed {
        comm_dr_id,
        comm_dr_token,
        patient_id,
        pat_token,
        inv1_id,
        inv2_id,
    }
}

async fn call_clinic(
    h: &TestHarness,
    method: Method,
    uri: &str,
    tok: &str,
    clinic_hdr: &str,
    idem: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut hdrs = vec![("X-Clinic-Id", clinic_hdr)];
    if let Some(k) = idem {
        hdrs.push(("Idempotency-Key", k));
    }
    let r = h.request(method, uri, Some(tok), &hdrs, body).await;
    (r.status, r.body)
}

/// End-to-end PG16 (`NOBYPASSRLS`) integration test covering all 20 M4-S2 endpoints:
/// Insurance Policies & Eligibility, CPT/ICD-10 Claims, ZATCA VAT Reports & Hybrid Payouts.
#[tokio::test]
async fn m4_s2_insurance_claims_vat_reports_and_hybrid_payouts_e2e() {
    let Some(h) = TestHarness::connect_if_configured().await else {
        eprintln!("Skipping PG16 integration test (TEST_DATABASE_URL not set)");
        return;
    };

    let fix = h.create_clinic_fixture("m4s2").await;
    let suffix = unique_suffix();
    let clinic_hdr = fix.clinic_id.to_string();
    let today = Utc::now().date_naive();
    let admin_tok = h.login(&fix.admin_email, TEST_PASSWORD).await["access_token"]
        .as_str()
        .unwrap()
        .to_string();
    let sal_dr_tok = h.login(&fix.doctor_email, TEST_PASSWORD).await["access_token"]
        .as_str()
        .unwrap()
        .to_string();
    let s = seed_m4_s2(&h, &fix, &suffix).await;

    // 1. Insurance Policies (POST / GET / PATCH) + verify KMS ciphertext at rest
    let pol_body = json!({
        "insurer_name": "Bupa Arabia", "insurer_code": "BUPA-SA",
        "policy_number": "BP-88410299", "member_id": "MEM-771204", "plan_tier": "Gold Network",
        "coverage_start_date": (today - Duration::days(30)).to_string(),
        "coverage_end_date": (today + Duration::days(300)).to_string(), "is_primary": true
    });
    let pol_create = h
        .request(
            Method::POST,
            &format!("/api/v1/patients/{}/insurance-policies", s.patient_id),
            Some(&s.pat_token),
            &[],
            Some(pol_body.clone()),
        )
        .await;
    assert_eq!(
        pol_create.status,
        StatusCode::CREATED,
        "{:?}",
        pol_create.body
    );
    let policy_id = pol_create.body["id"].as_str().unwrap().to_string();
    assert_eq!(
        pol_create.body["policy_number_masked"].as_str(),
        Some("****0299")
    );
    assert_eq!(
        pol_create.body["member_id_masked"].as_str(),
        Some("****1204")
    );

    let ct: Vec<u8> =
        sqlx::query("SELECT policy_number_encrypted FROM insurance_policies WHERE id = $1")
            .bind(Uuid::parse_str(&policy_id).unwrap())
            .fetch_one(&h.owner_pool)
            .await
            .unwrap()
            .get("policy_number_encrypted");
    assert!(!String::from_utf8_lossy(&ct).contains("BP-88410299"));

    let pol_list = h
        .request(
            Method::GET,
            &format!("/api/v1/patients/{}/insurance-policies", s.patient_id),
            Some(&s.pat_token),
            &[],
            None,
        )
        .await;
    assert_eq!(pol_list.status, StatusCode::OK);
    assert_eq!(pol_list.body["data"].as_array().unwrap().len(), 1);

    let mut patch_body = pol_body;
    patch_body["plan_tier"] = json!("Platinum VIP");
    let pol_patch = h
        .request(
            Method::PATCH,
            &format!(
                "/api/v1/patients/{}/insurance-policies/{policy_id}",
                s.patient_id
            ),
            Some(&s.pat_token),
            &[],
            Some(patch_body),
        )
        .await;
    assert_eq!(pol_patch.status, StatusCode::OK, "{:?}", pol_patch.body);
    assert_eq!(pol_patch.body["plan_tier"].as_str(), Some("Platinum VIP"));

    // 2. Eligibility Queue + Live & Manual Verification
    let (st, q_body) = call_clinic(
        &h,
        Method::GET,
        "/api/v1/insurance-policies/queue?eligibility_status=Unverified",
        &admin_tok,
        &clinic_hdr,
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{q_body:?}");
    assert!(q_body["data"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["id"] == policy_id));

    let ver_url = format!("/api/v1/insurance-policies/{policy_id}/verify-eligibility");
    let (st, live_v) = call_clinic(
        &h,
        Method::POST,
        &ver_url,
        &admin_tok,
        &clinic_hdr,
        None,
        Some(json!({ "mode": "NphiesLive" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{live_v:?}");
    assert_eq!(live_v["eligibility_status"].as_str(), Some("Eligible"));

    let (st, man_v) = call_clinic(
        &h, Method::POST, &ver_url, &admin_tok, &clinic_hdr, None,
        Some(json!({ "mode": "ManualOverride", "eligibility_status": "Eligible", "copay_percent": 20.0, "copay_amount": 100.0, "annual_deductible": 500.0 })),
    ).await;
    assert_eq!(st, StatusCode::OK, "{man_v:?}");
    assert_eq!(man_v["copay_percent"].as_f64(), Some(20.0));

    // 3. Claims Lifecycle: Submit -> Replay -> Deny -> Appeal -> Approve -> Replay + EOB URL
    let clm_idem = format!("clm-1-{suffix}");
    let clm1_body = json!({ "invoice_id": s.inv1_id, "insurance_policy_id": policy_id, "cpt_codes": ["99213"], "icd10_codes": ["I10"], "claimed_amount": 230.0 });
    let (st, clm1) = call_clinic(
        &h,
        Method::POST,
        "/api/v1/insurance-claims",
        &admin_tok,
        &clinic_hdr,
        Some(&clm_idem),
        Some(clm1_body.clone()),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{clm1:?}");
    let claim1_id = clm1["id"].as_str().unwrap().to_string();

    let (st, clm1_rep) = call_clinic(
        &h,
        Method::POST,
        "/api/v1/insurance-claims",
        &admin_tok,
        &clinic_hdr,
        Some(&clm_idem),
        Some(clm1_body),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    assert_eq!(clm1_rep["id"].as_str(), Some(claim1_id.as_str()));

    let (st, clm_list) = call_clinic(
        &h,
        Method::GET,
        "/api/v1/insurance-claims?status=Submitted",
        &admin_tok,
        &clinic_hdr,
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(clm_list["data"]
        .as_array()
        .unwrap()
        .iter()
        .any(|c| c["id"] == claim1_id));

    let adj1_url = format!("/api/v1/insurance-claims/{claim1_id}/adjudicate");
    let (st, denied) = call_clinic(&h, Method::POST, &adj1_url, &admin_tok, &clinic_hdr, Some(&format!("deny-{suffix}")), Some(json!({ "status": "Denied", "denial_reason_code": "MISSING_NOTES", "denial_reason_text": "Clinical documentation attachment required" }))).await;
    assert_eq!(st, StatusCode::OK, "{denied:?}");
    assert_eq!(denied["status"].as_str(), Some("Denied"));

    let (st, appealed) = call_clinic(
        &h,
        Method::POST,
        &format!("/api/v1/insurance-claims/{claim1_id}/appeal"),
        &admin_tok,
        &clinic_hdr,
        Some(&format!("app-{suffix}")),
        Some(json!({ "appeal_notes": "Attached signed encounter notes supporting CPT 99213" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{appealed:?}");
    assert_eq!(appealed["status"].as_str(), Some("Appealed"));

    let ok_idem = format!("adj-ok-{suffix}");
    let ok_body = json!({ "status": "Approved", "approved_amount": 230.0 });
    let (st, appr) = call_clinic(
        &h,
        Method::POST,
        &adj1_url,
        &admin_tok,
        &clinic_hdr,
        Some(&ok_idem),
        Some(ok_body.clone()),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{appr:?}");
    assert_eq!(appr["status"].as_str(), Some("Approved"));

    // Idempotent retry on approved adjudication succeeds without double payment
    let (st, _) = call_clinic(
        &h,
        Method::POST,
        &adj1_url,
        &admin_tok,
        &clinic_hdr,
        Some(&ok_idem),
        Some(ok_body),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let inv1_status: String = sqlx::query_scalar("SELECT status::TEXT FROM invoices WHERE id = $1")
        .bind(s.inv1_id)
        .fetch_one(&h.owner_pool)
        .await
        .unwrap();
    assert_eq!(inv1_status, "Paid");

    let eob = h
        .request(
            Method::GET,
            &format!("/api/v1/insurance-claims/{claim1_id}/eob-url"),
            Some(&s.pat_token),
            &[],
            None,
        )
        .await;
    assert_eq!(eob.status, StatusCode::OK, "{:?}", eob.body);
    assert!(eob.body["download_url"]
        .as_str()
        .unwrap()
        .contains("eob.pdf"));

    // 4. Denied Claim -> Rebill Patient
    let (st, clm2) = call_clinic(&h, Method::POST, "/api/v1/insurance-claims", &admin_tok, &clinic_hdr, Some(&format!("clm-2-{suffix}")), Some(json!({ "invoice_id": s.inv2_id, "insurance_policy_id": policy_id, "cpt_codes": ["99214"], "icd10_codes": ["J06.9"], "claimed_amount": 150.0 }))).await;
    assert_eq!(st, StatusCode::CREATED);
    let claim2_id = clm2["id"].as_str().unwrap().to_string();

    let (st, _) = call_clinic(
        &h,
        Method::POST,
        &format!("/api/v1/insurance-claims/{claim2_id}/adjudicate"),
        &admin_tok,
        &clinic_hdr,
        Some(&format!("d2-{suffix}")),
        Some(json!({ "status": "Denied", "denial_reason_text": "Excluded service" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, rebill) = call_clinic(
        &h,
        Method::POST,
        &format!("/api/v1/insurance-claims/{claim2_id}/rebill-patient"),
        &admin_tok,
        &clinic_hdr,
        Some(&format!("rb-{suffix}")),
        Some(json!({ "transfer_amount": 150.0, "notify_patient": true })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{rebill:?}");
    assert_eq!(rebill["patient_balance_transferred"].as_f64(), Some(150.0));

    // 5. ZATCA VAT Ledger & Export
    let start_s = (today - Duration::days(7)).to_string();
    let end_s = (today + Duration::days(1)).to_string();
    let (st, vat) = call_clinic(
        &h,
        Method::GET,
        &format!("/api/v1/billing/reports/vat-ledger?period_start={start_s}&period_end={end_s}"),
        &admin_tok,
        &clinic_hdr,
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{vat:?}");
    assert_eq!(vat["exempt_healthcare_total"].as_f64(), Some(150.0));
    assert_eq!(vat["taxable_15_subtotal"].as_f64(), Some(200.0));
    assert_eq!(vat["vat_15_collected"].as_f64(), Some(30.0));
    assert_eq!(vat["zatca_cleared_count"].as_i64(), Some(2));

    let (st, vat_exp) = call_clinic(&h, Method::GET, &format!("/api/v1/billing/reports/vat-export?period_start={start_s}&period_end={end_s}&format=csv"), &admin_tok, &clinic_hdr, None, None).await;
    assert_eq!(st, StatusCode::OK, "{vat_exp:?}");
    assert_eq!(vat_exp["content_type"].as_str(), Some("text/csv"));

    // 6. Hybrid Payouts: Salaried BLOCKED (422), Commission SUCCEEDS -> Approve -> Transferred + Peer-Doctor 403
    let (st, sal_err) = call_clinic(&h, Method::POST, "/api/v1/doctor-payouts", &admin_tok, &clinic_hdr, Some(&format!("ps-{suffix}")), Some(json!({ "doctor_id": fix.doctor_id, "period_start_date": start_s, "period_end_date": end_s }))).await;
    assert_eq!(
        st,
        StatusCode::UNPROCESSABLE_ENTITY,
        "Salaried doctor must fail per FR-6.5: {sal_err:?}"
    );

    let (st, pay) = call_clinic(&h, Method::POST, "/api/v1/doctor-payouts", &admin_tok, &clinic_hdr, Some(&format!("pc-{suffix}")), Some(json!({ "doctor_id": s.comm_dr_id, "period_start_date": start_s, "period_end_date": end_s }))).await;
    assert_eq!(st, StatusCode::CREATED, "{pay:?}");
    let payout_id = pay["id"].as_str().unwrap().to_string();
    assert_eq!(pay["completed_encounters_count"].as_i64(), Some(1));
    assert_eq!(pay["gross_consultation_revenue"].as_f64(), Some(200.0));
    assert_eq!(pay["doctor_net_payout"].as_f64(), Some(80.0));
    assert_eq!(pay["clinic_share_amount"].as_f64(), Some(120.0));

    let (st, plist) = call_clinic(
        &h,
        Method::GET,
        "/api/v1/doctor-payouts",
        &admin_tok,
        &clinic_hdr,
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(plist["data"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["id"] == payout_id));

    let (st, appr_p) = call_clinic(
        &h,
        Method::POST,
        &format!("/api/v1/doctor-payouts/{payout_id}/approve"),
        &admin_tok,
        &clinic_hdr,
        Some(&format!("ap-{suffix}")),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(appr_p["status"].as_str(), Some("Approved"));

    let (st, xfer_p) = call_clinic(
        &h,
        Method::POST,
        &format!("/api/v1/doctor-payouts/{payout_id}/mark-transferred"),
        &admin_tok,
        &clinic_hdr,
        Some(&format!("xf-{suffix}")),
        Some(json!({ "bank_transfer_reference": format!("SARIE-{suffix}") })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(xfer_p["status"].as_str(), Some("Transferred"));

    let (st, stmt) = call_clinic(
        &h,
        Method::GET,
        &format!("/api/v1/doctor-payouts/{payout_id}/statement-url"),
        &s.comm_dr_token,
        &clinic_hdr,
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{stmt:?}");
    assert!(stmt["download_url"].as_str().unwrap().contains(".pdf"));

    let (st, _) = call_clinic(
        &h,
        Method::GET,
        &format!("/api/v1/doctor-payouts/{payout_id}/statement-url"),
        &sal_dr_tok,
        &clinic_hdr,
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // 7. Doctor Self Endpoints: /doctors/me/payouts & /doctors/me/activity-summary
    let (st, sal_own) = call_clinic(
        &h,
        Method::GET,
        "/api/v1/doctors/me/payouts",
        &sal_dr_tok,
        &clinic_hdr,
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(sal_own["salaried_excluded"].as_bool(), Some(true));
    assert!(sal_own["data"].as_array().unwrap().is_empty());

    let (st, comm_own) = call_clinic(
        &h,
        Method::GET,
        "/api/v1/doctors/me/payouts",
        &s.comm_dr_token,
        &clinic_hdr,
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(comm_own["salaried_excluded"].as_bool(), Some(false));
    assert_eq!(comm_own["data"].as_array().unwrap().len(), 1);

    let (st, act) = call_clinic(
        &h,
        Method::GET,
        "/api/v1/doctors/me/activity-summary",
        &s.comm_dr_token,
        &clinic_hdr,
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{act:?}");
    assert_eq!(act["completed_encounters_count"].as_i64(), Some(1));
    assert_eq!(act["video_count"].as_i64(), Some(1));
}
