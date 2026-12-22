//! SQL-only repository for `triage_questionnaires` and `triage_intakes`
//! (`SCR-015`, `SCR-041`, `SCR-042`).

use crate::db::map_sqlx_error;
use clinic_domain::ehr_clinical::triage::{
    NurseTriageUpdateInput, TriageIntakeInput, TriageIntakeView, TriageQuestionnaireView,
    TriageSeverity, VitalsSource,
};
use clinic_domain::shared::error::DomainError;
use serde_json::Value;
use sqlx::{postgres::PgRow, Postgres, Row, Transaction};
use uuid::Uuid;

pub(crate) const TRIAGE_COLUMNS: &str = r#"
    id, appointment_id, encounter_id, patient_id, reviewed_by_staff_id,
    chief_complaint, symptom_severity::TEXT AS symptom_severity,
    questionnaire_responses, ai_intake_summary,
    bp_systolic, bp_diastolic, heart_rate_bpm,
    temperature_c::DOUBLE PRECISION AS temperature_c,
    respiratory_rate, spo2_percent,
    weight_kg::DOUBLE PRECISION AS weight_kg,
    height_cm::DOUBLE PRECISION AS height_cm,
    vitals_source::TEXT AS vitals_source,
    urgent_flag, urgent_notes, submitted_at, reviewed_at, updated_at
"#;

/// Lists active pre-visit triage questionnaires scoped to clinic + platform defaults.
/// Prioritizes exact department match -> clinic-wide -> platform global default.
pub async fn list_active_questionnaires(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Option<Uuid>,
    department_id: Option<Uuid>,
) -> Result<Vec<TriageQuestionnaireView>, DomainError> {
    let rows = sqlx::query(
        r#"
        SELECT id, clinic_id, department_id, name, name_ar, version, questions_schema, is_active
        FROM triage_questionnaires
        WHERE is_active = TRUE
          AND deleted_at IS NULL
          AND ($1::uuid IS NULL OR clinic_id = $1 OR clinic_id IS NULL)
          AND ($2::uuid IS NULL OR department_id = $2 OR department_id IS NULL)
        ORDER BY
            CASE WHEN $2::uuid IS NOT NULL AND department_id = $2 THEN 0 ELSE 1 END,
            CASE WHEN $1::uuid IS NOT NULL AND clinic_id = $1 THEN 0 ELSE 1 END,
            version DESC,
            name ASC
        LIMIT 50
        "#,
    )
    .bind(clinic_id)
    .bind(department_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let raw_schema: Value = row.get("questions_schema");
        let questions_schema = raw_schema.as_array().cloned().unwrap_or_default();
        out.push(TriageQuestionnaireView {
            id: row.get("id"),
            clinic_id: row.get("clinic_id"),
            department_id: row.get("department_id"),
            name: row.get("name"),
            name_ar: row.get("name_ar"),
            version: row.get("version"),
            questions_schema,
            is_active: row.get("is_active"),
        });
    }
    Ok(out)
}

pub async fn verify_questionnaire_exists(
    tx: &mut Transaction<'_, Postgres>,
    questionnaire_id: Uuid,
) -> Result<bool, DomainError> {
    let exists = sqlx::query_scalar::<_, bool>(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM triage_questionnaires
            WHERE id = $1 AND is_active = TRUE AND deleted_at IS NULL
        )
        "#,
    )
    .bind(questionnaire_id)
    .fetch_one(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    Ok(exists)
}

