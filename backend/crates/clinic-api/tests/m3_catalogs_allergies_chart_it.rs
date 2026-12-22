mod common;

use axum::http::{header, Method, StatusCode};
use chrono::{Duration, Utc};
use common::{unique_suffix, TestHarness, TEST_PASSWORD};
use serde_json::json;
use uuid::Uuid;

/// End-to-end PG16 (`NOBYPASSRLS`) integration test covering Milestone 3 Slice 1:
/// 1. Admin Clinical Catalogs (Formulary Drugs, Note Templates, Triage Questionnaires) + bilingual trigram search
/// 2. Longitudinal Patient Allergies CRUD, weak ETag `If-Match` `412` guard, and soft-refute
/// 3. Unified Patient Longitudinal Chart (`SCR-037B`) with normal ReBAC, `403` denial, and Break-Glass Read-Only banner + header
/// 4. Chronological Patient Timeline (`SCR-020`) with `item_type` filtering and keyset cursor pagination
#[tokio::test]
async fn m3_s1_clinical_catalogs_allergies_chart_and_timeline_e2e() {
    let Some(h) = TestHarness::connect_if_configured().await else {
        eprintln!("Skipping PG16 integration test (TEST_DATABASE_URL not set)");
        return;
    };

    let fix_a = h.create_clinic_fixture("m3s1a").await;
    let fix_b = h.create_clinic_fixture("m3s1b").await;
    let admin_a_token = h.login(&fix_a.admin_email, TEST_PASSWORD).await["access_token"]
        .as_str()
        .unwrap()
        .to_string();
    let doctor_a_token = h.login(&fix_a.doctor_email, TEST_PASSWORD).await["access_token"]
        .as_str()
        .unwrap()
        .to_string();
    let admin_b_token = h.login(&fix_b.admin_email, TEST_PASSWORD).await["access_token"]
        .as_str()
        .unwrap()
        .to_string();
    let doctor_b_token = h.login(&fix_b.doctor_email, TEST_PASSWORD).await["access_token"]
        .as_str()
        .unwrap()
        .to_string();
    let clinic_a_hdr = fix_a.clinic_id.to_string();
    let clinic_b_hdr = fix_b.clinic_id.to_string();

    // -------------------------------------------------------------------------
    // 1. Admin Clinical Catalogs + Bilingual Formulary Search + Clinic RLS
    // -------------------------------------------------------------------------
    let drug_resp = h
        .request(
            Method::POST,
            "/api/v1/admin/formulary-drugs",
            Some(&admin_a_token),
            &[("X-Clinic-Id", &clinic_a_hdr)],
            Some(json!({
                "generic_name": "Amoxicillin",
                "brand_name": "Amoxil Forte",
                "brand_name_ar": "أموكسيل فورت",
                "active_ingredients": ["Amoxicillin", "amoxicillin"],
                "rxnorm_code": "723",
                "atc_code": "J01CA04",
                "sfda_code": format!("SFDA-{}", unique_suffix()),
                "strength": "500 mg",
                "dosage_form": "Capsule",
                "route": "Oral",
                "drug_class": "Penicillin",
                "allergy_cross_reactivity_classes": ["Penicillin", "Beta-Lactam"],
                "interaction_codes": [{ "atc": "B01AA03", "severity": "Moderate" }],
                "is_controlled_substance": false,
                "is_active": true
            })),
        )
        .await;
    assert_eq!(
        drug_resp.status,
        StatusCode::CREATED,
        "{:?}",
        drug_resp.body
    );
    let drug_id = drug_resp.body["id"].as_str().expect("drug id").to_string();
    assert_eq!(
        drug_resp.body["active_ingredients"]
            .as_array()
            .unwrap()
            .len(),
        1
    );

    // Updating a drug without interaction_codes preserves existing CDS interaction_codes
    let patch_drug = h
        .request(
            Method::PATCH,
            &format!("/api/v1/admin/formulary-drugs/{drug_id}"),
            Some(&admin_a_token),
            &[("X-Clinic-Id", &clinic_a_hdr)],
            Some(json!({
                "generic_name": "Amoxicillin",
                "brand_name": "Amoxil Forte",
                "brand_name_ar": "أموكسيل فورت",
                "strength": "500 mg",
                "dosage_form": "Capsule",
                "is_active": true
            })),
        )
        .await;
    assert_eq!(patch_drug.status, StatusCode::OK);
    let preserved_interactions: serde_json::Value =
        sqlx::query_scalar("SELECT interaction_codes FROM formulary_drugs WHERE id = $1")
            .bind(Uuid::parse_str(&drug_id).unwrap())
            .fetch_one(&h.owner_pool)
            .await
            .expect("read interaction_codes");
    assert_eq!(preserved_interactions.as_array().unwrap().len(), 1);

    let list_drugs = h
        .request(
            Method::GET,
            "/api/v1/admin/formulary-drugs?limit=25",
            Some(&admin_a_token),
            &[("X-Clinic-Id", &clinic_a_hdr)],
            None,
        )
        .await;
    assert_eq!(list_drugs.status, StatusCode::OK);
    assert!(list_drugs.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["id"].as_str() == Some(drug_id.as_str())));

    // Short query < 2 chars returns 400 validation error
    let bad_search = h
        .request(
            Method::GET,
            "/api/v1/formulary/drugs?q=a",
            Some(&doctor_a_token),
            &[("X-Clinic-Id", &clinic_a_hdr)],
            None,
        )
        .await;
    assert_eq!(bad_search.status, StatusCode::BAD_REQUEST);

    // Arabic trigram autocomplete matches brand_name_ar
    let ar_search = h
        .request(
            Method::GET,
            "/api/v1/formulary/drugs?q=%D8%A3%D9%85%D9%88%D9%83%D8%B3",
            Some(&doctor_a_token),
            &[("X-Clinic-Id", &clinic_a_hdr)],
            None,
        )
        .await;
    assert_eq!(ar_search.status, StatusCode::OK, "{:?}", ar_search.body);
    assert!(ar_search.body["data"]
        .as_array()
        .unwrap()
        .iter()
        .any(|d| d["id"].as_str() == Some(drug_id.as_str())));

    // Cross-clinic Admin B cannot modify Clinic A's formulary drug (RLS enforces isolation -> 404)
    let cross_patch = h
        .request(
            Method::PATCH,
            &format!("/api/v1/admin/formulary-drugs/{drug_id}"),
            Some(&admin_b_token),
            &[("X-Clinic-Id", &clinic_b_hdr)],
            Some(json!({
                "generic_name": "Tampered",
                "strength": "500 mg",
                "dosage_form": "Capsule"
            })),
        )
        .await;
    assert_eq!(cross_patch.status, StatusCode::NOT_FOUND);

    // Cross-clinic department_id is rejected on template creation
    let bad_dept_tmpl = h
        .request(
            Method::POST,
            "/api/v1/admin/clinical-note-templates",
            Some(&admin_a_token),
            &[("X-Clinic-Id", &clinic_a_hdr)],
            Some(json!({
                "department_id": fix_b.department_id,
                "name": "Cross-Tenant Template"
            })),
        )
        .await;
    assert_eq!(bad_dept_tmpl.status, StatusCode::BAD_REQUEST);

    // Clinical Note Template CRUD
    let tmpl_resp = h
        .request(
            Method::POST,
            "/api/v1/admin/clinical-note-templates",
            Some(&admin_a_token),
            &[("X-Clinic-Id", &clinic_a_hdr)],
            Some(json!({
                "name": "Cardiology Follow-Up",
                "name_ar": "متابعة أمراض القلب",
                "specialty_code": "CARD",
                "default_soap_sections": { "subjective": "Chest pain review", "plan": "Lipid panel" }
            })),
        )
        .await;
    assert_eq!(tmpl_resp.status, StatusCode::CREATED);
    let tmpl_id = tmpl_resp.body["id"].as_str().unwrap().to_string();

    let tmpl_del = h
        .request(
            Method::DELETE,
            &format!("/api/v1/admin/clinical-note-templates/{tmpl_id}"),
            Some(&admin_a_token),
            &[("X-Clinic-Id", &clinic_a_hdr)],
            None,
        )
        .await;
    assert_eq!(tmpl_del.status, StatusCode::NO_CONTENT);

    // Triage Questionnaire CRUD + version increment
    let quest_resp = h
        .request(
            Method::POST,
            "/api/v1/admin/triage-questionnaires",
            Some(&admin_a_token),
            &[("X-Clinic-Id", &clinic_a_hdr)],
            Some(json!({
                "name": "Pre-Visit Cardiac Screen",
                "questions_schema": [{ "id": "q1", "label": "Any chest tightness?", "type": "boolean" }]
            })),
        )
        .await;
    assert_eq!(quest_resp.status, StatusCode::CREATED);
    let quest_id = quest_resp.body["id"].as_str().unwrap().to_string();
    assert_eq!(quest_resp.body["version"].as_i64(), Some(1));

    let quest_patch = h
        .request(
            Method::PATCH,
            &format!("/api/v1/admin/triage-questionnaires/{quest_id}"),
            Some(&admin_a_token),
            &[("X-Clinic-Id", &clinic_a_hdr)],
            Some(json!({
                "name": "Pre-Visit Cardiac Screen v2",
                "questions_schema": [
                    { "id": "q1", "label": "Any chest tightness?", "type": "boolean" },
                    { "id": "q2", "label": "Shortness of breath?", "type": "boolean" }
                ]
            })),
        )
        .await;
    assert_eq!(quest_patch.status, StatusCode::OK);
    assert_eq!(quest_patch.body["version"].as_i64(), Some(2));

    let quest_del = h
        .request(
            Method::DELETE,
            &format!("/api/v1/admin/triage-questionnaires/{quest_id}"),
            Some(&admin_a_token),
            &[("X-Clinic-Id", &clinic_a_hdr)],
            None,
        )
        .await;
    assert_eq!(quest_del.status, StatusCode::NO_CONTENT);

    // -------------------------------------------------------------------------
    // 2. Patient Setup, Care Relationship, Allergies ETag/If-Match & Soft-Refute
    // -------------------------------------------------------------------------
    let suffix = unique_suffix();
    let pat_auth = h
        .register_and_verify_patient(
            Some(&format!("ehr.{suffix}@test.local")),
            None,
            "EHR Test Patient",
        )
        .await;
    let pat_token = pat_auth["access_token"].as_str().unwrap().to_string();
    let patient_id = Uuid::parse_str(pat_auth["user"]["patient_id"].as_str().unwrap()).unwrap();
    h.sign_all_pending_consents(&pat_token, patient_id).await;

    // Seed an appointment + encounter in Clinic A with Doctor A to establish ReBAC care relationship
    let appt_start = Utc::now() + Duration::hours(2);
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
    .bind(format!("APT-{suffix}"))
    .bind(appt_start)
    .bind(appt_end)
    .fetch_one(&h.owner_pool)
    .await
    .expect("seed appointment");

    let _enc_id: Uuid = sqlx::query_scalar(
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
    .bind(format!("ENC-{suffix}"))
    .fetch_one(&h.owner_pool)
    .await
    .expect("seed encounter");

    // Doctor A records an allergy (verified_by_doctor_id automatically populated)
    let create_allergy = h
        .request(
            Method::POST,
            &format!("/api/v1/patients/{patient_id}/allergies"),
            Some(&doctor_a_token),
            &[("X-Clinic-Id", &clinic_a_hdr)],
            Some(json!({
                "allergen_name": "Penicillin",
                "allergen_type": "Drug",
                "rxnorm_or_atc_code": "J01CA04",
                "reaction": "Anaphylaxis",
                "severity": "Severe"
            })),
        )
        .await;
    assert_eq!(
        create_allergy.status,
        StatusCode::CREATED,
        "{:?}",
        create_allergy.body
    );
    let allergy_id = create_allergy.body["id"].as_str().unwrap().to_string();
    let allergy_etag = create_allergy
        .headers
        .get(header::ETAG)
        .and_then(|v| v.to_str().ok())
        .expect("ETag header on POST allergy")
        .to_string();
    assert_eq!(
        create_allergy.body["verified_by_doctor_id"].as_str(),
        Some(fix_a.doctor_id.to_string().as_str())
    );

    // Stale If-Match returns 412 Precondition Failed with current_etag
    let stale_patch = h
        .request(
            Method::PATCH,
            &format!("/api/v1/patients/{patient_id}/allergies/{allergy_id}"),
            Some(&doctor_a_token),
            &[("X-Clinic-Id", &clinic_a_hdr), ("If-Match", "W/\"1\"")],
            Some(json!({
                "allergen_name": "Penicillin",
                "allergen_type": "Drug",
                "reaction": "Updated reaction",
                "severity": "LifeThreatening"
            })),
        )
        .await;
    assert_eq!(stale_patch.status, StatusCode::PRECONDITION_FAILED);

    // Matching If-Match succeeds
    let valid_patch = h
        .request(
            Method::PATCH,
            &format!("/api/v1/patients/{patient_id}/allergies/{allergy_id}"),
            Some(&doctor_a_token),
            &[("X-Clinic-Id", &clinic_a_hdr), ("If-Match", &allergy_etag)],
            Some(json!({
                "allergen_name": "Penicillin",
                "allergen_type": "Drug",
                "reaction": "Severe airway swelling",
                "severity": "LifeThreatening"
            })),
        )
        .await;
    assert_eq!(valid_patch.status, StatusCode::OK);
    assert_eq!(
        valid_patch.body["severity"].as_str(),
        Some("LifeThreatening")
    );

    // -------------------------------------------------------------------------
    // 3. Longitudinal Chart (Normal ReBAC vs Unassigned 403 vs Break-Glass Read-Only)
    // -------------------------------------------------------------------------
    let chart_ok = h
        .request(
            Method::GET,
            &format!("/api/v1/patients/{patient_id}/chart"),
            Some(&doctor_a_token),
            &[("X-Clinic-Id", &clinic_a_hdr)],
            None,
        )
        .await;
    assert_eq!(chart_ok.status, StatusCode::OK, "{:?}", chart_ok.body);
    assert_eq!(chart_ok.body["is_read_only"].as_bool(), Some(false));
    assert!(chart_ok.body["break_glass_banner"].is_null());
    assert_eq!(chart_ok.body["encounters"].as_array().unwrap().len(), 1);
    assert_eq!(chart_ok.body["allergies"].as_array().unwrap().len(), 1);

    // Doctor B (Clinic B, no care relationship) gets 403 REBAC_FORBIDDEN + break_glass_eligible=true
    let chart_denied = h
        .request(
            Method::GET,
            &format!("/api/v1/patients/{patient_id}/chart"),
            Some(&doctor_b_token),
            &[("X-Clinic-Id", &clinic_b_hdr)],
            None,
        )
        .await;
    assert_eq!(chart_denied.status, StatusCode::FORBIDDEN);
    assert_eq!(
        chart_denied.body["break_glass_eligible"].as_bool(),
        Some(true)
    );

    // Doctor B activates Break-Glass and opens Read-Only chart with countdown banner + header
    let bg_grant = h
        .request(
            Method::POST,
            "/api/v1/compliance/break-glass",
            Some(&doctor_b_token),
            &[("X-Clinic-Id", &clinic_b_hdr)],
            Some(json!({
                "patient_id": patient_id,
                "clinical_justification": "Emergency consult requiring immediate allergy and encounter history review"
            })),
        )
        .await;
    assert_eq!(bg_grant.status, StatusCode::CREATED, "{:?}", bg_grant.body);
    let bg_id = bg_grant.body["id"].as_str().unwrap().to_string();

    let bg_chart = h
        .request(
            Method::GET,
            &format!("/api/v1/patients/{patient_id}/chart"),
            Some(&doctor_b_token),
            &[("X-Clinic-Id", &clinic_b_hdr), ("X-Break-Glass-Id", &bg_id)],
            None,
        )
        .await;
    assert_eq!(bg_chart.status, StatusCode::OK, "{:?}", bg_chart.body);
    assert_eq!(bg_chart.body["is_read_only"].as_bool(), Some(true));
    assert_eq!(
        bg_chart.body["break_glass_banner"]["break_glass_event_id"].as_str(),
        Some(bg_id.as_str())
    );
    assert!(bg_chart.headers.contains_key("x-break-glass-expires-at"));

    // Write under Break-Glass is strictly blocked with 403 BREAK_GLASS_READ_ONLY
    let bg_write = h
        .request(
            Method::POST,
            &format!("/api/v1/patients/{patient_id}/allergies"),
            Some(&doctor_b_token),
            &[("X-Clinic-Id", &clinic_b_hdr), ("X-Break-Glass-Id", &bg_id)],
            Some(json!({
                "allergen_name": "Latex",
                "allergen_type": "Latex",
                "reaction": "Hives",
                "severity": "Mild"
            })),
        )
        .await;
    assert_eq!(bg_write.status, StatusCode::FORBIDDEN);
    assert_eq!(
        bg_write.body["code"].as_str(),
        Some("BREAK_GLASS_READ_ONLY")
    );

    // -------------------------------------------------------------------------
    // 4. Chronological Timeline (Filter + Keyset Cursor Pagination) & Soft-Refute
    // -------------------------------------------------------------------------
    let page1 = h
        .request(
            Method::GET,
            &format!("/api/v1/patients/{patient_id}/timeline?limit=1"),
            Some(&pat_token),
            &[],
            None,
        )
        .await;
    assert_eq!(page1.status, StatusCode::OK, "{:?}", page1.body);
    assert_eq!(page1.body["data"].as_array().unwrap().len(), 1);
    assert_eq!(page1.body["meta"]["has_more"].as_bool(), Some(true));
    let cursor = page1.body["meta"]["next_cursor"].as_str().unwrap();

    let page2 = h
        .request(
            Method::GET,
            &format!(
                "/api/v1/patients/{patient_id}/timeline?limit=5&cursor={}",
                cursor
            ),
            Some(&pat_token),
            &[],
            None,
        )
        .await;
    assert_eq!(page2.status, StatusCode::OK);
    assert!(!page2.body["data"].as_array().unwrap().is_empty());

    let filtered = h
        .request(
            Method::GET,
            &format!("/api/v1/patients/{patient_id}/timeline?item_type=Allergy"),
            Some(&pat_token),
            &[],
            None,
        )
        .await;
    assert_eq!(filtered.status, StatusCode::OK);
    let allergy_items = filtered.body["data"].as_array().unwrap();
    assert_eq!(allergy_items.len(), 1);
    assert_eq!(allergy_items[0]["item_type"].as_str(), Some("Allergy"));

    // Soft-refute allergy preserves record with status = Refuted
    let refute = h
        .request(
            Method::DELETE,
            &format!("/api/v1/patients/{patient_id}/allergies/{allergy_id}"),
            Some(&doctor_a_token),
            &[("X-Clinic-Id", &clinic_a_hdr)],
            None,
        )
        .await;
    assert_eq!(refute.status, StatusCode::NO_CONTENT);

    let after_refute = h
        .request(
            Method::GET,
            &format!("/api/v1/patients/{patient_id}/allergies"),
            Some(&pat_token),
            &[],
            None,
        )
        .await;
    assert_eq!(after_refute.status, StatusCode::OK);
    assert_eq!(
        after_refute.body["data"][0]["status"].as_str(),
        Some("Refuted")
    );
}
