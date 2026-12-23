//! SQL-only CQRS read-projection repository for the Unified Longitudinal Patient Chart
//! (`GET /patients/{patientId}/chart`, `SCR-031`, `SCR-037`, `SCR-037B`).
//!
//! Uses batched `WHERE ... = ANY($1::uuid[])` hydration + `HashMap` grouping
//! (`O(E + C)` time & space, zero N+1 SQL queries).

use crate::{
    db::map_sqlx_error,
    repos::triage_repo::{row_to_triage_view, TRIAGE_COLUMNS},
};
use chrono::Utc;
use clinic_domain::{
    ehr_clinical::{
        chart::{
            CarePlanTaskView, CarePlanView, ClinicalNoteView, DiagnosisView, EncounterDetailView,
            LabOrderView, NoteAmendmentView, PrescriptionItemView, PrescriptionView, ReferralView,
        },
        triage::TriageIntakeView,
    },
    shared::error::DomainError,
};
use serde_json::Value;
use sqlx::{Postgres, Row, Transaction};
use std::collections::HashMap;
use uuid::Uuid;

pub struct ChartClinicalBundle {
    pub encounters: Vec<EncounterDetailView>,
    pub active_prescriptions: Vec<PrescriptionView>,
    pub recent_lab_orders: Vec<LabOrderView>,
}