pub async fn get_triage_by_appointment(
    tx: &mut Transaction<'_, Postgres>,
    appointment_id: Uuid,
) -> Result<Option<TriageIntakeView>, DomainError> {
    let sql = format!("SELECT {TRIAGE_COLUMNS} FROM triage_intakes WHERE appointment_id = $1");
    let row = sqlx::query(&sql)
        .bind(appointment_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    row.map(row_to_triage_view).transpose()
}

pub async fn lock_triage_by_appointment_for_update(
    tx: &mut Transaction<'_, Postgres>,
    appointment_id: Uuid,
) -> Result<Option<TriageIntakeView>, DomainError> {
    let sql =
        format!("SELECT {TRIAGE_COLUMNS} FROM triage_intakes WHERE appointment_id = $1 FOR UPDATE");
    let row = sqlx::query(&sql)
        .bind(appointment_id)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    row.map(row_to_triage_view).transpose()
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_patient_triage(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    appointment_id: Uuid,
    patient_id: Uuid,
    input: &TriageIntakeInput,
    ai_intake_summary: &str,
    urgent_flag: bool,
    urgent_notes: Option<&str>,
) -> Result<TriageIntakeView, DomainError> {
    let sql = format!(
        r#"
        INSERT INTO triage_intakes (
            clinic_id, appointment_id, patient_id, questionnaire_id,
            chief_complaint, symptom_severity, questionnaire_responses, ai_intake_summary,
            bp_systolic, bp_diastolic, heart_rate_bpm, temperature_c,
            respiratory_rate, spo2_percent, weight_kg, height_cm,
            vitals_source, urgent_flag, urgent_notes
        )
        VALUES (
            $1, $2, $3, $4,
            $5, $6::triage_severity, $7, $8,
            $9, $10, $11, $12::numeric(4,1),
            $13, $14, $15::numeric(5,2), $16::numeric(5,1),
            'PatientSelfReported'::vitals_source, $17, $18
        )
        RETURNING {TRIAGE_COLUMNS}
        "#
    );

    let row = sqlx::query(&sql)
        .bind(clinic_id)
        .bind(appointment_id)
        .bind(patient_id)
        .bind(input.questionnaire_id)
        .bind(input.chief_complaint.trim())
        .bind(input.symptom_severity.as_pg_str())
        .bind(&input.questionnaire_responses)
        .bind(ai_intake_summary)
        .bind(input.bp_systolic)
        .bind(input.bp_diastolic)
        .bind(input.heart_rate_bpm)
        .bind(input.temperature_c)
        .bind(input.respiratory_rate)
        .bind(input.spo2_percent)
        .bind(input.weight_kg)
        .bind(input.height_cm)
        .bind(urgent_flag)
        .bind(urgent_notes)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    row_to_triage_view(row)
}

#[allow(clippy::too_many_arguments)]
pub async fn insert_nurse_triage(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    appointment_id: Uuid,
    patient_id: Uuid,
    staff_id: Option<Uuid>,
    req: &NurseTriageUpdateInput,
    ai_intake_summary: &str,
    effective_urgent_flag: bool,
) -> Result<TriageIntakeView, DomainError> {
    let sql = format!(
        r#"
        INSERT INTO triage_intakes (
            clinic_id, appointment_id, patient_id, reviewed_by_staff_id, questionnaire_id,
            chief_complaint, symptom_severity, questionnaire_responses, ai_intake_summary,
            bp_systolic, bp_diastolic, heart_rate_bpm, temperature_c,
            respiratory_rate, spo2_percent, weight_kg, height_cm,
            vitals_source, urgent_flag, urgent_notes, reviewed_at
        )
        VALUES (
            $1, $2, $3, $4, $5,
            $6, $7::triage_severity, $8, $9,
            $10, $11, $12, $13::numeric(4,1),
            $14, $15, $16::numeric(5,2), $17::numeric(5,1),
            'NurseVerified'::vitals_source, $18, $19, now()
        )
        RETURNING {TRIAGE_COLUMNS}
        "#
    );

    let row = sqlx::query(&sql)
        .bind(clinic_id)
        .bind(appointment_id)
        .bind(patient_id)
        .bind(staff_id)
        .bind(req.intake.questionnaire_id)
        .bind(req.intake.chief_complaint.trim())
        .bind(req.intake.symptom_severity.as_pg_str())
        .bind(&req.intake.questionnaire_responses)
        .bind(ai_intake_summary)
        .bind(req.intake.bp_systolic)
        .bind(req.intake.bp_diastolic)
        .bind(req.intake.heart_rate_bpm)
        .bind(req.intake.temperature_c)
        .bind(req.intake.respiratory_rate)
        .bind(req.intake.spo2_percent)
        .bind(req.intake.weight_kg)
        .bind(req.intake.height_cm)
        .bind(effective_urgent_flag)
        .bind(
            req.urgent_notes
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty()),
        )
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    row_to_triage_view(row)
}

pub async fn update_nurse_triage(
    tx: &mut Transaction<'_, Postgres>,
    triage_id: Uuid,
    staff_id: Option<Uuid>,
    req: &NurseTriageUpdateInput,
    ai_intake_summary: &str,
    effective_urgent_flag: bool,
) -> Result<TriageIntakeView, DomainError> {
    let sql = format!(
        r#"
        UPDATE triage_intakes
        SET reviewed_by_staff_id = COALESCE($2, reviewed_by_staff_id),
            questionnaire_id = COALESCE($3, questionnaire_id),
            chief_complaint = $4,
            symptom_severity = $5::triage_severity,
            questionnaire_responses = CASE
                WHEN $6::jsonb = '{{}}'::jsonb THEN questionnaire_responses
                ELSE $6::jsonb
            END,
            ai_intake_summary = $7,
            bp_systolic = $8,
            bp_diastolic = $9,
            heart_rate_bpm = $10,
            temperature_c = $11::numeric(4,1),
            respiratory_rate = $12,
            spo2_percent = $13,
            weight_kg = $14::numeric(5,2),
            height_cm = $15::numeric(5,1),
            vitals_source = 'NurseVerified'::vitals_source,
            urgent_flag = $16,
            urgent_notes = $17,
            reviewed_at = now()
        WHERE id = $1
        RETURNING {TRIAGE_COLUMNS}
        "#
    );

    let row = sqlx::query(&sql)
        .bind(triage_id)
        .bind(staff_id)
        .bind(req.intake.questionnaire_id)
        .bind(req.intake.chief_complaint.trim())
        .bind(req.intake.symptom_severity.as_pg_str())
        .bind(&req.intake.questionnaire_responses)
        .bind(ai_intake_summary)
        .bind(req.intake.bp_systolic)
        .bind(req.intake.bp_diastolic)
        .bind(req.intake.heart_rate_bpm)
        .bind(req.intake.temperature_c)
        .bind(req.intake.respiratory_rate)
        .bind(req.intake.spo2_percent)
        .bind(req.intake.weight_kg)
        .bind(req.intake.height_cm)
        .bind(effective_urgent_flag)
        .bind(
            req.urgent_notes
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty()),
        )
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    row_to_triage_view(row)
}

