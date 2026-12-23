//! SQL-only read repository for Clinical Decision Support (CDS) Hydration
//! and Minimal-PHI Public QR Verification (`SCR-005`, `SCR-033`).

use crate::db::map_sqlx_error;
use clinic_domain::{
    prescriptions_labs::{
        cds::{CdsActiveMedication, CdsDrugProfile, CdsPatientAllergy, CdsSeverity},
        prescriptions::PublicPrescriptionVerificationView,
    },
    shared::error::DomainError,
};
use serde_json::Value;
use sqlx::{Postgres, Row, Transaction};
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct CdsLoadedContext {
    pub candidate_drugs: Vec<CdsDrugProfile>,
    pub active_allergies: Vec<CdsPatientAllergy>,
    pub active_meds: Vec<CdsActiveMedication>,
}

/// Loads all data needed for real-time CDS evaluation in 3 batched SQL queries (zero N+1).
pub async fn load_cds_context(
    tx: &mut Transaction<'_, Postgres>,
    patient_id: Uuid,
    drug_ids: &[Uuid],
) -> Result<CdsLoadedContext, DomainError> {
    let drug_rows = sqlx::query(
        r#"
        SELECT id, generic_name, brand_name, strength, dosage_form,
               active_ingredients, rxnorm_code, atc_code, drug_class,
               allergy_cross_reactivity_classes, interaction_codes
        FROM formulary_drugs
        WHERE id = ANY($1) AND is_active = TRUE
        "#,
    )
    .bind(drug_ids)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let drug_map: HashMap<Uuid, CdsDrugProfile> = drug_rows
        .into_iter()
        .map(|r| {
            let id: Uuid = r.get("id");
            let ic: Value = r.get("interaction_codes");
            (
                id,
                CdsDrugProfile {
                    id,
                    generic_name: r.get("generic_name"),
                    brand_name: r.get("brand_name"),
                    strength: r.get("strength"),
                    dosage_form: r.get("dosage_form"),
                    active_ingredients: r.get("active_ingredients"),
                    rxnorm_code: r.get("rxnorm_code"),
                    atc_code: r.get("atc_code"),
                    drug_class: r.get("drug_class"),
                    allergy_cross_reactivity_classes: r.get("allergy_cross_reactivity_classes"),
                    interaction_codes: match ic {
                        Value::Array(arr) => arr,
                        _ => Vec::new(),
                    },
                },
            )
        })
        .collect();

    let mut candidate_drugs = Vec::with_capacity(drug_ids.len());
    for id in drug_ids {
        let Some(prof) = drug_map.get(id) else {
            return Err(DomainError::validation_field(
                "formulary_drug_id",
                "INVALID_FORMULARY_DRUG",
                "One or more formulary_drug_ids do not exist or are inactive",
            ));
        };
        candidate_drugs.push(prof.clone());
    }

    let allergy_rows = sqlx::query(
        r#"
        SELECT allergen_name, rxnorm_or_atc_code, reaction, severity::TEXT AS severity
        FROM allergies
        WHERE patient_id = $1 AND status = 'Active'::allergy_status
        "#,
    )
    .bind(patient_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let active_allergies = allergy_rows
        .into_iter()
        .map(|r| {
            let sev: String = r.get("severity");
            CdsPatientAllergy {
                allergen_name: r.get("allergen_name"),
                rxnorm_or_atc_code: r.get("rxnorm_or_atc_code"),
                reaction: r.get("reaction"),
                severity: CdsSeverity::from_str_lossy(&sev),
            }
        })
        .collect();

    let med_rows = sqlx::query(
        r#"
        SELECT pi.formulary_drug_id, pi.drug_name_snapshot,
               fd.generic_name, fd.active_ingredients, fd.rxnorm_code, fd.atc_code,
               fd.interaction_codes
        FROM prescriptions rx
        JOIN prescription_items pi ON pi.prescription_id = rx.id
        JOIN formulary_drugs fd ON fd.id = pi.formulary_drug_id
        WHERE rx.patient_id = $1
          AND rx.status = 'Signed'::prescription_status
          AND (rx.expires_at IS NULL OR rx.expires_at >= CURRENT_DATE)
        ORDER BY rx.signed_at DESC
        LIMIT 100
        "#,
    )
    .bind(patient_id)
    .fetch_all(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    let active_meds = med_rows
        .into_iter()
        .map(|r| {
            let ic: Value = r.get("interaction_codes");
            CdsActiveMedication {
                formulary_drug_id: r.get("formulary_drug_id"),
                drug_name: r.get("drug_name_snapshot"),
                generic_name: r.get("generic_name"),
                active_ingredients: r.get("active_ingredients"),
                rxnorm_code: r.get("rxnorm_code"),
                atc_code: r.get("atc_code"),
                interaction_codes: match ic {
                    Value::Array(arr) => arr,
                    _ => Vec::new(),
                },
            }
        })
        .collect();

    Ok(CdsLoadedContext {
        candidate_drugs,
        active_allergies,
        active_meds,
    })
}

/// Calls SECURITY DEFINER `verify_prescription_by_qr()` returning minimal non-PHI verification data.
pub async fn verify_prescription_by_qr(
    tx: &mut Transaction<'_, Postgres>,
    qr_hash: &str,
) -> Result<Option<PublicPrescriptionVerificationView>, DomainError> {
    let row = sqlx::query(
        r#"
        SELECT prescription_number, status::TEXT AS status, signed_at, expires_at,
               dispensed_at, revoked_at, revocation_reason, clinic_name,
               doctor_full_name, doctor_license, patient_initials, item_count
        FROM verify_prescription_by_qr($1)
        "#,
    )
    .bind(qr_hash.trim())
    .fetch_optional(&mut **tx)
    .await
    .map_err(map_sqlx_error)?;

    Ok(row.map(|r| PublicPrescriptionVerificationView {
        prescription_number: r.get("prescription_number"),
        status: r.get("status"),
        signed_at: r.get("signed_at"),
        expires_at: r.get("expires_at"),
        dispensed_at: r.get("dispensed_at"),
        revoked_at: r.get("revoked_at"),
        revocation_reason: r.get("revocation_reason"),
        clinic_name: r.get("clinic_name"),
        doctor_full_name: r.get("doctor_full_name"),
        doctor_license: r.get("doctor_license"),
        patient_initials: r.get("patient_initials"),
        item_count: r.get("item_count"),
    }))
}