/// Hydrates recent encounters with all child clinical entities, active prescriptions,
/// and recent lab orders in a fixed constant number of batched queries (zero N+1).
/// Complexity: O(E + N + D + P + I + L + R) time & space via HashMap bucketing.
pub async fn load_patient_clinical_bundle(
    tx: &mut Transaction<'_, Postgres>,
    patient_id: Uuid,
) -> Result<ChartClinicalBundle, DomainError> {
    let enc_rows = sqlx::query(
        r#"
        SELECT id, clinic_id, branch_id, patient_id, doctor_id,
               appointment_id, async_consultation_id, encounter_number,
               encounter_type::TEXT AS encounter_type, status::TEXT AS status,
               started_at, ended_at, follow_up_chat_expires_at, follow_up_message_limit
        FROM encounters
        WHERE patient_id = $1
        ORDER BY started_at DESC
        LIMIT 50
        "#,
    )
    .bind(patient_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let today = Utc::now().date_naive();
    let all_prescriptions = fetch_patient_prescriptions(tx, patient_id, None).await?;
    let mut rx_by_enc: HashMap<Uuid, Vec<PrescriptionView>> = HashMap::new();
    let mut active_prescriptions = Vec::new();
    for rx in all_prescriptions {
        let is_unexpired = rx.expires_at.map(|d| d >= today).unwrap_or(true);
        if rx.status == "Signed" && is_unexpired {
            active_prescriptions.push(rx.clone());
        }
        rx_by_enc.entry(rx.encounter_id).or_default().push(rx);
    }

    let recent_lab_orders = fetch_patient_lab_orders(tx, patient_id, None).await?;
    let mut labs_by_enc: HashMap<Uuid, Vec<LabOrderView>> = HashMap::new();
    for lo in &recent_lab_orders {
        labs_by_enc
            .entry(lo.encounter_id)
            .or_default()
            .push(lo.clone());
    }

    let encounters =
        hydrate_encounters_from_rows(tx, enc_rows, &mut rx_by_enc, &mut labs_by_enc).await?;

    Ok(ChartClinicalBundle {
        encounters,
        active_prescriptions,
        recent_lab_orders,
    })
}

/// Hydrates a single encounter with all child clinical collections in constant batched queries.
/// Complexity: O(N + D + P + I + L + R) time & space (zero N+1 queries).
pub async fn get_encounter_detail(
    tx: &mut Transaction<'_, Postgres>,
    encounter_id: Uuid,
) -> Result<Option<EncounterDetailView>, DomainError> {
    let enc_rows = sqlx::query(
        r#"
        SELECT id, clinic_id, branch_id, patient_id, doctor_id,
               appointment_id, async_consultation_id, encounter_number,
               encounter_type::TEXT AS encounter_type, status::TEXT AS status,
               started_at, ended_at, follow_up_chat_expires_at, follow_up_message_limit
        FROM encounters
        WHERE id = $1
        "#,
    )
    .bind(encounter_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    if enc_rows.is_empty() {
        return Ok(None);
    }
    let patient_id: Uuid = enc_rows[0].get("patient_id");
    let mut rx_by_enc: HashMap<Uuid, Vec<PrescriptionView>> = HashMap::new();
    for rx in fetch_patient_prescriptions(tx, patient_id, Some(encounter_id)).await? {
        rx_by_enc.entry(rx.encounter_id).or_default().push(rx);
    }
    let mut labs_by_enc: HashMap<Uuid, Vec<LabOrderView>> = HashMap::new();
    for lo in fetch_patient_lab_orders(tx, patient_id, Some(encounter_id)).await? {
        labs_by_enc.entry(lo.encounter_id).or_default().push(lo);
    }
    let mut hydrated =
        hydrate_encounters_from_rows(tx, enc_rows, &mut rx_by_enc, &mut labs_by_enc).await?;
    Ok(hydrated.pop())
}

async fn hydrate_encounters_from_rows(
    tx: &mut Transaction<'_, Postgres>,
    enc_rows: Vec<sqlx::postgres::PgRow>,
    rx_by_enc: &mut HashMap<Uuid, Vec<PrescriptionView>>,
    labs_by_enc: &mut HashMap<Uuid, Vec<LabOrderView>>,
) -> Result<Vec<EncounterDetailView>, DomainError> {
    let encounter_ids: Vec<Uuid> = enc_rows.iter().map(|r| r.get("id")).collect();
    let (mut triage_by_enc, mut notes_by_enc, mut diag_by_enc, mut ref_by_enc, mut plan_by_enc) =
        if encounter_ids.is_empty() {
            (
                HashMap::new(),
                HashMap::new(),
                HashMap::new(),
                HashMap::new(),
                HashMap::new(),
            )
        } else {
            (
                fetch_triages_by_encounters(tx, &encounter_ids).await?,
                fetch_notes_by_encounters(tx, &encounter_ids).await?,
                fetch_diagnoses_by_encounters(tx, &encounter_ids).await?,
                fetch_referrals_by_encounters(tx, &encounter_ids).await?,
                fetch_care_plans_by_encounters(tx, &encounter_ids).await?,
            )
        };

    let mut encounters = Vec::with_capacity(enc_rows.len());
    for r in enc_rows {
        let eid: Uuid = r.get("id");
        encounters.push(EncounterDetailView {
            id: eid,
            clinic_id: r.get("clinic_id"),
            branch_id: r.get("branch_id"),
            patient_id: r.get("patient_id"),
            doctor_id: r.get("doctor_id"),
            appointment_id: r.get("appointment_id"),
            async_consultation_id: r.get("async_consultation_id"),
            encounter_number: r.get("encounter_number"),
            encounter_type: r.get("encounter_type"),
            status: r.get("status"),
            started_at: r.get("started_at"),
            ended_at: r.get("ended_at"),
            follow_up_chat_expires_at: r.get("follow_up_chat_expires_at"),
            follow_up_message_limit: r.get("follow_up_message_limit"),
            triage: triage_by_enc.remove(&eid),
            clinical_notes: notes_by_enc.remove(&eid).unwrap_or_default(),
            diagnoses: diag_by_enc.remove(&eid).unwrap_or_default(),
            prescriptions: rx_by_enc.remove(&eid).unwrap_or_default(),
            lab_orders: labs_by_enc.remove(&eid).unwrap_or_default(),
            referrals: ref_by_enc.remove(&eid).unwrap_or_default(),
            care_plan: plan_by_enc.remove(&eid),
        });
    }
    Ok(encounters)
}

async fn fetch_triages_by_encounters(
    tx: &mut Transaction<'_, Postgres>,
    encounter_ids: &[Uuid],
) -> Result<HashMap<Uuid, TriageIntakeView>, DomainError> {
    let sql = format!("SELECT {TRIAGE_COLUMNS} FROM triage_intakes WHERE encounter_id = ANY($1)");
    let rows = sqlx::query(&sql)
        .bind(encounter_ids)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    let mut map = HashMap::with_capacity(rows.len());
    for row in rows {
        let view = row_to_triage_view(row)?;
        if let Some(eid) = view.encounter_id {
            map.insert(eid, view);
        }
    }
    Ok(map)
}

async fn fetch_notes_by_encounters(
    tx: &mut Transaction<'_, Postgres>,
    encounter_ids: &[Uuid],
) -> Result<HashMap<Uuid, Vec<ClinicalNoteView>>, DomainError> {
    let rows = sqlx::query(
        r#"
        SELECT id, encounter_id, patient_id, author_doctor_id, template_id, ai_transcript_id,
               note_type, subjective, objective, assessment, plan, structured_fields,
               ai_draft_applied, signed_at, signed_by_doctor_id, signature_hash, content_sha256
        FROM clinical_notes
        WHERE encounter_id = ANY($1)
        ORDER BY created_at DESC
        "#,
    )
    .bind(encounter_ids)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let note_ids: Vec<Uuid> = rows.iter().map(|r| r.get("id")).collect();
    let mut amend_map: HashMap<Uuid, Vec<NoteAmendmentView>> = HashMap::new();
    if !note_ids.is_empty() {
        let a_rows = sqlx::query(
            r#"
            SELECT id, clinical_note_id, author_doctor_id, amendment_sequence,
                   section_amended, reason, amendment_text, signature_hash, signed_at
            FROM note_amendments
            WHERE clinical_note_id = ANY($1)
            ORDER BY amendment_sequence ASC
            "#,
        )
        .bind(&note_ids)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

        for r in a_rows {
            let nid: Uuid = r.get("clinical_note_id");
            amend_map.entry(nid).or_default().push(NoteAmendmentView {
                id: r.get("id"),
                clinical_note_id: nid,
                author_doctor_id: r.get("author_doctor_id"),
                amendment_sequence: r.get("amendment_sequence"),
                section_amended: r.get("section_amended"),
                reason: r.get("reason"),
                amendment_text: r.get("amendment_text"),
                signature_hash: r.get("signature_hash"),
                signed_at: r.get("signed_at"),
            });
        }
    }

    let mut out: HashMap<Uuid, Vec<ClinicalNoteView>> = HashMap::new();
    for r in rows {
        let id: Uuid = r.get("id");
        let eid: Uuid = r.get("encounter_id");
        let signed_at: Option<chrono::DateTime<chrono::Utc>> = r.get("signed_at");
        out.entry(eid).or_default().push(ClinicalNoteView {
            id,
            encounter_id: eid,
            patient_id: r.get("patient_id"),
            author_doctor_id: r.get("author_doctor_id"),
            template_id: r.get("template_id"),
            ai_transcript_id: r.get("ai_transcript_id"),
            note_type: r.get("note_type"),
            subjective: r.get("subjective"),
            objective: r.get("objective"),
            assessment: r.get("assessment"),
            plan: r.get("plan"),
            structured_fields: r.get("structured_fields"),
            ai_draft_applied: r.get("ai_draft_applied"),
            is_signed: signed_at.is_some(),
            signed_at,
            signed_by_doctor_id: r.get("signed_by_doctor_id"),
            signature_hash: r.get("signature_hash"),
            content_sha256: r.get("content_sha256"),
            amendments: amend_map.remove(&id).unwrap_or_default(),
        });
    }
    Ok(out)
}

async fn fetch_diagnoses_by_encounters(
    tx: &mut Transaction<'_, Postgres>,
    encounter_ids: &[Uuid],
) -> Result<HashMap<Uuid, Vec<DiagnosisView>>, DomainError> {
    let rows = sqlx::query(
        r#"
        SELECT id, encounter_id, icd10_code, icd10_description,
               diagnosis_type::TEXT AS diagnosis_type,
               clinical_status::TEXT AS clinical_status,
               onset_date, notes
        FROM diagnoses
        WHERE encounter_id = ANY($1)
        ORDER BY created_at DESC
        "#,
    )
    .bind(encounter_ids)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let mut out: HashMap<Uuid, Vec<DiagnosisView>> = HashMap::new();
    for r in rows {
        let eid: Uuid = r.get("encounter_id");
        out.entry(eid).or_default().push(DiagnosisView {
            id: r.get("id"),
            encounter_id: eid,
            icd10_code: r.get("icd10_code"),
            icd10_description: r.get("icd10_description"),
            diagnosis_type: r.get("diagnosis_type"),
            clinical_status: r.get("clinical_status"),
            onset_date: r.get("onset_date"),
            notes: r.get("notes"),
        });
    }
    Ok(out)
}

async fn fetch_referrals_by_encounters(
    tx: &mut Transaction<'_, Postgres>,
    encounter_ids: &[Uuid],
) -> Result<HashMap<Uuid, Vec<ReferralView>>, DomainError> {
    let rows = sqlx::query(
        r#"
        SELECT id, encounter_id, patient_id, referring_doctor_id,
               referral_type::TEXT AS referral_type,
               target_department_id, target_doctor_id,
               external_specialist_name, external_facility_name,
               urgency::TEXT AS urgency, clinical_summary,
               reason_for_referral, status::TEXT AS status
        FROM referrals
        WHERE encounter_id = ANY($1)
        ORDER BY created_at DESC
        "#,
    )
    .bind(encounter_ids)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let mut out: HashMap<Uuid, Vec<ReferralView>> = HashMap::new();
    for r in rows {
        let eid: Uuid = r.get("encounter_id");
        out.entry(eid).or_default().push(ReferralView {
            id: r.get("id"),
            encounter_id: eid,
            patient_id: r.get("patient_id"),
            referring_doctor_id: r.get("referring_doctor_id"),
            referral_type: r.get("referral_type"),
            target_department_id: r.get("target_department_id"),
            target_doctor_id: r.get("target_doctor_id"),
            external_specialist_name: r.get("external_specialist_name"),
            external_facility_name: r.get("external_facility_name"),
            urgency: r.get("urgency"),
            clinical_summary: r.get("clinical_summary"),
            reason_for_referral: r.get("reason_for_referral"),
            status: r.get("status"),
        });
    }
    Ok(out)
}

async fn fetch_care_plans_by_encounters(
    tx: &mut Transaction<'_, Postgres>,
    encounter_ids: &[Uuid],
) -> Result<HashMap<Uuid, CarePlanView>, DomainError> {
    let rows = sqlx::query(
        r#"
        SELECT id, encounter_id, patient_id, doctor_id, assigned_nurse_staff_id,
               title, goals, lifestyle_instructions, medication_adherence_schedule,
               education_handouts, follow_up_due_date, status::TEXT AS status
        FROM care_plans
        WHERE encounter_id = ANY($1)
        "#,
    )
    .bind(encounter_ids)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let plan_ids: Vec<Uuid> = rows.iter().map(|r| r.get("id")).collect();
    let mut task_map: HashMap<Uuid, Vec<CarePlanTaskView>> = HashMap::new();
    if !plan_ids.is_empty() {
        let t_rows = sqlx::query(
            r#"
            SELECT id, care_plan_id, patient_id, assigned_staff_id,
                   task_type::TEXT AS task_type, title, instructions, due_at,
                   status::TEXT AS status, completed_at, outcome_notes
            FROM care_plan_tasks
            WHERE care_plan_id = ANY($1)
            ORDER BY due_at ASC
            "#,
        )
        .bind(&plan_ids)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

        for r in t_rows {
            let pid: Uuid = r.get("care_plan_id");
            task_map.entry(pid).or_default().push(CarePlanTaskView {
                id: r.get("id"),
                care_plan_id: pid,
                patient_id: r.get("patient_id"),
                assigned_staff_id: r.get("assigned_staff_id"),
                task_type: r.get("task_type"),
                title: r.get("title"),
                instructions: r.get("instructions"),
                due_at: r.get("due_at"),
                status: r.get("status"),
                completed_at: r.get("completed_at"),
                outcome_notes: r.get("outcome_notes"),
            });
        }
    }

    let mut out = HashMap::with_capacity(rows.len());
    for r in rows {
        let id: Uuid = r.get("id");
        let eid: Uuid = r.get("encounter_id");
        out.insert(
            eid,
            CarePlanView {
                id,
                encounter_id: eid,
                patient_id: r.get("patient_id"),
                doctor_id: r.get("doctor_id"),
                assigned_nurse_staff_id: r.get("assigned_nurse_staff_id"),
                title: r.get("title"),
                goals: json_to_vec(r.get("goals")),
                lifestyle_instructions: r.get("lifestyle_instructions"),
                medication_adherence_schedule: json_to_vec(r.get("medication_adherence_schedule")),
                education_handouts: json_to_vec(r.get("education_handouts")),
                follow_up_due_date: r.get("follow_up_due_date"),
                status: r.get("status"),
                tasks: task_map.remove(&id).unwrap_or_default(),
            },
        );
    }
    Ok(out)
}

async fn fetch_patient_prescriptions(
    tx: &mut Transaction<'_, Postgres>,
    patient_id: Uuid,
    encounter_id: Option<Uuid>,
) -> Result<Vec<PrescriptionView>, DomainError> {
    let rows = sqlx::query(
        r#"
        SELECT id, encounter_id, patient_id, doctor_id, replaces_prescription_id,
               prescription_number, status::TEXT AS status, qr_verification_hash,
               signed_at, expires_at, selected_pharmacy_name, dispensed_at,
               revoked_at, revocation_reason, cds_override_logged, cds_override_reason
        FROM prescriptions
        WHERE patient_id = $1 AND ($2::uuid IS NULL OR encounter_id = $2)
        ORDER BY created_at DESC
        LIMIT 50
        "#,
    )
    .bind(patient_id)
    .bind(encounter_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let rx_ids: Vec<Uuid> = rows.iter().map(|r| r.get("id")).collect();
    let mut items_map: HashMap<Uuid, Vec<PrescriptionItemView>> = HashMap::new();
    if !rx_ids.is_empty() {
        let i_rows = sqlx::query(
            r#"
            SELECT id, prescription_id, formulary_drug_id, drug_name_snapshot,
                   strength_snapshot, dosage_form_snapshot, dosage_instruction,
                   frequency, duration_days, quantity::DOUBLE PRECISION AS quantity,
                   refills_allowed, special_instructions, cds_alerts_detected,
                   cds_override_reason
            FROM prescription_items
            WHERE prescription_id = ANY($1)
            ORDER BY created_at ASC
            "#,
        )
        .bind(&rx_ids)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

        for r in i_rows {
            let rx_id: Uuid = r.get("prescription_id");
            items_map
                .entry(rx_id)
                .or_default()
                .push(PrescriptionItemView {
                    id: r.get("id"),
                    prescription_id: rx_id,
                    formulary_drug_id: r.get("formulary_drug_id"),
                    drug_name_snapshot: r.get("drug_name_snapshot"),
                    strength_snapshot: r.get("strength_snapshot"),
                    dosage_form_snapshot: r.get("dosage_form_snapshot"),
                    dosage_instruction: r.get("dosage_instruction"),
                    frequency: r.get("frequency"),
                    duration_days: r.get("duration_days"),
                    quantity: r.get("quantity"),
                    refills_allowed: r.get("refills_allowed"),
                    special_instructions: r.get("special_instructions"),
                    cds_alerts_detected: json_to_vec(r.get("cds_alerts_detected")),
                    cds_override_reason: r.get("cds_override_reason"),
                });
        }
    }

    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        let id: Uuid = r.get("id");
        out.push(PrescriptionView {
            id,
            encounter_id: r.get("encounter_id"),
            patient_id: r.get("patient_id"),
            doctor_id: r.get("doctor_id"),
            replaces_prescription_id: r.get("replaces_prescription_id"),
            prescription_number: r.get("prescription_number"),
            status: r.get("status"),
            qr_verification_hash: r.get("qr_verification_hash"),
            signed_at: r.get("signed_at"),
            expires_at: r.get("expires_at"),
            selected_pharmacy_name: r.get("selected_pharmacy_name"),
            dispensed_at: r.get("dispensed_at"),
            revoked_at: r.get("revoked_at"),
            revocation_reason: r.get("revocation_reason"),
            cds_override_logged: r.get("cds_override_logged"),
            cds_override_reason: r.get("cds_override_reason"),
            items: items_map.remove(&id).unwrap_or_default(),
        });
    }
    Ok(out)
}

async fn fetch_patient_lab_orders(
    tx: &mut Transaction<'_, Postgres>,
    patient_id: Uuid,
    encounter_id: Option<Uuid>,
) -> Result<Vec<LabOrderView>, DomainError> {
    let rows = sqlx::query(
        r#"
        SELECT lo.id, lo.encounter_id, lo.patient_id, lo.doctor_id, lo.order_number,
               lo.order_category::TEXT AS order_category, lo.test_code, lo.test_name,
               lo.priority::TEXT AS priority, lo.status::TEXT AS status,
               lo.clinical_indication, lo.fasting_required, lo.external_lab_name,
               lo.sample_collected_at, lo.result_received_at, lo.reviewed_at,
               EXISTS (SELECT 1 FROM lab_results lr WHERE lr.lab_order_id = lo.id AND lr.is_abnormal = TRUE) AS has_abnormal_results
        FROM lab_orders lo
        WHERE lo.patient_id = $1 AND ($2::uuid IS NULL OR lo.encounter_id = $2)
        ORDER BY lo.created_at DESC
        LIMIT 50
        "#,
    )
    .bind(patient_id)
    .bind(encounter_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok(rows
        .into_iter()
        .map(|r| LabOrderView {
            id: r.get("id"),
            encounter_id: r.get("encounter_id"),
            patient_id: r.get("patient_id"),
            doctor_id: r.get("doctor_id"),
            order_number: r.get("order_number"),
            order_category: r.get("order_category"),
            test_code: r.get("test_code"),
            test_name: r.get("test_name"),
            priority: r.get("priority"),
            status: r.get("status"),
            clinical_indication: r.get("clinical_indication"),
            fasting_required: r.get("fasting_required"),
            external_lab_name: r.get("external_lab_name"),
            sample_collected_at: r.get("sample_collected_at"),
            result_received_at: r.get("result_received_at"),
            reviewed_at: r.get("reviewed_at"),
            has_abnormal_results: r.get("has_abnormal_results"),
        })
        .collect())
}

fn json_to_vec(val: Value) -> Vec<Value> {
    match val {
        Value::Array(arr) => arr,
        _ => Vec::new(),
    }
}