/// Resolves the caller's `staff_members.id` for `(clinic_id, user_id)` in O(1) indexed lookup.
pub async fn resolve_staff_member_id(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Uuid,
    user_id: Uuid,
) -> Result<Option<Uuid>, DomainError> {
    sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM staff_members WHERE clinic_id = $1 AND user_id = $2 AND is_active = TRUE LIMIT 1",
    )
    .bind(clinic_id)
    .bind(user_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)
}

pub(crate) fn row_to_triage_view(row: PgRow) -> Result<TriageIntakeView, DomainError> {
    let sev_raw: String = row.get("symptom_severity");
    let src_raw: String = row.get("vitals_source");
    Ok(TriageIntakeView {
        id: row.get("id"),
        appointment_id: row.get("appointment_id"),
        encounter_id: row.get("encounter_id"),
        patient_id: row.get("patient_id"),
        reviewed_by_staff_id: row.get("reviewed_by_staff_id"),
        chief_complaint: row.get("chief_complaint"),
        symptom_severity: TriageSeverity::from_pg_str(&sev_raw)?,
        questionnaire_responses: row.get("questionnaire_responses"),
        ai_intake_summary: row.get("ai_intake_summary"),
        bp_systolic: row.get("bp_systolic"),
        bp_diastolic: row.get("bp_diastolic"),
        heart_rate_bpm: row.get("heart_rate_bpm"),
        temperature_c: row.get("temperature_c"),
        respiratory_rate: row.get("respiratory_rate"),
        spo2_percent: row.get("spo2_percent"),
        weight_kg: row.get("weight_kg"),
        height_cm: row.get("height_cm"),
        vitals_source: VitalsSource::from_pg_str(&src_raw)?,
        urgent_flag: row.get("urgent_flag"),
        urgent_notes: row.get("urgent_notes"),
        submitted_at: row.get("submitted_at"),
        reviewed_at: row.get("reviewed_at"),
        updated_at: row.get("updated_at"),
    })
}
