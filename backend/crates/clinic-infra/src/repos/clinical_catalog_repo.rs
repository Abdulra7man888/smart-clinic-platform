//! SQL-only repository for Clinical Catalogs (`SCR-059`, `SCR-033`):
//! `formulary_drugs`, `clinical_note_templates`, and `triage_questionnaires`.

use crate::db::map_sqlx_error;
use clinic_domain::{
    ehr_clinical::{
        catalogs::{ClinicalNoteTemplateInput, ClinicalNoteTemplateView, TriageQuestionnaireInput},
        triage::TriageQuestionnaireView,
    },
    prescriptions_labs::formulary::{FormularyDrugInput, FormularyDrugView},
    shared::{error::DomainError, pagination::CursorPageMeta},
};
use serde_json::Value;
use sqlx::{postgres::PgRow, Postgres, Row, Transaction};
use uuid::Uuid;

const FORMULARY_COLS: &str = r#"
    id, clinic_id, generic_name, brand_name, brand_name_ar, active_ingredients,
    rxnorm_code, atc_code, sfda_code, strength, dosage_form, route, drug_class,
    allergy_cross_reactivity_classes, is_controlled_substance, is_active
"#;

const NOTE_TEMPLATE_COLS: &str = r#"
    id, clinic_id, department_id, name, name_ar, specialty_code,
    template_schema, default_soap_sections, is_active
"#;

const QUESTIONNAIRE_COLS: &str = r#"
    id, clinic_id, department_id, name, name_ar, version, questions_schema, is_active
"#;

// -----------------------------------------------------------------------------
// 1. Formulary Drugs (Global + Clinic-Scoped)
// -----------------------------------------------------------------------------

/// Keyset cursor paginated listing for Admin Drug Catalog (`SCR-059`).
/// Complexity: O(log N + k) time, O(k) space on UUIDv7 PK index.
pub async fn list_admin_formulary_drugs(
    tx: &mut Transaction<'_, Postgres>,
    cursor: Option<Uuid>,
    limit: i64,
) -> Result<(Vec<FormularyDrugView>, CursorPageMeta), DomainError> {
    let clamped = limit.clamp(1, 100);
    let sql = format!(
        r#"
        SELECT {FORMULARY_COLS}
        FROM formulary_drugs
        WHERE ($1::uuid IS NULL OR id < $1)
        ORDER BY id DESC
        LIMIT $2
        "#
    );
    let rows = sqlx::query(&sql)
        .bind(cursor)
        .bind(clamped + 1)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    let mut items: Vec<FormularyDrugView> = rows.into_iter().map(row_to_formulary_drug).collect();
    let meta = CursorPageMeta::from_items(&mut items, clamped, |d| d.id);
    Ok((items, meta))
}

/// Bilingual EN/AR trigram autocomplete against active formulary (`SCR-033`).
/// Leverages `idx_formulary_drugs_name_trgm` GIN index (`O(trigrams)` sub-linear lookup).
pub async fn search_formulary_drugs(
    tx: &mut Transaction<'_, Postgres>,
    query_str: &str,
    limit: i64,
) -> Result<Vec<FormularyDrugView>, DomainError> {
    let clamped = limit.clamp(1, 50);
    let pattern = format!("%{query_str}%");
    let sql = format!(
        r#"
        SELECT {FORMULARY_COLS}
        FROM formulary_drugs
        WHERE is_active = TRUE
          AND (
              (generic_name || ' ' || COALESCE(brand_name, '') || ' ' || COALESCE(brand_name_ar, '')) ILIKE $1
              OR COALESCE(rxnorm_code, '') ILIKE $1
              OR COALESCE(atc_code, '') ILIKE $1
              OR COALESCE(sfda_code, '') ILIKE $1
          )
        ORDER BY
            similarity(
                generic_name || ' ' || COALESCE(brand_name, '') || ' ' || COALESCE(brand_name_ar, ''),
                $2
            ) DESC,
            generic_name ASC
        LIMIT $3
        "#
    );
    let rows = sqlx::query(&sql)
        .bind(&pattern)
        .bind(query_str)
        .bind(clamped)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    Ok(rows.into_iter().map(row_to_formulary_drug).collect())
}

pub async fn create_formulary_drug(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Option<Uuid>,
    input: &FormularyDrugInput,
) -> Result<FormularyDrugView, DomainError> {
    let ingredients = input.normalized_ingredients();
    let allergy_classes = input.normalized_allergy_classes();
    let interactions_json = Value::Array(input.interaction_codes.clone().unwrap_or_default());
    let sql = format!(
        r#"
        INSERT INTO formulary_drugs (
            clinic_id, generic_name, brand_name, brand_name_ar, active_ingredients,
            rxnorm_code, atc_code, sfda_code, strength, dosage_form, route, drug_class,
            allergy_cross_reactivity_classes, interaction_codes,
            is_controlled_substance, is_active
        )
        VALUES (
            $1, $2, $3, $4, $5,
            $6, $7, $8, $9, $10, $11, $12,
            $13, $14,
            $15, $16
        )
        RETURNING {FORMULARY_COLS}
        "#
    );

    let row = sqlx::query(&sql)
        .bind(clinic_id)
        .bind(input.generic_name.trim())
        .bind(opt_trim(input.brand_name.as_deref()))
        .bind(opt_trim(input.brand_name_ar.as_deref()))
        .bind(&ingredients)
        .bind(opt_trim(input.rxnorm_code.as_deref()))
        .bind(opt_trim(input.atc_code.as_deref()))
        .bind(opt_trim(input.sfda_code.as_deref()))
        .bind(input.strength.trim())
        .bind(input.dosage_form.trim())
        .bind(input.route.trim())
        .bind(opt_trim(input.drug_class.as_deref()))
        .bind(&allergy_classes)
        .bind(&interactions_json)
        .bind(input.is_controlled_substance)
        .bind(input.is_active)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;

    Ok(row_to_formulary_drug(row))
}

pub async fn update_formulary_drug(
    tx: &mut Transaction<'_, Postgres>,
    drug_id: Uuid,
    input: &FormularyDrugInput,
) -> Result<FormularyDrugView, DomainError> {
    let ingredients = input.normalized_ingredients();
    let allergy_classes = input.normalized_allergy_classes();
    let interactions_json = input.interaction_codes.clone().map(Value::Array);
    let sql = format!(
        r#"
        UPDATE formulary_drugs
        SET generic_name = $2,
            brand_name = $3,
            brand_name_ar = $4,
            active_ingredients = $5,
            rxnorm_code = $6,
            atc_code = $7,
            sfda_code = $8,
            strength = $9,
            dosage_form = $10,
            route = $11,
            drug_class = $12,
            allergy_cross_reactivity_classes = $13,
            interaction_codes = COALESCE($14, interaction_codes),
            is_controlled_substance = $15,
            is_active = $16
        WHERE id = $1
        RETURNING {FORMULARY_COLS}
        "#
    );

    let row = sqlx::query(&sql)
        .bind(drug_id)
        .bind(input.generic_name.trim())
        .bind(opt_trim(input.brand_name.as_deref()))
        .bind(opt_trim(input.brand_name_ar.as_deref()))
        .bind(&ingredients)
        .bind(opt_trim(input.rxnorm_code.as_deref()))
        .bind(opt_trim(input.atc_code.as_deref()))
        .bind(opt_trim(input.sfda_code.as_deref()))
        .bind(input.strength.trim())
        .bind(input.dosage_form.trim())
        .bind(input.route.trim())
        .bind(opt_trim(input.drug_class.as_deref()))
        .bind(&allergy_classes)
        .bind(&interactions_json)
        .bind(input.is_controlled_substance)
        .bind(input.is_active)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?
        .ok_or_else(|| DomainError::NotFound("Formulary drug not found".to_string()))?;

    Ok(row_to_formulary_drug(row))
}

/// Verifies `department_id` belongs to `clinic_id` (prevents cross-clinic FK binding).
pub async fn verify_department_in_clinic(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Option<Uuid>,
    department_id: Option<Uuid>,
) -> Result<(), DomainError> {
    let Some(dept_id) = department_id else {
        return Ok(());
    };
    let exists = if let Some(cid) = clinic_id {
        sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM departments WHERE id = $1 AND clinic_id = $2)",
        )
        .bind(dept_id)
        .bind(cid)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?
    } else {
        sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM departments WHERE id = $1)")
            .bind(dept_id)
            .fetch_one(&mut **tx)
            .await
            .map_err(map_sqlx_error)?
    };
    if !exists {
        return Err(DomainError::validation_field(
            "department_id",
            "INVALID_DEPARTMENT",
            "Department does not exist in the active clinic",
        ));
    }
    Ok(())
}

// -----------------------------------------------------------------------------
// 2. Clinical Note Templates (Specialty SOAP Templates)
// -----------------------------------------------------------------------------

pub async fn list_clinical_note_templates(
    tx: &mut Transaction<'_, Postgres>,
) -> Result<Vec<ClinicalNoteTemplateView>, DomainError> {
    let sql = format!(
        r#"
        SELECT {NOTE_TEMPLATE_COLS}
        FROM clinical_note_templates
        WHERE deleted_at IS NULL
        ORDER BY (clinic_id IS NULL) ASC, is_active DESC, name ASC
        LIMIT 200
        "#
    );
    let rows = sqlx::query(&sql)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(rows.into_iter().map(row_to_note_template).collect())
}

pub async fn create_clinical_note_template(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Option<Uuid>,
    created_by_user_id: Uuid,
    input: &ClinicalNoteTemplateInput,
) -> Result<ClinicalNoteTemplateView, DomainError> {
    let sql = format!(
        r#"
        INSERT INTO clinical_note_templates (
            clinic_id, department_id, name, name_ar, specialty_code,
            template_schema, default_soap_sections, is_active, created_by_user_id
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
        RETURNING {NOTE_TEMPLATE_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(clinic_id)
        .bind(input.department_id)
        .bind(input.name.trim())
        .bind(opt_trim(input.name_ar.as_deref()))
        .bind(opt_trim(input.specialty_code.as_deref()))
        .bind(&input.template_schema)
        .bind(&input.default_soap_sections)
        .bind(input.is_active)
        .bind(created_by_user_id)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(row_to_note_template(row))
}

pub async fn update_clinical_note_template(
    tx: &mut Transaction<'_, Postgres>,
    template_id: Uuid,
    input: &ClinicalNoteTemplateInput,
) -> Result<ClinicalNoteTemplateView, DomainError> {
    let sql = format!(
        r#"
        UPDATE clinical_note_templates
        SET department_id = $2,
            name = $3,
            name_ar = $4,
            specialty_code = $5,
            template_schema = $6,
            default_soap_sections = $7,
            is_active = $8
        WHERE id = $1 AND deleted_at IS NULL
        RETURNING {NOTE_TEMPLATE_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(template_id)
        .bind(input.department_id)
        .bind(input.name.trim())
        .bind(opt_trim(input.name_ar.as_deref()))
        .bind(opt_trim(input.specialty_code.as_deref()))
        .bind(&input.template_schema)
        .bind(&input.default_soap_sections)
        .bind(input.is_active)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?
        .ok_or_else(|| DomainError::NotFound("Clinical note template not found".to_string()))?;
    Ok(row_to_note_template(row))
}

pub async fn soft_delete_clinical_note_template(
    tx: &mut Transaction<'_, Postgres>,
    template_id: Uuid,
) -> Result<(), DomainError> {
    let res = sqlx::query(
        r#"
        UPDATE clinical_note_templates
        SET deleted_at = now(), is_active = FALSE
        WHERE id = $1 AND deleted_at IS NULL
        "#,
    )
    .bind(template_id)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    if res.rows_affected() == 0 {
        return Err(DomainError::NotFound(
            "Clinical note template not found".to_string(),
        ));
    }
    Ok(())
}

// -----------------------------------------------------------------------------
// 3. Triage Questionnaires (Dynamic Intake Forms)
// -----------------------------------------------------------------------------

pub async fn list_admin_triage_questionnaires(
    tx: &mut Transaction<'_, Postgres>,
) -> Result<Vec<TriageQuestionnaireView>, DomainError> {
    let sql = format!(
        r#"
        SELECT {QUESTIONNAIRE_COLS}
        FROM triage_questionnaires
        WHERE deleted_at IS NULL
        ORDER BY (clinic_id IS NULL) ASC, is_active DESC, name ASC, version DESC
        LIMIT 200
        "#
    );
    let rows = sqlx::query(&sql)
        .fetch_all(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(rows.into_iter().map(row_to_questionnaire).collect())
}

pub async fn create_triage_questionnaire(
    tx: &mut Transaction<'_, Postgres>,
    clinic_id: Option<Uuid>,
    input: &TriageQuestionnaireInput,
) -> Result<TriageQuestionnaireView, DomainError> {
    let schema_json = Value::Array(input.questions_schema.clone());
    let sql = format!(
        r#"
        INSERT INTO triage_questionnaires (
            clinic_id, department_id, name, name_ar, version, questions_schema, is_active
        )
        VALUES ($1, $2, $3, $4, 1, $5, $6)
        RETURNING {QUESTIONNAIRE_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(clinic_id)
        .bind(input.department_id)
        .bind(input.name.trim())
        .bind(opt_trim(input.name_ar.as_deref()))
        .bind(&schema_json)
        .bind(input.is_active)
        .fetch_one(&mut **tx)
        .await
        .map_err(map_sqlx_error)?;
    Ok(row_to_questionnaire(row))
}

pub async fn update_triage_questionnaire(
    tx: &mut Transaction<'_, Postgres>,
    questionnaire_id: Uuid,
    input: &TriageQuestionnaireInput,
) -> Result<TriageQuestionnaireView, DomainError> {
    let schema_json = Value::Array(input.questions_schema.clone());
    let sql = format!(
        r#"
        UPDATE triage_questionnaires
        SET department_id = $2,
            name = $3,
            name_ar = $4,
            version = version + 1,
            questions_schema = $5,
            is_active = $6
        WHERE id = $1 AND deleted_at IS NULL
        RETURNING {QUESTIONNAIRE_COLS}
        "#
    );
    let row = sqlx::query(&sql)
        .bind(questionnaire_id)
        .bind(input.department_id)
        .bind(input.name.trim())
        .bind(opt_trim(input.name_ar.as_deref()))
        .bind(&schema_json)
        .bind(input.is_active)
        .fetch_optional(&mut **tx)
        .await
        .map_err(map_sqlx_error)?
        .ok_or_else(|| DomainError::NotFound("Triage questionnaire not found".to_string()))?;
    Ok(row_to_questionnaire(row))
}

pub async fn soft_delete_triage_questionnaire(
    tx: &mut Transaction<'_, Postgres>,
    questionnaire_id: Uuid,
) -> Result<(), DomainError> {
    let res = sqlx::query(
        r#"
        UPDATE triage_questionnaires
        SET deleted_at = now(), is_active = FALSE
        WHERE id = $1 AND deleted_at IS NULL
        "#,
    )
    .bind(questionnaire_id)
    .execute(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;
    if res.rows_affected() == 0 {
        return Err(DomainError::NotFound(
            "Triage questionnaire not found".to_string(),
        ));
    }
    Ok(())
}

fn opt_trim(val: Option<&str>) -> Option<&str> {
    val.map(str::trim).filter(|s| !s.is_empty())
}

fn row_to_formulary_drug(r: PgRow) -> FormularyDrugView {
    FormularyDrugView {
        id: r.get("id"),
        clinic_id: r.get("clinic_id"),
        generic_name: r.get("generic_name"),
        brand_name: r.get("brand_name"),
        brand_name_ar: r.get("brand_name_ar"),
        active_ingredients: r.get("active_ingredients"),
        rxnorm_code: r.get("rxnorm_code"),
        atc_code: r.get("atc_code"),
        sfda_code: r.get("sfda_code"),
        strength: r.get("strength"),
        dosage_form: r.get("dosage_form"),
        route: r.get("route"),
        drug_class: r.get("drug_class"),
        allergy_cross_reactivity_classes: r.get("allergy_cross_reactivity_classes"),
        is_controlled_substance: r.get("is_controlled_substance"),
        is_active: r.get("is_active"),
    }
}

fn row_to_note_template(r: PgRow) -> ClinicalNoteTemplateView {
    ClinicalNoteTemplateView {
        id: r.get("id"),
        clinic_id: r.get("clinic_id"),
        department_id: r.get("department_id"),
        name: r.get("name"),
        name_ar: r.get("name_ar"),
        specialty_code: r.get("specialty_code"),
        template_schema: r.get("template_schema"),
        default_soap_sections: r.get("default_soap_sections"),
        is_active: r.get("is_active"),
    }
}

fn row_to_questionnaire(r: PgRow) -> TriageQuestionnaireView {
    let raw_schema: Value = r.get("questions_schema");
    let questions_schema = raw_schema.as_array().cloned().unwrap_or_default();
    TriageQuestionnaireView {
        id: r.get("id"),
        clinic_id: r.get("clinic_id"),
        department_id: r.get("department_id"),
        name: r.get("name"),
        name_ar: r.get("name_ar"),
        version: r.get("version"),
        questions_schema,
        is_active: r.get("is_active"),
    }
}
